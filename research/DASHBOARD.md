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

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.127 — Carry-chain elimination, discovered construction level, theory exploration and evidence-driven search (review intake 2026-12-20); T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20); T11.129 — AI consumer capabilities and service-contract extensions (review intake 2026-12-20); T11.130 — CLI experience and execution observability (review intake 2026-12-20). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 2065 open items in `TODO.md` (215 in review-intake sections; 43 current P0/P1 blockers in the last four intakes).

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
| T11.130 — CLI experience and execution observability (review intake 2026-12-20) | 12 | 11 | 1 | 0 | 0 | 12 |

### Current P0/P1 blockers (last four review intakes)

#### T11.127 — Carry-chain elimination, discovered construction level, theory exploration and evidence-driven search (review intake 2026-12-20)

- **T11.127.1 (P0; [ ] todo)** Branch-53/root carry-chain elimination experiment. Step 0: dump and classify branch 53's 12 residual `bitval` atoms from `branch19_dump.txt`/`run11_dump.txt` (`rows_acc`/`tbl_ref`): record defining instruction (`adds`/`adcs`, `subs`/`sbcs`, `cmp`, `csel`/`cset`, mask) and uses; link each carry-out to next carry-in; test the expectation of one/two 6-limb chains plus a select flag. Step 1: restrict rows to the 12 carry columns, compute an integer basis of the left null space (exact Hermite/Smith normal form), apply combinations that cancel carry columns, count remaining atoms, round combined rows. Do this offline first using the `check53leaves.py`/`dfs53.py` pattern and test at the root before the first outer split. If 12 atoms drop to 2 or fewer, wire a general "eliminate binary atoms by linear algebra before splitting" step into the bridge, with certificate replay of the found multipliers. Remove `FWD_WC_TEL_2`, `FWD_WC_TEL_3` and any chain-specific code; no target, modulus, literal, or atom-name special case; keep `fwd_split_limit=4` and fail-closed refusal. Validate selftest fixtures for add/sub chains of length 2–9 with/without final select, private witness family, then development `tomont_p384`; aim for binary atoms per branch <=2, far fewer outer branches, kernel-checked verdict in minutes at ~1 GiB or less
  - **Acceptance:** offline+production implementation/tests + dev verdict or exact blocker + measurement/gate/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.2 (P0; [ ] todo)** Track the proof tree, not only closed branches. Extend `tools/doctrine_
  - **Acceptance:** tracked metrics/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.3 (P0; [ ] todo)** Declared construction-boundary decision record. Write a decision record distinguishing allowed written-once knowledge (kernel, instruction semantics, primitive inference rules, general algorithms with no domain content: exact linear algebra, LP, integer rounding, unification/anti-unification, induction schema, search) from disallowed human-supplied knowledge (family-specific strategies/templates, particular-operation lemmas shaped by a known proof). Freeze the primitive set; require every capability beyond it to carry a discovery log; define a "discovered" construction level. Record the forward-Montgomery bridge's hand-written lines and telescoping advice as the wrong side of this line and plan removal of chain-specific code
  - **Acceptance:** decision + boundary schema/check/tests + receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.4 (P0; [ ] todo)** Theory exploration and library learning. Collect the system's own successful certificates across instances (chains of length 2..9 from self-generated programs), anti-unify their shared shape (e.g. power-of-2^64 weighting and cancelled intermediate atoms) into a conjecture, prove the conjecture using the generic induction schema, file lemmas with a discovery log, and use library lemmas as first-class steps in later searches. Compare against QuickSpec/Hipster, DreamCoder and LEGO-Prover with actual cited sources; keep sealed provenance and no human-proof leakage
  - **Acceptance:** prototype/library/schema/tests + measured lemma reuse or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.5 (P0; [ ] todo)** System-generated corpus independent of human routines. Generate programs from the instruction grammar (random adds/subs with carries, selects, masks, shifts, compositions), derive each spec from the exact arithmetic oracle rather than human judgement, keep generated and private corpora separate, and raise difficulty as capability improves
  - **Acceptance:** generator/corpus/provenance ledger/tests + measurements; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.6 (P0; [ ] todo)** Measurable-
  - **Acceptance:** search prototype/metrics/tests + measured results or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.7 (P0; [ ] todo)** Generic conditional-select and binary-product handling. Prove once by induction on n a limb-wise select lemma (select by flag b over n limbs gives val R = if b then X else D); split only on chain-out/select flags (at most 4, within `fwd_split_limit`); linearise a product b*v exactly with z >= 0, z <= v, z <= (2^64-1)*b, z >= v - (2^64-1)*(1-b). Add a chain-compression pass to `fwd_linearise_decoded` that builds the carry dataflow graph, finds maximal carry/borrow chains, replaces each with a telescope instance of its length, replaces recognised limb selects with the select lemma, allows splits only on remaining chain-out/select flags, and refuses beyond 4
  - **Acceptance:** generic implementation/tests/measurements or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.8 (P0; [ ] todo)** Domain-aware DSFB obstruction classification. Classify residual obstructions by the mathematical information needed to eliminate them: linear underdetermination, range ambiguity, binary ambiguity, integer ambiguity, modular ambiguity, quotient ambiguity, nonlinear ambiguity, iterative ambiguity, conditional ambiguity; map each class to candidate resolution and let residuals guide both search and calculus choice. Integrate with DSFB/defeater ledgers and separate rational obstructions from true domain obstructions
  - **Acceptance:** classifier/ledger integration/tests + measured discovery or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.9 (P0; [ ] todo)** Unified certified constraint-propagation engine. Propagate newly established facts incrementally to a fixed point or exact obstruction across binary, integer/divisibility, interval, affine, modular, polynomial, quotient and conditional domains; every propagated fact carries a compact independently checkable derivation; eliminate determined variables before expensive analysis and integrate with DSFB
  - **Acceptance:** generic propagation/calculus/tests + measured reduction or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.10 (P0; [ ] todo)** Mathematical liveness as an invariant and memory-aware schedule. Distinguish foundational immutable state, established task state, speculative state and replay frontier; define live dependency frontier L_pi(t) and peak live state M_pi = max_t sum_{v in L_pi(t)} s(v); investigate schedules minimising peak live state while controlling recomputation and preserving dependency order; connect to graph pebbling and register allocation; demonstrate lifetime properties with repeated tests
  - **Acceptance:** liveness/scheduler prototype/report/tests or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.11 (P1; [ ] todo)** Permanent computational amplification metrics. Track structural (total/unique nodes), allocation (allocated/peak live), replay (checker work/certificate operations), representation (kernel size/ compact IR size), failure retention (post-failure live minus pre-attempt), discovery (candidate work/useful relationships), and certificate amplification (intermediate proof/final evidence); make replay amplification visible and gate regressions
  - **Acceptance:** metrics/report/tests; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.12 (P1; [ ] todo)** Memory-complexity research programme. Build controlled admissible populations independently varying arithmetic width, instruction count, relationship density, coefficient size, dependency depth and speculative construction count; estimate empirical M(n) ≈ a n^k + b growth and reduce growth rate/asymptotics; evaluate 2x/5x/10x/25x/50x/100x ambitions only on completed equivalent workloads (not the incomplete 22.82 GiB run as denominator)
  - **Acceptance:** population/growth measurement/report/ tests + measured result or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.13 (P0; [ ] todo)** Coverage leverage and production integration. Tie every new primitive to the coverage frontier; compute prospective marginal leverage L(c)=Delta accepted/C_engineering on admissible workloads with capability interactions accounted for; document additional required capabilities and translate improvements into strict authoritative admissions toward 898/898
  - **Acceptance:** leverage report + prospective evaluation/tests + admission progress or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.127.14 (P1; [ ] todo)** Separate implementation-isolated from end-to-end architectural comparisons. Extend the measurement gate to distinguish controlled identical-workload/identical-policy implementation comparisons from end-to-end architectural comparisons (same theorem/assurance, different algorithms/certificates/strategies); require physical, managed, mathematical representation, execution, certificate, assurance, provenance and reproducibility dimensions; reject invalid comparisons automatically. Do not require identical intermediate representations where that would block evaluating better algorithms; never compare different theorem semantics
  - **Acceptance:** gate/schema/report/tests; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20)

- **T11.128.1 (P0; [ ] todo)** Formal algebra of mathematical assurance. Formally specify operations on evidence beyond Γ⊢P: reuse, compose, compress without losing mathematical meaning, applicability after change, migrate to another verification foundation, recover after corruption, weaken assumptions, independently reconstruct; give each formal semantics and mechanically established soundness properties; concentrate original research here
  - **Acceptance:** formal specification/soundness proofs or exact blockers + prototype/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.2 (P0; [ ] todo)** Adopt the six timeless architectural laws and seven foundational capabilities. Update doctrine/decision 0031 with: mathematics must outlive implementation; trust must be reconstructable; knowledge must be cumulative; nothing unverified may silently acquire verified
  - **Acceptance:** doctrine/decision/checklist/check/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.3 (P0; [ ] todo)** DSSE, in-toto and SARIF as first-class projections of one canonical evidence model. Implement typed adapters/schemas from canonical proof/assumption/defeater/dependency evidence to authenticated DSSE envelopes, in-toto statements and SARIF findings; preserve one authoritative mathematical state with multiple interoperable representations; ensure deterministic round-trip/lossless projection and no independent reporting subsystems
  - **Acceptance:** canonical model + adapters/schemas/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.4 (P0; [ ] todo)** Tekmerion in-toto predicate namespace. Define and validate predicate types `formal-proof/v1`, `checker-soundness/v1`, `assumption-closure/v1`, `defeater-
  - **Acceptance:** schemas/validators/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.5 (P0; [ ] todo)** Formalised assurance acceptance gate. Require all applicable conditions: cryptographic authenticity/authorised signer; exact artifact digest integrity; independent proof replay; semantic correspondence to the actual artifact; assumption closure; defeater closure; dependency applicability; policy compliance; freshness/non-revocation. Formally verify that no transition lets untrusted, incomplete, conditional or expired evidence become an unconditional assurance verdict; adversarial tests
  - **Acceptance:** formal policy/soundness proof or exact blocker + gate/tests/ receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.6 (P0; [ ] todo)** Extended assurance stack with distinct failure modes. P0: SLSA build provenance, Sigstore/private PKI identity/trust, reproducible builds, Merkle evidence DAG, independent proof replay. P1: SACM, SPDX/ CycloneDX inventories, transparency logs, TUF, RFC3161 timestamps. Enforce each as a policy-participating
  - **Acceptance:** architecture/adapters/policy/tests or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.7 (P0; [ ] todo)** Continuous cryptographic mathematical assurance. On dependency change, issue authenticated invalidation records, identify affected downstream claims, preserve independently unaffected proofs, and issue replacement attestations after successful reverification; demonstrate with a dependency-change simulation and policy gate. Target: Proven, Authenticated, Traceable, Reproducible, Independently verifiable, Continuously applicable
  - **Acceptance:** prototype/simulation/policy/tests/ receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.128.8 (P0; [ ] todo)** Executable checker refinement boundary extended. Extend executable correspondence to `RustAccept(b) => exists c, Decode(b)=c and Valid(c)` covering malformed input, integer promotion, dependency validation, resource exhaustion and verdict serialization; prioritise verified procedures outside the existing trusted kernel; no unverified native computation replacing kernel acceptance and no TCB expansion
  - **Acceptance:** refinement statement/proof or exact blocker + tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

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

#### T11.130 — CLI experience and execution observability (review intake 2026-12-20)

- **T11.130.1 (P0; [ ] todo)** Live execution interface bound to real engine events. Display only authoritative engine events (no artificial
  - **Acceptance:** event model/ renderer/tests + demonstration or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.2 (P0; [ ] todo)** Versioned typed execution event protocol. Implement schema-versioned events (event, run_id, sequence, phase, obligation_id, elapsed_ms,
  - **Acceptance:** protocol/schemas/emitter/tests + replay validation; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.3 (P0; [ ] todo)** Intelligent runtime estimation subsystem. Estimate remaining duration with explicit uncertainty using historical durations, problem structure, dependency graph critical path, construction throughput, cache availability, resource contention, search-space evolution and prior obstruction patterns; persist local execution profiles; support statuses learning/low/moderate/high confidence/indeterminate/unavailable and improve calibration on subsequent runs
  - **Acceptance:** estimator/profiles/tests + measured calibration or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.4 (P0; [ ] todo)** CLI visual language, accessibility and quality of life. Understated braille spinner, completion transitions, live sparklines, collapsible execution trees, obstruction indicators, concurrent worker indicators; terminal-width adaptation, shell autocomplete, contextual help/ examples, TTY detection, clean CI output, NO_COLOR, ASCII fallback, reduced- motion mode, configurable verbosity, typo correction/suggestions, project- local config, named profiles, environment doctor, historical stats, interactive proof-dependency exploration, searchable diagnostics, HTML report export, optional notifications/themes; avoid startup animations, ASCII banners, mandatory dashboards, network telemetry and overhead visual effects
  - **Acceptance:** CLI/renderer/options/tests + terminal/CI transcript; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.5 (P0; [ ] todo)** Authoritative mathematical observability telemetry. Expose only engine-authoritative metrics: obligations discharged, active construction branches, impossible branches eliminated, reusable lemmas discovered, cache hit rate, speculative transactions rolled back, state reclaimed, unresolved obstructions and independent checker verdict; bounded/adaptive event queue with no abandoned-state retention
  - **Acceptance:** telemetry/ bounded-memory tests + measured overhead or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.6 (P0; [ ] todo)** Execution control and resilience. Graceful Ctrl+C at a consistent boundary, checkpoint/resume, pause/inspect safe points, explicit memory/CPU/time budgets, stall detection, automatic diagnostics, detached execution, reattachment, deterministic replay of recorded events, dry-run verification plan/dependencies, cache explanation (reuse/invalidation), run comparison and optional completion notification
  - **Acceptance:** control/ journal/resume/replay prototype/tests + failure-injection tests or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.7 (P0; [ ] todo)** Completion reports with explicit verdict semantics. Concise reports for verified, disproved, unsupported, inconclusive, interrupted, resource-exhausted and internal-error outcomes; failure to construct a proof is never presented as a mathematical disproof; verified report includes obligations, independent checker verdict, unresolved assumptions/defeaters, certificate integrity, evidence persistence, duration, peak memory, cache reuse and receipt hash
  - **Acceptance:** report renderer/ schemas/tests + real/recorded run transcript; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.8 (P0; [ ] todo)** Interactive coverage dashboard and analytics. Provide coverage
  - **Acceptance:** dashboard/CLI/tests + measured lookup or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.9 (P0; [ ] todo)** First-class CLI and agent command surface. Implement commands/flags `verify <target>` with `--format ndjson|json`, `--verbose`, `--quiet`, `--memory-limit`, `--timeout`; `runs list|inspect|resume`; `explain <obstruction-id>`; `capabilities --format json`; `coverage --watch`; `doctor`; shell completion; one event source feeding both human and machine output, correlation IDs and actionable recovery
  - **Acceptance:** CLI/ schema/command tests + example transcripts; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.10 (P0; [ ] todo)** Renderer-independent observability architecture. One authoritative execution event source with multiple presentation layers; core verification must never depend on the terminal renderer, a rendering failure must not invalidate mathematics, and animations must not alter verdicts. Evaluate Rust libraries under dependency policy (`indicatif`, `console`, optional `ratatui`, `crossterm`, `tracing`, `serde`/`serde_json`, `clap`, `miette`, `unicode-width`), defaulting to a polished non-TUI CLI with optional interactive dashboard
  - **Acceptance:** architecture/interface/tests + measured isolation or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.11 (P0; [ ] todo)** Non-negotiable observability acceptance criteria. Verify: instrumented vs uninstrumented produces equivalent mathematical verdicts; bounded telemetry memory/no abandoned-state retention; <1% overhead on representative long workloads verified by benchmark; adaptive refresh 8–12 Hz; authoritative
  - **Acceptance:** test harness/benchmarks/pty/replay/ semantic-equivalence report or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.130.12 (P1; [ ] todo)** Observability implementation phases I–VI. Execute and track: I typed events/lifecycle/resource telemetry/structured output/exit codes; II polished CLI/animations/
  - **Acceptance:** phase-by-phase progress/ tests/measurements/receipt; pushed/mirrored.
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
