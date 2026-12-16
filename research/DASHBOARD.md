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
| Ledger accepted coverage (Counter 1) | 276 / 898 (30.73%) | `status = official_accepted` in `coverage.csv` (retrospective development acceptance) | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Unsupported tasks | 622 | `status = unsupported` rows in `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Recorded official failures / superseded | 0 / 0 | `official_failure` and `superseded` fields | `research/axis-a/coverage-summary.json` |
| Accepted by architecture | ARM 128 / 463; x86 148 / 435 | `by_arch` accepted counts, cross-checked against `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Provenance (accepted rows) | 126 structural / 78 ported / 72 mixed | `provenance` column over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Construction (accepted rows) | 232 generated / 44 transplanted / 0 unrecorded | construction prefix over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Solver split (accepted rows) | 207 solver-free / 69 solver-assisted | `solver` column over accepted rows | `research/axis-a/coverage.csv` |

### Emission census and reproduction

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Emission census rows | 276 | one row per accepted task in `current-emission.csv` | `research/axis-a/current-emission.csv` |
| Current-emission reproduction | matches yes 230 / no 46 | `matches` column; same count as `currently_reproducible` in evidence dimensions | `research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv` |
| Emitter identity by architecture | arm `dfb89043cbe2f511ba55f67e7c2ebf6dfcf6d9ba4a75a592b5873bb94caf1c81` (128 rows); x86 `9469523cee9268243344060b067bf59a2fec01e5828fa48d88721a3591bdf3ca` (148 rows) | `emitter_sha256` grouped by task arch prefix | `research/axis-a/current-emission.csv` |
| Emission source identity | compiler_revision `b0626e7c8df232e274a430653853f944a6f450ab`; emitter_source_sha256 `a36e36b7921cec1b0e1050379f2c5e258b7825dfbf7c3e51d2729838b577dc55` | `compiler_revision` and `emitter_source_sha256` columns (single value over all rows) | `research/axis-a/current-emission.csv` |

### Evidence dimensions and completeness

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Evidence-dimension records | 276 | row count of `evidence-dimensions.csv` | `research/axis-a/evidence-dimensions.csv` |
| Evidence admission / closure flags | historically_accepted yes 276; valid_proof yes 276; dependency_closed yes 276; artifact_bound yes 276; statement_bound yes 276; revoked no 276; currently_admissible yes 276 | per-column value counts over all evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Currently reproducible | yes 230 / no 46 / unknown 0 | `currently_reproducible` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Independently constructed | yes 0 / no 48 / unknown 228 | `independently_constructed` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Engine freeze match | yes 2 / no 241 / unknown 33 | `engine_freeze_match` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Evidence-record completeness | 243 / 276 fully complete rows; 33 gap rows; 246 gaps across 17 components | `summary.fully_complete_rows`, `gap_rows`, `gaps`, `components` | `research/axis-a/evidence-record-completeness.json` |
| Gap classes | permanently-unrecorded 231, policy-superseded 15, recoverable-from-stored-bytes 0 | `summary.class_counts` over recorded gaps | `research/axis-a/evidence-record-completeness.json` |
| Incomplete accepted rows | 33 / 276 accepted rows: permanently-unrecorded 33, policy-superseded 15, recoverable-from-stored-bytes 0 (rows with both permanent and superseded gaps: 15; batch 1: 15, batch 2: 18); all 33 rows are accepted/admissible but their historical evidence records are not complete | `gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`) | `research/axis-a/evidence-record-completeness.json` |

### Exposure, disclosure and reserve

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Construction-exposure ledger | 91 targets: 87 development-exposed / 0 candidate-clean / 4 unknown; kernel_checked 1 | `summary` fields, cross-checked against `targets` classes and kernel flag | `research/axis-a/construction-exposure.json` |
| Human proof consulted | yes 4 / no 0 / unknown 87 | `summary.human_proof_consulted_*` fields | `research/axis-a/construction-exposure.json` |
| Development disclosure | 82 total disclosed = 69 allow-listed + 13 grammar-blocked; permanent=true | `disclosure.count` and `grammar_blocked_count`, checked against the allow-list `spent` object | `research/axis-a/construction-exposure.json`; `research/axis-a/disclosed-development-allowlist.json` |
| Sealed evaluation reserve | 36 active tasks; manifest sha256 `56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`; digest_matches_tasks=true; spent 4 (v1 40 tasks archived, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`); run_label reserve1 (xcii641 / T11.105.14); spent status recorded | `size`, `tasks`, `sha256` recomputed over sorted task ids; spent set and digests checked against `sealed-reserve-spent.json` | `research/axis-a/sealed-reserve.json`; `research/axis-a/sealed-reserve-spent.json` |
| Bridge dependency rows | 210 task rows; accepted_count 166; refused_count 44; distinct kept names 278 | `aggregate` fields, cross-checked against `tasks` row count | `research/axis-a/bridge-dependencies.json` |

**Exposure ruling (`research/axis-a/construction-exposure.json`):** No target in this ledger is candidate-clean. The four ARM fixed-modulus demont census targets and arm.bignum_demont_p384 are development-exposed. arm.bignum_demont_p384 was emitted repeatedly during harness diagnosis before the population-3 run, so it is development-exposed regardless of the kernel outcome (the kernel run on the emitted answer did not close). The four x86 demont census targets remain unknown and must not be described as clean. The XCII.554 CheckedVerdict for arm.bignum_demont_p256 demonstrates the evidence path; it does not change the exposure class.

**Reserve status.** The active protected, development-excluded evaluation reserve has 36 tasks (manifest sha256 `56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`). 4 tasks were spent by the preregistered run `reserve1 (xcii641 / T11.105.14)` (preregistration `research/sealed/reserve1/preregistration.json`); the original v1 reserve (40 tasks, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`) is archived at `research/axis-a/sealed-reserve-v1.json` with OTS proof `research/axis-a/sealed-reserve-v1.json.ots` (sha256 `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304`). Spent status source: `research/axis-a/sealed-reserve-spent.json`.

## Active mathematical blockers

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.104 — Review intake, 2026-12-14 afternoon (parametric telescope, bridge v2 re-test, red test); T11.105 — Review intake, 2026-12-15 (dashboard, adjudicator wording, obstruction witness, montmul terminal carry); T11.108 — Review intake, 2026-12-16 (cmadd fresh-seed result, generality, regression discipline); T11.109 — Review intake, 2026-12-16 (post-0.5.5 assessment and reserve/literature corrections). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 1916 open items in `TODO.md` (95 in review-intake sections; 11 current P0/P1 blockers in the last four intakes).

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
| T11.108 — Review intake, 2026-12-16 (cmadd fresh-seed result, generality, regression discipline) | 4 | 1 | 2 | 0 | 0 | 4 |
| T11.109 — Review intake, 2026-12-16 (post-0.5.5 assessment and reserve/literature corrections) | 8 | 4 | 3 | 0 | 0 | 8 |

### Current P0/P1 blockers (last four review intakes)

#### T11.104 — Review intake, 2026-12-14 afternoon (parametric telescope, bridge v2 re-test, red test)

- **T11.104.16 (P1; [ ] todo)** Progressively remove the remaining hand-authored tactic text by extracting its mathematical responsibilities into typed components (restates T11.103.8 in the light of the afternoon review)
  - **Acceptance:** the hand-authored count goes down with tests; no regression in emitted answers.
  - **Latest progress:** **Progress (2026-12-15, XCII.650).** Extracted the 14 reusable arithmetic lemmas into `pass_close_primitives.rs`, lowering the recorded `PASS_CLOSE_TACTIC` from **791 to 394 lines** with the emitted answer byte-identical. The remaining 394 lines are the routine-specific shape selector/driver glue; the routine-specific hand-authored text count is still 1, so this item stays open for a typed rewrite of that glue.
  - **References:** `T11.103.8` (done)

#### T11.108 — Review intake, 2026-12-16 (cmadd fresh-seed result, generality, regression discipline)

- **T11.108.2 (P0; [ ] todo)** Complete the executable Rust-checker refinement beyond the three divergences. XCII.627 stated the conditional refinement and XCII.651 aligned Rust with the Lean model on forward premise refs, trailing LRAT whitespace and empty deletion. Formalise the remaining G3/ALE.09 step (or a verified canonical interchange parser + grammar inclusion) and re-check the witnesses
  - **Acceptance:** a proved refinement theorem under the named assumptions, or a strictly smaller named missing step; zero known divergences.
  - **Latest progress:** None recorded in the open item.

- **T11.108.3 (P1; [ ] todo)** Continue removing hand-authored tactic text (T11.104.16 restated). Extract typed construction operators from the remaining `PASS_CLOSE_TACTIC` driver glue and/or the cmadd template/library texts; the hand-authored count must go down with tests and byte-identical emitted answers
  - **Acceptance:** count decreases; tests and regression emissions green.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.104.16` (open)

- **T11.108.5 (P1; [ ] todo)** Next preregistered sealed reserve evaluation. After the constructor improvements are frozen, preregister and run another small reserve slice under the existing jail/preflight rules; report proved/refused honestly and update the reserve spend record
  - **Acceptance:** `PREFLIGHT OK`, jailed CSV, spend record, receipt; no relaxation of blindness claims.
  - **Latest progress:** None recorded in the open item.

#### T11.109 — Review intake, 2026-12-16 (post-0.5.5 assessment and reserve/literature corrections)

- **T11.109.1 (P0; [ ] todo)** Static reserve classification and next preregistered reserve evaluation. Classify all 36 remaining reserve ids by operation family and public query shape alone (never reading a human proof, emitting nothing); record the classification and the coverage of the frozen constructors. Fix the selection rule so a preregistered slice is drawn only from ids the frozen constructors can actually attempt; hash and OpenTimestamps- anchor the final preregistration *before* preflight so event order is demonstrable. Then run the next jailed reserve evaluation and record the spend/results honestly
  - **Acceptance:** classification report; anchored preregistration predating preflight; `PREFLIGHT OK`; jailed results; spend record; receipt; no relaxation of blindness claims.
  - **Latest progress:** None recorded in the open item.

- **T11.109.2 (P1; [ ] todo)** Widen the held-out cmadd operator populations. The fresh held-out evidence is schedule reordering only (20/20); register permutations 5/5 and substitution 1/1 are development-exposed because the exhaustive sets were used in XCII.655. Widen register permutation to all allocatable registers and substitution to a larger catalogue of equivalent forms (`lea`/`add`, `xor`/`mov 0`, `sub`/`neg`+`add`, `test`/`and`), generate fresh-seed populations, and report kernel-checked rates under a frozen engine
  - **Acceptance:** fresh per-operator populations and verdict table; no coverage or synthesis claim.
  - **Latest progress:** None recorded in the open item.

- **T11.109.3 (P0; [ ] todo)** Record the montmul width 4–8 verdict lines and memory scaling. XCII.637/638 receipts give full verdict fields only for width 9; extract and record the verbatim `===VERDICT===` lines (object-bound) for all widths 4–9 and the measured peak-memory curve,
  - **Acceptance:** receipt with verbatim verdict lines and memory table; scaling follow-up item.
  - **Latest progress:** None recorded in the open item.

- **T11.109.4 (P0; [ ] todo)** Fill the two literature-sweep gaps. Record, with a verified primary source, the s2n-bignum-bench baseline result (reported as 0 of the 864 functional-correctness tasks solved by the original baselines; check v1.1/newer results), and the October Anthropic/Theorem RISC-V assembly verification work (239 entry points across 123 libraries checked in Rocq, including its stated gaps: specification validity, trusted base, x86/ARM coverage, provenance). Add to `research/01-PRIOR-ART.md` and `research/04-NOVELTY-REGISTER.md` with URLs/dates and no unverified claim
  - **Acceptance:** verified-source receipt and register updates.
  - **Latest progress:** None recorded in the open item.

- **T11.109.5 (P0; [ ] todo)** Exposure ledger and constructor-development policy. Record that the XCII.667 shift-cancel decoder was designed with the human p384 proofs open (built-with-consultation), add the standing rule that constructors are developed only from failure output, private corpus and mutated objects, never from human proofs, and update the construction/exposure ledgers accordingly through sanctioned tooling
  - **Acceptance:** decision record; exposure/construct record updates; validator/checks green.
  - **Latest progress:** None recorded in the open item.

- **T11.109.6 (P1; [ ] todo)** Correct the held-out claims and answer-form accounting. Scope the cmadd held-out claim to reordering; state 20 objects through 12 distinct proof answer files (groups 5/3/2/2). For x86 madd, report the fresh post-fix result separately as 20/20 (not summed with the 16 Part B rechecks) and state 20 objects through 5 distinct canonical proof forms (groups 8/4/3/3/2). Update current README/CHANGELOG/CLAIMS wording and receipts addenda without rewriting historical receipts
  - **Acceptance:** docs and current claims corrected; tests/dashboard green.
  - **Latest progress:** None recorded in the open item.

- **T11.109.7 (P1; [ ] todo)** Make incomplete evidence records visible as a separate class. The 33 accepted rows with incomplete historical evidence records (246 gaps across 17 components; 231 permanently-unrecorded, 15 policy-superseded, 0 recoverable from stored bytes) must be stated explicitly with their reason classes in the current dashboard/CLAIMS/README so a reader does not assume every accepted row has a complete record
  - **Acceptance:** generated visibility plus explanation; no historical receipt edits.
  - **Latest progress:** None recorded in the open item.

## Dependency relationships

### Cross-references from current open items

| Source item | Referenced item | Referenced status in TODO |
| --- | --- | --- |
| `T11.104.16` | `T11.103.8` | done |
| `T11.108.3` | `T11.104.16` | open |

### Bridge dependency aggregate (`research/axis-a/bridge-dependencies.json`)

- Tasks recorded: **210**; rows with kept names: **4**; rows with a refusal: **44**.
- Aggregate: accepted_count **166**, refused_count **44**, nonzero_kept_count **4**, distinct_kept_names **278**; accepted kept bytes **563981**, phrases **858**; total bytes **51666338**.

### Construction-record evidence dependencies

- `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` (`research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`): method `templated`, independently_constructed=false, emitter_reproduces=true, hand_choices=4, evidence files (14): `research/receipts/xcii635-cmadd-emitter.md`, `research/receipts/xcii636-cmadd-coverage.md`, `research/receipts/xcii621-cmadd-kernel.md`, `research/receipts/xcii623-cmadd-preservation-fix.md`, `research/receipts/xcii625-cmadd-tail-init.md`, `research/receipts/xcii633-cmadd-tail-init-close.md`, `research/receipts/xcii634-cmadd-min-case.md`, `research/receipts/xcii636-cmadd-replay.md`, `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/observation.json`, `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed`, `tools/cmadd_tactic_template.ml`, `tools/cmadd_library_check.ml`, `tools/cmadd_m1_library_check.ml`, `src/tools/arith_derive/cmadd.rs`.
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
