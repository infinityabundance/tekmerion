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

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.119 — review intake at XCII.761 (attempt-2 recovery, self-containment gate,; T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks); T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19); T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 1993 open items in `TODO.md` (143 in review-intake sections; 29 current P0/P1 blockers in the last four intakes).

### Open items by review intake

| Intake | Open | P0 | P1 | In progress | Blocked | Todo |
| --- | --- | --- | --- | --- | --- | --- |
| T11.87 — Review intake, 2026-12-10 (post-`5698b62`) | 2 | 1 | 1 | 1 | 0 | 1 |
| T11.88 — Review intake, 2026-12-10 (post-`5698b62` “productive evening”) | 3 | 1 | 2 | 0 | 0 | 3 |
| T11.89 — Review intake, 2026-12-11 (post-`a4650a5` and post-`1f2f9ef`) | 1 | 0 | 1 | 1 | 0 | 0 |
| T11.90 — Review intake, 2026-12-11 (post-`76bdf1f`) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.91 — Review intake, 2026-12-12 (post-`a4be32c`) | 7 | 4 | 2 | 1 | 0 | 6 |
| T11.92 — Review intake, 2026-12-12 (post-`88f4d74`, held-out seed) | 4 | 1 | 3 | 1 | 0 | 3 |
| T11.93 — Review intake, 2026-12-12 (post-`5a996c7`, held-out and sealed architecture) | 16 | 9 | 6 | 0 | 0 | 16 |
| T11.94 — Review intake, 2026-12-12 (post-`1ce08bc`, constructor census and answer versioning) | 10 | 6 | 3 | 0 | 0 | 10 |
| T11.95 — Review intake, 2026-12-12 (post-`4af2e68`, Montgomery exposure and evidence binding) | 7 | 3 | 4 | 0 | 0 | 7 |
| T11.96 — Review intake, 2026-12-12 (post-`1608c89`, observation hygiene and coverage gate) | 7 | 3 | 3 | 0 | 0 | 7 |
| T11.97 — Review intake, 2026-12-12/13 (post-`4af2e68` and post-`1608c89`, mathematical transfer and exposure) | 7 | 5 | 2 | 0 | 0 | 7 |
| T11.98 — Review intake, 2026-12-13 (post-`01d182a`, relational arithmetic and the sealed-zero) | 7 | 6 | 1 | 0 | 0 | 7 |
| T11.99 — Review intake, 2026-12-13 (post-`eea8052`, blocking gates and the private corpus) | 1 | 0 | 1 | 0 | 0 | 1 |
| T11.100 — Review intake, 2026-12-13 (post-`255e264`, the certificate finder) | 10 | 4 | 5 | 0 | 0 | 10 |
| T11.101 — Review intake, 2026-12-13/14 (post-`e5b26f4`, disclosure, reserve, parameterisation) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.102 — Review intake, 2026-12-14 (post-`v0.5.2`, XCII.599–602) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.103 — Review intake, 2026-12-14/15 (architecture assessment, public card, reserve anchoring) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.104 — Review intake, 2026-12-14 afternoon (parametric telescope, bridge v2 re-test, red test) | 1 | 0 | 1 | 0 | 0 | 1 |
| T11.105 — Review intake, 2026-12-15 (dashboard, adjudicator wording, obstruction witness, montmul terminal carry) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.108 — Review intake, 2026-12-16 (cmadd fresh-seed result, generality, regression discipline) | 1 | 0 | 1 | 0 | 0 | 1 |
| T11.109 — Review intake, 2026-12-16 (post-0.5.5 assessment and reserve/literature corrections) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.110 — Review intake, 2026-12-16/17 (shape-tested reserve selection, results schema, proof-access enforcement) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.111 — Review intake and release, 2026-12-16/17 (post-XCII.684: 0.5.6 release, prompt reconciliation, next frontier asks) | 2 | 1 | 0 | 0 | 0 | 2 |
| T11.112 — Review intake and OOM prevention, 2026-12-17 (v0.5.6 review, widened operators, scaling, proof-access, HF direct sync) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.113 — Review intake, 2026-12-17 (XCII.700 assessment, OOM editor cause, constant-time scope, API exposure) | 1 | 1 | 0 | 0 | 0 | 1 |
| T11.114 — Review intake, 2026-12-17 (XCII.714 assessment, reserve Population A path, image trust fence, remaining cmadd/anmont/ct asks) | 5 | 0 | 5 | 0 | 0 | 5 |
| T11.115 — XCII.717 review intake, witness-strength v4, AI coprocessor specification | 22 | 13 | 8 | 0 | 0 | 22 |
| T11.119 — review intake at XCII.761 (attempt-2 recovery, self-containment gate, | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks) | 14 | 8 | 6 | 0 | 0 | 14 |
| T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19) | 8 | 7 | 1 | 0 | 0 | 8 |
| T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19) | 7 | 5 | 2 | 0 | 0 | 7 |

### Current P0/P1 blockers (last four review intakes)

#### T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks)

- **T11.120.2 (P0; [ ] todo)** Witness families rather than single witnesses. For each eligible family, write several private implementations using different algorithms — Montgomery multiplication by R², shift-and-fold over the special form, and interleaved reduction — and require eligibility to close every variant within a preregistered resource budget
  - **Acceptance:** family variants generated/committed, all run under preregistered budgets, per- variant results and eligibility rule recorded; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.3 (P1; [ ] todo)** Rehearsed-path equals run-path guard. Eliminate the recurring path mismatch (the copied driver `ROOT` resolving to `.bench/`): add absolute/canonical path resolution and a preflight assertion/test that the rehearsed path and the executed path are identical before launch
  - **Acceptance:** guard/tool test and receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.6 (P0; [ ] todo)** Regenerate the drifted `cmul` dev row under the current contract and re-settle its 100 mutants. Regenerate the private `cmul` dev row (`arm.bignum_cmul_dev_n6`) and its query/object/manifest under the current full-reduction guard contract (`a < p_cmul_dev_n6`), re-run the 100-mutant campaign, then settle every survivor through emission and the kernel with attempt ledgers; update the defect ledger honestly
  - **Acceptance:** regenerated row + 100-mutant results + survivor settlement + tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.7 (P0; [ ] todo)** Automatic dev-row freeze-drift census check. Add a census/check proving the current freeze can re-emit every committed dev row (catching row/engine drift such as the legacy-guard mismatch automatically), with permanent tests and report/`--check`
  - **Acceptance:** tool/check/tests/ report/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.8 (P0; [ ] todo)** Repair the 33 pending self-containment rows (review priority 1). Repair/replace through sanctioned generation/admission tooling (no raw answer/ledger edits; exact blockers where not yet repairable) so strict admissions can grow back toward 279, while keeping the 33 rows explicitly pending until repaired
  - **Acceptance:** repair plan/tooling/tests, repaired rows or exact blockers, strict headline updated honestly; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.9 (P0; [ ] todo)** Production snapshot trust boundary, provenance closure and dependency-directed invalidation (review priorities 2 & 7; formalizes T11.119.9). Implement `Restore(s,c)=Ok(v) => Valid(v) & Applicable(v,c) & Admissible(v,c)` with private-constructor validated snapshot types and no unchecked deserialization; propagate provenance transitively through every mathematical object (`P(v)=P_local(v) ∪ ⋃ P(u_i)`) including relationships, bounds, certificates, canonicalisation, DSFB, lemmas and snapshots; enforce knowledge-policy admissibility on the full dependency closure while keeping mathematical validity and knowledge admissibility separate; and investigate fine-grained dependency-directed invalidation that preserves unaffected work only when equivalence/dependency conditions are independently established. Move toward the production/Rust boundary where feasible or record the exact blocker
  - **Acceptance:** spec/invariant, implementation/tests, provenance- closure policy checks, invalidation design/prototype or blocker, measured checks/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.119.9` (open)

- **T11.120.10 (P1; [ ] todo)** Certified canonicalisation expansion (review priority 3). Expand certified canonicalisation/admissible structural reuse across additional mathematical forms, with exact certificates and transfer tests
  - **Acceptance:** implemented checked canonicalisation extensions + tests/receipt or precise blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.11 (P1; [ ] todo)** Template replacement programme (review priority 4). For each target template family (Montgomery mul/sqr, almost-Montgomery, P521, P256K1, Karatsuba, MADD/CMADD, carry/exit-frame, modular loops), track four stages — inventory (
  - **Acceptance:** per-family stage ledger, at least one end-to-end general derivation/replacement with provenance and transfer validation or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.12 (P1; [ ] todo)** Mathematical dependency-compression metrics. Publish the metrics alongside 898/898: \`L_math = N_supported_obligations / N_specialised_construction_rules\`, routine-specific proof text, specialised mathematical rules, general certified primitives, obligations per primitive, unfamiliar-implementation success, construction effort per obligation, and strictly admissible coverage, with desired trajectories and honest denominators
  - **Acceptance:** deterministic derived metric tool/report/tests/ docs; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.13 (P0; [ ] todo)** Certified generalisation and integrated bound synthesis (review priorities 5 & 6; extends T11.119.11). Extend exact certified bound synthesis to integer/congruence/nonlinear/inductive reasoning integrated with DSFB, incremental relational constraints, canonicalisation and persistent snapshots; add certified generalisation across families
  - **Acceptance:** checked extensions/tests/receipt or precise blockers per extension; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.119.11` (open)

- **T11.120.14 (P1; [ ] todo)** Integrated DSFB discovery and capability-portfolio execution (review priorities 8 & 9; overlaps T11.119.10/13). Advance integrated DSFB discovery and execute the frozen capability portfolio on admissible development populations, measuring predicted vs observed unlocks
  - **Acceptance:** measured portfolio/discovery results or precise blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.119.10` (open), `T11.119.13` (open)

- **T11.120.15 (P0; [ ] todo)** Adversarial corpus mandatory across every execution path. Make the permanent adversarial corpus a mandatory regression gate for every authoritative release and exercise the same cases across cold, warm, snapshot-restored, canonicalised, parallel and API-mediated execution paths; an invalid result must not be accepted because it enters through a different path
  - **Acceptance:** path-matrix tests/tool/report + release/issuance hook and receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.120.16 (P0; [ ] todo)** Keep executable Rust–Lean refinement (G3), verdict integrity and independent evaluation continuously advanced (continuous foundation; overlaps T11.119.14/15). Close concrete refinement obligations for new arithmetic/acceptance paths, keep verdict integrity gates current, and pursue independent sealed validation only after private production-path reachability/rehearsal; record concrete
  - **Acceptance:** refinement obligations/progress, verdict-integrity evidence, preregistered independent evaluation or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.119.14` (open), `T11.119.15` (open)

- **T11.120.17 (P1; [ ] todo)** Combined six-component unfamiliar-population demo. Demonstrate snapshots, canonicalisation, generalisation, DSFB, provenance enforcement and permanent adversarial tests together on a substantial unfamiliar mathematical population, reporting honest negative results and ablations
  - **Acceptance:** preregistered protocol + measured integrated demo or precise blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

#### T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19)

- **T11.121.1 (P0; [ ] todo)** Resource-corrected continuation for attempt-2 pinned proof (separate preregistered investigation). Preserve the original XCII.773 experiment and evidence untouched; reopen as a separately preregistered resource-corrected continuation seeking an authoritative kernel verdict on the exact frozen engine, answer `7ea3fd16…`, theorem statement, artifact, admissible dependencies and sealed knowledge restrictions. Include all ten review requirements: preserve every frozen input byte-for-byte; investigate `RLIMIT_AS` vs OCaml heap/virtual address-space vs physical RSS/cgroup enforcement; remove unnecessary virtual-address restrictions and use cgroup v2 physical-memory enforcement with sufficient host headroom; provision a sufficiently large execution environment (preferably 128 GiB RAM or more, e.g. a rented 256+ GiB machine if available and authorized — otherwise record the exact hardware/credential blocker honestly); record RSS, PSS, virtual memory, cgroup memory, allocation rates, GC statistics, elapsed time and termination causes; avoid arbitrary ceilings that prevent adjudication; do not modify proof/constructor/assumptions/knowledge to obtain success; execute the preserved proof for a verdict; preserve all original and continuation evidence and report the continuation separately without retroactively changing the original result or misclassifying independence; if resources still exhaust, identify the actual
  - **Acceptance:** stamped continuation preregistration, environment/credentials audit and provisioning result or exact blocker, witness check, preserved-proof execution, measurement/verdict or honest resource-limit continuation report; pushed/mirrored. **Partial / blocked (XCII.775):** OTS-anchored continuation preregistration created at `research/sealed/reserve3/attempt2/reexecution/continuation/` (prereg `16252b04…`, `.ots` `af4347cb…`, 200G cgroup-only plan, defaults then optional lower `o`, 6h timeout, 1s RSS/PSS/virtual/GC/per-phase, witness first) but NOT executed: audit found host total **125.45 GiB** (available ~65G), below the 128 GiB minimum and far below 200G cap/600G 3× headroom; provider CLIs (`aws`, `gcloud`, `az`, `hcloud`, `doctl`, `terraform`, etc.) and credentials are absent. No rental/purchase was made. **Blocker:** an authorized >=128 GiB (preferably 256+ GiB with headroom) host plus credentials/authorization is required before the continuation can run.
  - **Latest progress:** None recorded in the open item.

- **T11.121.3 (P0; [ ] todo)** Diagnose the 22.82 GiB memory blow-up on spent `tomont_p384` as an open development row. Human proofs stay locked. Re-run the pinned answer as a development diagnostic job with per-phase memory accounting (symbolic simulation vs forward-Montgomery bridge arithmetic normalisation vs final justification), heap size (`Gc.quick_stat`/GC stats) per tactic, growing-prefix step location, term sharing with/without sharing, max term depth, retained theorem/state counts, rewriting/allocation rates, RSS/PSS/virtual/cgroup memory and Memprof allocation attribution if available. Record the actual dominant
  - **Acceptance:** instrumented per-phase/prefix report, identified hotspot or exact blocker, remediation plan, tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.121.4 (P0; [ ] todo)** Bounded-live-state proof construction programme. Investigate and implement the leading memory-efficiency mechanisms with evidence: hash-consed immutable mathematical DAGs (with certified correspondence), representation-amplification measurement `A_i = memory_after/memory_before` at boundaries, proof liveness `last(v)` and peak live state `M_peak = max_t sum_{v in L(t)} size(v)`, memory-aware topological scheduling, discarding dead assumptions/intermediate state, named large numerals, linear-combination certificates instead of general arithmetic decision procedures, reference-counted/arena lifetimes, bounded proof-state retention, streaming certificate checking, compositional proof segmentation and native exact certificates. Establish the 2×/10×/50×/100× peak-memory targets with honest measured
  - **Acceptance:** measured mechanism analysis, prototype/implementation/tests/report and remediation plan or precise blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.121.5 (P0; [ ] todo)** Admissible memory-scaling development population and witness families. Do not use the spent protected target for iterative optimisation; build an admissible development population of increasingly difficult arithmetic implementations and measure peak-memory scaling versus instruction count, limb width, expression expansion, relationship count and dependencies. Implement witness families with several algorithms (Montgomery multiplication by R², shift-and-fold over the special form, interleaved reduction); require closing every variant within a preregistered resource budget, use the family to validate generic constructor fixes, then test untouched reserve ids `arm.bignum_tomont_p521` and `x86.bignum_tomont_p384` with a preregistered memory budget
  - **Acceptance:** population/variants + measured scaling + generic fix validation + reserve prereg/result or exact blockers; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.121.6 (P0; [ ] todo)** Permanent semantic compatibility census for every committed development row (extends T11.120.7). For every engine revision and committed dev row establish: constructible under its original specification, reproducible under its original engine, compatible with the current engine, independently checkable, and eligible for evidence reuse, with automatic drift detection and exact per-row reasons
  - **Acceptance:** deterministic tool/check/tests/report/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.120.7` (open)

- **T11.121.7 (P1; [ ] todo)** Expand the concrete semantic model beyond 6/48 sampled rows. Extend the instruction/concrete model to support more ARM/x86 mnemonics and memory forms so mutation testing and DSFB candidate falsification gain leverage; keep unsupported rows explicit and honest
  - **Acceptance:** supported-set expansion, score table/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.121.8 (P0; [ ] todo)** Production snapshot integration as a research objective. The prototype restore/cold ratio (~0.99) demonstrates no speedup yet and no HOL kernel-state serialization; integrate production snapshots with real mathematical-state reuse and measure honestly (cross-ref T11.119.9 / T11.120.9)
  - **Acceptance:** production integration/prototype with measured restore/cold and HOL serialization blocker/result or exact blocker; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.119.9` (open), `T11.120.9` (open)

- **T11.121.9 (P0; [ ] todo)** Updated priority order and continuous foundations. Track the revised order explicitly: 1 production snapshots, 2 certified canonicalisation, 3 bounded-live-state construction, 4 repair 33 pending rows, 5 certified generalisation, 6 integrated bound synthesis, 7 dependency-directed invalidation, 8 DSFB production integration, 9 capability-portfolio execution; G3 executable refinement and independent adjudication remain continuous
  - **Acceptance:** each direction has a tracked task, evidence or named blocker; get the mathematical verdict first and optimise memory afterwards; never confuse resource failure with mathematical failure.
  - **Latest progress:** None recorded in the open item.

#### T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19)

- **T11.122.1 (P0; [ ] todo)** Replace the arbitrary 3× guard with a justified exclusive-host safe-budget policy. Investigate whether 3× duplicates correctly enforced cgroup v2 accounting; build an evidence-based model using explicit host safety reservations, aggregate in-cgroup accounting, memory pressure and fail-closed containment; do not weaken actual host safety. Add a decision record for an exclusive-host mode that checks before launch: single heavy-session lock held, no other heavy processes, exclusive intent, swap off, host memory available >= cap + margin. Establish the maximum safe execution budget on the existing host (target up to ~100G if safely available), never requiring a 3× cap when cgroup + explicit reservation is validated. Identify and close the 55–60 GB host memory holder (e.g. prior editor incident XCII.698) or report the exact nonshareable holder; no hardware purchase as substitute
  - **Acceptance:** policy/decision, validator/ preflight code+tests, measured max safe budget and host audit; receipt/ pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.122.2 (P0; [ ] todo)** Per-phase mathematical memory diagnosis and memory ledger on admissible development `tomont_p384` obligations. Establish the actual memory
  - **Acceptance:** instrumented report identifying exact hotspot/
  - **Latest progress:** mechanism or honest blocker, memory ledger/metrics tool+tests, remediation plan; pushed/mirrored.

- **T11.122.3 (P0; [ ] todo)** Bounded-live-state and representation-efficiency programme with 2×/10×/50×/100× targets. Implement/demonstrate asymptotic reductions without weakening correctness/sealed integrity/adjudication: hash-consed immutable mathematical DAGs, certified canonicalisation, sparse exact arithmetic, mathematical liveness `last(v)`/peak live-state and dependency-aware reclamation, phase-scoped allocation, bounded proof-state retention, streaming certificate checking, compositional proof segmentation, compact native Rust certificates, elimination of repeated symbolic expansion and memory-aware execution scheduling; ensure improvements survive the whole Rust-to-HOL pipeline and do not merely relocate amplification. Measure 2×/10×/50×/100× peak-memory targets on matched equivalent obligations with honest negative results. Deeply research term sharing/proof compression/ certifying algorithms/graph pebbling/compiler liveness/memory-aware scheduling/OCaml runtime in local receipts and public literature with verified citations
  - **Acceptance:** per-mechanism implementation/prototype or measured defect, matched baselines/regression gates, literature note, tests/ receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.122.4 (P0; [ ] todo)** Resource-corrected continuation within the existing-host safe budget. Replace the external-hardware prerequisite: use the justified exclusive-host safe cap (up to ~100G if validated) on the existing machine with cgroup-only enforcement, swap off, witness-first, frozen proof/engine/ knowledge unchanged, separately preregistered and OTS-anchored; preserve the original XCII.773 outcome. If diagnosis shows the pinned answer levels off below ~100G, execute the attempt-2 exclusive-host re-execution as well. If it still exhausts, record the exact
  - **Acceptance:** revised locally feasible prereg/OTS, execution result/verdict or honest resource-limit, separate classification; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.122.5 (P1; [ ] todo)** Housekeeping: upgrade the 7 pending OTS timestamps and run the fresh full test suite before calling batches final. Run `.bench/ots-venv/bin/ots upgrade` on the 7 pending anchors (record actual outcomes; pending/non-confirmed claims remain honest), and run full Rust + Python discovery + derived checks fresh with actual outputs in the receipt
  - **Acceptance:** OTS upgrade logs/status, fresh full test outputs; pushed/ mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.122.6 (P0; [ ] todo)** Remove hardware procurement as an execution blocker. Reopen T11.121.1 from hardware-
  - **Acceptance:** revised decision/prereg/continuation plan tied to T11.122.1–.4; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.121.1` (open), `T11.122.1` (open)

- **T11.122.7 (P1; [ ] todo)** Provenance/third-headline follow-through. Keep the third headline (1/898 post-lock clean-provenance self-contained) separate and grow it via clean constructions; no change to the 279 historical / 246 strict headline without sanctioned repair
  - **Acceptance:** tracked in dashboard/receipts; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

## Dependency relationships

### Cross-references from current open items

| Source item | Referenced item | Referenced status in TODO |
| --- | --- | --- |
| `T11.120.9` | `T11.119.9` | open |
| `T11.120.13` | `T11.119.11` | open |
| `T11.120.14` | `T11.119.10` | open |
| `T11.120.14` | `T11.119.13` | open |
| `T11.120.16` | `T11.119.14` | open |
| `T11.120.16` | `T11.119.15` | open |
| `T11.121.6` | `T11.120.7` | open |
| `T11.121.8` | `T11.119.9` | open |
| `T11.121.8` | `T11.120.9` | open |
| `T11.122.6` | `T11.121.1` | open |
| `T11.122.6` | `T11.122.1` | open |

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
