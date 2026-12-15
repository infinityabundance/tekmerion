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
| Ledger accepted coverage (Counter 1) | 272 / 898 (30.29%) | `status = official_accepted` in `coverage.csv` (retrospective development acceptance) | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Unsupported tasks | 626 | `status = unsupported` rows in `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Recorded official failures / superseded | 0 / 0 | `official_failure` and `superseded` fields | `research/axis-a/coverage-summary.json` |
| Accepted by architecture | ARM 128 / 463; x86 144 / 435 | `by_arch` accepted counts, cross-checked against `coverage.csv` | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Provenance (accepted rows) | 123 structural / 78 ported / 71 mixed | `provenance` column over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Construction (accepted rows) | 228 generated / 44 transplanted / 0 unrecorded | construction prefix over accepted rows | `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Solver split (accepted rows) | 203 solver-free / 69 solver-assisted | `solver` column over accepted rows | `research/axis-a/coverage.csv` |

### Emission census and reproduction

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Emission census rows | 272 | one row per accepted task in `current-emission.csv` | `research/axis-a/current-emission.csv` |
| Current-emission reproduction | matches yes 226 / no 46 | `matches` column; same count as `currently_reproducible` in evidence dimensions | `research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv` |
| Emitter identity by architecture | arm `159b5db62ee101698cce0a1c01d8b102095d4093e4baa4c1f4791a3ac514aa5d` (128 rows); x86 `0eef4a17dc670425325f6971c6a177c5209cb6e2e52e119b376abb67c14430db` (144 rows) | `emitter_sha256` grouped by task arch prefix | `research/axis-a/current-emission.csv` |
| Emission source identity | compiler_revision `43582332304905c8df657e1dad0d0f744ac334a0`; emitter_source_sha256 `2b9c052faf7b5078ae96785d03fec84bf56f4e0c949dfab738b4a96e89d16290` | `compiler_revision` and `emitter_source_sha256` columns (single value over all rows) | `research/axis-a/current-emission.csv` |

### Evidence dimensions and completeness

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Evidence-dimension records | 272 | row count of `evidence-dimensions.csv` | `research/axis-a/evidence-dimensions.csv` |
| Evidence admission / closure flags | historically_accepted yes 272; valid_proof yes 272; dependency_closed yes 272; artifact_bound yes 272; statement_bound yes 272; revoked no 272; currently_admissible yes 272 | per-column value counts over all evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Currently reproducible | yes 226 / no 46 / unknown 0 | `currently_reproducible` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Independently constructed | yes 0 / no 45 / unknown 227 | `independently_constructed` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Engine freeze match | yes 19 / no 220 / unknown 33 | `engine_freeze_match` column over evidence-dimension rows | `research/axis-a/evidence-dimensions.csv` |
| Evidence-record completeness | 239 / 272 fully complete rows; 33 gap rows; 246 gaps across 17 components | `summary.fully_complete_rows`, `gap_rows`, `gaps`, `components` | `research/axis-a/evidence-record-completeness.json` |
| Gap classes | permanently-unrecorded 231, policy-superseded 15, recoverable-from-stored-bytes 0 | `summary.class_counts` over recorded gaps | `research/axis-a/evidence-record-completeness.json` |

### Exposure, disclosure and reserve

| Metric | Value | Measurement rule | Source |
| --- | --- | --- | --- |
| Construction-exposure ledger | 91 targets: 87 development-exposed / 0 candidate-clean / 4 unknown; kernel_checked 1 | `summary` fields, cross-checked against `targets` classes and kernel flag | `research/axis-a/construction-exposure.json` |
| Human proof consulted | yes 4 / no 0 / unknown 87 | `summary.human_proof_consulted_*` fields | `research/axis-a/construction-exposure.json` |
| Development disclosure | 82 total disclosed = 69 allow-listed + 13 grammar-blocked; permanent=true | `disclosure.count` and `grammar_blocked_count`, checked against the allow-list `spent` object | `research/axis-a/construction-exposure.json`; `research/axis-a/disclosed-development-allowlist.json` |
| Sealed evaluation reserve | 40 tasks; manifest sha256 `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`; digest_matches_tasks=true; spent status not recorded | `size`, `tasks`, `sha256` recomputed over sorted task ids | `research/axis-a/sealed-reserve.json` |
| Bridge dependency rows | 210 task rows; accepted_count 166; refused_count 44; distinct kept names 278 | `aggregate` fields, cross-checked against `tasks` row count | `research/axis-a/bridge-dependencies.json` |

**Exposure ruling (`research/axis-a/construction-exposure.json`):** No target in this ledger is candidate-clean. The four ARM fixed-modulus demont census targets and arm.bignum_demont_p384 are development-exposed. arm.bignum_demont_p384 was emitted repeatedly during harness diagnosis before the population-3 run, so it is development-exposed regardless of the kernel outcome (the kernel run on the emitted answer did not close). The four x86 demont census targets remain unknown and must not be described as clean. The XCII.554 CheckedVerdict for arm.bignum_demont_p256 demonstrates the evidence path; it does not change the exposure class.

**Reserve status.** The manifest defines a protected, development-excluded evaluation reserve of 40 tasks (sha256 `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`). The manifest records no spend; any spend requires a preregistered sealed run.

## Active mathematical blockers

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.102 — Review intake, 2026-12-14 (post-`v0.5.2`, XCII.599–602); T11.103 — Review intake, 2026-12-14/15 (architecture assessment, public card, reserve anchoring); T11.104 — Review intake, 2026-12-14 afternoon (parametric telescope, bridge v2 re-test, red test); T11.105 — Review intake, 2026-12-15 (dashboard, adjudicator wording, obstruction witness, montmul terminal carry). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 1933 open items in `TODO.md` (112 in review-intake sections; 26 current P0/P1 blockers in the last four intakes).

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
| T11.101 — Review intake, 2026-12-13/14 (post-`e5b26f4`, disclosure, reserve, parameterisation) | 4 | 2 | 2 | 0 | 0 | 4 |
| T11.102 — Review intake, 2026-12-14 (post-`v0.5.2`, XCII.599–602) | 6 | 5 | 1 | 0 | 0 | 6 |
| T11.103 — Review intake, 2026-12-14/15 (architecture assessment, public card, reserve anchoring) | 4 | 3 | 1 | 0 | 0 | 4 |
| T11.104 — Review intake, 2026-12-14 afternoon (parametric telescope, bridge v2 re-test, red test) | 8 | 3 | 5 | 0 | 0 | 8 |
| T11.105 — Review intake, 2026-12-15 (dashboard, adjudicator wording, obstruction witness, montmul terminal carry) | 8 | 5 | 3 | 0 | 0 | 8 |

### Current P0/P1 blockers (last four review intakes)

#### T11.102 — Review intake, 2026-12-14 (post-`v0.5.2`, XCII.599–602)

- **T11.102.2 (P0; [ ] todo)** Integrate the exact certificate finder into live proof construction. It is implemented and tested but nothing outside `arith_derive` calls it. Give it a production call site that turns `A^T λ = e` into a kernel-checked close
  - **Acceptance:** a non-test path that solves for the combination and drives a real proof obligation to `hyp=0`, with the trace recorded; or the precise reason a given residual is outside its scope.
  - **Latest progress:** None recorded in the open item.

- **T11.102.6 (P0; [ ] todo)** Apply the same construction to Montgomery multiplication: product assembly is certified (XCII.601); the carry and terminal correction relationships are not
  - **Acceptance:** the multiplication stage closes, or the named interface obligation between the multiplication and reduction stages.
  - **Latest progress:** None recorded in the open item.

- **T11.102.7 (P0; [ ] todo)** Apply the same construction to `cmadd`, which still holds obligations around the loop and terminal state
  - **Acceptance:** a reduction in the residual count with each closure kernel-checked, or the named blocking premise.
  - **Latest progress:** None recorded in the open item.

- **T11.102.8 (P0; [ ] todo)** Residual-driven constraint discovery through DSFB (extends T11.101.13): from a residual, name the minimal set of new certified relationships that would make it derivable
  - **Acceptance:** a reproducible trace on a real residual, or a named residual where it cannot be done.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.101.13` (open)

- **T11.102.10 (P1; [ ] todo)** Evaluate against the protected reserve, and only after the constructor is frozen
  - **Acceptance:** a preregistered run whose preflight gates all pass; results reported as they come out.
  - **Latest progress:** None recorded in the open item.

- **T11.102.14 (P0; [ ] todo)** Process rule from this review: no new diagnostic subsystem until T11.102.2/3/5 compose in one live construction. New receipts record composition, not coverage of failure modes
  - **Acceptance:** the next N receipts after this one contain a construction, not a census.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.102.2` (open), `T11.102.3` (done), `T11.102.5` (done)

#### T11.103 — Review intake, 2026-12-14/15 (architecture assessment, public card, reserve anchoring)

- **T11.103.4 (P0; [ ] todo)** Close the montmul carry residual at width 4, then run widths 5–9 on the same `NSUM_MUL_NSUM` product-assembly lemma (the double-sum lemma has no width parameter, so this is where the constructor shows whether it is really width-general)
  - **Acceptance:** each width either kernel-checked (`hyp=0`, `frees=0`) or with the named residual; the corpus result recorded per width.
  - **Latest progress:** **Progress (2026-12-14, XCII.619):** a bounded attempt did not settle width 4; the XCII.601 residual is unchanged (`=FAIL`, `hyp=0` not reached), no sound route derivation of the eleven top carries, widths 5–9 not attempted. Scratch-only kernel-checked bounds/carry helpers are recorded in `.bench/xcii619/gen4/helpers.ml`; not committed to the helper module. Receipt `xcii619-montmul-carry.md`.

- **T11.103.8 (P1; [ ] todo)** Extract reusable mathematical primitives from the 712-line hand-authored `madd` tactic (`PASS_CLOSE_TACTIC`, keyed on `VarArith::Madd`) instead of retaining routine-specific construction logic
  - **Acceptance:** at least one reusable primitive extracted and tested; the hand-authored line count recorded by `tools/hand_choices.py` goes down.
  - **Latest progress:** None recorded in the open item.

- **T11.103.10 (P0; [ ] todo)** First preregistered sealed run against the 40-target reserve, after the montmul carry closure is frozen
  - **Acceptance:** preregistered protocol, every preflight gate passing under the recorded rules, results reported as they came out (including a null).
  - **Latest progress:** None recorded in the open item.

- **T11.103.11 (P0; [ ] todo)** The prior review's P0 list still stands and is tracked in T11.102.2–8: integrate the certificate finder into live construction, certify the weighted carry-chain composition and terminal-carry lemma, close the variable-length corpus, apply to montmul and `cmadd`, and integrate residual-driven DSFB discovery. Do not start a new diagnostic subsystem before those compose (T11.102.14)
  - **Acceptance:** as in T11.102.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.102` (not found), `T11.102.14` (open), `T11.102.2` (open)

#### T11.104 — Review intake, 2026-12-14 afternoon (parametric telescope, bridge v2 re-test, red test)

- **T11.104.7 (P0; [ ] todo)** Proof-producing schedule normalisation (priority 2): make the canonical representation invariant under valid topological reorderings of independent operations, with the reordering transformation carrying proof obligations (flags, memory aliasing, control flow, intermediate state observability)
  - **Acceptance:** a normalisation pass with proof obligations; scheduling-generalisation rate improves or the obligation is named.
  - **Latest progress:** None recorded in the open item.

- **T11.104.8 (P0; [ ] todo)** Expand the shared word-to-integer bridge (priority 3) beyond the current grammar as new families need it
  - **Acceptance:** a family that could not use v2 now transfers through it, with a live run.
  - **Latest progress:** None recorded in the open item.

- **T11.104.9 (P1; [ ] todo)** Complete the remaining Montgomery families (priority 4)
  - **Acceptance:** remaining dev-corpus/benchmark-eligible Montgomery rows close or named residual.
  - **Latest progress:** None recorded in the open item.

- **T11.104.18 (P1; [ ] todo)** Wire `REDUCE_STEP_ARITH` into the n25519 route: instantiate the kernel-checked `REDUCE_STEP_ARITH` (XCII.618) over the five decoded reduction rounds via `MOD_STEP` and connect the x86 `mul`/`shld`/`sub`/`sbb`/masked add-back simulation to the emitted answer
  - **Acceptance:** one `madd_n25519` sibling reaches a sealed `CheckedVerdict`, or the exact remaining instruction-level lemma is named with a receipt.
  - **Latest progress:** None recorded in the open item.

- **T11.104.11 (P1; [ ] todo)** Kernel instantiation of `cmadd` phase composition (priority 6)
  - **Acceptance:** the phase-composition obligations kernel-checked (or named residual).
  - **Latest progress:** **Progress (2026-12-14, XCII.625):** residual stays 3. Both tail-initialisation prerequisites (`a < 2 EXP (64 * n)` and `val (read R11 s) + bitval (read CF s) < 2 EXP 64`) are proven by `CMADD_SNEXT_BOUND_HARD`/`CMADD_SNEXT_BOUND` (`hyps=0`, mask `1,2,3`) and carried in the principal invariant; remaining is the `p - MIN p n ∈ {0,1,>=2}` exit-route split and the tail loop `pc+78 → pc+107` initialisation. Receipt `xcii625-cmadd-tail-init.md`.

- **T11.104.14 (P1; [ ] todo)** Continue systematically towards 898/898 (priority 9), attacking by missing reusable capability rather than one routine at a time (see the leverage table in the afternoon review)
  - **Acceptance:** coverage ledger advances under one frozen revision.
  - **Latest progress:** None recorded in the open item.

- **T11.104.15 (P0; [ ] todo)** Frozen, independently supplied evaluation population (priority 10): after freezing the constructor, spend the first reserve target in a preregistered sealed run (same as T11.103.10 / T11.102.10, restated by this review)
  - **Acceptance:** preregistered run, all gates passing, results reported as they come out.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.102.10` (open), `T11.103.10` (open)

- **T11.104.16 (P1; [ ] todo)** Progressively remove the remaining hand-authored tactic text by extracting its mathematical responsibilities into typed components (restates T11.103.8 in the light of the afternoon review)
  - **Acceptance:** the hand-authored count goes down with tests; no regression in emitted answers.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.103.8` (open)

#### T11.105 — Review intake, 2026-12-15 (dashboard, adjudicator wording, obstruction witness, montmul terminal carry)

- **T11.105.1 (P0; [ ] todo)** Fix the sealed verdict wording once, in the adjudicator's own output. `tools/sealed_capture.sh:688` prints `sealed: ADMITTED: kernel rc=$kernel_rc, adjudicator rc=0` for every kernel verdict, so development-corpus kernel checks (nobody admitted them) keep being labelled "ADMITTED" in new receipts (the review flags the mod verdicts' sealed line). Change the emitted line to `CHECKED` for a kernel verdict and keep admission wording only where an admission actually happened; update the parsers/tests that match it (`tools/evidence_dimensions.py`, `tools/re_adjudicate.py`, `tests/`)
  - **Acceptance:** a fresh kernel verdict line says `CHECKED`; no new receipt can print `ADMITTED` for a development kernel check; parsers/tests updated and green.
  - **Latest progress:** **Done (2026-12-15, XCII.628).** `tools/sealed_capture.sh` now prints `sealed: CHECKED: kernel rc=…, adjudicator rc=0` for a successful kernel verdict. Historical `sealed: ADMITTED:` capture logs still parse identically: `tools/evidence_dimensions.py` accepts both (`SEALED_VERDICT_RE`) and its synthetic fixture now emits `CHECKED`, `tools/re_adjudicate.py` accepts both. New regression test `tests/test_sealed_verdict_wording.py` (4 tests) passes; `evidence_dimensions.py --self-test` 95 cases ok; `current_evidence.py --check` 272/0/0; `evidence_lifecycle` 25/25. Receipt `xcii628-sealed-checked-wording.md`.

- **T11.105.2 (P0; [ ] todo)** Mark the superseded `All 150 variants are kernel-checked` claim in `CHANGELOG.md`. The corrected accounting (XCII.533) is 123 individually checked variants and 27 unverified transfers (the updated README distinguishes them). Append an explicit supersession
  - **Acceptance:** the old claim is visibly marked superseded with the corrected counts and receipt pointer; the historical text is retained.
  - **Latest progress:** None recorded in the open item.

- **T11.105.3 (P0; [ ] todo)** Machine-generated research dashboard and canonical current CLAIMS metrics. `TODO.md` is 1.75 MB and `research/CLAIMS.md` still reports the older 256-task population. Add a generator (`tools/research_dashboard.py`) deriving from canonical sources (`research/axis-a/coverage-summary.json`, `current-emission.csv`, `evidence-dimensions.csv`, `construction-exposure.json`, `sealed-reserve.json`, open TODO blockers) a `research/DASHBOARD.md` and JSON with canonical current metrics, active mathematical blockers, dependency relationships and acceptance criteria. Refresh/derive the current-population numbers in `research/CLAIMS.md` from the ledger (historical receipts stay immutable, historical numbers stay revision-labelled), and add a freshness test/check. Record the five independent scientific objectives (coverage, generality, efficiency, soundness, assurance) and the review's priority ordering
  - **Acceptance:** the dashboard regenerates deterministically from the canonical ledger; no hand-typed current counts; CLAIMS current metrics match 272/898; a check fails if either drifts.
  - **Latest progress:** None recorded in the open item.

- **T11.105.4 (P0; [ ] todo)** Obstruction-directed certificate discovery. When the target is outside the span, `find_certificate` must produce a concrete insufficiency witness `v` with `A v = 0` and `e^T v != 0` (exact rational), plus a typed classification distinguishing at least: missing machine-state relation, insufficient carry representation, missing accumulator/word bound, dependency lost at phase composition, and genuinely nonlinear obligation outside the linear fragment. Integrate with residual analysis/DSFB (T11.102.8/T11.101.13) so mathematical failure becomes actionable information
  - **Acceptance:** the finder returns the exact witness and a typed classification on a real out-of-span system (the captured montmul n=4 179/180 system or a faithful replay), with tests and no change to in-span certificates or emitted answers.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.101.13` (open), `T11.102.8` (open)

- **T11.105.5 (P0; [ ] todo)** Close the Montgomery multiplication abstraction gap using the parametric terminal-carry lemma. Apply `DEV_WC_TEL_N` / `DEV_TERMINAL_CARRY_ZERO_N` to the montmul corpus at widths 4–9; if the widths close this yields a width-general Montgomery multiplication constructor alongside the width-general mod constructor and the Montgomery reduction constructor (four benchmark rows). Then freeze the engine and spend the first reserve targets in a preregistered jailed run (T11.103.10/T11.104.15)
  - **Acceptance:** per-width kernel verdict (`hyp=0`, `frees=0`) or named residual; frozen engine + preregistered reserve run if it closes.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.103.10` (open), `T11.104.15` (open)

- **T11.105.6 (P1; [ ] todo)** Aggressive Montgomery-family parameterisation. Extend the proven
  - **Acceptance:** a recorded capability matrix and at least one new family/arch/width instance kernel-checked (or named residual per axis).
  - **Latest progress:** None recorded in the open item.

- **T11.105.7 (P1; [ ] todo)** Keep the public snapshot current. The review still sees HF revision `bf333ba` (0.5.2, 1,409 commits). Sync the Hugging Face mirror to the current staging commit including README, CHANGELOG and dashboard once the dashboard/changelog fixes land
  - **Acceptance:** HF `main` reports the current revision/tree and README shows the current metrics.
  - **Latest progress:** None recorded in the open item.

- **T11.105.8 (P1; [ ] todo)** Cross-referenced priority continuation. Keep the review's priority order visible and work it one at a time: 1 Montgomery multiplication closure (T11.105.5); 2 obstruction-directed discovery (T11.105.4); 3 complete variable-length modular reduction (T11.102.5/9); 4 complete `cmadd` phase composition (T11.104.11); 5 schedule-independent arithmetic normalisation (T11.104.7); 6 systematic expansion to 898/898 (T11.104.14); parallel executable checker soundness/refinement (T11.104.13). No new diagnostic subsystem before existing components compose (T11.102.14)
  - **Acceptance:** each item has a receipt/status.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.102.14` (open), `T11.102.5` (done), `T11.102.9` (done), `T11.104.11` (open), `T11.104.13` (done), `T11.104.14` (open), `T11.104.7` (open), `T11.105.4` (open), `T11.105.5` (open)

## Dependency relationships

### Cross-references from current open items

| Source item | Referenced item | Referenced status in TODO |
| --- | --- | --- |
| `T11.102.8` | `T11.101.13` | open |
| `T11.102.14` | `T11.102.2` | open |
| `T11.102.14` | `T11.102.3` | done |
| `T11.102.14` | `T11.102.5` | done |
| `T11.103.11` | `T11.102` | not found |
| `T11.103.11` | `T11.102.14` | open |
| `T11.103.11` | `T11.102.2` | open |
| `T11.104.15` | `T11.102.10` | open |
| `T11.104.15` | `T11.103.10` | open |
| `T11.104.16` | `T11.103.8` | open |
| `T11.105.4` | `T11.101.13` | open |
| `T11.105.4` | `T11.102.8` | open |
| `T11.105.5` | `T11.103.10` | open |
| `T11.105.5` | `T11.104.15` | open |
| `T11.105.8` | `T11.102.14` | open |
| `T11.105.8` | `T11.102.5` | done |
| `T11.105.8` | `T11.102.9` | done |
| `T11.105.8` | `T11.104.11` | open |
| `T11.105.8` | `T11.104.13` | done |
| `T11.105.8` | `T11.104.14` | open |
| `T11.105.8` | `T11.104.7` | open |
| `T11.105.8` | `T11.105.4` | open |
| `T11.105.8` | `T11.105.5` | open |

### Bridge dependency aggregate (`research/axis-a/bridge-dependencies.json`)

- Tasks recorded: **210**; rows with kept names: **4**; rows with a refusal: **44**.
- Aggregate: accepted_count **166**, refused_count **44**, nonzero_kept_count **4**, distinct_kept_names **278**; accepted kept bytes **563981**, phrases **858**; total bytes **51666338**.

### Construction-record evidence dependencies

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

- **1.** Montgomery multiplication closure — `T11.105.5` (open)
- **2.** obstruction-directed discovery — `T11.105.4` (open)
- **3.** complete variable-length modular reduction — `T11.102.5` (done), `T11.102.9` (done)
- **4.** complete `cmadd` phase composition — `T11.104.11` (open)
- **5.** schedule-independent arithmetic normalisation — `T11.104.7` (open)
- **6.** systematic expansion to 898/898 — `T11.104.14` (open)
- **Parallel:** executable checker soundness/refinement — `T11.104.13` (done)
- **Rule:** No new diagnostic subsystem before existing components compose (T11.102.14).

## Scope statement

This is a documentation and summary revision generated from committed canonical repository sources. It is not a new research result: it runs no kernel proof, adds no accepted task, changes no coverage/evidence/construction metric, and does not modify historical receipts. `research/CLAIMS.md` carries the same derived current-metrics block at its top, while older population statements below it stay explicitly labelled historical and historical receipts are left untouched.
