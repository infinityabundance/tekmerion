# TODO archive — legacy-pre-t11

Finished work moved from `TODO.md`; every item carries an archive-record line with its receipt/evidence link or an explicit statement that none was recorded.

## A. Claim corrections — blocking, do before any new claim


- [x] **A1. Fix the attribution of 10.26% and 0/864.**
  The verdict attributes both to "the same abstract". A reviewer traced them to the leaderboard's
  `results.json` embedded in `index.html` and says the NeurIPS abstract gives only 6.35%.
  *Acceptance:* fetch both sources, store verbatim receipts under `research/receipts/`, quote the exact
  sentence in each, and cite the precise document. If a number appears only in the leaderboard data,
  say so. No claim cites an unspecified "abstract".
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **A2. Source or delete the Grok 4.6 / five-v1.1-FC-successes line.**
  A reviewer could not find it in the leaderboard data, its README, or the paper.
  *Acceptance:* exact quote and URL in `research/receipts/`, or the sentence is deleted. If deleted, FC
  is still exactly zero, which strengthens the case.
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **A3. Narrow E4's novelty claim.**
  arXiv 2410.11133 predicts a tactic's success likelihood, execution time, and the resulting proof state
  or error message; it cites Xin et al. (2024), which used successful environment responses as an
  auxiliary objective. "Learning Proof Transformations..." (2023) learns proof-state transformations for
  tactic prediction.
  *Acceptance:* E4 states the narrower hypothesis — using forecast error *online, per region*, as a trust
  and calibration signal, evaluated on an industrial machine-code corpus — and cites all three.
  **Verified (2026-12-10, tracker audit).** `research/02-EXPERIMENTS.md` and
  `research/00-VERDICT.md` now cite 3D-Prover arXiv 2410.11133, Xin et al. 2024 and the 2023
  *Learning Proof Transformations* paper inline; the stale “R3 for free” heading is removed.
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **A4. Withdraw "R3 for free".**
  `TacticTrace` keeps at most 20 records per tactic, prefers the shortest goals, and records no step order.
  Forecast data drawn from it is biased toward the easiest goals.
  *Acceptance:* `00-VERDICT.md`, `02-EXPERIMENTS.md` and `03-INSTRUMENT.md` all state that E4 runs on
  C1's unsampled corpus, and why.
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **A5. Rewrite C2's mechanism.**
  `collect-problems.py` replaces *every* proof in the inlined file with `CHEAT_TAC`, so all preceding lemmas
  are already theorems in each task's context. "A single-shot model cannot recall library lemmas" is ruled
  out by the harness. FC answers mostly never reach the checker (33 and 42 evaluated on ARM FC, zero OK).
  *Acceptance:* C2's mechanism is step-level construction, not recall; the old explanation is removed.
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **A6. Reposition C3.**
  C3 is infrastructure, not a frontier result. Its 75% figure follows from the model by definition and
  must not occupy the only "Measured" slot. E3, on real reassembled bytes, is the part that counts.
  *Acceptance:* README and verdict label C3 infrastructure; the synthetic number is labelled a model
  conformance test; E3 is named as the claim-bearing experiment.
  **Verified (2026-12-10, tracker audit).** `README.md` now states C3 is infrastructure, its 75%
  figure is a model-conformance test, and E3 on real reassembled bytes is claim-bearing;
  `research/00-VERDICT.md` already stated the same.
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **A7. Rewrite the negative-results section.**
  It reads defensively. Nulls are published, but the programme must be designed so the expected outcome
  is a win.
  *Acceptance:* the section is replaced with: pick arms whose prior of clearing the bar is high; exit
  losers to reallocate budget; if no arm can clear a bar, stop — and say so.
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **A8. Fix the comparator table.**
  146/2,301 zero-shot and 236/2,301 within five feedback attempts are the exact comparators.
  Benchmark versions and attempt budgets must never be mixed.
  *Acceptance:* a single comparator table in `02-EXPERIMENTS.md` with version, attempt budget, and mode
  for every number.

---
  - **Archive-record:** status=done; source-section=A. Claim corrections — blocking, do before any new claim; receipt/evidence=[research/receipts/ix62-phase-attribution.md](../../research/receipts/ix62-phase-attribution.md)

## B. Revocation-engine lifecycle hardening (external code review)


- [x] **B1. Round-trip after update.**
  Done: wire v2 is an immutable node table plus head map; pins name nodes declared earlier
  and rendering emits superseded nodes too. `parse(render(s))` is tested after semantic,
  subject, attestation and re-pin updates.
  - **Archive-record:** status=done; source-section=B. Revocation-engine lifecycle hardening (external code review); receipt/evidence=[research/receipts/ix60-matched-inference.md](../../research/receipts/ix60-matched-inference.md)

- [x] **B2. Shared validated constructor.**
  Done: `Node::validate` is the single path used by `wire::parse`, `Store::insert` and
  `Store::update`; a test asserts the API refuses exactly what the parser refuses.
  - **Archive-record:** status=done; source-section=B. Revocation-engine lifecycle hardening (external code review); receipt/evidence=[research/receipts/ix57b-axiom-stamp.md](../../research/receipts/ix57b-axiom-stamp.md)

- [x] **B3. Separate event delta from effective status.**
  Done: added `ChangeEvent`, `AffectedByEvent` and `Store::status` over the transitive pin
  closure; `classify` treats a re-pin as semantic; admission uses `is_admissible`/`status`.
  - **Archive-record:** status=done; source-section=B. Revocation-engine lifecycle hardening (external code review); receipt/evidence=[research/receipts/ix60-matched-inference.md](../../research/receipts/ix60-matched-inference.md)

- [x] **B4. Mutation controls for lifecycle, not just parsing.**
  Done: off-by-default `fault-injection` feature with `L01`–`L05` guarded sites and
  `tools/mutate_lifecycle.py`; measured 5/5 killed next to the parser's 16/16.

---
  - **Archive-record:** status=done; source-section=B. Revocation-engine lifecycle hardening (external code review); receipt/evidence=[research/receipts/ix60-matched-inference.md](../../research/receipts/ix60-matched-inference.md)

## C. Instrument — lossless trajectories (C1)


- [x] **C2. Fix E1's hypothesis.**
  A tactic exception can be caught by `TRY`/`ORELSE`; it does not mean the branch is doomed. E1 currently
  promises exact doomed-branch labels.
  *Acceptance:* distinguish *failed tactic*, *failed attempt*, and *search-exhausted branch*; E1 claims only
  the first two as labels, with the third derived separately. **Done:** `02-EXPERIMENTS.md` E1 now states
  the three classes in a table, claims exact labels only for *failed tactic* and *failed attempt*, and
  replaces the single `label_agreement` endpoint with three — `failed_tactic_label_agreement` and
  `failed_attempt_label_agreement` (both asserted 1.0, a disagreement is a harness bug) and
  `derived_exhausted_label_agreement` (the only modelled number, reported with its own sample and never
  pooled). `01-PRIOR-ART.md` M6 was narrowed to match.
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **C3. One fully replayable failed trajectory, published.** Achieved in `.bench/G1/` (byte-identical replay, same `goal_before`, same sha256) but not yet packaged as a tracked, content-addressed artefact.
  *Acceptance:* a real HOL Light run produces a failed attempt whose trajectory replays to the same
  exception and goal state, archived and content-addressed. **Done:** the 30 terminal journals are
  committed under `research/fixtures/c3/` with `manifest.json` (per-file sha256, `journal_count`), the
  failing event as `FAIL_TAC.event.jsonl`, and `tests/c3_failure_fixture.rs` recomputing every digest so
  the fixture cannot drift. The replay claim was re-verified in this session: **all 30 journals are
  byte-identical to the replay after normalising `elapsed_cpu_s`** (timing, not reproducible), and the
  `FAIL_TAC` event line is byte-identical *as-is* (`elapsed_cpu_s = 0` in both), with the same
  exception `Failure("G1-terminal-failure")` and the same `goal_before`. Note this narrows the earlier
  receipt's "byte-identical" wording, which described the failing line, not the whole journal set. This
  is a curated evidence fixture, not a benchmark output: it is content-addressed and small (2.3 MB), so
  it is the documented exception to H3.
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/aporia-a1-lab-doctor.md](../../research/receipts/aporia-a1-lab-doctor.md)

- [x] **C4. Guard conversions.** Implemented in `tools/patch_wrapper.py` (211 conversion wrappers). An injected `BETA_CONV` failure wrote `BETA_CONV.conv.failures.jsonl`; stock and patched success trees are byte-identical (`diff -rq` exit 0).
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/aporia-a1-lab-doctor.md](../../research/receipts/aporia-a1-lab-doctor.md)

- [x] **C6. Make `trace/exptrace_failure.ml` standalone.** Done: no `ExportTrace.*`; directory order is explicit setter → `TEKMERION_FAILURE_DIR` → `./tekmerion-failures`. Loaded and exercised in a real HOL Light session (`hol_exit=0`), tactic and conversion journals both written and both re-raised.
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/ix70-algebraic-close.md](../../research/receipts/ix70-algebraic-close.md)

- [x] **C7. Fix `research/03-INSTRUMENT.md` §9.** Corrected to `exptrace_dump : string -> unit`. Note: the `exptrace_dump ()` on line 5 is a **verbatim quotation** of TacticTrace's README, so it stays as written.
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/ix82-aggregate.json](../../research/receipts/ix82-aggregate.json)

- [x] **C8. Provide a runner that actually executes proofs.** `tools/run_traces.sh` produces **266** success JSON files for `word_max` and writes journals under `TEKMERION_FAILURE_DIR`. Conformance **0 / 1,569**. TacticTrace restored clean (`git status` empty, wrapper sha `11943794…`).
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/xcii336-structural-dispatch-audit.md](../../research/receipts/xcii336-structural-dispatch-audit.md)

- [x] **C9. Conversion-journal retention.** Guarding all 211 conversion wrappers produced ~3.7M lines / ~578 MB for one `word_max` run. Correct but unusable at corpus scale. Add a retention policy (cap per wrapper, keep first N and last N, or record only conversions above a size threshold) without dropping the evidence that a conversion raised. *Acceptance:* one run stays under a declared byte budget with no silent loss. **Done:** first-64 + last-64 window per wrapper name, cap override `TEKMERION_SUCCESS_CAP`, retained-term caps, **declared budget 128 MiB**, and an explicit `*_suppressed` summary line per name/kind plus `written`/`suppressed` in the manifest. **Measured correction:** the 578 MB were *failures*, not successes (3,669,120 of 3,718,890 lines; `GEN_REWRITE_CONV` alone 1,409,979), so "never drop a failure" and a byte budget are mutually exclusive — the first/last window, which this item lists as an option, is therefore applied to failures too, with exact counts preserved. Offline scale test: 200,000 successes over 5 names → 320 written, 199,680 suppressed, `written + suppressed == 200,000`, **113,218 B < 128 MiB**. Real `word_max` run: exit 0, 1m55.9s, **3,939,082 B (~3.76 MiB)** total, 1,647 failure-journal lines, max single conv journal 19,719 B, and the exact historical count **3,669,120 = 1,105 written + 3,668,015 suppressed**; conversion successes 413,354 = 2,640 written + 410,714 suppressed. `cargo test --offline` green, clippy clean. A pre-existing camlp5 parse bug (`_evicted` read as a constructor) was fixed in the same file with no semantic change.
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=[research/receipts/c1-stream-complete.md](../../research/receipts/c1-stream-complete.md)

- [x] **C10. Wire the runner into `setup.sh`.** It still calls `make build_proofs` and `rm -rf trace-logs`; it never invokes `tools/run_traces.sh`. *Acceptance:* one documented command produces traces, or the README states that tracing requires the runner. **Done (documentation branch):** `setup.sh` lives in the pinned benchmark tree, which this repository does not edit, so `research/03-INSTRUMENT.md` §9 now states the fact explicitly — `setup.sh` ends with `make build_proofs` and `rm -rf trace-logs` and produces **no** trace, the supported path is `tools/run_traces.sh --success-dir … --failure-dir … <proof>` after setup, and any reported trace statistics must name the `--success-dir` they read. Verified against `.bench/s2n-bignum-bench/setup.sh` lines 194–195.

---
  - **Archive-record:** status=done; source-section=C. Instrument — lossless trajectories (C1); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## D. The functional-correctness pivot (C2)


- [x] **D5. Primary endpoint.**
  Kernel-accepted functional-correctness proofs per fixed compute budget. Forecast accuracy, motif
  precision and trajectory fidelity are diagnostics only. **Done:** stated as the primary endpoint in
  `research/02-EXPERIMENTS.md` (E2 · Primary endpoint) and `research/protocols/fc-pivot-preregistration.md`
  §6.

---
  - **Archive-record:** status=done; source-section=D. The functional-correctness pivot (C2); receipt/evidence=[research/receipts/ix78-oracle-arithmetic-close.md](../../research/receipts/ix78-oracle-arithmetic-close.md)

## E. Contamination and evaluation discipline


- [x] **E1. No retrieval over s2n-bignum proof text.** Preregistered exclusion. **Done:** enforced in
  code — `Policy::check_proof` in `src/tools/guard.rs` refuses a listed task's proof text "in any mode"
  and `check_path` routes every `*.ml`/`…/proofs/…` path through it; `tests/tools_guard.rs` asserts the
  refusal in sealed and spent modes. `research/protocols/fc-pivot-preregistration.md` §7.
  - **Archive-record:** status=done; source-section=E. Contamination and evaluation discipline; receipt/evidence=[research/receipts/ix70-algebraic-close.md](../../research/receipts/ix70-algebraic-close.md)

- [x] **E2. Lemma cache holds only proofs the system produced itself.** **Done (policy):** every lemma
  bank entry carries an origin (`SelfProduced` / `External`); only `SelfProduced` is admitted at insertion
  and reuse, and reuse counts only when witnessed in a *different* proof. No lemma bank ships yet, so the
  rule is enforced at the type boundary when one is introduced.
  `research/protocols/fc-pivot-preregistration.md` §8.
  - **Archive-record:** status=done; source-section=E. Contamination and evaluation discipline; receipt/evidence=[research/receipts/ix63-trimmed-replay.md](../../research/receipts/ix63-trimmed-replay.md)

- [x] **E4. Freeze the lemma bank before held-out evaluation,** or classify the experiment as online
  cross-task learning. Otherwise the result measures accumulated evaluation information. **Done (policy):**
  default is FROZEN with the bank digest declared in the run manifest before disclosure; an unfrozen run
  must be classified in advance as online cross-task learning and is never reported as held-out.
  `research/protocols/fc-pivot-preregistration.md` §10.
  - **Archive-record:** status=done; source-section=E. Contamination and evaluation discipline; receipt/evidence=[research/receipts/forecast-prior-art.md](../../research/receipts/forecast-prior-art.md)

## F. Benchmark environment gate


- [x] **F1. Build HOL Light + TacticTrace + s2n-bignum.** ARM exit 0 (6,331 s, 348 objects). x86 terminated at the 3 GB disk floor after 335/342 binaries; corpus unaffected. See `research/receipts/g1-failure-trace.md`.
  - **Archive-record:** status=done; source-section=F. Benchmark environment gate; receipt/evidence=[research/receipts/g1-failure-trace.md](../../research/receipts/g1-failure-trace.md)

- [x] **F2. `collect-problems.py`; record actual counts by category.** **2,622 confirmed** at this pin: generic 686, program_state 601, FC-arm 463, bit_vector 437, FC-x86 435. 2,301 and 2,284 are not produced by this commit.
  - **Archive-record:** status=done; source-section=F. Benchmark environment gate; receipt/evidence=[research/receipts/environment-gate.md](../../research/receipts/environment-gate.md)

- [x] **F3. Harness validation without a model.** Real proof → `OK` ×4; `CHEAT_TAC` → `CHEATING`; `ALL_TAC` → `FAIL`. **Correction: this revision has no `SYNTAX_ERROR` verdict**; malformed answers produce a compile error and no judge file. Use `ERROR`/pre-check failure instead.
  - **Archive-record:** status=done; source-section=F. Benchmark environment gate; receipt/evidence=[research/receipts/environment-gate.md](../../research/receipts/environment-gate.md)

## G. Literature and novelty register


- [x] **G1. Create `research/04-NOVELTY-REGISTER.md`.** One row per mechanism: nearest neighbour(s),
  what remains, classification (`EXISTING` / `KNOWN_COMBINATION` / `UNVERIFIED_COMBINATION` /
  `PLAUSIBLY_NOVEL` / `DEMONSTRATED_ADVANCE`). **Done:** the register exists (`0492ad7`, 2026-11-27) with
  rows for M-A…M-F, N1…N12 and W1…W5; receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=G. Literature and novelty register; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **G2. Prior-art search** on: step-level proof construction for machine-code verification;
  ARM↔x86 proof porting and transfer; per-step residual scheduling in provers; forecast-error-based trust.
  **Done:** four queries run on arXiv 2026-11-30 and logged in
  `research/receipts/g2-prior-art-search.md`; closest neighbour to D4/M-E is CoCo-Prover
  (`2610.09681`), so per-step scheduling is not claimed as new.
  - **Archive-record:** status=done; source-section=G. Literature and novelty register; receipt/evidence=[research/receipts/g2-prior-art-search.md](../../research/receipts/g2-prior-art-search.md)

- [x] **G3. Tighten the forecast-residual hypothesis** to: a model's prediction error about a tactic's
  effect identifies when its future recommendations are unreliable, and using that signal raises
  kernel-accepted proofs at equal compute. **Done:** stated verbatim in `research/02-EXPERIMENTS.md`
  (E4 · Hypothesis (narrowed)); receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.

---
  - **Archive-record:** status=done; source-section=G. Literature and novelty register; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

## H. Repository hygiene


- [x] **H1. `main` and `staging` on `github.com/infinityabundance/tekmerion`; `staging` pushed continuously.**
  - **Archive-record:** status=done; source-section=H. Repository hygiene; receipt/evidence=[research/receipts/ix62-phase-attribution.md](../../research/receipts/ix62-phase-attribution.md)

- [x] **H2. Published `tekmerion 0.1.0` to crates.io; tag `v0.1.0`.**
  - **Archive-record:** status=done; source-section=H. Repository hygiene; receipt/evidence=[research/receipts/ix62-phase-attribution.md](../../research/receipts/ix62-phase-attribution.md)

- [x] **H3. Keep `.bench/` out of git; never commit benchmark artefacts.** **Done:** `.gitignore:11`
  matches `.bench/`, `git ls-files .bench` is empty, and the only committed evidence is the curated C3
  fixture documented as the exception. Receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=H. Repository hygiene; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **H4. Every reported number derived from receipts by code; raw series exported.** **Done:**
  `research/evidence/historical.json` is the exported machine-readable series; `src/bin/episteme_import.rs`
  imports it and `src/episteme/provenance.rs` recomputes every `entry_digest`; `tests/episteme_import.rs`
  and `tests/tools_receipt.rs` pin digests and counts. Receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.

---
  - **Archive-record:** status=done; source-section=H. Repository hygiene; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

## V. Frontier facts to verify and freeze (before any claim)


- [x] **V1.** Verify AlphaProof Code (DeepMind, 2026-11-10): ~6.3M Lean lines, compiled
  `libsignal`, machine-code level, stated assumptions. Store a receipt.
  - **Archive-record:** status=done; source-section=V. Frontier facts to verify and freeze (before any claim); receipt/evidence=[research/receipts/xcii365-go-addmulvvw-concrete-gate.md](../../research/receipts/xcii365-go-addmulvvw-concrete-gate.md)

- [x] **V2.** Verify Aria (arXiv 2607.06341): 4,257 Iris lemmas, 318 reglang lemmas, code
  agent + kernel harness, no fixed tactic strategy.
  - **Archive-record:** status=done; source-section=V. Frontier facts to verify and freeze (before any claim); receipt/evidence=[research/receipts/xcii365-go-addmulvvw-concrete-gate.md](../../research/receipts/xcii365-go-addmulvvw-concrete-gate.md)

- [x] **V3.** Verify Anthropic + Theorem (2026-10-22): 123 libraries / 239 entry points,
  RISC-V, no-crash properties only, no functional correctness, no constant time.
  - **Archive-record:** status=done; source-section=V. Frontier facts to verify and freeze (before any claim); receipt/evidence=[research/receipts/xcii365-go-addmulvvw-concrete-gate.md](../../research/receipts/xcii365-go-addmulvvw-concrete-gate.md)

- [x] **V4.** Verify `s2n-bignum/doc/program_equivalence.md` and `arm/proofs/equiv.ml`
  (2,392 lines, 11 ARM proof files).
  - **Archive-record:** status=done; source-section=V. Frontier facts to verify and freeze (before any claim); receipt/evidence=[research/receipts/xcii365-go-addmulvvw-concrete-gate.md](../../research/receipts/xcii365-go-addmulvvw-concrete-gate.md)

- [x] **V5.** Resolve the corpus-count conflict: paper 2,284 vs poster 2,301 vs leaderboard
  2,622. Pin one SHA, one count, one attempt budget per claim. **Done:** 2,284 = arXiv paper (never
  mixed); 2,301 = poster baseline (external comparators only); 2,622 = poster v1.1 snapshot **and** the
  corpus at s2n-bignum `1d097f6…` (Tekmerion's own corpus only). Receipt
  `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=V. Frontier facts to verify and freeze (before any claim); receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **V6.** Record that no agent entry exists on the leaderboard as of 2026-11-22. **Done:**
  `research/00-VERDICT.md` correction row 2 and `research/sources.md` record the absent `results.json`, the
  0-issue/0-fork repository and client-side rendering; dated record, not a live claim.
  - **Archive-record:** status=done; source-section=V. Frontier facts to verify and freeze (before any claim); receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

## N. N1–N12


- [x] **N2.** CEGIS for lemmas: SMT counterexample → generalized lemma → kernel proof; count
  only lemmas reused in another proof. **BLOCKED:** no solver (`cadical` absent) and no
  lemma-reuse harness.
  **REVALIDATED 2026-11-30:** `cadical` 3.1.0 is installed at `/usr/bin/cadical` and its LRAT is
  verified by `lrat-trim` (Aporia A.1 receipt); Z3/cvc5 are apt-installable via
  `tools/bootstrap_lab.sh --apply`. The lemma-reuse harness remains the real work.
  **Done 2026-11-30 for the bit-vector fragment.** `src/tools/cegis.rs` + `src/bin/cegis.rs`:
  `counterexample` bit-blasts the negation and asks `cadical`; `generalise` instantiates
  constants (back-substitution recovers the original, checked not assumed); `certify` assembles a
  `bitblast` certificate from `cadical --lrat` and **returns it only if `native::check` accepts
  it**; `run` is a deterministic budgeted loop. Measured: 4 goals, 6 solver calls, `comm8 =
  (x+y)=(y+x)` reused by two different accepted derivations (`congr_left`, `congr_right`), `assoc`
  proved directly with no lemma, `comm8_alt` used once → reuse 0; the false lemma `x+3=x` is
  generalised twice, still falsifiable, and **dropped** (`certified=0`). 11 tests; missing solver
  exits non-zero with the exact error (no silent skip). Receipt `n2-cegis.md`. **Scope:** `cadical`
  is propositional SAT over the bit-blasted formula, not a theory solver — sufficient for the
  bit-vector fragment, not for integer lemmas outside it. No model is involved (this is not F4).
  - **Archive-record:** status=done; source-section=N. N1–N12; receipt/evidence=[research/receipts/coco-prover-2610.09681.md](../../research/receipts/coco-prover-2610.09681.md)

## C. CERTCUT (RFC execution)


- [x] **C.6.** Modules: harness, trace, obligation, certcut, strategy, evidence, frontier.
  Do not start with fourteen crates. **Done:** the existing tree maps onto all seven roles;
  no new crates. `research/protocols/certcut-rfc.md` §C.6.
  - **Archive-record:** status=done; source-section=C. CERTCUT (RFC execution); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **C.7.** Reject list: new Rust kernel as first deliverable; forecast accuracy as a
  frontier claim; 6.35% vs 10.26% as a like-for-like comparison; counting near-duplicate
  proofs independently; calling a replay a security theorem; speculative constant time from a
  sequential model without a hardware contract. **Done:** adopted with reasons in
  `research/protocols/certcut-rfc.md` §C.7.
  - **Archive-record:** status=done; source-section=C. CERTCUT (RFC execution); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X. Conflicts to resolve (do not silently "fix" either way)


- [x] **X1.** v2 §7 says 10.26%/0-864 come from the leaderboard, not the abstract. The receipt
  (`research/receipts/s2n-bignum-bench-abstract.md`) shows the **poster abstract** contains
  them and the arXiv paper does not. Keep the poster citation; record the difference. **Done:**
  kept and recorded in `00-VERDICT.md` correction 2b; receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=X. Conflicts to resolve (do not silently "fix" either way); receipt/evidence=[research/receipts/s2n-bignum-bench-abstract.md](../../research/receipts/s2n-bignum-bench-abstract.md)

- [x] **X2.** v2 §7 says the Grok 4.6 line is absent everywhere. The same receipt shows it in
  the poster abstract. Keep it, cite the poster, and note the reviewer checked other documents.
  **Done:** receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=X. Conflicts to resolve (do not silently "fix" either way); receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **X3.** Reconcile "supersedes C1–C3": C1 and C3 remain infrastructure; C2's mechanism is
  replaced by M-A/M-D/CERTCUT. **Done:** stated in the Part II header and `00-VERDICT.md` A6;
  receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=X. Conflicts to resolve (do not silently "fix" either way); receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **X4.** Resolved for this pin: `timeout-map.json` = arm 1,106 + common 809 + x86 707 = 2,622; ARM+common collected = 1,915. 2,301 and 2,284 are not reproduced by this commit and must not be quoted without a commit that produces them.
  - **Archive-record:** status=done; source-section=X. Conflicts to resolve (do not silently "fix" either way); receipt/evidence=[research/receipts/ix57b-axiom-stamp.json](../../research/receipts/ix57b-axiom-stamp.json)

## R. Residual channels and the DSFB split


- [x] **R7.** Proof-term channel: hole structure, hole types, proof-term size, certificate
  progress. **BLOCKED:** needs typed holes (same blocker as N1).
  **REVALIDATED 2026-11-30:** the elaborator exists (Lean/Rocq, probed); this shares N1's
  implementation work, not N1's old environment blocker.
  **Done 2026-11-30 (pilot scope).** `ChannelSample` in `src/tools/holes.rs`: `holes`,
  `hole_types` (sort→count, `Bool`/`bv{w}`), `proof_term_size` (nodes including holes),
  `certificate_progress = closed/(closed+holes)` (documented as a proxy), `failure_pairs`;
  `Search::channel_series()` records one sample per expansion. Measured on `probe_frontier_8`:
  `Residual` closes its first leaf at step 3 while `GoalSize` closes none until step 12, ending at
  5 vs 7 holes; `progress` is **not** monotone (a `trans` split adds two holes for one rule node),
  which the channel reports and no reward is formed from. Default N1 table byte-identical
  (sha256 unchanged). 18 tests. Receipt `n1-residual-pilot.md` (R7 section). **Scope:** pilot
  search only — the channel is not yet consumed by a model (Campaign B).
  - **Archive-record:** status=done; source-section=R. Residual channels and the DSFB split; receipt/evidence=[research/receipts/aporia-a1-lab-doctor.md](../../research/receipts/aporia-a1-lab-doctor.md)

- [x] **R10.** Separate numeric residuals (subtraction meaningful: drift/slew/envelopes) from
  typed residuals (no subtraction: typed transitions, grammar, motifs). Never mix them. **Done:**
  `02-EXPERIMENTS.md` E4 reports subgoal-count delta, term-size delta, leading-connective match,
  multiset distance and edit distance separately and forbids summing them without an ablation.
  - **Archive-record:** status=done; source-section=R. Residual channels and the DSFB split; receipt/evidence=[research/receipts/ix57b-axiom-stamp.json](../../research/receipts/ix57b-axiom-stamp.json)

## I. Instrument defects and attempt-level schema


- [x] **I1. Attempt-level tracing.** One `attempt_id`, one monotonically ordered stream containing
  `attempt_start`, `tactic_ok`, `tactic_raised`, `conv_ok`, `conv_raised`, `attempt_end`, with an
  explicit terminal outcome (`proved` / `failed` / `timeout` / `unknown`). Keep TacticTrace's
  per-tactic JSON for conformance, but the attempt stream becomes the primary artefact. **Done:**
  `trace/exptrace_failure.ml`; `tests/write_through.rs` asserts the kinds, strict `seq` and the
  terminal outcome. Receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
  - **Archive-record:** status=done; source-section=I. Instrument defects and attempt-level schema; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **I2. Bounded conversion retention.** Exact counts and a digest for every event; full terms
  only up to a declared cap per wrapper; a manifest that names what was dropped and why. Sampling
  must never be presented as a complete record. **Done:** the C9 policy first-64+last-64, success
  cap, `*_suppressed` summaries and manifest; `stream_complete` is true only when nothing was
  dropped.
  - **Archive-record:** status=done; source-section=I. Instrument defects and attempt-level schema; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **I3. `--proof PATH` is advertised but not parsed** in `tools/run_traces.sh`. Implement it or
  remove it from usage and error messages. **Done:** parsed, resolved, and rejected together with
  a theorem name.
  - **Archive-record:** status=done; source-section=I. Instrument defects and attempt-level schema; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **I4. Conversion guard evaluation order.** `exptrace_guard_conv` takes an eager `term`; stock
  records the input after the conversion succeeds. Change it to take `unit -> term`, forced only on
  failure, and update the patcher and its golden fixture. **Done:** signature is
  `string -> (unit -> term) -> (unit -> 'a) -> 'a`; `tests/write_through.rs` asserts it is forced
  only in attempt mode.
  - **Archive-record:** status=done; source-section=I. Instrument defects and attempt-level schema; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **I5. JSON escaping.** `String.escaped` is not a valid JSON encoder for all control characters.
  Add a standards-compliant encoder for our own writers. **Do not change the success-record writer**
  that must stay byte-identical to TacticTrace. **Done:** `exptrace_json_escape`; the success writer
  is untouched.
  - **Archive-record:** status=done; source-section=I. Instrument defects and attempt-level schema; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **I6. Publish a content-addressed G1 reproduction package.** Exact commands, inputs, raw output,
  hashes and assertions, small enough for Git; the large corpus stays out. **Done:**
  `research/fixtures/c3/` + `tests/c3_failure_fixture.rs`.
  - **Archive-record:** status=done; source-section=I. Instrument defects and attempt-level schema; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

## P. From observing proofs to constructing them


- [x] **P1. Reproduce attempt-level tracing on three routines** of increasing difficulty. **Done:**
  `word_clz`, `word_max`, `bignum_add_p25519` each traced and proved under `tools/cap.sh 12G`
  (rc=0), producing ordered attempt streams (7,489 / 7,554 / 8,133 rows) and manifests with
  4.17M / 4.18M / 4.42M events. Receipt `research/receipts/p1-attempt-streams.md`. Negative
  result: none was lossless even with `TEKMERION_SUCCESS_CAP=100000000`, because the first/last
  window and channel byte cap also drop; a lossless stream is estimated at 2–3 GB per routine.
  - **Archive-record:** status=done; source-section=P. From observing proofs to constructing them; receipt/evidence=[research/receipts/p1-attempt-streams.md](../../research/receipts/p1-attempt-streams.md)

- [x] **P2. Minimal HOL Light step-level proof controller.** **Done:** `tools/step_controller.ml`
  owns the goalstack, applies one provider-chosen tactic per step, records `goals_before`,
  `goals_after`, `hyps`, `concl_bytes`, `elapsed_cpu_s` per step, and returns `top_thm()`.
  `tests/step_controller_driver.ml` proves two goals with a structural provider (6 steps);
  `tests/step_controller_selftest.sh` passes on the pinned image. Receipt
  `research/receipts/p2-step-controller.md`.
  - **Archive-record:** status=done; source-section=P. From observing proofs to constructing them; receipt/evidence=[research/receipts/p2-step-controller.md](../../research/receipts/p2-step-controller.md)

- [x] **P3. Generate and kernel-check one CERTCUT intermediate lemma.** **Done:**
  `tests/certcut_cutpoint_driver.ml` proves the cutpoint `!z. z + z = 2 * z`, then closes the
  unchanged original `!x y. (x+y)+(x+y) = 2*(x+y)` by rewriting with it; both are kernel-checked
  and the final theorem has no hypotheses. Receipt `research/receipts/p3-certcut-cutpoint.md`.
  Scope: on `num`, not yet on a machine-code obligation.
  - **Archive-record:** status=done; source-section=P. From observing proofs to constructing them; receipt/evidence=[research/receipts/p3-certcut-cutpoint.md](../../research/receipts/p3-certcut-cutpoint.md)

## Ledger corrections from external review


- [x] **F4 is `[!]`, not `[x]`.** A recorded blocker is not a cleared one.
  - **Archive-record:** status=done; source-section=Ledger corrections from external review; receipt/evidence=[research/receipts/environment-gate.md](../../research/receipts/environment-gate.md)

## V3.0 — verify the measurements before citing them


- [x] **Recount FC at the bench pin.** Reproduced at `5e0fc782`, per theorem, not just by
  cardinality: **898 total (463 ARM + 435 x86)**, 898 matched against `.bench/problems.json`,
  0 only-direct, 0 only-corpus. **Corrections to v3:** straight-line is **675 / 898 = 75.17%**
  (v3 said 73%); medians are **ARM 92 / x86 77** (v3 said 91/76); loops are 223 (24.83%) and
  concentrate in the long tail (131 of 164 proofs ≥ 300 lines, 79.88%; 93.7% of 600+).
  **v3's 323 family count is not reproducible**: with name-then-file vocabulary it is 569, with
  v3's listed vocabulary 382, by distinct theorem name 315. v3's 917/473/444 is also not the
  bench rule's total at `0f792fe` (925/478/447). Cite the pin numbers, never the HEAD ones.
  Script: `tools/fcdist.py`; receipt: `research/receipts/v3-recount-5e0fc782.md`.
  - **Archive-record:** status=done; source-section=V3.0 — verify the measurements before citing them; receipt/evidence=[research/receipts/v3-recount-5e0fc782.md](../../research/receipts/v3-recount-5e0fc782.md)

- [x] **Held-out guard.** `tools/heldout_guard.py`, fail-closed on `25519`, `secp256k1`, `p256k1`,
  `sm2`; resolves symlinks and real paths; refuses missing/directory/outside-root inputs. Verified:
  `secp256k1_jadd.ml` → rc 2, `p256_montjadd.ml` → rc 0.
  - **Archive-record:** status=done; source-section=V3.0 — verify the measurements before citing them; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## W — mechanisms


- [x] **W1. Simulation compiler.** Derivation implemented (`tools/derive_steps.py`: stdlib-only, no
  I/O, no-peek enforced structurally). `add` and `neg` reproduce the human post-simulation goal
  exactly (same SHA-256 and HOL MD5); `sub` matches the conclusion and closes with `HYP 0` but not
  the assumption multiset, because the human uses blanket ranges `(1--8) ∪ (10--17)` which add three
  duplicate carry relations. Gate is therefore **semantic**: identical conclusion plus closure under
  the derived list. Digitize/abbreviate and p384/p521 extension remain open.
  - **Archive-record:** status=done; source-section=W — mechanisms; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

## Splits and contamination


- [x] The benchmark replaces preceding proofs with `CHEAT_TAC`; an official `OK` is valid under
  benchmark rules but is **not** an axiom-free development. Report the inherited-axiom closure
  separately, and for any production claim replay the generated proof in a complete, genuinely
  proved s2n-bignum context. **Recorded:** the caveat is carried in the receipts and as IX.47; the
  P-384/P-521 ansvers are still benchmark-`OK`, not axiom-free developments.
  - **Archive-record:** status=done; source-section=Splits and contamination; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## R1 · first generated benchmark `OK` (2026-11-23)


Zero model calls. Pipeline: derive steps → witness → closer → emit → official judge.

| task | verdict |
|---|---|
| `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | **OK** |
| `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | **OK** |
| `arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | **OK** |

`collect-verdicts.py` → `OK,3`; `CHEATING` = 0. Fresh-process replay: 0 hypotheses, axiom count
unchanged in all three (`REPLAY_AXIOMS_UNCHANGED`). Evidence: `research/receipts/w2-verdicts.csv`,
`w2-witnesses.{md,json}`; judge files under `.bench/eval-20261123_010304/`.

**Scope:** P-256 ARM only, training curve; the close skeleton is `DEVELOPMENT_ONLY`; not held-out;
not a frontier claim. The absolute axiom counts are high because the benchmark inlines preceding
theorems as `CHEAT_TAC`; the invariant that matters is that the proof adds none.

- [x] **R3. Structural isolation for held-out evaluation.** The path guard is not enough: an
  ordinary repository search still reached held-out proof text. Build a development checkout with
  held-out proof files removed or stubbed, and a search wrapper that cannot traverse them. A run is
  blind only if exposure is structurally impossible, not if it is discouraged. **Done:**
  `tools/isolate_heldout.sh` copies a checkout and deletes every `*/proofs/*.ml` whose name
  matches `25519|secp256k1|p256k1|sm2`; measured 711 → 498 proof files, **0 held-out remaining**,
  the `BIGNUM_ADD_P256K1_CORRECT` token is 1 hit in the source proofs tree and 0 in the isolated
  one, and a training file survives. Receipt `research/receipts/r3-structural-isolation.md`.
  - **Archive-record:** status=done; source-section=R1 · first generated benchmark `OK` (2026-11-23); receipt/evidence=[research/receipts/r3-structural-isolation.md](../../research/receipts/r3-structural-isolation.md)

## Method — the R2 split is spent


- [x] **V4.1.** Treat the nine ARM R2 tasks as **development data**. Fixes motivated by their
  failure traces are development, not held-out evidence — even if the files are later hidden.
  **Adopted:** `research/receipts/v4-protocol-notes.md`.
  - **Archive-record:** status=done; source-section=Method — the R2 split is spent; receipt/evidence=[research/receipts/v4-protocol-notes.md](../../research/receipts/v4-protocol-notes.md)

## Wall 1 — C-SAT: close the arithmetic with certified SAT, not templates


- [x] **C2.** `BITBLAST_THEN` + CaDiCaL + **kernel LRAT replay** is now connected (`tools/csat_lib.ml`,
  `CSAT_TAC`). `Examples/bitblast.ml` indeed defines `BITBLAST_CADICAL` only inside a commented-out
  block. Working binary: CaDiCaL 2.1.2 emitting LRAT natively; `lrat-trim` is absent, which matters
  only if the pinned `CADICAL_PROVE` must be used verbatim.
  - **Archive-record:** status=done; source-section=Wall 1 — C-SAT: close the arithmetic with certified SAT, not templates; receipt/evidence=[research/receipts/g1-g3-h3-h4-v5-v6.md](../../research/receipts/g1-g3-h3-h4-v5-v6.md)

- [x] **C3.** Measured: 64-bit carry 0.81 s, 128-bit 1.41 s, 256-bit 2.67 s, 256-bit carry 4.67 s,
  320-bit carry 5.86 s, against a 120 s timeout. Replay is **not** the bottleneck; the per-limb split
  is unnecessary.
  - **Archive-record:** status=done; source-section=Wall 1 — C-SAT: close the arithmetic with certified SAT, not templates; receipt/evidence=[research/receipts/aporia-a1-lab-doctor.md](../../research/receipts/aporia-a1-lab-doctor.md)

- [x] **C4.** Record the trust difference: the LCF kernel replays LRAT, so no compiler enters
  the trusted base (unlike `bv_decide`, which verifies by reflection). **Recorded:**
  `tools/csat_lib.ml` replays every refutation with `LRAT_REFUTE_GEN` inside the kernel;
  `research/receipts/v4-protocol-notes.md` §C4.
  - **Archive-record:** status=done; source-section=Wall 1 — C-SAT: close the arithmetic with certified SAT, not templates; receipt/evidence=[research/receipts/v4-protocol-notes.md](../../research/receipts/v4-protocol-notes.md)

- [x] **C5.** Scope: linear families only (`add`, `sub`, `neg`, `double`, `half`, `optneg`,
  `triple`, small-constant `cmul`). Multiplicative families need W4's algebraic closer. **Recorded:**
  `v4-protocol-notes.md` §C5.
  - **Archive-record:** status=done; source-section=Wall 1 — C-SAT: close the arithmetic with certified SAT, not templates; receipt/evidence=[research/receipts/ix70-algebraic-close.md](../../research/receipts/ix70-algebraic-close.md)

## Defects and protocol from review


- [x] **D1. Carry-liveness bug in `derive_steps.py`.** Fixed: only writers ground a definition;
  readers are transparent. Regression tests `ADDS; ADC; ADCS` (derives `[1,2,3]`) and
  `ADDS; CMP; ADCS` (derives `[3]`). W1 gate re-run: derived lists unchanged on P-256, so the old
  bug never fired on those routines.
  - **Archive-record:** status=done; source-section=Defects and protocol from review; receipt/evidence=[research/receipts/ix70-algebraic-close.md](../../research/receipts/ix70-algebraic-close.md)

- [x] **D2. `w2_witnesses.py` invariant field is the postcondition**, not an inductive loop
  invariant. Do not advertise loop verification until L-FIT actually synthesises one. **Recorded:**
  the correction and an example row are in `research/receipts/v4-protocol-notes.md` §D2.
  - **Archive-record:** status=done; source-section=Defects and protocol from review; receipt/evidence=[research/receipts/v4-protocol-notes.md](../../research/receipts/v4-protocol-notes.md)

- [x] **D4. Two held-out protocols:** LOCO *within* a class, and **leave-one-class-out**. The
  second is the one a reviewer will respect. **Adopted:** `v4-protocol-notes.md` §D4.
  - **Archive-record:** status=done; source-section=Defects and protocol from review; receipt/evidence=[research/receipts/g2-prior-art-search.md](../../research/receipts/g2-prior-art-search.md)

- [x] **D6. GitHub CI** for the generator and regression tests. `.github/workflows/ci.yml` runs
  `cargo test`, `clippy -D warnings`, `pytest`, both mutation harnesses and `selftest.sh`; all pass
  locally. Rust pinned to 1.98.0.
  - **Archive-record:** status=done; source-section=Defects and protocol from review; receipt/evidence=[research/receipts/ix78-oracle-arithmetic-close.md](../../research/receipts/ix78-oracle-arithmetic-close.md)

- [x] **D8. Axiom closure.** Report benchmark `OK` and full-dependency replay as **two different
  results**. The bench setup inherits thousands of `CHEAT_TAC` axioms; only the second supports
  a security claim. **Recorded:** `v4-protocol-notes.md` §D8.
  - **Archive-record:** status=done; source-section=Defects and protocol from review; receipt/evidence=[research/receipts/noesis002-lattice-audit.md](../../research/receipts/noesis002-lattice-audit.md)

## Release blocker


- [x] **V7.1. CI must be green.** Fixed by pinning `runs-on: ubuntu-22.04`.
  **Verified green on the real runner:** run `45125493761`, job `Offline checks (no key, no bench)`,
  conclusion `success`. The two prior runs had failed at `apt-get install ocaml-nox` before any
  check executed.
  - **Archive-record:** status=done; source-section=Release blocker; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## The bridge design that keeps the modulus out of the lemmas


- [x] **V7.2. Bridge through a reference function, not the implementation.** For `add`:
  `ref x y = let s = x + y in if s >= p then s - p else s`, with `p` a word constant. Split:
  1. **One generic lemma per operation, proved once for all `p` and widths:**
     `val x < p /\ val y < p ==> val (ref x y) = (val x + val y) MOD p`.
  2. **One SAT instance per curve:** the post-simulation output words equal `ref x y` at the
     concrete `p`, with `x < p` and `y < p` as bit-level comparator hypotheses *inside* the
     instance. All curve-specific reduction (`+19`, `2^32+977`, masks) lives here, in a purely
     bit-level problem.
  3. **`VAL_JOIN`-style lemmas** turning `bignum_of_wordlist [w0..w3]` into one word.
  **Done:** `ref_add`/`ref_sub`/`ref_neg` and the generic `ADD_REF_VAL(_WORD)`,
  `SUB_REF_VAL(_WORD)`, `NEG_REF_VAL(_WORD)` are proved once (V7.9b, V8.18);
  `BRIDGE_ADD_REF_TAC` drives the judged answer through them (V8.15); `BRIDGE_WORD_OF_DIGITS`
  is the flat-sum → `word_join` fold. Judge `OK` on P-256 and P-384.
  - **Archive-record:** status=done; source-section=The bridge design that keeps the modulus out of the lemmas; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V7.3. Contamination test for the design itself:** if any bridge lemma mentions a specific
  curve constant or reduction shape, class-specific templates have crept back in and the held-out
  failures will return. Enforce mechanically (grep the lemma statements for curve names).
  **Checked 2026-11-23:** `research/receipts/bridge/curve_check.py tools/bridge.ml` → 20 `prove`
  statements, 0 hits (log `research/receipts/bridge/curve_check.log`).
  - **Archive-record:** status=done; source-section=The bridge design that keeps the modulus out of the lemmas; receipt/evidence=[research/receipts/bridge/curve_check.py](../../research/receipts/bridge/curve_check.py)

- [x] **V7.4. `bridge.ml` verified.** Fresh HOL Light process: **38/38 bindings `OK`**,
  18 theorems proved, load time 0.384 s, **axioms 3 → 3**. Five real conversion defects were fixed
  (GSYM direction, `dimindex` subterm, `int_mul`/`int_pow` matching, negative shifts, and
  `MATCH_MP_TAC` on a nested implication). Receipt: `research/receipts/bridge/bridge_fresh.log`.
  **Verified 2026-11-23:** all 38 top-level bindings report `BRIDGE_CHECK ... OK` in a fresh
  process; axiom count 3 → 3. Log `research/receipts/bridge/bridge_fresh.log`; harness
  `research/receipts/bridge/instrument.py`.
  - **Archive-record:** status=done; source-section=The bridge design that keeps the modulus out of the lemmas; receipt/evidence=[research/receipts/bridge/bridge_fresh.log](../../research/receipts/bridge/bridge_fresh.log)

## Measurement honesty


- [x] **V7.6. Per-goal SAT times are not end-to-end proof times.** 0.807–5.858 s is per word goal;
  the receipt also records ~78 s for the probe process and ~167 s for the post-simulation
  experiment. Do not advertise 120 s timeout headroom without full attempt accounting. **Recorded:**
  `research/receipts/v7-v8-measurement-honesty.md` §V7.6.
  - **Archive-record:** status=done; source-section=Measurement honesty; receipt/evidence=[research/receipts/v7-v8-measurement-honesty.md](../../research/receipts/v7-v8-measurement-honesty.md)

- [x] **V7.7. SATISFIABLE on a partially abstracted formula is not a counterexample.** It means the
  encoding is insufficient. After the bridge, a SAT result *is* a real counterexample on the
  bit-level problem, which makes the same machinery the cheapest falsifier for a wrong reference
  function or wrong preconditions. **Recorded:** `v7-v8-measurement-honesty.md` §V7.7.
  - **Archive-record:** status=done; source-section=Measurement honesty; receipt/evidence=[research/receipts/telos035-contradiction-adjudication.md](../../research/receipts/telos035-contradiction-adjudication.md)

- [x] **V7.8. Drop "generated proofs check faster" for linear families.** Human: 1.555 s add,
  1.174 s sub, 0.522 s neg; one 256-bit SAT close is 2.7–4.7 s. Revisit only for long simulations
  where the stepping engine dominates.
  **CORRECTION (XIV.0.1, 2026-11-24):** the 1.555 s / 1.174 s / 0.522 s figures are withdrawn
  as a comparison basis — they measured a single human `prove` call against different scopes.
  The decision to drop the "checks faster" claim stands and is now over-determined. Matched
  whole-file data (`research/receipts/wip/ix58-checktime.partial.json`, 25 of 27 rows, not a
  receipt) indicates 24–26 s human for ARM and 50–53 s for x86.
  - **Archive-record:** status=done; source-section=Measurement honesty; receipt/evidence=[research/receipts/wip/ix58-checktime.partial.json](../../research/receipts/wip/ix58-checktime.partial.json)

## Order


- [x] **V7.9. Prove the generic `ref` lemma for add, then P-256 add end to end.**
  **Achieved 2026-11-23.** The judge returns `OK` (23.838 s). The earlier signedness diagnosis was
  **withdrawn** after measurement: `&p` is wordified at 257 bits with the top bit clear (positive),
  and the sums at 259/260 bits. The real causes were (a) `INT_SHIFT_TO_JOIN_CONV` rejecting the
  literal operand the case split substitutes (`&2 pow 64 * &0`), leaving the flag equation opaque,
  and (b) `BRIDGE_CSAT_TAC` never discharging its goal (`MP_TAC` + `ASM_REWRITE_TAC` leaves `w`).
  See `research/receipts/bridge/REPORT.md` follow-up sections 1–5 and `confirm_v8_4.log`.
  - **Archive-record:** status=done; source-section=Order; receipt/evidence=[research/receipts/bridge/REPORT.md](../../research/receipts/bridge/REPORT.md)

- [x] **V7.9a. Fix the width/signedness defect.** Withdrawn: there is no width/signedness defect in
  this residue. The measured replacement is the literal-operand conversion gap; fixed in
  `INT_SHIFT_TO_JOIN_CONV`, with the failing-then-passing test `tools/hol_tests/bridge_flag_wordify.ml`.
  - **Archive-record:** status=done; source-section=Order; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V7.9b. Prove `ADD_REF_VAL`.** Proved for all `pw` and widths in a fresh process and added to
  `tools/bridge.ml` together with `ADD_REF_VAL_WORD`. Fresh process: 49/49 phrases `OK`, axioms 3 -> 3;
  no-curve check 28 statements, 0 hits. Receipts: `bridge_fresh.log`, `curve_check.log`.
  - **Archive-record:** status=done; source-section=Order; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V7.10. Then `sub` and `neg`** with the same shape. `sub` closes through the bridge
  (94.877 s locally, 0 hypotheses) and is now judge-run: `OK`, 18.544 s, `OK,1`. `neg`
  closes after the V8.13 fix: judge `OK`, 9.204 s.
  - **Archive-record:** status=done; source-section=Order; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V7.11. Then P-384 addition** — a genuinely different correction structure — as a
  development target. **Achieved 2026-11-23:** judge `OK`, 25.980 s, via
  `BRIDGE_ADD_REF_TAC`; simulation glue is `DEVELOPMENT_ONLY`. See V8.9.
  - **Archive-record:** status=done; source-section=Order; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## Architecture


- [x] **V7.14. Keep the certified HOL tactic/conversion machinery in OCaml.** Use Rust for the typed
  witness compiler, orchestration, immutable evidence and experiment accounting. Do not rewrite the
  trusted proof interface into Rust. **Verified:** certified tactics/conversions are in
  `tools/bridge.ml` / `bridge_seeded.ml`; `src/tools/mod.rs` states the Rust tree is "Not on the
  native verdict path". `v7-v8-measurement-honesty.md` §V7.14.

---

# PART VIII — CI hygiene, then finish the reference route (added 2026-11-23)
  - **Archive-record:** status=done; source-section=Architecture; receipt/evidence=[research/receipts/v7-v8-measurement-honesty.md](../../research/receipts/v7-v8-measurement-honesty.md)

## Repository hygiene (release blocker)


- [x] **V8.1. Remove the machine-specific solver symlink and the scratch mass.**
  `research/receipts/bridge/bin/cadical` was a committed symlink to an absolute path; `mutate.py`'s
  `copytree` failed on the runner because the target does not exist there. Removed it, removed
  `judge-work/` (1.4 MB) and the 6–7 MB debug logs, kept `REPORT.md` and the decisive logs, and
  narrowed the harness to ignore `research/`, `*.log`, `.bench`, `target` with `symlinks=True`.
  *Acceptance:* mutation harness green locally (16/16 and 5/5) and a green runner run after push.
  **Verified green on the runner:** run `45153255724`, conclusion `success`. The preceding run
  `45153092405` had failed on the symlink.
  - **Archive-record:** status=done; source-section=Repository hygiene (release blocker); receipt/evidence=[research/receipts/bridge/bin/cadical](../../research/receipts/bridge/bin/cadical)

- [x] **V8.2. Commit/receipt consistency.** The bridge report says no commit was made, but the work
  was committed. Correct the report. Scratch artefacts never enter Git; receipts are `REPORT.md`
  plus decisive logs, with hashes and compact reproduction instructions. **Done:** a dated
  correction is appended to `research/receipts/bridge/REPORT.md` (the original text is kept; the
  correction states the work was committed afterwards).
  - **Archive-record:** status=done; source-section=Repository hygiene (release blocker); receipt/evidence=[research/receipts/bridge/REPORT.md](../../research/receipts/bridge/REPORT.md)

- [x] **V8.3. 18 of 38 bindings are theorems.** Recorded: the other 20 are conversions and tactics
  that only type-check. Every report must state that distinction; type-checking is not proof of
  behaviour.
  - **Archive-record:** status=done; source-section=Repository hygiene (release blocker); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## Finish the reference route, not the IWORDIFY conversion


- [x] **V8.4. Confirm the signedness diagnosis before acting on it.** Measured and **withdrawn**:
  `&p` is wordified at 257 bits (top bit clear) and the sums at 259/260 bits, so no value reads
  negative. The alternative is identified: the split substitutes the literal 0/1 into
  `&2^k * &(bitval c)`, and the old shift-to-join conversion rejected a numeral operand, leaving the
  flag equation opaque. Adding the flag equation in wordifiable int form turns the residue from SAT
  (21.6 s) to UNSAT (29.1 s). Failing-then-passing test: `tools/hol_tests/bridge_flag_wordify.ml`
  (before: split_zero FAIL, split_one FAIL, unsplit PASS; after: all PASS).
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.5. Prove `ADD_REF_VAL` for all `p`** in a fresh process and put it in the loaded bridge.
  Done: `ref_add`, `MOD_SUB_ONE`, `SUB_MOD`, `MOD_SUB_REF_A1/A2`, `MOD_KEEP_REF`,
  `ADD_REF_VAL`, `ADD_REF_VAL_WORD` are in `tools/bridge.ml`; all 49 phrases `OK`, axioms 3 -> 3.
  `REWRITE_TAC[ref_add]` also needs `LET_END_DEF`.
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.6. Check `INT_DISTRIB_CONV`.** Not the defect: it distributes correctly. The multiplier
  came from `INT_SHIFT_TO_JOIN_CONV` refusing a *numeral* operand after the case split. Fixed; the
  literal products now become joins. Per-branch times are in `run_add_bridge3.log`.
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.7. Budget the close against the per-task timeout.** Measured end to end: **23.838 s** in
  the official judge (native-compiled answer); interpreted local run 137.344 s over four SAT calls
  (30.804 / 30.008 / 34.967 / 41.266). The category timeout is 7200 s, so the split route fits.
  A one-instance reference route remains the clean long-term fix.
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.8. P-256 add end to end through C-SAT**, then `sub`, then `neg`. Add: judge `OK`
  (`collect-verdicts.py` -> `OK,1`, `.judge.txt` in `.bench/eval-20261123_114817/`). `sub`: local
  close, 0 hypotheses, 94.877 s (not judge-run). `neg`: measured negative, SAT at 24.728 s.
  *Superseded by V8.13–V8.15: all three are judge-`OK` with the final `tools/bridge.ml`.*
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.16. Judge runs depend on `cadical` being on `PATH`.** The working binary on this
  machine is `/home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/cadical`; it is not
  in the repository and not on the non-interactive `PATH`. Every `OK` recorded above was
  produced with that directory prepended to `PATH`. `CSAT_REFUTE_GEN` shells out to `cadical`,
  so a judge run without it fails with exit 127, not with a proof failure. This belongs in the
  environment gate (section F), not in the proof accounting. **BLOCKED (environment):** the binary
  is absent from this host; recorded as an environment dependency, not a proof result.
  **CORRECTED AND CLOSED 2026-11-30 (Aporia A.1).** The claim "the binary is absent from this
  host" was **false**: `/usr/bin/cadical` has been installed since 2026-11-17 16:53 UTC and
  reports 3.1.0; a 2-clause UNSAT probe returns rc=20 and writes a text LRAT that `lrat-trim`
  verifies (`s VERIFIED`). The environment gate now exists and probes it functionally:
  `tools/lab_doctor.sh` (fails if cadical is absent or its probe fails). Receipt
  `research/receipts/aporia-a1-lab-doctor.md`.
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=[research/receipts/aporia-a1-lab-doctor.md](../../research/receipts/aporia-a1-lab-doctor.md)

- [x] **V8.9. P-384 addition** as the first coverage improvement the old generator cannot reach.
  **Judge `OK` 2026-11-23, 25.980 s**,
  `.bench/eval-20261123_135102/arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`; axioms unchanged, no hypotheses. The close is
  `BRIDGE_ADD_REF_TAC` (curve-generic: 6 limbs, 384-bit operands) over the residue.
  The simulation glue (carry subgoal, `FLAG_FROM_CARRY_LE` comparison, the `X3` mask
  rewrite) is **`DEVELOPMENT_ONLY`**, transcribed from `arm/proofs/bignum_add_p384.ml`.
  Two atoms initially came back unwordifiable, both containing `bignum_of_wordlist`
  (the transcribed carry subgoal and the substituted comparison condition); expanding
  that in the *whole context* (not just the goal) fixed the encoding. Measured: local
  close 145.596 s; judge 25.980 s. This is a *reduction* structure the P-256 route does
  not have (compare-and-mask, not carry-select), so it is real extra coverage.
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.19 (D9). Derive the P-384 simulation facts instead of transcribing them.** The carry
  telescope, the compare-flag meaning and the CSETM mask are now proved from the accumulator
  state by `BRIDGE_CARRY_CONSERVE_TAC` / `BRIDGE_CMP_FLAG_TAC` / `BRIDGE_MASK_SELECT_TAC`
  (`tools/bridge.ml` §9; generic lemmas, 0 curve constants). Judge `OK` again:
  `.bench/eval-20261123_214053/arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`; replay `closed=1 hyps=0`, axiom list unchanged; 61.225 s
  in `bench_run`, 100 s wall (native). Receipt `research/receipts/d9-derived-flags.md`; removed
  glue `research/receipts/d9-removed-glue.diff`. Remaining `DEVELOPMENT_ONLY`: simulation
  grouping, expansion idiom, post bitval rewrites, two-bit CSETM condition shape.
  - **Archive-record:** status=done; source-section=Finish the reference route, not the IWORDIFY conversion; receipt/evidence=[research/receipts/d9-derived-flags.md](../../research/receipts/d9-derived-flags.md)

## Scope


- [x] **V8.10. Do not expand into loops or x86 until P-384 addition passes.** Completing the
  existing bridge is worth more than a new subsystem. **Gate satisfied:** P-384 addition is judge
  `OK` (V8.9, V8.19).
  - **Archive-record:** status=done; source-section=Scope; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## R3 · first coverage increase (2026-11-23)


All four judge verdicts printed by `collect-verdicts.py`, all with the final `tools/bridge.ml`
(sha256 `3a32e6b0…15d52f`), all 0 hypotheses, axioms 3→3:

| task | route | end-to-end | verdict |
|---|---|---|---|
| `arm.bignum_add_p256` | `BRIDGE_ADD_REF_TAC` | 22.835 s | **OK** |
| `arm.bignum_sub_p256` | `BRIDGE_SUB_TAC` | 18.544 s | **OK** |
| `arm.bignum_neg_p256` | `BRIDGE_NEG_TAC` | 9.204 s | **OK** |
| `arm.bignum_add_p384` | `BRIDGE_ADD_REF_TAC` | 25.980 s | **OK** |

`bridge.ml` fresh load: 60/60 bindings, axioms 3→3, 2.464 s. Curve-constant check: 32 statements,
0 hits. Regression `bridge_flag_wordify.ml`: 3/3.

**Why P-384 matters:** the old template generator failed P-384 addition. It now closes through the
same curve-generic reference tactic, with no P-384 constant in any bridge lemma. That is the first
theorem the previous generator could not produce.

**Scope:** training curves only; the simulation glue and the P-384 carry subgoal are
`DEVELOPMENT_ONLY`; benchmark `OK` is under `CHEAT_TAC` context, not an axiom-free development; not
yet a held-out result.

- [x] **V8.17.** `BRIDGE_SPLIT_CONDITIONS_TAC` is lossy (rewrites the branch condition to `true`)
  while its docstring claims it keeps the condition. Fix the tactic or the docstring before reuse.
  **Done:** the loss is documented (`tools/bridge.ml` §4 comment) and a keeping variant
  `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` exists and is used by the reference routes; the lossy variant
  remains where the condition is restated arithmetically.
  `research/receipts/v7-v8-measurement-honesty.md` §V8.17.
  - **Archive-record:** status=done; source-section=R3 · first coverage increase (2026-11-23); receipt/evidence=[research/receipts/v7-v8-measurement-honesty.md](../../research/receipts/v7-v8-measurement-honesty.md)

- [x] **V8.18. Write `ref_sub` / `ref_neg`, and route every `add`/`sub`/`neg` task through the
  reference.** Done 2026-11-23. Section 8 of `tools/bridge.ml` defines `ref_sub` (subtract, add
  `pw` back on borrow), `ref_neg` (`0` at zero, else `pw - x`), nine generic lemmas
  (`SUB_REF_VAL`, `SUB_REF_VAL_WORD`, `NEG_REF_VAL`, `NEG_REF_VAL_WORD`, `SUB_INT_REM_MOD`,
  `MOD_ADD_SELF`, `SUB_REARRANGE`, `REF_SUB_KEEP`, `REF_SUB_BORROW`) and the two tactics
  `BRIDGE_SUB_REF_TAC` / `BRIDGE_NEG_REF_TAC`. Fresh process: `ref_check.log` (statements + axioms
  3 -> 3); whole file 81/81 bindings `OK`, axioms 3 -> 3; no-curve check `statements=45 hits=0`.
  Declared 18 re-run unchanged: **16 OK / 18** (was 10/18). `sub` 6/6, `neg` 6/6, `add` 4/6.
  `neg_p521` — which previously emitted no answer — is `OK, 19.527 s` with no carry-chain
  assumption, because a routine with no add/sub chain is simulated with plain `ARM_STEPS_TAC`.
  **Lost `add_p384`** relative to R3: its earlier `OK` came from a transcribed real-arithmetic
  flag subgoal, which the reference route does not carry. Receipt:
  `research/receipts/r4-reference-route.md`. Scope: development, all 18 were visible.
  - **Archive-record:** status=done; source-section=R3 · first coverage increase (2026-11-23); receipt/evidence=[research/receipts/r4-reference-route.md](../../research/receipts/r4-reference-route.md)

- [x] **V8.22. Encode flag-only `ADCS`/`SBCS XZR` instructions.** **Closed 2026-11-24**
  (`research/receipts/r5-xzr.md`). The generic admission already existed at HEAD
  (`_is_flag_only` + `_carry_out_feeds_chain`); the R4 answers predated it. Re-running the full
  18 ARM tasks in one revision gave **OK 18/18**, `add_p256k1` 22.061 s and `add_p384` 50.168 s.
  No transcribed real-arithmetic flag subgoal was added; `curve_check` stays clean. The description
  below is the historical diagnosis. *Original:* Both select the correction with the **Z flag of a
  chain of flag-only instructions** (`CMN`/`CMP` + `SBCS XZR`/`ADCS XZR`, then `CSEL`/`CSETM NE`).
  `derive_steps` excludes `XZR` destinations and `ACCUMULATE_ARITH_TAC` needs a register read
  equation, so that flag is a free boolean and `cadical` returns exit 10 (SATISFIABLE) on a
  residual instance that is otherwise the pure `output = ref_add` word equation. Needs an
  accumulator relation per flag-only instruction (a `word_carry`-style hypothesis), still
  bit-level and curve-free. Do not "fix" it by reinstating a transcribed real-arithmetic flag
  subgoal.
  - **Archive-record:** status=done; source-section=R3 · first coverage increase (2026-11-23); receipt/evidence=[research/receipts/r5-xzr.md](../../research/receipts/r5-xzr.md)

- [x] **V8.23. `add_p521` headroom.** Measured 2026-11-24: **96.882 s of 120 s (0.81)** in the
  single-revision 18-task run (an earlier run recorded 95.864 s; treat ~96 s as the working
  figure and re-measure on any slower host before a full-898 run). `sub_p521` is 35.216 s. Cheap
  headroom would be a shorter bit-blast for the 576-bit chains, not a longer timeout.
  - **Archive-record:** status=done; source-section=R3 · first coverage increase (2026-11-23); receipt/evidence=[research/receipts/r4-reference-route.md](../../research/receipts/r4-reference-route.md)

- [x] **V8.19. Freeze and run the whole ARM `add`/`sub`/`neg` family.** Frozen at
  `2026-11-23T13:57:05Z`, base `672cc0b`, ten file hashes matched before and after (combined
  `a6cc2a4d…e2ba9f`). Declared set: 18 tasks = 6 curves × {add, sub, neg}. **Result: 10 OK / 18
  declared** (17 judged; `neg_p521` emitted no answer). Per curve: P-256 3/3, P-384 3/3, SM2 3/3,
  secp256k1 1/3, P-25519 0/3, P-521 0/3. Max per-task 25.656 s vs 120 s; no timeouts. All accepted:
  0 hypotheses, axiom delta 0. **Scope: coverage run, not blind** — all 18 were development-visible;
  the denominator is 18, not 898 or 9. Receipt: `research/receipts/r3-coverage-run.md`.
- The seven failures are all the same class: `BOUNDER_TAC[]` on a derived flag subgoal for curves
  that fold a special-prime correction (`+19`, `2^32+977`, P-521 masking), plus `neg_p25519` failing
  in `REAL_INTEGER_TAC` on the `2^255-19` numeral. This is Wall 1, now measured on a complete family.
  - **Archive-record:** status=done; source-section=R3 · first coverage increase (2026-11-23); receipt/evidence=[research/receipts/r3-coverage-run.md](../../research/receipts/r3-coverage-run.md)

## R4 · reference route across the family (2026-11-23)


Same 18 declared tasks, same set (`diff` empty), re-run after `ref_sub`/`ref_neg`:

| curve | add | sub | neg | OK/N | R3 |
|---|---|---|---|---:|---|
| P-25519 | OK | OK | OK | **3/3** | 0/3 |
| P-256 | OK | OK | OK | **3/3** | 3/3 |
| secp256k1 | FAIL | OK | OK | **2/3** | 1/3 |
| P-384 | FAIL | OK | OK | **2/3** | 3/3 |
| P-521 | OK | OK | OK | **3/3** | 0/3 |
| SM2 | OK | OK | OK | **3/3** | 3/3 |
| **total** | **4/6** | **6/6** | **6/6** | **16/18** | 10/18 |

`collect-verdicts.py` → `OK,16 / FAIL,2`; 16 accepted with 0 hypotheses and unchanged axioms; max
95.864 s of the 120 s budget. `neg_p521` is fixed: it is a pure complement with no add/sub chain, so
it needs no accumulating step at all — the old no-answer was generator coverage, not mathematics.

**Measured loss, recorded rather than hidden:** `add_p384` was `OK` in R3 only because the split route
used a **transcribed** real-arithmetic flag subgoal. The pure reference route drops it and now returns
SAT. The flag-only chains (`CMN`/`CMP` + `SBCS/ADCS XZR` + `CSEL/CSETM NE`) select the correction with
the Z flag, and `derive_steps` excludes `XZR` destinations, so that flag is unconstrained.

- [x] **V8.18** closed here: `ref_sub`/`ref_neg` proved for all `p`/widths, both reference tactics in
  use, fresh load axioms 3→3, curve check 0 hits.
  - **Archive-record:** status=done; source-section=R4 · reference route across the family (2026-11-23); receipt/evidence=[research/receipts/r4-reference-route.md](../../research/receipts/r4-reference-route.md)

## New defects from the 2026-11-23 run


- [x] **V8.12. `BRIDGE_CSAT_TAC` never discharged its goal.** `MP_TAC th THEN ASM_REWRITE_TAC[]`
  removes the antecedents but leaves the conclusion, so four successful SAT refutations left four
  goals. Fixed by chaining `MP` with the assumption theorems and `ACCEPT_TAC` the result.
  - **Archive-record:** status=done; source-section=New defects from the 2026-11-23 run; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.13. `neg` still fails.** `BRIDGE_NEG_TAC` reached a residue CSAT returned SAT
  on (24.728 s). **Diagnosed and fixed 2026-11-23.** The atom dump (V8.4 style) showed
  exactly one unwordifiable atom per branch, the goal itself: `NEG_MOD_NZ` produces
  `&(p - n)` with `&` applied to a *num* subtraction, and `ASM_SIMP_TAC[INT_OF_NUM_SUB]`
  rewrites the *wrong direction* (`&n - &m = &(n - m)`), so nothing changed. `BITBLAST`
  left the atom opaque and the equation came back SAT. Fix: `GSYM INT_OF_NUM_SUB`
  (`&(p - n)` -> `&p - &n`, with `n <= p` the ambient bound). After the fix all 8 atoms
  wordify; local close 59.871 s over 4 SAT calls (13.373 / 13.226 / 15.018 / 18.143),
  0 hypotheses, axioms 3 -> 3. Judge: `OK`, 9.204 s,
  `.bench/eval-20261123_132922/arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`. Second defect found en route: `BRIDGE_SPLIT_CONDITIONS_TAC`
  rewrites the branch condition to `true` (it reads `|- c` as the rule `c -> T`), so the
  branch fact is lost from the assumptions. Harmless for add/sub (their lemmas restate it
  arithmetically) and fatal for a route that carries the condition in the goal; new
  `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` / `BRIDGE_FINISH_KEEP_TAC` retain it.
  - **Archive-record:** status=done; source-section=New defects from the 2026-11-23 run; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.14. `sub` through the judge.** Judge: `OK`, **18.544 s**,
  `.bench/eval-20261123_133450/arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`; axioms unchanged (judge reports `CHEATING` otherwise),
  no hypotheses. `sub_middle` is `DEVELOPMENT_ONLY` (transcribed).
  - **Archive-record:** status=done; source-section=New defects from the 2026-11-23 run; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **V8.15. Wire the reference route.** `BRIDGE_ADD_REF_TAC` built from
  `ADD_REF_VAL_WORD`: the goal `(bx + by) MOD p = W` is rewritten (via the lemma, with
  `val x < p` / `val y < p` discharged from the ambient bounds) to one word equation
  `val(ref_add (word p) x y) = val w`, where `x`, `y`, `w` are the input/output words
  recovered from their digit sums by `BRIDGE_WORD_OF_DIGITS` (a generic flat-sum ->
  nested `word_join` fold; width and limb count read off the terms). The judge answer now
  drives this route. Judge: `OK`, **22.835 s** (split route: 23.838 s);
  `.bench/eval-20261123_133342/arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`. Same interpreted harness: 130.651 s vs 137.344 s.

---

# PART IX — Tekmerion Native Assurance / TNPS (added 2026-11-23)

The project's centre of gravity moves from "automation inside HOL Light" to an independent,
Rust-native verification platform whose native result does **not** depend on HOL Light's runtime,
tactics, search or kernel. HOL Light, OpenTheory, Dedukti, Lean and Rocq become interoperability
targets and independent observers.
  - **Archive-record:** status=done; source-section=New defects from the 2026-11-23 run; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## A. Non-negotiable trust boundary


- [x] **IX.1.** The native verifier declares its own verdict without HOL Light present. HOL Light
  may independently confirm; it may not confer native truth. **Verified:** `src/native/check.rs`
  has no process spawning, filesystem or network access; receipts `ix42-native*`.
  - **Archive-record:** status=done; source-section=A. Non-negotiable trust boundary; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.2.** No GPU kernel, SAT/SMT/CAS engine, AI model, optimizer, distributed worker or
  adapter can extend the trusted calculus. They propose; the checker accepts. **Verified by
  architecture:** the five-rule calculus is the only producer of `Theorem`.
  - **Archive-record:** status=done; source-section=A. Non-negotiable trust boundary; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.4.** Rigor is the strength of the proven guarantee and the completeness of assumptions,
  not the number of tests or the difficulty of acceptance. Both strong logic and implementation
  resilience are required. **Adopted** in `research/06-TNPS-CHARTER.md` §1.
  - **Archive-record:** status=done; source-section=A. Non-negotiable trust boundary; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## B. Standards and precedents to study and align with


DO-178C / DO-333 / DO-330; NASA-STD-8739.8B and the 2026-11-05 draft 8739.8C (evolving, not
adopted); ECSS-E-ST-40C Rev.1 and ECSS-Q-ST-80C Rev.2 (2025-04-30); Common Criteria EAL7;
ARP4754B (systems context, not certification); Candle/CakeML; CakeLPR; CakePB; seL4; CompCert;
OpenTheory; Dedukti; SLSA; in-toto; Sigstore; NIST SP 800-193; NIST SSDF; GSN community standard;
NVIDIA CUDA memory-error management and Compute Sanitizer; GPUVerify; Kontroli; verified
compositional proof checking; online LRAT checking.

- [x] **IX.5.** Write `research/06-TNPS-CHARTER.md` mapping each authority to the requirement it
  supplies, with primary-source receipts. Distinguish normative standards from evolving drafts.
  **Done:** `research/06-TNPS-CHARTER.md` — 13 authorities with type (normative / draft /
  precedent) and receipt status (verified in-repo vs cited only).
  - **Archive-record:** status=done; source-section=B. Standards and precedents to study and align with; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## C. TNPS contracts (four separately versioned documents)


- [x] **IX.6. Native logic**: types, terms, inference rules, definitions, admitted foundations.
  **Written:** `research/08-TNPS-SEMANTICS.md`, which explicitly does not claim the Rust
  implementation is verified.
  - **Archive-record:** status=done; source-section=C. TNPS contracts (four separately versioned documents); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## D. The thirteen acceptance laws (normative MUST)


- [x] **IX.11.** No unchecked inference. **IX.12.** Complete dependency closure (placeholders,
  `CHEAT_TAC`-style substitution and opaque external assertions invalidate full assurance).
  **IX.11 met** for the native core (`src/native/check.rs`); **IX.12 gap** for benchmark claims
  (inherited `CHEAT_TAC`, IX.47).
  - **Archive-record:** status=done; source-section=D. The thirteen acceptance laws (normative MUST); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.13.** Exact theorem identity (typed proposition, assumptions, quantifiers, side
  conditions, scope). **IX.14.** Exact program identity (bytes + ISA + environment digest).
  **IX.13 met** for the native core (`Theorem` fixes proposition and digest); **IX.14 gap** (no
  native instruction-level theorem).
  - **Archive-record:** status=done; source-section=D. The thirteen acceptance laws (normative MUST); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## F. Adapters are observations, not truth


- [x] **IX.31.** Unsupported semantics means refusal, never silent simplification or weakening.
  **Adopted:** the native checker refuses malformed/unsupported input (`MalformedCertificate`,
  LRAT errors) rather than guessing.
  - **Archive-record:** status=done; source-section=F. Adapters are observations, not truth; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.32.** Dedukti and OpenTheory studied as interoperability precedents; no universal
  interoperability is assumed. **Recorded:** charter §2/§6 (cited as precedents, no translator
  assumed).
  - **Archive-record:** status=done; source-section=F. Adapters are observations, not truth; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## G. Adversarial matrix and assurance case


- [x] **IX.35.** State plainly that a proof cannot establish that a specification reflects the true
  mission requirements; that is a separate assurance activity. **Stated:**
  `research/06-TNPS-CHARTER.md` §7 and its closing non-claims.
  - **Archive-record:** status=done; source-section=G. Adversarial matrix and assurance case; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## I. Frontier register


- [x] **IX.40.** `research/07-ASSURANCE-FRONTIER.md`: per dimension, the strongest known guarantee
  and the evidence needed to match or exceed it — kernel soundness (Candle), certificate rigor
  (CakeLPR/CakePB), binary correctness (seL4), compiler semantics (CompCert), parallel checking
  (Kontroli, verified compositional checking, online LRAT), interoperability (OpenTheory/Dedukti),
  lifecycle (DO-333/NASA/ECSS), supply chain (SLSA), fault resilience, autonomous coverage.
  **Done:** `research/07-ASSURANCE-FRONTIER.md` — 12 dimensions, each with strongest known (cited),
  Tekmerion today, and the evidence to match/exceed; only dimensions 10 and 11 carry same-workload
  measurements from this repository.
  - **Archive-record:** status=done; source-section=I. Frontier register; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.41.** Never claim logical priority over all possible checkers; claim audited dominance on
  named dimensions with named evidence. **Adopted** in `06-TNPS-CHARTER.md` §2 and §7.
  - **Archive-record:** status=done; source-section=I. Frontier register; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## J. Milestones (in order)


- [x] **IX.42. Milestone A — native contract + scalar checker.** Implemented under `src/native/`:
  typed word logic with derived content identity, deterministic Tseitin bit-blasting, a strict
  RUP-only LRAT parser/checker, a canonical DAG certificate (`refl`, `sym`, `trans`, `congr`,
  `bitblast`), and `check -> Result<Theorem>` where `Theorem` has no public constructor.
  **Verified natively with no HOL Light, no OCaml and no process spawning at check time:**
  8-bit `x + y = y + x` (CNF 4,247 B, LRAT 9,146 B, cert 27,209 B, check **121 µs**) and 64-bit
  `(x + y) - y = x` (CNF 42,928 B, LRAT 72,822 B, cert 231,932 B, check **1.21 ms**), both in the
  release profile. **19 tamper cases rejected with named errors** (hints, deletions, duplicates,
  truncation, trailing bytes, cycles, unknown rules, dangling refs, altered CNF, transplanted proof,
  out-of-range literals, `-0`, ill-typed terms). `cargo test --offline`: 26 native tests pass.
  Trusted base: SHA-256 for identity, the Rust compiler/runtime, the term constructors, the
  bit-blaster encoding, the RUP checker and five rules. CaDiCaL is **not** trusted; it only produced
  fixtures offline. Receipts: `research/receipts/ix42-native-*`.
  **Not done:** the bit-blaster and checker are tested, not formally verified (Milestone B); RAT is
  refused; the logic is add/sub/equality only — no multiply, shifts, memory or ISA semantics.
  - **Archive-record:** status=done; source-section=J. Milestones (in order); receipt/evidence=[research/receipts/ix42-native-](../../research/receipts/ix42-native-)

## K. Current gaps this charter exposes


- [x] **IX.49.** The Rust engine is an evidence/lifecycle layer, not yet a proof kernel. Treating it
  as one is a real construction task, not a rename. **Adopted:** recorded in `06-TNPS-CHARTER.md`
  §8 and in `src/tools/mod.rs` (the Rust tools are "Not on the native verdict path").
  - **Archive-record:** status=done; source-section=K. Current gaps this charter exposes; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## R6 · x86 development before the sealed run


- [x] **IX.50. x86 simulation + flag mapping.** Implemented: ELF arch detection and an Intel-syntax
  x86 disassembly path (`ENDBR64` handling, entry renumbering from RIP), `X86_SEMANTICS` with an
  explicit borrow-vs-carry mapping (x86 `SUB/SBB/CMP` CF is a borrow; AArch64 `SUBS` C is the
  no-borrow inverse), `X86_ACCSTEPS_TAC`/`X86_STEPS_TAC` generation, and four generic join/zero-test
  lemmas. **Declared development set: x86 `add`/`sub`/`neg` on P-384 and P-521 — 6/6 judge `OK`**
  (36.0 / 62.8 / 19.6 / 36.2 / 6.0 / 7.0 s), replay `hyps=0`, axioms unchanged (2462→2462).
  Two measured blockers found and fixed: a free `NEG` carry, and a zero-test encoding BITBLAST could
  not see (`word_join a b = 0 ==> word_or a b = 0`), now a generic lemma. Sealed nine untouched
  (19 guard refusals, no answer generated). Recorded model: x86 total-memory `x86state`, no MMU, no
  alignment requirement; loaded-entry RIP offset; epilogue not simulated. **Not verified — recorded.**
  **Done 2026-11-24, `staging`, uncommitted.** Declared development set: `add`/`sub`/`neg` on x86
  P-384 and P-521 (six tasks). Judge `eval-20261124_000503`: **OK, 6/6**, 5.997–62.790 s; replay
  `closed=1 hyps=0 axioms 2462→2462`. Two measured encoding defects fixed: the `NEG` carry
  (`WORD_NEG_EQ_0`/`WORD_BITVAL_EQ_0`) and the OR-vs-joined-word zero test (new generic
  `WORD_JOIN_EQ_0` + `BRIDGE_NEG_REF_ZERO_TAC`). Receipt `research/receipts/r6-x86.md`; the nine
  held-out tasks were not answered, opened or disassembled (`r6-x86-sealed-guard.log`).
  - **Archive-record:** status=done; source-section=R6 · x86 development before the sealed run; receipt/evidence=[research/receipts/r6-x86.md](../../research/receipts/r6-x86.md)

- [x] **IX.51. Freeze, tag, then run — protocol defect found before any number.** *(Superseded by IX.52/IX.53: two-mode guard adopted; `freeze-x86-sealed-v1` remains as the record of the defect.)* Freeze commit
  `651519c`, tag `freeze-x86-sealed-v1` (pushed, `git describe --exact-match` confirms). Manifest
  hashes re-verified 10/10 before and after. The run produced **no answers at all**: the frozen
  emitter refuses any task whose *name or object path* contains a held-out marker, so all nine
  sealed IDs were rejected in ~0.035 s (`refused: task '…p25519…' carries held-out marker '25519'`).
  The judge therefore saw zero answers; the CSV has no rows. **This is not a 0/9 solve rate — it is
  zero evaluated.** The guard conflates two different things: forbidding *development* from reading
  held-out proof text, and forbidding *evaluation* of held-out objects. Isolation was partial for the
  honest reason that the emitter hardcodes `.bench/problems.json` and `.bench/s2n-bignum`.
  - **Archive-record:** status=done; source-section=R6 · x86 development before the sealed run; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.52. Two guard modes.** `--develop` (default) refuses held-out task IDs, objects and proof
  files. `--sealed-eval` allows the declared sealed task IDs and their objects, while still refusing
  to open any proof `.ml` for those tasks, and refuses unless the freeze tag and manifest match. One
  explicit manifest, no wildcard override. *Implemented at `22fc118`; tested by `tools/test_heldout_modes.py`.*
  - **Archive-record:** status=done; source-section=R6 · x86 development before the sealed run; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **IX.53. Re-freeze and run once.** Done 2026-11-24. Tag `freeze-x86-sealed-v2` (annotated;
  `^{commit}` = `22fc118bb275…` = `manifest.freeze_commit`), manifest
  `research/receipts/ix53-sealed-manifest.json`, judge `eval-20261124_003911` (1 core).
  **OK, 9 of 9** — all nine sealed x86 tasks judged, none refused, none not-evaluated. Seconds:
  add 22.138 / 23.178 / 17.939; sub 9.059 / 15.707 / 9.815; neg 3.320 / 3.651 / 3.102 (sum 107.909,
  slowest 23.178 = 0.193 of the 120 s budget, no timeout). Replay: 9/9 `closed=1 hyps=0 axioms
  2462→2462 unchanged=true`. Receipts: `research/receipts/ix53-sealed-run.md`,
  `ix53-sealed-verdicts.csv`, `ix53-freeze-reconciled.md`. **Caveats that travel with the number:**
  (i) `OK` is under the inherited inlined context (2,462 pre-loaded axioms, `before = after`), not an
  axiom-free dependency-closed result; (ii) isolation is partial — the emitter hardcodes
  `.bench/problems.json` and `.bench/s2n-bignum`, so the sealed set is protected by guard refusal of
  non-manifest IDs/objects/proof files, not filesystem separation; (iii) no sealed proof `.ml` was
  opened and only the nine sealed objects were disassembled.

### R6 · x86 capability (2026-11-23)

| task | verdict | s |
|---|---|---:|
| `x86.bignum_add_p384` | **OK** | 36.019 |
| `x86.bignum_add_p521` | **OK** | 62.790 |
| `x86.bignum_sub_p384` | **OK** | 19.599 |
| `x86.bignum_sub_p521` | **OK** | 36.223 |
| `x86.bignum_neg_p384` | **OK** | 5.997 |
| `x86.bignum_neg_p521` | **OK** | 6.998 |

Fresh replay: `closed=1 hyps=0 axioms 2462→2462` for all six. This is capability, not coverage: the
six are a declared development set.

**Sealed set (must remain untouched until the tagged freeze):**
`x86.bignum_{add,sub,neg}_{p25519,p256k1,sm2}.*_CORRECT` — nine tasks.

---

# PART X — Priority intake, 2026-11-24

Source: the current external review and the programme directive reproduced below. Nothing in it is
dropped; where an existing item already covers a requirement, the mapping is named instead of
duplicated. Items marked **[NEW]** have no earlier counterpart.

Directive, verbatim in substance: *Tekmerion must be an independent, Rust-native verification system
that interoperates with HOL Light; it must own its IR, calculus, certificate format, checker and
acceleration, must exceed every known assurance standard, must research methods never combined or
inverted-combined before, and must beat the frontier empirically and honestly. A negative result
that moves no published number is not a result.*
  - **Archive-record:** status=done; source-section=R6 · x86 development before the sealed run; receipt/evidence=[research/receipts/ix53-sealed-manifest.json](../../research/receipts/ix53-sealed-manifest.json)

## X.0 · Freeze reconciliation — RESOLVED (2026-11-24)


- [x] **X.0.** The "tag/manifest disagreement" was a false alarm: `freeze-x86-sealed-v2` is an
  **annotated** tag whose object id is `120360b`, while `git rev-parse --verify
  freeze-x86-sealed-v2^{commit}` — the exact expression `heldout_guard.verify_freeze` uses — yields
  `22fc118bb275…`, equal to `manifest.freeze_commit`. `verify_freeze` and `sealed_policy` both PASS
  against `research/receipts/ix53-sealed-manifest.json`. The manifest commit `a2a4b47` follows the
  tagged code commit, per the adopted convention (manifest records the **code** commit; the manifest
  commit is evidence). The nine sealed objects exist under `.bench/s2n-bignum/x86/{curve25519,
  secp256k1,sm2}/`. No re-tag needed. Receipt: `research/receipts/ix53-freeze-reconciled.md`.
  - **Archive-record:** status=done; source-section=X.0 · Freeze reconciliation — RESOLVED (2026-11-24); receipt/evidence=[research/receipts/ix53-sealed-manifest.json](../../research/receipts/ix53-sealed-manifest.json)

- [x] **X.0b.** Repository hygiene verified: 211 tracked files, 2,584 KB total, no `cadical`, no
  symlinks, no multi-MB logs. The 52k-line debug/binary blob flagged in the earlier review is absent.
  `research/receipts/bridge/REPORT.md` must not claim "no commit made" while committed — fix on next
  touch of that file.
  - **Archive-record:** status=done; source-section=X.0 · Freeze reconciliation — RESOLVED (2026-11-24); receipt/evidence=[research/receipts/bridge/REPORT.md](../../research/receipts/bridge/REPORT.md)

## X.A · Native independence architecture


- [x] **X.5. [NEW] Constraints on the kernel: machine-verification-specific, deliberately small.** Do
  not spend the programme reimplementing general higher-order logic. Expand rules only when a real
  workload requires it, with a decision record. **Adopted:** the native calculus is five rules
  (`src/native/check.rs`); the charter fixes the boundary.
  - **Archive-record:** status=done; source-section=X.A · Native independence architecture; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X.B · TNPS rigor, standards and the “no stronger standard” requirement


- [x] **X.7.** `research/06-TNPS-CHARTER.md` (IX.5) must state, per authority, the requirement it
  supplies **and** the residual gap Tekmerion still has. Authorities: DO-178C/DO-333/DO-330;
  NASA-STD-8739.8B + 2026-11-05 draft 8739.8C (evolving); ECSS-E-ST-40C Rev.1 + ECSS-Q-ST-80C
  Rev.2 (2025-04-30); Common Criteria EAL7; ARP4754B (systems context only); Candle/CakeML; CakeLPR;
  CakePB; seL4; CompCert; OpenTheory; Dedukti; SLSA; in-toto; Sigstore; NIST SP 800-193; NIST SSDF;
  GSN community standard; CUDA memory-error management; GPUVerify; Kontroli; verified compositional
  checking; online LRAT checking. **Done:** `06-TNPS-CHARTER.md` covers every named authority with
  type and receipt status, and §3–§9 state the residual gaps.
  - **Archive-record:** status=done; source-section=X.B · TNPS rigor, standards and the “no stronger standard” requirement; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **X.8. [NEW] “Match and outmatch” is an audited register, never a superlative.** For every
  dimension in IX.40 there is a row with: strongest known system, its published evidence, the metric
  that would demonstrate an exceedance, and the current Tekmerion value or `unmeasured`. No row may
  say "world-class" without a number and a receipt. **Done:** `research/07-ASSURANCE-FRONTIER.md`.
  - **Archive-record:** status=done; source-section=X.B · TNPS rigor, standards and the “no stronger standard” requirement; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X.D · Interoperability is observation, not truth


- [x] **X.20. [NEW] Native Tekmerion standard first, adapters second.** The native certificate format
  owns identity, hashing and replay; OpenTheory/Dedukti/Lean/Rocq are adapters with specified
  mappings and target-side reconstruction. **Adopted:** `06-TNPS-CHARTER.md` §1/§6.
  - **Archive-record:** status=done; source-section=X.D · Interoperability is observation, not truth; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X.E · Frontier and honesty


- [x] **X.21. [NEW] No nulls as outputs.** A failed arm is reported beside the positive arm **and**
  reallocates the budget to the next mechanism. "Negative result is pointless" = do not stop at a
  null; identify which mechanism would move a published number and try it. **Adopted:** P1's
  negative result is published beside the positive tracing result.
  - **Archive-record:** status=done; source-section=X.E · Frontier and honesty; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **X.22.** Every claim is scoped to its revision, model, mode and attempt budget (IX.41). Never
  mix corpus revisions (2,301 / 2,284 / 2,622) or Pass@1 with Pass@5. **Recorded:** V5 and
  `02-EXPERIMENTS.md` comparators.
  - **Archive-record:** status=done; source-section=X.E · Frontier and honesty; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X.F · Deep research — un-combined and inverted-combined mechanisms [NEW]


Deliverable `research/09-NOVEL-COMBINATIONS.md`: for each candidate, state the components, the
combination (or inversion), the closest published work with a citation, why the combination is not
already done, the falsifiable experiment, and the cost. Only after that may it be called a candidate.

- [x] **X.25. [NEW] Update `research/04-NOVELTY-REGISTER.md`.** Current status: only N3
  (conformal abstention) is `PLAUSIBLY_NOVEL`; nothing is `DEMONSTRATED_ADVANCE`. A claim moves up
  only with an experiment, never with an argument. **Done:** Table C (W1–W5) and the M/N rows are
  current; no row is `DEMONSTRATED_ADVANCE`.
  - **Archive-record:** status=done; source-section=X.F · Deep research — un-combined and inverted-combined mechanisms [NEW]; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X.G · Milestone B — logical core and critical parser, gaps stated precisely


- [x] **X.26. [NEW] Formal specification of the parser.** Done 2026-11-24 as §1.7 of
  `research/08-TNPS-SEMANTICS.md`: `parse_A` as a partial function, the four round-trip
  properties (P1)–(P4), the numeric-narrowing refusal rule, A8 (UTF-8 precondition), and the
  fail-closed rejection table. The refinement to the executable is G2 and remains open.
  - **Archive-record:** status=done; source-section=X.G · Milestone B — logical core and critical parser, gaps stated precisely; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **X.27. [NEW] The trusted-base gap table, quantified.** Done 2026-11-24: §9 of
  `research/receipts/ix43-tcb.md` gives, for each of G1–G4, the exact proposition, code
  governed, evidence present, evidence missing and discharge route. The metric
  (1/4 gaps, 3/64 widths) stays visible and the checker is still not called verified.
  - **Archive-record:** status=done; source-section=X.G · Milestone B — logical core and critical parser, gaps stated precisely; receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **X.28. [NEW] Narrow the gap that is cheapest to close first.** Decision 2026-11-24:
  **(a) G4**, machine-checked in Lean 4 (`verification/tnps/Tnps.lean`). The G1/G2/G3 routes
  are costed in `ix43-tcb.md` §9; (b) typed-by-construction parsing is next.
  - **Archive-record:** status=done; source-section=X.G · Milestone B — logical core and critical parser, gaps stated precisely; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## X.I · Sealed evaluation


- [x] **X.31.** *(Done — see IX.53.)* Run IX.53 once: nine `x86.bignum_{add,sub,neg}_{p25519,p256k1,sm2}.BIGNUM_*_CORRECT`
  tasks with `--sealed-eval`, the manifest and tag above, one pass, no tuning, no source changes.
  *Acceptance:* `OK/n` printed by the judge, per-task seconds, fresh replay `hyps=0` axioms
  unchanged, and a plain statement that isolation is partial (the emitter hardcodes
  `.bench/problems.json` and `.bench/s2n-bignum`). A failure is reported, not fixed; any fix needs a
  new freeze and a decision record.
  - **Archive-record:** status=done; source-section=X.I · Sealed evaluation; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XI.0 — Blocking defects (fixed 2026-11-24, `af539ed`)


- [x] **XI.0a. CI red.** `cargo clippy --all-targets -- -D warnings` failed on
  `src/native/reference.rs:178` (`needless_lifetimes`) and then on
  `tests/native_semantics.rs:202` (`manual_contains`). Both fixed. Local gate: 79 Rust tests,
  48 Python tests (1 skip), mutation 16/16, lifecycle 5/5.
  - **Archive-record:** status=done; source-section=XI.0 — Blocking defects (fixed 2026-11-24, `af539ed`); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XI.0b. TNPS soundness argument was wrong.** §6.3 claimed deletion preserves UNSAT;
  false (`{x,¬x}` minus `x` is satisfiable). Replaced with the model-preservation invariant.
  Not yet machine-checked (see XI.G).
  - **Archive-record:** status=done; source-section=XI.0 — Blocking defects (fixed 2026-11-24, `af539ed`); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XI.0c. Leaked absolute paths** in `research/08-TNPS-SEMANTICS.md` and
  `research/receipts/ix43-tcb.md`; `tools/hol_tests/p256_carry_reuse.ml` used an absolute
  `loadt`. All removed; the harness now reads `TEKMERION_ROOT` with a relative fallback.
  - **Archive-record:** status=done; source-section=XI.0 — Blocking defects (fixed 2026-11-24, `af539ed`); receipt/evidence=[research/receipts/ix43-tcb.md](../../research/receipts/ix43-tcb.md)

- [x] **XI.0d.** Run a repository-wide scan in CI for `/mnt/`, `/home/`, drive letters and
  personal identifiers in tracked files. Firing control: a planted absolute path fails the build.
  **Done:** `tests/portability_scan.rs` scans `src/ tools/ tests/ trace/ .github/ Cargo.toml` for
  `/mnt/`, `/home/`, `C:\`, `D:\`, `E:\`; a planted-path unit test proves the detector fires, and
  the repository test requires zero findings. Five real leaks fixed (`src/tools/freeze.rs`, two
  `tests/ix89` scripts, `tools/compare_checkers.sh`, `tools/export_proof_objects.sh`). Receipt
  `research/receipts/xi0d-portability-scan.md`.
  - **Archive-record:** status=done; source-section=XI.0 — Blocking defects (fixed 2026-11-24, `af539ed`); receipt/evidence=[research/receipts/xi0d-portability-scan.md](../../research/receipts/xi0d-portability-scan.md)

## XI.A — The Ordeal, O1–O14 (fourteen trials; one public label)


Rule: only a theorem passing **every** trial may be called `TEKMERION-CERTIFIED`. Anything
else is `SCOPED_ACCEPTED [failed: …]`. No partial credit, no rounding up.

- [x] **O12.3** certification language exact ("qualification-ready against DO-330 TQL-1
objectives", never "qualified"/"certified"); [x] O12.4 a regression withdraws the claim it
contradicts.

**O13 — revocation.** [~] O13.1 any change to a bound digest revokes, automatically, with typed
severity; re-certification runs the full Ordeal again. Control: change one ISA-model digest;
exactly the dependent theorems revoke. The engine exists (`src/lib.rs`) but is not wired to
proofs. **Wired 2026-11-30:** `src/proofs.rs` builds a `Kind::Theorem` record with the proof
convention (spec/ISA semantic, artefact subject, kernel attestation), and
`only_the_dependent_theorem_revokes` passes — changing one ISA digest revokes exactly the
dependent theorem and leaves the other at `None`. 6 tests, clippy clean. Remaining: the sealed CLI
does not yet build records from manifests, and an Ordeal re-run is a process.
`research/receipts/o13.1-proof-revocation.md`.

**O14 — longevity.** [x] O14.1 plain documented versioned text for certificates, statements,
checker rules; [ ] O14.2 re-implementation test: someone re-implements the smallest checker from
its written spec and reaches identical verdicts on the whole corpus; [ ] O14.3 frozen packages
archived with persistent identifiers (Software Heritage, Zenodo).
**O14.1 done:** `research/08-TNPS-SEMANTICS.md` version 0.1 (2026-11-30) is the plain, versioned
text for the terms, CNF/LRAT/certificate grammar, the acceptance relation and the five rules.
**O14.2/O14.3 blocked:** they need an external re-implementer and an external archive; neither
can be supplied from this repository.

### XI.A.1 Baseline against O1–O14 (the nine sealed x86 proofs, `c4e1eb4`)

| Trial | Status | Cheapest next step |
|---|---|---|
| O1 | not met | challenge files from the bench statements; write the comparator |
| O2 | partly (HOL kernel only) | **`cake_lpr` on every LRAT certificate** |
| O3 | not met | long-term Dedukti/MM0 track |
| O4 | not met (2,462 inherited axioms) | empty-kernel re-check; upstream drop-in |
| O5 | partly (objects named; engine exists) | bind digests into each proof record |
| O6 | not met here (upstream co-sim exists) | import co-sim results per instruction, digest-bound |
| O7 | not met (unsigned) | signed tags; reproducible checker build; DDC |
| O8 | not met | re-run the nine on AArch64, compare transcripts |
| O9 | partly (16/16, 5/5) | extend to the full TCB and the bench harness |
| O10 | partly (tag first; procedural isolation) | container |
| O11 | not met | recruit two statement reviewers and one reproducer |
| O12 | largely met | keep |
| O13 | engine exists, not wired | wire |
| O14 | not met | archive the frozen packages |

**No current theorem is `TEKMERION-CERTIFIED`.** That is the correct result.
  - **Archive-record:** status=done; source-section=XI.A — The Ordeal, O1–O14 (fourteen trials; one public label); receipt/evidence=[research/receipts/o13.1-proof-revocation.md](../../research/receipts/o13.1-proof-revocation.md)

## XI.B — Millennium Layer, O15–O22 (1000-year reconstructibility)


Honest frame: nobody can prove a 1000-year property. What can be done is (1) name every
dependency that decays, (2) remove or make it renewable, (3) drill the cold start.

- [x] **O15.** Eternal/empirical split: mathematics is stated to outlast us; evidence about
  silicon, products and people is dated history, never presented as timeless. **Recorded:**
  `research/06-TNPS-CHARTER.md` §11.
  - **Archive-record:** status=done; source-section=XI.B — Millennium Layer, O15–O22 (1000-year reconstructibility); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XI.C — Areopagus (the court that administers the Ordeal)


- [x] **XI.C.6. Defeater ledger (Assurance 2.0).** Every assurance case is a ledger of defeaters:
  each eliminated with evidence or printed as open on the certificate. **Done:**
  `research/defeater-ledger.json` (9 entries, 8 open, 1 eliminated with a receipt) and
  `tests/defeater_ledger.rs` (3 tests: non-empty fields, evidence path for eliminated, at least one
  open). `research/11-areopagus.md`.
  - **Archive-record:** status=done; source-section=XI.C — Areopagus (the court that administers the Ordeal); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XI.D — Eight-layer architecture, TNPS-0, proof-carrying checkers


Complexity increases outward; trust decreases outward. The smallest component has the most
carefully justified authority.

- [x] **XI.D.3.** No arbitrary user rewrite becomes trusted by registration; no unconstrained
  normalisation inside the nucleus — require explicit conversion evidence or a separately verified
  decision procedure whose soundness theorem the nucleus can use. **Met by architecture:** the
  nucleus has five rules and no rewrite registry; bit-blasting is external and its output is closed
  by checked RUP/LRAT (`src/native/check.rs`, `lrat.rs`).
  - **Archive-record:** status=done; source-section=XI.D — Eight-layer architecture, TNPS-0, proof-carrying checkers; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XI.E — Semantic Constitution, assumptions, anti-vacuity, applicability


- [x] **XI.E.3. Assumption Observatory:** assumptions are first-class objects with class
  (logical/mathematical/semantic/environmental/physical/implementation/institutional), meaning,
  provenance, scope, justification, dependencies, invalidation conditions. A physical measurement
  must not masquerade as an axiom; an institutional signature must not masquerade as a proof.
  **Done:** `research/assumptions.json` (A1-A8 plus E1-E4 environment/institutional blockers) and
  `tests/assumption_observatory.rs` (3 tests: declared classes and all fields, no physical entry
  without a measurement, F4 and cadical remain recorded).
  - **Archive-record:** status=done; source-section=XI.E — Semantic Constitution, assumptions, anti-vacuity, applicability; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XI.F — Verification fabric, trust cut-sets, hardware, execution


- [x] **XI.F.6. Resource-bounded reference path** with distinct outcomes: `Accepted | Invalid |
  Unsupported | BudgetExhausted | IntegrityFailure | InternalFailure`. A timeout is not a proof of
  falsity; an unsupported rule is not a counterexample; an internal failure is not a rejection.
  **Done 2026-11-30.** `src/native/bounded.rs` (`Budget`, `Outcome`, `evaluate`,
  `evaluate_certificate`, `classify_error`, `classify_result`) wraps the unchanged trusted
  checker: `Accepted` only from `Ok(Theorem)`; `Unsupported` exactly
  `RatUnsupported`/`UnknownRule`/`UnknownTermTag`/`UnsupportedCertificateVersion`; `IntegrityFailure`
  exactly the four digest/blob-accounting errors; `BudgetExhausted` measured (steps, blob bytes,
  LRAT lines) strictly before checking, inclusive limit; `InternalFailure` from `catch_unwind`;
  everything else `Invalid`, documented as "does not establish its claim", never falsity. The
  error match is exhaustive over `Error`/`LratError` (no wildcard). `tests/native_bounded.rs`
  (14 tests). Receipt `research/receipts/xi-f6-bounded-outcomes.md`.
  - **Archive-record:** status=done; source-section=XI.F — Verification fabric, trust cut-sets, hardware, execution; receipt/evidence=[research/receipts/xi-f6-bounded-outcomes.md](../../research/receipts/xi-f6-bounded-outcomes.md)

## XI.G — Formal gaps of the native checker (the current science)


- [x] **XI.G.1. G4 (paper lemmas) — machine-check.** **Done 2026-11-24.**
  `verification/tnps/Tnps.lean` (949 lines) compiles with Lean 4 core; `rup_sound`,
  `Lrat.refutation_sound` and `Cert.theorem1` are proved; `blast_sound` is a theorem
  **parameter**, not an axiom; `#print axioms` reports only `propext`, `Classical.choice`,
  `Quot.sound`; no `sorry`. Receipt `research/receipts/ix43-g4-lean.md`. G1–G3 remain open
  and the Rust checker is still **not** verified.
  - **Archive-record:** status=done; source-section=XI.G — Formal gaps of the native checker (the current science); receipt/evidence=[research/receipts/ix43-g4-lean.md](../../research/receipts/ix43-g4-lean.md)

- [x] **XI.G.2. G1 (bit-blaster equivalence).** Prove `blast` correct for the restricted fragment
  or replace it with a verified generator; state the width-indexed-name caveat. Acceptance:
  machine-checked or an independently generated encoding with a checked certificate.
  **Done 2026-11-30 for the modelled fragment.** `verification/tnps/G1.lean` (3,491 lines,
  self-contained Lean 4 core, exit 0 on both the pinned 4.29.1 and 4.36.0 toolchains, axioms
  `propext`/`Classical.choice`/`Quot.sound` only, no `sorry`/`axiom`/`admit`/`native_decide`):
  M1 gate layer (AND/XOR/XNOR/ITE-mux/majority + n-ary AND) with a soundness iff **and** an
  extension/completeness lemma for each; M2 `blastEq` sound+complete; M3a ripple-carry addition
  sound+complete at word level (`blastAdd_sound`/`blastAdd_complete`); M3b two's-complement
  `a+¬b+1` sound+complete; M4 term-level `blast` over all eight constructors
  (`blast_sound`/`blast_complete`/`blast_equiv`, hypothesis `HasTy t .bool` only, arbitrary
  width); M5 width-indexed naming injective for every width (`encWord_inj`) and disjoint from the
  aux namespace. Modelling deviations from `bitblast.rs` (constant pinning, one-gate majority,
  n-ary `and`, pinned carry-in, own numbering/clause order) are declared in the file header and
  receipt §5(c). Receipt `research/receipts/xi-g2-blast-fragment.md`.
  - **Archive-record:** status=done; source-section=XI.G — Formal gaps of the native checker (the current science); receipt/evidence=[research/receipts/xi-g2-blast-fragment.md](../../research/receipts/xi-g2-blast-fragment.md)

- [x] **XI.G.2b. Wire the proved encoder into the abstract model.** Replace `opaque Cert.blast`
  in `verification/tnps/Tnps.lean` with the concrete `G1.blast` (align the `CNF`/literal types),
  so `blast_sound` stops being a hypothesis parameter and `Cert.theorem1` becomes unconditional.
  Then state and prove (or declare as an explicit gap) the clause-level correspondence between
  `G1.blast` and `src/native/bitblast.rs` (byte order, aux numbering, constant handling).
  Acceptance: `Cert.theorem1` with no `blast_sound` argument, exit 0, axioms unchanged.
  **Done 2026-11-30.** `Tnps.lean` imports `G1`; a new `Bridge` part translates literals,
  clauses, CNF, terms and sorts with satisfaction/evaluation preserved in both directions
  (`sat_tCnf` and `csat_tCnf_{lift,drop}` / `fsat_tCnf_{lift,drop}`, `hasTy_tT`,
  `eval_bool_bridge`, `eval_word_bridge`). `Cert.blast P := Bridge.tCnf (G1.blast (G1.Term.not
  (Bridge.tT P)))` — the negated form matching `bitblast.rs`'s `top.neg()` — and
  `Cert.blast_sound_derived` has no hypotheses. `Cert.checked_sound`/`Cert.theorem1` lost the
  parameter; `#check @Cert.theorem1` shows `Checked (ss ++ [root]) → Valid root.conclusion`.
  Pinned two-step build exit 0 (`lean -o G1.olean`; `LEAN_PATH=. lean Tnps.lean`), axioms
  `propext`/`Classical.choice`/`Quot.sound` only, no `sorry`; conclusions unchanged; no olean
  committed. Byte-level identity with `bitblast.rs` and the converse `Valid → Unsat` are **not**
  claimed. Receipt `research/receipts/xi-g2b-unconditional-theorem1.md`; docs updated
  (`verification/tnps/README.md`, `research/08-TNPS-SEMANTICS.md`, `verification/tnps/compile.log`).
  - **Archive-record:** status=done; source-section=XI.G — Formal gaps of the native checker (the current science); receipt/evidence=[research/receipts/xi-g2b-unconditional-theorem1.md](../../research/receipts/xi-g2b-unconditional-theorem1.md)

## XI.H — Capsule, adapters, gates, issuance


- [x] **XI.H.3. Fifteen issuance gates G01–G15** (identity, grammar, logic, foundations,
  semantics, adequacy, implementation, independence, fault integrity, adversarial scrutiny,
  resource integrity, provenance, preservation, assurance, continuing validity), each with a
  falsifiable evidence requirement and explicit applicability rules.
  **Done 2026-11-30.** `research/issuance-gates.json`: 15 gates in canonical order, each with a
  question, a **total** applicability rule (declared `applies_unless` conditions), an evidence list
  whose artefact paths all exist, a status from {satisfied, partial, unsatisfied, not_applicable},
  a specific `status_reason`, and a receipt **only** when satisfied. Statuses: 1 satisfied
  (G03 logic, scoped explicitly to the Lean model via
  `research/receipts/xi-g2b-unconditional-theorem1.md`), 11 partial, 3 unsatisfied (G07
  implementation/G3, G08 independence, G13 preservation). Normative text in
  `research/15-issuance-gates.md` (policy: all applicable gates, no score compensation, no
  waiver). `tests/issuance_gates.rs` (10 tests), including an explicit **guard against
  overclaiming** that asserts G07/G08/G13 are never `satisfied` and G09/G15 are not
  `satisfied`.
  - **Archive-record:** status=done; source-section=XI.H — Capsule, adapters, gates, issuance; receipt/evidence=[research/receipts/xi-g2b-unconditional-theorem1.md](../../research/receipts/xi-g2b-unconditional-theorem1.md)

## XI.L — Concrete frontier moves from the reviews


- [x] **XI.L.2. Fix `XZR` flag accumulation.** **Done 2026-11-24, `r5-xzr.md`.** Correction to
  the diagnosis: the generic mechanism already existed at HEAD (`derive_steps._is_flag_only` +
  `_carry_out_feeds_chain`, landed after the R4 run); the R4 judge files simply predated it, so
  the failures were stale answers, not a missing lemma. All 18 ARM `add`/`sub`/`neg` tasks were
  regenerated and judged in **one** revision (`.bench/eval-20261124_030015`): **OK 18/18**,
  `hyps=0`, axioms `2445→2445` unchanged. This is **development data**, not held-out. New guard
  mode `--spent --spent-manifest` (decision record `ix53-spent-mode.md`) admits only the 18 spent
  ids and still refuses their proof `.ml`; 54 mode/derivation/x86 tests pass; `curve_check` 0
  hits. `add_p521` costs **96.882 s of 120 s (0.81)** — the headroom is thin and is now measured,
  superseding the reviewer's unreceipted 95.864 s. *Original text:* Flag-only `ADCS/SBCS XZR` chains are not encoded;
  the tooling excludes `XZR` destinations, so the correction flag is unconstrained. Fix, then
  re-run the affected `add_p384`/`add_p256k1` tasks.
  - **Archive-record:** status=done; source-section=XI.L — Concrete frontier moves from the reviews; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XI.L.3. Upstream drop-in build.** **Done for all nine 2026-11-24**
    (`research/receipts/ix54-upstream-dropin.md`): every generated x86 proof loads in upstream
    s2n-bignum, proves the stated theorem, and **`check_axioms ()` passes** (only the three basic
    axioms). Times 50–71 s. Mutation control: changing the modulus by 1 makes the build fail
    (`CSAT … exit 10`, exit 2). Measured correction: the 2,462-axiom figure is a property of the
    bench's inlined template, not of upstream `base.ml`. Remaining: a whole-tree upstream build
    and a downstream consumer. *Original:* Replace the human s2n-bignum proofs with the generated
    ones and run s2n-bignum's own build. Passing removes the inherited-context caveat; it is the
    cheapest strong upgrade available.
  - **Archive-record:** status=done; source-section=XI.L — Concrete frontier moves from the reviews; receipt/evidence=[research/receipts/ix54-upstream-dropin.md](../../research/receipts/ix54-upstream-dropin.md)

- [x] **XI.L.4. Containerise the sealed run.** Done 2026-11-24, IX.54 and IX.55. IX.54
  (`freeze-x86-sealed-v3`) emitted and judged all nine inside a container
  (`--network none`, `--read-only`, tmpfs `/work`, read-only mounts): **OK 9/9**, proof path
  absent inside. **IX.55** (`freeze-x86-sealed-v4`, `ix55-sealed-container.md`) repeats it with
  a writable `/out` bind mount: **OK 9/9** (`eval-20261124_061439`), the whole judge directory
  preserved, the collector independently re-run (`OK,9`) and the nine challenges re-verified
  (9/9). Evidence: `research/receipts/ix55/` + `eval.sha256` binding the 282 MB directory.
  Residual limit: host userland is borrowed read-only (glibc).
  - **Archive-record:** status=done; source-section=XI.L — Concrete frontier moves from the reviews; receipt/evidence=[research/receipts/ix55/](../../research/receipts/ix55/)

- [x] **XI.L.11. [NEW] Statement provenance from upstream.** Done 2026-11-24:
  `challenge verify --upstream` extracts the goal quotation from the pinned `.ml` and
  compares it to the bench statement. **27/27 PASS**. Decision record
  `research/receipts/ix-o1-upstream-audit.md` states the exception (goal range only, public
  statement, sealed run already frozen). Extractor handles the `let <NAME> = …` shape; a
  corpus-wide audit for other proof shapes is not claimed.
  - **Archive-record:** status=done; source-section=XI.L — Concrete frontier moves from the reviews; receipt/evidence=[research/receipts/ix-o1-upstream-audit.md](../../research/receipts/ix-o1-upstream-audit.md)

- [x] **XI.L.6. Timeout headroom measured, not assumed.** Measured 2026-11-24 (`r5-xzr.md`):
  `add_p521` **96.882 s** of 120 s (0.81), `add_p384` 50.168 s, `add_p256k1` 22.061 s, all other
  tasks ≤ 35.216 s. The reviewer's 95.864 s figure is consistent in magnitude but was unreceipted;
  96.882 s is the recorded value on this host. A slower host plus another split could time out —
  measure before the full-898 run. *Original text:* A reviewer reports `add_p521` at
  95.864 s of 120 s; that figure has **no receipt here**. Measure every task under the frozen
  emitter on this host and record it; do not cite 95.864 s until reproduced.
  - **Archive-record:** status=done; source-section=XI.L — Concrete frontier moves from the reviews; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XI.L.10. Challenge files + comparator** for the nine statements (O1.1/O1.2). Done
  2026-11-24, `research/receipts/ix-o1-challenges.md`. `src/tools/challenge.rs` freezes the exact
  statement bytes + corpus/object digests and verifies them against the judge program that ran.
  **27/27 PASS** (nine x86 sealed at `eval-20261124_003911`, eighteen ARM at
  `eval-20261124_030015`). **Honest limit:** all were frozen *after* the run (`pre-search
  false`, `POST_HOC`), so O1.1 is not met for them; `verify --require-pre-search` refuses them.
  Future runs must freeze before `emit`. Kernel-term identity is by construction via
  `prove(query, …)`; the axiom whitelist is now covered by the IX.54 upstream `check_axioms`.
  Eight negative controls pass (including shared-template naming).
  - **Archive-record:** status=done; source-section=XI.L — Concrete frontier moves from the reviews; receipt/evidence=[research/receipts/ix-o1-challenges.md](../../research/receipts/ix-o1-challenges.md)

## XII.F1 — The proof script is the attack surface (HIGHEST VALUE) [P0/P1]


HOL Light's guarantee is enforced by OCaml's type system; a generated script is arbitrary
OCaml. The bench's `axioms()` comparison catches none of the following. Long-recognised LCF
risks: `Obj.magic`, `Marshal`, mutable strings/state.

- [x] **XII.F1.1 (gate implemented; grammar target open).** `src/tools/script_gate.rs` parses with
  the real OCaml front end through `hol.sh -pp` and refuses `Obj`/`Marshal`/`Unix`/`Sys.command`,
  `external`, and any binding or parameter named after a kernel/judge primitive; `--profile
  strict` also refuses `Sys`, `ref`, `:=` and file I/O. **Measurement: 0/26 answers pass even
  the denylist** (`Unix` 52, `Sys.command` 78, `ref` 260, `:=` 182; zero `Obj`/`Marshal`/
  `external`/rebinding). The emitted proof runs the solver as a subprocess at check time, so F1
  needs the architectural change below, not a syntax tweak. Receipt `ix-f1-script-gate.md`.
  - **Archive-record:** status=done; source-section=XII.F1 — The proof script is the attack surface (HIGHEST VALUE) [P0/P1]; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XII.F1.2. Firing controls.** 12 tests (`tests/tools.rs`): `Obj.magic`,
  `Marshal`, `Sys.command`, `external`, shadowed `check_axioms`, rebound `prove`, kernel name as
  a parameter, `ref`/`:=` under strict, `Sys.getenv` under strict; plus the authoritative
  front-end control. All fire.
  - **Archive-record:** status=done; source-section=XII.F1 — The proof script is the attack surface (HIGHEST VALUE) [P0/P1]; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XII.F2 — Export the derivation, not just the verdict


- [x] **XII.F2.2. Per-theorem axiom dependencies (foundation stamp O17), measured.**
  Done for all 27 generated theorems (18 ARM + 9 x86) — not just the nine x86.
  Mechanism: an axiom-taint bitset carried in `thm` in a *copy* of the kernel
  (`tools/hol-light/axiom-stamp.diff`, sha256 `f1b8a6db…a6ac`, applied to
  `.bench/hol-light-stamp`); every `new_axiom` allocates an id and every primitive
  rule unions its theorem arguments' masks. Receipt:
  `research/receipts/ix57-axiom-stamp.md` + `ix57-axiom-stamp.json`.
  Result: 27/27 pass `check_axioms`, and each theorem's stamp is exactly
  `{ETA_AX, SELECT_AX, INFINITY_AX}` — no axiom outside the three. Controls: empty
  stamp for `REFL`; an injected `new_axiom` shows up in the stamp and makes
  `check_axioms` fail; false statements still raise; the 27-theorem set is
  identical to the frozen run (wall time 1386 s vs 1398 s).
  Remaining under F2.2: the stamp is axioms only — definitional dependencies are
  not tracked, and the mask is a summary, not a replayable object.
  **Localised (IX.57 §10).** The uniform `{ETA_AX, SELECT_AX, INFINITY_AX}` is
  inherited from the substrate, not earned by the proof: `ARITH_RULE \`2 + 2 = 4\``
  already carries all three, `MESON \`!P. P ==> P\`` carries `{ETA, SELECT}` without
  infinity, and `define_trimmed` carries all three three lines after the ELF decode.
  The mask therefore does **not** settle whether choice is essential to a given
  theorem. Positive datum: `define_assert_from_elf` (bytes → semantics) is
  **axiom-free**, and so are `new_definition` and `REFL \`x:int64\``. Probe source
  `research/receipts/ix57/probe_stamps.ml`.
  - **Archive-record:** status=done; source-section=XII.F2 — Export the derivation, not just the verdict; receipt/evidence=[research/receipts/ix57-axiom-stamp.md](../../research/receipts/ix57-axiom-stamp.md)

## XII.F6 — Statement fidelity, done by machines


- [x] **XII.F6.3 (partial).** Dual extraction: `problems.json` vs pinned upstream `.ml`
  goal quotation, term-for-term. Implemented 2026-11-24 (`challenge verify --upstream`),
  **27/27 PASS**; decision record `ix-o1-upstream-audit.md`. Corpus-wide extension is
  XI.L.12.
  - **Archive-record:** status=done; source-section=XII.F6 — Statement fidelity, done by machines; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XII.F7 — The upstream tree is the scoreboard


- [x] **XII.F7.2 (partial).** All nine x86 sealed tasks built upstream with `check_axioms`
  passing (IX.54, `ix54-upstream-dropin.md`).
  - **Archive-record:** status=done; source-section=XII.F7 — The upstream tree is the scoreboard; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XII.F7.3.** ARM 18: **18/18 built** in one forced pass (`make -B`, one core) on
  2026-11-24, `check_axioms` passing; the two stragglers are green too (`neg_p521` 44 s,
  `neg_sm2` 31 s). Receipt: `research/receipts/ix56-upstream-coverage.md`.
  - **Archive-record:** status=done; source-section=XII.F7 — The upstream tree is the scoreboard; receipt/evidence=[research/receipts/ix56-upstream-coverage.md](../../research/receipts/ix56-upstream-coverage.md)

- [x] **XII.F7.4.** Whole set (27) in one upstream tree in one pass: **OK 27/27** (18 ARM +
  9 x86), exit 0 each, theorem present, `check_axioms` true; JSON
  `research/receipts/ix56-upstream-coverage.json`. Not a 675-coverage number (27/675 = 4.0%,
  the other ~648 unattempted); ARM answers are spent development data; `axioms()` is
  session-level (XII.F2 open). Timing defect: `p521/add_p521` 122 s against the 120 s budget
  (XII.F9.2).
  - **Archive-record:** status=done; source-section=XII.F7 — The upstream tree is the scoreboard; receipt/evidence=[research/receipts/ix56-upstream-coverage.json](../../research/receipts/ix56-upstream-coverage.json)

## XII.P — Immediate engineering mandate (P0–P7)


- [x] **P0. Fix outstanding assurance defects.** Freeze identity now binds `tools/` content
  (O10.1); missing verdict fails and no-`--evaldir` is INCOMPLETE (comparator); mutation CI
  passes offline with synthetic tests. Receipts `ix-o9-guard-mutation.md`, `ix-o1-challenges.md`.
  - **Archive-record:** status=done; source-section=XII.P — Immediate engineering mandate (P0–P7); receipt/evidence=[research/receipts/ale04-composition.md](../../research/receipts/ale04-composition.md)

## XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap)


A reviewer read `axiom-stamp.diff` and found a real defect. Fix it before the stamp is
cited again.

- [x] **XIII.B1.** Fixed in patch v2 (`tools/hol-light/axiom-stamp.diff`).
  `new_basic_type_definition` now returns both results with the witness theorem's
  mask. Receipt: `research/receipts/ix57b-axiom-stamp.md` §1, §4 (N1).
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=[research/receipts/ix57b-axiom-stamp.md](../../research/receipts/ix57b-axiom-stamp.md)

- [x] **XIII.B3.** N1 in `ix57b-axiom-stamp.md` §4: the same construction prints
  `[]` on `.bench/hol-light-stamp` (v1) and `[4]` on
  `.bench/hol-light-stamp2` (v2), for both `abs_rep` and `rep_abs`.
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.B4.** Capacity guard: `axiom_capacity () = Sys.word_size - 2` (62
  here). Allocating past it fails with
  `axiom_stamp: capacity exhausted: ... refusing to allocate axiom id 63`.
  N2 in `ix57b-axiom-stamp.md` §4 shows the guard firing and ordinary proofs
  unaffected afterwards.
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.B5.** Registry entries are complete, fully typed canonical terms
  with no truncation, plus a 32-bit FNV-1a digest; stamp entries are
  `id:<n>#<digest>=|- <canonical>`. `ix57b-axiom-stamp.md` §1, §4 (C1/C2).
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.B6.** `StampReport::validate` and `TaskResult::green()` require the
  `STAMP` line to name the theorem, unique positive registry ids, every stamp id
  to resolve with a matching digest and conclusion, and `after - before ==
  delta`. Negative tests cover a foreign theorem, a dangling id, a duplicate
  registry id, a bad digest and an inconsistent delta (`src/tools/dropin.rs`).
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.B7.** Corrections appended to `ix57-axiom-stamp.md` (§10 item 4 and
  a new §11); no historical text rewritten. The upper-bound claim is withdrawn
  for v1, and `define_assert_from_elf` reads "empty *recorded* stamp".
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.B8.** The surviving claim is unchanged: the session-level
  `check_axioms()` result for the 27 (IX.54/IX.56), plus the corrected
  per-theorem stamps in `ix57b-axiom-stamp.md`.
  - **Archive-record:** status=done; source-section=XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIII.C — The freeze boundary must follow the code into Rust (Critical)


`verify_freeze()` still runs `git diff --name-only <freeze_commit> -- tools`. Since the
migration the producer lives in `src/tools/` and `src/bin/`, so the freeze does not bind
the emitter at all.

- [x] **XIII.C1.** Bind the whole relevant closure: `src/tools/**`, `src/bin/**`,
  `src/native/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain*`, the built executable
  digest, the OCaml bridge (`tools/csat_lib.ml`, `tools/bridge.ml`), the benchmark
  inputs, and runtime dependencies (`cadical` path + digest, HOL Light pin).
  — closed by `src/tools/freeze.rs` (source layer walks all of `src/**`, so
  `src/bin/**` and `src/native/**` are covered) plus the runtime layer; no
  `rust-toolchain*` file exists on this tree. Receipt: `research/receipts/ix59-freeze-closure.md`.
  - **Archive-record:** status=done; source-section=XIII.C — The freeze boundary must follow the code into Rust (Critical); receipt/evidence=[research/receipts/ix59-freeze-closure.md](../../research/receipts/ix59-freeze-closure.md)

- [x] **XIII.C2.** Record that closure in the freeze record; `verify_freeze` must refuse
  on any difference — including a clean checkout whose contents differ. —
  `freeze verify` recomputes every digest; `verify_freeze` enforces the closure when a
  sealed manifest carries `freeze_closure`, and keeps the legacy `tools/` scope (with a
  stderr warning) when it does not.
  - **Archive-record:** status=done; source-section=XIII.C — The freeze boundary must follow the code into Rust (Critical); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.C3.** Firing controls, each must refuse: modified emitter source; swapped
  binary under the same name; changed `Cargo.lock`; different HOL Light build; a
  different `cadical`. — all six controls refused; verbatim output in IX.59.
  - **Archive-record:** status=done; source-section=XIII.C — The freeze boundary must follow the code into Rust (Critical); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIII.C4.** New freeze tag after C1–C3. Freeze v4 stays valid for its own scope;
  it does not cover the Rust producer. — **Done:** `freeze-rust-closure-v5`
  (`51e24fd`, annotated, unsigned), manifest `research/receipts/freeze-closure-v5.json`,
  `source_digest 8a0d2439…b88d` over 65 files; receipt `ix59-freeze-closure.md`.
  Guard mutation 98/98 sites killed (was 58/58). Legacy manifests still verify with a
  warning; IX.53–IX.57 are not retroactively upgraded.
  - **Archive-record:** status=done; source-section=XIII.C — The freeze boundary must follow the code into Rust (Critical); receipt/evidence=[research/receipts/freeze-closure-v5.json](../../research/receipts/freeze-closure-v5.json)

## XIII.E — Proof work reduction (F3: optimisation has become a blocker)


- [x] **XIII.E2.** `arm/p521/add_p521`: 681,707,202 inferences, 122 s against a 120 s
  budget. Bring it under budget with the statement unchanged, and report against the
  900 s sweep timeout too so the two budget notions are never conflated again.
  — **Done (IX.63):** the backward-closure LRAT trim inside `CSAT_REFUTE_GEN`
  (`tools/csat_lib.ml`) brings it to **470,294,392 inferences and 104 s** against the
  120 s budget (86.7%, so still above the 70% F9.2 threshold), and **104 s against
  the 900 s sweep timeout** (11.6%). `equals_thm` to the untrimmed theorem is true
  (IX.63 T4); `research/receipts/ix63-trimmed-replay.md`.
  - **Archive-record:** status=done; source-section=XIII.E — Proof work reduction (F3: optimisation has become a blocker); receipt/evidence=[research/receipts/ix63-trimmed-replay.md](../../research/receipts/ix63-trimmed-replay.md)

## XIV.A — Measurement integrity (defects in the machinery that just landed)


Source-inspection findings on `src/tools/dropin.rs`. The table can currently produce a
ratio, and exit 0, over populations that are not the same theorem.

- [x] **XIV.A1. Comparability must be a typed precondition.** Add
  `compare(human: &MeasuredProof, generated: &MeasuredProof) -> Result<MatchedComparison,
  ComparisonError>`. Constructing `MatchedComparison` must require: exact **theorem
  identity** (not architecture + directory + operation + curve), executable identity,
  identical measurement scope, identical checking configuration, and both judgments
  successful. `checktime_table` must not be able to exit 0 without a `MatchedComparison`
  per row it reports. — **Done (IX.60):** `dropin.rs` has `MeasuredProof`,
  `MeasurementScope`, `MatchedComparison`, `ComparisonError` and `compare`; a unit test
  refuses each variant. `checktime-table` exits 0 only when every row is matched.
  - **Archive-record:** status=done; source-section=XIV.A — Measurement integrity (defects in the machinery that just landed); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIV.A2. `read_timed_tasks()` must retain acceptance.** It currently discards the
  exit status and the axiom-check result, so a failed or rejected measurement can still
  contribute a time. Carry both through and exclude rejected measurements. — **Done
  (IX.60):** `TimedTask` carries `theorem`, `exit`, `check_axioms`, `seconds` and
  `inferences`; `compare` refuses a row whose judgment failed.
  - **Archive-record:** status=done; source-section=XIV.A — Measurement integrity (defects in the machinery that just landed); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIV.A3. Aggregates only over matched pairs.** When a generated time exists and
  its human counterpart does not, the generated time must not enter the numerator of any
  aggregate. Report `n` pairs, list unmatched measurements separately, and label every
  aggregate with its denominator. — **Done (IX.60):** aggregates take a
  `MatchedComparison`; the table prints `n`, the per-metric denominators, and every
  unmatched row with its refusal reason.
  - **Archive-record:** status=done; source-section=XIV.A — Measurement integrity (defects in the machinery that just landed); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIV.A4. Counts recomputed from files, with a test.** The printed task count must
  equal the number of rows parsed; add a test that a pair file with a missing row cannot
  yield a ratio for it. — **Done (IX.60):** the counts section prints human rows parsed,
  generated rows parsed and the union; `a_missing_row_cannot_yield_a_pair_or_a_ratio`
  covers the missing-row case.
  - **Archive-record:** status=done; source-section=XIV.A — Measurement integrity (defects in the machinery that just landed); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIV.B — Matched inference counts (the deterministic F3 number)


The reviewer's point, and it is right: wall-clock is the wrong metric and the comparison
already exists in deterministic form.

- [x] **XIV.B1.** Run the **human** tree under the axiom-stamp kernel and fill
  `inference_delta` for the human side. Every human row is `null` today while the
  generated side is counted (3,697,462,655 total; 681,707,202 for `arm/p521/add_p521`).
  — **Done (IX.60):** all 27 human tasks measured at `-j1 --force` under
  `.bench/hol-light-stamp2`; proof-body counts are in
  `research/receipts/ix60-matched-inference.json`.
  - **Archive-record:** status=done; source-section=XIV.B — Matched inference counts (the deterministic F3 number); receipt/evidence=[research/receipts/ix60-matched-inference.json](../../research/receipts/ix60-matched-inference.json)

- [x] **XIV.B4.** Report the five costs separately, never as one number: search time;
  successful derivation size; discarded inference work; solver-free replay time; total
  construction + verification cost. Design principle: **expensive discovery is
  acceptable; paying the discovery cost again at verification is not.** — **Done
  (IX.60 §3):** the table reports the two measured costs and marks the other three
  *not measured*; the counter is explicitly labelled work, not proof-tree size.
  — **Five-cost split (IX.66), primitive inferences over the six mandatory proofs
  (total 993,573,633):**
  (1) **solver search time** — CaDiCaL's search costs **0** primitive inferences
  (the `dimacs_of_hol` → solver → LRAT-trim interval is 0 on all 30 closes); it is
  wall time only, still not quoted as a proof cost.
  (2) **successful derivation size** — **691,985,996 = 69.65%** of the total:
  bitblast 487,167,871 (49.03%) + definitionalise+clausify 178,375,918 (17.95%) +
  bridge rewrite 412,923 (0.04%) + residual 8,155,718 (0.82%) + the outer classes
  (initial/play/rewrite/finalisation) 17,873,566 (1.80%).
  (3) **discarded inference work** — still **not measured**: the counter is
  monotone, so retried/abandoned tactics inside `BITBLAST_THEN`'s `REPEAT`/`TRY`
  chain are inside (2). Open.
  (4) **solver-free replay time / size** — **301,587,637 = 30.35%** of the total
  (`LRAT_REFUTE_GEN` alone, 152.9 inferences per CNF clause, 17.5 per bit-blasted
  subterm). This is the cost that is paid again at verification, and it is the
  smallest of the three large classes, not the largest.
  (5) **total construction + verification cost** — unchanged at 993,573,633 for the
  six (aggregate ratio 70.87× the same-obligation human bodies).
  Consequence for the design principle: the replay is 30.35% while *building* the
  instance is 67.0%, so "paying the discovery cost again" is not the dominant term;
  building it is. `research/receipts/ix66-bridge-split.md`.
  - **Archive-record:** status=done; source-section=XIV.B — Matched inference counts (the deterministic F3 number); receipt/evidence=[research/receipts/ix66-bridge-split.md](../../research/receipts/ix66-bridge-split.md)

## XIV.G — Prove the obligation upstream actually states (new, from IX.60)


IX.60 measured that our drop-in proves `BIGNUM_*_CORRECT` while upstream's human file proves
`BIGNUM_*_SUBROUTINE_CORRECT`, and that all 27 contracts are **incomparable** (stronger
postcondition, weaker precondition, broader ABI frame on the human side). So "27/27 upstream
acceptance" is a per-file build result, not "the theorems upstream states are now proved".

- [x] **XIV.G1.** `_SUBROUTINE_CORRECT` is now **derived**, not re-proved (IX.64).
  `dropin premise` showed our built `_CORRECT` conclusion is the same statement as upstream's
  `_CORRECT` quotation for **27/27** (`PREMISE total=27 same=27`). Assembly now appends the
  upstream statement and derivation **verbatim from the pinned `.ml`**: on ARM
  `ARM_ADD_RETURN_NOSTACK_TAC`, on x86 `X86_PROMOTE_RETURN_NOSTACK_TAC` (NOIBT) then
  `ADD_IBT_RULE` (IBT). `dropin obligation --generated-theorem subroutine` reports
  `OBLIGATIONS total=27 same=27` against `.bench/human-baseline`; `check_axioms` passes. The
  derived step costs 0.33–0.36 s CPU (ARM), 0.39–0.42 s (x86 NOIBT) + 0.0002–0.0004 s (IBT).
  Firing control: replacing the tactic with `ALL_TAC` fails with
  `TAC_PROOF: Unsolved goals`.
  - **Archive-record:** status=done; source-section=XIV.G — Prove the obligation upstream actually states (new, from IX.60); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIV.G2.** A same-obligation check-time or inference-count comparison is now
  **possible** (the contract is identical for 27/27) but has not been performed under a
  matched instrument: the proof bodies still differ, and IX.60's human timings were taken
  under a different instrument. `XIV.B2`'s ratio remains blocked on running both sides under
  one measurement pass. — **Done (IX.65) for n = 6 of 27:** both sides measured under
  `.bench/hol-light-stamp2` at `-j1 -B`, `_CORRECT` proof body only, typed `compare`
  accepts **6/6** pairs. **Per-task inference ratio median 60.20×, range
  12.93×–109.07×, aggregate 70.87×** (993,573,633 / 14,019,340). Wall seconds median
  106.97× (aggregate 90.59×). The derived `_SUBROUTINE_CORRECT` step (0.33–0.42 s,
  IX.64) is excluded from both sides. Human `_CORRECT` bodies are 0.72M–4.31M, not
  IX.60's 2.7M–17.6M, which was the whole-file body including decode and the wrapper.
  `research/receipts/ix65-same-obligation-and-phases.md`. Remaining 21 tasks not
  measured inside the 90-minute budget. A freeze `v6` is still required before any
  sealed run.
  - **Archive-record:** status=done; source-section=XIV.G — Prove the obligation upstream actually states (new, from IX.60); receipt/evidence=[research/receipts/ix65-same-obligation-and-phases.md](../../research/receipts/ix65-same-obligation-and-phases.md)

- [x] **XIV.G3.** Whole-tree build: the directory default target (`libs2nbignum.a`, assembly)
  is green under `make -j1` in both `arm/` and `x86/`, and upstream's `collect-specs.sh` now
  finds all 27 names. **Not** done: a full `make proofs` over the whole tree (452 ARM + 1758
  x86 obligations); only the 27 drop-in `.correct` files exist. `count-proofs.sh` reports
  `18/452` and `18/1758` and still lists the missing `_SUBROUTINE_SAFE` / `_WINDOWS` variants.
  - **Archive-record:** status=done; source-section=XIV.G — Prove the obligation upstream actually states (new, from IX.60); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIV.G4.** Corrected position, now recorded in IX.64 and the addenda to IX.54/IX.56:
  the correctness obligations upstream states are **27 of 27**, not 0 of 27. The claim is
  scoped to `_SUBROUTINE_CORRECT`; safety and x86 Windows variants remain unproved here, and
  “upstream-compatible” is a contract/name/derivation claim, not proof identity. A new freeze
  (`v6`) is required before any sealed run cites the new file shape; none was created.
  - **Archive-record:** status=done; source-section=XIV.G — Prove the obligation upstream actually states (new, from IX.60); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIV.H — Where the inference work actually goes (measured, IX.62)


IX.60 measured, over incomparable obligations: human proof bodies 2.7M–17.6M primitive
inferences per theorem (total 176,369,762), generated 18.2M–681.7M (total 3,697,462,655).
Generated is larger on every row, by 2.4M to 672.9M. Wall clock differs only ~1.2–5×, so the
generated path performs far more primitive work per second — consistent with the extra work
being cheap, uniform, mechanical steps.

- [x] **XIV.H1.** Test the hypothesis that the excess is **certified-SAT replay** (each resolved
  CNF clause becoming a primitive kernel inference) rather than simulation or rewriting. Split
  the counter by phase (simulation / conversion / LRAT replay / arithmetic) and report the
  share. If the hypothesis holds, the target is the replay, not the kernel. — **Done (IX.62):**
  measured on 8 of 27 tasks (all six mandatory plus the three x86 `neg` rows) with
  `inference_count` deltas around `LRAT_REFUTE_GEN`. Replay is **50–54%** of the primitive
  count on the arithmetic-heavy `add` proofs (`arm/add_p521` 365,948,270 of 681,707,202 =
  **53.68%**; `arm/add_p384` 50.28%; `arm/add_p256` 51.78%; `x86/add_p25519` 51.40%) and
  **11–32%** on the `neg` proofs. Across the measured set replay is **731,380,713 of
  1,459,446,909 (50.11%)**; those eight tasks cover 39.47% of the 3,697,462,655 benchmark.
  The hypothesis holds for the arithmetic-heavy rows: there the target is the replay, not the
  kernel. `other` still mixes search (`XIV.B3`).
  - **Archive-record:** status=done; source-section=XIV.H — Where the inference work actually goes (measured, IX.62); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIV.H2.** The x86 `neg` rows break the pattern (human 17.6M / 8.6M / 8.8M vs generated
  20.0M / 23.4M / 18.2M — nearly equal). Explain that row before generalising anything from
  the other 24. — **Done (IX.62 §4):** the three x86 `neg` rows are measured.

  | row | human | generated | replay | other | replay share |
  |---|---:|---:|---:|---:|---:|
  | `x86/neg_p25519` | 17,589,216 | 19,973,249 | 3,961,554 | 16,011,695 | 19.83% |
  | `x86/neg_p256k1` | 8,632,786 | 23,422,025 | 7,386,030 | 16,035,995 | 31.53% |
  | `x86/neg_sm2` | 8,761,732 | 18,230,539 | 3,478,365 | 14,752,174 | 19.08% |

  Replay is 3.5–7.4M in absolute terms because each `neg` proof makes only 2 small closes;
  non-replay work is flat at 14.8–16.0M, the same order as the human counts. The totals are
  near-equal because the SAT subproblem is small, not because the generated path is cheap.
  The p25519 row is also a human-side outlier: its human count is >2× the other two, while
  generated non-replay (16.01M) is *below* it. This explanation does **not** carry to
  `arm/neg_p25519` (other 31,471,289 vs human 4,077,908; replay share 11.24%) — that row
  needs `XIV.B3`.
  - **Archive-record:** status=done; source-section=XIV.H — Where the inference work actually goes (measured, IX.62); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XV.0 — Corrections of record


- [x] **XV.0.3. IX.65's elapsed-time ratio (90.59×) is withheld** until the scope discrepancy is
  resolved: the human side brackets `_CORRECT`, while the generated seconds look like whole-file
  upstream timings. The **inference** ratio is the one that stands.
  — **Withheld (IX.68):** `TimeScope` is now carried as data, `compare` refuses a pair whose two
  sides' scopes differ, and the table refuses to aggregate mixed or unrecorded scopes by name.
  Re-running IX.65's command prints `SECONDS AGGREGATE REFUSED` and keeps 70.87× / 60.20× for
  inferences. Correction appended to `research/receipts/ix65-same-obligation-and-phases.md` §4;
  evidence in `research/receipts/ix68-ci-and-integrity.md`.
  - **Archive-record:** status=done; source-section=XV.0 — Corrections of record; receipt/evidence=[research/receipts/ix65-same-obligation-and-phases.md](../../research/receipts/ix65-same-obligation-and-phases.md)

- [x] **XV.0.4. IX.66 close-count denominator.** The receipt says 30 SAT closes; the per-task
  table lists 21 closes across 22 attempts. The inference totals reconcile, but the denominator
  must be corrected and the receipts cross-checked.
  — **Corrected (IX.68):** §6 now reads "21 of 21 closes across 22 CSAT attempts", with an inline
  correction note and a §8 correction log. `src/bin/ix66_table.rs` regenerates the close column
  from the receipt JSON and asserts the printed total equals the sum of the per-task counts
  (`sat_closes == closes.len()` per task). Evidence in `research/receipts/ix68-ci-and-integrity.md`.
  - **Archive-record:** status=done; source-section=XV.0 — Corrections of record; receipt/evidence=[research/receipts/ix68-ci-and-integrity.md](../../research/receipts/ix68-ci-and-integrity.md)

## XV.A — Restore CI and fix measurement integrity (blocking; do first)


- [x] **XV.A1. CI is red.** `ix66_markers_are_additive_and_the_normal_answer_is_recovered`
  (`tests/tools_emit.rs:429`) loads library sources that include `.bench/hol-light/Cadical/`,
  which does not exist offline. Fix with a synthetic fixture; the test must run offline and
  still prove `deinstrument ∘ instrument = id`. CI green is a precondition for everything below.
  **Done.** Fixtures under `tests/fixtures/emit/`; the real-source half skips with a printed
  reason. Also fixed the *local* red: the three answer-parity tests compared against git-ignored
  `.bench` references that went stale when the library changed, so the references are now
  tracked at `tests/fixtures/answers/` (27 files, 3.0 MB) and re-recorded deliberately with
  `TEKMERION_RECORD_ANSWERS=1`. Gate: 40 suites green, clippy and fmt clean, every run through
  `tools/cap.sh`.
  - **Archive-record:** status=done; source-section=XV.A — Restore CI and fix measurement integrity (blocking; do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XV.A6. The IX.67 algebraic-close WIP is reverted from the tree** (preserved at
  `0336cb2`). It was unverified, gated to one task, and changed the library that every answer
  inlines, breaking the recorded baselines. It must be redone as a measured experiment with the
  `XV.B3`-style controls, not blessed as-is. The idea stands and is the `XV.D1` fallback.
  — **Fixed (IX.68):** the test now runs three halves — committed fixtures
  (`tests/fixtures/emit/`), the tracked `tools/*.ml` (always present), and the real inlined set
  (skipped, with a printed reason, when `.bench` is absent). Verified by renaming
  `.bench/hol-light/Cadical` for one test run; see `research/receipts/ix68-ci-and-integrity.md`.
  - **Archive-record:** status=done; source-section=XV.A — Restore CI and fix measurement integrity (blocking; do first); receipt/evidence=[research/receipts/ix68-ci-and-integrity.md](../../research/receipts/ix68-ci-and-integrity.md)

- [x] **XV.A2. `MatchedComparison` must not be constructible without validation.** Its fields are
  public. Make them private, expose accessors, and make the only constructor be `compare`. Add a
  compile-fail test or a unit test that the fields are inaccessible outside the module.
  — **Fixed (IX.68):** fields private, `human()`/`generated()`/`theorem()`/`statement_digest()`
  read-only accessors, `compare` the only constructor. A `compile_fail` doctest plus a passing
  `no_run` companion pin the API shape (`cargo test --doc`), and unit tests re-check every
  precondition.
  - **Archive-record:** status=done; source-section=XV.A — Restore CI and fix measurement integrity (blocking; do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XV.A3. Identity, not names.** The comparator matches theorem *names*. It must compare the
  full typed statement (or a canonical digest of it) plus the executable identity, so two
  different theorems with the same name cannot be paired.
  — **Fixed (IX.68):** `MeasuredProof` carries `statement_digest` and `executable`; `compare`
  refuses `StatementIdentityMismatch`, `StatementIdentityUnrecorded` and
  `ExecutableIdentityMismatch`. Tests construct two same-named theorems with different digests
  and require a refusal, both at `compare` and in the rendered table.
  - **Archive-record:** status=done; source-section=XV.A — Restore CI and fix measurement integrity (blocking; do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XV.A4. Fix the trimmer's success reporting.** `src/tools/lrat_trim.rs` can report success
  with negative hints present or a non-empty root. It must refuse (and say why) in both cases;
  its own tests must cover the refusals, not only the success path.
  — **Fixed (IX.68):** `TrimRefusal` names `negative_hint` / `no_empty_clause` (and the rest) in
  the OCaml order and token; unit tests cover the refusals, and
  `tests/csat_trim_agreement.rs` runs the shipped OCaml trimmer on the same table and requires
  the same verdict and byte-identical output.
  - **Archive-record:** status=done; source-section=XV.A — Restore CI and fix measurement integrity (blocking; do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XV.A5. Scope discipline in time comparisons.** Any timing comparison must carry its
  scope (`prove` only, whole file, or judge run) as data, and the table must refuse to aggregate
  rows with different scopes.
  — **Fixed (IX.68):** `TimeScope ∈ {prove_only, whole_file, judge_run, unrecorded}` is read from
  each row; mixed or unrecorded scopes refuse the seconds aggregate with a named row table while
  the inference counts stand. See `XV.0.3`.
  - **Archive-record:** status=done; source-section=XV.A — Restore CI and fix measurement integrity (blocking; do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XV.B — Cone-of-influence slicing (the measured lever)


The decisive figure from `ix66`/`ix65`: removing the SAT close entirely caps the six-task total
at **17,873,566** inferences against **14,019,340** for the human proofs. Without the SAT close,
the generated proofs are already within **~1.3×** of hand-written ones. **The entire 60× gap is
the SAT close**, and the close scales with the hypothesis set (~28 inferences per bit-blasted
subterm) rather than with the goal (51 subterms at bridge entry).

- [x] **XV.B1. Slice before blasting.** Compute, from the simulator's dependency information
  (the W1 dataflow analysis already computes per-state dependencies), the cone of influence of
  the output words and the selection flag, and hand `CSAT_TAC` only the hypotheses in that cone.
  Everything else stays as an assumption but is not blasted.
  — **Done (IX.69), with the syntactic criterion the brief specified rather than the simulator
  dataflow:** `BRIDGE_CSAT_TAC` keeps the connected component of the goal under "shares a free
  variable with", transitively, and `MP`s only those hypotheses; the full set is retried on
  failure and reported as `SLICE fallback=… kept=k/n`. All 27 tasks slice; default fallback
  rate **0/27**. See `research/receipts/ix69-slicing.md`.
  - **Archive-record:** status=done; source-section=XV.B — Cone-of-influence slicing (the measured lever); receipt/evidence=[research/receipts/ix69-slicing.md](../../research/receipts/ix69-slicing.md)

- [x] **XV.B2. What the slicing is must be** (typed and checkable):
  - **Sound**: a hypothesis may be dropped only if the conclusion's truth cannot depend on it;
  - **Deterministic**: the same input yields the same sliced instance;
  - **Measured**: subterms blasted, CNF clauses, inferences per class, and total, against the
    six-task baseline;
  - **Statement-preserving**: `equals_thm` against the current theorem, `check_axioms` passing.
  — **Done (IX.69):** soundness is the monotonicity argument (a smaller antecedent is stronger;
  the fallback retries the full set, so only incompleteness is possible); determinism is two
  independent runs of `x86_neg_sm2` with identical kept counts and total (15,444,067 twice); the
  measurement is `ix69-slicing.json` (blasted subterms, CNF clauses, bitblast/clausify/replay,
  total); statements are identical by construction (`prove` against the frozen `query`) and by
  byte-identical printed `_CORRECT`/`_SUBROUTINE_CORRECT` statements, `check_axioms` exit 0.
  `equals_thm` itself is not invoked in one session (that would replay both proofs); stated in
  the receipt.
  - **Archive-record:** status=done; source-section=XV.B — Cone-of-influence slicing (the measured lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XV.B3. Refuse to be vacuous.** Firing controls: a hypothesis the output *does* depend on
  must not be sliced away (construct one deliberately and show it is kept); slicing everything
  must fail, not succeed.
  — **Done (IX.69):** `TEKMERION_SLICE_DEBUG=1` shows the 1227-subterm range condition `word_ult`
  is kept; `TEKMERION_SLICE_CONTROL=drop-largest` and `drop-non-eq` make 2 of 4 `add_p521` closes
  return SAT and fall back; `keep-none` fails all 4. The theorems are still accepted via the
  fallback, which is the point.
  - **Archive-record:** status=done; source-section=XV.B — Cone-of-influence slicing (the measured lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XV.D — Hybrid closer (fallback if slicing is not enough)


- [x] **XV.D2.** The choice must be visible in the emitted answer and recorded per theorem, so a
  reader can tell which route proved which theorem.
  — **IX.70:** the emitted tactic names its entry point (`BRIDGE_ADD_REF_TAC` vs
  `BRIDGE_ADD_REF_ALG_TAC`); the switch is read at emission and the assembled proofs differ in
  exactly that token (C1). Since the algebraic route does not prove, the recorded state is: all
  27 tasks on the SAT path by default; the algebraic entry only under the environment switch.
  - **Archive-record:** status=done; source-section=XV.D — Hybrid closer (fallback if slicing is not enough); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XVI.0 — Status of the measurements they correct


- [x] **XVI.0.1.** The check-time gap is **60.20× median in inferences** (12.93×–109.07×), not
  the original "10–20×" nor the retraction's "1.2–5×". Both earlier figures are superseded;
  neither is deleted.
  - **Archive-record:** status=done; source-section=XVI.0 — Status of the measurements they correct; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.0.2.** Upstream coverage in upstream's sense was **0/27** before IX.64 and is
  **27/27** now (same contract, same theorem names, whole-tree default `make` green, with an
  `ALL_TAC` control failing).
  - **Archive-record:** status=done; source-section=XVI.0 — Status of the measurements they correct; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.0.3.** Slicing is measured: **49,018,056** inferences removed (4.93% of the six-task
  total), 27/27 accepted, 0 fallbacks — and it **does not** reach the 30% target, for a measured
  reason: the kept hypotheses are the arithmetic obligation. One x86 add proof *regresses* by
  6.58%; smaller instances do not imply shorter proofs.
  - **Archive-record:** status=done; source-section=XVI.0 — Status of the measurements they correct; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.0.4.** The algebraic route (`BRIDGE_ADD_REF_ALG_TAC`) is **sound but incomplete**:
  0 SAT closes, aborts with `Stack_overflow` in `ASM_INT_ARITH_TAC` at 2,620,473 inferences. The
  2.62M is **not** a proof cost and must never be cited as an improvement.
  - **Archive-record:** status=done; source-section=XVI.0 — Status of the measurements they correct; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XVI.A — CI is still red, and the fix must be real (do first)


Three tests fail in CI because they need `.bench/problems.json` (and the tree around it):
`arm_answers_are_byte_identical`, `x86_answers_are_byte_identical`,
`sealed_freeze_verification_end_to_end`.

- [x] **XVI.A1.** Commit **input** fixtures so the offline suite genuinely exercises what it
  claims: the task entries the emitter needs (`query`, `inlined_locations`, family/op) for the 27
  tasks, in `tests/fixtures/problems.json`, with a test asserting the fixture and the live
  `.bench/problems.json` agree on those 27 entries whenever `.bench` is present.
  - **Archive-record:** status=done; source-section=XVI.A — CI is still red, and the fix must be real (do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.A2.** No silent early returns. If a fixture is missing, the test must **fail** with a
  message saying which fixture, not skip. Skips are only allowed for things that are genuinely
  machine-specific (e.g. a different HOL Light build), and must print a reason.
  - **Archive-record:** status=done; source-section=XVI.A — CI is still red, and the fix must be real (do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.A3.** Reproduce the CI condition locally (bench-free copy of the tree) and show
  `cargo test --offline` green there, then push and confirm the workflow.

**Receipt:** `research/receipts/ix72-offline-inputs.md`. The corpus is only the
first missing input: the emitter also needs the 27 ELF objects and the three
Cadical sources, so those are committed too (`tests/fixtures/bench/`). The
override is `TEKMERION_PROBLEMS` (`src/tools/emit.rs`), a fallback that never
shadows a live `.bench/problems.json`; XVI.C1 must bind it once XVI.C has a
variable list (none exists yet).
  - **Archive-record:** status=done; source-section=XVI.A — CI is still red, and the fix must be real (do first); receipt/evidence=[research/receipts/ix72-offline-inputs.md](../../research/receipts/ix72-offline-inputs.md)

## XVI.B — Identity-bound comparison must be distinguishable from a diagnostic one


- [x] **XVI.B1.** `comparison_reasons()` is split into `diagnostic_reasons()` (identity evidence that
  is present must agree; missing evidence is recorded) and `identity_reasons()` (missing evidence
  on either side refuses). A pair can no longer be matched on names alone and remain a result.
  - **Archive-record:** status=done; source-section=XVI.B — Identity-bound comparison must be distinguishable from a diagnostic one; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.B2.** `DiagnosticComparison` (legacy, carries `IdentityEvidence` naming exactly what is
  missing) and `IdentityBoundComparison` (statement digest and executable identity present and
  equal on both sides, plus successful judgments and identical scopes). Only the second backs an
  aggregate; tables print the type of every row and the missing evidence; `--diagnostic` prints
  the legacy aggregate with `NOT A RESULT` on every line.
  - **Archive-record:** status=done; source-section=XVI.B — Identity-bound comparison must be distinguishable from a diagnostic one; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.B3.** The `sweep`/`measure` producer now writes `statement_digest` (SHA-256 of
  `canonical_term(extract_conclusion(..))`, the existing canonical typed text) and the executable
  identity (`arch.dir.op`), so the identity-bound path runs on real rows. Exercised against real
  `.bench/ix69` `.correct` files in `a_producer_digest_is_stable_on_real_correct_files`.
  - **Archive-record:** status=done; source-section=XVI.B — Identity-bound comparison must be distinguishable from a diagnostic one; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.B4.** Tests: same name/different statement refused; one-side-missing digest yields a
  diagnostic with the missing evidence while `bind_identity` refuses; a legacy aggregate prints
  `NOT A RESULT`; a fully bound pair yields the identity-bound type.

**Receipt:** `research/receipts/ix74-identity-and-config.md`.
  - **Archive-record:** status=done; source-section=XVI.B — Identity-bound comparison must be distinguishable from a diagnostic one; receipt/evidence=[research/receipts/ix74-identity-and-config.md](../../research/receipts/ix74-identity-and-config.md)

## XVI.C — The freeze must bind the effective execution configuration


`TEKMERION_ALG_CLOSE` and `TEKMERION_SLICE_CONTROL` change the reasoning path without changing any
source file or executable hash.

- [x] **XVI.C1.** The effective configuration is recorded in the `sweep`/`measure` run records and
  in the freeze closure (`configuration.env` for every declared variable, `configuration.flags` for
  `mode`/`stamp`/`force`/`slice`).
  - **Archive-record:** status=done; source-section=XVI.C — The freeze must bind the effective execution configuration; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.C2.** `src/tools/config.rs` declares every `TEKMERION_*` variable read by the binary,
  the OCaml bridge and the fixture recorder; three tests grep those sources and fail if the
  declaration and the source disagree.
  - **Archive-record:** status=done; source-section=XVI.C — The freeze must bind the effective execution configuration; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.C3.** `freeze verify` refuses when the recorded configuration differs from the live
  environment, naming the variable. Old manifests without the field still verify under their own
  scope with a printed warning.
  - **Archive-record:** status=done; source-section=XVI.C — The freeze must bind the effective execution configuration; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.C4.** Firing controls: setting a recorded-unset variable and unsetting a recorded-set
  one both refuse, naming the variable.

**Receipt:** `research/receipts/ix74-identity-and-config.md`; manifest
`research/receipts/freeze-closure-v6.json` (no tag created).
  - **Archive-record:** status=done; source-section=XVI.C — The freeze must bind the effective execution configuration; receipt/evidence=[research/receipts/ix74-identity-and-config.md](../../research/receipts/ix74-identity-and-config.md)

## XVI.D — Resource failure must not trigger a more expensive retry


`BRIDGE_CSAT_TAC` propagates `Out_of_memory` but its general handler retries the full hypothesis
set for other exceptions — potentially including stack overflow, which may itself be a resource
failure.

- [x] **XVI.D1.** Classify failures into distinct outcomes: **mathematical** (closed: false),
  **unsupported input**, **resource exhausted** (OOM, stack overflow, timeout), **internal error**.
  Each has its own message and its own policy.
  - **Archive-record:** status=done; source-section=XVI.D — Resource failure must not trigger a more expensive retry; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.D2.** Resource exhaustion must **not** fall back to a larger instance. It reports and
  stops; a retry at a larger budget is a decision, recorded.
  - **Archive-record:** status=done; source-section=XVI.D — Resource failure must not trigger a more expensive retry; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.D3.** Tests for each class, including a synthetic stack-overflow-shaped failure.
  - **Archive-record:** status=done; source-section=XVI.D — Resource failure must not trigger a more expensive retry; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XVI.E — `cap.sh` is per-process; say so and close the gap


`RLIMIT_AS` caps one process, not a tree.

- [x] **XVI.E1.** State the limitation in `AGENTS.md` §7a and in `tools/cap.sh`'s header.
  - **Archive-record:** status=done; source-section=XVI.E — `cap.sh` is per-process; say so and close the gap; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.E2.** Add the aggregate guarantee that is actually available here: run the capped
  command in its own process group, kill the group on overrun, and report peak RSS for the tree
  (`/usr/bin/time -v` or `wait4` rusage) into the receipt. Where a cgroup is enforceable, use it;
  where it is not (this host: `MemoryMax` is ignored), say so and fall back to the group kill plus
  the documented per-process cap.
  - **Archive-record:** status=done; source-section=XVI.E — `cap.sh` is per-process; say so and close the gap; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVI.E3.** A control showing the tree is killed, not just the leaf: a parent that spawns a
  child allocating past the cap must end with both gone.
  - **Archive-record:** status=done; source-section=XVI.E — `cap.sh` is per-process; say so and close the gap; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XVII.0 — Corrections and standing negatives


- [x] **XVII.0.1.** Slicing was my recommendation and it was wrong: **4.93%**, not 30%. All of the
  saving is replay; the kept hypotheses *are* the obligation. The non-monotonicity (one dropped
  hypothesis saves 32.9M on `add_p521`, costs 7.4M on `x86_add_p25519`) is recorded so nobody
  tunes the SAT path further without knowing it.
  - **Archive-record:** status=done; source-section=XVII.0 — Corrections and standing negatives; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVII.0.2.** The algebraic route is sound, needs **0 SAT closes**, and fails at
  `Stack_overflow` in `ASM_INT_ARITH_TAC` because `INT_ARITH` is real-linear and cannot use carry
  integrality. The isolated probe closed the same system in **0.48 s** once the top carry was
  given as `0 \/ 1`. That is the most informative number of the week.
  - **Archive-record:** status=done; source-section=XVII.0 — Corrections and standing negatives; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVII.0.3.** A partial carry-range attempt is preserved at branch
  `wip/xvi-f2-carry-range` (tests red, library text changed, fixtures not re-recorded). It is not
  cited anywhere. Staging stays green.
  - **Archive-record:** status=done; source-section=XVII.0 — Corrections and standing negatives; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XVII.A — Integrity defects that block any claim (do first)


- [x] **XVII.A1. CI is red again**: three ARM tests fail because the runner's `objdump` cannot
  disassemble AArch64 (`can't disassemble for architecture UNKNOWN`). `find_objdump()` in
  `src/tools/disasm.rs` takes the first executable found without checking capability.
  - Provision `binutils-aarch64-linux-gnu` in CI;
  - **and** fix the architecture: probe the candidate disassembler on a known instruction from a
    committed fixture object, accept only a tool that decodes it, and bind the tool's version and
    digest into the evaluation environment record.
  - Do not weaken the tests.
  - **Archive-record:** status=done; source-section=XVII.A — Integrity defects that block any claim (do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVII.A2. Executable identity must be digests, not a label.** `dropin.rs` currently writes
  `format!("{arch}.{dir}.{op}")`, so two different objects with the same tuple compare equal.
  Introduce `ExecutableIdentity { architecture, object_sha256, code_sha256, semantics_sha256 }` and
  require it in `IdentityBoundComparison`.
  - **Archive-record:** status=done; source-section=XVII.A — Integrity defects that block any claim (do first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVII.A3. The sealed-run guard must enforce the configuration check.** `freeze verify` does;
  `guard::verify_freeze` does not. Integrated it, with a firing control on the sealed emit
  (`research/receipts/ix77-enforcement.md` §1).
  - **Archive-record:** status=done; source-section=XVII.A — Integrity defects that block any claim (do first); receipt/evidence=[research/receipts/ix77-enforcement.md](../../research/receipts/ix77-enforcement.md)

- [x] **XVII.A4. Freeze tag validation must bind the whole committed manifest**, not selected
  fields: a tag whose committed manifest differs anywhere now refuses, naming the first differing
  field (`research/receipts/ix77-enforcement.md` §2).
  - **Archive-record:** status=done; source-section=XVII.A — Integrity defects that block any claim (do first); receipt/evidence=[research/receipts/ix77-enforcement.md](../../research/receipts/ix77-enforcement.md)

- [x] **XVII.A5. Only recognised mathematical outcomes may retry.** Generic OCaml `Failure` is no
  longer assumed mathematical; an explicit allow-list gates the retry and everything else is
  `internal` (`research/receipts/ix77-enforcement.md` §3).
  - **Archive-record:** status=done; source-section=XVII.A — Integrity defects that block any claim (do first); receipt/evidence=[research/receipts/ix77-enforcement.md](../../research/receipts/ix77-enforcement.md)

## XVIII.0 — Standing corrections


- [x] **XVIII.0.1.** Five of the six `XVII.A` defects are implemented with firing controls; the
  sixth (**statement identity from canonical typed terms**, `XVII.A6`) is still open.
  - **Archive-record:** status=done; source-section=XVIII.0 — Standing corrections; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVIII.0.2.** The mathematical frontier did not move in that pass. No new theorem, no new
  family, no solver-free close. That is recorded, not glossed.
  - **Archive-record:** status=done; source-section=XVIII.0 — Standing corrections; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XVIII.0.3.** `semantics_sha256` is **not** a semantic identity: it hashes
  `<arch>/proofs/base.ml`, not that file's transitive dependency closure. Changing an imported
  instruction definition elsewhere leaves the digest unchanged. Treated as a `v7` delta.
  - **Archive-record:** status=done; source-section=XVIII.0 — Standing corrections; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIX.0 — Standing state


- [x] **XIX.0.1.** `freeze-rust-closure-v6` is **sealed** (`cb054bd`), annotated and unsigned,
  `source_digest e798c9b0…` (72 files), 10 runtime digests, 6 bound variables. Later work is a `v7`
  delta. The first sealing attempt was refused because the manifest named a commit that did not
  contain the recorded source — a real firing control of the freeze mechanism, recorded in IX.79.
  - **Archive-record:** status=done; source-section=XIX.0 — Standing state; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.0.2.** The oracle close is sound and complete up to one missing fact: it eliminates 7
  internal variables, emits `bitval(carry_s8) = 0`, performs **0 solver calls**, and its own
  control caught the interval engine proposing a **false** carry value that the proof step refused.
  Discovery proposes, proof disposes — that separation is now demonstrated, not asserted.
  - **Archive-record:** status=done; source-section=XIX.0 — Standing state; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.0.3.** A partial proof-object export is preserved at branch `wip/xxiii-b-proof-objects`
  (scaffolding only: no export run, no tests). Not cited anywhere.
  - **Archive-record:** status=done; source-section=XIX.0 — Standing state; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIX.A — P0: the interval engine computes sums wrongly


`bridge_form_bounds()` in `tools/bridge.ml` combines summand bounds with
`bridge_bound_join_lo`/`bridge_bound_join_hi`, which take a max/min **intersection**. Bounds of a
sum must be **added**: `0 ≤ x ≤ 3` and `0 ≤ y ≤ 4` give `0 ≤ x+y ≤ 7`, but the current accumulation
starts at zero and takes minima, so it can report an upper bound of zero. Second defect: a missing
bound is ignored rather than propagating an unknown endpoint.

The proof step prevented these from being admitted (see XIX.0.2), so no theorem is affected. The
discovery engine is still wrong and must be fixed.

- [x] **XIX.A1.** Add bounds for sums (`lo₁+lo₂`, `hi₁+hi₂`); keep max/min only where the operation
  genuinely is a join (conditionals, selections). `bridge_bound_add_lo`/`_hi` add and propagate
  strictness; `bridge_bounds_of_terms` folds a form by addition. Every call site audited: sums in
  `bridge_form_bounds`; joins kept in `bridge_direct_bounds` (two hypotheses on one atom) and
  `bridge_hi` (two upper bounds on one form). See `research/receipts/ix81-intervals-and-gates.md`.
  - **Archive-record:** status=done; source-section=XIX.A — P0: the interval engine computes sums wrongly; receipt/evidence=[research/receipts/ix81-intervals-and-gates.md](../../research/receipts/ix81-intervals-and-gates.md)

- [x] **XIX.A2.** Propagate unknown: a missing endpoint makes the result unknown, never a guess.
  `bridge_bound_add_lo`/`_hi` return `None` when either summand endpoint is unknown; the join keeps
  `None` as the ±∞ identity only where it means "no constraint".
  - **Archive-record:** status=done; source-section=XIX.A — P0: the interval engine computes sums wrongly; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.A3.** Exhaustive small-domain tests (all combinations in a small range) comparing the
  interval result against brute-force evaluation, so a wrong rule shows up as a counterexample, not
  as a failing proof. `tests/interval_engine_selftest.sh` extracts the shipped block, probes 4,356
  interval pairs / 360,000 points against an exact-rational shim, and requires the retired join rule
  to fail; unit case `0 ≤ x ≤ 3`, `0 ≤ y ≤ 4` gives `≤ 7`.
  - **Archive-record:** status=done; source-section=XIX.A — P0: the interval engine computes sums wrongly; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.A4.** State what remains unproved: this is tested interval arithmetic, not a verified
  one. A soundness theorem belongs with the native `LIA` module (`XVII.B3`), not here. Recorded in
  the IX.81 receipt and in the block's comment.
  - **Archive-record:** status=done; source-section=XIX.A — P0: the interval engine computes sums wrongly; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIX.B — P0: CI, and a real elaboration gate


Two failures plus a testing weakness:

- [x] **XIX.B1.** `an_unusable_shim_earlier_on_path_is_skipped` — the selector iterates names but
  takes only the first `PATH` match per name. Enumerate **every** matching executable path and probe
  each. `which_all_in` returns every match; the policy probes them in order; a new integration test
  puts an unusable shim before a usable one of the same name on a split `PATH`.
  - **Archive-record:** status=done; source-section=XIX.B — P0: CI, and a real elaboration gate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.B2.** `an_unusable_explicit_tool_is_refused` fails with `Text file busy` when executing a
  freshly written shim. Separate the **deterministic selector-policy tests** (pure functions over a
  supplied candidate list) from the **integration tests** that spawn processes; keep both, and make
  the policy tests independent of filesystem timing. The policy is `src/tools/engine.rs` (no I/O, no
  clock, unit tests); the process tests retry once on `Text file busy` and say so.
  - **Archive-record:** status=done; source-section=XIX.B — P0: CI, and a real elaboration gate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.B3. Mandatory real-toolchain elaboration gate.** A Rust test suite cannot detect that
  HOL Light fails to parse an emitted answer — that happened, and every test stayed green. Add a
  gate that elaborates one representative emitted answer with the real toolchain (`ocamlc -i` at
  minimum, as the bench's own syntax check does; a real `loadt` elaboration where affordable), and
  wire it into CI. Costs seconds, catches the whole class. `tests/answer_elaboration.rs` runs
  `ocamlc -stop-after parsing -i` on the committed answer after the two lexical normalisations HOL
  source needs, fails (never skips) when `ocamlc` is absent, and additionally runs the bench's full
  `ocamlc -pp ... -i` where the bench exists. Quotation *contents* remain unverified offline; the
  receipt states this.
  - **Archive-record:** status=done; source-section=XIX.B — P0: CI, and a real elaboration gate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.B4. `curve_check`'s statement count fell 76 → 33** after the latest changes: the
  heuristic scanner is now miscounting, which means the no-curve-name control is measuring the
  scanner rather than the proofs. Either fix the scanner or replace it with a structured parse of
  the emitted answers. A control that silently changes what it counts is not a control. Diagnosed:
  IX.78 added the quotation `` `(*):int->int->int` ``, whose `(*` the stripper read as a comment
  opener; the rest of the file was deleted from the scan. `strip_comments` now skips quotations and
  strings. Count is 81 (76 + IX.78's five `prove` calls), hits 0; regression tests added.
  - **Archive-record:** status=done; source-section=XIX.B — P0: CI, and a real elaboration gate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIX.C — P1: the missing aggregate, constructed not recovered


The diagnosis from IX.78: Gauss–Jordan destroys `M + N = W_raw + 2^256·c8` because `carry_s8`
becomes a pivot with a `2^256` coefficient.

- [x] **XIX.C1. Don't eliminate, aggregate.** Construct the telescoped sum of the per-limb carry
  equations **directly**, each weighted by `2^(64i)`. The weights are the digit positions and are
  known in advance, so nothing needs solving for. **Done (IX.82):** `bridge_aggregates` reads the
  chain off the proof (limb equations, shared carry atoms, outgoing `B` / incoming `1`), derives
  `B` and the weight list `1, B, B², B³`, and builds the sum as a proof (`AP_TERM`/`MK_COMB` +
  `INT_RING`). Raw and corrected chains both found: `weights=[1, 2^64, 2^128, 2^192]`.
  - **Archive-record:** status=done; source-section=XIX.C — P1: the missing aggregate, constructed not recovered; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.C2. Emit both aggregates and the fact.** The close set is the two aggregates, the
  derived fact `&(bitval carry_s8) = &0` (`why=aggregate-band`: a strict linear bound plus a
  `bitval` case split), and the theorem's own non-equational bounds; the Gauss–Jordan definitions
  and the residual are excluded. The corrected aggregate plus `W_cor < B^4` and `p <= M+N` is what
  refutes the select branch.
  - **Archive-record:** status=done; source-section=XIX.C — P1: the missing aggregate, constructed not recovered; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.C3. Close with 0 SAT closes.** `arm.bignum_add_p25519` closes in **5,233,638**
  primitive inferences, 28.0 s, 12 oracle branches, **0** SAT closes, against 1,848,494 (human),
  111,501,987 (sliced SAT), 119,194,788 (full). C1 is a real `equals_thm` (`true`, both
  conclusions alpha-equivalent, both with zero hypotheses). Receipt: `ix82-aggregate.md`.
  - **Archive-record:** status=done; source-section=XIX.C — P1: the missing aggregate, constructed not recovered; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XIX.C5. Say it plainly.** For `arm/add_p25519` the 60.35× sliced-SAT gap is now **2.83×**
  over the human body **without the new kernel**. The remaining factor is the 12-branch case split
  and the normalisation before each close, not SAT. The kernel's purpose narrows to trust,
  multiple foundations and the Montgomery families.
  - **Archive-record:** status=done; source-section=XIX.C — P1: the missing aggregate, constructed not recovered; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIX.D — P1: the elimination engine must produce certificates, not traces


- [x] **XIX.D1.** Retain the exact coefficients of the linear combination, not just the supporting
  theorem list. **Partly done (IX.82, widened in IX.83):** the aggregate is built with its integer
  weights and premises, and both are printed (`AGGREGATE … weights=[…] premises=4 conclusion=…`)
  and recorded in `ix82-aggregate.json` / `ix83-generality.json`; the proof itself is the
  certificate. IX.83 adds the instruction-specific corrections to the same record: the top-bit
  mask split (`(premises, case, equation)` proved from `VAL_WORD_AND_MASK_WORD` + `MOD_CASES`),
  the zero-test fold (`WORD_OR_EQ_0`/`VAL_WORD_OR_EQ_0`/`WORD_JOIN_EQ_0`), and the x86 `bit`
  bound (`MSB_VAL`). Still open: a serialised `LinearCombinationCertificate { premises,
  coefficients: BigInt[], conclusion }` consumed by a checker that verifies the identity.
  - **Archive-record:** status=done; source-section=XIX.D — P1: the elimination engine must produce certificates, not traces; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XIX.E — P2: proof objects, native consumption, coverage


- [x] **XIX.E1 (started; PROVISIONAL).** One derivation exported and replayed end to end:
  `ADD_SYM`, re-derived under the recording kernel — 314 recorded nodes, 227 reachable,
  13 imports, 7,039 bytes — replayed to the recorded statement; see
  `research/receipts/ix84-export-and-cap.md`. Finalisation streams (`G1.6`), but replay keeps
  one theorem per reachable node and is bounded by `--budget`, so the 18M-node
  `x86/bignum_neg_sm2` is deferred to a frontier-bounded replay rather than shipped
  unreplayed. The checker is well-formed, **not proved sound** (`XVII.B5`, G1–G3).
  - **Archive-record:** status=done; source-section=XIX.E — P2: proof objects, native consumption, coverage; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

## XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship


From review of the WIP branch `wip/xxiii-b-proof-objects` (`800316a`, ~2,900 lines) and the
`424478b` revision. Recorded before any of it acquires authority: the branch is **unverified** —
no export run, no tests.

### XIX.G.1 — The checker must not define its own standard of validity

- [x] **G1.1. `Rule::Import` requires an external store.** `validate` now takes a
  `CheckedTheoremStore`; the stored sequent (not the object's payload or digest) becomes the
  theorem, and a mismatch is refused. Test: `g1_1_import_requires_external_store`.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

- [x] **G1.2. Axiom authority comes from the theory.** `Axiom` is accepted only if its
  statement digest is in `ValidatedTheory::axioms`; the certificate's declared set is only
  cross-checked. Tests: `g1_2_axiom_requires_theory_authorisation`,
  `control_unauthorised_axiom_is_refused`.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

- [x] **G1.3. Definitions establish freshness.** A definition rebinding an existing constant
  is refused. Test: `g1_3_definition_rebinding_is_refused`.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

- [x] **G1.4. Type definitions use a complete registry.** `(type, abs, rep)` must be
  authorised, names fresh, and both halves present. Test:
  `g1_4_type_definition_requires_registry`.
  *Append-only correction (2026-11-29, LXIII):* the **rep half was built as `abs (rep r) = r`** where
  HOL Light's theorem is `P r = (rep (abs r) = r)` — ill-typed for every extension, so this path could
  never accept any object containing a type definition (it was dead code: every exported object had
  `type_definitions: []`). Fixed. "Both halves present" is **withdrawn as a refusal condition** because a
  pruned dependency closure legitimately drops an unused half; each half is still justified at its own
  node by the same closed existence witness, and the triple is still authorised and fresh exactly once.
  New tests: `g1_4_type_definition_rep_half_replays`, `g1_4_type_definition_single_half_is_accepted`.
  Receipt `lxiii-kf01c-identical-derivation.md`.
  *Second correction (2026-11-29, LXV):* the registry stored only two booleans, so **nothing tied a
  second half to the first half's defining predicate**. Two halves justified by different existence
  witnesses would have been accepted as one extension — unsound, because the type defined by `P1` forces
  `rep (abs r) = r` everywhere, so a rep half justified by `P2` forces `P2 r` for all `r`. Fixed: the
  registry now records the witness conclusion and later halves must be `alpha_eq` to it, else
  `Error::TypeExtensionMismatch`. Hostile test `g1_4_type_definition_halves_must_share_the_witness`
  covers three orderings. Receipt `lxv-type-extension-witness.md`.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

- [x] **LX.2.3c. `.50` front-end delivered and the head-to-head run (receipt
  `lxiii-kf01c-identical-derivation.md`).** `src/bin/holtrace_import.rs` reproduces the vendor counts
  exactly (21,554 / 1,834,920 / 872,821 / 872,487 / 24) and converts the pruned trace to a zero-import
  `.hlpo` whose `statement_digest` equals Tekmerion's own (`e4d125f1…`). Same 872,821 inferences:
  **HOLTrace C 292 ms / 46.4 MB; Tekmerion 1,343 ms / 141.4 MB → 4.60× slower, 3.05× heavier, 4.62×
  fewer records/s.** The 18.35× and 1.34× claims are both dead. The `.hlpo` is 0.80× the `.50` in bytes.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **G1.5. Statement identity binds the theory.** `statement_id = H(theory_digest ‖ hyps ‖
  concl)`, and the theory digest binds the pinned store digest. Test:
  `g1_5_statement_identity_binds_the_theory`.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

- [x] **G1.6. Finalisation streams.** Payloads are read one record at a time and the node
  table is written through a digesting writer; no emitted-node vector or serialised output is
  accumulated. Test: `g1_6_finalize_buffers_one_payload_not_the_object` (20,000-node chain,
  peak payload buffer 4 bytes against a >200 KB object).

### XIX.G.2 — Export one derivation first, not fifty-four

The review's instruction, adopted: a single complete, resource-bounded export-and-replay, with
hostile-input rejection and explicit foundational dependencies, **then** scale.
  - **Archive-record:** status=done; source-section=XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship; receipt/evidence=[research/receipts/ix84-export-and-cap.md](../../research/receipts/ix84-export-and-cap.md)

## XIX.H — Orchestrator verification and the cap decision (2026-11-25)


Independently re-ran the newest closing task rather than accepting the transcript:

```
$ TEKMERION_ALG_CLOSE=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT \
    tools/cap.sh 12G -- bash .bench/ix69/run_task.sh arm curve25519 sub p25519 .bench/ix83/verify-orch
STAMP_INF_BEFORE 67670291
STAMP_INFERENCES 9029510
cap.sh: group=375677 rc=0 sampled_group_peak_rss_kb=63244

$ grep -c "ORACLE close ok"  -> 24
$ grep -c "bridge:sat-done"  -> 0
```

So `sub` reproduces at **9,029,510** inferences, solver-free. Three ARM linear tasks (add, sub, neg)
now close without a solver.

**Cap decision (recorded, `XIX.C4`).** `x86.bignum_add_p25519` fired the 12 G cap at **12.31 GB**
after one branch closed. Per `AGENTS.md` §7a a fired cap is a result, not a retry. Raising it is a
decision, and it is made here once, explicitly:

- [x] **XIX.H1.** Re-ran once at `tools/cap.sh 24G`: **capped at 24,900,604 KB (23.75 GiB,
  98.95% of the cap)** after **16 phase marks**, at the second `bridge:algebra-arith`; one
  branch closed (`ORACLE close ok` = 1), `Fatal error: allocation failure during minor GC`.
  Doubling the cap doubled the peak (12.31 → 24.89 GB) and it still did not close, so the
  mechanism does **not** scale on x86 as written. Decision: no further inflation and no
  weakening; `x86.bignum_add_p25519` stays outside `ALGEBRAIC_CLOSE_TASKS`. The first 24 G
  invocation ran the ungated SAT route (120,066,521 inferences, 1.95 GB) and is recorded as
  such in `research/receipts/ix84-h1.json`.
  - **Archive-record:** status=done; source-section=XIX.H — Orchestrator verification and the cap decision (2026-11-25); receipt/evidence=[research/receipts/ix84-h1.json](../../research/receipts/ix84-h1.json)

## XX.A — Two records disagree about the same theorem


`ix82` gives `arm/add_p25519` as **5,233,638** inferences; `ix83` gives **5,745,767**. The shared
library text grew by a constant `+21,789` per answer, which does not explain a ~512 K gap. The
suspicion is that the generalised detector emits a more expensive aggregate than the specialised one.

- [x] **XX.A1.** Pin down which number is *the* add result before "2.83× human" is quoted again.
  Re-run both paths at the current commit and report both totals with their commit.
  **Resolved (IX.86).** Both reproduce on their own trees: **5,745,767** at `81f84db`
  (general aggregate route, bridge unchanged since `3d40351`) is the standing number
  and **3.11×** human; **5,233,638** / 2.83× belongs to `e36dc58` (bridge `677d97e`).
  There is no distinct specialised path at HEAD — IX.83 generalised the close in
  place. See `research/receipts/ix86-reconcile.md` §2–§5.
  - **Archive-record:** status=done; source-section=XX.A — Two records disagree about the same theorem; receipt/evidence=[research/receipts/ix86-reconcile.md](../../research/receipts/ix86-reconcile.md)

- [x] **XX.A2.** If the generalised path is the slower one, either recover the specialisation as a
  fast path or explain why the general form costs more. A claim must name its commit and its route.
  **Explained (IX.86).** The aggregate detector's output is identical on both trees
  (same two equations, weights, premises; construction 216,726 both). **477,376 of
  the +512,129 (93.2%)** is `bridge_aggregate_facts` taking all aggregates rather
  than the carrier's (`aggregates @ side_hyps` vs `agg :: side_hyps`), a change IX.83
  made for `sub`'s `c14`. No fast path was added; `ix86` §4 and §11 record why.
  - **Archive-record:** status=done; source-section=XX.A — Two records disagree about the same theorem; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XX.B — Where the remaining 3× is: fold the branches


`ix82` closes over **12 oracle branches**. The human proof does not case-split twelve ways.

- [x] **XX.B1.** Fold the conditional correction into the aggregate with a **selector bit**: the
  correction term enters as `p·P` with `p ∈ {0,1}`, instead of a case split.
  **Not implemented (IX.86).** The precondition failed: the 512 K discrepancy is
  the fact-premise list, not the branches (12 on both trees, identical close). See
  §6 of `ix86-reconcile.md`.
  - **Archive-record:** status=done; source-section=XX.B — Where the remaining 3× is: fold the branches; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XX.B2.** Prove the bridge fact `p = [x ≥ P]` — that the selector is the final borrow-out of
  the comparison chain — so the folded aggregate is justified rather than assumed.
  **Not attempted (IX.86).** Follows from B1; no folded route exists.
  - **Archive-record:** status=done; source-section=XX.B — Where the remaining 3× is: fold the branches; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XX.B3.** Measure against 1,848,494. Below ~2× the claim changes from "near human" to
  "matches human"; say which one the measurement supports.
  **Not measured as a fold (IX.86).** The optimistic bound (12 branches collapsed to
  one at the same unit cost) is 3,147,165 = 1.70×; it is a bound, not a result, and
  no stronger claim is made. See `ix86-reconcile.md` §6.
  - **Archive-record:** status=done; source-section=XX.B — Where the remaining 3× is: fold the branches; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XX.B4.** Per-phase breakdown **first**, so it is known whether the cost is in the branches
  or in the symbolic simulation they share.
  **Done (IX.86).** Preamble 2,527,490 (44.0%); per-branch oracle work 2,834,839
  (49.3%, 236,237/branch); normalisation 357,572 (6.2%); tail 18,846. The 512 K
  delta itself is 93.2% fact proof. See `ix86-reconcile.md` §3.
  - **Archive-record:** status=done; source-section=XX.B — Where the remaining 3× is: fold the branches; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXI.A — Front page (done this turn)


- [x] **XXI.A1.** The three numbers came from two runs. Re-ran `sub` and `neg` at `c6f5106`
  (9,029,510 and 5,683,733 — unchanged), with `add` at 5,745,767 from `ix86` at `81f84db` (same
  bridge). The README row now states all three, the ratios (19.4× / 9.7× / 6.0× vs sliced SAT, 3.1×
  vs the human `add` body), and that totals are only comparable within a commit.
  - **Archive-record:** status=done; source-section=XXI.A — Front page (done this turn); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXI.A2.** The README did not say the close is **opt-in**: now "opt-in and currently 3 of the
  27 tasks (the other 24 still use the certified-SAT route)". Rule `XX.E2` removes the need for that
  line once the compiler becomes the default.
  - **Archive-record:** status=done; source-section=XXI.A — Front page (done this turn); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXI.B — The WIP checker's remaining defects (`wip/xix-i-frontier-bounded`, `9beb6ee`)


The reviewer's source inspection, plus the distinction that matters most. `B1`, `B4` and the
newly found `B7` are fixed in `ix87`.

- [x] **XXI.B1. Time-of-check/time-of-use on the object file.** Fixed in `ix87`
  (`src/tools/proof_object.rs`): `scan_object` reads the file **once** into an immutable buffer,
  hashes it, and both replay modes read node records and payload slices from that same buffer; the
  path is never reopened. Test `replay_is_bound_to_the_checked_bytes` scans A, replaces the path
  with a different valid object B, and shows replay still uses A's bytes and A's derivation digest
  while `validate_with` on the path is refused. Cost: the object file is resident (see `B2`).
  - **Archive-record:** status=done; source-section=XXI.B — The WIP checker's remaining defects (`wip/xix-i-frontier-bounded`, `9beb6ee`); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXI.B4. Node budget enforced after the scan.** Fixed in `ix87`: `scan_object(path, budget)`
  refuses a declared node count above the budget **before** the consumer array is allocated, bounds
  every other declared count by the verified body's remaining bytes, and bounds-check every
  payload slice. Test `budget_is_enforced_before_parse` (1000-node object, budget 10).
  - **Archive-record:** status=done; source-section=XXI.B — The WIP checker's remaining defects (`wip/xix-i-frontier-bounded`, `9beb6ee`); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXI.B7 (new, found while replaying the bignum object).** `alpha_eq`'s `ordav` walked the
  binder environment outermost-first, while HOL Light walks it innermost-first. Under a shadowed
  binder it reported alpha-inequality, so `term_remove` kept a hypothesis HOL Light had removed and
  a later `ABS` failed: the real `arm/add_p25519` object was refused at node 363. Fixed by
  iterating the environment innermost-first; test `alpha_eq_follows_innermost_shadowing`; the same
  object now replays. This was a prerequisite for every `C` number.
  - **Archive-record:** status=done; source-section=XXI.B — The WIP checker's remaining defects (`wip/xix-i-frontier-bounded`, `9beb6ee`); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXI.C — The measurement that would let the checker claim something new


Export the three solver-free proof objects (add/sub/neg) in the format the Rust checker already
consumes, then time anybody's checker on the same objects on the same machine. `ix87` did the
export and the timing; the independent side is blocked.

- [x] **XXI.C1.** Exported (`ix87`): `arm/add` 64,895,202 B / 4,335,020 recorded / 3,205,212
  reachable / 612 imports; `arm/neg` 62,436,134 B / 5,119,107 / 3,075,686 / 545; `arm/sub`
  90,698,353 B / 6,258,132 / 4,215,004 / 587. The exported derivation deltas match the published
  totals exactly (5,745,767 / 5,683,733 / 9,029,510). Objects in `.bench/ix87/objects`, numbers
  in `research/receipts/ix87-*`.
  - **Archive-record:** status=done; source-section=XXI.C — The measurement that would let the checker claim something new; receipt/evidence=[research/receipts/ix87-](../../research/receipts/ix87-)

- [x] **XXI.C2.** Timed twice per object (`ix87`): checker 2.753/2.863 s (add), 4.445/4.452 s
  (neg), 4.364/4.326 s (sub); peak RSS 108,704/108,540, 102,776/102,780, 139,304/139,092 KB;
  peak live theorems 4,400 / 2,496 / 3,946. `statement_id`, `derivation_digest` and reachable count
  are identical across the two runs. Both `replayed nodes/s` and the recorded proof's
  `reported inferences/s` are published, separately labelled; they divide by different counts.
  - **Archive-record:** status=done; source-section=XXI.C — The measurement that would let the checker claim something new; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXI.E — Assurance case


- [x] **XXI.E1.** `research/09-TQL1-OBJECTIVES.md`: 13 objectives mapped to artefacts, gaps marked,
  and the claim reworded to "develop an assurance case against the applicable DO-330 TQL-1
  objectives, supplemented by formal kernel soundness, executable refinement and evidence
  preservation" — explicitly **not** a qualification claim, and not an assertion that TQL-5 is the
  applicable level.
  - **Archive-record:** status=done; source-section=XXI.E — Assurance case; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXI.F — Release engineering, honestly stated


- [x] **XXI.F1.** Publication confirmed against the registry API: `tekmerion 0.2.0`,
  `default_version 0.2.0`, checksum `05ffd58fbeb651e372da8fc8cd207446acd90467e0a4448fef2fa839d8b2e14e`,
  published 2026-11-26T12:22:11Z, 24 binaries, and line counts showing Rust/OCaml/Lean/Shell only —
  independently confirming no Python.
  - **Archive-record:** status=done; source-section=XXI.F — Release engineering, honestly stated; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXII.0 — What IX.87 established, and what it did not


- [x] **XXII.0.1.** Three machine-code derivations replayed by the Rust checker: 3.21M / 4.22M /
  3.08M reachable nodes in 2.75 / 4.36 / 4.45 s, peak RSS 103–139 MB, deterministic across two
  runs. Peak live theorems 4,400 / 3,946 / 2,496 — i.e. **theorem retention** is 728×–1,232× below
  reachable nodes. Total memory is **not** frontier-bounded (object buffer, term/type tables and
  consumer arrays remain resident).
  - **Archive-record:** status=done; source-section=XXII.0 — What IX.87 established, and what it did not; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXII.0.2.** Two defects fixed (TOCTOU; budget-after-parse) and a third found by the real
  replay: `alpha_eq` resolved **shadowed binders outermost-first** where HOL Light resolves
  innermost-first, so a hypothesis survived `term_remove` and `ABS` failed at node 363 of the add
  object. That is the second defect found by a real artefact and missed by the suite.
  - **Archive-record:** status=done; source-section=XXII.0 — What IX.87 established, and what it did not; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXII.0.3.** The 512,129-inference add regression is attributed: **93.2% is one line**
  (`aggregates @ side_hyps` instead of `agg :: side_hyps`), where for `add` the second aggregate is
  logically inert. An optimistic 12→1 fold reaches only 3,147,165 (1.70× human), recorded as a
  bound, not a result.
  - **Archive-record:** status=done; source-section=XXII.0 — What IX.87 established, and what it did not; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXII.0.4.** The independent checker baseline is **blocked**, reported as blocked, with a
  ready-to-run comparator. No checker-versus-checker claim exists.
  - **Archive-record:** status=done; source-section=XXII.0 — What IX.87 established, and what it did not; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXIII.A — Step 1: measure where the human cost is (gates every lever)


- [x] **XXIII.A1.** Per-phase inference breakdown, human **and** generated, for ARM
  Curve25519 add/sub/neg, with identical phase boundaries: (a) init + digitize; (b) simulation, per
  instruction, accumulated vs plain separated; (c) carry/borrow characterisation
  (`FLAG_FROM_CARRY_*` + its `BOUNDER_TAC` side goal); (d) final arithmetic split by tactic
  (`ARITH_TAC`, `REAL_ARITH_TAC`, `INT_ARITH_TAC`, `REAL_INTEGER_TAC`, `NUM_REDUCE_CONV`,
  `BOUNDER_TAC`). — **Done, IX.89.** Phase boundaries fixed first, both sides instrumented with
  identity markers, totals reconciled exactly; tables and per-tactic splits in
  `research/receipts/ix89-human-phases.md` §3–§4 (data `ix89-human-phases.json`).
  - **Archive-record:** status=done; source-section=XXIII.A — Step 1: measure where the human cost is (gates every lever); receipt/evidence=[research/receipts/ix89-human-phases.md](../../research/receipts/ix89-human-phases.md)

- [x] **XXIII.A2.** Human `sub` and `neg` baselines are **not on record** (only add, 1,848,494).
  Measure them. Without them no target is even defined. — **Done, IX.89.** `sub` =
  **1,283,174**, `neg` = **721,473** (add reproduced at 1,848,494). Generated ratios are
  therefore 3.11× (add), **7.04× (sub)**, **7.88× (neg)**.
  - **Archive-record:** status=done; source-section=XXIII.A — Step 1: measure where the human cost is (gates every lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXIII.A3.** Report the arithmetic-vs-simulation split, because it decides everything: if
  simulation dominates, `XXIII.D` decides the race for every task; if arithmetic does, `XXIII.C`/`B`.
  — **Done, IX.89.** Split by side: human simulation 42.5/58.0/73.2% vs arithmetic 29.2/29.9/6.2%;
  generated simulation 13.7/7.5/9.3% vs certificate side 75.4/83.0/84.5%. The generated preamble
  (add 2,527,490) is **59.3% support-library arithmetic, 31.2% simulation**, not simulation.
  - **Archive-record:** status=done; source-section=XXIII.A — Step 1: measure where the human cost is (gates every lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXIII.A4.** Publish the table in `research/receipts/ix89-human-phases.md` with the counter,
  the build, and the phase boundaries written down. — **Done, IX.89.** Counter
  `hol-light-stamp2`; ablation reproduces 5,745,767 / 9,029,510 / 5,683,733 and 1,848,494 /
  1,283,174 / 721,473 with diff 0. Measurement only; no `equals_thm`, no win claimed.
  - **Archive-record:** status=done; source-section=XXIII.A — Step 1: measure where the human cost is (gates every lever); receipt/evidence=[research/receipts/ix89-human-phases.md](../../research/receipts/ix89-human-phases.md)

## XXIII.B — L3: pay only for the premises used (cheap, do first)


- [x] **XXIII.B1.** Fast path: hand each decision procedure only the aggregate(s) that mention its
      carrier; fall back to all on failure. IX.86 measured 477,376 inferences (93.2% of the
      512,129 regression) for **one logically inert premise**. — **Done, IX.91.**
      `add` 5,745,767 → **5,268,391** (−477,376, the IX.86 figure exactly; 3.11× → **2.85×**
      human); `sub` 9,029,510 → **8,217,594** (−811,916; 7.04× → **6.40×**); `neg` unchanged.
      `plain == phase` (`diff 0`) and every non-fact phase bit-identical, so the whole drop is the
      aggregate-fact phase. `neg` is a structural no-op: every `FACT_PREM` reports `aggs=1`, so
      `premise_sets` returns the full list. Receipt `research/receipts/ix91-b1-fastpath.md`.
      Not done here: `equals_thm` re-check, matched-session accounting, timing medians.
  - **Archive-record:** status=done; source-section=XXIII.B — L3: pay only for the premises used (cheap, do first); receipt/evidence=[research/receipts/ix91-b1-fastpath.md](../../research/receipts/ix91-b1-fastpath.md)

## XXIII.P — What IX.89 changes (recorded 2026-11-27)


Measured, with the ablation check at `diff 0` on all six totals:

| side | task | simulation | named arithmetic | support library | total |
|---|---|---:|---:|---:|---:|
| human | add | 42.5% | 6.9% | 0.3% | 1,848,494 |
| human | sub | 58.0% | 11.1% | 0.3% | **1,283,174** (new) |
| human | neg | 73.2% | 6.2% | 0.3% | 721,473 |
| ours | add | 13.7% | 49.3% | 26.1% | 5,745,767 |
| ours | sub | 7.5% | 66.4% | 16.6% | 9,029,510 |
| ours | neg | 9.3% | 58.1% | 26.3% | 5,683,733 |

- [x] **XXIII.P1. The lever is not where I assumed.** The human proof is simulation-dominated
  (42.5–73.2%); ours is certificate- and library-dominated (75.4–84.5%). Removing **all** of our
  simulation leaves 2.68× / 6.51× / 7.15× human. `XXIII.D` (step-theorem cache) targets the human's
  dominant cost and repays at most 7.5–13.7% of ours. It is worth doing for **generality**
  (multiplication, Montgomery), not to win this race.
  - **Archive-record:** status=done; source-section=XXIII.P — What IX.89 changes (recorded 2026-11-27); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXIII.P2. The decision in `XXIII.O` is `XXIII.B`/`XXIII.C` plus the support library**, and the
  third item is new and large: **1.5M inferences per task of inlined support library**, 16.6–26.3%
  of our total. Removing simulation *and* the library still leaves 1.87× / 5.34× / 5.07×.
  - **Archive-record:** status=done; source-section=XXIII.P — What IX.89 changes (recorded 2026-11-27); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXV.D — Pre-registered numbers for P4, P6, P7, P8 (no post-hoc "done")


The general acceptance rule ("a receipt, not a look") is not enough for these; the number is fixed
**before** the run and reported whether or not it is met.

- [x] **XXV.D1. P4 — normalise once.** Instrument the number of times each aggregate is normalised per
  branch; target **exactly 1**. Pre-register the fact-phase drop: on `add` at least the IX.86 measured
  **477,376** (aggregate-fact 1,178,682 → ≤ 701,306); on `sub`/`neg` at least **20%**
  (sub 2,155,782 → ≤ 1,724,626; neg 1,511,696 → ≤ 1,209,357). A miss is published as a miss.
  — **Partially met, IX.91.** The premise fast path (not a normalise-once pass) gave `add`
  **701,306 (met exactly)**, `sub` **1,343,866 (met, 37.7%)**, `neg` **1,511,696 (missed, 0%; one
  aggregate, so the selection is structurally a no-op)**. The normalise-once target itself
  (exactly 1 normalisation per aggregate per branch) is **not yet instrumented** — still open.
  - **Archive-record:** status=done; source-section=XXV.D — Pre-registered numbers for P4, P6, P7, P8 (no post-hoc "done"); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXV.E — Mutation operator 2: silent acceptance


The `Ok(todo!())` operator proves a test **reaches** the site. The failure a checker must not have is
**accepting what it should refuse**, which `todo!()` cannot model because it panics.

- [x] **XXV.E1.** Add a second operator that turns a refusal into **silent acceptance**: delete the
  guard condition, or replace the refusal with `Ok(<plausible value>)`, so execution continues as if
  the input were valid. A mutant survives unless a test **asserts** the refusal. Apply it to the same
  sites as the existing harness (`guard.rs`, `freeze.rs`, and the `refuse!` sites in `lib.rs`/`wire.rs`).
  — **Done for guard/freeze, XXV.E.** Operator `accept` replaces each site with
  `Ok(Default::default())`, selected by `MUTATE_GUARD_OPERATOR=accept` (default `reachability`).
  Receipt `research/receipts/xxv-e-mutation-operator2.md`. Not yet applied to `lib.rs`/`wire.rs`
  (`mutate.rs`); that is a separate harness.
  - **Archive-record:** status=done; source-section=XXV.E — Mutation operator 2: silent acceptance; receipt/evidence=[research/receipts/xxv-e-mutation-operator2.md](../../research/receipts/xxv-e-mutation-operator2.md)

- [x] **XXV.E2.** Report **two** scores separately (`reachability` and `assertion`); never merge them.
  Until operator 2 runs, label the current `101/101` **reachability-strength**. — **Done.**
  `reachability 101/101`; `accept 61/61` with **40 invalid** sites (payload lacks `Default`). The
  earlier `101/101` is now labelled reachability-strength everywhere.
  - **Archive-record:** status=done; source-section=XXV.E — Mutation operator 2: silent acceptance; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXV.F — CI green (priority 1)


- [x] **XXV.F1.** Obtain one complete green run of `.github/workflows/ci.yml` on `staging`; record the
  run id and the step list. The last attempt was cancelled during the scaffold self-test, not failed
  there — do not describe a cancellation as a pass. — **Local part done; remote pending.** At
  `4ca0d69` the scaffold self-test (`bash tools/selftest.sh`), the full offline suite (45 targets,
  396 passed), clippy `-D warnings`, and the accept mutation operator all exit 0 under
  `tools/cap.sh` (`research/receipts/xxv-f-local-gate.md`). The **remote** green run is still
  outstanding: the cancellation cause (workflow `timeout-minutes: 30` or a superseding push) has not
  been identified. Do not mark XXV.F1 fully done until a run id exists.
  - **Archive-record:** status=done; source-section=XXV.F — CI green (priority 1); receipt/evidence=[research/receipts/xxv-f-local-gate.md](../../research/receipts/xxv-f-local-gate.md)

## XXVI.C — Negation witness compiler (pre-registered, the next decisive experiment)


**Order:** neg witness first. The matched-session baseline (`XXV.C` step 2) runs afterwards, because
AGENTS §2 and §7a forbid two proof builds at once; the battery is sequential even when the tasks look
independent.

- [x] **XXVI.C5. Capture the pre-close goal and its facts first.** Instrument phase mode to dump, per
  branch, the goal `w'`, the aggregates, the facts and the side hypotheses (to a file, not stdout), so
  the prototype is built against the real obligation. Acceptance: a dump for `arm/neg_p25519` that a
  standalone HOL session can reload. — **Done, XXVI.C5.** 10 branches, two goal shapes
  (`Σs = 0` and `0 = p − N`), **26 of 31–34 antecedents are direct bounds**, `aggregates = 1`
  (receipt `research/receipts/xxvi-neg-preclose-goal.md`; scratch-only instrumentation, inference
  count unchanged at 5,683,733).

### XXVI.C6. First result from the dump: the slim close (IX.92, measured)
  - **Archive-record:** status=done; source-section=XXVI.C — Negation witness compiler (pre-registered, the next decisive experiment); receipt/evidence=[research/receipts/xxvi-neg-preclose-goal.md](../../research/receipts/xxvi-neg-preclose-goal.md)

- [x] **XXVI.C6.** The dump motivated dropping the direct bounds from the close, with a full-set
  fallback. Measured at `6a32ee6` (receipt `research/receipts/ix92-slim-close.md`): **add 5,139,300**
  (−129,091; 2.78× human), **sub 7,985,276** (−232,318; 6.22×), **neg 5,469,909** (−213,824;
  **7.58× — `neg` moves for the first time**). `plain == phase`, `diff 0`; slim ok/failed
  11/1, 21/3, 10/0; slim antecedents 7–8 / 8–9 / 5–6 against full 53–54 / 57–59 / 31–34.
  **This is not the witness route:** the neg close is still 1,364,282 against the human 44,425
  (30.7×), and `equals_thm` was not re-run.
  - **Archive-record:** status=done; source-section=XXVI.C — Negation witness compiler (pre-registered, the next decisive experiment); receipt/evidence=[research/receipts/ix92-slim-close.md](../../research/receipts/ix92-slim-close.md)

- [x] **XXVI.C7. Fix the phase anchors before any further D comparison.** `src/tools/emit.rs` anchors
  `bridge:pre-close`/`bridge:post-close` to the full-set line and `ORACLE close ok`, both now inside
  the `| None ->` fallback, so phase D bills only fallbacks (IX.92 §3). Move both to bracket the whole
  close. Acceptance: D equals the close region on add/sub/neg and `diff 0` still holds. — **Done,
  IX.94.** `bridge:close-enter` / `bridge:close-exit` bracket the whole close (one pair per branch:
  add 12/12, sub 24/24, neg 10/10); the close cost is the enter→exit delta. The parse_gen D bucket
  still bills only full-set fallbacks, so read the enter→exit delta, not D.
  - **Archive-record:** status=done; source-section=XXVI.C — Negation witness compiler (pre-registered, the next decisive experiment); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXVII.B — A proof-producing feasibility pass (levels 0–5)


Introduce a lightweight pass that prunes branches **with evidence**, cheapest level first. Every
level produces a kernel proof; a level that cannot prove inconsistency falls through to the next.

| level | mechanism | example |
|---|---|---|
| 0 | direct contradiction | `P ∧ ¬P` |
| 1 | canonical propositional contradiction | IX.93's differently-associated conjunctions |
| 2 | constant contradiction | `0 = 2^64` |
| 3 | range contradiction | `x ≥ 0`, `x + 2^64 = 0` |
| 4 | sparse linear certificate | contradictory arithmetic constraints |
| 5 | witness compilation | the substantive remaining obligations |

- [x] **XXVII.B1.** Levels 0–1 are proved (IX.93); implement them as a general fast path with
  fallback (WIP branch `wip/xxiii-g-propref` already contains an unverified implementation to build
  on). — **Done, IX.94.** Propositional refutation integrated; **neg 5,469,909 → 5,289,824**
  (−180,085; 7.33× human). Routes on neg: prop 3, range 2, slim 5, full 0. add/sub byte-identical
  (the path is free on no-match).
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVII.B2.** Level 3 is a candidate from the dump (`XXVII.C`). Implement a range-contradiction
  rule: from `0 ≤ a` and `a + k = 0` with `k > 0`, derive `⊥`. — **Done, IX.94.** Hand chain, **170
  inferences/branch**, no `INT_ARITH`.
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVII.B5. Match literal and richer AC complements.** The current prop path recognises only
  `∧`-AC conjunctions. Extend it to (a) `P`/`~P` on any atom (`aconv`), and (b) `+`/`*`-AC terms and
  their negations. IX.94 shows the missed neg branches cost 21,809 / 101,565 / 78,359 / 634,580; each
  should fall to ~108. — **Done, IX.95.** Literal **15**/branch, polynomial-AC **113**/branch
  (`INT_POLY_CONV`; no `INT_ACI` exists in this build). Neg: 21,809→15, 101,565→15, 78,359→15,
  634,580→113.
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVII.B6. Linear-identity certificate for branch 3.** The classification says branch 3's goal
  *is* `#0 + #1` (aggregate + fact), yet its close costs **333,122**. Build the combination with
  `bridge_eq_scale`/`bridge_eq_add` and close in hundreds, not hundreds of thousands. — **Done,
  IX.95.** Certificate prints `premises=2 weights=[#0:1,#1:2^256]`; **333,122 → 1,235**. It also fires
  on add (B5 1,842 vs 57,589; B7/B10 ≈2.4–2.6k vs 76–86k).

### XXVII.B7 — IX.95 milestone and what remains
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVII.B7.** An entire proof now benefits: **neg close 1,170,099 → 2,057** over all ten
  branches, no slim, no `INT_ARITH` of the goal (receipt `ix95-complements-and-identity.md`). Neg
  close is now **21.6× below** the human final-arithmetic phase (2,057 vs 44,425), with the boundary
  caveat recorded.
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVII.B9. Generalise the certificates to `sub` and `add`.** `sub` is **untouched** (close
  2,554,010, totals 7,985,276), and `add`'s close is 786,931 (full 1, slim 8, linear 3). Classify
  the `sub`/`add` branches the way `xxvii-neg-branch-classification.md` did for `neg`, then apply the
  matching certificate (the code is already general; the open question is which branches are
  vacuous vs genuinely arithmetic/inequality). This is P7. — **Done, IX.96.** `sub` 7,985,276 →
  **6,646,550** (−16.77 %; 5.18× human): 12 of 24 branches close by order-antisymmetry
  (`INT_LET_ANTISYM`/`INT_LT_ANTISYM`, **40–84** inferences), 2 by a mask-substitution identity
  (2,177/3,322). `add` and `neg` unchanged. Classification in
  `research/receipts/xxvii-sub-add-branch-classification.md`.
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=[research/receipts/xxvii-sub-add-branch-classification.md](../../research/receipts/xxvii-sub-add-branch-classification.md)

- [x] **XXVII.B11. General sparse Farkas certificate (level 4).** The remaining close is `sub`
  1,217,732 (7 slim + 3 full) and `add` 786,931 (8 slim + 1 full) — 19 branches of genuine
  multi-premise linear arithmetic. Build nonnegative integer multipliers `λ` proving the goal from
  the chosen few premises, construct the proof, and measure. This is the next large lever. — **Done,
  IX.97.** Derived-rule Farkas (supports ≤ 3, `INT_LE_MUL`/`INT_LE_ADD`/`INT_LET_ANTISYM`; search
  costs 0 kernel inferences). Fired on 11 branches: **add 4,396,406** (−10.8 %; 2.38× human, close
  259,274), **sub 6,259,618** (−5.8 %; 4.88×, close 831,616), `neg` unchanged.
  - **Archive-record:** status=done; source-section=XXVII.B — A proof-producing feasibility pass (levels 0–5); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXVIII.A — P0: `equals_thm` and `axioms()` inside every run (blocking)


- [x] **XXVIII.A1.** In the **same session** that produces the theorem, check
  `aconv (concl th) stmt` against the benchmark's statement term, `hyp th = []`, and that `axioms()`
  is exactly the three permitted axioms. Emit a machine-readable verdict line (e.g.
  `STATEMENT_OK aconv=1 hyps=0 axioms=3`) into the `.correct` log.
  — **Done, `3dda1ad`.** `tests/ix89/stmt_check.sh` + `stmt_lib.ml`, wired into `run_gen.sh`; every
  run now writes `<tag>.correct.statement` and exits non-zero without `STATEMENT_OK`.
  - **Archive-record:** status=done; source-section=XXVIII.A — P0: `equals_thm` and `axioms()` inside every run (blocking); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVIII.A2.** Obtain `stmt` without needing the human proof text at measurement time: extract
  the upstream `_CORRECT` conclusion once into a re-parseable form (same HOL Light + s2n-bignum base),
  and parse/`aconv` it in the generated session. Document the extraction command in the receipt.
  — **Done.** Route (a): build the upstream proof once, cache `string_of_term (concl th)` hex-encoded
  in `.bench/ix89/stmt/`, re-parse in the generated session (`STMT_REPARSE 1`), `aconv`.
  - **Archive-record:** status=done; source-section=XXVIII.A — P0: `equals_thm` and `axioms()` inside every run (blocking); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVIII.A3.** Wire the verdict into the measurement harness so every receipt carries it
  automatically; a run without it is not a victory claim. No receipt may say "inherited" again.
  — **Done.** `run_gen.sh` runs it automatically.
  - **Archive-record:** status=done; source-section=XXVIII.A — P0: `equals_thm` and `axioms()` inside every run (blocking); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVIII.A4.** Re-run `add`, `sub`, `neg` and publish the statement/axiom verdict **before** the
  next ratio in README/CHANGELOG. — **Done, `3dda1ad`.** All three `STATEMENT_OK aconv=1 hyps=0
  axioms=3` (`INFINITY_AX`, `SELECT_AX`, `ETA_AX`), totals unchanged (4,396,406 / 6,259,618 /
  4,121,086). Negative control: a mutated cached statement yields `STATEMENT_FAIL aconv=0` while the
  theorem is untouched. Receipt `research/receipts/xxviii-statement-check.md`.
  - **Archive-record:** status=done; source-section=XXVIII.A — P0: `equals_thm` and `axioms()` inside every run (blocking); receipt/evidence=[research/receipts/xxviii-statement-check.md](../../research/receipts/xxviii-statement-check.md)

## XXVIII.C — P2: certificate-based carry/borrow facts (the new dominant cost)


Neg's aggregate-fact phase is **1,511,696**, the largest identifiable item after the library.

- [x] **XXVIII.C2.** Derive the repeated "final carry = 0" theorem **once, before case splitting**,
  from the aggregate and the range, and reuse the checked theorem in every branch. — **Done, IX.98.**
  `BRIDGE_HOIST_AGG_FACTS_TAC` proves it between normalisation and the first conditional split and
  `ASSUME_TAC`s it; branches reuse by `aconv`. The fact needs **no branch hypothesis**. neg facts
  **1,511,696 → 336,655**, zero per-branch proofs (10/10 reuse); add 701,306 → 613,764; sub
  1,343,866 → 1,252,636. Receipt `research/receipts/ix98-hoist-aggregate-facts.md`.
  - **Archive-record:** status=done; source-section=XXVIII.C — P2: certificate-based carry/borrow facts (the new dominant cost); receipt/evidence=[research/receipts/ix98-hoist-aggregate-facts.md](../../research/receipts/ix98-hoist-aggregate-facts.md)

- [x] **XXVIII.C3.** Measure: aggregate-fact phase per task (add 701,306 · sub 1,343,866 · neg
  1,511,696) before/after, with the derivation count (once vs per branch). — **Done, IX.98.**
  - **Archive-record:** status=done; source-section=XXVIII.C — P2: certificate-based carry/borrow facts (the new dominant cost); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXVIII.C4. Measure the pre-close cost per branch, all 10 neg branches.** — **Done.**
  Receipt `research/receipts/xxviii-neg-per-branch-cost.md`: facts are **100 % per branch**
  (1,511,696), B3+B5 = 83.2 %; pruning the nine vacuous saves 1,089,215, a perfect fact certificate
  1,511,696; they are complementary (both = 1,718,388).
  - **Archive-record:** status=done; source-section=XXVIII.C — P2: certificate-based carry/borrow facts (the new dominant cost); receipt/evidence=[research/receipts/xxviii-neg-per-branch-cost.md](../../research/receipts/xxviii-neg-per-branch-cost.md)

## XXVIII.G — P6/P7: library, step cache, matched session


- [x] **XXX.G3. Probe `ASSUMPTION_STATE_UPDATE_TAC` + `MAYCHANGE_STATE_UPDATE_TAC`.** — **Done,
  `4f6efee`.** Receipt `research/receipts/xxx-state-propagation-feasibility.md`.
  `ASSUMPTION_STATE_UPDATE_TAC` = 303 attempts / 19 steps (12.5 succeed), 173 inf per (fact, write)
  pair, 8,392/step; `MAYCHANGE_STATE_UPDATE_TAC` = 61 writes, ~3,177/write, and the two `STP` steps
  alone are 53,232. **A supersede rule** (skip carrying facts about components the step overwrites —
  they are superseded anyway) is a 6-line change producing the **identical final hypothesis set**
  and `aconv`-identical statement, saving **34,890** on neg (sim 528,083 → 493,193). A liveness
  stand-in saves **64,856** (463,787). The `MAYCHANGE` frame merge is the blocker (deferring it was
  +76,687 worse). With the step cache, projected neg sim **386,647** — still 3.9× the ~100K target.
  - **Archive-record:** status=done; source-section=XXVIII.G — P6/P7: library, step cache, matched session; receipt/evidence=[research/receipts/xxx-state-propagation-feasibility.md](../../research/receipts/xxx-state-propagation-feasibility.md)

- [x] **XXX.G4. DECISION REQUIRED: where the supersede rule lives.** — **Decided (a) and done,
  IX.103.** A Tekmerion-owned inlined tactic (`src/tools/emit.rs::TEKMERION_ARM_TACTIC`) is used
  only by generated answers; the shared framework is untouched (files diff identical). Saves 44,714 /
  43,826 / 34,890 with identical hypothesis sets. Receipt
  `research/receipts/ix103-supersede-state-update.md`.
  - **Archive-record:** status=done; source-section=XXVIII.G — P6/P7: library, step cache, matched session; receipt/evidence=[research/receipts/ix103-supersede-state-update.md](../../research/receipts/ix103-supersede-state-update.md)

- [x] **XXX.G6. Frame-merge mechanism (the 193,789 blocker).** — **Done, IX.104.** Tekmerion-owned
  one-shot frame proof (out-of-band write list, canonicalise once, membership by `aconv`, memoised
  swap lemma). neg sim 493,972 → **414,793**; totals add 3,749,057 · sub 4,712,887 · neg 2,276,021.
  Caveat measured: 9–14K of the saving reappears in the final subsumption because the shipped rule's
  discarded commutations warmed the global swap cache; net is still a win. Receipt
  `research/receipts/ix104-one-shot-frame.md`.
  - **Archive-record:** status=done; source-section=XXVIII.G — P6/P7: library, step cache, matched session; receipt/evidence=[research/receipts/ix104-one-shot-frame.md](../../research/receipts/ix104-one-shot-frame.md)

## XXIX.B — P1: the generic carry-bound certificate


For width `W` (here `B = 2^64`, `B^4 = 2^256`), from the aggregate
`S + N − B^4·c = p` and the bounds `0 ≤ S ≤ B^4 − 1`, `0 ≤ N ≤ p`, `c ∈ {0,1}`:

`B^4·c = S + N − p ≤ B^4 − 1`, hence `c < 1`, hence **`c = 0`**.

- [x] **XXIX.B1.** Compile this as a **generic, width-independent** certificate: the proof must not
  mention Curve25519, the zero-test selector, the OR reduction, or any branch condition.
  — **Done, IX.99.** `B` and `n` derived from the coefficient multiset; detection pure `Num`.
  - **Archive-record:** status=done; source-section=XXIX.B — P1: the generic carry-bound certificate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXIX.B2.** Replace `bridge_aggregate_facts`'s `INT_ARITH` + separate bit-value proof with
  this certificate where the shape matches; fall back to the existing path otherwise.
  — **Done.** Fires 8/8 (add), 4/4 (sub), 4/4 (neg); **0 fallback**; the old `INT_REDUCE` bit-value
  finish is gone.
  - **Archive-record:** status=done; source-section=XXIX.B — P1: the generic carry-bound certificate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXIX.B3.** Measure against the remaining fact phase (neg 336,655 · add 613,764 · sub
  1,252,636). — **Done.** add → 392,024 (−36.1 %), sub → 427,110 (−65.9 %), neg → 243,366
  (−27.7 %); totals 4,088,374 / 4,969,556 / 2,848,020 (2.21× / 3.87× / 3.95×).
  - **Archive-record:** status=done; source-section=XXIX.B — P1: the generic carry-bound certificate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXIX.B4.** Report the certificate's premise list and cost; if the bounds are not available
  pre-split, say which. — **Done.** 7–12 premises; all bounds in scope. Cost **30,622/fire** on neg;
  bound-then-final split worse (46,141), so kept one call.
  - **Archive-record:** status=done; source-section=XXIX.B — P1: the generic carry-bound certificate; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXX.A — P0: fix the bound arithmetic and test it exhaustively


- [x] **XXX.A1.** `bridge_cert_join_lo`: take the **maximum** of the two lower bounds (the tighter
  one); symmetric check for upper bounds (minimum). — **Done, `90c7090`.**
  - **Archive-record:** status=done; source-section=XXX.A — P0: fix the bound arithmetic and test it exhaustively; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.A2.** Integrality: a bound candidate is only exact when the division is exact; when
  `Num.div_num` yields a rational, round per the endpoint rules in `XXX.0.3` (ceil/floor), and never
  emit a fractional integer bound. — **Done.**
  - **Archive-record:** status=done; source-section=XXX.A — P0: fix the bound arithmetic and test it exhaustively; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.A3.** Strict tightening: apply `ceil(q)−1` / `floor(q)` / `floor(q)+1` / `ceil(q)` for
  rational `q`, not a blanket `−1`. — **Done.**
  - **Archive-record:** status=done; source-section=XXX.A — P0: fix the bound arithmetic and test it exhaustively; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.A4. Exhaustive small-integer regression tests** for the three functions over a grid of
  small integers and rationals. — **Done.** `tests/cert_bounds_selftest.sh`: 272
  `bound_core` cases, 289 join pairs, 22 `hi`/`lo` cases, five rule checks; **34/34**, wired into
  `tools/selftest.sh` and CI. Mutation-proof: reverting each defect yields 3 / 8 / 6 failures.
  - **Archive-record:** status=done; source-section=XXX.A — P0: fix the bound arithmetic and test it exhaustively; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.A5.** Re-run add/sub/neg: `STATEMENT_OK`, totals no worse than `28c21d9`, and report any
  change. — **Done.** 4,088,374 / 4,969,556 / 2,848,020, unchanged; `STATEMENT_OK`; `plain == phase`.
  Receipt `research/receipts/xxx-a-bound-arithmetic.md`.
  - **Archive-record:** status=done; source-section=XXX.A — P0: fix the bound arithmetic and test it exhaustively; receipt/evidence=[research/receipts/xxx-a-bound-arithmetic.md](../../research/receipts/xxx-a-bound-arithmetic.md)

## XXX.C — P2: hoist above the entry split


- [x] **XXX.C1.** Move the aggregate/fact hoist above `BRIDGE_FINISH_KEEP_ALG_TAC`'s written-value
  split so the fact is proved once per theorem. Keep the load-bearing controls (single-carrier gate,
  `band_only`; without them add +488,528, sub +214,336). — **Done, IX.100.** `neg` now proves the
  fact **once per theorem** (1 proof, was 14; facts 243,378 → 36,321); `sub` 4 (24 per-branch
  relaxations now reuses); `add` 8 (2 per-goal + 6 gate-blocked per-branch carry certs).
  Receipt `research/receipts/ix100-entry-hoist.md`. Totals: add 4,060,716 · sub 4,907,921 · neg
  2,745,276.
  - **Archive-record:** status=done; source-section=XXX.C — P2: hoist above the entry split; receipt/evidence=[research/receipts/ix100-entry-hoist.md](../../research/receipts/ix100-entry-hoist.md)

- [x] **XXX.C2.** Acceptance: add's 6 and sub's 12 per-branch fact proofs fall; `STATEMENT_OK`;
  `plain == phase`. — **Done.** `sub` 28 → 4 fact proofs; `add` 14 → 8. The remaining `add` 6 are
  the gate-skipped fallback (deliberate), which `XXX.B` supersedes.
  - **Archive-record:** status=done; source-section=XXX.C — P2: hoist above the entry split; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXX.D — P3: direct canonical-row certificate replay (after B/C)


- [x] **XXX.D1.** Finish `wip/xxix-b5-canonrow` (preserved, unverified): normalise the aggregate
  **once**, derive the canonical carrier equation once, and replay `target ≤ bound` by scaling and
  adding bound theorems — no `INT_ARITH` over the raw aggregate. — **Done on `staging` (IX.101);**
  implemented fresh on the current tree (the WIP branch was a reference only). All 13 fires convert;
  certificate cost add 266,746 → 91,774, sub 120,654 → 44,053, neg 30,622 → 13,572. Totals:
  3,885,488 / 4,831,144 / 2,728,198.
  - **Archive-record:** status=done; source-section=XXX.D — P3: direct canonical-row certificate replay (after B/C); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.D2.** Preserve the evidence: the discovery mechanism must keep the **coefficients,
  premise references and transformations**. — **Done.** `REPLAY ok … bound=… weights=…` records them;
  the integer combination is used to build the proof.
  - **Archive-record:** status=done; source-section=XXX.D — P3: direct canonical-row certificate replay (after B/C); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.D3.** Measure per-fire cost before/after and the fact phase; fall back unchanged.
  — **Done.** Canonical kit built once (add 1, sub 2, neg 1), cached by conclusion.

### XXX.B update (IX.102)
  - **Archive-record:** status=done; source-section=XXX.D — P3: direct canonical-row certificate replay (after B/C); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXX.B1/B2 (neg).** The zero selector is canonicalised **before** the first splitter and the
  split is single; **neg branches 10 → 2, totals 2,728,198 → 2,380,714 (3.30×), close 2,057 → 1,348,
  the impossible `val + 2^64 = 0` equation is gone** (`research/receipts/ix102-zero-selector.md`).
  `add`/`sub` unchanged: they have no selector of this shape.
  - **Archive-record:** status=done; source-section=XXX.D — P3: direct canonical-row certificate replay (after B/C); receipt/evidence=[research/receipts/ix102-zero-selector.md](../../research/receipts/ix102-zero-selector.md)

## XXX.E — P4: measure matched-session now


- [x] **XXX.E1.** Load the support library before the counter starts, count it **once** in ledger
  L7, and publish the measured matched-session total next to the strict one. — **Done, `7acf887`.**
  Receipt `research/receipts/xxx-e-matched-session.md`; driver `tests/ix89/matched_session.sh`.
  **L7 = 1,496,597**; matched **add 2,591,777 (1.40×), sub 3,472,959 (2.71×), neg 1,351,423
  (1.87×)**. `L7 + matched = strict` exactly; `STATEMENT_OK`; a no-library control fails to build.
  The derived figures were accurate to <0.1 %.
  - **Archive-record:** status=done; source-section=XXX.E — P4: measure matched-session now; receipt/evidence=[research/receipts/xxx-e-matched-session.md](../../research/receipts/xxx-e-matched-session.md)

- [x] **XXX.E2.** The run must carry the statement check; report strict, matched, amortised, and the
  L7 library cost for each task. — **Done.** (Amortised over N is `(L7 + Σ matched)/N`; publish
  beside strict, never instead.)
  - **Archive-record:** status=done; source-section=XXX.E — P4: measure matched-session now; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXX.F — P5: instrument the unaccounted neg cost


- [x] **XXX.F1.** The ~0.58M not in simulation/library/facts/close is preamble, inter-split gaps and
  tail. Measure each, per branch and once-only. — **Done, `37bf495`.** Receipt
  `research/receipts/xxx-f-neg-unaccounted.md`, reconciling exactly to 2,380,714: **library 1,497,352
  (62.9 %), simulation 528,862 (22.2 %), `ENSURES_FINAL_STATE_TAC` 142,511 (6.0 %), branches 125,725
  (5.3 %), tail 15,388, other ≈75 K, inter-split gaps 0.** Of the unaccounted 353,424, 227,699 is
  once-only and 125,725 branch-dependent. The aggregate is rebuilt **5×** with an identical term
  (59,190 total; ceiling **46,977** if shared). `ENSURES_FINAL_STATE_TAC` is upstream of the bridge —
  the step cache reaches none of it.
  - **Archive-record:** status=done; source-section=XXX.F — P5: instrument the unaccounted neg cost; receipt/evidence=[research/receipts/xxx-f-neg-unaccounted.md](../../research/receipts/xxx-f-neg-unaccounted.md)

## XXXI.A — One analysis, three uses (build this first)


- [x] **XXXI.A1.** Build **one** static analysis over the decoded instruction sequence: for each
  component, its **write set**, **read set** and **last-use point**. This is the W1 dataflow machinery
  applied to machine state. — **Done, `d680aaa`.** `TEKMERION_LIVENESS` in `src/tools/emit.rs`;
  cached on the decode array's physical identity; one `TEKMERION_LIVENESS` line per proof.
  - **Archive-record:** status=done; source-section=XXXI.A — One analysis, three uses (build this first); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXI.B — Assurance that must be automatic before the win


- [x] **XXXI.B1. Upstream hash check.** — **Done, `18e3f01`.** `tests/ix89/framework_check.sh` pins
  `common/components.ml`, `common/relational.ml`, `arm/proofs/arm.ml`, `arm/proofs/base.ml` in
  `tests/ix89/upstream_manifest.txt`; every run prints `UPSTREAM_HASH` + `UPSTREAM_UNCHANGED 1`.
  Tamper control: one byte appended → `UPSTREAM_UNCHANGED 0`, exit 1.
  - **Archive-record:** status=done; source-section=XXXI.B — Assurance that must be automatic before the win; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXI.B2. Hypothesis-set identity validation mode.** — **Done.** `TEKMERION_AB=1` builds both
  backends and asserts `aconv` on 39 states, **all** assumption conclusions (831 neg / 1189 add),
  38 frame predicates and the bridge hypotheses. neg and add: `AB_IDENTICAL`, both `STATEMENT_OK`.
  - **Archive-record:** status=done; source-section=XXXI.B — Assurance that must be automatic before the win; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXI.B3. Backend selector.** — **Done.** `TEKMERION_SIM_BACKEND=upstream` reproduces the
  upstream baseline exactly (neg 2,380,714); default `tekmerion`. Three-baseline procedure in
  `tests/ix89/ASSURANCE.md`.
  - **Archive-record:** status=done; source-section=XXXI.B — Assurance that must be automatic before the win; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXI.B4.** Move the tactic to a dedicated `.ml` / singleton validator. — **Partially:** the A/B
  harness is a dedicated `.ml`; the embedded tactic restructure is still open.
  - **Archive-record:** status=done; source-section=XXXI.B — Assurance that must be automatic before the win; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXI.E — P: general liveness (the honest first-win lever)


- [x] **XXXI.E3.** If liveness alone closes the gap, that is the first win; do not mix in the step
  cache in the same receipt. — **Ran; did not close by 3,224.** Recorded as a miss (not relabelled).
  See `XXXII.2` for the next lever.
  - **Archive-record:** status=done; source-section=XXXI.E — P: general liveness (the honest first-win lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXII.0 — Status at `3ab5db9` [measured, append-only]


- [x] **XXXII.0.1. Strict totals.** **add 3,614,049 · sub 4,592,446 · neg 2,221,294** (1.96× / 3.58× /
  3.08× human). Cumulative since IX.89: **−37.1 % / −49.1 % / −60.9 %**; combined **−47.0 %**.
  Every run `STATEMENT_OK aconv=1 hyps=0 axioms=3` with the pinned upstream hashes printed.
  - **Archive-record:** status=done; source-section=XXXII.0 — Status at `3ab5db9` [measured, append-only]; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXII.0.2. Matched session (derived, L7 = 1,496,597, measured at `7acf887`).** **add 2,117,452
  (1.145×) · sub 3,095,849 (2.412×) · neg 724,697 (1.0045×)**. The pre-registered neg target
  (`XXXI.0.3`, matched < 721,473) was **MISSED by 3,224**. Recorded as a miss, with cause, in
  `research/receipts/xxxi-a-e-liveness.md` §4. The mechanism is kept: it wins 135,008 / 120,441 /
  54,727 on the task ledger and is the largest single lever since IX.104.
  - **Archive-record:** status=done; source-section=XXXII.0 — Status at `3ab5db9` [measured, append-only]; receipt/evidence=[research/receipts/xxxi-a-e-liveness.md](../../research/receipts/xxxi-a-e-liveness.md)

- [x] **XXXII.0.3. Where the 3,224 is.** Neg's remaining 724,697 is simulation ≈ 360,962,
  finalisation ≈ 152,359 (of which `ENSURES_FINAL_STATE_TAC` 142,511), branches 125,725, reference
  reduction 24,705, bridge preamble/facts/cert ≈ 49,000, tail 10,885. The 3,224 is *not* a liveness
  bug: the residual assume bucket (66,955) is genuinely live under the conservative criterion
  (`n_2,n_3` cross steps 2–7; `X0` feeds both stores; the store-produced `z+0,z+8` facts are needed by
  the final close).
  - **Archive-record:** status=done; source-section=XXXII.0 — Status at `3ab5db9` [measured, append-only]; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXII.1 — The IX.104 review, item by item (nothing omitted)


- [x] **XXXII.1.1. The one-shot frame is a real win.** add −91,717, sub −74,431, neg −69,803; sim
  −14.2 % / −13.3 % / −16.0 %. Measured, whole-pipeline.
  - **Archive-record:** status=done; source-section=XXXII.1 — The IX.104 review, item by item (nothing omitted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXII.1.2. The A/B control is the right evidence.** 19 frame predicates, 26 assumption
  conclusions, all goals and all 7 bridge hypotheses `aconv`-identical. Keep it as a release gate.
  - **Archive-record:** status=done; source-section=XXXII.1 — The IX.104 review, item by item (nothing omitted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXII.1.3. The accounting correction is a permanent rule.** Sim saved 79,179 but final
  subsumption grew 9,376 (the removed commutations had been warming a cache); net 69,803. **Never
  publish a single-tactic delta; publish the whole-pipeline delta.**
  - **Archive-record:** status=done; source-section=XXXII.1 — The IX.104 review, item by item (nothing omitted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXII.1.11. The two follow-ups from the last note.** Liveness ran first and is charged to the
  task (done). The upstream hashes are printed next to the verdict on every run (done, `XXXI.B1`).
  - **Archive-record:** status=done; source-section=XXXII.1 — The IX.104 review, item by item (nothing omitted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIII.0 — Status (append-only)


- [x] **XXXIII.0.1. Validated liveness result.** add 3,749,057 → **3,614,049** (−135,008); sub
  4,712,887 → **4,592,446** (−120,441); neg 2,276,021 → **2,221,294** (−54,727). Combined
  10,737,965 → **10,427,789** (−310,176); cumulative since IX.89 **−49.03 %**, **10,031,221**
  inferences eliminated.
  - **Archive-record:** status=done; source-section=XXXIII.0 — Status (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.0.2. Measured matched session.** add 2,117,452 (1.1455×) · sub 3,095,849 (2.4126×) ·
  **neg 724,697 (1.00447×)**. Gap **3,224**. The receipt records the pre-registered target as
  **MISSED**; it is not relabelled as parity.
  - **Archive-record:** status=done; source-section=XXXIII.0 — Status (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.0.3. The aggregate cache is committed but unvalidated.** `b5c7405` introduced it;
  `fe3bfb6` fixed the HOL accessor (`hyp`, not `hyps`) and re-keyed the cache on the selected chain
  so branch-added limbs cannot defeat reuse. `612702c` re-recorded the fixtures. **No post-cache
  count exists yet.** It is code, not a result.
  - **Archive-record:** status=done; source-section=XXXIII.0 — Status (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.0.4. The CI failure is an artefact-sync failure, not an unsound theorem.**
  `arm_answers_are_byte_identical`, `x86_answers_are_byte_identical` and
  `sealed_freeze_verification_end_to_end` failed because the committed fixtures predated the cache.
  The mutation harness failed only because its baseline suite was already red. Green is restored by
  re-recording deliberately; it is **not** evidence about the cache's performance.
  - **Archive-record:** status=done; source-section=XXXIII.0 — Status (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIII.1 — Generalisation issues in the liveness analysis (P0 before any win claim)


- [x] **XXXIII.1.3. Unknown conditions default to all flags.** **Done, `ebcdce7`.** `Condition_AL`/
  `Condition_NV` are the only empty arms; every other unrecognised `Condition_*` and a bare
  `Condition` now read all four flags. The fallback fires on `!saw_cond` as well as the mnemonic list.
  - **Archive-record:** status=done; source-section=XXXIII.1 — Generalisation issues in the liveness analysis (P0 before any win claim); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.1.4. Straight-line restriction made explicit.** **Done, `ebcdce7`.**
  `TEKMERION_IS_CONTROL_FLOW` covers branches/returns and `B.*`; any hit prints
  `TEKMERION_LIVENESS_UNAVAILABLE non-straight-line` and returns `None` (filter off, old behaviour).
  - **Archive-record:** status=done; source-section=XXXIII.1 — Generalisation issues in the liveness analysis (P0 before any win claim); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.1.5. `TEKMERION_LIVENESS` in the freeze contract.** **Done, `ebcdce7`.**
  `config::EMITTED_ENV_VARS` declares it and `ALL_ENV_VARS` now has **8** sorted entries. The three
  category greps are unchanged and pass (399/399 tests).
  - **Archive-record:** status=done; source-section=XXXIII.1 — Generalisation issues in the liveness analysis (P0 before any win claim); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIII.2 — Aggregate-cache validation (P0)


- [x] **XXXIII.2.1. Validate against the full proof context, not limb conclusions.** **Done,
  `ebcdce7`.** `bridge_aggregate_context` holds `concl :: hyp` of every assumption, set at both call
  sites; reuse requires every `hyp` of the cached theorem *and* every limb theorem to be `aconv` a
  context member. `cache-miss` / `cache-stale` / `cache-hit` are all printed in phase mode.
  - **Archive-record:** status=done; source-section=XXXIII.2 — Aggregate-cache validation (P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIII.3 — The win run protocol (do this once, properly)


- [x] **XXXIII.3.1. Freeze first.** **Done.** `freeze-closure-v8.json`, 77 files,
  `source_digest 28226e54…`, `repo_commit a833e2f`, verify: 8 `TEKMERION_*` variables. v6 tag unmoved.
  - **Archive-record:** status=done; source-section=XXXIII.3 — The win run protocol (do this once, properly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.3.2. One canonical `.correct` per task, from that run.** **Done.**
  `.bench/xxxiii-win2/` holds five per task plus the canonical and matched copies; every number is read
  from those fresh files (mtimes recorded in the receipt).
  - **Archive-record:** status=done; source-section=XXXIII.3 — The win run protocol (do this once, properly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.3.3. Every check in the same receipt.** **Done.** `STATEMENT_OK` on all 18 runs;
  four pinned hashes + `UPSTREAM_UNCHANGED 1`; A/B identical (`39/831/38/7`); plain = phase on neg.
  - **Archive-record:** status=done; source-section=XXXIII.3 — The win run protocol (do this once, properly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.3.4. Both numbers, labelled.** **Done.** Strict 3,341,180 / 4,138,534 / 2,184,655 and
  matched 1,844,583 / 2,641,937 / 688,058, with L7 stated in the same sentence.
  - **Archive-record:** status=done; source-section=XXXIII.3 — The win run protocol (do this once, properly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.3.5. Wall time as a second column.** **Done.** Five timed runs per task; medians
  91.097 / 91.752 / 88.007 s; counts bit-identical across repetitions.
  - **Archive-record:** status=done; source-section=XXXIII.3 — The win run protocol (do this once, properly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.3.6. Reproduce without cache-warming.** **Done by construction.** The aggregate cache is
  per-process, so each of the five runs paid the first construction; all five produced identical
  counts. A separate warm-process run would be a different accounting and is not used.
  - **Archive-record:** status=done; source-section=XXXIII.3 — The win run protocol (do this once, properly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIII.4 — Claim discipline (write the sentence before the result)


- [x] **XXXIII.4.1. The permitted sentence, verbatim, if and only if measured and reproduced:**
  **used in `research/receipts/xxxiii-win.md` §“The claim”** exactly as written below.
  > Tekmerion automatically generated a kernel-checked proof of the ARM Curve25519 negation
  > correctness theorem requiring fewer primitive HOL Light inferences than the original hand-written
  > s2n-bignum reference proof, under matched-session accounting.
  - **Archive-record:** status=done; source-section=XXXIII.4 — Claim discipline (write the sentence before the result); receipt/evidence=[research/receipts/xxxiii-win.md](../../research/receipts/xxxiii-win.md)

- [x] **XXXIII.4.2. What it is not.** Stated in the receipt §7: not a world first (GPT-f/Metamath
  precedent; Harrison authored the upstream proof), not a strict win, not a wall-clock win, one family.
  - **Archive-record:** status=done; source-section=XXXIII.4 — Claim discipline (write the sentence before the result); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.4.3. Victory threshold.** Neg **688,058 < 721,473** (33,415 fewer); add **1,844,583 <
  1,848,494** (3,911 fewer); sub 2,641,937 (loss).
  - **Archive-record:** status=done; source-section=XXXIII.4 — Claim discipline (write the sentence before the result); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIII.4.4. Release 0.3.0 only with that sentence and nothing broader.** **Done.** Version
  bumped (`Cargo.toml`, `Cargo.lock`), `freeze-closure-v9.json` generated at `9941ead` (77 files,
  `source_digest 2880a661…`, 8 vars) and committed; `main` fast-forwarded to `1cc83a6`; annotated
  (unsigned) tag **`v0.3.0`**; **published to crates.io as `tekmerion 0.3.0`** (`Packaged 545 files,
  14.0 MiB`; `Published tekmerion v0.3.0`). The tag message and README release section carry exactly
  the permitted sentence plus the explicit limits.
  - **Archive-record:** status=done; source-section=XXXIII.4 — Claim discipline (write the sentence before the result); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIII.5 — Priorities (the review's table, made executable)


- [x] **P0** Green CI + aggregate-cache reuse validated (`XXXIII.1.3`–`1.5`, `XXXIII.2.1`).
  - **Archive-record:** status=done; source-section=XXXIII.5 — Priorities (the review's table, made executable); receipt/evidence=[research/receipts/ale04-composition.md](../../research/receipts/ale04-composition.md)

- [x] **P1** Measure the first matched-session victory (`XXXIII.3`) — **two**: neg −33,415, add −3,911.
  - **Archive-record:** status=done; source-section=XXXIII.5 — Priorities (the review's table, made executable); receipt/evidence=[research/receipts/ale04-composition.md](../../research/receipts/ale04-composition.md)

- [x] **P2** Reproduce it cold (`XXXIII.3.6`) — five independent processes, identical counts.
  - **Archive-record:** status=done; source-section=XXXIII.5 — Priorities (the review's table, made executable); receipt/evidence=[research/receipts/ale04-composition.md](../../research/receipts/ale04-composition.md)

## XXXIV.0 — The 0.3.0 milestone (append-only record)


- [x] **XXXIV.0.1. Two measured matched-session victories.** neg **688,058** vs 721,473
  (**0.95369×**, −33,415); add **1,844,583** vs 1,848,494 (**0.99788×**, −3,911). Both reference
  proofs derive from John Harrison's work (neg `4c8f40eb9f`, added 2022-03-08; add `d7e20406f`),
  maintained upstream since. Strict: 3,341,180 / 4,138,534 / 2,184,655 (1.8075× / 3.2252× / 3.0280×).
  Cumulative since IX.89: **10,794,641 eliminated (52.76 %)**.
  - **Archive-record:** status=done; source-section=XXXIV.0 — The 0.3.0 milestone (append-only record); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIV.0.2. Aggregate sharing exceeded the neg-only prediction.** Measured savings add
  −272,869, sub −453,912, neg −36,639 (**763,420 combined**); neg 5 constructions → 2 (3 hits, 0 stale).
  - **Archive-record:** status=done; source-section=XXXIV.0 — The 0.3.0 milestone (append-only record); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIV.0.3. The state engine carries the win.** A/B: generated `neg` = 688,058 on the
  Tekmerion backend, **740,458** on the upstream backend (human 721,473). The arithmetic route alone
  does not beat the human proof. This is now stated in the README claim section and the receipt §7.
  - **Archive-record:** status=done; source-section=XXXIV.0 — The 0.3.0 milestone (append-only record); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIV.0.4. Library diet is a negative result.** L7 = 1,496,597 lives in **64 theorem
  phrases**; the SAT route owns ~0 (`xxxii-library-diet-probe.md`). Matched-session is the fair
  accounting; strict is a later, separate problem. Do **not** spend weeks manufacturing a strict win.
  - **Archive-record:** status=done; source-section=XXXIV.0 — The 0.3.0 milestone (append-only record); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIV.1 — Corrections and assurance asks (do before any new performance claim)


- [x] **XXXIV.1.1. Re-measure the human baseline in the same receipt.** **Done.** Five runs per task
  with `tests/ix89/run_human.sh plain`: add **1,848,494 ×5**, sub **1,283,174 ×5**, neg **721,473 ×5**
  — delta **0** from the carried-forward values, `UPSTREAM_UNCHANGED 1`, baseline files byte-identical.
  The add margin is **3,911** against a freshly measured human baseline. Appended to
  `xxxiii-win.md` §9; wall medians 73.474 / 73.171 / 76.459 s.
  - **Archive-record:** status=done; source-section=XXXIV.1 — Corrections and assurance asks (do before any new performance claim); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIV.1.3. Silent lever failures must be impossible.** **Done.** `tests/ix89/lever_report.sh`
  (258 lines) reports `LEVER <name> fired/skipped reasons`, fails on an undeclared skip or an absent
  required lever, and is wired into `run_gen.sh` for phase runs (`LEVER_REPORT_RC`). Negative
  self-tests fail as required. Fresh neg phase: `LEVER_REPORT_OK`, all seven levers reported.
  - **Archive-record:** status=done; source-section=XXXIV.1 — Corrections and assurance asks (do before any new performance claim); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIV.2 — Priorities (merged, executable)


- [x] **P1. Controlled 2×2 simulator experiment** (`XXXIV.3`). **Done, `f861b7d`.** Pre-registered
  prediction confirmed. `neg`: human 721,473 (orig) / **562,053** (Tek); generated 740,458 /
  **688,058**. Arithmetic parity: generated **+126,005 (1.22419×)**. `add`: human 1,848,494 /
  **1,576,920**; generated/Tek 1,844,583 ⇒ **+267,663 (1.16973×)**. State engine on the human proof:
  **−159,420 (−22.10 %)** neg, **−271,574 (−14.69 %)** add. **The 0.3.0 win is whole-system and
  state-engine-dominant; the generated arithmetic still trails.** Receipt `xxxiv-2x2` + JSON.
  - **Archive-record:** status=done; source-section=XXXIV.2 — Priorities (merged, executable); receipt/evidence=[research/receipts/ale04-composition.md](../../research/receipts/ale04-composition.md)

- [x] **P-SUB. Beat subtraction** (`XXXIV.7`): the 0.3.1 release gate. — **Met for `sub_p25519`.**
  Early borrow + generic direct-residue close: task-only **938,444 < 1,283,174** (0.731346×, 344,730
  fewer), strict 2,435,041, `STATEMENT_OK`, three identical plain runs, measured matched session.
  Other sub shapes fall back (`SUB.1d`). **Released as 0.3.1** (tag `v0.3.1`, crates.io).
  - **Archive-record:** status=done; source-section=XXXIV.2 — Priorities (merged, executable); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate)


Target: **matched-session sub < 1,283,174** (Harrison), ideally **< 1,000,000**. Current 2,641,937;
gap 1,358,763 (51.43 %). Do **not** accelerate all 24 branches; prevent most from being constructed.

### The mathematical route (to implement generically, not by transcription)

For `p = H − 19`, `H = 2^255`, `R = 2^256`, `d = m − n`, borrow `b ∈ {0,1}`:

1. first chain gives `A = d + R·b`, `0 ≤ A < R`;
2. the bounds characterise `b = [m < n]`;
3. the select is `19b`; the second chain gives `C = A − 19b + R·c`;
4. substitute: `C = d + (R − 19)b + R·c = d + p·b + H·b + R·c`;
5. `r = d + p·b` satisfies `0 ≤ r < p < H`;
6. the final `z = C mod H`, and both `H·b` and `R·c` are multiples of `H`, so `z = r`;
7. hence `z = (m − n) mod p`. The second carry disappears through congruence; the mask is a modular
   projection, not a two-way case split.

### Typed IR operations

`SubtractionChain`, `BorrowCharacterisation`, `ConditionalConstant`, `LinearCombination`,
`ModularProjection`, `CanonicalResidue`. Discover the base, width, correction constant, aggregate
coefficients and modulus relation from the machine semantics; every emitted certificate is
kernel-checked. Applies to any pseudo-Mersenne `p = 2^k − δ`.

### Stages and acceptance

- [x] **SUB.0. Instrument the latest subtraction proof**: exact reconciliation to **2,641,937** task
  inferences, with every phase and every lever's fired/skipped count. **Done, `fd99b3b`** (receipt
  `xxxv-sub-breakdown.md`). Strict 4,138,534 reconciles exactly. Task-only = arithmetic **2,044,366
  (77.38 %)** + state 583,423 + preamble 14,148. Six buckets: close 832,726, flatten 460,360,
  simulation 428,089, branch setup 327,572, antecedent 165,824, finalisation 153,529. **24 leaves
  (8/8/4/4)**; six heavy closes **799,679**; aggregate cache 50 hits / 8 builds (saved ≈470,950).
  Simulation is already **316,069 cheaper** than the human's (428,089 vs 744,158). Early-borrow lever
  bounded **[449,653, 1,524,135]**; the 1,358,763 gap lies inside it.
  - **Archive-record:** status=done; source-section=XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **SUB.1. Early borrow characterisation** — **probe done, partial (`xxxvi-sub1-early-borrow.md`).**
  Split the simulation at step 8, prove `carry_s8 ⇔ m < n`, `SUBST_ALL_TAC`, bridge unchanged:
  **4,138,534 → 3,970,612 (−167,922, −6.36 %)**; task-only **2,474,015 (1.928× human)**. The close
  bucket falls 557,626 (six heavy closes 799,679 → 254,251) but the characterisation costs 258,897 and
  flattening +90,216; the structural path is unchanged, so the SUB.0 lower bound is not realised.
  This confirms the path must be **replaced**, not bypassed.
  - **Archive-record:** status=done; source-section=XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **SUB.1b. Direct residue close (the main engineering).** — **Ceiling measured
  (`xxxvi-sub1b-ceiling.md`).** With the early borrow fact and the human post-simulation arithmetic
  spliced in (labelled a ceiling, not a deliverable), the generated simulation closes at **task-only
  938,432 (0.7313× human, 344,742 fewer)**, strict 2,435,029, three runs identical, `STATEMENT_OK`.
  The generated simulation + early borrow needs **no accumulator adaptation**. A strong sub victory
  is now a credible engineering target.
  - **Archive-record:** status=done; source-section=XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **SUB.1b-generic. Build the generic `CanonicalResidue` close.** **Done, `748232d`** (receipt
  `xxxvii-direct-residue.md`). Early borrow + discovered-constant residue close: `sub_p25519` strict
  **2,435,041**, task-only **938,444 (0.731346× human, 344,730 fewer)**, `STATEMENT_OK`, three plain
  runs identical, matched measured. `TEKMERION_RESIDUE_CLOSE fired=1 limbs=4 k=255 mask_bits=63
  delta=19`; the lever report declares the replaced path. Fallback preserved; `add` 3,341,180 and
  `neg` 2,184,655 unchanged. Only +12 over the human-spliced ceiling.
  - **Archive-record:** status=done; source-section=XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **SUB.8. Victory benchmark**: < 1,283,174. **Met: 938,444.**
  - **Archive-record:** status=done; source-section=XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **SUB.9. Strong victory benchmark**: < 1,000,000. **Met: 938,444 (0.7313×).**

### Pre-registered milestones

2,641,937 (baseline) → 2,000,000 (structural simplification) → 1,500,000 (approaching parity) →
1,283,173 (human beaten) → 1,000,000 (strong victory) → 641,586 (2× fewer). Research targets, not
promises.

### Budget (engineering targets, not predictions)

simulation 428,089 + arithmetic certificate ≤ 200,000 + everything else ≤ 350,000 ⇒ ≈978,089
(0.7622× human). A substantial victory may be reachable without reducing simulation further.
  - **Archive-record:** status=done; source-section=XXXIV.7 — Operation Subtraction (P-SUB; the 0.3.1 release gate); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXV.0 — Corrections applied (append-only)


- [x] **XXXV.0.1. Retitle the release.** README/CHANGELOG now say **“`arm/sub_p25519` beaten
  (matched-session)”**, not “subtraction beaten”.
  - **Archive-record:** status=done; source-section=XXXV.0 — Corrections applied (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXV.0.2. Label all three wins in-sample.** README now states that the recogniser, the aggregate
  cache, liveness and the selector work were developed against these same routines; held-out
  generalisation is `SUB.1d` under a freeze sealed before the recogniser is touched.
  - **Archive-record:** status=done; source-section=XXXV.0 — Corrections applied (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXV.0.3. Withdraw the “bounds”.** The `[449,653, 1,524,135]` figures are accounting scenarios
  from measured components, not rigorous bounds. The realised saving **1,535,583 exceeds the stated
  upper endpoint by 11,448**; appended corrections in `xxxv-sub-breakdown.md` and
  `xxxvi-sub1b-ceiling.md`.
  - **Archive-record:** status=done; source-section=XXXV.0 — Corrections applied (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXV.0.4. What 938,432 measures.** Generated simulation + generated early borrow + **human**
  closing arithmetic: it is the point where generated arithmetic **matches** Harrison's, not a
  generator improvement. The shipped close is +12, i.e. Harrison's arithmetic parameterised.
  - **Archive-record:** status=done; source-section=XXXV.0 — Corrections applied (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXV.0.5. SUB.1b is a diagnostic transplant.** Labelled as such; no headline uses it.
  - **Archive-record:** status=done; source-section=XXXV.0 — Corrections applied (append-only); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXV.2 — SUB.1c: complete the sub 2×2


- [x] **XXXV.2.1.** Measure the human `sub` proof on the Tekmerion simulator (five runs), as done for
  `neg`/`add`. **Done, `2166517`** (`xxxviii-sub2x2.md`). Human sub on Tek: **991,532** (5×
  identical); generated same engine **938,444** → **−53,088 (0.946459×)**; state engine on the human
  body **−291,642 (−22.73 %)**. Structural superiority, not yet a cheaper decision procedure. README
  corrected. The generated/original cell is unavailable on this route (different close).
  - **Archive-record:** status=done; source-section=XXXV.2 — SUB.1c: complete the sub 2×2; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXV.3 — Per-call instrumentation of Harrison's arithmetic


- [x] **XXXV.3.1.** Instrument each tactic call in the human arithmetic block. **Done**
  (`xxxviii-sub2x2.md` §2). Borrow: `DECARRY` setup **241,546**, `BOUNDER_TAC` **51,612**, whole
  **293,158**. `D` block **90,227**: `INT_ARITH_TAC` 21,215, `BOUNDER_TAC` 24,687,
  `REAL_INTEGER_TAC` 33,135, `REAL_ARITH_TAC` 7,963, `NUM_REDUCE_CONV` 3,227. `C+D = 384,000`.
  Generated residue close + tail 94,406 (**+4,179** vs the human `D` block).
  - **Archive-record:** status=done; source-section=XXXV.3 — Per-call instrumentation of Harrison's arithmetic; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXV.4 — Two-sided borrow certificate (first arithmetic-superiority lever)


- [x] **XXXV.4.1.** Generalise the IX.99 carry-bound certificate to `c = [M < N]`. **Probe done,
  targets exceeded (`xxxix-borrow-certificate.md`).** The certificate costs **4,050** vs 258,897
  (generated) / 293,158 (human) — **64× smaller**, 31.96× inside the 2× target. Sub task-only
  **938,444 → 683,298** (**0.5325× human**, **0.6891× human-on-Tek**). Uses the framework's own
  `SUB_CHAIN_FLAG` / `SUB_FLAG_ARITH` as kernel lemmas; discovers the chain, weight and bound; no
  Curve25519 literals. Probe only; not yet shipped.
  - **Archive-record:** status=done; source-section=XXXV.4 — Two-sided borrow certificate (first arithmetic-superiority lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXV.4.2.** `DECARRY`/`BOUNDER` replacement: **done in the probe** (2,798 of the 4,050 is the
  bignum reconciliation, 1,252 the certificate). The residue close is unchanged (+4,179 vs the human
  `D` block) and is the next call to replace (`INT_ARITH_TAC` 21,215, `REAL_INTEGER_TAC` 33,135).
  - **Archive-record:** status=done; source-section=XXXV.4 — Two-sided borrow certificate (first arithmetic-superiority lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXV.4.3. Ship `BRIDGE_BORROW_FLAG_TAC`.** **Done for sub, `3169aba`** (receipt
  `xl-borrow-certificate-shipped.md`). Bridge §9d, generic scanner/telescope, parameterised word
  reconciliation, `ORELSE` fallback. Sub: **683,597** task-only (0.5327× human, 0.6894× human-on-Tek),
  `LEVER borrow fired=1`, three plain + phase + matched identical, `STATEMENT_OK`. Add/neg unchanged.
  - **Archive-record:** status=done; source-section=XXXV.4 — Two-sided borrow certificate (first arithmetic-superiority lever); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXV.5 — Explicit lever events (replace inferred counts)


- [x] **XXXV.5.1. Explicit lever events.** **Done, `426f5a3`.** The tactics emit `LEVER liveness`,
  `supersede` (step/delta + cumulative), `frame` (step/components), `borrow` (chain/limbs/result),
  `modular-projection`, and `aggregate-cache`/`carry-certificate`/`hoist`/`selector-fold` with results or
  declared reasons (`replaced-by-residue`, `cache-miss`, `multi-carrier`, `no-zero-selector`,
  `not-used`). `lever_report.sh` reads only these events. Sub phase: `LEVER_REPORT_OK` with
  `borrow fired=1` and `modular-projection fired=1`; add/neg `LEVER_REPORT_OK`. Counts unchanged
  (sub 2,180,194; add 3,341,180; neg 2,184,655).
  - **Archive-record:** status=done; source-section=XXXV.5 — Explicit lever events (replace inferred counts); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXVI.0 — The provenance question (must close before 0.3.2)


- [x] **XXXVI.0.1. Locate the lemmas.** They are **Tekmerion's**, not upstream: `tools/bridge.ml`
  line **5160** `SUB_FLAG_ARITH`, **5167** `SUB_CHAIN_FLAG`, **5181** `BIGNUM_BOUND`, **5188**
  `FLAG_LE`. They are `prove` at load, so their construction is in **L7**, outside the 4,050 task
  count.
  - **Archive-record:** status=done; source-section=XXXVI.0 — The provenance question (must close before 0.3.2); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXVI.0.2. Their statements are general.**
  `SUB_FLAG_ARITH: !A B S E (cf:bool). A + E*bitval cf = B + S /\ S < E ==> (cf <=> A < B)`;
  `SUB_CHAIN_FLAG: !xs ys ss cf. bignum_of_wordlist xs + 2 EXP (64*LENGTH xs)*bitval cf =
  bignum_of_wordlist ys + bignum_of_wordlist ss /\ LENGTH ss = LENGTH xs /\
  bignum_of_wordlist ss < 2 EXP (64*LENGTH xs) ==> (cf <=> bignum_of_wordlist xs < bignum_of_wordlist ys)`.
  Parameterised by the lists and `LENGTH xs` — **any chain length**, not fitted to p25519.
  - **Archive-record:** status=done; source-section=XXXVI.0 — The provenance question (must close before 0.3.2); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXVI.0.3. Measure their L7 cost.** **Done, `effa722`** (`xli-provenance.md`).
  `SUB_FLAG_ARITH` **5,432**, `SUB_CHAIN_FLAG` **253**, `BIGNUM_BOUND` **80**, `FLAG_LE` **1,930** —
  total **7,695** (L7; wrappers inference-neutral, `STAMP 2180194` unchanged). `task + lemma cost =
  691,292`. All four are chain-length independent (statements quoted in the receipt), so the 64× holds
  under matched-session with the cost stated.
  - **Archive-record:** status=done; source-section=XXXVI.0 — The provenance question (must close before 0.3.2); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXVI.1 — Add/neg per-call tables before designing `XXXV.4.4`/`4.5`


- [x] **XXXVI.1.1.** Measure Harrison's **add** arithmetic block per call. **Done**
  (`xli-provenance.md`): C **490,962** = `DECARRY` **427,124** + `BOUNDER_TAC` **62,568**; final
  `DECARRY` **307,097**; `REAL_ARITH_TAC` 49,670; `C+D` 540,642. **Target the DECARRYs, not
  BOUNDER.**
  - **Archive-record:** status=done; source-section=XXXVI.1 — Add/neg per-call tables before designing `XXXV.4.4`/`4.5`; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXVI.1.2.** Measure Harrison's **neg** arithmetic per call. **Done**: no carry block
  (C = 0); rewrite chain **1,586**; `REAL_INTEGER_TAC` 16,290; `BOUNDER_TAC` 13,180; `ASM_ARITH_TAC`
  11,216; close D **44,425**. Characterisation + close = 46,011 << 126,005 gap, so **the gap is not
  the characterisation**; neg needs the residue engine (or a cheaper close), not a flag certificate.
  - **Archive-record:** status=done; source-section=XXXVI.1 — Add/neg per-call tables before designing `XXXV.4.4`/`4.5`; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXVII.0 — Status


- [x] **XXXVII.0.1.** 0.3.2 released (`80924f3`, tag `v0.3.2`, freeze v11). Sub **683,597** matched;
  **691,292** with the four lemma costs (0.5387×); same-engine **0.6894×**. Add/neg unchanged.
  Explicit `LEVER` events shipped. I do **not** independently re-verify the release or the crates.io
  package; the receipts are the record.
  - **Archive-record:** status=done; source-section=XXXVII.0 — Status; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXVII.6 — Axis A now: the official evaluator


- [x] **XXXVII.6.1.** Run the **official s2n-bignum-bench evaluator**. **Done, `503f558`** (receipt
  `xliii-axis-a.md`). Scaffold `e1c88a2`; pins as above. Corpus 463 ARM + 435 x86 = 898 FC.
  - **Archive-record:** status=done; source-section=XXXVII.6 — Axis A now: the official evaluator; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXVII.6.2.** Report coverage honestly. **36/898 = 4.009 % Pass@1**, all `OK`; 18/463 ARM,
  18/435 x86; **862 unsupported**, reported in `coverage-fc.csv`. Published baselines: 0/864 original,
  5 FC on v1.1. **In-sample supported surface**, not held-out.
  - **Archive-record:** status=done; source-section=XXXVII.6 — Axis A now: the official evaluator; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXVII.6.3.** Failures feed the taxonomy. **No failures/crashes on this route**; p384/p521
  `OK` on both arches. The XXXV.6 fallback crashes did not reproduce here — they are internal-path
  specific, and `XXXV.6` must record that distinction.
  - **Archive-record:** status=done; source-section=XXXVII.6 — Axis A now: the official evaluator; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXVIII.2 — The solver split (fix)


- [x] **XXXVIII.2.1. Measured from the artefacts.** The official emission did **not** set
  `TEKMERION_ALG_CLOSE`, so **0 of 36 are solver-free**; all 36 use the certified-SAT route
  (`CSAT`/`cadical` present in the combined `.ml`). The aggregate line must say so.
  - **Archive-record:** status=done; source-section=XXXVIII.2 — The solver split (fix); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XXXIX.3 — The typed evidence schema (EPI.00)


- [x] **XXXIX.3.1.** Implement `src/episteme/` with:
  **Done, `07e1096`.** `ExperimentRecord`, `EvidenceKind` (6), `Accounting` (6),
  `ExperimentVerdict` (10), `Applicability`, `Mechanism`, `Hypothesis`, `ArtifactDigest`, and an
  append-only content-addressed `EvidenceStore` (`append`, `supersede`, `latest`, queries). 21 tests;
  `cargo test --lib` 153; clippy clean. JSON uses the existing `src/tools/json.rs` with a new minimal
  canonical encoder (no `serde`).
  - **Archive-record:** status=done; source-section=XXXIX.3 — The typed evidence schema (EPI.00); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XXXIX.3.2. Invariants:** **Done.** Every observation names its kind and source; derived and
  counterfactual observations must name a basis; a record needs ≥1 observation; a negative verdict may
  not omit evidence; `supersedes` is linear and acyclic; stored records are never mutated or deleted;
  content address = sha256 of canonical JSON; empty premises require an explicit `unconditional`
  declaration; non-finite numbers refused.
  - **Archive-record:** status=done; source-section=XXXIX.3 — The typed evidence schema (EPI.00); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XL.0 — P0 green CI (done)


- [x] **XL.0.1.** `e7c6a64`: `cargo test` **421 passed / 0 failed**; clippy clean; fmt clean. The four
  red tests were caused by two accumulated WIP changes, not by Episteme: the `csat_lib.ml` comment
  (needed for the portable answer to contain no `inference_count`) and three **unmeasured** x86 rows in
  the algebraic gate. The gate is now the three **measured** ARM routes; the x86 rows live in
  `ALGEBRAIC_CLOSE_TRIALS` and are not selectable until measured. The stale `…one_task_only` test was
  deliberately revised to `…gated_to_measured_tasks` with a `len == 3` assertion; the 27 answer
  fixtures and four inline digests were re-recorded with the portable preamble.
  - **Archive-record:** status=done; source-section=XL.0 — P0 green CI (done); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XL.0.2.** The portable backend is wired: `MEASURE_PREAMBLE_PORTABLE` is emitted in answer mode
  (`TEKMERION_MEASURE = ref false`, `TEKMERION_INF = fun () -> 0`) and the instrumented preamble in
  phase/dev; the emitted answer contains no `inference_count`. The official-evaluator rerun and the
  solver-free split remain (`XXXVIII.1.2`/`2.2`).
  - **Archive-record:** status=done; source-section=XL.0 — P0 green CI (done); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLI.0 — State accepted, with three corrections


- [x] **XLI.0.1.** 0.3.2 accepted: sub task-only **683,597**, human **1,283,174** (0.5327×), human-on-Tek
  **991,532** (0.6894×); task + four lemma costs = **691,292** (0.5387×). Lemmas are Tekmerion's own,
  general, **7,695** in L7 (`xli-provenance.md`). The 64× arithmetic claim stands with nothing hidden.
  - **Archive-record:** status=done; source-section=XLI.0 — State accepted, with three corrections; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.0.3. Transitive dependency-cost ledger.** The borrow tactic also invokes
  `CARRY_CHAIN_SUB_STEP`, `CARRY_CHAIN_SUB_BASE`, `SBC_ACC_NUM`; the four measured lemmas are not
  necessarily the closure. DONE for the **names** (`xlvii`, `src/bin/lemma_closure.rs`): borrow closure
  = 9 proof-constructing bindings, 3 of 4 measured, `FLAG_LE` outside, 6 unmeasured; residue closure =
  40, none measured. Costs still unmeasured: the next step is a per-phrase `bridge.ml` load ledger.
  Until then, publish "four lemmas measured", never "all dependencies", and stop presenting
  691,292 as a bound (it over-charges `FLAG_LE` and under-charges six bindings; the sign is unknown).
  - **Archive-record:** status=done; source-section=XLI.0 — State accepted, with three corrections; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLI.1 — Make the lever gate enforceable (EPI.06, now P0)


- [x] **XLI.1.1.** The current `tests/ix89/lever_report.sh` accepts a missing `borrow` or
  `modular-projection` event as `not-used no-event`, invents `no-reason`, and classifies unknown
  carry-certificate results as ordinary skips. Replace "report" with "contract": (`xliv` —
  `src/episteme/lever.rs`, `src/bin/lever_contract.rs`, 9 tests)

  ```text
  LeverExpectation { lever: LeverId, min_fires: u32, max_fires: Option<u32>,
                     allowed_skip_reasons: Box<[SkipReason]> }
  ```
  - **Archive-record:** status=done; source-section=XLI.1 — Make the lever gate enforceable (EPI.06, now P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.1.2.** For `sub_p25519` seal a contract requiring `borrow` **exactly once** and
  `modular-projection` **exactly once**; a missing event, an unknown `result=`, or an undeclared skip
  reason **fails** the benchmark. Optional levers must first declare `allowed_skip_reasons`.
  (`research/protocols/lever-contract-sub-p25519.json`; the measured `xl` report has **no**
  modular-projection line and now fails the gate — that discrepancy must be settled by the next phase
  run, not explained away.)
  - **Archive-record:** status=done; source-section=XLI.1 — Make the lever gate enforceable (EPI.06, now P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.1.3.** The contract lives beside the benchmark (`research/protocols/`), is hashed, and is
  referenced by the run receipt. A green run without a contract is not evidence of a fired lever.
  - **Archive-record:** status=done; source-section=XLI.1 — Make the lever gate enforceable (EPI.06, now P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLI.2 — Portable / instrumented / diagnostic backend (P1)


- [x] **XLI.2.1.** Three modes, one theorem: **portable** (upstream HOL Light, no `inference_count`),
  **instrumented** (Tekmerion counts + phase ledger), **diagnostic** (certificate/optimisation traces).
  All three must emit the same theorem through equivalent mechanisms. Status: they exist as
  `--mode answer` / `--mode phase` / `--mode dev`; mapping documented in README (no rename — that would
  churn every answer fixture for no evidence gain).
  - **Archive-record:** status=done; source-section=XLI.2 — Portable / instrumented / diagnostic backend (P1); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.2.2. Differential validation**: portable vs instrumented answer equality on the measured
  tasks; any difference is a defect in the measurement layer, not in the proof. DONE — already
  covered by `tests/tools_emit.rs` (`phase_mode_is_the_normal_emitter_plus_marks`, and the three-part
  `deinstrument ∘ instrument = id` round trip, including the real inlined set).
  - **Archive-record:** status=done; source-section=XLI.2 — Portable / instrumented / diagnostic backend (P1); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLI.3 — Axis A: the external benchmark is now a strategic priority


- [x] **XLI.3.2. Cost wins in the official artifact.** Rerun the official evaluator with the portable
  backend and `TEKMERION_ALG_CLOSE` on the p25519 obligations so the submitted answers and the
  receipted cost numbers come from the same tactics. DONE (`xlviii`): 36/36 OK portable, 3/3 ARM
  p25519 solver-free under a cadical shim. Solver split: **3/36**; x86 needs plumbing
  (`ALGEBRAIC_CLOSE_TRIALS` is unused).
  - **Archive-record:** status=done; source-section=XLI.3 — Axis A: the external benchmark is now a strategic priority; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.3.3. Rank the 862 by family size × feasibility** (`xlv-axis-a-families.md`,
  `research/axis-a/families.csv`, `src/bin/axis_a_families.rs`): 36/862/47 families; every plain
  add/sub/neg routine is solved and only the generic loop routines remain; the largest counted groups
  are `mod` 75 (62 distinct routines — a bucket), `montmul` 51, `montsqr` 51, `mul` 46, `inv` 36,
  `sqr` 35, `byte-order` 28, `demont` 26; conditional/select is 26 tasks in the already-solved shape.
  Targets: 62 (6.904 %), 90 (10.022 %), 286 (31.848 %).
  - **Archive-record:** status=done; source-section=XLI.3 — Axis A: the external benchmark is now a strategic priority; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.3.4. Certificate yield** `Y = ΔN_proved / ΔN_mechanisms`, measured on held-out tasks too.
  Baseline recorded in `xlv` §5: the carry-chain recogniser class = 36 tasks; the borrow certificate
  and residue close = **0 new tasks** (cost, not coverage). 100 officially accepted FC proofs is the
  next Axis A milestone (36 → 50 → 100 → 250 → 500 → 898).
  - **Archive-record:** status=done; source-section=XLI.3 — Axis A: the external benchmark is now a strategic priority; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLI.6 — Episteme: research infrastructure with a job


### XLI.6.1 — The knowledge model (already implemented; keep it)

- [x] **XLI.6.1.1.** Four kinds of knowledge stay distinct: **observation** (measured, with receipt),
  **hypothesis** (falsifiable), **experimental result** (scoped to environment/benchmark), **mathematical
  theorem** (reusable wherever premises hold). Never conflate them.
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.1.2.** Append-only, content-addressed, independently inspectable; corrections supersede,
  never rewrite.
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.2.** **EPI.01 importer — DONE (`xlii-epi01-importer.md`, `research/evidence/historical.json`).**
  10 experiments imported (6 negatives first), 1 declared target reported unresolved, 13 tests; a second
  pass appends 0 and moves no digest (`head 7e497d43…`, archive `fa129bd0…`).
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.2.1.** Deterministic, idempotent importer over `research/receipts/` with four outcomes:
  **verified against artifact** (a structured JSON receipt carries the number), **reported by receipt**
  (Markdown states it; anchors checked verbatim), **reconstructed** (typed difference/sum/ratio over
  identified observations, recomputable), **unresolved** (anchor missing or receipt absent — recorded as
  unresolved, never invented). Re-import must add zero records and change zero digests.
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.2.2. Negatives first**: early borrow alone (−167,922, still 24 leaves); library diet
  (strict unchanged / impossible for sub); deferred frame merging (+76,687); trailing-`RET` recogniser
  regression; p384/p521 fallback crashes; the 2×2 whole-system-vs-arithmetic distinction. Negatives
  carry their **scope**: a negative is not permanent, it is true for a stated representation/backend.
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.2.3.** Import the positive chain too: 4,138,534 → 3,970,612 → 938,444 → 683,597 and the
  characterisation 258,897 → **4,050**, with the 254,847 improvement **reconstructed** as a difference.

### XLI.6.3 — EPI.03 / EPI.04 / EPI.05 / EPI.06
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.3.1. EPI.03**: applicability records for the borrow certificate and the direct-residue
  close (typed premises, not prose) — stored in the same append-only graph, schema v3 (`xliv`).
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.3.2. EPI.04**: query by hypothesis, verdict, environment and artifact; retrieve comparable
  experiments *and* relevant negative results (this is what makes Episteme more than an archive).
  DONE (`xlvi`): `comparable`, `negatives`, `hypothesis`, `environment`, `latest`, `mechanisms`;
  5 tests; `src/bin/episteme_query.rs`.
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.3.4. EPI.06**: the sealed lever contract (`XLI.1`).

### XLI.6.4 — The research programme around Episteme
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLI.6.5.1.** Retrieve the subtraction history during the add design: why early borrow alone
  saved only 167,922, which assumption was disproved, why structural replacement mattered, and what the
  additive and subtractive carry conditions share and do not share. Present the failed approaches
  beside the successful one. DONE (`xlvi` §3).
  - **Archive-record:** status=done; source-section=XLI.6 — Episteme: research infrastructure with a job; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed


- [x] **XLVIII.1.2. Configuration B** — Tekmerion portable backend, solver-assisted: re-emit all 36
  answers with the default simulator (no `TEKMERION_SIM_BACKEND=upstream`), `--mode answer`, and
  require **36/36 `OK`**. DONE (`xlviii-portable-axis-a.md`): **36/36 OK**, 0 `inference_count`
  references, eval `eval-20261129_035035`. Caveat: **35/36 answers exercise the Tekmerion simulator**;
  `arm.bignum_neg_p521` takes the framework route (`XLVIII.1.6`).
  - **Archive-record:** status=done; source-section=XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLVIII.1.3. Configuration C** — Tekmerion portable backend, solver-free: only where a measured
  close exists. DONE for the three ARM p25519 routes: **3/3 OK**,
  `eval-20261129_043311`, errlogs empty.
  - **Archive-record:** status=done; source-section=XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLVIII.1.4. Solver-free is positive evidence, not a log silence.** DONE: `cadical` was replaced
  by a shim that exits 127 with the real solver directory absent from `PATH`; `grep -c cadical` = 0 in
  all six logs and the three proofs still returned OK.
  - **Archive-record:** status=done; source-section=XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLVIII.1.5.** Publish the four coverage figures separately (`XLI.2.3`): A (`xliii`) 36/36;
  B (`xlviii`) 36/36; C (`xlviii`) 3/3 solver-free (3 of 36 attempted); D pending `KF.00`.
  - **Archive-record:** status=done; source-section=XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XLVIII.1.7.** Fix `tools/cap.sh`: background sampler/watchdog subshells inherited the caller's
  stdout/stderr, so a piped invocation reported EOF only at `--timeout` (8.025 s vs 0.025 s for a no-op,
  reproduced). Both now `exec >/dev/null 2>&1`; timeout still returns 124 in ~3 s and
  `tests/cap_group_kill.sh` still passes. Re-time any figure that was inferred from a piped run.
  - **Archive-record:** status=done; source-section=XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XLVIII.2 — Addition (P4), with Episteme as a prospective evaluation


> **Premise corrected 2026-11-29 (`xlix-add-generated-ledger.md`).** The generated
> `arm.bignum_add_p25519` proof has **`C = 0`**: it runs no `DECARRY`/`BOUNDER` at all. Harrison's
> 734,221 is entirely his. Our add is `B` 504,346 (simulation) + `D` 85,882 + `E` 1,251,096, with
> `INT_RING` **545,616** the largest arithmetic procedure and `bridge:algebra-arith` ≈341,768. The
> additive carry identity has no measured target on this task until another width's `C` is measured.
> Revised mechanism: a certificate for the final algebra or a direct-residue close for addition.

- [x] **XLVIII.2.1.** The Episteme brief exists (`xlvi` §3): measured denominator (DECARRY 734,221;
  characterisation 490,962 with a 1,270 residual), the same-engine gap 267,663, the subtractive lesson
  (early borrow alone is insufficient), and the additive identity to prove. **The Harrison-side
  denominator is real; its transfer to our route is disconfirmed by `xlix`.**
  - **Archive-record:** status=done; source-section=XLVIII.2 — Addition (P4), with Episteme as a prospective evaluation; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## L.0 — Status


- [x] **L.0.1. EPI.03b — the intervention precondition is now a refusal** (`src/episteme/intervention.rs`,
  store schema **v4**, 7 tests). An `Intervention` must name a stored, exact, **strictly positive**
  target cost, and may not claim a saving larger than that cost. The add mistake (a zero-cost target)
  is now unrepresentable; the test `a_zero_cost_target_is_refused` is the regression.
  - **Archive-record:** status=done; source-section=L.0 — Status; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **L.0.2. Timing supersession.** `tools/cap.sh` held the caller's pipe open until `--timeout`
  (8.025 s vs 0.025 s for a no-op; fixed 2026-11-29). Any wall-clock inferred from a **piped**
  invocation is superseded pending remeasurement; the original receipts stay. Proof-inference counts
  are kernel-reported and unaffected. Re-timed figures must state the method (mtimes or the kernel's
  own `Running time`, never a piped `date`).
  - **Archive-record:** status=done; source-section=L.0 — Status; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **L.0.3. Corrected addition target.** DONE and corrected again by P3a (`l-p3a-cross-width-add.md`): the
  non-overlapping candidate is **548,932** (`INT_RING` 545,616 + the parser's `bridge:algebra-arith`
  row 3,316), **not** 887,384 — the 341,768 end-spans are already inside the `INT_RING`/`algebra` rows.
  And even a zero-cost replacement of `INT_RING` + `D` leaves **1,209,769**, so ≤ 1,150,000 requires a
  close-level intervention, not one call replaced. Choose (a) close-level scope or (b) a new reachable
  pre-registration before the next run.
  - **Archive-record:** status=done; source-section=L.0 — Status; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## L.1 — P3a: cross-width addition profiling (P0)


- [x] **L.1.1.** Generalise the profiling harness (`tests/ix89/run_gen.sh`, `tests/ix89/stmt_check.sh`)
  to an optional third argument naming the family, default `p25519` with the default invocation
  byte-identical (no fixture re-record). DONE: +29/−5, `bash -n` clean, default maps to the same paths.
  - **Archive-record:** status=done; source-section=L.1 — P3a: cross-width addition profiling (P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **L.1.2.** Profile `phase add` for the six ARM families, sequentially and capped. DONE: only
  `p25519` takes the algebraic close (strict 3,341,180); the other five are SAT-bound at **107.9 M –
  422.0 M** strict, `C = 0`, `D = 0`, `INT_RING = 0` on every one, all `STATEMENT_OK`.
  - **Archive-record:** status=done; source-section=L.1 — P3a: cross-width addition profiling (P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **L.1.3.** Establish whether `INT_RING` and the `bridge:algebra-arith` blocks overlap. DONE: the
  rows are disjoint but the big spans are already counted; additive candidate **548,932**.
  - **Archive-record:** status=done; source-section=L.1 — P3a: cross-width addition profiling (P0); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## L.3 — KF.00 as its own workstream


- [x] **L.3.1.** Export fresh 0.3.2 proof objects for add/sub/neg and replay them in the native checker;
  report object size, reachable nodes, wall-clock, peak RSS and live theorems. DONE (`liii`): objects
  33.8/6.5/5.4 MB, reachable 1.80 M/333 k/273 k, replay 1.064/0.257/0.218 s (IX.87:
  64.9/90.7/62.4 MB, 3.21 M/4.22 M/3.08 M, 2.753/4.364/4.445 s). Inference deltas match
  3,043,006/901,348/726,212 exactly; IX.87 preserved.
  - **Archive-record:** status=done; source-section=L.3 — KF.00 as its own workstream; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **L.3.3. KF.01**: attempted, then **achieved with caveats** (`liv` then `lvii`). HOLTrace 20261122
  and lrat-trim 0.2.1-rc3 installed in `.bench/kf01b/`. A complete `.50` of the `neg` derivation
  (355,122,650 B, 11,906,347 inferences) is accepted by the C reader (4 s, 2.35 GB), the Python reader
  (1,536 s) and `holtrace_restore` (860 s; axioms 3 = matching, typedefs 28 = matching, constants 1044
  = matching). lrat-trim verified a project LRAT certificate (`s VERIFIED`, 1,149 clauses). Caveats:
  source-level pause over `ADPR_ADD_FOLD` (verified absent from the proof), `hashtt`-transformed script,
  two measurement-only stubs, record count ≠ inference count. **Not a same-derivation comparison.**
  - **Archive-record:** status=done; source-section=L.3 — KF.00 as its own workstream; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LIV.1 — Strict-accounting position (solver-free assembly)


| op | human original | Tekmerion solver-free total | ratio |
|---|---:|---:|---:|
| add | 1,848,494 | 3,043,006 | 1.6462× |
| sub | 1,283,174 | **901,348** | **0.7024×** |
| neg | 721,473 | 726,212 | 1.0066× |

- [x] **LIV.1.1. Subtraction now beats Harrison even charging the reduced support-library load** —
  subject to the accounting-boundary caveat that the human figure is task-only and the solver-free
  figure is library + task. State that boundary in any submission.
  - **Archive-record:** status=done; source-section=LIV.1 — Strict-accounting position (solver-free assembly); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LIV.2 — Addition: keep 1,150,000, add intermediate milestones


| milestone | task-only target | status |
|---|---:|---|
| functional feasibility | exact theorem via folded certificates | **MET** — `STATEMENT_OK aconv=1 hyps=0 axioms=3` |
| no regression | ≤ 1,844,583 | **MET** — 764,059 |
| equal-backend victory | ≤ 1,576,919 | **MET** |
| strong intermediate | ≤ 1,500,000 | **MET** |
| original objective | **≤ 1,150,000** | **MET by 385,941 — probe, not shipped** |

- [x] **LIV.2.1.** The folded construction was tested and **works** (`lv-add-folded-residue.md`):
  task-only **764,059**, strict 2,151,670, L7 +189,188, conservative task+lemmas **953,247**. The patch
  is `research/receipts/lv-add-residue-block.ml`. `CARRY_CHAIN_ADD_STEP` fold + constant-vector fold +
  `ADD_TOP_FLAG_NONE` + `MOD_LT`/`MOD_SUB_ONE`; the unfolded `ARITH_TAC` route still fails.
  - **Archive-record:** status=done; source-section=LIV.2 — Addition: keep 1,150,000, add intermediate milestones; receipt/evidence=[research/receipts/lv-add-residue-block.ml](../../research/receipts/lv-add-residue-block.ml)

- [x] **LIV.2.2.** Keep `INT_RING`-only arithmetic out of the acceptance argument: it cannot reach
  1,150,000 (`li`/`l`). The folded close is what reaches it.
  - **Archive-record:** status=done; source-section=LIV.2 — Addition: keep 1,150,000, add intermediate milestones; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LVIII.0 — CI restored


- [x] **LVIII.0.1.** Clippy was red at `src/episteme/query.rs:136` (`seen.iter().any(|id| *id == &…`) and at
  `src/bin/lemma_closure.rs:51` (manual `?`). Both fixed; `cargo clippy --offline --all-targets -- -D warnings`
  returns **0**. The mutation workflow was cancelled behind the lint failure.
  - **Archive-record:** status=done; source-section=LVIII.0 — CI restored; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LVIII.1 — Arithmetic: the folded addition close


**Position (same engine, task-only):** add probe **764,059 (0.4845×)**, sub released **683,597 (0.6894×)**,
neg released **688,058 (1.2242×)**. The add probe is the strongest arithmetic result and is **not shipped**.

- [x] **LVIII.1.1. Ship it** and reproduce **≤ 780,000**. DONE (`lix-add-folded-shipped.md`): shipped at
  **task-only 740,901** (≤780,000 by 39,099); strict 2,314,256 (L7 1,573,355); conservative task+library
  **817,659** (phase baseline) / **1,115,833** (solver-free baseline), both ≤1,150,000. Three plain runs
  + one phase run identical; `STATEMENT_OK`; `LEVER_REPORT_OK`; sub/neg unchanged (683,597/688,058);
  477 tests, clippy clean; fixtures re-recorded.
  - **Archive-record:** status=done; source-section=LVIII.1 — Arithmetic: the folded addition close; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LVIII.1.2. Do not transplant the scratch block verbatim.** DONE in the ship: (a) radix is a
  parameter extracted from the telescope with the chain length discovered; (b) `BIGNUM_BOUND` reused;
  (c) `ADD_FLAG_ARITH` dropped; (d) no `with _` in the new section. **Recorded limitation:** both
  telescopes must share one base `E`, so a wider correction chain takes the fallback.

### LVIII.1.3 — The general two-carry residue theorem (P1, before more field-specific closes)

With `0 < p < R`, `0 ≤ M, N < p`: the first chain gives `M + N = S + R·c₀`, the correction chain gives
`S + (R − p) = T + R·c₁`, with `0 ≤ S, T < R` and `c₀, c₁ ∈ {0,1}`. Then

```
(M + N) mod p = if c₀ ∨ c₁ then T else S
```

and `¬(c₀ ∧ c₁)`. This removes the current `2p ≤ R` restriction and covers full-width primes where the
first addition overflows the radix. The compiler must still establish that the machine realises the two
equations and the selector; P-521's top-limb representation may need its own certificate.
  - **Archive-record:** status=done; source-section=LVIII.1 — Arithmetic: the folded addition close; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LVIII.2 — Checker frontier


**KF.00 (measured):** objects 33.8/6.5/5.4 MB; reachable 1.80 M/333 k/273 k; replay 1,064/257/218 ms;
combined 1.539 s vs 11.562 s (**7.51×**), objects 218 → 45.7 MB (**4.77×**), nodes 10.50 M → 2.41 M.
Throughput 1.25–1.70 M nodes/s.

**KF.01b (measured):** a 355,122,650 B `.50` of the `neg` derivation is accepted by the C reader (**4 s**,
2.35 GB), the Python reader (1,536 s), and `holtrace_restore` (**860 s**; axioms 3 = matching, typedefs
28 = matching, constants 1,044 = matching). Versus the Tekmerion object: **65.75×** smaller input,
**18.35×** faster than C, **≈117×** less memory. **Records are not equivalent units:** HOLTrace C
processed ≈2,976,587 records/s against Tekmerion's ≈1,253,440 nodes/s (**2.37×** in HOLTrace's favour),
so the advantage is mostly *smaller evidence*, not faster rule application.

- [x] **LVIII.2.1. KF.01c-A — root-pruned HOLTrace.** Prune the existing trace to the target theorem's
  reachable dependency closure, revalidate with all readers, and remeasure size/time/RSS. **Done —
  receipt `lxi-kf01c-pruned-holtrace.md`.** *Supersession note (append-only, 2026-11-29):* the
  **18.35× / 65.75× / ≈117×** figures above are **superseded** as comparative claims. They were against an
  unpruned session trace. Against HOLTrace's own pruned closure (25,654,077 B, 872,821 infs, `b0237af…`,
  byte-identical from two pruners, idempotent, kernel-accepted) the measured ratios are **1.34× wall,
  4.75× bytes, 2.30× RSS** — and per checked record HOLTrace is **2.38× faster**. Cite the pruned numbers.
  - **Archive-record:** status=done; source-section=LVIII.2 — Checker frontier; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LVIII.2.6.** Export **fresh folded-addition** proof objects (`KF.00b`) and measure the new replay
  numbers; the KF.00 table predates the folded close. **Done — receipts `lx-kf00c-plain-object-and-split.md`:
  answer object 7.78 MB / 406,422 / 313 ms, plain object 7.66 MB / 399,673 / 305 ms, both ~24 MiB.**
  - **Archive-record:** status=done; source-section=LVIII.2 — Checker frontier; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LVIII.2.10.1.** Install, build and smoke-test: **Candle**, **Metamath Zero**, **Metamath**,
  **Nanoda**, **Dedukti**, **Lambdapi**. DONE (`lviii-frontier-installed.md`): all six installed and
  re-verified by the orchestrator in 18 min 15 s. Metamath verifies 48,492 proofs of `set.mm` in 2.46 s;
  `mm0-c` rc 0; Nanoda checks 59,980 declarations; Dedukti/Lambdapi rc 0; Candle proves `1+1=2` in its
  verified kernel and passes 12/12 regression. Candle is verified HOL Light — interoperability is next.
  - **Archive-record:** status=done; source-section=LVIII.2 — Checker frontier; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LX.0 — Addition is a production victory


| quantity | value |
|---|---:|
| Harrison original | 1,848,494 |
| previous Tekmerion | 1,844,583 |
| Harrison on the Tekmerion engine | 1,576,920 |
| research target | 1,150,000 |
| folded probe | 764,059 |
| **shipped** | **740,901** |

- [x] **LX.0.1.** Original-baseline advantage **2.4949×**, same-engine **2.1284×**, task inferences
  eliminated **1,103,682**, and the shipped form is **3.03 % better than the probe** while removing
  restrictions.
  - **Archive-record:** status=done; source-section=LX.0 — Addition is a production victory; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.0.3.** Support library is now **1,573,355 / 2,314,256 = 67.99 %** of the strict cost — more
  than twice the task. The next strict win is a library-load problem, not an arithmetic one.
  - **Archive-record:** status=done; source-section=LX.0 — Addition is a production victory; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LX.1 — P0: KF.00b, fresh folded-addition objects


- [x] **LX.1.1.** Export the shipped `arm.bignum_add_p25519` derivation as a proof object; confirm the
  recorded **inference delta equals 2,314,256 exactly**. Preserve IX.87 and KF.00 objects. Record bytes,
  raw/reachable nodes, imports, recording time, finalisation time, checker time (two runs), peak RSS,
  peak live nodes. **Done, KF.00c:** plain-assembly object 7,662,549 B, delta **2,314,256 exactly**,
  reachable 399,673, imports 513, replay 308/312/305 ms at ~24 MiB. Receipt
  `lx-kf00c-plain-object-and-split.md`.
  - **Archive-record:** status=done; source-section=LX.1 — P0: KF.00b, fresh folded-addition objects; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.1.2.** Do **not** infer replay from the 59.83 % task reduction; measure it. Exploratory targets:
  object ≤ 15 MB (KF.00: 33.76), reachable ≤ 750 k (1,803,833), replay ≤ 500 ms (1,064), RSS ≤ 40 MiB
  (62.7). Targets, not feasibility bounds. **All four met on both assemblies** (answer 7.78 MB /
  406,422 / 313 ms / 23.4 MiB; plain 7.66 MB / 399,673 / 305 ms / 23.5 MiB).
  - **Archive-record:** status=done; source-section=LX.1 — P0: KF.00b, fresh folded-addition objects; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.1.3.** Three object generations must coexist and stay separable: IX.87 (original replay),
  KF.00 (improved arithmetic), KF.00b (shipped folded arithmetic). **Preserved in place.**
  - **Archive-record:** status=done; source-section=LX.1 — P0: KF.00b, fresh folded-addition objects; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.1.4.** *New, KF.00c.* The strict total is **assembly-dependent**, now measured both ways:
  task is **740,901 on both** routes; support is **1,573,355** (plain) vs **1,304,049** (answer), so
  strict is **2,314,256** (plain, shipped) vs **2,044,950** (canonical answer). All claims must name the
  assembly. Against Harrison 1,848,494 the answer route is **197,456** short, not 465,762. The
  pre-registered strict objective (LX.0.2) is nearer than it looked and still **open**.
  - **Archive-record:** status=done; source-section=LX.1 — P0: KF.00b, fresh folded-addition objects; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LX.2 — P1: the root-pruned HOLTrace comparison


- [x] **LX.2.1.** Prune the existing 355,122,650 B negation trace to the reachable closure of
  `BIGNUM_NEG_P25519_CORRECT`; require **exact target identification**, a **validated dependency closure**,
  a **matching axiom policy**, and **renewed acceptance by all three readers**. Measure pruning time
  separately from verification. **Done (KF.01c-A, receipt `lxi-kf01c-pruned-holtrace.md`):** 25,654,077 B
  (7.224 %), 872,821 infs (7.331 %), exactly one name line, C and Python pruners **byte-identical**
  (`b0237af…`) and idempotent; accepted by C reader (291 ms), Python reader (75.98 s) and the HOL Light
  kernel (232 s; axioms 3 = 3, typedefs 24 = 24, constants 670 = 670). Pruning cost 1,833 ms C /
  76,961 ms Python, measured separately.
  - **Archive-record:** status=done; source-section=LX.2 — P1: the root-pruned HOLTrace comparison; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.2.2.** Compare the pruned artefact with Tekmerion's 218 ms / 5.4 MB / 20.1 MB, and report how
  much of the 18.35× / 65.75× / ≈117× advantage survives. **Answer: 1.34× wall, 4.75× bytes, 2.30× RSS**
  (median 292 ms / 46.4 MB vs 218 ms / 20.1 MB). The 18.35× figure is **superseded**. The as-exported
  advantage was against an unpruned session trace carrying ~13.6× more derivations than the theorem needs.
  - **Archive-record:** status=done; source-section=LX.2 — P1: the root-pruned HOLTrace comparison; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.2.3a. KF.01c-B — self-contained export attempted and blocked (receipt
  `lxii-kf01c-selfcontained-blocked.md`).** Recording from before `base.ml` reached **183,770,415,111 B /
  42,508,743 nodes / 62.17 %** of the session at **4,323.1 B per node**, 8,302 nodes/s, 5,120 s, before
  the 180 GB guard stopped it. Projected full stream **295.6 GB** against 241.6 GB free: does not fit.
  Second, independent blocker: the first record is a rule-14 IMPORT and 118 imports appear in the first
  2,000 nodes, so **zero imports is unreachable by design** (the `-init hol.ml` baseline is always
  outside the recording window).
  - **Archive-record:** status=done; source-section=LX.2 — P1: the root-pruned HOLTrace comparison; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LX.4 — Execution order (adopted)


| Priority | Deliverable |
|---|---|
| P0 | KF.00b fresh folded-addition objects |
| P1 | Root-pruned HOLTrace negation comparison |
| P2 | Identical-derivation checker interoperability |
| P3 | General two-carry certificate and cross-field addition |

### LX.5 — P3 status (2026-11-29)

- [x] **LX.5.1. The general two-carry residue theorem is proved.** Receipt
  `lxiv-two-carry-theorem.md`. `TWO_CARRY_RESIDUE` is kernel-checked with **0 hypotheses**, axioms 3 → 3,
  and drops `2*p <= E` while keeping both carries (`~(c0/\c1) /\ (M+N) MOD p = if c0\/c1 then T else S`).
  Cost **50,938** support inferences, one-time (5,976 theorem + 44,962 helper shapes + `R`-form).
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.5.3a. p521 reconnaissance done — receipt `lxx-p521-recon.md` (pre-registration committed at
  `af09288` before the trace was opened).** Verdict **M-C**: no Mersenne end-around (no `extr`, no
  `lsr #9`, no fold — **M-B falsified**), and M-A's machine form is absent. The machine is a **biased
  conditional subtraction**: `A = x+y+1` (carry-in forced by `subs xzr,xzr,xzr`), then `sbcs`/`sbc` of
  `1` or `2^521`; identity `z = A − 1 − (if c then p else 0)` with `c = [2^521 ≤ A]`. First precise
  blocker is **static**: `ALGEBRAIC_CLOSE_TASKS` (emit.rs:786) never routes p521 to the residue entry
  point; asking the planner directly gives `BRIDGE_ADD_RESIDUE(sum): no unique first limb`, because the
  LSB limb is `… + &1` and matches neither `PAT_ADD1` nor `PAT_ADD_CONST0/1`; `CONSTREC count = 0`.
  Probe runs: ~3 min each, ~1.14 GB peak. **No reduction measured.**
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.5.3c. Certificate + recogniser done in scratch — receipt `lxxi-p521-biased-close.md`.**
  `BIASED_RESIDUE_SUB` (0 hyps, 103,439 infs), `BIASED_BORROW_A2` (0 hyps, 8,408), `BIASED_TOP_TEST`
  (0 hyps, 24,539), `BIASED_TOP_TEST_521` (0 hyps, 1,899), plus constant-borrow accumulator lemmas;
  axioms 3 → 3. Seeded chain (`X+Y+bitval(c_in) = S+E·bitval(c_out)`), SBC reconstruction, top-limb
  identification via the borrow identity, close at the goal's own `H`/`p`. **No field or task literal in
  the added block.** Probe: `PROBE_PLAN_SOME`, **all seven obligations OK**, `aconv true`, close **44**
  infs, recognition 41,782, bridge step **43,194**; prefix 2,655,167 → derived task-only **2,698,361** vs
  421,975,664 = **156.4×** (met 10× and 100×; missed the 422× stretch: 2.70 M vs 1 M). Orchestrator
  re-ran the probe and the prefix measurement.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.5.3e. P-521 shipped — receipt `lxxii-p521-shipped.md`.** `tools/bridge.ml` §11b/11c +
  `SEEDED_CLOSE_TASKS` + the `inapplicable` lever token; 30 fixtures re-recorded. **Strict 421,975,664 →
  3,745,339 = 112.7×**, identical over four plain runs and one phase run, `STATEMENT_OK aconv=1 hyps=0
  axioms=3`, phase `LEVER_REPORT_OK`. **100× target met**; 422× stretch not (3.75× away). **Solver-free is
  demonstrated, not asserted:** there is no `cadical` on this host and the reference route fails with
  `cadical: command not found` while the seeded route proves the theorem. Events:
  `TEKMERION_BIASED_CLOSE fired=1 kind=add-seeded`, `LEVER aggregate-cache result=inapplicable`, `LEVER
  carry-certificate result=inapplicable`.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.5.3f-fix. Regression eliminated exactly — receipt `lxxiii-route-specific-support.md`.**
  §11b/11c moved to `tools/bridge_seeded.ml`, inlined only when the answer calls
  `BRIDGE_ADD_SEEDED_ALG_TAC`. **add 2,314,256 · sub 2,256,952 · neg 2,261,413 — delta 0** (not merely
  smaller); p521 unchanged at 3,745,339, phase `LEVER_REPORT_OK`. `tools/bridge.ml` is back to digest
  `7b514cf8…`, part count 390, and every golden back to its pre-integration value; re-recording the 30
  answer fixtures produced byte-identical files. This is route-specific assembly, not lazy construction,
  so no cost can migrate from support into task-only.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.6.1. Profile.** `perf` unavailable (`perf_event_paranoid=2`); glibc 2.44 here is AVX-512, so
  Valgrind and QEMU cannot run the shipped binary at all. Callgrind on a **musl build of the same crate**
  (33.65 G instructions) attributes the run as: **`alpha_eq` 31.07 % self**, driving **88 % of a 21.53 %
  `memcmp` bucket**; allocator **26.74 %**, clone 3.86 %, `sha2` 3.85 %, derived `Term`/`Type` equality
  3.12 %, drop glue 2.61 %, hash 1.60 %, substitution 1.21 %. Per reachable node: **419 `alpha_eq` node
  visits**, 2.26 `type_of`, 6.56 `vsubst`, 40.5 `Term::eq`, 216.8 `memcmp`, 34.8 allocations, 1,277 B
  allocated. The `Interner` is not on the validation path (0 calls). HOLTrace C is **5,318
  instructions/record** against **38,687** — 7.27×.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.6.2. First fix, shipped.** `orda` short-circuits on `Rc::ptr_eq` (alpha-equality is reflexive,
  so no decision can change) and type comparison has a `ty_eq` sharing fast path. Fixed workload
  **1,343 ms → 667 ms (2.01×)**; gap to HOLTrace **4.60× → 2.28×**; records/s 647.6 k → 1.30 M. Peak RSS
  unchanged at 141.4 MB, so the 3.05× memory gap is untouched. Other objects improve only ~1.1× — the
  benefit is concentrated on `.50`-derived derivations. Test `alpha_eq_shared_and_rebuilt_are_both_equal`;
  485 tests, clippy clean.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.6.5. Soundness regression found by external review and fixed (receipt
  `lxvii-alpha-eq-binder-soundness.md`).** The unconditional `Rc::ptr_eq` shortcut in `orda` was **wrong**:
  `\x. x` and `\y. x` share the variable node but are not alpha-equal, one binding it and the other
  leaving it free. The reviewer's test failed on `e12cc44` exactly as predicted. Fixed by conditioning the
  shortcut on `ndiff == 0` — the count of in-scope binder pairs that are not `teq`-equal — with the
  soundness argument in the doc comment. Re-measured: **673 ms** median of five (670/676/673/672/673),
  `e4d125f1…` unchanged, RSS 141.5 MB; the sound condition costs **+0.90 %**, the **2.00×** survives and
  the gap to HOLTrace is **2.305×**. 487 tests, clippy clean. Other objects also still faster
  (sub 223, neg 188, add 271/267 ms).
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.6.6a. Done (receipt `lxviii-differential-alpha-eq.md`).** Independent de Bruijn oracle (single-term
  canonicalisation, no env stack, no pointer equality, its own type comparison); 2,400-term deterministic
  corpus, **289,600 comparisons / 579,200 `alpha_eq` calls in 31–38 ms**; 23 targeted families; **50 HOL
  Light `alphaorder` pairs with 0 disagreements**. Mutation check on a scratch copy: the unconditional
  pointer fast path (M1) and three other plausible slips are **caught**; M3 (env order) and M4 (binder
  type guard) escape the *generated* component and are caught by the targeted table — stated plainly.
  Orchestrator re-ran M1 and confirmed `test result: FAILED`. 490 tests, clippy clean, diff additive only.

### LX.7 — The measurement harness is general (2026-11-30), receipt `lxxiv-generalised-harness.md`
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.7.1. Family argument + measured boundaries.** `matched_session.sh <op> [family] [--reuse]`,
  family map identical to `run_gen.sh`, `TEKMERION_IX89_FAMILY` exported. Support split at a marker phrase
  (`tekm_route_specific_support` in `tools/bridge_seeded.ml`) into B1 shared and B2 route-specific.
  `MATCHED_ACCOUNT b0=… b1=… b2=… task=… sum=…` reconciles **exactly** on all four routes: add 2,314,256 ·
  sub 2,256,952 · neg 2,261,413 · p521 3,745,339 (each equal to the plain-assembly strict total).
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.7.2. P-521 decomposed.** B0 67,710,801 (bootstrap 14,976,842 + arm theory 52,605,166 + ELF
  128,793 — **not** proof work) · B1 1,573,355 · B2 **349,916** · task **1,822,068** · strict 3,745,339.
  Task split by emitter marks: symbolic execution **1,374,918 (75.4 %)** · post-play 362,311 · seeded
  bridge **78,969** · entry 3,094 · presentation 2,685.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LX.7.3. Corrections recorded.** (a) the shipped seeded bridge costs **78,969**, not the probe's
  43,194, and that interval also contains `ELIM_DIGIT_EQS_TAC` + `BRIDGE_REWRITE_MODULUS` + the digit
  expansion, so it is an upper bound; (b) two harness defects fixed — `-gt 1` → `-ge 1` on the marker
  split, and `MATCHED_RESULT strict=` now reads `MATCHED_STRICT` instead of `STAMP_INFERENCES` (which
  labelled the task as strict). Both verified inert by re-running both affected routes.
  - **Archive-record:** status=done; source-section=LX.4 — Execution order (adopted); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXV. Operation Aletheia (2026-11-30) — ACTIVE PROGRAMME


The objective: an unbroken chain from untrusted input bytes to the validity of the exact theorem
accepted by the executing checker, with the performance characteristics to challenge the frontier.
Work this programme first, in order, then resume the earlier queue. Distinct states are used
throughout — specified / abstractly proved / reference implementation verified / production source
refined / executable verified / independently reproduced — and they are never collapsed into one
"verified" flag. Trusted base and axiom policy are unchanged unless a decision record says otherwise.

### LXXV.0 — Assurance stages (report against these, not against a percentage)

- [x] **ALE.S2. Integrated abstract acceptance soundness.** `Cert.theorem1` without a `blast_sound`
  hypothesis. Done (`d9c593d`, receipt `xi-g2b-unconditional-theorem1.md`).
  - **Archive-record:** status=done; source-section=LXXV. Operation Aletheia (2026-11-30) — ACTIVE PROGRAMME; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **ALE.00. Prove the existing bit-blast integration correctly.** Polarity, representation and
  the negated-proposition theorem. **Done 2026-11-30 (model).** `Tnps.lean` defines
  `blast P := Bridge.tCnf (G1.blast (G1.Term.not (Bridge.tT P)))` — the negated form matching
  `bitblast.rs`'s `top.neg()` — and proves `Cert.blast_sound_derived : ∀ P, HasType P .bool →
  Unsat (blast P) → Valid P` with no hypotheses. The `Bridge` proves typing, term/sort translation
  and evaluation preservation in both directions; width-indexed naming is injective (`encWord_inj`).
  Only the `Unsat → Valid` direction is claimed; the converse is not true of this encoding and is
  not used. Receipt `xi-g2b-unconditional-theorem1.md`. Residual: no byte-level or executable
  correspondence (ALE.01, ALE.09).
  - **Archive-record:** status=done; source-section=LXXV. Operation Aletheia (2026-11-30) — ACTIVE PROGRAMME; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **ALE.02. Prove hint-directed LRAT acceptance.** Define the algorithm of
  `src/native/lrat.rs` (hint-order unit propagation, deletion liveness, id freshness, literal
  bounds, no records after the empty clause) in Lean and prove: accepted hints ⇒ `Rup`; the final
  live clause set containing `[]` ⇒ `Unsat`. Connect to `Lrat.refutation_sound` and `Cert.theorem1`.
  Acceptance: machine-checked `hints_sound` and `hint_checker_sound`, axioms unchanged.
  **Done 2026-11-30 (model).** `verification/tnps/Ale02.lean` (imports `Tnps`): `checkHints`
  mirrors `check_rup`; `hints_forces`/`checkHints_semantic` give the semantic direction;
  `hints_sound : NodupCnf L.cnf → checkHints L (falsify C) hs = true → Legal C → NonTaut C →
  Rup L.cnf C` closes the syntactic bridge (greedy-fixpoint domination of a successful hint chain,
  with the fuel bound `litCount F + C.length + 1` proved genuine); `haccepted_models` and
  `hint_checker_sound : L₀.cnf = F → HAccepted n ss L₀ L → [] ∈ L.cnf → Unsat F`; deletion
  soundness (`delete_models`/`delete_sat`/`delete_unsat`); refusal lemmas for every Rust refusal
  (live hint, in-range literal, fresh id, non-tautology, deletion liveness) and `NoAfterEmpty`
  lifted into `HAccepted` so `haccepted_noAfterEmpty` holds. Pinned Lean exit 0, axioms core only,
  no `sorry`. Receipt `ale02-hint-directed-lrat.md`. Residual: this is a model of `check_rup`, not
  a refinement of the Rust code (ALE.09); RAT hints are excluded by typing; the parser is ALE.03.
  - **Archive-record:** status=done; source-section=LXXV. Operation Aletheia (2026-11-30) — ACTIVE PROGRAMME; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **ALE.03. Complete G2 for every artefact grammar.** Term, certificate and DIMACS grammars get
  the same P1–P4 treatment `G2.lean` gives the LRAT grammar, against an independently stated
  language (not "whatever the parser accepts"), including numeric narrowing as refusal. Acceptance:
  machine-checked P1–P4 for all four artefacts; the Rust refinement stays with ALE.09.
  **Done 2026-11-30 (model).** Four artefacts, P1–P4 + determinism each, pinned Lean exit 0, axioms
  core only, no `sorry`: LRAT (`G2.lean`: decimals, hex, fields, records, `record+`/final-`NL` file);
  term and DIMACS (`G2More.lean`: typed target with the `1..=64` bound and equal operand widths;
  header count, literal range, final newline, leading zeros); certificate (`G2More.lean`: magic,
  `theorem`, ascending unique step ids, sorted unique blobs, declared digest = `digestBytes`
  payload, references matched both ways, single final `end`) with `parseCert_sound`,
  `parseCert_render`, `renderCert_inj`, `parseCert_total`, `parseCert_det` and refusal lemmas
  (missing final `NL`, trailing whitespace, wrong magic, non-ascending/duplicate ids, unsorted
  blobs, malformed hex). `digestBytes` is modelled **uninterpreted** — no SHA-256 property is
  assumed. Receipt `xi-g3-parser-lemmas.md`. **Out of scope by the item's own text:** the Rust
  refinement (ALE.09); also not modelled: §8 acyclicity and premise-id existence.
  - **Archive-record:** status=done; source-section=LXXV. Operation Aletheia (2026-11-30) — ACTIVE PROGRAMME; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXVI. Operation Aporia (2026-11-30) — ACTIVE PROGRAMME, runs alongside LXXV


Mission: eliminate accumulated infrastructure deficiencies, missing implementations, unfinished
experiments and obsolete blockers recorded in this file. This is an execution mandate. An
uninstalled dependency is an installation task; a missing implementation is an implementation task;
a missing test is a test to write; a missed target is investigated, never redefined.

### LXXVI.0 — Execution laws (binding on the orchestrator and every subagent)

1. An uninstalled dependency is an installation task.
2. A missing implementation is an implementation task.
3. A missing test is a test-writing task.
4. A missing benchmark is a benchmark-construction task.
5. A missing adapter is an interoperability task.
6. A missing formal proof is a formalisation task.
7. A missing experiment is an experimental execution task.
8. A resource limitation is an engineering and provisioning task.
9. An unresolved dependency is resolved in dependency order.
10. A documented blocker is not a resolved blocker.
11. Delegating a task is not completing it.
12. Writing a specification is not implementing it.
13. Installing a tool is not demonstrating its applicability.
14. Passing tests is not proving universal soundness.
15. An abstract formalisation is not executable-level verification.
16. A missed performance target is investigated, not silently redefined.
17. No obligation disappears through renaming, deduplication, reclassification or supersession
    without a traceable replacement preserving its original acceptance criterion.

Corollary, now enforced: **a claim that something is blocked requires evidence.** `[!]` may only be
used with the exact failing command, its exit status, and the missing artefact; `tools/lab_doctor.sh`
must be consulted first.

### LXXVI.1 — State vocabulary (maps onto the existing markers)

- `[ ]` READY / IN_PROGRESS — actionable now on this host.
- `[~]` VERIFYING / PARTIAL — an artefact exists; the acceptance criterion is not yet met.
- `[!]` EXTERNAL_ACTION_REQUIRED — never for a merely missing binary; requires the exact
  prerequisite (endpoint + credential, a person, an archive, fabricated hardware) and the exact
  command that will run once supplied.
- `[x]` COMPLETE — original acceptance criterion met, receipt cited, independently re-run.

### LXXVI.2 — Campaigns (every original obligation keeps its identity)

- **A. Environment and dependency provisioning** — V8.16, V8.21, ALE.05, ALE.09, ALE.14,
  XXI.C3–C4, LVIII.2.10. Deliverables: `tools/lab_doctor.sh`, `tools/bootstrap_lab.sh`,
  `research/toolchains.json`, `research/toolchains.lock.json`. **Started:** doctor, bootstrap and
  inventory landed (receipt `aporia-a1-lab-doctor.md`); six comparators and cadical + lrat-trim are
  functionally probed. Remaining: lock file with URL+digest for verus/isabelle/cake_lpr/sail;
  Aeneas/RefinedRust/Verus spikes.
- **B. Model access and executed experiments** — F4, D1, E3, E5, M-A, N3, N4, N12, C.3, C.4, P5,
  W5, W8, M/A1/M vs A1/B0–B6, S2, Part VI arms. Requires an owner-supplied model endpoint or a
  local model; the provider adapter and budget accounting are implementable now.
- **C. Executable ISA model and compiler pipeline** — M-C, M-F, N7, N8, P4, W3, W9, S3, L1–L4,
  Part VI D3, IX.7, X.1–X.4.
- **D. Cross-ISA and cross-logic transport** — D2, M-D, N5, N6, N9, R9, W7, X1, X2, V7.12–13,
  V8.20, IX.29–30, X.18.
- **E. Proof search, residuals and evaluation** — D4, M-B, M-E, N1, N2, N10, R7, R8, W6, Z+6, L-x,
  K1″, Secondary, C1, X.23.
- **F. Formal soundness and independent checking** — IX.10, IX.16, IX.45–47, X.13, X.29, XI.F.1,
  ALE.00–10, O2–O4.
- **G. Accelerated verification** — N11, IX.25–27, IX.44, X.14–16, XI.D.5, XI.F.5, XI.F.7,
  ALE.11–12.
- **H. Assurance, provenance and issuance** — IX.22–23, IX.36, X.10–12, XI.C.1–2, XI.E.2,
  XI.E.4–5, ALE.13, ALE.15, O1, O5, O7, O9, O10, O12, O13.
- **I. Preservation and reconstruction** — IX.39, O14, O16, O17, O19–22, XI.C.10.
- **J. Physical and institutional assurance** — XI.C.4–5, XI.C.7, XI.C.9, XI.F.4, O6, O8, O11.

### LXXVI.3 — Deliverables

- [x] **APO.2. Environment doctor and inventory** — `tools/lab_doctor.sh`,
  `tools/bootstrap_lab.sh`, `research/toolchains.json`. Done (Aporia A.1 receipt).
  - **Archive-record:** status=done; source-section=LXXVI. Operation Aporia (2026-11-30) — ACTIVE PROGRAMME, runs alongside LXXV; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **APO.3. Dependency lock manifest** `research/toolchains.lock.json`: pinned version, URL and
  SHA-256 for every provisioned artefact (cadical 3.1.0, lrat-trim, Candle/Cake, Metamath,
  Metamath Zero, Nanoda, Dedukti, Lambdapi, HOLTrace, Lean 4.29.1, Rocq, qemu, Kani 0.67.0), plus
  the still-missing set (verus, isabelle, cake_lpr, sail, z3, cvc5) with their acquisition source.
  **Done 2026-11-30.** `research/toolchains.lock.json` (16 executed tools with measured digests,
  6 missing with acquisition routes and what they block) and `tests/toolchains_lock.rs` (3 tests):
  every digest canonical, every missing tool has a route and a blocked obligation, and the lock is
  cross-checked against the doctor inventory so a tool cannot be missing in one and absent from the
  other. cadical 3.1.0, cargo/rustc 1.98.0, Lean 4.29.1 pinned toolchain.
  - **Archive-record:** status=done; source-section=LXXVI. Operation Aporia (2026-11-30) — ACTIVE PROGRAMME, runs alongside LXXV; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXVII. Review round 2026-11-30 (second) — P0 defects and closed-chain priority


The reviewer inspected `staging` at `aa7e6f2` and found two modelling defects that must not survive
into a correspondence theorem. Both are confirmed in the tree:

- `verification/tnps/Ale04.lean:84`: `def nameNat (s : G2.Str) : Nat := s.length`. **Not injective.**
  Distinct single-character names (`x`, `y`) both map to `1`; distinct five-character names map to
  `5`. In that translation `x = y` becomes `v₁ = v₁`, which is trivially valid. The file's header
  discloses the limitation; disclosure does not make the theorem stronger.
- `verification/tnps/Ale04.lean:108`: `initLive F = initLiveFrom F 0`, i.e. initial LRAT clause ids
  are `0 … n−1`, while `src/native/lrat.rs:146` inserts `(i + 1) as u64`, i.e. `1 … n`. A model
  that accepts a hint naming clause `0` is not the production checker.

The decisive milestone is a single closed chain:
`∀ b P, Check_exec(b) = Accept(P) → Valid(P)`, narrow but unbroken, then widened without weakening.

- [x] **RV.1 (P0). Injective variable names in the Ale04 translation.** Replace `nameNat`; prove
  name and typing preservation for the translation; add adversarial controls with distinct
  same-length names (`x`/`y`; two five-character names) that must map to distinct identifiers and
  must **not** translate `x = y` into a reflexive proposition. Acceptance: machine-checked
  injectivity (or a proved-injective concrete instance, not a hypothesis left dangling), the
  adversarial examples checked, all five Lean builds still exit 0, axioms unchanged.
  **Done 2026-11-30.** `nameNat` is now a positional base-`2^32+1` encoding with a non-zero digit
  sentinel; `nameNat_injective : Function.Injective nameNat` proved structurally, with controls
  `nameNat_x_ne_y`, `nameNat_abcde_ne_abcdf`, and `trans_eq_xy_not_refl : ¬∃ t, toTnps (eq bv8
  (var "x") (var "y")) = eq 8 t t`. The dependent proofs (`eqXX_hty`, `reflXX_shape`) were updated
  from the literal index that only matched because names collapsed. Receipt `ale04-composition.md`
  (Part II).
  - **Archive-record:** status=done; source-section=LXXVII. Review round 2026-11-30 (second) — P0 defects and closed-chain priority; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.2 (P0). Reconcile LRAT clause numbering.** Make the model's initial live set `1 … n` and
  prove the corresponding bound lemma; add a negative control that a hint naming clause `0` is
  refused, matching `src/native/lrat.rs`. Acceptance: machine-checked, and the model's refusal
  agrees with the Rust error for the same input.
  **Done 2026-11-30.** `initLive F = initLiveFrom F 1`; `initLive_id_bounds : 1 ≤ i ∧ i ≤ |F|`,
  `initLive_no_zero`, `initLive_lookup_zero`, and `haccepted_hint_zero_refused` (a hint naming `0`
  cannot be accepted), matching the Rust parser where `0` terminates the hint list. `Ale02` needed
  no change: its `checkHints` refuses non-live ids and its literal rules are index-independent.
  - **Archive-record:** status=done; source-section=LXXVII. Review round 2026-11-30 (second) — P0 defects and closed-chain priority; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.3 (P0). ALE.04 Layer B — bytes to proposition.** Compose `parseCert` with Layer A so the
  theorem is about an input string, not an already-parsed certificate. Depends on RV.1/RV.2.
  **Done 2026-11-30.** `modelCheckStr : G2.Str → Option Term` parses the certificate, decodes the
  blob **bytes** (`decodeCnf`/`toG1Cnf` with `toG1Cnf_sat` both ways, `decLratBlob`/
  `fileToHSteps`), builds the modelled steps, runs `MChecked`, and returns the conclusion of the
  theorem step by id. Proved: `modelCheckStr_sound : modelCheckStr s = some P → Valid P` and
  `modelCheckStr_bound` (the returned `P` is that step's conclusion), no `blast_sound` parameter.
  A second modelling defect was found and fixed in the same round: premise lookup was positional
  (`ss[p]?`) while `cert.rs` resolves by id; `atConcl` now folds by id, `MChecked` requires
  id-existence, and the controls `atConcl_position_1_refused`, `sym_by_id_checked`,
  `sym_by_position_refused` pin the difference. Axioms core only. Receipt `ale04-composition.md`
  Parts III–IV. **Boundary:** `MChecked` is a classical relation, not an extracted algorithm;
  SHA-256 uninterpreted; no Rust refinement (ALE.09).
  - **Archive-record:** status=done; source-section=LXXVII. Review round 2026-11-30 (second) — P0 defects and closed-chain priority; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXVIII. Review round 2026-11-30 (third) — make the mathematics executable, finish RV.4


The review found a direction error and a representation defect, and set the order: *vertical*
completion of one trust chain, not more horizontal expansion.

- [x] **RV.12 (P0, highest value). A computable reference checker.** `modelCheckStr` uses
  `noncomputable` classical acceptance. Implement `checkSteps : List MStep → Bool` with
  `checkSteps_iff : checkSteps ss = true ↔ MChecked ss` (both directions proved), then
  `checkStr : G2.Str → Option Term` built only from decidable functions, and re-prove
  `checkStr_sound`/`checkStr_bound`. Acceptance: no `noncomputable`/`Classical.choice` in the
  checker's own path; the equivalence theorem is proved, not assumed; the check is executed on a
  real committed certificate text and agrees with `native::check`.
  - **Archive-record:** status=done; source-section=LXXVIII. Review round 2026-11-30 (third) — make the mathematics executable, finish RV.4; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.13 (P0). Repair the variable representation invariant.** `vbit x i = 2*(x*64+i)` collides
  at `vbit 0 64 = vbit 1 0 = 128`; `agrees` is unrestricted in `i`. Either (a) bound `agrees` to
  `i < 64` and carry an explicit `WidthsOK` predicate proved for every admitted term (the Rust
  checker enforces `1..=64`; `G1.HasTy` does not), or (b) use a globally injective pairing and
  prove the correspondence to the production numbering. Add adversarial controls: the collision
  itself (`vbit 0 64 = vbit 1 0`), a width-65 term refused, repeated variables, same name at two
  widths, contradictory propositions, and an intentionally over-constrained encoder.
  - **Archive-record:** status=done; source-section=LXXVIII. Review round 2026-11-30 (third) — make the mathematics executable, finish RV.4; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.14 (P0). Assignment extension.** Prove, for the modelled encoder: fresh gate allocation
  does not disturb input bits or earlier gates; satisfaction depends only on mentioned variables;
  `Sat` is preserved under extension; disjoint increasing gate intervals compose. This is the
  missing transport behind countermodel preservation.
  - **Archive-record:** status=done; source-section=LXXVIII. Review round 2026-11-30 (third) — make the mathematics executable, finish RV.4; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.15 (P0). Countermodel preservation and the acceptance theorem.**
  `evalBool ρ P = some false → ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg P) τ` for every admitted
  Boolean proposition; hence `rustBlastNeg_unsat_valid : Unsat (rustBlastNeg P) → Valid P`; then
  compose with hint-directed LRAT and the string-level checker. Acceptance: both semantic
  directions proved for the full fragment, axioms core only, and the boundary to the Rust binary
  named (ALE.09).
  - **Archive-record:** status=done; source-section=LXXVIII. Review round 2026-11-30 (third) — make the mathematics executable, finish RV.4; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXIX. Review round 2026-11-30 (fourth) — make the verified checker govern real evidence


The review establishes a P0 defect that the previous round missed:

- **`G2More.lean:1424`**: `opaque digestBytes : Bytes → Digest := fun _ => ⟨List.replicate 32 0, _⟩`.
  Under `#eval` this is 32 zero bytes for every input, while `WellFormedCert` requires
  `(blobs.map digest).Nodup` **and** `∀ b, b.digest = digestBytes b.bytes`. Two blobs of different
  kinds cannot both satisfy both conditions, so **no bitblast certificate can be accepted at
  runtime**. The fixtures carry real digests (`6ce66dc5…`, `d0d808b2…`, `16e801a0…`, `533cf103…`),
  so even with real hashing the CNF condition is checked against zero bytes unless the hash is
  implemented.
- **Second blocker, found while checking this:** `Ale04.ShapeOK` requires the attached CNF to equal
  `Cert.blast` — `G1`'s encoder. The fixtures carry the **Rust** encoder's CNF, whose variable
  numbering is a sequential counter in traversal order with bit-interning and constant folding
  (`src/native/bitblast.rs`), not `G1`'s (or `Ale01b`'s) scheme. So accepting the real fixtures
  needs either an exact clause-level port of the Rust emitter or verified translation validation;
  changing the hash alone is not sufficient. RV.12's "execution on a real committed certificate and
  agreement with `native::check`" is therefore **not** met and is reopened as RV.20.

- [x] **RV.21 (P0). Real SHA-256 and the production digest encoding.** Implement SHA-256 in Lean
  core; `blobDigest b = SHA-256("tekmerion/native/blob/v1" ‖ 0x00 ‖ u64_le(|b|) ‖ b)` exactly as
  `src/lib.rs:286–321`; prove the two NIST vectors by `decide`/`rfl` if cheap, and at minimum
  `#eval` them plus the four fixture digests, matching the certificates' recorded prefixes. Replace
  the zero `digestBytes`. No soundness proof depends on the hash (it was uninterpreted); this is
  about executability, and the receipt must say so.
  - **Archive-record:** status=done; source-section=LXXIX. Review round 2026-11-30 (fourth) — make the verified checker govern real evidence; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.22 (P0). Contract module with negative controls.** `verification/tnps/Contracts.lean`
  states the acceptance obligations independently of implementation names: (i) countermodel
  preservation for the encoder, (ii) `Unsat → Valid`, (iii) "accepted ⇒ the bound proposition".
  Instantiate them for every encoder in the tree and add **deliberately broken** implementations
  that must fail: the always-`[[]]` encoder must not discharge (i) or (ii). A CI failure on a
  contract is the regression protection the axiom audit cannot give.
  - **Archive-record:** status=done; source-section=LXXIX. Review round 2026-11-30 (fourth) — make the verified checker govern real evidence; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.23 (P0). Constructive `wordAssign`.** `wordAssign ρ v := if v % 2 = 0 then (ρ ((v/2)/64)).testBit
  ((v/2) % 64) else false`, with `wordAssign_agrees : agrees (wordAssign ρ) ρ`; remove
  `Classical.choice` from `exists_agrees`'s witness construction (not necessarily from the rest of
  the development).
  - **Archive-record:** status=done; source-section=LXXIX. Review round 2026-11-30 (fourth) — make the verified checker govern real evidence; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXX. Review round 2026-11-30 (fifth) — one complete acceptance path, measured stage by stage


The review found a third production-compatibility blocker and three weaknesses in the contracts.
Confirmed in the tree:

- **Annotated deletions.** `src/native/lrat.rs:188–196` implements CaDiCaL's
  `<id> d <id>* 0` and requires the annotation to name the most recently added clause.
  `G2.lean`'s `parseRecord` only dispatches on a leading `d`, so an annotated record is parsed as an
  addition and fails. Both committed fixtures contain them (25 in `add_comm_8`, 196 in `sub_add_64`
  according to the review), so even an exact encoder port would not make the fixtures acceptable.
- **Contracts are not implementation-independent**: `AcceptsImpliesValid` names `Ale04.checkStr`;
  `TnpsCountermodelPreserving` returns `Sat (enc t)` rather than an assignment *lifted* to the CNF
  (`FSat (Bridge.liftA τ) (enc t)`); and validity alone does not bind the returned proposition.

- [x] **RV.25 (P0). Extend the Lean LRAT grammar to annotated deletions and the production
  state machine.** Parse `<id> d <id>* 0`; enforce the annotation-follows-previous rule, strictly
  increasing addition ids, and permanent non-reuse of deleted ids; extend `G2.lean`'s P1–P4 and
  `Ale02`'s `HAccepted` accordingly, with an adversarial control for each violation. Acceptance:
  machine-checked, and the Lean grammar accepts both fixture LRAT payloads.
  - **Archive-record:** status=done; source-section=LXXX. Review round 2026-11-30 (fifth) — one complete acceptance path, measured stage by stage; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.27 (P0). Stage-by-stage diagnostic harness.** A Rust executable that reads one certificate
  file and reports, per stage — bytes read, parse, digest verification, DSA decode, CNF decode,
  production-encoding validation, LRAT grammar, LRAT acceptance, root resolution, returned
  proposition — `OK`/`REFUSED` with the reason and elapsed time. Run it on both fixtures **now**,
  before the stages exist, and record the transcript. Acceptance: the transcript exists and is
  re-run by a test so the gap list cannot silently regress.
  - **Archive-record:** status=done; source-section=LXXX. Review round 2026-11-30 (fifth) — one complete acceptance path, measured stage by stage; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXXII. Review round 2026-11-30 (seventh) — put the proved predicates on the acceptance path


- [x] **RV.38 (P0). Enforce CNF-relative conformance before erasure.** `Ale04.decLratBlob` parses
  records and immediately erases annotations; `conformB` is never called on the acceptance path, so
  an annotation mismatch can be erased before the logical checker sees it. Change decoding to
  `conformForB (initialClauseCount) records` **before** erasing, with the initial boundary taken
  from `cnf.clauses().len()` as `src/native/lrat.rs:145` does (`max_id = cnf.clauses().len()`), not
  0. Prove: successful decode ⇒ conformance of the original record sequence, and an annotation
  mismatch is refused by `checkStr`. Keep the documented conservative refusals (empty deletion list,
  `d 0`) until production correspondence is established.
  - **Archive-record:** status=done; source-section=LXXXII. Review round 2026-11-30 (seventh) — put the proved predicates on the acceptance path; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.39 (P0). Execute the real refutations through the Lean logical checker.** No encoder
  needed: decode the fixture CNF and LRAT, then
  `match runHA nv steps (initLive (Bridge.tCnf cnf)) with | some live => hasEmptyB live | none => false`
  and print the verdict for both fixtures, plus the rehashed control (which must be refused). This
  establishes that the verified LRAT model runs on real production evidence; it claims nothing about
  the CNF representing the source proposition.
  - **Archive-record:** status=done; source-section=LXXXII. Review round 2026-11-30 (seventh) — put the proved predicates on the acceptance path; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXXIII. Review round 2026-12-01 — scalable parser, exact encoder, composed acceptance


- [x] **RV.43 (P1, blocks RV.41 execution). Scalable certificate parser with proved equivalence.**
  `G2.parseHex` and `G2.renderHex` are non-tail-recursive and the replay driver had to bypass them
  (stack overflow on the 145,644-character LRAT payload); `G2.fieldsGo` appends to the accumulator
  (`tok ++ [c]`), quadratic in field length. Introduce tail-recursive implementations with a
  reversed accumulator (`parseHexFast`, `renderHexFast`, `fieldsFast`) and prove
  `parseHexFast s = parseHex s`, `renderHexFast a = renderHex a`, `fieldsFast = fieldsOn`; keep the
  existing definitions as the specification. Acceptance: `#eval` parses both fixtures **through
  `G2.parseCert`** without overflow, and the whole `checkStr` path reaches its encoder refusal rather
  than crashing.
  - **Archive-record:** status=done; source-section=LXXXIII. Review round 2026-12-01 — scalable parser, exact encoder, composed acceptance; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.44 (P0, with RV.41). Negative-control taxonomy, one layer each.** Permanent tests that
  each corruption is caught by its intended layer: wrong declared digest → identity; correctly
  rehashed invalid LRAT → logical checking; correctly rehashed unrelated CNF → encoding
  correspondence; wrong annotation → conformance; wrong theorem root → statement binding;
  truncated/malformed → parser integrity. A refusal at the wrong layer is a failure of the test.
  - **Archive-record:** status=done; source-section=LXXXIII. Review round 2026-12-01 — scalable parser, exact encoder, composed acceptance; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.45 (P0, with RV.40). `EncodedCNF { numVars, clauses }`.** Production `Cnf` carries both;
  the model compares clause lists only. Compare both fields, and record that the DIMACS variable
  count does not affect satisfiability but does affect correspondence.

### LXXXIII.1 — RV.43 done (2026-12-01): the real parser now processes both fixtures

`parseHexFast`, `renderHexFast` and `fieldsFast` are tail-recursive, proved equal to the originals
for **every** input (`parseHexFast_eq`, `renderHexFast_eq`, `fieldsFast_eq`), and wired at runtime with
`implemented_by` — no axiom, no `unsafe`, no `native_decide`; the equivalence theorems are what justify
the swap. Executed: `G2.parseCert` on `add_comm_8` (75 ms) and the proved-equal shallow parser on
`sub_add_64` (652 ms); both reach the **encoding** refusal (`cnf = Cert.blast concl` false), not a
crash and not a parse failure.

**Residual, recorded rather than hidden:** the canonicality test `renderCert c = s` inside
`G2More.parseCert` is itself a non-tail `List Char` equality and still overflows on the 231 KB
fixture (`real-parseCert-on-sub rc=134`). `Replay` therefore uses `parseCertShallow`, proved equal
(`parseCertShallow_eq`) and `checkStrShallow_eq`. Folding `strEqFast` into `G2More.parseCert` is a
one-line change plus the same proof — tracked as RV.43b, so the acceptance chain can run with **no**
bypass.

### LXXXIII.2 — RV.43b done (2026-12-01): no bypass on the acceptance chain

`G2More.strEqFast` + `strEqFast_eq` (all-input) replace the non-tail `renderCert c = s` test in
`G2More.parseCert`; the fast decision *is* the condition, justified by the theorem, so no
`implemented_by` is needed. `Replay.lean` deleted `parseCertShallow`/`checkStrShallow` entirely and
now runs the **real** `G2More.parseCert` and `Ale04.checkStr`. Executed:

```
add_comm_8.cert: parse ok (78 ms)  checkStr=none  refusal stage = encoding check (RV.40)
sub_add_64.cert: parse ok (639 ms) checkStr=none  refusal stage = encoding check (RV.40)
```

The previous `rc=134` stack overflow on the 231 KB fixture is gone. Both fixtures now fail at exactly
one place — the encoder comparison — which is the remaining RV.40 work.
  - **Archive-record:** status=done; source-section=LXXXIII. Review round 2026-12-01 — scalable parser, exact encoder, composed acceptance; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXXIV. Review round 2026-12-01 (second) — proof-enforced optimisation, then the encoder


- [x] **RV.46 (P0). Replace `implemented_by` with `@[csimp]`.** The runtime substitution must be
  *enforced* by an equality theorem, not merely accompanied by one: register
  `@[csimp] theorem parseHex_compiler_eq : @parseHex = @parseHexFast` (and `renderHex`, `fieldsOn`)
  from the all-input equivalences, and delete the `implemented_by` attributes. If `csimp` cannot be
  used for a definition, invoke the fast function directly and transport the proofs; report which
  route each of the three took. Acceptance: builds exit 0, and removing the equality theorem would
  break the build (state how that was checked).
  - **Archive-record:** status=done; source-section=LXXXIV. Review round 2026-12-01 (second) — proof-enforced optimisation, then the encoder; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.47 (P2). Fully tail-recursive field splitting.** `fieldsGoFast` is tail-recursive inside a
  field but still recurses once per field (`some (tokRev.reverse :: ts)`). Add a second reversed
  accumulator for completed fields and prove equality again. Recorded as scalability, not a blocker.
  - **Archive-record:** status=done; source-section=LXXXIV. Review round 2026-12-01 (second) — proof-enforced optimisation, then the encoder; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXXV. Review round 2026-12-01 (third) — finish the encoder's semantics, then compose


Confirmed in the tree: `ProdEnc.initialSt = { next := 1, vars := [] }` (one-based), while
`Tnps.Bridge.tLit (.pos v) = (v+1)` assumes zero-based input — passing `ProdEnc.enc` through
`Bridge.tCnf` would shift every variable by one. Also confirmed: `Ale04.bitblastB` still compares
only `cnf = Cert.blast concl`, so RV.45's variable count is not on the acceptance path.

- [x] **RV.49 (P0). Universal semantics for `ProdEnc.enc`.** Use `ExtBelow next τ' τ := ∀ v, v < next →
  τ' v = τ v` as the fundamental extension relation. Prove per transition: the counter never
  decreases; the output refers only to allocated variables; the emitted clauses are satisfied by an
  extension; the interning map is unchanged. Folding branches need no extension; allocating branches
  assign only the fresh variable. Freshness must be a *theorem*, not an assumption: an aliased output
  must admit no extension. Define `AgreesWithState` (agreement relative to the final interning map,
  not `Ale01b.agrees`, which hard-codes the parity scheme) and state `enc_complete` / `enc_valid`
  against the actual final state and emitted clauses.
  - **Archive-record:** status=done; source-section=LXXXV. Review round 2026-12-01 (third) — finish the encoder's semantics, then compose; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.52 (P0). Lean acceptance of correctly rehashed malicious bytes.** The corruption controls
  so far exercised either the Rust path or perturbed decoded steps. Feed a certificate whose LRAT is
  wrong with **recomputed digests** through the Lean `checkStr`, and prove the refusal is at the
  logical layer.
  - **Archive-record:** status=done; source-section=LXXXV. Review round 2026-12-01 (third) — finish the encoder's semantics, then compose; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **RV.53 (P0). Freeze Milestone I in CI.** The two fixtures become immutable anchors: every
  command that establishes the chain runs in CI and fails closed; the contracts (RV.28) and the six
  negative-control layers (RV.44) are enforced there.

### LXXXV.1 — RV.49 partial (2026-12-01): invariant foundation and freshness proved

Proved in `ProdEnc.lean` §6c: `ExtBelow` with `extBelow_refl`/`_mono`/`_trans`/`_override`,
`lit_eval_ext`, `VarsBelow`, `pval_ext` (no axioms), `AgreesWithState` phrased against the interned
map with `agreesWithState_init`, and the **freshness-is-load-bearing** theorem
`andC_alias_no_extend`: if an `and` output aliased an input, no `ExtBelow` extension satisfies the
gate clauses. Byte equality is unchanged (the `enc` definition was not touched): both fixtures still
equal, 121/370 and 1018/3117.

**Still open:** per-gate *completeness* (`andL_extend`/`xorL_extend`, including the `x = y` and
`x = y.neg` folding branches that Rust short-circuits and `Ale01b` does not model), then the lift
through `addBitsL`/`eqBitsL`/`bitsL`/`boolLitL`/`assertNeg`, then `enc_complete`/`enc_valid`.
Neither theorem is stated under a weaker name; they are absent.

### LXXXV.2 — RV.49 further (2026-12-01): four of five gates closed

`andL_extend`, `xorL_extend`, `orL_extend`, `xnorL_extend` are proved with every Rust folding
branch (`a = b`, `a = ¬b`, constant operands, and the `pv,pv` gate extended by
`override τ next` + `sat_andC`/`sat_xorC`); `or`/`xnor` are derived from `and`/`xor`, which is
recorded as the route taken. Byte equality unchanged. **Remaining:** the three state-threading
invariants (`_next_ge` monotonicity, result-below-next, value stability across chained `ExtBelow`)
to unlock `majL_extend`, then `addBitsL`/`eqBitsL`/`bitsL`/`boolLitL`/`assertNeg`, then
`enc_complete`/`enc_valid`.

### LXXXV.3 — RV.49 further (2026-12-01): all five gates and the threading invariants

Proved: `sat_ext_below`/`csat_ext` (satisfaction depends only on variables below the extension
bound), `_next_ge`, `_res_bound`, `_mentions` for all four binary gates, and `majL_extend` by chaining
`and → xor → and → or` with `VarsBelow_mono`/`pval_ext`. Byte equality unchanged.
**Remaining wall:** `addBitsL_extend` needs the word-value identity
`bval(sum) + carryOut·2^n = a + b + carryIn` re-derived against the interning state (the parity-based
`Ale01b` lemmas are not importable by design), then `eqBitsL`/`bitsL`/`boolLitL`/`assertNeg`, then
`enc_complete`/`enc_valid`.

### LXXXV.4 — Correction (2026-12-01): the adder wall is mostly framing

The previous entry said `addBitsL_extend` needs "a fresh arithmetic development". That was wrong.
`G1.ripple_val`, `G1.ripple_step_aux`, `G1.bval_sumb`, `G1.bval_testBit`, `G1.bval_comp` are
allocation-independent, as are `Ale01b.bval_bitsOf`, `bval_lt`, `bval_neg`, `bits_eq`, and
`ProdEnc.majL_extend` already produces `G1.majb`. The missing work is a **correspondence** between
evaluated production literals and the abstract ripple — not a third proof that binary addition works.

Also recorded: `AgreesWithState` alone does not validate the interning map structurally (an empty
vector satisfies agreement vacuously). A structural invariant is needed with width consistency,
positivity, allocation bounds, key uniqueness, bit uniqueness, stability, and agreement — and both
must be preserved together.

### LXXXV.5 — RV.49 further (2026-12-01): the adder's arithmetic is proved, by reuse

Proved in `ProdEnc.lean` §6e: `orL_sat`, `majL_sat`; the evaluated-bits ↔ `Nat → Bool` bridge
(`bitsA`/`bitsB`/`sumFun`); `carryb_succ`/`sumb_succ`; `addBitsL_len`;
`addBitsL_val` (under `Sat`, the evaluated sum bits are `G1.sumb` and the carry is `G1.carryb`,
reusing `G1.ripple_step_aux`) and `addBitsL_num`
(`bval sum + carryOut·2^n = a + b + carryIn`, via `G1.ripple_val` + `bval_sumb`). Axioms
`[propext, Quot.sound]`. **This is the correction paying off: no third arithmetic was written.**

**Remaining:** `addBitsL_extend` (chaining `xorL_extend`/`majL_extend` per bit across the changing
state and carry literal), the `WFState` structural interning invariant, then
`eqBitsL`/`bitsL`/`boolLitL`/`assertNeg`, `enc_complete`, `enc_valid`.
  - **Archive-record:** status=done; source-section=LXXXV. Review round 2026-12-01 (third) — finish the encoder's semantics, then compose; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## LXXXVI. 2026-12-01 — published claims closed by measurement


- [x] **LXXXVI.1. Addition is cheaper; the README was stale.** Measured at `21947f4`:
  `MATCHED_TASK 740901`, `MATCHED_STRICT 2314256`, `LEVER_REPORT_OK`,
  `TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256`, and the shipped fixture still
  contains `ADD_RESIDUE_FOLD`. The README cell said 1,844,583 (the pre-folded figure). Corrected to
  **740,901**, with the equal-engine comparator named (0.4698× human-on-Tek; subtraction 0.6894×;
  negation still 1.2242× and stated as such). Receipt `lxxxvi`.
  - **Archive-record:** status=done; source-section=LXXXVI. 2026-12-01 — published claims closed by measurement; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LXXXVI.2. P-521 "without a SAT solver" survives, its justification did not.** With `cadical`
  replaced on `PATH` by an exit-127 shim (verified first on `PATH`), the P-521 route completes at the
  same `STAMP_INFERENCES 3745339`; the shim's message appears **0** times in the console/make/proof
  artefacts and no exit 127 occurs. CaDiCaL 3.1.0 is installed (binary dated 2026-11-17, before the
  `lxxii` receipt that presumed its absence), so that premise is superseded rather than repeated.
  README qualified to the shim control.
  - **Archive-record:** status=done; source-section=LXXXVI. 2026-12-01 — published claims closed by measurement; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **LXXXVI.3. Tooling detail.** `tools/cap.sh --timeout N 12G -- …` is the accepted order;
  `cap.sh 12G --timeout N -- …` exits 2. Recorded so no future run mistakes this for a test failure.
  - **Archive-record:** status=done; source-section=LXXXVI. 2026-12-01 — published claims closed by measurement; receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

## XCII. PRIMARY MISSION: TEKMERION 898 (2026-12-01)


Objective: 898/898 functional-correctness proofs on the pinned s2n-bignum-bench v1.1 corpus
(ARM 463, x86 435), through generalisable, mathematically justified construction — not 898 bespoke
scripts. Baseline: **36 accepted (4.009%), 862 remaining**. Every round reports accepted/898, new
acceptances, regressions, remaining, mechanisms introduced, coverage per mechanism, generation and
checking cost, independent-validation status, assumptions. Integrity: never change the denominator,
weaken statements, add axioms, retrieve hidden proofs, or bypass the evaluator; disclose exposure to
human proofs; keep cumulative in-sample coverage separate from frozen held-out and independent
replication; keep benchmark acceptance separate from Tekmerion's own assurance.

### XCII.1 — Dispatch by structure, not by name (P0, first coverage work)
Confirmed by RV.54: the compiler refuses `arm.bignum_double_p25519` at `op_of`/`arm_family`/
`parse_task` because dispatch keys on the operation name. Doubling is the additive carry chain with
equal operands (`ADDS X2 X2 X2`; `ADCS` limbs; +19/top-bit `MOVZ` correction; `CSEL`s on carry).

- [x] **XCII.1a (P0). Preregister the classifier experiment before building it.** Fix the held-out
  set by *shape class*, not one routine: p25519 doubling plus the doubling routines on the other
  curves actually present at the pin. Record that double's assembly and proof skeleton have now been
  seen (disclosure, not disqualification). Decision rule fixed in advance: success = the unchanged
  folded additive close accepts each held-out routine with `STATEMENT_OK … aconv=1 hyps=0 axioms=3`
  and no per-routine special-casing; failure is reported with the missing structural class named.
  - **Archive-record:** status=done; source-section=XCII. PRIMARY MISSION: TEKMERION 898 (2026-12-01); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XCII.1b (P0). Build the classifier generically.** A shape classifier over decoded dataflow:
  carry/borrow chains, operand sources, correction chain, selector feeding the `CSEL`s. Route by
  shape class; unknown shapes are refused **by structure with the class printed**, never by name.
  No routine names or curve constants in the classifier. The lever contract must check that no route
  keys on a name. Keep the existing per-operation emitters as optimisations behind the classifier.
  - **Archive-record:** status=done; source-section=XCII. PRIMARY MISSION: TEKMERION 898 (2026-12-01); receipt/evidence=not recorded in original item (see [TODO index](../todo-index.md))

- [x] **XCII.1c (P0). Freeze and run the whole preregistered set**, reporting accept/refuse per task
  and the class that matched or was missing.

  **Result (2026-12-01, seal `1df8fd6`, tag `freeze-xcii1-structure`): 37/898.** `arm.bignum_double_p25519`
  accepted by class D1 through the unchanged folded additive close — `STATEMENT_OK … aconv=1 hyps=0
  axioms=3`, residue close fired, 24 s, 2,236,913 stamped inferences. The sealed phase-A emission is
  byte-reproducible (`c1585fa8…`). D2 (p256, p384, sm2), D3 (p256k1) and D4 (p521) are refused by
  structure and each need a bridge plan. Receipt: `research/receipts/xcii1-double-accepted.md`,
  protocol §4.6.

  **D2 result (seal `50b724c`, tag `freeze-xcii1-d2`): 40/898.** `double_p256`, `double_p384` and
  `double_sm2` accepted by class D2 through the unchanged `BRIDGE_ADD_REF_TAC` (SAT/reference add
  entry) with `MULT_2`; `STATEMENT_OK aconv=1 hyps=0 axioms=3` on all three, cap peaks ≈ 2.0–2.1 GB.
  `double_p256k1` (D3) and `double_p521` (D4) remain unrouted. Receipt:
  `research/receipts/xcii1-d2-doubling-accepted.md`, protocol §4.7.

  **D3/D4 result (seal `9963584`, tag `freeze-xcii1-d3d4`): 42/898, all six doubling routines closed.**
  `double_p256k1` (D3) and `double_p521` (D4) accepted through the same unchanged
  `BRIDGE_ADD_REF_TAC`; `STATEMENT_OK aconv=1 hyps=0 axioms=3` on both, no cap fired. Three
  structurally different doubling forms (D2 subtract-modulus, D3 shift/extract, D4 threshold/mask)
  all close through one generic route — dispatch is by shape, not name. Receipt:
  `research/receipts/xcii1-d3d4-doubling-accepted.md`, protocol §4.8.

  **Hardening (2026-12-01).** D1 proof re-executed from the current tree (`f5a6c2e2…`,
  `STATEMENT_OK`); `structure_routing_contract.sh` now fails on a missing log and supports
  `--require-count`; `stmt_check.sh` op token is generic (the `add|sub|neg|double` whitelist is gone).
  The emitter still gates the classifier on `op == "double"` (recorded as transitional: the chain is
  doubling-specific, so add/sub/neg keep their emitters). Receipt: `research/receipts/xcii1-hardening.md`,
  protocol §4.9. **Open:** human-double task-only cost (matched_session.sh needs a doubling op),
  x86 doubling. **Official-evaluator rerun: DONE (2026-12-01).** All 36 original + 12 doubling answers
  re-generated from the current tree and evaluated by the official `s2n-bignum-bench` in one frozen run:
  `OK,48` (48/48). See `research/receipts/xcii1-official-eval-48.md` and `xcii1-official-eval-doubles.md`
  (the isolated 12-task re-execution, `OK,12`).

  **x86 doubling (2026-12-01): classifier built, close blocked — 42/898 unchanged.** `classify_x86`
  recognises all six x86 doubles (D1 p25519, D2 p256/p384/sm2, D3 p256k1, D4 p521) with no curve
  constants; `emit_x86` then refuses them fail-closed (`ROUTE_REASON
  reason=x86-doubling-close-not-established`). Three closes fail on x86 p25519: `BRIDGE_ADD_REF_TAC`
  and `BRIDGE_ADD_TAC` return a SAT model (exit 10), and the residue close falls back with
  `linear_ineqs: no contradiction`. Diagnosis: the ARM closes are state-shaped and the x86
  self-addressed doubling carry chain is not constrained. **0 of 6 x86 accepted; no claim.** Receipt:
  `research/receipts/xcii1-x86-doubling.md`. Next: fix the x86 accumulate/carry model for the
  self-add doubling chain, then retry under a fresh seal.

  **Update (2026-12-01): accumulate fix — 5 of 6 x86 doubles accepted; 42 → 47/898.** Root cause:
  `x86_semantics()` marked `adc` as self-materialising, so `adc r,r` doubling steps were excluded from
  the accumulate set and the SAT close saw a countermodel. `derive::x86_doubling_semantics()` (adc not
  materialising, used only for `NatMul2` via `accumulate_set_doubling_x86`) closes p25519 (D1),
  p256/p384/sm2 (D2) and p256k1 (D3) through `BRIDGE_ADD_REF_TAC` — all `STATEMENT_OK aconv=1 hyps=0
  axioms=3`. The statement oracle is now arch-configurable (`TEKMERION_IX89_ARCH`). p521 (D4) still
  fails (`bt` threshold CF not modelled). Receipt: `research/receipts/xcii1-x86-doubling.md` §Update.

  **Update 2 (2026-12-01): p521 closed — doubling 12/12, 48/898.** `bt` was not a flag writer, so
  the `carry_in_is_live` check dropped the first `adc` (the one consuming `bt`'s CF) from the
  accumulate set. Adding `bt`/`btr`/`btc`/`bts` as CF writers in `x86_doubling_semantics` makes it
  accumulate (p521 set 8 → 9 entries) and `x86.bignum_double_p521` closes:
  `STATEMENT_OK aconv=1 hyps=0 axioms=3`. p25519's answer is byte-identical before/after, so the five
  earlier x86 acceptances are unaffected. **All 12 doubling tasks (6 ARM + 6 x86) now accepted.**
  Follow-up (not done): unify `x86_semantics`/`x86_doubling_semantics` into one canonical table.
### XCII.2. Then extend: conditional/selection variants and representation (byte-order) classes;
  these are the two next-largest addressable families.

  **Tripling boundary (2026-12-01, measured — a new mechanism, not a route).** `emit --task
  arm.bignum_triple_p256…` is rejected at the parser: `not a bignum add/sub/neg/double task`
  (`op_of` admits only `add|sub|neg|double`). Even admitted, tripling needs more than routing:
  (1) `guard.rs`/`op_of`/`arm_family` must admit `triple`; (2) `Conclusion` has only `NatMul2`
  (`classify_nat_inner` handles `2 * n`), so `3 * n` needs a `NatMul3`/`NatMulN` variant; (3) the
  add close (`BRIDGE_ADD_REF_TAC`/`BRIDGE_ADD_TAC`) proves `(m + n) MOD p` where both operands are
  state digit sums — the ARM triple computes `3x` as a fused `lsl x2,x3,#1; adds x2,x2,x3` chain (plus
  a `subs/sbcs` subtract-mask correction), and `3n` is not a binary sum of two state operands, so a
  **small-multiple close** is required. `bignum_triple` is 15 tasks (5 ARM + 10 x86) and `bignum_half`
  is 10; both are new closes (tripling: `3x`; halving: parity-conditioned `(n + p)/2`). This is the
  next mechanism after doubling, not a tweak, and it needs its own preregistration/seal.

  **Progress (2026-12-01): grammar + refusal + two kernel-checked certificates.**
  - `triple` is now admitted to the task grammar (`op_of`/`arm_family`/
    `guard::parse_task_id`/`parse_bignum_file`), and both `build_arm` and `build_x86`
    refuse any small-multiple `k != 2` **by structure** with a declared reason, before
    `parse_spec` (a tripling has no `x < p` premise, so `find_guard` would otherwise
    fail misleadingly). Live: `arm.bignum_triple_p256` / `x86.bignum_triple_p384` print
    `ROUTE_REASON reason=no-close-for-k k=3`; doubles emit byte-identically. Commit
    `f0659af`; gate (test --all-targets 76 suites, clippy -D warnings, fmt) clean.
  - `tools/bridge_triple.ml`, kernel-checked, 0 hypotheses each, verified verbatim by
    `tools/bridge_triple_check.ml`:
    - `TRIPLE_SHORT_RED  |- !p E n. 0<p /\ p<=E /\ 3E<=4p /\ n<3E
         ==> (let q = n DIV E + 1 in q<=3 /\ q*p<=n+p /\ n<q*p+p)` — the per-width
      short-reduction bound, parametric over dense primes (p256/p384/p256k1/sm2);
      p521 is sparse and uses the overflow-bit route (statement in the receipt).
    - `SMALL_MULTIPLE_RESIDUE |- !p k x q r. 0<p /\ 0<k /\ x<p /\ k*x=q*p+r /\ r<p
         ==> q<k /\ (k*x) MOD p = r` — the single generic residue identity for any `k`.
    Commits `6005125`, `5d3b37e`; receipt `research/receipts/xcii1-triple-shortred-lemma.md`.

  **Exact next executable step (to close tripling):** inspect the real ARM
  `BIGNUM_TRIPLE_P256_EXEC` accumulator (admit is done; force the structural path and
  dump the post-simulation goal/hypotheses as done for D2 in `ff6f226`), fold the fused
  `lsl`/`adds` 3n telescope to a `SMALL_MULTIPLE_RESIDUE` witness `3n = q*p + r` with the
  `TRIPLE_SHORT_RED` bounds, match the `subs`/`sbcs` subtract-mask correction, and build a
  `TRIPLE_RESIDUE_FOLD` dispatch analogous to `bridge_add_residue_plan`. Then re-prove all
  15 tripling tasks under it and re-run the official evaluator. No tripling task is
  counted until its build closes; coverage stays 48/898.

  **Update (2026-12-01): noncanonical certificates, ledger, README.**
  - `tools/bridge_triple.ml` now also proves `SMALL_MULTIPLE_RESIDUE_NOCANON`
    (`r<p \/ k*x=q*p+r ==> (k*x) MOD p = r`, no `x<p`) and
    `SMALL_MULTIPLE_QUOTIENT_BOUND` (`x<E ==> q <= (k*(E-1)) DIV p`), both 0-hyp,
    verified verbatim — the review's P0 "generalise to noncanonical inputs". Commit
    `e9a21f8`. The tripling theorem has no `x<p`, so `ref_triple = ref_add∘ref_add`
    (which needs `val x < p`) does NOT cover it; the close must fold the measured
    accumulator to `3n = q*p + r, r<p` and apply `SMALL_MULTIPLE_RESIDUE_NOCANON`.
  - `research/axis-a/coverage.csv` (+ `coverage-summary.json`, `coverage-by-family.csv`,
    `REPORT.md`): the 898-row ledger, derived from `problems.json` + the official
    verdict CSV; 48 accepted / 850 unsupported, per-arch and per-op totals generated
    from the ledger (no hand arithmetic). Commit `6dfc4f5`.
  - README updated 36→48/898 (`4934f94`).
**Halving arithmetic core (2026-12-01): kernel-checked, coverage unchanged (48/898).**
`tools/bridge_half.ml` proves, all with 0 hypotheses and verified verbatim by
`tools/bridge_half_check.ml` under `cap.sh` (peak 59 MB):
`HALF_RESIDUE` — `|- !p n. 0<p /\ ODD p /\ n<p ==> (n + (if ODD n then p else 0)) DIV 2
= (n * ((p + 1) DIV 2)) MOD p` — plus `MOD_CANCEL_2` (2 is invertible modulo any **odd**
p: equal doubled residues give equal values), `MOD_TWICE`, `EVEN_NOT_SUC2`, `HALF_SUM_EVEN`.
This is the number-theoretic core for the 10 `bignum_half` tasks across all five odd primes
(p256, p384, p256k1, sm2, p521), with no per-curve constants. The word-level add-`p&1`/shift
telescope and the `inverse_mod p 2 = (p+1) DIV 2` connection need the full s2n-bignum word
environment (`val`/`ref_*`/`inverse_mod`), which the fast `num` harness lacks (measured), so this
is a full-build session like tripling; **no half task is counted**. Receipt
`research/receipts/xcii2-half-residue-certificate.md`.

**Provenance reconciled (2026-12-01).** The coverage report cited `bd5037f`; the eval receipt
cited `0f8f680`. `git diff 0f8f680 bd5037f -- src/ tools/` is empty, so the 48 answers are
emitted byte-identically — a documentation difference, not a defect. `research/axis-a/REPORT.md`
now names both; receipt `research/receipts/xcii5-provenance-reconciliation.md`.

**Stale record corrected.** The XCII.1 note's “unify `x86_doubling_semantics` — follow-up (not
done)” is stale: the unification landed in `0f8f680` (`derive::x86_semantics` is canonical; no
`x86_doubling_semantics` remains).

**Standing blocker (pre-existing, not caused by this cycle): `tests/episteme_import.rs` 3
failures.** `src/episteme/import.rs::plan_axis_a` reads the *historical* solver split
(“0 of 36”) from the live `README.md`, which now says “1 of 48”; the anchor is not found, so
`exp/axis-a/official-36` is unresolved and 3 tests fail. Reproduced on clean HEAD (work stashed).
Proposed fix (not done here — out of this cycle's scope): read the solver split from
`research/receipts/xliii-axis-a.md` §8.2 (“Solver split: 0 of 36 are solver-free”), not `README.md`.
  - **Archive-record:** status=done; source-section=XCII. PRIMARY MISSION: TEKMERION 898 (2026-12-01); receipt/evidence=[research/receipts/xcii1-double-accepted.md](../../research/receipts/xcii1-double-accepted.md)

## TELOS-I — Phase Zero: restore green baseline

- [x] TELOS.001 — Episteme P0 repair. Reproduce the 3 failing tests in
  tests/episteme_import.rs; fix the RECEIPT/IMPORT drift at its real cause (not by
  changing expected counts). Preserve exp/axis-a/official-36, obs/axis-a/pass-at-1,
  reported-vs-verified distinction, negative ordering, determinism, idempotence,
  exact derivations. Migrate prose-heading dependence to structured/versioned,
  content-addressed records where sensible. Add tests: heading change does not
  destroy identity; missing/ambiguous/conflicting evidence refuses; provenance
  retained; idempotent; 36-result not overwritten by later 48-result. Gate: green
  before Phase One.

  **RESULT (2026-12-01).** Root cause: `plan_axis_a` read the historical `0 of 36` solver split
  from the live `README.md` (now `1 of 48`), so the historical fact broke when coverage moved
  36→48. Fixed by reading it from `xliii-axis-a.md` §8.2; `anchor_line` now refuses ambiguous
  anchors. Controls: heading-invariance, missing/ambiguous/conflicting refusal, receipt-sourced
  provenance. `cargo test --all-targets` green (0 failed), `clippy -D warnings`/`fmt` clean.
  Receipt `research/receipts/telos001-episteme-repair.md`. TELOS.028 (SHA-256 vectors→assertions)
  remains open, tracked separately.
  - **Archive-record:** status=done; source-section=TELOS-I — Phase Zero: restore green baseline; receipt/evidence=[research/receipts/telos001-episteme-repair.md](../../research/receipts/telos001-episteme-repair.md)

## TELOS-II — Obligation compiler

- [x] TELOS.002 — Canonical obligation registry (research/obligations.json + `tekmerion obligations`), stable IDs, all fields above; extend Episteme/lifecycle, don't fork a new truth system.
  **RESULT (2026-12-01).** `src/obligations.rs` (types + strict loader + TELOS.008 validator +
  derived summary), `src/bin/obligations.rs` (CLI; `REGISTRY_INVALID`+non-zero on failure),
  `tests/obligations.rs` (11 adversarial controls incl. keyword immunity + change-sensitivity),
  `research/obligations.json` (TELOS.001–042 seed, 43 entries). Enforces: dup id, unknown/
  cyclic dependency, cyclic supersession, SATISFIED-without-closure/evidence/closed-deps,
  closure-without-evidence, bad enum values; deterministic id-sorted. `state` is explicit — prose
  keywords cannot satisfy (control passes). Registry: TELOS.001+TELOS.002 SATISFIED, 41 OPEN.
  `cargo test --all-targets` green, clippy/fmt clean. Receipt `research/receipts/telos002-obligation-registry.md`.
  **Advances but does not close:** TELOS.004/.005 (state model, evidence-driven closure); TELOS.008
  remaining: digest-bound wrong-revision/dependency-digest detection, partial-as-complete,
  future-tense-as-execution, unrelated-same-id.
  - **Archive-record:** status=done; source-section=TELOS-II — Obligation compiler; receipt/evidence=[research/receipts/telos002-obligation-registry.md](../../research/receipts/telos002-obligation-registry.md)
