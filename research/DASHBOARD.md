# Tekmerion research dashboard (generated)

> Generated deterministically by `tools/research_dashboard.py` from committed canonical sources. Do not hand-edit; run `python3 tools/research_dashboard.py` to regenerate and `python3 tools/research_dashboard.py --check` to test freshness.
>
> **Scope:** This is a documentation and summary revision generated from committed canonical repository sources. It is not a new research result: it runs no kernel proof, adds no accepted task, changes no coverage/evidence/construction metric, and does not modify historical receipts.
>
> **Historical receipts remain immutable.** Numbers that describe earlier populations (for example the 255-row and 256-row states) stay revision-labelled in `research/CLAIMS.md` and are not rewritten here.

## Current metrics

Every value below is derived from committed repository files by the generator; no current count is hand-typed.

### Coverage ledger

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Ledger accepted coverage (Counter 1) | 279 / 898 (31.07%) | `status = official_accepted` in `coverage.csv` (retrospective development acceptance) | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Strict self-containment admission (existing rows) | 246 self-contained accepted + 33 pending repair (279 official accepted rows; 12 distinct unbound identifiers, 37 occurrences; official ledger remains 279/898; strict gate applies to existing rows) | committed per-row strict status; separate strict admission dimension (pending-repair rows cannot pass strict admission; no coverage cell edited) | `research/axis-a/self-containment-admission-status.json`; `research/axis-a/answer-self-containment.json`; `research/axis-a/coverage.csv` |
| Third headline: post-lock clean-provenance self-contained accepted | 1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT) (3 post-lock rows at the exact decision-0002 boundary; 2 excluded for consulted/mixed/unknown provenance; separate from the 279 historical, the 246 strict self-contained + 33 pending repair, and any independent-construction claim; goal metric to grow) | rule `post-lock-clean-provenance-self-contained-accepted`: A row counts for the third headline iff it is official_accepted in research/axis-a/coverage.csv; its committed construction-receipt commit is strictly after the decision-0002 lock commit timestamp (2026-12-16T10:42:19Z, commit 84b59dba7e3a9e0da6092d7e91d288789f340dd4); its origin exposure summary and every origin/template exposure class are exactly post-lock-no-human-proof-recorded (no consulted-proof-derived, mixed, pre-lock-* or unknown-needs-review class; every matched template records human_proof_consulted beginning with 'no'); any committed construction record must record human_proof_consulted beginning with 'no' and must not be unknown (a reserve-spent/public-diagnostic development-exposed label with human_proof_consulted=no is recorded as a caveat, not treated as human-proof consultation); and its answer is strictly self-contained (scanner status self_contained, strict_admission_eligible=true, zero unbound identifiers). Post-lock rows with consulted/mixed/unknown provenance or unbound answers are excluded. | `research/axis-a/clean-provenance-status.json`; `research/axis-a/template-provenance-rows.json`; `research/axis-a/template-provenance.json`; `research/axis-a/self-containment-admission-status.json` |
| Unsupported tasks | 619 | `status = unsupported` rows in `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Recorded official failures / superseded | 0 / 0 | `official_failure` and `superseded` fields | `research/axis-a/coverage-summary.json` |
| Accepted by architecture | ARM 128 / 463; x86 151 / 435 | `by_arch` accepted counts, cross-checked against `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Provenance (accepted rows) | 129 structural / 78 ported / 72 mixed | `provenance` column over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Construction (accepted rows) | 235 generated / 44 transplanted / 0 unrecorded | construction prefix over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Solver split (accepted rows) | 210 solver-free / 69 solver-assisted | `solver` column over accepted rows | `research/axis-a/coverage.csv` |

### Emission census and reproduction

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Emission census rows | 279 | one row per accepted task in `current-emission.csv` | `research/axis-a/current-emission.csv` |
| Current-emission reproduction | matches yes 233 / no 46 | `matches` column; same count as `currently_reproducible` in evidence dimensions | `research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv` |
| Emitter identity by architecture | arm `b43a7cfef94881874e8fc4609ea2e0097595fa472a41a7c31a6df0bb12165246` (128 rows); x86 `3407bade22a96ddaf2e32b177d4279f842db2fc1103dab43a98e06996f0a4ce1` (151 rows) | `emitter_sha256` grouped by task arch prefix | `research/axis-a/current-emission.csv` |
| Emission source identity | compiler_revision `9b50f004514dfa77dbac75b1b03d96938fce85d3`; emitter_source_sha256 `877fc9b869d2150c9ac3c7345fe33a4891e90617997dfff2bf52003e052a7dde` | `compiler_revision` and `emitter_source_sha256` columns (single value over all rows) | `research/axis-a/current-emission.csv` |

### Evidence dimensions and completeness

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Evidence-dimension records | 279 | row count of `evidence-dimensions.csv` | `research/axis-a/evidence-dimensions.csv` |
| Evidence admission / closure flags | historically_accepted yes 279; valid_proof yes 279; dependency_closed yes 279; artifact_bound yes 279; statement_bound yes 279; revoked no 279; currently_admissible yes 279 | per-column value counts over all evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Currently reproducible | yes 233 / no 46 / unknown 0 | `currently_reproducible` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Independently constructed | yes 0 / no 51 / unknown 228 | `independently_constructed` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Engine freeze match | yes 3 / no 243 / unknown 33 | `engine_freeze_match` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Evidence-record completeness | 246 / 279 fully complete rows; 33 gap rows; 246 gaps across 17 components | `summary.fully_complete_rows`, `gap_rows`, `gaps`, `components` | `research/axis-a/evidence-record-completeness.json` |
| Gap classes | permanently-unrecorded 231, policy-superseded 15, recoverable-from-stored-bytes 0 | `summary.class_counts` over recorded gaps | `research/axis-a/evidence-record-completeness.json` |
| Incomplete accepted rows | 33 / 279 accepted rows: permanently-unrecorded 33, policy-superseded 15, recoverable-from-stored-bytes 0 (rows with both permanent and superseded gaps: 15; batch 1: 15, batch 2: 18); all 33 rows are accepted/admissible but their historical evidence records are not complete | `gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`) | `research/axis-a/evidence-record-completeness.json` |

### Exposure, disclosure and reserve

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Construction-exposure ledger | 91 targets: 87 development-exposed / 0 candidate-clean / 4 unknown; kernel_checked 1 | `summary` fields, cross-checked against `targets` classes and kernel flag | `research/axis-a/construction-exposure.json` |
| Human proof consulted | yes 4 / no 0 / unknown 87 | `summary.human_proof_consulted_*` fields | `research/axis-a/construction-exposure.json` |
| Development disclosure | 82 total disclosed = 69 allow-listed + 13 grammar-blocked; permanent=true | `disclosure.count` and `grammar_blocked_count`, checked against the allow-list `spent` object | `research/axis-a/construction-exposure.json`; `research/axis-a/disclosed-development-allowlist.json` |
| Sealed evaluation reserve | 32 active tasks; manifest sha256 `91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42`; digest_matches_tasks=true; spent 8 (v1 40 tasks archived, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`); run_label reserve3 attempt 2 (T11.118.5 / XCII.750); spent status recorded | `size`, `tasks`, `sha256` recomputed over sorted task ids; spent set and digests checked against `sealed-reserve-spent.json` | `research/axis-a/sealed-reserve.json`; `research/axis-a/sealed-reserve-spent.json` |
| Bridge dependency rows | 210 task rows; accepted_count 166; refused_count 44; distinct kept names 278 | `aggregate` fields, cross-checked against `tasks` row count | `research/axis-a/bridge-dependencies.json` |

**Exposure ruling (`research/axis-a/construction-exposure.json`):** No target in this ledger is candidate-clean. The four ARM fixed-modulus demont census targets and arm.bignum_demont_p384 are development-exposed. arm.bignum_demont_p384 was emitted repeatedly during harness diagnosis before the population-3 run, so it is development-exposed regardless of the kernel outcome (the kernel run on the emitted answer did not close). The four x86 demont census targets remain unknown and must not be described as clean. The XCII.554 CheckedVerdict for arm.bignum_demont_p256 demonstrates the evidence path; it does not change the exposure class.

**Reserve status.** The active protected, development-excluded evaluation reserve has 32 tasks (manifest sha256 `91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42`). 8 tasks were spent by the preregistered run `reserve3 attempt 2 (T11.118.5 / XCII.750)` (preregistration `research/sealed/reserve3/attempt2/preregistration.json`); the original v1 reserve (40 tasks, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`) is archived at `research/axis-a/sealed-reserve-v1.json` with OTS proof `research/axis-a/sealed-reserve-v1.json.ots` (sha256 `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304`). Spent status source: `research/axis-a/sealed-reserve-spent.json`.

## Active mathematical blockers

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19); T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19); T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19); T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 2030 open items in `TODO.md` (180 in review-intake sections; 40 current P0/P1 blockers in the last four intakes).

### Open items by review intake

| Intake | Open | P0 | P1 | In progress | Blocked | Todo |
| --- | --- | --- | --- | --- | --- | --- |
| T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks) | 14 | 8 | 6 | 0 | 0 | 14 |
| T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19) | 7 | 6 | 1 | 0 | 0 | 7 |
| T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19) | 5 | 3 | 2 | 0 | 0 | 5 |
| T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19) | 15 | 15 | 0 | 0 | 0 | 15 |
| T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19) | 11 | 9 | 2 | 0 | 0 | 11 |
| T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19) | 6 | 6 | 0 | 0 | 0 | 6 |
| T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19) | 8 | 6 | 2 | 0 | 0 | 8 |

### Current P0/P1 blockers (last four review intakes)

#### T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19)

- **T11.123.3 (P0; [ ] todo)** Persistent canonical immutable mathematical DAG. Investigate/implement where justified: hash-consing, structural interning, certified canonicalisation, compact typed node identifiers, shared immutable subexpressions, content-addressed mathematical objects, efficient structural equality, copy-on-write state, persistent dependency graphs, weak or bounded interning to prevent retention leaks, compact snapshot representations; avoid repeatedly allocating equivalent objects; establish semantic equivalence through certified transformations, not assumed from hash identity
  - **Acceptance:** measured mechanism/prototype + certified correspondence/tests, or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.4 (P0; [ ] todo)** Mathematical liveness analysis and bounded-live-state construction. Compiler liveness, register allocation and graph pebbling for mathematical objects: `last(v) = max_{u:v in deps(u)} position(u)`, peak live state `M_peak=max_t sum_{v in L(t)} size(v)`, minimum live dependency frontier; dependency-directed reclamation, phase-scoped arenas, bounded proof-state retention, explicit ownership/lifetime boundaries, streaming transformations, memory-aware topological scheduling, bounded caches and safe release of completed branches. Optimise peak live state, not merely total allocation
  - **Acceptance:** measured mechanism/prototype + tests/report; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.5 (P0; [ ] todo)** Compact exact arithmetic. Measured combination of: sparse exact matrices, adaptive sparse/dense representations, checked native integer arithmetic with promotion, compact arbitrary-precision integers, delayed rational normalisation, fraction-free elimination, modular arithmetic with exact reconstruction and verification, incremental factorisation, block decomposition, scratch-buffer reuse, allocation-efficient arithmetic kernels, cache-aware layouts and structure-of-arrays where beneficial; choose by measured workload characteristics; preserve exactness and independent certificate checking
  - **Acceptance:** implementations/prototypes + benchmarks/ tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.6 (P0; [ ] todo)** Eliminate symbolic expression explosion. Factored and sparse representations; lazy and explicit substitutions; shared symbolic environments; certified rewriting; memoised normalisation; compact weighted arithmetic relationships; generalised arithmetic identities; controlled equality saturation; incremental symbolic execution; compositional state-transition reasoning. Do not expand expressions merely to simplify them again; avoid exponential/superlinear duplication wherever a compact equivalent exists
  - **Acceptance:** measured hotspot fixes/tests/report; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.7 (P0; [ ] todo)** Redesign proof construction and certificate replay. Proof segmentation, explicit mathematical interface theorems, streaming certificate replay, dependency-aware certificate ordering, compact arithmetic certificates, reusable certified primitives, incremental adjudication, proof-producing normalisation, memory-aware proof scheduling and bounded-live-state checking; preserve theorem statement, machine correspondence, assumptions and authoritative acceptance semantics; do not silently replace kernel adjudication with unverified native computation
  - **Acceptance:** implementation/prototype + tests/report or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.8 (P0; [ ] todo)** Profile HOL Light itself; respect stock HOL Light. Profile actual term representation, theorem construction, substitutions, rewriting, tactic execution, arithmetic conversions, proof-state retention and OCaml runtime behaviour; determine whether dominant inefficiencies arise from emitted proof scripts, OCaml bridges, tactic algorithms, HOL Light term construction, repeated normalisation, retained references or subsystem boundary representation expansion. Prefer proof-producing improvements outside the trusted kernel; any kernel-affecting change needs explicit soundness analysis, formal refinement, versioning and independent validation. Stock HOL Light remains the official evaluator; a faster HOL Light is a separate track, never a substitute for cheaper benchmark answers under the official check
  - **Acceptance:** profile/findings + safe improvements or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.9 (P0; [ ] todo)** Emitter bounded-live-state, sharing and arithmetic fixes. Name each instruction result with a fresh abbreviation so symbolic state holds names not nested expressions; compute register/flag liveness from the decoded program and drop dead facts after last use so memory depends on live values, not routine length; never expand abbreviations across the whole goal; target conversions at specific subterm positions and keep terms shared between steps. Replace general arithmetic decision procedures on large terms with explicit linear-combination certificates checked in cost linear in the certificate; keep big constants as named numerals (`p_384`, `C=2^128+2^96− 2^32+1`) with small precomputed multiplication lemmas; never expand a full product polynomial; prove per limb using the parametric carry telescope (`DEV_WC_TEL_N`) and per-limb lemmas so memory grows linearly with width. Tune OCaml GC settings last (`OCAMLRUNPARAM o` can cut peak up to ~2× at CPU cost; not the root fix). This changes emitted answers: refreeze, re-emit and re-check the whole census through strict self-containment, compare memory peaks across all 246 self-contained rows; keep pinned attempt-2 answer unchanged; next sealed run on `arm.bignum_tomont_p521` or `x86.bignum_tomont_p384` carries preregistered 1–2 GB memory budget
  - **Acceptance:** measured fixes + generic constructor tests + witness-family/ census validation or exact blocker; pushed/mirrored. **Partial (XCII.778):** replaced the giant forward-Montgomery `INT_ARITH_TAC` with a bounded explicit linear-combination certificate + guard (limit 8) in `tools/bridge_fwd_mont.ml`; 40-check OCaml selftest + 7 Python tests pass; development `tomont_p384` no longer OOMs (22.8 GiB-class blow-up → cgroup peak 570,793,984 B, max live 488,969,632 B, gate pass), private witness still checks with same conclusion (cgroup peak 454,541,312 B). Remaining: residual quotient atom forcing failure `FWD_REAL: cannot force residual quotient atoms`, other `tools/bridge.ml` direct `INT_ARITH_TAC` call sites, and refreeze/re-emit/full census validation under separate authorization.
  - **Latest progress:** None recorded in the open item.

- **T11.123.10 (P0; [ ] todo)** Space certificates for every emitted proof (frontier). Carry a certified upper bound on memory needed to check each emitted proof, derived from liveness analysis, term-size bounds and abbreviation structure; admission requires measured peak <= certified bound. This makes bounded-live-state checking a theorem-like property, not only a benchmark number; target tightness within 2× (measured peak at least half certified bound)
  - **Acceptance:** bound derivation/tool/proof-carrying emission + tests/ report or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.11 (P0; [ ] todo)** Pebbling-optimal proof scheduling (frontier). Treat the proof as a graph of theorem dependencies and compute the evaluation order minimising peak live theorems (register allocation applied to proof state / graph pebbling); make the emitter actually emit the script in that order
  - **Acceptance:** scheduler + emitted-order integration + matched measurements/ tests or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.12 (P0; [ ] todo)** Reflective arithmetic inside stock HOL Light (frontier). Prove a compact normaliser for ring and modular arithmetic correct once inside HOL; each arithmetic obligation runs that verified procedure instead of building a huge term and rewriting it. No kernel change; works under the official evaluator; deepest fix for arithmetic-normalisation blow-up
  - **Acceptance:** formal soundness proof + integration + measured improvement or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.13 (P0; [ ] todo)** Second memory kernel with maximal sharing (frontier). Tekmerion kernel with maximal sharing, hash-consed terms and arena lifetimes checking the same certificates as stock HOL Light; admit a row only when both kernels agree. Provides frontier memory profile plus independent checking; preserve trusted-base/decision gates and explicit soundness analysis
  - **Acceptance:** kernel/prototype + agreement tests + soundness analysis or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.14 (P0; [ ] todo)** Beat human proofs on cost (frontier). Use upstream proofs' own time and memory under stock HOL Light as reference and aim to verify the same theorems with less memory and less time. Keep Decision 0002 intact: run upstream only inside the jail; extract only resource numbers, never proof text; log each run as its own exposure class; never increment proof-consultation exposure
  - **Acceptance:** preregistered resource comparison protocol + measured numbers or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.15 (P0; [ ] todo)** Permanent memory-scaling benchmark and publication axis. Admissible development populations spanning limb widths, instruction counts, relationship counts, expression depths, coefficient bit lengths, dependency graph complexity, independent/coupled carry chains, modular reduction/inversion, Montgomery conversion/multiplication/squaring, sparse/ dense systems, nonlinear and inductive obligations; matched workloads, reproducible configs, ablations and statistically defensible measurements; distinguish constant-factor from asymptotic improvements. Publish memory per theorem, growth with width and space-certificate tightness across the whole census; memory becomes a frontier dimension
  - **Acceptance:** benchmark corpus/ protocol + deterministic reports/tests; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.16 (P0; [ ] todo)** Targets, constructor bounds and permanent acceptance gates. Keep the 2×/5×/10×/25×/50×/100× peak-memory ladder anchored to completed runs (private witness baseline ~0.39 GB, then each fixed target's own baseline after its first complete run); never compare incomplete resource-limited executions with completed ones. Frontier targets: memory roughly linear in width; space-certificate tightness within 2×; every row checkable on a 16 GB laptop. Each constructor declares a memory bound (live values × term-size bound × instruction count); exceeding it is a constructor defect caught on the private corpus before any reserve run; census records peak memory per row and a regression fails if any row's peak more than doubles; scaling tests near-linear. Preserve correctness, exact arithmetic, theorem/artifact binding, self-containment, provenance, sealed noninterference, independent adjudication, G3 executable refinement, deterministic reproducibility and permanent adversarial refusal behaviour; add regression gates preventing eliminated inefficiencies from returning
  - **Acceptance:** bound declarations/census gates/tests/report; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.123.17 (P0; [ ] todo)** Research depth, discipline and order. Deeply research hash-consing/maximal sharing, persistent functional data structures, term graph rewriting, proof compression, certifying algorithms, reflection/ verified decision procedures, graph pebbling/space complexity, compiler liveness, register allocation, memory-aware DAG scheduling, streaming verification, sparse exact linear algebra, OCaml GC/allocation profiling, memory-efficient theorem proving, incremental computation and compact symbolic execution; verified citations, no fabricated references; seek frontier improvements rather than reproducing existing approaches. Stage 0 diagnosis comes first; after it the six tracks (emitter bounded-live-state/ sharing/arithmetic, space certificates, pebbling scheduling, reflective arithmetic in stock HOL Light, second memory kernel, human-proof cost comparison/publication axis) can proceed sequentially under AGENTS.md's one-subagent rule. Capture every requirement in TODO, implement/integrate/ benchmark/independently validate/document, do not mark prototypes as production or theoretical gains as measured, never weaken sealed mode, and preserve all previous evidence
  - **Acceptance:** literature note + ordered task ledger + progress receipts; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19)

- **T11.124.1 (P0; [ ] todo)** Integer rounding and decide outside; close development `tomont_p384`. Find each residual quotient's exact integer range by exact interval reasoning over decoded bounds outside HOL; decide whether the atom is 0/1 outside the kernel; emit one kernel-checked certificate for the true branch (never probe with a failing proof). Add integer rounding inside the certificate: derive `a*x <= b` with integer coefficients and round to `a*x <= floor(b)` via a Chvátal–Gomory-style kernel step (e.g. a single kernel step from `x < y + 1` to `x <= y`); each rounding step must be linear to check so memory stays bounded. Refuse uncertifiable atoms explicitly; never fall back to an open-ended decision procedure. Add tests across query/equality/inequality/quotient/rounding cases; run private p384 witness and development `tomont_p384` (under decision 0028/authorized dev cap only) to a kernel-checked verdict if possible, measuring peak memory/allocations and ledger gate
  - **Acceptance:** generic rounding+decide-outside implementation, tests, development run result/closed verdict or exact next blocker, receipt; pushed/mirrored.
  - **Latest progress:** **Progress (XCII.780):** added derived `FWD_INT_LT_SUC_LE`, bounded Chvátal–Gomory rounding replay, exact integer interval propagation and decide-outside in `tools/bridge_fwd_mont.ml`; `fwd_try_force_atom` now emits at most one certificate and refuses uncertifiable atoms explicitly with `FWD_UNCERTIFIABLE_ATOM`. 69-check OCaml selftest + 9 Python tests pass; private p384 witness still checked (cgroup peak 466,337,792 B); development `tomont_p384` markers 532→382, cgroup peak 556,765,184 B, max live 443,809,128 B, failing-proof probes 150→0, ledger gate pass. Next blocker: 75/75 residual quotient atoms are not singleton 0/1 (32 free binary carry atoms 0..1 and 43 non-binary word/input atoms); need branch/case handling of free binary atoms and/or generic decoded normalisation before a verdict. Receipt `t11_124_1-fwd-rounding-decide.md`; keep open.

- **T11.124.4 (P0; [ ] todo)** Filter relevant assumptions and decide outside the kernel. For every bridge goal, select only hypotheses sharing variables with the goal (transitively through dependencies); usually a handful, not 46. Keep the decision outside HOL and emit one certificate for the true branch; never run a general decision procedure as an oracle that must fail to return a verdict. Add measurement of assumption closure size and first successful branch
  - **Acceptance:** implementation/tests + measured closure reduction; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.5 (P0; [ ] todo)** Make the guard permanent in every bridge, with explicit resource guarantees/classified refusal. Apply the bounded assumption threshold guard and certificate path to all bridge routes, including the remaining direct `INT_ARITH_TAC` sites in `tools/bridge.ml` (approx lines 1914, 1922, 3383, 3458, 3478, 4548, 4598, 4611, 6008), not just forward-Montgomery. Refuse above threshold fail-closed; no silent fallback to the expensive algorithm. Classify refusals explicitly and guarantee that a bounded path cannot reintroduce the original memory explosion. Add tests/static checks for every route
  - **Acceptance:** all routes routed/guarded, refusal classes/tests, equivalence/census validation plan or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.6 (P0; [ ] todo)** Verify bounded-path measurements and full run. Independently verify the 43× memory reduction (24,696,061,952 B → 570,793,984 B cgroup peak; live heap 21,548,603,688 B → 488,969,632 B; runtime 110.928 s killed → 61.791 s) and resolve the 1200 s timeout issue so the development proof can complete instead of timing out without hitting the cap. Establish an authoritative kernel-checked verdict and peak memory per row; target sub-gigabyte / <1 GB execution where feasible. Do not compare incomplete resource-limited runs with completed runs
  - **Acceptance:** reproducible measurements + completed verdict or exact blocker/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.7 (P0; [ ] todo)** Re-emit and re-check the full census with peak memory per row through the strict self-containment gate. After generic fixes, re-freeze/re-emit/re-check census rows, record per-row peak memory and peak/certificate data, run strict self-containment validation, and update the memory ledger/scaling reports. Keep the pinned attempt-2 answer byte-identical; do not rewrite frozen sealed evidence; document digest/ answer changes only
  - **Acceptance:** full census re-emission/validation report or exact authorized blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.8 (P0; [ ] todo)** Generalise bounded certificates across arithmetic families. Make the bounded linear certificate a shared primitive for ADD/SUB carry/borrow conservation, CMUL weighted scalar relationships, CMADD/MADD product/accumulation, MUL/SQR product-lattice identities, TOMONT conversion, DEMONT reduction/output, MONTMUL cancellation, MONTSQR symmetric products, and modular quotient/remainder relationships where linear; identify nonlinear/inequality/machine-correspondence parts requiring their own certified constructions
  - **Acceptance:** family-stage ledger + at least one generic implementation/transfer validation or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.9 (P0; [ ] todo)** Streaming and liveness-aware certificate replay; integrate certificates with architectural multipliers. Replay certificates with bounded live state, release dead premises at last use, and make certificate objects reusable/canonicalisable/snapshottable/incrementally extendable/ generalisable with explicit provenance and dependency invalidation. Ensure streaming/snapshot/canonicalisation do not retain unnecessary state or unbounded caches
  - **Acceptance:** integration prototype/measurements/tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.10 (P0; [ ] todo)** Verified reflective checkers (frontier). Establish a compact certificate-checker specification inside HOL once (`Check(A,b,q,c,λ) ⇒ Valid(A,b,q,c)`), run the checker on concrete certificates, and keep discovery outside the trusted kernel. Preserve executable-refinement (G3) obligations and independent adjudication; no unverified native computation replacing kernel acceptance
  - **Acceptance:** formal soundness proof + executable checker integration + measured memory/ tests or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.11 (P0; [ ] todo)** Permanent memory/scaling regression gates and census metrics. Record peak memory per row, assert a regression gate for any row's peak >2× baseline, add near-linear width/instruction/relationship scaling tests, and publish memory per theorem, growth with width and certificate tightness across the census. Ensure gates cover all 246 self-contained rows and fail closed on instrumentation mismatch
  - **Acceptance:** gates/tool/report/tests; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.12 (P1; [ ] todo)** Mathematical information density and predictive memory-aware discovery. Track bytes per unique node, allocated bytes per retained node, memory per established relationship, intermediate terms per final certificate, structural sharing ratio, unnecessary retained objects (target ~0), repeated normalisation work (target ~0), peak memory per completed proof and adjudicated coverage. Use memory ledger to predict likely memory of proof plans and select DSFB derivations by `J(d)=αT(d)+βM_peak(d)+γA(d)+δS(d)` subject to identical assurance; turn memory ledger into a predictive execution planner
  - **Acceptance:** metrics/ planner prototype + matched workload/report/tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.124.13 (P1; [ ] todo)** Integrate all multipliers and prioritise production memory reductions. Integrate snapshots, certified canonicalisation, generalisation, hash-consing, liveness analysis, incremental computation, DSFB, dependency-directed invalidation and memory-aware mathematical planning over a common representation. Prioritise verified production improvements over standalone prototypes: one completed 10× reduction beats ten prototypes. Keep the 5×/10×/25×/50×/100× ladder anchored to completed runs (private witness ~0.39 GB is the bar; target sub-gigabyte execution), require authoritative kernel verdicts, and translate memory efficiency into accelerating the non-negotiable 898/898 objective
  - **Acceptance:** integrated implementation/measured progress + 898/898 tracking receipt; pushed/ mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19)

- **T11.125.1 (P0; [ ] todo)** Shared certified quotient calculus. Establish once and reuse across arithmetic families: floor and ceiling identities, truncation error, reciprocal approximation (e.g. Barrett), high-word multiplication, quotient-error bounds, correction-count derivation (`q-k <= qhat <= q => 0 <= x-qhat*p < (k+1)*p`, at most k conditional subtractions), conditional correction, radix decomposition and congruence preservation. Compact mathematical constructions, not enormous symbolic expansions; exact certificates and independent checking
  - **Acceptance:** generic calculus + proofs/checker + tests and transfer to at least one arithmetic family; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.125.2 (P0; [ ] todo)** Certificate generalisation across four reuse levels. Instance -> structural (register/schedule transfer) -> parametric (limb widths/constants/admissible moduli) -> compositional (combine independently established constructions). Establish the general weighted-carry telescoping identity once (`ca_i+b_i+k_i=r_i+B*k_{i+1} => cA+D+k0=R+B^n*kn`), instantiate per machine-specific limb width and independently verify each instantiation; reduce discovery cost, certificate size, intermediate theorems, symbolic expansion, kernel allocation and routine-specific machinery
  - **Acceptance:** level-stage ledger + parametric/compositional implementation/transfer tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.125.3 (P0; [ ] todo)** Shared certificate intermediate representation and DAG. Define a compact certificate IR with node variants at least `LinearCombination`, `Inequality`, `QuotientBound`, `Congruence`, `ProductIdentity`, `RangePreservation`, `Instantiation`, `Composition`; nodes reference existing mathematical objects by compact identifiers rather than recursively duplicating contents; the authoritative checker validates each node's mathematical consequence, applicability and dependency closure. Use it as the common foundation for snapshots, canonicalisation, generalisation, DSFB and memory-aware execution; measure structural sharing
  - **Acceptance:** schema/checker/compact-dag implementation + tests and measured sharing/size; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.125.4 (P0; [ ] todo)** Completed bounded-certificate execution verdict and measured memory. Close the remaining quotient-integer-rounding/decide- outside gap and obtain a completed authoritative kernel verdict with measured peak memory, not a prototype; verify quotient-atom range computation and Chvatal-Gomory-style rounding, no failing-proof oracle, filtered relevant assumptions, permanent guard in every bridge, and classified refusal with no silent fallback
  - **Acceptance:** completed verdict + measured memory + tests/ receipt or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.125.5 (P0; [ ] todo)** Compact certificate DAG, streaming replay and reflective checking. Measure compact certificate structural sharing; replay streaming with bounded live state; investigate/prove a compact checker specification inside HOL so discovery stays outside the kernel and authoritative checking consumes compact certificates without weakening executable refinement or independent adjudication
  - **Acceptance:** prototype/formal soundness proof + measurements/tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.125.6 (P0; [ ] todo)** Production integration and coverage acceleration. Integrate bounded certificates with snapshots, canonicalisation, generalisation, liveness, DSFB, dependency invalidation and memory-aware planning; avoid standalone prototypes; translate memory efficiency into new strict admissions toward 898/898; prioritise production measurements over roadmap expansion. Focus on asymptotic memory efficiency (a 10× constant win that retains exponential growth eventually fails)
  - **Acceptance:** *Acceptance:* end-to-end production improvement + coverage tracking receipt or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19)

- **T11.126.1 (P0; [ ] todo)** Linearise carry and word-operation atoms generically for every bridge. Add each instruction's weighted-sum carry row `val s + 2^64*c_out = val x + val y + c_in` using the generic carry telescope (`DEV_WC_TEL_N`), so carries are determined by inputs and the residual lies in the span with no case split. Add exact defining facts proved once: `val(word_not x)=2^64-1-val x` (linear); `word_shl x k`/`word_ushr x k` exact equation + bounded integer quotient/remainder auxiliary (rounding handles); `word_subword` quotient/remainder split with bounds; recognise constant-time mask patterns such as `word_and (word_neg carry_bit) c` as `carry * val c` (linear), and refuse `and`/`xor` of two symbolic values. Each defining fact proved generically once; no target special case. Retry development `tomont_p384` under decision 0028; measure live heap/cgroup/ ledger gate; seek kernel-checked verdict or exact next blocker
  - **Acceptance:** generic linearisation implementation + tests + dev run/verdict or exact blocker/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.2 (P0; [ ] todo)** Bounded case-split fallback only. If any split remains, limit it to at most 2–4 splits and refuse beyond; never branch over 32 free carry atoms. Ensure a bounded path cannot reintroduce exponential memory growth; classify refusal explicitly
  - **Acceptance:** guard/tests/measurements; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.3 (P0; [ ] todo)** Pin memory gate to the pre-programme baseline and find the extra ~54 MB. Use the honest matched pre-change baseline 404,275,200 B, not the post-programme 454 MB value; do not re-baseline after each change. Current witness 458,412,032 B / ratio 1.133911 / gate fail is the real comparison. Answer grew only ~16 KB, so investigate loading/ compiling the larger bridge and reclaim the extra ~54 MB or report exact cause. Keep the gate pinned and permanent
  - **Acceptance:** pinned baseline, measured fix or exact blocker, gate/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.4 (P0; [ ] todo)** Mathematical transactions as a core architectural primitive. Every speculative construction behaves as a transaction: rollback discards expensive intermediate state while retaining compact admissible obstruction/knowledge for DSFB and defeater ledger. Establish failure isolation, snapshot isolation, structural sharing, explicit lifetimes, compact failure evidence, bounded caches, resource-aware scheduling and verified commit; investigate persistent DAGs, transaction-scoped arenas, weak interning and dependency-directed reclamation. For the OCaml path first remove retaining references at source (forced GC is not a substitute for correct object lifetimes)
  - **Acceptance:** design/invariant + prototype/tests/ measurements or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.5 (P0; [ ] todo)** Measurement taxonomy and matched methodology as permanent acceptance requirements. Track separately peak RSS, peak PSS, cgroup memory peak, live OCaml heap, reserved heap, cumulative allocations, post-failure live heap, post-failure RSS and mathematical node count; do not infer math complexity from RSS or OS return from GC reclaim. All performance claims use matched baselines/configurations
  - **Acceptance:** schema/report/tests + permanent gate; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.6 (P0; [ ] todo)** Permanent failed-construction scaling benchmark. Measure 1, 10, 100, 1,000 and 10,000 failed constructions, mixed successful/failed constructions, and repeated snapshot restoration; require return near baseline live heap, no cumulative retention trend, bounded live-state consumption and stable long-running execution; distinguish legitimate growth of established knowledge from abandoned construction state
  - **Acceptance:** benchmark harness + matched measurements/scaling curve/ tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.7 (P1; [ ] todo)** Compact evidence infrastructure. Address the 426,571 added lines / large uncompressed JSON measurement artifacts using content-addressed storage, compression, streaming analysis, compact event encodings and deduplication of repeated trace metadata; preserve complete original evidence, integrity and reproducibility
  - **Acceptance:** storage/ tooling prototype + measured size/lookup improvement or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.126.8 (P1; [ ] todo)** Adopt the architectural doctrine and keep 898/898 as the objective. Never compute twice what can be snapshotted; never solve twice what can be canonicalised; never prove individually what can be generalised; never reconstruct what can be incrementally extended; never expand what can be represented compactly; never retain what is mathematically dead; never search blindly where an exact obstruction can guide discovery. Fail cheaply, discover efficiently, remember selectively, verify rigorously; integrate memory efficiency with DSFB/transactions/snapshots/canonicalisation/ provenance/adjudication and translate into strict admissions toward 898/898
  - **Acceptance:** tracked progress/integrated measurements/receipt; pushed/ mirrored.
  - **Latest progress:** None recorded in the open item.

## Dependency relationships

### Cross-references from current open items

_No cross-references found in current open items._

### Bridge dependency aggregate (`research/axis-a/bridge-dependencies.json`)

- Tasks recorded: **210**; rows with kept names: **4**; rows with a refusal: **44**.
- Aggregate: accepted_count **166**, refused_count **44**, nonzero_kept_count **4**, distinct_kept_names **278**; accepted kept bytes **563981**, phrases **858**; total bytes **51666338**.

### Construction-record evidence dependencies

- `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`): method `templated`, independently_constructed=false, emitter_reproduces=true, hand_choices=2, evidence files (16): `research/receipts/xcii635-cmadd-emitter.md`, `research/receipts/xcii636-cmadd-coverage.md`, `research/receipts/xcii621-cmadd-kernel.md`, `research/receipts/xcii623-cmadd-preservation-fix.md`, `research/receipts/xcii625-cmadd-tail-init.md`, `research/receipts/xcii633-cmadd-tail-init-close.md`, `research/receipts/xcii634-cmadd-min-case.md`, `research/receipts/xcii636-cmadd-replay.md`, `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/observation.json`, `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed`, `tools/cmadd_tactic_template.ml`, `tools/cmadd_library_check.ml`, `tools/cmadd_m1_library_check.ml`, `src/tools/arith_derive/cmadd.rs`, `src/tools/arith_derive/cmadd_primitives.rs`, `src/tools/arith_derive/structured_answer.rs`.
- `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (9): `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/sealed/reserve2/queries/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.txt`, `.bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o`, `research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT/observation.json`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` (`research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (9): `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/sealed/reserve2/queries/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_deamont_p384.o`, `research/axis-a/observations/x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT/observation.json`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (9): `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/sealed/reserve2/queries/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o`, `research/axis-a/observations/x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT/observation.json`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` (`research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (7): `src/tools/emit.rs`, `research/receipts/xcii667-x86-demont-p384.md`, `research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_demont_p384.o`, `research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT/observation.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (7): `src/tools/emit.rs`, `research/receipts/xcii667-x86-demont-p384.md`, `research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o`, `research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT/observation.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_madd.BIGNUM_MADD_CORRECT` (`research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`): method `hand-guided`, independently_constructed=false, emitter_reproduces=true, hand_choices=1, evidence files (6): `research/receipts/xcii403-madd-closure.md`, `tools/x86_madd_exit.capture.ml`, `research/receipts/xcii401-madd-carrier.md`, `research/receipts/xcii405-madd-emitter.md`, `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json`, `research/receipts/xcii438-emitter-closing.md`.

## Five independent scientific objectives

These five objectives are tracked separately; none implies another (see `research/CLAIMS.md`).

| # | Objective | Question | Primary pointer |
| --- | --- | --- | --- |
| 1 | Coverage | How much of the pinned public functional-correctness corpus is answered and accepted under a named measurement rule? | research/axis-a/coverage-summary.json; research/CLAIMS.md §(i) |
| 2 | Generality | Does the frozen constructor transfer to unseen families, widths, schedules and architectures without per-target fitting? | research/CLAIMS.md §(iv); research/axis-a/construction-exposure.json |
| 3 | Efficiency | What is the proof-checking and evidence-size cost relative to the human reference at matched scope? | README.md Results; research/CLAIMS.md generalisation metrics |
| 4 | Soundness | Is construction connected to a trusted kernel and is the checker's own soundness/refinement established? | research/CLAIMS.md §(ii); T11.104.13 / T11.105.4 |
| 5 | Assurance | Is evidence dependency-closed, independently constructed and bound to current artifacts and disclosure state? | research/axis-a/evidence-dimensions.csv; research/CLAIMS.md §(iii) |

## Review priority ordering

Derived from open `TODO.md` item `T11.105.8`; the same ordering is visible in the current blocker list above.

- **1.** Montgomery multiplication closure — `T11.105.5` (done)
- **2.** obstruction-directed discovery — `T11.105.4` (done)
- **3.** complete variable-length modular reduction — `T11.102.5` (done), `T11.102.9` (done)
- **4.** complete `cmadd` phase composition — `T11.104.11` (done)
- **5.** schedule-independent arithmetic normalisation — `T11.104.7` (done)
- **6.** systematic expansion to 898/898 — `T11.104.14` (done)
- **Parallel:** executable checker soundness/refinement — `T11.104.13` (done)
- **Rule:** No new diagnostic subsystem before existing components compose (T11.102.14).

## Scope statement

This is a documentation and summary revision generated from committed canonical repository sources. It is not a new research result: it runs no kernel proof, adds no accepted task, changes no coverage/evidence/construction metric, and does not modify historical receipts. `research/CLAIMS.md` carries the same derived current-metrics block at its top, while older population statements below it stay explicitly labelled historical and historical receipts are left untouched.
