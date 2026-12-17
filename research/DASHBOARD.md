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
| Emitter identity by architecture | arm `6c76f3b7e2b70db5a88c6cf8275cb1fd542dd86929ca575bc81fa43a816f02c3` (128 rows); x86 `8787f10f976c420ba0bedd9b8bdc696aa148ec4a20dfc051463ba5a2f748913c` (151 rows) | `emitter_sha256` grouped by task arch prefix | `research/axis-a/current-emission.csv` |
| Emission source identity | compiler_revision `f397d607d3c14f80518a187cfff03ba7c5941ba8`; emitter_source_sha256 `21ef014a94999271e48b2f1904657a60a29d710f8eba6bb6f22ba89b1ec2db69` | `compiler_revision` and `emitter_source_sha256` columns (single value over all rows) | `research/axis-a/current-emission.csv` |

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
| Sealed evaluation reserve | 33 active tasks; manifest sha256 `a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a`; digest_matches_tasks=true; spent 7 (v1 40 tasks archived, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`); run_label reserve2 (xcii679 / T11.109.1); spent status recorded | `size`, `tasks`, `sha256` recomputed over sorted task ids; spent set and digests checked against `sealed-reserve-spent.json` | `research/axis-a/sealed-reserve.json`; `research/axis-a/sealed-reserve-spent.json` |
| Bridge dependency rows | 210 task rows; accepted_count 166; refused_count 44; distinct kept names 278 | `aggregate` fields, cross-checked against `tasks` row count | `research/axis-a/bridge-dependencies.json` |

**Exposure ruling (`research/axis-a/construction-exposure.json`):** No target in this ledger is candidate-clean. The four ARM fixed-modulus demont census targets and arm.bignum_demont_p384 are development-exposed. arm.bignum_demont_p384 was emitted repeatedly during harness diagnosis before the population-3 run, so it is development-exposed regardless of the kernel outcome (the kernel run on the emitted answer did not close). The four x86 demont census targets remain unknown and must not be described as clean. The XCII.554 CheckedVerdict for arm.bignum_demont_p256 demonstrates the evidence path; it does not change the exposure class.

**Reserve status.** The active protected, development-excluded evaluation reserve has 33 tasks (manifest sha256 `a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a`). 7 tasks were spent by the preregistered run `reserve2 (xcii679 / T11.109.1)` (preregistration `research/sealed/reserve2/preregistration.json`); the original v1 reserve (40 tasks, file sha256 `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`) is archived at `research/axis-a/sealed-reserve-v1.json` with OTS proof `research/axis-a/sealed-reserve-v1.json.ots` (sha256 `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304`). Spent status source: `research/axis-a/sealed-reserve-spent.json`.

## Active mathematical blockers

Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: T11.111 — Review intake and release, 2026-12-16/17 (post-XCII.684: 0.5.6 release, prompt reconciliation, next frontier asks); T11.112 — Review intake and OOM prevention, 2026-12-17 (v0.5.6 review, widened operators, scaling, proof-access, HF direct sync); T11.113 — Review intake, 2026-12-17 (XCII.700 assessment, OOM editor cause, constant-time scope, API exposure); T11.114 — Review intake, 2026-12-17 (XCII.714 assessment, reserve Population A path, image trust fence, remaining cmadd/anmont/ct asks). Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced.

**TODO open summary:** 1917 open items in `TODO.md` (96 in review-intake sections; 11 current P0/P1 blockers in the last four intakes).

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
| T11.114 — Review intake, 2026-12-17 (XCII.714 assessment, reserve Population A path, image trust fence, remaining cmadd/anmont/ct asks) | 9 | 3 | 6 | 0 | 0 | 9 |

### Current P0/P1 blockers (last four review intakes)

#### T11.111 — Review intake and release, 2026-12-16/17 (post-XCII.684: 0.5.6 release, prompt reconciliation, next frontier asks)

- **T11.111.7 (P0; [ ] todo)** Residual executable-refinement code-to-model and G3. Discharge the remaining `RustEvalRefinesModel` assumption (extract/interpret or verified-translate `src/native/logic.rs` evaluator against the Lean model in `verification/tnps/EvalRefinement.lean`) and the remaining A1–A11/G3 obligations (byte/text encoding, certificate/LRAT grammar, premise order, bit-blaster refinement, digest agreement, LRAT semantic match, Rust runtime trust, I/O/statement binding, name/parser refinement, full Rust checker refinement)
  - **Acceptance:** a machine-checked refinement theorem with strictly fewer named assumptions, no sorry/extra axioms, receipt; no unconditional claim until all gaps close.
  - **Latest progress:** None recorded in the open item.

#### T11.113 — Review intake, 2026-12-17 (XCII.700 assessment, OOM editor cause, constant-time scope, API exposure)

- **T11.113.7 (P0; [ ] todo)** Residual executable Rust↔Lean refinement (tracked as T11.111.7). The review repeatedly names executable checker soundness as foundational; keep this open and point to the existing A1–A11/G3 item rather than duplicating it
  - **Acceptance:** as T11.111.7; no unconditional claim until discharged.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.111.7` (open)

#### T11.114 — Review intake, 2026-12-17 (XCII.714 assessment, reserve Population A path, image trust fence, remaining cmadd/anmont/ct asks)

- **T11.114.1 (P0; [ ] todo)** Private-corpus forward Montgomery conversion (`tomont`) constructor and Population A same-shape witness. The 33 remaining reserve targets are all in Population B (previously unsupported shapes); none is spendable. Build private/development-corpus `tomont` routine(s) from committed synthetic sources using the `tools/dev_corpus_mont.py` and `research/dev-corpus/mont/` conventions, without reading or touching any benchmark proof. Implement a generic decoded constructor for the forward Montgomery conversion shape `z = (R * a) MOD p` (the three reserve queries are `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`, `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT`, and `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`). Kernel-check the private routine(s) sequentially via `tools/sealed_capture.sh` under the required cap and record the actual verdict. Extend the reserve-population tooling so a same-shape private-corpus kernel witness makes those three ids eligible in Population A without spending them or reading benchmark proofs. Report honest eligibility counts; do not update coverage without sanctioned admission
  - **Acceptance:** typed generic route, private-corpus object/kernel receipt with `hyps=0` verdict (or named blocker), updated witness registry and tests, receipt, TODO mark, canonical commits pushed to Gitea/Bitbucket and mirrored to HF.
  - **Latest progress:** None recorded in the open item.

- **T11.114.2 (P1; [ ] todo)** Private-corpus constant multiply mod (`cmul`) constructor and same-shape witness. Build private synthetic fixed-width `cmul` routine(s) for `(val c * a) MOD p` with `a < p` on x86 (and ARM if the shape is natural), following the existing dev-corpus conventions and no proof consultation. Kernel-check sequentially under the cap and record a same-shape private witness for `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` and `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT`. Inspect the variable-length Montgomery reduction reserve row (exact id) and record either a generic route or an explicit named blocker; do not invent coverage
  - **Acceptance:** generic decoded constructor, private-corpus tests/kernel receipt, witness registry update and honest eligibility count, receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.3 (P0; [ ] todo)** Preloaded `Mont_help` image trust fence. Loading 118 `thm` values with OCaml `Marshal` bypasses LCF/kernel replay (same class as `Obj.magic`). Keep the 13.6× speed-up for development sweeps only; any admitted, sealed, or official-evaluator verdict must load helpers by kernel replay, never from the preloaded image. Add an enforceable guard/marker and tests separating the development image path from the trusted replay path. Add a periodic full-replay regeneration of the semantic table compared against the image's semantic table as a firing control for the image itself. Record decision 0009 (or amend 0005) and a receipt; do not weaken soundness claims
  - **Acceptance:** code guard/refusal tests, documented full-replay control command and result, decision/receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.4 (P1; [ ] todo)** Fresh-seed `cmadd` substitution sweep on the final engine. Register permutation is already 8/8 on fresh seed 6923 with the final engine; substitution has not been run on a fresh seed against the final engine. Use the four-form/13-sound-candidate substitution catalogue from `research/experiments/xcii691/generate_cmadd_variants.py` and the XCII.704 fresh-seed harness, choose a fresh seed, dedupe against all prior manifests, emit 8 substitution variants with the frozen final `emit_x86`, run the kernel sweep sequentially under the cap, and report per-variant results, rates, and any failed variant defects. This is development/harness evidence, not a benchmark admission
  - **Acceptance:** reproducible manifest/script, capped kernel table with actual verdicts, receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.5 (P0; [ ] todo)** Remaining almost-Montgomery square kernel checks and official evaluation. XCII.712 emitted four `_alt` rows but only `arm.bignum_montsqr_p256_alt` was kernel-checked. Kernel-check the other three sequentially under the cap, using only public objects/queries/answers: `arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT`, `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, and `x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT`. Then run the official evaluator for all four and, only if accepted, follow the sanctioned admission cycle with exact receipts/ledger updates. If any step fails or is unavailable, record the exact result and blocker honestly
  - **Acceptance:** four actual kernel/evaluator records or blockers, sanctioned admission only if valid, receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.6 (P1; [ ] todo)** Automatic nonnegativity/carry-bound witness derivation. `relationship_discovery.rs` currently requires the caller to supply a nonnegativity witness (`SuppliedNonnegativityWitness` / `MachineSemantics::with_nonnegativity`). Derive the nonnegativity/range witness automatically from decoded machine types/semantics (carries and borrows are bits/word masks; `0 <= atom <= bound`) so the concrete carry-bound path no longer relies on manual supply, while preserving false/unverified/ zero-effect refusals. Add unit/integration tests and a concrete decoded instance; no unsupported claim
  - **Acceptance:** decoded derivation code, tests/refusals, receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.7 (P1; [ ] todo)** Reserve registry OpenTimestamps anchor and XCII.705 footer erratum. Stamp the exact bytes of `research/sealed/reserve-populations.json` with OpenTimestamps (the XCII.705 receipt says it is not yet stamped), using an available/installed `ots` client, verify/record the stamp
  - **Acceptance:** `.ots` proof/stamp record and bytes check, erratum + tooling convention, tests if applicable, receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.8 (P1; [ ] todo)** Public constant-time event-trace target/generator report. XCII.710 established that 830 of 898 functional-correctness queries expose `MAYCHANGE [events]`, giving the event-trace generator a large public target. Run/extend `research/experiments/xcii710/gen_event_trace.py` against a safe public/dev query specification and produce a deterministic applicability and coverage report over the public event-exposing metadata (exact counts, method, limits), verifying the generated two-run event-trace theorem shape on one public/dev instance if feasible. Do not read proofs or change benchmark
  - **Acceptance:** reproducible script/report with exact counts and one verified generator instance or named blocker, receipt, TODO mark, pushed and mirrored.
  - **Latest progress:** None recorded in the open item.

- **T11.114.9 (P1; [ ] todo)** Remaining XCII.714 review integration asks and pointers. Track explicitly without marking open research
  - **Acceptance:** pointer audit plus small implementable demos/measurements with receipts where performed; no coverage or frontier claim without evidence. Pushed and mirrored.
  - **Latest progress:** None recorded in the open item.
  - **References:** `T11.108.5` (open), `T11.111.7` (open), `T11.113.5` (done), `T11.114.1` (open), `T11.114.6` (open)

## Dependency relationships

### Cross-references from current open items

| Source item | Referenced item | Referenced status in TODO |
| --- | --- | --- |
| `T11.113.7` | `T11.111.7` | open |
| `T11.114.9` | `T11.108.5` | open |
| `T11.114.9` | `T11.111.7` | open |
| `T11.114.9` | `T11.113.5` | done |
| `T11.114.9` | `T11.114.1` | open |
| `T11.114.9` | `T11.114.6` | open |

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
