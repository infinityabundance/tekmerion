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
| Ledger accepted coverage (Counter 1) | 293 / 898 (32.63%) | `status = official_accepted` in `coverage.csv` (retrospective development acceptance) | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Strict self-containment admission (existing rows) | 260 self-contained accepted + 33 pending repair (293 official accepted rows; 12 distinct unbound identifiers, 37 occurrences; official ledger remains 293/898; strict gate applies to existing rows) | committed per-row strict status; separate strict admission dimension (pending-repair rows cannot pass strict admission; no coverage cell edited) | `research/axis-a/self-containment-admission-status.json`; `research/axis-a/answer-self-containment.json`; `research/axis-a/coverage.csv` |
| Third headline: post-lock clean-provenance self-contained accepted | 1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT) (17 post-lock rows at the exact decision-0002 boundary; 16 excluded for consulted/mixed/unknown provenance; separate from the 293 historical, the 260 strict self-contained + 33 pending repair, and any independent-construction claim; goal metric to grow) | rule `post-lock-clean-provenance-self-contained-accepted`: A row counts for the third headline iff it is official_accepted in research/axis-a/coverage.csv; its committed construction-receipt commit is strictly after the decision-0002 lock commit timestamp (2026-12-16T10:42:19Z, commit 84b59dba7e3a9e0da6092d7e91d288789f340dd4); its origin exposure summary and every origin/template exposure class are exactly post-lock-no-human-proof-recorded (no consulted-proof-derived, mixed, pre-lock-* or unknown-needs-review class; every matched template records human_proof_consulted beginning with 'no'); any committed construction record must record human_proof_consulted beginning with 'no' and must not be unknown (a reserve-spent/public-diagnostic development-exposed label with human_proof_consulted=no is recorded as a caveat, not treated as human-proof consultation); and its answer is strictly self-contained (scanner status self_contained, strict_admission_eligible=true, zero unbound identifiers). Post-lock rows with consulted/mixed/unknown provenance or unbound answers are excluded. | `research/axis-a/clean-provenance-status.json`; `research/axis-a/template-provenance-rows.json`; `research/axis-a/template-provenance.json`; `research/axis-a/self-containment-admission-status.json` |
| Unsupported tasks | 605 | `status = unsupported` rows in `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Recorded official failures / superseded | 0 / 0 | `official_failure` and `superseded` fields | `research/axis-a/coverage-summary.json` |
| Accepted by architecture | ARM 133 / 463; x86 160 / 435 | `by_arch` accepted counts, cross-checked against `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Provenance (accepted rows) | 143 structural / 78 ported / 72 mixed | `provenance` column over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Construction (accepted rows) | 249 generated / 44 transplanted / 0 unrecorded | construction prefix over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Solver split (accepted rows) | 212 solver-free / 81 solver-assisted | `solver` column over accepted rows | `research/axis-a/coverage.csv` |

### Emission census and reproduction

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Emission census rows | 293 | one row per accepted task in `current-emission.csv` | `research/axis-a/current-emission.csv` |
| Current-emission reproduction | matches yes 145 / no 148 | `matches` column; same count as `currently_reproducible` in evidence dimensions | `research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv` |
| Emitter identity by architecture | arm `8f44d98873388e2119bba8eb4032be48994f1fa6ac2e05957fa8d9dd0619acba` (133 rows); x86 `b9b38d612f1ac0d2e81d9568a8ed4ad70b289ae175e1f665970eb320e43ab486` (160 rows) | `emitter_sha256` grouped by task arch prefix | `research/axis-a/current-emission.csv` |
| Emission source identity | compiler_revision `e70b6449fc87e6b83dd3089303feaa595f24ba01`; emitter_source_sha256 `d95ee1ba4c4395cf4e990570e54a83a41416b146c316fcc9b4fb20451960dc5a` | `compiler_revision` and `emitter_source_sha256` columns (single value over all rows) | `research/axis-a/current-emission.csv` |

### Evidence dimensions and completeness

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Evidence-dimension records | 293 | row count of `evidence-dimensions.csv` | `research/axis-a/evidence-dimensions.csv` |
| Evidence admission / closure flags | historically_accepted yes 293; valid_proof yes 293; dependency_closed yes 293; artifact_bound yes 293; statement_bound yes 293; revoked no 293; currently_admissible yes 293 | per-column value counts over all evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Currently reproducible | yes 145 / no 148 / unknown 0 | `currently_reproducible` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Independently constructed | yes 0 / no 65 / unknown 228 | `independently_constructed` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Engine freeze match | yes 17 / no 243 / unknown 33 | `engine_freeze_match` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Evidence-record completeness | 260 / 293 fully complete rows; 33 gap rows; 246 gaps across 17 components | `summary.fully_complete_rows`, `gap_rows`, `gaps`, `components` | `research/axis-a/evidence-record-completeness.json` |
| Gap classes | permanently-unrecorded 231, policy-superseded 15, recoverable-from-stored-bytes 0 | `summary.class_counts` over recorded gaps | `research/axis-a/evidence-record-completeness.json` |
| Incomplete accepted rows | 33 / 293 accepted rows: permanently-unrecorded 33, policy-superseded 15, recoverable-from-stored-bytes 0 (rows with both permanent and superseded gaps: 15; batch 1: 15, batch 2: 18); all 33 rows are accepted/admissible but their historical evidence records are not complete | `gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`) | `research/axis-a/evidence-record-completeness.json` |

### Exposure, disclosure and reserve

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Construction-exposure ledger | 91 targets: 87 development-exposed / 0 candidate-clean / 4 unknown; kernel_checked 1 | `summary` fields, cross-checked against `targets` classes and kernel flag | `research/axis-a/construction-exposure.json` |
| Human proof consulted | yes 4 / no 0 / unknown 87 | `summary.human_proof_consulted_*` fields | `research/axis-a/construction-exposure.json` |
| Development disclosure | 82 total disclosed = 69 allow-listed + 13 grammar-blocked; permanent=true | `disclosure.count` and `grammar_blocked_count`, checked against the allow-list `spent` object | `research/axis-a/construction-exposure.json`; `research/axis-a/disclosed-development-allowlist.json` |
| Sealed evaluation reserve | 31 active tasks; manifest sha256 `1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197`; digest_matches_tasks=true; spent 9 (v1 40 tasks archived, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`); run_label T11.139.40 sealed protected reserve spend; spent status recorded | `size`, `tasks`, `sha256` recomputed over sorted task ids; spent set and digests checked against `sealed-reserve-spent.json` | `research/axis-a/sealed-reserve.json`; `research/axis-a/sealed-reserve-spent.json` |
| Bridge dependency rows | 210 task rows; accepted_count 166; refused_count 44; distinct kept names 278 | `aggregate` fields, cross-checked against `tasks` row count | `research/axis-a/bridge-dependencies.json` |

**Exposure ruling (`research/axis-a/construction-exposure.json`):** No target in this ledger is candidate-clean. The four ARM fixed-modulus demont census targets and arm.bignum_demont_p384 are development-exposed. arm.bignum_demont_p384 was emitted repeatedly during harness diagnosis before the population-3 run, so it is development-exposed regardless of the kernel outcome (the kernel run on the emitted answer did not close). The four x86 demont census targets remain unknown and must not be described as clean. The XCII.554 CheckedVerdict for arm.bignum_demont_p256 demonstrates the evidence path; it does not change the exposure class.

**Reserve status.** The active protected, development-excluded evaluation reserve has 31 tasks (manifest sha256 `1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197`). 9 tasks were spent by the preregistered run `T11.139.40 sealed protected reserve spend` (preregistration `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule_finalised.json`); the original v1 reserve (40 tasks, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`) is archived at `research/axis-a/sealed-reserve-v1.json` with OTS proof `research/axis-a/sealed-reserve-v1.json.ots` (sha256 `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304`). Spent status source: `research/axis-a/sealed-reserve-spent.json`.

## Active mathematical blockers

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.131 — Rust port of all Python tooling (review intake 2026-12-20); T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21); T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21); T11.135 — Root elimination, parity fixes and review intake 2026-12-22. Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 2053 open items in `TODO.md` (180 in review-intake sections; 4 current P0/P1 blockers in the last four intakes).

### Open items by review intake

| Intake | Open | P0 | P1 | In progress | Blocked | Todo |
| --- | --- | --- | --- | --- | --- | --- |
| T11.138 — Review intake 2026-12-23 (mission governance, controlled baseline-vs-new experiment, carry_s48 offline asks) | 12 | 12 | 0 | 0 | 0 | 12 |
| T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks) | 14 | 8 | 6 | 0 | 0 | 14 |
| T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19) | 6 | 5 | 1 | 0 | 0 | 6 |
| T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19) | 4 | 2 | 2 | 0 | 0 | 4 |
| T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19) | 7 | 7 | 0 | 0 | 0 | 7 |
| T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19) | 7 | 6 | 1 | 0 | 0 | 7 |
| T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19) | 2 | 2 | 0 | 0 | 0 | 2 |
| T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.127 — Carry-chain elimination, discovered construction level, theory exploration and evidence-driven search (review intake 2026-12-20) | 7 | 4 | 3 | 0 | 0 | 7 |
| T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20) | 3 | 3 | 0 | 0 | 0 | 3 |
| T11.131 — Rust port of all Python tooling (review intake 2026-12-20) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21) | 0 | 0 | 0 | 0 | 0 | 0 |
| T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21) | 1 | 1 | 0 | 1 | 0 | 0 |
| T11.135 — Root elimination, parity fixes and review intake 2026-12-22 | 3 | 1 | 2 | 1 | 0 | 2 |

### Current P0/P1 blockers (last four review intakes)

#### T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21)

- **T11.134.14 (P0; [~] in-progress)** Run the tomont_p384 branch-53 experiment with the obstruction explainer first. Classify branch 53's 12 residual `bitval` atoms, verify cancelling combinations, run T11.127.1 offline first; wire general binary elimination, remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3`, validate chains 2-9 + witness, run dev `tomont_p384` capped; report verdict/blocker
  - **Acceptance:** No explicit *Acceptance:* line recorded.
  - **Latest progress:** *Progress (`t11_134_14-branch53-bridge-experiment.md`):* bitvals 12->6->0; bounded elimination wired (`checks=270 failures=0`); dev `tomont_p384` timeout 59 entries; `dev_real_p384` checked.
  - **References:** `T11.127.1` (done)

#### T11.135 — Root elimination, parity fixes and review intake 2026-12-22

- **T11.135.1 (P0; [~] in-progress)** Root and per-split elimination for development tomont_p384. Offline joint elimination over every binary atom (carries first, select flags last), requiring 0 bad binary atoms and constant divisible by p in each select-flag split case. Add exact quota/remainder rows/bounds for the 32-bit split (`q = sum div 2^32`, `r = sum mod 2^32`) and identify atom 63 (`word_and 4294967295 sum_s157`, bounds 0..1) with an exact low-half mask row. Re-run branch 53 and branch 19 dumps. Move generic elimination ahead of every split at root and each split point in `tools/bridge_fwd_mont.ml`, split only on select flags where appropriate, and record outer branches, max binary atoms per branch and total split nodes. Remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3`; change `tests/t11_131_8d_batch/bridge_fwd_cert.rs` assertions from identifier presence to behaviour (short chains close, no target/modulus/atom special cases). Run dev `tomont_p384` under `tools/cap.sh` (one proof build at a time) and report actual kernel verdict or exact blocker
  - **Acceptance:** offline basis/rows + general implementation/tests + dev verdict or exact blocker + measurement/receipt; pushed/mirrored. *Progress (`t11_135_1-root-elimination.md` etc):* root/per-split elim, TEL removal, offset rewrite, rem/quo columns, dumps (`checks=343 failures=0`); dev_real checked; dev tomont refusal; mod-p closure wired.
  - **Latest progress:** *Progress (`t11_135_1-root-elimination.md` etc):* root/per-split elim, TEL removal, offset rewrite, rem/quo columns, dumps (`checks=343 failures=0`); dev_real checked; dev tomont refusal; mod-p closure wired.

- **T11.135.4 (P1; [ ] todo)** Branch-tree execution model for ETA. Feed the estimator the outer branch count, branching rate per split and binary atoms remaining per branch; calibrate on actual/interrupted runs; keep cold-start honest
  - **Acceptance:** estimator/schema/tests/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.135.5 (P1; [ ] todo)** Widen preemption differential tests; honest cross-platform claims. Run controlled/pure paths over committed, malformed and red-team certificates; cancel at every checkpoint (never accepted/refused); audit the 41 Unix-only files, guard fallbacks, correct wording
  - **Acceptance:** tests/audit/receipt; pushed/mirrored.
  - **Latest progress:** None recorded in the open item.

## Dependency relationships

### Cross-references from current open items

| Source item | Referenced item | Referenced status in TODO |
| --- | --- | --- |
| `T11.134.14` | `T11.127.1` | done |

### Bridge dependency aggregate (`research/axis-a/bridge-dependencies.json`)

- Tasks recorded: **210**; rows with kept names: **4**; rows with a refusal: **44**.
- Aggregate: accepted_count **166**, refused_count **44**, nonzero_kept_count **4**, distinct_kept_names **278**; accepted kept bytes **563981**, phrases **858**; total bytes **51666338**.

### Construction-record evidence dependencies

- `arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` (`research/axis-a/construction-records/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o`, `research/sealed/frozen.json`.
- `arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` (`research/axis-a/construction-records/arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/arm/p384/bignum_cmul_p384.o`, `research/sealed/frozen.json`.
- `arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` (`research/axis-a/construction-records/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o`, `research/sealed/frozen.json`.
- `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` (`research/axis-a/construction-records/arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/arm/p256/bignum_montsqr_p256_alt.o`, `research/sealed/frozen.json`.
- `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` (`research/axis-a/construction-records/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o`, `research/sealed/frozen.json`.
- `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`): method `templated`, independently_constructed=false, emitter_reproduces=true, hand_choices=2, evidence files (16): `research/receipts/xcii635-cmadd-emitter.md`, `research/receipts/xcii636-cmadd-coverage.md`, `research/receipts/xcii621-cmadd-kernel.md`, `research/receipts/xcii623-cmadd-preservation-fix.md`, `research/receipts/xcii625-cmadd-tail-init.md`, `research/receipts/xcii633-cmadd-tail-init-close.md`, `research/receipts/xcii634-cmadd-min-case.md`, `research/receipts/xcii636-cmadd-replay.md`, `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/observation.json`, `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed`, `tools/cmadd_tactic_template.ml`, `tools/cmadd_library_check.ml`, `tools/cmadd_m1_library_check.ml`, `src/tools/arith_derive/cmadd.rs`, `src/tools/arith_derive/cmadd_primitives.rs`, `src/tools/arith_derive/structured_answer.rs`.
- `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p256/bignum_cmul_p256.o`, `research/sealed/frozen.json`.
- `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p256/bignum_cmul_p256_alt.o`, `research/sealed/frozen.json`.
- `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p384/bignum_cmul_p384_alt.o`, `research/sealed/frozen.json`.
- `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p521/bignum_cmul_p521_alt.o`, `research/sealed/frozen.json`.
- `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (9): `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/sealed/reserve2/queries/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.txt`, `.bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o`, `research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT/observation.json`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` (`research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (9): `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/sealed/reserve2/queries/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_deamont_p384.o`, `research/axis-a/observations/x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT/observation.json`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (9): `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/sealed/reserve2/queries/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o`, `research/axis-a/observations/x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT/observation.json`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` (`research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (7): `src/tools/emit.rs`, `research/receipts/xcii667-x86-demont-p384.md`, `research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_demont_p384.o`, `research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT/observation.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (7): `src/tools/emit.rs`, `research/receipts/xcii667-x86-demont-p384.md`, `research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt`, `.bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o`, `research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT/answer.fed`, `research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT/observation.json`, `research/axis-a/construction-exposure.json`.
- `x86.bignum_madd.BIGNUM_MADD_CORRECT` (`research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`): method `hand-guided`, independently_constructed=false, emitter_reproduces=true, hand_choices=1, evidence files (6): `research/receipts/xcii403-madd-closure.md`, `tools/x86_madd_exit.capture.ml`, `research/receipts/xcii401-madd-carrier.md`, `research/receipts/xcii405-madd-emitter.md`, `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json`, `research/receipts/xcii438-emitter-closing.md`.
- `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p256/bignum_montsqr_p256_alt.o`, `research/sealed/frozen.json`.
- `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` (`research/axis-a/construction-records/x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p256/bignum_tomont_p256.o`, `research/sealed/frozen.json`.
- `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p256/bignum_tomont_p256_alt.o`, `research/sealed/frozen.json`.
- `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (`research/axis-a/construction-records/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p384/bignum_tomont_p384.o`, `research/sealed/frozen.json`.
- `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` (`research/axis-a/construction-records/x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT.construction.json`): method `emitter`, independently_constructed=false, emitter_reproduces=true, hand_choices=0, evidence files (6): `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`, `research/decisions/0043-isolated-official-evaluator-python-exception.md`, `research/receipts/t11_138_admission_and_p384_regression.md`, `research/receipts/t11_139_admission_lifecycle.md`, `.bench/s2n-bignum/x86/p384/bignum_tomont_p384_alt.o`, `research/sealed/frozen.json`.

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
