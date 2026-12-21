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

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.129 — AI consumer capabilities and service-contract extensions (review intake 2026-12-20); T11.131 — Rust port of all Python tooling (review intake 2026-12-20); T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21); T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 2074 open items in `TODO.md` (220 in review-intake sections; 26 current P0/P1 blockers in the last four intakes).

### Open items by review intake

| Intake | Open | P0 | P1 | In progress | Blocked | Todo |
| --- | --- | --- | --- | --- | --- | --- |
| T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks) | 14 | 8 | 6 | 0 | 0 | 14 |
| T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19) | 7 | 6 | 1 | 0 | 0 | 7 |
| T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19) | 5 | 3 | 2 | 0 | 0 | 5 |
| T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19) | 15 | 15 | 0 | 0 | 0 | 15 |
| T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19) | 11 | 9 | 2 | 0 | 0 | 11 |
| T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19) | 6 | 6 | 0 | 0 | 0 | 6 |
| T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.127 — Carry-chain elimination, discovered construction level, theory exploration and evidence-driven search (review intake 2026-12-20) | 14 | 11 | 3 | 0 | 0 | 14 |
| T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20) | 8 | 8 | 0 | 0 | 0 | 8 |
| T11.129 — AI consumer capabilities and service-contract extensions (review intake 2026-12-20) | 9 | 7 | 2 | 0 | 0 | 9 |
| T11.131 — Rust port of all Python tooling (review intake 2026-12-20) | 2 | 2 | 0 | 1 | 0 | 1 |
| T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21) | 1 | 0 | 1 | 1 | 0 | 0 |
| T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21) | 14 | 11 | 3 | 0 | 0 | 14 |

### Current P0/P1 blockers (last four review intakes)

#### T11.129 — AI consumer capabilities and service-contract extensions (review intake 2026-12-20)

- **T11.129.1 (P0; [ ] todo)** Proof-carrying answers. Verify individual mathematical claims in an answer, attach compact resolvable evidence references, emit an assurance manifest distinguishing established/conditional/empirical/ unresolved, bind answer spans to formal propositions, and detect when edits invalidate bindings
  - **Acceptance:** API/schema/prototype/tests + measured verification or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.2 (P0; [ ] todo)** Certified counterfactual reasoning. Answer what changes if an assumption is removed, a parameter changes, a relationship is false, or under what conditions the opposite holds; represent alternative worlds and reuse unchanged verified relationships through snapshots and transactions rather than re-exploring each world
  - **Acceptance:** prototype/ semantics/tests + measured reuse or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.3 (P0; [ ] todo)** Verifiable reasoning checkpoints. Accept incomplete derivations with explicit holes, report which steps are sound and which depend on unresolved steps, emit minimal repair obligations Γ⊢P2⇒P3, use DSFB to propose bridging relationships, and support dependency-aware batch checking where independent downstream branches remain usable
  - **Acceptance:** prototype/schema/tests + measured step reuse or exact blocker; pushed/ mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.4 (P0; [ ] todo)** Mathematical context compression for external AI. Produce compact checkpoints lossless with respect to declared mathematical state (verified theorem refs, dependency frontier, open obligations, assumptions) that an external model can retrieve to resume without reconstructing established mathematics; support cross-conversation/model/ agent use subject to permissions and knowledge policy; measure tokens saved, retrieval accuracy (<100 ms target), mathematical fidelity and avoided recomputation
  - **Acceptance:** format/API/prototype/tests + measured metrics or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.5 (P0; [ ] todo)** Strongest certified answer available. When Γ⊢P cannot be established, search for useful nearby results: Γ∧A'⊢P (strongest minimal additional assumptions) and Γ⊢P' (useful weaker conclusions), rank by strength/assumptions/relevance, and never claim global optimality unless proved
  - **Acceptance:** contract/prototype/tests + measured negotiation or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.6 (P0; [ ] todo)** Semantic ambiguity resolution. Given underspecified natural-language mathematics/software requirements, produce candidate formal interpretations, find concrete discriminating inputs (e.g. -7 divided by 3: truncation -2 vs floor -3), and ask the smallest necessary question instead of silently selecting semantics
  - **Acceptance:** prototype/schema/tests + worked examples or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.7 (P1; [ ] todo)** Mathematical value-of-information query planning. Rank unresolved obligations by expected unlock value/cost across the reasoning graph (heuristic V(q)=sum_i w_i Pr(q unlocks O_i)/ExpectedCost(q)); plan cross-task user-facing queries and keep predicted unlocks explicitly separate from certified dependency implications
  - **Acceptance:** planner/prototype/ tests + measured ranking or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.8 (P1; [ ] todo)** Multi-agent mathematical reconciliation. Given independently generated derivations from multiple agents, establish logical equivalence, genuine contradiction, assumption differences, combinability, and unresolved obligations distinguishing conclusions through formal reconciliation rather than linguistic consensus
  - **Acceptance:** prototype/ protocol/tests + worked reconciliation or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.129.9 (P0; [ ] todo)** Six-operation contract integration and latency targets. Map the extensions onto reason/check/discover/generalize/retrieve/inspect and measure actual against aspirational targets: retrieve known fact <50 ms, cached evidence applicability <50 ms, simple exact arithmetic verification <100 ms, small derivation <500 ms, common counterexample <1 s, context checkpoint retrieval <100 ms, default compact response <500 tokens, zero invalid proof acceptance
  - **Acceptance:** contract/benchmark/report/tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.131 — Rust port of all Python tooling (review intake 2026-12-20)

- **T11.131.8 (P0; [~] in-progress)** Port Python tests and remove Python runtime/tooling. Port Python test suites (`tests/*.py`, `dev/test_*.py` etc.) to Rust tests or retired where superseded by Rust parity tests; convert shell hooks/scripts that invoke Python to Rust binaries; then delete Python modules only after a dependency scan proves no live callers; add a lint/CI gate refusing new `.py` files and Python invocations in production scripts
  - **Acceptance:** zero production Python runtime dependencies + passing Rust tests + deletion ledger/receipt; pushed/mirrored. *Progress (8a, receipt `research/receipts/t11_131_8a-hooks-migration-test-port.md`):* live hooks/scripts migrated to native Rust + `tools/run_native.sh`; native `python_runtime_gate` (16 exact inline-Python exceptions) and `script_support`; 15 Python test files ported to 103 Rust tests; inventory `237 ported / 85 pending`; remaining: 85 Python tests, 11 Rust tests still spawning `python3`, 16 inline-Python exceptions, then deletion ledger and final `.py` removal. *Progress (8b, receipt `research/receipts/t11_131_8b-python-test-batch.md`):* second batch of 15 Python test files ported to 85 native Rust tests in `tests/t11_131_8b_python_test_batch.rs`; fixed `arith_boundary` `find_mod_decls` to accept restricted visibility (`pub(crate) mod`); inventory `252 ported / 70 pending`; remaining: 70 Python tests, 11 Rust tests still spawning `python3`, 16 inline-Python exceptions, deletion ledger and final `.py` removal. *Progress (8c, receipt `research/receipts/t11_131_8c-python-test-batch.md`):* third batch of 15 Python test files ported to 135 native Rust tests in `tests/t11_131_8c_python_test_batch.rs`; inventory `267 ported / 55 pending`; remaining: 55 Python tests, 11 Rust tests still spawning `python3`, 16 inline-Python exceptions, deletion ledger and final `.py` removal.
  - **Latest progress:** *Progress (8c, receipt `research/receipts/t11_131_8c-python-test-batch.md`):* third batch of 15 Python test files ported to 135 native Rust tests in `tests/t11_131_8c_python_test_batch.rs`; inventory `267 ported / 55 pending`; remaining: 55 Python tests, 11 Rust tests still spawning `python3`, 16 inline-Python exceptions, deletion ledger and final `.py` removal.

- **T11.131.9 (P0; [ ] todo)** Port verification and regression gates. For each ported subsystem compare Rust vs Python outputs byte-for-byte on fixtures (generated while Python still exists), preserve deterministic ordering, refusal classes and exit codes; benchmark parity; run full Rust test suite with `tools/cap.sh` and offline cargo settings
  - **Acceptance:** parity matrix/ benchmarks/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21)

- **T11.132.9 (P1; [~] in-progress)** Convert consolidation leverage into formal soundness and coverage
  - **Acceptance:** updated priority plan + measured coverage/soundness progress or exact blockers; pushed/mirrored. *Progress:* consolidation items T11.132.1-8 are complete and archived in `research/todo-archive/T11.132.md`; frozen Python gate oracles and the 47-case replay harness are committed, Python-independent clean-environment gates pass, acceptance/retirement matrix and consolidated benchmark are recorded, and the idiomatic Rust audit applied targeted safe fixes. Current measured baseline is unchanged by consolidation: accepted 279/898, strict self-contained 246, clean-provenance 1 (committed `research/DASHBOARD.md`). Next priority order: T11.127.1 branch-53/root carry-chain elimination toward a development `tomont_p384` kernel-checked verdict; T11.127.2-3 proof-tree tracking and construction-boundary decision; T11.127.6 measurable-progress search; T11.127.8 domain-aware DSFB obstruction classification; T11.127.13 coverage leverage/production integration. Exact active blockers: 55 pending Python test files, 11 existing Rust tests still spawning `python3`, 16 inline-Python exceptions (T11.131.8), and unresolved branch-19 binary atoms exceeding the split limit of 4 (T11.127.1).
  - **Latest progress:** *Progress:* consolidation items T11.132.1-8 are complete and archived in `research/todo-archive/T11.132.md`; frozen Python gate oracles and the 47-case replay harness are committed, Python-independent clean-environment gates pass, acceptance/retirement matrix and consolidated benchmark are recorded, and the idiomatic Rust audit applied targeted safe fixes. Current measured baseline is unchanged by consolidation: accepted 279/898, strict self-contained 246, clean-provenance 1 (committed `research/DASHBOARD.md`). Next priority order: T11.127.1 branch-53/root carry-chain elimination toward a development `tomont_p384` kernel-checked verdict; T11.127.2-3 proof-tree tracking and construction-boundary decision; T11.127.6 measurable-progress search; T11.127.8 domain-aware DSFB obstruction classification; T11.127.13 coverage leverage/production integration. Exact active blockers: 55 pending Py...
  - **References:** `T11.126` (not found), `T11.127` (not found), `T11.127.1` (open), `T11.127.13` (open), `T11.127.2` (open), `T11.127.6` (open), `T11.127.8` (open), `T11.131.8` (open), `T11.132` (not found), `T11.132.1` (done)

#### T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21)

- **T11.134.1 (P0; [ ] todo)** Label reused verdicts and make reuse a distinct outcome class. A reused result must carry `reused_from: <run_id>` everywhere it appears (completion report JSON/NDJSON/human, run meta/result/journal events, diagnostics/explanations, schemas) and use a distinct outcome class (never simply `verified`); update `tekmerion.outcome-taxonomy` and all renderers
  - **Acceptance:** schemas/rendering/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.2 (P0; [ ] todo)** Refuse reused verdicts at admission, sealed captures, reserve runs and the official census. These paths must always replay through the kernel and refuse any reused verdict/result marker fail-closed; add a shared rejection helper, wire every ingestion point, and test each path refuses reused evidence while accepting fresh checked evidence
  - **Acceptance:** refusal guards/tests/call-site audit/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.3 (P0; [ ] todo)** Bind reuse fingerprint to actual checker identity. Include checker binary sha256, image freeze digest and kernel-state fingerprint (not version labels) in the request/evidence fingerprint; a rebuilt/modified checker, changed freeze or changed kernel state must invalidate reuse. Record honest unavailable values rather than skipping the binding
  - **Acceptance:** fingerprint/schema/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.4 (P0; [ ] todo)** Separate execution identity from mathematical evidence identity. Changing rendering/presentation/output preferences must not invalidate mathematical evidence; changing instruction semantics, theorem assumptions, dependencies, verification policy or checker identity must. Test the full matrix and ensure reused reports disclose the equivalence decision
  - **Acceptance:** identity tests/matrix/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.5 (P0; [ ] todo)** Receipt lint catches a receipt disagreeing with its own commit. Add a receipt-lint rule for claims that changes are uncommitted when the receipt is committed (and similar self-contradicting commit/push statements), with tests and corrections/errata for flagged receipts
  - **Acceptance:** lint rule/tests/receipt corrections + receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.6 (P0; [ ] todo)** Resolve the pre-existing failing observability test. Make the existing `t11_130_observability` doctor/memory assertion green without weakening memory policy thresholds or hiding warnings; clarify warning-vs-failure exit semantics if needed and record the measured host condition
  - **Acceptance:** test green under cap/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.7 (P0; [ ] todo)** Adversarial reuse and invalidation testing. Test tampered receipt/journal, forged/corrupt source evidence, changed input, assumptions, dependencies, policy, checker binary, freeze digest, kernel state, equivalent-running requests, stale/incomplete source runs, and refusal to reuse failed/partial runs
  - **Acceptance:** adversarial test suite/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.8 (P0; [ ] todo)** Crash-consistent flight recorder hardening. Enforce bounded storage/configurable retention, crash-consistent event/journal persistence, stable event identities and incremental retrieval, explicit incomplete-journal detection, reconstructable execution summaries, and strict separation of observational events from authoritative mathematical evidence (an event success never substitutes for verified evidence)
  - **Acceptance:** implementation/tests/fault-injection/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.9 (P0; [ ] todo)** Schema compatibility guarantees and evolution policy. Treat versioned schemas as public contracts: explicit version/evolution policy, permanent conformance tests, additive-minor/breaking-major rules, documented required fields and compatibility checks in CI/tests
  - **Acceptance:** policy/conformance tests/checker/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.10 (P0; [ ] todo)** End-to-end execution lifecycle tests. Cover discover -> plan -> execute/detach -> incremental events/wait -> inspect/explain -> reuse -> invalidation -> cancel/resume -> evidence export/offline check as one bounded lifecycle suite on real committed fixtures, ensuring no duplicate payloads and committed evidence survives interruption
  - **Acceptance:** lifecycle tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.11 (P1; [ ] todo)** Critical-path-aware ETA and historical resource forecasting. Combine critical-path dependency durations, historical phase durations, available parallelism and uncertainty to forecast duration/peak memory, identify the dominant remaining dependency, explain why ETA changed and calibrate on held-out runs including interrupted/resource-exhausted outcomes
  - **Acceptance:** estimator/schema/tests/calibration receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.12 (P1; [ ] todo)** Agent usability benchmark with fresh-agent scenarios. Measure discovery (one invocation), failure understanding (one structured diagnostic), incremental event retrieval (no duplicate payloads), equivalent verification reuse, option-change invalidation, blocking-dependency lookup, interruption recovery and offline evidence validation; report tool calls, output bytes, unnecessary recomputations, elapsed time and incorrect agent decisions
  - **Acceptance:** benchmark harness/results/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.13 (P1; [ ] todo)** Acceptance audit of the existing CLI priority list. Check, rather than blindly expand: token-efficient field selection, contextual recovery commands, measured CLI overhead, optional interactive inspector (P2 deferred decision), and composition of existing flight recorder/reuse/critical-path features. Record pass/gap with measurements and no new subsystem unless genuinely required
  - **Acceptance:** audit matrix + targeted fixes/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.134.14 (P0; [ ] todo)** Run the tomont_p384 branch-53 experiment with the obstruction explainer first. Point `tekmerion explain`/obstruction diagnostics at branch 53's committed dump (`branch19_dump.txt`/ `run11_dump.txt` or the current branch-53 artefact), classify the 12 residual `bitval` atoms and carry chain, compute exact linear combinations cancelling carry columns, and check whether the explainer proposes the row combination that cancels the carries and select flag. Then execute the T11.127.1 experiment offline before first outer split, wire general binary-atom elimination before splitting if successful, remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3` chain code, validate add/sub fixture chains of length 2-9 plus private witness family, and run development `tomont_p384` under `tools/cap.sh` with one proof build at a time; report actual kernel verdict or exact blocker
  - **Acceptance:** explainer evidence + offline basis/ rows + general implementation/tests + dev verdict or exact blocker + measurement/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.127.1` (open)

## Dependency relationships

### Cross-references from current open items

| Source item | Referenced item | Referenced status in TODO |
| --- | --- | --- |
| `T11.132.9` | `T11.126` | not found |
| `T11.132.9` | `T11.127` | not found |
| `T11.132.9` | `T11.127.1` | open |
| `T11.132.9` | `T11.127.13` | open |
| `T11.132.9` | `T11.127.2` | open |
| `T11.132.9` | `T11.127.6` | open |
| `T11.132.9` | `T11.127.8` | open |
| `T11.132.9` | `T11.131.8` | open |
| `T11.132.9` | `T11.132` | not found |
| `T11.132.9` | `T11.132.1` | done |
| `T11.134.14` | `T11.127.1` | open |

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
