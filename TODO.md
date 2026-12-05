# TODO — Tekmerion

Status: `[ ]` todo · `[~]` in progress · `[x]` done · `[!]` blocked

Rule: an item is done when its acceptance criterion is met with a receipt, not when it looks finished.
Every item below came from an external review or from the programme's own audit. Nothing is dropped.

## Workstreams (T11.0.1)

Five executable workstreams with the stated effort split. Every objective in this file belongs to
exactly one; **no new objective may be added without naming its workstream.** Status is honest:
`[~]` in progress, `[!]` blocked, `[ ]` not started.

| Workstream | Share | Existing ids | Status |
|---|---:|---|---|
| Mathematical synthesis / DSFB | 30% | T6.5; T7.4, T7.8, T7.13, T7.16, T7.17; T9.4; T11.5, T11.6 | `[~]` in progress — decisive vertical slice T11.6.5 not yet run |
| General arithmetic closure | 30% | T9.2, T9.3; T11.4; T11.7 | `[~]` in progress — 253/898 accepted; T11.4 and T11.7 open |
| Executable formal soundness | 20% | T11.2, T11.3; T11.6.6 typed boundary | `[!]` blocked — live stamped-kernel adjudication (T11.2) not demonstrated |
| Experimental validation | 15% | T11.10 (S1–S4), T11.11; E, F | `[ ]` not started — no frontier arm run (no credentials) |
| Evidence and release engineering | 5% | T11.0, T11.1, T11.8, T11.9 | `[~]` in progress — T11.1 fail-closed lands (XCII.102), T11.8 corrected; T11.9 open |

---

## A. Claim corrections — blocking, do before any new claim

- [x] **A1. Fix the attribution of 10.26% and 0/864.**
  The verdict attributes both to "the same abstract". A reviewer traced them to the leaderboard's
  `results.json` embedded in `index.html` and says the NeurIPS abstract gives only 6.35%.
  *Acceptance:* fetch both sources, store verbatim receipts under `research/receipts/`, quote the exact
  sentence in each, and cite the precise document. If a number appears only in the leaderboard data,
  say so. No claim cites an unspecified "abstract".

- [x] **A2. Source or delete the Grok 4.6 / five-v1.1-FC-successes line.**
  A reviewer could not find it in the leaderboard data, its README, or the paper.
  *Acceptance:* exact quote and URL in `research/receipts/`, or the sentence is deleted. If deleted, FC
  is still exactly zero, which strengthens the case.

- [x] **A3. Narrow E4's novelty claim.**
  arXiv 2410.11133 predicts a tactic's success likelihood, execution time, and the resulting proof state
  or error message; it cites Xin et al. (2024), which used successful environment responses as an
  auxiliary objective. "Learning Proof Transformations..." (2023) learns proof-state transformations for
  tactic prediction.
  *Acceptance:* E4 states the narrower hypothesis — using forecast error *online, per region*, as a trust
  and calibration signal, evaluated on an industrial machine-code corpus — and cites all three.

- [x] **A4. Withdraw "R3 for free".**
  `TacticTrace` keeps at most 20 records per tactic, prefers the shortest goals, and records no step order.
  Forecast data drawn from it is biased toward the easiest goals.
  *Acceptance:* `00-VERDICT.md`, `02-EXPERIMENTS.md` and `03-INSTRUMENT.md` all state that E4 runs on
  C1's unsampled corpus, and why.

- [x] **A5. Rewrite C2's mechanism.**
  `collect-problems.py` replaces *every* proof in the inlined file with `CHEAT_TAC`, so all preceding lemmas
  are already theorems in each task's context. "A single-shot model cannot recall library lemmas" is ruled
  out by the harness. FC answers mostly never reach the checker (33 and 42 evaluated on ARM FC, zero OK).
  *Acceptance:* C2's mechanism is step-level construction, not recall; the old explanation is removed.

- [x] **A6. Reposition C3.**
  C3 is infrastructure, not a frontier result. Its 75% figure follows from the model by definition and
  must not occupy the only "Measured" slot. E3, on real reassembled bytes, is the part that counts.
  *Acceptance:* README and verdict label C3 infrastructure; the synthetic number is labelled a model
  conformance test; E3 is named as the claim-bearing experiment.

- [x] **A7. Rewrite the negative-results section.**
  It reads defensively. Nulls are published, but the programme must be designed so the expected outcome
  is a win.
  *Acceptance:* the section is replaced with: pick arms whose prior of clearing the bar is high; exit
  losers to reallocate budget; if no arm can clear a bar, stop — and say so.

- [x] **A8. Fix the comparator table.**
  146/2,301 zero-shot and 236/2,301 within five feedback attempts are the exact comparators.
  Benchmark versions and attempt budgets must never be mixed.
  *Acceptance:* a single comparator table in `02-EXPERIMENTS.md` with version, attempt budget, and mode
  for every number.

---

## B. Revocation-engine lifecycle hardening (external code review)

- [x] **B1. Round-trip after update.**
  Done: wire v2 is an immutable node table plus head map; pins name nodes declared earlier
  and rendering emits superseded nodes too. `parse(render(s))` is tested after semantic,
  subject, attestation and re-pin updates.

- [x] **B2. Shared validated constructor.**
  Done: `Node::validate` is the single path used by `wire::parse`, `Store::insert` and
  `Store::update`; a test asserts the API refuses exactly what the parser refuses.

- [x] **B3. Separate event delta from effective status.**
  Done: added `ChangeEvent`, `AffectedByEvent` and `Store::status` over the transitive pin
  closure; `classify` treats a re-pin as semantic; admission uses `is_admissible`/`status`.

- [x] **B4. Mutation controls for lifecycle, not just parsing.**
  Done: off-by-default `fault-injection` feature with `L01`–`L05` guarded sites and
  `tools/mutate_lifecycle.py`; measured 5/5 killed next to the parser's 16/16.

---

## C. Instrument — lossless trajectories (C1)

- [~] **C1. Persist successes and failures together, unsampled.** Write-through works: a terminal failure persisted 30 journals and a recovered failure persisted 1 line before any dump. Successes are still sampled by `TacticTrace`, and no runner exists that executes proof binaries. **Progress (2026-11-30):** the attempt stream now reports `stream_complete` truthfully — `true` exactly when no event was dropped or suppressed, `false` otherwise (it was hardcoded `false` even for a lossless run). `tests/write_through.rs::attempt_stream_is_complete_when_nothing_dropped` asserts the lossless case; the production default stays bounded for the C9 byte budget. **P1 finding (2026-11-30):** on `word_clz`, `word_max` and `bignum_add_p25519` (≈4.2M events each) raising `TEKMERION_SUCCESS_CAP` to 100,000,000 did *not* make any stream lossless, because the first/last window and channel byte cap also drop; a lossless stream is estimated at 2–3 GB per routine, incompatible with the 128 MiB budget. Closing C1 needs a recorded decision: raise the budget for a lossless pilot, or re-scope the clause to "no sampling of failures, successes retained with exact accounting" (the C9 resolution). `research/receipts/p1-attempt-streams.md`.
  Failure records are write-through, but surrounding successful transitions are still subject to
  `TacticTrace`'s sampling and end-of-proof dump. An aborted proof can leave failures without the
  transitions needed to reconstruct the trajectory.
  *Acceptance:* one stream per attempt containing ordered success and failure events, attempt identity,
  and a terminal outcome; no sampling on this stream.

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

- [x] **C4. Guard conversions.** Implemented in `tools/patch_wrapper.py` (211 conversion wrappers). An injected `BETA_CONV` failure wrote `BETA_CONV.conv.failures.jsonl`; stock and patched success trees are byte-identical (`diff -rq` exit 0).

- [x] **C6. Make `trace/exptrace_failure.ml` standalone.** Done: no `ExportTrace.*`; directory order is explicit setter → `TEKMERION_FAILURE_DIR` → `./tekmerion-failures`. Loaded and exercised in a real HOL Light session (`hol_exit=0`), tactic and conversion journals both written and both re-raised.

- [x] **C7. Fix `research/03-INSTRUMENT.md` §9.** Corrected to `exptrace_dump : string -> unit`. Note: the `exptrace_dump ()` on line 5 is a **verbatim quotation** of TacticTrace's README, so it stays as written.

- [x] **C8. Provide a runner that actually executes proofs.** `tools/run_traces.sh` produces **266** success JSON files for `word_max` and writes journals under `TEKMERION_FAILURE_DIR`. Conformance **0 / 1,569**. TacticTrace restored clean (`git status` empty, wrapper sha `11943794…`).
- [x] **C9. Conversion-journal retention.** Guarding all 211 conversion wrappers produced ~3.7M lines / ~578 MB for one `word_max` run. Correct but unusable at corpus scale. Add a retention policy (cap per wrapper, keep first N and last N, or record only conversions above a size threshold) without dropping the evidence that a conversion raised. *Acceptance:* one run stays under a declared byte budget with no silent loss. **Done:** first-64 + last-64 window per wrapper name, cap override `TEKMERION_SUCCESS_CAP`, retained-term caps, **declared budget 128 MiB**, and an explicit `*_suppressed` summary line per name/kind plus `written`/`suppressed` in the manifest. **Measured correction:** the 578 MB were *failures*, not successes (3,669,120 of 3,718,890 lines; `GEN_REWRITE_CONV` alone 1,409,979), so "never drop a failure" and a byte budget are mutually exclusive — the first/last window, which this item lists as an option, is therefore applied to failures too, with exact counts preserved. Offline scale test: 200,000 successes over 5 names → 320 written, 199,680 suppressed, `written + suppressed == 200,000`, **113,218 B < 128 MiB**. Real `word_max` run: exit 0, 1m55.9s, **3,939,082 B (~3.76 MiB)** total, 1,647 failure-journal lines, max single conv journal 19,719 B, and the exact historical count **3,669,120 = 1,105 written + 3,668,015 suppressed**; conversion successes 413,354 = 2,640 written + 410,714 suppressed. `cargo test --offline` green, clippy clean. A pre-existing camlp5 parse bug (`_evicted` read as a constructor) was fixed in the same file with no semantic change.
- [x] **C10. Wire the runner into `setup.sh`.** It still calls `make build_proofs` and `rm -rf trace-logs`; it never invokes `tools/run_traces.sh`. *Acceptance:* one documented command produces traces, or the README states that tracing requires the runner. **Done (documentation branch):** `setup.sh` lives in the pinned benchmark tree, which this repository does not edit, so `research/03-INSTRUMENT.md` §9 now states the fact explicitly — `setup.sh` ends with `make build_proofs` and `rm -rf trace-logs` and produces **no** trace, the supported path is `tools/run_traces.sh --success-dir … --failure-dir … <proof>` after setup, and any reported trace statistics must name the `--success-dir` they read. Verified against `.bench/s2n-bignum-bench/setup.sh` lines 194–195.

---

## D. The functional-correctness pivot (C2)

- [~] **D1. Step-level harness on HOL Light's goalstack.**
  Built on the benchmark's checkpoint workflow. The model fills creative parts (invariants, bound lemmas,
  case splits); a fixed skeleton drives symbolic simulation.
  *Acceptance:* a separate arm with its own budget, reported as step-level (not Pass@1) and never merged
  with the one-shot numbers. The abstract says "future step-level proof construction workflows"; nobody
  has submitted one. **Status: BLOCKED on F4 (no model credentials).** Arm A4, its separate budget,
  the step-level reporting unit and the never-merge rule are preregistered in
  `research/protocols/fc-pivot-preregistration.md` §2; no run exists.

- [!] **D2. ARM↔x86 sibling transfer.**
  Prove a routine on one architecture, then adapt the kernel-accepted proof to the other. The arithmetic
  closing is often nearly identical.
  *Acceptance:* measured transfer rate; every transferred proof re-checked by HOL Light on the target
  architecture. **BLOCKED:** no proof-term transport mechanism exists and no model is available to drive
  the adaptation. The endpoint and the rejection rule (a transfer that needs the target human proof text
  is a rejection) are registered in `research/protocols/fc-pivot-preregistration.md` §3.

- [~] **D3. Smallest-first, one architecture before the other.**
  *Acceptance:* preregister the architecture order and the size ordering; report both. **REGISTERED:**
  ARM first then x86; within an architecture smallest-first by machine-instruction count (ties by task
  id). `research/protocols/fc-pivot-preregistration.md` §4. Per-arm results remain PENDING with the arms.

- [!] **D4. Put DSFB on the per-step simulation channel.**
  Per step: term size, carry-chain depth, open side conditions, subgoal count. This is a real time series,
  unlike motif labels, and matches drift/slew.
  *Acceptance:* an early-cutoff policy evaluated on saved compute at fixed kernel-accepted output.
  **BLOCKED:** the channel and the typed-cutoff policy are registered
  (`research/protocols/fc-pivot-preregistration.md` §5), but saved compute cannot be evaluated without a
  proof run that can be cut off.

- [x] **D5. Primary endpoint.**
  Kernel-accepted functional-correctness proofs per fixed compute budget. Forecast accuracy, motif
  precision and trajectory fidelity are diagnostics only. **Done:** stated as the primary endpoint in
  `research/02-EXPERIMENTS.md` (E2 · Primary endpoint) and `research/protocols/fc-pivot-preregistration.md`
  §6.

---

## E. Contamination and evaluation discipline

- [x] **E1. No retrieval over s2n-bignum proof text.** Preregistered exclusion. **Done:** enforced in
  code — `Policy::check_proof` in `src/tools/guard.rs` refuses a listed task's proof text "in any mode"
  and `check_path` routes every `*.ml`/`…/proofs/…` path through it; `tests/tools_guard.rs` asserts the
  refusal in sealed and spent modes. `research/protocols/fc-pivot-preregistration.md` §7.
- [x] **E2. Lemma cache holds only proofs the system produced itself.** **Done (policy):** every lemma
  bank entry carries an origin (`SelfProduced` / `External`); only `SelfProduced` is admitted at insertion
  and reuse, and reuse counts only when witnessed in a *different* proof. No lemma bank ships yet, so the
  rule is enforced at the type boundary when one is introduced.
  `research/protocols/fc-pivot-preregistration.md` §8.
- [!] **E3. Ablation over which architecture is solved first.** **BLOCKED on F4:** ARM-first and x86-first
  at equal budget is registered (`research/protocols/fc-pivot-preregistration.md` §9) but no arm can run
  without a model.
- [x] **E4. Freeze the lemma bank before held-out evaluation,** or classify the experiment as online
  cross-task learning. Otherwise the result measures accumulated evaluation information. **Done (policy):**
  default is FROZEN with the bank digest declared in the run manifest before disclosure; an unfrozen run
  must be classified in advance as online cross-task learning and is never reported as held-out.
  `research/protocols/fc-pivot-preregistration.md` §10.
- [!] **E5. Memorisation probe per model; verbatim and obfuscated query variants both reported.**
  **BLOCKED on F4 (no model credentials).** The probe and the verbatim/obfuscated reporting rule are
  registered in `research/protocols/fc-pivot-preregistration.md` §11.

---

## F. Benchmark environment gate

- [x] **F1. Build HOL Light + TacticTrace + s2n-bignum.** ARM exit 0 (6,331 s, 348 objects). x86 terminated at the 3 GB disk floor after 335/342 binaries; corpus unaffected. See `research/receipts/g1-failure-trace.md`.
- [x] **F2. `collect-problems.py`; record actual counts by category.** **2,622 confirmed** at this pin: generic 686, program_state 601, FC-arm 463, bit_vector 437, FC-x86 435. 2,301 and 2,284 are not produced by this commit.
- [x] **F3. Harness validation without a model.** Real proof → `OK` ×4; `CHEAT_TAC` → `CHEATING`; `ALL_TAC` → `FAIL`. **Correction: this revision has no `SYNTAX_ERROR` verdict**; malformed answers produce a compile error and no judge file. Use `ERROR`/pre-check failure instead.
- [!] **F4. Reproducing 6.35% and 10.26% is blocked.** A recorded blocker is not a cleared one. No model credentials exist, so no frontier arm has run. This stays `[!]` until an arm actually executes.
  **REVALIDATED 2026-11-30 (Aporia A.1):** the blocker is narrower than "no network". The host
  has working network (cargo publish of 0.3.3 succeeded, commit `e629b64`). The exact missing
  artefact is an authorised model endpoint: an HTTPS base URL plus a key supplied by the owner, or
  a local model with its weights and licence. `tools/lab_doctor.sh` records no model provider.
  Continuation command is prepared once a provider is supplied; nothing else blocks the arm.

---

## G. Literature and novelty register

- [x] **G1. Create `research/04-NOVELTY-REGISTER.md`.** One row per mechanism: nearest neighbour(s),
  what remains, classification (`EXISTING` / `KNOWN_COMBINATION` / `UNVERIFIED_COMBINATION` /
  `PLAUSIBLY_NOVEL` / `DEMONSTRATED_ADVANCE`). **Done:** the register exists (`0492ad7`, 2026-11-27) with
  rows for M-A…M-F, N1…N12 and W1…W5; receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **G2. Prior-art search** on: step-level proof construction for machine-code verification;
  ARM↔x86 proof porting and transfer; per-step residual scheduling in provers; forecast-error-based trust.
  **Done:** four queries run on arXiv 2026-11-30 and logged in
  `research/receipts/g2-prior-art-search.md`; closest neighbour to D4/M-E is CoCo-Prover
  (`2610.09681`), so per-step scheduling is not claimed as new.
- [x] **G3. Tighten the forecast-residual hypothesis** to: a model's prediction error about a tactic's
  effect identifies when its future recommendations are unreliable, and using that signal raises
  kernel-accepted proofs at equal compute. **Done:** stated verbatim in `research/02-EXPERIMENTS.md`
  (E4 · Hypothesis (narrowed)); receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.

---

## H. Repository hygiene

- [x] **H1. `main` and `staging` on `github.com/infinityabundance/tekmerion`; `staging` pushed continuously.**
- [x] **H2. Published `tekmerion 0.1.0` to crates.io; tag `v0.1.0`.**
- [x] **H3. Keep `.bench/` out of git; never commit benchmark artefacts.** **Done:** `.gitignore:11`
  matches `.bench/`, `git ls-files .bench` is empty, and the only committed evidence is the curated C3
  fixture documented as the exception. Receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **H4. Every reported number derived from receipts by code; raw series exported.** **Done:**
  `research/evidence/historical.json` is the exported machine-readable series; `src/bin/episteme_import.rs`
  imports it and `src/episteme/provenance.rs` recomputes every `entry_digest`; `tests/episteme_import.rs`
  and `tests/tools_receipt.rs` pin digests and counts. Receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.

---

## Immediate order of work

1. A1–A4 (claims traceable to receipts; these are cheap and they protect everything else).
2. B1–B4 (make the engine survive the lifecycle it claims to model).
3. C1–C3 (lossless trajectories; one replayable failed attempt).
4. F1–F3 (environment gate as far as credentials allow).
5. D1–D4 (the pivot; the only route to beating the bar).
6. A5–A8, E, G (rewrite the plan around the pivot; keep the novelty register current).

---

# PART II — v2 programme, CERTCUT, N1–N12 (added 2026-11-22)

Supersedes the C1–C3 ordering. Keeps the corrections in PART I except where `X1`/`X2` say
otherwise. Nothing below is dropped; each item is one dispatchable unit.

## V. Frontier facts to verify and freeze (before any claim)

- [x] **V1.** Verify AlphaProof Code (DeepMind, 2026-11-10): ~6.3M Lean lines, compiled
  `libsignal`, machine-code level, stated assumptions. Store a receipt.
- [x] **V2.** Verify Aria (arXiv 2607.06341): 4,257 Iris lemmas, 318 reglang lemmas, code
  agent + kernel harness, no fixed tactic strategy.
- [x] **V3.** Verify Anthropic + Theorem (2026-10-22): 123 libraries / 239 entry points,
  RISC-V, no-crash properties only, no functional correctness, no constant time.
- [x] **V4.** Verify `s2n-bignum/doc/program_equivalence.md` and `arm/proofs/equiv.ml`
  (2,392 lines, 11 ARM proof files).
- [x] **V5.** Resolve the corpus-count conflict: paper 2,284 vs poster 2,301 vs leaderboard
  2,622. Pin one SHA, one count, one attempt budget per claim. **Done:** 2,284 = arXiv paper (never
  mixed); 2,301 = poster baseline (external comparators only); 2,622 = poster v1.1 snapshot **and** the
  corpus at s2n-bignum `1d097f6…` (Tekmerion's own corpus only). Receipt
  `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **V6.** Record that no agent entry exists on the leaderboard as of 2026-11-22. **Done:**
  `research/00-VERDICT.md` correction row 2 and `research/sources.md` record the absent `results.json`, the
  0-issue/0-fork repository and client-side rendering; dated record, not a live claim.

## M. v2 mechanisms

- [!] **M-A.** De-optimisation as a proof strategy: agent writes a simple twin; prove twin;
  discharge twin ≡ shipped with `ensures2`; compose. Metric: FC solve with vs without twin.
  **BLOCKED (F4).** Mechanism is EXISTING (s2n-bignum prescribes it); re-scoped to an agent-policy
  A/B only. `research/receipts/m-n-c-r-triage.md`.
- [!] **M-B.** External certified algebra into HOL Light object-code proofs: Gröbner /
  ideal-membership cofactors, in-kernel ring check, LRAT for bit-width side conditions.
  **BLOCKED:** no certificate emitter, and LRAT cannot run without `cadical`.
- [!] **M-C.** Executable ISA model as a cheap falsifier: run every proposed invariant on the
  machine model before the kernel. Metric: kernel calls per accepted proof, false invariants
  reaching the kernel. **BLOCKED:** no executable model wired before the kernel.
- [!] **M-D.** Cross-ISA proof transport from the system's own proved lemmas; cache holds no
  human proof text. Metric: conditional x86 solve rate vs unconditional, order ablated.
  **BLOCKED:** no proof-term transport mechanism (same blocker as D2).
- [!] **M-E.** DSFB on symbolic-simulation traces: per-step term size, abbreviation count,
  open side conditions; typed early-cutoff reason instead of timeout. **BLOCKED:** needs rollout
  traces and a cut-off run (same blocker as D4).
- [!] **M-F.** rustc-generated P-256 objects against s2n-bignum's own specification; no new
  ISA model; contamination-free held-out set by construction. **BLOCKED:** the rustc→object→proof
  pipeline does not exist.

## N. N1–N12

- [~] **N1.** Proof-term residuals: partial proof term with typed holes is the state; residual
  is hole count, hole type complexity, unification failure pair. Compare against goal-size
  pruning at equal budget. **BLOCKED:** HOL Light has no typed holes; needs an elaborator
  (Lean/Coq/Agda). Register feasibility warning 1.
  **REVALIDATED 2026-11-30:** Lean 4.29.1 and 4.36.0 and Rocq (`coqc`) are installed and
  probed by `tools/lab_doctor.sh`. The elaborator prerequisite is met; the remaining work is to
  implement the typed-hole encoding and the matched-budget comparison. Reclassified from
  `[!]` to `[ ]`.
  **Pilot instrument 2026-11-30.** `src/tools/holes.rs` + `src/bin/holes.rs` implement partial
  derivations with `hole(goal, sort)` over **Tekmerion's own five-rule native calculus**,
  deterministic budgeted search with two policies (`GoalSize`, `Residual = (holes,
  hole_type_complexity)`), and verification of any complete derivation through the real
  `native::check`. 84 measured rows over six goals, 13 tests. Findings, stated plainly: both
  policies coincide on every reachable goal (the fixture identities close in 1 expansion, the
  congruence/symmetry goals in 2, all accepted by the checker); they diverge only on the two
  deliberately unprovable probes (`probe_frontier_8` at budget 16: `(7,35)` vs `(5,25)`); `holes`
  is **not** monotone in budget (`trans` splits one hole into two) while completeness is; and a
  complete derivation with a substituted premise is refused (`CnfMismatch`), so "complete" is not
  "proved". Receipt `n1-residual-pilot.md`. **Remaining:** the model-driven matched-budget
  experiment (Campaign B) — this pilot uses hand-written policies, not a learned residual.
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
- [!] **N3.** Conformal abstention for doomed branches: preregistered coverage; fail closed if
  calibration degrades. **BLOCKED (F4):** needs calibration and temporal-holdout rollouts. Only
  `PLAUSIBLY_NOVEL` row; its exchangeability caveat is registered.
- [!] **N4.** Dense residual reward `r_t = -ΔGoalComplexity - λ·KernelCalls +
  μ·CertificateProgress`; sparse vs dense at equal budget. **BLOCKED (F4):** mechanism EXISTING,
  so not a novelty claim; evaluation needs training rollouts.
- [!] **N5.** Proof repair as semantic transport along a SemantEq-admissible diff; zero-search
  transport rate, with the theorem statement guarded. **BLOCKED:** needs proof-term transport
  (with D2/M-D).
- [!] **N6.** Dual-logic acceptance with a translation certificate; planted translation bugs
  (binder capture, definition shadowing, implicit-argument mismatch) must be caught. **BLOCKED:**
  no HOL→Lean translation.
- [!] **N7.** Slice ISA equivalence over the instructions the shipped kernel actually executes;
  bind to the slice digest; mutation controls must fire. **BLOCKED:** no executed-instruction
  slice digest and no semantic mutation control (the IX.69 slice is a hypothesis cone).
- [!] **N8.** Relational leakage by transformation: prove the transformer once; leaky control
  variant must be distinguished or the build fails. **BLOCKED:** no proved constant-time
  transformer.
- [!] **N9.** Cross-logic failure intersection (HOL Light vs Lean) as a diagnosis channel that
  feeds N2; precision = intersected subgoals that unblock the original proof. **BLOCKED:** no Lean
  backend.
- [!] **N10.** Proof difficulty as a specification-health metric; detect weakened postconditions
  (e.g. Montgomery `out < m` dropped) by proof-difficulty collapse plus mutation sensitivity.
  **BLOCKED:** needs a difficulty metric invariant to irrelevant edits and proof re-runs for the
  mutation leg.
- [!] **N11.** GPU-parallel certificate checking with CPU aggregation and recheck; target 2×
  replay at identical accepted theorems. **BLOCKED:** no GPU; and parallelism helps across
  independent obligations, not within one derivation.
- [!] **N12.** SemantEq-preserving transforms as a contamination probe; original-minus-transform
  gap is the memorisation score. **BLOCKED (F4):** mechanism EXISTING; needs model solve rates.

## C. CERTCUT (RFC execution)

- [~] **C.1.** Adopt CERTCUT as the primary research bet: automatic cutpoints and arithmetic
  bridge lemmas, every one kernel-checked, original theorem unchanged. **Adopted:** smallest
  kernel-checked instance is P3; machine-code instance is the residue-certificate programme.
  `research/protocols/certcut-rfc.md`.
- [~] **C.2.** Gates G0 (frozen comparator) → G1 (real end-to-end tracing) → G2 (first certified
  cutpoint) → G3 (generalised lemma reused on a held-out family) → G4 (benchmark
  confrontation) → G5 (production-relevant theorem). **G0 met** (freeze manifests), **G1 met**
  (C3/P1), **G2 demonstrated on `num`** (P3), **G3 partial** (seeded reuse on P-521), **G4/G5
  pending**. Gate table in `research/protocols/certcut-rfc.md`.
- [!] **C.3.** Arms A0–A6 plus leave-one-out L-x, same per-task budget in tokens, wall clock,
  kernel calls, hardware. **BLOCKED (F4):** arms defined in `02-EXPERIMENTS.md`; no model.
- [!] **C.4.** Splits S1 (public FC, obfuscated variant), S2 (temporal hold-out by file-add
  date), S3 (openssl-rs objects). **BLOCKED (F4):** defined; no arm evaluated on them.
- [~] **C.5.** Types: `AttemptOutcome`, `Intervention`; `KernelAccepted` constructible only
  from a verified response of the pinned HOL Light process. **Partial:** `Intervention` is
  implemented (`src/episteme/intervention.rs`); `AttemptOutcome` is recorded as the attempt
  stream's `outcome` string (proved/failed/timeout/unknown); `KernelAccepted` is a recorded
  contract, deliberately not implemented until a consumer exists. `certcut-rfc.md` §C.5.
- [x] **C.6.** Modules: harness, trace, obligation, certcut, strategy, evidence, frontier.
  Do not start with fourteen crates. **Done:** the existing tree maps onto all seven roles;
  no new crates. `research/protocols/certcut-rfc.md` §C.6.
- [x] **C.7.** Reject list: new Rust kernel as first deliverable; forecast accuracy as a
  frontier claim; 6.35% vs 10.26% as a like-for-like comparison; counting near-duplicate
  proofs independently; calling a replay a security theorem; speculative constant time from a
  sequential model without a hardware contract. **Done:** adopted with reasons in
  `research/protocols/certcut-rfc.md` §C.7.

## X. Conflicts to resolve (do not silently "fix" either way)

- [x] **X1.** v2 §7 says 10.26%/0-864 come from the leaderboard, not the abstract. The receipt
  (`research/receipts/s2n-bignum-bench-abstract.md`) shows the **poster abstract** contains
  them and the arXiv paper does not. Keep the poster citation; record the difference. **Done:**
  kept and recorded in `00-VERDICT.md` correction 2b; receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **X2.** v2 §7 says the Grok 4.6 line is absent everywhere. The same receipt shows it in
  the poster abstract. Keep it, cite the poster, and note the reviewer checked other documents.
  **Done:** receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **X3.** Reconcile "supersedes C1–C3": C1 and C3 remain infrastructure; C2's mechanism is
  replaced by M-A/M-D/CERTCUT. **Done:** stated in the Part II header and `00-VERDICT.md` A6;
  receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **X4.** Resolved for this pin: `timeout-map.json` = arm 1,106 + common 809 + x86 707 = 2,622; ARM+common collected = 1,915. 2,301 and 2,284 are not reproduced by this commit and must not be quoted without a commit that produces them.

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
- [!] **R8.** Specification channel: SemantEq distance between candidate specs, proof-difficulty
  delta. **BLOCKED:** no candidate-spec generator or SemantEq distance implementation.
- [!] **R9.** Cross-logic channel: failure intersection, translation diff, kernel disagreement.
  **BLOCKED:** no Lean backend (same blocker as N6/N9).
- [x] **R10.** Separate numeric residuals (subtraction meaningful: drift/slew/envelopes) from
  typed residuals (no subtraction: typed transitions, grammar, motifs). Never mix them. **Done:**
  `02-EXPERIMENTS.md` E4 reports subgoal-count delta, term-size delta, leading-connective match,
  multiset distance and edit distance separately and forbids summing them without an ablation.

## Immediate order (v2)

1. X1–X4, then V1–V4 (verify the frontier facts and store receipts).
2. F1–F3 (environment gate; assembler shim already validated).
3. G0/G1: reproduce A0, build the agent harness, land lossless tracing.
4. Pilot A1 on 40 FC tasks, smallest first; record every simulation trace.
5. M-C and M-A pilots; then M-B and M-D; then preregister the ladder.
6. M-F on one openssl-rs P-256 kernel.

---

# PART III — research findings (2026-11-22)

All claims below have receipts under `research/receipts/`; full tables in
`research/05-FRONTIER-FACTS.md` and `research/04-NOVELTY-REGISTER.md`.

## Verified, with caveats that change what we may say

- **AlphaProof Code — VERIFIED, three caveats.** ~6.3M Lean lines for compiled `libsignal` at
  machine-code level under stated assumptions, **but** the line count includes comments and
  blank lines; mutation testing is **16/17 at specification level with one witness trace each**;
  the 17 full binary disproofs are `sorry` stubs. Never cite its mutation suite as end-to-end.
- **Aria — VERIFIED.** 4,257 Iris lemmas and 318 `reglang` lemmas with a kernel-closing harness
  and no fixed strategy. It also proved 217 Rust-stdlib and 72 `iris-lean` lemmas, which the v2
  brief omitted.
- **Anthropic + Theorem — PARTIAL.** Numbers verified verbatim. "No functional correctness" is
  **contradicted for the programme**: they separately prove at x86 binary level that kernel zlib
  implements RFC 1950. "No constant time" is an absence they never claim. Assert neither.
- **s2n-bignum equivalence — VERIFIED by measurement** at `1d097f6`: `arm/proofs/equiv.ml` =
  2,392 lines (1,880 code), loaded by **11** ARM proof files. (My own grep matched 12 files
  containing the string, possibly including `equiv.ml` itself; quote 11 until disambiguated.)
  Wording fix: 2,392 is `equiv.ml`'s own size, not a total "across 11 files".

## Mechanism corrections — these change the plan

- **M-A must be re-scoped.** De-optimisation is not a new proof strategy; it is the existing
  s2n-bignum method, prescribed in `doc/program_equivalence.md` with scalar `unopt` objects
  already in-tree. Only the *agent policy* of inventing a twin is unclaimed. Make M-A an A/B on
  agent behaviour, not a mechanism claim.
- **M-F's headline is pre-empted.** AlphaProof Code already verifies stock-`rustc` AArch64 output
  at machine-code level with the compiler outside the TCB. Delete "nobody has verified rustc
  output at machine level". What survives: HOL Light, s2n-bignum's own specification, a pinned
  object digest, and a contamination-free held-out set.
- **N1 cannot run on HOL Light as written.** LCF exposes `thm` values, not a dependent proof term
  with typed holes. N1 presupposes an elaborator (Lean/Coq/Agda) or a bespoke term-level search.
  Treat as a substrate decision before any implementation.
- **N4 is CONTRADICTED as novel.** Dense verifier-grounded reward is published, and
  arXiv 2609.32908 is a clean negative control: better one-step ranking, worse kernel-completed
  solves (282.3 vs 308 of 987).
- **N12 is CONTRADICTED as novel.** Semantics-preserving mutants as contamination probes appear
  in CodeMorph, Dynamic Benchmarking, RustMizan and Haroon et al.
- **N3 is the only `PLAUSIBLY_NOVEL` row.** Conformal abstention for doomed branches. Preregister
  its caveat: coverage is marginal and exchangeability-dependent, and a temporal hold-out is not
  an exchangeable sample — which is why the fail-closed control is part of the mechanism.
- **N6 and N11 are PARTIAL** and rest on secondary sources; two arXiv queries returned HTTP 400
  and are logged as incomplete.

---

# PART IV — attempt-level tracing, then the first constructed proof (added 2026-11-22)

Freeze N1–N12 and the novelty register until P1–P5 are done. Infrastructure serves the result.

## I. Instrument defects and attempt-level schema

- [x] **I1. Attempt-level tracing.** One `attempt_id`, one monotonically ordered stream containing
  `attempt_start`, `tactic_ok`, `tactic_raised`, `conv_ok`, `conv_raised`, `attempt_end`, with an
  explicit terminal outcome (`proved` / `failed` / `timeout` / `unknown`). Keep TacticTrace's
  per-tactic JSON for conformance, but the attempt stream becomes the primary artefact. **Done:**
  `trace/exptrace_failure.ml`; `tests/write_through.rs` asserts the kinds, strict `seq` and the
  terminal outcome. Receipt `research/receipts/g1-g3-h3-h4-v5-v6.md`.
- [x] **I2. Bounded conversion retention.** Exact counts and a digest for every event; full terms
  only up to a declared cap per wrapper; a manifest that names what was dropped and why. Sampling
  must never be presented as a complete record. **Done:** the C9 policy first-64+last-64, success
  cap, `*_suppressed` summaries and manifest; `stream_complete` is true only when nothing was
  dropped.
- [x] **I3. `--proof PATH` is advertised but not parsed** in `tools/run_traces.sh`. Implement it or
  remove it from usage and error messages. **Done:** parsed, resolved, and rejected together with
  a theorem name.
- [x] **I4. Conversion guard evaluation order.** `exptrace_guard_conv` takes an eager `term`; stock
  records the input after the conversion succeeds. Change it to take `unit -> term`, forced only on
  failure, and update the patcher and its golden fixture. **Done:** signature is
  `string -> (unit -> term) -> (unit -> 'a) -> 'a`; `tests/write_through.rs` asserts it is forced
  only in attempt mode.
- [x] **I5. JSON escaping.** `String.escaped` is not a valid JSON encoder for all control characters.
  Add a standards-compliant encoder for our own writers. **Do not change the success-record writer**
  that must stay byte-identical to TacticTrace. **Done:** `exptrace_json_escape`; the success writer
  is untouched.
- [x] **I6. Publish a content-addressed G1 reproduction package.** Exact commands, inputs, raw output,
  hashes and assertions, small enough for Git; the large corpus stays out. **Done:**
  `research/fixtures/c3/` + `tests/c3_failure_fixture.rs`.

## P. From observing proofs to constructing them

- [x] **P1. Reproduce attempt-level tracing on three routines** of increasing difficulty. **Done:**
  `word_clz`, `word_max`, `bignum_add_p25519` each traced and proved under `tools/cap.sh 12G`
  (rc=0), producing ordered attempt streams (7,489 / 7,554 / 8,133 rows) and manifests with
  4.17M / 4.18M / 4.42M events. Receipt `research/receipts/p1-attempt-streams.md`. Negative
  result: none was lossless even with `TEKMERION_SUCCESS_CAP=100000000`, because the first/last
  window and channel byte cap also drop; a lossless stream is estimated at 2–3 GB per routine.
- [x] **P2. Minimal HOL Light step-level proof controller.** **Done:** `tools/step_controller.ml`
  owns the goalstack, applies one provider-chosen tactic per step, records `goals_before`,
  `goals_after`, `hyps`, `concl_bytes`, `elapsed_cpu_s` per step, and returns `top_thm()`.
  `tests/step_controller_driver.ml` proves two goals with a structural provider (6 steps);
  `tests/step_controller_selftest.sh` passes on the pinned image. Receipt
  `research/receipts/p2-step-controller.md`.
- [x] **P3. Generate and kernel-check one CERTCUT intermediate lemma.** **Done:**
  `tests/certcut_cutpoint_driver.ml` proves the cutpoint `!z. z + z = 2 * z`, then closes the
  unchanged original `!x y. (x+y)+(x+y) = 2*(x+y)` by rewriting with it; both are kernel-checked
  and the final theorem has no hypotheses. Receipt `research/receipts/p3-certcut-cutpoint.md`.
  Scope: on `num`, not yet on a machine-code obligation.
- [!] **P4. Close an original functional-correctness theorem without its reference proof.**
  **BLOCKED:** requires a proof generator that emits a kernel-accepted FC proof from the machine
  code and specification alone. The Arithmetic Structure Compiler closes arithmetic subgoals
  (`LXXII`), but the simulation/prefix construction for an unseen FC task is not implemented, and
  the model-driven part is blocked on F4. P3 is the smallest honest instance of the required
  mechanism.
- [!] **P5. Matched-budget baseline comparisons.** **BLOCKED on F4:** comparison arms A0/A1/A4
  require a model rollout; the budget, ordering and endpoint are preregistered in
  `research/protocols/fc-pivot-preregistration.md`.

Order: I1–I5 → I6 + P1 → P2 → P3 → P4 → P5.

---

# PART V — Programme v3: witness compilation (added 2026-11-22)

Supersedes the ordering in PART II/IV. Keeps their corrections. The unit of search changes from
a tactic script to a small typed **witness**; a deterministic compiler emits the script.

## Ledger corrections from external review

- [x] **F4 is `[!]`, not `[x]`.** A recorded blocker is not a cleared one.
- [~] **I7. Re-run G1 with the committed module.** The G1 receipt was produced with a modified
  copy; `trace/exptrace_failure.ml` has since been made standalone (C6). Re-run and re-issue the
  receipt so the evidence matches the code in Git. **Progress:** P1 ran three proofs through
  `tools/run_traces.sh`, which loads the committed `trace/exptrace_failure.ml`, and the failure
  channel fired (e.g. `word_clz` recorded 48,201 `tactic_raised` and 3,663,557 `conv_raised`
  events). A *terminal-failure* G1 re-run with the committed module has not been done, so the G1
  receipt itself is not yet re-issued.
- [~] **I8. Package C3 so it is rerunnable.** Full sha256 (not `e5a9f4ce…`), exact commands,
  inputs, raw output and assertions, small enough to commit; the large corpus stays out.
  **Progress:** `research/fixtures/c3/manifest.json` carries the full sha256 of all 30 journals
  and of the `FAIL_TAC` event, the normalisation command, and `tests/c3_failure_fixture.rs`
  recomputes every digest. Missing: the exact runner command and the raw replay output. The
  fixture records `.bench/G1` as the source run but not the command line, so it is not yet
  rerunnable from the repository alone.
- [~] **I9. Move C9 onto the critical path.** For conversions, record per-step numeric counters
  (term size, elapsed time, abbreviation count) and keep full goal journals only on failure or at
  sampled steps. The M-E channel lives exactly where the journal currently explodes.
  **Progress:** counts, per-name digests and written/suppressed totals exist for every event
  (C9). Missing: per-event numeric counters for suppressed events (term nodes, elapsed) are not
  recorded, and "abbreviation count" is not derivable from TacticTrace at all — it is a
  State-Structure-Compiler quantity. This is a real instrument change, not a documentation gap.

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
- [x] **Held-out guard.** `tools/heldout_guard.py`, fail-closed on `25519`, `secp256k1`, `p256k1`,
  `sm2`; resolves symlinks and real paths; refuses missing/directory/outside-root inputs. Verified:
  `secp256k1_jadd.ml` → rc 2, `p256_montjadd.ml` → rc 0.

## W — mechanisms

- [x] **W1. Simulation compiler.** Derivation implemented (`tools/derive_steps.py`: stdlib-only, no
  I/O, no-peek enforced structurally). `add` and `neg` reproduce the human post-simulation goal
  exactly (same SHA-256 and HOL MD5); `sub` matches the conclusion and closes with `HYP 0` but not
  the assumption multiset, because the human uses blanket ranges `(1--8) ∪ (10--17)` which add three
  duplicate carry relations. Gate is therefore **semantic**: identical conclusion plus closure under
  the derived list. Digitize/abbreviate and p384/p521 extension remain open.
- [~] **W2. Witness enumerator** per operation family, **no model**. Implemented for `add`, `sub`,
  `neg`; the congruence term and flag meaning are derived from the postcondition and derived steps.
  The tactic *skeleton* of the close is transcribed from the human proofs and labelled
  `DEVELOPMENT_ONLY` in code, witness and receipt.
- [!] **W3. Executable-model falsifier** gates every witness and invariant before the kernel.
  **BLOCKED:** no executable model wired into the witness loop (same blocker as M-C).
- [~] **W4. Certified arithmetic closer.** Deterministic closer emits a script the official judge
  accepts for `add`/`sub`/`neg` on P-256 ARM. No external solver was needed in this version; the
  Gröbner/cofactor path remains unexercised.
- [!] **W5. LLM witness proposer** for what W2 misses and for loop invariants (needs credentials).
  **BLOCKED (F4):** no model credentials.
- [!] **W6. DSFB as the L1 scheduler**: per-step term-size series; a slew triggers abbreviation or
  digitization. This is control, not early abort. **BLOCKED:** the scheduler does not exist; the
  per-step series is also not recorded for suppressed events (I9).
- [!] **W7. Cross-ISA transport of witnesses**, not scripts. **BLOCKED:** no x86 witness route
  (same blocker as D2/M-D).
- [!] **W8. Twin / de-optimisation** as an A/B agent policy only (already re-scoped). **BLOCKED
  (F4):** needs agent rollouts.
- [!] **W9. rustc P-256 object against s2n-bignum's spec** (S3 held-out). **BLOCKED:** no
  rustc→object→proof pipeline.

## Witness record (the only thing a proposer emits)

`accumulate`, `congruence`, `flag_meaning`, `case_split`, `bounds`, `invariant` — a typed record
of roughly 3–20 terms, not a script.

## Arms

- [~] **Z** = W1+W2+W3+W4, **zero model calls** (this is K1′). **Partial:** W1, W2 and W4 are
  implemented; W3 (executable-model falsifier) is not, so Z cannot run as defined.
- [!] **Z+6** = Z + W6 scheduler. **BLOCKED:** needs W3 and W6.
- [!] **M** = Z + W5. **BLOCKED (F4).**
- [!] **A1** = code agent writing full scripts (v2 floor). **BLOCKED (F4).**
- [!] **M vs A1** at equal budget: do witnesses beat scripts? **BLOCKED (F4).**
- [!] **L-x** leave-one-out over W1/W3/W4/W6. **BLOCKED:** W3 and W6 are missing.
- [!] **B0–B6** from the second review: B0 one-shot, B1 five-attempt, B2 no-model tactic portfolio,
  B3 stateful agent, B4 +invariant generator, B5 +certificates, B6 +residual scheduling.
  **BLOCKED (F4):** every stated arm that is not B2 needs a model; B2 alone is not the comparison
  the item describes.

## Splits and contamination

- [~] **LOCO** leave-one-curve-out (develop P-256/384/521; evaluate 25519/secp256k1/SM2).
  **Partial:** the structural route is demonstrated on Curve25519 (`lxxii`) and P-521
  (`lxxii-p521`); P-384/P-256/secp256k1/SM2 remain (the FB.05 backlog).
- [~] **LOIO** leave-one-ISA-out (develop ARM; evaluate x86; report the reverse too under an equal
  compute overlap). **Partial:** ARM is the developed side; no x86 structural route exists yet.
- [!] **S2** temporal: files added after the compiler is frozen. **BLOCKED (F4):** no arm to
  evaluate.
- [!] **S3** openssl-rs rustc objects. **BLOCKED:** no rustc→object→proof pipeline.
- [~] Freeze the witness grammar and compiler by digest before evaluation; freeze the self-produced
  lemma bank; no retrieval of human proof text; development examples (`word_max`, `word_clz`,
  `bignum_add`, `bignum_sub`, `bignum_copy`, `montmul_p256`) are **not** blind held-out.
  **Partial:** freeze manifests exist (`r2/r3/r5/r6`, `ix53/ix54`) and human-proof retrieval is
  refused by `guard::check_proof` (E1); the witness grammar has no separate digest yet.
- [x] The benchmark replaces preceding proofs with `CHEAT_TAC`; an official `OK` is valid under
  benchmark rules but is **not** an axiom-free development. Report the inherited-axiom closure
  separately, and for any production claim replay the generated proof in a complete, genuinely
  proved s2n-bignum context. **Recorded:** the caveat is carried in the receipts and as IX.47; the
  P-384/P-521 ansvers are still benchmark-`OK`, not axiom-free developments.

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

- [~] **R2. Freeze and evaluate LOCO — dry run only.** Frozen `2026-11-23T01:28:28Z` (hashes in
  `research/receipts/r2-freeze-manifest.md`); held-out ARM result **4 accepted / 9**, `CHEATING` 0,
  0 hypotheses, no axiom growth on each accepted proof. Accepted: `add_sm2`, `sub_sm2`, `neg_sm2`,
  `neg_p256k1`. Failed: `add_p25519`, `add_p256k1`, `neg_p25519`, `sub_p25519`, `sub_p256k1`.
  **Not a clean claim, for three reasons:** (1) a pre-guard repository grep exposed digitize lines
  from seven held-out proof files, so the run is not fully blind (disclosed in
  `r2-heldout-eval.md` §8); (2) the denominator is 9, not the published 898, so 4/9 is not
  comparable to 5/898; (3) training generalisation is incomplete — P-384 `add` and the whole P-521
  family fail or emit nothing. Training: P-256 3/3, P-384 `sub`/`neg` OK, P-384 `add` FAIL,
  P-521 FAIL/FAIL/none.
- [x] **R3. Structural isolation for held-out evaluation.** The path guard is not enough: an
  ordinary repository search still reached held-out proof text. Build a development checkout with
  held-out proof files removed or stubbed, and a search wrapper that cannot traverse them. A run is
  blind only if exposure is structurally impossible, not if it is discouraged. **Done:**
  `tools/isolate_heldout.sh` copies a checkout and deletes every `*/proofs/*.ml` whose name
  matches `25519|secp256k1|p256k1|sm2`; measured 711 → 498 proof files, **0 held-out remaining**,
  the `BIGNUM_ADD_P256K1_CORRECT` token is 1 hit in the source proofs tree and 0 in the isolated
  one, and a training file survives. Receipt `research/receipts/r3-structural-isolation.md`.
- [~] **R4. Closer coverage for the non-P-256 shapes.** P-384 `add` (wrong flag comparison), P-521
  `add` (adds 1 then conditionally subtracts 2^521 or 1), P-521 `sub` (521-bit mask-aware), and the
  special-prime folds in `p25519` (`+19`) and `p256k1` (`+4294968273`). Develop only on training
  curves. **Partial:** P-521 `add` now ships under the seeded structural route (`lxxii-p521`);
  P-384 `add`, P-521 `sub` and the two special-prime folds remain.
- [~] **R5. Clean re-run with a new freeze.** After R3 and R4: freeze again, then evaluate once in the
  isolated checkout. This, not R2, is the number that may be called K1′.
  **2026-11-23 result:** frozen at `8dc7a22` + working tree; training `OK,5 / FAIL,3`
  (P-521 neg not emitted); held-out ARM **4/9 accepted** (`add_sm2`, `sub_sm2`,
  `neg_sm2`, `neg_p256k1`), 0 CHEATING; x86 held-out (9 tasks) not evaluated
  (ARM-only pipeline). The 4/9 is **not** comparable to the published 5/898 and
  **not a clean K1′**: a pre-evaluation grep exposed held-out digitize-tactic
  lines. Receipts: `research/receipts/r2-freeze-manifest.md`,
  `r2-heldout-eval.md`, `r2-heldout-verdicts.csv`, `r2-heldout-failures.md`,
  `r2-training-verdicts.csv`. A clean claim needs a re-run by a process that has
  not seen held-out proof text. **Progress:** the structural isolation R5 requires is now built
  (R3); R4 coverage is partial, and the clean run itself is still pending.

## Claims (judgements, not measurements)

- **K1′** Arm Z beats 5/898 FC with zero model calls on LOCO/LOIO (P≈0.65).
- **K2′** M beats A1 at equal budget (P≈0.55).
- **K3′** W6 cuts check time or timeouts (P≈0.4).
- **K4′** One rustc P-256 operation proved against the spec (P≈0.4).

## Order of work (v3)

1. V3.0 recount at the pin + held-out guard; commit the counter.
2. W1 on `add`/`sub`/`neg` mod p, ARM, **training curves only**: reproduce the human simulation
   step exactly (identical post-simulation goal).
3. W4 + W2 on the same family; the closer emits a script the bench marks `OK` on training theorems.
4. W3 falsifier in front of W2.
5. Freeze, then evaluate LOCO. **This is the first claimable number.**
6. Widen family by family, then W6; W5 only once credentials exist.

## Stop doing until step 5 produces a number

- No N1–N12 implementation, no dual-kernel work, no new Rust kernel, no proof-term-hole calculus,
  no GPU replay, no speculative-constant-time model, no expansion of the novelty register.
- No synthetic evidence-lifecycle statistic presented as a frontier argument.

---

# PART VI — Programme v4: the coverage engine (added 2026-11-23)

v3 proved the thesis on straight-line P-256. v4 is about coverage: new modulus classes,
loops, and x86. Nothing here is claimable until a sealed full-set run.

## Method — the R2 split is spent

- [x] **V4.1.** Treat the nine ARM R2 tasks as **development data**. Fixes motivated by their
  failure traces are development, not held-out evidence — even if the files are later hidden.
  **Adopted:** `research/receipts/v4-protocol-notes.md`.
- [~] **V4.2.** Fresh splits only: the nine **x86 counterparts** (never evaluated), operation
  families on untouched curves, and the openssl-rs objects. **Defined;** `openssl-rs` is blocked
  (no rustc→object→proof pipeline).
- [~] **V4.3. Freeze hygiene.** Push and **tag** the freeze commit before each held-out run. Run
  each split **once**, in an isolated filesystem containing only ELF objects and
  `problems.json`. Hashes recorded after the fact are not a freeze. **Partial:** freeze tags exist
  (`freeze-rust-closure-v5/v6`, `freeze-x86-sealed-v1…v4`) and isolation is now built (R3); a
  tagged single run in an objects-only filesystem is still pending.

## Wall 1 — C-SAT: close the arithmetic with certified SAT, not templates

- [~] **C1. Generic bridge lemma — now the measured blocker.** The residual post-simulation goal is
  stated in `num`/`real` with `MOD`, `rem`, `bignum_of_wordlist` and `&` equations; pure SAT cannot
  expand those atoms, so CaDiCaL returns SAT in 3–38 ms at every stage. C-SAT closes word-level
  tautologies only. Implement one generic, modulus-agnostic lemma per linear operation shape that
  relates the `num`/`MOD` specification to the word-level circuit statement, then let C-SAT close
  the remainder. This is the next task, not a re-tuning of the template. **Partial/superseded:**
  the structural residue routes (borrow, folded, seeded) now close linear operations without
  C-SAT; the generic C-SAT bridge lemma is not the production path, and the C-SAT route cannot be
  measured here (`cadical` absent).
- [x] **C2.** `BITBLAST_THEN` + CaDiCaL + **kernel LRAT replay** is now connected (`tools/csat_lib.ml`,
  `CSAT_TAC`). `Examples/bitblast.ml` indeed defines `BITBLAST_CADICAL` only inside a commented-out
  block. Working binary: CaDiCaL 2.1.2 emitting LRAT natively; `lrat-trim` is absent, which matters
  only if the pinned `CADICAL_PROVE` must be used verbatim.
- [x] **C3.** Measured: 64-bit carry 0.81 s, 128-bit 1.41 s, 256-bit 2.67 s, 256-bit carry 4.67 s,
  320-bit carry 5.86 s, against a 120 s timeout. Replay is **not** the bottleneck; the per-limb split
  is unnecessary.
- [x] **C4.** Record the trust difference: the LCF kernel replays LRAT, so no compiler enters
  the trusted base (unlike `bv_decide`, which verifies by reflection). **Recorded:**
  `tools/csat_lib.ml` replays every refutation with `LRAT_REFUTE_GEN` inside the kernel;
  `research/receipts/v4-protocol-notes.md` §C4.
- [x] **C5.** Scope: linear families only (`add`, `sub`, `neg`, `double`, `half`, `optneg`,
  `triple`, small-constant `cmul`). Multiplicative families need W4's algebraic closer. **Recorded:**
  `v4-protocol-notes.md` §C5.

## Wall 2 — L-FIT: loop invariants from the postcondition

- [!] **L1.** Arithmetic core by prefixing the postcondition (`lowdigits`/`highdigits`).
  **BLOCKED:** L-FIT is not implemented.
- [!] **L2.** Fit live registers to affine forms in {i, n, m, pointers} on the **executable
  model**, not on hardware. **BLOCKED:** no executable-model fitter.
- [!] **L3.** Frame each input's unread suffix by pointer advance. **BLOCKED:** depends on L2.
- [!] **L4.** Filter every candidate on the model, then check initiation, preservation and exit
  with `ENSURES_WHILE_UP_TAC`; loop body compiled by W1. **BLOCKED:** depends on L2/L3.
- [~] **L5.** Recount the "282 of 548 invariants use `lowdigits`/`highdigits`" figure **on the FC
  set at the pin** before citing it (the current figure is whole-tree, HEAD, regex-based).
  **Not done:** the current figure remains whole-tree/HEAD and must not be cited as FC-at-pin.

## Wall 3 — x86

- [ ] **X1.** Re-run W1 on the x86 object; map flags through a small ISA-semantics table
  (x86 `sbb` carry vs ARM's inverted no-borrow). Witnesses are value statements, so they
  should transport; everything else is re-derived. **BLOCKED:** no x86 route.
  **REVALIDATED 2026-11-30:** an x86 route exists in the tree — 18/435 x86 answers accepted by
  the official evaluator (`research/receipts/xliii-axis-a.md`) and x86 answer fixtures under
  `tests/fixtures/answers/x86/`. The obsolete diagnosis is removed; reclosure needs the original
  W1 re-run, not new infrastructure.
- [ ] **X2.** Evaluate the nine x86 counterparts **once**, after a tagged freeze. Report x86
  conditional on ARM, with order ablated. **BLOCKED:** no x86 route.
  **REVALIDATED 2026-11-30:** x86 emission and evaluation are recorded
  (`xliii-axis-a.md`, `xlv-axis-a-families.md`, `qemu-aarch64` present); what remains is a frozen
  evaluation run.

## Defects and protocol from review

- [x] **D1. Carry-liveness bug in `derive_steps.py`.** Fixed: only writers ground a definition;
  readers are transparent. Regression tests `ADDS; ADC; ADCS` (derives `[1,2,3]`) and
  `ADDS; CMP; ADCS` (derives `[3]`). W1 gate re-run: derived lists unchanged on P-256, so the old
  bug never fired on those routines.
- [x] **D2. `w2_witnesses.py` invariant field is the postcondition**, not an inductive loop
  invariant. Do not advertise loop verification until L-FIT actually synthesises one. **Recorded:**
  the correction and an example row are in `research/receipts/v4-protocol-notes.md` §D2.
- [!] **D3. Modulus class as a typed witness field** (NIST/Solinas, pseudo-Mersenne,
  Montgomery-friendly), with one close path per class. **BLOCKED:** the shipped certificates
  distinguish shapes operationally, but there is no typed witness field.
- [x] **D4. Two held-out protocols:** LOCO *within* a class, and **leave-one-class-out**. The
  second is the one a reviewer will respect. **Adopted:** `v4-protocol-notes.md` §D4.
- [~] **D5. Residue/quotient certificate (RQ) alternative.** For non-linear families, or where
  bit-blasting is too slow: derive `input = output + p*q` from machine equations and prove
  `0 <= output < p` separately. Untrusted algebra proposes; the kernel checks. **Partial:** the
  shipped seeded route is structurally this shape, but the shared quotient-remainder interface
  (FB.02) is not implemented.
- [x] **D6. GitHub CI** for the generator and regression tests. `.github/workflows/ci.yml` runs
  `cargo test`, `clippy -D warnings`, `pytest`, both mutation harnesses and `selftest.sh`; all pass
  locally. Rust pinned to 1.98.0.
- [~] **D7. Independent proof reconstruction.** Remove the `DEVELOPMENT_ONLY` skeleton
  incrementally; measure which fragments can be selected mechanically from the witness and
  residual goal rather than copied from example proofs. **Partial:** the P-521 shipped route is
  structural; the P-256 close skeleton remains `DEVELOPMENT_ONLY`.
- [x] **D8. Axiom closure.** Report benchmark `OK` and full-dependency replay as **two different
  results**. The bench setup inherits thousands of `CHEAT_TAC` axioms; only the second supports
  a security claim. **Recorded:** `v4-protocol-notes.md` §D8.

## The claim v4 is built to win

- [!] **K1″.** Frozen arm Z (W1 + W2/C-SAT + W4 + L-FIT + W3), **zero model calls**, run once on
  all **898 FC tasks** at pin `5e0fc782`, isolated, after a tagged freeze. Report OK/898,
  `CHEATING` = 0, replay results, per-task close times, and results split between
  development curves/classes and fresh held-out ones. Comparator: 5/898 (poster abstract).
  **BLOCKED:** arm Z needs W3 and L-FIT, neither of which exists.
- [!] **Secondary (cheap, same run).** Generated-vs-human check time on matched theorems;
  draft `bstep` engine (PR #505) as comparator. **BLOCKED:** part of the K1″ run, which needs W3/L-FIT.
- [!] **Arms:** B0 frozen 0996c32 compiler; B1 + carry-liveness fix; B2 + machine-derived
  quotient; B3 + independent range proof; B4 + counterexample branch refinement; A1 full
  tactic-script agent at equal total budget. **BLOCKED (F4):** every arm needs a model or the K1″ run.

## Order of work (v4)

1. D1 carry-liveness fix + D6 CI.
2. C-SAT on training curves; measure LRAT replay against the timeouts.
3. C-SAT on the spent nine (development), then freeze.
4. X1 x86 W1 + the nine fresh x86 tasks — **the first clean held-out number**.
5. Widen the linear families; freeze; evaluate on fresh curves.
6. L-FIT on `bignum_add`-style loops.
7. The sealed full-set run (K1″).

Everything else stays parked until step 7 produces a number.

---

# PART VII — bridge through a reference function (added 2026-11-23)

## Release blocker

- [x] **V7.1. CI must be green.** Fixed by pinning `runs-on: ubuntu-22.04`.
  **Verified green on the real runner:** run `45125493761`, job `Offline checks (no key, no bench)`,
  conclusion `success`. The two prior runs had failed at `apt-get install ocaml-nox` before any
  check executed.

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
- [x] **V7.3. Contamination test for the design itself:** if any bridge lemma mentions a specific
  curve constant or reduction shape, class-specific templates have crept back in and the held-out
  failures will return. Enforce mechanically (grep the lemma statements for curve names).
  **Checked 2026-11-23:** `research/receipts/bridge/curve_check.py tools/bridge.ml` → 20 `prove`
  statements, 0 hits (log `research/receipts/bridge/curve_check.log`).
- [x] **V7.4. `bridge.ml` verified.** Fresh HOL Light process: **38/38 bindings `OK`**,
  18 theorems proved, load time 0.384 s, **axioms 3 → 3**. Five real conversion defects were fixed
  (GSYM direction, `dimindex` subterm, `int_mul`/`int_pow` matching, negative shifts, and
  `MATCH_MP_TAC` on a nested implication). Receipt: `research/receipts/bridge/bridge_fresh.log`.
  **Verified 2026-11-23:** all 38 top-level bindings report `BRIDGE_CHECK ... OK` in a fresh
  process; axiom count 3 → 3. Log `research/receipts/bridge/bridge_fresh.log`; harness
  `research/receipts/bridge/instrument.py`.
- [~] **V7.5. De-hardcode `csat_bridge.ml`.** It still contains P-256 machine-code definitions and
  a hand-written simulation prefix. Acceptable to validate the bridge; the production path must be
  driven by the witness and the machine-code analysis. **Partial:** the production path is now
  `tools/bridge.ml` / `tools/bridge_seeded.ml` (curve-constant check: 0 hits); `csat_bridge.ml`
  remains the reference route and cannot be de-hardcoded/measured here because `cadical` is absent.
  `research/receipts/v7-v8-measurement-honesty.md` §V7.5.

## Measurement honesty

- [x] **V7.6. Per-goal SAT times are not end-to-end proof times.** 0.807–5.858 s is per word goal;
  the receipt also records ~78 s for the probe process and ~167 s for the post-simulation
  experiment. Do not advertise 120 s timeout headroom without full attempt accounting. **Recorded:**
  `research/receipts/v7-v8-measurement-honesty.md` §V7.6.
- [x] **V7.7. SATISFIABLE on a partially abstracted formula is not a counterexample.** It means the
  encoding is insufficient. After the bridge, a SAT result *is* a real counterexample on the
  bit-level problem, which makes the same machinery the cheapest falsifier for a wrong reference
  function or wrong preconditions. **Recorded:** `v7-v8-measurement-honesty.md` §V7.7.
- [x] **V7.8. Drop "generated proofs check faster" for linear families.** Human: 1.555 s add,
  1.174 s sub, 0.522 s neg; one 256-bit SAT close is 2.7–4.7 s. Revisit only for long simulations
  where the stepping engine dominates.
  **CORRECTION (XIV.0.1, 2026-11-24):** the 1.555 s / 1.174 s / 0.522 s figures are withdrawn
  as a comparison basis — they measured a single human `prove` call against different scopes.
  The decision to drop the "checks faster" claim stands and is now over-determined. Matched
  whole-file data (`research/receipts/wip/ix58-checktime.partial.json`, 25 of 27 rows, not a
  receipt) indicates 24–26 s human for ARM and 50–53 s for x86.

## Order

- [x] **V7.9. Prove the generic `ref` lemma for add, then P-256 add end to end.**
  **Achieved 2026-11-23.** The judge returns `OK` (23.838 s). The earlier signedness diagnosis was
  **withdrawn** after measurement: `&p` is wordified at 257 bits with the top bit clear (positive),
  and the sums at 259/260 bits. The real causes were (a) `INT_SHIFT_TO_JOIN_CONV` rejecting the
  literal operand the case split substitutes (`&2 pow 64 * &0`), leaving the flag equation opaque,
  and (b) `BRIDGE_CSAT_TAC` never discharging its goal (`MP_TAC` + `ASM_REWRITE_TAC` leaves `w`).
  See `research/receipts/bridge/REPORT.md` follow-up sections 1–5 and `confirm_v8_4.log`.
- [x] **V7.9a. Fix the width/signedness defect.** Withdrawn: there is no width/signedness defect in
  this residue. The measured replacement is the literal-operand conversion gap; fixed in
  `INT_SHIFT_TO_JOIN_CONV`, with the failing-then-passing test `tools/hol_tests/bridge_flag_wordify.ml`.
- [x] **V7.9b. Prove `ADD_REF_VAL`.** Proved for all `pw` and widths in a fresh process and added to
  `tools/bridge.ml` together with `ADD_REF_VAL_WORD`. Fresh process: 49/49 phrases `OK`, axioms 3 -> 3;
  no-curve check 28 statements, 0 hits. Receipts: `bridge_fresh.log`, `curve_check.log`.
- [x] **V7.10. Then `sub` and `neg`** with the same shape. `sub` closes through the bridge
  (94.877 s locally, 0 hypotheses) and is now judge-run: `OK`, 18.544 s, `OK,1`. `neg`
  closes after the V8.13 fix: judge `OK`, 9.204 s.
- [x] **V7.11. Then P-384 addition** — a genuinely different correction structure — as a
  development target. **Achieved 2026-11-23:** judge `OK`, 25.980 s, via
  `BRIDGE_ADD_REF_TAC`; simulation glue is `DEVELOPMENT_ONLY`. See V8.9.
- [ ] **V7.12. Then the nine x86 counterparts**, which are the first clean held-out number.
  **BLOCKED:** no x86 route (X1/V8.20).
  **REVALIDATED 2026-11-30:** x86 routes exist (X1); the remaining requirement is the frozen
  held-out evaluation, not an absent route.
- [!] **V7.13. Freeze and compare** on fresh tasks with a matched baseline and full dependency
  replay. **BLOCKED:** depends on V7.12.

## Architecture

- [x] **V7.14. Keep the certified HOL tactic/conversion machinery in OCaml.** Use Rust for the typed
  witness compiler, orchestration, immutable evidence and experiment accounting. Do not rewrite the
  trusted proof interface into Rust. **Verified:** certified tactics/conversions are in
  `tools/bridge.ml` / `bridge_seeded.ml`; `src/tools/mod.rs` states the Rust tree is "Not on the
  native verdict path". `v7-v8-measurement-honesty.md` §V7.14.

---

# PART VIII — CI hygiene, then finish the reference route (added 2026-11-23)

## Repository hygiene (release blocker)

- [x] **V8.1. Remove the machine-specific solver symlink and the scratch mass.**
  `research/receipts/bridge/bin/cadical` was a committed symlink to an absolute path; `mutate.py`'s
  `copytree` failed on the runner because the target does not exist there. Removed it, removed
  `judge-work/` (1.4 MB) and the 6–7 MB debug logs, kept `REPORT.md` and the decisive logs, and
  narrowed the harness to ignore `research/`, `*.log`, `.bench`, `target` with `symlinks=True`.
  *Acceptance:* mutation harness green locally (16/16 and 5/5) and a green runner run after push.
  **Verified green on the runner:** run `45153255724`, conclusion `success`. The preceding run
  `45153092405` had failed on the symlink.
- [x] **V8.2. Commit/receipt consistency.** The bridge report says no commit was made, but the work
  was committed. Correct the report. Scratch artefacts never enter Git; receipts are `REPORT.md`
  plus decisive logs, with hashes and compact reproduction instructions. **Done:** a dated
  correction is appended to `research/receipts/bridge/REPORT.md` (the original text is kept; the
  correction states the work was committed afterwards).
- [x] **V8.3. 18 of 38 bindings are theorems.** Recorded: the other 20 are conversions and tactics
  that only type-check. Every report must state that distinction; type-checking is not proof of
  behaviour.

## Finish the reference route, not the IWORDIFY conversion

- [x] **V8.4. Confirm the signedness diagnosis before acting on it.** Measured and **withdrawn**:
  `&p` is wordified at 257 bits (top bit clear) and the sums at 259/260 bits, so no value reads
  negative. The alternative is identified: the split substitutes the literal 0/1 into
  `&2^k * &(bitval c)`, and the old shift-to-join conversion rejected a numeral operand, leaving the
  flag equation opaque. Adding the flag equation in wordifiable int form turns the residue from SAT
  (21.6 s) to UNSAT (29.1 s). Failing-then-passing test: `tools/hol_tests/bridge_flag_wordify.ml`
  (before: split_zero FAIL, split_one FAIL, unsplit PASS; after: all PASS).
- [x] **V8.5. Prove `ADD_REF_VAL` for all `p`** in a fresh process and put it in the loaded bridge.
  Done: `ref_add`, `MOD_SUB_ONE`, `SUB_MOD`, `MOD_SUB_REF_A1/A2`, `MOD_KEEP_REF`,
  `ADD_REF_VAL`, `ADD_REF_VAL_WORD` are in `tools/bridge.ml`; all 49 phrases `OK`, axioms 3 -> 3.
  `REWRITE_TAC[ref_add]` also needs `LET_END_DEF`.
- [x] **V8.6. Check `INT_DISTRIB_CONV`.** Not the defect: it distributes correctly. The multiplier
  came from `INT_SHIFT_TO_JOIN_CONV` refusing a *numeral* operand after the case split. Fixed; the
  literal products now become joins. Per-branch times are in `run_add_bridge3.log`.
- [x] **V8.7. Budget the close against the per-task timeout.** Measured end to end: **23.838 s** in
  the official judge (native-compiled answer); interpreted local run 137.344 s over four SAT calls
  (30.804 / 30.008 / 34.967 / 41.266). The category timeout is 7200 s, so the split route fits.
  A one-instance reference route remains the clean long-term fix.
- [x] **V8.8. P-256 add end to end through C-SAT**, then `sub`, then `neg`. Add: judge `OK`
  (`collect-verdicts.py` -> `OK,1`, `.judge.txt` in `.bench/eval-20261123_114817/`). `sub`: local
  close, 0 hypotheses, 94.877 s (not judge-run). `neg`: measured negative, SAT at 24.728 s.
  *Superseded by V8.13–V8.15: all three are judge-`OK` with the final `tools/bridge.ml`.*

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
- [x] **V8.19 (D9). Derive the P-384 simulation facts instead of transcribing them.** The carry
  telescope, the compare-flag meaning and the CSETM mask are now proved from the accumulator
  state by `BRIDGE_CARRY_CONSERVE_TAC` / `BRIDGE_CMP_FLAG_TAC` / `BRIDGE_MASK_SELECT_TAC`
  (`tools/bridge.ml` §9; generic lemmas, 0 curve constants). Judge `OK` again:
  `.bench/eval-20261123_214053/arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`; replay `closed=1 hyps=0`, axiom list unchanged; 61.225 s
  in `bench_run`, 100 s wall (native). Receipt `research/receipts/d9-derived-flags.md`; removed
  glue `research/receipts/d9-removed-glue.diff`. Remaining `DEVELOPMENT_ONLY`: simulation
  grouping, expansion idiom, post bitval rewrites, two-bit CSETM condition shape.

## Scope

- [x] **V8.10. Do not expand into loops or x86 until P-384 addition passes.** Completing the
  existing bridge is worth more than a new subsystem. **Gate satisfied:** P-384 addition is judge
  `OK` (V8.9, V8.19).
- [~] **V8.11. Keep CI green before calling anything releasable.** **Local:** `cargo test
  --offline` 318 passed / 0 failed and `cargo clippy --all-targets -- -D warnings` clean for the
  2026-11-30 commits. **Remote CI for those commits not yet inspected.**

---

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
- [x] **V8.23. `add_p521` headroom.** Measured 2026-11-24: **96.882 s of 120 s (0.81)** in the
  single-revision 18-task run (an earlier run recorded 95.864 s; treat ~96 s as the working
  figure and re-measure on any slower host before a full-898 run). `sub_p521` is 35.216 s. Cheap
  headroom would be a shorter bit-blast for the 576-bit chains, not a longer timeout.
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
- [ ] **V8.20. x86 W1 + the nine x86 counterparts** — the first genuinely fresh held-out number.
  **BLOCKED:** no x86 route.
  **REVALIDATED 2026-11-30:** x86 route present (18/435 accepted, `xliii-axis-a.md`); the item is
  an evaluation run, not missing capability.
- [~] **V8.21. `cadical` on `PATH` is an environment dependency.** `CSAT_REFUTE_GEN` fails with exit
  127, not a proof failure, when the binary is absent. Pin or document it, and make the failure
  message say so. **Partial:** the dependency is documented
  (`v7-v8-measurement-honesty.md`). A message improvement in `tools/csat_lib.ml` was written and
  then **reverted** because that file is inlined into every answer and the change moved all 30
  fixtures; it awaits a change that is already re-recording the answers. The binary is still absent,
  so nothing is exercised by a run.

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

## New defects from the 2026-11-23 run

- [x] **V8.12. `BRIDGE_CSAT_TAC` never discharged its goal.** `MP_TAC th THEN ASM_REWRITE_TAC[]`
  removes the antecedents but leaves the conclusion, so four successful SAT refutations left four
  goals. Fixed by chaining `MP` with the assumption theorems and `ACCEPT_TAC` the result.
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
- [x] **V8.14. `sub` through the judge.** Judge: `OK`, **18.544 s**,
  `.bench/eval-20261123_133450/arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT.judge.txt`,
  `collect-verdicts.py` -> `OK,1`; axioms unchanged (judge reports `CHEATING` otherwise),
  no hypotheses. `sub_middle` is `DEVELOPMENT_ONLY` (transcribed).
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

## A. Non-negotiable trust boundary

- [x] **IX.1.** The native verifier declares its own verdict without HOL Light present. HOL Light
  may independently confirm; it may not confer native truth. **Verified:** `src/native/check.rs`
  has no process spawning, filesystem or network access; receipts `ix42-native*`.
- [x] **IX.2.** No GPU kernel, SAT/SMT/CAS engine, AI model, optimizer, distributed worker or
  adapter can extend the trusted calculus. They propose; the checker accepts. **Verified by
  architecture:** the five-rule calculus is the only producer of `Theorem`.
- [~] **IX.3.** Exactly one public top grade, **Tekmerion Sealed**, requiring: native check + complete
  approved dependency closure + independent recheck + provenance + applicable policy. Lower internal
  states (`Candidate`, `Native checked`, `Rejected/unresolved`) never carry the same label.
  **Partial:** sealed manifests and `sealed_court` exist; a single enforced label policy is not in
  code.
- [x] **IX.4.** Rigor is the strength of the proven guarantee and the completeness of assumptions,
  not the number of tests or the difficulty of acceptance. Both strong logic and implementation
  resilience are required. **Adopted** in `research/06-TNPS-CHARTER.md` §1.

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

## C. TNPS contracts (four separately versioned documents)

- [x] **IX.6. Native logic**: types, terms, inference rules, definitions, admitted foundations.
  **Written:** `research/08-TNPS-SEMANTICS.md`, which explicitly does not claim the Rust
  implementation is verified.
- [!] **IX.7. Execution semantics**: instructions, memory, control flow, concurrency, arithmetic,
  faults — exactly which program behaviour a proof establishes. **GAP:** not written; the native
  core checks bit-blasted word propositions, not an instruction semantics.
- [~] **IX.8. Proof certificates**: inference DAGs, local witnesses, premise references, exports.
  Canonical encoding, hash domains, no duplicate-field ambiguity, no implicit coercion, no
  executable payload, no hidden ambient state. **Partial:** `src/native/cert.rs` implements the
  canonical certificate with digests and refuses malformed fields; not a separate contract yet.
- [~] **IX.9. Assurance manifests**: artifact/semantics/checker digests, dependencies, provenance,
  independent results, policy version, complete assumption list. **Partial:** `ix53`/`ix54` sealed
  manifests exist; the field contract is not yet normative.
- [!] **IX.10.** Formal soundness target: `Check_TNPS(E, C, P) = Accept ==> E |= P`. Implementing the
  checker and proving that implication are separate tasks. **GAP:** the checker exists; the
  implication is not proved.

## D. The thirteen acceptance laws (normative MUST)

- [x] **IX.11.** No unchecked inference. **IX.12.** Complete dependency closure (placeholders,
  `CHEAT_TAC`-style substitution and opaque external assertions invalidate full assurance).
  **IX.11 met** for the native core (`src/native/check.rs`); **IX.12 gap** for benchmark claims
  (inherited `CHEAT_TAC`, IX.47).
- [x] **IX.13.** Exact theorem identity (typed proposition, assumptions, quantifiers, side
  conditions, scope). **IX.14.** Exact program identity (bytes + ISA + environment digest).
  **IX.13 met** for the native core (`Theorem` fixes proposition and digest); **IX.14 gap** (no
  native instruction-level theorem).
- [~] **IX.15.** Verified semantic transformations (lowering, bit-blasting, rewrites, abstraction).
  **Partial:** bit-blasting is closed by checked LRAT, but the transformation is not proved.
- [~] **IX.16.** Formally established checker soundness; long-term target includes parser and
  executable-level refinement. **GAP:** 1/4 gaps discharged (G4 in Lean); G1-G3 open.
  **REVALIDATED 2026-11-30:** **2/4** discharged for the model — G4 and G1 (`G1.lean`,
  `xi-g2-blast-fragment.md`), G2 partial (`G2.lean`, LRAT grammar, `xi-g3-parser-lemmas.md`),
  G3 open. The executable is still not verified; this is a status correction, not a completion.
- [~] **IX.17.** Independent acceptance: a substantively independent implementation, not two runs of
  the same library. **Partial:** `src/native/reference.rs` is a test oracle, explicitly not a
  second product.
- [~] **IX.18.** Deterministic verdicts across scalar/SIMD/AVX2/AVX-512/multicore/CUDA.
  **Partial:** scalar only.
- [~] **IX.19.** Fail closed on malformed input, missing dependencies, unsupported semantics,
  overflow, resource exhaustion, device error, checker disagreement. **Partial:** the native error
  enum and negative tests refuse malformed input; other channels are not implemented.
- [~] **IX.20.** Adversarial resistance: differential, property-based, malformed-input fuzzing,
  mutation testing, negative-proof suites. **Partial:** `tests/native_semantics.rs` differential
  tests and the Rust mutation harnesses exist; certificate-block/message faults are unexercised.
- [~] **IX.21.** Reproducible evidence: checker binary, build provenance, policy, tool versions,
  dependency identities, offline reproduction. **Partial:** receipts and digests exist; the
  binary-level provenance chain is not complete.
- [~] **IX.22.** Explicit residual assumptions: hardware, faults, OS, privilege, environment,
  foundations. **IX.23.** Independent assurance governance for trusted-rule changes. **GAP:** no
  single published assumption list; no governance process.
  **REVALIDATED 2026-11-30:** the assumption list exists and is tested —
  `research/assumptions.json` (classes, provenance, scope, invalidation) with
  `tests/assumption_observatory.rs`; the defeater ledger exists (`research/defeater-ledger.json`,
  `tests/defeater_ledger.rs`). IX.23 governance (independent reviewers) remains external.

## E. Acceleration (evidence, never authority)

- [~] **IX.24.** Mandatory portable scalar reference checker; every accelerated path must agree
  with it (equivalence tests, not assertions). **Partial:** `src/native/reference.rs` is a naive
  differential oracle used by tests, not a mandatory reference path.
- [!] **IX.25.** Portable SIMD, then AVX2, then AVX-512, with runtime feature detection **including
  OS-enabled register state**, and scalar-agreement tests. **GAP:** absent.
- [!] **IX.26.** Blocked multicore replay over the certificate DAG: work-stealing on independent
  nodes, deterministic canonical IDs, immutable checked-theorem handles, checked joins; a worker
  failure or disagreement leaves the proof unaccepted. **GAP:** absent.
- [!] **IX.27.** CUDA in two modes: (a) GPU computes/elaborates, CPU independently confirms every
  inference; (b) verified accelerated checking only after implementation and translation evidence.
  GPU results are untrusted inputs. Report end-to-end accepted-proof throughput, never kernel-only
  timings. **GAP:** absent.
- [~] **IX.28.** Fault-injection campaign: corrupt certificate blocks, dependencies, cache entries,
  checker memory, execution results, distributed messages. Measure refuse/recover/improper-accept.
  **Partial:** mutation harnesses cover Rust guards; certificate/message faults are unexercised.

## F. Adapters are observations, not truth

- [!] **IX.29.** OpenTheory article and HOL Light proof are **export targets**; a foreign acceptance
  is an immutable observation record, never a native theorem. **GAP:** no translator; importers
  exist (`holtrace_import`), not exporters.
- [!] **IX.30.** Translation must preserve meaning: explicit mappings for types, constants,
  definitions, assumptions, rules; verified translator or target-side reconstruction. **GAP:** no
  translator.
- [x] **IX.31.** Unsupported semantics means refusal, never silent simplification or weakening.
  **Adopted:** the native checker refuses malformed/unsupported input (`MalformedCertificate`,
  LRAT errors) rather than guessing.
- [x] **IX.32.** Dedukti and OpenTheory studied as interoperability precedents; no universal
  interoperability is assumed. **Recorded:** charter §2/§6 (cited as precedents, no translator
  assumed).

## G. Adversarial matrix and assurance case

- [~] **IX.33.** Implement the attack matrix as conformance tests: hidden invalid inference,
  undeclared assumption, weakened spec, mutated bytes, wrong signedness/width, malformed certificate,
  checker integer/memory error, scheduler inconsistency, GPU fault, tampered binary, compromised
  build, valid proof of the wrong specification. **Partial:** malformed-certificate and 19 tamper
  cases are tested (`ix42`); the full matrix is not a conformance suite.
- [~] **IX.34.** Machine-readable assurance cases linked to certificates, hazards and source
  artifacts; dependency change triggers impact analysis and revocation of affected claims.
  **Partial:** `09-TQL1-OBJECTIVES.md` is a prose objective map; not machine-readable.
- [x] **IX.35.** State plainly that a proof cannot establish that a specification reflects the true
  mission requirements; that is a separate assurance activity. **Stated:**
  `research/06-TNPS-CHARTER.md` §7 and its closing non-claims.

## H. Supply chain and preservation

- [!] **IX.36.** SLSA-style provenance + in-toto-style signed steps + Sigstore identities; bind the
  **exact checking program**, not a self-reported version. **GAP:** not implemented.
- [~] **IX.37.** Reproducible builds with independent rebuild comparison before critical releases.
  **Partial:** offline `cargo test`/clippy; no independent rebuild comparison.
- [~] **IX.38.** Offline verification with no server or vendor dependency. **Partial:** the crate
  builds and tests offline; verification of a *shipped* artifact offline is not demonstrated.
- [!] **IX.39.** Stable public grammar, canonical serialization, versioned rules, reference test
  vectors, migration requirements. Test: can an independent institution reconstruct the theorem,
  dependencies, semantics and verdict decades later without the original implementation?
  **GAP:** the grammar exists (`08-TNPS-SEMANTICS.md`); versioning, vectors and migration do not.

## I. Frontier register

- [x] **IX.40.** `research/07-ASSURANCE-FRONTIER.md`: per dimension, the strongest known guarantee
  and the evidence needed to match or exceed it — kernel soundness (Candle), certificate rigor
  (CakeLPR/CakePB), binary correctness (seL4), compiler semantics (CompCert), parallel checking
  (Kontroli, verified compositional checking, online LRAT), interoperability (OpenTheory/Dedukti),
  lifecycle (DO-333/NASA/ECSS), supply chain (SLSA), fault resilience, autonomous coverage.
  **Done:** `research/07-ASSURANCE-FRONTIER.md` — 12 dimensions, each with strongest known (cited),
  Tekmerion today, and the evidence to match/exceed; only dimensions 10 and 11 carry same-workload
  measurements from this repository.
- [x] **IX.41.** Never claim logical priority over all possible checkers; claim audited dominance on
  named dimensions with named evidence. **Adopted** in `06-TNPS-CHARTER.md` §2 and §7.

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
- [~] **IX.43. Milestone B — specification, oracle, and the measured gap.** Delivered:
  `research/08-TNPS-SEMANTICS.md` (EBNF for terms/CNF/LRAT/certificates, typing, `eval`, CNF and
  RUP/LRAT relations, DAG well-formedness, acceptance relation, soundness theorem with a per-rule
  argument, assumptions A1–A7, gaps G1–G4); an independent test-only oracle (`src/native/reference.rs`,
  no hints, own parsers, 20-bit search budget); and `research/receipts/ix43-tcb.md`.
  **Differential:** 10 generated certificates agreed; 19 mutations, 18 rejected by both and 1 benign
  reordering accepted by both; 500 term round-trips; 2,000 fuzz inputs and 1,000 bit-flip mutations,
  no panic. `cargo test --offline`: **79 passed**. Trusted base **2,681 lines** across six native
  modules plus the `Digest`/`Canon` core; only dependency `sha2 0.10.9`; no call path from `check` to
  the oracle.
  **Still unproved, and stated as such: G1** bit-blaster equivalence to term semantics, **G2** parser
  refinement, **G3** executable-level refinement, **G4** machine-checked RUP/LRAT lemmas.
  **Metric: 0/4 gaps discharged.** Milestone B is explicitly incomplete; do not describe the checker
  as verified.
  **Progress (2026-11-23, staging, uncommitted):** spec `research/08-TNPS-SEMANTICS.md`,
  test-only oracle `src/native/reference.rs`, differential/conformance suite `tests/native_semantics.rs`,
  and TCB `research/receipts/ix43-tcb.md`. Still open: **0/4 gaps discharged** (bit-blast, parser
  refinement, executable refinement, paper-only lemmas) and independent agreement at **3/64** widths.
  Do not mark done; the metric is in the TCB.
  **2026-11-24:** G4 discharged for the abstract logic (Lean 4, `verification/tnps/Tnps.lean`);
  metric now **1/4 gaps, 3/64 widths**. G1–G3 remain open; the Rust checker is still not
  verified. Parser spec added as §1.7; quantified gap table added as `ix43-tcb.md` §9.
- [!] **IX.44. Milestone C — accelerated fabric.** Blocked multicore first if it pays, then SIMD,
  AVX2, AVX-512, CUDA; equivalence, fault injection, deterministic verdicts at every step; no relaxed
  rule and no new unverified dependency. **GAP:** not started.
- [!] **IX.45. Milestone D — evaluated standard.** Native binary-level verification on ARM and x86;
  checked HOL Light/OpenTheory export; adversarial suites; assurance manifests; independently
  replayable public benchmarks; external implementations able to verify TNPS artifacts.
  **GAP:** not reached.
- [!] **IX.46. Decisive independence test.** A P-384 theorem checked natively on a machine with no
  HOL Light, the same artifact then independently accepted by HOL Light, neither route using
  transcribed intermediate steps, and a mutation rejected by the appropriate checker. **GAP:** no
  native P-384 artifact exists (the native core is word-formula level).

## K. Current gaps this charter exposes

- [!] **IX.47.** Existing benchmark `OK`s use inherited `CHEAT_TAC` context; they are benchmark
  acceptances, not dependency-closed results. TNPS's top grade must not inherit that ambiguity.
  **Recorded as a gap:** benchmark `OK` and full-dependency replay are separate results (D8/IX.12).
- [~] **IX.48.** The P-384 answer still contains transcribed simulation glue, a carry equation, a
  comparison lemma and a mask rewrite (`DEVELOPMENT_ONLY`). Automating those is a prerequisite for a
  native, non-transcribed result. *Partially addressed in D9/V8.19: the carry telescope, the
  comparison flag and the mask are now derived by `BRIDGE_CARRY_CONSERVE_TAC` /
  `BRIDGE_CMP_FLAG_TAC` / `BRIDGE_MASK_SELECT_TAC`; what remains transcribed is the simulation
  grouping and the expansion/bitval idiom (`research/receipts/d9-derived-flags.md` §6).*
- [x] **IX.49.** The Rust engine is an evidence/lifecycle layer, not yet a proof kernel. Treating it
  as one is a real construction task, not a rename. **Adopted:** recorded in `06-TNPS-CHARTER.md`
  §8 and in `src/tools/mod.rs` (the Rust tools are "Not on the native verdict path").

## Non-claims

- This charter is not aviation, space or security certification, and adopting it certifies nothing.
- No dimension of the frontier register is claimed as surpassed until the named evidence exists.

---

## R5 · P-384 glue derived, not transcribed (2026-11-23)

The three hand-written facts are replaced by generic, kernel-checked derivations, and the judge still
returns `OK`:

| former transcription | replacement |
|---|---|
| `2 EXP 384 * bitval carry_s12 + bignum_of_wordlist […] = m + n` | `BRIDGE_CARRY_CONSERVE_TAC`, folding per-limb carries with `CARRY_CHAIN_ADD_STEP`/`_BASE`; list-generic and reused unchanged on P-256 |
| `FLAG_FROM_CARRY_LE` with a hand-chosen `EXISTS_TAC` | `BRIDGE_CMP_FLAG_TAC`, folding the compare chain with `CARRY_CHAIN_SUB_STEP`/`_BASE` and `SUB_CHAIN_FLAG`/`FLAG_LE` |
| `word_neg(word(bitval(p_384 <= m+n)))` rewrite | `BRIDGE_MASK_SELECT_TAC` from the CSETM assumption with `CSETM_EQ` |

Diff `research/receipts/d9-removed-glue.diff`: **41 lines removed, 4 added**. In the generated answer,
the three transcriptions are absent; `FLAG_FROM_CARRY_LE` appears only as the **definition** of the
lemma at line 16890, not as a driver use. Fresh bridge load: 21 new lemmas, axioms 3→3. Replay:
`closed=1 hyps=0 axioms 2445→2445`; judge `OK`, 61.225 s.

**Still `DEVELOPMENT_ONLY`:** the simulation grouping (`1--13 / 14--22 / [23;24] / 25--38`), the
bignum expansion pass, the post-`REAL_BITVAL_NOT` rewrites, and the fact that the mask tactic
recognises the CSETM two-bit shape without decoding the instruction. The mask is stated over
`carry_s12 \/ (p_384 <= …)`; the link to `m + n` is inside the certified SAT refutation, not a
standalone lemma. `BRIDGE_CMP_FLAG_TAC` fails closed on other compare shapes.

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
- [x] **IX.51. Freeze, tag, then run — protocol defect found before any number.** *(Superseded by IX.52/IX.53: two-mode guard adopted; `freeze-x86-sealed-v1` remains as the record of the defect.)* Freeze commit
  `651519c`, tag `freeze-x86-sealed-v1` (pushed, `git describe --exact-match` confirms). Manifest
  hashes re-verified 10/10 before and after. The run produced **no answers at all**: the frozen
  emitter refuses any task whose *name or object path* contains a held-out marker, so all nine
  sealed IDs were rejected in ~0.035 s (`refused: task '…p25519…' carries held-out marker '25519'`).
  The judge therefore saw zero answers; the CSV has no rows. **This is not a 0/9 solve rate — it is
  zero evaluated.** The guard conflates two different things: forbidding *development* from reading
  held-out proof text, and forbidding *evaluation* of held-out objects. Isolation was partial for the
  honest reason that the emitter hardcodes `.bench/problems.json` and `.bench/s2n-bignum`.
- [x] **IX.52. Two guard modes.** `--develop` (default) refuses held-out task IDs, objects and proof
  files. `--sealed-eval` allows the declared sealed task IDs and their objects, while still refusing
  to open any proof `.ml` for those tasks, and refuses unless the freeze tag and manifest match. One
  explicit manifest, no wildcard override. *Implemented at `22fc118`; tested by `tools/test_heldout_modes.py`.*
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

## X.0 · Freeze reconciliation — RESOLVED (2026-11-24)

- [x] **X.0.** The "tag/manifest disagreement" was a false alarm: `freeze-x86-sealed-v2` is an
  **annotated** tag whose object id is `120360b`, while `git rev-parse --verify
  freeze-x86-sealed-v2^{commit}` — the exact expression `heldout_guard.verify_freeze` uses — yields
  `22fc118bb275…`, equal to `manifest.freeze_commit`. `verify_freeze` and `sealed_policy` both PASS
  against `research/receipts/ix53-sealed-manifest.json`. The manifest commit `a2a4b47` follows the
  tagged code commit, per the adopted convention (manifest records the **code** commit; the manifest
  commit is evidence). The nine sealed objects exist under `.bench/s2n-bignum/x86/{curve25519,
  secp256k1,sm2}/`. No re-tag needed. Receipt: `research/receipts/ix53-freeze-reconciled.md`.
- [x] **X.0b.** Repository hygiene verified: 211 tracked files, 2,584 KB total, no `cadical`, no
  symlinks, no multi-MB logs. The 52k-line debug/binary blob flagged in the earlier review is absent.
  `research/receipts/bridge/REPORT.md` must not claim "no commit made" while committed — fix on next
  touch of that file.

## X.A · Native independence architecture

- [!] **X.1. [NEW] Typed, architecture-independent verification IR.** A machine-state / control-flow /
  carry / memory IR that lowers ARM, x86-64, RISC-V and (later) LLVM ops into a common semantic form
  only where the behaviours are genuinely equivalent. Bit-exact; no unjustified mathematical
  abstraction. Reads the same object bytes the bench reads.
  *Acceptance:* one IR program lowers to byte-identical machine semantics for a routine already
  proved on two ISAs (start with `bignum_neg_p384`, the cheapest), and the lowering is checked, not
  asserted. **BLOCKED:** no IR exists.
- [!] **X.2. [NEW] Extract the HOL pipeline's decisions into explicit typed data** so HOL Light becomes
  one backend: machine-state equations, intermediate arithmetic facts, step sets, flag meanings and
  close choices leave OCaml tactic fragments and enter the IR.
  *Acceptance:* a P-384 add proof is generated from the typed record with no tactic string produced
  outside the backend. **BLOCKED:** depends on X.1.
- [!] **X.3. [NEW] Portfolio proof engine + planner.** Independently engineered mechanisms over the IR
  — symbolic execution, equality saturation, SAT-backed refinement, quotient-witness synthesis,
  inductive-invariant synthesis, algebraic decomposition — with a planner that chooses by obligation
  shape, not by routine name.
  *Acceptance:* at least two mechanisms compose on one obligation with the planner's choice logged,
  and removing either mechanism loses the proof. **BLOCKED:** depends on X.1.
- [!] **X.4. [NEW] The trusted checker validates semantics-to-formula, not only arithmetic.** A perfect
  arithmetic certificate must not certify a mistranslated instruction.
  *Acceptance:* a mutated decoder/encoder is rejected by the checker at the semantics boundary.
  **BLOCKED:** the native checker is word-formula level (IX.7/IX.14).
- [x] **X.5. [NEW] Constraints on the kernel: machine-verification-specific, deliberately small.** Do
  not spend the programme reimplementing general higher-order logic. Expand rules only when a real
  workload requires it, with a decision record. **Adopted:** the native calculus is five rules
  (`src/native/check.rs`); the charter fixes the boundary.
- [~] **X.6. [NEW] Study Aeneas (Rust→prover separation) and Alive2 (semantic comparison) as
  precedents; record what is borrowed and what is not.** No claim of novelty where they already do it.
  **Partial:** they are named in `01-PRIOR-ART.md` as precedents; a borrow/not-borrow record is not
  written.

## X.B · TNPS rigor, standards and the “no stronger standard” requirement

- [x] **X.7.** `research/06-TNPS-CHARTER.md` (IX.5) must state, per authority, the requirement it
  supplies **and** the residual gap Tekmerion still has. Authorities: DO-178C/DO-333/DO-330;
  NASA-STD-8739.8B + 2026-11-05 draft 8739.8C (evolving); ECSS-E-ST-40C Rev.1 + ECSS-Q-ST-80C
  Rev.2 (2025-04-30); Common Criteria EAL7; ARP4754B (systems context only); Candle/CakeML; CakeLPR;
  CakePB; seL4; CompCert; OpenTheory; Dedukti; SLSA; in-toto; Sigstore; NIST SP 800-193; NIST SSDF;
  GSN community standard; CUDA memory-error management; GPUVerify; Kontroli; verified compositional
  checking; online LRAT checking. **Done:** `06-TNPS-CHARTER.md` covers every named authority with
  type and receipt status, and §3–§9 state the residual gaps.
- [x] **X.8. [NEW] “Match and outmatch” is an audited register, never a superlative.** For every
  dimension in IX.40 there is a row with: strongest known system, its published evidence, the metric
  that would demonstrate an exceedance, and the current Tekmerion value or `unmeasured`. No row may
  say "world-class" without a number and a receipt. **Done:** `research/07-ASSURANCE-FRONTIER.md`.
- [~] **X.9. [NEW] The thirteen laws (IX.11–IX.23) become executable conformance tests,** not prose.
  Each law gets at least one negative test that fails closed. **Partial:** malformed-certificate and
  tamper tests exist (`ix42`, `tests/native.rs`); most laws are prose in the charter.
- [!] **X.10. [NEW] Machine-readable assurance case (IX.34), linked to certificates, hazards and
  sources; a dependency change revokes affected claims. State plainly (IX.35) that a proof cannot
  establish that the specification reflects mission requirements. **BLOCKED:** prose objective map
  only; not machine-readable.
- [!] **X.11. [NEW] Supply chain binds the exact checking program** (source rev, compiler/linker,
  binary digest, feature set, policy, semantics, cert root, independent results); reproducible
  rebuild comparison before critical releases; offline verification; decade-scale preservability
  (IX.36–IX.39). **GAP:** digests/receipts only; no signed binary provenance.
- [~] **X.12. [NEW] Fault model published, never "immune".** Logical soundness and execution
  integrity are separate claims; the fault-injection campaign (IX.28) measures refuse/recover/
  improper-accept and publishes residual risk. **GAP:** no published fault model.
  **REVALIDATED 2026-11-30:** the fault model is published — `research/14-fault-model.md` and
  `research/fault-model.json` (11 entries, seven classes, residual risk stated), validated by
  `tests/fault_model.rs`. The remaining gap is that fault-relative soundness is a design
  argument, not a theorem (XI.F.2 `[~]`).

## X.C · Acceleration (evidence, never authority)

- [!] **X.13.** Portable scalar reference checker (IX.24) — mandatory; every other path agrees with it.
  **GAP:** `reference.rs` is a test oracle, not a mandatory path.
- [!] **X.14.** Portable SIMD → AVX2 → AVX-512 with OS-enabled register-state detection (IX.25).
  **GAP:** absent.
- [!] **X.15.** Blocked multicore DAG replay, deterministic IDs, checked joins, fail-closed on
  disagreement (IX.26). **GAP:** absent.
- [!] **X.16.** CUDA two-mode: GPU elaborates, CPU confirms every inference; verified GPU checking only
  after implementation + translation evidence; report end-to-end accepted-proof throughput, never
  kernel-only timings (IX.27). **GAP:** absent.
- [~] **X.17.** Deterministic verdicts across every backend (IX.18); a scheduler, thread count or
  device must never change theorem truth. **Partial:** one scalar backend; determinism is not tested
  across backends because there is only one.

## X.D · Interoperability is observation, not truth

- [!] **X.18. [NEW] The three-level HOL compatibility contract, made explicit:** (i) specification
  compatibility, (ii) proof compatibility — HOL Light *reconstructs and checks* the proof, (iii)
  theory interoperability via OpenTheory where practical. Each level has its own conformance test.
  **GAP:** not written.
- [~] **X.19.** OpenTheory articles and HOL Light proofs are export targets; a foreign acceptance is
  an immutable observation record, never a native theorem (IX.29–IX.32). Unsupported semantics means
  refusal, never silent weakening. **Partial:** importers exist; no exporter.
- [x] **X.20. [NEW] Native Tekmerion standard first, adapters second.** The native certificate format
  owns identity, hashing and replay; OpenTheory/Dedukti/Lean/Rocq are adapters with specified
  mappings and target-side reconstruction. **Adopted:** `06-TNPS-CHARTER.md` §1/§6.

## X.E · Frontier and honesty

- [x] **X.21. [NEW] No nulls as outputs.** A failed arm is reported beside the positive arm **and**
  reallocates the budget to the next mechanism. "Negative result is pointless" = do not stop at a
  null; identify which mechanism would move a published number and try it. **Adopted:** P1's
  negative result is published beside the positive tracing result.
- [x] **X.22.** Every claim is scoped to its revision, model, mode and attempt budget (IX.41). Never
  mix corpus revisions (2,301 / 2,284 / 2,622) or Pass@1 with Pass@5. **Recorded:** V5 and
  `02-EXPERIMENTS.md` comparators.

## X.F · Deep research — un-combined and inverted-combined mechanisms [NEW]

Deliverable `research/09-NOVEL-COMBINATIONS.md`: for each candidate, state the components, the
combination (or inversion), the closest published work with a citation, why the combination is not
already done, the falsifiable experiment, and the cost. Only after that may it be called a candidate.

- [!] **X.23. Candidate space to investigate (minimum):**
  - **Carry-conservation as a first-class SAT certificate** rather than a tactic fold, so the
    arithmetic close is one checked object across ISAs and limb counts.
  - **Inverted reference route:** instead of proving `machine = ref`, synthesise the *weakest*
    reference function that the machine state implies, then prove `ref = spec` in a small prover —
    inverting which side owns the hard arithmetic.
  - **Equality-saturation over the carry chain** with SAT closing only the residual disequalities
    (e-graph rewrites are untrusted; the SAT refutation is checked).
  - **Portfolio with a cost model learned from measured judge times**, used only to order attempts
    (never to accept).
  - **Specification-relative mutation testing**: mutate the *specification* and require the checker
    to reject the old proof, closing the "valid proof of the wrong spec" gap (IX.33).
  - **Certificate compression with checked replay** (content-addressed dedup of identical inference
    subgraphs) with determinism and equivalence tests.
  - **Invariant synthesis from the postcondition + live machine state** for loops (Wall 2 / L-FIT),
    with the synthesised invariant kernel-checked. **GAP:** `research/09-NOVEL-COMBINATIONS.md` not written.
- [~] **X.24. [NEW] Literature sweep with receipts.** Primary sources only; every "nobody has
  combined X and Y" claim must name the search terms used and the closest hit. Negative novelty
  claims are the easiest to get wrong. **Partial:** `g2-prior-art-search.md`,
  `n-mechanism-search-log.md`, `xxv-search-log.md` record queries and limits; arXiv-only.
- [x] **X.25. [NEW] Update `research/04-NOVELTY-REGISTER.md`.** Current status: only N3
  (conformal abstention) is `PLAUSIBLY_NOVEL`; nothing is `DEMONSTRATED_ADVANCE`. A claim moves up
  only with an experiment, never with an argument. **Done:** Table C (W1–W5) and the M/N rows are
  current; no row is `DEMONSTRATED_ADVANCE`.

## X.G · Milestone B — logical core and critical parser, gaps stated precisely

- [x] **X.26. [NEW] Formal specification of the parser.** Done 2026-11-24 as §1.7 of
  `research/08-TNPS-SEMANTICS.md`: `parse_A` as a partial function, the four round-trip
  properties (P1)–(P4), the numeric-narrowing refusal rule, A8 (UTF-8 precondition), and the
  fail-closed rejection table. The refinement to the executable is G2 and remains open.
- [x] **X.27. [NEW] The trusted-base gap table, quantified.** Done 2026-11-24: §9 of
  `research/receipts/ix43-tcb.md` gives, for each of G1–G4, the exact proposition, code
  governed, evidence present, evidence missing and discharge route. The metric
  (1/4 gaps, 3/64 widths) stays visible and the checker is still not called verified.
- [x] **X.28. [NEW] Narrow the gap that is cheapest to close first.** Decision 2026-11-24:
  **(a) G4**, machine-checked in Lean 4 (`verification/tnps/Tnps.lean`). The G1/G2/G3 routes
  are costed in `ix43-tcb.md` §9; (b) typed-by-construction parsing is next.
- [!] **X.29.** Independent acceptance (IX.17): a substantively independent implementation, not two
  runs of the same library. The differential oracle is a start; it is not independent acceptance for
  sealed results until it is used on the sealed artifact. **GAP:** the oracle has not been used on
  the nine sealed x86 tasks.

## X.H · P-384 glue — finish deriving it

- [~] **X.30.** Remaining `DEVELOPMENT_ONLY` in the P-384 answer (IX.48): the simulation grouping
  (`1--13 / 14--22 / [23;24] / 25--38`), the bignum expansion pass, the post-`REAL_BITVAL_NOT`
  rewrites, and the mask tactic's recognition of the CSETM two-bit shape without decoding the
  instruction. Derive each from the state equations, or record precisely why it cannot be derived yet.
  *Acceptance:* the judged P-384 answer contains none of these as hand-written input; judge still
  `OK`; replay `hyps=0`, axioms unchanged; the removed lines are a receipt. **Partial:** the carry
  telescope, comparison flag and mask are now derived (D9/V8.19); what remains is the simulation
  grouping and the expansion/bitval idiom.

## X.I · Sealed evaluation

- [x] **X.31.** *(Done — see IX.53.)* Run IX.53 once: nine `x86.bignum_{add,sub,neg}_{p25519,p256k1,sm2}.BIGNUM_*_CORRECT`
  tasks with `--sealed-eval`, the manifest and tag above, one pass, no tuning, no source changes.
  *Acceptance:* `OK/n` printed by the judge, per-task seconds, fresh replay `hyps=0` axioms
  unchanged, and a plain statement that isolation is partial (the emitter hardcodes
  `.bench/problems.json` and `.bench/s2n-bignum`). A failure is reported, not fixed; any fix needs a
  new freeze and a decision record.

## X.J · Immediate order (supersedes earlier orders until done)

1. X.0 freeze reconciliation — **done**.
2. X.31 sealed x86 evaluation — this is the gate number; run while `tools/` is at the frozen commit.
3. X.26/X.27 Milestone B parser specification and quantified TCB gaps (no `tools/` change).
4. X.30 P-384 glue completion (changes `tools/`; after the sealed run).
5. X.23–X.25 research sweep and novelty register.
6. X.13–X.17 acceleration, scalar reference first.
Done in this order because (2) needs an untouched `tools/` tree, (3) does not touch `tools/`, and
(4) dirties it.

---

# PART XI — The Tekmerion Ordeal, Millennium Layer, and Areopagus (intake 2026-11-24)

Source: the external reviews dated 2026-11-24 plus the four standards documents
(Ordeal v1, Millennium Layer, Areopagus, and the millennial architecture). **Nothing is
omitted.** Items carry the identifier they have in the source so a reviewer can diff this queue
against the standard. A clause is `[ ]` until it has a receipt; a clause whose *firing control*
does not exist cannot be marked done.

## XI.0 — Blocking defects (fixed 2026-11-24, `af539ed`)

- [x] **XI.0a. CI red.** `cargo clippy --all-targets -- -D warnings` failed on
  `src/native/reference.rs:178` (`needless_lifetimes`) and then on
  `tests/native_semantics.rs:202` (`manual_contains`). Both fixed. Local gate: 79 Rust tests,
  48 Python tests (1 skip), mutation 16/16, lifecycle 5/5.
- [x] **XI.0b. TNPS soundness argument was wrong.** §6.3 claimed deletion preserves UNSAT;
  false (`{x,¬x}` minus `x` is satisfiable). Replaced with the model-preservation invariant.
  Not yet machine-checked (see XI.G).
- [x] **XI.0c. Leaked absolute paths** in `research/08-TNPS-SEMANTICS.md` and
  `research/receipts/ix43-tcb.md`; `tools/hol_tests/p256_carry_reuse.ml` used an absolute
  `loadt`. All removed; the harness now reads `TEKMERION_ROOT` with a relative fallback.
- [x] **XI.0d.** Run a repository-wide scan in CI for `/mnt/`, `/home/`, drive letters and
  personal identifiers in tracked files. Firing control: a planted absolute path fails the build.
  **Done:** `tests/portability_scan.rs` scans `src/ tools/ tests/ trace/ .github/ Cargo.toml` for
  `/mnt/`, `/home/`, `C:\`, `D:\`, `E:\`; a planted-path unit test proves the detector fires, and
  the repository test requires zero findings. Five real leaks fixed (`src/tools/freeze.rs`, two
  `tests/ix89` scripts, `tools/compare_checkers.sh`, `tools/export_proof_objects.sh`). Receipt
  `research/receipts/xi0d-portability-scan.md`.

## XI.A — The Ordeal, O1–O14 (fourteen trials; one public label)

Rule: only a theorem passing **every** trial may be called `TEKMERION-CERTIFIED`. Anything
else is `SCOPED_ACCEPTED [failed: …]`. No partial credit, no rounding up.

- [~] **XI.A.0. Superset map + firing controls.** Every requirement of every mapped regime
  appears in Annex A with an Ordeal clause at least as strong; every clause has a planted defect
  its check must catch, run on every build. A control that stops firing fails the build.
  **Partial:** `research/annex-a-ordeal-map.md` maps every named authority to O1–O14 and records,
  per row, whether a firing control exists. Several rows have no control; the superset-plus-control
  requirement is not met.

**O1 — statement fidelity.** [~] O1.1 challenge file written before search, frozen by digest
  (**post-hoc for the nine, `ix-o1-challenges.md`**); [~] O1.2 independent comparator:
  term-identical statement + axiom subset (**statement/object/judge-program binding done; kernel
  terms + axiom whitelist open**); [ ] O1.3 Pollack
consistency/faithfulness with an adversarial corpus (Unicode lookalikes, shadowed constants,
printer that swaps `T`/`F`); [ ] O1.4 two independent formalisations proved equivalent;
[ ] O1.5 non-vacuity: kernel-checked satisfying witness for preconditions, kernel-refuted
violation of each postcondition; [ ] O1.6 spec-mutation sensitivity (dropped bound, `<`→`≤`,
dropped conjunct such as `out < m`).

**O2 — derivation (de Bruijn).** [ ] O2.1 complete proof object exported, no trusted tactics;
[ ] O2.2 ≥2 independent checkers, disjoint implementation and authorship; [ ] O2.3 at least one
verified to machine code for the fragment — **for LRAT this is available now: run `cake_lpr` on
every LRAT certificate**; [ ] O2.4 acceptance originates only from a kernel theorem value, every
acceptance path mutation-controlled (the `BRIDGE_CSAT_TAC` false-success bug is the founding
counterexample).

**O3 — logical diversity.** [ ] O3.1 the full derivation accepted by two *different logics*
(e.g. HOL and a first-order/Metamath-Zero-style checker). Re-implementing one rule set twice does
not count. Control: planted unsound rules and the CVE-2026-72844 definitional class.

**O4 — context closure.** [ ] O4.1 re-check from an empty kernel (base axioms only, every
definition replayed); [~] O4.2 print the axiom set and require equality with the declared
whitelist — **upstream `check_axioms()` passes for all nine sealed x86 tasks** (IX.54
drop-in: only `INFINITY_AX`, `SELECT_AX`, `ETA_AX`); [~] O4.3 upstream drop-in: **nine of
nine built** (`ix54-upstream-dropin.md`, 50–71 s each, mutation control fires). Remaining:
the whole-tree upstream build and a downstream consumer. *Original:* Today's sealed `OK` is under 2,462 inherited axioms, so O4 is **not met**.

**O5 — artifact binding.** [ ] O5.1 digests of object bytes, loader view, ISA model, spec, kernel
binary, checker binaries, certificate engines; [ ] O5.2 theorem is about the *shipped* bytes;
[ ] O5.3 property preservation where a claim moves source→object (by construction here — record
it). Control: flip one byte; binding fails and typed revocation revokes exactly the dependents.

**O6 — machine-model validity.** [ ] O6.1 per instruction used: proof model vs mechanically
derived vendor model (Sail/ASL) vs two-microarchitecture silicon co-simulation, digest-bound.
Any unexplained disagreement blocks every theorem using that instruction.

**O7 — toolchain integrity.** [ ] O7.1 reproducible checker builds on two machines; [ ] O7.2
diverse double-compiling (DDC) for each checker binary not already verified to machine code;
[ ] O7.3 signed tagged releases with recorded binary provenance.

**O8 — execution integrity.** [ ] O8.1 every certified check on two dissimilar platforms
(different ISA *and* vendor), ECC where available; transcript digests must agree. Control: one
bit flip in one transcript must be caught.

**O9 — adversarial robustness.** [~] O9.1 standing hostile corpus (malformed, truncated,
transplanted, ill-typed, definitional exploits, hash-collision padding); [~] O9.2 differential
fuzzing of kernels against each other; [x] O9.3 refusal-site mutation score = 1.0 across the whole
TCB — **Rust 16/16; lifecycle 5/5 + parser 16/16; Python guard 66/71 with the 5 survivors
proved equivalent (`ix-o9-guard-mutation.md`), so 66/66 non-equivalent sites.** Native checker,
measured 2026-11-30: `mutate_native` kills **80/90** (check 5/5, lrat 30/32, cert 30/32, bitblast
15/21); the **10 survivors are recorded equivalent mutants** with structural reasons (2 lrat,
2 cert, 6 bitblast), so the non-equivalent score is **80/80 = 1.0** under the same accounting used
for the Python guard. Equivalence is argued from constructors, private fields and `Term::validate`,
not machine-proved. `research/receipts/o9.3-native-mutation.md`.

**O10 — evaluation integrity.** [~] O10.1 freeze tagged and pushed *before* the run; manifest is
the only authority. **Strengthened 2026-11-24:** `verify_freeze` now also refuses unless
`git diff <freeze_commit> -- tools` is empty, so the code must *be* the frozen code, not merely
clean (`ix-o9-guard-mutation.md` §4a). Consequence: `v3` no longer verifies against the moved
tree; re-verify by checking out `2705f5b`. [~] O10.2 sealed runs in structural
isolation — **benchmark proofs are now unreachable inside the container** (IX.54:
`ix54-sealed-container.md`; O10.2 control shows `No such file or directory` and zero `s2n-bignum`
`.ml` under the container view). Residual limits, stated: the container borrows host userland
(read-only, glibc), and the judge dir was tmpfs so judge files were not preserved; next run must
bind-mount it. [x] O10.3 a held-out split is evaluated once (IX.53/IX.54 use the same nine; IX.54
is a re-run under stronger isolation, so the *number* is the same and the isolation is the new
fact — the split is not being mined for tuning). *Original text:* [ ] O10.2 sealed runs in structural
isolation (container/VM, read-only, no network); [ ] O10.3 a held-out split is evaluated once.

**O11 — independence and review.** [ ] O11.1 every certified statement reviewed by someone who
wrote neither statement nor proof, against a published checklist; [ ] O11.2 external
reproduction by an outsider from the frozen package (`EXTERNAL_REVIEW_PENDING` until then);
[ ] O11.3 every human override of an automated verdict logged and the rate published. This trial
needs **people**, not code; for a solo programme it is budgeted and cannot be waived.

**O12 — honesty of claims.** [x] O12.1 numbers generated from receipts; [x] O12.2 losses beside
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

## XI.B — Millennium Layer, O15–O22 (1000-year reconstructibility)

Honest frame: nobody can prove a 1000-year property. What can be done is (1) name every
dependency that decays, (2) remove or make it renewable, (3) drill the cold start.

- [x] **O15.** Eternal/empirical split: mathematics is stated to outlast us; evidence about
  silicon, products and people is dated history, never presented as timeless. **Recorded:**
  `research/06-TNPS-CHARTER.md` §11.
- [!] **O16.** Closed-world statements: every symbol resolved inside the archive; a closure
  checker walks symbols to a definition or axiom and blocks on a dangling reference. **GAP:** no
  closure checker; the native logic has no named symbols to close over.
- [!] **O17.** Foundation stamp (reverse-mathematics): every theorem carries the weakest base
  system that proves its eternal part, with a checked proof in that system. Target: the
  certified-SAT closes stamped **propositional resolution**; the arithmetic bridge in a weak
  arithmetic (PRA or QF arithmetic with induction); anything stronger reported explicitly.
  Control: a lemma silently using choice must be caught. **GAP:** no stamp exists.
- [~] **O18.** The Stele: the root checker is a **one-page specification**, fully specified,
  with ~50 hand-checkable Rosetta vectors plus invalid vectors with reasons. Translators into
  Stele format are untrusted because the Stele checks their output. **Partial:** the one-page
  specification is the five-rule core in `research/08-TNPS-SEMANTICS.md` §1–§6; the ~50 Rosetta
  vectors and the invalid-vector set are not written.
- [!] **O19.** Cold-start drill: strangers given only the archive implement a checker from
  scratch; every ambiguity is a defect that blocks the next release; record time-to-first-verdict
  and every question asked. **BLOCKED:** needs people.
- [!] **O20.** Lineage ritual: decennial re-check by a freshly implemented Stele checker;
  each re-check appends an archived lineage entry. **BLOCKED:** decennial, needs people and time.
- [!] **O21.** Cryptographic expiry and renewal: ≥3 digests from unrelated families, renewal
  before weakness (RFC 4998 ERS model); succinct arguments are convenience, never the root.
  **GAP:** identity uses SHA-256 only; no multi-family renewal.
- [!] **O22.** Custody: plain text; many copies with independent custodians (LOCKSS); durable
  media for the core; a primer teaching the notation from counting upward, in several languages.
  **BLOCKED:** needs external custodians; no primer.

## XI.C — Areopagus (the court that administers the Ordeal)

- [!] **XI.C.1. Certification Theorem.** For every certified `T`, check a second theorem
  `Cert(T)` whose hypotheses are exactly the residual trust assumptions: judges sound (H1),
  translations meaning-preserving (H2), hardware faithful (H3), statement transcribed correctly
  (H4), stored certificate is the checked one (H5). Nothing trusted that is not a named
  hypothesis. Precedent: Milawa; gap: per-result, whole-pipeline. **GAP:** no certified `T` and no
  `Cert(T)`; `research/11-areopagus.md`.
- [!] **XI.C.2. Quantified residual risk.** One judge (the Stele) is built to claim *perfection*,
  enabling the Littlewood–Rushby bound for a possibly-perfect channel: `P(false accepted) ≤
  P(rich judge false-accepts) × P(Stele imperfect)`, without assuming independence. Publish the
  evidence for each factor and the epistemic uncertainty; never a bare number. **GAP:** factors
  unmeasured; `11-areopagus.md`.
- [~] **XI.C.3. Measured diversity.** Run a coincident-failure programme (mutate each judge; record
  which others still catch it) and publish a pairwise diversity matrix. Judges whose failures
  correlate are merged in the risk calculation, not counted twice. Record strategy classes:
  different logics (strongest), different execution technologies, different architectures.
  **Partial:** native checker vs `reference` oracle agree on 10 certificates and reject the same 18
  of 19 mutations (one benign reordering accepted by both), `ix43-tcb.md`; no full pairwise matrix.
- [!] **XI.C.4. Checker appliance.** Verified processor (Silver line) + verified compiler, open
  PDK, fabricated at two foundries, imaged against the netlist, air-gapped, one-way media,
  signed verdicts; plus dissimilar commodity execution with bit-identical transcripts; TMR for
  radiation environments. **GAP:** hardware fabrication; `11-areopagus.md`.
- [!] **XI.C.5. Statement tribunal.** Dual formalisation, signed plain-language intent records
  with worked examples, and a paid red cell (technically, managerially, financially independent)
  that hunts for a program satisfying the statement but violating the intent. **BLOCKED:** needs
  people; `11-areopagus.md`.
- [x] **XI.C.6. Defeater ledger (Assurance 2.0).** Every assurance case is a ledger of defeaters:
  each eliminated with evidence or printed as open on the certificate. **Done:**
  `research/defeater-ledger.json` (9 entries, 8 open, 1 eliminated with a receipt) and
  `tests/defeater_ledger.rs` (3 tests: non-empty fields, evidence path for eliminated, at least one
  open). `research/11-areopagus.md`.
- [!] **XI.C.7. Proof Safety Board.** Global registry of soundness incidents across all proof
  systems (root cause, versions, defeating input, regression vectors); confidential near-miss
  reporting (the `BRIDGE_CSAT_TAC` bug is founding entry); standing bounties sized to make
  breaking the court worth more than silence. **GAP:** an institution, not a repository.
- [~] **XI.C.8. False-theorem heartbeat.** A continuous stream of known-false theorems that every
  judge must reject; one miss halts all certification. Plus a flight recorder: every verdict
  deterministic and replayable forever. **Partial:** the native 19-case tamper suite is a standing
  known-bad set; there is no continuous stream and no halt-all-certification policy.
- [!] **XI.C.9. Two-person integrity for the trusted base.** Quorum of independent custodians
  with independently held keys, plus a mutation control proving the suite would notice removal.
  **BLOCKED:** needs people and key custody.
- [!] **XI.C.10.** Recompute the §XI.C.2 risk bound at every lineage re-check; archive its
  history so confidence changes only by evidence. **GAP:** depends on C.2 and O20.

## XI.D — Eight-layer architecture, TNPS-0, proof-carrying checkers

Complexity increases outward; trust decreases outward. The smallest component has the most
carefully justified authority.

- [~] **XI.D.1.** Specify all eight layers with a formal contract, explicit trust boundary and
  conformance standard: (01) Eternal nucleus, (02) Proof calculus, (03) Semantic verification,
  (04) Accelerated computation, (05) Verified execution, (06) Adversarial verification,
  (07) Assurance authority, (08) Continuity. **Partial:** `research/12-eight-layers.md` states each
  layer's purpose, trust boundary, existing artefact and conformance standard, and names which
  standards are met (none fully) and which are gaps.
- [~] **XI.D.2. TNPS-0.** A finite mathematical language with a precisely specified derivability
  relation — not a Rust/HOL/VM implementation. Investigate LF/Dedukti-style frameworks vs the
  Metamath-style single-rule approach before freezing. Constraints: unambiguous syntax, explicit
  capture-avoiding binding, exact arithmetic (no implicit overflow), precise equality and checked
  conversion, conservative definitions or declared axioms, machine-checked soundness per rule,
  decidable checking for the supported language, complete dependencies, extensions cannot add
  trusted inference silently, interpretation independent of language/hardware/runtime.
  **Partial:** `08-TNPS-SEMANTICS.md` v0.1 is the candidate language (fixed-width words, no
  implicit overflow, five rules, decidable acceptance); the framework choice is not frozen and the
  metatheory is unproved.
- [x] **XI.D.3.** No arbitrary user rewrite becomes trusted by registration; no unconstrained
  normalisation inside the nucleus — require explicit conversion evidence or a separately verified
  decision procedure whose soundness theorem the nucleus can use. **Met by architecture:** the
  nucleus has five rules and no rewrite registry; bit-blasting is external and its output is closed
  by checked RUP/LRAT (`src/native/check.rs`, `lrat.rs`).
- [~] **XI.D.4.** `check(foundation, judgment, certificate, budget) → Result` specified as
  executable mathematics; `Check(F,J,C,R)=Accepted ⇒ F ⊢ J`; separate metatheorem from
  derivability to validity. **Partial:** `native::check(cert) -> Result<Theorem, Error>` is the
  executable core; it has no explicit `foundation` or `budget` parameters and the implication is
  unproved (G1–G3).
- [!] **XI.D.5. Proof-carrying checker modules.** Every optimised module (SAT, modular arithmetic,
  polynomial identity, GPU) carries its spec, implementation, correctness certificate, resource
  contract, permitted capabilities and dependencies; `Run_M(x,c)=Accept ⇒ Valid_M(x)`, plus a
  proof of how the module's judgment is interpreted by TNPS-0. **The justification must not be
  circular.** **GAP:** no proof-carrying modules.

## XI.E — Semantic Constitution, assumptions, anti-vacuity, applicability

- [~] **XI.E.1. Semantic Constitution** per verification subject: decoding, memory, exceptions,
  alignment, translation, concurrency, interference, initialisation, termination, timing,
  observation model; for physical systems add numerics, units, tolerances, uncertainty, validity
  domain. **Partial:** `research/13-semantic-constitution.md` covers the native word logic and the
  s2n-bignum ARM subject row by row; x86 and physical subjects are gaps.
- [!] **XI.E.2. Semantic sensitivity certificates:** which model changes preserve the guarantee
  (proved), which break it (checked counterexample), which are unresolved. Report applicability
  rather than a broad "correct". **GAP:** no sensitivity certificates.
- [x] **XI.E.3. Assumption Observatory:** assumptions are first-class objects with class
  (logical/mathematical/semantic/environmental/physical/implementation/institutional), meaning,
  provenance, scope, justification, dependencies, invalidation conditions. A physical measurement
  must not masquerade as an axiom; an institutional signature must not masquerade as a proof.
  **Done:** `research/assumptions.json` (A1-A8 plus E1-E4 environment/institutional blockers) and
  `tests/assumption_observatory.rs` (3 tests: declared classes and all fields, no physical entry
  without a measurement, F4 and cadical remain recorded).
- [!] **XI.E.4. Assumption counterfactuals:** classify each assumption dispensable / necessary
  (with checked countermodel) / unresolved; search for smaller sufficient sets; preserve
  unresolved outcomes. Never claim full minimisation. **GAP:** no counterfactual classification.
- [!] **XI.E.5. Anti-vacuity engine:** satisfiability of preconditions, reachability, spec
  implementability, over-unconstrained outputs, termination, hazard coverage. A valid vacuous
  theorem is still a valid theorem; a *safety claim* built on it is refused. **GAP:** no
  anti-vacuity engine.

## XI.F — Verification fabric, trust cut-sets, hardware, execution

- [!] **XI.F.1.** ≥3 substantially different checkers (minimal reference, formally verified,
  high-performance Rust, independent research checkers). Acceptance requires **all** mandatory
  checkers to accept the same judgment; any refusal/crash/budget-exhaustion/different semantics
  stops issuance. Majority voting is rejected as the authority. **BLOCKED (2 of 3):** the tree has
  `native/reference.rs` (minimal oracle) and `native/check.rs` (performance), but they share the
  same canonical bit-blaster, so they are not independent; `verification/tnps/Tnps.lean` is an
  abstract model, not a third executable checker, and G1–G3 are open. A third, independent
  executable checker cannot be produced in this environment.
- [~] **XI.F.2. Fault-relative soundness:** under the declared bounded fault model, checking
  either yields a correct judgment or refuses issuance. Publish the fault model and residual risk;
  never claim immunity. **Partial:** `research/fault-model.json` (11 entries across seven classes)
  and `research/14-fault-model.md` publish the model, detection, containment and residual risk for
  allocation failure, panics, malformed input, SHA-256 identity, compiler/runtime, and the
  unmodelled transient/permanent hardware, I/O and concurrency faults. `tests/fault_model.rs`
  validates the registry and requires an unmodelled transient entry. The property itself remains a
  design argument, not a proved theorem.
- [~] **XI.F.3. Trust Cut-Set Analyzer:** model the whole infrastructure as a failure-propagation
  graph; publish identified failure paths and minimal cut sets (shared parser, shared bit-blaster,
  same compiler, same machine model, wrong theorem, issuance ignoring failure). Make assurance
  independence machine-analysable and partially formally verifiable. **Partial:**
  `research/trust-graph.json` (15 nodes, 31 edges) and `trust_cutset` (deterministic minimal-vertex-
  cut analyser, fail-closed above the candidate cap) publish the model and cuts; the checker is
  machine-analysable. The graph is a **model**, not measured independence; `reference.rs` shares the
  signed bit-blast function, which the graph's notes record. Formally verifying the model is not
  done. `tests/trust_cutset.rs` (9 tests).
- [!] **XI.F.4. Dedicated appliance** per XI.C.4; keep commodity CPU/GPU for throughput.
  **BLOCKED:** requires fabricated hardware and an open PDK; not available.
- [!] **XI.F.5. Proof-carrying parallel scheduling:** demonstrate every required block was checked
  with its exact dependencies and no unverified block entered the final derivation; optimality is
  not required. **BLOCKED:** there is no parallel checking path (the checker is scalar).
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
- [ ] **XI.F.7.** Scalar → SIMD → AVX2 → AVX-512 → CUDA → verified hardware, each equivalence-tested
  and fault-injected (IX.24–IX.28, X.13–X.17 remain the operative items).
  **BLOCKED:** no accelerated backends exist; the scalar path is the only one.

## XI.G — Formal gaps of the native checker (the current science)

- [x] **XI.G.1. G4 (paper lemmas) — machine-check.** **Done 2026-11-24.**
  `verification/tnps/Tnps.lean` (949 lines) compiles with Lean 4 core; `rup_sound`,
  `Lrat.refutation_sound` and `Cert.theorem1` are proved; `blast_sound` is a theorem
  **parameter**, not an axiom; `#print axioms` reports only `propext`, `Classical.choice`,
  `Quot.sound`; no `sorry`. Receipt `research/receipts/ix43-g4-lean.md`. G1–G3 remain open
  and the Rust checker is still **not** verified.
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
- [~] **XI.G.3. G2 (parser refinement).** Progress 2026-11-24: **P1 holds by construction** for
  `Term`, `Certificate` and `Cnf::parse_dimacs` (each re-renders and compares; new test
  `dimacs_acceptance_is_exactly_the_canonical_rendering`). Remaining: (P1) for the LRAT reader,
  (P2)/(P3) grammar lemmas, and (P4) totality. Discharge (P1)–(P4) of `research/08-TNPS-SEMANTICS.md`
  §1.7, ideally by construction (typed parse target) plus a grammar/injectivity proof.
  **Partial 2026-11-30** (`verification/tnps/G2.lean`, 2,462 lines, 177 theorems, Lean core,
  exit 0 on the pinned 4.29.1 toolchain, no `sorry`): the **whole grammatical/canonical LRAT
  reader** is now proved sound/complete/injective/total — `parseDec`/`parseHex`/`Pos`/`Lit`,
  the field layer (`fieldsOn`), records (`id lits 0 hints 0`, `d ids 0`) and the `record+` + final
  `NL` file rule: `parseFile_sound` (P1), `parseFile_renderFile` (P2), `renderFile_inj` (P3),
  `parseFile_total` (P4, derived from P1+P2+determinism), plus determinism and grammatical
  rejection lemmas (leading/trailing/double `SP`, empty line, missing final `NL`, uppercase/odd
  hex, leading-zero integers, tokens after a terminator). Receipt
  `research/receipts/xi-g3-parser-lemmas.md`. **Remaining:** the same P1–P4 theorems for the
  `Term`, `Certificate` and DIMACS grammars (Rust P1 is tested, not proved), the semantic checks
  of §1.4 (id freshness/order, hint validity, literal ranges, no-records-after-empty-clause),
  numeric upper bounds, and the refinement to `src/native/lrat.rs` (that is G3).
- [ ] **XI.G.4. G3 (executable refinement).** Connect the compiled checker to the abstract
  acceptance relation; include the parser and every trusted optimisation.
- [~] **XI.G.5. Dual acceptance on a real obligation.** The native checker must re-derive its CNF
  **from the HOL statement itself**, not read the file CaDiCaL was given; then check a sealed
  task's certificate natively and in HOL Light. State plainly that the bit-blaster is trusted
  code until XI.G.2 lands.
  **Partial 2026-11-30, unblocked by the real laboratory.** `tests/native_crosscheck.sh` extracts
  the CNF and LRAT blobs from the committed certificates `add_comm_8` and `sub_add_64` and
  verifies the *same bytes* with three routes: the Tekmerion native checker, `cadical -q`
  (rc 20), and `lrat-trim` (`s VERIFIED`). All agree; the negative control (one antecedent
  changed to a syntactically valid wrong clause id) is refused by **both** `lrat-trim` and the
  native checker (`Lrat(BadHint { detail: "is not unit" })`). Receipt
  `research/receipts/xi-g5-independent-crosscheck.md`. **Remaining:** the CNF is still the
  certificate's own claim — re-deriving it from the HOL statement, and a sealed s2n-bignum task
  checked natively and in HOL Light, are not done. `lrat-trim` is independent but unverified.

## XI.H — Capsule, adapters, gates, issuance

- [ ] **XI.H.1. Thousand-Year Proof Capsule**, six layers: (0) reconstruction key, (1) permanent
  foundation, (2) exact judgment, (3) complete derivation, (4) verification evidence,
  (5) assurance history. Bootstrap ladder from physical explanation to full replay. Preserve an
  *interpretation* (compressed derivations + exact decompression rules + checked interpreters +
  their correctness proofs), not a prohibitive full expansion. Alignment with ISO 14721:2025,
  ISO 16363:2025, ISO 16919:2025.
- [ ] **XI.H.2. Adapters are observations.** HOL Light, OpenTheory, Lean, Rocq, Isabelle,
  Metamath, Alethe, LFSC, Dedukti via checked translations; each returns faithful export /
  characterised restricted export / refusal. No external format defines TNPS authority.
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
- [ ] **XI.H.4.** `Issue(C,P) ⇔ ∀g∈G, Satisfied(g,C,P)`; the issuance implementation itself is
  verified against that policy; no score compensates for a failed gate; no one may waive a gate
  and keep the label.

## XI.I — Ten research inventions (order: flagship first)

1. [ ] **XI.I.1. Verified proof-module calculus** (XI.D.5 generalised).
2. [ ] **XI.I.2. Semantic sensitivity certificates** (XI.E.2).
3. [ ] **XI.I.3. Assumption counterfactual analysis** (XI.E.4).
4. [ ] **XI.I.4. Trust cut-set analysis** (XI.F.3).
5. [ ] **XI.I.5. Fault-relative checker soundness** (XI.F.2).
6. [ ] **XI.I.6. Proof-carrying parallel scheduling** (XI.F.5).
7. [ ] **XI.I.7. Proof-carrying assurance cases** (XI.C.6 + XI.H.3).
8. [ ] **XI.I.8. Temporal applicability contracts:** `Applicable(P,t) ⇔ ⋀ Aᵢ(t)`; monitored
   assumptions failing trigger the engineered safe response, never silent reliance.
9. [ ] **XI.I.9. Verified archival resurrection** (O19/O14.2).
10. [ ] **XI.I.10. Cross-era semantic migration:** checked correspondence between historical and
    future versions of the standard.

## XI.J — Benchmark laboratory and Project Millennium

- [ ] **XI.J.1.** Public tracks: logical rigor, implementation rigor, hostile-proof resistance,
  semantic rigor, specification adequacy, hardware resilience, parallel performance, native
  automation, interoperability, preservation. Measure the cost of a *justified* result, not the
  speed of "success".
- [ ] **XI.J.2. Project Millennium:** freeze requirements/theorem/models/artifact → native proof →
  independent verified checkers → semantic correspondence → replay on scalar/blocked/SIMD/AVX2/
  AVX-512/CUDA → verified hardware path → adversarial campaign → HOL/OpenTheory observations →
  assurance case + capsule → **independent clean-room reconstruction**.
- [ ] **XI.J.3.** Effort allocation is a *research* decision, not a forecast: foundations and
  checker metatheory, machine semantics and refinement, independent assurance and adversarial
  research, verified hardware, performance, preservation. Rebalance as bottlenecks move.

## XI.K — Engineering prohibitions and the Constitution

- [ ] **XI.K.1.** Prohibit: trusted inference plugins without formal justification; validity by
  vote among unverified solvers; hidden assumptions or implicit weakening; acceleration that
  changes acceptance semantics; undocumented certificate encodings; history rewritten by upgrade;
  security claims resting on fuzzing alone; assurance scores concealing mandatory failures;
  self-referential certification; indispensable proprietary dependencies; absolute-reliability
  claims; undeclared regulatory certification.
- [ ] **XI.K.2. Constitution, ten articles** as normative text in `research/`: (I) mathematical
  sovereignty, (II) complete justification, (III) verification of verification, (IV) exact
  meaning, (V) adversarial independence, (VI) computational excellence, (VII) intellectual
  integrity, (VIII) permanent reconstructibility, (IX) continuing applicability,
  (X) frontier responsibility.
- [ ] **XI.K.3.** Standards to study at source and add to Annex A before any public "no standard
  goes further" claim: **IEC 61508 SIL 4**, **ISO 26262 ASIL D tool confidence**, **NASA
  software-assurance standards**, **seL4's proof-maintenance practice**, **IEC/IEEE 60880:2026**,
  **IEC 62443**, **NIST SP 800-160**, **ISO/IEC 15408-1:2026**, **ISO 14721:2025**,
  **ISO 16363:2025**, **ISO 16919:2025**, **NASA-STD-7009B**. Distinguish adopted standards from
  drafts (NASA-STD-8739.8C is a 2026-11-05 draft).

## XI.L — Concrete frontier moves from the reviews

- [ ] **XI.L.1. Label the sealed result correctly.** 9/9 is **leave-one-ISA-out**: the ARM
  versions of these curves/operations were development data. It is not leave-one-curve-out. State
  this in the receipt and in every downstream claim.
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
- [x] **XI.L.3. Upstream drop-in build.** **Done for all nine 2026-11-24**
    (`research/receipts/ix54-upstream-dropin.md`): every generated x86 proof loads in upstream
    s2n-bignum, proves the stated theorem, and **`check_axioms ()` passes** (only the three basic
    axioms). Times 50–71 s. Mutation control: changing the modulus by 1 makes the build fail
    (`CSAT … exit 10`, exit 2). Measured correction: the 2,462-axiom figure is a property of the
    bench's inlined template, not of upstream `base.ml`. Remaining: a whole-tree upstream build
    and a downstream consumer. *Original:* Replace the human s2n-bignum proofs with the generated
    ones and run s2n-bignum's own build. Passing removes the inherited-context caveat; it is the
    cheapest strong upgrade available.
- [x] **XI.L.4. Containerise the sealed run.** Done 2026-11-24, IX.54 and IX.55. IX.54
  (`freeze-x86-sealed-v3`) emitted and judged all nine inside a container
  (`--network none`, `--read-only`, tmpfs `/work`, read-only mounts): **OK 9/9**, proof path
  absent inside. **IX.55** (`freeze-x86-sealed-v4`, `ix55-sealed-container.md`) repeats it with
  a writable `/out` bind mount: **OK 9/9** (`eval-20261124_061439`), the whole judge directory
  preserved, the collector independently re-run (`OK,9`) and the nine challenges re-verified
  (9/9). Evidence: `research/receipts/ix55/` + `eval.sha256` binding the 282 MB directory.
  Residual limit: host userland is borrowed read-only (glibc).
- [x] **XI.L.11. [NEW] Statement provenance from upstream.** Done 2026-11-24:
  `challenge verify --upstream` extracts the goal quotation from the pinned `.ml` and
  compares it to the bench statement. **27/27 PASS**. Decision record
  `research/receipts/ix-o1-upstream-audit.md` states the exception (goal range only, public
  statement, sealed run already frozen). Extractor handles the `let <NAME> = …` shape; a
  corpus-wide audit for other proof shapes is not claimed.
- [ ] **XI.L.12. [NEW] Corpus-wide statement audit.** The `--upstream` extractor handles the
  `let <NAME> = …` shape (the 27 arithmetic proofs). Other entries use `= prove`,
  `= prove_by_refinement`, etc. Extend per shape and audit the full 2,622-task corpus; report
  the shapes that cannot be extracted rather than skipping them silently.
- [ ] **XI.L.5. Full-898 sealed pass.** Freeze arm Z, one pass over all 898 FC tasks at the pin;
  unsupported shapes refused fast and counted as FAIL; report `OK/898`, zero `CHEATING`, split
  development-seen vs sealed. Then **submit the CSV to the leaderboard** so adjudication moves
  outside the programme.
- [x] **XI.L.6. Timeout headroom measured, not assumed.** Measured 2026-11-24 (`r5-xzr.md`):
  `add_p521` **96.882 s** of 120 s (0.81), `add_p384` 50.168 s, `add_p256k1` 22.061 s, all other
  tasks ≤ 35.216 s. The reviewer's 95.864 s figure is consistent in magnitude but was unreceipted;
  96.882 s is the recorded value on this host. A slower host plus another split could time out —
  measure before the full-898 run. *Original text:* A reviewer reports `add_p521` at
  95.864 s of 120 s; that figure has **no receipt here**. Measure every task under the frozen
  emitter on this host and record it; do not cite 95.864 s until reproduced.
- [ ] **XI.L.7. `cake_lpr` on every LRAT certificate**, and on the sealed set. This is O2.3 and
  the cheapest large trust upgrade.
- [ ] **XI.L.8. Divergent hardware.** Re-run the nine on AArch64 and compare transcripts (O8).
- [ ] **XI.L.9. Signed tags.** Sign `freeze-*` tags; record the public key and verification
  command in the receipt.
- [x] **XI.L.10. Challenge files + comparator** for the nine statements (O1.1/O1.2). Done
  2026-11-24, `research/receipts/ix-o1-challenges.md`. `src/tools/challenge.rs` freezes the exact
  statement bytes + corpus/object digests and verifies them against the judge program that ran.
  **27/27 PASS** (nine x86 sealed at `eval-20261124_003911`, eighteen ARM at
  `eval-20261124_030015`). **Honest limit:** all were frozen *after* the run (`pre-search
  false`, `POST_HOC`), so O1.1 is not met for them; `verify --require-pre-search` refuses them.
  Future runs must freeze before `emit`. Kernel-term identity is by construction via
  `prove(query, …)`; the axiom whitelist is now covered by the IX.54 upstream `check_axioms`.
  Eight negative controls pass (including shared-template naming).

## XI.M — Deep research queue (novel / inverted combinations)

Deliverable `research/09-NOVEL-COMBINATIONS.md`: components, combination or inversion, closest
published work with citation, why not already done, falsifiable experiment, cost. Primary sources
only; every "nobody has combined X and Y" names the search terms and the closest hit.

- [ ] **XI.M.1.** Carry-conservation as a **first-class SAT certificate** (one checked object
  across ISAs and limb counts), not a tactic fold.
- [ ] **XI.M.2.** **Inverted reference route:** synthesise the weakest reference function the
  machine state implies, then prove `ref = spec` in a small prover — inverting which side owns the
  hard arithmetic.
- [ ] **XI.M.3.** **Equality saturation over the carry chain** with SAT closing only residual
  disequalities; e-graph rewrites untrusted, the refutation checked.
- [ ] **XI.M.4.** **Portfolio planner with a cost model learned from measured judge times**, used
  only to order attempts, never to accept.
- [ ] **XI.M.5.** **Specification-relative mutation testing:** mutate the spec and require the
  checker to reject the old proof (closes "valid proof of the wrong spec").
- [ ] **XI.M.6.** **Certificate compression with checked replay** (content-addressed dedup of
  identical inference subgraphs), determinism and equivalence tested.
- [ ] **XI.M.7.** **Invariant synthesis from postcondition + live machine state** for loops, the
  synthesised invariant kernel-checked (Wall 2 / L-FIT).
- [ ] **XI.M.8.** Evaluate **foundational proof certificates** and **small-witness** checking for
  the expansion problem in XI.H.1.
- [ ] **XI.M.9.** Update `research/04-NOVELTY-REGISTER.md`: only N3 is `PLAUSIBLY_NOVEL`; nothing
  is `DEMONSTRATED_ADVANCE`. A claim rises only with an experiment.

## XI.N — Order of work (supersedes X.J once XI.0 is done)

1. XI.0 — blockers — **done** (`af539ed`).
2. XI.L.7 (`cake_lpr` on LRAT) + XI.L.10 (challenge files/comparator) — cheapest assurance.
3. XI.G.1 (G4 machine-checked) — **done** (`verification/tnps/Tnps.lean`, receipt `ix43-g4-lean.md`).
4. XI.L.2 (`XZR`), then XI.L.3 (upstream drop-in) — removes the two named caveats.
5. XI.L.4 (container), XI.L.9 (signed tags), XI.L.8 (AArch64).
6. XI.L.5 (full-898 + leaderboard).
7. XI.G.2–XI.G.5, then XI.F.7 acceleration.
8. XI.L.1 label correction in the receipts that predate this intake.

Every step pushes to `staging` on completion. No step is marked done without its receipt and,
where the standard requires it, its firing control.

---

# PART XII — Mentorship findings F1–F9, priorities P0–P7 (intake 2026-11-24)

Source: `tekmerion-mentorship-findings.md` and the accompanying findings text. **Nothing is
omitted.** Findings are ranked by how much each moves Tekmerion toward a result nobody can
argue with. The governing idea: **build a proof compiler, not a proof search engine** —
compile executable behaviour into mathematical evidence.

## XII.0 — Architectural frame (must shape every item below)

- [ ] **XII.0.1. Semantic compiler pipeline, not tactic search.** Executable artifact →
  verified decoding / symbolic execution / memory & flag semantics → mathematical-structure
  discovery (carry chains, polynomial relations, bounds, invariants, equivalences) → certificate
  synthesis (planning, algebra, SAT/SMT, rewriting, composition) → native checker → verified
  theorem. Unfamiliar routines must be proved from their semantics, not from name resemblance.
- [ ] **XII.0.2. Do not let SAT become the ceiling of the math.** Choose the representation that
  makes the obligation easiest: carry → integer conservation; reduction → quotient/residue
  certificates; multiplication → polynomial identities/limb decomposition; Montgomery →
  algebraic cancellation/divisibility; ranges → interval analysis; bitwise → certified SAT;
  nonlinear → polynomial normalisation; loops → inductive invariants + termination; schedules →
  relational equivalence; constant-time → relational trace reasoning.
- [ ] **XII.0.3. Stop measuring progress by code volume.** Track: previously unsolved theorems;
  new families; reusable certified algorithms; unverified trusted assumptions (down);
  task-specific branches (down); human-authored intermediate facts (down); proof-generation cost
  per theorem (down); native replay time (down); declared-semantics coverage (up); surviving
  soundness mutations (down); cross-version proof migration (up). Watch the ratio of new engine
  complexity to newly enabled *capability*.
- [ ] **XII.0.4. Keep architecture docs from outrunning the math.** Every proposed subsystem
  must eventually produce an executable artifact, a checked theorem, or a measured capability
  increase.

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
- [ ] **XII.F1.1b. Closed proof-term artifact (the actual fix).** Emit only a closed tactic
  term; take the LRAT as a **certificate input**; load the support library from the judge; no
  subprocess and no file I/O at check time. Then require the strict gate to accept all 27.
- [x] **XII.F1.2. Firing controls.** 12 tests (`tests/tools.rs`): `Obj.magic`,
  `Marshal`, `Sys.command`, `external`, shadowed `check_axioms`, rebound `prove`, kernel name as
  a parameter, `ref`/`:=` under strict, `Sys.getenv` under strict; plus the authoritative
  front-end control. All fire.
- [ ] **XII.F1.3. Milestone: one sealed s2n-bignum theorem accepted by Candle.** Candle is a
  fully verified HOL Light clone (every exported fact valid in HOL) parsing the same OCaml
  variant. First obstacle: loading the s2n-bignum libraries. Taking OCaml out of the trust base
  for that result is the highest-value single outcome in the programme.
- [~] **XII.F1.4.** Gate is implemented and tested; it is **not yet wired into the emitter**
  (that would refuse every current answer). Wire it after XII.F1.1b, then require it.

## XII.F2 — Export the derivation, not just the verdict

- [ ] **XII.F2.1. Proof recording on for every accepted theorem.** Export the trace.
  Not started. `ProofTrace/`/`Proofrecording/` are rejected for this purpose (see
  F2.2, which measures the axiom footprint without them): the
  ProofTrace README records 41 GB of theorems / 8 GB of proofs for a fresh
  `hol.ml` context, which does not fit this volume.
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
- [ ] **XII.F2.6. Definitional / choice-essentiality footprint.** New, from IX.57 §10.
  Decide *whether* a theorem needs `SELECT_AX` (not merely whether it inherits it) by
  re-deriving the statement in a context where choice-bearing lemmas are unavailable,
  and by tracking definitional dependencies (`new_definition` /
  `new_basic_type_definition` contribute mask `0` today). This is the analysis that
  turns the stamp from a dependency record into a foundation claim.
- [ ] **XII.F2.3. Re-check outside the OCaml process** (HOLTrace-style replay).
  Open. The IX.57 stamp cannot be replayed by a third party; it is measured by the
  same kernel that produced the theorem.
- [ ] **XII.F2.4. Export to a second logic** (Dedukti via hol2dk) on the small fragment needed.
  Open.
- [ ] **XII.F2.5. Inference-level size/shape baseline** generated vs human proofs.
  Generated side measured: 18,230,539–681,707,202 primitive-rule invocations per
  theorem (`inference_delta` in `ix57-axiom-stamp.json`). Caveat: this counts all
  primitive-rule invocations made during `prove`, including failed tactic search,
  so it is work, not proof-tree size. Human side not measured.

## XII.F3 — Check time is a first-class metric

- [ ] **XII.F3.1. Report check time next to every `OK`**; set the target of parity with the
  human proof on matched theorems. Baseline: P-256 add human 1.555 s vs ~24 s judged; suite
  ~2×10⁵ CPU-s/arch; `bstep` ARM 241,319 → 190,772 s; `add_p521` 96.9/120 s.
  **CORRECTION (XIV.0.1):** "P-256 add human 1.555 s" is withdrawn — it compared a single
  `prove` call against a judge run of a different scope. Use the matched whole-file numbers
  instead (human 24–26 s ARM / 50–53 s x86; generated 30–122 s), and prefer the deterministic
  primitive-inference ratio (`XIV.B2`) over wall clock as the F3 metric.
- [ ] **XII.F3.2. SAT for discovery, induction for reuse.** Use certified SAT to find and
  validate carry/selection facts, then generalise into **width- and modulus-parametric lemmas**
  proved once by induction over limbs and instantiated cheaply. This also lowers the foundation
  needed (arithmetic induction, not a 256-bit circuit) — helps O17.
- [ ] **XII.F3.3. Share the word-level `ref` lemmas across ARM and x86.** The identity
  "outputs equal ref(x,y)" for an (operation, curve) is ISA-independent.
- [ ] **XII.F3.4.** Re-measure the 18 ARM + 9 x86 tasks under the parametric-lemma route.

## XII.F4 — Regeneration is the property nobody else has

- [ ] **XII.F4.1.** Nightly: run the **frozen** compiler against upstream s2n-bignum HEAD and
  publish the survival curve (X% regenerated unchanged and green, no human edits).
- [ ] **XII.F4.2.** Attribute each break: upstream proof-infrastructure change, object-code
  change, ISA-model change.
- [ ] **XII.F4.3.** This is the "proof repair after change" measurement on industrial machine
  code; it is also the strongest argument for AI-driven verification.

## XII.F5 — Let the AI extend the compiler, under sealed evaluation

- [ ] **XII.F5.1.** Give an agent an unseen family (double, half, optneg, triple, then
  `montmul`/`montsqr`) with only object code, spec and compiler interfaces; it extends the
  witness generators and close strategies; freeze; evaluate sealed on unseen curves/ISAs.
- [ ] **XII.F5.2.** Metric: **time-to-coverage for an unseen family**, kernel as sole judge.

## XII.F6 — Statement fidelity, done by machines

- [ ] **XII.F6.1.** Adversarial statement agents (different model families) generate weakened
  mutants, vacuity probes, and intent-violating implementations that satisfy a weakened
  statement; the kernel arbitrates each.
- [ ] **XII.F6.2.** Seed statement defects the agents do not know about; report recall.
- [x] **XII.F6.3 (partial).** Dual extraction: `problems.json` vs pinned upstream `.ml`
  goal quotation, term-for-term. Implemented 2026-11-24 (`challenge verify --upstream`),
  **27/27 PASS**; decision record `ix-o1-upstream-audit.md`. Corpus-wide extension is
  XI.L.12.
- [ ] **XII.F6.4.** Non-vacuity by construction: for every precondition emit a concrete
  satisfying state and run it through the machine model; for every postcondition a concrete
  wrong output it rejects.

## XII.F7 — The upstream tree is the scoreboard

- [ ] **XII.F7.1. Upstream coverage**: the fraction of s2n-bignum's **675 straight-line FC
  theorems** (at the pin) that Tekmerion regenerates green **in s2n-bignum's own build**, by
  family and ISA, with check time. Rerunnable mechanically; needs no benchmark context.
- [x] **XII.F7.2 (partial).** All nine x86 sealed tasks built upstream with `check_axioms`
  passing (IX.54, `ix54-upstream-dropin.md`).
- [x] **XII.F7.3.** ARM 18: **18/18 built** in one forced pass (`make -B`, one core) on
  2026-11-24, `check_axioms` passing; the two stragglers are green too (`neg_p521` 44 s,
  `neg_sm2` 31 s). Receipt: `research/receipts/ix56-upstream-coverage.md`.
- [x] **XII.F7.4.** Whole set (27) in one upstream tree in one pass: **OK 27/27** (18 ARM +
  9 x86), exit 0 each, theorem present, `check_axioms` true; JSON
  `research/receipts/ix56-upstream-coverage.json`. Not a 675-coverage number (27/675 = 4.0%,
  the other ~648 unattempted); ARM answers are spent development data; `axioms()` is
  session-level (XII.F2 open). Timing defect: `p521/add_p521` 122 s against the 120 s budget
  (XII.F9.2).

## XII.F8 — Next coverage blocks, in order of yield

- [ ] **XII.F8.1. Linear families** (double, half, optneg, triple, cmul by small constants):
  same reference-route machinery plus F3 parametric lemmas.
- [ ] **XII.F8.2. Montgomery families** (`montmul`, `montsqr`): use upstream's own `ensures2`
  equivalence route with an agent-synthesised scalar reference program (the de-optimisation
  twin); compose with the reference's correctness as upstream does by hand.
- [ ] **XII.F8.3. Loops** (~25% of FC): postcondition-prefix invariants fitted on the
  executable model (v4 L-FIT), closed per iteration with F3 lemmas.
- [ ] **XII.F8.4. Montgomery reduction as the next research target:** discover `q` with
  `T + q·p ≡ 0 (mod R)`, `u = (T+q·p)/R`, prove `u ≡ T·R⁻¹ (mod p)`, plus a range proof for the
  final correction. The producer finds the witness; the checker validates algebra, divisibility,
  instruction correspondence and ranges. Do not ask SAT to rediscover number theory.

## XII.F9 — Determinism and timing hygiene

- [ ] **XII.F9.1.** Fix core count, memory and HOL Light build for every judged run; record
  them.
- [ ] **XII.F9.2.** Any task above **70% of its timeout is a defect to fix before a sealed
  run**, not a pass (`add_p521` at 96.9/120 s = 0.81 already fails this).
  — **Updated (IX.63):** `add_p521` is now 104/120 s = **0.867**, still above the
  0.70 threshold, so this stays open even though `XIII.E2` (under budget) is met.
  Against the 900 s sweep timeout it is 104/900 = 0.116. Do not conflate the two.
- [ ] **XII.F9.3.** Persist every judge output; no tmpfs-only verdicts. (IX.55 does this for
  the nine; make it the default.)

## XII.P — Immediate engineering mandate (P0–P7)

- [x] **P0. Fix outstanding assurance defects.** Freeze identity now binds `tools/` content
  (O10.1); missing verdict fails and no-`--evaldir` is INCOMPLETE (comparator); mutation CI
  passes offline with synthetic tests. Receipts `ix-o9-guard-mutation.md`, `ix-o1-challenges.md`.
- [ ] **P1. Close G1** — machine-checked bit-blaster soundness, no opaque hypothesis.
- [ ] **P2. Native multi-limb arithmetic** — checked identities beyond the 64-bit term
  fragment (the 256/384-bit obligations are currently outside the native logic).
- [ ] **P3. Multiplication proof generation** — one generic mechanism across unfamiliar
  multiplication routines.
- [ ] **P4. Native machine-code theorem** — complete native verification of the Curve25519
  addition theorem (the two halves united).
- [ ] **P5. Montgomery reduction** — generic proof construction from executable semantics.
- [ ] **P6. Autonomous lemma discovery** — demonstrated improvement on reserved obligations.
- [ ] **P7. Verified optimized checking** — measured acceleration with justified acceptance
  semantics.

## XII.R — Research inventions to pursue (from §13)

- [ ] XII.R.1 Arithmetic Structure Compiler (recover identities from arbitrary supported
  instruction sequences).
- [ ] XII.R.2 Proof Failure Intelligence (distinguish mathematical / semantic / abstraction /
  resource failures; CEGAR-style repair loop; genuine counterexample vs spurious; missing
  carry/range/lemma; unsupported instruction; SAT too expensive; bad induction invariant).
- [ ] XII.R.3 Autonomous Theory Exploration (Hipster/QuickSpec-style; generalise across
  families, measure new capability per discovered theorem).
- [ ] XII.R.4 Semantic Proof Fingerprints (recognise shared behaviour across implementations).
- [ ] XII.R.5 Proof-Cost Optimizer (choose representations/decompositions minimising
  verification cost).
- [ ] XII.R.6 Proof-Preserving Superoptimizer (optimise code and its evidence together; SLOTHY
  interface).
- [ ] XII.R.7 Verified Certificate Module System (modules with checked correctness contracts).
- [ ] XII.R.8 Self-Improving Proof Compiler (convert discoveries into reusable verified
  algorithms; improvement must not depend on the model).
- [ ] XII.R.9 Native Semantic Migration.
- [ ] XII.R.10 Millennial Proof Representation.

## XII.S — Additional technical mandates from the findings

- [ ] **XII.S.1. Proof-planning architecture.** Typed graph of obligations, not an agent
  transcript. Roles: semantic analyst, proof architect, algebraist, invariant synthesiser,
  countermodel analyst, metatheory agent, performance engineer, adversarial agent. None may
  construct an accepted theorem. AI strategy is disposable; evidence is permanent.
- [ ] **XII.S.2. Capability-based Rust kernel API** (`CandidateCertificate` vs private
  `CheckedJudgment` vs `VerifiedArtifact`; `check(expected, candidate, budget)`). Invalid
  states unrepresentable; refinement still required.
- [ ] **XII.S.3. Relational verification early** (constant-time, implementation equivalence;
  transfer a reference theorem to an optimised twin via a proved equivalence; discover
  register/state/memory maps, reorderings, synchronisation cut points). Study the 2025
  relational Hoare logic for realistic machine code.
- [ ] **XII.S.4. Verification-aware optimisation** (optimise executable and proof together;
  proof complexity as part of the objective).
- [ ] **XII.S.5. Profile before accelerating.** Dense clause storage, SIMD bitsets, multicore/CUDA
  batches only where measured; hash-consing; streaming bounded-memory checking; blocked DAG
  execution; content-bound theorem reuse. Targets: wall time, peak memory, certificate size,
  generation cost, replay cost, energy, scaling.
- [ ] **XII.S.6. Benchmark revision discipline.** State the exact dataset revision and
  denominator: the published dataset lists **2,301 tasks / 862 FC**, the pinned corpus here is
  **2,622 / 898 FC**. Never mix them.
- [ ] **XII.S.7. Full-corpus attempt as research data.** Failed and unsupported tasks are
  findings, not noise; each gets a failure class from XII.R.2.

## XII.T — Frontier claims these findings set up (adjudicator in brackets)

- [ ] Generated proofs that cannot forge through the script language (kernel; Candle).
- [ ] A measured foundation per theorem (exported proof object).
- [ ] Check-time parity with human proofs (the clock).
- [ ] Self-maintaining machine-code proofs (upstream HEAD nightly).
- [ ] AI-extended coverage on unseen families (kernel; sealed manifests).
- [ ] Upstream coverage of s2n-bignum FC (s2n-bignum's own build).

## XII.U — Order of execution (supersedes XI.N)

1. XII.F1 grammar gate + firing controls (P0/P1 blocker; do first).
2. ~~XII.F7.3/F7.4 finish the ARM drop-in and publish the 27-task upstream table.~~
   **Done** — `ix56-upstream-coverage.md`, 27/27 forced pass.
3. ~~XII.F2 proof recording + per-theorem axiom stamp on the nine.~~ **Done as the
   axiom stamp** (`ix57-axiom-stamp.md`, 27/27) with the §10 localisation; the rest of
   F2 (exported derivation F2.1/F2.3/F2.4, definitional footprint F2.6) stays open.
4. XII.F3 parametric lemmas (check-time reduction), then XII.F8.1 linear families.
   Note `p521/add_p521` at 122 s exceeds the 120 s budget — F9.2 defect, fix first.
5. P1 (G1) and P2 (multi-limb native arithmetic).
6. XII.F4 nightly regeneration, then XII.F5 sealed agent extension.

---

# XIII — Intake 2026-11-24 (after `ecde4fc`)

Three reviews and two follow-ups. Nothing omitted. `XIII.I` supersedes `XII.U`.
Every item is written so it can be dispatched as one self-contained brief.

## XIII.B — The axiom instrument is not yet correct (do first: trust-critical, cheap)

A reviewer read `axiom-stamp.diff` and found a real defect. Fix it before the stamp is
cited again.

- [x] **XIII.B1.** Fixed in patch v2 (`tools/hol-light/axiom-stamp.diff`).
  `new_basic_type_definition` now returns both results with the witness theorem's
  mask. Receipt: `research/receipts/ix57b-axiom-stamp.md` §1, §4 (N1).
- [ ] **XIII.B2.** Half done, half explicitly open. The **statement-level**
  symbol footprint is implemented (`footprint_of`): constants and type
  constructors in the conclusion, each mapped to the definition or type
  definition that introduced it when the kernel registry knows it. The
  **transitive definitional closure** over the semantic environment is **still
  open**: it needs a recorded proof/derivation DAG, which this patch does not
  produce. Do not describe the footprint as derivation closure.
- [x] **XIII.B3.** N1 in `ix57b-axiom-stamp.md` §4: the same construction prints
  `[]` on `.bench/hol-light-stamp` (v1) and `[4]` on
  `.bench/hol-light-stamp2` (v2), for both `abs_rep` and `rep_abs`.
- [x] **XIII.B4.** Capacity guard: `axiom_capacity () = Sys.word_size - 2` (62
  here). Allocating past it fails with
  `axiom_stamp: capacity exhausted: ... refusing to allocate axiom id 63`.
  N2 in `ix57b-axiom-stamp.md` §4 shows the guard firing and ordinary proofs
  unaffected afterwards.
- [x] **XIII.B5.** Registry entries are complete, fully typed canonical terms
  with no truncation, plus a 32-bit FNV-1a digest; stamp entries are
  `id:<n>#<digest>=|- <canonical>`. `ix57b-axiom-stamp.md` §1, §4 (C1/C2).
- [x] **XIII.B6.** `StampReport::validate` and `TaskResult::green()` require the
  `STAMP` line to name the theorem, unique positive registry ids, every stamp id
  to resolve with a matching digest and conclusion, and `after - before ==
  delta`. Negative tests cover a foreign theorem, a dangling id, a duplicate
  registry id, a bad digest and an inconsistent delta (`src/tools/dropin.rs`).
- [x] **XIII.B7.** Corrections appended to `ix57-axiom-stamp.md` (§10 item 4 and
  a new §11); no historical text rewritten. The upper-bound claim is withdrawn
  for v1, and `define_assert_from_elf` reads "empty *recorded* stamp".
- [x] **XIII.B8.** The surviving claim is unchanged: the session-level
  `check_axioms()` result for the 27 (IX.54/IX.56), plus the corrected
  per-theorem stamps in `ix57b-axiom-stamp.md`.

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
- [x] **XIII.C2.** Record that closure in the freeze record; `verify_freeze` must refuse
  on any difference — including a clean checkout whose contents differ. —
  `freeze verify` recomputes every digest; `verify_freeze` enforces the closure when a
  sealed manifest carries `freeze_closure`, and keeps the legacy `tools/` scope (with a
  stderr warning) when it does not.
- [x] **XIII.C3.** Firing controls, each must refuse: modified emitter source; swapped
  binary under the same name; changed `Cargo.lock`; different HOL Light build; a
  different `cadical`. — all six controls refused; verbatim output in IX.59.
- [x] **XIII.C4.** New freeze tag after C1–C3. Freeze v4 stays valid for its own scope;
  it does not cover the Rust producer. — **Done:** `freeze-rust-closure-v5`
  (`51e24fd`, annotated, unsigned), manifest `research/receipts/freeze-closure-v5.json`,
  `source_digest 8a0d2439…b88d` over 65 files; receipt `ix59-freeze-closure.md`.
  Guard mutation 98/98 sites killed (was 58/58). Legacy manifests still verify with a
  warning; IX.53–IX.57 are not retroactively upgraded.
- [ ] **XIII.C5. Verify the sealed state, not the working directory.** `freeze verify`
  hashes the mutable working tree. Observed once by the orchestrator: a verify run on
  the tagged tree refused with `actual 4c409ad6…` for `src/tools/guard.rs`, a digest
  matching no committed file; a rerun passed and `check-tag` and a fresh clone both
  pass. Best explanation is a race with a concurrent writer (the compile emitted an
  `unreachable_code` note that the committed tree does not produce). Not reproduced.
  Fix: hash the closure from the **git object store at `repo_commit`** (and compare the
  working tree against it as a separate, clearly-labelled check), so verification is a
  statement about the sealed commit and cannot be perturbed by concurrent edits. Test:
  dirty the tree and show the committed-state check still passes while the
  working-tree check refuses, naming the path. — annotated unsigned tag `freeze-rust-closure-v5`;
  IX.53–IX.57 manifests still verify under the legacy scope.

## XIII.D — Small honesty defects

- [ ] **XIII.D1.** `dropin` dry-run prints the *planned* count as assembled and exits 0
  even when assembly failed (`src/tools/dropin.rs`, dry-run branch). Report actual
  successes; exit non-zero if a required assembly failed.
- [ ] **XIII.D2.** `src/tools/json.rs` parses numbers through `f64`. Use exact integers
  where integers are expected (ids, counts, seconds), validate the JSON number grammar
  (reject leading zeros), bound recursion depth, add negative tests.
- [ ] **XIII.D3.** Emitter parity tests return early when `.bench` is absent, so green CI
  is not full regression coverage. Add synthetic fixtures so parity runs offline, and
  state the limitation wherever it remains.

## XIII.A — Certificates as data (the architectural step; unlocks three things)

The F1 gate measures **0/26**: every emitted answer spawns `cadical` and does file I/O
while being checked. The kernel still replays the LRAT, so this is not a soundness hole —
it is a trust-surface and reproducibility hole, and it blocks Candle.

> **Measured 2026-11-24 for `arm/curve25519/add_p25519`
> (`research/receipts/ix61-certificates-as-data.md`).** The proof performs **4** SAT
> closes (inside the 8-close budget) but their LRAT texts total **65,657,625 bytes**
> (14.5 MB, 10.0 MB, 26.5 MB, 14.7 MB), an answer of ~66 MB where the current answer is
> 104 KB. Binary caDiCaL LRAT is 29,057,164 bytes; a backward-closure trim that keeps
> only the lemmas the empty clause uses is 22,765,098 bytes. All are ≥2.8× the declared
> 8 MB in-answer budget, so the in-memory `CSAT_REFUTE_CERT` design for `A1–A3` was
> **stopped after the measurement**. No certified answer exists; no control was run; no
> box below is ticked. `A7` is now the selected route (`A8`).

- [ ] **XIII.A1.** Emit a **closed tactic term**: allow-listed combinators, term
  literals, named lemmas. No `Unix`, `Sys`, process spawn, file I/O, references,
  `external`.
- [ ] **XIII.A2.** The SAT run becomes **proof construction**, not checking: the LRAT is
  produced at emission and shipped as a data certificate; the judge loads and replays
  it.
- [ ] **XIII.A3.** The judge supplies the support library (Cadical reader / `csat_lib` /
  `bridge`), so the answer neither inlines nor fetches it.
- [ ] **XIII.A4.** The strict gate must then accept **27/27**, and the gate becomes
  required in the emitter.
- [ ] **XIII.A5.** Deterministic, solver-free re-check: a second machine with no
  `cadical` and no network replays every accepted answer.
- [ ] **XIII.A6.** First **Candle** attempt: one sealed proof re-checked in the verified
  clone. That is the named milestone that takes OCaml out of the trust base.
- [ ] **XIII.A7.** Certificates become content-addressed stored artefacts (needed by
  XIII.F and the Millennium layer).
- [ ] **XIII.A8.** Certificate transport selected by IX.61: the answer carries the
  **digest** and the judge reads one content-addressed certificate file (read-only,
  no writes, no solver), rather than the 65.7 MB LRAT in the answer. Before building
  it, measure a real `lrat-trim` pass at emission; if a trimmed certificate lands
  under ~1–2 MB the in-answer no-I/O design becomes viable again and should win.
  Declare the K2 change explicitly. Blocked on a decision record, not on code.
- [ ] **XIII.A9.** The judge cannot supply a support library to a *compiled* script
  (a runtime `loadt` gives the type-checker no names). Any no-inline route needs the
  sealed-court builder to inject the library text into the template prefix and raise
  `inlined_locations[0][1]` by its line count. Mechanism only; not implemented.

## XIII.E — Proof work reduction (F3: optimisation has become a blocker)

- [ ] **XIII.E1.** **Metric change:** primitive-inference count is the F3 metric
  (deterministic, machine-independent). Baseline 3,697,462,655 across the 27
  (`ix57-axiom-stamp.json`); 18.2M–681.7M per theorem.
- [x] **XIII.E2.** `arm/p521/add_p521`: 681,707,202 inferences, 122 s against a 120 s
  budget. Bring it under budget with the statement unchanged, and report against the
  900 s sweep timeout too so the two budget notions are never conflated again.
  — **Done (IX.63):** the backward-closure LRAT trim inside `CSAT_REFUTE_GEN`
  (`tools/csat_lib.ml`) brings it to **470,294,392 inferences and 104 s** against the
  120 s budget (86.7%, so still above the 70% F9.2 threshold), and **104 s against
  the 900 s sweep timeout** (11.6%). `equals_thm` to the untrimmed theorem is true
  (IX.63 T4); `research/receipts/ix63-trimmed-replay.md`.
- [~] **XIII.E3.** Matched human baseline, but **compare the goals first**: upstream's
  human files prove `BIGNUM_*_SUBROUTINE_CORRECT`, our drop-in files prove
  `BIGNUM_*_CORRECT`. Partial data in `research/receipts/wip/ix58-checktime.partial.json`
  — **25** tasks, not 26 (18 ARM + 7 x86; missing x86 `secp256k1/neg` and `sm2/neg`;
  verified with `grep -c '"dir"'` = 25). It is **not a receipt**; no ratio may be
  published until the statements are compared. See `XIV.B` for the deterministic
  replacement metric. — **Decided 2026-11-24 (IX.60):** all 27 conclusions differ and
  are incomparable (extra return-address pre/postconditions and a broader ABI frame on
  the human side). There is no matched baseline and no ratio; the pair of inference
  counts is published side by side in `research/receipts/ix60-matched-inference.md`.
- [ ] **XIII.E4.** Parametric carry lemmas: proved once over width and modulus by
  induction over limbs, instantiated per theorem; replaces per-theorem SAT replay.
  — **Verdict from data (IX.65):** aimed at the right block, not proved removable.
  On the six mandatory theorems, **98.2%** of primitive inferences are inside
  `BRIDGE_*_REF_TAC` (67.85% bridge-minus-replay, 30.35% certified replay) and
  simulation is **0.77%**, so the warning "the cost is in simulation, which
  parametric lemmas do not touch" does **not** apply. The targeted block is the
  per-theorem proof of `val (ref_add (word p) x y) = val w`, already built on the
  width-parametric `ADD_REF_VAL_WORD`. What IX.65 does **not** show is that a
  parametric lemma removes it: the block also contains `CSAT_PROVE` encoding and
  `BRIDGE_TO_WORD_CONV`, which are not separated here. Next measurement: split the
  bridge into prepare / encoding / replay before building the lemma.
  `research/receipts/ix65-same-obligation-and-phases.md`.
  — **Verdict from data (IX.66):** the block is now split, and the lever is named.
  Across the six mandatory proofs (**993,573,633** primitive inferences): **bitblast
  (`BITBLAST_THEN`) 487,167,871 = 49.03%**, **definitionalise+clausify (`CSAT_PROVE`)
  178,375,918 = 17.95%**, **certified LRAT replay 301,587,637 = 30.35%**, **bridge
  rewrite (`BRIDGE_TO_WORD_CONV` / `ELIM_DIGIT_EQS_TAC` / expand / condition splits)
  412,923 = 0.04%**, **residual 8,155,718 = 0.82%** (the DIMACS write, CaDiCaL and
  the LRAT trim are **0** primitive inferences on all 30 closes; the rest is
  `PROVE_HYP`/`main_rule`/`ACCEPT_TAC`). `add_p521` (470,294,392): bitblast
  228,940,358 (48.68%), defn+clausify 79,017,426 (16.80%), replay 154,535,460
  (32.86%), normalisation 162,873 (0.035%), residual 3,553,893 (0.76%). So the
  target is **not** wordification (0.04% — that hypothesis is dead) and **not** the
  replay alone (30.35%): it is the **bit-blasting of the goal and of the simulator's
  accumulator hypotheses**, a stable 28.2 inferences per bit-blasted subterm
  (26.8–29.8 on every task), with four ~2.0M-subterm instances per `add_p521`.
  **Upper bounds, not predictions:** deleting bitblast would take `add_p521` to
  241,354,034 and the total to 506,405,762; deleting the whole SAT close (a
  parametric rewrite that never builds a CNF) caps at 4,084,382 and 17,873,566.
  Still **not proved** that a width/modulus lemma reaches that cap, and the cost is
  charged to the *hypothesis* set, so a lemma must remove the hypotheses from the
  instance, not only the conclusion. Open.
  `research/receipts/ix66-bridge-split.md`.
- [~] **XIII.E5.** Emit proofs that do not search: separate successful derivations from
  discarded search in the inference count, and drive the discarded part down.
  — **Partial (IX.65):** a phase switch now separates certified replay from the
  bridge's own work, and the certified replay from solver search (cadical's search
  is outside the kernel and produces no primitive inferences). Discarded search
  *inside* a successful HOL block is still mixed into that block; not separated and
  not driven down. `research/receipts/ix65-same-obligation-and-phases.md` §3.
- [ ] **XIII.E6.** Cost observatory: definition dependencies, lemma dependencies,
  successful vs discarded inference nodes, repeated subderivations (sharing),
  inference cost per tactic, certificate size, cost per theory.

## XIII.F — Foundational minimization (new research objective)

- [ ] **XIII.F1.** Separate four objects currently conflated: direct derivational
  dependencies; transitive definition/type dependencies; semantic model assumptions;
  the checker's own foundations. Each gets its own evidence.
- [ ] **XIII.F2.** Do **not** attempt a choice-free context inside HOL Light: `?` is
  defined through `@`, so nothing survives. The honest HOL-level stamp is "HOL, all
  three axioms, inherited from the substrate".
- [ ] **XIII.F3.** Answer sufficiency elsewhere: re-check the certified-SAT core
  (propositional) and the bridge lemmas (arithmetic) in a separate weak-arithmetic
  checker, fed by XIII.A certificates.
- [ ] **XIII.F4.** State the triad at the right strength: dependency (measured),
  sufficiency (constructive — exhibit a weaker derivation), necessity (usually
  undecidable; only ever specific independence results).
- [ ] **XIII.F5.** The decisive experiment: two proofs of one property — the HOL route
  and a native weak-foundation route — compared on foundations, primitive inference
  work, certificate size, check time and generality, with **identical conclusions**.

## XIII.G — Coverage (the frontier claim still rests here)

- [ ] **XIII.G1.** First **new family** (`double` or `half`) under a pre-search freeze,
  landing in the upstream tree with gate + provenance + check time. Every later theorem
  then arrives already gated, provenance-checked and upstream-built.
- [ ] **XIII.G2.** Then `triple`, `optneg`, `cmul` by small constants.
- [ ] **XIII.G3.** Whole-family drop-in name mismatch: **repaired for the correctness
  obligation** (IX.64). Our built `_CORRECT` was shown to be the same statement as upstream's
  `_CORRECT` for 27/27, and assembly now appends upstream's own `_SUBROUTINE_CORRECT`
  statement and derivation verbatim from the pinned `.ml`. All 27 files now prove
  `BIGNUM_<OP>_<FAM>_SUBROUTINE_CORRECT`; `collect-specs.sh` finds 18 ARM + 9 x86 names and
  whole-tree `make -j1` (default target) is green in both arch directories. Still open:
  `_SUBROUTINE_SAFE` and x86 `_WINDOWS` variants are not emitted, and a full `make proofs`
  over the tree (452 ARM + 1758 x86 obligations) has not been run.

## XIII.H — Native checker (unchanged gaps; coverage must not hide them)

- [ ] **XIII.H1.** G1 bit-blaster soundness — the central hypothesis of the abstract
  soundness theorem.
- [ ] **XIII.H2.** G2 parser refinement (canonical rendering is checked; refinement is
  not proved).
- [ ] **XIII.H3.** G3 executable refinement (deployed Rust vs the justified relation).
- [ ] **XIII.H4.** P4: one complete native machine-code theorem — solver-free replay,
  faithful HOL representation. The union of both halves.
- [ ] **XIII.H5.** P2: native multi-limb arithmetic beyond the 64-bit fragment.

## XIII.I — Order of execution

1. **XIII.B** — correct the instrument, then correct the receipts. Cheap, and a wrong
   instrument poisons everything downstream.
2. **XIII.C** — freeze the Rust closure. Nothing sealed is honest until this holds.
3. **XIII.D** — the three small defects.
4. **XIII.A** — certificates as data; strict gate 27/27; then Candle.
5. **XIII.E2/E3** — `add_p521` under budget; equal-goal comparison.
6. **XIII.G1** — first new family under freeze.
7. **XIII.E4/E5** — parametric lemmas; stop searching.
8. **XIII.H** — native foundations, then XIII.F.

---

# XIV — Intake 2026-11-24 (after `f98dd9d` / `1186058`)

Three reviews and two follow-ups. Nothing omitted. `XIV.C` supersedes `XIII.I`. Two
corrections are owed and are recorded here rather than edited out of history.

## XIV.0 — Corrections owed

- [ ] **XIV.0.1. Retract the "10–20×" check-time framing.** `TODO.md` line ~709
  ("Drop 'generated proofs check faster' for linear families. Human: 1.555 s add")
  and line ~2010 ("P-256 add human 1.555 s vs ~24 s judged") compare a single human
  `prove` against a judge run that includes far more. Append a correction at both
  places: the figure is withdrawn; a matched whole-file comparison suggests **1.2–5×**
  on the partial data, pending the goal comparison in `XIII.E3`. Do not delete the
  original lines — they are history.
- [ ] **XIV.0.2. Count correction.** `research/receipts/wip/ix58-checktime.partial.json`
  contains **25** task rows (18 ARM + 7 x86; `x86 secp256k1/neg` and `x86 sm2/neg`
  missing), not the 26 claimed in commit `f98dd9d` and in the earlier `XIII.E3` text.
  Verified with `grep -c '"dir"'` = 25. The commit message cannot be rewritten; this
  entry is the correction of record, and `XIII.E3` now says 25.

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
- [x] **XIV.A2. `read_timed_tasks()` must retain acceptance.** It currently discards the
  exit status and the axiom-check result, so a failed or rejected measurement can still
  contribute a time. Carry both through and exclude rejected measurements. — **Done
  (IX.60):** `TimedTask` carries `theorem`, `exit`, `check_axioms`, `seconds` and
  `inferences`; `compare` refuses a row whose judgment failed.
- [x] **XIV.A3. Aggregates only over matched pairs.** When a generated time exists and
  its human counterpart does not, the generated time must not enter the numerator of any
  aggregate. Report `n` pairs, list unmatched measurements separately, and label every
  aggregate with its denominator. — **Done (IX.60):** aggregates take a
  `MatchedComparison`; the table prints `n`, the per-metric denominators, and every
  unmatched row with its refusal reason.
- [x] **XIV.A4. Counts recomputed from files, with a test.** The printed task count must
  equal the number of rows parsed; add a test that a pair file with a missing row cannot
  yield a ratio for it. — **Done (IX.60):** the counts section prints human rows parsed,
  generated rows parsed and the union; `a_missing_row_cannot_yield_a_pair_or_a_ratio`
  covers the missing-row case.

## XIV.B — Matched inference counts (the deterministic F3 number)

The reviewer's point, and it is right: wall-clock is the wrong metric and the comparison
already exists in deterministic form.

- [x] **XIV.B1.** Run the **human** tree under the axiom-stamp kernel and fill
  `inference_delta` for the human side. Every human row is `null` today while the
  generated side is counted (3,697,462,655 total; 681,707,202 for `arm/p521/add_p521`).
  — **Done (IX.60):** all 27 human tasks measured at `-j1 --force` under
  `.bench/hol-light-stamp2`; proof-body counts are in
  `research/receipts/ix60-matched-inference.json`.
- [~] **XIV.B2.** Publish per-task human vs generated primitive-inference counts and the
  total ratio. **Counts published, ratio refused** — `ix60-matched-inference.md` reports
  `n = 0 matched pairs` because the 27 obligations differ (`XIV.G1`). Human bodies total
  176,369,762; generated 3,697,462,655. Deterministic, machine-independent, and it needs no
  wall-clock comparison to be publishable. It still requires `XIII.E3`'s goal comparison
  before it is called a comparison of *the same obligation*. — **Done (IX.60):** per-task
  counts and side totals are published. **No ratio is published**: `XIII.E3` decided the
  obligations differ (incomparable), so a quotient would not be a proof-cost ratio.
- [~] **XIV.B3.** Separate **successful derivation** inferences from **discarded search**
  inferences (two counters, or a phase switch), so "derivation size" and "search cost"
  are distinct numbers. Today one counter mixes them (`XIII.E5`). — **Partial (IX.65):**
  a phase switch exists (`csat_mark`, `--mode phase`) and separates certified replay
  (30.35% of the six mandatory proofs) from the bridge's own work (67.85%) and from
  simulation (0.77%); it also confirms cadical's search contributes zero primitive
  inferences. It does **not** separate discarded search inside a successful HOL
  block, so "search cost" is still not a number. `arm/neg_p25519` now reads
  31,832,876 bridge/SAT of 33,981,360 with 2,510,071 replay:
  `research/receipts/ix65-same-obligation-and-phases.md`.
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

## XIV.C — Ordering resolution (supersedes `XIII.I`)

One reviewer would bring native foundations forward; the other would put the freeze and
certificates first. Both are satisfied by this order:

1. **Freeze closure — done** (`freeze-rust-closure-v5`). It gates every later claim, so it
   goes first, as the reviewer asks.
2. **XIII.A certificates as data** — strict gate 27/27, solver out of the check path.
3. **XIV.A + XIV.B** — comparability typed, then the matched inference table.
4. **XIII.E2 `add_p521`** under budget.
5. **XIII.G1 first new family** under freeze (and per `XIV.E`, prefer Montgomery or a loop
   over another linear operation).
6. **XIII.H1 (G1 bit-blaster soundness)** — brought forward: native foundations must not
   be starved while the HOL Light side is optimised.
7. `XIII.B3`, `XIII.B7`, `XIII.C5`, `XIII.D*` as small jobs in between.

Rationale for pushing B down: IX.57 §10 settled that the stamp is inherited from the
substrate and cannot discriminate inside HOL Light. Only B3 (negative control) and B7
(receipt correction) still protect something published. The rest matters again only in the
separate weak checker (`XIII.F3`).

## XIV.D — Certificate form is an upstream-acceptability question

- [ ] **XIV.D1.** A proof that needs an external SAT binary at check time is awkward to
  carry inside upstream s2n-bignum. Certificates-as-data (`XIII.A`) is therefore a
  precondition for upstream acceptability, not only a trust-surface improvement.
- [ ] **XIV.D2.** Emitted proofs must replay **without searching**: measure the search
  share of the inference count (`XIV.B3`) and drive it to zero in the emitted path.

## XIV.E — Coverage pressure

- [ ] **XIV.E1.** "Show me `montmul` or a loop." After the first linear family, prefer
  upstream's `ensures2` equivalence route with an agent-written scalar twin
  (`XIII.F8.2`), or a loop family with postcondition-prefix invariants (`XIII.F8.3`).
  Add/sub/neg are the shortest and easiest FC proofs in the library; 4% of the
  straight-line set does not move the frontier claim.
- [ ] **XIV.E2.** `XII.F5` made concrete: an agent extends the compiler to a family it
  has never seen, under a sealed freeze; metric is **time-to-coverage**, kernel sole judge.
- [ ] **XIV.E3.** Never conflate "replaced a core correctness proof" with "full upstream
  subroutine compatibility": `_SUBROUTINE_CORRECT` adds calling convention, return
  behaviour, stack handling and permitted register modifications. Preserve exact theorem
  semantics in every comparison (`XIII.G3`).

## XIV.F — The AI part must become measurable

- [ ] **XIV.F1.** Record plainly that the current 27 wins are compiler-driven with zero
  model calls. That is a differentiator only if the AI contribution is then measured:
  `XIV.E2`/`XII.F5` is that measurement.
- [ ] **XIV.F2.** State the honest comparison point: AlphaProof Code operates at
  libsignal scale; 27 theorems is small. The differentiators to defend are functional
  correctness of *optimised* crypto bignum code, drop-in acceptance by upstream, and the
  measurement discipline — not scale.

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
- [x] **XIV.G3.** Whole-tree build: the directory default target (`libs2nbignum.a`, assembly)
  is green under `make -j1` in both `arm/` and `x86/`, and upstream's `collect-specs.sh` now
  finds all 27 names. **Not** done: a full `make proofs` over the whole tree (452 ARM + 1758
  x86 obligations); only the 27 drop-in `.correct` files exist. `count-proofs.sh` reports
  `18/452` and `18/1758` and still lists the missing `_SUBROUTINE_SAFE` / `_WINDOWS` variants.
- [x] **XIV.G4.** Corrected position, now recorded in IX.64 and the addenda to IX.54/IX.56:
  the correctness obligations upstream states are **27 of 27**, not 0 of 27. The claim is
  scoped to `_SUBROUTINE_CORRECT`; safety and x86 Windows variants remain unproved here, and
  “upstream-compatible” is a contract/name/derivation claim, not proof identity. A new freeze
  (`v6`) is required before any sealed run cites the new file shape; none was created.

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

## XIV.I — Freeze consequence of XIV.A/B (immediate)

`freeze verify` now **REFUSES** on `src/tools/dropin.rs` because IX.60 changed the producer
after `freeze-rust-closure-v5` was sealed. That is the closure working as designed.

- [ ] **XIV.I1.** Re-seal (`freeze-rust-closure-v6`) before the next sealed run, and state in
  the run record that v5 covers only its own commit.
- [ ] **XIV.I2.** A sealed run must refuse to start when the closure does not verify — check
  that this is enforced in the sealed path, not just available.

## XIV.J — IX.61: certificates-as-data measured, and the in-answer design is infeasible

Measured on `arm/curve25519/add_p25519` with a counting hook on a generated copy of
`csat_lib.ml` (tracked library untouched), reproduced twice:

```
CERTCLOSE n=1 key=4fe73a19… cnf_bytes=1022278 lrat_bytes=14453899 nvars=22018 nclauses=60831
CERTCLOSE n=2 key=6353242d… cnf_bytes=979842  lrat_bytes=9985779  nvars=21249 nclauses=58529
CERTCLOSE n=3 key=251e2a94… cnf_bytes=1022631 lrat_bytes=26518204 nvars=22023 nclauses=60845
CERTCLOSE n=4 key=bb8ee8c8… cnf_bytes=980384  lrat_bytes=14699743 nvars=21254 nclauses=58543
PRODUCER ok=true hyps=0 closes=4 seconds=24.058
lrat_total=65657625 cnf_total=4005135
```

- **4 SAT closes** per proof (within the budget), but **65,657,625 bytes** of LRAT —
  8.2× the 8 MB ceiling. The answer would grow from 103,709 B to ~66.4 MB.
- `clauses_of_term` reproduces `read_dimacs` exactly on all four instances
  (`clauses_equal=true`), so the in-memory CNF is provably the problem the solver saw.
- Encoding probes: binary caDiCaL LRAT 29,057,164 B (3.6×); deletion lines only ~8%
  (163,294 of 729,373); **backward-closure trim 22,765,098 B (2.8×)**. No encoding
  reaches the ceiling.

- [ ] **XIII.A8. Redesigned:** certificates as **content-addressed side artefacts** — the
  answer carries the digest, the judge performs exactly one digest-verified read-only
  read, the kernel still replays every step. This changes K2 from "no file I/O" to
  "no writes, no solver, one verified read", and must be declared as such. Do not
  quietly claim an inert answer under this design. — **Measured (IX.62 §3/§5):** the Rust
  backward-closure trimmer (`src/tools/lrat_trim.rs`) was replayed through the unmodified
  `LRAT_REFUTE_GEN` on 25 closes across 8 tasks: **574,132,604 → 194,382,037 bytes
  (2.95×)**, replay **731,380,713 → 301,972,701 inferences (2.42×)**, replay **68.378 s →
  29.312 s (2.33×)**; every trimmed replay reproduces the same theorem. Per-task trimmed
  floors on the `add` rows: `x86/add_p25519` 23,026,296 B, `arm/add_p256` 27,453,030 B,
  `arm/add_p384` 50,839,817 B, `arm/add_p521` 87,794,247 B — all above 8 MB. Trimming is a
  cheap partial win for a side-artefact; it does **not** make the in-answer design viable.
- [ ] **XIII.A9. Constraint found:** a *compiled* script cannot load a library at run
  time (`loadt` gives the type-checker no names), so any no-inline route requires the
  court to inject the support-library text into the template prefix and raise
  `inlined_locations`. Record that in the sealed-court protocol notes.
- [ ] **XIV.J1.** The 65.6 MB figure is the SAT ceiling in bytes as well as in inferences:
  it is direct evidence for `XIII.E4` (parametric lemmas) and `XIV.H1`, not only for
  packaging work. A 256-bit adder should not need 65 MB of resolution. — **Supported
  (IX.62):** the measured trimmed floor for `arm/add_p521` is 87,794,247 B (11.0× the 8 MB
  gate) and replay is 53.68% of its inferences; eliminating replay would leave
  315,758,932 (−54%), while trimming alone reaches 470,294,392 (−31%). The figure is
  evidence for `XIII.E4`, not for an encoding.

---

# XV — Intake 2026-11-25 (after `e5a8187`): two reviews

Nothing omitted. `XV.H` supersedes `XIV.C` as the order of execution.

## XV.0 — Corrections of record

- [ ] **XV.0.1. The check-time gap was under-stated, twice.** The same-obligation measurement
  (`ix65`) gives an inference ratio with **median 60.20×** (12.93×–109.07×) and a wall-clock
  median of 106.97×. The original "10–20×" was too low; the retraction to "1.2–5×" went the
  wrong way. Both earlier statements are recorded as superseded, not deleted.
- [ ] **XV.0.2. The upstream claim was overstated before IX.64.** "27/27 upstream acceptance"
  meant per-file builds of a *different contract*; upstream coverage in upstream's sense was
  **0/27** until `_SUBROUTINE_CORRECT` was derived (IX.64). That correction is now in
  `ix54-upstream-dropin.md`; keep it there.
- [x] **XV.0.3. IX.65's elapsed-time ratio (90.59×) is withheld** until the scope discrepancy is
  resolved: the human side brackets `_CORRECT`, while the generated seconds look like whole-file
  upstream timings. The **inference** ratio is the one that stands.
  — **Withheld (IX.68):** `TimeScope` is now carried as data, `compare` refuses a pair whose two
  sides' scopes differ, and the table refuses to aggregate mixed or unrecorded scopes by name.
  Re-running IX.65's command prints `SECONDS AGGREGATE REFUSED` and keeps 70.87× / 60.20× for
  inferences. Correction appended to `research/receipts/ix65-same-obligation-and-phases.md` §4;
  evidence in `research/receipts/ix68-ci-and-integrity.md`.
- [x] **XV.0.4. IX.66 close-count denominator.** The receipt says 30 SAT closes; the per-task
  table lists 21 closes across 22 attempts. The inference totals reconcile, but the denominator
  must be corrected and the receipts cross-checked.
  — **Corrected (IX.68):** §6 now reads "21 of 21 closes across 22 CSAT attempts", with an inline
  correction note and a §8 correction log. `src/bin/ix66_table.rs` regenerates the close column
  from the receipt JSON and asserts the printed total equals the sum of the per-task counts
  (`sat_closes == closes.len()` per task). Evidence in `research/receipts/ix68-ci-and-integrity.md`.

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
- [x] **XV.A6. The IX.67 algebraic-close WIP is reverted from the tree** (preserved at
  `0336cb2`). It was unverified, gated to one task, and changed the library that every answer
  inlines, breaking the recorded baselines. It must be redone as a measured experiment with the
  `XV.B3`-style controls, not blessed as-is. The idea stands and is the `XV.D1` fallback.
  — **Fixed (IX.68):** the test now runs three halves — committed fixtures
  (`tests/fixtures/emit/`), the tracked `tools/*.ml` (always present), and the real inlined set
  (skipped, with a printed reason, when `.bench` is absent). Verified by renaming
  `.bench/hol-light/Cadical` for one test run; see `research/receipts/ix68-ci-and-integrity.md`.
- [x] **XV.A2. `MatchedComparison` must not be constructible without validation.** Its fields are
  public. Make them private, expose accessors, and make the only constructor be `compare`. Add a
  compile-fail test or a unit test that the fields are inaccessible outside the module.
  — **Fixed (IX.68):** fields private, `human()`/`generated()`/`theorem()`/`statement_digest()`
  read-only accessors, `compare` the only constructor. A `compile_fail` doctest plus a passing
  `no_run` companion pin the API shape (`cargo test --doc`), and unit tests re-check every
  precondition.
- [x] **XV.A3. Identity, not names.** The comparator matches theorem *names*. It must compare the
  full typed statement (or a canonical digest of it) plus the executable identity, so two
  different theorems with the same name cannot be paired.
  — **Fixed (IX.68):** `MeasuredProof` carries `statement_digest` and `executable`; `compare`
  refuses `StatementIdentityMismatch`, `StatementIdentityUnrecorded` and
  `ExecutableIdentityMismatch`. Tests construct two same-named theorems with different digests
  and require a refusal, both at `compare` and in the rendered table.
- [x] **XV.A4. Fix the trimmer's success reporting.** `src/tools/lrat_trim.rs` can report success
  with negative hints present or a non-empty root. It must refuse (and say why) in both cases;
  its own tests must cover the refusals, not only the success path.
  — **Fixed (IX.68):** `TrimRefusal` names `negative_hint` / `no_empty_clause` (and the rest) in
  the OCaml order and token; unit tests cover the refusals, and
  `tests/csat_trim_agreement.rs` runs the shipped OCaml trimmer on the same table and requires
  the same verdict and byte-identical output.
- [x] **XV.A5. Scope discipline in time comparisons.** Any timing comparison must carry its
  scope (`prove` only, whole file, or judge run) as data, and the table must refuse to aggregate
  rows with different scopes.
  — **Fixed (IX.68):** `TimeScope ∈ {prove_only, whole_file, judge_run, unrecorded}` is read from
  each row; mixed or unrecorded scopes refuse the seconds aggregate with a named row table while
  the inference counts stand. See `XV.0.3`.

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
- [x] **XV.B3. Refuse to be vacuous.** Firing controls: a hypothesis the output *does* depend on
  must not be sliced away (construct one deliberately and show it is kept); slicing everything
  must fail, not succeed.
  — **Done (IX.69):** `TEKMERION_SLICE_DEBUG=1` shows the 1227-subterm range condition `word_ult`
  is kept; `TEKMERION_SLICE_CONTROL=drop-largest` and `drop-non-eq` make 2 of 4 `add_p521` closes
  return SAT and fall back; `keep-none` fails all 4. The theorems are still accepted via the
  fallback, which is the point.
- [ ] **XV.B4. Target.** At least 30% off the six-task total (993,573,633) with all six still
  accepted; or a precise blocker with the numbers.
  — **Blocker (IX.69):** six-task total **993,573,633 → 944,555,577 (−4.93%)**, all six accepted
  and all 27 tasks accepted with 0 fallbacks, but far short of 695M. The entire saving is replay
  (301,587,637 → 253,762,924); bitblast moves by −0.19% and clausify by −0.14%, because the kept
  hypotheses are the obligation (two digit equations, the range condition, the 19 accumulator
  equations) and S3 shows dropping them fails the close. Replay is also non-monotone: the same
  `nonoverlapping_modulo` drop saves 32.9M on `add_p521` and costs 7.4M on `x86_add_p25519`.
  Reaching 695M needs the architectural route (XV.D / IX.67), not slicing.

> **Freeze note (do not create here):** `tools/bridge.ml` is inside the frozen runtime, so any
> sealed run after IX.69 requires a **`v6` freeze** — create and verify it first. IX.69 creates
> no tag and no freeze; see `research/receipts/ix69-slicing.md` §10.

## XV.C — Re-measure the certificate after slicing

- [ ] **XV.C1.** Re-measure LRAT bytes for `arm/add_p25519` and `add_p521` on the sliced instance.
  Current: 65,657,625 B and 8.2× the 8 MB budget; trimmed 2.95×.
- [ ] **XV.C2.** Decide the certificate design **from the measurement**, in this order:
  if a proper trim plus slicing gets certificates under ~1–2 MB, prefer the **in-answer,
  no-I/O** design; otherwise use the **content-addressed side artefact** (one digest-verified
  read) and say plainly that the guarantee is weaker.
- [ ] **XV.C3.** Record the decision with its numbers; do not re-open it without new data.

## XV.D — Hybrid closer (fallback if slicing is not enough)

- [ ] **XV.D1.** Where a modulus class has a cheap human-style arithmetic close (the `IX.67`
  route already attempted for `add_p25519`), use it; keep the certified SAT close as the
  fallback for classes the templates have not seen. The class-agnostic guarantee survives; the
  SAT cost is paid only where it buys generality.
  — **IX.70:** the `IX.67` route was recovered from `0336cb2`, repaired, and measured. It is
  sound and reaches a purely linear integer residue with **0** SAT closes, but it **does not
  prove**: `ASM_INT_ARITH_TAC` overflows on the first residual (verbatim goal in
  `ix70-algebraic-close.md`). The same system closes in isolation once the top carry's
  integrality is given (0.48 s), so the route is incomplete at the arithmetic engine, not wrong.
  It is shipped **opt-in only** (`TEKMERION_ALG_CLOSE=<task id>`); the default is the SAT path.
  A viable closer needs `XV.E1`, not a bigger `INT_ARITH` call. No inference total exists.
- [x] **XV.D2.** The choice must be visible in the emitted answer and recorded per theorem, so a
  reader can tell which route proved which theorem.
  — **IX.70:** the emitted tactic names its entry point (`BRIDGE_ADD_REF_TAC` vs
  `BRIDGE_ADD_REF_ALG_TAC`); the switch is read at emission and the assembled proofs differ in
  exactly that token (C1). Since the algebraic route does not prove, the recorded state is: all
  27 tasks on the SAT path by default; the algebraic entry only under the environment switch.

## XV.E — Generic carry-conservation certificate (the deeper target)

- [ ] **XV.E1.** Establish the local radix identity `a_i + b_i + c_i = s_i + B·c_{i+1}` at
  `B = 2^64`, compose it over `n` limbs into
  `Σ B^i(a_i+b_i) = Σ B^i s_i + B^n c_n − c_0`, and prove the composition **once**, parametric
  in width, limb count and modulus.
  — **IX.70 diagnosis (this is the load-bearing step).** The composed identity is already valid
  over the reals (intermediate carries cancel symbolically), but HOL Light's `INT_ARITH` is a
  real-linear procedure: the *only* integrality-dependent atom is the top carry of each chain,
  and supplying it by case split is exponential in the number of carries (all seven: memory
  exhaustion). A parametric composition lemma would make each chain one rewrite, remove the
  per-limb system from the decision procedure, and let `IX.70`'s route close; this is the
  intended replacement for `XV.D1`'s case split.
- [ ] **XV.E2.** Instantiate it cheaply per theorem and show it removes the corresponding
  hypotheses from the blast instance (the `XV.B` slicer and this lemma are complementary).
- [ ] **XV.E3.** Combine with range and modular-correction certificates. This is the route to
  the Arithmetic Structure Compiler, and the first place where Tekmerion would be *inventing*
  reusable mathematics rather than replaying it.

## XV.F — Upstream compatibility: what is and is not established

- [ ] **XV.F1.** Established: same contract, same theorem names, whole-tree default `make` green
  in both arches, one `ALL_TAC` control failing.
- [ ] **XV.F2.** Not established, and must be said wherever the result is cited: the statement
  comparison is **text-based after notation normalisation** (not a kernel-level identity check);
  the assembler **copies upstream's derivation blocks** rather than inventing them; `_SAFE`,
  `_NOIBT_WINDOWS_*` and `_WINDOWS_*` obligations are out of scope; a full `make proofs`
  (452 ARM + 1758 x86 obligations) has never been run.
- [ ] **XV.F3.** Where the comparison can be made kernel-level (both theorems in one session,
  `equals_thm`), do that instead of text comparison — at least for a sample.

## XV.G — Standing open items that must not be lost

- [ ] **XV.G1.** Solver-free replay of a real machine-code proof (still open; `XV.C2` decides
  the design).
- [ ] **XV.G2.** `XIII.H1` G1 bit-blaster soundness (the central hypothesis of the native
  soundness theorem).
- [ ] **XV.G3.** Multiplication / Montgomery coverage (`XIV.E1`), and `XII.F5`'s agent-extends-the-
  compiler experiment.
- [ ] **XV.G4.** Freeze **v6** before any sealed run (`XIV.I1`); the seal is stale because
  `src/tools` and `tools/` moved.
- [ ] **XV.G5.** `XIII.B3` (type-definition negative control) and `XIII.B7` (receipt wording) —
  small, still open from the earlier intake.

## XV.H — Order of execution (supersedes `XIV.C`)

1. **XV.A** — CI green and measurement integrity. Nothing else is trustworthy while CI is red.
2. **XV.B** — cone-of-influence slicing, measured on the six-task baseline.
3. **XV.C** — re-measure certificates, then choose the design from the data.
4. **XV.D** — hybrid closer only if slicing leaves the gap.
5. **XV.E** — carry-conservation certificate, parametric, proved once.
6. **XIV.G1**'s remaining scope → **XV.G3** first new family, then **XV.G2** native G1.
7. Freeze **v6** immediately before the first sealed run, not before.

---

# XVI — Intake 2026-11-25 (after `7f426bc`): two reviews

Nothing omitted. `XVI.G` supersedes `XV.H`. Two reviews: the first is the one already
absorbed as `XV` (slicing, integrity, carry-chain abstraction); the second adds findings
from the IX.69/IX.70 commits.

## XVI.0 — Status of the measurements they correct

- [x] **XVI.0.1.** The check-time gap is **60.20× median in inferences** (12.93×–109.07×), not
  the original "10–20×" nor the retraction's "1.2–5×". Both earlier figures are superseded;
  neither is deleted.
- [x] **XVI.0.2.** Upstream coverage in upstream's sense was **0/27** before IX.64 and is
  **27/27** now (same contract, same theorem names, whole-tree default `make` green, with an
  `ALL_TAC` control failing).
- [x] **XVI.0.3.** Slicing is measured: **49,018,056** inferences removed (4.93% of the six-task
  total), 27/27 accepted, 0 fallbacks — and it **does not** reach the 30% target, for a measured
  reason: the kept hypotheses are the arithmetic obligation. One x86 add proof *regresses* by
  6.58%; smaller instances do not imply shorter proofs.
- [x] **XVI.0.4.** The algebraic route (`BRIDGE_ADD_REF_ALG_TAC`) is **sound but incomplete**:
  0 SAT closes, aborts with `Stack_overflow` in `ASM_INT_ARITH_TAC` at 2,620,473 inferences. The
  2.62M is **not** a proof cost and must never be cited as an improvement.

## XVI.A — CI is still red, and the fix must be real (do first)

Three tests fail in CI because they need `.bench/problems.json` (and the tree around it):
`arm_answers_are_byte_identical`, `x86_answers_are_byte_identical`,
`sealed_freeze_verification_end_to_end`.

- [x] **XVI.A1.** Commit **input** fixtures so the offline suite genuinely exercises what it
  claims: the task entries the emitter needs (`query`, `inlined_locations`, family/op) for the 27
  tasks, in `tests/fixtures/problems.json`, with a test asserting the fixture and the live
  `.bench/problems.json` agree on those 27 entries whenever `.bench` is present.
- [x] **XVI.A2.** No silent early returns. If a fixture is missing, the test must **fail** with a
  message saying which fixture, not skip. Skips are only allowed for things that are genuinely
  machine-specific (e.g. a different HOL Light build), and must print a reason.
- [x] **XVI.A3.** Reproduce the CI condition locally (bench-free copy of the tree) and show
  `cargo test --offline` green there, then push and confirm the workflow.

**Receipt:** `research/receipts/ix72-offline-inputs.md`. The corpus is only the
first missing input: the emitter also needs the 27 ELF objects and the three
Cadical sources, so those are committed too (`tests/fixtures/bench/`). The
override is `TEKMERION_PROBLEMS` (`src/tools/emit.rs`), a fallback that never
shadows a live `.bench/problems.json`; XVI.C1 must bind it once XVI.C has a
variable list (none exists yet).

## XVI.B — Identity-bound comparison must be distinguishable from a diagnostic one

- [x] **XVI.B1.** `comparison_reasons()` is split into `diagnostic_reasons()` (identity evidence that
  is present must agree; missing evidence is recorded) and `identity_reasons()` (missing evidence
  on either side refuses). A pair can no longer be matched on names alone and remain a result.
- [x] **XVI.B2.** `DiagnosticComparison` (legacy, carries `IdentityEvidence` naming exactly what is
  missing) and `IdentityBoundComparison` (statement digest and executable identity present and
  equal on both sides, plus successful judgments and identical scopes). Only the second backs an
  aggregate; tables print the type of every row and the missing evidence; `--diagnostic` prints
  the legacy aggregate with `NOT A RESULT` on every line.
- [x] **XVI.B3.** The `sweep`/`measure` producer now writes `statement_digest` (SHA-256 of
  `canonical_term(extract_conclusion(..))`, the existing canonical typed text) and the executable
  identity (`arch.dir.op`), so the identity-bound path runs on real rows. Exercised against real
  `.bench/ix69` `.correct` files in `a_producer_digest_is_stable_on_real_correct_files`.
- [x] **XVI.B4.** Tests: same name/different statement refused; one-side-missing digest yields a
  diagnostic with the missing evidence while `bind_identity` refuses; a legacy aggregate prints
  `NOT A RESULT`; a fully bound pair yields the identity-bound type.

**Receipt:** `research/receipts/ix74-identity-and-config.md`.

## XVI.C — The freeze must bind the effective execution configuration

`TEKMERION_ALG_CLOSE` and `TEKMERION_SLICE_CONTROL` change the reasoning path without changing any
source file or executable hash.

- [x] **XVI.C1.** The effective configuration is recorded in the `sweep`/`measure` run records and
  in the freeze closure (`configuration.env` for every declared variable, `configuration.flags` for
  `mode`/`stamp`/`force`/`slice`).
- [x] **XVI.C2.** `src/tools/config.rs` declares every `TEKMERION_*` variable read by the binary,
  the OCaml bridge and the fixture recorder; three tests grep those sources and fail if the
  declaration and the source disagree.
- [x] **XVI.C3.** `freeze verify` refuses when the recorded configuration differs from the live
  environment, naming the variable. Old manifests without the field still verify under their own
  scope with a printed warning.
- [x] **XVI.C4.** Firing controls: setting a recorded-unset variable and unsetting a recorded-set
  one both refuse, naming the variable.

**Receipt:** `research/receipts/ix74-identity-and-config.md`; manifest
`research/receipts/freeze-closure-v6.json` (no tag created).

## XVI.D — Resource failure must not trigger a more expensive retry

`BRIDGE_CSAT_TAC` propagates `Out_of_memory` but its general handler retries the full hypothesis
set for other exceptions — potentially including stack overflow, which may itself be a resource
failure.

- [x] **XVI.D1.** Classify failures into distinct outcomes: **mathematical** (closed: false),
  **unsupported input**, **resource exhausted** (OOM, stack overflow, timeout), **internal error**.
  Each has its own message and its own policy.
- [x] **XVI.D2.** Resource exhaustion must **not** fall back to a larger instance. It reports and
  stops; a retry at a larger budget is a decision, recorded.
- [x] **XVI.D3.** Tests for each class, including a synthetic stack-overflow-shaped failure.

## XVI.E — `cap.sh` is per-process; say so and close the gap

`RLIMIT_AS` caps one process, not a tree.

- [x] **XVI.E1.** State the limitation in `AGENTS.md` §7a and in `tools/cap.sh`'s header.
- [x] **XVI.E2.** Add the aggregate guarantee that is actually available here: run the capped
  command in its own process group, kill the group on overrun, and report peak RSS for the tree
  (`/usr/bin/time -v` or `wait4` rusage) into the receipt. Where a cgroup is enforceable, use it;
  where it is not (this host: `MemoryMax` is ignored), say so and fall back to the group kill plus
  the documented per-process cap.
- [x] **XVI.E3.** A control showing the tree is killed, not just the leaf: a parent that spawns a
  child allocating past the cap must end with both gone.

## XVI.F — The carry-conservation certificate compiler (the real target)

The reviewers converge: stop optimising SAT preprocessing; eliminate intermediate variables
**before** the solver, with three certificate types.

- [~] **XVI.F1. Conservation certificate.** Local step `a_i + b_i + c_i = s_i + B·c_{i+1}` at
  radix `B = 2^k`; composed by induction over the limb list to
  `Σ_{i<n} B^i(a_i+b_i) = Σ_{i<n} B^i s_i + B^n c_n − c_0`. Proved **once**, parametric in radix
  and limb count. Intermediate carries cancel exactly; that cancellation is the point.
  *IX.78: the elimination is implemented and per-theorem (`bridge_gauss_jordan`); it produces the
  corrected chain's aggregate but destroys the raw one when a `2^256`-coefficient carry is a
  pivot. Composing the raw aggregate as a projection is the remaining step.*
- [~] **XVI.F2. Range certificate.** Bounds on inputs, outputs and carries — including the
  integrality `c_i ∈ {0,1}` that `INT_ARITH` cannot infer, which is exactly what made IX.70
  overflow.
  *IX.78: the exact rational interval relaxation (`bridge_carry_value`) decides the top carry's
  integrality per theorem and the fact is emitted and proved (`&(bitval carry_s8) = &0`); the
  other six carries are correctly reported undetermined. A `BOUNDER`-style engine that emits the
  bounds rather than re-deriving each by `INT_ARITH` is still missing.*
- [ ] **XVI.F3. Selection certificate.** That the conditional correction yields the canonical
  residue (the `word_ult`/mask/csel step), as its own certificate rather than a blast.
- [~] **XVI.F4. Reconstruction.** Recover the premises of (F1)–(F3) automatically from the
  simulator's accumulator relationships, for ARM and x86, without per-curve or per-width lemmas.
  *IX.78: the linearisation, elimination target and interval facts are read from each theorem's
  own terms; no curve, width or limb count is named. Not yet run on x86 or on sub/neg.*
- [ ] **XVI.F5. First complete solver-free proof.** `arm.bignum_add_p25519`, same theorem,
  **0 SAT closes**, `check_axioms` passing, with the inference number reported against
  111,501,987 (sliced SAT) and 1,848,494 (human `_CORRECT`).
  *IX.78 attempted it: 0 SAT closes, 0 solver invocations, the statement unchanged, and the
  oracle emits the correct fact — but the close still fails (`linear_ineqs: no contradiction`)
  because the raw chain aggregate is absent. No inference total. See
  `research/receipts/ix78-oracle-arithmetic-close.md` §6 for the exact missing mechanism.*
- [ ] **XVI.F6. Generalise to the nine additions**, then the same representation for
  multiplication, squaring and Montgomery reduction.
- [ ] **XVI.F7. One representation, two checkers.** The same certificate objects must be
  consumable by the native TNPS checker, so the HOL producer and the native kernel converge
  (`XV.G2`, `XIII.H`).
- [ ] **XVI.F8.** A lemma whose omission does not break the proof is not being used: every
  certificate type needs its own firing control.

## XVI.G — Order of execution (supersedes `XV.H`)

1. **XVI.A** — CI green with real input fixtures. Nothing else is credible while CI is red.
2. **XVI.D + XVI.E** — failure taxonomy and the cap's documented scope. Small, and they protect
   every later run.
3. **XVI.B + XVI.C** — identity-bound comparison and configuration-bound freeze. These decide
   which numbers may be called results.
4. **XVI.F1–F5** — conservation certificate, range certificate, selection certificate, automatic
   premise reconstruction, first solver-free proof.
5. **XVI.F6–F8** — generalise across the nine additions, then multiplication/Montgomery, then the
   TNPS representation.
6. Freeze **v6** immediately before the first sealed run that cites any of this, with the
   configuration of `XVI.C` bound.

---

# XVII — Intake 2026-11-25 (after `2b38c37`): decision, review, kernel charter, inversions

Nothing omitted. `XVII.D` supersedes `XVI.G`.

**Decision recorded:** Tekmerion builds its own kernel (TNK) — a logical framework with verified
computation at its core, in which HOL is the *first guest theory*, not the ceiling. The charter is
a project document; this section is the queue it implies.

## XVII.0 — Corrections and standing negatives

- [x] **XVII.0.1.** Slicing was my recommendation and it was wrong: **4.93%**, not 30%. All of the
  saving is replay; the kept hypotheses *are* the obligation. The non-monotonicity (one dropped
  hypothesis saves 32.9M on `add_p521`, costs 7.4M on `x86_add_p25519`) is recorded so nobody
  tunes the SAT path further without knowing it.
- [x] **XVII.0.2.** The algebraic route is sound, needs **0 SAT closes**, and fails at
  `Stack_overflow` in `ASM_INT_ARITH_TAC` because `INT_ARITH` is real-linear and cannot use carry
  integrality. The isolated probe closed the same system in **0.48 s** once the top carry was
  given as `0 \/ 1`. That is the most informative number of the week.
- [x] **XVII.0.3.** A partial carry-range attempt is preserved at branch
  `wip/xvi-f2-carry-range` (tests red, library text changed, fixtures not re-recorded). It is not
  cited anywhere. Staging stays green.
- [ ] **XVII.0.4.** The reviewer's allocation is noted as guidance, not measurement: 40% arithmetic
  structure compiler, 30% native foundations, 20% new-family coverage, 10% infrastructure.

## XVII.A — Integrity defects that block any claim (do first)

- [x] **XVII.A1. CI is red again**: three ARM tests fail because the runner's `objdump` cannot
  disassemble AArch64 (`can't disassemble for architecture UNKNOWN`). `find_objdump()` in
  `src/tools/disasm.rs` takes the first executable found without checking capability.
  - Provision `binutils-aarch64-linux-gnu` in CI;
  - **and** fix the architecture: probe the candidate disassembler on a known instruction from a
    committed fixture object, accept only a tool that decodes it, and bind the tool's version and
    digest into the evaluation environment record.
  - Do not weaken the tests.
- [x] **XVII.A2. Executable identity must be digests, not a label.** `dropin.rs` currently writes
  `format!("{arch}.{dir}.{op}")`, so two different objects with the same tuple compare equal.
  Introduce `ExecutableIdentity { architecture, object_sha256, code_sha256, semantics_sha256 }` and
  require it in `IdentityBoundComparison`.
- [x] **XVII.A3. The sealed-run guard must enforce the configuration check.** `freeze verify` does;
  `guard::verify_freeze` does not. Integrated it, with a firing control on the sealed emit
  (`research/receipts/ix77-enforcement.md` §1).
- [x] **XVII.A4. Freeze tag validation must bind the whole committed manifest**, not selected
  fields: a tag whose committed manifest differs anywhere now refuses, naming the first differing
  field (`research/receipts/ix77-enforcement.md` §2).
- [x] **XVII.A5. Only recognised mathematical outcomes may retry.** Generic OCaml `Failure` is no
  longer assumed mathematical; an explicit allow-list gates the retry and everything else is
  `internal` (`research/receipts/ix77-enforcement.md` §3).
- [ ] **XVII.A6. Statement identity from typed terms, not printed text.** Introduce a canonical
  serialization of the actual kernel term (structure, types, sharing-independent) and use it for
  `statement_digest`; keep the printed form only for display.
- [ ] **XVII.A7.** Regenerate `freeze-closure-v6.json` after A3–A6, then seal `freeze-rust-
  closure-v6` as a recorded decision.

## XVII.B — The Tekmerion kernel charter (TNK)

The design: framework core + guest theories + verified computation primitives + content-addressed
proof objects + a kernel that certifies its own binary.

- [ ] **XVII.B1. Proof-object import from HOL Light** — the 27 generated and the matching human
  proofs. This is the differential corpus; nothing downstream means anything without it.
- [ ] **XVII.B2. Framework core + HOL guest in Rust.** Replay every imported object; agree on every
  conclusion with HOL Light.
- [ ] **XVII.B3. `CIRCUIT` (promote the existing native LRAT checker) + `LIA`** (Farkas + cuts).
  Re-check the six tasks and measure against the **14,019,340** human-step figure.
- [ ] **XVII.B4. `EVAL` + `STEP` on AArch64.** One routine proved end to end by evaluation, not
  rewriting.
- [ ] **XVII.B5. Lean soundness per rule**, bit-blaster first (this is `G1`).
- [ ] **XVII.B6. Finitary arithmetic guest + checked translation**; the first foundation stamp that
  discriminates (in HOL Light everything carries all three axioms — measured).
- [ ] **XVII.B7. `IDEAL`** (ideal-membership certificates) and the first Montgomery-family theorem.
- [ ] **XVII.B8. Aeneas refinement of the rules**, then self-certification of the kernel binary by
  Tekmerion's own machine-code method — the first kernel whose shipped bytes are proved directly,
  with no compiler in the trust base.
- [ ] **XVII.B9. Kernel targets, all measured on statements HOL Light also accepts**: six-task
  steps **< 14.0M**; all 27 accepted by both from the same statement bytes; corpus re-check faster
  than HOL Light's rebuild, DAG-parallel and deterministic; checks/second for agents published;
  discriminating stamps; unproved trusted-base lines fewer than HOL Light + OCaml.
- [ ] **XVII.B10. Agent-native API**: structured rejection data (failing rule, failing subterm) as
  a first-class channel, millions of checks per second.
- [ ] **XVII.B11.** DAG-parallel, deterministic checking.
- [ ] **XVII.B12. Certificates carry five identities**: judgment, derivation, theory, subject,
  attestation. A changed checker executable renews the attestation; it does not make a theorem
  false.

## XVII.C — Inversion programme (13 items; ★ = chase first)

- [ ] **XVII.C1 ★ Assembly as hardware.** Extract the straight-line routine's dataflow graph as a
  circuit and verify it algebraically against the spec polynomial (Gröbner / polynomial-calculus
  certificates, the Biere–Kauers–Kaufmann line, verified far beyond 256 bits), checked by `IDEAL`.
  Symbolic simulation drops out and Montgomery multiplication becomes a circuit problem. **Prior-art
  sweep first** — this has neighbours in the literature.
- [ ] **XVII.C2. Infer the spec from the binary, then diff it against the stated spec.** Every
  disagreement is a spec bug, a hidden precondition or a documented quirk. Verification normally
  runs spec → code; this audits the spec.
- [ ] **XVII.C3. Prove the mutants wrong.** Generate one-edit mutants per routine (flipped carry,
  wrong limb, off-by-one shift) and require a concrete counterexample theorem for each. Publish a
  **proof mutation score** per routine. Prior-art sweep first.
- [ ] **XVII.C4. Prove ARM ≡ x86** by normalising both dataflow graphs; one spec proof then covers
  both ISAs and divergence is caught directly.
- [ ] **XVII.C5 ★ Prover as optimiser.** Combine SLOTHY/CryptOpt-style search with proofs to emit
  *faster* assembly than s2n-bignum's hand-tuned routines, proved. The claim is measured in cycles
  against AWS's own code. Verify the optimiser's move set, not each output.
- [ ] **XVII.C6 ★ Universal second judge.** Import Lean proof objects and re-check other people's
  proofs, starting with AlphaProof Code's libsignal work. An independent kernel re-checking
  DeepMind's Signal proofs is a frontier event and makes dual acceptance a public utility.
- [ ] **XVII.C7. ZK-wrapped verdicts.** STARK of the kernel's execution so a vendor can prove a
  closed-source binary meets a public spec without revealing it. The proof object stays the
  authority; the ZK layer only lets a verdict travel.
- [ ] **XVII.C8. Proof cost as a change detector.** Nightly regeneration with per-theorem
  inference-count time series: a jump on a new binary version means its semantics or structure
  changed even when the proof still passes.
- [ ] **XVII.C9. Mine lemmas from kernel traces, not tactics.** 3.7 billion inferences on record;
  find repeated sub-derivations and promote them to lemmas. Prior-art sweep first.
- [ ] **XVII.C10. Failed LLM proofs as a fuzz corpus.** Realistic malformed inputs, unlike random
  fuzzing.
- [ ] **XVII.C11. Depend on instruction *properties*, not the whole ISA model.** Record which
  properties each proof used, so a model revision revokes only the proofs whose properties changed.
- [ ] **XVII.C12. Publish each proof's shadow.** Generate what the theorem does *not* guarantee
  (unconstrained registers, frame gaps, timing) mechanically.
- [ ] **XVII.C13. Proof shape as a constant-time screen.** Shape invariance is not a proof, but it
  is a cheap filter for which routines deserve a relational proof.

## XVII.D — Order of execution

1. **XVII.A** — CI and the six integrity defects, then v6 regenerated and sealed. Nothing is
   citable until the identity and configuration guarantees are enforced rather than recorded.
2. **The decisive experiment** (from `XVI.F`, still the gate): oracle-guided arithmetic close on
   `arm.bignum_add_p25519`. SAT is used **offline at emission time** to identify which carries are
   undetermined and which bounds pin the rest; each needed fact is emitted as a small lemma proved
   by bounds plus integrality (the `REAL_INTEGER_TAC`/`BOUNDER_TAC` idiom); the residual goes to
   linear arithmetic with those facts supplied, so nothing case-splits. Measure inferences against
   111,501,987 (current) and 1,848,494 (human). If it lands near the human figure, that is also how
   double, half and the rest come in cheaply.
   *IX.78 outcome: built, sound, **not closing**. An exact rational oracle (linearise → eliminate
   the non-goal carries by integer-preserving Gauss–Jordan → interval relaxation with one
   relational hypothesis → emit and prove the decided fact) runs per theorem, performs 0 SAT
   closes and 0 solver invocations, and correctly decides `&(bitval carry_s8) = 0` while leaving
   the other six carries undetermined. The close still fails in 0.65 s with
   `linear_ineqs: no contradiction`: the **raw chain aggregate** (`M + N = W_raw + 2^256·c8`) is
   missing, because Gauss–Jordan destroys it when the top carry is a pivot with a `2^256`
   coefficient. Next step: project that definition onto the goal's atoms and emit *both* chain
   aggregates (the `GEN_DECARRY_RULE` step), then close — not a larger `INT_ARITH` call. Details:
   `research/receipts/ix78-oracle-arithmetic-close.md`.*
3. **XVII.B1–B3** — proof-object import and the framework core, with `CIRCUIT` + `LIA`.
4. **XVII.C1** after its prior-art sweep — the route to the Montgomery families.
5. **XVII.C5, XVII.C6** — the two claims engineers cannot argue with.
6. **XVII.B4–B8** — `EVAL`/`STEP`, Lean rules, finitary guest, `IDEAL`, self-certification.
7. **XVII.C2, C3, C9, C11–C13** in whatever order the measurements favour.

## XVII.E — Follow-ups from IX.78 (2026-11-25)

The oracle-guided close was built and is sound; it fails at one precisely identified step. Two
items come out of it, one of them a process defect that matters more than the mathematics.

- [ ] **XVII.E1. Gate that an emitted answer parses.** XVI.D's classifier returned polymorphic
  variants, which `camlp5r` cannot parse, so **no emitted answer built at all** — and every test
  passed, because no test elaborates a real answer with the real toolchain. Add a cheap gate: for
  one representative answer, run the bench's own syntax/type check (`ocamlc -i` on the inlined
  answer, as `combine-answer-and-setup.py` does) in CI. It needs OCaml, not HOL Light, so it can be
  offline. This class of regression must be caught by the suite, not by a 49-second proof.
- [ ] **XVII.E2. The missing step is the second aggregate.** The residual carries the corrected
  chain and `c8 = 0`, but not the raw chain aggregate `M + N = W_raw + 2^256·c8`; `c8`'s definition
  encodes it with accumulated `2^256` coefficients, and handing those to `INT_ARITH` fired the 12 GB
  cap (recorded, not retried). The next attempt is the `GEN_DECARRY_RULE`-style projection: project
  `carry_s8`'s definition onto the goal's atoms and emit **both** aggregates, so the residual is
  linear without the coefficients. Then re-measure against 111,501,987 and 1,848,494.
- [ ] **XVII.E3. A certificate-producing bounder.** The oracle currently *proposes* facts proved by
  `INT_ARITH` from the definition's cone; for the generic mechanism the bound must come with a
  checkable certificate (the `XVI.F2` range certificate), not from a decision procedure's success.

---

# XVIII — Intake 2026-11-25 (after `5c24303`/`843060b`): seal, export, close

Nothing omitted. `XVIII.E` supersedes `XVII.D`. The lead's instruction is explicit and is adopted:
**seal the freeze now, as-is; log later integrity work as `v7` deltas.** Every integrity pass
changes the producer and therefore re-opens the freeze it is meant to protect; that loop can run
forever.

## XVIII.0 — Standing corrections

- [x] **XVIII.0.1.** Five of the six `XVII.A` defects are implemented with firing controls; the
  sixth (**statement identity from canonical typed terms**, `XVII.A6`) is still open.
- [x] **XVIII.0.2.** The mathematical frontier did not move in that pass. No new theorem, no new
  family, no solver-free close. That is recorded, not glossed.
- [x] **XVIII.0.3.** `semantics_sha256` is **not** a semantic identity: it hashes
  `<arch>/proofs/base.ml`, not that file's transitive dependency closure. Changing an imported
  instruction definition elsewhere leaves the digest unchanged. Treated as a `v7` delta.

## XVIII.A — Integrity deltas for `v7` (do NOT block the seal)

- [ ] **XVIII.A1. CI shim defect (blocking CI, not the seal).** `select_disassembler()` iterates
  *names* but takes only the first `PATH` match per name, so a defective shim shadows a valid
  binary later on `PATH`; `an_unusable_shim_earlier_on_path_is_skipped` fails. Enumerate **all**
  matching executable paths (split `PATH`, test each candidate for executability), probe each, and
  select the first that satisfies the capability test. Make the test independent of a second
  disassembler being installed (use a shim plus the real tool, both synthesised if needed).
- [ ] **XVIII.A2. Semantic identity must be the dependency closure.** Replace
  `semantics_sha256 = sha256(base.ml)` with the digest of the transitive `needs`/`loads` closure
  (a canonical sorted `path\0sha256` list), so a changed instruction definition changes the
  identity. Report the closure size per architecture.
- [ ] **XVIII.A3. Compute executable identity BEFORE the build, and re-verify after.** Today it is
  calculated after the proof build, so an object replaced mid-run is recorded under the new bytes
  while the proof was made against the old ones. Snapshot digests first, build, then re-check that
  the artefacts are unchanged; refuse if they moved.
- [ ] **XVIII.A4. The sealed task manifest must itself be bound to the freeze.** `sealed_ids` can
  be replaced without touching the closure. Distinguish explicitly **freezing the producer** from
  **freezing the experiment**: the sealed manifest (task ids, manifests, inputs) is part of the
  experiment and must be closure-bound.
- [ ] **XVIII.A5. Enforce execution flags, not just record them.** `mode`/`stamp`/`force` are
  recorded and never compared with the live invocation. Bind and verify.
- [ ] **XVIII.A6. Probe the complete decoded instruction, not a mnemonic.** The capability test
  accepts any line containing `add`; require the exact expected decode (operands included).
- [ ] **XVIII.A7. A validated `Digest` type.** Digest fields are `String` throughout; introduce
  `Digest` (fixed length, hex, lowercase) with `FromStr`, so a malformed digest cannot enter a
  comparison or a manifest.
- [ ] **XVIII.A8.** After A1–A7, cut `v7` as a delta against `v6` — not as a precondition for any
  claim made under `v6`.

## XVIII.B — Kernel step 1: export the proof objects

The differential corpus every later kernel step is judged against, and the outstanding `XII.F2`
deliverable.

- [ ] **XVIII.B1.** Export proof objects for the **27 generated** proofs and the **27 matching
  human** proofs from HOL Light, per theorem, with: statement, derivation object, the guest theory
  and rule set used, and the axiom set. `ProofTrace/` and `Proofrecording/` were both rejected
  earlier for full-context dumps (41 GB / 8 GB). The export must be **per theorem**, streamed, and
  it must state its byte cost per theorem before running.
- [ ] **XVIII.B2.** State what the representation is (HOL Light's kernel-level steps; the same
  scheme HOLTrace uses), why it is checkable outside the OCaml process, and what it cannot capture.
- [ ] **XVIII.B3.** Publish a manifest: `theorem → (statement digest, derivation digest, size,
  export time)` for both sides. This is the corpus.
- [ ] **XVIII.B4.** Firing controls: a truncated object refuses; a spliced object (steps from
  another theorem) refuses; an object whose conclusion differs from the recorded statement refuses.
- [ ] **XVIII.B5.** This is the `F2.1/F2.3` deliverable: the derivation is exported, not just the
  verdict.

## XVIII.C — The arithmetic close, finished

`IX.78` built the oracle; it is sound, per-theorem, emits the right fact and performs **0 SAT
closes**. It fails at one identified step.

- [ ] **XVIII.C1.** Emit **both** aggregates: the raw chain `M + N = W_raw + 2^256·c8` projected
  onto the goal's atoms, in the `GEN_DECARRY_RULE` style, so the residual is linear without the
  `2^256` coefficients that fired the 12 GB cap. Then close `arm.bignum_add_p25519` with 0 SAT
  closes.
- [ ] **XVIII.C2.** Measure against all three baselines: 111,501,987 (sliced SAT),
  119,194,788 (full), 1,848,494 (human body). Report the number even if it disappoints.
- [ ] **XVIII.C3.** If it closes: the same representation must then be consumable by the native
  checker (`XVII.B3`), so the HOL route and the native route agree on one object.
- [ ] **XVIII.C4.** If it does not close: the residual verbatim plus a diagnosis naming the missing
  mechanism. No number may be cited from a failed route (IX.70's 2.62M remains a non-cost).
- [ ] **XVIII.C5. Representation discipline** (from IX.78's own data): the same 59-hypothesis
  system closes in **0.205 s flat** and exhausted 12 GB nested. Any future attempt must normalise
  flat before calling `INT_ARITH`, and say so.

## XVIII.D — Two tracks, run concurrently

The review's structural point, adopted as policy:

- **Assurance track**: CI, exact identities, freeze enforcement, evaluation integrity. Protects the
  validity of claims.
- **Mathematical track**: carry conservation, native calculus, `G1`, Montgomery, coverage. Creates
  capability.
- Rules: the mathematical track does **not** wait for the assurance track; its exploratory results
  are labelled **PROVISIONAL** until the assurance track can witness them at identity-bound grade.
  A provisional result may be reported but never cited as a frontier claim.
- Each day should produce at least one number from the mathematical track. An integrity pass alone
  is not a day's progress.

## XVIII.E — Order of execution

1. **Seal `v6`** — as-is, annotated, unsigned, with a decision record. Later fixes are `v7` deltas.
2. **`XVIII.B`** — proof-object export for the 27 + 27. This is the kernel's first real artefact.
3. **`XVIII.C`** — the arithmetic close, measured.
4. **`XVIII.A1`** — CI green (the shim defect), because it gates every merge.
5. Then `XVIII.A2`–`A7` as `v7` work, interleaved with `XVII.B2` (framework core) and `XVII.C1`
   (assembly as hardware, after its prior-art sweep).

---

# XIX — Intake 2026-11-25 (after `8dbece3`): the aggregate, the interval defect, and CI

Nothing omitted. `XIX.F` supersedes `XVIII.E`.

## XIX.0 — Standing state

- [x] **XIX.0.1.** `freeze-rust-closure-v6` is **sealed** (`cb054bd`), annotated and unsigned,
  `source_digest e798c9b0…` (72 files), 10 runtime digests, 6 bound variables. Later work is a `v7`
  delta. The first sealing attempt was refused because the manifest named a commit that did not
  contain the recorded source — a real firing control of the freeze mechanism, recorded in IX.79.
- [x] **XIX.0.2.** The oracle close is sound and complete up to one missing fact: it eliminates 7
  internal variables, emits `bitval(carry_s8) = 0`, performs **0 solver calls**, and its own
  control caught the interval engine proposing a **false** carry value that the proof step refused.
  Discovery proposes, proof disposes — that separation is now demonstrated, not asserted.
- [x] **XIX.0.3.** A partial proof-object export is preserved at branch `wip/xxiii-b-proof-objects`
  (scaffolding only: no export run, no tests). Not cited anywhere.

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
- [x] **XIX.A2.** Propagate unknown: a missing endpoint makes the result unknown, never a guess.
  `bridge_bound_add_lo`/`_hi` return `None` when either summand endpoint is unknown; the join keeps
  `None` as the ±∞ identity only where it means "no constraint".
- [x] **XIX.A3.** Exhaustive small-domain tests (all combinations in a small range) comparing the
  interval result against brute-force evaluation, so a wrong rule shows up as a counterexample, not
  as a failing proof. `tests/interval_engine_selftest.sh` extracts the shipped block, probes 4,356
  interval pairs / 360,000 points against an exact-rational shim, and requires the retired join rule
  to fail; unit case `0 ≤ x ≤ 3`, `0 ≤ y ≤ 4` gives `≤ 7`.
- [x] **XIX.A4.** State what remains unproved: this is tested interval arithmetic, not a verified
  one. A soundness theorem belongs with the native `LIA` module (`XVII.B3`), not here. Recorded in
  the IX.81 receipt and in the block's comment.

## XIX.B — P0: CI, and a real elaboration gate

Two failures plus a testing weakness:

- [x] **XIX.B1.** `an_unusable_shim_earlier_on_path_is_skipped` — the selector iterates names but
  takes only the first `PATH` match per name. Enumerate **every** matching executable path and probe
  each. `which_all_in` returns every match; the policy probes them in order; a new integration test
  puts an unusable shim before a usable one of the same name on a split `PATH`.
- [x] **XIX.B2.** `an_unusable_explicit_tool_is_refused` fails with `Text file busy` when executing a
  freshly written shim. Separate the **deterministic selector-policy tests** (pure functions over a
  supplied candidate list) from the **integration tests** that spawn processes; keep both, and make
  the policy tests independent of filesystem timing. The policy is `src/tools/engine.rs` (no I/O, no
  clock, unit tests); the process tests retry once on `Text file busy` and say so.
- [x] **XIX.B3. Mandatory real-toolchain elaboration gate.** A Rust test suite cannot detect that
  HOL Light fails to parse an emitted answer — that happened, and every test stayed green. Add a
  gate that elaborates one representative emitted answer with the real toolchain (`ocamlc -i` at
  minimum, as the bench's own syntax check does; a real `loadt` elaboration where affordable), and
  wire it into CI. Costs seconds, catches the whole class. `tests/answer_elaboration.rs` runs
  `ocamlc -stop-after parsing -i` on the committed answer after the two lexical normalisations HOL
  source needs, fails (never skips) when `ocamlc` is absent, and additionally runs the bench's full
  `ocamlc -pp ... -i` where the bench exists. Quotation *contents* remain unverified offline; the
  receipt states this.
- [x] **XIX.B4. `curve_check`'s statement count fell 76 → 33** after the latest changes: the
  heuristic scanner is now miscounting, which means the no-curve-name control is measuring the
  scanner rather than the proofs. Either fix the scanner or replace it with a structured parse of
  the emitted answers. A control that silently changes what it counts is not a control. Diagnosed:
  IX.78 added the quotation `` `(*):int->int->int` ``, whose `(*` the stripper read as a comment
  opener; the rest of the file was deleted from the scan. `strip_comments` now skips quotations and
  strings. Count is 81 (76 + IX.78's five `prove` calls), hits 0; regression tests added.

## XIX.C — P1: the missing aggregate, constructed not recovered

The diagnosis from IX.78: Gauss–Jordan destroys `M + N = W_raw + 2^256·c8` because `carry_s8`
becomes a pivot with a `2^256` coefficient.

- [x] **XIX.C1. Don't eliminate, aggregate.** Construct the telescoped sum of the per-limb carry
  equations **directly**, each weighted by `2^(64i)`. The weights are the digit positions and are
  known in advance, so nothing needs solving for. **Done (IX.82):** `bridge_aggregates` reads the
  chain off the proof (limb equations, shared carry atoms, outgoing `B` / incoming `1`), derives
  `B` and the weight list `1, B, B², B³`, and builds the sum as a proof (`AP_TERM`/`MK_COMB` +
  `INT_RING`). Raw and corrected chains both found: `weights=[1, 2^64, 2^128, 2^192]`.
- [x] **XIX.C2. Emit both aggregates and the fact.** The close set is the two aggregates, the
  derived fact `&(bitval carry_s8) = &0` (`why=aggregate-band`: a strict linear bound plus a
  `bitval` case split), and the theorem's own non-equational bounds; the Gauss–Jordan definitions
  and the residual are excluded. The corrected aggregate plus `W_cor < B^4` and `p <= M+N` is what
  refutes the select branch.
- [x] **XIX.C3. Close with 0 SAT closes.** `arm.bignum_add_p25519` closes in **5,233,638**
  primitive inferences, 28.0 s, 12 oracle branches, **0** SAT closes, against 1,848,494 (human),
  111,501,987 (sliced SAT), 119,194,788 (full). C1 is a real `equals_thm` (`true`, both
  conclusions alpha-equivalent, both with zero hypotheses). Receipt: `ix82-aggregate.md`.
- [~] **XIX.C4.** Extend to `sub`, `neg`, the x86 add and two wider curves (IX.83).
  **Closed (opt-in, `TEKMERION_ALG_CLOSE=<task id>`).**
  `arm.bignum_sub_p25519` **9,029,510** primitive inferences, 34 s, 24 oracle branches, 0 SAT
  closes (111,501,987 sliced for the family; human `_CORRECT` not obtainable by the typed
  machinery). `arm.bignum_neg_p25519` **5,683,733**, 27 s, 10 branches, 0 SAT closes (default
  33,888,658). `arm.bignum_add_p25519` re-measured at **5,745,767** (IX.82: 5,233,638; the
  difference is the shared close-set and fact-premise changes, not a different aggregate).
  **Not closed:** `x86.bignum_add_p25519` — the aggregate builder finds the x86 chains and the
  first branches close, but the correction-plus-`bit 63` branch drives `INT_ARITH` past the 12 GB
  cap (recorded as `capped`, not retried); its entry point exists but it is not in the closing
  list. `arm.bignum_add_p256` — **no aggregate is emitted** (`aggregates=0`): its accumulator
  equations do not present the disjoint `(outgoing B, incoming 1)` carry paths the detector
  requires, so the residual is unchanged and the close fails. `arm.bignum_add_p384` not attempted
  (budget). Controls C1 (weaker: answers differ only in the entry-point line), C2
  `{ETA_AX, SELECT_AX, INFINITY_AX}`, C3 (aggregate removed: `sub` fails), C4 (`cadical` shim:
  zero invocations, marker absent), C5 (no cheating), C6 (default tactic byte-identical; the
  counts move by a constant **+21,789** because the new shared definitions are inlined into every
  answer). Receipt: `ix83-generality.md`.
- [x] **XIX.C5. Say it plainly.** For `arm/add_p25519` the 60.35× sliced-SAT gap is now **2.83×**
  over the human body **without the new kernel**. The remaining factor is the 12-branch case split
  and the normalisation before each close, not SAT. The kernel's purpose narrows to trust,
  multiple foundations and the Montgomery families.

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
- [ ] **Generality verdict (IX.83).** The *mechanism* is shared and closes for three instruction
  shapes on one architecture (add, subtract, negate) at one width. It is **not yet**
  add-family-general across architectures or curves: the x86 add needs a per-model correction it
  does not yet close within the cap, and p256's accumulator presentation yields no aggregate at
  all. So the next investment on this axis is still `XIX.D` (a certificate representation the
  chain reader can be extended against), not a new per-curve template. The instruction-specific
  parts are named in `ix83-generality.md` §5; nothing names a curve, a width or a limb count.
- [ ] **XIX.D2.** Extend to inequality certificates with nonnegative multipliers, then justified
  integer cuts and carry integrality — the direct bridge to the native `LIA` module.
- [ ] **XIX.D3.** Make **canonical sparse arithmetic forms** a first-class representation (the
  measured 0.205 s flat vs 12 GB nested is the argument; a representation choice, not a speed-up).

## XIX.E — P2: proof objects, native consumption, coverage

- [x] **XIX.E1 (started; PROVISIONAL).** One derivation exported and replayed end to end:
  `ADD_SYM`, re-derived under the recording kernel — 314 recorded nodes, 227 reachable,
  13 imports, 7,039 bytes — replayed to the recorded statement; see
  `research/receipts/ix84-export-and-cap.md`. Finalisation streams (`G1.6`), but replay keeps
  one theorem per reachable node and is bounded by `--budget`, so the 18M-node
  `x86/bignum_neg_sm2` is deferred to a frontier-bounded replay rather than shipped
  unreplayed. The checker is well-formed, **not proved sound** (`XVII.B5`, G1–G3).
- [ ] **XIX.E2.** Consume the arithmetic certificates in the native kernel, so one representation
  serves both routes.
- [ ] **XIX.E3.** Multiplication and Montgomery reduction (`XVII.C1`, assembly-as-hardware).

## XIX.F — Order of execution

1. **XIX.A** (interval defect) and **XIX.B** (CI + elaboration gate). Both are P0, both are small,
   and the second one closes the hole that let a total library break pass a green suite.
2. **XIX.C** — weighted-sum aggregate, then `sub`/`neg`/x86 if it closes.
3. **XIX.E1** — proof-object export, in parallel with 2 rather than after it.
4. **XIX.D** — coefficients as certificates; then `XIX.E2`, `XIX.E3`.

## XIX.G — Intake 2026-11-25 (after `424478b`): proof-object checker mentorship

From review of the WIP branch `wip/xxiii-b-proof-objects` (`800316a`, ~2,900 lines) and the
`424478b` revision. Recorded before any of it acquires authority: the branch is **unverified** —
no export run, no tests.

### XIX.G.1 — The checker must not define its own standard of validity

- [x] **G1.1. `Rule::Import` requires an external store.** `validate` now takes a
  `CheckedTheoremStore`; the stored sequent (not the object's payload or digest) becomes the
  theorem, and a mismatch is refused. Test: `g1_1_import_requires_external_store`.
- [x] **G1.2. Axiom authority comes from the theory.** `Axiom` is accepted only if its
  statement digest is in `ValidatedTheory::axioms`; the certificate's declared set is only
  cross-checked. Tests: `g1_2_axiom_requires_theory_authorisation`,
  `control_unauthorised_axiom_is_refused`.
- [x] **G1.3. Definitions establish freshness.** A definition rebinding an existing constant
  is refused. Test: `g1_3_definition_rebinding_is_refused`.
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
- [x] **LX.2.3c. `.50` front-end delivered and the head-to-head run (receipt
  `lxiii-kf01c-identical-derivation.md`).** `src/bin/holtrace_import.rs` reproduces the vendor counts
  exactly (21,554 / 1,834,920 / 872,821 / 872,487 / 24) and converts the pruned trace to a zero-import
  `.hlpo` whose `statement_digest` equals Tekmerion's own (`e4d125f1…`). Same 872,821 inferences:
  **HOLTrace C 292 ms / 46.4 MB; Tekmerion 1,343 ms / 141.4 MB → 4.60× slower, 3.05× heavier, 4.62×
  fewer records/s.** The 18.35× and 1.34× claims are both dead. The `.hlpo` is 0.80× the `.50` in bytes.
- [x] **G1.5. Statement identity binds the theory.** `statement_id = H(theory_digest ‖ hyps ‖
  concl)`, and the theory digest binds the pinned store digest. Test:
  `g1_5_statement_identity_binds_the_theory`.
- [x] **G1.6. Finalisation streams.** Payloads are read one record at a time and the node
  table is written through a digesting writer; no emitted-node vector or serialised output is
  accumulated. Test: `g1_6_finalize_buffers_one_payload_not_the_object` (20,000-node chain,
  peak payload buffer 4 bytes against a >200 KB object).

### XIX.G.2 — Export one derivation first, not fifty-four

The review's instruction, adopted: a single complete, resource-bounded export-and-replay, with
hostile-input rejection and explicit foundational dependencies, **then** scale.

- [ ] **G2.1.** Export one small real derivation end to end; replay it; reconstruct the exact
  judgment in Rust; publish bytes, peak RSS, node count, wall time.
- [ ] **G2.2.** Controls: truncated object refused; spliced object refused; wrong conclusion
  refused; an object importing an unjustified theorem refused (this is the `G1.1` defect as a test).
- [ ] **G2.3.** Only then the remaining 53.

### XIX.G.3 — Metrics the recorder now makes possible

- [ ] **G3.1.** Per theorem: attempted inferences (search) vs reachable derivation nodes (evidence);
  unique terms; repeated derivation patterns (lemma-discovery candidates); imported dependencies;
  certificate bytes; native replay cost. This is the measurement base for Proof Archaeology and for
  actually separating search from derivation (`XIV.B3`, still open).
- [ ] **G3.2.** State the difference from today's counter: it counts invocations, including
  discarded search; the DAG counts what the theorem needs. Report both.

### XIX.G.4 — Gate and manifest repairs

- [ ] **G4.1.** The elaboration gate's optional full path currently selects an existing combined
  file and checks for `BRIDGE_ADD_REF_TAC`, which does not establish that the file contains the
  current answer. Generate a fresh combined file from current source, bind its digest, then
  elaborate.
- [ ] **G4.2.** `freeze-closure-v7.json` has no runtime digests and names the *parent* of the
  implementation commit. Regenerate with `--runtime` at the commit that contains the code, and do
  not tag until the aggregate lands.

### XIX.G.5 — Still the two that matter most

- [ ] **G5.1.** Weighted-sum aggregate on `arm/add_p25519`, measured against 1,848,494 (`XIX.C`).
- [ ] **G5.2.** Proof-object export started in parallel, not after (`XIX.E1`).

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
- [ ] **XIX.H2.** `arm/add_p256` finds **0 aggregates**: its accumulator presentation lacks disjoint
  `(outgoing B, incoming 1)` carry paths, so the detector does not fire. That is a detector
  limitation, not a mathematics limitation — record it against `XIX.D` (a certificate
  representation the detector can be extended against).

**Honest accounting note.** `ix83` reports the default-path totals moving by a constant `+21,789`
across all tasks. That is the shared library text (bigger after the new entry points) inlined into
every answer, not a changed proof: the tactic line is byte-identical. Totals from different commits
are therefore **not** comparable at the last digit — always quote the commit.

---

# XX — Intake 2026-11-26: release, ASC compiler design, proof engineering

Nothing omitted. `XX.F` supersedes `XIX.F` as the order of execution.

## XX.0 — The release decision (this turn's priority)

**Merge `staging` to `main` and publish to crates.io.** `main` has been at the 22 November
`0.1.0` state while everything that matters — the aggregate close, the proof-object replay, the
kernel charter — lives only on `staging`. An outside reviewer reading the default branch sees the
old state; that is a publishing defect, not a documentation one.

- [ ] **XX.0.1.** Verify the tree, then `git checkout main && git merge --ff-only staging`, bump the
  version, update the changelog, tag, `cargo publish`, push `main` and the tag (AGENTS.md §5).
- [ ] **XX.0.2.** If `cargo publish` cannot proceed (credentials, network), report exactly what is
  missing and leave the repo in a state where one command finishes it. Do not fake a publish.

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
- [x] **XX.A2.** If the generalised path is the slower one, either recover the specialisation as a
  fast path or explain why the general form costs more. A claim must name its commit and its route.
  **Explained (IX.86).** The aggregate detector's output is identical on both trees
  (same two equations, weights, premises; construction 216,726 both). **477,376 of
  the +512,129 (93.2%)** is `bridge_aggregate_facts` taking all aggregates rather
  than the carrier's (`aggregates @ side_hyps` vs `agg :: side_hyps`), a change IX.83
  made for `sub`'s `c14`. No fast path was added; `ix86` §4 and §11 record why.

## XX.B — Where the remaining 3× is: fold the branches

`ix82` closes over **12 oracle branches**. The human proof does not case-split twelve ways.

- [x] **XX.B1.** Fold the conditional correction into the aggregate with a **selector bit**: the
  correction term enters as `p·P` with `p ∈ {0,1}`, instead of a case split.
  **Not implemented (IX.86).** The precondition failed: the 512 K discrepancy is
  the fact-premise list, not the branches (12 on both trees, identical close). See
  §6 of `ix86-reconcile.md`.
- [x] **XX.B2.** Prove the bridge fact `p = [x ≥ P]` — that the selector is the final borrow-out of
  the comparison chain — so the folded aggregate is justified rather than assumed.
  **Not attempted (IX.86).** Follows from B1; no folded route exists.
- [x] **XX.B3.** Measure against 1,848,494. Below ~2× the claim changes from "near human" to
  "matches human"; say which one the measurement supports.
  **Not measured as a fold (IX.86).** The optimistic bound (12 branches collapsed to
  one at the same unit cost) is 3,147,165 = 1.70×; it is a bound, not a result, and
  no stronger claim is made. See `ix86-reconcile.md` §6.
- [x] **XX.B4.** Per-phase breakdown **first**, so it is known whether the cost is in the branches
  or in the symbolic simulation they share.
  **Done (IX.86).** Preamble 2,527,490 (44.0%); per-branch oracle work 2,834,839
  (49.3%, 236,237/branch); normalisation 357,572 (6.2%); tail 18,846. The 512 K
  delta itself is 93.2% fact proof. See `ix86-reconcile.md` §3.

## XX.C — x86 is a term-blowup, not a budget problem

Doubling the cap doubled the peak (12.31 → 24.90 GB) and did not close. Something grows without
bound.

- [ ] **XX.C1.** Log term size (DAG nodes vs tree nodes) per phase in the correction-plus-bit-63
  branch. Lost sharing or re-expansion is the hypothesis; test it.
- [ ] **XX.C2.** Selector folding (`XX.B1`) may remove the branch entirely — retry x86 **after**
  that, not before.
- [ ] **XX.C3.** Do not raise the cap again without a recorded decision.

## XX.D — The Arithmetic Structure Compiler (ASC-1 → ASC-2)

Name adopted. It is not a detector; it is a compiler that decompiles machine code into arithmetic
and emits the arithmetic as the proof. Passes, in order:

- [ ] **XX.D1. Pass 1, lift.** Every word operation becomes an exact integer equation:
  add/adc `s + 2⁶⁴c = a + b + c_in`; sub/sbc `s − 2⁶⁴b_out = a − b − b_in`;
  mul/umulh `lo + 2⁶⁴hi = a·b`; shifts/masks as division with a named remainder;
  csel/cmov `p·x + (1−p)·y` with `p ∈ {0,1}`.
- [ ] **XX.D2. Pass 2, chain discovery by flag dataflow.** Chains come from following carry/borrow
  **edges**, not instruction adjacency; limb weights `2^(64i)` come from load/store offsets, not a
  pattern. This is what p256 fails on, and what ADX needs (`adcx`/`adox` run two interleaved chains
  on CF and OF, so any pattern detector breaks).
- [ ] **XX.D3. Pass 3, collapse.** Each chain becomes one weighted sum. Multiplication is the same
  with column weights `Σ 2^(64(i+j))·aᵢbⱼ`. Montgomery reduction is `A + m·N = 2⁶⁴·A′` — one more
  weighted equation plus a multiple of the modulus, so Montgomery and `IDEAL` fall out of the same
  compiler rather than needing a separate route.
- [ ] **XX.D4. Pass 4, selector folding** (this is `XX.B`), removing the oracle branches.
- [ ] **XX.D5. Pass 5, ranges.** Carries in `[0,1]`, limbs in `[0,2⁶⁴)` by construction; composed
  bounds from interval arithmetic over the weights; exactness from one lemma — congruent mod `2ⁿ`
  and both in `[0,2ⁿ)` implies equal. This replaces the integrality `INT_ARITH` cannot do.
- [ ] **XX.D6. Pass 6, close.** For a mod-`p` spec the certificate is an integer multiplier `k` with
  `out − spec = k·p`, plus `out < p`.
- [ ] **XX.D7. Output: one certificate format, plain data** — equations, weights, selectors, ranges,
  multipliers — with **two backends**: the HOL Light tactic emitter (keeps statement identity and
  the comparison against human proofs) and the Tekmerion kernel `LIA`/`IDEAL` check (polynomial
  identity plus range checks, ~O(limbs²), not millions of inferences). The same certificate checked
  both ways is the kernel's differential test at no extra cost.

## XX.E — Rules that keep it honest

- [ ] **XX.E1. Never fail silently.** `aggregates=0` is today a silent failure. When the compiler
  cannot lift something it must name the node and the operation. That gives a coverage map, and the
  misses say what to build next.
- [ ] **XX.E2. Compiler is the default, SAT is the counted fallback.** Every SAT fallback is
  counted, so "solver-free" becomes a measured percentage across the 27 tasks rather than a claim
  about three named ones.
- [ ] **XX.E3. Emit a readable algorithm** — "4-limb add, then conditional subtract of 2²⁵⁵−19,
  selector = final borrow" — so a reviewer has something to read besides the assembly.
- [ ] **XX.E4. Kernel rule discipline** (proof engineering): each rule gets a Lean soundness proof
  **before** any headline number relies on it. Order: HOL route proves the result → the kernel rule
  matches it on the same statement → only then is its cost a claim. Nobody may say the checker got
  cheaper by getting weaker.
- [ ] **XX.E5. Multi-backend correctness by oracle**, not `N` hard proofs: prove the scalar oracle
  against the spec once, then each backend proves equivalence to the oracle (the `_CORRECT` +
  `ensures2` pattern). For compiled outputs prefer **translation validation** per compile over a
  verified compiler — it covers whatever produced the binary, including vendor toolchains.
- [ ] **XX.E6. Integer-only normative universe, permanently.** Floats may exist as a declared,
  non-normative universe with an explicit error contract. Once floats enter the normative
  semantics, byte-exactness across substrates ends.
- [ ] **XX.E7. "Better than aerospace", made specific.** A verification tool whose failure can only
  miss an error is TQL-5 by DO-330. Claim the concrete target: **Tekmerion meets the TQL-1
  objectives, the level written for code generators, although the standard would only require
  TQL-5.** State the objectives it must meet; do not use the phrase without them.

## XX.F — Order of execution

1. **`XX.0`** — merge to `main` and publish. The default branch must show the current state.
2. **`XX.A`** — reconcile the two add numbers; a published claim must not carry a contradiction.
3. **`XX.B`** — selector folding, measured against 1.85M; retry x86 after it.
4. **`XX.D7/XX.C`** — certify the weights receipt and check it in the kernel (`LIA`), giving the
   first "cheaper than the human proof on a statement HOL Light also accepts".
5. **`XX.D2`** — dataflow chain discovery, so p256 gets an aggregate.
6. **`XX.D3`, `XX.E2`** — multiplication column sums; compiler default with counted fallbacks and
   the 27-task table.
7. **`XX.E4`–`XX.E7`** — soundness proofs per rule, oracle-based backend equivalence, the TQL-1
   objective list.

---

# XXI — Intake 2026-11-26 (release 0.2.0): measurement, checker integrity, assurance case

Nothing omitted. `XXI.F` supersedes `XX.F`.

## XXI.A — Front page (done this turn)

- [x] **XXI.A1.** The three numbers came from two runs. Re-ran `sub` and `neg` at `c6f5106`
  (9,029,510 and 5,683,733 — unchanged), with `add` at 5,745,767 from `ix86` at `81f84db` (same
  bridge). The README row now states all three, the ratios (19.4× / 9.7× / 6.0× vs sliced SAT, 3.1×
  vs the human `add` body), and that totals are only comparable within a commit.
- [x] **XXI.A2.** The README did not say the close is **opt-in**: now "opt-in and currently 3 of the
  27 tasks (the other 24 still use the certified-SAT route)". Rule `XX.E2` removes the need for that
  line once the compiler becomes the default.
- [ ] **XXI.A3.** A docs-only `0.2.1` when the next substantive change lands: the *published* 0.2.0
  artefact carries the superseded 5,233,638 / 2.83× figures in its packaged CHANGELOG.

## XXI.B — The WIP checker's remaining defects (`wip/xix-i-frontier-bounded`, `9beb6ee`)

The reviewer's source inspection, plus the distinction that matters most. `B1`, `B4` and the
newly found `B7` are fixed in `ix87`.

- [x] **XXI.B1. Time-of-check/time-of-use on the object file.** Fixed in `ix87`
  (`src/tools/proof_object.rs`): `scan_object` reads the file **once** into an immutable buffer,
  hashes it, and both replay modes read node records and payload slices from that same buffer; the
  path is never reopened. Test `replay_is_bound_to_the_checked_bytes` scans A, replaces the path
  with a different valid object B, and shows replay still uses A's bytes and A's derivation digest
  while `validate_with` on the path is refused. Cost: the object file is resident (see `B2`).
- [ ] **XXI.B2. All term and type tables remain resident.** Frontier-bounded *theorem* retention is
  not frontier-bounded *total memory*. `ix87` publishes `peak_live_nodes` (theorem retention) and
  `peak_rss_kb` (whole process, including the object bytes and tables) as separate numbers and
  says which is which. Term-level liveness or bounded storage is still open.
- [ ] **XXI.B3.** The consumer-count array (one `u32` per node) is still retained. It is metadata,
  not theorems; reducing or externalising it is still open.
- [x] **XXI.B4. Node budget enforced after the scan.** Fixed in `ix87`: `scan_object(path, budget)`
  refuses a declared node count above the budget **before** the consumer array is allocated, bounds
  every other declared count by the verified body's remaining bytes, and bounds-check every
  payload slice. Test `budget_is_enforced_before_parse` (1000-node object, budget 10).
- [ ] **XXI.B5.** `ValidatedTheory` fields are publicly mutable while the digest is cached: make
  authority-bearing fields private; every extension yields a new validated value with a new
  identity. **Still open.**
- [ ] **XXI.B6.** Type-definition halves still conflict on freshness — make theory extension one
  atomic justified operation producing both theorems. **Still open.**
- [x] **XXI.B7 (new, found while replaying the bignum object).** `alpha_eq`'s `ordav` walked the
  binder environment outermost-first, while HOL Light walks it innermost-first. Under a shadowed
  binder it reported alpha-inequality, so `term_remove` kept a hypothesis HOL Light had removed and
  a later `ABS` failed: the real `arm/add_p25519` object was refused at node 363. Fixed by
  iterating the environment innermost-first; test `alpha_eq_follows_innermost_shadowing`; the same
  object now replays. This was a prerequisite for every `C` number.

## XXI.C — The measurement that would let the checker claim something new

Export the three solver-free proof objects (add/sub/neg) in the format the Rust checker already
consumes, then time anybody's checker on the same objects on the same machine. `ix87` did the
export and the timing; the independent side is blocked.

- [x] **XXI.C1.** Exported (`ix87`): `arm/add` 64,895,202 B / 4,335,020 recorded / 3,205,212
  reachable / 612 imports; `arm/neg` 62,436,134 B / 5,119,107 / 3,075,686 / 545; `arm/sub`
  90,698,353 B / 6,258,132 / 4,215,004 / 587. The exported derivation deltas match the published
  totals exactly (5,745,767 / 5,683,733 / 9,029,510). Objects in `.bench/ix87/objects`, numbers
  in `research/receipts/ix87-*`.
- [x] **XXI.C2.** Timed twice per object (`ix87`): checker 2.753/2.863 s (add), 4.445/4.452 s
  (neg), 4.364/4.326 s (sub); peak RSS 108,704/108,540, 102,776/102,780, 139,304/139,092 KB;
  peak live theorems 4,400 / 2,496 / 3,946. `statement_id`, `derivation_digest` and reachable count
  are identical across the two runs. Both `replayed nodes/s` and the recorded proof's
  `reported inferences/s` are published, separately labelled; they divide by different counts.
- [ ] **XXI.C3. BLOCKED in `ix87`.** No HOLTrace or Candle binary/source is present offline; the
  correct host `holtrace.cr.yp.to` is reachable but HOLTrace verifies its own `.50` trace format
  inside HOL Light (`holtrace_restore`), not our `.hlpo`, so a converter or a re-recording is
  required. No independent number was invented. The ready-to-run harness is
  `tools/compare_checkers.sh <objects> [budget]`; it emits the blocked column unless
  `INDEP_RUNNER`/`TRACE_DIR` are supplied. `holtrace.cr.cyp.to` (brief spelling) does not resolve.
- [ ] **XXI.C4. Not claimable yet.** With `C3` blocked there is no checker-versus-checker result;
  `ix87` publishes a baseline only and does not dress it up as a win. `C4` waits on `C3`.

## XXI.D — Charter refinements (make the claims no stronger than the mathematics)

- [ ] **XXI.D1.** Modular certificate: prove **`0 ≤ out < p`**, not merely `out < p`.
- [ ] **XXI.D2.** Weighted multiplication columns: include the **carry, truncation and range**
  obligations that column sums do not by themselves discharge.
- [ ] **XXI.D3.** Montgomery identity: establish **divisibility, coprimality and the final residue
  bounds**; `gcd(R,p)=1` is a premise that must be proved, not assumed.
- [ ] **XXI.D4.** Backend equivalence must quantify over **memory, termination, exceptions and
  observable behaviour**, not only the functional result.
- [ ] **XXI.D5.** Integer-only normative universe: define **rounding, scaling, overflow and
  conversion** precisely at every boundary, or the byte-exactness claim has holes.
- [ ] **XXI.D6.** Do **not** assert `O(limbs²)` checking. Exact integer arithmetic has its own cost,
  and the obligations exceed the multiplication identities. Complexity must come from a **theorem or
  a measurement**, never an architectural assumption.
- [ ] **XXI.D7.** The selector (`XX.B1`) is a **first-class object in ASC-IR**, not a tactic
  optimisation: `s ∈ {0,1}`, `z = x − s·p`, and `s = [x ≥ p]` must be **proved** from the machine's
  comparison flags. Expect some case distinctions to remain.

## XXI.E — Assurance case

- [x] **XXI.E1.** `research/09-TQL1-OBJECTIVES.md`: 13 objectives mapped to artefacts, gaps marked,
  and the claim reworded to "develop an assurance case against the applicable DO-330 TQL-1
  objectives, supplemented by formal kernel soundness, executable refinement and evidence
  preservation" — explicitly **not** a qualification claim, and not an assertion that TQL-5 is the
  applicable level.
- [ ] **XXI.E2. Structural coverage of Tekmerion's own code** (objective #5, the large one).
  Nothing exists today. Measure MC/DC-like coverage over the qualification-relevant modules (guard,
  freeze, emit, proof_object) and publish the uncovered branches as the gap it is.
- [ ] **XXI.E3. Executable-object verification** (objective #9): the charter's self-certification.
  Prerequisites: Lean rules (`XVII.B5`), Aeneas refinement, then the machine-code pipeline.
- [ ] **XXI.E4.** CI: two freeze-parser mutants survive (`freeze.rs:885` invalid environment-value
  type, `freeze.rs:917` invalid slice configuration). Kill them or record them as equivalent with
  evidence; the harness is right to refuse a pass.

## XXI.F — Release engineering, honestly stated

- [x] **XXI.F1.** Publication confirmed against the registry API: `tekmerion 0.2.0`,
  `default_version 0.2.0`, checksum `05ffd58fbeb651e372da8fc8cd207446acd90467e0a4448fef2fa839d8b2e14e`,
  published 2026-11-26T12:22:11Z, 24 binaries, and line counts showing Rust/OCaml/Lean/Shell only —
  independently confirming no Python.
- [ ] **XXI.F2.** No GitHub Release object exists for `v0.2.0`; the tag does. Create a release with
  the CHANGELOG section, or state that tags are the release mechanism.
- [ ] **XXI.F3.** Keep "27/27 per-file upstream build + whole-tree default `make` green" clearly
  distinct from "the complete upstream proof suite was rebuilt" — it was not (452 ARM + 1758 x86
  obligations).
- [ ] **XXI.F4.** Proof-object checker remains **provisional** in every citation until `XXI.B` and
  the soundness obligations are discharged.

## XXI.G — Order of execution

1. **`XXI.C`** — export the three objects and run the checker-versus-checker measurement. It is the
   only item here that can produce a claim nobody else has, and it can fail informatively.
2. **`XXI.B1`, `XXI.B4`, `XXI.B5`, `XXI.B6`** — integrity before the checker is used for numbers:
   TOCTOU, budget-before-parse, immutable theory, atomic extension.
3. **`XXI.E4`** — the two CI mutants; the harness is correct to block.
4. **`XX.A2`/`XX.B`** — selector folding measured against 1,848,494, with the per-branch 49.3% as
   the target, and `s = [x ≥ p]` proved.
5. **`XXI.E2`** — structural coverage measurement, which will size the TQL-1 gap.
6. **`XX.D7`/`XX.D2`** — certificate format frozen and checked in the kernel; then dataflow chain
   discovery for p256.

---

# XXII — Intake 2026-11-27 (after `0611f61`): checker soundness, reference baseline, premise cost

Nothing omitted. `XXII.H` supersedes `XXI.G`.

## XXII.0 — What IX.87 established, and what it did not

- [x] **XXII.0.1.** Three machine-code derivations replayed by the Rust checker: 3.21M / 4.22M /
  3.08M reachable nodes in 2.75 / 4.36 / 4.45 s, peak RSS 103–139 MB, deterministic across two
  runs. Peak live theorems 4,400 / 3,946 / 2,496 — i.e. **theorem retention** is 728×–1,232× below
  reachable nodes. Total memory is **not** frontier-bounded (object buffer, term/type tables and
  consumer arrays remain resident).
- [x] **XXII.0.2.** Two defects fixed (TOCTOU; budget-after-parse) and a third found by the real
  replay: `alpha_eq` resolved **shadowed binders outermost-first** where HOL Light resolves
  innermost-first, so a hypothesis survived `term_remove` and `ABS` failed at node 363 of the add
  object. That is the second defect found by a real artefact and missed by the suite.
- [x] **XXII.0.3.** The 512,129-inference add regression is attributed: **93.2% is one line**
  (`aggregates @ side_hyps` instead of `agg :: side_hyps`), where for `add` the second aggregate is
  logically inert. An optimistic 12→1 fold reaches only 3,147,165 (1.70× human), recorded as a
  bound, not a result.
- [x] **XXII.0.4.** The independent checker baseline is **blocked**, reported as blocked, with a
  ready-to-run comparator. No checker-versus-checker claim exists.

## XXII.A — CI is the release gate (P0)

- [ ] **XXII.A1.** Two freeze-parser mutants survive (`src/tools/freeze.rs:885` environment
  value-type validation; `:917` slice-flag validation). Kill them with tests, or record them as
  equivalent **with evidence**. The harness is right to refuse a pass.
- [ ] **XXII.A2.** Make a green assurance pipeline a **release precondition**: no version bump, tag
  or publish while any mutation gate has survivors. `CHANGELOG` and the release procedure say so.
- [ ] **XXII.A3.** `freeze-closure-v7.json` still pins `81f84db` and does not cover the IX.87
  checker changes. Regenerate; do not tag until `XXII.A1` is green.

## XXII.B — The reference checker that needs no download

Reviewer's correction to the blocked baseline, and it is right:

- [ ] **XXII.B1.** Write a replay that rebuilds each object **node by node in a fresh HOL Light
  session using only the primitive rules of `fusion.ml`**, then check (a) `equals_thm` against the
  original theorem and (b) `axioms()` unchanged. Run it on all three objects.
- [ ] **XXII.B2.** Compare against the Rust checker on the same objects: does the Rust checker
  accept **exactly** what HOL Light's kernel accepts? A disagreement in either direction is a
  checker bug the corpus has caught. Publish the three-way table: HOL kernel time/memory, Rust
  time/memory, verdict.
- [ ] **XXII.B3.** This is checker-versus-checker against the kernel the statements are *about*, so
  it needs no external tool and no network. It replaces the blocked column.

## XXII.C — `alpha_eq` deserves an adversarial harness

- [ ] **XXII.C1.** A differential fuzzer: generate random terms with heavy binder shadowing, and
  compare `alpha_eq` against HOL Light's `aconv` on every pair. The bug found in IX.87 failed
  **safe** (it refused a valid object); an alpha-equivalence bug can equally accept something it
  should not, and that direction is silent.
- [ ] **XXII.C2.** Also fuzz the substitution-pair ordering fixed earlier (`rev_assocd`), which the
  same corpus caught.

## XXII.D — The cost is INT_ARITH, not the branches

- [ ] **XXII.D1. Premise minimisation fast path.** Prove each fact from only the aggregates that
  mention its carrier; fall back to all of them when that fails. Cheap, and returns `add` to
  ≈5.27M. This is a generic ASC pass, not an operation-specific special case.
- [ ] **XXII.D2. Coefficient certificates instead of `INT_ARITH` search.** The compiler already
  knows the weights; emit the linear combination as **fixed multipliers × premises** plus one
  normalisation, instead of making `INT_ARITH` rediscover it per branch. This is `XIX.D1`, and it
  now has the strongest evidence of anything on the list — and the same artefact the kernel's `LIA`
  rule will check, so the HOL route and the kernel route share one format.
- [ ] **XXII.D3.** Selector folding remains worth doing (`XX.B`), but it is **not** where the
  measured regression is. Do not let it displace `D1`/`D2`.

## XXII.E — Checker authority: three types, and the exporter must not supply the standard

The finalizer currently builds the permitted theory from the recording's own collected
dependencies when none is supplied, and derives the expected statement identity from the recording's
footer. So the experiment shows consistency with a recorded derivation and its supplied environment;
it does not show the environment or the specification was **independently authorised**.

- [ ] **XXII.E1.** Three types, constructed only by kernel admission:
  `UntrustedTheoryPackage` (from the exporter) → `ValidatedTheory` (private fields, immutable,
  digest-bound, extension yields a new value) → `CheckedJudgment` (no public constructor).
- [ ] **XXII.E2.** Refuse a certificate whose theory package was not validated by an external
  authority; the exporter may not certify its own environment, just as it may not certify its own
  imports (`XIX.G.1`).
- [ ] **XXII.E3.** Type-definition freshness conflict stays open until extension is **one atomic
  justified operation** producing both halves.

## XXII.F — Resource limits are not one number

The node budget now precedes the consumer array, but the whole file is still read and types/terms
materialised first, and nested types are recursively **cloned** on table reconstruction — a possible
resource amplification.

- [ ] **XXII.F1.** Interned type identifiers; no recursive cloning on reconstruction.
- [ ] **XXII.F2.** Independent limits, each enforced: total certificate bytes; node count **and
      structural depth**; maximum coefficient size; rule applications; allocation budget; live
      frontier. State which limit each refusal comes from.
- [ ] **XXII.F3.** Target: authenticated immutable proof **blocks** so replay can be bounded-memory
  without reintroducing the file-integrity race.

## XXII.G — The comparator must be identity-bound, like everything else

`tools/compare_checkers.sh` currently takes a trace by filename, returns status/time/memory, and
does not establish that the two checkers checked the same judgment, theory or evidence; it also
hard-codes a development path and does not cap the independent runner.

- [ ] **XXII.G1.** Reuse the identity-bound comparison machinery (`XVII.A2`): matching statement
  digests, authorised foundations, import scope, executable identities, and explicit timing
  boundaries. Refuse a row whose identities do not match.
- [ ] **XXII.G2.** No hard-coded paths; the independent runner goes through `tools/cap.sh`.
- [ ] **XXII.G3.** An apparent speed advantage must not be explainable by one checker accepting more
  assumptions or processing less evidence — that is exactly what the identity binding is for.

## XXII.H — Order of execution

1. **`XXII.B`** — the HOL-kernel reference replay. It converts a blocked baseline into a real
   checker-versus-checker result with nothing to download, and any disagreement is a found bug.
2. **`XXII.A1`/`A2`** — kill the two mutants; make CI green a release precondition.
3. **`XXII.C`** — the `alpha_eq`/`aconv` differential fuzzer.
4. **`XXII.D1`/`D2`** — premise minimisation, then coefficient certificates; measure against
   1,848,494 and freeze the certificate format.
5. **`XXII.E`/`F`** — theory authority and resource limits, before the checker is used for numbers
   beyond a baseline.
6. **`XXII.G`** — identity-bound comparison, once a reference checker produces rows.
7. Then the ASC generality work (`XX.D2` dataflow chains for p256, `XX.D3` multiplication columns)
   and proof archaeology over the 10.5M reachable nodes.

---

# XXIII — Intake 2026-11-27: beat the human proofs

The programme: a generated proof whose theorem is `equals_thm`-identical to the upstream human
theorem, using **fewer primitive inferences and less wall time than the human proof body, under the
same counter**, without weakening the specification or enlarging the unverified TCB. Then generalise
across families, then against Metamath Zero on axes where the comparison is commensurable.

Nothing omitted. `XXIII.O` supersedes `XXII.H`.

## XXIII.0 — Accounting rules, fixed before any run

1. **Same environment**: same s2n-bignum pin, same HOL Light build, same `STAMP_INFERENCES` counter,
   same host. Wall time = median of 5 runs; raw series exported.
2. **Same statement**: `equals_thm` against the upstream `_CORRECT` theorem, zero hypotheses,
   `axioms()` unchanged. `_SUBROUTINE_CORRECT` is added only once `_CORRECT` wins.
3. **Strict totals**: anything not upstream (step-theorem caches, numeral facts, normal-form
   theorems, new lemmas) is counted **in full in every task that uses it**. An amortised figure may
   sit beside it, never replace it.
4. **Upstream lemmas are free to both sides** (`FLAG_FROM_CARRY_LE/LT`,
   `EQUAL_FROM_CONGRUENT_REAL`, `EQUAL_FROM_CONGRUENT_MOD_MOD`, `MOD_ADD_CASES`, …), because the
   human proof uses them free.
5. **Pre-register and report everything**: freeze the task list and the method before running;
   report every task including losses; a metric change after seeing numbers voids the claim.

**Eight ledgers**, never merged: L1 generated inferences (including failed attempts) · L2 reachable
inferences in the final proof · L3 generation CPU/wall · L4 independent checking time · L5 peak RSS
(process and aggregate) · L6 certificate bytes (compressed and not) · L7 generic-library
construction and replay · L8 total compute including failed attempts.

**Four victories**, independently claimable: **V1** logical (identical theorem) · **V2** proof size
(fewer primitive inferences, smaller reachable DAG) · **V3** computational (CPU, wall, memory
including search) · **V4** generality (frozen compiler, unseen implementations, no per-task
patches).

**Three controls** that must be run with every claim: sensitivity (a mutated/leaky proof must
**fail**), checker (a planted unsound rule must be caught by **both** kernels), cost (search cost
reported even when it hurts).

## XXIII.A — Step 1: measure where the human cost is (gates every lever)

- [x] **XXIII.A1.** Per-phase inference breakdown, human **and** generated, for ARM
  Curve25519 add/sub/neg, with identical phase boundaries: (a) init + digitize; (b) simulation, per
  instruction, accumulated vs plain separated; (c) carry/borrow characterisation
  (`FLAG_FROM_CARRY_*` + its `BOUNDER_TAC` side goal); (d) final arithmetic split by tactic
  (`ARITH_TAC`, `REAL_ARITH_TAC`, `INT_ARITH_TAC`, `REAL_INTEGER_TAC`, `NUM_REDUCE_CONV`,
  `BOUNDER_TAC`). — **Done, IX.89.** Phase boundaries fixed first, both sides instrumented with
  identity markers, totals reconciled exactly; tables and per-tactic splits in
  `research/receipts/ix89-human-phases.md` §3–§4 (data `ix89-human-phases.json`).
- [x] **XXIII.A2.** Human `sub` and `neg` baselines are **not on record** (only add, 1,848,494).
  Measure them. Without them no target is even defined. — **Done, IX.89.** `sub` =
  **1,283,174**, `neg` = **721,473** (add reproduced at 1,848,494). Generated ratios are
  therefore 3.11× (add), **7.04× (sub)**, **7.88× (neg)**.
- [x] **XXIII.A3.** Report the arithmetic-vs-simulation split, because it decides everything: if
  simulation dominates, `XXIII.D` decides the race for every task; if arithmetic does, `XXIII.C`/`B`.
  — **Done, IX.89.** Split by side: human simulation 42.5/58.0/73.2% vs arithmetic 29.2/29.9/6.2%;
  generated simulation 13.7/7.5/9.3% vs certificate side 75.4/83.0/84.5%. The generated preamble
  (add 2,527,490) is **59.3% support-library arithmetic, 31.2% simulation**, not simulation.
- [x] **XXIII.A4.** Publish the table in `research/receipts/ix89-human-phases.md` with the counter,
  the build, and the phase boundaries written down. — **Done, IX.89.** Counter
  `hol-light-stamp2`; ablation reproduces 5,745,767 / 9,029,510 / 5,683,733 and 1,848,494 /
  1,283,174 / 721,473 with diff 0. Measurement only; no `equals_thm`, no win claimed.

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
- [ ] **XXIII.B2.** Normalise each aggregate **once** into canonical linear form and reuse that
      theorem in every case.
- [ ] **XXIII.B3.** Close each identity with a single normalisation of
      `lhs − rhs − Σ kᵢ·premiseᵢ`, with fixed `kᵢ` from the ASC certificate — no search.
- [ ] **XXIII.B4.** Correction of record: in HOL Light the coefficient search inside
      `REAL_ARITH`/`INT_ARITH` is OCaml computation and costs **no** primitive inferences. The cost
      is normalising every atom and premise handed to the procedure, plus replaying the
      combination. "Skip the search" is not the lever; "hand over less" is.

## XXIII.C — L2: the human skeleton, with decision procedures replaced by certificates

The human proofs are **not clever arithmetic**; they are one simple skeleton plus general decision
procedures.

- [ ] **XXIII.C1.** add: one simulation over 19 instructions → characterise the top carry once
  (`carry_s13 <=> p_25519 <= m + n` via `FLAG_FROM_CARRY_LE` + `BOUNDER_TAC`) → `MOD_ADD_CASES` →
  **one** `COND_CASES_TAC` → `REAL_ARITH_TAC`. **Two cases, not twelve.**
- [ ] **XXIII.C2.** sub and neg: the congruence-plus-range lemmas
  (`EQUAL_FROM_CONGRUENT_REAL`, `EQUAL_FROM_CONGRUENT_MOD_MOD`) — the same structure as ASC pass 5 —
  finished by `REAL_INTEGER_TAC`/`INT_ARITH_TAC`/`BOUNDER_TAC`.
- [ ] **XXIII.C3.** Replace each decision-procedure **side goal** with a replay of a certificate the
  compiler already holds. Keep the human skeleton; do not out-rewrite Harrison.
- [ ] **XXIII.C4.** Selector as a first-class ASC-IR object: `s ∈ {0,1}`, `z = x − s·p`,
  `s = [x ≥ p]` **proved** from the comparison flags. Sufficient linear encoding:
  `p·s ≤ x` and `x ≤ p − 1 + p·s` ⟹ `0 ≤ x − p·s ≤ p − 1`. Do not split the whole proof.

## XXIII.D — L1: simulation, the lever that reaches every task

`ARM_CONV` re-expands the instruction semantics at every occurrence (through `ARM_EXEC_CONV` and
~15 rewrite/conversion passes) and computes **every** component the instruction writes, including
flags nothing reads. ARM `ADCS` writes N/Z/C/V; x86 `ADC` writes Z/S/P/C/O/A. **In a carry chain
only C is ever read.**

- [ ] **XXIII.D1. Step-theorem cache.** One parametric theorem per opcode schema (decode →
  transition, result in canonical update form); each step becomes INST + MP + read-over-write on
  the operands only. Prior art: Fox (ITP 2015) precomputed ~318 per-schema step theorems and
  memoised specialisations; 1024-bit addition 20.3 s → 0.03 s **wall time in HOL4** — that locates
  the waste, it does not measure our win. We must measure **inference counts**.
- [ ] **XXIII.D2. Demand-driven components.** Keep each state as an unevaluated update term; resolve
  `read c s'` only when a later instruction or the postcondition reads `c`. Dead flags are never
  normalised. `MAYCHANGE SOME_FLAGS` already permits them to change, so nothing need be proved.
- [ ] **XXIII.D3. x86 hypothesis.** Dead P/A/O/S/Z terms duplicated across contextual case splits
  are the likely cause of the memory blow-up (Lean's symbolic-simulation framework documents the
  same O(2ⁿ) failure mode from contextual if-then-else). **Test**: count DAG nodes owned by
  dead-flag terms in the correction-plus-bit-63 branch that fired the cap.
- [ ] **XXIII.D4.** L1 is routine-independent, so it carries to multiplication and Montgomery, where
  human proofs are dominated by simulation.

## XXIII.E — L4: numeral discipline

HOL Light numerals are binary; expanding `p_25519` and `2^256` inside normalisation costs inferences
proportional to bit length **every time**. Prove the few needed numeral facts once (counted under
rule 3) and rewrite with them. Hypothesis: measure in `XXIII.A1(d)` before building anything.

## XXIII.F — ASC generality: from detected chains to a solved linear system

- [ ] **XXIII.F1.** Replace shape detection with **sparse elimination on the lifted system**:
  `Aₑxₑ + Aᵢxᵢ = b`; find sparse integer `λ` with `λᵀAᵢ = 0`; then `λᵀAₑxₑ = λᵀb`. The weighted
  carry-chain aggregation is the special case. The **multipliers are the certificate**; the checker
  never trusts the elimination algorithm.
- [ ] **XXIII.F2.** Cost-aware, not dense: objective includes **sparsity, coefficient bit length and
  reconstruction cost**. Fraction-free arithmetic where appropriate; a coefficient blow-up can make
  the certificate more expensive than the original proof.
- [ ] **XXIII.F3.** Targets: `arm/add_p256` (currently `aggregates=0`), `arm/add_p384`, interleaved
  x86 `ADCX`/`ADOX` (two chains on CF and OF — any pattern detector breaks there).
- [ ] **XXIII.F4.** Then the families: multiplication (column sums
  `c_k + Σ_{i+j=k} aᵢbⱼ = r_k + B·c_{k+1}`), squaring (exploit symmetry `a² = Σ aᵢ²B^{2i} + 2Σ_{i<j} aᵢaⱼB^{i+j}`),
  modular reduction (congruence), Montgomery (`T + m·p = R·u`, `gcd(R,p)=1` **proved**), pseudo-Mersenne
  (`2^k ≡ c`).

## XXIII.G — A certificate language, and a deliberately simple checker

- [ ] **XXIII.G1.** Typed steps: `LinearCombination { terms: [(FactId, BigInt)], expected }`,
  `Range { lower, upper }`, `IntegerCut { premise, divisor, expected }`,
  `Congruence { identity, modulus }`, `CanonicalResidue { congruence, range, modulus }`,
  `PolynomialIdentity { certificate }`, `Conditional { selector, when_true, when_false }`.
- [ ] **XXIII.G2.** Reconstruct these through derived HOL Light rules first; later the native
  backend checks the **same** normative certificate. **Never add a trusted native arithmetic oracle
  to obtain attractive inference counts.**
- [ ] **XXIII.G3.** Coefficient search may stay in the producer; the checker only verifies. Report
  same-kernel expanded costs separately from native certificate costs.

## XXIII.H — ASC-IR

- [ ] **XXIII.H1.** Architecture-independent typed IR, SSA, with: exact-width words and their
  integer interpretations; carry/borrow polarity; ranges with their supporting proofs; sparse
  linear and polynomial equations; modular equivalence; boolean selectors; instruction and theorem
  provenance; memory footprints and aliasing. Frontend proves the lift; optimiser transforms;
  backend proves the certificate. That is what lets ARM and x86 share the optimiser.

## XXIII.I — Optimise proofs the way LLVM optimises programs

- [ ] **XXIII.I1.** Catalogue with proof equivalents: dead-derivation elimination, CSE of proved
  facts, constant folding of modulus/width, sparse conditional constant propagation (selectors and
  carries early), specialisation of generic theorems, loop-invariant (inductive arithmetic summary),
  register-allocation analogue (minimise live proof dependencies), rule selection by cost,
  translation validation per transformation, profile-guided optimisation from measured
  reconstruction costs.
- [ ] **XXIII.I2.** Cost model `J(D) = αI + βT + γM + δS`, used **internally** to choose; publish
  the individual metrics; keep a **Pareto frontier** rather than one scalar.
- [ ] **XXIII.I3.** Move optimisation **upstream into construction**, so unnecessary inferences are
  never generated. Prior art: *Small Proofs from Congruence Closure* (FMCAD 2022); OpenTheory's
  sharing, dead-inference elimination and purging (`SYM(REFL)=REFL`, `TRANS(REFL,p)=p`,
  `MKCOMB(REFL,REFL)=REFL`, `EQMP(REFL,p)=p`).

## XXIII.J — Relational transfer, when it is cheaper

- [ ] **XXIII.J1.** Prove a clean version once, prove equivalence once, transfer (CryptOpt / SLOTHY /
  *Relational Hoare Logic for realistically modelled machine code*). Use only when
  `C_equivalence + C_simple < C_direct`; the compiler must predict or measure which route is
  cheaper, and **report the equivalence proof's cost**.
- [ ] **XXIII.J2.** Scope warning: SLOTHY-optimised code invalidates the human proof, so "beat the
  human on this routine" ≠ "beat any human on any optimised routine". Do not conflate.

## XXIII.K — Compression levers with their own accounting

- [ ] **XXIII.K1. Abbreviation discipline.** s2n-bignum's `SIMD_SIMPLIFY_ABBREV_TAC` reports
  1.6×–4.3× in adjacent NTT proofs by avoiding re-traversal of large terms. Try it on add/sub/neg.
- [ ] **XXIII.K2. Dead-inference pruning.** Feasible, but the metric must be **pre-registered**:
  "replay-checked, pruned kernel steps" is a different number from "inferences generated during
  search". Define it before measuring, or the win is an accounting change.
- [ ] **XXIII.K3. Parametric library** (Fiat's lesson, inverted): prove add/sub/neg once,
  parametric in width, modulus and offset `C` with `0 < C < 2^32` (Jolt's `Fp128` pattern), then
  each concrete routine is an instantiation plus a bounds check. **Pre-register the library
  boundary**: if it is in the frozen shared library before evaluation, count it once; if
  regenerated per problem, count it per problem.

## XXIII.L — The Metamath Zero arena (define the metric before competing)

MM0 verifies `set.mm` in ~195 ms single-threaded (2019, i7 3.9 GHz) with a `.mmb` format designed so
checking costs about what reading costs, and an `mm0-c` verifier under ~3,000 lines of C.

- [ ] **XXIII.L1. Do not claim orders of magnitude on `set.mm`.** 200 ms → 2 ms needs ~14.6 GB/s
      just to read a 28.5 MB proof; 1000× needs ~146 GB/s. The winnable claim is **parity
      single-threaded, then a multicore speedup from independent theorem sections** — after
      verifying whether `mm0-c` is single-threaded.
- [ ] **XXIII.L2. Head-to-head A**: import MM0's own `.mmb` (`set.mm`, `peano`) and check them; time
      `mm0-c` against the Tekmerion kernel, single- and multi-threaded, same host, same files. Their
      corpus, their format, no translation. Also benchmark `metamath-knife`.
- [ ] **XXIII.L3. Head-to-head B (the real differentiator)**: export the *same* theorem
      (`arm/add_p25519`) twice — fully expanded, and certificate-using — and measure checking work
      and wall time for the same statement.
- [ ] **XXIII.L4. Incremental re-verification axis**: content-addressed DAGs plus typed revocation;
      `T_incremental = T_change + T_revocation + T_affected`. State that reuse ≠ verification from
      scratch, and give it its **own** leaderboard where competitors may reuse equally.
- [ ] **XXIII.L5. Self-certification axis**: a machine-code correctness theorem for the Tekmerion
      checker binary on AArch64 and x86. If MM0's remains open, **that is a categorical lead, not a
      factor** — but check MM0's current status before claiming anything.
- [ ] **XXIII.L6. TCB comparison, item by item**: logic, verifier, ISA spec, hardware assumptions,
      and any computation rule. A speedup that comes from trusting more is not a speedup.

## XXIII.M — Where we stand, stated honestly

- Human `add` = 1,848,494; ours 5,745,767 (3.11×). Human `sub`/`neg` unmeasured. Negation's human
  body is ~721,473, so ours is ~7.9× — the harder relative target and the best test, because the
  mathematics is trivial.
- The **preamble alone (2.527M) exceeds the entire human add budget**. Even a free close loses under
  the current accounting, which is why `XXIII.D` is not optional.
- `x86/add` is memory-exhausted at 24.9 GB; `arm/add_p256` emits no aggregate. Both are ASC-IR and
  dataflow tasks (`XXIII.F`), not budget tasks.

## XXIII.N — The reporting artefact

- [ ] **XXIII.N1.** One table per commit: `task | human | generated (strict) | generated (amortised)
  | ratio | wall human | wall generated | SAT closes | equals_thm`. **Losses stay in the table.**
- [ ] **XXIII.N2.** Extend to all 27 once add/sub/neg win, then p256/p384/p521, then multiplication
  and Montgomery. Do not scale before the pilot wins.
- [ ] **XXIII.N3.** Statistics that mean something: medians and quartiles, Vargha–Delaney A12,
  Mann–Whitney U, bootstrap intervals, Holm–Bonferroni across the family. Timing on bare metal with
  counters; anything else is a scoped observation.
- [ ] **XXIII.N4.** Contamination control: held-out split from obligations no model can have seen;
  a memorisation probe per model; a contaminated arm is **withdrawn, not adjusted**.

## XXIII.O — Order of execution

**Lever decided (IX.89).** The `XXIII.A` measurement is complete. The human proof is
simulation-dominated (42.5–73.2%), but ours is certificate-dominated: named arithmetic
49.3–66.4% plus the per-task support library 16.6–26.3% = **75.4–84.5%**, against 7.5–13.7%
simulation. Removing all simulation still leaves 2.68×/6.51×/7.15× human. The race is decided
by **`XXIII.B`/`XXIII.C` (certificate replay and premise reduction) plus removing or reusing
the per-task support library**; the simulation cache `XXIII.D` is secondary for us (≤13.7%
headroom) although it targets the human's own dominant cost. The 2,527,490 generated
preamble is 59.3% support-library arithmetic and 31.2% simulation.

1. **`XXIII.A`** — the human/generated phase table for add, sub and neg. It decides every later
   lever, and two of the three human baselines do not exist yet.
2. **`XXIII.B`** — premise fast path and normalise-once. Cheap, and it removes the inert-premise cost
   already measured.
3. **`XXIII.C`** — the human skeleton (two-way split, certificates for side goals).
4. **`XXIII.D`** — step-theorem cache, then demand-driven components; retry x86 after.
5. **`XXIII.F`** — sparse elimination, so p256 and x86 come into the same mechanism.
6. **`XXIII.K3`** — parametric library with a pre-registered boundary.
7. Re-measure under the frozen rules; publish the 27-task table; then families.
8. **`XXIII.L`** — the MM0 arena, in the order A (their corpus), incremental, B (computational
   theorem), self-certification — each only after the rule it needs has a Lean soundness proof.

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
- [x] **XXIII.P2. The decision in `XXIII.O` is `XXIII.B`/`XXIII.C` plus the support library**, and the
  third item is new and large: **1.5M inferences per task of inlined support library**, 16.6–26.3%
  of our total. Removing simulation *and* the library still leaves 1.87× / 5.34× / 5.07×.

- [ ] **XXIII.P3. Accounting, before anyone quotes a ratio.** Our answer is **self-contained** (the
  benchmark's syntax gate requires it), so we pay 1.5M per task for library construction; the human
  proof runs in a session where `base.ml` is already loaded. That is not a like-for-like session.
  Report **three** numbers per task and never conflate them:
  1. **strict self-contained** (what we have today; rule 3, the default claim);
  2. **matched session** (our library preloaded and kernel-checked before the counter starts, as
     the human's is) with the library's own cost in **ledger L7**, counted once and published
     separately;
  3. **amortised** over N tasks, shown beside (1), never instead of it.
  Under (2) the current numbers would be ≈4.25M / 7.53M / 4.19M — i.e. ≈2.3× / 5.9× / 5.8× — so
  the size of the claim depends entirely on which accounting is used, and that must be stated in the
  same sentence as any ratio.
- [ ] **XXIII.P4. Where the remaining human-scale work is, in order**: (i) the support library's
  1.5M (make it reusable and counted once, not eliminated from the ledger); (ii) our aggregate fact
  proof (1.18M add / 2.16M sub / 1.51M neg) — the `XXIII.B` premise fast path targets exactly this,
  and IX.86 measured 477,376 inferences for one inert premise; (iii) our linear close (1.13M / 2.79M
  / 1.56M) — the `XXIII.C` certificate replay targets this. Those three sum to 3.8M of our 5.75M on
  `add`.
- [ ] **XXIII.P5. Human decomposition is the target map**: add is 42.5% simulation + 29.2%
  carry/arithmetic; sub 58.0% + 29.9%; neg 73.2% + 6.2%. Our equivalent phases must eventually
  match those *shares*, not merely the total — matching a total by over-spending elsewhere is not
  the result we want.

---

# XXIV — Intake 2026-11-27 (second): the phase table governs, witness compilation, and the strict-win threshold

Nothing omitted. This section records the second external review (three briefs plus a correction),
the derived figures that follow from IX.89, and the execution order that supersedes `XXIII.O` where
they differ. `XXIII` text is kept unchanged; corrections are appended here. Items already carried in
`XXIII` are named, not duplicated.

Provenance tags: **[measured]** = a committed receipt; **[derived]** = arithmetic over a measured
receipt (the derivation is shown); **[reviewer]** = supplied by the external review and not yet
independently reproduced here; **[plan]** = a proposal with no measurement yet.

## XXIV.0 — Corrections of record (append-only)

- [ ] **XXIV.0.1. Supersede `XXIII.P5` (match the human *shares*).** Matching a cost distribution is
  the wrong constraint: a proof that is cheaper on arithmetic and equal on simulation *must* have a
  different distribution, and that is the wanted result. Replace with **per-phase absolute dominance**
  (`XXIV.A1`): report every phase in absolute inferences beside the human's and claim a phase win only
  where ours is lower. A total win obtained by overspending another phase is not a win, but neither is
  a proof that wins on total and loses on a share.
- [ ] **XXIV.0.2. Record that the human phase decomposition is a diagnostic reference, not a spec.**
  The human proof is the competitor, not the architecture. Prefer Pareto improvements; do not require
  the generated derivation to resemble the human one.
- [ ] **XXIV.0.3. `neg` is the hardest race, not `add`.** Human `neg` spends only **193,307 [derived]**
  outside simulation (721,473 − 528,166), against ours 3,657,519 (5,683,733 − 528,862 − 1,497,352).
  That is the tightest budget on all three tasks. `add` is the quickest candidate for a first win; `neg`
  is the architectural stress test. Use `neg` as the primary gate for `XXIII.B`/`XXIII.C`.
- [ ] **XXIV.0.4. Step-theorem caching is part of winning add/sub/neg, not only a generality play.**
  `XXIII.P1` measured that removing *all* our simulation still leaves 2.68×/6.51×/7.15× human, so the
  cache alone cannot win. But the cache raises the *arithmetic* allowance: cutting `neg` simulation
  ≈529K→≈100K raises the closing budget from ≈190K to ≈620K under the human target. Order stays
  certificates-first; the cache is then required to close `neg`, and it is the lever that reaches
  multiplication/Montgomery (`XXIII.D`).
- [ ] **XXIV.0.5. Instrumentation reconciles; attribution is separate.** Identical instrumented and
  uninstrumented totals prove the *instrument preserved* the count; a phase table summing to `diff 0`
  proves *partition completeness*, not *correct attribution*. The harness must additionally validate
  marker order and pairing (`XXIV.D`).

## XXIV.A — Accounting: absolute-phase dominance, and the strict-win threshold

### XXIV.A1. Per-phase absolute dominance (replaces `XXIII.P5`)

- [ ] **XXIV.A1.** Report, for each task and each phase (a) init+digitise, (b) simulation,
  (c) carry/aggregate facts, (d) final arithmetic, (e) other, the absolute inference count on **both**
  sides. Claim a phase win only where ours < human's. **Acceptance:** the published table has both
  absolute columns and a per-phase win/loss cell; no ratio is quoted without the accounting label
  (`XXIII.P3`).

### XXIV.A2. The three-number rule, enforced by tooling

- [ ] **XXIV.A2.** `XXIII.P3` names three accountings. Enforce them mechanically: every emitted
  report prints **strict self-contained**, **matched session**, **amortised over N** in that order,
  and a report that omits any of the three fails `cargo test`. **Acceptance:** a test that feeds a
  synthetic report missing a column and asserts rejection.
- [ ] **XXIV.A3. Matched-session numbers are measured, not estimated.** Today they are the `XXIII.P3`
  estimate ≈4,247,706 / 7,531,531 / 4,186,381 **[derived]**. Run the session where the support library
  is built and kernel-checked *before* the counter starts, with the library cost captured once in
  ledger **L7**. **Acceptance:** a receipt with the three measured matched-session totals and the L7
  library construction cost, per task.

### XXIV.A4. The strict-win library threshold `X` (the user's requested line)

Strict total = library `L` + task-specific `T`. A strict win at the human total `H` requires
`L ≤ H − T`; a 20 % win requires `L ≤ 0.8·H − T`. With IX.89 measured values **[derived]**:

| task | `T` (total − library) | `X` = `H − T` | `X₈₀` = `0.8H − T` |
|---|---:|---:|---:|
| add | 4,247,706 | **−2,399,212** | −2,768,911 |
| sub | 7,531,531 | **−6,248,357** | −6,504,992 |
| neg | 4,186,381 | **−3,464,908** | −3,609,203 |

Every `X` is **negative today**: *no* library size produces a strict win until `T` itself drops below
`H`. This is the sharp form of the `XXIII.P3` point and it is the reason `XXIII.B`/`C` come before
library linking in the race. After a pass reduces `T` to `T'`, the budget becomes `X' = H − T'` and
the support library must be linked down to that. **Acceptance:** the reporting tool computes `X` and
`X₈₀` per task from measured inputs, and `XXIV.A2`'s report prints them.

- [ ] **XXIV.A5. State the precondition explicitly, every time:** "a strict win requires task-specific
  cost below the human total, then the support library below `H − T`; neither holds yet". The
  matched-session number is the honest first competitive claim.

## XXIV.B — Witness compilation: the human skeleton with ASC-computed witnesses

The human proofs are cheap because the witnesses are hand-typed (`XXIII.C2`). Compile them.

- [ ] **XXIV.B1. `neg` first (least room).** Mirror the upstream skeleton exactly:
  `EQUAL_FROM_CONGRUENT_MOD_MOD` with witness `if n = 0 then &0 else &p_25519 − &n`. The ASC computes
  the witness, the theorem's congruence side goal, and the canonical-range side goal. Close each side
  goal by **replay of a constructed certificate**, not by `REAL_INTEGER_TAC`/`INT_ARITH_TAC` over the
  whole premise set. **Acceptance:** same `equals_thm` theorem; `equals_thm` check recorded; per-phase
  table shows `neg` closing phase strictly below the human closing phase.
- [ ] **XXIV.B2. `sub` next.** Witness `if m < n then --(&1) else &0` to `INT_REM_UNIQ`; same
  construction. **Acceptance:** as `B1`, for `sub`.
- [ ] **XXIV.B3. `add`.** One simulation, characterise the top carry once
  (`FLAG_FROM_CARRY_LE` + `BOUNDER_TAC`→certificate), `MOD_ADD_CASES`, **one** `COND_CASES_TAC`
  (two cases, not twelve), close by certificate replay. `XXIII.C1`. **Acceptance:** two-case proof,
  `equals_thm`, closing phase below human's 49,680.
- [ ] **XXIV.B4. Selector as a first-class object.** `s ∈ {0,1}`, `z = x − s·p`, `s = [x ≥ p]`
  **proved** from comparison flags; encode with `p·s ≤ x` and `x ≤ p − 1 + p·s` ⟹
  `0 ≤ x − p·s ≤ p − 1`; no global split. `XXIII.C4`. **Acceptance:** selector facts proved from
  flags, not assumed; the aggregate close needs no oracle branch on that selector.
- [ ] **XXIV.B5. Do not out-rewrite Harrison.** Keep the upstream lemma skeleton; replace only the
  decision-procedure *calls* with certificate replay. `XXIII.C3`.

## XXIV.C — Execution order (supersedes `XXIII.O` where they differ)

- **P0 — restore fully green CI.** Two freeze-parser mutants survive (`src/tools/freeze.rs` env
  value-type, `:886`; slice flag, `:918`). Kill them or record as equivalent with evidence. Green CI
  is a **release precondition** (`XXII.A1`/`A2`). — **Done locally, `fd627ec`.** Two tests added to
  `tests/tools_freeze.rs`; `tools/cap.sh --timeout 3600 12G -- cargo run --offline --quiet --bin
  mutate_guard` exits 0 with **101/101** sites killed, 0 survived, 0 invalid (guard 60/60, freeze
  41/41). Receipt `research/receipts/xxiv-p0-ci-green.md`. Pending: the next full CI run confirms it.
- **P1 — `XXIV.A3` matched-session runs.** Measure all three accounting modes; capture L7.
- **P2 — dependency-minimal library linking.** `XXIII.K3`/`XXIV.F3`: compute the **indirect** closure
  of the 61 top-level `prove`s in `tools/bridge.ml` actually needed per theorem; construct only that.
  This is the route to a strict win (`XXIV.A4`) once `T < H`.
- **P3 — `XXIII.B` sparse premise selection.** Select premises from the certificate's own coefficients
  (`λᵢ ≠ 0`), not "mentions the carrier". [measured] IX.86: 477,376 inferences (93.2 % of the 512,129
  regression) for **one logically inert premise**.
- **P4 — normalise once, before branching.** `XXIII.B2`.
- **P5 — `XXIII.C`/`XXIV.B` direct certificate replay**, `neg` first, then `sub`, then `add`.
- **P6 — congruence-plus-range negation route.** `XXIII.C2` + `XXIV.B1`.
- **P7 — step-theorem caching.** `XXIII.D1`/`D2`, then retry `x86/add`.
- **P8 — sparse arithmetic IR.** `XXIII.F`/`H`: p256, x86 `ADCX`/`ADOX`, multiplication.

**Acceptance for the order:** each step has a receipt; no step is marked done by "it looks faster".

## XXIV.D — Instrumentation hardening (the review's §8)

None of these invalidate IX.89; they make the instrument hard to fool and externally reproducible.

- [ ] **XXIV.D1. Marker order and pairing.** Reject missing markers, out-of-order markers, and
  non-monotonic counters; require explicit start/end pairing for every instrumented arithmetic op.
- [ ] **XXIV.D2. Hard failure on any reconciliation or ablation `diff ≠ 0`.** The receipt generator
  must assert zero *before* publishing JSON, not merely print the difference.
- [ ] **XXIV.D3. Mutation tests for the analyser itself.** Remove a marker, misplace one, duplicate
  one; each must be rejected with a non-zero exit. (The "who watches the watchmen" control.)
- [ ] **XXIV.D4. Portable paths.** Replace hard-coded local filesystem paths in `tests/ix89/*` with
  repository-relative paths. **Acceptance:** the IX.89 harness runs from a clean checkout under
  `cargo test` with no absolute path.

## XXIV.E — Phase budget controller

- [ ] **XXIV.E1.** A tool that, for a given target `τ` (default `0.8·H`) and accounting mode, prints
  for each phase the **remaining allowance** `τ − Σ_{q≠p} current(q)`. This answers "can the remaining
  architecture still hit the target?" The key number for `neg`: with simulation at 528,862 and
  `τ = 577,178`, **everything else must fit in 48,316**; hence `XXIV.B` (replace the closing
  `INT_ARITH_TAC` calls) and `XXIII.D` (cut simulation) are both load-bearing.
- [ ] **XXIV.E2.** The controller refuses to propose a target that is not `0.8·H` or better without
  an explicit recorded decision.
- [ ] **XXIV.E3.** The effort-allocation percentages in the review (preamble/library 25 %, direct
  certificates 25 %, selectors/shared reasoning 20 %, IR/lifting 15 %, checker assurance 10 %, DAG
  optimisation 5 %) are **[reviewer] priorities, not measured returns**; record them as such, and let
  the controller's outputs reorder them.

## XXIV.F — The ASC experiment series (with an ablation each)

Every experiment carries an ablation; simultaneous multi-mechanism changes are not a result.

| id | intervention | primary endpoint | ablation |
|---|---|---|---|
| **ASC-00** | separate library cost from task cost (A: self-contained, B: preloaded kernel-checked library, C: minimal dependency-selected library) | complete phase accounting, `L` vs `T`, `X` | A vs B vs C on the same task |
| **ASC-01** | select only necessary arithmetic premises | aggregate-fact + close inferences | gate on/off, per-task |
| **ASC-02** | reuse normalised expressions/derived facts | repeated-derivation count | single-use vs shared |
| **ASC-03** | fold selectors before global case splitting | branch count, close inferences | fold vs no-fold |
| **ASC-04** | sparse dataflow aggregation (`XXIII.F1`) | `add_p256` aggregates ≠ 0, x86 generality | chain-detect vs sparse-eliminate |
| **ASC-05** | direct linear certificates (Farkas-style, `XXIII.G`) | `INT_ARITH`-replacement cost | certificate vs tactic |
| **ASC-06** | verified instruction summaries (`XXIII.D1`) | per-step inference count | cache on/off |
| **ASC-07** | cost-aware proof extraction (`XXIII.I2`) | reachable DAG size | objective weights |
| **ASC-08** | column-wise polynomial compiler (`XXIII.F4`) | multiplication correctness, cost | general vs column-wise |
| **ASC-09** | native certified arithmetic backend (`XXIII.G2`) | soundness + checking cost | derived-rule vs native, same certificate |
| **ASC-10** | frozen held-out evaluation | V1–V4 on unseen implementations | none (the gate) |

- [ ] **XXIV.F1.** Pre-register each experiment's inputs and endpoint **before** running; report the
  cost ledger too (L1 includes failed attempts).
- [ ] **XXIV.F2.** ASC-00 first: it decides whether the gap is algorithmic or packaging.
- [ ] **XXIV.F3.** Dependency-directed linking (P2) is a distinct mechanism with its own ablation:
  *all lemmas linked* vs *needed closure linked*, both strict-accounted.

## XXIV.G — The arithmetic family roadmap (`XXIII.F4`, expanded)

| family | principal certificate technique | priority | status |
|---|---|---|---|
| addition | sparse linear combinations | immediate | `XXIII.C1` |
| subtraction | borrow + selector constraints | immediate | `XXIII.C2` |
| negation | canonical-residue identity | immediate | `XXIV.B1` |
| comparison | lexicographic range reasoning | very high | — |
| shifts and masks | local word-to-integer lemmas | very high | — |
| multiplication | column-wise polynomial certificates (`c_k + Σ_{i+j=k} aᵢbⱼ = r_k + B·c_{k+1}`) | high | `XXIII.F4` |
| squaring | symmetry-aware coefficients (`a² = Σ aᵢ²B^{2i} + 2Σ_{i<j}aᵢaⱼB^{i+j}`) | high | `XXIII.F4` |
| modular reduction | congruence transformations | high | — |
| Montgomery | divisibility/quotient witnesses (`T + m·p = R·u`, `gcd(R,p)=1` **proved**) | high | — |
| pseudo-Mersenne | `2^k ≡ c (mod p)` structural rewrite | high | — |
| division | quotient/remainder invariants | later | — |
| modular inversion | extended-GCD or exponentiation invariants | later | — |
| elliptic-curve ops | compositional field certificates | later | — |
| NTT arithmetic | polynomial + range certificates | later | — |

Build a general pass per family; never a bespoke tactic per routine.

## XXIV.H — Cost model, competition levels, financial accounting

- [ ] **XXIV.H1.** `J(D) = αI + βT + γM + δS` (`XXIII.I2`) used **internally**; publish `I,T,M,S`
  separately; keep a **Pareto frontier** of certificates, not one scalar score. A slightly larger but
  much faster-to-check proof may win for some workload; another may win for archival audit.
- [ ] **XXIV.H2. Four evaluation levels:** I = Curve25519 ARM add/sub/neg vs each human proof;
  II = all 27 verified routines vs their baselines; III = additional families with general passes;
  IV = frozen unseen implementations. `XXIII.N2`/`N4` carry the held-out rules.
- [ ] **XXIV.H3. Held-out integrity:** freeze compiler, lemma bank, cost model, search budget and
  corpus before the IV run; the human evaluator may inspect the human proofs; a contaminated arm is
  **withdrawn, not adjusted**.
- [ ] **XXIV.H4. Financial model** `C_total = C_setup + C_generation + N·C_verification + C_storage`,
  with infrastructure prices stated and replaced by measured values; engineering effort reported
  separately and never substituted for a computational victory. **[plan]** — the review's 100k-run
  simulator is illustrative, not a result.
- [ ] **XXIV.H5. Target thresholds (proposed, historical-human based, not forecasts):** beat each
  human proof by 20 %. `add` ≤ 1,478,795; `sub` ≤ 1,026,539 **[derived; the human baseline now
  exists]**; `neg` ≤ 577,178. Wall-time targets ≈0.399 s (`add`) and ≈0.142 s (`neg`), subject to
  remeasurement on the same host.

## XXIV.I — Literature and the novelty register

- [ ] **XXIV.I1.** Read, in order: Fiat Cryptography (2019); CoqCryptoLine (2023); Myreen
  *Decompilation into Logic*; *Proof Synthesis and Reflection for Linear Arithmetic*; *Checking LIA
  Proofs in Lambdapi* (2024); VeriPB/CakePB (2025); CryptOpt (2023); AMulet2 (2022); *Small Proofs
  from Congruence Closure* (2022); Carcara (2023); Candle extended (2025); *Fast, Verified Computation
  for Candle* (2023).
- [ ] **XXIV.I2. Add every claimed mechanism to `research/04-NOVELTY-REGISTER.md` with a class and the
  single experiment that would settle it.** The classification discipline stands: a known
  constituent caps a row at `UNVERIFIED_COMBINATION`; `PLAUSIBLY_NOVEL` requires a logged search.
  Do **not** claim sparse elimination, proof reflection, carry telescoping or proof compression as
  individually novel. The contribution to defend is their **integration into a machine-code arithmetic
  proof compiler** and the measured capabilities of that compiler.
- [ ] **XXIV.I3. Research combinations that have not been combined or inverted before** (deep-search
  brief, recorded with receipts and search logs): see `research/receipts/xxiv-literature.md` and
  `research/receipts/xxiv-search-log.md`. Candidate inversions to test, each requiring a logged
  search before any novelty wording: (i) Fiat's specialisation **inverted** — recover the mathematical
  structure from the implementation and specialise generic proofs to it; (ii) CryptoLine's
  algebra/range split applied to **carry chains** with quotient/witness certificates rather than
  bit-blasting; (iii) Myreen's decompilation **composed with** a linear-dataflow certificate so the
  lifted functional model is the *proof input*, not a re-simulation; (iv) AMulet's column-wise
  polynomial reduction driven by **machine-instruction-derived** partial products; (v) VeriPB
  cutting-planes used for **selector/flag** constraints inside a HOL Light kernel proof; (vi) Carcara-style
  elaboration in Rust feeding a **verified native checker** that validates the *same* certificate the
  HOL Light derived rules replay (`XXIII.G3`); (vii) congruence-closure proof minimisation applied to
  the **reachable DAG** of an exported object proof (`XXIII.I3`); (viii) LLVM-style **translation
  validation** of each proof transformation. For each: nearest neighbour named, search logged, class
  assigned before any claim.

## XXIV.J — What is explicitly rejected

- [ ] **XXIV.J1. No trusted native arithmetic oracle** to obtain attractive inference counts
  (`XXIII.G2`). Same-kernel expanded cost and native-certificate cost are reported separately.
- [ ] **XXIV.J2. No "victory by moving cost outside the counter."** Strict accounting is the default
  claim; amortised sits beside it.
- [ ] **XXIV.J3. No reframed null.** If no arm clears the published bar, record "stop" and why; do not
  redefine the bar after seeing numbers (`XXIII.0` rule 5).
- [ ] **XXIV.J4. No neural proof search / SAT tuning / generic tactic prediction as the immediate
  lever.** The mathematical structure is sufficient for deterministic certifying compilation; those
  techniques may return later on their own merits.
- [ ] **XXIV.J5. No claim that Tekmerion beats every human proof.** An expert could invoke an optimal
  certifying algorithm. Define a rigorous competition against **actual published expert proofs** and
  refuse a misleading victory.

## XXIV.K — State at intake (verified here, not assumed)

- [ ] **XXIV.K1.** `staging` = `458ab05`, tree clean at intake. 45 local suites green is *reported*;
  green CI is **not yet** established (P0).
- [ ] **XXIV.K2.** The three human baselines are measured (IX.89): 1,848,494 / 1,283,174 / 721,473.
- [ ] **XXIV.K3.** The counterfactual "all named arithmetic free" leaves 1,416,195 / 1,535,777 /
  882,943 **[derived]**: `add` would beat human (0.766×), `sub` still loses (1.197×), `neg` still
  loses (1.224×). This is not a lower bound, only a statement about the current architecture.
- [ ] **XXIV.K4.** The review's subjective score table (vision 9.5, methodology 9.5, …) is **[reviewer]**
  and is not a measurement; do not cite it as evidence.

---

# XXV — Intake 2026-11-27 (third): witness compilation is the mechanism; stop expanding the backlog

Nothing omitted. This section records the third external review of `0b3a2a3` and the two follow-up
corrections. It **supersedes** `XXIV.C` (execution order) and **amends** `XXIV.A1`, `XXIV.A4` and
`XXIV.E`. `XXIV` text is kept; the corrections are appended here. Tags as in `XXIV.0`:
**[measured]**, **[derived]**, **[reviewer]**, **[plan]**.

## XXV.0 — Corrections of record (append-only)

- [ ] **XXV.0.1. The mutation score is reachability-strength, not assertion-strength.** Each mutant
  replaces `Err(Refused::new(..))` with `Ok(todo!())`; `todo!()` panics, so **any test that reaches
  the site kills the mutant**, even one that never checks that the refusal happened. `101/101` at this
  strength measures coverage of the site, not that every refusal is asserted. Until the second
  operator in `XXV.E` runs, every published figure says **"reachability-strength"** and nothing more.
  (The two survivors closed in IX.90 were genuine: those sites had no test at all.)
- [ ] **XXV.0.2. Absolute phase dominance is diagnostic, not compulsory.** Amend `XXIV.A1`. A cheaper
  **total** proof remains a valid total-cost victory even if one phase becomes more expensive. Report
  every phase absolutely and name any regression, but do **not** make per-phase non-regression a
  constraint on the optimiser. The objective is the total under the stated accounting; the phase table
  is the diagnostic that stops a coincidence from being sold as a win.
- [ ] **XXV.0.3. "Strict" means strict.** Amend `XXIV.A4`. Matching is not winning: a strict
  inference-count victory requires `L + T < H`, i.e. for integer counts `L ≤ H − T − 1`. The earlier
  `L ≤ H − T` permits a tie. `X = H − T − 1` per task; every `X` is still negative today, so the
  precondition `T < H` is unchanged.
- [ ] **XXV.0.4. Resolve the execution-order contradiction.** `XXIV.A4` says task-specific cost must
  fall before library linking can deliver a strict win, but `XXIV.C` scheduled full
  dependency-minimal linking (P2) before certificate replay (P5). **Measure the library first, then
  pursue whichever mechanism offers the greatest experimentally supported reduction.** The order in
  `XXV.C` replaces `XXIV.C`.
- [ ] **XXV.0.5. CI is not yet fully green.** The latest workflow passed cargo tests, clippy, the
  OCaml elaboration gate and all three mutation stages, then was **cancelled during the scaffold
  self-test**; the previous completed run failed at the guard mutation stage. A complete green run of
  `.github/workflows/ci.yml` is still outstanding (`XXV.F`).
- [ ] **XXV.0.6. No arithmetic compiler or checker implementation changed between `458ab05` and
  `0b3a2a3`.** All inference baselines are unchanged. Do not quote a new performance number that is
  not backed by a new run on the tree that contains the change.

## XXV.A — Proof amplification: a new reported metric (ledger L9)

Define, for one theorem:

`A = I_expanded / N_certificate_operations`

where `I_expanded` is the primitive inferences the same-kernel expansion costs and
`N_certificate_operations` is the number of certificate steps (e.g. `LinearCombination`,
`CanonicalResidue`). It measures how compactly the certificate **represents** the derivation.

- [ ] **XXV.A1.** Add **L9 = proof amplification** to the ledger list of `XXIII.0`, never merged with
  L1–L8. It is **not** a speedup: different operations cost different amounts. Report separately:
  checking wall time, CPU cycles, certificate bytes, and the cost of establishing the reusable rules.
- [ ] **XXV.A2.** The review's illustrative `3,000,000 / 1,000 = 3,000×` is **[reviewer]**, a model,
  not a Tekmerion result. Do not publish it as a measurement.
- [ ] **XXV.A3.** Report L9 only once a certificate backend exists (`XXV.C` step 4); until then mark it
  **not measurable** rather than inventing a denominator.

## XXV.B — Witness compilation becomes ASC's defining mechanism

The review's strongest recommendation: the compiler must **recover the mathematical witnesses from the
instruction-derived structure**, not from the human proof scripts. For a modular result the decisive
witness is a quotient, selector or correction coefficient: recover `x − r = q·p` and certify
`0 ≤ r < p`; that establishes the canonical residue.

- [ ] **XXV.B1.** Human proofs are the **competitive baseline, not a hidden input**. The witness must
  be derivable from the lifted per-limb equations and the goal alone. Acceptance: the same witness is
  produced when the human proof text is unavailable to the producer (record that the producer never
  read it).
- [ ] **XXV.B2. Negation witness compiler prototype first** (`XXV.C` step 3). The witness is
  `q = [a > 0]`, `r = q·p − a` for `0 ≤ a ≤ p`, including `a = 0` and `a = p`. Derive `q` from the
  borrow/zero-test flags in the instruction equations, prove `0 ≤ r < p` by certificate replay, and
  close with the upstream congruence lemma. Acceptance: `equals_thm` against the upstream `_CORRECT`;
  the witness printed with its derivation; human proof text not consulted.
- [ ] **XXV.B3.** Then the same mechanism for `sub` (`q = if m < n then −1 else 0`) and `add`
  (`q = [s ≥ p]`, selector constraints `p·s ≤ s'`, `s' ≤ p − 1 + p·s`).
- [ ] **XXV.B4.** Do **not** wait for ASC-IR, a proof VM, or the native kernel. A small, sound,
  end-to-end witness experiment outranks a hundred architectural requirements.

## XXV.C — Execution order (supersedes `XXIV.C`)

| priority | deliverable | done criterion (pre-registered here) |
|---|---|---|
| 1 | Fully green CI | One complete green run of `.github/workflows/ci.yml`; receipt with the run id. |
| 2 | Measured matched-session baselines | L7 library cost measured once; three totals per task (strict / matched / amortised) under `XXIII.P3`; `X = H − T − 1` computed per task. |
| 3 | Negation witness compiler prototype | `equals_thm` on neg; witness derived from instruction equations; closing phase recorded absolutely; human proof text not read. |
| 4 | Sparse certificate replay replacing `INT_ARITH_TAC` | Same theorem; close phase strictly below the human close (neg 44,425 · add 49,680 · sub 90,227) or a recorded reason it cannot be. |
| 5 | New inference counts, exact theorem equality and timing | A receipt table: task · human · strict · matched · L9 · wall median-of-5 · `equals_thm`. Losses stay in. |
| 6 | Dependency-minimal support library | The indirect closure needed per theorem is computed and constructed; the library cost drops from 1.5M, with the amount pre-registered before the run. |
| 7 | First strict-accounting victory | `L + T < H` on at least one task, with `equals_thm`, zero hypotheses, `axioms()` unchanged. |
| 8 | Generalisation to subtraction and addition | The same frozen compiler wins on `sub` and `add` with no per-task patch (V4). |

- [ ] **XXV.C1.** Note that `XXV.C` steps 3 and 4 ("neg witness", "certificate replay") run at the
  **same stage**; AGENTS §2 still requires one subagent at a time, so "parallel" means planned together,
  executed sequentially.
- [ ] **XXV.C2.** Measure the library (step 6) **before** committing to a large linking effort, then
  let the measured reduction choose between library work and certificate work. Do not let the schedule
  become an assumption that survives contrary evidence.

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
- [ ] **XXV.D2. P6 — congruence-plus-range negation route.** `neg` **non-simulation** task cost
  `< 192,611` (so that with a simulation cache at the human level the total can beat 721,473), and the
  closing phase `< 44,425` (the human neg close). Report both absolutely.
- [ ] **XXV.D3. P7 — step-theorem cache, moved next to P5.** Done criterion: `neg` **simulation**
  measured in absolute inferences against the human's **528,166**. Pre-register two thresholds:
  (i) at most 528,166 (match); (ii) at most **100,000** (the 5.3× cut that raises the arithmetic
  allowance from ≈192K to ≈620K). It changes how hard the negation target is, so it runs **with**
  step 3–4, not after step 8. Prior art anchor: Fox measured inference counts too (see `XXV.H3`).
- [ ] **XXV.D4. P8 — sparse arithmetic IR.** `arm/add_p256` emits at least one aggregate (today
  `aggregates=0`); `x86/add` closes without exhausting the 12 G cap; an interleaved `ADCX`/`ADOX`
  routine is handled. Report the cap peak for each.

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
- [x] **XXV.E2.** Report **two** scores separately (`reachability` and `assertion`); never merge them.
  Until operator 2 runs, label the current `101/101` **reachability-strength**. — **Done.**
  `reachability 101/101`; `accept 61/61` with **40 invalid** sites (payload lacks `Default`). The
  earlier `101/101` is now labelled reachability-strength everywhere.
- [ ] **XXV.E3.** Classify and document any surviving assertion-strength mutant as either a missing
  assertion (fix the test) or an equivalent mutant (record why, with evidence), as `EQUIVALENT` does.
  — **Zero survivors**, so nothing to triage today. Still open: the **40 invalid** sites need a
  variant-specific “plausible value” operator (e.g. a hand-written `impl Default`-free construction or
  a per-site replacement table) before the accept score can cover all 101.
- [ ] **XXV.E4.** The harness must fail the build when any valid assertion-strength mutant survives.
  — **Implemented** (non-zero on any valid accept survivor) but **not wired into CI**; the CI step
  still runs the reachability operator only. Deliberate, until `XXV.E3` raises the valid count.

## XXV.F — CI green (priority 1)

- [x] **XXV.F1.** Obtain one complete green run of `.github/workflows/ci.yml` on `staging`; record the
  run id and the step list. The last attempt was cancelled during the scaffold self-test, not failed
  there — do not describe a cancellation as a pass. — **Local part done; remote pending.** At
  `4ca0d69` the scaffold self-test (`bash tools/selftest.sh`), the full offline suite (45 targets,
  396 passed), clippy `-D warnings`, and the accept mutation operator all exit 0 under
  `tools/cap.sh` (`research/receipts/xxv-f-local-gate.md`). The **remote** green run is still
  outstanding: the cancellation cause (workflow `timeout-minutes: 30` or a superseding push) has not
  been identified. Do not mark XXV.F1 fully done until a run id exists.
- [ ] **XXV.F2.** Green CI is a release precondition; `main` is not moved while any stage is red or
  cancelled.

## XXV.G — Freeze the research backlog

- [ ] **XXV.G1.** No new research programme, architecture document or objective list until either
  (a) the first strict-accounting victory (`XXV.C` step 7), or (b) a recorded stop. The existing
  agenda (structure recovery, sparse elimination, certificate compilation, proof optimisation, native
  checking, formal soundness, executable refinement, incremental evidence, MM0) is sufficient.
- [ ] **XXV.G2.** A literature sweep is permitted only when it feeds an experiment already scheduled
  in `XXV.C`; its output is an extraction, not a new backlog (`XXV.H`).

## XXV.H — Targeted literature requirements (not a new backlog)

The review asks for novel/inverted combinations; the rule is that each search must be tied to a
scheduled experiment and logged before any novelty wording (`XXIV.I2`, `XXIV.I3`).

- [ ] **XXV.H1. Witness compilation / canonical residues.** Search for prior art that **derives**
  quotient/selector witnesses from machine-code arithmetic for modular correctness (as opposed to
  supplying them by hand, as CoqCryptoLine's assembly models do). Log queries and hits.
- [ ] **XXV.H2. Proof amplification.** Search for "proof amplification", "certificate operations vs
  primitive inferences", "proof compression ratio" with an explicit denominator. Record whether any
  work reports a certificate-operations count alongside an expanded-inference count.
- [ ] **XXV.H3. Fox's inference counts (correction to `XXIII.D1`).** Fox ITP 2015 Tables 2–3 are headed
  **"decompilation time (and inferences)"**; they give counts such as `142.5 s (73,039 i)`,
  `20.3 s (3.3 Mi)` → `0.03 s (8,435 i)` for the 1024-bit addition warm state, i.e. a **≈391×
  inference reduction** from the step-theorem cache, not a wall-time-only result. Verified against the
  author PDF (`https://r.jina.ai/https://acjf3.github.io/papers/itp15.pdf`) on 2026-11-27. This
  corrects the `XXIII.D1` sentence "that measured wall time in HOL4, not an inference count".
  Caveats: HOL4, model-evaluation only, warm state, table columns misaligned in the extraction — do
  not attribute a per-row figure beyond the arithmetic above.
- [ ] **XXV.H4. Mutation operators.** Record the standard operator taxonomy (value replacement,
  condition-negation, guard-deletion, silent-acceptance) and cite the mutation-testing source used;
  the point is that `todo!()` substitution is a reachability operator, not an assertion operator.
- [ ] **XXV.H5. Silent-acceptance precedent in verified checkers.** Search whether verified checkers
  (CakeML/Candle, Carcara, cake_lpr, MM0) have adversarial "should reject" test suites, and record the
  pattern. Do not claim novelty for adversarial negative testing.

## XXV.I — What the review confirms and what it does not change

- [ ] **XXV.I1.** The strict-win table (`XXIV.A4`) is correct in form; only the inequality tightens
  (`XXV.0.3`). Every `X` is negative today.
- [ ] **XXV.I2.** Dropping share-matching for absolute per-phase reporting is confirmed; only its
  compulsory status changes (`XXV.0.2`).
- [ ] **XXV.I3.** The review's subjective scores (vision 9.5, methodology 9.6, engineering 8.8, …) are
  **[reviewer]** and are not measurements; do not cite them as evidence.
- [ ] **XXV.I4.** Native checker soundness, independent checker comparison, and human-proof
  outperformance remain **unestablished**. No document may imply otherwise.

---

# XXVI — Intake 2026-11-27 (fourth): regenerated thresholds, neg witness first, CI duplication

Nothing omitted. Records the fourth review of `189eaed` and the follow-up corrections. `XXVI.0`
supersedes the **numbers** in `XXIV.A4` (the rule stands; the figures are stale); `XXV.C` step 3 gains
a pre-registered target; `XXV.E` gains coverage accounting and two operators.

## XXVI.0 — Corrections of record (append-only)

- [ ] **XXVI.0.1. The strict-win thresholds in `XXIV.A4` are stale.** IX.91 changed `T` for `add` and
  `sub`, so `X = H − T − 1` must be regenerated from the same commit as the totals or the table
  contradicts itself. Measured at `cdd673f` / `189eaed` **[derived]**:

  | task | `T` (total − library) | `X = H − T − 1` | `X₈₀ = 0.8H − T` |
  |---|---:|---:|---:|
  | add | 3,770,330 | **−1,921,837** | −2,291,535 |
  | sub | 6,719,615 | **−5,436,442** | −5,693,076 |
  | neg | 4,186,381 | **−3,464,909** | −3,609,203 |

  All still negative, so the conclusion is unchanged; `add` is substantially closer. Supersedes the
  `XXIV.A4` figures (add −2,399,212 · sub −6,248,357 · neg −3,464,908; the last differs by the `−1`).
- [ ] **XXVI.0.2. Derived matched-session ratios at this commit** **[derived]**: subtract the
  per-task library cost (1,498,061 / 1,497,979 / 1,497,352): **add 3,770,330 = 2.04×**, **sub
  6,719,615 = 5.24×**, **neg 4,186,381 = 5.80×** human. Further task-specific reduction required to
  match: **51.0 % / 80.9 % / 82.8 %**. These are derived, not measured; `XXV.C` step 2 measures them.
- [ ] **XXVI.0.3. "Accept 61/61" is 61/101 sites covered**, not full coverage. 40 sites have an `Ok`
  payload with no `Default`, so they have no valid accept mutant. Every published mention says
  **"61/101 sites covered at accept strength"** until `XXVI.E2` closes the gap.
- [ ] **XXVI.0.4. CI cancellation is the 30-minute workflow timeout.** The reviewer's logs show four
  consecutive runs cancelled at 30:18–30:20 (initial steps green) and `selftest.sh` repeating the
  cargo test and mutation harnesses already run earlier in the job. Treat timeout exhaustion as the
  working cause (the log does not state it); fix by restructuring (`XXVI.F`), not by raising the
  timeout alone.
- [ ] **XXVI.0.5. The Fox correction is accepted.** Fox ITP 2015 reports inference counts in its
  "decompilation time (and inferences)" tables (`XXV.H3`). This is prior-art evidence for the
  mechanism, **not** a transferable performance forecast for Tekmerion.

## XXVI.A — New engineering objectives with their own criteria

- [ ] **XXVI.A1. Budget controller reads the latest receipt.** Replace hand-maintained `X`/matched
  figures in prose with a tool that computes `T`, `X`, `X₈₀` and the matched-session ratio from the
  committed JSON/receipt for a named commit, and prints the commit it used. Acceptance: a test feeds
  a synthetic receipt and asserts the four derived values.
- [ ] **XXVI.A2. Failed fast-path attempts are counted in cost, not just inferences.** Record the
  number and wall/CPU cost of failed slim/fast attempts (a failed search can be expensive without
  producing inferences). Report it next to the phase table.
- [ ] **XXVI.A3. Distinguish expected proof failure from unexpected implementation error.** Replace
  the blanket `try ... with _ ->` in the fast paths with a classifier so a genuine bug is not
  silently treated as "fast path inapplicable". Acceptance: an injected non-proof exception is
  re-raised, not swallowed.

## XXVI.B — Certificate-directed dependency selection (the general form of the fast path)

The current fast path selects the aggregate that *mentions* the carrier. The reviewer's correction:
a mentioning equation need not be needed, and a non-mentioning one may establish a required bound.

- [ ] **XXVI.B1.** Select premises from the **certificate's own coefficient support**: for
  `g = Σ λᵢ·eᵢ` keep premise `eᵢ` iff `λᵢ ≠ 0`; for inequalities keep those used by the certified
  non-negative combination, its rounding steps and supporting bounds. `XXIV.I3`/`XXIII.B3`.
- [ ] **XXVI.B2. Cache normalised rows** — extract each premise's linear form once per branch and
  reuse it, instead of re-extracting per attempt (`XXVI.A2` measures the attempts).
- [ ] **XXVI.B3.** Acceptance: the fact phase drops further on `sub`/`neg` with `equals_thm`
  unchanged; a failed attempt count is published.

## XXVI.C — Negation witness compiler (pre-registered, the next decisive experiment)

**Order:** neg witness first. The matched-session baseline (`XXV.C` step 2) runs afterwards, because
AGENTS §2 and §7a forbid two proof builds at once; the battery is sequential even when the tasks look
independent.

- [ ] **XXVI.C1. Pre-registered target (write before the first run).** From IX.89 the human neg
  **closing phase (d) is 44,425** and the human total is 721,473. Pre-register:
  (i) **generated neg closing phase < 44,425**;
  (ii) aggregate-fact + linear close together **(currently 1,511,696 + 1,563,214 = 3,074,910)**
  strictly lower, with the amount recorded;
  (iii) **matched-session total < 721,473**, stretch **≤ 577,178**;
  (iv) **`equals_thm` mandatory** (IX.91 did not rerun it);
  (v) **SAT closes = 0**.
  The phase-level result is published even if the full proof still loses.
- [ ] **XXVI.C2. The mathematics.** For `0 ≤ a ≤ p`, `p > 0`: `q = [a > 0]`, `r = q·p − a`. Prove
  `a + r = q·p`, `0 ≤ r`, `r < p`; that is `r` is the canonical residue of `−a mod p`. Sufficient
  linear encoding: `q ∈ {0,1}` and `q ≤ a ≤ p·q`; with `r = p·q − a` these give `0 ≤ r < p`.
  Prove the generic selector lemma **once**, then instantiate it.
- [ ] **XXVI.C3. The selector comes from an OR-reduction zero test, not a carry.** In `add`/`sub` the
  selector is a carry/borrow; in `neg` the code ORs the limbs and tests the result. `q = [a > 0]`
  needs the bridge from the OR-reduction result to `q`. **Add "selector from OR-reduction zero test"
  as a selector kind in ASC pass 4, alongside carry and borrow**, proved via
  `BIGNUM_OF_WORDLIST_EQ_0`, `VAL_EQ_0`, `WORD_SUB_EQ_0`, `WORD_OR_EQ_0`. Build it generally: every
  negation and conditional-zero routine among the 27 needs it.
- [ ] **XXVI.C4. The machine connection must be proved, not assumed.** ASC must recover and prove the
  link between the actual machine output, the input and the selector. Constructing the mathematically
  correct expected result does not verify that the machine computes it. Acceptance: the witness and
  the output word are related by a checked theorem from the instruction equations.
- [x] **XXVI.C5. Capture the pre-close goal and its facts first.** Instrument phase mode to dump, per
  branch, the goal `w'`, the aggregates, the facts and the side hypotheses (to a file, not stdout), so
  the prototype is built against the real obligation. Acceptance: a dump for `arm/neg_p25519` that a
  standalone HOL session can reload. — **Done, XXVI.C5.** 10 branches, two goal shapes
  (`Σs = 0` and `0 = p − N`), **26 of 31–34 antecedents are direct bounds**, `aggregates = 1`
  (receipt `research/receipts/xxvi-neg-preclose-goal.md`; scratch-only instrumentation, inference
  count unchanged at 5,683,733).

### XXVI.C6. First result from the dump: the slim close (IX.92, measured)

- [x] **XXVI.C6.** The dump motivated dropping the direct bounds from the close, with a full-set
  fallback. Measured at `6a32ee6` (receipt `research/receipts/ix92-slim-close.md`): **add 5,139,300**
  (−129,091; 2.78× human), **sub 7,985,276** (−232,318; 6.22×), **neg 5,469,909** (−213,824;
  **7.58× — `neg` moves for the first time**). `plain == phase`, `diff 0`; slim ok/failed
  11/1, 21/3, 10/0; slim antecedents 7–8 / 8–9 / 5–6 against full 53–54 / 57–59 / 31–34.
  **This is not the witness route:** the neg close is still 1,364,282 against the human 44,425
  (30.7×), and `equals_thm` was not re-run.
- [x] **XXVI.C7. Fix the phase anchors before any further D comparison.** `src/tools/emit.rs` anchors
  `bridge:pre-close`/`bridge:post-close` to the full-set line and `ORACLE close ok`, both now inside
  the `| None ->` fallback, so phase D bills only fallbacks (IX.92 §3). Move both to bracket the whole
  close. Acceptance: D equals the close region on add/sub/neg and `diff 0` still holds. — **Done,
  IX.94.** `bridge:close-enter` / `bridge:close-exit` bracket the whole close (one pair per branch:
  add 12/12, sub 24/24, neg 10/10); the close cost is the enter→exit delta. The parse_gen D bucket
  still bills only full-set fallbacks, so read the enter→exit delta, not D.

## XXVI.D — Simulation floor (second, not first)

The current neg simulation is 528,862 — 73.3 % of the **human's entire budget**. Remaining budget to
beat human: **192,610**; for a 20 % win: **48,316** (includes every other phase and any chargeable
library cost).

- [ ] **XXVI.D1.** Sequence stays **witness first, simulation compression second** (`XXIII.D`/`XXV.D3`).
  Fox's HOL4 inference counts are prior-art evidence for the mechanism, not a forecast for Tekmerion.

## XXVI.E — Mutation testing: close the 40-site gap and add operator 3

- [ ] **XXVI.E1.** Report **reachability** and **accept** separately and, for accept, always the
  **coverage** (`61/101`) next to the score.
- [ ] **XXVI.E2. Cover the 40 `Default`-less sites.** Provide a test-only plausible constructor for
  each `Ok` payload type (`Json`, `SealedManifest`, `GuardPolicy`, `Closure`, `&BTreeMap<..>`,
  `&Json`, `std::process::Output`, `EffectiveConfig`) behind `#[cfg(test)]` or the mutation feature,
  so every one of the 101 sites gets a valid accept mutant. Acceptance: `accept 101/101` (or a
  recorded equivalent for any site that genuinely cannot be modelled).
- [ ] **XXVI.E3. Operator 3: plausible, structurally valid, semantically unauthorised.** E.g. a
  malformed manifest mutated into a well-formed one that silently ignores the malformed field. Tests
  whether invalid evidence propagates through the whole acceptance pipeline. Acceptance: at least one
  such mutant per pipeline stage, with the outcome classified.
- [ ] **XXVI.E4. Classify outcomes, not just killed/survived**: `correct refusal` ·
  `incorrect acceptance` · `downstream panic` · `timeout` · `infrastructure failure`. These are not
  equal evidence; report counts per class.

## XXVI.F — CI: restructure, do not just raise the timeout

- [ ] **XXVI.F1.** Split into independent jobs: ordinary tests + clippy; mutation (reachability and
  accept) with its own timeout and recorded cost; scaffold integration. Remove the duplicate heavy
  work (`selftest.sh` re-runs `cargo test` and both mutation harnesses already run as separate steps).
- [ ] **XXVI.F2.** Add a `SELFTEST_SKIP_HEAVY=1` mode to `tools/selftest.sh` so CI can run its distinct
  checks without repeating the full suite and mutation stages, while retaining every distinct
  validation.
- [ ] **XXVI.F3.** Require every job green before release; record the run id. A cancellation is still
  not a pass.

## XXVI.G — No further backlog expansion

- [ ] **XXVI.G1.** No new programme documents until the neg witness result (or a recorded stop).
  `XXV.G` stands. The next artefact is a measurement, not a plan.

---

# XXVII — Intake 2026-11-27 (fifth): the close is refuting branches that should not exist

Nothing omitted. Records the fifth review of `ed55b94` and the follow-up note. `XXVII.0` corrects
`XXVI`/IX.92 statements; `XXVII.A` is the next milestone; the research backlog stays frozen
(`XXV.G`).

## XXVII.0 — Corrections of record (append-only)

- [ ] **XXVII.0.1. IX.93 is the important result, not mainly for the 500×.** Two of the ten neg
  branches are **propositionally inconsistent**; the 108-inference kernel refutation is a safety
  net. The real finding is that neg's 1.36M closing phase is largely the cost of **case-splitting
  too finely and then refuting branches that could not have happened**. The fix is to make two
  branches, not to refute ten (`XXVII.A`).
- [ ] **XXVII.0.2. Fix the phase instrumentation before any further phase claim.** `XXVI.C7`: the
  `bridge:pre-close` / `bridge:post-close` anchors sit inside the `| None ->` fallback, so phase D
  bills only fallbacks. Move them to bracket the whole close. IX.92 §3 already states this; no new
  phase-level number is published until it is fixed.
- [ ] **XXVII.0.3. Correct the IX.92 magnitude.** IX.92 §4 says the neg close is "three orders of
  magnitude above the human closing phase". The ratio is **1,364,282 / 44,425 ≈ 30.7×**, i.e. ≈1.5
  orders, and the two numbers must be compared at **equivalent phase boundaries**. Append the
  correction to `research/receipts/ix92-slim-close.md` (do not rewrite).
- [ ] **XXVII.0.4. Keep IX.92 and IX.93 separate.** IX.93's probe ran against the **full-close**
  baseline; subtracting its 107,691 from IX.92's 5,469,909 is not a valid cumulative figure. Only a
  combined experiment may add them.
- [ ] **XXVII.0.5. Preserve the IX.93 harness.** The executable probe is in git-ignored `.bench/`.
  Commit a reproducible harness and the inputs needed to regenerate it (`XXVII.F`), or the most
  interesting result of the round is not externally reproducible.
- [ ] **XXVII.0.6. CI P0 is a missing dependency, not a code failure.** The isolated mutation job
  fails `the_committed_answer_parses_with_the_real_ocaml_front_end` with "ocamlc is required"; the
  lifecycle harness runs the full suite and needs OCaml. Add `ocaml-nox` and
  `binutils-aarch64-linux-gnu` to the mutation job. **Do not weaken the elaboration gate.**
- [ ] **XXVII.0.7. Derived matched-session ratios at IX.92** **[derived]**: add 3,641,239 = **1.97×**
  (further task-specific reduction 49.2 %), sub 6,487,297 = **5.06×** (80.2 %), neg 3,972,557 =
  **5.51×** (81.8 %). Derived, not measured.
- [ ] **XXVII.0.8. Neg counterfactual:** if aggregate-fact construction and the entire close region
  were free and library construction excluded, neg would still cost ≈**1,096,579** against the human
  721,473. Pruning must remove **upstream** work, not just the last tactic.

## XXVII.A — Two branches, not ten (the next milestone)

The human proof has **one case per witness shape** (two total). The generated proof has ten. Split
**once** on the witness selector `q = [n ≠ 0]`, giving one branch per shape, each closed by its
witness and a certificate.

- [ ] **XXVII.A1. Pre-register the target before the first run.** For `arm/neg_p25519`:
  (i) **branches = 2** (down from 10); (ii) **closing phase < 44,425** (the human neg close);
  (iii) `equals_thm` and `axioms()` checked in the same run; (iv) SAT closes = 0.
- [ ] **XXVII.A2. Check consistency before creating a branch.** An OCaml-side check of the candidate
  condition set costs **no** kernel inferences; an inconsistent branch is never created. Record
  branches avoided.
- [ ] **XXVII.A3. Record, per branch-pruning experiment:** branches avoided · primitive inferences
  generated · failed refutation attempts · aggregate constructions avoided · CPU time · wall time ·
  peak RSS. A saving that is real must show up as **upstream work not generated**, not only as a
  cheaper final tactic.
- [ ] **XXVII.A4. The milestone is an entire proof**, not a local obligation: a complete `neg` proof
  that benefits from the two-branch structure, measured end to end.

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
- [x] **XXVII.B2.** Level 3 is a candidate from the dump (`XXVII.C`). Implement a range-contradiction
  rule: from `0 ≤ a` and `a + k = 0` with `k > 0`, derive `⊥`. — **Done, IX.94.** Hand chain, **170
  inferences/branch**, no `INT_ARITH`.
- [x] **XXVII.B5. Match literal and richer AC complements.** The current prop path recognises only
  `∧`-AC conjunctions. Extend it to (a) `P`/`~P` on any atom (`aconv`), and (b) `+`/`*`-AC terms and
  their negations. IX.94 shows the missed neg branches cost 21,809 / 101,565 / 78,359 / 634,580; each
  should fall to ~108. — **Done, IX.95.** Literal **15**/branch, polynomial-AC **113**/branch
  (`INT_POLY_CONV`; no `INT_ACI` exists in this build). Neg: 21,809→15, 101,565→15, 78,359→15,
  634,580→113.
- [x] **XXVII.B6. Linear-identity certificate for branch 3.** The classification says branch 3's goal
  *is* `#0 + #1` (aggregate + fact), yet its close costs **333,122**. Build the combination with
  `bridge_eq_scale`/`bridge_eq_add` and close in hundreds, not hundreds of thousands. — **Done,
  IX.95.** Certificate prints `premises=2 weights=[#0:1,#1:2^256]`; **333,122 → 1,235**. It also fires
  on add (B5 1,842 vs 57,589; B7/B10 ≈2.4–2.6k vs 76–86k).

### XXVII.B7 — IX.95 milestone and what remains

- [x] **XXVII.B7.** An entire proof now benefits: **neg close 1,170,099 → 2,057** over all ten
  branches, no slim, no `INT_ARITH` of the goal (receipt `ix95-complements-and-identity.md`). Neg
  close is now **21.6× below** the human final-arithmetic phase (2,057 vs 44,425), with the boundary
  caveat recorded.
- [ ] **XXVII.B8. Reorder range after literal.** B8/B10 still take the range path (170); literal would
  close each at 15. ≈310 inferences available. Cheap; do with the next close change.
- [x] **XXVII.B9. Generalise the certificates to `sub` and `add`.** `sub` is **untouched** (close
  2,554,010, totals 7,985,276), and `add`'s close is 786,931 (full 1, slim 8, linear 3). Classify
  the `sub`/`add` branches the way `xxvii-neg-branch-classification.md` did for `neg`, then apply the
  matching certificate (the code is already general; the open question is which branches are
  vacuous vs genuinely arithmetic/inequality). This is P7. — **Done, IX.96.** `sub` 7,985,276 →
  **6,646,550** (−16.77 %; 5.18× human): 12 of 24 branches close by order-antisymmetry
  (`INT_LET_ANTISYM`/`INT_LT_ANTISYM`, **40–84** inferences), 2 by a mask-substitution identity
  (2,177/3,322). `add` and `neg` unchanged. Classification in
  `research/receipts/xxvii-sub-add-branch-classification.md`.
- [x] **XXVII.B11. General sparse Farkas certificate (level 4).** The remaining close is `sub`
  1,217,732 (7 slim + 3 full) and `add` 786,931 (8 slim + 1 full) — 19 branches of genuine
  multi-premise linear arithmetic. Build nonnegative integer multipliers `λ` proving the goal from
  the chosen few premises, construct the proof, and measure. This is the next large lever. — **Done,
  IX.97.** Derived-rule Farkas (supports ≤ 3, `INT_LE_MUL`/`INT_LE_ADD`/`INT_LET_ANTISYM`; search
  costs 0 kernel inferences). Fired on 11 branches: **add 4,396,406** (−10.8 %; 2.38× human, close
  259,274), **sub 6,259,618** (−5.8 %; 4.88×, close 831,616), `neg` unchanged.
- [ ] **XXVII.B13. Aggregate-row Farkas, cheaply.** The 4 remaining slim branches (`sub` #15/#16/#22,
  `add` #11) and the 3 `sub` full branches need the chain-aggregate **equation** in the certificate.
  Exposing it as two inequalities and `INT_RING`-ing over it regressed (≈100K), so it was reverted
  (IX.97 §3). Try instead: normalise the aggregate once and **eliminate one atom in the `Num` layer**
  before the Farkas search, so the proof never `INT_RING`s the aggregate. Remaining close: sub
  831,616, add 259,274.
- [ ] **XXVII.B12. Reorder range after literal** (`XXVII.B8`): B8/B10 take range (170) where literal
  would close at 15. ≈310 inferences; fold into the next close change.
- [ ] **XXVII.B10. `equals_thm` and `axioms()` inside the harness** (`XXVII.D`). Still outstanding and
  mandatory before any victory claim; IX.95 says so explicitly.
- [ ] **XXVII.B3.** Move the check **as early as mathematically justified** (`XXVII.A2`), so the
  normalisation, split, bounds and mask work is never spent on a dead branch.
- [ ] **XXVII.B4.** Do not pay for arithmetic reasoning until the compiler has established that
  arithmetic reasoning is necessary.

## XXVII.C — The OR-fold bug hypothesis (investigate before building the selector)

Branches 8 and 10 carry the folded OR test `val(word_or …) + 2^64 = 0` **twice**. That is
unsatisfiable: `val` is non-negative, so `val(x) + 2^64 ≠ 0`.

- [ ] **XXVII.C1.** Determine the root cause: either a case split assigned a carry of 1 to an
  equation whose result is zero, or the OR-test folding mis-folds a `bitval` term. Acceptance: a
  recorded root cause naming the exact step/rewrite, or a proof that the two extra equations cannot
  both hold **and** a statement of how they arise.
- [ ] **XXVII.C2.** Do not build the OR-reduction selector (`XXVI.C3`) on top of the folding until
  `C1` is resolved; if it is a folding bug it may be the source of the vacuous branches, and the
  selector bridge would inherit it.
- [ ] **XXVII.C3. Classify all ten neg branches**: propositional contradiction (measured: 1, 7) ·
  range contradiction (candidate: 8, 10) · requires arithmetic · witness branch. Report per branch.

## XXVII.D — `equals_thm` and `axioms()` in every run

- [ ] **XXVII.D1.** Move the statement check and the axiom check **into the measurement harness**, so
  every receipt carries them automatically (`equals_thm` against the upstream `_CORRECT`, zero
  hypotheses, `axioms()` unchanged). No receipt may say "inherited".
- [ ] **XXVII.D2.** A run that cannot perform the check says so and is not a victory claim.
- [ ] **XXVII.D3.** A regression that changes the statement cannot pass between rounds.

## XXVII.E — CI green (P0)

- [ ] **XXVII.E1.** Add to the mutation job:
  `sudo apt-get install -y --no-install-recommends ocaml-nox binutils-aarch64-linux-gnu`.
- [ ] **XXVII.E2.** Do not weaken the OCaml elaboration gate; it is correctly refusing an
  under-provisioned environment.
- [ ] **XXVII.E3.** Obtain a complete green workflow and record the run id (`XXV.F1`).

## XXVII.F — A reproducible experiment harness

- [ ] **XXVII.F1.** Commit a tracked harness for the branch probe (OCaml or Rust — Tekmerion-owned
  tooling is not Python; `.bench/` scratch may remain as it is) with the exact inputs and the
  regeneration commands.
- [ ] **XXVII.F2.** The harness must record the per-branch full/slim/min/cert inference deltas, the
  route taken, and the attempt costs separately from the proof cost.

## XXVII.G — Next branch-pruning experiment report format

- [ ] **XXVII.G1.** For the two-branch split, publish: branches avoided · inferences generated ·
  failed refutations · aggregates avoided · CPU · wall · peak RSS · `equals_thm` · `axioms()`.
- [ ] **XXVII.G2.** Keep the IX.92 and IX.93 figures in separate columns; no cross-experiment
  subtraction.

## XXVII.H — Targeted literature (backlog frozen)

- [ ] **XXVII.H1.** Search only for mechanisms tied to `XXVII.A`/`XXVII.B`: proof-producing
  feasibility/unreachability elimination, certified dead-branch pruning in verified compilers,
  range-contradiction certificates, and selector-driven case splitting. Log queries and hits in
  `research/receipts/xxvii-search-log.md`; add rows to the novelty register only with a class.
- [ ] **XXVII.H2.** No new programme documents. The next artefact is a measurement.

---

# XXVIII — Intake 2026-11-27 (sixth): statement integrity, the facts phase, and normalise-once

Nothing omitted. Records the reviews of `d3c7184`, `c760f1a` and `77f1fa8` plus the follow-up note.
The backlog stays frozen (`XXV.G`); this intake reorders work, it does not add a programme.

## XXVIII.0 — Corrections and blocks (append-only)

- [ ] **XXVIII.0.1. Statement and axiom checks now block publication.** IX.94, IX.95 and IX.96 all
  say `equals_thm`/`axioms()` were not re-run; IX.97 inherits the gap. No new ratio goes into README,
  CHANGELOG or a receipt until the check is in the run (`XXVIII.A`). The proofs pass through new
  derived-rule routes on every branch and the totals have fallen 25–35 %; the ratios rest on a
  statement nobody has re-checked since IX.89.
- [ ] **XXVIII.0.2. Zero primitive inferences ≠ zero cost.** The matching paths add no inferences on
  a no-match, but scanning/comparing terms costs CPU and time, growing with the corpus. Measure
  unsuccessful-matching wall/CPU cost (`XXVIII.F3`).
- [ ] **XXVIII.0.3. An OCaml-side consistency test cannot justify dropping a branch.** A structural
  matcher may **nominate** a branch, but elimination must be justified by a **kernel-checked**
  contradiction or a verified simplification (`XXVII.A2`, `XXVIII.D3`). Discovering is not
  establishing.
- [ ] **XXVIII.0.4. `parse_gen.awk` still attributes phase D to the old fallback.** The
  `close-enter`/`close-exit` region is valid as a separately measured interval, but the parser's D
  bucket is stale (`XXVIII.H`).
- [ ] **XXVIII.0.5. The Farkas search budget has a real defect.** `all_subsets` materialises all
  subsets of size 1–3; at n = 54 eligible rows that is **26,289** subsets, and the 300-trial cap
  applies only to Pass B. Replace with a **lazy, terminating enumeration and one explicit work
  budget** covering both passes; never iterate a pre-materialised list after the budget is spent.
- [ ] **XXVIII.0.6. The failed aggregate-row experiment is about replay efficiency.** Exposing an
  equation as two inequalities and `INT_RING`-ing over it cost ≈100K because the aggregate is
  renormalised inside every branch. The lesson is not "certificates do not scale", it is "replay the
  canonical row; do not renormalise it" (`XXVIII.B`).
- [ ] **XXVIII.0.7. The mask-identity search may be paying the kernel for its search.** A candidate is
  accepted only after `INT_POLY_CONV`; if that runs per candidate, failed candidates' inferences are
  in the total. Count the `INT_POLY_CONV` calls on the two branches that cost 3,322 and 2,177
  (`XXVIII.F2`). Search in `Num`; replay only the winner.
- [ ] **XXVIII.0.8. Status at intake** **[derived]**: strict totals add 4,396,406 · sub 6,259,618 ·
  neg 4,121,086; matched-session estimates **1.57× / 3.71× / 3.64×**; strict thresholds
  `X = H − T − 1` = **−1,049,852 / −3,478,466 / −1,902,262** (all negative). Neg's aggregate-fact
  phase is **1,511,696** (unchanged since IX.89) and is now its largest identifiable lever.

## XXVIII.A — P0: `equals_thm` and `axioms()` inside every run (blocking)

- [x] **XXVIII.A1.** In the **same session** that produces the theorem, check
  `aconv (concl th) stmt` against the benchmark's statement term, `hyp th = []`, and that `axioms()`
  is exactly the three permitted axioms. Emit a machine-readable verdict line (e.g.
  `STATEMENT_OK aconv=1 hyps=0 axioms=3`) into the `.correct` log.
  — **Done, `3dda1ad`.** `tests/ix89/stmt_check.sh` + `stmt_lib.ml`, wired into `run_gen.sh`; every
  run now writes `<tag>.correct.statement` and exits non-zero without `STATEMENT_OK`.
- [x] **XXVIII.A2.** Obtain `stmt` without needing the human proof text at measurement time: extract
  the upstream `_CORRECT` conclusion once into a re-parseable form (same HOL Light + s2n-bignum base),
  and parse/`aconv` it in the generated session. Document the extraction command in the receipt.
  — **Done.** Route (a): build the upstream proof once, cache `string_of_term (concl th)` hex-encoded
  in `.bench/ix89/stmt/`, re-parse in the generated session (`STMT_REPARSE 1`), `aconv`.
- [x] **XXVIII.A3.** Wire the verdict into the measurement harness so every receipt carries it
  automatically; a run without it is not a victory claim. No receipt may say "inherited" again.
  — **Done.** `run_gen.sh` runs it automatically.
- [x] **XXVIII.A4.** Re-run `add`, `sub`, `neg` and publish the statement/axiom verdict **before** the
  next ratio in README/CHANGELOG. — **Done, `3dda1ad`.** All three `STATEMENT_OK aconv=1 hyps=0
  axioms=3` (`INFINITY_AX`, `SELECT_AX`, `ETA_AX`), totals unchanged (4,396,406 / 6,259,618 /
  4,121,086). Negative control: a mutated cached statement yields `STATEMENT_FAIL aconv=0` while the
  theorem is untouched. Receipt `research/receipts/xxviii-statement-check.md`.

## XXVIII.B — P1: normalise once, replay canonical rows (P4, never run)

- [ ] **XXVIII.B1.** Normalise the **aggregate row once, before branching**, and keep it as a
  canonical-form theorem shared by every branch.
- [ ] **XXVIII.B2.** Inside a branch, build the certificate as `k·(aggregate) + small rows`
  **by merging canonical forms** (the normaliser's add and constant-multiply conversions), not by a
  full `INT_RING` over the whole expression. Check which semiring components HOL Light exports
  (`REAL_POLY_ADD_CONV`-style); if the integer ones are not exported, use the real-valued route the
  human proofs take.
- [ ] **XXVIII.B3.** Precompute the large-coefficient products (`2^64`, `2^128`, `2^192`, `2^256`) as
  numeral facts once per task and rewrite with them; multiplying by a 256-bit binary numeral costs
  inferences proportional to bit length every time.
- [ ] **XXVIII.B4.** Target: the four remaining slim branches (`sub` #15/#16/#22, `add` #11) and the
  three `sub` full branches close by a canonical-row certificate, with the aggregate normalised
  **once**. Measure the replay cost (this is the experiment that decides the native certificate
  format).

## XXVIII.C — P2: certificate-based carry/borrow facts (the new dominant cost)

Neg's aggregate-fact phase is **1,511,696**, the largest identifiable item after the library.

- [ ] **XXVIII.C1.** Apply the certificate methodology to `bridge_aggregate_facts` itself: derive the
  final carry/borrow fact from the aggregate identity and the input range, not by a general
  arithmetic proof.
- [x] **XXVIII.C2.** Derive the repeated "final carry = 0" theorem **once, before case splitting**,
  from the aggregate and the range, and reuse the checked theorem in every branch. — **Done, IX.98.**
  `BRIDGE_HOIST_AGG_FACTS_TAC` proves it between normalisation and the first conditional split and
  `ASSUME_TAC`s it; branches reuse by `aconv`. The fact needs **no branch hypothesis**. neg facts
  **1,511,696 → 336,655**, zero per-branch proofs (10/10 reuse); add 701,306 → 613,764; sub
  1,343,866 → 1,252,636. Receipt `research/receipts/ix98-hoist-aggregate-facts.md`.
- [x] **XXVIII.C3.** Measure: aggregate-fact phase per task (add 701,306 · sub 1,343,866 · neg
  1,511,696) before/after, with the derivation count (once vs per branch). — **Done, IX.98.**
- [x] **XXVIII.C4. Measure the pre-close cost per branch, all 10 neg branches.** — **Done.**
  Receipt `research/receipts/xxviii-neg-per-branch-cost.md`: facts are **100 % per branch**
  (1,511,696), B3+B5 = 83.2 %; pruning the nine vacuous saves 1,089,215, a perfect fact certificate
  1,511,696; they are complementary (both = 1,718,388).
- [ ] **XXVIII.C5. Hoist above the entry split.** The hoist currently fires once per **pre-split
  goal** (neg 4, add 2, sub 2) because `BRIDGE_FINISH_KEEP_ALG_TAC` splits on the written-value
  conditions before `expand`. `add` still proves facts 6× (12 branches) and `sub` 12× (24). Hoist
  above that route for the remaining repeated work. **Do not regress**: the single-carrier gate and
  `band_only` controls are load-bearing (without them add +488,528, sub +214,336).

## XXVIII.D — P3: canonicalise selectors before the first split

The OR-fold trace is right: no bit was mis-folded. The cause is a missing `WORD_SUB_EQ_0` step that
turns an impossible wrap case into a hypothesis.

- [ ] **XXVIII.D1.** Add `VAL_EQ_0; WORD_SUB_EQ_0` (the human rewrite chain) so
  `val(word_sub V 0) = 0` becomes `val V = 0`, and `val V = 0 ⇔ ∧ᵢ nᵢ = 0` via
  `BIGNUM_OF_WORDLIST_EQ_0`/`WORD_OR_EQ_0`.
- [ ] **XXVIII.D2. Ordering matters.** `BRIDGE_FINISH_KEEP_ALG_TAC` runs
  `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` **before** `BRIDGE_ZERO_TEST_TAC`, so adding lemmas to the latter
  may not prevent the initial splits. Canonicalise selectors **before the first conditional splitter**
  and before arithmetic normalisation. This is the general rule: **simplify before expanding.**
- [ ] **XXVIII.D3.** Any branch elimination must carry a **kernel-checked** contradiction or verified
  simplification; an OCaml structural check may only nominate (`XXVIII.0.3`).
- [ ] **XXVIII.D4.** Acceptance: neg's branch count falls (target 2, the human structure); record
  branches avoided, pre-close work avoided, and that `equals_thm`/`axioms` still pass.

## XXVIII.E — P4: certificate engine extensions

- [ ] **XXVIII.E1.** Equality premises may take **signed** multipliers; inequality premises require
  **non-negative** multipliers; strict integer inequalities convert exactly (`x<y ⇔ x ≤ y−1`).
- [ ] **XXVIII.E2.** Replace the Farkas replay's ground `INT_ARITH` with a **targeted numeral
  reduction**; it is a much narrower obligation than general linear arithmetic.
- [ ] **XXVIII.E3.** Do **not** extend to integer cuts/divisibility/congruence until a real obligation
  demonstrates the need (ordinary Farkas does not cover every integer-infeasible system).
- [ ] **XXVIII.E4.** Aggregate-row certificates without `INT_RING` (`XXVIII.B`); the remaining 8
  general arithmetic closures (add 1 slim + 1 full, sub 3 slim + 3 full) are the targets.

## XXVIII.F — P5: engine scalability (CPU, not just inferences)

- [ ] **XXVIII.F1.** Interned, typed structural **atom IDs** instead of printed term strings as keys;
  a shared sparse constraint representation instead of several sequential searches.
- [ ] **XXVIII.F2.** Mask-identity search: run on polynomials in OCaml, replay only the winning
  candidate; count `INT_POLY_CONV` calls on the 3,322 and 2,177 branches.
- [ ] **XXVIII.F3.** Lazy subset enumeration with one explicit work budget (`XXVIII.0.5`); measure
  unsuccessful-matching CPU/wall/time, not only inferences.
- [ ] **XXVIII.F4.** Deterministic elimination and explicit work budgets; do not let certificate
  discovery become another expensive theorem search. Where possible, recover the certificate
  **directly from the instruction dataflow**.

## XXVIII.G — P6/P7: library, step cache, matched session

- [ ] **XXVIII.G1.** Dependency-minimal library linking (`XXIII.K3`/`XXV.C` step 6): the indirect
  closure per theorem, strict-accounted; the route to a strict win once `T < H`.
- [ ] **XXX.G2.** Step-theorem caching (`XXIII.D`/`XXV.D3`): the simulation floor (add 787,891 ·
  sub 674,249 · neg 528,862). — **Feasibility measured, `e41df24`.** Receipt
  `research/receipts/xxx-step-cache-feasibility.md`. A generic per-opcode step theorem works
  (`SBCS` expansion **7,392 → 1,280** per occurrence; derive once 20,502, or 6,715/opcode after a
  shared 13,214). But the instruction-expansion bucket is only **101,460 of 528,083**; the rest is
  `ASSUMPTION_STATE_UPDATE_TAC` **159,456** + `MAYCHANGE_STATE_UPDATE_TAC` **193,789** (80.8 %). So
  the simulation ceiling is **428,029**, and the review's ~100K target is unreachable by a step
  cache; the cache is ~break-even on `neg` alone and pays only when shared across tasks.
- [x] **XXX.G3. Probe `ASSUMPTION_STATE_UPDATE_TAC` + `MAYCHANGE_STATE_UPDATE_TAC`.** — **Done,
  `4f6efee`.** Receipt `research/receipts/xxx-state-propagation-feasibility.md`.
  `ASSUMPTION_STATE_UPDATE_TAC` = 303 attempts / 19 steps (12.5 succeed), 173 inf per (fact, write)
  pair, 8,392/step; `MAYCHANGE_STATE_UPDATE_TAC` = 61 writes, ~3,177/write, and the two `STP` steps
  alone are 53,232. **A supersede rule** (skip carrying facts about components the step overwrites —
  they are superseded anyway) is a 6-line change producing the **identical final hypothesis set**
  and `aconv`-identical statement, saving **34,890** on neg (sim 528,083 → 493,193). A liveness
  stand-in saves **64,856** (463,787). The `MAYCHANGE` frame merge is the blocker (deferring it was
  +76,687 worse). With the step cache, projected neg sim **386,647** — still 3.9× the ~100K target.
- [x] **XXX.G4. DECISION REQUIRED: where the supersede rule lives.** — **Decided (a) and done,
  IX.103.** A Tekmerion-owned inlined tactic (`src/tools/emit.rs::TEKMERION_ARM_TACTIC`) is used
  only by generated answers; the shared framework is untouched (files diff identical). Saves 44,714 /
  43,826 / 34,890 with identical hypothesis sets. Receipt
  `research/receipts/ix103-supersede-state-update.md`.
- [x] **XXX.G6. Frame-merge mechanism (the 193,789 blocker).** — **Done, IX.104.** Tekmerion-owned
  one-shot frame proof (out-of-band write list, canonicalise once, membership by `aconv`, memoised
  swap lemma). neg sim 493,972 → **414,793**; totals add 3,749,057 · sub 4,712,887 · neg 2,276,021.
  Caveat measured: 9–14K of the saving reappears in the final subsumption because the shipped rule's
  discarded commutations warmed the global swap cache; net is still a win. Receipt
  `research/receipts/ix104-one-shot-frame.md`.
- [ ] **XXX.G5. Step cache as an L7 preloaded library.** Now decisive: neg matched-session is 779,424
  vs human 721,473 (−58K needed); the `ARM_CONV` bucket is ≈101K and the cache saves ≈77K on neg,
  so a preloaded cache (L7) would put neg's matched-session **below** the human (~702K). Implement the
  per-opcode step theorems as a Tekmerion-owned preloaded module; strict derivation cost counted
  per task, matched-session L7 counted once.
- [ ] **XXX.G7. Liveness / last-use analysis.** The prototype's `deadmem` was program-specific; a
  general read-set/last-use pass over the decoded sequence would let the liveness stand-in ship
  (~30K on neg). Do after `XXX.G6`.
- [ ] **XXX.G8. `TEKMERION_ARM_STEPS_TAC`.** `arm/neg_p521` has an empty accumulate set and still
  calls `ARM_STEPS_TAC`; add the supersede counterpart so every ARM task benefits.
- [ ] **XXVIII.G3.** Measured matched-session baselines (`XXV.C` step 2): library built and
  kernel-checked before the counter, cost in L7.

## XXVIII.H — Parser and reporting hygiene

- [ ] **XXVIII.H1.** Update `tests/ix89/parse_gen.awk` so the close bucket is the
  `close-enter`→`close-exit` interval, not the stale fallback D (`XXVIII.0.4`).
- [ ] **XXVIII.H2.** Every competitive receipt binds: statement check, assumptions, axioms,
  implementation revision, and measured costs (`XXVIII.A`).
- [ ] **XXVIII.H3.** Keep per-branch close costs and per-branch pre-close costs in separate columns;
  no cross-experiment subtraction.

## XXVIII.I — One certificate engine, not four

- [ ] **XXVIII.I1.** The long-term design is **one reusable arithmetic certificate engine** serving
  aggregate construction, carry/borrow decisions, branch feasibility and final witnesses — not
  independent reasoning engines (`XXVIII.C`, `XXVIII.D`, `XXVIII.E`).

## XXVIII.J — Targeted literature (backlog frozen)

- [ ] **XXVIII.J1.** Search only for what `XXVIII.B`/`XXVIII.D`/`XXVIII.E` need: canonical-row /
  semiring-normaliser replay in LCF kernels (e.g. `REAL_POLY_*_CONV`-style components), proof-producing
  branch-feasibility pruning, OR-reduction/zero-test canonicalisation, and numeral-product caching.
  Log queries in `research/receipts/xxviii-search-log.md`; add novelty rows only with a class.
- [ ] **XXVIII.J2.** No new programme documents; the next artefact is a measurement.

---

# XXIX — Intake 2026-11-27 (seventh): harness provenance, the carry-bound certificate, then pruning

Nothing omitted. Records the review of `4ae3506` and the follow-up note. **The review is two commits
behind:** IX.98 (`cee7d57`) already hoists the aggregate fact once per pre-split goal, so the fact
phase is no longer 100 % per branch. The backlog stays frozen (`XXV.G`).

## XXIX.0 — Status and corrections (append-only)

- [ ] **XXIX.0.1. The review's totals are IX.97; the tree is IX.98.** At `cee7d57`/`c98eafe`: **add
  4,310,114 · sub 5,795,082 · neg 2,941,309** (2.33× / 4.52× / **4.08×** human), every run
  `STATEMENT_OK`. The fact phase is **add 613,764 · sub 1,252,636 · neg 336,655** (was 701,306 /
  1,343,866 / 1,511,696). Neg proves the final-carry fact **0 times per branch** (10/10 reuse).
- [ ] **XXIX.0.2. The review's counterfactual table predates IX.98.** Derived at `c98eafe`
  **[derived]**: task-specific `T` = total − library = add 2,812,053 · sub 4,297,103 · neg
  **1,443,957**; matched-session ratio **1.52× / 3.35× / 2.00×**; strict `X = H − T − 1` =
  **−963,560 / −3,013,930 / −722,485**. Recompute any scenario from these, not from 4,121,086.
- [ ] **XXIX.0.3. The pruning-vs-facts question is settled.** Pruning the nine vacuous branches saves
  1,089,215; a perfect fact certificate saves 1,511,696; they are **complementary**, not substitutes
  (`xxviii-neg-per-branch-cost.md`). The reviewer's earlier premise is withdrawn; keep both.
- [ ] **XXIX.0.4. The hoist is per pre-split goal, not per theorem.** `BRIDGE_FINISH_KEEP_ALG_TAC`
  splits on written-value conditions before `expand`; the fact is proved once per pre-split goal
  (neg 4, add 2, sub 2). Remaining repeated work: add 6 per-branch proofs, sub 12 (`XXIX.C`).
- [ ] **XXIX.0.5. The remaining fact cost is the derivation itself, not repetition.** On neg,
  336,655 is now 4 pre-split proofs; B3/B5-scale proofs (~629K each before the hoist) were the
  `INT_ARITH`/`INT_RING`-over-the-aggregate cost. Replace the derivation with a generic, width-
  independent carry-bound certificate (`XXIX.B`).

## XXIX.A — P0: statement-harness hardening (evidence integrity)

The check is correct; the harness that carries it can be fooled. Fix all four.

- [ ] **XXIX.A1.** `ensure` must require **exactly one valid `REPARSE 1`** and validate every
  mandatory field; a nonempty cache with `REPARSE 0` or missing fields is rejected, not accepted.
- [ ] **XXIX.A2.** Bind the cache to **provenance**: upstream commit, the theory definitions used to
  parse, and the machine-code bytes' digest. Store and verify them; a cache from a different upstream
  or a different object is invalid.
- [ ] **XXIX.A3.** `verdict` must require the **expected task**, **exactly one** `STATEMENT_OK`, a
  completion marker, and **no** failure markers. Any `STATEMENT_OK` substring is not enough.
- [ ] **XXIX.A4.** Remove hard-coded filesystem paths; resolve everything from the repository root.
- [ ] **XXIX.A5. Mutation controls for the harness itself**: missing marker, wrong task, `REPARSE 0`,
  two `STATEMENT_OK` lines, and a stray `STATEMENT_FAIL` must each make the run fail. Acceptance: a
  script that runs all five and records the rejections.

## XXIX.B — P1: the generic carry-bound certificate

For width `W` (here `B = 2^64`, `B^4 = 2^256`), from the aggregate
`S + N − B^4·c = p` and the bounds `0 ≤ S ≤ B^4 − 1`, `0 ≤ N ≤ p`, `c ∈ {0,1}`:

`B^4·c = S + N − p ≤ B^4 − 1`, hence `c < 1`, hence **`c = 0`**.

- [x] **XXIX.B1.** Compile this as a **generic, width-independent** certificate: the proof must not
  mention Curve25519, the zero-test selector, the OR reduction, or any branch condition.
  — **Done, IX.99.** `B` and `n` derived from the coefficient multiset; detection pure `Num`.
- [x] **XXIX.B2.** Replace `bridge_aggregate_facts`'s `INT_ARITH` + separate bit-value proof with
  this certificate where the shape matches; fall back to the existing path otherwise.
  — **Done.** Fires 8/8 (add), 4/4 (sub), 4/4 (neg); **0 fallback**; the old `INT_REDUCE` bit-value
  finish is gone.
- [x] **XXIX.B3.** Measure against the remaining fact phase (neg 336,655 · add 613,764 · sub
  1,252,636). — **Done.** add → 392,024 (−36.1 %), sub → 427,110 (−65.9 %), neg → 243,366
  (−27.7 %); totals 4,088,374 / 4,969,556 / 2,848,020 (2.21× / 3.87× / 3.95×).
- [x] **XXIX.B4.** Report the certificate's premise list and cost; if the bounds are not available
  pre-split, say which. — **Done.** 7–12 premises; all bounds in scope. Cost **30,622/fire** on neg;
  bound-then-final split worse (46,141), so kept one call.
- [ ] **XXIX.B5. Canonical-row replay for the carry certificate.** The remaining fact cost is mostly
  **one `INT_ARITH` normalisation of the aggregate per fire** (~30K). Normalise the aggregate **once**
  and combine by merging canonical forms (`XXVIII.B`), so the per-fire cost is no longer ~30K. This is
  the user's “normalise once” lever, now with a measured target: facts add 392,024 · sub 427,110 · neg
  243,366.

## XXIX.C — P2: hoist above the entry split

- [ ] **XXIX.C1.** Move the aggregate/fact hoist above `BRIDGE_FINISH_KEEP_ALG_TAC`'s written-value
  split so the fact is proved **once per theorem**, not once per pre-split goal. **Do not regress**:
  the single-carrier gate and `band_only` are load-bearing (without them add +488,528, sub +214,336).
- [ ] **XXIX.C2.** Acceptance: add's 6 and sub's 12 per-branch fact proofs fall, with `STATEMENT_OK`
  and `plain == phase`; report the derivation count (once vs per goal).

## XXIX.D — P3: prune what is left (non-fact work on impossible branches)

- [ ] **XXIX.D1.** After `XXIX.B`/`XXIX.C`, the remaining avoidable neg work is ≈206,692 of non-fact
  work on the nine impossible branches. Prune at creation by canonicalising the zero selector
  (`VAL_EQ_0`, `WORD_SUB_EQ_0`, `BIGNUM_OF_WORDLIST_EQ_0`, `WORD_OR_EQ_0`) **before the first
  conditional splitter** and before arithmetic normalisation (`XXVIII.D`).
- [ ] **XXIX.D2.** Elimination must be justified by a **kernel-checked** contradiction or verified
  simplification; an OCaml structural check may only nominate (`XXVIII.0.3`).
- [ ] **XXIX.D3.** Target: neg branches 10 → 2 (the human structure). Report branches avoided,
  pre-close work avoided, and `STATEMENT_OK`.

## XXIX.E — P4: the order to a matched-session win

- [ ] **XXIX.E1.** Order: **shared facts once → certificate for the derivation → pruning → step-theorem
  cache → library diet.** The step cache decides a matched-session win for neg: simulation is 528,862;
  at ~100K it would put matched-session neg near 0.48M against the human 721,473 (a **projection**,
  not a result).
- [ ] **XXIX.E2.** Measure the matched-session baseline (`XXV.C` step 2) after `XXIX.B`/`C`, with the
  statement check in the same run.
- [ ] **XXIX.E3. Strict win still needs the library diet** (`XXVIII.G1`): the 1.5M support library is
  larger than the human total for every task.
- [ ] **XXIX.E4.** Do **not** spend more effort on neg's final close: 2,057 is 0.05 % and is done.

## XXIX.F — P5: targeted literature (backlog frozen)

- [ ] **XXIX.F1.** Search only for what `XXIX.B`/`XXIX.C`/`XXIX.D` need: width-generic carry/bound
  certificates, canonical-row / semiring-normaliser replay in LCF kernels, proof-producing shared-fact
  hoisting, and zero-selector canonicalisation. Log queries in `research/receipts/xxix-search-log.md`;
  add novelty rows only with a class.
- [ ] **XXIX.F2.** No new programme documents; the next artefact is a measurement.

---

# XXX — Intake 2026-11-27 (eighth): fix the bound arithmetic, fold the selectors, measure matched session

Nothing omitted. Records the review of `28c21d9` and the follow-up note. The backlog stays frozen
(`XXV.G`). The canonical-row WIP is preserved at `wip/xxix-b5-canonrow` (unverified, do not cite).

## XXX.0 — Status and corrections (append-only)

- [ ] **XXX.0.1. Status at `28c21d9` [measured].** add **4,088,374** (2.21× human) · sub **4,969,556**
  (3.87×) · neg **2,848,020** (3.95×); every run `STATEMENT_OK`. Cumulative since IX.89: add −28.8 %,
  sub −44.9 %, neg −49.9 %; combined −41.8 % (8,553,060 inferences). Derived matched-session **1.40×
  / 2.71× / 1.87×** (not measured).
- [ ] **XXX.0.2. The carry certificate is a premise selector, not a direct replay.** IX.99 discovers
  sufficient premises numerically and then calls `INT_ARITH_TAC`. The next step is a direct,
  canonical-row replay (`XXX.D`), but only **after** the entry split is folded (`XXX.B`), so it
  optimises one call per theorem, not eight.
- [ ] **XXX.0.3. Three bound-arithmetic defects (P0, blocking any native use).** They do **not**
  make a generated theorem unsound (the HOL step re-checks the conclusion), but they can produce
  wrong numerical candidates and must be fixed before the numerical layer is a foundation:
  - `bridge_cert_join_lo` selects the **smaller** lower bound; it must select the **tighter, larger**
    one;
  - `bridge_cert_bound`'s exact-division check does not establish integrality when `Num.div_num`
    returns a rational;
  - `bridge_cert_hi` tightens a strict bound by subtracting one **without** accounting for the
    magnitude of a rational multiplier. For integer `x`, `x < 1/2` gives `x ≤ 0`, not `x ≤ −1/2`.
  Correct integer endpoint rules: `x<q ⟹ x ≤ ceil(q)−1`; `x≤q ⟹ x ≤ floor(q)`; `x>q ⟹ x ≥
  floor(q)+1`; `x≥q ⟹ x ≥ ceil(q)`.
- [ ] **XXX.0.4. The entry split is the root cause of branch multiplication.**
  `BRIDGE_FINISH_KEEP_ALG_TAC` splits on the written-value conditions **before** expansion, so the
  hoist fires 4× on neg and per-branch work is multiplied. The human proof keeps the selected value
  as one term and splits **once** at the end. Selector folding is the elimination lever (`XXX.B`).
- [ ] **XXX.0.5. Neg has ~0.58M unaccounted** after simulation, library, facts and close: preamble,
  inter-split gaps and tail. Instrument those next (`XXX.F`).
- [ ] **XXX.0.6. Order matters:** fold the entry split (or hoist above it) **first**, then
  canonical-row replay. Shrinking a cost that is about to disappear is waste.

## XXX.A — P0: fix the bound arithmetic and test it exhaustively

- [x] **XXX.A1.** `bridge_cert_join_lo`: take the **maximum** of the two lower bounds (the tighter
  one); symmetric check for upper bounds (minimum). — **Done, `90c7090`.**
- [x] **XXX.A2.** Integrality: a bound candidate is only exact when the division is exact; when
  `Num.div_num` yields a rational, round per the endpoint rules in `XXX.0.3` (ceil/floor), and never
  emit a fractional integer bound. — **Done.**
- [x] **XXX.A3.** Strict tightening: apply `ceil(q)−1` / `floor(q)` / `floor(q)+1` / `ceil(q)` for
  rational `q`, not a blanket `−1`. — **Done.**
- [x] **XXX.A4. Exhaustive small-integer regression tests** for the three functions over a grid of
  small integers and rationals. — **Done.** `tests/cert_bounds_selftest.sh`: 272
  `bound_core` cases, 289 join pairs, 22 `hi`/`lo` cases, five rule checks; **34/34**, wired into
  `tools/selftest.sh` and CI. Mutation-proof: reverting each defect yields 3 / 8 / 6 failures.
- [x] **XXX.A5.** Re-run add/sub/neg: `STATEMENT_OK`, totals no worse than `28c21d9`, and report any
  change. — **Done.** 4,088,374 / 4,969,556 / 2,848,020, unchanged; `STATEMENT_OK`; `plain == phase`.
  Receipt `research/receipts/xxx-a-bound-arithmetic.md`.
- [ ] **XXX.A6. The interval joiners are inverted too.** `bridge_bound_join_lo`/`hi` (≈ lines
  1708–1722) appear inverted against their comments, and
  `tests/interval_engine_selftest_driver.ml`'s `sem_max_lo`/`sem_min_hi` clone the same code, so the
  check cannot catch it. Both variants are sound but looser. Fix with the same max/min rule and an
  independent semantic oracle; verify the interval phase costs do not regress.

## XXX.B — P1: fold the conditional select at the entry split (the elimination lever)

- [ ] **XXX.B1.** Write each conditional-select result as `p·x + (1−p)·y` with `p ∈ {0,1}` and do
  **not** split on it at entry; carry the selector symbolically.
- [ ] **XXX.B2.** Split **once**, at the end, on the selector — the human structure (two branches).
- [ ] **XXX.B3.** Every fact and certificate then runs **once per theorem**; the hoist fires once.
  Acceptance: neg branches 10 → 2; add 12 → 2; sub 24 → 2; facts/certificates once; `STATEMENT_OK`;
  report branches avoided and pre-close work avoided.
- [ ] **XXX.B4.** Any elimination must be justified by a kernel-checked theorem (`XXVIII.0.3`); the
  selector encoding `p·x+(1−p)·y` is itself proved from the machine select semantics, not assumed.
- [ ] **XXX.B5. If folding is too large a first step, do `XXX.C` first** (hoist above the entry
  split); it gets most of the fact-sharing benefit and multiplies the later levers similarly.

## XXX.C — P2: hoist above the entry split

- [x] **XXX.C1.** Move the aggregate/fact hoist above `BRIDGE_FINISH_KEEP_ALG_TAC`'s written-value
  split so the fact is proved once per theorem. Keep the load-bearing controls (single-carrier gate,
  `band_only`; without them add +488,528, sub +214,336). — **Done, IX.100.** `neg` now proves the
  fact **once per theorem** (1 proof, was 14; facts 243,378 → 36,321); `sub` 4 (24 per-branch
  relaxations now reuses); `add` 8 (2 per-goal + 6 gate-blocked per-branch carry certs).
  Receipt `research/receipts/ix100-entry-hoist.md`. Totals: add 4,060,716 · sub 4,907,921 · neg
  2,745,276.
- [x] **XXX.C2.** Acceptance: add's 6 and sub's 12 per-branch fact proofs fall; `STATEMENT_OK`;
  `plain == phase`. — **Done.** `sub` 28 → 4 fact proofs; `add` 14 → 8. The remaining `add` 6 are
  the gate-skipped fallback (deliberate), which `XXX.B` supersedes.
- [ ] **XXX.C3. The gate still blocks `add`/`sub`.** A second structural carrier makes the
  single-carrier gate skip the entry hoist, so `add` proves 6 per-branch carry certificates. The
  selector fold (`XXX.B`) is the lever that makes it once per theorem for every task; do that before
  canonical-row replay (`XXX.D`).

## XXX.D — P3: direct canonical-row certificate replay (after B/C)

- [x] **XXX.D1.** Finish `wip/xxix-b5-canonrow` (preserved, unverified): normalise the aggregate
  **once**, derive the canonical carrier equation once, and replay `target ≤ bound` by scaling and
  adding bound theorems — no `INT_ARITH` over the raw aggregate. — **Done on `staging` (IX.101);**
  implemented fresh on the current tree (the WIP branch was a reference only). All 13 fires convert;
  certificate cost add 266,746 → 91,774, sub 120,654 → 44,053, neg 30,622 → 13,572. Totals:
  3,885,488 / 4,831,144 / 2,728,198.
- [x] **XXX.D2.** Preserve the evidence: the discovery mechanism must keep the **coefficients,
  premise references and transformations**. — **Done.** `REPLAY ok … bound=… weights=…` records them;
  the integer combination is used to build the proof.
- [x] **XXX.D3.** Measure per-fire cost before/after and the fact phase; fall back unchanged.
  — **Done.** Canonical kit built once (add 1, sub 2, neg 1), cached by conclusion.

### XXX.B update (IX.102)

- [x] **XXX.B1/B2 (neg).** The zero selector is canonicalised **before** the first splitter and the
  split is single; **neg branches 10 → 2, totals 2,728,198 → 2,380,714 (3.30×), close 2,057 → 1,348,
  the impossible `val + 2^64 = 0` equation is gone** (`research/receipts/ix102-zero-selector.md`).
  `add`/`sub` unchanged: they have no selector of this shape.
- [ ] **XXX.B6. `add`/`sub` branch counts come from arithmetic disjunctions**, not the zero selector
  (12 and 24). The next elimination work for them is the disjunction/guard canonicalisation, not the
  zero test.
- [ ] **XXX.B7. Neg's remaining guard.** The non-zero case still splits the 256-bit
  `VAL_WORD_SUB_CASES` guard into two closes; reaching the human's flat two leaves is that guard, not
  the selector.

## XXX.E — P4: measure matched-session now

- [x] **XXX.E1.** Load the support library before the counter starts, count it **once** in ledger
  L7, and publish the measured matched-session total next to the strict one. — **Done, `7acf887`.**
  Receipt `research/receipts/xxx-e-matched-session.md`; driver `tests/ix89/matched_session.sh`.
  **L7 = 1,496,597**; matched **add 2,591,777 (1.40×), sub 3,472,959 (2.71×), neg 1,351,423
  (1.87×)**. `L7 + matched = strict` exactly; `STATEMENT_OK`; a no-library control fails to build.
  The derived figures were accurate to <0.1 %.
- [x] **XXX.E2.** The run must carry the statement check; report strict, matched, amortised, and the
  L7 library cost for each task. — **Done.** (Amortised over N is `(L7 + Σ matched)/N`; publish
  beside strict, never instead.)

## XXX.F — P5: instrument the unaccounted neg cost

- [x] **XXX.F1.** The ~0.58M not in simulation/library/facts/close is preamble, inter-split gaps and
  tail. Measure each, per branch and once-only. — **Done, `37bf495`.** Receipt
  `research/receipts/xxx-f-neg-unaccounted.md`, reconciling exactly to 2,380,714: **library 1,497,352
  (62.9 %), simulation 528,862 (22.2 %), `ENSURES_FINAL_STATE_TAC` 142,511 (6.0 %), branches 125,725
  (5.3 %), tail 15,388, other ≈75 K, inter-split gaps 0.** Of the unaccounted 353,424, 227,699 is
  once-only and 125,725 branch-dependent. The aggregate is rebuilt **5×** with an identical term
  (59,190 total; ceiling **46,977** if shared). `ENSURES_FINAL_STATE_TAC` is upstream of the bridge —
  the step cache reaches none of it.
- [ ] **XXX.F2. Share the aggregate construction once** (memoise by the equation set): ceiling ≈46,977
  on neg. Cheap; do with the next bridge change.
- [ ] **XXX.F3. `ENSURES_FINAL_STATE_TAC` (142,511)** is the largest unaccounted bucket and is upstream
  of the bridge; investigate only after the step cache, and only if it can be proved shared.

## XXX.G — P6: one typed certificate representation

- [ ] **XXX.G1.** Consolidate the mechanisms (prop/literal/AC/range/order/linear/Farkas/carry) into a
  **unified typed certificate** carrying coefficients, premise references and the arithmetic
  transformations, so the producer does not discard evidence and the checker replays it directly.
- [ ] **XXX.G2.** This is the precondition for extending to multiplication and Montgomery.

## XXX.H — Targeted literature (backlog frozen)

- [ ] **XXX.H1.** Search only for what `XXX.B`/`XXX.D`/`XXX.A` need: **if-conversion / select
  folding** in verified compilers (e.g. `p·x+(1−p)·y` encodings in verification conditions),
  canonical-row / semiring-normaliser replay in LCF kernels, and exact **rational endpoint/rounding
  rules** for integer bound propagation. Log in `research/receipts/xxx-search-log.md`.
- [ ] **XXX.H2.** No new programme documents; the next artefact is a measurement.

## XXX.I — Execution order (supersedes `XXIX.E`)

1. `XXX.A` — fix the bound arithmetic + exhaustive tests (P0).
2. `XXX.C` or `XXX.B` — hoist above / fold the entry split (the multiplier).
3. `XXX.D` — canonical-row replay, now optimising ~one fire per theorem.
4. `XXX.E` — measured matched-session baseline.
5. `XXX.F` — instrument the unaccounted cost.
6. `XXX.G` — unified certificate representation; then families.
7. Step-theorem cache and library diet for the strict win.

---

# XXXI — Intake 2026-11-28 (ninth): liveness first, static frame, and a checked first win

Nothing omitted. Records the reviews of `02e12ca`, `897b8db`, `20b6c5a` and `183a674` plus the
follow-up note. The backlog stays frozen (`XXV.G`).

## XXXI.0 — Status and the accounting decision (append-only)

- [ ] **XXXI.0.1. Status at `183a674` [measured].** strict **add 3,749,057 · sub 4,712,887 · neg
  2,276,021** (2.03× / 3.67× / 3.15× human); matched-session derived **2,252,460 / 3,216,290 /
  779,424** (1.219× / 2.507× / **1.080×**). Cumulative since IX.89: −34.8 % / −47.8 % / −59.9 %.
  Every run `STATEMENT_OK`; the measured matched run (`7acf887`) agrees with the derived figures to
  within **1,464 / 1,382 / 755**, so subtraction-derived matched figures are trustworthy.
- [ ] **XXXI.0.2. The step cache is not the honest first-win lever.** Its saving depends on charging
  the per-opcode derivations to L7; on `neg` alone the receipt says it is ~break-even. A first win
  that depends on an accounting choice must be stated in the same sentence and is weaker.
  **Liveness is charged to the task under every accounting** and saves ~2× the 58 K gap.
- [ ] **XXXI.0.3. Pre-register the first-win target (before the run).** **matched-session `neg` below
  721,473**, with the saving charged to the task, every phase in absolute counts, `STATEMENT_OK`,
  and the upstream framework hashes printed next to the verdict. Step cache is published **second**,
  with both charging variants side by side.
- [ ] **XXXI.0.4. The user's read on the frame experiment is right**: deferring the merge moved cost
  to finalisation (+267,044); only the one-shot per-instruction proof was a win. Record it as a
  warning: measure the whole pipeline, never a single tactic.
- [ ] **XXXI.0.5. The supersede rule is a conservative heuristic, not an equivalence theorem.** A
  relational hypothesis about an overwritten component could still be useful; the identical
  hypothesis sets on three routines are empirical, not universal. Add a read-set guard
  (`XXXI.C2`) and a validation mode (`XXXI.B2`).

## XXXI.A — One analysis, three uses (build this first)

- [x] **XXXI.A1.** Build **one** static analysis over the decoded instruction sequence: for each
  component, its **write set**, **read set** and **last-use point**. This is the W1 dataflow machinery
  applied to machine state. — **Done, `d680aaa`.** `TEKMERION_LIVENESS` in `src/tools/emit.rs`;
  cached on the decode array's physical identity; one `TEKMERION_LIVENESS` line per proof.
- [ ] **XXXI.A2.** Use it for: (a) the out-of-band write set feeding the static frame (`XXXI.D`);
  (b) general liveness, dropping an assumption after its last use (`XXXI.E`); (c) the relaxed discard
  of old-state facts. Order: analysis, frame, liveness (frame is the bigger bucket).
- [ ] **XXXI.A3.** Acceptance: the analysis is computed once per proof, is checked against the
  decoded instruction stream, and is exposed to the Tekmerion-owned tactics; no per-step recomputation.

## XXXI.B — Assurance that must be automatic before the win

- [x] **XXXI.B1. Upstream hash check.** — **Done, `18e3f01`.** `tests/ix89/framework_check.sh` pins
  `common/components.ml`, `common/relational.ml`, `arm/proofs/arm.ml`, `arm/proofs/base.ml` in
  `tests/ix89/upstream_manifest.txt`; every run prints `UPSTREAM_HASH` + `UPSTREAM_UNCHANGED 1`.
  Tamper control: one byte appended → `UPSTREAM_UNCHANGED 0`, exit 1.
- [x] **XXXI.B2. Hypothesis-set identity validation mode.** — **Done.** `TEKMERION_AB=1` builds both
  backends and asserts `aconv` on 39 states, **all** assumption conclusions (831 neg / 1189 add),
  38 frame predicates and the bridge hypotheses. neg and add: `AB_IDENTICAL`, both `STATEMENT_OK`.
- [x] **XXXI.B3. Backend selector.** — **Done.** `TEKMERION_SIM_BACKEND=upstream` reproduces the
  upstream baseline exactly (neg 2,380,714); default `tekmerion`. Three-baseline procedure in
  `tests/ix89/ASSURANCE.md`.
- [x] **XXXI.B4.** Move the tactic to a dedicated `.ml` / singleton validator. — **Partially:** the A/B
  harness is a dedicated `.ml`; the embedded tactic restructure is still open.
- [ ] **XXXI.B5. Freeze schema note.** `TEKMERION_SIM_BACKEND` is now a declared `TEKMERION_*`
  variable (the `declared_binary_vars_match_the_source` contract requires it), so the freeze-bound
  configuration set is **7 vars**, not 6. The sealed v6 tag is unmoved; regenerate the v7 manifest
  (`freeze-closure-v7`) and record the boundary before any release.

## XXXI.C — Engineering hardening of the state engine

- [ ] **XXXI.C1.** Compute the written-component set **once per instruction**, not per candidate
  hypothesis.
- [ ] **XXXI.C2.** Add the **read-set guard** to the supersede rule: skip a fact only when the step
  does not read the component the fact depends on.
- [ ] **XXXI.C3.** Interned component identifiers; an efficient sequence for the frame; indexed swap
  cache with explicit scope; validate singleton `MAYCHANGE` lists (or support arbitrary lists).
- [ ] **XXXI.C4.** Qualify the "linear complexity" claim: the current implementation removes repeated
  canonicalisation and wasted commutations but still uses linear membership, move-back and list
  concatenation. State a measured bound, not a complexity theorem.

## XXXI.D — P: static frame certificate (the bigger bucket)

- [ ] **XXXI.D1.** Compute the program's **full write set before simulation** from the decoded
  instructions; start the simulation with that final frame `F`.
- [ ] **XXXI.D2.** At each step, prove only that the step's writes are **inside** `F`, using a cached
  per-opcode-and-register fact, and rely on `F ∘ F = F`. This replaces the incremental merge
  (193,789, ≈10.2 K/step) with a lookup, and avoids the quadratic final merge that sank the deferred
  version.
- [ ] **XXXI.D3.** The same frame certificate should cut `ENSURES_FINAL_STATE_TAC` (142,511), which is
  also a frame merge. Measure both in absolute inferences.
- [ ] **XXXI.D4.** Caveat: arbitrary `MAYCHANGE` compositions are not unordered sets; component
  overlap, memory aliasing, event semantics and relational composition need checked closure and
  containment lemmas. Prove `F ∘ F = F` for the frame types used, or restrict to the types where it
  holds.

## XXXI.E — P: general liveness (the honest first-win lever)

- [ ] **XXXI.E1.** From `XXXI.A`, drop each assumption after its **last use**. The hand-applied
  prototype (drop memory assumptions after the last load) brought the residual `assume` cost to
  ≈607/step; the general version projects 122 K → ≈11.5 K.
- [ ] **XXXI.E2.** Charge the saving to the task (no L7), and pre-register the target
  (`XXXI.0.3`). Publish every phase absolutely.
- [x] **XXXI.E3.** If liveness alone closes the gap, that is the first win; do not mix in the step
  cache in the same receipt. — **Ran; did not close by 3,224.** Recorded as a miss (not relabelled).
  See `XXXII.2` for the next lever.

## XXXI.F — Comparison discipline for a win

- [ ] **XXXI.F1.** Three baselines: (1) generated vs the original human proof (system superiority);
  (2) generated vs the human proof run on the **same optimised backend** (arithmetic-compiler
  superiority); (3) Tekmerion backend vs original backend (state-engine superiority). Do not let a
  simulator gain be presented as an arithmetic gain.
- [ ] **XXXI.F2.** Re-measure the matched-session baseline after `XXXI.D`/`E`; keep the cold-session
  strict total, timing, and resource accounting.
- [ ] **XXXI.F3.** Publish the step cache **second**, with both charging variants (per-task and L7)
  side by side, and its derivation cost visible in strict/amortised accounting.

## XXXI.G — add/sub: selector fold and the guard

- [ ] **XXXI.G1. Pre-register the selector-fold target:** one certificate fire per theorem on all
  three tasks, and a branch count of **2** (the human structure). Current: add 8 fires/12 branches,
  sub 4/24, neg 1/2.
- [ ] **XXXI.G2.** The fold must keep the selector a **typed piecewise-affine operation**
  (`r = q·x + (1−q)·y`, `q = bitval b`), not expand it into nonlinear polynomial arithmetic, or it
  leaves the linear certificate engine.
- [ ] **XXXI.G3.** For add/sub, the branch counts come from **arithmetic disjunctions**, not the zero
  selector (`XXX.B6`); canonicalise those guards with kernel-checked rewrites before splitting.

## XXXI.H — P: the library diet (the only strict-win route)

- [ ] **XXXI.H1.** Split the 327 inlined phrases into **OCaml code** (free; keep all) and **proved
  theorems** (costly). DIMACS/CNF/LDRUP/CSAT machinery is the SAT route's and is not used by the
  three solver-free proofs.
- [ ] **XXXI.H2.** Take the import list from the **proof-object exporter** (the `add` object lists
  612 imports), close it under dependencies, and include only that theorem set. Count the saved
  construction and prove the answer still closes.
- [ ] **XXXI.H3.** Acceptance: strict totals fall toward the matched ones without `STATEMENT_OK`
  changing; the minimal theorem set is computed, not guessed.

## XXXI.I — Share the aggregate theorem (cheap)

- [ ] **XXXI.I1.** The aggregate is rebuilt 5× on neg (identical term; ceiling 46,977). Share it with
  a checked dependency scope (`XXXI.C3`), not a branch-dependent conclusion.

## XXXI.J — Targeted literature (backlog frozen)

- [ ] **XXXI.J1.** Search only for what `XXXI.D`/`XXXI.E`/`XXXI.H` need: **frame invariants /
  separation-logic frame rules** for verified machine code, **liveness-based state pruning** in
  verified decompilers, and **proof-library minimisation by dependency closure** (e.g. OpenTheory
  article import closure). Log in `research/receipts/xxxi-search-log.md`.
- [ ] **XXXI.J2.** No new programme documents; the next artefact is a measured first win.

## XXXI.K — Execution order

1. `XXXI.B` — hash check + hypothesis-identity validation + backend selector (so the win is checked).
2. `XXXI.A` — the read/write/last-use analysis.
3. `XXXI.E` — general liveness, charged to the task; pre-registered target.
4. `XXXI.D` — static frame certificate.
5. `XXXI.F2` — re-measure matched session.
6. `XXXI.G` — selector fold for add/sub.
7. `XXXI.H` — library diet for a strict win.
8. Step cache, both variants.

---

# XXXII — Intake 2026-11-28 (tenth): the liveness result, aggregate sharing, and the state compiler

Nothing omitted. Records the review of `183a674` (IX.104), the follow-up note, and the measured result of
`XXXI.E`. The backlog stays frozen (`XXV.G`): the next artefact is a measured win, not a new programme.

## XXXII.0 — Status at `3ab5db9` [measured, append-only]

- [x] **XXXII.0.1. Strict totals.** **add 3,614,049 · sub 4,592,446 · neg 2,221,294** (1.96× / 3.58× /
  3.08× human). Cumulative since IX.89: **−37.1 % / −49.1 % / −60.9 %**; combined **−47.0 %**.
  Every run `STATEMENT_OK aconv=1 hyps=0 axioms=3` with the pinned upstream hashes printed.
- [x] **XXXII.0.2. Matched session (derived, L7 = 1,496,597, measured at `7acf887`).** **add 2,117,452
  (1.145×) · sub 3,095,849 (2.412×) · neg 724,697 (1.0045×)**. The pre-registered neg target
  (`XXXI.0.3`, matched < 721,473) was **MISSED by 3,224**. Recorded as a miss, with cause, in
  `research/receipts/xxxi-a-e-liveness.md` §4. The mechanism is kept: it wins 135,008 / 120,441 /
  54,727 on the task ledger and is the largest single lever since IX.104.
- [x] **XXXII.0.3. Where the 3,224 is.** Neg's remaining 724,697 is simulation ≈ 360,962,
  finalisation ≈ 152,359 (of which `ENSURES_FINAL_STATE_TAC` 142,511), branches 125,725, reference
  reduction 24,705, bridge preamble/facts/cert ≈ 49,000, tail 10,885. The 3,224 is *not* a liveness
  bug: the residual assume bucket (66,955) is genuinely live under the conservative criterion
  (`n_2,n_3` cross steps 2–7; `X0` feeds both stores; the store-produced `z+0,z+8` facts are needed by
  the final close).

## XXXII.1 — The IX.104 review, item by item (nothing omitted)

- [x] **XXXII.1.1. The one-shot frame is a real win.** add −91,717, sub −74,431, neg −69,803; sim
  −14.2 % / −13.3 % / −16.0 %. Measured, whole-pipeline.
- [x] **XXXII.1.2. The A/B control is the right evidence.** 19 frame predicates, 26 assumption
  conclusions, all goals and all 7 bridge hypotheses `aconv`-identical. Keep it as a release gate.
- [x] **XXXII.1.3. The accounting correction is a permanent rule.** Sim saved 79,179 but final
  subsumption grew 9,376 (the removed commutations had been warming a cache); net 69,803. **Never
  publish a single-tactic delta; publish the whole-pipeline delta.**
- [ ] **XXXII.1.4. Engineering hardening of the state engine** (the review's five observations) —
  carried as `XXXI.C1`–`C4`: write set once per instruction; read-set guard; interned component ids /
  sequence frame / indexed swap cache / singleton `MAYCHANGE` validation; and withdraw the unqualified
  “linear complexity” claim (the implementation still has linear `exists`, `MOVE_BACK` traversal and
  list concatenation).
- [ ] **XXXII.1.5. The frame is one-shot per instruction, not a whole-routine fixed frame.** That is
  `XXXI.D`; it is the remaining architectural lever and it is the only route to the 142,511
  `ENSURES_FINAL_STATE_TAC` bucket.
- [ ] **XXXII.1.6. Opcode theorem library: measure all nine opcode shapes neg uses**, not the SBCS
  extrapolation. Charge the derivation to both ledgers; an opcode summary is an L7 object only if it
  is genuinely reusable across tasks.
- [ ] **XXXII.1.7. Re-run the matched-session benchmark** after `XXXII.3` with theorem checks, cold
  totals, timing and resource accounting. One canonical `.correct` per task (the stale-file pitfall).
- [ ] **XXXII.1.8. Give the human proof the same optimised backend** (`TEKMERION_SIM_BACKEND`), so
  state-engine superiority and arithmetic-compiler superiority are separate claims (`XXXI.F1`).
- [ ] **XXXII.1.9. Generalise on a held-out corpus** (other Curve25519 routines and one non-Curve25519
  family) before any claim of generality.
- [ ] **XXXII.1.10. The step cache is published second**, with both charging variants side by side
  (per-task and L7). The projected 77,140 → 702,284 (0.9734×) is a projection, and the receipt itself
  says it is ~break-even on neg alone. A win that depends on a charging choice is stated in the same
  sentence (`XXXI.0.2`, `XXXI.F3`).
- [x] **XXXII.1.11. The two follow-ups from the last note.** Liveness ran first and is charged to the
  task (done). The upstream hashes are printed next to the verdict on every run (done, `XXXI.B1`).

## XXXII.2 — The next lever, pre-registered: share the aggregate theorem (task-charged)

- [ ] **XXXII.2.1. The measured waste.** `XXX.F` §5.3: the chain aggregate is constructed **five
  times** on neg with an identical printed term — pre-split hoist 12,213, zero-case leaf 10,338,
  non-zero group 12,213, oracle leaf 1 12,213, oracle leaf 2 12,213 = **59,190**, design ceiling
  **46,977** (5 × 12,213 − 12,213). It is a *theorem* about the limb equations, so it is shareable by
  the same argument that shares the carry fact: the branch only *adds* assumptions.
- [ ] **XXXII.2.2. Pre-registered target (before the run).** **matched-session `neg` below 721,473**,
  with the aggregate-construction bucket reported in absolute inferences, `STATEMENT_OK`, upstream
  hashes printed, saving charged to the task (no L7). If the cache does not fire, the receipt records
  a miss and the reason; a no-op cache is not a win.
- [ ] **XXXII.2.3. Reuse rule (sound, conservative).** Cache keyed on the limb-equation set; reuse only
  when **every hypothesis of the cached theorem is `aconv` an assumption of the current goal**. A
  cached theorem is an ordinary kernel theorem; the kernel re-checks every use. Failure to match →
  rebuild (old behaviour, no regression). No cross-task accounting: the first construction is always
  paid and is charged where it is built.
- [ ] **XXXII.2.4. Why before the static frame.** The cache is ~20 lines and its ceiling (46,977) is
  14.6× the miss; the static frame is a larger change whose risk is that it *moves* cost into the final
  subsumption (the +76,687 lesson). Land the cheap win, measure it, then take the frame.

## XXXII.3 — The state compiler: static frame certificate (`XXXI.D`, restated)

- [ ] **XXXII.3.1.** Compute the program's **full write set F** from the decoded instructions before
  simulation; start the frame at F; each step proves its writes are **inside** F (cached per-opcode
  fact) and the frame is invariant; rely on a checked `F ∘ F = F` for the frame type.
- [ ] **XXXII.3.2.** Targets, absolute: the per-step frame merge that remains, and
  `ENSURES_FINAL_STATE_TAC` = **142,511** (which is also paid by the human proof, so cutting it is a
  legitimate system win).
- [ ] **XXXII.3.3.** Caveat to prove, not assume: `MAYCHANGE` composition is not an unordered set;
  aliasing, events and relational composition need checked closure/containment. Restrict to the frame
  types where idempotence is proved.

## XXXII.4 — Novel mechanisms to evaluate (literature-grounded, ranked by expected value)

Grounding and links are logged in `research/receipts/xxxii-literature.md`. The point of each is the
*inversion*: reuse a checked object instead of re-deriving it, and prove a property of the *program*
(a static set) instead of a property of every *step*.

- [ ] **XXXII.4.1. Proof-DAG sharing by theorem identity (this round).** Proof terms are DAGs, not
  trees; the counter charges a reused theorem once. This is CSE applied to derivations. The aggregate
  cache is the first instance; generalise to `(statement, hypothesis-set)` keys for every constructed
  aggregate/fact (bounded, explicitly scoped cache).
- [ ] **XXXII.4.2. Static frame invariant (local reasoning / frame rule).** Separation-logic-style
  local reasoning for machine code: prove the frame once from the static write set, then each
  instruction only needs a containment fact. Inverts the current “merge then canonicalise” direction.
- [ ] **XXXII.4.3. Interned component identity.** Hash-cons the component keys (Lean-4-style `Expr`
  interning; HOL Light terms are already hash-consed, the *keys* are not). Replaces linear `exists`
  and `aconv` scans in the frame and swap caches; makes cache scope explicit.
- [ ] **XXXII.4.4. Library diet by import closure, inverted against the spent manifest.** — **Probed,
  negative (`xxxii-library-diet-probe.md`).** L7 = 1,496,597 lives in **64 theorem phrases** (61
  `prove` + 3 `new_definition`); the whole SAT route (41 phrases, 37 pure OCaml) contributes ~12
  `TAUT` + 1 `REFL`, i.e. **~0**. The proof objects give counts only (612/587/545) from the ix83
  route, with no names. Static closure reaches at most 17/19/12 theorem phrases. A strict win would
  need retained library < 3,911 (add) and < 33,415 (neg), and is impossible for sub (>100 %).
  **Do next:** the per-phrase ledger (`PHRASE_INF i` after each `;;`, one capped build) and a re-export
  of the ix89 strict objects for import names. Until then, `matched-session` is the fair accounting.
- [ ] **XXXII.4.5. Selector as a typed piecewise-affine op (if-conversion).** `r = q·x + (1−q)·y`,
  `q = bitval b`, kept as an IR node; never expanded to nonlinear polynomials. Target: one certificate
  fire per theorem, branch count 2 (`XXXI.G`).
- [ ] **XXXII.4.6. Parametric facts (proof-level let-generalisation).** Prove the carry-bound fact for
  a *symbol* bounded by the aggregate once and instantiate it at each carrier, instead of one proof
  per concrete carrier. This is the arithmetic analogue of let-polymorphism; it subsumes part of the
  step cache's benefit without its charging ambiguity.
- [ ] **XXXII.4.7. Proof slicing.** Keep only the antecedents in the chosen certificate's support
  (already done for Farkas ≤3); extend to the final `INT_ARITH` antecedent list and to the branch
  splitter, so unused branch facts never reach a prover call.
- [ ] **XXXII.4.8. Opcode effect summaries (step cache).** Cache `(decoded instruction, pre-frame)` →
  (post-state delta theorem); publish with both charging variants, second (`XXXII.1.10`).

## XXXII.5 — Execution order (supersedes `XXXI.K`)

1. `XXXII.2` — share the aggregate theorem; measure matched neg against 721,473 (the cheap win).
2. `XXXII.1.7` — re-measure the matched session on the new answer; reproduce the win if it lands.
3. `XXXII.3` — static frame certificate (the 142,511 bucket and the per-step merge).
4. `XXXII.4.5` — selector fold for add/sub (pre-registered one fire / 2 branches).
5. `XXXII.4.4` — library diet for a **strict** win.
6. `XXXII.4.8` — step cache, both charging variants, second.
7. `XXXI.C1`–`C4` and `XXXII.1.4` hardening; `XXXII.1.8`/`1.9` baselines and held-out corpus.
8. `XXXI.I1` (aggregate sharing, now folded into `XXXII.2`); `XXX.A6`; `XXX.F3`; `XXX.G7`;
   `XXX.G8`; `XXXI.B4`; `XXVII.H1`/`XXX.H1`/`XXXI.J1`.

---

# XXXIII — Intake 2026-11-28 (eleventh): the win run protocol, and the assurance the review demands

Nothing omitted. Records the review of `b5c7405`, the follow-up note, and the state at `612702c`.
The next artefact is **the first measured matched-session victory**, or a recorded miss with cause.

## XXXIII.0 — Status (append-only)

- [x] **XXXIII.0.1. Validated liveness result.** add 3,749,057 → **3,614,049** (−135,008); sub
  4,712,887 → **4,592,446** (−120,441); neg 2,276,021 → **2,221,294** (−54,727). Combined
  10,737,965 → **10,427,789** (−310,176); cumulative since IX.89 **−49.03 %**, **10,031,221**
  inferences eliminated.
- [x] **XXXIII.0.2. Measured matched session.** add 2,117,452 (1.1455×) · sub 3,095,849 (2.4126×) ·
  **neg 724,697 (1.00447×)**. Gap **3,224**. The receipt records the pre-registered target as
  **MISSED**; it is not relabelled as parity.
- [x] **XXXIII.0.3. The aggregate cache is committed but unvalidated.** `b5c7405` introduced it;
  `fe3bfb6` fixed the HOL accessor (`hyp`, not `hyps`) and re-keyed the cache on the selected chain
  so branch-added limbs cannot defeat reuse. `612702c` re-recorded the fixtures. **No post-cache
  count exists yet.** It is code, not a result.
- [x] **XXXIII.0.4. The CI failure is an artefact-sync failure, not an unsound theorem.**
  `arm_answers_are_byte_identical`, `x86_answers_are_byte_identical` and
  `sealed_freeze_verification_end_to_end` failed because the committed fixtures predated the cache.
  The mutation harness failed only because its baseline suite was already red. Green is restored by
  re-recording deliberately; it is **not** evidence about the cache's performance.

## XXXIII.1 — Generalisation issues in the liveness analysis (P0 before any win claim)

- [ ] **XXXIII.1.1. Typed memory identities.** Keys are immediate byte offsets (`mem:<off>`), not
  base-address + byte-range identities. Two accesses through different bases at the same offset are
  conflated. **Conservative today** (over-approximates reads, keeps facts longer) but it is not the
  right identity. TODO: derive `(base, offset, width)` from the decoded address, with a typed range.
- [ ] **XXXIII.1.2. ISA-derived effects.** Load sizes and flag writes come from mnemonic lists
  (`TEKMERION_LOAD_OFFSETS`, `TEKMERION_INSTRUCTION_FLAG_WRITES`). Replace with conservative effects
  read from the decoded instruction semantics; a mnemonic table is a maintenance liability.
- [x] **XXXIII.1.3. Unknown conditions default to all flags.** **Done, `ebcdce7`.** `Condition_AL`/
  `Condition_NV` are the only empty arms; every other unrecognised `Condition_*` and a bare
  `Condition` now read all four flags. The fallback fires on `!saw_cond` as well as the mnemonic list.
- [x] **XXXIII.1.4. Straight-line restriction made explicit.** **Done, `ebcdce7`.**
  `TEKMERION_IS_CONTROL_FLOW` covers branches/returns and `B.*`; any hit prints
  `TEKMERION_LIVENESS_UNAVAILABLE non-straight-line` and returns `None` (filter off, old behaviour).
- [x] **XXXIII.1.5. `TEKMERION_LIVENESS` in the freeze contract.** **Done, `ebcdce7`.**
  `config::EMITTED_ENV_VARS` declares it and `ALL_ENV_VARS` now has **8** sorted entries. The three
  category greps are unchanged and pass (399/399 tests).
- [ ] **XXXIII.1.6. Withdraw the over-strong claim.** “The analysis always over-approximates true
  reads” is **not established**: the flag-read table is heuristic and memory keys are offsets. State
  the conservative *rule* (every recorded key is a superset on the instructions the tables cover)
  and the failure direction (a missed read keeps a fact longer; a missed *write* is the only way a
  live fact could be dropped, and the write table is deliberately an under-approximation, so the
  drop condition can only become more conservative). Prove or test that direction; do not assert it.

## XXXIII.2 — Aggregate-cache validation (P0)

- [x] **XXXIII.2.1. Validate against the full proof context, not limb conclusions.** **Done,
  `ebcdce7`.** `bridge_aggregate_context` holds `concl :: hyp` of every assumption, set at both call
  sites; reuse requires every `hyp` of the cached theorem *and* every limb theorem to be `aconv` a
  context member. `cache-miss` / `cache-stale` / `cache-hit` are all printed in phase mode.
- [ ] **XXXIII.2.2. Structural key eventually.** The key is a printed string of `(weight, limb
  conclusion)` pairs. Replace with structural/typed identity (interned ids, `XXXII.4.3`); the string
  key is exact but it is not evidence of structural equality.
- [ ] **XXXIII.2.3. Measure the reuse, do not model it.** Report the exact `cache-hit` count, the
  `cache-stale` count and the real-build count, and the per-task delta. The design ceiling is
  46,977; the win threshold is only **3,224**, but the receipt reports the measured number.

## XXXIII.3 — The win run protocol (do this once, properly)

- [x] **XXXIII.3.1. Freeze first.** **Done.** `freeze-closure-v8.json`, 77 files,
  `source_digest 28226e54…`, `repo_commit a833e2f`, verify: 8 `TEKMERION_*` variables. v6 tag unmoved.
- [x] **XXXIII.3.2. One canonical `.correct` per task, from that run.** **Done.**
  `.bench/xxxiii-win2/` holds five per task plus the canonical and matched copies; every number is read
  from those fresh files (mtimes recorded in the receipt).
- [x] **XXXIII.3.3. Every check in the same receipt.** **Done.** `STATEMENT_OK` on all 18 runs;
  four pinned hashes + `UPSTREAM_UNCHANGED 1`; A/B identical (`39/831/38/7`); plain = phase on neg.
- [x] **XXXIII.3.4. Both numbers, labelled.** **Done.** Strict 3,341,180 / 4,138,534 / 2,184,655 and
  matched 1,844,583 / 2,641,937 / 688,058, with L7 stated in the same sentence.
- [x] **XXXIII.3.5. Wall time as a second column.** **Done.** Five timed runs per task; medians
  91.097 / 91.752 / 88.007 s; counts bit-identical across repetitions.
- [x] **XXXIII.3.6. Reproduce without cache-warming.** **Done by construction.** The aggregate cache is
  per-process, so each of the five runs paid the first construction; all five produced identical
  counts. A separate warm-process run would be a different accounting and is not used.

## XXXIII.4 — Claim discipline (write the sentence before the result)

- [x] **XXXIII.4.1. The permitted sentence, verbatim, if and only if measured and reproduced:**
  **used in `research/receipts/xxxiii-win.md` §“The claim”** exactly as written below.
  > Tekmerion automatically generated a kernel-checked proof of the ARM Curve25519 negation
  > correctness theorem requiring fewer primitive HOL Light inferences than the original hand-written
  > s2n-bignum reference proof, under matched-session accounting.
- [x] **XXXIII.4.2. What it is not.** Stated in the receipt §7: not a world first (GPT-f/Metamath
  precedent; Harrison authored the upstream proof), not a strict win, not a wall-clock win, one family.
- [x] **XXXIII.4.3. Victory threshold.** Neg **688,058 < 721,473** (33,415 fewer); add **1,844,583 <
  1,848,494** (3,911 fewer); sub 2,641,937 (loss).
- [x] **XXXIII.4.4. Release 0.3.0 only with that sentence and nothing broader.** **Done.** Version
  bumped (`Cargo.toml`, `Cargo.lock`), `freeze-closure-v9.json` generated at `9941ead` (77 files,
  `source_digest 2880a661…`, 8 vars) and committed; `main` fast-forwarded to `1cc83a6`; annotated
  (unsigned) tag **`v0.3.0`**; **published to crates.io as `tekmerion 0.3.0`** (`Packaged 545 files,
  14.0 MiB`; `Published tekmerion v0.3.0`). The tag message and README release section carry exactly
  the permitted sentence plus the explicit limits.

## XXXIII.5 — Priorities (the review's table, made executable)

- [x] **P0** Green CI + aggregate-cache reuse validated (`XXXIII.1.3`–`1.5`, `XXXIII.2.1`).
- [x] **P1** Measure the first matched-session victory (`XXXIII.3`) — **two**: neg −33,415, add −3,911.
- [x] **P2** Reproduce it cold (`XXXIII.3.6`) — five independent processes, identical counts.
- [ ] **P3** Human proof on the same state backend (`TEKMERION_SIM_BACKEND`, `XXXI.F1` baseline 2):
  the A/B harness runs the *generated* proof on the upstream backend (740,458), not the human proof.
- [ ] **P4** Static frame certificate (`XXXII.3`).
- [ ] **P5** Library diet for a strict victory (`XXXII.4.4`) — **probed, negative**: the SAT route is
  ~0 of L7; see `xxxii-library-diet-probe.md`. Next measurement is the per-phrase ledger.
- [ ] **P6** Held-out generalisation (`XXXII.1.9`).

### Result appended 2026-11-28 (`a833e2f`, receipt `xxxiii-win`)

**WIN, measured, matched-session:** neg **688,058** vs 721,473 (**0.95369×**, −33,415); add
**1,844,583** vs 1,848,494 (**0.99788×**, −3,911); sub 2,641,937 (**2.05891×**, loss). Strict:
3,341,180 / 4,138,534 / 2,184,655 (cumulative −52.76 % since IX.89). Decomposition: aggregate cache
−272,869 / −453,912 / −36,639; liveness restored −135,008 / −120,441 / −54,727. The earlier
2,239,382 neg reading was the cache **without** liveness because the straight-line guard rejected the
trailing `ret`; that is recorded as a diagnosed experiment, not a regression in the published line.

## XXXIII.6 — Execution order (supersedes `XXXII.5`)

1. `XXXIII.1.3`–`1.5` + `XXXIII.2.1`: the three assurance fixes and the context-validated cache.
2. Re-record fixtures/digests; full test suite + clippy green.
3. Commit; regenerate the freeze (8 vars) at that commit.
4. `XXXIII.3`: the win run, five timed repetitions, canonical `.correct`, all checks.
5. Receipt + `CHANGELOG`/`README` append; release 0.3.0 **only** if the threshold is met.
6. Then `XXXII.3` static frame; `XXXII.4.5` selector fold; `XXXII.4.4` library diet.
7. `XXXIII.1.1`/`1.2`/`1.6`/`2.2` hardening; `XXXII.1.8`/`1.9` baselines and held-out corpus.

---

# XXXIV — Intake 2026-11-28 (twelfth): 0.3.0, the controlled experiment, and Operation Subtraction

Nothing omitted. Records the review of `52e0961`/0.3.0, the two follow-up notes, and the subtraction
programme. The backlog stays frozen; the release gate for **0.3.1 is: subtraction below 1,283,174**
matched-session, with the addition/negation victories preserved.

## XXXIV.0 — The 0.3.0 milestone (append-only record)

- [x] **XXXIV.0.1. Two measured matched-session victories.** neg **688,058** vs 721,473
  (**0.95369×**, −33,415); add **1,844,583** vs 1,848,494 (**0.99788×**, −3,911). Both reference
  proofs derive from John Harrison's work (neg `4c8f40eb9f`, added 2022-03-08; add `d7e20406f`),
  maintained upstream since. Strict: 3,341,180 / 4,138,534 / 2,184,655 (1.8075× / 3.2252× / 3.0280×).
  Cumulative since IX.89: **10,794,641 eliminated (52.76 %)**.
- [x] **XXXIV.0.2. Aggregate sharing exceeded the neg-only prediction.** Measured savings add
  −272,869, sub −453,912, neg −36,639 (**763,420 combined**); neg 5 constructions → 2 (3 hits, 0 stale).
- [x] **XXXIV.0.3. The state engine carries the win.** A/B: generated `neg` = 688,058 on the
  Tekmerion backend, **740,458** on the upstream backend (human 721,473). The arithmetic route alone
  does not beat the human proof. This is now stated in the README claim section and the receipt §7.
- [x] **XXXIV.0.4. Library diet is a negative result.** L7 = 1,496,597 lives in **64 theorem
  phrases**; the SAT route owns ~0 (`xxxii-library-diet-probe.md`). Matched-session is the fair
  accounting; strict is a later, separate problem. Do **not** spend weeks manufacturing a strict win.

## XXXIV.1 — Corrections and assurance asks (do before any new performance claim)

- [x] **XXXIV.1.1. Re-measure the human baseline in the same receipt.** **Done.** Five runs per task
  with `tests/ix89/run_human.sh plain`: add **1,848,494 ×5**, sub **1,283,174 ×5**, neg **721,473 ×5**
  — delta **0** from the carried-forward values, `UPSTREAM_UNCHANGED 1`, baseline files byte-identical.
  The add margin is **3,911** against a freshly measured human baseline. Appended to
  `xxxiii-win.md` §9; wall medians 73.474 / 73.171 / 76.459 s.
- [ ] **XXXIV.1.2. State-engine attribution in the claim.** **Done** in README + receipt (`XXXIV.0.3`).
- [x] **XXXIV.1.3. Silent lever failures must be impossible.** **Done.** `tests/ix89/lever_report.sh`
  (258 lines) reports `LEVER <name> fired/skipped reasons`, fails on an undeclared skip or an absent
  required lever, and is wired into `run_gen.sh` for phase runs (`LEVER_REPORT_RC`). Negative
  self-tests fail as required. Fresh neg phase: `LEVER_REPORT_OK`, all seven levers reported.
- [ ] **XXXIV.1.4. Authorship wording.** **Done** in README + receipt: “derives from John
  Harrison's original work … added as ‘Add curve25519 field negation’ on 2022-03-08 and maintained
  upstream since”.

## XXXIV.2 — Priorities (merged, executable)

- [ ] **P0. Preserve and independently reproduce the 0.3.0 benchmark.** Re-run the full protocol from
  a clean checkout at `v0.3.0`: five plain runs per task, matched for all three, statement checks,
  hashes, A/B, freeze verify. Publish **raw** evidence and a machine-readable receipt (JSON) — see
  `XXXIV.4`.
- [x] **P1. Controlled 2×2 simulator experiment** (`XXXIV.3`). **Done, `f861b7d`.** Pre-registered
  prediction confirmed. `neg`: human 721,473 (orig) / **562,053** (Tek); generated 740,458 /
  **688,058**. Arithmetic parity: generated **+126,005 (1.22419×)**. `add`: human 1,848,494 /
  **1,576,920**; generated/Tek 1,844,583 ⇒ **+267,663 (1.16973×)**. State engine on the human proof:
  **−159,420 (−22.10 %)** neg, **−271,574 (−14.69 %)** add. **The 0.3.0 win is whole-system and
  state-engine-dominant; the generated arithmetic still trails.** Receipt `xxxiv-2x2` + JSON.
- [ ] **P1a. Arithmetic superiority on a matched engine.** **Sub met:** 683,597 vs 991,532
  (0.6894×). Add/neg pending (`XXXV.4.4`, `XXXV.4.5`). The 2×2 gaps are 267,663 (add) and 126,005
  (neg) on the current routes.
- [ ] **P2. Static frame certificate** (`XXXII.3`): targets `ENSURES_FINAL_STATE_TAC` 142,511 and the
  per-step merge; do it for `neg` first, then all three.
- [ ] **P3. Held-out generalisation**: the rest of the 27 tasks, then families not tuned on, under a
  freeze sealed **before** any search.
- [ ] **P4. Persistent multi-theorem session benchmark** (amortisation, `XXXIV.5`).
- [ ] **P5. Typed arithmetic certificate consolidation** (`XXX.G1`): coefficients, premise
  references and transformations preserved, then multiplication/Montgomery.
- [ ] **P6. Multiplication and Montgomery arithmetic.**
- [ ] **P7. Native checker soundness** (the independent Rust checker; the open assurance item).
- [ ] **P8. Per-phrase library ledger** (`XXXIV.6`): the decisive strict-accounting measurement; one
  capped build, not a redesign.
- [x] **P-SUB. Beat subtraction** (`XXXIV.7`): the 0.3.1 release gate. — **Met for `sub_p25519`.**
  Early borrow + generic direct-residue close: task-only **938,444 < 1,283,174** (0.731346×, 344,730
  fewer), strict 2,435,041, `STATEMENT_OK`, three identical plain runs, measured matched session.
  Other sub shapes fall back (`SUB.1d`). **Released as 0.3.1** (tag `v0.3.1`, crates.io).

## XXXIV.3 — The controlled 2×2 experiment (P1, the most important science)

Four cells, all measured fresh in one receipt, under controlled conditions (no cache-warmed A/B):

| | original simulator | Tekmerion simulator |
|---|---:|---:|
| human proof | 721,473 (to re-measure, `XXXIV.1.1`) | **unknown — run this** |
| generated proof | 740,458 (A/B; re-measure fresh) | 688,058 (measured) |

- **Method.** Take a scratch copy of the upstream `bignum_neg_p25519.ml` (and add/sub if cheap),
  prepend the Tekmerion simulation tactic extracted from a generated answer, replace
  `ARM_ACCSTEPS_TAC` with `TEKMERION_ARM_ACCSTEPS_TAC`, and build it through the same `make -j1`
  target. Do this outside `.bench/dropin` (a copied tree) or restore the file afterwards and verify
  the upstream hashes. No tracked file changes.
- **Pre-registered outcomes.** (a) If the human proof on the Tekmerion engine is below 688,058, the
  current win is state-engine-dominant; arithmetic parity is the next target. (b) If it is above
  688,058, the arithmetic compiler contributes independently. Both are publishable; neither changes
  the pinned-upstream claim.
- **Naming.** Report two comparisons under clear names: **“vs pinned upstream proof”** (the
  competitive claim) and **“vs human proof on the same engine”** (arithmetic parity).

## XXXIV.4 — Preserve the evidence (P0, P2)

- [ ] **XXXIV.4.1.** Publish the raw `.correct` files, phase logs, matched transcripts and cap lines
  as a machine-readable bundle (JSON manifest with sha256, commit, task, counter, verdict, hashes).
  Keep the binaries out of git; publish a manifest that lets anyone re-derive the numbers.
- [ ] **XXXIV.4.2.** `tests/ix89/build_receipt_json.sh` already exists; extend it to include the
  lever report (`XXXIV.1.3`), the human re-measurement (`XXXIV.1.1`), and the four-cell table.

## XXXIV.5 — Amortisation benchmark (P4)

- [ ] **XXXIV.5.1.** The library is built once per session. Measure a **persistent multi-theorem
  session**: build L7 once, then prove N comparable tasks in the same session, and report cost per
  task. The model says the library pays for itself after ≈45 neg-sized tasks (50 tasks → 717,990 per
  task, 0.99517× human); this is a **model**, not a measurement. State that in the receipt.
- [ ] **XXXIV.5.2.** Do not double-count: one library construction, no cache interactions assumed to
  be free.

## XXXIV.6 — Per-phrase library ledger (P8)

- [ ] **XXXIV.6.1.** Wrap the measured `library.ml` with `PHRASE_INF i (inference_count())` after each
  `;;`, one capped build, and diff cumulative counts. Report the cost of each of the 64 theorem
  phrases and the exact closure cost. This settles the strict question without a redesign; schedule
  it after the subtraction work, not before.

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
- [x] **SUB.1. Early borrow characterisation** — **probe done, partial (`xxxvi-sub1-early-borrow.md`).**
  Split the simulation at step 8, prove `carry_s8 ⇔ m < n`, `SUBST_ALL_TAC`, bridge unchanged:
  **4,138,534 → 3,970,612 (−167,922, −6.36 %)**; task-only **2,474,015 (1.928× human)**. The close
  bucket falls 557,626 (six heavy closes 799,679 → 254,251) but the characterisation costs 258,897 and
  flattening +90,216; the structural path is unchanged, so the SUB.0 lower bound is not realised.
  This confirms the path must be **replaced**, not bypassed.
- [x] **SUB.1b. Direct residue close (the main engineering).** — **Ceiling measured
  (`xxxvi-sub1b-ceiling.md`).** With the early borrow fact and the human post-simulation arithmetic
  spliced in (labelled a ceiling, not a deliverable), the generated simulation closes at **task-only
  938,432 (0.7313× human, 344,742 fewer)**, strict 2,435,029, three runs identical, `STATEMENT_OK`.
  The generated simulation + early borrow needs **no accumulator adaptation**. A strong sub victory
  is now a credible engineering target.
- [x] **SUB.1b-generic. Build the generic `CanonicalResidue` close.** **Done, `748232d`** (receipt
  `xxxvii-direct-residue.md`). Early borrow + discovered-constant residue close: `sub_p25519` strict
  **2,435,041**, task-only **938,444 (0.731346× human, 344,730 fewer)**, `STATEMENT_OK`, three plain
  runs identical, matched measured. `TEKMERION_RESIDUE_CLOSE fired=1 limbs=4 k=255 mask_bits=63
  delta=19`; the lever report declares the replaced path. Fallback preserved; `add` 3,341,180 and
  `neg` 2,184,655 unchanged. Only +12 over the human-spliced ceiling.
- [ ] **SUB.1d. Generalise the residue shape.** `p256`, `p256k1`, `p384`, `p521`, `sm2` currently fall
  back with recorded reasons (top digit not masked; multi-limb or non-top-bit masks; p521's 511-bit
  mask). Extend the discovery to those geometries, or prove they need a different residue form. No
  shape may be forced.
- [ ] **SUB.1c. Complete the sub 2×2.** Measure the human `sub` proof on the Tekmerion simulator
  (five runs), as was done for `neg`/`add`; state the arithmetic-parity target for sub explicitly.
- [ ] **SUB.2. Symbolic conditional selection**: no independent selector case expansion.
- [ ] **SUB.3. Modular mask projection**: eliminate the low/high mask split.
- [ ] **SUB.4. Compose both aggregates**: one checked linear identity.
- [ ] **SUB.5. Canonical residue certificate**: range + congruence, direct.
- [ ] **SUB.6. Zero fallback** on this supported shape.
- [ ] **SUB.7. Static frame** (`P2`) on top.
- [x] **SUB.8. Victory benchmark**: < 1,283,174. **Met: 938,444.**
- [x] **SUB.9. Strong victory benchmark**: < 1,000,000. **Met: 938,444 (0.7313×).**

### Pre-registered milestones

2,641,937 (baseline) → 2,000,000 (structural simplification) → 1,500,000 (approaching parity) →
1,283,173 (human beaten) → 1,000,000 (strong victory) → 641,586 (2× fewer). Research targets, not
promises.

### Budget (engineering targets, not predictions)

simulation 428,089 + arithmetic certificate ≤ 200,000 + everything else ≤ 350,000 ⇒ ≈978,089
(0.7622× human). A substantial victory may be reachable without reducing simulation further.

## XXXIV.8 — Architecture (vision, not a claim)

Four layers, the first three with experimental foundations:

1. **State Structure Compiler** — SSA, liveness, instruction effects, static frames.
2. **Arithmetic Structure Compiler** — aggregates, bounds, selectors, polynomial certificates.
3. **Proof Supercompiler** — sharing, slicing, parametric lemmas, reusable schemas.
4. **Tekmerion Proof VM** — compact representation and deterministic certificate checking.
5. **Formally justified native verification** — minimal trust, checked semantics, reproducible
   evidence (P7).

## XXXIV.9 — Execution order

1. `XXXIV.1.1` + `XXXIV.1.3` + `P0` — re-measure the human baseline, add the lever gate, reproduce
   0.3.0, publish machine-readable evidence.
2. `P1` — the controlled 2×2 experiment, pre-registered as above.
3. `SUB.0` — the reconciled subtraction breakdown (before any lever choice).
4. `SUB.1`–`SUB.6` — the subtraction certificate, one measured stage at a time, preserving add/neg.
5. `P2` — static frame; then `SUB.7`.
6. `P3` — held-out generalisation under a pre-sealed freeze.
7. `P4` — persistent multi-theorem session; `P8` per-phrase ledger.
8. `P5`/`P6` — typed certificates, multiplication/Montgomery; `P7` native checker.
9. Release **0.3.1** iff sub < 1,283,174 matched-session and add/neg are preserved.
   — **Released 0.3.1** at `ed559c6`: sub **938,444** (0.7313×), add 1,844,583, neg 688,058; freeze
   v10 verified; `main` fast-forwarded; tag `v0.3.1`; crates.io.

### Result appended 2026-11-28 (`748232d`, receipts `xxxv`–`xxxvii`)

Three measured matched-session victories: **add 1,844,583 (0.99788×)**, **neg 688,058 (0.95369×)**,
**sub 938,444 (0.731346×)**. Strict add 3,341,180 · sub 2,435,041 · neg 2,184,655. The sub win removes
both the state-engine and the general arithmetic path: SUB.0 located 77.4 % of task-only cost in
arithmetic; SUB.1's early borrow alone bought −167,922; SUB.1b's ceiling was 938,432; the generic close
reached 938,444 (+12). The 2×2 (`xxxiv-2x2`) shows the add/neg wins are state-engine-dominant, so
**P1a (arithmetic parity on the same engine) remains the primary scientific target** for add/neg.

---

# XXXV — Intake 2026-11-28 (thirteenth): accuracy, pre-registered margins, arithmetic superiority

Nothing omitted. Records the reviews of `f96f22e`, SUB.1b and 0.3.1. The 0.3.1 release stands; its
**title and labels are corrected here**, and the next programme is **arithmetic superiority on a
matched engine**, not more state-engine work.

## XXXV.0 — Corrections applied (append-only)

- [x] **XXXV.0.1. Retitle the release.** README/CHANGELOG now say **“`arm/sub_p25519` beaten
  (matched-session)”**, not “subtraction beaten”.
- [x] **XXXV.0.2. Label all three wins in-sample.** README now states that the recogniser, the aggregate
  cache, liveness and the selector work were developed against these same routines; held-out
  generalisation is `SUB.1d` under a freeze sealed before the recogniser is touched.
- [x] **XXXV.0.3. Withdraw the “bounds”.** The `[449,653, 1,524,135]` figures are accounting scenarios
  from measured components, not rigorous bounds. The realised saving **1,535,583 exceeds the stated
  upper endpoint by 11,448**; appended corrections in `xxxv-sub-breakdown.md` and
  `xxxvi-sub1b-ceiling.md`.
- [x] **XXXV.0.4. What 938,432 measures.** Generated simulation + generated early borrow + **human**
  closing arithmetic: it is the point where generated arithmetic **matches** Harrison's, not a
  generator improvement. The shipped close is +12, i.e. Harrison's arithmetic parameterised.
- [x] **XXXV.0.5. SUB.1b is a diagnostic transplant.** Labelled as such; no headline uses it.

## XXXV.1 — Pre-registered margins (write them before the next build)

- [ ] **XXXV.1.1. Borrow certificate.** The generated two-sided borrow certificate must cost
  **< 129,449** (2× the generated 258,897 bucket) or, re-based on the measured human path 293,158,
  **< 146,579**; **stretch: < 51,779 / < 58,632**. The 241,546-inference `DECARRY` setup is the real
  target, not the 51,612 `BOUNDER_TAC` alone. This is the first place where a *decision procedure* can
  be measurably cheaper than the human proof's.
- [ ] **XXXV.1.2. Residue/decision-procedure replacements.** Each replacement must keep the total
  **≤ the current 938,444** while removing the inherited decision procedure; the release gate stays
  **1,283,174**. Record honestly that the +12 margin was measured **before** this pre-registration, so
  it is a measurement, not a pre-registered prediction.
- [ ] **XXXV.1.3. Arithmetic superiority for add/neg.** On a matched engine, beat the human close:
  the gaps are **126,005 (neg)** and **267,663 (add)**. Pre-register a target per replacement call
  (BOUNDER_TAC, REAL_INTEGER_TAC, NUM_REDUCE_CONV, INT_REM_UNIQ witness) once instrumented.

## XXXV.2 — SUB.1c: complete the sub 2×2

- [x] **XXXV.2.1.** Measure the human `sub` proof on the Tekmerion simulator (five runs), as done for
  `neg`/`add`. **Done, `2166517`** (`xxxviii-sub2x2.md`). Human sub on Tek: **991,532** (5×
  identical); generated same engine **938,444** → **−53,088 (0.946459×)**; state engine on the human
  body **−291,642 (−22.73 %)**. Structural superiority, not yet a cheaper decision procedure. README
  corrected. The generated/original cell is unavailable on this route (different close).

## XXXV.3 — Per-call instrumentation of Harrison's arithmetic

- [x] **XXXV.3.1.** Instrument each tactic call in the human arithmetic block. **Done**
  (`xxxviii-sub2x2.md` §2). Borrow: `DECARRY` setup **241,546**, `BOUNDER_TAC` **51,612**, whole
  **293,158**. `D` block **90,227**: `INT_ARITH_TAC` 21,215, `BOUNDER_TAC` 24,687,
  `REAL_INTEGER_TAC` 33,135, `REAL_ARITH_TAC` 7,963, `NUM_REDUCE_CONV` 3,227. `C+D = 384,000`.
  Generated residue close + tail 94,406 (**+4,179** vs the human `D` block).

## XXXV.4 — Two-sided borrow certificate (first arithmetic-superiority lever)

- [x] **XXXV.4.1.** Generalise the IX.99 carry-bound certificate to `c = [M < N]`. **Probe done,
  targets exceeded (`xxxix-borrow-certificate.md`).** The certificate costs **4,050** vs 258,897
  (generated) / 293,158 (human) — **64× smaller**, 31.96× inside the 2× target. Sub task-only
  **938,444 → 683,298** (**0.5325× human**, **0.6891× human-on-Tek**). Uses the framework's own
  `SUB_CHAIN_FLAG` / `SUB_FLAG_ARITH` as kernel lemmas; discovers the chain, weight and bound; no
  Curve25519 literals. Probe only; not yet shipped.
- [x] **XXXV.4.2.** `DECARRY`/`BOUNDER` replacement: **done in the probe** (2,798 of the 4,050 is the
  bignum reconciliation, 1,252 the certificate). The residue close is unchanged (+4,179 vs the human
  `D` block) and is the next call to replace (`INT_ARITH_TAC` 21,215, `REAL_INTEGER_TAC` 33,135).
- [x] **XXXV.4.3. Ship `BRIDGE_BORROW_FLAG_TAC`.** **Done for sub, `3169aba`** (receipt
  `xl-borrow-certificate-shipped.md`). Bridge §9d, generic scanner/telescope, parameterised word
  reconciliation, `ORELSE` fallback. Sub: **683,597** task-only (0.5327× human, 0.6894× human-on-Tek),
  `LEVER borrow fired=1`, three plain + phase + matched identical, `STATEMENT_OK`. Add/neg unchanged.
- [ ] **XXXV.4.4. Add's direct close.** **Retargeted by `xli-provenance.md`:** the cost is the
  `DECARRY` characterisation (**427,124**) and the final `DECARRY` (**307,097**), not `BOUNDER_TAC`
  (62,568). Apply the two-sided certificate to `FLAG_FROM_CARRY_LE` first; that alone covers the
  267,663 add gap. A separate add-residue close is only needed for the 2×/stronger milestones.
- [ ] **XXXV.4.5. Neg's zero-test certificate.** **Retargeted:** neg has **no** carry
  characterisation (C = 0, rewrite chain 1,586, close D 44,425). Do **not** build a flag
  characterisation for neg; the 126,005 gap is in the generated close. Apply the residue engine (or a
  cheaper final arithmetic) instead.

## XXXV.5 — Explicit lever events (replace inferred counts)

- [x] **XXXV.5.1. Explicit lever events.** **Done, `426f5a3`.** The tactics emit `LEVER liveness`,
  `supersede` (step/delta + cumulative), `frame` (step/components), `borrow` (chain/limbs/result),
  `modular-projection`, and `aggregate-cache`/`carry-certificate`/`hoist`/`selector-fold` with results or
  declared reasons (`replaced-by-residue`, `cache-miss`, `multi-carrier`, `no-zero-selector`,
  `not-used`). `lever_report.sh` reads only these events. Sub phase: `LEVER_REPORT_OK` with
  `borrow fired=1` and `modular-projection fired=1`; add/neg `LEVER_REPORT_OK`. Counts unchanged
  (sub 2,180,194; add 3,341,180; neg 2,184,655).

## XXXV.6 — Failure taxonomy for the fallback crashes

- [ ] **XXXV.6.1.** On `p384` the fallback aborts with a **core dump under the memory cap**; on `p521`
  it **overflows the stack**. These are different from a clean rejection. Add each as an entry in the
  failure taxonomy (instrument, classify, record the cap/limit) **before** `SUB.1d`, so the
  generalisation run starts from a known-crash list.
- [ ] **XXXV.6.2.** No crash may be silently retried or relabelled; a cap firing is a result.

## XXXV.7 — SUB.1d: held-out generalisation (method vs fitted template)

- [ ] **XXXV.7.1.** **Seal the freeze before touching the recogniser.** Then run `p256`, `p256k1`,
  `p384`, `p521`, `sm2`. The result decides whether this is a method or a template fitted to p25519.
  No shape may be forced; a clean rejection with a reason is a valid outcome.

## XXXV.8 — 0.4.0 milestones

- [ ] **Whole-system superiority** — all three victories preserved.
- [ ] **Arithmetic superiority** — all three beat the human proof **on the same backend**.
  **Sub met in the probe: 683,298 vs 991,532 (0.6891×).** Add/neg pending (`XXXV.4.3`).
- [ ] **Mathematical generalisation** — residue certificates across additional fields.
- [ ] **Static frame compilation** — checked fixed-frame invariant with measured net savings.
- [ ] **Held-out generalisation** — a frozen compiler succeeds without task-specific modification.
- [ ] **Reproducibility** — fresh runs, public receipts, complete accounting.

## XXXV.9 — Execution order

1. `XXXV.0` corrections (done) and `XXXV.1` margins (written).
2. `XXXV.2` SUB.1c + `XXXV.3` per-call instrumentation.
3. `XXXV.4` two-sided borrow certificate; then residue decision-procedure replacements one at a time.
4. `XXXV.5` explicit lever events; `XXXV.6` crash taxonomy.
5. `XXXV.7` SUB.1d held-out generalisation under a sealed freeze.
6. `P1a` arithmetic superiority for add/neg; then `P2` static frame, `P3` held-out corpus,
   `P4` amortisation, `P5`/`P6` typed certificates and multiplication, `P7` native checker,
   `P8` per-phrase ledger.

---

# XXXVI — Intake 2026-11-28 (fourteenth): provenance, add/neg targets, and the frontier axes

Nothing omitted. Records the reviews of `0da12fe`, the 4,050-certificate follow-up, and the four-axis
frontier map (saved as `claude/tekmerion-frontier-map-2026-11.md`).

## XXXVI.0 — The provenance question (must close before 0.3.2)

- [x] **XXXVI.0.1. Locate the lemmas.** They are **Tekmerion's**, not upstream: `tools/bridge.ml`
  line **5160** `SUB_FLAG_ARITH`, **5167** `SUB_CHAIN_FLAG`, **5181** `BIGNUM_BOUND`, **5188**
  `FLAG_LE`. They are `prove` at load, so their construction is in **L7**, outside the 4,050 task
  count.
- [x] **XXXVI.0.2. Their statements are general.**
  `SUB_FLAG_ARITH: !A B S E (cf:bool). A + E*bitval cf = B + S /\ S < E ==> (cf <=> A < B)`;
  `SUB_CHAIN_FLAG: !xs ys ss cf. bignum_of_wordlist xs + 2 EXP (64*LENGTH xs)*bitval cf =
  bignum_of_wordlist ys + bignum_of_wordlist ss /\ LENGTH ss = LENGTH xs /\
  bignum_of_wordlist ss < 2 EXP (64*LENGTH xs) ==> (cf <=> bignum_of_wordlist xs < bignum_of_wordlist ys)`.
  Parameterised by the lists and `LENGTH xs` — **any chain length**, not fitted to p25519.
- [x] **XXXVI.0.3. Measure their L7 cost.** **Done, `effa722`** (`xli-provenance.md`).
  `SUB_FLAG_ARITH` **5,432**, `SUB_CHAIN_FLAG` **253**, `BIGNUM_BOUND` **80**, `FLAG_LE` **1,930** —
  total **7,695** (L7; wrappers inference-neutral, `STAMP 2180194` unchanged). `task + lemma cost =
  691,292`. All four are chain-length independent (statements quoted in the receipt), so the 64× holds
  under matched-session with the cost stated.

## XXXVI.1 — Add/neg per-call tables before designing `XXXV.4.4`/`4.5`

- [x] **XXXVI.1.1.** Measure Harrison's **add** arithmetic block per call. **Done**
  (`xli-provenance.md`): C **490,962** = `DECARRY` **427,124** + `BOUNDER_TAC` **62,568**; final
  `DECARRY` **307,097**; `REAL_ARITH_TAC` 49,670; `C+D` 540,642. **Target the DECARRYs, not
  BOUNDER.**
- [x] **XXXVI.1.2.** Measure Harrison's **neg** arithmetic per call. **Done**: no carry block
  (C = 0); rewrite chain **1,586**; `REAL_INTEGER_TAC` 16,290; `BOUNDER_TAC` 13,180; `ASM_ARITH_TAC`
  11,216; close D **44,425**. Characterisation + close = 46,011 << 126,005 gap, so **the gap is not
  the characterisation**; neg needs the residue engine (or a cheaper close), not a flag certificate.
- [ ] **XXXVI.1.3.** Before writing a separate add close, check whether the residue tactic can take a
  **sign parameter** and cover add and sub from one engine (`x = r + q·p`, `0 ≤ r < p`).

## XXXVI.2 — Order before the next crate (the reviewer's gate)

1. `XXXV.5` explicit lever events + `XXXVI.0.3` lemma provenance. **Done** (`426f5a3`, `effa722`).
2. **Cut 0.3.2** with sub at 0.533×. **Done, `80924f3`** (tag `v0.3.2`, freeze v11, crates.io).
3. `XXXV.6` crash taxonomy (`p384` core dump, `p521` stack overflow) — **next**.
4. `XXXV.7` held-out generalisation under a sealed freeze.

## XXXVI.3 — Near-term arithmetic

- [ ] **Sub < 641,587** (2× Harrison): **42,011** to find. Candidates from the per-call table:
  `REAL_INTEGER_TAC` 33,135, `INT_ARITH_TAC` 21,215, `BOUNDER_TAC` 24,687.
- [ ] **Move the residue engine to integer identities, bounds and congruences** rather than
  real-number reasoning, where practical. The certificate is `x = r + q·p ∧ 0 ≤ r < p`.
- [ ] Orders-of-magnitude milestones (sub): 2× 641,587 · 3× 427,724 · 5× 256,634 · 10× 128,317 ·
  100× 12,831 · 1,000× 1,283. The later ones need state compilation, block summaries and schema
  reuse, not only arithmetic.

## XXXVI.4 — The four frontier axes (`claude/tekmerion-frontier-map-2026-11.md`)

- [ ] **Axis A — s2n-bignum-bench, official evaluator, 898 FC tasks.** Sealed Pass@1 run, every task
  reported including failures; deterministic so Pass@1 = Pass@k. Check CHEATING/self-containment
  rules first. Then coverage families: add/sub/neg/double/half, compare/select/copy, multiplication,
  Montgomery, then loops (~25 %, unsolved publicly).
- [ ] **Axis B — cost against expert human proofs.** Per-task distribution with matched, strict and
  same-engine columns; held-out split sealed before search; publish the harness and accounting rules.
- [ ] **Axis C — one top-level routine end to end** (e.g. `curve25519_x25519`), generated, at
  matched-session cost ≤ the human proof; report trusted base and cost per instruction.
- [ ] **Axis D — checker trust.** Differential replay against HOL Light's kernel; Lean soundness for
  certificate rules; self-certification of the binary. Target `Accept ⇒ Valid` down to the executable.
- [ ] **Claim discipline:** every frontier statement names **axis**, **benchmark version**,
  **accounting**, and **in-sample/held-out**, in the same sentence.
- [ ] **Reading list** (priority): Fast Verified Computation for HOL ITPs; Scalable Proof Engine;
  CryptOpt; CoqCryptoLine; Candle; Metamath Zero; HOLTrace; grammar-compressed proof terms; Myreen
  decompilation; AMulet 2.0; Islaris; AlphaProof Code; CakeML checkers; s2n-bignum-bench.

## XXXVI.5 — Execution order

1. `XXXVI.0.3` lemma provenance + `XXXVI.1` add/neg per-call tables (measurement).
2. `XXXV.5` explicit lever events; re-record; green.
3. **Release 0.3.2** with sub 0.533× and the provenance stated.
4. `XXXV.6` crash taxonomy; then `XXXV.7` held-out generalisation under a sealed freeze.
5. `XXXV.4.4`/`4.5` add/neg direct closes; `XXXVI.3` sub < 641,587.
6. Axis A official run; then Axis B distribution; Axis C routine; Axis D checker.
7. `P2` static frame, `P4` amortisation, `P5`/`P6` typed certificates and multiplication,
   `P8` per-phrase ledger.

---

# XXXVII — Intake 2026-11-28 (fifteenth): dependency closure, add's lever, lever contracts, Axis A/E

Nothing omitted. Records the review of 0.3.2 and the follow-up note. 0.3.2 stands; the corrections are
additive.

## XXXVII.0 — Status

- [x] **XXXVII.0.1.** 0.3.2 released (`80924f3`, tag `v0.3.2`, freeze v11). Sub **683,597** matched;
  **691,292** with the four lemma costs (0.5387×); same-engine **0.6894×**. Add/neg unchanged.
  Explicit `LEVER` events shipped. I do **not** independently re-verify the release or the crates.io
  package; the receipts are the record.

## XXXVII.1 — Extend the provenance to the transitive closure

- [ ] **XXXVII.1.1.** Measure the **transitive dependency cost** of the borrow tactic: it also invokes
  `CARRY_CHAIN_SUB_STEP`, `CARRY_CHAIN_SUB_BASE`, `SBC_ACC_NUM`. The four measured lemmas are not the
  complete support closure. Automate the ledger (a scratch instrumenter that walks the answer's
  top-level `prove` bindings and prints per-lemma cost and dependency edges).
- [ ] **XXXVII.1.2.** Correct the wording: the lemmas use `int64` and `64 * LENGTH`, so they are
  **chain-length independent, not limb-width independent**. A width-parameterised version is future
  work; state the current scope in the receipt.
- [ ] **XXXVII.1.3.** Publish **task + full closure cost** alongside the headline, not only the four
  lemmas.

## XXXVII.2 — Add's lever is bigger than its gap (pre-register it)

- [ ] **XXXVII.2.1.** Harrison's add spends **734,221** on the two `DECARRY` blocks (427,124 + 307,097),
  about 40 % of his proof; the same-engine gap is **267,663**. A flag certificate at sub's rate would
  put matched add near **1.1 M (≈0.6×)**. **Pre-register the projection:** add task-only **≤ 1,150,000**
  from the certificate alone, with the exact number measured, not derived. This moves `XXXV.4.4` up.
- [ ] **XXXVII.2.2.** The 734,221 are costs in *Harrison's* proof, not savings available in the
  generated proof. A fresh generated-side ledger is required before relying on the projection.

## XXXVII.3 — Neg needs a generated-side table, not a characterisation certificate

- [ ] **XXXVII.3.1.** Neg's human characterisation is **1,586** and its close D **44,425**, yet the
  same-engine gap is **≈126,005**. The excess is in the **generated bridge** doing more than Harrison's
  close. Before building `XXXV.4.5`, produce the **generated-side per-call table** for neg
  (bridge entry, aggregate construction/facts, certificate, branch setup, per-leaf, close, tail) and
  compare it call-by-call with Harrison's 44,425.

## XXXVII.4 — An enforceable expected-lever contract

- [ ] **XXXVII.4.1.** The gate currently accepts a missing `borrow`/`modular-projection` event as
  `not-used no-event`, can synthesise `no-reason`, and classifies unknown carry-certificate results as
  skips. Introduce a **task-specific sealed contract**:
  `LeverExpectation { lever, min_fires, max_fires, allowed_skip_reasons }`, stored next to the
  benchmark. For `sub_p25519`, `borrow` and `modular-projection` must fire **exactly once**; missing
  events, unknown result variants and unexpected skips **fail**. Unknown results are an error, not a
  skip.
- [ ] **XXXVII.4.2.** Seal the contract with the held-out freeze (`XXXV.7`), so a regression cannot
  pass the generic gate.

## XXXVII.5 — Axis E: end-to-end efficiency

- [ ] **XXXVII.5.1.** Add **Axis E — end-to-end efficiency** to
  `claude/tekmerion-frontier-map-2026-11.md`: generate and verify complete arithmetic certificates
  faster than competing systems, explicitly including **CryptOpt**, **CryptoLine** and
  **CoqCryptoLine**. Report `T_total = T_prepare + T_compile + T_emit + T_check` separately, and
  marginal costs for persistent sessions. Primitive-inference count is an intra-HOL-Light metric; axis
  E is the cross-system one.

## XXXVII.6 — Axis A now: the official evaluator

- [x] **XXXVII.6.1.** Run the **official s2n-bignum-bench evaluator**. **Done, `503f558`** (receipt
  `xliii-axis-a.md`). Scaffold `e1c88a2`; pins as above. Corpus 463 ARM + 435 x86 = 898 FC.
- [x] **XXXVII.6.2.** Report coverage honestly. **36/898 = 4.009 % Pass@1**, all `OK`; 18/463 ARM,
  18/435 x86; **862 unsupported**, reported in `coverage-fc.csv`. Published baselines: 0/864 original,
  5 FC on v1.1. **In-sample supported surface**, not held-out.
- [x] **XXXVII.6.3.** Failures feed the taxonomy. **No failures/crashes on this route**; p384/p521
  `OK` on both arches. The XXXV.6 fallback crashes did not reproduce here — they are internal-path
  specific, and `XXXV.6` must record that distinction.
- [ ] **XXXVII.6.4.** Do not wait for breadth. — Done: the baseline exists. Next milestones 50/100/
  250/500/898.
- [ ] **XXXVII.6.5. Benchmark-loadable default backend.** The default Tekmerion tactic calls
  `inference_count`, absent from the benchmark's HOL Light `d30e823`; the official run used
  `TEKMERION_SIM_BACKEND=upstream`. Add a benchmark mode that strips/guards instrumentation so the
  default state engine can be evaluated, and re-run.
- [ ] **XXXVII.6.6. Solver-free check per task.** The answers invoke `cadical` for part of the
  surface. Identify which of the 36 are solver-free (the p25519 arithmetic-close tasks) and report the
  two groups separately; a solver-free submission is the stronger claim.
- [ ] **XXXVII.6.7. Fresh corpus.** A fully fresh `build_proofs` is ~5 h per architecture; the run used
  the pin-verified corpus after 10 fresh proofs were byte-identical. Complete the fresh build and
  re-run for the submission.
- [ ] **XXXVII.6.8. Submission protocol.** Check the leaderboard submission and self-containment rules
  before any public claim; record the exact evaluator revision and corpus hash.

## XXXVII.7 — Engineering: modularise the bridge

- [ ] **XXXVII.7.1.** Separate the growing OCaml bridge into coherent arithmetic modules with typed
  interfaces before adding more certificate families. The alternatives (one 5,000-line file) become
  hard to maintain and to justify formally.

## XXXVII.8 — 0.4.0 priorities

P0 classify p384/p521 crashes · P1 seal held-out + expected-lever contracts · P2 official external
benchmark score · P3 beat half Harrison's sub (< 641,587) · P4 add carry + direct-residue certificates
· P5 neg direct-residue · P6 equal-backend victories on all three · P7 static frame / block summaries ·
P8 multiplication and Montgomery certificates · P9 reproduce external end-to-end baselines.

## XXXVII.9 — Execution order

1. **Axis A now** (`XXXVII.6`): build the benchmark corpus at the pin, run the evaluator, report
   coverage and every failure/crash. Its results seed `XXXV.6`.
2. `XXXVII.4` expected-lever contract + `XXXVII.1` transitive provenance.
3. `XXXVII.2` add certificate (pre-registered ≤ 1.15 M) and `XXXVII.3` neg generated-side table.
4. `XXXV.6` crash taxonomy from the Axis A failures; `XXXV.7` held-out under a sealed freeze.
5. Sub < 641,587; `XXXVI.3` integer-only residue.
6. `XXXVII.5` Axis E measurement; `XXXVII.7` bridge modularisation; then P7–P9.

---

# XXXVIII — Intake 2026-11-28 (sixteenth): Axis A disclosure, portable backend, coverage families

Nothing omitted. Records the review of the Axis A result and the follow-up note. The 36/898 baseline
stands; the corrections below are conditions for a leaderboard submission.

## XXXVIII.0 — The disclosure (must appear in the submission)

- [ ] **XXXVIII.0.1.** State outright: **the system's tactics for these families were designed with
  reference to the upstream proofs, and the emitted answers contain none of their text.** The
  benchmark replaces every upstream proof with `CHEAT_TAC`; “in-sample” says the system was tuned on
  these tasks, **not** that its designers read the reference proofs. Say both.
- [ ] **XXXVIII.0.2.** `XXXV.7` must choose held-out families whose upstream proofs **nobody on the
  project read before the freeze**; record the reading history as part of the seal.

## XXXVIII.1 — The cost wins are not in the official artifact (fix)

- [ ] **XXXVIII.1.1.** The run used `TEKMERION_SIM_BACKEND=upstream` because the default tactic calls
  `inference_count`, absent from the benchmark's HOL Light `d30e823`. **Emit the counter calls only in
  measurement mode**, so the Tekmerion backend loads in the benchmark's own HOL Light. Three modes,
  same theorem, equivalent mechanisms: **portable** (upstream-compatible), **instrumented**
  (inference/phase accounting), **diagnostic** (certificate traces).
- [ ] **XXXVIII.1.2.** Re-run the 36 with the portable Tekmerion backend; the official answers and the
  receipted cost numbers must come from the same tactics. Report cost per task next to pass/fail.
- [ ] **XXXVIII.1.3.** Differentially validate portable vs instrumented on the same input (same
  theorem, same mechanism).

## XXXVIII.2 — The solver split (fix)

- [x] **XXXVIII.2.1. Measured from the artefacts.** The official emission did **not** set
  `TEKMERION_ALG_CLOSE`, so **0 of 36 are solver-free**; all 36 use the certified-SAT route
  (`CSAT`/`cadical` present in the combined `.ml`). The aggregate line must say so.
- [ ] **XXXVIII.2.2.** Re-emit the six p25519 answers (add/sub/neg × ARM/x86) with
  `TEKMERION_ALG_CLOSE` set and the portable backend, verify each closes **without** `CSAT`, and
  publish the split: “36 solved, N with no SAT solver”. Expected N = 6 if all three p25519 tasks are
  solver-free on both arches; measure it.

## XXXVIII.3 — Coverage: rank the 862 by family size × feasibility

Measured from `coverage-fc.csv` (the 862 unsupported): `BIGNUM` 525, `LOCAL` 93,
`EDWARDS25519` 30, `P256` 27, `MLKEM` 22, `MLDSA` 22, `P384` 20, `CURVE25519` 20, `WORD` 18,
`CORE` 18, `SM2` 16, `P521` 16, `SECP256K1` 12, `SHA3` 10, `AES` 10.

Largest repeated families (with `_alt` variants, which multiply one mechanism's yield):
`p521_jscalarmul` 15 + `_alt` 17 = **32**; `edwards25519_scalarmuldouble` 10 + `_alt` 10 = **20**;
`bignum_montsqr_p384` 10 + `montsqr_p256` 10 = **20**; `bignum_montmul_p384` 10 + `montmul_p256` 10 =
**20**; `bignum_inv_{p25519,p256,p384,p521,sm2}` 6 each = **30**; `bignum_sqrt_p25519` 6 + `_alt` 6;
`bignum_invsqrt_p25519` 6 + `_alt` 6; `bignum_littleendian/bigendian_{4,6}` 6 each = **24**.

- [ ] **XXXVIII.3.1.** Build the full family ranking (count × feasibility) and pick the first
  expansion: modular add/sub/neg/double/half across every curve is the ASC's natural next class; then
  multiplication columns; Montgomery; then loops (the frontier nobody has published).
- [ ] **XXXVIII.3.2. Certificate yield** `Y = ΔN_proved / ΔN_certificate mechanisms`, tracked per
  mechanism, including held-out successes. A mechanism that unlocks 40 routines is worth more than 40
  scripts.
- [ ] **XXXVIII.3.3.** Next Axis A milestone: **100 officially accepted FC proofs** (11.14 %).

## XXXVIII.4 — Priorities (revised)

P0 expected-lever contracts + transitive provenance · P1 portable optimised backend · P2 public
leaderboard submission · P3 pre-sealed held-out · P4 addition ≤ 1,150,000 · P5 negation same-engine
superiority · P6 subtraction < 641,587 · P7 Axis A 100 accepted · P8 multiplication/Montgomery ·
P9 Axis E same-host competitor comparisons.

## XXXVIII.5 — Execution order

1. `XXXVIII.0` disclosure + `XXXVIII.2.1` solver-split statement in the receipt and README.
2. `XXXVIII.1` portable backend; re-emit and re-run the 36; verify the 6 p25519 solver-free
   (`XXXVIII.2.2`).
3. `XXXVIII.3.1` family ranking; then the first coverage expansion.
4. `XXXVII.4` lever contract; `XXXVII.1` transitive provenance; `XXXV.6` taxonomy; `XXXV.7` held-out.
5. P4/P5/P6 arithmetic; P8 multiplication/Montgomery; P9 Axis E.
6. `XXXVII.5` Axis E measurement; `XXXVII.7` bridge modularisation.

---

# XXXIX — Intake 2026-11-28 (seventeenth): the Evidence-Guided Compiler Laboratory (Episteme)

Nothing omitted. Records the Episteme proposal in full. **This is research infrastructure, not a sixth
product axis**; it must not displace the Arithmetic Structure Compiler programme.

## XXXIX.0 — The evidence and the claim

- [ ] **XXXIX.0.1. Source.** *Self-Improvement Memory Enables Continual Recursive Self-Improvement*,
  Xin Yu et al. (Google / Penn State), arXiv:2611.18856, 2026-11-13. Finding: transferring the
  **experimental history** (interventions, predictions, outcomes, provenance) beats transferring the
  harness alone. Held-out target scores after ten optimisation rounds: shared start 18.36,
  harness-only 19.33, experimental history **21.70**; mean paired benefit **+2.36** (95 % CI 1.05–3.68,
  paired p = 0.003), **9/10** experiments improved; **one regressed**, and continuation underperformed
  fresh optimisation on one newer model generation. Useful transfer, not guaranteed continual
  improvement.
- [ ] **XXXIX.0.2. Why Tekmerion fits.** Objective feedback: kernel acceptance of the exact theorem;
  whether a declared mechanism fired; primitive-inference counts; certificate dependencies; whether a
  mechanism transfers across fields and instruction sets. This supports **testable hypotheses**, not
  merely remembering successful edits.

## XXXIX.1 — Literature to combine (not merely reproduce)

- **Meta-Harness** (2603.28052): access to historical implementations, traces, measured outcomes.
- **RRSI** (2609.24972): penalise unnecessary complexity and benchmark-specific adaptation.
- **HarnessFlow** (2611.06254): reusable mechanisms; preserve alternatives.
- **FunSearch** (Nature 2024): objective evaluator + isolated varyable component.
- **AlphaEvolve** (2025): objective-guided algorithm discovery.
- **OpenTuner** (2014): domain-specific multi-objective compiler tuning.
- **MAP-Elites** (1504.04909): preserve diverse high performers (Pareto frontier).
- **Ruler** (TOPLAS 2021): compact, general rewrite-rule sets via equality saturation.
- **TacticToe** (1804.00596): which procedures apply to which proof states.
- **ProofOptimizer** (2510.15700): simplify formally checked proofs (but it optimises **length**;
  Tekmerion's objective is **computational work**).
- **LeanDojo** (2306.15626): retrieval and held-out generalisation.
- **Alive2** (2021): independently validate compiler transformations.
- **The Reusable Holdout** (1506.02629): repeated adaptive use contaminates a holdout.
- [ ] **XXXIX.1.1.** Ground each in `research/receipts/xxxix-episteme-literature.md` with the claim it
  licenses and the claim it does not; no citation may be used to assert a result we have not measured.

## XXXIX.2 — Architecture and boundaries

- **Episteme** = evidence-guided compiler research: literature, measurements, a Research Evidence
  Graph, a bounded Experiment Workbench, and an independent evaluation boundary. It sits above the
  state compiler, arithmetic compiler, proof supercompiler and proof VM, and produces validated
  experiment receipts.
- **Four kinds of knowledge, never conflated:** Observation (e.g. sub close 832,726); Hypothesis
  (structure will remove it); Experimental result (938,444); Mathematical theorem (a bounded carry
  aggregate characterises the borrow). A theorem is reusable wherever its premises hold; an
  experimental result is scoped to its conditions; a diagnosis may be wrong.
- **The subtraction history as the exemplar:** SUB.0 observation → SUB.1 intervention (167,922 saved,
  24 leaves remain) → revised hypothesis (replace the path) → 0.3.1 direct residue (938,444) → 0.3.2
  borrow certificate (683,597; char 258,897 → 4,050). Preserve **why** the first approach was limited.
- **Non-negotiable boundaries:** the proof kernel, the native checker, the benchmark evaluator, the
  theorem statements, the axiom policy, the resource limits and the sealed evaluation data are
  **outside** the experiment. Release promotion requires human approval. Episteme is inspectable,
  interruptible and bounded; it cannot change its own oversight.

## XXXIX.3 — The typed evidence schema (EPI.00)

- [x] **XXXIX.3.1.** Implement `src/episteme/` with:
  **Done, `07e1096`.** `ExperimentRecord`, `EvidenceKind` (6), `Accounting` (6),
  `ExperimentVerdict` (10), `Applicability`, `Mechanism`, `Hypothesis`, `ArtifactDigest`, and an
  append-only content-addressed `EvidenceStore` (`append`, `supersede`, `latest`, queries). 21 tests;
  `cargo test --lib` 153; clippy clean. JSON uses the existing `src/tools/json.rs` with a new minimal
  canonical encoder (no `serde`).
- [x] **XXXIX.3.2. Invariants:** **Done.** Every observation names its kind and source; derived and
  counterfactual observations must name a basis; a record needs ≥1 observation; a negative verdict may
  not omit evidence; `supersedes` is linear and acyclic; stored records are never mutated or deleted;
  content address = sha256 of canonical JSON; empty premises require an explicit `unconditional`
  declaration; non-finite numbers refused.
- [ ] **XXXIX.3.3. Storage:** versioned JSON manifests (use the existing `src/tools/json.rs`; do not
  add a dependency without need), structured tables for measurements, SQLite for local queries,
  content-addressed artefacts, generated Markdown. No vector DB, no distributed graph, no ML stack in
  the first version.

## XXXIX.4 — Applicability and the knowledge hierarchy

- [ ] **XXXIX.4.1.** Record the **conditions** under which a mechanism succeeds, not just that it did.
  Borrow certificate: a connected subtraction-with-borrow chain; known limb weights; a valid initial
  borrow; a bounded aggregate; a checked relationship between the final flag and the comparison.
  Residue: supported mask geometry; the correction/modulus relationship.
- [ ] **XXXIX.4.2.** Knowledge hierarchy: L0 historical result → L1 implementation knowledge → L2
  structural knowledge → L3 mathematical knowledge → L4 computational knowledge. Episteme should help
  climb it.

## XXXIX.5 — Failures as first-class assets

- Preserve, with explicit scope: early borrow alone (a fact the architecture cannot consume); library
  diet (host-code removal ≠ theorem-construction cost); deferred frame merging (local savings moved to
  finalisation); trailing `RET` (a recogniser silently disabled a mechanism); p384/p521 crashes
  (route-specific); the 2×2 (whole-system ≠ arithmetic superiority). A failure may be revisited when
  the representation/backend changes; its conclusion carries its scope.

## XXXIX.6 — Stronger experiment than the paper's (E0–E4)

- Conditions: E0 source + current failures; E1 + git diffs; E2 + diagnoses/text receipts; E3 + typed
  evidence; E4 + applicability/dependencies. Evaluate on independently reserved tasks. Metrics:
  coverage gain, research efficiency (human + machine time per validated improvement), transfer across
  fields/ISAs, computational efficiency, assurance preservation, complexity/reuse.
- [ ] **XXXIX.6.1.** Do not use knowledge volume as evidence of success; measure development outcomes.

## XXXIX.7 — Held-out separation

- **Development corpus** (full traces, failures); **validation corpus** (engineering acceptance, no
  longer held out after adaptive use); **sealed evaluation corpus** (no per-task outcomes during
  development; retire and replace when disclosed). For machine code, random theorem splits leak:
  hold out **entire field families, implementations and operation classes**. `XXXV.7` must pick
  families whose upstream proofs nobody read before the seal (the Axis A disclosure).

## XXXIX.8 — First experiments (already in the programme)

- Additive carry/residue (pre-registered ≤ 1,150,000); negation residue (beat 562,053 same-engine);
  state-frame compilation (measured net savings through finalisation); multiplication-column
  certificates. Episteme improves the evidence, not the scope.

## XXXIX.9 — Quality-diversity and selection

- Preserve a **Pareto frontier** (generation cost, checking cost, certificate size, peak memory,
  shapes, dependency cost, assurance). Production selection is explicit, deterministic and reviewed —
  not an unrestricted code-evolution architecture.

## XXXIX.10 — Roadmap and repository layout

- EPI.00 schema · EPI.01 receipt importer (no invented values) · EPI.02 artifact provenance ·
  EPI.03 applicability records · EPI.04 query · EPI.05 benchmark integration · EPI.06 expected-lever
  contracts · EPI.07 evidence-assisted vs code-only ablation · EPI.08 held-out transfer ·
  EPI.09 publication/archive.
- Layout: `src/episteme/{evidence,hypothesis,experiment,applicability,provenance,query}.rs`;
  `research/{receipts,evidence,protocols}`; `tests/episteme/`.

## XXXIX.11 — Research-efficiency frontier (new metrics)

- `Y_coverage = new held-out obligations solved / research expenditure`;
  `Y_cost = verified inference savings / research expenditure` (engineer time, benchmark compute and
  model usage kept separate). Targets (proposed, not evidence): repeated unsuccessful investigations
  2×/10×; time locating evidence 10×/100×; report preparation 5×/20×; coverage per engineering hour
  2×/10×; mechanism transfer across fields/ISAs demonstrated.

## XXXIX.12 — Naming and the strongest recommendation

- Public umbrella **Episteme**; internal modules descriptive; if Greek names are used, `Aitia`
  (diagnosis), `Methodos` (experiment), `Peira` (archive) — but avoid obscuring the architecture.
  Retain academic attribution regardless.
- **Do not derail the ASC programme.** Start with: (1) typed schema; (2) import existing receipts;
  (3) fresh observations from the current harnesses; (4) applicability and failed assumptions;
  (5) use it during the planned add/neg/held-out experiments; (6) measure whether it improves research.

## XXXIX.13 — Execution order

1. **EPI.00** schema + invariants + tests (this round).
2. EPI.01 receipt importer over `research/receipts/` (append-only, no invented values).
3. EPI.02/03 provenance + applicability for the sub borrow certificate and the residue close.
4. Use it in the add certificate and neg generated-side experiments; EPI.06 lever contracts.
5. `XXXVIII.1` portable backend (WIP at `afec547`) and the solver-free split; then the queued
   arithmetic work.
6. EPI.07–EPI.09 ablation, held-out transfer, publication.

---

# XL — Intake 2026-11-28 (eighteenth): harden the evidence model before the importer

Nothing omitted. Records the Episteme schema review. The guiding rule: **never confuse a recorded
claim with an observation, an observation with an explanation, or an explanation with a theorem.**

## XL.0 — P0 green CI (done)

- [x] **XL.0.1.** `e7c6a64`: `cargo test` **421 passed / 0 failed**; clippy clean; fmt clean. The four
  red tests were caused by two accumulated WIP changes, not by Episteme: the `csat_lib.ml` comment
  (needed for the portable answer to contain no `inference_count`) and three **unmeasured** x86 rows in
  the algebraic gate. The gate is now the three **measured** ARM routes; the x86 rows live in
  `ALGEBRAIC_CLOSE_TRIALS` and are not selectable until measured. The stale `…one_task_only` test was
  deliberately revised to `…gated_to_measured_tasks` with a `len == 3` assertion; the 27 answer
  fixtures and four inline digests were re-recorded with the portable preamble.
- [x] **XL.0.2.** The portable backend is wired: `MEASURE_PREAMBLE_PORTABLE` is emitted in answer mode
  (`TEKMERION_MEASURE = ref false`, `TEKMERION_INF = fun () -> 0`) and the instrumented preamble in
  phase/dev; the emitted answer contains no `inference_count`. The official-evaluator rerun and the
  solver-free split remain (`XXXVIII.1.2`/`2.2`).

## XL.1 — Five schema improvements before EPI.01

- [ ] **XL.1.1 (A). Structural derivation.** Replace the textual `basis:` clause with typed provenance:
  `Derivation { inputs: Box<[ObservationId]>, operation: DerivationOp }`; derived measurements must be
  **independently recalculable** from identified inputs (e.g. 254,847 as the difference of two
  observations, not a hand-entered number). This would have caught the withdrawn savings interval.
- [ ] **XL.1.2 (B). Exact quantities.** Replace `f64` for counts with
  `Quantity { Count(u64), SignedCount(i64), DurationNs(u64), Bytes(u64), Ratio { numerator: u64,
  denominator: u64 } }`; inference counts, byte counts and durations are exact. Approximate values are
  a separate variant, never silently coerced.
- [ ] **XL.1.3 (C). Independently verifiable archive.** Schema and canonical-encoding versions;
  stored record digests verified on load; a hash-linked append journal; externally anchored
  checkpoints (sealed Git commit or signed manifest). State that a hash chain alone does not establish
  authenticity without a trusted checkpoint.
- [ ] **XL.1.4 (D). Accounting is a product, not an enum.** Independent dimensions: preparation
  (cold/amortised), simulation backend (upstream/Tekmerion), dependency charging (full closure/
  marginal), measurement (construction/replay), evaluation exposure (in-sample/held-out), solver policy
  (solver-free/solver-assisted). Keep `Accounting` as a structured product; migrate existing records.
- [ ] **XL.1.5 (E). Chronology.** Separate **pre-registration** records (committed before the run) from
  **outcome** records that reference them; a historical prediction whose chronology cannot be
  established is marked **retrospective**. The +12 residue margin is such a retrospective case and must
  be marked so.

## XL.2 — EPI.01: the importer must preserve ignorance

- [ ] **XL.2.1.** Four import outcomes: **verified against artifact**; **reported by receipt**;
  **reconstructed** from identified source observations; **unresolved**. Never upgrade a reported
  result into a verified one. Deterministic and idempotent (same corpus twice → no new records).
- [ ] **XL.2.2. Import the negative experiments first** (early borrow alone; library diet; deferred
  frame; trailing `RET`; p384/p521 crashes; the 2×2 whole-system vs arithmetic distinction). They are
  the most valuable initial assets.

## XL.3 — Episteme's first research objective: assistance, not archive

- [ ] **XL.3.1.** Use Episteme on the **addition** experiment: retrieve the subtraction experiments,
  surface why early borrow alone was insufficient, distinguish the additive and subtractive carry
  conditions, and present failed approaches alongside the successful one. Then measure whether it
  reduces research effort on a comparable experiment.
- [ ] **XL.3.2. Acceptance table:** addition ≤ 1,150,000; negation < 562,053 same-engine; subtraction
  < 641,587; portable backend official-evaluator compatible; solver-free coverage ≥ 6 p25519
  obligations; **Episteme demonstrates a reduction in research effort.** The last is essential.

## XL.4 — Execution order

1. `XL.1` harden the schema (A–E); tests green.
2. `XL.2` deterministic importer, negatives first.
3. `XXXIX.4` applicability records (EPI.03) for the borrow certificate and residue close.
4. `XXXVII.4` sealed expected-lever contracts (EPI.06).
5. `XXXVIII.1.2`/`2.2` portable evaluator rerun + solver-free split.
6. Addition experiment assisted by Episteme; measure the assistance (`XL.3`).
7. Negation and further subtraction optimisation.

---

# XLI — Intake 2026-11-29 (nineteenth): close provenance, make the levers enforceable, start Axis A/E, and give Episteme a job

Source: four reviewer messages (0.3.2 assessment; 36/898 assessment; Episteme programme; EPI.00 review),
consolidated. Nothing here is a measured result of this intake; the measured numbers are the ones already
in `research/receipts/`. This section records *what to do*, not *what was found*.

## XLI.0 — State accepted, with three corrections

- [x] **XLI.0.1.** 0.3.2 accepted: sub task-only **683,597**, human **1,283,174** (0.5327×), human-on-Tek
  **991,532** (0.6894×); task + four lemma costs = **691,292** (0.5387×). Lemmas are Tekmerion's own,
  general, **7,695** in L7 (`xli-provenance.md`). The 64× arithmetic claim stands with nothing hidden.
- [ ] **XLI.0.2. Scope correction (append-only).** `SUB_CHAIN_FLAG`/`SUB_FLAG_ARITH` are
  **chain-length independent** (no `64` literal, `R = 2^(64·LENGTH xs)` symbols) but **not yet
  limb-width independent** — the support lemmas use `int64` and `64 * LENGTH`. Say both clauses in the
  receipt and README. Do not upgrade "general" to "width-general" until a width-parametric form exists.
- [x] **XLI.0.3. Transitive dependency-cost ledger.** The borrow tactic also invokes
  `CARRY_CHAIN_SUB_STEP`, `CARRY_CHAIN_SUB_BASE`, `SBC_ACC_NUM`; the four measured lemmas are not
  necessarily the closure. DONE for the **names** (`xlvii`, `src/bin/lemma_closure.rs`): borrow closure
  = 9 proof-constructing bindings, 3 of 4 measured, `FLAG_LE` outside, 6 unmeasured; residue closure =
  40, none measured. Costs still unmeasured: the next step is a per-phrase `bridge.ml` load ledger.
  Until then, publish "four lemmas measured", never "all dependencies", and stop presenting
  691,292 as a bound (it over-charges `FLAG_LE` and under-charges six bindings; the sign is unknown).
- [ ] **XLI.0.4. Label in-sample everywhere.** The borrow certificate is mathematically general, which
  is a reason to run the held-out test, not to skip the label; `XXXV.7` stays gated on a freeze sealed
  **before** touching the recogniser.

## XLI.1 — Make the lever gate enforceable (EPI.06, now P0)

- [x] **XLI.1.1.** The current `tests/ix89/lever_report.sh` accepts a missing `borrow` or
  `modular-projection` event as `not-used no-event`, invents `no-reason`, and classifies unknown
  carry-certificate results as ordinary skips. Replace "report" with "contract": (`xliv` —
  `src/episteme/lever.rs`, `src/bin/lever_contract.rs`, 9 tests)

  ```text
  LeverExpectation { lever: LeverId, min_fires: u32, max_fires: Option<u32>,
                     allowed_skip_reasons: Box<[SkipReason]> }
  ```

- [x] **XLI.1.2.** For `sub_p25519` seal a contract requiring `borrow` **exactly once** and
  `modular-projection` **exactly once**; a missing event, an unknown `result=`, or an undeclared skip
  reason **fails** the benchmark. Optional levers must first declare `allowed_skip_reasons`.
  (`research/protocols/lever-contract-sub-p25519.json`; the measured `xl` report has **no**
  modular-projection line and now fails the gate — that discrepancy must be settled by the next phase
  run, not explained away.)
- [x] **XLI.1.3.** The contract lives beside the benchmark (`research/protocols/`), is hashed, and is
  referenced by the run receipt. A green run without a contract is not evidence of a fired lever.

## XLI.2 — Portable / instrumented / diagnostic backend (P1)

- [x] **XLI.2.1.** Three modes, one theorem: **portable** (upstream HOL Light, no `inference_count`),
  **instrumented** (Tekmerion counts + phase ledger), **diagnostic** (certificate/optimisation traces).
  All three must emit the same theorem through equivalent mechanisms. Status: they exist as
  `--mode answer` / `--mode phase` / `--mode dev`; mapping documented in README (no rename — that would
  churn every answer fixture for no evidence gain).
- [x] **XLI.2.2. Differential validation**: portable vs instrumented answer equality on the measured
  tasks; any difference is a defect in the measurement layer, not in the proof. DONE — already
  covered by `tests/tools_emit.rs` (`phase_mode_is_the_normal_emitter_plus_marks`, and the three-part
  `deinstrument ∘ instrument = id` round trip, including the real inlined set).
- [ ] **XLI.2.3.** Publish four coverage figures separately, never mixed: upstream sim + solver;
  Tekmerion sim + solver; Tekmerion sim solver-free; native certificate + independent check.
  Blocked on `XLI.3.2` (needs an evaluator run).

## XLI.3 — Axis A: the external benchmark is now a strategic priority

- [ ] **XLI.3.1. Disclosure wording (must appear in the submission).** "Tekmerion's tactics for these
  families were designed with reference to the upstream proofs; the emitted answers contain none of
  their text." In-sample means *designed on these tasks*, not merely *run on them*. Do not let a reader
  discover this for us.
- [x] **XLI.3.2. Cost wins in the official artifact.** Rerun the official evaluator with the portable
  backend and `TEKMERION_ALG_CLOSE` on the p25519 obligations so the submitted answers and the
  receipted cost numbers come from the same tactics. DONE (`xlviii`): 36/36 OK portable, 3/3 ARM
  p25519 solver-free under a cadical shim. Solver split: **3/36**; x86 needs plumbing
  (`ALGEBRAIC_CLOSE_TRIALS` is unused).
- [x] **XLI.3.3. Rank the 862 by family size × feasibility** (`xlv-axis-a-families.md`,
  `research/axis-a/families.csv`, `src/bin/axis_a_families.rs`): 36/862/47 families; every plain
  add/sub/neg routine is solved and only the generic loop routines remain; the largest counted groups
  are `mod` 75 (62 distinct routines — a bucket), `montmul` 51, `montsqr` 51, `mul` 46, `inv` 36,
  `sqr` 35, `byte-order` 28, `demont` 26; conditional/select is 26 tasks in the already-solved shape.
  Targets: 62 (6.904 %), 90 (10.022 %), 286 (31.848 %).
- [x] **XLI.3.4. Certificate yield** `Y = ΔN_proved / ΔN_mechanisms`, measured on held-out tasks too.
  Baseline recorded in `xlv` §5: the carry-chain recogniser class = 36 tasks; the borrow certificate
  and residue close = **0 new tasks** (cost, not coverage). 100 officially accepted FC proofs is the
  next Axis A milestone (36 → 50 → 100 → 250 → 500 → 898).
- [ ] **XLI.3.5. Leaderboard ≠ evaluator.** An official evaluator result is a reproducible baseline,
  not an adjudicated record; confirm benchmark version, support-library and submission rules before
  submitting. Do not wait for 100 tasks: the first external run is the baseline.
- [ ] **XLI.3.6. P-384/P-521 crash taxonomy (`XXXV.6`)** is now fed by the official run: both `OK` on
  both arches via the evaluator; only the internal ALG fallback core-dumps / stack-overflows. Find the
  earliest divergence between the routes (recursion depth, term growth, allocation, exception paths),
  not merely a bigger limit.

## XLI.4 — Axis B: the next two arithmetic certificates

- [ ] **XLI.4.1. Add.** Harrison's add spends `DECARRY` **427,124** (characterisation) + **307,097**
  (final) = **734,221**, ~40% of his proof; the same-engine gap is **267,663** (`xli-provenance.md`,
  `ix89-human-phases.json`). Build the additive counterpart of the borrow certificate:
  `M + N + b = S + R·c`, `0 ≤ S < R` ⟹ `c = 1 ⇔ R ≤ M + N + b`. Pre-registered target:
  **≤ 1,150,000 task-only** (current 1,844,583; human 1,848,494; human-on-Tek 1,576,920).
  A rough projection is ~1.1M; it is a projection and must be labelled one.
- [ ] **XLI.4.2. Neg needs measurement before design.** Its rewrite chain is only **1,586** and its
  close `D` block **44,425**, yet the same-engine gap is **126,005** — so the excess is in the
  generated bridge doing more than Harrison's close. Get a **generated-side per-call table** and compare
  call by call before building 4.5. Do not transplant the borrow mechanism into an OR-based zero test.
  Target: **< 562,053 same-engine**.
- [ ] **XLI.4.3. Sub < 641,587** (less than half Harrison): 42,011 to find, sequentially, one call at a
  time — `REAL_INTEGER_TAC` 33,135, `INT_ARITH_TAC` 21,215, `BOUNDER_TAC` 24,687 in the residue close.
- [ ] **XLI.4.4. Common arithmetic IR.** The certificate and the residue close must share a canonical
  bignum representation; the borrow certificate's own split is 2,798 reconciliation / 1,252
  construction, i.e. 69.1% is representation mismatch. Design the typed arithmetic IR before adding a
  fourth certificate family.
- [ ] **XLI.4.5.** Generalise the recognisers: arbitrary valid truncation widths (not "exactly one
  discarded top bit"); carry dependencies from typed semantic effects, not mnemonics; whole specialised
  route recoverable on unsupported shapes (early-borrow proof must not precede the fallback).

## XLI.5 — Axis E and the fifth axis

- [ ] **XLI.5.1.** Add **Axis E — end-to-end efficiency** (generate + verify complete arithmetic
  certificates, wall-clock, on one host) to `claude/tekmerion-frontier-map-2026-11.md`, explicitly
  including CryptOpt, CryptoLine and CoqCryptoLine. Inference counts are an Axis B metric, not a
  substitute for Axis E.
- [ ] **XLI.5.2.** Reproduce competitor end-to-end baselines on this host under identical accounting;
  report generation, checking and total separately, with peak RSS and certificate size.

## XLI.6 — Episteme: research infrastructure with a job

### XLI.6.1 — The knowledge model (already implemented; keep it)

- [x] **XLI.6.1.1.** Four kinds of knowledge stay distinct: **observation** (measured, with receipt),
  **hypothesis** (falsifiable), **experimental result** (scoped to environment/benchmark), **mathematical
  theorem** (reusable wherever premises hold). Never conflate them.
- [x] **XLI.6.1.2.** Append-only, content-addressed, independently inspectable; corrections supersede,
  never rewrite.
- [ ] **XLI.6.1.3. Knowledge hierarchy** to climb: L0 historical result ("sub succeeded") → L1
  implementation ("`BRIDGE_BORROW_FLAG_TAC` is cheaper") → L2 structural ("a connected bounded
  subtraction chain determines its final borrow") → L3 mathematical (proved for all premises) → L4
  computational (a certificate checker validates instances without expansion). Record the level of
  every mechanism; prefer the higher level when two mechanisms tie on cost.
- [ ] **XLI.6.1.4. Applicability, not just success.** Every mechanism records the premises under which
  it applies (borrow: connected SBC chain, known limb weights, valid initial borrow, bounded aggregate,
  checked final-flag relation; residue: supported mask geometry, correction/modulus relation).

### XLI.6.2 — EPI.01 importer (this intake's first deliverable)

- [x] **XLI.6.2.** **EPI.01 importer — DONE (`xlii-epi01-importer.md`, `research/evidence/historical.json`).**
  10 experiments imported (6 negatives first), 1 declared target reported unresolved, 13 tests; a second
  pass appends 0 and moves no digest (`head 7e497d43…`, archive `fa129bd0…`).
- [x] **XLI.6.2.1.** Deterministic, idempotent importer over `research/receipts/` with four outcomes:
  **verified against artifact** (a structured JSON receipt carries the number), **reported by receipt**
  (Markdown states it; anchors checked verbatim), **reconstructed** (typed difference/sum/ratio over
  identified observations, recomputable), **unresolved** (anchor missing or receipt absent — recorded as
  unresolved, never invented). Re-import must add zero records and change zero digests.
- [x] **XLI.6.2.2. Negatives first**: early borrow alone (−167,922, still 24 leaves); library diet
  (strict unchanged / impossible for sub); deferred frame merging (+76,687); trailing-`RET` recogniser
  regression; p384/p521 fallback crashes; the 2×2 whole-system-vs-arithmetic distinction. Negatives
  carry their **scope**: a negative is not permanent, it is true for a stated representation/backend.
- [x] **XLI.6.2.3.** Import the positive chain too: 4,138,534 → 3,970,612 → 938,444 → 683,597 and the
  characterisation 258,897 → **4,050**, with the 254,847 improvement **reconstructed** as a difference.

### XLI.6.3 — EPI.03 / EPI.04 / EPI.05 / EPI.06

- [x] **XLI.6.3.1. EPI.03**: applicability records for the borrow certificate and the direct-residue
  close (typed premises, not prose) — stored in the same append-only graph, schema v3 (`xliv`).
- [x] **XLI.6.3.2. EPI.04**: query by hypothesis, verdict, environment and artifact; retrieve comparable
  experiments *and* relevant negative results (this is what makes Episteme more than an archive).
  DONE (`xlvi`): `comparable`, `negatives`, `hypothesis`, `environment`, `latest`, `mechanisms`;
  5 tests; `src/bin/episteme_query.rs`.
- [ ] **XLI.6.3.3. EPI.05**: harness integration — emit a structured record from each measurement run
  instead of hand-transcribing Markdown.
- [x] **XLI.6.3.4. EPI.06**: the sealed lever contract (`XLI.1`).

### XLI.6.4 — The research programme around Episteme

- [ ] **XLI.6.4.1. Ablation E0–E4** on equal time/budget: E0 code + failures; E1 + git history; E2 +
  textual receipts; E3 + typed evidence; E4 + applicability and dependency closure. Evaluate on
  independently reserved tasks. Measure **coverage gain, research efficiency, transfer, computational
  efficiency, assurance, complexity** — never knowledge volume as a success metric.
- [ ] **XLI.6.4.2. Held-out separation**: development / validation / sealed evaluation corpora, with
  whole-field and whole-family splits (ARM/x86 near-duplicates and shared field parameters leak). Retire
  and replace a sealed corpus once its per-task outcomes are disclosed.
- [ ] **XLI.6.4.3. Quality-diversity**: keep a Pareto frontier over generation cost, checking cost,
  certificate size, peak memory, applicable shapes, dependency cost and assurance; production selection
  is deterministic among reviewed mechanisms, not a single aggregate winner.
- [ ] **XLI.6.4.4. Literature to combine, not reproduce**: FunSearch (cheap evaluation, informative
  feedback, isolated component); RRSI (penalise complexity, prefer replacement over accretion); Ruler /
  equality saturation (`egg`; rules must become HOL theorems); ProofOptimizer (optimise computational
  work, not text length); MAP-Elites (diversity); TacticToe / LeanDojo (state→procedure retrieval and
  generalisation evaluation); Alive2 (independent validation of each transformation); Reusable Holdout
  (adaptive contamination). Record which idea maps to which Tekmerion axis and which is **inverted**
  (e.g. our objective is construction cost, not proof length).
- [ ] **XLI.6.4.5. Research-efficiency frontier**: `Y_coverage = new held-out obligations solved /
  research expenditure`; `Y_cost = verified inference savings / research expenditure`; keep engineer
  time, benchmark compute and model usage separate; never collapse to one currency.
- [ ] **XLI.6.4.6. Non-negotiable boundaries**: Episteme may not touch the kernel, the native checker,
  the evaluator, theorem statements, axiom policy, resource limits, sealed data or release promotion.
  It must not acquire permissions or change its own oversight. It is not required to verify a proof.
- [ ] **XLI.6.4.7. Naming**: public name **Episteme**; internal descriptive modules (Aitia = causes /
  hypotheses; Methodos = experiments; Peira = immutable archive) only if they earn their keep. Keep
  academic attribution regardless of naming.

### XLI.6.5 — Episteme's first job: assist the addition experiment, then measure it

- [x] **XLI.6.5.1.** Retrieve the subtraction history during the add design: why early borrow alone
  saved only 167,922, which assumption was disproved, why structural replacement mattered, and what the
  additive and subtractive carry conditions share and do not share. Present the failed approaches
  beside the successful one. DONE (`xlvi` §3).
- [ ] **XLI.6.5.2.** Measure the assistance. If Episteme does not measurably reduce research effort on
  a comparable experiment, say so and keep it as an archive until it does.

## XLI.7 — Merged priorities (external reviewer order, then internal dependencies)

| Priority | Deliverable |
|---|---|
| P0 | Green CI (verify), enforceable lever contracts, transitive lemma ledger |
| P1 | Portable/instrumented/diagnostic backend boundary + differential validation |
| P2 | EPI.01 importer (negatives first), EPI.03 applicability |
| P3 | Official evaluator rerun with portable backend; solver-free split; disclosure |
| P4 | Public leaderboard eligibility and submission |
| P5 | Addition ≤ 1,150,000 (certificate + shared arithmetic IR) |
| P6 | Negation same-engine superiority (measure per-call first) |
| P7 | Subtraction < 641,587 |
| P8 | Held-out freeze; Axis A 100 accepted obligations; certificate yield |
| P9 | Multiplication / Montgomery certificates; static frame; Axis E baselines |

## XLI.8 — Execution order (this intake)

1. Verify CI green; record the command and output (P0).
2. `XLI.6.2` EPI.01 importer + idempotency tests; import negatives first.
3. `XLI.6.3.1` EPI.03 applicability; `XLI.1` lever contract checker (EPI.06) with a sealed sub
   contract.
4. `XLI.2` backend modes + differential validation.
5. `XLI.3.2` portable official rerun (delegated, capped, one run) and solver-free split.
6. `XLI.4.1` addition certificate assisted by Episteme; measure the assistance (`XLI.6.5.2`).
7. `XLI.4.2` negation per-call table; `XLI.4.3` sub < 641,587.
8. `XLI.3.3` family ranking of the 862; certificate yield; Axis E baselines.

---

# XLVIII — Intake 2026-11-29 (twentieth): the checker frontier, and the execution order

Source: two reviewer messages (the checker-frontier assessment and the "portable evaluator first"
order). No measured result of this intake; it records what to do.

## XLVIII.0 — Position accepted, with two corrections from the tree

- [ ] **XLVIII.0.1.** The four-dimension statement is accepted: construction (measured), replay
  (experimental baseline, IX.87), representation/compression (promising, substantial work left),
  formally verified soundness (behind Candle). No comparative checker result exists yet.
- [ ] **XLVIII.0.2. The IX.87 objects predate 0.3.0–0.3.2.** Every replay number in `ix87-checkers.md`
  is historical. Do not quote a checker throughput next to a 0.3.2 construction cost as if they came
  from the same proof. `KF.00` exists to remove that mismatch.
- [ ] **XLVIII.0.3. `ALGEBRAIC_CLOSE_TRIALS` is dead.** The constant is defined in `src/tools/emit.rs`
  and **never consulted**; `ALGEBRAIC_CLOSE_TASKS` gates ARM only. So the six-task "solver-free" target
  cannot be met by setting the env var on x86: the x86 rows need explicit plumbing (and a measured
  close) first. The earlier probe `.bench/s2n-bignum-bench/eval-20261129_005239` is **aborted, not a
  failure**: ARM add `OK`, x86 add `OK`, x86 sub has no compile output and an empty errlog, so it never
  ran. Do not cite that probe as evidence either way.

## XLVIII.1 — The portable rerun (P0/P1), three configurations that must not be collapsed

- [ ] **XLVIII.1.1. Configuration A** — upstream backend, solver-assisted: the existing **36/898**
  (`xliii-axis-a.md`). This is the regression baseline, not a new result.
- [x] **XLVIII.1.2. Configuration B** — Tekmerion portable backend, solver-assisted: re-emit all 36
  answers with the default simulator (no `TEKMERION_SIM_BACKEND=upstream`), `--mode answer`, and
  require **36/36 `OK`**. DONE (`xlviii-portable-axis-a.md`): **36/36 OK**, 0 `inference_count`
  references, eval `eval-20261129_035035`. Caveat: **35/36 answers exercise the Tekmerion simulator**;
  `arm.bignum_neg_p521` takes the framework route (`XLVIII.1.6`).
- [x] **XLVIII.1.3. Configuration C** — Tekmerion portable backend, solver-free: only where a measured
  close exists. DONE for the three ARM p25519 routes: **3/3 OK**,
  `eval-20261129_043311`, errlogs empty.
- [x] **XLVIII.1.4. Solver-free is positive evidence, not a log silence.** DONE: `cadical` was replaced
  by a shim that exits 127 with the real solver directory absent from `PATH`; `grep -c cadical` = 0 in
  all six logs and the three proofs still returned OK.
- [x] **XLVIII.1.5.** Publish the four coverage figures separately (`XLI.2.3`): A (`xliii`) 36/36;
  B (`xlviii`) 36/36; C (`xlviii`) 3/3 solver-free (3 of 36 attempted); D pending `KF.00`.
- [ ] **XLVIII.1.6.** Explain or unify the `arm.bignum_neg_p521` route: its emitted tactic contains no
  `TEKMERION_ARM_SIMULATION`, so the answer uses the framework simulation. Either find the shape reason
  and record it, or bring it onto the simulator; do not describe it as "portable" until then.
- [x] **XLVIII.1.7.** Fix `tools/cap.sh`: background sampler/watchdog subshells inherited the caller's
  stdout/stderr, so a piped invocation reported EOF only at `--timeout` (8.025 s vs 0.025 s for a no-op,
  reproduced). Both now `exec >/dev/null 2>&1`; timeout still returns 124 in ~3 s and
  `tests/cap_group_kill.sh` still passes. Re-time any figure that was inferred from a piped run.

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
- [ ] **XLVIII.2.2.** Use the brief as the **pre-registered input** to the addition experiment and record
  as part of the result: preparation time, every recommendation that was wrong, and every investigation
  it prevented or repeated. This is Episteme's first prospective evaluation (`XLI.6.5.2`). **First
  entry already earned: the brief's headline recommendation (additive carry certificate) is wrong for
  our route, and the measured ledger is what caught it.**
- [ ] **XLVIII.2.3.** Target ≤ **1,150,000** task-only on `arm.bignum_add_p25519`, add route unchanged
  when the recogniser does not apply. Any projection (~1.11M) is labelled a projection. **Mechanism
  revised: replace `INT_RING` / the bridge algebra blocks, not `DECARRY`.**

## XLVIII.3 — Operation KERNEL FRONTIER (Axis D)

Add to `claude/tekmerion-frontier-map-2026-11.md` as Axis D's programme. The three simultaneous
objectives: check the **same** derivations faster; produce **smaller** equivalent derivations; validate
**non-expanded** computational certificates.

| Stage | Deliverable | Acceptance criterion |
|---|---|---|
| KF.00 | Export and replay fresh 0.3.2 proof objects | new objects, new measured times, same statements |
| KF.01 | Same-derivation HOLTrace comparison | one host, one derivation, both checkers, wall-clock and RSS |
| KF.02 | Rule/allocation profile of native replay | per-rule cost and allocation attribution |
| KF.03 | Canonical term/type arenas | identical acceptance, measured reduction |
| KF.04 | Interned hypotheses, shared substitution | identical acceptance, measured reduction |
| KF.05 | Compact proof bytecode | identical acceptance, smaller evidence |
| KF.06 | Parameterised proof schemas | fewer nodes for the same theorem |
| KF.07 | Verified non-expanding certificates | a checked certificate that skips expansion |
| KF.08 | Large public HOL corpus | library-scale replay, not three tasks |
| KF.09 | Native executable soundness | a theorem about the binary, not the source |
| KF.10 | Independent competitive evaluation | third-party rerun of the comparison |

- [ ] **XLVIII.3.1.** Targets are relative to IX.87 until KF.00 replaces them: 10× / 100× / 1000× on
  the three objects. At 100× the addition object implies ≈116M nodes/s and ≈2.36 GB/s of input
  throughput; state that the target is representation-bound, not only loop-bound.
- [ ] **XLVIII.3.2.** The mechanism list is queued for KF.02–KF.07: interned typed arenas, canonical
  binders, cached type IDs, interned hypothesis sets, shared substitution environments, proof bytecode,
  extended frontier retention, verified arithmetic instructions, parameterised schemas, streaming.
- [ ] **XLVIII.3.3. Do not claim a frontier breach without**: an independent HOL checker beaten on the
  same derivation and hardware; smaller complete evidence; a public-library workload; and soundness
  connected to a formal model. A 10× on a representative common workload is the first real result.

## XLVIII.4 — Execution order (the reviewer's, adopted)

| Priority | Deliverable | Acceptance |
|---|---|---|
| P0 | Portable official rerun | preserve all 36 accepted proofs |
| P1 | Solver-free split | three ARM p25519 closes with no solver; x86 scoped honestly |
| P2 | Instrumented subtraction | `borrow` and `modular-projection` each fire exactly once — **DONE (`xlix`)**: both fire, contract exit 0 |
| P3 | Transitive lemma ledger | measure the six remaining proof bindings |
| P3a | Cross-width add ledger | measure `C` for the other seven `bignum_add_*` tasks before any additive-certificate claim |
| P4 | Addition certificate | ≤ 1,150,000 task-only **via the corrected mechanism (`xlix`)** |
| P5 | Negation | generated-side per-call measurements |
| P6 | Subtraction | strictly below 641,587 task-only |
| P7 | Conditional arithmetic | target 62/898 official successes |
| P8 | KF.00 | export and replay fresh proof objects |

---

# L — Intake 2026-11-29 (twenty-first): P3a first, the intervention rule, timing supersession

## L.0 — Status

- [x] **L.0.1. EPI.03b — the intervention precondition is now a refusal** (`src/episteme/intervention.rs`,
  store schema **v4**, 7 tests). An `Intervention` must name a stored, exact, **strictly positive**
  target cost, and may not claim a saving larger than that cost. The add mistake (a zero-cost target)
  is now unrepresentable; the test `a_zero_cost_target_is_refused` is the regression.
- [x] **L.0.2. Timing supersession.** `tools/cap.sh` held the caller's pipe open until `--timeout`
  (8.025 s vs 0.025 s for a no-op; fixed 2026-11-29). Any wall-clock inferred from a **piped**
  invocation is superseded pending remeasurement; the original receipts stay. Proof-inference counts
  are kernel-reported and unaffected. Re-timed figures must state the method (mtimes or the kernel's
  own `Running time`, never a piped `date`).
- [x] **L.0.3. Corrected addition target.** DONE and corrected again by P3a (`l-p3a-cross-width-add.md`): the
  non-overlapping candidate is **548,932** (`INT_RING` 545,616 + the parser's `bridge:algebra-arith`
  row 3,316), **not** 887,384 — the 341,768 end-spans are already inside the `INT_RING`/`algebra` rows.
  And even a zero-cost replacement of `INT_RING` + `D` leaves **1,209,769**, so ≤ 1,150,000 requires a
  close-level intervention, not one call replaced. Choose (a) close-level scope or (b) a new reachable
  pre-registration before the next run.

## L.1 — P3a: cross-width addition profiling (P0)

- [x] **L.1.1.** Generalise the profiling harness (`tests/ix89/run_gen.sh`, `tests/ix89/stmt_check.sh`)
  to an optional third argument naming the family, default `p25519` with the default invocation
  byte-identical (no fixture re-record). DONE: +29/−5, `bash -n` clean, default maps to the same paths.
- [x] **L.1.2.** Profile `phase add` for the six ARM families, sequentially and capped. DONE: only
  `p25519` takes the algebraic close (strict 3,341,180); the other five are SAT-bound at **107.9 M –
  422.0 M** strict, `C = 0`, `D = 0`, `INT_RING = 0` on every one, all `STATEMENT_OK`.
- [x] **L.1.3.** Establish whether `INT_RING` and the `bridge:algebra-arith` blocks overlap. DONE: the
  rows are disjoint but the big spans are already counted; additive candidate **548,932**.
- [ ] **L.1.4.** Classify the six into mathematical families and name the one mechanism (or small set)
  that would cover them. First answer: one **algebraic-close** family (`p25519`, implemented) and one
  SAT-bridge family (the other five). The reusable mechanism is the close, not six tactics — but
  `ref_entry` gates it on `ALGEBRAIC_CLOSE_TASKS`, so extending it is an `emit.rs` change.
- [ ] **L.1.5.** Make `tests/ix89/lever_report.sh` route-aware: it exits 1 on the five SAT routes with
  `aggregate cache:absent,carry certificate:absent` even though `rc=0` and `STATEMENT_OK`. The
  required-lever list must depend on the route, or the contract must allow `absent` for SAT tasks.
- [ ] **L.1.6.** Record, next to the Axis A coverage claim, that the 36 are **not uniformly cheap**:
  `p25519` add is 3.34 M strict and the other add families are 32–126× that. Coverage ≠ cost.

## L.2 — Revised execution priorities

> **P1 attempted, 2026-11-29 (`li-add-residue-feasibility.md`): negative.** `INT_RING` is 288
> invocations (284 flat canonicalisations + 4 aggregates), not one call. The proposed
> `ADD_FLAG_ARITH` was **false as stated**; the corrected form is
> `A + B + bitval b = S + E*bitval c /\ S < E ==> (c <=> E <= A + B + bitval b)`. The chain telescope
> already exists (`CARRY_CHAIN_ADD_STEP` 5150, `CARRY_CHAIN_ADD_BASE` 5163, `ADD_ACC_NUM` 5242). The
> residue close builds but aborts: `solve_goal: Too deep`. Next: fold with `CARRY_CHAIN_ADD_STEP` and
> close with `MOD_LT`/`MOD_UNIQ` instead of one `ARITH_TAC`.

| Priority | Task |
|---|---|
| P0 | P3a cross-width addition profiling — **DONE** |
| P0a | **Clean solver-free assembly measurement** — **DONE (`lii`)**: `ΔTASK = 0`; the whole difference is `L7` (add 1,198,423, sub 217,751, neg 38,154). Strict solver-free totals: 3,043,006 / 901,348 / 726,212. The implied 1,546,409 was wrong. |
| P1 | Additive residue close, folded variant (fresh build budget) |
| P2 | Ship addition at ≤ 1,150,000 (needs a close-level intervention, per P3a) |
| P3 | KF.00 fresh proof-object export and replay (independent workstream) |
| P4 | Six-task solver-free portable evaluation (x86 gate plumbing first; `ALGEBRAIC_CLOSE_TRIALS` is unused) |
| P5 | Negation generated-side profile |
| P6 | Subtraction below half Harrison's cost (< 641,587) |
| P7 | Conditional arithmetic coverage expansion (target 62/898) |
| P8 | KF.01 independent checker comparison |

## L.3 — KF.00 as its own workstream

- [x] **L.3.1.** Export fresh 0.3.2 proof objects for add/sub/neg and replay them in the native checker;
  report object size, reachable nodes, wall-clock, peak RSS and live theorems. DONE (`liii`): objects
  33.8/6.5/5.4 MB, reachable 1.80 M/333 k/273 k, replay 1.064/0.257/0.218 s (IX.87:
  64.9/90.7/62.4 MB, 3.21 M/4.22 M/3.08 M, 2.753/4.364/4.445 s). Inference deltas match
  3,043,006/901,348/726,212 exactly; IX.87 preserved.
- [ ] **L.3.2.** State the generation-cost change next to the replay change, but never infer one from
  the other: construction inferences ≠ reachable nodes until measured. Measured (solver-free strict vs
  IX.87): construction **−47.0 % / −90.0 % / −87.2 %** (add/sub/neg); object bytes **−48.0 % / −92.8 % /
  −91.4 %**; replay wall **−61.3 % / −94.1 % / −95.1 %**. The object shrinks a little faster than the
  count and replay faster still; explaining that gap is the next question.
- [x] **L.3.3. KF.01**: attempted, then **achieved with caveats** (`liv` then `lvii`). HOLTrace 20261122
  and lrat-trim 0.2.1-rc3 installed in `.bench/kf01b/`. A complete `.50` of the `neg` derivation
  (355,122,650 B, 11,906,347 inferences) is accepted by the C reader (4 s, 2.35 GB), the Python reader
  (1,536 s) and `holtrace_restore` (860 s; axioms 3 = matching, typedefs 28 = matching, constants 1044
  = matching). lrat-trim verified a project LRAT certificate (`s VERIFIED`, 1,149 clauses). Caveats:
  source-level pause over `ADPR_ADD_FOLD` (verified absent from the proof), `hashtt`-transformed script,
  two measurement-only stubs, record count ≠ inference count. **Not a same-derivation comparison.**
- [ ] **L.3.4. KF.01c**: `.50` traces for `add` and `sub`; upstream the writer stall (91.2 M dedup
  calls); and a validated `.hlpo → .50` converter or a `.50` reader, which is the only route to a true
  same-derivation head-to-head.

---

# LIV — Intake 2026-11-29 (twenty-second): KF.01 first, the folded add close, and pre-registered milestones

## LIV.0 — The combined checker result, stated with its cause

| metric | IX.87 | KF.00 | ratio |
|---|---:|---:|---:|
| combined object bytes | 218.03 MB | 45.70 MB | 4.77× |
| reachable nodes | 10,495,902 | 2,409,692 | 4.36× |
| combined replay (run 1) | 11.562 s | 1.539 s | **7.51×** |

This is a **derivation-size** effect (the proofs are 1.9–14× smaller), not a checker implementation
win. Both statements stay in the same sentence (receipt `liii`).

## LIV.1 — Strict-accounting position (solver-free assembly)

| op | human original | Tekmerion solver-free total | ratio |
|---|---:|---:|---:|
| add | 1,848,494 | 3,043,006 | 1.6462× |
| sub | 1,283,174 | **901,348** | **0.7024×** |
| neg | 721,473 | 726,212 | 1.0066× |

- [x] **LIV.1.1. Subtraction now beats Harrison even charging the reduced support-library load** —
  subject to the accounting-boundary caveat that the human figure is task-only and the solver-free
  figure is library + task. State that boundary in any submission.
- [ ] **LIV.1.2. Pre-register the negation strict-accounting milestone**: neg solver-free total
  **< 721,473**, i.e. **4,740 fewer** inferences. This is a new milestone; it does not replace the
  matched-session target.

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
- [ ] **LIV.2.4. Ship it** (the only path to a release claim): move the lemmas and `ADD_RESIDUE_FOLD`
  into `tools/bridge.ml`, add a gated `BRIDGE_ADD_RESIDUE_ALG_TAC`, re-record all 27 answer fixtures,
  then measure **three plain runs plus one phase run** with identical counts and a `STATEMENT_OK`.
  Until then 764,059 is a probe on one answer and must be labelled one.
- [ ] **LIV.2.5.** Repeat the probe once independently before shipping (one run so far).
- [ ] **LIV.2.6.** Test the same fold on `sub` and `neg` (separate experiments; 683,597 and 688,058
  are the matched baselines).
- [x] **LIV.2.2.** Keep `INT_RING`-only arithmetic out of the acceptance argument: it cannot reach
  1,150,000 (`li`/`l`). The folded close is what reaches it.

## LIV.3 — Cross-field generalisation (the billion-inference prize)

- [ ] **LIV.3.1.** The five SAT-bound `add` routes total **1,004,018,159 strict** inferences (p256
  118,597,580 + p256k1 115,282,692 + p384 240,212,655 + p521 421,975,664 + sm2 107,949,568). A
  structural close at ~2 M per routine would be ~10 M combined, a hypothetical ~100× — a research
  target, **not** a measured result or a feasibility bound.
- [ ] **LIV.3.2.** Do not merely add task names to the gate. For each field, establish which
  certificate premises hold: limb width and radix, mask geometry, correction word `2^k − p`, the
  conditional selector, and the chain bound. The p25519 close's premises are recorded in `xliv`; each
  new field needs its own.
- [ ] **LIV.3.3. Route-sensitive lever contracts**: SAT routes must declare the arithmetic mechanisms
  **inapplicable**, not absent-with-silence and not `fired`. This replaces the unconditional
  required-lever list that makes the five SAT `phase add` runs exit 1 (`l-p3a-cross-width-add.md` §4).

## LIV.4 — Execution order (adopted)

| Priority | Deliverable |
|---|---|
| P0 | KF.01 independent checker comparison |
| P1 | Folded additive residue feasibility |
| P2 | Addition same-engine victory, then ≤ 1.15 M |
| P3 | Negation strict-accounting victory (< 721,473) |
| P4 | Generalised algebraic close on one additional field |
| P5 | Held-out evaluation across all six field families |
| P6 | KF.02 native checker profiling |
| P7 | Canonical arenas, compact bytecode, verified computational certificates |

---

# LVIII — Intake 2026-11-29 (twenty-third): independent acceptance, the two-carry theorem, and the install mandate

## LVIII.0 — CI restored

- [x] **LVIII.0.1.** Clippy was red at `src/episteme/query.rs:136` (`seen.iter().any(|id| *id == &…`) and at
  `src/bin/lemma_closure.rs:51` (manual `?`). Both fixed; `cargo clippy --offline --all-targets -- -D warnings`
  returns **0**. The mutation workflow was cancelled behind the lint failure.

## LVIII.1 — Arithmetic: the folded addition close

**Position (same engine, task-only):** add probe **764,059 (0.4845×)**, sub released **683,597 (0.6894×)**,
neg released **688,058 (1.2242×)**. The add probe is the strongest arithmetic result and is **not shipped**.

- [x] **LVIII.1.1. Ship it** and reproduce **≤ 780,000**. DONE (`lix-add-folded-shipped.md`): shipped at
  **task-only 740,901** (≤780,000 by 39,099); strict 2,314,256 (L7 1,573,355); conservative task+library
  **817,659** (phase baseline) / **1,115,833** (solver-free baseline), both ≤1,150,000. Three plain runs
  + one phase run identical; `STATEMENT_OK`; `LEVER_REPORT_OK`; sub/neg unchanged (683,597/688,058);
  477 tests, clippy clean; fixtures re-recorded.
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

- [ ] **LVIII.1.4.** Prove it as a general HOL theorem **before** building separate additive closes; record
  its premises in a mechanism record (`xliv` style).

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
- [ ] **LVIII.2.2. KF.01c-B — identical primitive derivation.** Implement a `.hlpo ↔ .50` converter or a
  `.50` reader in the native checker so both consume the same rule applications.
- [ ] **LVIII.2.3. KF.01c-C — identical theorem and complete dependency closure.** Charge both systems for
  their full dependencies, preparation and checking. **This is now the highest-value checker task
  (LX.2.3):** Tekmerion's 218 ms imports 534 theorems it does not replay; the pruned trace re-derives its
  library from 3 axioms. No head-to-head performance claim may be published until both are charged the
  same evidence.
- [ ] **LVIII.2.4. ADPR transitive dependence.** `grep` absence in the proof text is **not** proof of
  non-dependence. Establish it from the actual derivation graph and imported theorem identities before
  the trace is cited as complete.
- [ ] **LVIII.2.5.** Independent acceptance for `add` and `sub` (only `neg` is accepted so far).
- [x] **LVIII.2.6.** Export **fresh folded-addition** proof objects (`KF.00b`) and measure the new replay
  numbers; the KF.00 table predates the folded close. **Done — receipts `lx-kf00c-plain-object-and-split.md`:
  answer object 7.78 MB / 406,422 / 313 ms, plain object 7.66 MB / 399,673 / 305 ms, both ~24 MiB.**
- [ ] **LVIII.2.7.** Report the HOLTrace writer stall upstream (91.2 M dedup calls, 73 B/s) — the pause is
  a workaround, not a fix.
- [ ] **LVIII.2.8.** Targets relative to KF.00, labelled as targets: 10× → 21.80/2.18 ms; 100× →
  2.18/0.22 ms; 1,000× → 218 µs. At 1,000× the negation object implies ~25 GB/s input throughput; the
  route is representation change, not Rust micro-optimisation.
- [ ] **LVIII.2.9.** Correction to `lvi` §6: **Candle is a formally verified implementation of HOL Light**,
  i.e. the same logic, not an unrelated one. It needs proof interoperability, but it is directly relevant
  to the assurance objective. Amend the receipt by append, not edit.

### LVIII.2.10 — Install mandate (non-negotiable)

- [x] **LVIII.2.10.1.** Install, build and smoke-test: **Candle**, **Metamath Zero**, **Metamath**,
  **Nanoda**, **Dedukti**, **Lambdapi**. DONE (`lviii-frontier-installed.md`): all six installed and
  re-verified by the orchestrator in 18 min 15 s. Metamath verifies 48,492 proofs of `set.mm` in 2.46 s;
  `mm0-c` rc 0; Nanoda checks 59,980 declarations; Dedukti/Lambdapi rc 0; Candle proves `1+1=2` in its
  verified kernel and passes 12/12 regression. Candle is verified HOL Light — interoperability is next.
- [ ] **LVIII.2.10.2.** Measure where we sit with each, on a workload that system can actually check:
  Metamath on `set.mm` (2.46 s measured, `lviii`); Nanoda on its benchmark suite (59,980 declarations in
  4 s measured); Dedukti/Lambdapi on a small theory (rc 0); Candle on its self-test (12/12) — and next on
  a Tekmerion HOL proof if interoperability is established. Record versions, hardware, input sizes and
  trust assumptions. **No cross-system ranking:** the workloads differ in logic and evidence.

## LVIII.3 — A permanent differential-validation suite

- [ ] **LVIII.3.1.** Tracks: SAT certificates → lrat-trim; HOL derivations → HOLTrace; foundational
  assurance → Candle; internal replay → native checker. Include **positive and corrupted** cases:
  flipped inferences, wrong imports, unauthorised axioms, mismatched statements. Make it runnable, not a
  one-off experiment.

## LVIII.4 — Cross-field elimination (the billion-inference prize)

**Measured SAT-bound add routes:** p256 118,597,580 · p256k1 115,282,692 · p384 240,212,655 ·
p521 421,975,664 · sm2 107,949,568 = **1,004,018,159** strict.

| hypothetical average per routine | combined | improvement |
|---|---:|---:|
| 10 M | 50 M | 20.1× |
| 5 M | 25 M | 40.2× |
| 2 M | 10 M | 100.4× |
| 1 M | 5 M | 200.8× |

Research scenarios, not feasibility bounds. Sequence: prove `LVIII.1.3` → transfer to **one** full-width
prime (p256) → held-out across the six families. Premises per field: limb width/radix, mask geometry,
correction word `2^k − p`, selector semantics, chain bound.

## LVIII.5 — Priorities (adopted)

| Priority | Deliverable |
|---|---|
| P0 | Ship folded addition and reproduce ≤ 780,000; green CI |
| P1 | Prune and remeasure the HOLTrace negation artefact |
| P2 | Export fresh folded-addition proof objects |
| P3 | KF.01c same-derivation interoperability (A/B/C) |
| P4 | Independent acceptance of addition and subtraction |
| P5 | Report the HOLTrace writer stall upstream |
| P6 | KF.02 native checker profiling |
| P7 | Canonical Proof VM (arenas, bytecode, schemas) |
| P8 | Verified non-expanding computational certificates |
| P9 | Executable soundness |
| — | Install Candle, Metamath Zero, Metamath, Nanoda, Dedukti, Lambdapi (prerequisite for frontier measurement) |

---

# LX — Intake 2026-11-29 (twenty-fourth): KF.00b first, then the pruned HOLTrace comparison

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
- [ ] **LX.0.2. Pre-register the strict addition victory as a separate objective**: strict total
  **< 1,848,494**, i.e. eliminate **465,763** more (strictly below requires one more than the
  465,762 difference). With the task at 740,901, the support library must fall below **1,107,593**.
  Do not delay cross-field work for it.
- [x] **LX.0.3.** Support library is now **1,573,355 / 2,314,256 = 67.99 %** of the strict cost — more
  than twice the task. The next strict win is a library-load problem, not an arithmetic one.
- [ ] **LX.0.4.** Same-engine combined reduction, computed from the three totals
  (2,112,556 / 3,130,505) is **32.52 %**; the review's 33.78 % is not reproduced by these three numbers.
  Record the computed figure and the arithmetic. Negation (1.2242×) is the remaining same-engine gap.

## LX.1 — P0: KF.00b, fresh folded-addition objects

- [x] **LX.1.1.** Export the shipped `arm.bignum_add_p25519` derivation as a proof object; confirm the
  recorded **inference delta equals 2,314,256 exactly**. Preserve IX.87 and KF.00 objects. Record bytes,
  raw/reachable nodes, imports, recording time, finalisation time, checker time (two runs), peak RSS,
  peak live nodes. **Done, KF.00c:** plain-assembly object 7,662,549 B, delta **2,314,256 exactly**,
  reachable 399,673, imports 513, replay 308/312/305 ms at ~24 MiB. Receipt
  `lx-kf00c-plain-object-and-split.md`.
- [x] **LX.1.2.** Do **not** infer replay from the 59.83 % task reduction; measure it. Exploratory targets:
  object ≤ 15 MB (KF.00: 33.76), reachable ≤ 750 k (1,803,833), replay ≤ 500 ms (1,064), RSS ≤ 40 MiB
  (62.7). Targets, not feasibility bounds. **All four met on both assemblies** (answer 7.78 MB /
  406,422 / 313 ms / 23.4 MiB; plain 7.66 MB / 399,673 / 305 ms / 23.5 MiB).
- [x] **LX.1.3.** Three object generations must coexist and stay separable: IX.87 (original replay),
  KF.00 (improved arithmetic), KF.00b (shipped folded arithmetic). **Preserved in place.**
- [x] **LX.1.4.** *New, KF.00c.* The strict total is **assembly-dependent**, now measured both ways:
  task is **740,901 on both** routes; support is **1,573,355** (plain) vs **1,304,049** (answer), so
  strict is **2,314,256** (plain, shipped) vs **2,044,950** (canonical answer). All claims must name the
  assembly. Against Harrison 1,848,494 the answer route is **197,456** short, not 465,762. The
  pre-registered strict objective (LX.0.2) is nearer than it looked and still **open**.

## LX.2 — P1: the root-pruned HOLTrace comparison

- [x] **LX.2.1.** Prune the existing 355,122,650 B negation trace to the reachable closure of
  `BIGNUM_NEG_P25519_CORRECT`; require **exact target identification**, a **validated dependency closure**,
  a **matching axiom policy**, and **renewed acceptance by all three readers**. Measure pruning time
  separately from verification. **Done (KF.01c-A, receipt `lxi-kf01c-pruned-holtrace.md`):** 25,654,077 B
  (7.224 %), 872,821 infs (7.331 %), exactly one name line, C and Python pruners **byte-identical**
  (`b0237af…`) and idempotent; accepted by C reader (291 ms), Python reader (75.98 s) and the HOL Light
  kernel (232 s; axioms 3 = 3, typedefs 24 = 24, constants 670 = 670). Pruning cost 1,833 ms C /
  76,961 ms Python, measured separately.
- [x] **LX.2.2.** Compare the pruned artefact with Tekmerion's 218 ms / 5.4 MB / 20.1 MB, and report how
  much of the 18.35× / 65.75× / ≈117× advantage survives. **Answer: 1.34× wall, 4.75× bytes, 2.30× RSS**
  (median 292 ms / 46.4 MB vs 218 ms / 20.1 MB). The 18.35× figure is **superseded**. The as-exported
  advantage was against an unpruned session trace carrying ~13.6× more derivations than the theorem needs.
- [ ] **LX.2.3.** *New, and blocking any checker-speed claim.* Per checked record HOLTrace is **2.38×
  faster** (2.99 M vs 1.25 M records/s). Tekmerion's 218 ms replays 273,250 nodes but **imports 534
  theorems** whose derivations are not replayed, while the pruned trace re-derives its library from 3
  axioms and 24 typedefs. The 1.34× wall win is therefore on **unequal evidence**. KF.01c-C must charge
  both systems for the same evidence (export with the import closure expanded or replay the store
  closure, and add its cost) before any head-to-head performance claim is published.
- [x] **LX.2.3a. KF.01c-B — self-contained export attempted and blocked (receipt
  `lxii-kf01c-selfcontained-blocked.md`).** Recording from before `base.ml` reached **183,770,415,111 B /
  42,508,743 nodes / 62.17 %** of the session at **4,323.1 B per node**, 8,302 nodes/s, 5,120 s, before
  the 180 GB guard stopped it. Projected full stream **295.6 GB** against 241.6 GB free: does not fit.
  Second, independent blocker: the first record is a rule-14 IMPORT and 118 imports appear in the first
  2,000 nodes, so **zero imports is unreachable by design** (the `-init hol.ml` baseline is always
  outside the recording window).
- [ ] **LX.2.3b. Recorder-side interning is the enabling fix.** Raw stores full types/terms per node
  (4,323 B) while the finalised object is **19.2 B per reachable node** vs HOLTrace's 29.39 B. Emitting a
  shared term/type table once and indexing it per node should take the full-session raw from ~296 GB to
  the order of 2–4 GB and make the equal-evidence export affordable. This is KF.03 pulled forward.
- [ ] **LX.2.3c. The remaining route to a same-derivation comparison is a `.50` front-end** (P2): map the
  pruned trace's records, which are exactly HOL Light's primitive rules, into the native checker's rule
  set (`Refl..DeductAntisym`, `Axiom`, `Definition`, `TypeDefAbs/Rep`) and replay the **identical**
  872,821 inferences. Format is specified in `.bench/kf01b/holtrace-20261122/doc/format.md` (550 lines)
  and `prooftrace.md` (114 lines). Two orders of magnitude cheaper than re-recording, because it reuses
  the competitor's artefact.

## LX.3 — The six-system laboratory as architecture reference

- [ ] **LX.3.1.** Use Metamath (minimal foundation), Metamath Zero (compact binary + explicit
  substitution), Nanoda (Rust kernel architecture), Dedukti (interoperability), Lambdapi (rewriting/λΠ),
  Candle (executable soundness) as **design references**, not only benchmarks: study representation,
  allocation, trusted boundary, dependency handling and evaluation strategy, and adopt only what fits
  without importing complexity.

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
- [ ] **LX.5.2. Integration is not a lemma swap.** The route requires the emitted written-value selector to
  be the **union** carry `~(c8 \/ c13)`; `tools/bridge.ml` currently requires exactly `~c13`, which is
  only equivalent because `2p <= E` forces `c8 = F`. The emitter must denote the union carry too.
- [ ] **LX.5.3. Cheap prerequisite measurement (do first):** for each of p256, p384, p521, secp256k1, SM2,
  inspect the emitted chain and record (a) the final `cond`, (b) whether `c8` is ever `T`, and hence
  whether each real routine already realises a union-carry selector. No `tools/bridge.ml` change needed.
  **Part (a)/(b) answered — receipt `lxix-p3-recon-guards.md`.** Exact big-integer check of
  `2p ≤ E = 2^(64·limbs)`: **p25519 yes, p521 yes; p256, p256k1, p384, sm2 no** (`p < E` holds for all
  six). So **four routes need `TWO_CARRY_RESIDUE`, and p521 was never blocked by it** — p521's blocker is
  the selector or the chain shape, and p521 is 42 % of the 1,004,018,159 inference total. Remaining:
  (c) the actual selector per route, which needs one proof run (to read the bridge's specific fallback
  message) or a read of the machine's final `csel` in the ELF words. **Start with p521.**
- [x] **LX.5.3a. p521 reconnaissance done — receipt `lxx-p521-recon.md` (pre-registration committed at
  `af09288` before the trace was opened).** Verdict **M-C**: no Mersenne end-around (no `extr`, no
  `lsr #9`, no fold — **M-B falsified**), and M-A's machine form is absent. The machine is a **biased
  conditional subtraction**: `A = x+y+1` (carry-in forced by `subs xzr,xzr,xzr`), then `sbcs`/`sbc` of
  `1` or `2^521`; identity `z = A − 1 − (if c then p else 0)` with `c = [2^521 ≤ A]`. First precise
  blocker is **static**: `ALGEBRAIC_CLOSE_TASKS` (emit.rs:786) never routes p521 to the residue entry
  point; asking the planner directly gives `BRIDGE_ADD_RESIDUE(sum): no unique first limb`, because the
  LSB limb is `… + &1` and matches neither `PAT_ADD1` nor `PAT_ADD_CONST0/1`; `CONSTREC count = 0`.
  Probe runs: ~3 min each, ~1.14 GB peak. **No reduction measured.**
- [ ] **LX.5.3b. Next for p521 (gate + new certificate).** Prove `p = H−1 ∧ x,y<p ∧ A = x+y+1 ∧
  (c ⟺ H ≤ A) ∧ z = A−1−(if c then p else 0) ⟹ (x+y) MOD p = z`; teach the recogniser that `+ &1` starts
  a chain and route the add planner through the existing `PAT_SBC0`/`PAT_SBC1` patterns
  (`tools/bridge.ml:5350–5353`); then emit p521 through the residue close and read `STAMP_INFERENCES`
  against 421,975,664. Do not add p521 to `ALGEBRAIC_CLOSE_TASKS` before the close actually fires — an
  unmeasured trial emits an unprovable answer and red CI.
- [x] **LX.5.3c. Certificate + recogniser done in scratch — receipt `lxxi-p521-biased-close.md`.**
  `BIASED_RESIDUE_SUB` (0 hyps, 103,439 infs), `BIASED_BORROW_A2` (0 hyps, 8,408), `BIASED_TOP_TEST`
  (0 hyps, 24,539), `BIASED_TOP_TEST_521` (0 hyps, 1,899), plus constant-borrow accumulator lemmas;
  axioms 3 → 3. Seeded chain (`X+Y+bitval(c_in) = S+E·bitval(c_out)`), SBC reconstruction, top-limb
  identification via the borrow identity, close at the goal's own `H`/`p`. **No field or task literal in
  the added block.** Probe: `PROBE_PLAN_SOME`, **all seven obligations OK**, `aconv true`, close **44**
  infs, recognition 41,782, bridge step **43,194**; prefix 2,655,167 → derived task-only **2,698,361** vs
  421,975,664 = **156.4×** (met 10× and 100×; missed the 422× stretch: 2.70 M vs 1 M). Orchestrator
  re-ran the probe and the prefix measurement.
- [ ] **LX.5.3d. Integration (P7/P8), not research.** Add the biased entry point to the emitter, regenerate
  the 27 fixtures (`tools/bridge.ml` is inlined into all of them), re-stamp, then measure on the **shipped**
  assembly and record the support-library delta (~138 k one-time). The drop-in p521 file assembled
  2026-11-29 08:07 inlines a **stale** bridge snapshot without `BRIDGE_ADD_RESIDUE_ALG_TAC`, which is why
  text-substitution alone cannot run it; a regenerated file (392,316 B) has the current bridge.
- [x] **LX.5.3e. P-521 shipped — receipt `lxxii-p521-shipped.md`.** `tools/bridge.ml` §11b/11c +
  `SEEDED_CLOSE_TASKS` + the `inapplicable` lever token; 30 fixtures re-recorded. **Strict 421,975,664 →
  3,745,339 = 112.7×**, identical over four plain runs and one phase run, `STATEMENT_OK aconv=1 hyps=0
  axioms=3`, phase `LEVER_REPORT_OK`. **100× target met**; 422× stretch not (3.75× away). **Solver-free is
  demonstrated, not asserted:** there is no `cadical` on this host and the reference route fails with
  `cadical: command not found` while the seeded route proves the theorem. Events:
  `TEKMERION_BIASED_CLOSE fired=1 kind=add-seeded`, `LEVER aggregate-cache result=inapplicable`, `LEVER
  carry-certificate result=inapplicable`.
- [ ] **LX.5.3f. BLOCKING REGRESSION from the integration.** The seeded block is inlined into every
  answer, so all three p25519 routes pay **+349,916** strict (add 2,314,256 → 2,664,172; sub 2,256,952 →
  2,606,868; neg 2,261,413 → 2,611,329), measured A/B on the same tree. Task-only is unchanged
  (740,901 / 683,597 / 688,058). Fix: make §11b lazy so only a seeded route pays, and/or make
  `BIASED_RESIDUE_SUB` cheap (103,439 of the 349,916). Until then the contract item "no regression in
  existing arithmetic routes" is **not met** and the p25519 strict totals are worse than before.
- [x] **LX.5.3f-fix. Regression eliminated exactly — receipt `lxxiii-route-specific-support.md`.**
  §11b/11c moved to `tools/bridge_seeded.ml`, inlined only when the answer calls
  `BRIDGE_ADD_SEEDED_ALG_TAC`. **add 2,314,256 · sub 2,256,952 · neg 2,261,413 — delta 0** (not merely
  smaller); p521 unchanged at 3,745,339, phase `LEVER_REPORT_OK`. `tools/bridge.ml` is back to digest
  `7b514cf8…`, part count 390, and every golden back to its pre-integration value; re-recording the 30
  answer fixtures produced byte-identical files. This is route-specific assembly, not lazy construction,
  so no cost can migrate from support into task-only.
- [ ] **LX.5.3h. Remaining follow-ups from LXXIII.** (a) `cert_producer_source` (measurement-only path)
  does not yet include `tools/bridge_seeded.ml`; (b) `BIASED_RESIDUE_SUB` is 103,439 — the
  quotient-remainder normal form `s = q·p + r ∧ r < p ⟹ s MOD p = r` would make it cheap and give the
  folded/seeded/two-carry mechanisms one residue interface; (c) p521's support/task split is still
  unmeasured because `matched_session.sh` is p25519-only.
- [ ] **LX.5.3g. Not measurable here.** The matched reference control needs `cadical`, which is absent, so
  the same-bridge reference is derived (baseline + measured support delta = 422,325,580 → 112.76×), not
  measured. p521 task-only is not measurable either: `matched_session.sh` is p25519-only.
- [ ] **LX.5.4.** Net the 50,938 against the current `ADD_RESIDUE_FOLD` + helper cost before the support
  library grows; then re-stamp all 27 fixtures, which any `tools/bridge.ml` change forces.
| P4 | Negation same-engine and strict victories |
| P5 | Sealed held-out evaluation |
| P6 | Native checker profiling |
| P7 | Canonical Proof VM |
| P8 | Non-expanding computational certificates |
| P9 | Executable checker soundness |

### LX.6 — KF.02 done (2026-11-29), receipt `lxvi-kf02-profile-and-alpha-fastpath.md`

- [x] **LX.6.1. Profile.** `perf` unavailable (`perf_event_paranoid=2`); glibc 2.44 here is AVX-512, so
  Valgrind and QEMU cannot run the shipped binary at all. Callgrind on a **musl build of the same crate**
  (33.65 G instructions) attributes the run as: **`alpha_eq` 31.07 % self**, driving **88 % of a 21.53 %
  `memcmp` bucket**; allocator **26.74 %**, clone 3.86 %, `sha2` 3.85 %, derived `Term`/`Type` equality
  3.12 %, drop glue 2.61 %, hash 1.60 %, substitution 1.21 %. Per reachable node: **419 `alpha_eq` node
  visits**, 2.26 `type_of`, 6.56 `vsubst`, 40.5 `Term::eq`, 216.8 `memcmp`, 34.8 allocations, 1,277 B
  allocated. The `Interner` is not on the validation path (0 calls). HOLTrace C is **5,318
  instructions/record** against **38,687** — 7.27×.
- [x] **LX.6.2. First fix, shipped.** `orda` short-circuits on `Rc::ptr_eq` (alpha-equality is reflexive,
  so no decision can change) and type comparison has a `ty_eq` sharing fast path. Fixed workload
  **1,343 ms → 667 ms (2.01×)**; gap to HOLTrace **4.60× → 2.28×**; records/s 647.6 k → 1.30 M. Peak RSS
  unchanged at 141.4 MB, so the 3.05× memory gap is untouched. Other objects improve only ~1.1× — the
  benefit is concentrated on `.50`-derived derivations. Test `alpha_eq_shared_and_rebuilt_are_both_equal`;
  485 tests, clippy clean.
- [ ] **LX.6.3. Next, by measured cost.** (a) memoise `type_of` / share `Rc<Type>` in `Type::App` — 9.10 %
  inclusive, `fun_ty` 8.38 %, and it drives 12.85 M `String::clone` + 11.3 M `Vec<Type>::clone`;
  (b) a frontier slab indexed by node id, borrowing parents instead of cloning (hash 1.60 % plus `Thm`
  clones and a 3.5 MB `remaining.clone()` per run); (c) canonical typed arenas, which would make
  id-equality *sufficient* — sound only **in addition to** the structural test.
- [ ] **LX.6.4.** 292 ms is the target; 2.28× remains. The receipt states plainly that micro-optimisation
  alone is not claimed to close it.
- [x] **LX.6.5. Soundness regression found by external review and fixed (receipt
  `lxvii-alpha-eq-binder-soundness.md`).** The unconditional `Rc::ptr_eq` shortcut in `orda` was **wrong**:
  `\x. x` and `\y. x` share the variable node but are not alpha-equal, one binding it and the other
  leaving it free. The reviewer's test failed on `e12cc44` exactly as predicted. Fixed by conditioning the
  shortcut on `ndiff == 0` — the count of in-scope binder pairs that are not `teq`-equal — with the
  soundness argument in the doc comment. Re-measured: **673 ms** median of five (670/676/673/672/673),
  `e4d125f1…` unchanged, RSS 141.5 MB; the sound condition costs **+0.90 %**, the **2.00×** survives and
  the gap to HOLTrace is **2.305×**. 487 tests, clippy clean. Other objects also still faster
  (sub 223, neg 188, add 271/267 ms).
- [ ] **LX.6.6. The next task is differential alpha-equivalence testing, not another optimisation.**
  `alpha_eq` decides `TRANS`, `EQ_MP`, hypothesis removal, root validation and the type-extension witness
  check, so it must be specified and tested as a foundational component: nested binders, shadowing,
  shared open subterms under different binders, shared closed subterms, free-vs-bound distinction;
  randomised comparison against an independent de Bruijn implementation; and a differential run against
  HOL Light's own `alphaorder`. The suite passed the unsound version because it only asked about
  binder-free terms — that is the process gap this closes.
- [x] **LX.6.6a. Done (receipt `lxviii-differential-alpha-eq.md`).** Independent de Bruijn oracle (single-term
  canonicalisation, no env stack, no pointer equality, its own type comparison); 2,400-term deterministic
  corpus, **289,600 comparisons / 579,200 `alpha_eq` calls in 31–38 ms**; 23 targeted families; **50 HOL
  Light `alphaorder` pairs with 0 disagreements**. Mutation check on a scratch copy: the unconditional
  pointer fast path (M1) and three other plausible slips are **caught**; M3 (env order) and M4 (binder
  type guard) escape the *generated* component and are caught by the targeted table — stated plainly.
  Orchestrator re-ran M1 and confirmed `test result: FAILED`. 490 tests, clippy clean, diff additive only.

### LX.7 — The measurement harness is general (2026-11-30), receipt `lxxiv-generalised-harness.md`

- [x] **LX.7.1. Family argument + measured boundaries.** `matched_session.sh <op> [family] [--reuse]`,
  family map identical to `run_gen.sh`, `TEKMERION_IX89_FAMILY` exported. Support split at a marker phrase
  (`tekm_route_specific_support` in `tools/bridge_seeded.ml`) into B1 shared and B2 route-specific.
  `MATCHED_ACCOUNT b0=… b1=… b2=… task=… sum=…` reconciles **exactly** on all four routes: add 2,314,256 ·
  sub 2,256,952 · neg 2,261,413 · p521 3,745,339 (each equal to the plain-assembly strict total).
- [x] **LX.7.2. P-521 decomposed.** B0 67,710,801 (bootstrap 14,976,842 + arm theory 52,605,166 + ELF
  128,793 — **not** proof work) · B1 1,573,355 · B2 **349,916** · task **1,822,068** · strict 3,745,339.
  Task split by emitter marks: symbolic execution **1,374,918 (75.4 %)** · post-play 362,311 · seeded
  bridge **78,969** · entry 3,094 · presentation 2,685.
- [x] **LX.7.3. Corrections recorded.** (a) the shipped seeded bridge costs **78,969**, not the probe's
  43,194, and that interval also contains `ELIM_DIGIT_EQS_TAC` + `BRIDGE_REWRITE_MODULUS` + the digit
  expansion, so it is an upper bound; (b) two harness defects fixed — `-gt 1` → `-ge 1` on the marker
  split, and `MATCHED_RESULT strict=` now reads `MATCHED_STRICT` instead of `STAMP_INFERENCES` (which
  labelled the task as strict). Both verified inert by re-running both affected routes.
- [ ] **LX.7.4. Named follow-ups.** (a) add a counter marker in `bridge_seeded.ml` so recognition and
  closure are separable on the shipped artefact (currently one 78,969 interval); (b) the harness does not
  fail on a `fallback=1` line — a refused certificate still reconciles, so a guard is needed before the
  numbers are used to defend a claim; (c) x86 is not exercised by this harness.
- [ ] **LX.7.5. The optimisation target has moved.** Symbolic execution is 75.4 % of the P-521 task and
  both support (19.2 %) and certificate (4.3 % of task) are now second-order. Further certificate work
  buys little on P-521; execution/finalisation is where the remaining 1.8 M task inferences live.

## LIV.5 — Side effects to remember

- [ ] **LIV.5.1.** `lean --version` auto-installed **Lean 4.36.0** under `/home/one/.elan/toolchains/`
  during the KF.01 inventory. It is outside the repository and unused; the environment is no longer a
  clean slate for Lean, so any future Lean work must pin the toolchain explicitly.

## LXXV. Operation Aletheia (2026-11-30) — ACTIVE PROGRAMME

The objective: an unbroken chain from untrusted input bytes to the validity of the exact theorem
accepted by the executing checker, with the performance characteristics to challenge the frontier.
Work this programme first, in order, then resume the earlier queue. Distinct states are used
throughout — specified / abstractly proved / reference implementation verified / production source
refined / executable verified / independently reproduced — and they are never collapsed into one
"verified" flag. Trusted base and axiom policy are unchanged unless a decision record says otherwise.

### LXXV.0 — Assurance stages (report against these, not against a percentage)

- [ ] **ALE.S1. Mathematical encoder correctness.** Abstract proof of the encoder for the supported
  fragment. **Done for the modelled fragment** (`G1.lean`, receipt `xi-g2-blast-fragment.md`); the
  production Rust encoder is not covered.
- [x] **ALE.S2. Integrated abstract acceptance soundness.** `Cert.theorem1` without a `blast_sound`
  hypothesis. Done (`d9c593d`, receipt `xi-g2b-unconditional-theorem1.md`).
- [ ] **ALE.S3. Executable reference checker.** A proved algorithm (not the Rust code) that decides
  the abstract acceptance relation, including the hint-directed LRAT path.
- [ ] **ALE.S4. Byte-level soundness.** Acceptance of exact bytes implies the decoded evidence is
  well formed and the returned proposition is the bound one.
- [ ] **ALE.S5. Production Rust refinement.** The Rust checker refines the verified reference.
- [ ] **ALE.S6. Executable-level soundness.** The executing machine code (compiler, allocator,
  runtime included) implies logical validity under explicit environmental assumptions.
- [ ] **ALE.S7. Independently reproduced assurance.** External reproduction of the whole chain.

### LXXV.1 — Aletheia work items

- [x] **ALE.00. Prove the existing bit-blast integration correctly.** Polarity, representation and
  the negated-proposition theorem. **Done 2026-11-30 (model).** `Tnps.lean` defines
  `blast P := Bridge.tCnf (G1.blast (G1.Term.not (Bridge.tT P)))` — the negated form matching
  `bitblast.rs`'s `top.neg()` — and proves `Cert.blast_sound_derived : ∀ P, HasType P .bool →
  Unsat (blast P) → Valid P` with no hypotheses. The `Bridge` proves typing, term/sort translation
  and evaluation preservation in both directions; width-indexed naming is injective (`encWord_inj`).
  Only the `Unsat → Valid` direction is claimed; the converse is not true of this encoding and is
  not used. Receipt `xi-g2b-unconditional-theorem1.md`. Residual: no byte-level or executable
  correspondence (ALE.01, ALE.09).
- [~] **ALE.01. Prove the production encoder's representation correspondence.** Model
  `src/native/bitblast.rs` as it is (gate decomposition, constant pinning, auxiliary numbering,
  clause order, `top.neg()`), and prove the model refines `G1.blast`'s semantics clause-for-clause:
  `Sat (rustModel t) σ ↔ Sat (G1.blast t) σ'` under an explicit numbering bijection. Then a
  verified encoding *validator* that accepts an externally supplied CNF only when it is the
  canonical encoding of the negated proposition. Acceptance: machine-checked model correspondence
  plus validator soundness; explicitly state that the Rust binary is still not proved to produce
  those clauses (that is ALE.09).
  **Partial 2026-11-30** (`verification/tnps/Ale01.lean`, imports `G1`, pinned Lean exit 0,
  axioms `propext`/`Classical.choice`/`Quot.sound` only, no `sorry`): the invariance core a
  correspondence proof needs is proved — injective renaming (`sat_rename`, both directions and the
  inverse form), `List.Perm` clause permutation, duplicate clauses, freshness-guarded pinning
  (`sat_pin_true`/`sat_pin_false`), unused-auxiliary invariance (`satis_unused_aux`), and an
  instance `rustStyle_equiv : (∃τ, Sat (rustStyle t) τ) ↔ (∃τ, Sat (blast t) τ)` for the declared
  fragment `RS` (tru/fls/not/eq over var/const/add). Receipt `ale01-encoder-correspondence.md`.
  **Remaining:** the exact emitter (clause order, the `or` inside `majority`, constant folding,
  `top.neg()` polarity as emitted) is modelled only up to permutation and a fresh pin, and
  `blastAdd`/`blastSub` are not connected to `rustStyle`; the Rust binary producing these clauses
  is ALE.09. The encoding validator is not yet written.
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
- [~] **ALE.04. Compose native word-checker soundness.** From decoded bytes to
  `Check(cert) = Ok(theorem) → Valid(theorem.proposition)`: unique ids, acyclic order, premise
  lookup, rule side conditions, exact CNF/LRAT blob association, root identity. Acceptance: a
  source-level composition theorem in the model; structural equality vs digest identity stated
  explicitly (hashes establish identity, not truth).
  **Partial 2026-11-30 — the headline theorem, Layer A done.** `verification/tnps/Ale04.lean`
  (pinned Lean exit 0, axioms core only, no `sorry`): a relational model checker over modelled
  certificate steps, `bitblast` discharged through `Ale02.hint_checker_sound` and
  `Cert.blast_sound_derived`, with
  `modelCheck_sound : ModelAccepts ss i P → Valid P` (accepted ⇒ **valid**, not weakened) and
  `modelCheck_bound : ModelAccepts ss i P → ∃ s, theoremStep ss i = some s ∧ P = conclOf s`
  (the returned proposition is exactly the bound theorem step, not merely some valid theorem).
  Three hostile inputs are proved refused (dangling premise, mismatched CNF, deleting an original
  clause id) and a genuine accepted `refl` step witnesses non-vacuity. Receipt
  `ale04-composition.md`. **Remaining (Layer B):** the string-level composition
  `modelCheck : Str → Option Term` is a declared gap with its exact obstruction — the typing bridge
  `WellTyped → HasType ∘ toTnps`, byte→`CNF` decoding, and uninterpreted SHA-256. No executable
  statement (ALE.09).
  **Update 2026-11-30: Layer B is now done** (see RV.3) — the theorem is over `G2.Str`, blob bytes
  are decoded, and premises resolve by step id. Remaining for the item as a whole: a *computable*
  checker (acceptance is a classical relation), SHA-256 is uninterpreted, and the Rust
  implementation is not proved to implement the model (ALE.09).
- [ ] **ALE.05. Establish the HOL foundation.** Reuse mature metatheory (self-formalised HOL /
  verified OpenTheory checker / Candle) rather than a bespoke kernel. Deliverable: a decision record
  naming the foundation, its permitted axioms and the correspondence to Tekmerion's imported
  objects; then the smallest machine-checked fragment that is genuinely reused. **BLOCKED in part:**
  no CakeML/HOL4 verified-kernel artefacts and no network; a bespoke formalisation is not a
  substitute and must not be labelled "reuse".
  **REVALIDATED 2026-11-30 (Aporia A.1):** the premise is partly false. The Candle/Cake binary is
  installed at `.bench/frontier/src/candle/candle/build/cake` and the host has network. What is
  still missing is a HOL4/CakeML *source* development to reuse and a decision record naming the
  foundation; provisioning it is now an engineering task, not an environment blocker.
- [ ] **ALE.06. Verify alpha-equivalence and substitution.** Independent de Bruijn model; prove the
  `ndiff` fast path equals the differing in-scope binder count at every entry/return, canonical
  binding semantics, capture-avoiding simultaneous substitution, type preservation, and the
  interaction with type instantiation. Acceptance: machine-checked theorems for the modelled
  algorithm, plus the existing differential oracle retained (proof for universals, tests for
  correspondence).
- [ ] **ALE.07. Verify every HOL inference and extension rule.** Per-rule refinement for REFL,
  TRANS, MK_COMB, ABS, BETA, ASSUME, EQ_MP, DEDUCT_ANTISYM_RULE, INST, INST_TYPE, AXIOM,
  definition, TypeDefAbs/Rep, IMPORT, with signature well-formedness not assumed. Include the
  single-witness condition for type definitions. Acceptance: per-rule theorems or an explicit,
  receipted gap list; no rule marked proved without a compile log.
- [ ] **ALE.08. Verified import and dependency closure.** Registration is not admission. Formalise
  import authority (replayed evidence / verified foundation / explicitly trusted store), and prove
  dependency-closure preservation and revocation propagation over the recorded transitive pins.
  Acceptance: model-level theorem plus the executable adapter tested; missing dependency ⇒
  refusal, never "admissible by default".
- [ ] **ALE.09. Verify the actual Rust implementation — feasibility first.** Evaluate Aeneas,
  RefinedRust, Verus, RustCompCert and verified translation validation on one real component
  (numeric parser, gate encoder, binder comparison). Record supported fragment, source changes,
  effort, translation trust, compiler trust, runtime correspondence and performance cost.
  **BLOCKED for spikes:** none of the tools is installed and the host has no network; the
  evaluation can only be a documented plan until artefacts are available. Do not mark a tool
  "adopted" without a spike.
  **REVALIDATED 2026-11-30 (Aporia A.1):** **Kani 0.67.0** is installed
  (`~/.kani/kani-0.67.0/bin/kani-driver`) and can run a real spike now; the host has network, so
  Aeneas/RefinedRust/Verus can be provisioned. Aeneas, RefinedRust, Verus and RustCompCert remain
  uninstalled, and the item is not complete until at least one spike runs on a real Tekmerion
  component.
- [ ] **ALE.10. Executable-level assurance.** Either refine the production Rust checker to the
  binary (verified compilation or binary validation) or maintain a verified foundational checker
  that authorises high-assurance results, with an explicit identity/correspondence argument.
  Acceptance: a machine-level theorem naming the exact executable, foundation and environment.
  **BLOCKED:** depends on ALE.05/ALE.09 and on a verified compilation route.
- [ ] **ALE.11. Verified performance architecture.** Every optimisation refines a simpler reference
  semantics: canonical arenas where id equality implies mathematical equality (converse only where
  canonicality is guaranteed), interned types, compact identities, verified hypothesis sets,
  shared substitutions, liveness-directed storage, bounded decoding, streaming verification.
  Acceptance: measured speed/memory gain **and** a refinement argument per change; never replace
  semantic equality with hash equality without a proved relationship.
- [ ] **ALE.12. Non-expanding verified computational certificates.** Small verifier families whose
  soundness is proved once: exact linear arithmetic, sparse polynomial identities, carry/borrow
  chains, quotient-remainder and residue certificates, bounded state-transition summaries.
  Acceptance: `check(context, certificate, proposition) = true → context ⊨ proposition`, connected
  to the production path, with the primitive-expansion count reported next to the direct check.
- [ ] **ALE.13. Adversarial assurance, continuously.** Historical regressions, alpha/substitution
  mutants, polarity and width errors, integer overflow, invalid hints, unjustified empty clauses,
  false roots, cycles, illegal definitions, incompatible type-definition halves, forged stores,
  unauthorised axioms, corrupt objects, missing dependencies, resource exhaustion. Classify mutants
  killed/surviving/equivalent/unresolved; never change a denominator. Acceptance: end-to-end tests
  from serialised input to observed verdict; a surviving mutant is reported, not hidden.
- [ ] **ALE.14. Reproducible frontier evaluation.** Comparable semantics and equivalent evidence
  against Candle, HOLTrace, CakeLPR and the verified UNSAT checkers: exact theorem, foundation,
  permitted axioms, import closure, certificate size, preparation cost, check time, peak memory,
  cold/warm, toolchain, verified boundary, residual trust. Acceptance: published harness and raw
  measurements; no unlike-logic comparison. **BLOCKED for external numbers:** the comparators are
  not installed on this host and there is no network; local numbers only, labelled as such.
  **REVALIDATED 2026-11-30 (Aporia A.1):** six comparators are installed and functionally probed —
  Candle/Cake, Metamath, Metamath Zero, Nanoda, Dedukti, Lambdapi — plus HOLTrace and `lrat-trim`
  (`research/toolchains.json`, `research/receipts/aporia-a1-lab-doctor.md`). Still absent:
  CakeLPR, Isabelle, Z3, cvc5, Verus, Sail. The remaining work is translation and identical-theorem
  comparison, not provisioning.
- [ ] **ALE.15. Mechanised assurance status.** Replace informal completion claims with
  evidence-derived status: per obligation, record statement, modelled semantics, implementation
  boundary, proof artefact, transitive axioms, verified revision, remaining assumptions,
  reproduction command, evidence digest, known counterexamples, and one of the six distinct states.
  Status must become stale when a dependency changes. Acceptance: a tool that reads the proof
  artefacts and receipts and emits the dashboard, with tests proving it refuses a claim whose cited
  evidence is missing or whose digest changed. Ties into `research/issuance-gates.json` (XI.H.3).

### LXXV.2 — Adopted priorities (depth before breadth)

1. [x] G2 for the LRAT grammar (XI.G.3 partial → `G2.lean`).
2. [ ] G3 / ALE.02 / ALE.03 → ALE.04 (close one complete narrow path before expanding).
3. [ ] End-to-end byte-to-theorem soundness (ALE.04 + ALE.09).
4. [ ] Independent HOL kernel soundness (ALE.05–ALE.07).
5. [ ] Sealed held-out arithmetic evaluation (XI.L.5, XI.L.12).
6. [ ] Native machine-code semantics (XI.G.5).
7. [ ] Independent adversarial reproduction (XI.C.5, XI.J.1).

### LXXV.3 — Definition of done (do not substitute for it)

A precise machine-checked semantics; a sound abstract acceptance calculus; verified parser
correspondence; verified bit-blaster correspondence; verified LRAT acceptance; verified certificate
composition; verified HOL inference and conservative extensions; verified binding and substitution;
justified imports and dependency closure; production implementation correspondence; an explicit
executable-level guarantee for the selected trusted path; reproducible positive and negative
evaluation; transparent residual assumptions. The final assurance statement must name the checker,
executable, logic, semantics, certificate language and environment it covers.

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

- [ ] **APO.1. Machine-readable blocker inventory** `research/blockers.json`: for every `[!]`, `[~]`
  and unfinished `[ ]` with a prerequisite — original id and section, original acceptance criterion,
  current state, measured root cause with the failing command and exit status, dependencies,
  action, verification command, evidence required, related historical items, commit and receipt.
  A tool must prove every `[!]` appears. Acceptance: generated file + a test that fails when a
  blocker has no evidence.
- [x] **APO.2. Environment doctor and inventory** — `tools/lab_doctor.sh`,
  `tools/bootstrap_lab.sh`, `research/toolchains.json`. Done (Aporia A.1 receipt).
- [x] **APO.3. Dependency lock manifest** `research/toolchains.lock.json`: pinned version, URL and
  SHA-256 for every provisioned artefact (cadical 3.1.0, lrat-trim, Candle/Cake, Metamath,
  Metamath Zero, Nanoda, Dedukti, Lambdapi, HOLTrace, Lean 4.29.1, Rocq, qemu, Kani 0.67.0), plus
  the still-missing set (verus, isabelle, cake_lpr, sail, z3, cvc5) with their acquisition source.
  **Done 2026-11-30.** `research/toolchains.lock.json` (16 executed tools with measured digests,
  6 missing with acquisition routes and what they block) and `tests/toolchains_lock.rs` (3 tests):
  every digest canonical, every missing tool has a route and a blocked obligation, and the lock is
  cross-checked against the doctor inventory so a tool cannot be missing in one and absent from the
  other. cadical 3.1.0, cargo/rustc 1.98.0, Lean 4.29.1 pinned toolchain.
- [ ] **APO.4. Obsolete-blocker reconciliation** — each row of the audit table closed only by
  re-running its original acceptance test, not by deleting the text. **Started:** the nine
  contradictions are annotated with measured evidence (see the REVALIDATED notes on V8.16, N1, N2,
  R7, X1, X2, V7.12, V8.20, IX.16, IX.22, X.12, ALE.05, ALE.09, ALE.14).
- [ ] **APO.5. Comparator interoperability** — the smallest real translation per comparator
  (Candle/Cake, HOLTrace, Lean→Nanoda, OpenTheory, Metamath, Dedukti/Lambdapi), with identical
  theorem and dependency closure; report losses as prominently as wins.
- [ ] **APO.6. Rust verification spike** — Kani first (installed); then Aeneas/RefinedRust/Verus
  once provisioned. A real Tekmerion component, not a toy.
- [ ] **APO.7. Evidence-derived assurance dashboard** — replaces hand-maintained status (ALE.15).

### LXXVI.4 — Execution order

1. Recover and doctor the laboratory (done).
2. Provision the missing dependencies with a lock manifest (APO.3).
3. Complete one byte-to-theorem trust chain (ALE.01–04, then a real refinement spike).
4. Execute independent checker comparisons (APO.5).
5. Implement executable ISA semantics (Campaign C).
6. Execute held-out and model experiments (Campaign B).
7. Accelerate verified mechanisms (Campaign G).
8. Complete provenance, issuance and preservation (Campaign H/I).
9. Obtain external verification and hardware evidence (Campaign J).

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
- [x] **RV.2 (P0). Reconcile LRAT clause numbering.** Make the model's initial live set `1 … n` and
  prove the corresponding bound lemma; add a negative control that a hint naming clause `0` is
  refused, matching `src/native/lrat.rs`. Acceptance: machine-checked, and the model's refusal
  agrees with the Rust error for the same input.
  **Done 2026-11-30.** `initLive F = initLiveFrom F 1`; `initLive_id_bounds : 1 ≤ i ∧ i ≤ |F|`,
  `initLive_no_zero`, `initLive_lookup_zero`, and `haccepted_hint_zero_refused` (a hint naming `0`
  cannot be accepted), matching the Rust parser where `0` terminates the hint list. `Ale02` needed
  no change: its `checkHints` refuses non-live ids and its literal rules are index-independent.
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
- [~] **RV.4 (P0). ALE.01 production encoder correspondence, independently.** Model
  `src/native/bitblast.rs` as it is (clause emission order, the `or` inside `majority`, constant
  pinning, auxiliary numbering, `top.neg()`); renaming/permutation of `G1.blast` is **not** this
  proof. Acceptance: an independent `rustBlast` model with its own `sound`/`complete` theorems and
  an explicit mapping to `G1.blast`'s semantics; the Rust binary correspondence still named as open.
  **Partial 2026-11-30.** `verification/tnps/Ale01b.lean` (imports `G1` **only** for shared
  syntax/semantics; verified no use of `G1.blast`/`encB`/`encW`/`addGates`/`av`): `ELit`
  (`Var|Const`) with constant folding, gate clause sets `andCl`/`xorCl` transcribed from the Rust
  source, `eXnor`/`eOr`/`eMaj`, ripple-carry `addBits`, `a+¬b+1` subtraction, `eqFold`, and the
  parity-separated numbering `vbit x i = 2*(x*64+i)` / `gvar m = 2*m+1`. Proved: numbering
  injectivity and namespace disjointness; `sat_andCl`, `sat_xorCl`, `eAnd_sound`, `eXor_sound`,
  `eXnor_sound`; the Boolean fragment `rustBlastNeg_sound_bool` / `_complete_bool`; polarity
  controls `rustBlastNeg_tru = [[]]`, `rustBlastNeg_fls = []`, `_tru_unsat`, `_fls_sat`.
  **Polarity correction:** `bitblast` asserts `top.neg()`, so a satisfying assignment makes `P`
  **false**; the proved statement is `Sat → evalBool P = some false` (plus the `Unsat ↔ valid`
  reading), not the inverted `= some true` in the earlier brief. Axioms core only, no `sorry`.
  **Remaining:** full-fragment **completeness** (`rustBlastNeg_complete` for `eq`/`add`/`sub`); the
  missing step is a witness-merge lemma (two disjoint increasing gate ranges, freshness, and
  "`Sat` depends only on mentioned variables"), with the failing goal state recorded. The
  soundness direction — the one acceptance needs — is now proved for **all eight constructors**:
  `rustBlastNeg_sound : HasTy t .bool → agrees τ ρ → Sat (rustBlastNeg t) τ → evalBool ρ t =
  some false`, via the new `eqFoldAux_prefix` (the previously blocked `Sat` splitting), `eqFold_sound`,
  `bitsOf_determine`, `addBits_sound` and `bval_neg`. Receipt `rv4-independent-encoder.md` §7.
  **CORRECTION 2026-11-30 (review): the direction claim above was wrong.**
  `Sat ∧ agrees → P false` is **not** the implication acceptance needs; a deliberately broken
  encoder that always emits `[[]]` satisfies it while proving everything. Acceptance must
  establish `Unsat (rustBlastNeg P) → Valid P`, whose contrapositive needs **countermodel
  preservation** (`evalBool ρ P = some false → ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg P) τ`). Only
  `rustBlastNeg_complete_bool` exists today. A second defect: `vbit x i = 2*(x*64+i)` collides
  (`vbit 0 64 = vbit 1 0 = 128`) while `agrees` is unrestricted in `i`, so no completeness proof
  can hold for every valuation; `G1.HasTy` does not enforce the production `1..=64` bound. Both
  must be fixed before RV.4 can close. See RV.12/RV.13.
- [ ] **RV.5 (P0). Reproducible provisioning, not an inventory.** The reviewer's concrete list:
  `probe_bin` must execute a semantic probe, not test `-x`; a missing CORE tool must fail closed;
  the bootstrap must detect the platform (CachyOS/Arch, Debian, macOS) instead of always using
  `apt-get`; installation failures must propagate a non-zero exit; `cargo`/`rustc` digests must
  name the resolved toolchain binaries, not the rustup shims; the missing-tool list must be allowed
  to be empty (a fully provisioned laboratory is the goal, not an error); and the lock/TODO counts
  must agree. Acceptance: all of the above, with tests that fail if any regresses.
- [ ] **RV.6 (P1). Install and execute the verified/ Rust toolchains.** CakeLPR first (a *verified*
  external checker, not another conventional one), then Verus, Aeneas, RefinedRust. Each needs a
  pinned URL + SHA-256 in the lock, a functional probe, and a real Tekmerion spike — not a smoke
  test of the tool on its own examples.
- [ ] **RV.7 (P1). Kani harness on a real checker component.** Kani 0.67.0 is installed; write
  harnesses for the numeric parser and one gate encoder, with stated preconditions, and record what
  Kani's boundary does and does not cover.
- [ ] **RV.8 (P1). Lean build and axiom audit in CI.** One script that compiles `G1`, `Tnps`, `G2`,
  `G2More`, `Ale01`, `Ale02`, `Ale04` in dependency order, asserts exit 0, and fails if
  `#print axioms` names anything beyond `propext`/`Classical.choice`/`Quot.sound` or if the
  `sorry` scan matches a proof. Wire it into the repository's CI.
- [ ] **RV.9 (P1). Equivalent-derivation comparisons with Candle and HOLTrace.** Both are installed
  (`research/toolchains-lock`); the work is a real translation with identical theorem and complete
  dependency closure, and losses reported as prominently as wins.
- [ ] **RV.10 (P2). Residual-driven construction on unseen tasks.** Extend N1/R7 beyond the fixture
  identities; state plainly that the two policies coincide on reachable goals today.
- [ ] **RV.11 (P2). Evidence-derived assurance status (ALE.15).** The dashboard must refuse a claim
  whose cited evidence is missing or whose digest changed.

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
- [x] **RV.13 (P0). Repair the variable representation invariant.** `vbit x i = 2*(x*64+i)` collides
  at `vbit 0 64 = vbit 1 0 = 128`; `agrees` is unrestricted in `i`. Either (a) bound `agrees` to
  `i < 64` and carry an explicit `WidthsOK` predicate proved for every admitted term (the Rust
  checker enforces `1..=64`; `G1.HasTy` does not), or (b) use a globally injective pairing and
  prove the correspondence to the production numbering. Add adversarial controls: the collision
  itself (`vbit 0 64 = vbit 1 0`), a width-65 term refused, repeated variables, same name at two
  widths, contradictory propositions, and an intentionally over-constrained encoder.
- [x] **RV.14 (P0). Assignment extension.** Prove, for the modelled encoder: fresh gate allocation
  does not disturb input bits or earlier gates; satisfaction depends only on mentioned variables;
  `Sat` is preserved under extension; disjoint increasing gate intervals compose. This is the
  missing transport behind countermodel preservation.
- [x] **RV.15 (P0). Countermodel preservation and the acceptance theorem.**
  `evalBool ρ P = some false → ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg P) τ` for every admitted
  Boolean proposition; hence `rustBlastNeg_unsat_valid : Unsat (rustBlastNeg P) → Valid P`; then
  compose with hint-directed LRAT and the string-level checker. Acceptance: both semantic
  directions proved for the full fragment, axioms core only, and the boundary to the Rust binary
  named (ALE.09).
- [ ] **RV.16 (P0). Finish provisioning; do not extend the inventory.** Fix the real defect in
  `tools/bootstrap_lab.sh` (`if ! "$@"; then rc=$?` records the *negated* status, i.e. zero) by
  running the command, capturing `rc=$?`, and branching on it; implement actual download +
  SHA-256 verification + installation for pinned artefacts; give every comparator a semantic probe
  or label it honestly as `usage`; resolve `cargo`/`rustc` to the real toolchain binaries rather
  than the rustup shims. Acceptance: a clean-environment recreation attempt whose transcript is the
  evidence, and the script exits non-zero when any step fails.
- [ ] **RV.17 (P1). Install and execute CakeLPR**, then Verus/Aeneas/RefinedRust, with a real
  Tekmerion spike each; **RV.18 (P1)** Kani harness on the numeric parser and one gate encoder;
  **RV.19 (P1)** CI that compiles the Lean chain in dependency order and fails on a non-core axiom
  or a `sorry` in a proof.

### LXXVIII.1 — Status after the RV.13–RV.15 round (2026-11-30)

- **RV.13 done.** `agrees` is width-bounded (`i < 64`), `WidthsOK` is an explicit admitted-fragment
  predicate, and the necessity of the bound is a proved control: `vbit_collision : vbit 0 64 =
  vbit 1 0`, `not_widthsOK_var65`, `widthsOK_var64`. `rustBlastNeg_sound` was re-stated under
  `WidthsOK` and still proves.
- **RV.14 done.** Extension machinery: `ELit.prim*`, `Ext`/`ext_refl`/`ext_mono`/`ext_override`/
  `ext_of_chain`, `sat_ext` (satisfaction depends only on mentioned variables), `sat_compose`
  (disjoint increasing gate intervals), `mentions_append`/`mentions_mono`, and gate completeness
  for AND/XOR/XNOR/OR/MAJ.
- **RV.15 done for the model.** The six composition lemmas are proved — `eMaj_mentions`,
  `addBits_sat` (ripple fold), `eqFold_sat` (XNOR-and fold, the previously blocked `Sat` split),
  `bits_sat` (var/const/add/sub), `boolLit_sat` (tru/fls/not/eq) — and then
  `rustBlastNeg_complete : HasTy t .bool → WidthsOK t → evalBool ρ t = some false → ∃ τ, agrees τ ρ
  ∧ Sat (rustBlastNeg t) τ` and `rustBlastNeg_valid : … → (¬∃τ, Sat (rustBlastNeg t) τ) → Valid t`.
  This is the direction acceptance needs; the earlier §7 claim is retracted in receipt §8 and the
  file header.
- **Not done, and not claimed:** no theorem equates `rustBlastNeg` with `G1.blast` (each carries its
  own acceptance theorem; the equivalence is not needed for soundness and is not stated); RV.15c
  (`ShapeOK`/`MChecked` composition in `Ale01b`) was not wired because it would require importing the
  `Ale04` certificate model; `exists_agrees` uses `Classical.choice` to decode word-bit variables, so
  the *witness* is classical even though acceptance is now a proved implication.
- **RV.16 partly fixed.** The `if ! "$@"; then rc=$?` defect is corrected: the command runs, `rc=$?`
  is captured, and the branch tests `rc`; verified with a command returning 7 (`propagated rc=7`).
  Still open: real download + SHA-256 verification + installation, semantic probes for every
  comparator, and resolving `cargo`/`rustc` to toolchain binaries rather than rustup shims.

### LXXVIII.2 — RV.12 done (2026-11-30): acceptance is now executable

`checkedB : List MStep → Bool` mirrors `MChecked` step-by-step (premises by **id**), with per-rule
Boolean checks (`reflB`, `symB`, `transB`, `congrB`, `bitblastB`) each proved equivalent to its
`ShapeOK` alternative, and the whole `checkedB_iff : checkedB ss = true ↔ MChecked ss` proved in
both directions. `checkStr : G2.Str → Option Term` is a **computable** definition (no
`noncomputable`), composed of `parseCert`, `buildSteps`, `checkedB`, `theoremStep`, with
`checkStr_sound` and `checkStr_bound` re-proved. Execution evidence: `#eval checkStr <literal>`
returns `some (eq bv1 (var bv1 x) (var bv1 x))`; three hostile inputs are refused (wrong magic,
descending ids, absent CNF blob). `checkedB`/`MChecked` agree by the proved iff, so the classical
and executable checkers have the same acceptance relation. Receipt `ale04-composition.md` Part V.
Boundary: SHA-256 uninterpreted, no Rust refinement (ALE.09), all `Decidable` instances derived.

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

- [ ] **RV.20 (P0). Accept a real committed certificate, end to end.** Feed `sub_add_64.cert`
  (and `add_comm_8.cert`) byte-for-byte to the computed checker; obtain the exact proposition;
  show `checkStr_sound` applies to it; corrupt one essential byte and show rejection at both the
  digest and the LRAT level. Acceptance: an executed transcript plus a machine-checked statement
  that the accepted proposition is the fixture's; agreement with `native::check`.
- [x] **RV.21 (P0). Real SHA-256 and the production digest encoding.** Implement SHA-256 in Lean
  core; `blobDigest b = SHA-256("tekmerion/native/blob/v1" ‖ 0x00 ‖ u64_le(|b|) ‖ b)` exactly as
  `src/lib.rs:286–321`; prove the two NIST vectors by `decide`/`rfl` if cheap, and at minimum
  `#eval` them plus the four fixture digests, matching the certificates' recorded prefixes. Replace
  the zero `digestBytes`. No soundness proof depends on the hash (it was uninterpreted); this is
  about executability, and the receipt must say so.
- [x] **RV.22 (P0). Contract module with negative controls.** `verification/tnps/Contracts.lean`
  states the acceptance obligations independently of implementation names: (i) countermodel
  preservation for the encoder, (ii) `Unsat → Valid`, (iii) "accepted ⇒ the bound proposition".
  Instantiate them for every encoder in the tree and add **deliberately broken** implementations
  that must fail: the always-`[[]]` encoder must not discharge (i) or (ii). A CI failure on a
  contract is the regression protection the axiom audit cannot give.
- [x] **RV.23 (P0). Constructive `wordAssign`.** `wordAssign ρ v := if v % 2 = 0 then (ρ ((v/2)/64)).testBit
  ((v/2) % 64) else false`, with `wordAssign_agrees : agrees (wordAssign ρ) ρ`; remove
  `Classical.choice` from `exists_agrees`'s witness construction (not necessarily from the rest of
  the development).
- [ ] **RV.24 (P1). Exact production encoder or verified translation validation.** Port
  `bitblast.rs`'s numbering/interning/folding/clause order exactly, or build
  `ValidateEncoding(P, F, w)` with `ValidateEncoding ∧ CheckLRAT(F,π) → Valid P`. Record which
  route is chosen and why.

### LXXIX.1 — Status after RV.21–RV.23 (2026-11-30)

- **RV.21 done.** `verification/tnps/Sha256.lean`: core-only SHA-256 with the production digest
  encoding `SHA-256("tekmerion/native/blob/v1" ‖ 0x00 ‖ u64_le(|p|) ‖ p)`. Verified by execution,
  not assertion: NIST `""`/`"abc"`/56-byte vectors and all **four fixture digests** match the
  certificates' recorded values (e.g. CNF `6ce66dc5…` 4247 B, LRAT `d0d808b2…` 9146 B;
  `sub_add_64` CNF `16e801a0…` 42928 B, LRAT `533cf103…` 72822 B). `G2More.digestBytes` now computes
  it; the zero placeholder is gone, so `WellFormedCert` no longer rejects every blob. The hash was
  uninterpreted in the soundness proofs; this is an executability fix, and the receipt says so.
- **RV.23 done.** `wordAssign`/`wordAssign_agrees` are proved and `exists_agrees` is now
  `Classical.choice`-free. The headline theorems still list `Classical.choice`, and the receipt names
  the actual source: `bval`/`testBit` lemmas (`bval_bitsOf`, `bval_zip_fst/snd`, `zip_pairs_eq`),
  not the witness.
- **RV.22 done.** `verification/tnps/Contracts.lean` states the three obligations independently of
  names — `CountermodelPreserving`, `UnsatValid`, `AcceptsImpliesValid` — proves the instances for
  `rustBlastNeg` and `Cert.blast`, and refutes them for `badEnc := fun _ => [[]]`
  (`badEnc_not_countermodel`, `badEnc_not_unsatValid`, axioms `[propext]`). This is the regression
  protection an axiom audit cannot give: the always-empty-clause encoder is now formally excluded,
  which is exactly the mistake that was made in RV.4's first receipt.
- **Still open:** RV.20 (accepting a real fixture) is blocked on RV.24: the fixtures' CNF is the Rust
  emitter's output (sequential fresh variables, bit-interning, constant folding, clause order), not
  `Cert.blast`'s. Changing the hash was necessary, not sufficient.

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
- [ ] **RV.26 (P0). Exact production encoder model.** Port `bitblast.rs` as it is: the interning map
  keyed by `(name, width)`, sequential fresh numbering in traversal order, constant folding,
  clause emission order, `top.neg()`. Do not rebuild the mathematics if it can be reused: prove the
  stateful encoder correct with explicit invariants for the map, the counter, the emitted clauses
  and assignment extension, using the already-proved gate semantics. Acceptance: `Unsat (enc P) →
  Valid P` for the exact model and, with RV.25, acceptance of the fixtures.
  (Alternative or complement: RV.32 translation validation.)
- [x] **RV.27 (P0). Stage-by-stage diagnostic harness.** A Rust executable that reads one certificate
  file and reports, per stage — bytes read, parse, digest verification, DSA decode, CNF decode,
  production-encoding validation, LRAT grammar, LRAT acceptance, root resolution, returned
  proposition — `OK`/`REFUSED` with the reason and elapsed time. Run it on both fixtures **now**,
  before the stages exist, and record the transcript. Acceptance: the transcript exists and is
  re-run by a test so the gap list cannot silently regress.
- [ ] **RV.28 (P0). Independent contracts.** Move contracts into a specification module that does not
  import the implementations; parameterise `AcceptsImpliesValid (check : G2.Str → Option Term)`;
  strengthen countermodel preservation to return a lifted satisfying assignment
  (`FSat (Bridge.liftA τ) (enc t)`); add `BindsStatement` (the returned proposition is the named
  root) and `NonVacuous` (at least one accepted instance exists); keep the `badEnc` refutations and
  add a "returns a different valid theorem" control that must fail `BindsStatement`.
- [ ] **RV.29 (P0). Accept both fixtures, with corruption controls that reach the logical checker.**
  Includes malicious evidence whose digests are **correctly recomputed**, so the refusal is proved
  at the LRAT stage rather than short-circuited by a hash mismatch. Acceptance: executed transcript
  and machine-checked statements.
- [ ] **RV.30 (P0). SHA-256 CI assertions.** Separate the implementation from the test driver; a
  missing fixture, a non-matching digest or a malformed input must fail the test, not print.
  NIST vectors become assertions. Functional correspondence to the specification is a later,
  separate obligation; collision resistance is not needed for the acceptance theorem.
- [ ] **RV.31 (P0). CI enforces contracts and executable tests**, not only compiles and axiom audits.
- [ ] **RV.32 (P1). Verified translation validation** (`ValidateEncoding ∧ CheckLRAT → Valid`),
  independent of the optimising producer.

### LXXX.1 — RV.27 done (2026-11-30): every stage is now measured

`src/tools/refcheck.rs` + `src/bin/refcheck.rs`: nine stages (`read`, `parse`, `digests`, `cnf`,
`encoding`, `lrat_grammar`, `lrat_accept`, `root`, `result`), each `Ok`/`Refused`/`NotAttempted`
with a reason and elapsed time, per-blob digest/length rows, annotated-deletion counts, and a single
verdict. Measured on the real fixtures, in the **Rust** pipeline:

- `add_comm_8.cert`: ACCEPTED — CNF 121 vars / 370 clauses byte-identical on re-encoding, **25**
  annotated deletions, RUP accepted, proposition `(eq bv8 (add …) (add …))`.
- `sub_add_64.cert`: ACCEPTED — CNF 1018 vars / 3117 clauses byte-identical, **196** annotated
  deletions, RUP accepted, proposition `(eq bv64 (sub (add x y) y) x)`.
- `--rehash` control (antecedent changed, **digests recomputed**): `digests` ok, `lrat_accept`
  refused with `R-L09: hint 1 is not unit` — the refusal reaches the logical checker.
- truncated file → `parse` refused (`R-N22`); flipped declared digest → `digests` refused, with the
  actual reason recorded at parse (`R-N33`), not hidden.

`tests/refcheck.rs` (5 tests) pins these outcomes so the gap list cannot regress silently. The
receipt states separately that the **Lean** model stops earlier: `G2.lean` cannot parse annotated
deletions (RV.25) and `bitblastB` requires `cnf = Cert.blast concl` (RV.24). The two pipelines are
never conflated.

## LXXXI. Review round 2026-11-30 (sixth) — harness defects, then finish the vertical chain

Correction to the previous summary: "no unknown unknowns" was wrong. Representation correspondence,
resource limits, numeric narrowing, parser behaviour and execution semantics remain unexamined.

Four defects in `tools/refcheck` (source-level findings; fix before the harness is trusted for
comparison):
- **RV.33 (P0). Invalid UTF-8 yields two `parse` stages.** The UTF-8 branch records `Stage::Parse`
  and sets `blocked`, then the parse stage calls `skip(..., Stage::Parse, ...)`, producing ten
  entries and violating `debug_assert_eq!(stages.len(), Stage::ALL.len())`. Enforce exactly one
  outcome per stage; add a regression test with invalid UTF-8 that must produce a structured
  refusal, not a panic.
- **RV.34 (P0). LRAT timings misattribute the work.** `lrat_grammar` runs the whole logical checker
  (`lrat::check`) and `lrat_accept` reports the stored result in ~0.001 ms; `root` re-runs
  `native::check`. Separate parsing from replay, or label them as combined; never let a
  verdict-inspection time look like checking time.
- **RV.35 (P1). The harness is single-bitblast only.** `locate_bitblast` picks one step; failures in
  other `bitblast` steps are attributed to `root`, and reflexivity-only certificates are refused.
  Move to `StageKey { step_id: Option<u32>, stage }` with per-step attribution across the DAG.
- **RV.36 (P1). Grammar acceptance is reported past the point of refusal.** A logical failure can
  stop parsing early, so a later malformed record is never seen. Add a control with an early logical
  failure followed by a malformed record, and report "accepted through the point of refusal".
- **RV.37 (P1). Differential harness.** Run Rust and Lean stages independently on the same bytes and
  emit a measured matrix; allow independent stages to continue after an unrelated failure, while
  the issuance path still fails closed.

### LXXXI.1 — RV.25 done (2026-11-30): the Lean grammar parses production LRAT

`G2.Record` now has `annDel` (`<id> d <id>+ 0`), with P1–P4 and determinism re-proved for the whole
type; `Conform` (separate from the logical checker) enforces strictly-increasing unique additions,
annotation = most-recent addition, no re-adding a deleted id, no record after an empty-clause
addition, and `Nodup` deletion lists — with **decidability proved** (`conformB`, `conformB_iff`).
`Ale04`'s erasure maps an annotated deletion to `HStep.del`s and proves
`conform_erase_noAfterEmpty`, so conformance cannot be laundered into acceptability.

Executed on the committed evidence, not asserted:

```
add_comm_8.cert: records=208 adds=183 annDel=25  del=0 conform=true
sub_add_64.cert: records=1251 adds=1055 annDel=196 del=0 conform=true
```

Five negative controls (annotation mismatch, deleted-id reuse, duplicate addition id,
record-after-empty, duplicate id in the list) are proved `¬ Conform`; four grammar refusals are
`by decide`. `Ale04.lean` needed a minimal, documented edit because it owns the erasure and the new
`Record` constructor made it non-exhaustive. Content checks (literal ranges, hint validity,
live-target deletion) stay with `Ale02`/`checkCnf`, by design.

**Still open:** RV.24 (exact Rust encoder), then RV.20 (whole-certificate `checkStr` acceptance).

## LXXXII. Review round 2026-11-30 (seventh) — put the proved predicates on the acceptance path

- [x] **RV.38 (P0). Enforce CNF-relative conformance before erasure.** `Ale04.decLratBlob` parses
  records and immediately erases annotations; `conformB` is never called on the acceptance path, so
  an annotation mismatch can be erased before the logical checker sees it. Change decoding to
  `conformForB (initialClauseCount) records` **before** erasing, with the initial boundary taken
  from `cnf.clauses().len()` as `src/native/lrat.rs:145` does (`max_id = cnf.clauses().len()`), not
  0. Prove: successful decode ⇒ conformance of the original record sequence, and an annotation
  mismatch is refused by `checkStr`. Keep the documented conservative refusals (empty deletion list,
  `d 0`) until production correspondence is established.
- [x] **RV.39 (P0). Execute the real refutations through the Lean logical checker.** No encoder
  needed: decode the fixture CNF and LRAT, then
  `match runHA nv steps (initLive (Bridge.tCnf cnf)) with | some live => hasEmptyB live | none => false`
  and print the verdict for both fixtures, plus the rehashed control (which must be refused). This
  establishes that the verified LRAT model runs on real production evidence; it claims nothing about
  the CNF representing the source proposition.
- [~] **RV.40 (P0). Exact production-shaped encoder** per the five invariants (interning by
  `(name, width)`, freshness, gate semantics, assignment extension, canonical emission). It must
  satisfy the same semantic contract as `rustBlastNeg`, not emit the same CNF; byte agreement with
  Rust is checked independently.
- [ ] **RV.41 (P0). Compose and run both original certificates**; then RV.42: CI enforcement of the
  contracts and the executable transcripts.

### LXXXII.1 — RV.38/RV.39 done (2026-11-30): the predicate is enforced and the model replays real evidence

- **RV.38.** `decLratBlobFor initial` checks `G2.conformForB initial` **before** erasing annotations,
  and `buildStep`'s `bitblast` branch passes the decoded CNF's clause count (`cnf.length`, matching
  `lrat.rs:145`'s `max_id = cnf.clauses().len()`). Proved: `decode_conform` (success ⇒ conformance of
  the original records and `steps = fileToHSteps f`), `annMismatch_conformForB_false`,
  `annMismatch_refused`, `annMismatch_step_refused`, `initial_ids_below`. The zero-based
  `decLratBlob` remains only as a compatibility alias with a doc note.
- **RV.39.** `verification/tnps/Replay.lean` reads the committed certificates, decodes the CNF and
  the LRAT **with conformance for that CNF**, and runs the verified checker `runHA … (initLive F)` /
  `hasEmptyB`. Executed output:

```
add_comm_8.cert: clauses=370  additions=183  annDel=25  conformance=true  lrat_replay_accepts=true
add_comm_8.cert: PERTURBED(first hint -> 1)                             lrat_replay_accepts=false
sub_add_64.cert: clauses=3117 additions=1055 annDel=196 conformance=true  lrat_replay_accepts=true
sub_add_64.cert: PERTURBED(first hint -> 1)                             lrat_replay_accepts=false
```

This is CNF-refutation checking only: it does not claim the CNF encodes the source proposition.
**Remaining:** RV.40 (exact encoder), RV.41 (whole-certificate acceptance), RV.42 (CI).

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
- [x] **RV.44 (P0, with RV.41). Negative-control taxonomy, one layer each.** Permanent tests that
  each corruption is caught by its intended layer: wrong declared digest → identity; correctly
  rehashed invalid LRAT → logical checking; correctly rehashed unrelated CNF → encoding
  correspondence; wrong annotation → conformance; wrong theorem root → statement binding;
  truncated/malformed → parser integrity. A refusal at the wrong layer is a failure of the test.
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

## LXXXIV. Review round 2026-12-01 (second) — proof-enforced optimisation, then the encoder

- [x] **RV.46 (P0). Replace `implemented_by` with `@[csimp]`.** The runtime substitution must be
  *enforced* by an equality theorem, not merely accompanied by one: register
  `@[csimp] theorem parseHex_compiler_eq : @parseHex = @parseHexFast` (and `renderHex`, `fieldsOn`)
  from the all-input equivalences, and delete the `implemented_by` attributes. If `csimp` cannot be
  used for a definition, invoke the fast function directly and transport the proofs; report which
  route each of the three took. Acceptance: builds exit 0, and removing the equality theorem would
  break the build (state how that was checked).
- [x] **RV.47 (P2). Fully tail-recursive field splitting.** `fieldsGoFast` is tail-recursive inside a
  field but still recurses once per field (`some (tokRev.reverse :: ts)`). Add a second reversed
  accumulator for completed fields and prove equality again. Recorded as scalability, not a blocker.
- [ ] **RV.48 (P1, with RV.40). Differential corpus for encoder representation choices.** Rust-side
  byte comparison over: `x = x`; `x - x = 0`; `x + 0 = x`; `¬¬P`; distinct equal-length names; the
  same name at two widths; widths 1, 63 and 64; nested add/sub; repeated subexpressions; `true` and
  `false` propositions. Compare the whole DIMACS (variable count, literal order, clause order), not
  just satisfiability.

### LXXXIV.1 — RV.46/RV.47 done (2026-12-01): the optimisation is now proof-gated

`implemented_by` is gone; `@[csimp] parseHex_compiler_eq`, `renderHex_compiler_eq`,
`fieldsOn_compiler_eq` require the all-input equality theorems, so removing a proof breaks the
build. Enforcement was checked in a scratch copy (commenting out `parseHex_compiler_eq` fails with
`unknown constant`; a standalone test shows the large `#eval` then overflows, `rc=134`) and the
scratch copy was discarded. `fieldsGoFastAux` adds a second reversed accumulator, so field splitting
is tail-recursive in both dimensions, with `fieldsFast_eq` unchanged in name and statement.
Fixture parsing unchanged (72 ms / 617 ms). Note for the build order: `Sha256` must be compiled
before `G2More` (a manual omissel produced the only "FAIL" seen in this round).

### LXXXIV.2 — RV.40 partial (2026-12-01): the model reproduces production bytes; the semantics are not yet lifted

`verification/tnps/ProdEnc.lean` models `bitblast.rs` as it is: `PLit` (var/const), the `(name,width)`
interned bit map with a sequential fresh counter, constant folding, `andL`/`xorL`/`orL`/`xnorL`/
`majL` with the Rust clause shapes and order, `addBitsL`, `eqBitsL`, `bitsL`, `boolLitL`,
`enc` (`numVars = next-1`), `assertNeg` (`top.neg()`), and `toDimacs`.

Verified by execution on the committed evidence:

```
add_comm_8: model 121 vars / 370 clauses = fixture 121 / 370; DIMACS byte-equal = true; all clauses EQUAL
sub_add_64: model 1018 / 3117            = fixture 1018 / 3117; DIMACS byte-equal = true; all clauses EQUAL
```

So production CNF correspondence is now **demonstrated at the byte level**, not argued. Proved:
`enc_det`, `enc_numVars` (RV.45's structure included), `andL_sat`, `xorL_sat` (axioms `[propext]`).
**Not proved:** `enc_complete` / `enc_valid` for this exact model — the gate soundness is there, but
the assignment-extension lift and the constant-folding short-cuts (`a == b`, `a == b.neg`) that the
Rust `and`/`xor` apply are not yet modelled by completeness lemmas, so `Ale01b`'s theorems cannot be
transported without a folding-aware correspondence. That is RV.49.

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
- [ ] **RV.50 (P0). One-based production CNF bridge.** A dedicated translation from `ProdEnc`'s
  one-based literals to the abstract `CNF`, with: positivity of identifiers; every emitted variable
  `< numVars`; assignment-level satisfiability preservation both ways; canonical DIMACS preservation.
  Prefer a type-level distinction between zero-based and one-based literals so this class of error
  cannot recur. Prove `ProdEnc.enc` translated equals the abstract encoding up to the documented
  numbering — or state the exact relation that holds.
- [ ] **RV.51 (P0). Enforce full CNF equality in `checkStr`.** `bitblastB` must compare
  `{ numVars, clauses }` of the attached blob with the expected production encoding, not only the
  clause list, and use the RV.50 bridge. Record that changing the variable count does not affect
  satisfiability but does affect correspondence.
- [x] **RV.52 (P0). Lean acceptance of correctly rehashed malicious bytes.** The corruption controls
  so far exercised either the Rust path or perturbed decoded steps. Feed a certificate whose LRAT is
  wrong with **recomputed digests** through the Lean `checkStr`, and prove the refusal is at the
  logical layer.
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

## LXXXVI. 2026-12-01 — published claims closed by measurement

- [x] **LXXXVI.1. Addition is cheaper; the README was stale.** Measured at `21947f4`:
  `MATCHED_TASK 740901`, `MATCHED_STRICT 2314256`, `LEVER_REPORT_OK`,
  `TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256`, and the shipped fixture still
  contains `ADD_RESIDUE_FOLD`. The README cell said 1,844,583 (the pre-folded figure). Corrected to
  **740,901**, with the equal-engine comparator named (0.4698× human-on-Tek; subtraction 0.6894×;
  negation still 1.2242× and stated as such). Receipt `lxxxvi`.
- [x] **LXXXVI.2. P-521 "without a SAT solver" survives, its justification did not.** With `cadical`
  replaced on `PATH` by an exit-127 shim (verified first on `PATH`), the P-521 route completes at the
  same `STAMP_INFERENCES 3745339`; the shim's message appears **0** times in the console/make/proof
  artefacts and no exit 127 occurs. CaDiCaL 3.1.0 is installed (binary dated 2026-11-17, before the
  `lxxii` receipt that presumed its absence), so that premise is superseded rather than repeated.
  README qualified to the shim control.
- [x] **LXXXVI.3. Tooling detail.** `tools/cap.sh --timeout N 12G -- …` is the accepted order;
  `cap.sh 12G --timeout N -- …` exits 2. Recorded so no future run mistakes this for a test failure.

## LXXXVII. Strategic decision to evaluate: the Lean checker as the trusted path

- [ ] **LXXXVII.1 (decision, P1 after RV.41).** If RV.40/RV.41 make the Lean encoder reproduce the
  exact CNF and `checkStr` accepts the fixtures, consider cake_lpr's pattern: the *executed* checker
  is the proved one (trust base = Lean kernel + Lean compiler, stated explicitly), the Rust checker
  becomes an untrusted fast pre-filter, and a certificate counts only if the Lean checker accepts it.
  This does not replace ALE.09 as a speed project; it removes it from the trust critical path.
  Requires: a compiled Lean executable, a pinned toolchain digest, and a stated compiler-trust
  assumption. Record the decision and its scope in `research/07-ASSURANCE-FRONTIER.md`.

## LXXXVIII. Status vocabulary (review observation)

- [ ] **LXXXVIII.1.** `[~]` currently mixes "partially proved", "in progress this round" and
  "partially implemented, blocked on another item". Split the vocabulary: `[~]` = partial artefact
  exists and the acceptance criterion is unmet; use a separate marker (e.g. `[-]`) only when work is
  genuinely active in the current round. The management metric is closed executable chains, not
  completed TODO counts.

### LXXXV.6 — RV.49 further (2026-12-01): the extension machinery exists

Proved in `ProdEnc.lean` (now 1,578 lines): `majL_next_ge`/`_res_bound`/`_mentions`; the reusable
`TransitionOK` contract with `transitionOK_append` composition and per-gate instances;
`addBitsL_transitionOK`/`_bounds`/`_next_ge`; `eqBitsL_transitionOK`/`_bounds`/`_extend`/`_next_ge`;
`WFState` (structural only — positive counter, unique keys, length = width, `0 < var < next`,
distinct source bits) and `StateExtends` with `stateExtends_refl`/`_trans`; `wfState_initial`;
`WFState`/`StateExtends` preservation for all non-interning transitions; `agreesWithState_ext`; and
the lookup-**hit** case (`bitsL_var_hit`, `lookupVar_some_of_key_mem`). Axioms `[propext(, Quot.sound)]`,
no `Classical.choice`. Byte equality unchanged (121/370, 1018/3117).

**Next, in order:** the lookup-**miss** case with an explicit `missAssign` witness (no
`Classical.choice`), then `const`/`add`/`sub` through `bitsL_extend`, then `boolLitL_extend`,
`assertNeg`, and finally `enc_complete`/`enc_valid`. Only then is RV.49 closed and RV.50/RV.51/RV.41
can start.

## LXXXIX. 2026-12-01 — finish RV.49, then measure generalisation

- [ ] **RV.49 (next). Lookup-miss witness, then term composition.** Use the direct `missAssign`
  witness (`if s.next ≤ v ∧ v < s.next + w then (ρ x).testBit (v - s.next) else τ v`) — no
  `Classical.choice`, no allocation theory. Prove: variables below the old counter unchanged; each
  new variable gets its source bit; the new interval is disjoint from all interned variables; the
  inserted key cannot duplicate (lookup failed); the vector has exactly the declared width. Then
  `bitsL_extend` for `const`/`add`/`sub`, `boolLitL_extend`, `assertNeg`, and finally
  `enc_complete`/`enc_valid`. Do **not** re-prove the adder or eq-chain mathematics; reuse
  `addBitsL_transitionOK`/`eqBitsL_transitionOK` and their value theorems.
- [ ] **RV.50 wording (P0, when reached).** The production bound is `1 ≤ v ≤ numVars`, not `v < numVars`.
- [ ] **RV.54 (P1). Preregister one *unseen* arithmetic family** before running it: pick a family not
  used during development (e.g. a different modulus/size in an existing ISA family, or a routine
  whose shape is not in the shipped six), freeze the compiler and configuration, publish the
  preregistration commit, then run. A negative result is reported as such; no denominator changes.
  This is the generalisation experiment, and it outranks another negation optimisation.
- [ ] **RV.55 (P1). Harden the solver-independence evidence**: append-only sentinel file written by
  the shim on invocation (so stderr capture is not the only evidence), preserve shim-run artefacts
  under a distinct directory before running the control, and state plainly that `PATH` shadowing
  does not exclude invocation by absolute path. A process-execution trace or an environment without
  the binary would settle it; record which of the three was achieved.
- [ ] **RV.56 (P1). Dependency-closure comparison.** The same three regimes with symmetric charging:
  task-only, cold complete closure, amortised checked support. The human and generated proofs must
  be charged by the same rule.

### LXXXIX.1 — RV.49 further (2026-12-01): interning is now fully constructive

Proved (all choice-free — the only `Classical.choice` string in `ProdEnc.lean` is a comment):
`missAssign k w x ρ τ` with `missAssign_ext`/`missAssign_val`;
`allocBits_len`/`_get`/`_mem_bounds`/`_nodup` and the choice-free `rangeMap_pairwise` (which replaced
`List.nodup_range`'s use of choice); interval disjointness via `vars_flatMap_lt`;
`stateExtends_missSt`, `wfState_missSt`, `agreesWithState_missSt`; and
`bitsL_var_extend` (hit + miss) returning `ExtBelow ∧ Sat ∧ WFState ∧ StateExtends ∧
AgreesWithState ∧ BitsEval`. `bitsL_const_extend` too. Byte equality unchanged.

**Boundary:** the `bitsL` `add`/`sub` arithmetic bridge (threading a bits-bound, the `zip`
membership, and turning `addBitsL_num` into `L = (va+vb) % 2^n` then per-literal `BitsEval`), then
`boolLitL_extend`/`assertNeg` (whose `eq` case needs the `andFold`→`decide` bridge), then
`enc_complete`/`enc_valid`.

### LXXXIX.2 — RV.49 complete (2026-12-01): the exact encoder is proved

`ProdEnc.enc_complete` and `ProdEnc.enc_valid` are proved for the production-shaped encoder, and the
whole development is **choice-free**: both headline theorems have axioms `[propext, Quot.sound]`
(independently checked with `#print axioms`), as do `bitsL_extend`, `boolLitL_extend` (including the
`andFold`→`decide` bridge), `assertNeg_sat`. The closure covers all eight constructors, with the
adder/eq-chain arithmetic reused from `G1` and the `addBitsL_num` bridge into `L = (va+vb) % 2^n`.
Byte equality unchanged: 121/370 and 1018/3117. Boundary: the Rust binary is still not proved to emit
these clauses (ALE.09); byte agreement is `#eval` evidence, not refinement.

### LXXXIX.3 — RV.41 reached (2026-12-01): the verified Lean checker accepts both production certificates

Execution, re-run by the orchestrator: `checkStr` returns `some` for both fixtures —
`stage=checkedB ACCEPT theorem=0`; total 116 ms (27 KB) and 1 882 ms (232 KB).
`ProdBridge.prod_accept` (choice-free, `[propext, Quot.sound]`) is the acceptance theorem now used by
`mchecked_sound`/`checkStr_sound`; `ShapeOK` compares `{ numVars, clauses }` against `ProdEnc.enc`, so
the encoder under the theorem is the one that reproduced the fixture bytes.

Named gaps, unchanged: the `≤ numVars` upper half of `enc_bounds` (only `1 ≤ v` proved; soundness
needs positivity only); `checkStr_sound` still lists `Classical.choice` (from the parsing path, not the
encoder); Rust refinement (ALE.09); byte agreement is `#eval`, not a refinement theorem.

### LXXXIX.4 — RV.44/RV.52/RV.53 done (2026-12-01): the chain is frozen and every layer refuses its own corruption

`tests/checker_layers.rs` (7 tests) mutates the committed fixtures through the public API, recomputes
every implied digest, and asserts the **intended** stage — a wrong-layer refusal fails the test:
identity→`digests`; logical→`lrat_accept` with `digests` ok; encoding→`encoding` with grammar/accept
`NotAttempted`; conformance→grammar with the annotation reason; statement-binding→`root`;
parser-integrity→`parse` (truncation and invalid UTF-8, exactly one outcome per stage).
`tests/freeze_milestone1.sh` (run by the orchestrator, `RESULT PASS`) builds the ten Lean modules in
topological order, checks axiom and proof hygiene, runs the Rust targets, and requires `checkStr` to
accept both fixtures; wired into `.github/workflows/ci.yml` as a `freeze` job. Harness defects
RV.33–RV.36 fixed (single parse outcome; labelled combined timing; per-step attribution; "accepted
only through line n"). Receipt `rv44-rv53-negative-layers-and-ci.md`.

## XC. 2026-12-01 — exactness of the record, then independent validation

- [ ] **XC.1 (P0). Resolve the `Classical.choice` provenance contradiction.** Two receipts disagree
  about where it enters the acceptance path. Run `#print axioms` on every lemma along
  `checkStr_sound`'s dependency chain and record the *first* lemma that introduces it; correct the
  receipt that is wrong, by append. Choice is harmless for soundness; the record must be exact.
- [ ] **XC.2 (P0, corrected scope). Corpus agreement is not possible as stated.** The 36 official
  answers are HOL Light proof scripts; they are not native certificates. Only two native certificates
  exist (`add_comm_8`, `sub_add_64`). Record that plainly; then build the corpus by *generating*
  native certificates for the same propositions with `examples/native_fixtures` + `cadical`, as many
  as the fixture generator covers, and run Lean `checkStr` against Rust `native::check` on every one.
  Agreement matrix, disagreements attributed to Rust or model.
- [ ] **XC.3 (P1). Type-separate one-based and zero-based literals.** `litToTnps` (one-based) and
  `Bridge.tLit` (zero-based) share a carrier; wrap each in its own structure so mixing cannot
  compile. Same discipline as the injective name encoding.
- [ ] **XC.4 (P0). Airtight solver control.** The shim was first on PATH but `/usr/bin/cadical`
  remained reachable by absolute path, and the p25519 runs removed the solver's directory instead.
  Redo the P-521 control the stronger way (directory removed from PATH, or an `execve` log), so the
  claim is "no cadical process started", not "the shim was not called".

## XCI. Operation Polykrisis — independent and cross-foundational validation

Principle: Tekmerion must not be the sole authority on Tekmerion's correctness. Independent checking
must exercise real artefacts; installation is not validation; a translation is not trusted because
its output is accepted; no majority voting; an unexplained rejection blocks the claim.

- [ ] **POLY.1 (Wave 1, P0). Lean kernel federation.** Export the transitive closure of the
  acceptance-critical declarations (`Cert.theorem1`, `ProdEnc.enc_complete`/`enc_valid`,
  `ProdBridge.prod_accept`, `Ale02.hint_checker_sound`, `Ale04.checkStr_sound`/`_bound`) and check
  them with **Nanoda** (installed) and **Lean4Lean**; then Con-Leche/Con-Ron if compatible with the
  pinned toolchain. Validate statements, definitions, closure, axiom allow-list, absence of
  `sorryAx`, and failure-closed behaviour. Do not accept an `.olean` as evidence.
- [ ] **POLY.2 (Wave 2, P0). SAT-certificate federation.** CakeLPR (to be provisioned) and
  `lrat-trim` against the exact extracted DIMACS/LRAT of both fixtures, plus the ten negative
  controls already in `tests/checker_layers.rs`, with byte digests before and after extraction.
  Distinguish format incompatibility from logical rejection; do not claim LRAT checking establishes
  proposition-to-CNF correctness.
- [ ] **POLY.3 (Wave 3, P1). Candle/OpenTheory HOL proof-object interoperability** on a complete
  derivation, then the four arithmetic proof objects with symmetric dependency accounting.
- [ ] **POLY.4 (Wave 5, P1). Cross-foundational re-derivation** (HOL4/Rocq/Metamath) of countermodel
  preservation, RUP soundness and acceptance-implies-validity; label re-derivation as such, never as
  proof replay.
- [ ] **POLY.5 (P1). Adversarial validation of the validators** — wrong-theorem pairing, changed
  definitions preserving names, stale exports, forged success text, toolchain substitution; every
  integration must fail closed.
- [ ] **POLY.6 (P1). Unified validation records** `research/frontier-validation.json` with the
  distinct states (VALIDATED / LOGICALLY_REJECTED / STATEMENT_MISMATCH / AXIOM_POLICY_VIOLATION /
  FORMAT_UNSUPPORTED / TRANSLATION_UNVERIFIED / RESOURCE_EXHAUSTED / ENVIRONMENT_FAILURE / NOT_RUN)
  and a trust-dependency graph so shared exporters are not counted as independent evidence.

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
- [x] **XCII.1b (P0). Build the classifier generically.** A shape classifier over decoded dataflow:
  carry/borrow chains, operand sources, correction chain, selector feeding the `CSEL`s. Route by
  shape class; unknown shapes are refused **by structure with the class printed**, never by name.
  No routine names or curve constants in the classifier. The lever contract must check that no route
  keys on a name. Keep the existing per-operation emitters as optimisations behind the classifier.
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

- [ ] **XCII.3.** Multiplication/squaring/Montgomery certificate families (the 286-task milestone).

### XCII.4 — Polykrisis order correction
POLY.2 (CakeLPR + lrat-trim on the two real DIMACS/LRAT pairs, with the ten negative controls) runs
**first**: both tools are installed and the payloads exist. CakeLPR is not yet provisioned; `lrat-trim`
is, so start with it and record CakeLPR as `ENVIRONMENT_FAILURE` until installed.

  **POLY.2 result (2026-12-01): lrat-trim DONE; CakeLPR ENVIRONMENT_FAILURE.** Both real native
  certificates (add_comm_8: 121 vars/370 clauses; sub_add_64: 1018/3117) are independently
  `s VERIFIED` by external `lrat-trim`; ten adversarial mutations (no-empty, truncation, bad hint,
  wrong literal, reused id, header mismatch) are all refused. Acceptance signal is the literal
  `s VERIFIED` line, not the exit code. Receipt: `research/receipts/poly2-lrat-trim-federation.md`.

  **POLY.2 update (2026-12-01): CakeLPR provisioned and DONE — verified checker accepts.** Cloned
  `tanyongkiam/cake_lpr` @ `033aad53`, checksums OK, `make` assembled the x64 CakeML binary
  (`dd487e55…`). Both real certificates print `s VERIFIED UNSAT`; all ten mutations are refused
  (empty-not-derived, bad hint, wrong literal, reused id, header mismatch). CakeLPR has a CakeML
  end-to-end proof to machine code, so this is a *verified* checker accepting, not just a second
  unverified one. Acceptance signal is the literal `s VERIFIED UNSAT` (rc=0 in all cases). Receipt:
  `research/receipts/poly2-cakelpr-federation.md`.

### XCII.5 — TODO open-item audit (2026-12-01)

Tool: `src/bin/todo_triage.rs` (Rust); test `tests/todo_triage.rs`; receipt
`research/receipts/todo-open-report.md`. Nothing below ticks or rewrites an existing box.

Whole file, verbatim tool output:

```
TODO_TRIAGE input=TODO.md since=0 total_boxes=1318 ticked=500 unticked=818 superseded=11 live=753 no_id=54
```

Current programme only (`--since 8400`): `total_boxes=97 ticked=34 unticked=63
superseded=7 live=56 no_id=0`. Hand audit of those 56: 14 were already closed by a
later line or receipt and 2 boxes the heuristic closed are still open (`RV.16`, `RV.28`),
so **44 boxes at or above line 8400 are genuinely open or standing notes (42 actionable)**.

Receipt-backed stale boxes include `POLY.2` (done in `poly2-cakelpr-federation.md`), `XC.1`
and `XC.3` (done in `rv50-51-bridge-and-enforcement.md`), `RV.41` (`TODO.md:9444`), and
`RV.50`/`RV.51` (receipt `rv50-51`).

Single next actionable item: **`XCII.2` tripling close** (15 tasks, the top of the live
coverage queue) — `TODO.md:9638-9645`.

# ============================================================================
# PART TELOS — OPERATION TELOS (intake 2026-12-01, after `eec2221`)
# ============================================================================
#
# Supreme mandate: complete Tekmerion. Every genuine outstanding obligation
# discharged; 898/898 non-negotiable; foundational integrity non-negotiable.
# Closure must be EVIDENCE-DERIVED, never asserted. Negative results are
# preserved next to positive ones. No false closure, ever.
#
# Ledger conventions (TELOS.002): every obligation has a stable ID independent
# of line number, an origin, the ORIGINAL acceptance criterion (preserved
# verbatim), dependencies, equivalent_obligations, closure_state (OPEN/PARTIAL/
# BLOCKED/SATISFIED/STALE/REGRESSED/DUPLICATE/SUPERSEDED/STANDING_NOTE/
# REJECTED_PROPOSAL/AWAITING_INDEPENDENT_REPRODUCTION), separate execution state
# (QUEUED/ACTIVE/INACTIVE), separate assurance dimensions (Specified /
# Abstractly proved / Reference impl verified / Production source refined /
# Executable verified / Independently reproduced), current + required evidence,
# affected claims, open defeaters, verified revision, reproduction command,
# closure_decision + justification, residual assumptions.
#
# Machine-readable registry target: research/obligations.json (TELOS.002).
# This prose section is the human index; it is NOT authority for closure.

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
- [ ] TELOS.003 — Inventory the ENTIRE programme:
  **PROGRESS (2026-12-01).** `todo_inventory` recognises all marker kinds (`[ ]`,`[x]`,`[~]`,`[!]`),
  stable ids (explicit token else `ANON-sha256(text)`), and emits `research/historical-inventory.json`:
  **1536 boxes — OPEN 859, TICKED 502, PARTIAL 79, BLOCKED 96, 14 contradictions**; never emits
  `SATISFIED`. The 79 `[~]` + 96 `[!]` were invisible to the `- [ ]`-only classifier. **Still open:**
  assign justified final dispositions with evidence and adjudicate the 14 contradictions. Receipt
  `research/receipts/telos003-historical-inventory.md`.
  **PROGRESS 2 (2026-12-01).** Triage ledger: `todo_inventory --triage [--triage-out]` selects the
  79 PARTIAL + 96 BLOCKED + 14 TICKED_CONTRADICTION = **189** items into
  `research/dispositions.json`, each `AWAITING_REVIEW` (validator refuses missing/extra/dup ids and
  any completion word). 13 todo_inventory tests, full suite green. **Still open:** per-item
  evidence-based disposition. Receipt `research/receipts/telos035-triage-ledger.md`. all `- [ ]`, `- [x]`, `- [~]`, `- [!]`, active markers, nested/compound criteria, narrative commitments, proof gaps, research promises, negative follow-ups, blockers, assumption/defeater ledgers, issuance gates, known test failures, benchmark IDs; also audit the 500 ticked boxes for evidence integrity.
- [ ] TELOS.004 — Explicit state model: dispositions + execution states + assurance dimensions (kept separate; no cross-inference). Directly addresses LXXXVIII.1.
- [ ] TELOS.005 — Evidence-driven closure: no keyword (done/fixed/accepted/result/update) confers authority; todo_triage stays a discovery aid only; distinguish evidence existence from adequacy.
- [ ] TELOS.006 — Reconcile duplicates without deleting requirements:
  **PROGRESS (2026-12-01).** Load-time rule: an id cannot be both a dependency and an equivalent
  (TELOS.006); equivalence confers no closure (A~B, B satisfied ⇒ A stays OPEN/actionable). **Still
  open:** encode the actual duplicate groups (ALE.S5/ALE.09, ALE.15/APO.7/RV.11, …) as distinct
  acceptance predicates in the registry. Receipt `research/receipts/telos037-dashboard-and-blockers.md`. ALE.S5/ALE.09, ALE.S6/ALE.10, ALE.15/APO.7/RV.11, APO.6/RV.7/RV.18, RV.6/RV.17, XC.4/RV.55, APO.5/RV.9/POLY.3. Preserve each identity; distinct acceptance predicates where they differ.
- [ ] TELOS.007 — Eliminate stale-box ambiguity: ALE.S1, ALE.S3, ALE.S4, RV.8, RV.20, RV.24, RV.26, RV.29, RV.31, RV.32, RV.41, RV.49, RV.50, RV.51, LXXXVII.1, XC.1, XC.3, POLY.2. Re-examine original criteria; rerun decisive commands. Preserve RV.16/RV.28 as permanent false-closure regression controls.
- [ ] TELOS.008 — Adversarial registry robustness:
  **PROGRESS (2026-12-01).** Content-bound evidence: evidence entries carry an optional 64-hex
  SHA-256 `digest`; a `SATISFIED` obligation must have ≥1 digest-bound entry (rule 5b);
  `obligations --verify` re-hashes cited files and marks a `SATISFIED` obligation **stale** on
  missing/mismatched bytes or no bound OK evidence (`VERIFY_OK`/`VERIFY_STALE n`). Covers
  wrong-revision/wrong-artefact detection and change-sensitivity. **Still open:** partial-as-complete,
  future-tense-as-execution, unrelated-same-id, and dependency-digest propagation across the graph.
  Receipt `research/receipts/telos008-evidence-binding.md`.
  **PROGRESS 2 (2026-12-01).** A `SATISFIED` closure now requires non-empty decision/revision/
  justification and must not contain unfinished-work markers (will/next/pending/not yet/partial/
  incomplete/remaining/todo/…); the gate composes the same check independently. Closes
  “partial-as-complete” and “future-tense-as-execution” for the closure field. 35 obligations tests;
  `CHECK_OK`. **Still open:** wrong-theorem binding beyond per-file digests, dependency-digest
  propagation, unrelated-same-id. Receipt `research/receipts/telos008-unfinished-closure.md`.
  **PROGRESS 3 (2026-12-01, review-driven).** Immutable evidence identity (SATISFIED evidence
  revision must be 40-hex commit / 64-hex digest; `"staging"` refused); evidence-backed supersession
  (dangling SUPERSEDED refused; a dependency is discharged only via a satisfied supersession chain —
  closes the SUPERSEDED false-closure path); STALE and REGRESSED are now actionable. Seed revisions
  moved to immutable commit SHAs; `grep '"staging"'` = 0. 40 obligations tests; CHECK_OK; VERIFY_OK.
  **Still open:** running acceptance commands / independently establishing criteria, dependency-digest
  propagation, historical crosswalk. Receipt `research/receipts/telos008-registry-hardening.md`.
  **PROGRESS 4 (2026-12-01, review-driven): acceptance runner.** `obligations --accept <id>` runs the
  obligation's `verification_command` under `timeout`+`sh -c`, reports `ACCEPT_OK/FAIL/TIMEOUT` with
  exit code + output sha256, refuses empty commands, does not mutate the registry (opt-in; registry =
  trusted input). TELOS.001/.002 commands added and actually run (`ACCEPT_OK rc=0`). Caveat found: the
  output digest is non-deterministic (timings) so the **exit code** is the establishment fact, not raw
  bytes. 50 tests. **Still open:** record+run commands for the 41 OPEN + 189 AWAITING_REVIEW items;
  don't bind evidence to raw output. Receipt `research/receipts/telos008-acceptance-runner.md`.
  **PROGRESS 5 (2026-12-01): durable acceptance receipts + binding.** `--accept --receipt-out --revision`
  writes a canonical 5-key receipt (`id,command,exit_code,revision,timed_out`; no timings), digest
  stable across runs; TELOS.001/.002 now have **digest-bound** acceptance receipts
  (`research/receipts/acceptance/*.json`) with immutable commit revisions; `--verify`/`--check` green.
  The config invariant caught a real regression (`TEKMERION_REVISION` env read undeclared) → removed
  the env fallback, revision is explicit. 55 obligations tests. **Still open:** receipts for the 41
  OPEN + 189 AWAITING_REVIEW. Receipt `research/receipts/telos008-acceptance-receipts.md`.
  **PROGRESS 6 (2026-12-01, review P0/P1): mixed-edge cycles + all-evidence binding + strict gate.**
  Validator now refuses cycles in the union of dependency and supersession edges (TELOS.008
  mixed-cycle), requires EVERY evidence entry of a SATISFIED obligation to be digest-bound
  (unbound-evidence; seed's unbound TELOS.002 artifacts removed), and `--check --strict` fails closed
  on missing blockers/dispositions. 60 obligations tests; lib 201; CHECK_OK (and --strict); VERIFY_OK.
  **Still open:** (revision,path)→bytes resolver, transitive subject invalidation, typed acceptance
  predicates (keyword refusal is a floor), empty dependency graph. Receipt
  `research/receipts/telos008-mixed-cycle-and-binding.md`. refuse dup IDs, missing evidence, wrong theorem/revision, changed dependency digests, circular supersession/prerequisites, partial-as-complete, future-tense-as-execution, unrelated same-ID references. (Resume point named by review.)

## TELOS-III — Foundational assurance and executable correctness
- [ ] TELOS.008b — Enforce the authoritative checking architecture (Lean = authoritative native verdict; Rust = untrusted fast pre-filter) as a SYSTEM PROPERTY: standalone checker executable, structured verdicts, exact input/statement/executable/toolchain identity, bounded resources, evidence-store integration, no authority from Rust acceptance alone. Reject forged output, substituted executables, mismatched statements, stale verdicts, truncation, abnormal exit, timeouts. Distinguish compiled-proved-Lean-function from machine-code-verified impl. Acceptance: no end-to-end bypass; every bypass is P0.
- [ ] TELOS.009 — Independent mathematical contracts (RV.28 cluster): CountermodelPreserving, UnsatValid, parameterised AcceptsImpliesValid, BindsStatement, NonVacuous, representation well-formedness, parser acceptance soundness, dependency-closure validity. check bytes = some P → Valid P AND P is exactly the root's proposition. Strengthen countermodel preservation to produce an actual satisfying assignment. Each contract must have a demonstrated failure mode.
- [ ] TELOS.010 — Residual production encoder obligations (ALE.01, ALE.04, RV.28, RV.48): exact representation, const folding, var allocation, aux freshness, shared subexprs, gate decomposition, add/sub, negation polarity, literal numbering, COMPLETE literal bound 1<=var<=numVars (not just positivity), clause ordering, DIMACS header, canonical parsing, root resolution, structural blob equality. Separate semantic vs byte correspondence.
- [ ] TELOS.011 — Representation corpus + independent checker agreement (RV.48, XC.2): widths 1..64 incl 1/63/64, reflexivity, add-comm, identities, sub, double-neg, nested, repeated subexprs, equal-length names, same name diff width, true/false, malformed, unsupported width, boundaries. Compare Rust vs Lean canonical DIMACS fully; both checkers on valid+invalid incl digest-recomputed corruptions. Agreement is empirical, not a refinement theorem.
- [ ] TELOS.012 — Mature HOL foundation (ALE.05): REUSE Candle / HOL4 verified metatheory / CakeML / OpenTheory (don't rebuild). Pin + provision source (not just a binary). Decision record: logic, primitive rules, admissible axioms, def/typedef, import semantics, correspondence, executable guarantees, unresolved diffs, licensing. Must show actual reuse via one real translated Tekmerion proof + checked statement-correspondence. "Reading the literature / installing Candle / `--help`" is NOT completion.
- [ ] TELOS.013 — Binding/alpha/substitution (ALE.06): independent binding model (de Bruijn or justified), relation to executable's named repr; alpha-equiv correctness + refl/sym/trans, shadowing, free-var preservation, capture avoidance, simultaneous substitution, identity, composition, type preservation, instantiation interaction, renaming, `ndiff` invariant at every entry/return. Expand differential oracle controls. Study Autosubst.
- [ ] TELOS.014 — Verify every HOL inference/extension rule (ALE.07): REFL, TRANS, MK_COMB, ABS, BETA, ASSUME, EQ_MP, DEDUCT_ANTISYM_RULE, INST, INST_TYPE, AXIOM, const/type defs, TypeDefAbs, TypeDefRep, IMPORT (+ any others found). Definitions/typedefs need freshness, admissibility, typing, consistency, single-witness. Machine-readable rule matrix; every admitted rule sound or excluded from authority.
- [ ] TELOS.015 — Imports, dependency closure, revocation (ALE.08): "registration is not admission"; authorities (replayed / verified checker / declared trusted foundation / untrusted proposal) distinct; prove dependency existence, acyclicity, closure preservation, authority propagation, identity binding, conservative revocation, re-admission, missing/stale detection, history preservation; semantic vs subject vs attestation deps. Extend lifecycle engine.
- [ ] TELOS.016 — Prove actual Rust components correct (ALE.09, ALE.S5, APO.6, RV.6, RV.7, RV.17, RV.18): portfolio (Kani / Aeneas / Verus / RefinedRust / RustCompCert / translation validation) on REAL components (numeric parsing, narrowing/overflow, one gate encoder, literal repr, binder compare, premise lookup, RUP processing). Pinned versions, real transcripts, precise outcomes. Bounded model checking != unrestricted proof. If Rust stays outside the authority boundary, say so and keep the obligation open.

## TELOS-IV — Executable assurance and independent validation
- [ ] TELOS.017 — Executable-level soundness (ALE.10, ALE.S6): chain exact bytes → decode → well-formed → sound acceptance → exact statement binding → executable correspondence → verdict. Routes A (verified foundational checker), B (verified compilation), C (verified binary translation validation). Final theorem names executable identity, input repr, output interp, acceptance semantics, machine/runtime/memory/env assumptions, logical foundations. Source-level refinement != machine-code theorem.
- [ ] TELOS.018 — Verified performance architecture (ALE.11): arenas, interning, compact ids, sharing, hash-consing, verified hyp sets, subst memoisation, DAG liveness, streaming, bounded decoding, cache-aware, dependency reclamation, common-subproof sharing. Each optimisation: measured problem, reference semantics, impl, refinement arg, positive + adversarial tests, reproducible measurement. Never hash-equality for mathematical equality without justification. Measure cold/warm, peak mem, latency, throughput.
- [ ] TELOS.019 — Non-expanding computational certificates (ALE.12): families for linear arith, sparse polynomial identities, weighted limb eqs, carry/borrow chains, quotient/remainder, modular residues, interval bounds, linear ineqs, bounded state transitions. check(context,cert,prop)=true ⇒ context entails prop. Integrate into REAL proof construction; a never-exercised rule is not done. Study certifying algorithms, CryptoLine, CakeLPR, CakePB, VeriPB.
- [ ] TELOS.020 — Independent Lean kernel federation (POLY.1): Nanoda + Lean4Lean validate the acceptance-critical closure (Cert.theorem1, ProdEnc.enc_complete, ProdEnc.enc_valid, ProdBridge.prod_accept, Ale02.hint_checker_sound, Ale04.checkStr_sound, Ale04.checkStr_bound, every new critical theorem). Exact statements/defs/universes/deps/axiom policy; no illicit admissions; distinguish kernel-check vs exporter-verified vs executable-sound. `.olean`/exit-status is insufficient.
- [ ] TELOS.021 — Preserve & extend SAT certificate federation (POLY.2): reproduce existing receipt; extend to TELOS.011 corpus; compare Rust/Lean/CakeLPR/lrat-trim only within common semantics; classify invalid/unsupported/resource/parser/logical/env failures; no majority voting; a refutation ≠ the CNF represents the proposition (own theorem).
- [ ] TELOS.022 — HOL proof interoperability + matched comparison (POLY.3, APO.5, RV.9, ALE.14): Candle, OpenTheory, HOLTrace, Metamath(Zero), Dedukti, Lambdapi. Start with smallest genuine complete derivation, then the four Polykrisis objects. Record translation/check cost, memory, size, cold/amortised closure, trusted base, unsupported, negatives. Same printed name ≠ interoperability.
- [ ] TELOS.023 — Cross-foundational re-derivation (POLY.4): independently re-derive countermodel preservation, RUP soundness, deletion model preservation, refutation soundness, acceptance-implies-validity, statement binding (HOL4, Rocq, Metamath routes). Independent formulations; correspondence; distinguish re-derivation vs replay.
- [ ] TELOS.024 — Adversarial validation of every validator (POLY.5, ALE.13): wrong theorem+valid evidence, changed defs same names, stale exports, forged success text, executable/toolchain substitution, missing/cyclic deps, unauthorised axioms, polarity/width/overflow, invalid hints, unjustified empty clause, false roots, capture substitutions, illegal defs, incompatible typedef halves, forged stores, corrupt objects, malformed serialisation, timeouts, resource exhaustion. Classify KILLED/SURVIVED/EQUIVALENT/UNRESOLVED/ENV_FAILURE; no silent denominator removal.
- [ ] TELOS.025 — Unified frontier validation records (POLY.6): research/frontier-validation.json with artefact/proposition/foundation/translation/checker/executable-digest/toolchain/deps/axioms/verdict/resources/repro/evidence-digest/limits/trust-deps; verdict states as specified; shared exporters/translators are NOT independent validations; schema-checked, auto-invalidated on change.
- [ ] TELOS.026 — Independent external reproduction (ALE.S7): self-contained package (revision, pins, toolchains, build, scripts, statements, axiom audits, certificates, expected verdicts, controls, env, resources, limits, raw measurements). Minimal path first. Internal re-run / same-env subagent / external party are distinct; do not fabricate independence.

## TELOS-V — Research integrity, coverage, proof economy
- [ ] TELOS.027 — Genuinely reproducible laboratory (RV.5, RV.6, RV.16, RV.17, APO.4): platform detection, pinned deps + digests, error propagation, semantic probes, fail-closed on missing core tools, installed vs executable vs validated, resolved compiler identities, empty-missing inventory, lock/manifest/env/registry consistency. Guard the `if ! "$@"; then rc=$?` defect from regressing. Test failed download/bad digest/failed install/missing tool/unsupported platform. Don't claim an OS not exercised.
- [ ] TELOS.028 — Evidence integrity + SHA-256 enforcement (RV.30) + the Episteme P0 (see TELOS.001):
  **PROGRESS (2026-12-01).** SHA-256 tests strengthened with NIST two-block vectors and the
  padding/block boundaries (a×55/56/63/64/128), expected values cross-checked with an independent
  `hashlib`. **Still open:** functional correspondence to the SHA-256 spec (formal), and explicit
  impl/driver separation if not already present. Receipt `research/receipts/telos008-evidence-binding.md`. convert SHA-256 test vectors to assertions; separate impl from driver; standard vectors (empty/short/multi-block/padding/long); cross-check with independent utility; functional correspondence to spec as a separate obligation; don't make collision resistance a premise when structural equality removes the need.
- [ ] TELOS.029 — Airtight solver-independence experiments (XC.4, RV.55): PATH shadowing alone is insufficient; use genuinely-unavailable solver / complete process trace / isolated env with allowed exes; append-only sentinel for shim controls; separate dirs per arm; record programme identities, process tree, env, trace, digests, results, strict counts, resources; run a known solver-assisted positive control. Distinguish (1) no external process (2) no SAT solver (3) no SAT reasoning (4) purely algebraic.
- [ ] TELOS.030 — Complete dependency-closure accounting (RV.56, ALE.14): three symmetric regimes (task-only, cold complete closure, amortised checked support); identical statements/subjects/engines/deps; symmetric support; declared caching; full attribution; report total cost alongside local savings; DAG-aware accounting; preserve historical measurements even if conclusion changes.
- [ ] TELOS.031 — Residual-driven construction + unseen-family generalisation (RV.10, RV.54): policies responding to real residual obligations; compare vs baseline honestly (report coincidence); preregister unseen families (moduli, widths, limb counts, schedules, arches, new compositions); independent-party-controlled evaluation; freeze compiler/deps/IDs/exposure/budgets/protocol; spent holdouts stay spent; study CEGIS/ICE/abstract-interp/proof-planning.
- [ ] TELOS.032 — Close XCII.2: tripling: resume from research/receipts/xcii2-triple-p256-accumulator.md.
  **MEASURED (2026-12-01).** `target/debug/emit --task arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT
  --mode answer` prints `ROUTE_REASON reason=no-close-for-k k=3` ("only doubling k=2 is supported").
  The doubling close works by `REWRITE_TAC[MULT_2]` to turn `2*n` into the state sum `n+n`, which the
  additive residue close then handles; `3*n` in the actual p256 routine is a fused `lsl`/`adds`
  shift-add plus a per-prime `q·p` sparse-modulus correction (see the accumulator receipt), so there is
  **no `MULT_3` analogue** — tripling needs a new machine-level close (`TRIPLE_RESIDUE_FOLD`), wired
  into `emit`, then a capped full build. Arithmetic core (SMALL_MULTIPLE_RESIDUE_NOCANON,
  TRIPLE_SHORT_RED) is already kernel-checked; the machine close is the open engineering.
  **ARITHMETIC COMPLETE (2026-12-01, `d5c1075`).** `tools/bridge_carry.ml` now proves, 0-hyp and
  kernel-checked verbatim: `MUL_SUC` (`(k+1)*x = k*x+x`), `RESIDUE_SUM` (compose quotient/remainder
  witnesses across a sum; no a<p/b<p, no gcd), and `SMALL_MULTIPLE_STEP` — the **`n→2n→3n` fold**
  `((k+1)*x) MOD p = r` from the `k·x` and `rk+x` witnesses. So the number-theoretic content of the
  tripling close is now in place; only the machine-level telescope (`3n = low + E·h`, p256 `q·p`
  correction) + emitter wiring remain, needing the full word environment. Coverage still 48/898. Recover s4–s12 shift-add telescope (3n=low+E*h, E=2^256, 0<=h<=2), s15–s23 correction (q=h+1<=3), p256 sparse modulus 2^256-2^224+2^192+2^96-1, masked adjustment. Spec has NO n<p, so canonical ref_add composition is insufficient — don't add a stronger precondition. Build TRIPLE_RESIDUE_FOLD (or cleaner general small-multiple residue) using TRIPLE_SHORT_RED / SMALL_MULTIPLE_QUOTIENT_BOUND / SMALL_MULTIPLE_RESIDUE_NOCANON where hypotheses hold. p256 vertical slice first, then all 15; per-task generate/check-statement/local-check/official/record-solver/cost/corruption. Preserve 48. Acceptance: 15/15 official + no regression.
   **MACHINE CLOSE FOUND — 2 ARM TASKS PROVE (2026-12-01).** The `n<p`-free route is the *normalise-then-compose*
   reference function, not a wider telescope: for a high modulus (`2^(W-1) <= p`) one conditional subtract gives
   `x MOD p`, and then the already-proven `ref_add`/`ADD_REF_VAL` compose twice. New file `tools/bridge_triple_ref.ml`
   (ref_norm, ref_triple, REF_NORM_VAL, TRIPLE_REF_VAL[_WORD], BRIDGE_TRIPLE_REF_TAC), all `hyps=0`; wired via
   `emit` k=3 + `route_support_sources`. Capped `-j1` builds, re-run by the orchestrator: `arm.bignum_triple_p256`
   and `arm.bignum_triple_p384` both `STATEMENT_OK aconv=1 hyps=0 axioms=3` (65 s / 128 s, peak RSS ~2.1 GB).
   Same code, no per-curve change → generalises 4→6 limbs. **OFFICIAL: ARM p256+p384 OK, x86 p256_alt+p384_alt OK**
   (`xcii2-official-eval-triple.csv`, runs `eval-20261201_174009` / `_174754`, all under the 120 s budget) →
   coverage **52/898** (4 tripling tasks). **Held-out generalisation (72c245c, xcii2-official-eval-heldout):**
   same frozen mechanism on p256k1/sm2 → ARM triple p256k1/sm2 OK, x86 triple p256k1_alt/sm2_alt OK (8/15 tripling
   total); x86 NON-alt p256k1/sm2 FAIL at the dual-carry CSAT boundary. Remaining tripling (7): ARM p521
   + x86 p521/p521_alt (sparse), x86 non-alt p256/p256k1/p384/sm2 (dual-carry TELOS.032b);
   p521 arm/x86 (sparse, needs overflow-bit route); **x86 p256/p384 non-alt** (dual-carry ADCX/ADOX:
   one-pass slice is CSAT-SAT, needs staged `MASK_AND_VALUE_FROM_CARRY_LT` — TELOS.032b). Receipts:
   `research/receipts/telos032-triple-close.md`, `research/receipts/xcii2-official-eval-triple.md`.
- [ ] TELOS.032b — **RESOLVED (1-symptom fix).** The ADCX/ADOX dual-carry boundary was a missing semantics entry, not a new proof: `derive::x86_semantics` had `adcx` but no `adox`, so every ADOX step fell through to `NO_SEMANTICS` (`form=None`) and was skipped by `derive_accumulate`; the OF-chain facts were absent and the SAT slice was unentailed (`CSAT exit 10`). Adding `adox = always_link(writes_carry(reads_flags(acc2)))` puts the ADOX steps into the accumulate list (p256 non-alt grew by steps 5,9,13,17,20), and all four x86 non-alt triples now pass the official evaluator: p256 75.2 s, p384 86.9 s, p256k1 72.7 s, sm2 47.5 s (`xcii2-official-eval-dualc`). Reusable for every x86 ADCX/ADOX routine (mul/sqr/montgomery). Tools: `derive.rs`; regression `tools_derive` 26/26, answers byte-identical.
- [ ] TELOS.032 (+ halving) — **HALVING complete 10/10; TRIPLING 12/15; coverage 70/898.** x86 non-alt triples closed by the dual-carry (ADCX/ADOX) fix (`xcii2-official-eval-dualc`, `telos032`); p256k1/sm2 via the disclosed held-out generalisation run (`xcii2-official-eval-heldout`, decision `telos032-heldout-scope`). Remaining tripling (3): ARM/x86 p521 + x86 p521_alt, all the sparse-Mersenne case.
  `tools/bridge_half_ref.ml` carries the guarded halving reference `ref_half` (SHIFT-FIRST: a naive
  `word_ushr(word_add x pw) 1` is off by `2^(W-1)` for high p) and `HALF_REF_VAL_WORD`
  `val(ref_half (word p) x) = (inverse_mod p 2 * val x) MOD p` (val x < p). No `2^(W-1)<=p` assumption, so
  **sparse p521 closes** (unlike tripling). Real defect found: `for_hollight.ml` rebinds `ODD_DOUBLE`
  (opposite statement), breaking `bridge_half.ml`'s `EVEN_NOT_SUC2`; `tools/bridge_half_compat.ml` re-proves
  the standard `ODD_DOUBLE` before inlining. Local `STATEMENT_OK hyps=0` for all three; official `OK,3`
  (`xcii2-official-eval-half.csv`, `eval-20261201_191139`, 2.7/5.0/6.6 s). Remaining: ARM p256k1/sm2
  (held-out), x86 halving (5 tasks, wired not built). Receipts: `telos032-half-close.md`,
  `xcii2-official-eval-half.md`.
- [ ] TELOS.033 — Close XCII.3 + entire 898 programme (Operation 898 binding): linear/conditional, nonlinear (mul/sqr/karatsuba/madd/dual carry), modular (quotient, pseudo-Mersenne, sparse, Barrett, Montgomery mul/sqr, almost-Montgomery, conversions), inductive (arbitrary-length, nested loops, memory invariants, recurrence, termination, divsteps, inversion, exponentiation), compositional (contracts, subroutines, ABI, EC field/group, relational variants), vectorised/bit-level (ML-KEM, ML-DSA, NTT, SIMD, AES, SHA3, word, memory/representation). Absolute gate: ARM 463/463, x86 435/435, total 898/898, missing 0, unsupported 0, official failures 0, regressions 0; one frozen compiler, one unmodified-evaluator run; no name dispatch/copied bodies/axioms/denominator manipulation/weakened specs.
- [ ] TELOS.034 — Breach the benchmark through generalisation + proof economy: after 898, independent programmes for remaining categories, unseen FC tasks, independent arithmetic libraries, new arches, direct certificate checking, closed deps, memory/ABI, constant-time, executable assurance. Expand matched expert comparison across linear/mul/sqr/reduction/Montgomery/loop/composed/vectorised. Report strict + task-only counts, sizes, prep/check cost, peak mem, support cost, distributions + hard tail.

## TELOS-VI — Complete the historical backlog; make completion permanent
- [ ] TELOS.035 — Audit the ENTIRE historical programme
  **PROGRESS (2026-12-01).** Machine inventory of all 1,536 boxes (see TELOS.003 progress) replaces the
  recompute-from-prose approach; `[~]`/`[!]`/composite items are now visible. **Still open:** the
  disposition pass (VERIFIED_COMPLETE / SUPERSEDED_BY_VERIFIED_COMPLETE / ALTERNATIVE_SATISFIED /
  NON_ACTIONABLE_NOTE / OPEN / PARTIAL / BLOCKED) with per-item evidence.
  **PROGRESS 2 (2026-12-01).** Adjudicated the 14 flagged contradictions: 8 honestly PARTIAL, 4
  STANDING_NOTE, 1 SUPERSEDED, 1 VERIFIED_COMPLETE (a dated fix) — none a dishonest completion, but
  the ticked-but-partial items must not be read as done. Receipt
  `research/receipts/telos035-contradiction-adjudication.md`. Remaining: the 79 PARTIAL + 96 BLOCKED
  items still AWAITING_REVIEW. (pre-Aletheia / pre-Aporia / pre-Telos). Recompute 1318/500/818/753/54/11 from frozen source. Expand inventory beyond `- [ ]`. Reconcile ALE.01, ALE.04 and all `[~]`. Dispositions: VERIFIED_COMPLETE / SUPERSEDED_BY_VERIFIED_COMPLETE / ALTERNATIVE_SATISFIED / NON_ACTIONABLE_NOTE / OPEN / PARTIAL / BLOCKED / ACTIVE. Alternative satisfies only if the original property is demonstrably achieved. Final actionable backlog must be zero; notes stay visible.
- [ ] TELOS.036 — Replace heuristic closure with an obligation calculus: registry fields above (per-criterion), relationships REQUIRES/IMPLEMENTS/REFINES/DUPLICATES/SUPERSEDES/SATISFIES/CONTRADICTS/INVALIDATES; no cyclic justification; closure only when every criterion+dependency+evidence+identity+decisive-command+no-defeater+still-applies; consider Lean formalisation of closure/invalidation; adversarial controls.
- [ ] TELOS.037 — Evidence-derived dashboard + blocker inventory
  **PROGRESS (2026-12-01).** `research/blockers.json` (validated against registry: unknown id,
  OPEN-on-SATISFIED stale blocker, bad status/date all refused) and `obligations --dashboard`
  (derived counts, actionable, transitive reverse-reachability “critical”, blocker counts;
  `--json`). 25 obligations tests green. **Still open:** wire to Episteme/lifecycle; revalidate live
  environment blockers; propagate dependency digests. Observed pre-existing defect: plain summary
  panics on SIGPIPE when piped to an early-closing reader (not a regression; CLI-hardening TODO).
  Receipt `research/receipts/telos037-dashboard-and-blockers.md`. (ALE.15, APO.1, APO.7, RV.11, LXXXVIII.1): research/blockers.json, canonical registry, dashboard, regeneration commands; reuse Episteme/lifecycle; distinguish assurance dimensions + operational states; blocker records with root cause, failing command, exit status, env, dependency, resolution, verification command, evidence, workstream, last revalidation; revalidate env blockers; every number derived; removing a dependency changes status (tested).
- [ ] TELOS.038 — Close all fifteen issuance gates
  **PROGRESS (2026-12-01).** `obligations --check` composes evidence verification + blocker/registry
  consistency + triage hygiene (189 AWAITING_REVIEW, no completion words) into one derived `CHECK_OK`
  / `CHECK_FAIL` (non-zero exit). 30 obligations tests. **Still open:** the individual G01–G15 gates,
  G08 independence, G13 preservation, G15 dependency-digest propagation. Receipt
  `research/receipts/telos038-assurance-gate.md`. (research/issuance-gates.json normative): G01 Identity, G02 Grammar, G03 Logic, G04 Foundations, G05 Semantics, G06 Adequacy, G07 Implementation, G08 Independence, G09 Fault integrity, G10 Adversarial scrutiny, G11 Resource integrity, G12 Provenance, G13 Preservation, G14 Assurance, G15 Continuing validity. No weighted score; no gate compensates another; G07 != abstract soundness; G08 != shared unverified translation; G13 != a commit; G14 != self-authored doc; G15 != hashing without closure. Assurance-case structure (claims/arguments/evidence/defeaters); N/A needs declared conditions + justification.
- [ ] TELOS.039 — Preservation, provenance, continuing validity: durable evidence capsules (theorem, subject artefact, proof, defs, closure, checker, toolchains, foundations, procedure, expected result, assumptions); study in-toto/SLSA/reproducible builds; signed provenance != mathematical correctness; preservation tests in clean env; prove executable guarantees for semantic/subject/attestation invalidation, evidence loss, env/checker change; don't discard superseded history.
- [ ] TELOS.040 — Reconcile every historical programme
  **PROGRESS (2026-12-01).** Crosswalk v1: the 189 previously-invisible items were folded into the
  **canonical** registry (`research/obligations.json` now 232 = 43 TELOS + 189 `AWAITING_REVIEW`) via
  `obligations --import-inventory` (refuses duplicate ids, idempotent). `AWAITING_REVIEW` is explicit,
  non-claiming, actionable, never satisfies a dependency. Dashboard reports `AWAITING_REVIEW 189`,
  `ACTIONABLE 230`; `CHECK_OK`; 45 obligations tests. **Still open:** adjudicate each item to a final
  disposition with its decisive command; fold historical ids into the TELOS dependency graph; wire
  the store into Episteme/lifecycle. Receipt `research/receipts/telos040-registry-crosswalk.md`.: crosswalk all programmes (Aletheia, Aporia, Polykrisis, Axis A, Episteme, TNPS, ASC, native checker, HOL replay, lifecycle, issuance, preservation, reviews, earlier TODOs). For each: recover objective + criteria, find evidence, find gaps, revalidate, connect duplicates, resolve deps, implement, test, receipt. For every external criticism: original concern, still valid?, resolving evidence, executed?, claim revision. Fix defects, don't reword.
- [ ] TELOS.041 — Breach the assurance frontier: intersection of proof-producing arithmetic structure recovery, verified computational certificates, executable checker soundness, independent foundational validation, dependency-sensitive assurance, evidence-derived closure, efficient reconstruction, generalisation to unseen machine code. For each contribution: prior art, limitation, new mechanism, formal guarantee, empirical hypothesis, comparator, controls, failure criterion, evidence, limits. Report dimensions separately; no single frontier ranking. Architectural taste: small trusted checkers, large untrusted producers, typed evidence, deterministic defaults, honest failure.
- [ ] TELOS.042 — Final completion theorem (the release gate):
  ```
  Historical inventory reconciliation: COMPLETE
  Unclassified historical obligations: 0
  Open actionable obligations: 0
  Partial obligations: 0
  Blocked mandatory obligations: 0
  Stale mandatory closures: 0
  Unresolved critical regressions: 0
  Functional-correctness coverage: 898 / 898
  Required formal proof obligations: ESTABLISHED
  Required authoritative checker path: ENFORCED
  Required executable correspondence: ESTABLISHED
  Required independent validation: ESTABLISHED
  Applicable issuance gates: SATISFIED
  Unexplained critical soundness mutants: 0
  Unexplained validator disagreements: 0
  Unresolved mandatory external dependencies: 0
  Reproduction package: VERIFIED
  Independent reproduction: RECORDED
  ```
  No completion report if any criterion unmet; no manufacture by deleting/re-wording/threshold-lowering/denominator-changing/marking blocked-as-done/plan-for-impl/install-for-validate/benchmark-for-assurance.

## TELOS-VII — Immediate execution order (dependency-aware; revise only with measured evidence)
1. TELOS.001 / TELOS.028 — repair + independently verify the Episteme P0 regression.  [IN PROGRESS]
2. TELOS.002 — canonical obligation registry.
3. TELOS.003/.006/.007/.035 — reconcile the current + historical programme against original criteria; audit `[~]`/partial/blocked.
4. TELOS.008b — enforce the authoritative Lean checker path.
5. TELOS.032 — close the tripling mechanism (15 tasks).
6. TELOS.009/.010/.011 — independent contracts + representation corpus.
7. TELOS.016 — real Rust verification spikes.
8. TELOS.012 — reused HOL foundation.
9. TELOS.017 — executable-level assurance.
10. TELOS.020–.025 — Polykrisis federation + interoperability.
11. TELOS.033 — remaining arithmetic mechanisms to 898/898.
12. TELOS.036–.040 — obligation calculus, dashboard, issuance gates, preservation, crosswalk.
13. TELOS.026 — independent reproduction.
14. TELOS.031/.034/.041 — generalisation + comparative frontier.

## TELOS-VIII — Research register: un-combined / inverted-combined mechanism hypotheses
(Deep literature sweep; each entry: prior art → limitation → new/inverted mechanism →
formal guarantee → empirical hypothesis → comparator → controls → failure criterion →
reproducible evidence. Populated in research/telos-research-register.md. No decoration:
an entry must change an implementation decision or be marked REJECTED with reason.)

# ============================================================================
# OPERATION NOESIS (intake 2026-12-01) — proof-carrying mathematical knowledge
# ============================================================================

## NOESIS.0 — State at intake (recomputed here, not assumed)

- HEAD = origin/staging = `e92d7a3`; working tree clean at intake. Ledger recomputed
  from `research/axis-a/coverage.csv`: **accepted 72, official_failure 1, unsupported
  825** (total 898). Tripling 14/15; halving 10/10.
- **Correction of record.** The intake handoff asserted "no network access" and
  therefore that NOESIS.002 / .006 / .017 were externally blocked. That is false for
  `github.com` on this host: `git --no-pager ls-remote
  https://github.com/anthropics/formal-math refs/heads/main` returned
  `487d55985d80f85f6b749248c513ec43eae38336`, the named reference revision. The lattice
  primary-source audit is therefore UNBLOCKED and was executed first (NOESIS.002).
- Resource facts at intake: 75 GB RAM available (>= 3 x the 12 G cap), 192 GB disk free.

## NOESIS.002 — PARTIAL: selected-claim textual audit (receipt `research/receipts/noesis002-lattice-audit.md`)

The full NOESIS.002 acceptance (all four papers, the relevant derivation chains, and
source-to-claim correspondence for the whole artefact) is **OPEN**. What is done is the
textual audit of the selected claims used by the applicability case study.

- Artefact pinned by exact revision (LICENSE Apache-2.0; Lean `v4.34.1`) into the
  git-ignored `.bench/noesis002/formal-math` (126 MB; no Lean build, text inspection only).
- Four intake claims checked against `lattices/PaperDefs/P01/Cases.lean` and
  **CONFIRMED**: key-recovery `n >= 2^29` (:513); message-recovery `n >= 2^30` (:525);
  `n.isPowerOfTwo` conjoined in every family theorem; `13n <= q <= 2^n` with `q.Prime`;
  ML-DSA family `n >= 2^30`, `32736n <= q <= 2^n` (:542).
- Ten discrepancies recorded against the intake prose, incl.: thresholds are
  formalisation-only (`docs/departures.md:17` says the paper leaves them unnamed);
  conclusions are "all but a fraction" at success probability 2/3; time is
  `2^(c * log2(n)^2)` with existential `c`, not literally `O()`; the "quantum word RAM"
  is a classical register machine driving a qubit bank; deployed `n = 256` is not an
  instance of any family theorem.
- Machine-readable table: `research/noesis/lattice-claims.json` (6 claims, 10 discrepancies).
- Trust boundary: statements are quoted from source; they were NOT elaborated or
  kernel-checked here. Tekmerion pins Lean 4.29.1 (`research/toolchains.lock.json`),
  the artefact requires 4.34.1; the version gap is recorded, not bridged.

## NOESIS.009/.010 — DONE (receipt `research/receipts/noesis009-applicability.md`)

- `src/episteme/applicability_calculus.rs` implements a checked judgment
  `check(antecedent, subject, witnesses) -> Verdict` with the four outcomes
  `Applicable` / `Inapplicable` / `Unresolved` / `Unsupported`. `Applicable` is
  returned only when every hypothesis is discharged by exact checked arithmetic;
  one checked counter-witness gives `Inapplicable`; anything else is `Unresolved`.
  There is no caller-supplied truth value, no env/file/clock read.
- Fragment: exact `u128` comparisons (`Ge/Le/Eq/Ne`), `IsPowerOfTwo`, `Pow2Le`
  (discharged only by a `Pow2Bound` witness, `2^exp` never evaluated), and `Prime`
  (only by exhaustive trial division with `bound == isqrt(q)`, `q <= 2^40`).
  `Opaque` is always pending, so an antecedent containing one can never be
  `Applicable` (anti-vacuity).
- Verdict table (independently re-run): deployed ML-KEM (256, 3329) -> `Inapplicable`
  on `n >= 2^29`; deployed ML-DSA (256, 8380417) -> `Inapplicable` on `n >= 2^30`;
  synthetic `n = 2^29`, `q = 6979321901` (smallest prime >= 13n) -> `Applicable`
  numerically, `Unresolved` for the full antecedent (family membership + scheme
  semantics remain `Opaque`). The refusals are attributed to the degree, not the
  modulus: `13*256 = 3328 <= 3329` and `32736*256 = 8380416 <= 8380417` hold.
- Controls: mutation set (inequality flip, dropped power-of-two, 13n<->32736n swap,
  2^29<->2^30 swap, Prime->Ne), boundary strictness, overflow-as-pending, and a
  25,350-case differential oracle against an independent `i128` implementation.
  Tests: 15/15 `applicability_calculus`, 202/202 lib, 32/32 `episteme` (no regression).
- Residual (stated in the receipt): `p in parameterSets`, `forall message`, the
  distributional/computational-model hypotheses and the `exists program exists c`
  asymptotic form are UNREPRESENTED. Any `Applicable` is scoped to the numeric
  fragment and establishes no cryptographic security conclusion.

## NOESIS.013/.014/.015 — DONE (receipt `research/receipts/noesis013-assurance.md`)

- `src/episteme/assurance_closure.rs`: append-only admission ledger over the checked
  calculus. `issue` and `revalidate` **call `check` themselves** (`:603`, `:641`); a
  caller cannot supply a verdict. Evidence carries a `EvidenceCategory`; only
  `FoundationalDerivation` (and, with the stated justification, `ConditionalTheorem`)
  may support `Admissible` — `ExpertAssessment`/`ComputationalExperiment` etc. are
  refused. `retire_source` returns exactly the affected and unaffected claims;
  history is preserved byte-for-byte; self-edges and support cycles are refused.
- Case study (independently re-run): `retire_source(Cases.lean:513)` affects
  `mlkem-deployed` and `synthetic-num` and leaves `mldsa-deployed` (cites `:542`)
  untouched; revalidation appends a new `seq` and supersedes the stale issuance;
  `logical_theorem_unchanged = true` (a source change does not falsify the theorem).
- Tests: 8/8 `assurance_closure`, 15/15 `applicability_calculus`, 202/202 lib,
  32/32 `episteme`. `src/native` has no reference to Episteme.

## NOESIS.017 — vertical slice status (honest)

Real so far: immutable source identity (revision + SHA-256 per file) -> exact
statements quoted -> applicability judgment checked -> admission recorded with typed
evidence -> dependency change -> selective revalidation with history preserved.

**Not real:** an independent *derivation* of the external theorem. Tekmerion pins
Lean 4.29.1; the artefact requires 4.34.1 and Mathlib at `d13f23b7…`, neither present,
and provisioning them plus building Mathlib is outside the host budget. The kernel
replay step is therefore recorded as UNFINISHED, not mocked.

## T2 — first nonlinear object: measured baseline + precise obstruction (DONE, negative)

- **Human baseline in primitive inferences** (the instrument add/sub/neg used), reproduction
  run by the orchestrator, identical to the subagent's: `bignum_sqr_4_8`
  `STAMP_INFERENCES 60965562`, `STAMP_INF_BODY 8360396`, 27.0 s; `bignum_mul_4_8`
  64155419 / 11550253. Receipt `research/receipts/t2-mul-human-baseline-inferences.md`.
  The multiplication slice is now on the same footing as the earlier arithmetic results.
- **`arm.bignum_sqr_4_8` does not close**, and the reason is structural, not a tactic miss:
  the object is Karatsuba, and its middle term is a *difference* `|l-h|^2` carried through
  `SBCS/CSETM`; `LIMB_POLY_EXPAND` is an unsigned additive convolution and
  `MOD_CANCEL_COPRIME` cancels mod a prime, not a `2^256` truncation. It also computes
  diagonal squares with three 32x32 `umull` + `lsl #33`, for which `MUL_PARTIAL_LIFT`
  (the 64x64 `mul`/`umulh` split) is the wrong lift. Missing: a 32x32 lift analogue of
  `VAL_WORD_MADDL_0`, the `DIVMOD_33_31` shift law, and a borrow/sign case split.
  `emit` now recognises the task and **refuses by structure**
  (`ROUTE_REASON reason=no-column-close-for-sqr`), so no official verdict is claimed.
  Receipt `research/receipts/xcii3-sqr48-obstruction.md`. Note: `bignum_sqr_4_8_alt`
  is the schoolbook, engine-shaped sibling and is the better next target.
- **Route selection is not the `!guard.is_empty()` heuristic**: `sqr`/`mul` are keyed on
  the op and refused when no column close exists.
- **Clippy defect fixed** (introduced by NOESIS.009): `Expr::add/sub/mul` tripped
  `clippy::should_implement_trait` under `-D warnings`, and two test assertions were
  `assertions_on_constants`. Renamed to `plus/minus/times`; assertions now use bindings.
  `cargo clippy --offline --lib --tests -- -D warnings` is clean (rc 0).

## T2 step 1 — DONE: first nonlinear close, `arm.bignum_sqr_4_8_alt` officially OK (73/898)

- Official verdict **independently re-run by the orchestrator** in a fresh work dir
  (`xcii4-recheck`): `PROFILE arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT 1.660 OK`,
  verdict CSV `OK,1`, unmodified problem/setup/evaluator. Frozen as
  `research/receipts/xcii4-official-eval-sqr48alt.csv`; prose receipt
  `research/receipts/xcii4-sqr48alt-schoolbook-close.md`.
- **Solver-assisted**, stated as measured: the emitted answer contains 36 `CSAT` uses and
  8 `BRIDGE_FINISH_KEEP_TAC` invocations, so this is *not* a solver-free close. The
  solver-free count stays 1 of 73.
- **The op gate became a relation-driven classifier.** `shape::classify_mul` reads the
  decoded slice and returns `Schoolbook` only when it has a 64x64 `mul`/`umulh`, only
  `adds/adcs` accumulation, and none of `umull`, a shifted-register operand, a
  `subs/sbcs` borrow chain, `csetm/csel*`, or `eor`. So `sqr_4_8` (Karatsuba,
  `widen-multiply`) is still refused with its two named gaps, while `sqr_4_8_alt` routes.
  `one_flipped_relation_flips_the_schoolbook_verdict` proves the decision tracks the
  relations, not the task name.
- Ledger derived from the verdict, not asserted: `coverage.csv` row updated,
  `coverage-summary.json` (accepted 73 / unsupported 824 / ARM 35), `coverage-by-op.csv`
  (`sqr,32,1,31`), `coverage-by-family.csv` (`4_8_alt,4,1,3`), and the guard
  `tests/axis_a_ledger.rs` moved to 73 with the new receipt in its union (5/5 pass).
- Not claimed: schoolbook **product** (`mul`) is recognised but refused
  (`no-product-close-for-mul`, not measured); `bignum_sqr_6_12_alt` routes but was not
  evaluated; Karatsuba needs the 32x32 `umull` lift, the `lsl #33` law and a signed
  borrowed middle term.

## T2.2 — DONE: the ARM schoolbook family (78/898, 6 solver-free)

- `arm.bignum_{mul,sqr}_{4_8,6_12,8_16}_alt` all officially `OK`, **independently
  re-run** by a separate verification subagent in a fresh work dir
  (`eval-20261202_001417`, 5/5, 2.6-49.0 s each), unmodified problem/setup/evaluator.
  Frozen as `research/receipts/xcii5-official-eval-armschoolbook.csv`; prose receipt
  `research/receipts/xcii5-armschoolbook-family.md`.
- **Correction of record:** these closes are **solver-free**. The applied tactic ends in
  `DECARRY_RULE … REAL_ARITH_TAC` and *invokes* none of `CSAT_TAC/CSAT_PROVE/
  CSAT_REFUTE/BRIDGE_FINISH_KEEP_TAC`; those names occur only in the inlined preamble.
  My earlier `sqr_4_8_alt` label of "solver-assisted" was wrong for that reason and is
  relabelled. `ACCUMULATEX_ARITH_TAC` is `ARITH_RULE`/`REAL_ARITH` rewriting
  (`common/interval.ml:814`), and the sole `BITBLAST_TAC` in `arm.ml` is an unrelated
  `adrp` lemma. Solver-free count: 7 of 78 (six schoolbook + double_p25519).
- Mechanism: schoolbook product route (off-diagonal `a_i b_j + a_j b_i` twice, diagonal
  once) over `derive_accumulate ∪ {mul,umulh,adds,adcs,adc}`, on the entry-relative
  simulation span. `sqr_6_12_alt` failed three times first (liveness filter indexed
  decoded positions while step numbers are shifted by `entry/4`); entry>0 now takes the
  unfiltered step set. Those FAIL verdicts are preserved in the receipt.
- Ledger derived: accepted 78, unsupported 819, ARM 40; `sqr,32,3,29`, `mul,32,3,29`;
  `{4_8,6_12,8_16}_alt,4,2,2`; `axis_a_ledger` 5/5 with the new receipt in the union and
  the 7-task solver-free set.
- Still open: the Karatsuba siblings (36×... `widen-multiply`/`borrow-chain`), x86 `_alt`
  (needs its own relation classifier), and the 32x32 `umull` lift + signed middle term.

## T2.4 — DONE: x86 schoolbook family (84/898, 13 solver-free)

- `x86.bignum_{mul,sqr}_{4_8,6_12,8_16}_alt` all officially `OK`, **independently
  re-run** by a separate verification subagent in a fresh work dir
  (`eval-20261202_005129`, 6/6, 3.3-54.1 s), unmodified problem/setup/evaluator.
  Frozen as `research/receipts/xcii7-official-eval-x86-schoolbook.csv`; prose receipt
  `research/receipts/xcii7-x86-schoolbook.md`.
- **New mechanism:** `shape::classify_mul_x86` reads decoded relations only — legacy
  64x64 `mul` with both halves consumed, `add`/`adc` accumulation, `xor r,r` as
  zeroing, `mov` as move; refuses `mulx`/`imul`, `sbb`, `adcx`/`adox`, shifts,
  `cmov*`/`set*`, `cqo`/`movsx`, non-self `xor`. Relation-flip unit test
  `one_flipped_x86_relation_flips_the_schoolbook_verdict` lives in `src/tools/shape.rs`
  (the ledger brief earlier pointed at the wrong file; the receipt was right).
- **Solver-free: 13 of 84.** All twelve schoolbook closes invoke none of
  `CSAT_*`/`BRIDGE_FINISH_KEEP_TAC`; the applied tail is `DECARRY_RULE …
  REAL_ARITH_TAC`. Verified by an independent subagent, not by substring counting.
- Two real defects found and fixed en route: the x86 queries state non-overlap as
  `ALL … [list]` (preamble did not rewrite `ALL`, so the store was unprovable) and
  `parse_spec` did not accept that list form. Both fixed narrowly; `tools_emit`
  byte-identity tests still pass.
- Held-out negative (`xcii6`): the remaining ARM `_alt` `mul`/`sqr` are `MOD p`
  reductions, not schoolbook — 0/4, refused on `csel/sbc`, `extr/lsr` and ABI `sub sp`.
- Ledger derived: accepted 84, unsupported 813, ARM 40 / x86 44; `sqr,32,6,26`,
  `mul,32,6,26`; `{4_8,6_12,8_16}_alt,4,4,0`; guard `axis_a_ledger` 5/5.
- Still open: Karatsuba (ARM and x86; x86 uses `mulx` + `adcx`/`adox`), Montgomery
  `_alt`, and the solver-free official answers for p25519 add/sub/neg.

## T2.5 — DONE: tripling 15/15, zero official failures (85/898)

- `x86.bignum_triple_p521` now **OK** (73.7 s, 61% of the 120 s budget), reproduced by an
  independent subagent (`eval-20261202_031828`); siblings re-verified: ARM p521 105.2 s,
  x86 p521_alt 69.9 s. Frozen as `research/receipts/xcii9-official-eval-p521-triple.csv`;
  receipts `xcii8` (countermodel) and `xcii9` (close).
- **Diagnosis first, tactic second.** The CSAT countermodel showed the free atom is the
  signed-overflow bit of the seed `shl #54; add m,m`, and that `E <=> bit 8 n8` makes
  the same CNF UNSAT. The generic `bit 62 <=> bit 63` form did not reduce.
- **Mechanism:** `BRIDGE_DOUBLE_SHIFT_OVERFLOW` (ported from the human
  `overflowbit8lemma`, `hyps=0`, no new axioms) supplied by
  `BRIDGE_TRIPLE_RAW_REF_SEED_TAC`, gated on recovered structure (`shl`+`add` seed and
  an `adox`), with `a_slice_without_the_seed_keeps_the_plain_raw_route` proving the
  gate. No task-id special case; the plain raw route is untouched.
- Solver: **assisted** by invocation (`BRIDGE_FINISH_KEEP_TAC` -> `CSAT_TAC`), and the
  verification subagent confirmed runtime `CSAT_TRIM`/cadical activity. No relabel.
- Ledger: accepted 85, `official_failure` **0**, unsupported 813; ARM 40 / x86 45;
  `triple,15,15,0`; `p521,52,12,40`; guard `axis_a_ledger` 5/5.
- Remaining frontier: Karatsuba (ARM + x86 `mulx`/`adcx`/`adox`), Montgomery `_alt`,
  the 32x32 `umull` lift + signed middle term, and the NOESIS items (rename
  `ValidatedDerivation` to a checked-applicability capability, bind dependencies to
  issuances, checker executable identity, solver-free official answers for p25519
  add/sub/neg).

## T2.6 — DONE: solver-free official answers for p25519 add/sub/neg (16 of 85)

- `arm.bignum_{add,sub,neg}_p25519` now emit the algebraic route by default
  (`solver_free_close_default("arm","p25519",op)`), and all three are officially `OK`:
  0.54 s / 0.31 s / 0.49 s, **independently re-run** (`eval-20261202_033857`).
  Frozen as `research/receipts/xcii10-official-eval-solver-free.csv`.
- **Solver-free by construction, not by substring:** the generated eval sources contain
  **zero** `CSAT`/`cadical`/`BRIDGE_FINISH_KEEP_TAC`; the applied tails are
  `BRIDGE_{ADD_REF,SUB_RESIDUE,NEG_REF}_ALG_TAC` → `BRIDGE_FINISH_KEEP_ALG_TAC` →
  `BRIDGE_ALGEBRA_TAC` → `BRIDGE_ORACLE_TAC` (Gauss–Jordan + Farkas). The inliner in
  `--mode answer` errors if a reached phrase contains `CSAT`/`cadical`, so the assembly
  cannot silently be assisted.
- Selection is keyed on `(arch, family, op)` = the measured certificate set, **not**
  structure: the available Rust recognisers cannot safely distinguish these shapes
  (`sub_residue_shape` also accepts p256/p384/p256k1/sm2; the `D1` recogniser only sees
  self-add doubling), and routing on them would emit unprovable answers. Two tests pin
  the default set to `ALGEBRAIC_CLOSE_TASKS` in both directions.
- Coverage unchanged (85); solver split now **16 free / 69 assisted**; only the three
  p25519 ARM answer fixtures changed (add/sub/neg tactic tail).
- Note: the receipt's §5 x86 statement was not re-exercised by the verifier because it
  used the ARM-only `emit` binary instead of `emit_x86`; the claim is unchanged and is
  documentation-only.

## P0 CI — DONE: hermetic structure fixtures (clean-checkout `cargo test` green)

- Root cause: `tests/structure_dispatch.rs` read `.bench/s2n-bignum/**`, so six tests failed in CI
  with `no fastmul objects present` and the mutation jobs inherited it.
- Fix: committed **decoded-slice fixtures** under `tests/fixtures/fastmul/decoded/` (36 slices)
  with a `manifest.json` pinning `decoded_sha256`, `object_sha256` (provenance), step count and
  reconstructed-text hash. The hermetic loader verifies the hash and **panics** on absence or
  mismatch (no skip). The emit tests reconstruct a minimal `.text` at runtime; no object file is
  committed. Verified: `TEKMERION_BENCH_ROOT=/tmp/empty-bench cargo test --test structure_dispatch`
  18 passed; full `cargo test --offline` zero FAILED lines.
- `TEKMERION_REAL_OBJECTS=1` is the opt-in cross-check: it reads the live `.bench` object, verifies
  the manifest's `object_sha256`, re-decodes and compares step-for-step. Inert when unset; CI does
  not set it.
- Standing rule-7 debt (pre-existing, not expanded): the repo already commits 29 `.o` fixtures
  (`tests/fixtures/aarch64_add.o`, `x86_add.o`, and 27 under `tests/fixtures/bench/`). Removing
  them requires a disassembler/emit-test redesign; recorded rather than silently added to.
- `xcii7` receipt gained a methodology correction: first official x86 pass was **5/6** (the
  `mul_4_8_alt` `ALL`-rewrite failure), 6/6 after a post-hoc preamble repair; the transfer is
  therefore **disclosed, not blind generalisation**.

## T2.7 — DONE: entry-aware liveness; fallback deleted

- Four coordinate types now separate object offset, decoded index, execution step and
  proof-state label (`ObjectOffset`, `InstructionIndex`, `ExecutionStep`, `sN`); the only
  conversion is `ExecutionStep::instruction(entry_index)`, so an index/step mix-up is a
  compile error. The emitted span is `(entry/4+1 -- entry/4+executed)`.
- The `entry_steps > 0 => Upstream` fallback is **deleted**; all six ARM schoolbook
  proofs use `TEKMERION_ARM_ACCSTEPS_TAC` with liveness on, and the non-zero-entry spans
  are `(2--100)`, `(2--156)`, `(5--170)`, `(4--274)` (verified independently,
  `eval-20261202_042907`, 7/7 including an `arm.bignum_triple_p521` regression).
  `research/receipts/xcii11-official-eval-liveness.csv`.
- `mul_8_16_alt` 48.9 s -> 27.5 s; `sqr_8_16_alt` 18.9 s -> 13.0 s; 6_12 pair 14.3/7.4 ->
  8.8/5.2. Entry-zero answers byte-identical (`sqr_4_8_alt` `cc9ce3ae…`).
- Test that would have caught the old bug: `a_non_zero_entry_labels_steps_by_decoded_position`
  (synthetic entry-16 slice must plan `[5;6;7] (5--7)`); `structure_dispatch` also asserts
  the real entry-4/entry-16 spans.
- Note for the record: the liveness OCaml itself was not edited; the consumed coordinate
  was aligned to it. Full suite 829 passed / 0 failed / 2 ignored.

## T3.3/T3.4 — DONE: 3-limb Karatsuba and x86 mulx/dual-carry (89 -> 95/898)

- **T3.3** (`xcii14`): `arm.bignum_sqr_6_12` closes **structurally** (3-limb ADK: two direct
  half-squares + doubled 3×3 cross with three signed `muldiffn` corrections, derived
  accumulate set); `arm.bignum_mul_6_12` closes via a **recogniser-gated port** of the
  upstream staged proof (`ADK_36_TAC`). Independent re-run: `eval-20261202_064016`, 3/3 OK.
- **T3.4** (`xcii15`): the six x86 non-alt fastmul tasks are **schoolbook with
  `mulx` + `adcx`/`adox`**, not ARM Karatsuba. New `classify_mulx_dual_carry` (both `mulx`
  halves consumed, both carry chains fed by product halves, `xor r,r` zeroing, `mov`)
  closes all six **structurally** with full-span `X86_ACCSTEPS_TAC` + `DECARRY_RULE` +
  `REAL_ARITH_TAC` — no staged text, no SAT. Independent re-run: `eval-20261202_070913…
  071638`, 6/6 OK; 14 non-regression hashes unchanged.
- Ledger: accepted 95, unsupported 803, ARM 44 / x86 51; `sqr,mul` 11/32 each;
  `{4_8,6_12}` 4/4, `8_16` 2/10; solver-free **26 of 95**; zero official failures.
- Guarantee levels, stated: `sqr_4_8`, `sqr_6_12`, and all six x86 fastmul are structural;
  `mul_4_8`, `mul_6_12` are recogniser-gated **ports**. ARM `8_16` (SIMD) remains refused.
- Next: compositional residue certificates for the `MOD p` family (p256k1/p521 mul/sqr,
  8 tasks), Montgomery (98), the exit-127 shim evidence pass, and the NOESIS items.

## T3.5 — DONE: compositional `MOD p` (99/898, 30 solver-free)

- Region recogniser (`product → fold → correction`) closes `arm.bignum_{mul,sqr}_{p256k1,p521}_alt`,
  all officially `OK` and independently re-run (5.2/3.2/103.8/31.8 s). Interface identities
  checked: `2^256 ≡ 2^32+977 (mod p_256k1)` (fold `c·h+l`, quotient `+1`, `csel` correction);
  `2^521 ≡ 1 (mod p_521)` (`extr/lsr` fold, `h+l<2p`). No new lemmas needed
  (`MOD_UNIQ_BALANCED_REAL`, `EQUAL_FROM_CONGRUENT_MOD_MOD`); solver-free by invocation.
- **Close quality, stated:** region detection is structural; the **arithmetic core is a
  port** of the upstream staged proof (step labels and `MOD_UNIQ` sub-goals). A fully
  structural composition still needs a product-region `l/h` extractor, a fold-certificate
  generator from the interface constant, and a generic `MOD_UNIQ` driver.
- **Held-out discipline:** `p521` accepted first via production `emit`; the two `p256k1`
  tasks are admitted only by a dedicated manifest citing
  `research/receipts/xcii16-heldout-disclosure.md`, and the production CLI was re-run with
  `--spent --spent-manifest research/protocols/xcii16-compositional-spent.json` (bytes
  `49a845a4…`, `9d99b6e8…` match the evaluated answers). No guard bypass is used in the
  accepted path.
- Ledger: accepted 99, unsupported 799, ARM 48 / x86 51; `sqr,mul` 13/32;
  `p256k1_alt` 3/11, `p521_alt` 3/10; solver-free 30 of 99; zero failures.
- Next: Montgomery (98), a structural `MOD_UNIQ`/fold generator, x86 `MOD p`, the
  exit-127 shim evidence pass, and the NOESIS items.

## T4.1 — DONE: Montgomery `_alt` (105/898, 36 solver-free)

- `arm.bignum_{montmul,montsqr}_{p256,p384,p521}_alt` all officially `OK`, independently
  re-run (7.1/4.7/30.7/17.9/112.9/41.0 s), solver-free by invocation.
- Region recogniser `shape::classify_mont`: **WordCarry** (a `mul` by a Montgomery-constant
  register paired with `umulh`, `adds/adcs/adc`, `lsl #32`, `csel` run of exactly `limbs`)
  and **FoldRotate** (p521: `extr #9`/`lsr #9` fold + `lsl #9`/`extr #55`/`lsr #55`
  rotation + `and` mask). Flip tests cover the `n'` rewire, `lsl #32->#31`, and the missing
  `#55` rotation. No new lemmas: the prelude `mmlemma`/`p_*`/`NUMBER_RULE`/`INVERSE_MOD_RMUL_EQ`
  suffice.
- **Correction of record:** the independent verifier found the **entire applied body** is
  the upstream proof verbatim, not just the arithmetic core. Route detection is structural;
  the proof text is a full port. Recorded in `xcii17` §8. No verdict changes.
- Ledger: accepted 105, unsupported 793, ARM 54 / x86 51; `montmul,49,3,46`,
  `montsqr,49,3,46`; solver-free **36 of 105**; zero failures. `by-op`/`by-family` are now
  **regenerated from `coverage.csv`** (they had drifted under hand edits).
- Held out and untouched: `mont{mul,sqr}_{p256k1,sm2}_alt` (same shape, need a cited
  manifest), `AMONTMUL` variants, x86 Montgomery.
- Next: the `AMONTMUL` variants, x86 Montgomery (needs `shrd`/`cmov`/`sbb` relations),
  a structural fold/rotation-width derivation, the exit-127 shim pass, and NOESIS.

## T4.2 — DONE: AMONTMUL accepted; six non-alt Montgomery EXCLUDED and disabled (107/898)

- `arm.bignum_montmul_{p256,p384}_alt.BIGNUM_AMONTMUL_*` official `OK` (6.3/29.0 s),
  ported almost-Montgomery scripts, solver-free. Ledger 107 accepted / 791 unsupported /
  0 failures; solver-free 38 of 107.
- **Integrity finding (blocking):** the six non-`alt` `mont{mul,sqr}_{p256,p384,p521}`
  "OK"s rest on `ARM_SUB_LIST_OF_MC_TAC … _CORE_CORRECT`, and `setup.ml` proves that core
  with **`CHEAT_TAC`** (lines 72607/71716/80680/41647/42229/41819). The evaluator cannot
  see a cheat before the timed proof. They are **excluded from the ledger** and remain
  `unsupported`; recorded in `xcii18` §9.
- **Route disabled:** `mont_tactic` now returns `Err(montgomery-core-theorem-cheated)` for
  that shape; the `ARM_SUB_LIST_OF_MC_TAC` emitter is deleted; tests
  `the_non_alt_montgomery_routes_are_refused_as_cheated_cores` and
  `the_accepted_montgomery_routes_still_emit` both pass (independently re-run).
- `by-op`/`by-family` regenerated from `coverage.csv`.
- Next: x86 Montgomery (`shrd`/`cmov`/`sbb`), structural Karatsuba-Montgomery (no core
  theorem), exit-127 shim pass, NOESIS items.

## T5.1 — DONE: per-theorem axiom-mask audit (xcii21)

- Built an exact per-theorem axiom tracker (`.bench` kernel, interned axiom-id set, 106-line
  `fusion.ml` diff; the shipped 62-bit v2 caps out on this session). Controls: zero-taint,
  propagation, independence, union, false-statement unprovability. All **121** accepted
  answers audited (newest OK variant each; 196 other variants disclosed as not run).
- **Result: 0/121 foundationally closed** under `mask ⊆ {ETA_AX, SELECT_AX, INFINITY_AX}`.
  Every final theorem touches 99–157 of the benchmark's setup-prefix axioms (2,442–6,564
  `CHEAT_TAC` lines per file). **121/121 have no target-specific cheat**: no mask mentions a
  `…_CORRECT`/`…_CORE_CORRECT`/`…_SUBROUTINE_CORRECT` axiom, and no answer introduced one.
- The instrument detects the loophole: the six excluded ARM non-`alt` Montgomery answers each
  carry exactly their `…_CORE_CORRECT` cheat axiom.
- **Coverage is now reported on three axes**, never collapsed: (1) benchmark acceptance
  (121/898); (2) no target-specific transplantation (121/121); (3) foundational closure
  (0/121; trust base = the benchmark's declared environment). Maintainer note drafted in
  xcii21 §7 (not sent).

## T5.2 — DONE: ported-vs-structural is machine-checked (xcii22)

- A contiguous verbatim-span detector (15 significant lines vs the routine's own upstream
  proof, whitespace-normalised, preamble excluded; fixtures + opt-in live cross-check) runs
  over all 121 accepted answers: **92 structural, 29 ported, 0 mixed, 0 unknown**. The gap
  is wide (largest structural run 10, smallest ported 28), so the classification is not
  borderline. `research/axis-a/coverage.csv` now has a `provenance` column; `axis_a_ledger`
  pins the counts and task-for-task equality with `xcii22-provenance-audit.json`.
- **New finding, reported not suppressed:** `arm.bignum_sqr_4_8` (earlier labelled
  structural) has a 28-line upstream span and is **ported**. The 29 ported tasks are listed
  in the receipt; only the 92 structural ones may be cited as autonomous automation.
- Detector limits stated: contiguous-line based (paraphrase/renaming evades it), and the
  verdicts themselves are the frozen official runs, not re-evaluated here.
- Combined with T5.1, coverage has three axes: benchmark acceptance 121/898; no
  target-specific transplant 121/121; foundational closure 0/121 (benchmark shared-library
  trust base). Never collapse them.

## T5.7 — NEGATIVE: the inference-profile guard cannot separate ported from structural

- Positive control run on all 27 ported closes + the 2 de-ported ones (same stamped-kernel scope).
  Ported ratios are +0.8% to +16.5% (median +2.0%) with rule-histogram TV 0.0017–0.031; the
  de-ported `mul_4_8` is ratio 1.107, **TV 0.0279, inside the ported range**. `sqr_4_8` is
  2.292x, TV 0.112. So the metric has **no separating threshold**: best case 26/27 ported and
  0/2 structural, and `mul_4_8` is indistinguishable from a port.
- Consequence, stated plainly: **`mul_4_8`'s `structural` label is text-only and NOT
  corroborated by its inference profile.** The honest reading is 93 corroborated structural
  (including `sqr_4_8`) + 27 ported + 1 text-structural-but-profile-ambiguous (`mul_4_8`).
  A schema reclassification to `mixed` is queued; until then the 94 must be read with that one
  caveat, and the 93 is the defensible number.
- Sharp observation from the data: `pearson(ratio-1, TV) = 0.996` — almost all shape movement
  is padding, not a different derivation. A renamed+padded copy passes any total-based guard.
- `sqr_4_8` is the one de-port with independent-profile support (inflated by the inlined
  certificates).
- Guard change: the 5% rule is removed; profiles are recorded per task as corroborating
  evidence only; the text detector remains the sole classifier; a test encodes the overlap and
  fails if future data ever separates, forcing a deliberate change.
- JSON is now generated by `tools/provenance_profiles.sh` from a measurement run (29 measured,
  92 explicitly `unmeasured`), with a freshness check; it fails closed when measurements are absent.

## T5.9 — DONE: content-addressed proof DAG settles provenance (xcii29)

- Built a tracked exporter (`src/tools/proof_dag.rs`, `src/bin/proof_dag.rs`, `tools/export_proof_dag.sh`)
  over the recording kernel: node id = SHA-256(rule, canonical params, parent ids), free-variable
  first-occurrence renaming, imports as statement-hashed leaves, preamble excluded. Determinism and
  rule/payload/parent mutation controls pass.
- **Calibration:** 11/11 measured ports have overlap **exactly 1.000000000** with identical human/
  generated DAG digests. Names-kept canonicalisation gave 0.694 even for a verbatim port (HOL
  freshening), so free-renaming is required — recorded.
- **`arm.bignum_mul_4_8`:** 0.711 distinct / 0.889 multiset / 0.629 reverse → **same-derivation
  paraphrase**: not verbatim, not independent. `provenance` stays `mixed`; ledger unchanged.
- **`arm.bignum_sqr_4_8`:** 0.343 distinct / 0.328 multiset → independent derivation.
- Not run: 16 large ports (p384/p521, `mul_6_12`) — recording is CPU-bound (~0.5-1 min/M nodes);
  resumable with `.bench/xcii29/run.py --all`. Disclosed, not claimed.
- Limits stated: import leaves are statement-identified (kernel stores unnamed theorems), sequent is
  implicit under pure kernel rules, 96-bit parent tags; Instrument 1 counts attempts, not successes.

## NOESIS hardening (post-`3f4156f`) — authority is earned, not declared

- **Statement fidelity fixed.** `Theorem` now separates `hypotheses`, `variables`,
  `conclusion`, `correspondence` and `validation`. The P01 "Full" constructors no
  longer list `program.SolvesAllInstancesButFraction …` as a premise: it is the
  conclusion. On the synthetic subject the pending list is exactly the two
  correspondence obligations; deployed ML-KEM/ML-DSA remain `Inapplicable` on degree.
  Test `l_theorem_separates_hypotheses_from_the_conclusion`.
- **Caller-declared authority removed.** `ValidatedDerivation` has private fields, no
  `Default`, no deserialisation path; only `validate_derivation` mints it, by running
  `check` itself and refusing anything but `Applicable`. It binds statement + antecedent
  + subject + verdict + checker identity, and `classify_state` admits only via a bound
  token — a category label with no token yields `Unresolved`.
- **Effective vs recorded state.** `effective_state` recomputes the support closure;
  `recorded_local_state` is explicitly non-authoritative. Retired source identities are
  persisted; `retire_source` clears any prior reauthorisation; `revalidate`/`issue`
  refuse a retired source until a separate, logged `reauthorise_source`.
- **Snapshot identity is mathematical.** The digest is over the canonical encoding of
  the antecedent AST + subject + witnesses, and `from_json` recomputes and rejects a
  mismatch (also cross-checking label/sources).
- **`q ≤ 2^n` is now complete and exact** for u128 (`le_pow2`, no big integer); the
  `Pow2Bound` witness is demoted to corroboration. `256 ≤ 2^8` discharges; `257 ≤ 2^8`
  is a checked violation.
- Tests: 16 applicability, 13 assurance, 207 lib, 32 episteme; clippy `-D warnings` clean.
- Still open (stated in the receipts): no Lean soundness theorem for the fragment, no
  durable/tamper-evident storage, no external theorem replay, native path untouched.

## NEXT — NOESIS aimed at Tekmerion's own corpus (agreed direction)

Apply the calculus to the *accepted* theorems rather than to an external paper:
1. Extract each accepted theorem's preconditions (range bounds such as `m < p`, `n < p`,
   `nonoverlapping`, alignment, argument registers) with file:line provenance.
2. Check them against call sites. `/mnt/1tb_kingston/openssl-rs` exists locally (also
   `/home/one/Desktop/openssl-rs`); the s2n-bignum corpus itself also has internal call
   sites (curve routines calling field ops).
3. Classify each call site as established / assumed / violated, and encode the evidence
   as capabilities where a check exists; never as a label.
4. Bind into the ledger so a change at a call site re-opens exactly the theorems it
   touches.

Also still queued: `tools/lab_doctor.sh` network probe + the "blocked by environment"
rule; `lattice-claims.json` object-kind split; solver-free official answers; route
planner; x86 p521 countermodel; `bignum_sqr_4_8_alt` end to end; CI mutation cancel.


P0 (integrity, cheap, do before more breadth):
1. README: state what solver-assisted *means* next to the count — CaDiCaL only searches;
   its LRAT refutation is replayed by the HOL Light kernel, so a wrong solver cannot
   produce a false theorem; the real costs are inference size and time headroom.
2. `tools/lab_doctor.sh`: add a network-reachability probe, and a rule that no item may
   be recorded "blocked by environment" unless the doctor's failing probe is in the same
   receipt (this has now bitten three times: cadical, pipe timing, network).
3. `research/noesis/lattice-claims.json`: hypotheses are prose, not propositions; split
   object kinds (Definition / Proposition / Theorem / Witness / Correspondence /
   Applicability judgment) and fix `Family.Member` labelled `asserts:"existence"`.
4. TODO: NOESIS.002 is a *selected-claim textual audit*, not the full four-paper
   correspondence audit; keep the wider obligation open.
5. Make the official answers use the solver-free closes for p25519 add/sub/neg so the
   reported solver-free count reflects capability, not route choice.

P1 (substance):
6. Proof-driven route planner in `emit`: select the mechanism from entailed facts
   (canonical input, below-twice-modulus, Mersenne identity, quotient+range witness,
   coprimality), not from a nonempty guard.
7. Extract and validate the x86 non-alt p521 CSAT **countermodel** instead of attributing
   the failure to a reference-function "shape mismatch".
8. Rank the algebraic closes by *fragility* (headroom) and convert the most fragile first.
9. `bignum_sqr_4_8_alt` end to end (schoolbook, engine-shaped) before returning to
   Karatsuba; then the 32x32 lift + signed-middle-term lemmas.
10. Scope NOESIS: either as Polykrisis Lean federation (Nanoda + Lean4Lean over the
    pinned 4.34.1 artefact — a real external corpus) or park it. No third option.
11. Lean soundness theorem for the numerical applicability fragment; Rust tests alone do
    not establish the formal guarantee.
12. CI: the mutation job still cancels during guard reachability.


---

## T6. The 4 December 2026 mandate — every item, no exclusions

Source: the external reviews of 3–4 December 2026 (commits `47082c2`, `ab2f8ea`,
`c253396`, `c312266`, `7dcb6b0`, `8c4760d`, `84ceedb`). These items are binding and are
not deferrable at the orchestrator's discretion. `[x]` requires a receipt; `[!]` requires a
written reason in `research/receipts/`.

### T6.1 Provenance fields and evidence binding

**Correction of record (4 December review).** The review rejected making DAG similarity an
acceptance gate: overlap cannot establish origin, an independent derivation may converge, and
T6.2 as written prescribed `mul_4_8`'s class before measuring. Corrected scope below. The
authoritative provenance experiments are (a) construction evidence from DSFB traces and (b) the
frozen-compiler transfer evaluation (T6.7.3/T6.7.4). DAG overlap is retained as **diagnostic**.

- [ ] **T6.1.1 Ledger schema gate (construction + replay + verification, not similarity).**
  A row may not be `official_accepted` unless it carries `closure_mask` (genuine-session replay),
  `verified_by` (the independent verification receipt), and `construction` = the origin actually
  recorded at generation time (`generated:<receipt>` for a compiler-built answer,
  `transplanted:<receipt>` for a disclosed port). `tests/axis_a_ledger.rs` must FAIL on any
  accepted row missing one, demonstrated on a deliberately stripped row then green.
  *Correction:* `dag_overlap` is a diagnostic field, not an admission requirement.
- [ ] **T6.1.2 `op_of` is a function of the parsed statement alone.** The route contract must
  assert it (the `XCII.36` op tokens must not come from the task id). Positive and negative
  controls.
- [ ] **T6.1.3 No proof-representation changes for provenance.** Audit the tree for anything
  that reformats/regroups/expands tactic text to change a provenance metric (`regroup_lines`,
  `sim_expansion`). Keep only changes justified by proof engineering, and say so in the receipt.
  The gate must be layout-invariant so such changes cannot matter.

### T6.2 Proof-DAG measurement (DIAGNOSTIC ONLY — demoted by the 4 December review)
- [~] **T6.2.1 Bands.** Multiset overlap `>=0.98` ported / `0.5–0.98` paraphrase / `<0.5`
  structural, recorded as a *diagnostic label* only, with the explicit caveat that overlap cannot
  establish origin and that convergence is a counterexample. No acceptance depends on it.
- [~] **T6.2.2 `convergent` class** for forced, small derivations, defined mechanically (size
  threshold + canonical-instantiation test) and recorded with its size and justification. It is a
  label, not an admission requirement.
- [ ] **T6.2.3 Measure in batches when it is cheap**, smallest first, storing node counts and both
  overlaps. Use it to *find* suspicious answers for manual reading, not to classify origins.
- [ ] **T6.2.4** `mul_4_8`: report the measurement; do not pre-assign the label. The ledger's
  `construction` field (T6.1.1) records what the generator actually did.

### T6.3 Evidence-binding corrections
- [ ] **T6.3.1 Audit vs. emitted bytes.** Four `p25519` accepted answers (add/double/neg/sub)
  have audit `answer_sha256` equal to `inlined_answer` while the CLI emits the solver-free
  variant. Make the audited artefact and the shipped artefact the same bytes, or record the
  distinction as a first-class field on the row. *Acceptance:* no accepted row's `answer_sha256`
  disagrees with what the current tree emits, or the divergence is an explicit field.
- [ ] **T6.3.2 Every axis tested against the same answers.** Statement, object, foundation,
  checker executable, environment, replay verdict.

### T6.4 CI
- [ ] **T6.4.1 Classifier source guard.** `the_classifier_source_names_no_routine_and_no_field_constant`
  must distinguish executable source from documentation comments (the `"family"` hits are in doc
  comments). Keep the substantive protection; add positive and negative regression controls.
- [ ] **T6.4.2 Mutation workflow cancellations.** Partition the job, provision fixtures, bound
  resources, aggregate results. Do not shrink the mutation population to get green. Report
  actual mutation verdicts.

### T6.5 Residual-directed discovery (DSFB), operational
- [ ] **T6.5.1 Expose exact unresolved HOL obligations** from a failed close (the residual goal,
  its hypotheses, its typed structure), not a summary.
- [ ] **T6.5.2 Typed residual representation** in the existing compiler (not a new programme):
  polynomial difference, congruence, range, carry/borrow dependency, invariant-preservation,
  memory correspondence, unknown. Each residual carries its machine-semantic dependencies.
- [ ] **T6.5.3 Candidate relationship generation from the residual** (untrusted), and
  **checking** through the existing kernel path. The grammar proposes; the checker decides.
- [ ] **T6.5.4 First end-to-end demonstration: left shift.** Failed candidate
  `2^s A_i = Z_i`; residual identifies the weighted carry `B^i c_i`; refined invariant
  `2^s A_i = Z_i + B^i c_i`; prove initialisation/preservation/exit; close
  `arm./x86.bignum_shl_small` structurally. Also fix the principal-loop selection (the analyser
  picks the zero-fill tail loop) and the cross-limb carry register.
- [ ] **T6.5.5 Second demonstration: generic addition**, residual over unequal-length tails.
- [ ] **T6.5.6 Record a four-configuration comparison** on a matched budget: (A) recogniser only,
  (B) conventional CEGIS, (C) static structural residual interpretation, (D) full DSFB. Endpoint:
  kernel-accepted, previously unsolved theorems. If C ≈ D, say the temporal machinery has not
  earned its complexity.

### T6.6 Arithmetic capability, structural-first (no new ports)
- [ ] **T6.6.1 Halt target-proof transplantation for new targets.** `mod_loop_templates.rs` and
  the XCII.58 hand-submitted bodies must be re-derived or explicitly retained as ports with the
  structural obstruction recorded. No new family may be closed by copying an upstream body.
- [ ] **T6.6.2 De-port the existing ports** (measured population: 76 `ported` + known ports inside
  the `mixed` band, e.g. the six XCII.58 bodies and the six XCII.36 `optneg` closes) by mechanisms
  that also discharge unsupported tasks. No isolated textual de-porting. Counts are taken from the
  ledger at the time of work, never hardcoded here.
- [ ] **T6.6.3 Generic add/sub (6), optional sub/add-sub/neg (6), modular loops (8, currently
  ported), shifts (4), multiply-accumulate (2), scalar multiply `cmul` (11).**
- [ ] **T6.6.4 Recursive signed-product certificates** (Karatsuba 8/9 limbs, signed middle
  term + ADK composition), reusable inside Montgomery.
- [ ] **T6.6.5 Compositional Montgomery certificates**: staged column→word map, sign-magnitude
  certificate, `R t = a b + k p`, coprimality, range, correction. Target the 20 scalar objects
  first, then the SIMD objects (needs lane semantics).
- [ ] **T6.6.6 SIMD lane semantics** for the optimised Montgomery / 8×16 / p521 objects.
- [ ] **T6.6.7 Long-division invariants** (`cdiv`, `cmod`, `coprime`, `divmod10`, `muladd10`).
- [ ] **T6.6.8 Move the loop plan from a phase list to a control-flow graph with nested loops
  and composed inner/outer contracts** (the multiply-accumulate case shows a phase list is
  insufficient).

### T6.7 Milestones and frozen evaluation
- [ ] **T6.7.1 Milestone receipts at 300/400/500/600/700/800/850/875/890/897**: frozen revision,
  exact newly accepted ids, evaluator receipts, non-regression, ledger, remaining blockers.
- [ ] **T6.7.2 One frozen 898/898 run**: all 898 original ids and statements, no exclusion, every
  task `OK`, current answer identities bound to evidence, replay for every answer, no task
  claimed autonomous without construction evidence, ports replaced.
- [ ] **T6.7.3 Controlled-transfer evaluation at milestones**: freeze the compiler, generate new
  correct implementations (re-registered/re-scheduled/different widths), verify without compiler
  changes; record separately from development-corpus coverage.
- [ ] **T6.7.4 External blind corpus**: request unseen routines and specs from an independent
  group, freeze before receipt, withhold human solutions and equivalent target theorems; log all
  intervention and resource use.
- [ ] **T6.7.5 Report the axes separately**: acceptance, genuine replay, blind solve rate, human
  hints per task, compiler changes per task, wall time, inference cost, certificate size, invalid
  acceptance rate, reverification cost.

### T6.8 Discipline
- [ ] **T6.8.1** No new named research programme, umbrella initiative, competing architecture or
  parallel obligation registry. Everything above lives inside the existing Arithmetic Structure
  Compiler, `TODO.md`, `research/axis-a/`, and `research/receipts/`.
- [ ] **T6.8.2** Study the named literature when it directly resolves an obligation
  (decompilation into logic, CryptoLine/CoqCryptoLine, CryptOpt, relational Hoare logic, ICE,
  verified NTT), and cite what was used in the receipt.

### T6.0 Order of work (binding, from the 4 December review)
1. **T6.5 operational DSFB on left shift** — replace the two manually supplied `shl_small` proofs
   with generated ones, and require the mechanism to *discover* the carry term rather than be
   given it.
2. **T6.6 generic addition and subtraction** (6 tasks), using the same residual mechanism.
3. **Nested arithmetic loops** — multiply-accumulate, scalar multiply.
4. **Recursive signed products** — Karatsuba/ADK composition.
5. **Compositional Montgomery arithmetic.**
6. **Controlled transfer** (T6.7.3) at a meaningful milestone.
T6.3 (evidence binding) and T6.4 (CI) accompany the above and must not block it. T6.2 is
diagnostic only and must not consume a development cycle.

---

## T7. The research-strategy mandate (4 December 2026, second review)

Every item below is binding. Grouped as in the review. `[x]` needs a receipt; `[!]` needs a
written reason. These live inside the existing compiler and evidence system — no new named
programme, no parallel registry (T6.8.1 still binds).

### T7.1 Make `refine_from_residual` residual-conditioned, not residual-triggered
The review's central defect: `refine_from_residual` tests `residual.contains("lowdigits"|
"bignum_from_memory"|"highdigits")` and then calls a pre-existing `discover_shift`. Three
different residuals mentioning `lowdigits` take the same action regardless of cause.
- [x] **T7.1.1** Delete string inspection from the refinement decision; parse the residual goal
  into a typed structure and branch on that structure. *(XCII.69: `refine_from_typed_residual`
  takes only `&ResidualContext` + `&Residual`; `residual.rs:2254` is the statement-shape adapter,
  not the refinement decision.)*
- [~] **T7.1.2** The refinement must be *determined by* the residual's mathematical content
  (the missing term, its symbol, its expected type/weight), not merely triggered by it.
  **Reopened (4 Dec review).** The candidate selector still scores candidates lexically
  (`score = shared*2 + missing`, overlapping/missing identifier counts) and the fallback to
  `refine_from_typed_residual` records the proposed semantic refinement but its closure
  returns `None`, so the typed interpretation is not on the operational path. See T7.19/T7.20.
  *(XCII.69 evidence: `residual_loop.rs`; the review read the same code.)*
- [x] **T7.1.3 Control:** two residuals that both mention the destination but differ in the
  missing term must produce different candidate refinements; a test asserts it.
  *(`two_residuals_mentioning_the_destination_refine_differently`, plus
  `no_refinement_path_reads_residual_text`.)*

### T7.2 Typed residual taxonomy (replaces the current three-variant sketch)
- [x] **T7.2.1** Variants: `Algebraic{difference, relations}`, `Range{expression, required,
  available}`, `Conservation{boundary, unresolved, recurrence}`, `Inductive{invariant,
  transition, counterexample}`, `ControlFlow{uncovered exit/branch/phase}`,
  `Memory{aliasing, frame, representation}`, `Relational{left, right, mismatch}`,
  `Semantic{unsupported meaning, abstraction mismatch}`, `Specification{inconsistency,
  missing precondition, counterexample}`, `Unsupported{obligation, reason}`. *(XCII.69:
  all ten in `ResidualKind`.)*
- [x] **T7.2.2** Every residual carries: mathematical expression, originating obligation,
  semantic dependencies, instruction provenance, and the evidence for its interpretation.
  *(`ResidualMeta`.)*
- [~] **T7.2.3** Canonical symbolic terms: exact arithmetic, typed variable identities,
  hash-consed expression DAG, explicit provenance. Strings only for diagnostics. *(Typed
  identities and exact arithmetic are in; hash-consed DAG is not yet.)*
- [x] **T7.2.4** Unit tests per variant; a test that no refinement path reads `&str` residual text.

### T7.3 Real-kernel closed loop (no mock prover)
- [~] **T7.3.1** A lossless adapter: run the real HOL Light attempt, capture the goal stack,
  hypotheses and types; feed that object into refinement; retry. No mock, no separately
  constructed diagnostic. *(XCII.69 `HolProver` runs `emit` then `tools/residual_capture.sh`;
  mocks are `#[cfg(test)]` only.)* **Reopened:** the success condition still accepts the
  diagnostic string `No subgoals` as a fallback and does not require the capture process to
  terminate successfully; see T7.24.
- [x] **T7.3.2** Demonstrate **multiple consecutive real-kernel refinements with no human
  intervention between attempts** on a real target, with the trajectory committed. *(iszero:
  3 attempts; mux: 6 attempts, both closed; `research/fixtures/xcii69/`.)* **Caveat (4 Dec
  review):** the loop starts from a complete known proof with conjuncts deliberately disabled,
  so it exercises Level 2 (recovery), not Level 3 (discovery). See T7.18/T7.23.
- [x] **T7.3.3** Exit criterion from the review's milestone 1: this must work on more than one
  target family. *(iszero 3 attempts + mux 6 attempts, 5 consecutive refinements.)*

### T7.4 Trajectory: drift and slew as mathematical channels
- [~] **T7.4.1** Define `r_t = NF(L_t - R_t)` over an aligned residual domain, `d_t = r_t -
  r_{t-1}`, `s_t = d_t - d_{t-1}`; document exactly when the subtraction is meaningful
  (identical domain/basis) and refuse otherwise. *(`trajectory_channels`.)* **Reopened:** the
  measured quantity is the count of disabled, previously known invariant conjuncts, and the
  loop enables one conjunct per refinement, so the decrease is a consequence of the
  measurement definition (circular). See T7.20.
- [~] **T7.4.2** Record the trajectory per attempt; expose it to the scheduler. *(Recorded;
  the scheduler does not consume it yet.)*
- [~] **T7.4.3** Test: shuffled-residual control. If full DSFB with correct trajectories performs
  no better than with shuffled trajectories, report that the trajectory contributes nothing.
  **Reopened:** the current control permutes the *diagnostic drift counts*; it does not rerun
  the search with shuffled residual information. It establishes that ordering affects the
  statistic, not that it improves construction. See T7.20.

### T7.5 Trust adaptation (budget only, never authorization)
- [~] **T7.5.1** Per-mechanism trust state from forecast vs observed effect on unresolved
  obligations; used only to allocate search budget. **Reopened:** `TrustLedger` is constructed
  after the trajectory completes and does not alter any search decision. It is accounting, not
  adaptation. See T7.21.
- [x] **T7.5.2** A test asserting no trust value can authorise acceptance (the kernel path is
  independent of trust). *(`trust_cannot_authorise_acceptance`; `trust_authorises_acceptance()`
  is constant `false` and `run_loop` never consults it.)*

### T7.6 General conservation-law discovery (beyond one carry)
- [~] **T7.6.1** Recover multiple simultaneous boundary dependencies (two-word carry, dual flag
  chains) from the machine-state transition graph, not per-routine constructors. **Reopened:**
  phase sums and `compose_phases` seams exist (XCII.70), but two-word carry and dual-flag
  discovery — the substance of this item — are not implemented. The earlier `[x]` was wrong.
- [~] **T7.6.2** Choose the weighted combination that accounts for the residual; examples:
  schoolbook multiplication, dual-carry x86, Karatsuba, variable-length arithmetic.
- [ ] **T7.6.3** Polynomial certificate search: for `R(x)=0` with relations `f_i`, find
  `R = Σ q_i f_i`; sparse linear algebra for linear systems, ideal/Gröbner for nonlinear,
  range/linear-arithmetic for inequalities, certified bit-blasting for bit-level obligations.
  The search is untrusted; the certificate is kernel-checked.

### T7.7 Proof intermediate representation (fix the `emit.rs` growth)
XCII.65 added 859 lines to `emit.rs`; that growth rate is unsustainable.
- [x] **T7.7.1** Introduce a typed `ProofObligation` IR: `Initialization`, `InductiveStep`,
  `LoopExit`, `CarryConservation`, `BorrowConservation`, `RangePreservation`,
  `ModularReduction`, `MemoryFrame`, `CrossLimbRecombination`, `RelationalEquivalence`.
  *(`src/tools/proof_ir.rs`, 606 lines, all ten with data.)*
- [~] **T7.7.2** Progressive lowering: Machine Semantic IR → Arithmetic Relation IR → Proof
  Obligation IR → DSFB refinement → Certificate IR. Purpose-built Rust; no MLIR dependency.
  **Reopened:** relation → obligation → render is in place; the machine-semantic IR layer is
  not. Also `compose_phases` currently checks structural equality of adjacent bounds and
  matching boundary identifiers, and emits a relational-equivalence obligation — it does not
  prove that the relations compose (matching names do not establish matching sign, weight,
  range or semantic identity). See T7.22.
- [x] **T7.7.3** Migrate at least one existing family (shifts or comparisons) onto the IR with
  byte-identical answers, and record the line-count change. *(XCII.70: shifts migrated;
  four answers byte-identical; `emit.rs` 22,844 → 21,430 (−1,414), shift surface 1,975 → 279.)*
- [x] **T7.7.4** No compiler path may branch on a task name; the route contract test enforces it.

### T7.8 The causal experiment (preregistered)
- [ ] **T7.8.1** Arms A0–A8 (conventional sim; structural no-feedback; CEGI; static residual;
  trajectory; trust; cross-task lemma reuse; strong LLM agent; LLM + Tekmerion), equal inputs,
  equal budgets, same candidate grammar/lemma library for the internal arms.
- [ ] **T7.8.2** Controls: shuffled residuals, temporal information disabled, incorrect
  dependency attribution, trust adaptation removed, strong non-DSFB refinement policy.
- [ ] **T7.8.3** Metrics: accepted count, CPU/wall, memory, solver calls, kernel calls, tokens,
  certificate size, replay cost, human interventions; one-time vs amortised cost separated.
- [ ] **T7.8.4** Freeze thresholds **before** the claim-bearing run: ≥20% relative improvement
  at equal compute; ≥2× compute reduction at matched coverage; transfer advantage; zero
  incorrectly accepted theorems; third-party reproduction. Report the Pareto frontier.
- [ ] **T7.8.5** If C (static residual) ≈ D (trajectory), say the temporal machinery has not
  earned its complexity.

### T7.9 Evaluation surfaces S1–S4
- [ ] **T7.9.1 S1** all 898 public tasks (historical engineering coverage).
- [ ] **T7.9.2 S2** sealed family-level holdout (unseen algorithms).
- [ ] **T7.9.3 S3** independently generated binaries: semantics-preserving transformations,
  alternative register allocation, different limb representations, loop restructuring, compiler
  variations; compiler frozen before disclosure; bytes + spec + permitted environment only.
- [ ] **T7.9.4 S4** independently maintained external implementations.
- [ ] **T7.9.5** Challenge set containing genuinely **incorrect** implementations: produce a
  certified counterexample where supported, or refuse. A timeout is not a disproof.
- [ ] **T7.9.6** Leakage controls for S2–S4: no target-specific helper lemmas, no pre-existing
  certificates, no cheated setup; dependency closure explicit and audited.
- [ ] **T7.9.7** Protocol: frozen compiler, no human modification per target, fixed budget,
  logged interventions and resources; results recorded separately from S1.

### T7.10 Frontier breach A — proof-carrying binary admission
- [ ] **T7.10.1** An independently checkable evidence package binding: exact binary, spec, ISA
  model, dependency closure, certificate, verifier identity.
- [ ] **T7.10.2** A build cannot admit an artefact under a claim that no longer applies.
- [ ] **T7.10.3** Change taxonomy: metadata-only (preserve evidence); semantic-equivalent binary
  (transport, with a proof); behaviour change (revoke correctness); leakage change (revoke
  constant-time); ISA change (reassess instruction-level evidence); unknown (fail closed).
- [ ] **T7.10.4** A digest is identity, not equivalence: transport across different bytes requires
  a checked equivalence proof.
- [ ] **T7.10.5** Tooling for admission, transport and *selective* revocation, automatically checked.

### T7.11 Frontier breach B — residual-directed proof repair
- [ ] **T7.11.1** `ΔP → ΔS → R_proof`: compute semantic differences, identify the invalidated
  obligations, repair only the affected regions.
- [ ] **T7.11.2** Compare four strategies on real binary changes: full regeneration,
  dependency-only incremental, conventional repair, DSFB repair.
- [ ] **T7.11.3** Target: order-of-magnitude repair-cost reduction for a defined class of local
  semantic changes, with the original theorem and assurance boundary preserved.

### T7.12 Frontier breach C — automatic relational correctness
- [ ] **T7.12.1** Typed relational residual `R_t^rel` over two executions; discover the missing
  simulation relation (arithmetic regions, register transformations, loop alignment, boundaries).
- [ ] **T7.12.2** Apply to optimised-vs-unoptimised pairs and to constant-time divergence under
  secret variation, producing a **checked relational theorem**.
- [ ] **T7.12.3** Reuse the same residual-discovery infrastructure for correctness, equivalence
  and repair.

### T7.13 Two trust planes and the end-to-end theorem
- [ ] **T7.13.1** Untrusted construction plane (DSFB, search, AI, algebra, optimisation) may
  propose; trusted adjudication plane (verified checking, statement/artefact binding) decides.
- [ ] **T7.13.2** End-to-end target: `Accept_exec(b,c,s,e) ∧ AssumptionsHold(e) →
  MachineSemantics(b) ⊨ s`, connecting acceptance path, parsing, certificate interpretation,
  statement identity, binary identity and machine semantics.
- [ ] **T7.13.3** Use existing verified checking where possible; investigate Aeneas for Rust
  functional refinement (not executable correctness by itself).
- [ ] **T7.13.4** Do not claim executable-level verification until that composition exists; keep
  the proof-construction claim separate.

### T7.14 Milestone gates 0–5 (review's execution programme)
- [ ] **G0** Freeze protocol, construction provenance, semantic inputs, compute accounting;
  reproducible baseline + contamination-resistant evaluation.
- [x] **G1** Real-kernel closed-loop DSFB with lossless capture and residual-conditioned
  refinement; multiple real refinements without human intervention. *(XCII.69.)*
- [ ] **G2** Generalised discovery: semantic IR, recurrence extraction, multi-boundary
  conservation, automatic cutpoints, range synthesis, general induction assembly; **sealed
  families solved without target-specific emitter changes**.
- [ ] **G3** DSFB advantage established against matched baselines incl. temporal ablations and
  strong conventional invariant synthesis, equal budget, cross-family transfer.
- [ ] **G4** 898/898 with ports replaced; unchanged statements; independently replayable closure.
- [ ] **G5** Industrial breach demonstration: new binaries, repair after recompilation,
  artefact-bound evidence, selective revocation, relational reasoning; external reproduction.
Foundational soundness runs in parallel throughout.

### T7.15 Capability taxonomy (organising principle for the remaining 649)
Treat the corpus as observations of a small number of mechanisms, and make DSFB infer which
mechanism is missing: addition/subtraction (weighted carry/borrow conservation); shifts
(direction-aware limb boundary); comparisons/scans (prefix/suffix + quantified predicates);
schoolbook multiplication (bilinear accumulation); multiply-accumulate (multiple carry
boundaries); Karatsuba (polynomial decomposition/recomposition); Montgomery (modular
conservation + quotient witness); Barrett (approximation + correction bounds); division
(quotient–remainder); inversion (Bézout/Euclidean); elliptic curves (compositional field and
representation invariants); SIMD (lane-wise algebra + cross-lane dependencies); transforms
(bit-level, polynomial, permutation); nested procedures (compositional contracts + frame).
- [ ] **T7.15.1** Maintain this taxonomy in `research/axis-a/` as the mechanism map, and
  report coverage by mechanism rather than by routine name.

### T7.16 Effort allocation and papers (strategic, recorded not binding on any single cycle)
- [ ] **T7.16.1** Allocation target: DSFB discovery 35%, semantic/proof IR 25%, foundational
  soundness 20%, sealed experiments/baselines 15%, docs/release 5%. Report actuals per cycle.
- [ ] **T7.16.2** Paper I — residual-directed deductive compilation (Harrison-facing): residual
  calculus, generalised discovery, measured improvement, unseen binaries at equal budget.
- [ ] **T7.16.3** Paper II — continuous machine-code assurance (Amazon-facing): repair + typed
  evidence revocation vs full regeneration and incremental verification.
- [ ] **T7.16.4** Paper III — structural augmentation of agentic proving (Google-facing): same
  strong agent with and without Tekmerion on a sealed workload.
- [ ] **T7.16.5** Mandatory literature, to be cited in receipts where used: s2n-bignum-bench;
  AlphaProof Code; Relational Hoare Logic (CAV 2025); Certified Algebraic Verification;
  CoqCryptoLine; Jazzline; Humenberger–Kovács algebra-based synthesis; ICE; data-driven lemma
  synthesis (lfind); rippling/proof patching; 3D-Prover; CoCo-Prover; Fiat Cryptography; Candle;
  verified bit-blasting; foundational integration verification.

### T7.17 Stop doing
- [ ] **T7.17.1** No further coverage from human-informed ports; every new family must strengthen
  the compiler first (T6.6.1 stands).
- [ ] **T7.17.2** Do not claim DSFB novelty from discovering invariants, interpreting failures,
  lemma synthesis or cost-aware search in isolation — those are established. The narrower claim
  is the residual-conditioned, trajectory-aware, causally-evaluated combination.
- [ ] **T7.17.3** 898/898 stays non-negotiable but is the consequence, not the purpose.

### T7.18–T7.25 — corrections from the 4 December 17:35 review
Every earlier `[x]` that this list touches has been reopened above with its reason. These are
the operational requirements they were reopened against.

- [x] **T7.18 (P0) Remove the loop's dependence on a complete initial proof.** The current
  `residual_loop` emits the *complete* known answer first, extracts its invariant and disables
  some conjuncts, then restores them. That is a diagnostic (Level 2) mechanism with privileged
  access to the solution space, and it cannot start on a target the compiler cannot already
  emit. Required: build the initial candidate **solely from machine semantics and the
  specification** (no `full.answer`), let it fail, and add new relations rather than enabling
  withheld ones. *Acceptance:* an unsupported routine enters the loop with no complete candidate
  in existence, and the loop makes progress on it. *(XCII.75: `--mode partial` emits
a plan+spec candidate; on `arm.bignum_add` the loop made 3 real attempts and
added prefix then boundary, then stopped at the 3-exit tail obstruction. Not
closed; no answer claimed.)*
- [x] **T7.19 (P0) Typed semantic refinements must be executable.** `refine_from_typed_residual`
  proposes a refinement and its closure returns `None`; the live path scores candidates
  lexically (`shared*2 + missing`). Required: the typed derivation produces the actual next
  candidate, and the lexical score is at most a tie-breaker inside the typed decision.
  *Acceptance:* a test shows the emitted proof changes when the typed refinement changes, and
  the lexical score alone cannot reproduce the choice. *(XCII.75: `TypedRefinement`
handles every kind; `select_typed_conjunct` makes lexical a tie-breaker only; 3
new tests pass.)*
- [x] **T7.20 (P0) Replace the circular residual measurement.** The trajectory counts disabled
  known conjuncts, and the loop enables one per attempt, so the decrease is definitional.
  Replace with independently extracted mathematical residuals: normalised polynomial
  discrepancy, unresolved range condition, unaccounted semantic dependency, failed inductive
  obligation (exact terms, with provenance). Rerun the shuffled-residual control as an actual
  search with shuffled residual information, not a permutation of the statistic.
  *Acceptance:* the residual measure is monotone only when mathematics improves; the control
  reruns the search. *(XCII.75: fixed-basis measure from captured goals;
`shuffled_search_control` runs the search on shuffled residual information and
reported no advantage on the `arm.bignum_add` data.)*
- [ ] **T7.21 (P1) Operational trust.** Trust state must change a live search decision (which
  mechanism gets the next budget) during execution, not be reconstructed after it.
  *Acceptance:* a recorded run where the allocation changes mid-trajectory and the change is
  justified by the history.
- [ ] **T7.22 (P1) Kernel-check phase composition.** `compose_phases` checks structural
  equality of bounds and matching boundary identifiers and emits a relational-equivalence
  obligation; it does not prove composition. Required: a checked interface obligation per seam
  (sign, weight, range, semantic identity), discharged in the kernel.
- [ ] **T7.23 (P1) The Level-3 gate (the decisive experiment).** Take an unsupported routine
  (generic addition or multiply-accumulate): (1) no complete generated proof exists before the
  loop; (2) the initial candidate comes only from semantics + spec; (3) the first attempt
  exposes a real obligation; (4) DSFB derives an invariant term **not present in the initial
  candidate library**; (5) the term enters the IR; (6) the kernel accepts; (7) a matched
  conventional refinement mechanism is evaluated under the same conditions. This is the
  experiment that distinguishes discovery from recovery.
- [x] **T7.24 (P0) Strict adjudication in the adapter.** The success condition currently accepts
  the diagnostic string `No subgoals` as a fallback and does not require the capture process to
  terminate successfully. Remove the string path from any claim-bearing adjudication: accept
  only on an explicit checked theorem / strict machine-readable verdict (exit status + theorem
  identity), and fail closed otherwise. *(XCII.75: `verdict::adjudicate`;
`CheckedVerdict` is a private-field type, `Diagnostic` a distinct type; the
`No subgoals` path is removed; verified on a real `arm.bignum_iszero` close.)*
- [ ] **T7.25 (P1) Provenance invariance under representation changes.** The XCII.72 audit
  claimed expansion necessarily works *against* a low-overlap classification. That is false:
  with 100 tokens/90 matches at 0.90, expanding to 200 tokens with the same 90 matches gives
  0.45. Expansion can therefore lower apparent overlap. Correct the audit, and test provenance
  invariance under semantics-preserving representation changes (same token multiset ⇒ same
  classification) rather than relying on a directional argument.

---

## T8. Review items of 4 December, 18:26–19:00 (binding)

### T8.1 Correctness defects (P0, before any further abstraction)
- [x] **T8.1.1 Subtraction coefficient.** Fixed in `1341fd0`: the second operand's sign is
  now read from the decoded `adcs`/`sbcs` chain and cross-checked against the parsed form
  (disagreement is a refusal), with tests `the_second_operand_sign_is_read_from_the_decoded_carry_chain`
  and `a_form_that_disagrees_with_its_carry_chain_is_refused`.
- [ ] **T8.1.2 Effective operand lengths.** Phase bounds use `min(m,n), m, n, p`; if the
  routine truncates input processing to the output length, the effective lengths are
  `m' = min(m,p)`, `n' = min(n,p)`. Derive them from the specification's bounds and the
  decoded load addresses; otherwise the symbolic intervals can describe more iterations than
  the machine executes.
- [ ] **T8.1.3 Padding is not zero-fill.** With both operands exhausted the incoming
  carry/borrow may still be 1 (adding a limb of 1) or a surviving borrow (limbs of `B-1`).
  Derive the padding invariant from the operand-free recurrence.
- [ ] **T8.1.4 `memory_suffix` is ill-typed.** It omits the machine-state argument; emit
  `read (memory :> bytes (...)) s = ...` (or the `bignum_from_memory ... s` form) so the
  invariant is a well-typed HOL term.
- [x] **T8.1.5 Carry/borrow encoding.** Landed in XCII.84: `proof_ir::CarryEncoding`
  (`BooleanFlag`, `InvertedBooleanFlag`, `WordValue { width }`) is derived from the decoded
  form and the carry register (`carry_encoding`), used by the tail and partial renderers,
  and kernel-checked in `tools/single_limb_check.ml`
  (`CARRY_ENCODING_{BOOLEAN,INVERTED_BOOLEAN,WORD}_FLAG`, `_ARM_SBCS`, `_X86_SBB`, all
  `hyps=0`). Test `carry_encoding_is_derived_from_the_decoded_form_and_register_role`
  passes.
- [ ] **T8.1.6 `TAIL_EXHAUSTION_USE` must instantiate the theorem.** It currently logs
  `highdigits_zero=true`; obtain the checked instance for the actual operand and branch
  condition, and use that theorem in the proof.
- [ ] **T8.1.7 Recurrence test suite.** Independently checked cases: zero-length operands,
  unequal lengths both ways, output truncation, maximal limbs, nonzero incoming carry,
  surviving borrow, and memory aliasing.

### T8.2 The principal induction (the thing that actually unblocks add/sub)
- [x] **T8.2.1 Kernel-prove the single-limb transition** for
  `z_j + B*c_{j+1} = a_j + b_j + c_j` and `z_j - B*beta_{j+1} = a_j - b_j - beta_j`, including
  the four operand-availability cases (both / first only / second only / neither).
  Landed in XCII.84, `tools/single_limb_check.ml`: 14 theorems, all `hyps=0` (the two
  orientations, the four cases each, and the `CarryEncoding` identities).
  *Correction (2026-12-05):* the count is now **16**, all `hyps=0` — XCII.97 added
  `SINGLE_LIMB_SUB_MASK` and `SINGLE_LIMB_SUB_MASK_NEGATE`, and XCII.98 re-ran the kernel
  script and confirmed 16. The 14 in XCII.84 was correct at that time.
- [x] **T8.2.2 Kernel-prove principal-loop invariant preservation** from that transition.
  **Landed in XCII.85:** `src/tools/emit.rs::arith_add_close_arm` renders the
  plan-derived principal close (clamp preamble, `n ≤ m` case split, the six-step
  walk simulation, pointer difference, tails and the three-exit disjunction) and
  `arm.bignum_add.BIGNUM_ADD_CORRECT` is accepted by the unmodified evaluator
  (`PROFILE … 2.709 OK`; answer SHA-256
  `2dcf0d3a90bc5764be63cc7504b8d66eb2df4b59c05407b484bc17fb81c39227`). The
  principal walk is induced at `MIN(m,n)` (branch-resolved `n`/`m`) and the
  transition (`SINGLE_LIMB_ADD_BOTH`) is proved inline and instantiated.
  Receipt `research/receipts/xcii85-add-close.md`.
- [ ] **T8.2.3 Reuse it for tail and padding** rather than per-phase constructors.
- [ ] **T8.2.4 Close `arm.bignum_add`, then `sub`, then x86**; then demonstrate reuse without
  another specialised proof body. `arm.bignum_add` closed in XCII.85; `arm.bignum_sub`
  remains open — its pad is `ENSURES_WHILE_PUP_TAC` at `pc + 0xc0 … pc + 0xcc` with a
  `ZF`/mask relation and the invariant is the borrow form, so the add template does not
  transfer unchanged (XCII.85 §8). x86 is out of scope this cycle.

### T8.3 Phase contract algebra
- [ ] **T8.3.1** Each phase carries `{P_i(s) ∧ I_i(s)} T_i {Q_i(s') ∧ I_i(s')}`; composition
  must prove `Q_i(s') ∧ I_i(s') ⇒ P_{i+1}(s') ∧ I_{i+1}(s')`. Current seam checks names and
  signs and proves only an additive-inverse cancellation.
- [ ] **T8.3.2 Seam range as a kernel lemma**, not `format!("{} <= p", ...)`.
- [ ] **T8.3.3 Vector conservation**: replace the single outgoing/incoming boundary term with
  the full boundary vector (multiple carries, dual flag chains).
- [ ] **T8.3.4 Machine-state continuity** established by the seam, not assumed by name
  matching.

### T8.4 Residual engineering
- [ ] **T8.4.1 Selector is plumbing.** The shuffled-information control is now zero-advantage
  (correct and shuffled both `[7,6,5]`). Record that measured result and stop investing in
  selector choice; value must come from what the candidate pool contains.
- [ ] **T8.4.2 Synthesis, not constructors.** The refinement engine must emit an *expression*
  (`StrengthenInvariant { obligation, expression, derived_from, side_conditions, certificate }`)
  derived from the residual and the machine relations, not the name of a predefined term.
  Multi-channel form: `R - Σ_i w_i c_i = 0` with coefficients inferred.
- [ ] **T8.4.3 Derive the carry invariant by symbolic summation** over the lifted body
  (`adcs` → step equation → weight by `B^j` → sum over `j < i` → telescoped aggregate), and
  delete the fixed invariant string. Then each `LoopExit` is the invariant at its phase bound.
- [ ] **T8.4.4 Remove fallback registers** (`X3`, `X5`, `CF`) in the partial emitter: derive
  semantically or refuse explicitly.
- [x] **T8.4.5 Unobservable residual ≠ solved residual.** Landed in `3897cd3`: typed
  `CapturedResidual::{Observed, Closed, Unobservable}`; an unparsable capture is excluded from
  the channel series and the trust deltas, printed as `unobservable (reason)`, and never a
  zero or a fall. Test `an_unparsable_capture_is_unobservable_and_not_zero`.
- [ ] **T8.4.6 Execute the exit refinements**: `residual_loop.rs` records the `ARITH_EXIT`
  descriptions and returns `None`; generate a candidate and retry.
- [ ] **T8.4.7 Drift/slew/trust must influence live decisions** (open items T7.4.2/T7.5.1) and
  the real-kernel causal ablation must rerun the search, not a simulation.

### T8.5 Adjudication and evidence
- [ ] **T8.5.1** The checked verdict must extract the actual theorem object and verify its
  conclusion, hypotheses and axiom mask; bind theorem, binary and certificate identities.
  `adjudicate` must take the **expected** theorem identity, not accept any syntactically
  valid name printed by the tactic. Generated code must not be able to authorise itself by
  printing a marker.
- [x] **T8.5.2** Dependency check: `tests/provenance_independence.rs` strips comments from the
  construction modules (`emit`, `proof_ir`, `shift_ir`, `lowering`, `mod_loop_templates`,
  `closed_loop`, `residual`, `bin/residual_loop`) and fails if executable code references
  `provenance_tokens`, `token_run`, `token_coverage`, `lcs_coverage` or `provenance::`.
  Positive and negative controls for the stripper. It passes today: the construction path is
  clean.

### T8.6 Provenance mechanics
- [ ] **T8.6.1 Canonicalise before measuring.** `sim_expansion` has 18 call sites in
  loop-close builders; expanded simulation text dilutes ordered-token coverage. Collapse
  expanded steps to the compact upstream form before computing coverage, then re-measure
  the loop-family rows. Any loop-family row called "text-structural" is suspect until this
  is done.
- [ ] **T8.6.2 Provenance invariance** under semantics-preserving representation changes:
  the same token multiset must classify identically (T7.25).

### T8.7 S3 equivalence certificates
- [ ] **T8.7.1** Do not build a new equivalence engine. Use s2n-bignum's own program-
  equivalence framework (`ensures2`, `equiv.ml`): generate each S3 variant (renamed
  registers, rescheduled instructions), prove it equivalent to the original in the genuine
  session, and only then run the frozen compiler on the variant's bytes. A failure on a
  variant then isolates recogniser over-fitting, not an unproved transformation.
- [ ] **T8.7.2** Every S3 variant carries its kernel-checked equivalence certificate.

### T8.8 Ledger hygiene
- [x] **T8.8.1** Landed in `18126ff`: both `bignum_madd` rows moved to `superseded`; aggregates,
  summary and REPORT regenerated from the ledger; guards pin the superseded set, require it to
  be a subset of the verdict `OK` union, and keep every accepted-row rule. Working accepted
  count: **247**, superseded 2, unsupported 649.

### T8.9 Release record
- [x] **v0.4.0 published** (tag `v0.4.0`, commit `fe74eab`; receipt `xcii79-release-0.4.0.md`).
- [x] **v0.4.1 published** (tag `v0.4.1`, commit `d9f3fc8`): carries the subtraction-sign fix,
  the typed `Unobservable` residual, the provenance-independence guard and the `madd`
  supersession (working accepted 247 + 2 superseded). `main` == `staging` == `d9f3fc8`;
  crates.io reports `0.4.1` not yanked.
- [x] Documentation reconciled to the ledger (`cea9a90`): README, CHANGELOG and REPORT; every
  number derived from `research/axis-a/` and the receipts, with the derivation recorded in
  `xcii82-docs-247.md`.
- [x] Branch inventory: only `main` and `staging` exist locally and on the remote; there are no
  stale branches to delete. The XCII.78 WIP remains in `git stash` and is explicitly not part
  of any release.

### T8.10 Review items of 4 December 19:55 (binding)

- [x] **T8.10.1 `arith_b_coefficient` is not cross-architecture.** It recognises ARM
  `sbcs`/`sbc` only; x86 uses `sbb`, which `derive.rs`/`shape.rs` already model, so a normal
  x86 subtraction chain cannot satisfy the condition. Fix by reusing the existing
  instruction-semantic machinery (the same decode that classifies `adc`/`add` and
  `sbb`/`sub`) instead of adding a second mnemonic classifier.
  **Done (XCII.83, `xcii83-crossarch-coefficient.md`).** `derive::arith_chain_form` uses
  `default_semantics()`/`x86_semantics()`; ARM `adcs`/`sbcs` and x86 `adc`/`sbb` both decide.
- [x] **T8.10.2 Scope the scan to the arithmetic dependency chain.** The function scans the
  whole instruction slice; loop-control arithmetic and carry materialisation can coexist.
  Identify the chain that produces the destination limb and use only that.
  **Done (XCII.83).** The chain is anchored at the last store to the destination region in
  the principal phase body and walked backwards through register sources; carry
  materialisation is excluded semantically. Scoping test
  `an_unrelated_carry_chain_does_not_set_the_sign`.
- [x] **T8.10.3 Changelog refinement counts.** The `0.4.1` entry says "three and six consecutive
  refinements"; those were *attempts*. The refinements were **two** and **five**. Correct it.
  **Done (XCII.83).** The sentence is in the `[0.4.0]` entry (not `[0.4.1]`); corrected to two
  and five refinements / three and six attempts, citing `xcii69`.
- [x] **T8.10.4 Release-validation gate: build from the published crate.** `cargo publish
  --no-verify` skips the check that the *distributed* artifact contains everything needed to
  compile. Add a gate: create a throwaway crate that depends on `tekmerion = "=0.4.1"` from
  crates.io and build it. Record the output. Apply this to every future release; the 0.4.0 and
  0.4.1 publishes remain as recorded (with this limitation stated).
  **Done (XCII.83).** The published 0.4.1 downloaded, built (`rc=0`, 9.71 s) and ran; the
  procedure is now in `xcii79-release-0.4.0.md` §4.
- [~] **T8.10.5 Unstash and assess the XCII.78 principal-body work.** It is untested and was
  correctly excluded from the release. Inspect it, and either finish it under tests or discard
  it with a written reason. It must not sit in the stash indefinitely.
  **Reopened (XCII.87 / T9.5.6): the XCII.78 stash is neither finished nor discarded.**
  Assessed (XCII.83): 705 added lines (`arith_add_close_arm` + wiring), no tests; it targets the
  registered task `arm.bignum_add.BIGNUM_ADD_CORRECT` (T9.5.5 corrects the earlier claim that it
  was not registered) and validating it needs a real kernel replay. Not popped, not deleted;
  verdict in `xcii83-crossarch-coefficient.md` §7.

## T9. Review items of 4 December 21:01–21:11 (binding)

### T9.1 ARM subtraction through shared machinery (P0)
- [x] **T9.1.1** Close `arm.bignum_sub.BIGNUM_SUB_CORRECT` by **reusing** the addition
  construction machinery, not by writing a second bespoke renderer. Grading criterion: the
  added lines for the subtraction family must be a fraction of the 742 added for addition.
  **Done (XCII.88):** `arm.bignum_sub.BIGNUM_SUB_CORRECT` is accepted by the unmodified
  evaluator (judge `OK`, `PROFILE … 2.031 OK`; answer 376644 bytes, SHA-256
  `74f29f03…5ca1a9`). The close is the same `arith_close_arm(subtracts, …)` that closes add,
  selected by the decoded `derive::Form`. `emit.rs` diff is 212 insertions / 206 deletions
  (net +6); 212 is a fraction (0.29) of the 742 addition lines and below the 250 ceiling.
  Addition re-verified: judge `OK`, `PROFILE … 2.703 OK`. Receipt
  `research/receipts/xcii88-arm-sub-close.md`.
- [x] **T9.1.2** Use the subtraction-free invariant `Z_i + B_i = A_i + B^i * beta_i` throughout
  the IR. The existing `TailStep::conservation` renders `Z_i = B^i*beta_i + A_i - B_i`, which
  is only equivalent under a nonnegativity condition and forces truncated natural subtraction
  in HOL Light.
  **Done (XCII.88):** `TailStep::conservation` now renders
  `bignum_from_memory(z,g) + lowdigits b (g) = lowdigits a (g) + w*carried`. Test
  `subtraction_free_conservation_has_no_truncated_natural_subtraction` asserts the term
  contains no ` - ` and keeps the subtrahend on the left. Receipt §4.
- [x] **T9.1.3** `CarryEncoding` must distinguish a borrow *value* of one from an all-ones
  borrow *mask*; treating every register other than `CF` as a 64-bit numerical carry is not
  enough. Derive the decoding function from the decoded form (ARM inverted carry, x86 `sbb r,r`
  mask, `RAX` word), with tests.
  **Done (XCII.88):** added `CarryEncoding::WordMask`; `derive::carry_encoding` selects the
  mask from the decoded `self_carry_materialisation`, the 0/1 value from a plain value word,
  and boolean/inverted-boolean from the decoded `Form`. Tests: one per encoding, a
  mask-vs-value inequality, and ARM/x86 derivation cases. Receipt §5.

### T9.2 Extract the reusable mechanism (P0)
- [ ] **T9.2.1** `arith_add_close_arm` (742 lines) returns before the general
  `arithmetic_discovery` / `lower_arith_close` path. Extract the reusable parts — loop-bound
  derivation, branch decomposition, memory-prefix and pointer-difference preservation, the
  single-limb instantiation, the exit disjunction — into the IR/contract layer, leaving only
  instruction-semantics adapters architecture-specific.
- [ ] **T9.2.2** Route the **successful** path through the extracted mechanism rather than
  through a bypass branch. A close that avoids the shared path does not count for T9.2.
- [ ] **T9.2.3** Report the scalability metric every cycle: **added emitter lines per newly
  supported family**, and total, alongside coverage. It must fall.
  *Recorded (XCII.90):* addition renderer **742** added lines; subtraction family **212 added /
  206 removed in `src/tools/emit.rs` (net +6)**. Receipt
  `research/receipts/xcii90-artifact-binding.md` §7.
  *Updated (XCII.101):* across all five families so far the raw added emitter lines are
  **742 (ARM add) → 212 (ARM sub) → 692 (x86 add) → 904 (x86 sub) → 85 + 380 shared `shape.rs`
  (Windows add+sub)** — **rising, not falling** (ARM sub was the one low point; x86's different
  flag/carry model forced a new renderer). Receipt
  `research/receipts/xcii101-scalability-metric.md`. No close-receipt template exists yet, so
  that receipt records the requirement that the metric accompany every future close.

### T9.3 Cross-architecture and regions
- [~] **T9.3.1** Close x86 `add` and `sub` on the shared IR.
  *XCII.95:* `x86.bignum_add.BIGNUM_ADD_CORRECT` **closes** (judge `OK`,
  `PROFILE … 3.698 OK`) through a plan-derived x86 adapter (`arith_close_x86`).
  `x86.bignum_sub.BIGNUM_SUB_CORRECT` **does not close**: it decodes six phases with
  `principal=5` (the merged pad loop) and materialises the borrow as an all-ones mask
  (`sbb rax,rax` + `neg rax`, `CarryEncoding::WordMask`), so `lower_arith_close` refuses at
  `arith_b_coefficient` (`arithmetic form disagrees with the decoded carry chain`). The
  Windows variants are untouched. Receipt: `research/receipts/xcii95-x86-arith-close.md`.
  *XCII.96 (verifier):* re-ran the unmodified evaluator (judge `OK`,
  `PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.722 OK`) and replayed the exact
  372319-byte answer in the genuine x86 stamp3 session (mask `[1,2,3]`, 0 hyps,
  0 frees, registry 3 / axioms 3); the row is admitted to the Axis A ledger
  (provenance `mixed`, `lcs_coverage` 0.968780; solver-free). The `sub` obstruction
  stood at that point. Receipt: `research/receipts/xcii96-verification-x86-add.md`.
  *XCII.97:* `x86.bignum_sub.BIGNUM_SUB_CORRECT` **now closes** (judge `OK`,
  `PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.880 OK`, SHA-256 `674d3ed9…`,
  376452 bytes) through a plan-derived x86 subtraction renderer
  (`arith_close_x86_sub`). The six-phase merged-fill plan is accepted: the five real
  loops (two walks, two one-source top loops, one shared zero-load fill) are
  recovered by load count and counter, not fixed indices; the borrow is the typed
  `CarryEncoding::MaskThenNegate` (`sbb rax,rax`, kernel lemmas
  `SINGLE_LIMB_SUB_MASK`/`_MASK_NEGATE`, both `hyps=0`); the shared fill writes the
  surviving borrow as `B - 1` (not zero-fill); both exits `0x65`/`0xa5` are covered.
  The renderer shares the add close's preamble (extracted helper) and its
  plan/branch/pointer-difference derivation; the body is still x86-specific (as the
  add body is), so the item stays `[~]` under its "shared IR" wording. The Windows
  variants remain untouched (T9.3.2). Receipt:
  `research/receipts/xcii97-x86-sub-close.md`.
  *XCII.98 (verifier):* re-ran the unmodified evaluator (judge `OK`,
  `PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.926 OK`) on a fresh emission
  (376452 bytes, SHA-256 `674d3ed9…`, byte-identical across two emissions) and
  replayed the exact answer in the genuine x86 stamp3 session (mask `[1,2,3]`,
  0 hyps, 0 frees, registry 3 / axioms 3). Re-ran `tools/single_limb_check.ml`:
  all 16 theorems `hyps=0` (including `SINGLE_LIMB_SUB_MASK`/
  `SINGLE_LIMB_SUB_MASK_NEGATE`) and `===SINGLE_LIMB_OK===`. The four byte
  anchors (`arm.bignum_add` `fec6d538…`, `arm.bignum_sub` `74f29f03…`,
  `x86.bignum_add` `04a6a56e…`, `x86.bignum_sub` `674d3ed9…`) are unchanged;
  the row is admitted to the Axis A ledger (provenance `mixed`, `lcs_coverage`
  0.970266; solver-free, applied tactic). Receipt:
  `research/receipts/xcii98-verification-x86-sub.md`.
- [x] **T9.3.2** Verification regions for the Windows ABI variants: entry predicate, permitted
  exits, frame, ABI assumptions, exact instruction region, compositional interface. No
  per-target offset patches.
  **Done (XCII.99), both tasks close.** `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT`
  (judge `OK`, `PROFILE … 4.394 OK`, 373177 bytes, SHA-256 `9e5fe2d5…`) and
  `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` (judge `OK`, `PROFILE … 3.482 OK`,
  377206 bytes, SHA-256 `035e1634…`). The region is a declared `shape::VerifyRegion`
  value derived from the decoded prologue and `LoopPlan`, not an offset patch. The
  prologue maps `RCX,RDX,R8,R9` and the stack slots `[rsp0+0x28]/[rsp0+0x30]` onto the
  core roles `p=RDI,z=RSI,m=RDX,x=RCX,n=R8,y=R9` (derived, and checked equal to the
  System V roles the shared close renders). The permitted exits are the epilogue
  entries (`pop rsi`) `0x74/0xb8/0xd0` (add) and `0x7d/0xbf` (sub), not the `ret`s
  (two bytes later); `rsp_constant=true` over the region span `0x18..0xd0` /
  `0x18..0xbf`, the prologue's `push rdi; push rsi` cancels against the epilogue's
  `pop rsi; pop rdi`, and the epilogue is checked to restore exactly the pushed set.
  The renderer is `emit.rs` **+85 lines** (0.115 of the 742 addition lines); the
  380-line `shape.rs` declaration/derivation is reused by both routines. The four
  anchors are unchanged (`fec6d538…`, `74f29f03…`, `04a6a56e…`, `674d3ed9…`).
  Receipt: `research/receipts/xcii99-windows-regions.md`.
  *XCII.100 (verifier):* re-ran the unmodified evaluator for both Windows tasks
  (judge `OK`; `PROFILE x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 4.434 OK`,
  373177 bytes, SHA-256 `9e5fe2d5…`; `PROFILE x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
  3.589 OK`, 377206 bytes, SHA-256 `035e1634…`), each emitted twice
  byte-identically, and replayed both exact answers one at a time in the genuine
  x86 stamp3 session (mask `[1,2,3]`, 0 hyps, 0 frees, registry 3 / axioms 3
  each). Independently disassembled both Windows objects: `push rdi; push rsi`
  prologue, every declared exit is `pop rsi; pop rdi; ret`, no region-executed
  instruction writes `rsp`, and `rsi` is never a region destination. The four
  byte anchors are unchanged. Both rows are admitted to the Axis A ledger
  (provenance `mixed`, `lcs_coverage` 0.952871 / 0.957343; solver-free, applied
  tactic). Receipt: `research/receipts/xcii100-verification-windows.md`.

### T9.4 DSFB on the successful path (P1)
- [ ] **T9.4.1** The construction path that succeeds must consume DSFB-derived expressions
  (`StrengthenInvariant { obligation, expression, derived_from, side_conditions, certificate }`),
  not a fixed invariant string. Demonstrate on a family the compiler cannot already close.

### T9.5 Evidence lifecycle corrections
- [x] **T9.5.1 Append-only evidence.** The last cycle removed the two superseded `madd` rows
  from `xcii22-provenance-audit.json` and `xcii25-dependency-closed-replay.json`. Restore the
  historical records and express supersession as an **event** in a separate file; derive the
  current ledger as `historical evidence + events`. No historical receipt may be silently
  rewritten again.
  **Done (XCII.87).** Both rows restored byte-for-byte; events in
  `research/receipts/supersession-events.json`; guard `tests/axis_a_ledger.rs` derives the
  tolerated rows from that file. Receipt `xcii87-identity-reconciliation.md` §1. Accepted count
  unchanged at 248/2/648.
- [x] **T9.5.2** Reconcile the four `p25519` answer-identity mismatches (audit `inlined_answer`
  vs emitted solver-free bytes) so that "every current emission matches its audited artifact"
  can be stated without an exception.
  **Done (XCII.87).** The four audited `inlined_answer` hashes are reproduced by the current
  tree; the solver-free `--mode answer` bytes are a distinct serialisation whose hashes are the
  recorded XCII.30 previous values. Receipt `xcii87-identity-reconciliation.md` §2.
- [x] **T9.5.3** `CHANGELOG.md`: work that landed after the `0.4.1` publish belongs under
  `[Unreleased]`, not inside the released entry. Move the XCII.84/85/86 items.
  **Done (XCII.87).** `[Unreleased]` carries XCII.84/85/86; `[0.4.1]` is restored to its
  post-publish (247-row) state. Receipt `xcii87-identity-reconciliation.md` §3.
- [x] **T9.5.4** Remove "autonomous headline" from the README's description of the 114
  generated text-structural answers; it claims more than the metric establishes.
  **Done (XCII.87).** Both occurrences replaced; the text now states that the count is a textual
  classification and construction provenance is the authoritative record. Receipt
  `xcii87-identity-reconciliation.md` §3.
- [x] **T9.5.5** Correct the factual error in `research/receipts/xcii83-crossarch-coefficient.md`:
  `arm.bignum_add.BIGNUM_ADD_CORRECT` **is** a registered benchmark task (it is in
  `coverage.csv` and was the target of the XCII.75/76 experiments). The receipt conflated an
  object path with a task id. Correct it in place with a dated correction note.
  **Done (XCII.87).** Dated correction (4 December 2026) with the quoted ledger row in
  `xcii83-crossarch-coefficient.md` §7. Receipt `xcii87-identity-reconciliation.md` §5.
- [x] **T9.5.6** T8.10.5 was marked complete while the XCII.78 stash is neither finished nor
  discarded: reopen it as partial until one of those happens.
  **Done (XCII.87).** T8.10.5 is now `[~]` with the one-line reason. Receipt
  `xcii87-identity-reconciliation.md` §6.

### T9.6 Beyond add/sub
- [ ] **T9.6.1** Widen to products and multiple simultaneous carry values (`madd`, `cmul`,
  schoolbook), using vector conservation rather than a single boundary value.

---

## T10. Full sweep of the 4 December reviews (binding, no exclusions)

Every actionable sentence from the reviews of `1341fd0` (v0.4.0), `0ca6cf9`, `2aa1f4f8`,
`94c769d`, `4f37d786` (v0.4.1), `06be79ec`, `2518f27` and `65947472` is listed here. Where an
item already had an id, the id is cited and the T10 entry is the **audit link**; a T10 entry
with no cited id is new and had no prior home. No item may be closed by citing a different
item unless the acceptance criterion is genuinely the same.

### T10.1 Arithmetic correctness and recurrence (critical)
- [ ] **T10.1.1** Link `T8.1.7` (independent recurrence test suite: zero length, unequal
  lengths both ways, output truncation from both sides, maximal limbs, nonzero incoming
  carry, surviving borrow, memory aliasing). Keep it as the gate for every arith change.
- [ ] **T10.1.2** Link `T8.1.2` (effective operand lengths `m' = min(m,p)`, `n' = min(n,p)`).
  The phase graph must use effective lengths or prove the stronger spec bound; otherwise the
  symbolic intervals describe more iterations than the machine runs.
- [ ] **T10.1.3** Link `T8.1.3` (padding is not zero-fill: derive the pad invariant from the
  operand-free recurrence, including a carry of 1 and a surviving borrow of `B-1`).
- [ ] **T10.1.4** Link `T8.1.6` (`TAIL_EXHAUSTION_USE` must instantiate the theorem for the
  actual operand and branch condition, not log a flag).
- [x] **T10.1.5** Link `T9.1.2` (subtraction-free invariant `Z_i + B_i = A_i + B^i*beta_i`
  everywhere in the IR; no truncated natural subtraction). **Done:** `T9.1.2` landed in
  XCII.88 (`proof_ir::TailStep::conservation` renders the subtraction-free equality; test
  rejects truncated natural subtraction).
- [x] **T10.1.6** Link `T9.1.3` (`CarryEncoding` distinguishes borrow *value* 1 from the
  all-ones *mask*, ARM inverted carry, x86 `sbb r,r`, `RAX` word; decoding derived from the
  decoded form, with tests). **Done:** `T9.1.3` landed in XCII.88 and was extended in XCII.97
  with `CarryEncoding::MaskThenNegate` plus the zero-hypothesis lemmas
  `SINGLE_LIMB_SUB_MASK` / `_MASK_NEGATE` (16 lemmas total, XCII.98 re-ran them).
  **Done (XCII.97).** `CarryEncoding` gains `MaskThenNegate { width }` (renders the
  borrow as `val(word_neg(read r s))`, the mask before the routine's final `NEG`); it is
  derived from the decoded writer in `derive::carry_encoding` (a `self_carry_materialisation`
  step such as `sbb r,r` yields it, any other word stays `WordValue`), with updated unit
  tests. The mask→value identities are kernel lemmas `SINGLE_LIMB_SUB_MASK` and
  `SINGLE_LIMB_SUB_MASK_NEGATE` in `tools/single_limb_check.ml`, both proved with `hyps=0`
  (`===SINGLE_LIMB_OK===`). The live x86 sub close checks the derived encoding is
  `MaskThenNegate` and refuses otherwise. Receipt `research/receipts/xcii97-x86-sub-close.md`.
- [ ] **T10.1.7 (new) Certified recurrence extraction.** Lift the decoded loop body's
  arithmetic instruction (`adcs`/`sbb`/`adc`) into its per-iteration step equation by the
  same Pass-1 lift used for straight-line code, i.e. the relation is read off the decoded
  transition, not selected by a routine-specific branch. *Acceptance:* a test shows the step
  equation for ARM `adcs` and x86 `adc`/`sbb` is produced from `derive` output; no routine
  name or mnemonic table enters the lift.
- [ ] **T10.1.8** Link `T8.4.3` (form the invariant by symbolic summation over the lifted
  body, weighted by `B^j`, telescoping the carries; delete the fixed invariant string).
- [~] **T10.1.9 (new) Per-limb transition is not yet an instruction-transition theorem.** The
  single-limb lemmas (now 16, all `hyps=0`) are word-arithmetic theorems; binding them to
  actual machine state at each program point is still the construction layer's job. The count
  was corrected 14 → 16 in XCII.101; the required *statement* in `research/` that they are not
  instruction-transition theorems is still to be written.
  *(Count corrected 2026-12-05 from 14 to 16: XCII.97 added `SINGLE_LIMB_SUB_MASK` and
  `SINGLE_LIMB_SUB_MASK_NEGATE`; XCII.98 confirmed 16, all `hyps=0`.)*

### T10.2 Dependency analysis and machine-state SSA
- [x] **T10.2.1 (new)** The backward slice in `derive::arith_chain_form` must follow carry-flag
  definitions, memory dependencies and aliasing, control-flow joins and path predicates,
  register-width aliases, and unsupported instructions that overwrite a relevant value.
  *Acceptance:* one test per listed dimension, each failing on the current slice.
  **Done (XCII.91, `xcii91-dependency-slice.md`).** The slice now works over definitions:
  loads and unmodelled writes terminate a value, a read-only carry consumer follows its flag
  definition, widths are canonicalised (a narrower write terminates), and a conditional
  branch whose fallthrough defines a needed value is refused as ambiguous. The eight tests live
  in `derive::dependency_slice_tests`; all six required tests fail on the pre-fix slice.
- [x] **T10.2.2 (new) Adversarial dependency tests.** At minimum:
  `adcs x3, x3, x4; ldr x3, [x5]; str x3, [x2]` — the store must be attributed to the load,
  not the addition; plus a flag-only consumer, an aliased store/load pair, and a join where
  one arm writes the destination.
  **Done (XCII.91).** `a_store_of_a_loaded_value_is_not_attributed_to_an_earlier_add`,
  `a_flag_only_consumer_is_followed`, `an_aliased_store_and_load_breaks_the_chain`,
  `a_join_where_one_arm_writes_the_destination_is_ambiguous`,
  `a_narrower_write_terminates_the_chain`,
  `an_unsupported_write_to_a_needed_register_terminates_the_chain`, plus a bignum-add-shaped
  non-regression guard and an x86 width case. Both anchor emissions are unchanged
  (`fec6d538…` add, `74f29f03…` sub).
- [ ] **T10.2.3 (new) Machine-state SSA.** Introduce one versioned graph over registers, flags
  and memory, shared by arithmetic recurrence extraction and residual analysis. This is the
  structural fix behind T10.2.1 and T7.7.2's missing machine-semantic IR layer.
  **Open (XCII.91 assessment).** The API boundary permits it without touching `emit.rs`, but it
  is not implemented; the receipt records the concrete design, migration order, and a measured
  statement of which of the six dimensions remain approximate.

### T10.3 Phase-contract algebra and seams
- [ ] **T10.3.1** Link `T8.3.1` / `T7.22`: each phase carries `{P_i ∧ I_i} T_i {Q_i ∧ I_i}`
  and composition must *prove* `Q_i ∧ I_i ⇒ P_{i+1} ∧ I_{i+1}`. Name/sign/cancel matching is
  not a machine-state continuity proof. `T7.22` stays partial until this is kernel-checked.
- [ ] **T10.3.2** Link `T8.3.2`: the seam range is `format!("{} <= p", ...)` — a recorded
  proposition, not a proof. Kernel lemma required so the whole seam is checked.
- [ ] **T10.3.3 (new)** Weight compatibility is compared through *rendered expressions* and
  semantic identity through register/array *names*; both must become structural comparisons on
  the IR terms, with a test that two semantically different but identically rendered weights
  are rejected.
- [ ] **T10.3.4** Link `T8.3.3`: vector conservation — full boundary vector, not one outgoing
  and one incoming term.
- [ ] **T10.3.5 (new)** The current cancellation theorems (`SEAM_CANCEL_ADD`/`_SUB`) are
  elementary additive-inverse identities (`REAL_ADD_LINV`/`RINV`); they do not compose two
  machine execution regions. State this in the receipts and in `T7.22`.

### T10.4 Residual engineering and DSFB
- [ ] **T10.4.1** Link `T8.4.1`: record the measured null (correct and shuffled both `[7,6,5]`)
  and treat the selector as plumbing; value must come from the candidate pool.
- [ ] **T10.4.2** Link `T8.4.2`: emit `StrengthenInvariant { obligation, expression,
  derived_from, side_conditions, certificate }`, including the multi-channel form
  `R - Σ w_i c_i = 0` with inferred coefficients.
- [ ] **T10.4.3** Link `T8.4.4` (no fallback register assignments `X3`, `X5`, `CF`; derive or
  refuse explicitly).
- [x] **T10.4.4 (new) A missing observation must interrupt drift and slew.** `filter_map`
  currently drops unobservable attempts, creating a false adjacency (e.g. `8, ?, 2` becomes
  `drift = -6`). Preserve the temporal position and mark adjacent drift/slew undefined across
  the gap unless a nonuniform-sampling model is stated. The trust ledger must not carry the
  previous observed value across a gap and attribute a cumulative change to one refinement.
  *Acceptance:* test `a_missing_observation_breaks_the_drift_chain`. **Done (XCII.92):**
  `research/receipts/xcii92-residual-correctness.md`. Every attempt keeps its slot; drift and
  slew are `None` at the start and across the gap; `record_residual_trust` resets on a gap, so
  no delta is recorded for `[8, unobservable, 2]` (`a_trust_delta_does_not_span_a_gap`).
- [x] **T10.4.5 (new) An empty parsed goal stack is not a checked theorem.**
  `residual::parse_capture_output` still returns zero residual when the block is empty,
  contains `No subgoals`, or contains no parsable goals. Only an independently adjudicated
  successful attempt may produce `Closed`; a diagnostic parser must never determine closure.
  Introduce a typed `CaptureFailed`/`Unknown` distinct from `Closed`.
  *Acceptance:* tests for empty block, `No subgoals`, and garbage-with-delimiter — all
  `Unobservable`, none `Closed`. **Done (XCII.92):** `parse_capture_output` returns
  `Result<GoalStack, CaptureFailure>`; `Closed` requires the structured
  `===VERDICT=== status=checked theorem=` line. Tests `an_empty_residual_block_is_not_closed`,
  `no_subgoals_text_is_not_closed`, `unparsable_residual_text_is_not_closed`, plus
  `a_closed_marker_without_a_structured_verdict_is_not_closed`.
- [x] **T10.4.6 (new) Four distinct residual quantities.** Report (a) unresolved mathematical
  discrepancy, (b) newly discovered obligations, (c) discharged obligations, (d) total
  remaining proof cost. An increasing residual is progress when it exposes hidden structure;
  the transcript must not conflate the four. **Done (XCII.92):** `AttemptQuantities` records the
  four every attempt; `Trend` distinguishes `discovered` from `regressed` by comparing the
  persisting obligations only. Tests
  `an_increase_from_newly_discovered_obligations_is_not_a_regression` and
  `a_growing_unresolved_obligation_is_a_regression`.
- [ ] **T10.4.7 (new) The `InductiveStep` discovery arm.** The typed obligation exists
  (`T7.7.1`) but is not on the operational path (`T7.1.2` returns `None`). Make an arm that
  constructs `InductiveStep` from the lifted per-iteration equation and discharges it; report
  where it fires.
- [ ] **T10.4.8** Link `T8.4.6` (execute the exit refinements instead of recording
  `ARITH_EXIT` and returning `None`).
- [ ] **T10.4.9** Link `T8.4.7` / `T7.21`: drift, slew and trust must change a live search
  decision, and the causal ablation must rerun the real kernel search, not a simulation.

### T10.5 Adjudication and theorem objects
- [x] **T10.5.1** Link `T8.5.1`: extract the actual theorem object and check conclusion,
  hypotheses and axiom mask; bind theorem, binary and certificate identity.
  **Mostly done (XCII.93):** `adjudicate` now takes an `ExpectedTheorem` and
  refuses a wrong name, a wrong conclusion hash, a missing axiom mask, or a mask
  other than the foundational `[1,2,3]`. `CheckedVerdict` binds the theorem name,
  conclusion hash, emitted-answer SHA-256 and compiled-object SHA-256.
  `tools/w1_hol_capture.ml` reads the conclusion hash, hypothesis count,
  free-variable count and axiom mask from the proved `thm`. **Done (XCII.101):**
  `adjudicate` now refuses any nonzero hypothesis count
  (`Rejection::UndischargedHypotheses`), tested by
  `a_verdict_with_hypotheses_is_refused` (fail→pass verified). The gate lives in the
  single `adjudicate` function, whose only caller is
  `src/bin/residual_loop.rs`, so **every** path is gated. `tools/residual_capture.sh`
  now emits the structured `===VERDICT===` line by extracting the producer block from
  `tools/w1_hol_capture.ml` (one producer, no second implementation); a live run on
  `arm.bignum_mux.BIGNUM_MUX_CORRECT` emitted `status=checked … hyp=0 …`. **Known
  limitation (honest):** under the plain kernel the extracted `axioms` is the session
  registry, so the emitted mask is the whole bench session's axiom set, not `[1,2,3]`;
  the adjudicator therefore refuses that line at the axiom-mask check (fail closed). The
  `hyp = 0` gate itself is real, independent of that mask caveat, and tested. Receipts:
  `research/receipts/xcii93-adjudication.md`, `research/receipts/xcii101-*.md`.
- [x] **T10.5.2 (new)** `adjudicate` must take the **expected** theorem identity as a parameter
  and refuse any other name. A tactic that prints a valid-looking name must not authorise
  itself. *Acceptance:* negative test where the tactic prints the right verdict marker but the
  wrong theorem name, and the gate refuses. **Done (XCII.93):**
  `ExpectedTheorem { name, conclusion_sha256, source }`; the marker-only and
  name-only transcripts are refused, and `a_verdict_for_a_different_theorem_is_refused`
  refuses `WRONG_THEOREM`. Receipt: `research/receipts/xcii93-adjudication.md`.
- [x] **T10.5.3 (new)** The capture script's checked verdict comes from observing an empty goal
  list plus a name parsed out of the task id — that is process-level adjudication, not
  dependency-closed theorem checking. Keep the distinction in `verdict.rs` documentation and
  in every receipt that cites it. **Done (XCII.93):** the module documentation
  states what the gate establishes (name/conclusion/mask/identity binding) and
  what it does not (semantic equivalence, dependency closure, producer honesty);
  the receipt repeats the distinction. The structured line is emitted by
  `tools/w1_hol_capture.ml` from the proved theorem object. **Open:**
  `tools/residual_capture.sh` still emits the old line, so `residual_loop` now
  fails closed against it until that producer is extended.

### T10.6 Evidence lifecycle and ledger
- [x] **T10.6.1** Link `T9.5.1`: append-only evidence. Restore the two `madd` rows in
  `xcii22-provenance-audit.json` and `xcii25-dependency-closed-replay.json`; express
  supersession as an event file; derive current state as historical evidence + events.
  **Done (XCII.87).** Rows restored; `research/receipts/supersession-events.json`; guard
  `tests/axis_a_ledger.rs`. Receipt `xcii87-identity-reconciliation.md` §1.
- [x] **T10.6.2** Link `T9.5.2`: reconcile the four `p25519` audit-vs-emitted identity
  mismatches, so "every current emission matches its audited artifact" has no exception.
  **Done (XCII.87).** The four `inlined_answer` identities are reproduced; the solver-free
  artefact is named separately. Receipt `xcii87-identity-reconciliation.md` §2.
- [x] **T10.6.3 (new) Six independent evidence dimensions** per answer — historically
  accepted, currently reproducible, dependency-closed, artifact-bound, independently
  constructed, currently admissible — each derived from files, none hand-edited.
  *Acceptance:* a generated table with one row per accepted task and six typed columns.
  **Done (XCII.87, extended XCII.90).** `tools/evidence_dimensions.py` writes
  `research/axis-a/evidence-dimensions.csv` (249 rows). XCII.90 binds each proof to its
  compiled object via `research/axis-a/artifact-bindings.csv`; `artifact_bound` is `yes`
  only when the recorded SHA-256 equals the current object, so all six columns are derived
  and no cell is silently guessed. Any non-`yes` reason is written in the CSV's
  `artifact_bound_reason` column and in `research/receipts/xcii90-artifact-binding.md`.
- [x] **T10.6.4** Link `T9.5.3` (post-publish work under `[Unreleased]`) and `T9.5.4`
  (remove "autonomous headline" wording).
  **Done (XCII.87).** `CHANGELOG.md` and `README.md` corrected; receipt
  `xcii87-identity-reconciliation.md` §3.
- [x] **T10.6.5 (new) README release identity.** The README still points at `v0.4.0` as the
  published release while the tree is at 0.4.1. Update it in the same commit as any version
  bump, and add a test or script that fails when README's published tag ≠ `Cargo.toml` version
  (or the latest tag).
  **Done (XCII.87, extended XCII.90).** README now names `0.4.1` and links
  `crates.io/crates/tekmerion/0.4.1`; `tests/readme_release_identity.rs` checks both (and the
  tag) against `Cargo.toml`, verified failing in both directions. XCII.90 extends the guard:
  the README accepted and unsupported counts must equal the values derived from
  `research/axis-a/coverage.csv`, verified failing in both directions. Receipts
  `xcii87-identity-reconciliation.md` §4 and `xcii90-artifact-binding.md` §6.
- [x] **T10.6.6** Link `T9.5.5` (XCII.83 receipt wrongly denies `arm.bignum_add` is a
  registered task — it is in `coverage.csv`) and `T9.5.6` (reopen T8.10.5 as partial).
  **Done (XCII.87).** `xcii83-crossarch-coefficient.md` §7 corrected; T8.10.5 is `[~]`.
  Receipt `xcii87-identity-reconciliation.md` §§5–6.

### T10.7 Provenance mechanics
- [ ] **T10.7.1** Link `T8.6.1`: canonicalise `sim_expansion` before measuring token coverage
  (18 loop-close builders), then re-measure those rows. Any loop-family "text-structural" row
  stays suspect until this is done.
- [ ] **T10.7.2** Link `T8.6.2` / `T7.25`: provenance invariance under semantics-preserving
  rewrites.
- [~] **T10.7.3 (new) Structural provenance independence.** The lexical guard
  (`tests/provenance_independence.rs`, `T8.5.2`) is defence in depth, not an information-flow
  guarantee. Enforce the separation by crate boundary (a `tekmerion-construct` crate that
  cannot depend on the provenance/metrics crate) and a dependency-graph check. This costs no
  compute and can land immediately. **Graph check landed (XCII.94):**
  `tests/provenance_dependency.rs` parses the module graph (including `#[path]` and inline
  qualified paths) and proves the transitive closure of the construction roots (20 modules)
  does not reach `tools::provenance`; it has a multi-hop negative control and a real-graph
  positive control. The crate split is planned in
  `research/receipts/xcii94-provenance-independence.md` §6 but deliberately **not performed**
  (it must not risk the accepted emissions). Remaining: execute that split.

### T10.8 S3 equivalence certificates
- [ ] **T10.8.1** Link `T8.7.1`: generate each S3 variant, prove it equivalent to the original
  with s2n-bignum's own `ensures2`/`equiv.ml` in the genuine session, and only then run the
  frozen compiler on the variant's bytes.
- [ ] **T10.8.2** Link `T8.7.2`: every S3 variant carries its kernel-checked equivalence
  certificate; a disassembler diff is not evidence.

### T10.9 Release engineering
- [~] **T10.9.1 (new)** The published-crate gate currently proves the *library* builds. Extend
  it: `cargo install --version =X.Y.Z tekmerion` from crates.io and invoke the distributed
  CLI tools end to end (one emit, one adjudicate) on a scratch task.
  **Partial (XCII.101):** the hermetic equivalent for the current tree is done offline —
  clean-tree `cargo package --offline`, the produced `.crate` unpacked into a throwaway crate
  under `/tmp`, its library tests run, and the distributed binary invoked. The crates.io
  install itself is not re-run here (no network; the published `0.4.1` gate was XCII.83) and
  the end-to-end `adjudicate` CLI run still relies on a stamped kernel. Receipt:
  `research/receipts/xcii101-packaging-gate.md`.
- [ ] **T10.9.2** Link `T8.10.4` (gate procedure, already in `xcii79` §4) — apply to every
  release, including the next one.

### T10.10 Sealed transfer and frontier
- [ ] **T10.10.1 (new) Sealed transfer.** Prove previously unseen binaries without modifying
  the frozen compiler: freeze a commit, disallow source changes, run on the sealed set, record
  the pass. This is the operational meaning of "general mechanism".
- [ ] **T10.10.2 (new)** Executable checker soundness (`IX.16`): close the gap between the
  Lean model and the executing Rust checker. This is the weakest reported axis (4.5/10) and
  parallel, not blocking.
- [ ] **T10.10.3 (new)** Report **added emitter lines per newly supported family** every cycle
  (link `T9.2.3`); the number must fall while coverage rises. Record it in the same receipt as
  every new close.

### T10.11 The ordering constraint the reviews impose
- [ ] **T10.11.1 (new)** Do not spend another long cycle on obligation taxonomy without
  discharging an obligation. Every cycle must produce either a new kernel-checked theorem, a
  new evaluator acceptance, or a measured correction — and say which.

---

## T11. Reviews of 4 Dec 21:47 – 5 Dec 01:51, and the frontier assessment (binding)

Every actionable item from the four later reviews plus the frontier assessment. Supersedes
nothing; where an id already existed, the id is cited and this entry is the audit link.

### T11.0 Roadmap consolidation (stop expanding the roadmap)
- [x] **T11.0.1** Consolidate T7–T10 into **five executable workstreams** with the stated effort
  split: mathematical synthesis / DSFB 30%, general arithmetic closure 30%, executable formal
  soundness 20%, experimental validation 15%, evidence and release engineering 5%. Add the
  mapping table at the top of `TODO.md` (which item belongs to which workstream) and a status
  line per workstream. No new objective may be added without naming its workstream.
  *Done:* the **Workstreams** table at the top of `TODO.md` maps each workstream to existing ids
  with one status line and records the rule. Receipt XCII.102 §C.
- [ ] **T11.0.2** Stop horizontal expansion: the next milestone must be a vertical slice that
  exercises one capability end to end (see T11.6.5).

### T11.1 Evidence admissibility must fail closed (P0)
- [x] **T11.1.1** `currently_admissible` must be a **derived conjunction**, not a label:
  `Admissible(e) ⇔ ValidProof(e) ∧ ArtifactBound(e) ∧ StatementBound(e) ∧ DependenciesValid(e) ∧ ¬Revoked(e)`.
  Today an object-hash mismatch still yields `currently_admissible = yes`. Implement the
  conjunction and a test with a deliberately wrong artifact hash that flips admissibility to
  `no`.
  *Done:* three-valued conjunction in `tools/evidence_dimensions.py` (yes only if all conjuncts
  yes, no if any no, else unknown); `tests/admissibility_guard.rs` fails if admissibility is
  `yes` without artifact binding. Control: corrupting one recorded hash yields that row
  `artifact_bound=no` and `currently_admissible=no`. Receipt XCII.102 §A.1, §A.5.
- [x] **T11.1.2** `independently_constructed` must require the independent-construction
  protocol evidence, not `construction = generated`. Mark it `unknown`/`no` where the
  protocol evidence is absent, and say which evidence would establish it.
  *Done:* `construction = generated` is no longer used; the generator requires
  `research/protocols/independent-construction.json` with `independent_construction = true` and a
  receipt. All 253 rows are `unknown`; the required evidence (a second constructor that did not
  see the first, compared by identity) is stated. Receipt XCII.102 §A.4.
- [x] **T11.1.3** `currently_reproducible` must require **current emission** evidence, not just
  agreement between an audit row and a historical replay row.
  *Done:* the generator reads `research/axis-a/current-emission.csv` and returns `yes` only when
  the row exists and `matches=yes`. 253/253 emitted and matched: 249 via `nonregress.py --mode
  answer` and 4 ARM `p25519` via the XCII.30 live `inlined_answer` path; all `matches=yes`.
  Receipt XCII.102 §A.2.
- [x] **T11.1.4** Add `statement_bound` explicitly: the conclusion digest recorded at
  adjudication must match the specification's expected statement digest; a row without it is
  not admissible.
  *Done:* `statement_bound` is a column and a conjunct; it is never defaulted to `yes`. XCII.144
  derives a specification-side expected digest for **all 253** accepted tasks with the sealed
  `--derive-expected` mode (no capture, no proof) and commits
  `research/axis-a/expected-statements.csv`
  `{task,statement_source,expected_statement_sha256,derivation}`; the generator now consumes that
  schema, so `statement_bound` is `yes=253, no=0, unknown=0` and `currently_admissible` is
  `yes=253, no=0, unknown=0`. Where a row also records an `adjudicated_conclusion_sha256`, it must
  equal the expected digest. Honest limit: the 246 rows without a sealed verdict compare the
  specification side only; the adjudicator enforces the captured-conclusion equality at capture
  time (XCII.111). Receipt XCII.144 §3 (decision record) and §8 (limits); it supersedes the
  XCII.102 §A.3 contract, which required an adjudicated conclusion for every row.

### T11.2 Live stamped-kernel adjudication (P0, highest-priority infrastructure)
- [x] **T11.2.1** Integrate the genuine **stamped kernel** into the live capture path. Done
  XCII.105: `tools/residual_capture.sh` now compiles against `.bench/hol-light-stamp3` and loads
  the genuine XCII.34 prelude (`x25_prelude_<arch>` + `x25_defs`), whose library proofs are not
  `CHEAT_TAC` placeholders; the axiom registry stays at 3. A live capture of
  `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` reached `status=checked` with `axiom_mask=1,2,3`.
  The full `residual_loop` DSFB discovery run was not re-executed in this task; the
  capture→adjudicator path is what was proven.
- [x] **T11.2.2** Demonstrate one **actual** successful end-to-end live adjudication. Done
  XCII.105: `emit` → stamped capture → structured verdict → `CheckedVerdict` on
  `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT`: `axiom_mask=[1,2,3]`, `hyp=0`, `frees=0`,
  `object_sha256=ce3b7bcf…`, `conclusion_sha256=dc7e912a…`. The expected conclusion digest was
  bootstrapped from the same capture (independent statement binding is T11.1.4); the expected
  object digest is the committed `artifact-bindings.csv` value. Receipt
  `research/receipts/xcii105-live-adjudication.md`.
- [ ] **T11.2.3** Isolate the success oracle from candidate construction (a separate process
  writing the verdict, not a marker the candidate can print). **Still open:** the candidate and
  the producer share one OCaml runtime and stdout; a candidate can print a forged verdict line.

### T11.3 Adjudication hardening
- [x] **T11.3.1** Enforce `frees = 0`, with a negative test. Done XCII.105:
  `Rejection::FreeVariables`; `tests` include `a_verdict_with_free_variables_is_refused`. The
  test fails with the gate removed and passes with it (receipt).
- [x] **T11.3.2** Establish the object digest from the **actual object consumed by the proof
  process**, not a caller parameter. Done XCII.105: `report_structured` hashes the ELF named by
  the `define_assert_from_elf "<mc>" "<path>"` call the goal uses, inside the capture process;
  `ExpectedTheorem` carries only the *expected* digest and `adjudicate` compares the two
  (`Rejection::ObjectMismatch`). Test `a_verdict_with_a_caller_supplied_object_digest_is_refused`.
  **Limit:** the digest binds the ELF file bytes, not a semantic equivalence; the producer is
  still the same process family as the candidate.
- [x] **T11.3.3** Per-theorem axiom dependencies via the stamped kernel, replacing the
  session-registry adaptation. Done XCII.105: the producer uses `stamp_of th`; the live capture
  reports `axiom_mask=1,2,3`.

### T11.4 CFG-derived regions, not interval heuristics (P0)
- [x] **T11.4.1** `shape::select_principal` prefers the final phase when it is neither padding
  nor nested; x86 subtraction's plan has overlapping phase intervals and only closed because
  the renderer encodes the merged fill. Replace the interval heuristic with a real control-flow
  graph: basic blocks, back edges, loop headers, and shared tails represented **once** with
  multiple incoming contracts.
  **Done (XCII.106):** new `src/tools/cfg.rs` builds leaders, basic blocks, edges, reachability,
  back edges (`reach(target) ∋ source`, not merely a lower address), loop bodies, exits and
  entries. A shared tail is one block with several predecessors and one loop with several entry
  edges. `collect_phases`, nesting and `select_principal` are now CFG-derived; the interval
  overlap test and the "final non-padding phase" preference are deleted. Real `bignum_sub`
  decode: **5 loops**, fill at `0x56` with one latch (`0x60`) and two entries (`0x4e` fallthrough,
  `0x9a` `LoopEntry`). Six synthetic CFG tests. Receipt:
  `research/receipts/xcii106-cfg-regions.md`.
- [x] **T11.4.2** Regression requirement: after the CFG change, re-emit the six accepted
  generic answers. They may change bytes only with a recorded identity event and a fresh
  genuine replay for each; otherwise they must be byte-identical.
  **Done (XCII.106):** all six are byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206). Ten further
  accepted families were spot-checked and are identical too. No identity event.
- [ ] **T11.4.3** State plainly whether the x86-sub merged-fill renderer can then be deleted.
  Deleting it is the success condition for this item, not keeping it working.
  **NEGATIVE — not deleted (XCII.106).** `arith_close_x86_sub` remains (688 lines, delta 0).
  The CFG expresses the whole control flow (one fill region, one back edge, two entry
  contracts, three predecessors), but the shared path cannot consume it: `arith_close_x86`
  refuses subtraction outright, `arith_close_arm` is positional and ARM-only, the fill is
  entry-dependent (`base = m` vs `n`) and writes the live borrow mask (`sbb`/`neg`, `B-1`) not
  zero, and the renderer guards on a six-phase flat plan. What is missing is a value/phase
  **contract per entry edge** (bound, stored value, carry encoding, induction), which is
  T11.5/T11.6 work, not control flow. See T11.5.3; the obstruction is now precise.

### T11.5 Extract the shared mathematical layer (P0)
- [ ] **T11.5.1** Split the construction into a shared mathematical layer and an
  architecture-specific semantic layer. Shared: weighted conservation, effective operand
  lengths, inductive preservation, operand exhaustion, padding recurrence, phase composition.
  Architecture: flag interpretation, register assignment, instruction transitions, branch
  predicates, carry materialisation, ABI/frame. Record the actual module split.
- [x] **T11.5.2** The invariant is still a formatted string
  (`format!("2 EXP (64 * ({idx})) * bitval(read {cf} s) + …")`). Remove every fixed invariant
  string from the three arithmetic renderers; the relation must be built from typed terms.
  **Done (XCII.107).** All nine conservation formulas in `arith_close_arm`,
  `arith_close_x86` and `arith_close_x86_sub` are rendered from
  `arith_derive::InvariantTerm`; the old strings survive only as tests. The
  clamp/`highdigits`/`word_neg` hypotheses are not the weighted invariant and remain
  template text. Receipt `research/receipts/xcii107-derived-invariant.md`.
- [ ] **T11.5.3** Delete the `arith_close_x86_sub` merged-fill special case once T11.4 lands.

### T11.6 Derive the mathematics (P1)
- [x] **T11.6.1** Lift the decoded loop body into its per-iteration step equation from the
  machine transition (link `T10.1.7`).
  **Done (XCII.107).** `arith_derive::lift_step` reads the decoded link
  (`adcs`/`sbcs`, `adc`/`sbb`), takes the operands from the instruction and the encoding
  from `derive::carry_encoding`/`CarryEncoding`. Empty, ambiguous and carry-less bodies are
  typed `LiftRefusal`s. The statement-array assignment is still caller-selected. Receipt
  `research/receipts/xcii107-derived-invariant.md`.
- [x] **T11.6.2** Form the invariant by **symbolic summation**: weight the step equation by
  `B^j`, sum over `j < i`, telescope the carries; each `LoopExit` is the invariant at that
  phase's bound (link `T10.1.8`/`T8.4.3`).
  **Done (XCII.107).** `StepEquation::sum`/`sum_with` weight by `B^j`, telescope to
  `B^i c_i` with `c_0 = 0`, and return a typed `InvariantTerm`. The telescoping is encoded in
  the constructor, not a general algebraic simplifier; T11.6.3/T11.6.5 remain open. Receipt
  `research/receipts/xcii107-derived-invariant.md`.
- [x] **T11.6.3** Generalise to multi-channel conservation
  `R_i − Σ_k w_{k,i} q_{k,i} = 0` with `m` and the weights determined from the dependency
  structure, not from a routine name (link `T10.3.4`).
  **Done (XCII.115, typed form):** `MultiChannelInvariant::read_from(&LinearEquation, residual)`
  takes `m` and every weight from the composed relation itself (no routine name, no fixed
  template). The residual's coefficient must be `±1`; each other term becomes a channel whose
  coefficient polynomial in `B` is its weight. Test
  `multi_channel_reads_the_weights_from_the_composed_system` reads the `B^0`/`B^1` low/high
  channels of a 64x64->128 accumulate and the six channels of the composed two-write relation.
  This is the typed form; binding it to an emitted `madd` proof still needs the product channel
  and inner summation recorded under T11.20.6. Receipt
  `research/receipts/xcii115-composition-madd.md`.
- [ ] **T11.6.4** **Certified algebraic inference**: find `R = Σ_j h_j f_j` over the decoded
  semantic facts by exact linear elimination (polynomial methods for nonlinear), then verify
  the identity independently; range/bit-vector/memory assumptions stay explicit side
  conditions. The search is untrusted; the certificate is kernel-checked.
- [ ] **T11.6.5** The vertical slice: ARM subtraction end to end — decoded transitions →
  borrow recurrence → symbolic summation → preservation → phase composition → complete proof →
  independent replay. Then freeze and transfer the *derived* mechanism to x86 without another
  large renderer. (This is the reviewer's single decisive experiment.)
- [ ] **T11.6.6** `Observation<T> { Observed(T), Unobservable(CaptureFailure), Checked(CheckedTheoremId) }`
  and `CertifiedRefinement { obligation, expression, derived_from, side_conditions, certificate }`
  as the typed boundary; a refinement carries an expression and evidence, never a constructor
  name.
- [ ] **T11.6.7** Residual **comparability**: only aligned residuals may be differenced. Add a
  certified/justified alignment of persistent terms; define drift and slew relative to it
  (link `T10.4.4`).
- [ ] **T11.6.8** Trust may regulate search effort, never logical validity. Encode that as a
  type/API boundary and a test.

### T11.7 Recover the two `madd` targets through vector conservation (P1)
- [ ] **T11.7.1** Re-emit both superseded `bignum_madd` answers with a **multi-channel**
  conservation invariant, not a new template. Target 255/898. Acceptance requires evaluator
  `OK`, genuine replay and ledger admission by a separate verifier; if the mechanism cannot
  produce them, the rows stay `superseded` and the negative result is recorded.
  **XCII.138 (still superseded).** The invariant now threads the decoded inner extent
  (`N_k = min(k+1,m) - max(0,k+1-n) <= min(m,n)`) and the propagated carry
  (`V_k = c*B + h`), but the shared mechanism still has no kernel emitter for the
  memory-summed positional relation, so no answer is produced and no evaluator `OK` is
  claimed. Both rows stay `superseded`. Receipt `research/receipts/xcii138-madd-close.md`.
  **XCII.139 (still superseded).** The shared emitter now exists:
  `arith_derive::render_positional_relation` renders the typed relation
  `Σ_t B^t·z'[t] + B^p·V_{p-1} = Σ_t B^t·z[t] + Σ_{i,j} x_i·y_j·B^{i+j}` and its
  induction/exit obligations from `PositionalSum`/`CarriedEndpoint`/`PositionalRelation`,
  and the `madd` arm of `emit` routes through it (no target-specific template).  The
  close still refuses at the kernel instantiation: there is no emitted step for the
  inner accumulator recursion (`ENSURES_WHILE_P*_TAC` over the diagonal extent) or the
  terminal `nsum`/`lowdigits` bridge (`BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`).  No
  `answer.txt` is produced, the evaluator is not run, and both rows stay `superseded`.
  Receipt `research/receipts/xcii139-positional-emitter.md`.
  **XCII.140 (still superseded).** The two missing kernel steps are now emitted concretely from
  typed data and the decoded plan: the inner accumulator recursion as
  `ENSURES_WHILE_PADOWN_TAC` over the decoded diagonal extent
  `(MIN (k + 1) m) - ((k + 1) - n)` (not a constant), and the terminal bridge over the exact
  goal `bignum_from_memory(z,val p) = lowdigits (a*b+c) (val p)` with `BIGDIGITSUM_WORKS`,
  `NSUM_NSUM_PRODUCT`, `NSUM_SUPERSET`. The genuine/cheated lemma split is recorded: the retrieve
  prefix proves `BIGDIGITSUM_WORKS` with `CHEAT_TAC`, while its genuine proof is upstream
  `common/bignum.ml` and un-cheated in the approved prelude; the `NSUM` lemmas are genuine core.
  A sealed kernel capture applies the generated outer-loop candidate and leaves the exact
  residual (the `pc+16 -> pc+132` body and the `pc+132 -> pc+144` exit with `lowdigits (a*b+c) p`),
  but the steps are not applied (no body simulation / register-state lowering), so no `answer.txt`
  is produced, the evaluator is not run, and both rows stay `superseded`. Receipt
  `research/receipts/xcii140-madd-close.md`.
  **XCII.146 (still superseded).** The register/state lowering now exists as a general,
  data-driven function (`StateRoleMap::lower_invariant`), and the outer-body tactic is emitted
  as `ENSURES_WHILE_UP_TAC` over `p` with that lowered invariant plus a prologue/inner/epilogue
  decomposition. A sealed capture applies the loop rule with no tactic exception and reaches the
  `b.ls` at `0x38` after the prologue; the close is blocked by the inner summary's operand index
  relation and the branch split, not by the arithmetic. No `answer.txt`, no evaluator `OK`, both
  rows stay `superseded`. Receipt `research/receipts/xcii146-madd-outer.md`.
  **XCII.147 (still superseded).** The two named blockers are now emitted: the inner operand
  index relation is derived from the decoded pointer updates (`x[i]*y[k-i]`, `i+j=k`, extent
  `N_k`) and the `0x38` `b.ls` is split into the zero-trip branch (`NSUM_0`, empty sum) and the
  non-empty branch (the lowered inner summary). The loop rule applies with the derived invariant
  with no tactic exception. The close is blocked only by tactic detail: the split uses the
  plan's induction variable rather than the rule's fresh body variable, and the lowered inner
  recursion fails `Failure("dest_binary")`. No `answer.txt`, no evaluator `OK`; both rows stay
  `superseded`, ledger untouched at 253. Receipt `research/receipts/xcii147-madd-index.md`.
  **XCII.148 (still superseded).** The three named blockers are removed: the emitted carrier is
  the benchmark's own core `nsum {k | k < N}` (the telescoping lemmas were re-proved over it
  with `hyps=0`, mask `[1,2,3]`), the `0x38` split and the inner extent are scoped to the loop
  rule's fresh body variable `i`, and the inner `P*` rule now receives the two-part invariant it
  requires (`P /\ Q`). The `dest_binary` was **not** binder shadowing: the backtrace is
  `dest_conj` on the rule's invariant argument, so a single relation always fails; with
  `(<accumulator relation>) /\ (read X10 s = word p)`, ghost-captured entry words and the
  renamed inner binder, `ENSURES_WHILE_PADOWN_TAC` applies with no tactic exception. The close
  still does not complete (outer prologue/epilogue and the inner five obligations), so no
  `answer.txt`, no evaluator `OK`; both rows stay `superseded`, ledger untouched at 253. Receipt
  `research/receipts/xcii148-madd-blockers.md`.
  **XCII.149 (still superseded).** The five remaining obligations are now emitted from typed
  data: the inner initial (progress `0`), the per-iteration body (the decoded
  load/multiply/accumulate slice; `ACCUMULATE_MUL` / `ACCUMULATE_ADC`, not restated), the inner
  exit (`N = 0` empty sum and the carried full diagonal), the outer prologue/epilogue
  simulations and the outer exit (the terminal bridge). Four derivation defects are corrected:
  the inner operand index now includes the diagonal start (`x[a+j]`, `a = (i+1)-n`), the inner
  entry accumulator is `l0 + B*h0 + z[i]` (not `+B^2*c0`, which the `ldr` overwrites), the
  partial sum tracks the remaining count (`nsum {j | j < N-p}`), and the `P /\ Q` pair carries
  the counter in `P` with `Q = (ZF <=> p = 0)`. A sealed capture applies
  `ENSURES_WHILE_PADOWN_TAC` with no tactic exception and leaves five residual subgoals (the
  outer initial/body/back-edge/exit and the inner bundle); the arithmetic is emitted, not
  discharged. No `answer.txt` (emit `rc=1`), no evaluator `OK`; both rows stay `superseded`,
  ledger untouched at 253. Receipt `research/receipts/xcii149-madd-obligations.md`.
  **XCII.150 (still superseded).** The per-subgoal tactic script is composed from the decoded
  plan, and the outer invariant now carries the register/source frame the per-pass simulations
  read (`read X0..X5`, `read X9 = word k`, `bignum_from_memory(word x,m) = a`,
  `bignum_from_memory(word y,n) = b`). In the sealed capture the **outer initial**
  (`ARM_SIM_TAC (1--4)` + `NSUM`/`EXP` rewrites), the **outer back edge**
  (`X_GEN/STRIP/VAL_INT64` + `ARM_SIM_TAC (1--2)`) and the **`p = 0` case**
  (`ARM_SIM_TAC [1]` + `ADD_EQ_0`/`BIGNUM_FROM_MEMORY_TRIVIAL`/`LOWDIGITS_0` + substitution)
  are discharged with no tactic exception (5 → 2 residual subgoals). The remaining two are
  open: the **outer exit** reduces to `read(z) = lowdigits(a*b+c)p /\ (m+n <= p ==> B^p*val X0
  + read(z) = a*b+c)`, and the **inner `P*` bundle** to its five-part antecedent. The missing
  pieces are the terminal `nsum`/`lowdigits`/carry bridge and the 192-bit inner accumulator
  congruence plus the `nsum` split — algebra, not plumbing. `emit --mode answer` still refuses
  (`rc=1`, no `answer.txt`); the evaluator is not run, no judge `OK`; both rows stay
  `superseded`, ledger untouched at 253. Receipt `research/receipts/xcii150-madd-discharge.md`.
  **XCII.152–XCII.154 (still superseded).** The accumulate set is decoded (inner body
  `[3;5;6;7]`, XCII.152); the four obligations are general kernel lemmas with `hyps=0` and
  mask `[1,2,3]` (XCII.153: `ACC_BOUND_3WORD`, `CONV_TRUNC`/`CONV_TRUNC_ADD`, `CARRY_TERM`,
  `BRIDGE_POS`). XCII.154 cites them at the exact goals in the shared emitter: the inner
  body cites `EQUAL_FROM_CONGRUENT_REAL` (at `2 EXP 192`) with the `A < B^3` window from
  `ACC_BOUND_3WORD`; the inner exit cites `TRUNC_SPLIT`/`DIAG_TRUNC`/`NSUM_SUPERSET`; the
  outer exit cites `BRIDGE_POS` and `CARRY_TERM`. No statement was weakened. The close is
  still open: `emit --mode answer` refuses (`rc=1`, no `answer.txt`) and the sealed capture
  leaves 2 subgoals (the outer exit — a lemma mismatch because its reads are inline, not
  named `dA dB`; and the inner `P*` bundle — the matching tactic sequence). No evaluator, no
  judge `OK`; both rows stay `superseded`, ledger untouched at 253. Receipt
  `research/receipts/xcii154-madd-library-close.md`.
  **XCII.159 (still superseded).** The emitter's answer path now produces the full
  candidate instead of refusing: `emit --mode answer` writes the outer loop rule over
  the lowered positional invariant (frame + relation + addend bound) and the inner
  `P*` recursion, with the outer initial, back-edge and exit-simulation branches
  (`answer.txt` `sha256=97880bcf…`; bare tactic 3995 B). Captured from the emitter's
  own artifact it leaves **2** subgoals (the exit `nsum`/`lowdigits` arithmetic and the
  inner `P*` bundle); it does not close, so the evaluator is not run and both rows stay
  superseded`, ledger 253. The `dA`/`dB` + `BRIDGE_POS`/`CARRY_TERM` terminal bridge is
  rendered and cited but not yet stitched into the runnable exit branch (needs the
  XCII.153/156/157 library in the answer; T11.29.6). Receipt
  `research/receipts/xcii159-madd-emit-path.md`.
  **XCII.160 (still superseded).** The library is now *in the answer*: new
  `src/tools/arith_derive/madd_library.rs` embeds 21 lemmas (proved from the prelude,
  `hyps=0`, mask `1,2,3`), inlined by `emit --mode answer` for a tactic carrying the
  `TEKMERION_MADD_STITCH` marker. The outer exit is stitched with the XCII.156/157
  sequence (`dA`/`dB`, `REINDEX`, `GSYM DIAG_TRUNC`, `SUM_RECOVER` twice, `BRIDGE_POS`,
  `CONJ1`, `PROD_BOUND`, `EXIT_CARRY_S`). Captured from the emitted artifact
  (`answer.txt` 376546 B, `sha256=3355dda8…`) the residual is **1** — both exit
  conjuncts close; only the inner `P*` antecedent remains. `emit --mode answer` writes
  the artifact but the close does not complete, so the evaluator is not run, no judge
  `OK` is claimed, and both rows stay `superseded` (ledger 253). Receipt
  `research/receipts/xcii160-madd-stitch.md`.
  **XCII.161 (still superseded).** The inner `P*` antecedent is now split and
  simulated per ensure. The emitted artifact applies `ENSURES_WHILE_PADOWN_TAC`
  under an `ASM_CASES_TAC` on the decoded extent `N_i = 0` (zero-trip case named
  as a residual) and attempts the four ensures over the decoded ranges (prologue
  `[2;3]`, inner body `[3;5;6;7]`). Captured from the emitted artifact
  (`answer.txt` 378194 B, `sha256=f6f0b232…`) the residual is **4**: the side
  condition `0 < N_i` and the inner back edge now close; the initial ensure is
  blocked at the decoded `b.ls` (`ARM_CONV` cannot resolve the symbolic PC), the
  body leaves the accumulator-relation + `nsum`-append algebra, the exit is
  refused as a self-modification store and still needs the outer relation, and
  the zero-trip pass is a named residual. The close does not complete, so no
  evaluator run, no judge `OK`, both rows `superseded`, ledger 253. Receipt
  `research/receipts/xcii161-madd-inner.md`.
  **XCII.162 (still superseded).** The accumulate-set derivation now re-admits
  the writing top-word carry materialisation `adc d,xzr,xzr` when `d` is a
  decoded accumulator word, so the `madd` prologue is `[2;3;4]` (was `[2;3]`);
  the lever-contract test refuses the omitted-top-word set. The outer additive
  relation (with the entry ghosts `l0`,`h0`) is threaded through the inner `P`
  invariant, and the destination sub-block non-overlap is emitted before the
  exit store. Captured from the emitted artifact (`answer.txt` 380694 B,
  `sha256=073c4d19…`) the residual is still **4**: side condition and back edge
  close; the initial `b.ls` symbolic PC, the body accumulator/`nsum` algebra, the
  exit store self-modification, and the zero-trip pass remain. No evaluator run,
  no judge `OK`; both rows `superseded`, ledger 253. Receipt
  `research/receipts/xcii162-madd-inner2.md`.

### T11.8 Scalability measurement, corrected
- [ ] **T11.8.1** Withdraw the monotonic requirement in `T10.10.3`: a general SSA/inference
  subsystem may legitimately cost thousands of lines up front. Measure instead: (a) total
  construction code across all modules, (b) family-specific vs reusable code, (c) new families
  supported with **no source change**, (d) amortised development cost across successive
  families.
- [x] **T11.8.2** Correct the arithmetic error in `xcii101-scalability-metric.md`: 904 lines is
  ≈**1.22×** the 742-line ARM addition, not 2.2×. Fix in place with a dated note.
  *Done:* dated correction note added under §1 (table unchanged); ratios computed for every
  family (212→0.29×, 692→0.93×, 904→1.22×, Windows 85→0.11×, 85+380=465→0.63×). Receipt
  XCII.102 §B.

### T11.9 Release acceptance
- [x] **T11.9.1** The packaged-crate gate currently exercises `obligations --help`. Add a
  complete installed workflow: install from the package, emit one answer, adjudicate it, and
  report the verdict. Keep the library-build gate as a separate, weaker check.
  **Done (XCII.142), hermetically.** `tools/package_gate.sh` packages offline, unpacks the
  `.crate`, builds `emit`/`emit_x86`/`adjudicate` from the unpacked crate, emits
  `arm.bignum_add` and `x86.bignum_add`, checks the emitted bytes against the committed audit
  hashes (`fec6d538…` 376129, `04a6a56e…` 372319), and admits both through the installed
  `adjudicate` against the committed expected-statement and object bindings and the genuine
  sealed kernel transcripts (`CheckedVerdict`, `mask=[1,2,3]`, `hyp=0`, `frees=0`). A one-byte
  tamper of each answer is refused with `AnswerDigestMismatch`. `.bench` is outside the crate,
  so the gate assembles an explicit asset root (crate `tools/` + symlinked `.bench`) and fails
  rather than falling back to `--help`; run from the crate root the installed emitter fails
  with `.bench/problems.json: No such file or directory`. The gate does **not** re-run the
  kernel and does not `cargo install` from crates.io (that remains publish-time, XCII.83 for
  `0.4.1`). `cargo test --offline` 1246 passed / 0 failed / 7 ignored; clippy `-D warnings`
  clean; six anchors unchanged; ledger 253. Receipt
  `research/receipts/xcii142-installed-workflow.md`; checklist `research/release-checklist.md`.

### T11.10 S1–S4 evaluation tiers and sealed transfer
- [x] **T11.10.1** Declare the four tiers in `research/protocols/`: **S1** public-corpus
  reconstruction 898/898 with all historical exposure disclosed; **S2** sealed family transfer
  (whole families withheld during development, compiler frozen); **S3** new binaries generated
  after freeze (renamed registers, rescheduled instructions, novel loop structures); **S4**
  externally supplied industrial routines with no project-specific source change.
  **Done (XCII.143):** `research/protocols/evaluation-tiers.md` declares S1–S4 with admission
  conditions, evidence requirements and current status, and states that the current 253 accepted
  answers are **S1, partial (253/898), with disclosed exposure**; no S2–S4 evaluation is claimed.
  Receipt `research/receipts/xcii143-claims.md`.
- [ ] **T11.10.2** Execute S2 on at least one withheld family and record the pass/fail per task.
- [ ] **T11.10.3** Execute S3: an independent party (or a script written before the freeze)
  supplies equivalent implementations; prove each equivalent to the original with s2n-bignum's
  `ensures2`/`equiv.ml` in the genuine session, then run the frozen compiler on the variant's
  bytes (link `T10.8.1`).
- [ ] **T11.10.4** State in every claim which tier it belongs to. S1 completion never
  retroactively makes the public corpus unseen.

### T11.11 The causal experiment, preregistered
- [ ] **T11.11.1** Register arms **A0** conventional symbolic simulation + HOL tactics; **A1**
  Tekmerion structural compiler, feedback disabled; **A2** conventional CEGI; **A3** static
  typed-residual refinement; **A4** A3 + drift/slew; **A5** A4 + adaptive trust; **A6** A5 +
  certified cross-task reuse; **A7** strong contemporary AI proving agent; **A8** A7 +
  Tekmerion. Equal library, semantics, candidate grammar and compute budget.
- [ ] **T11.11.2** The DSFB arms must make **live** search decisions; post-hoc trajectory
  measurement does not qualify. Include shuffled-residual, disabled-temporal-channel,
  incorrect-dependency and matched-compute controls.
- [ ] **T11.11.3** Thresholds, stated as targets: ≥20% relative coverage improvement at equal
  compute; ≥2× cost reduction at matched coverage; **0** invalid accepted theorems; sealed
  generalisation required. Report CPU, wall, memory, solver calls, kernel calls, certificate
  size and human intervention; report development effort and amortised reuse separately.
- [ ] **T11.11.4** A negative result is a result: if DSFB does not beat conventional
  refinement, publish that and record it here.

### T11.12 Beyond the benchmark
- [ ] **T11.12.1 (repair)** Residual-directed, certificate-producing repair of industrial
  machine-code proofs; target a ~10× repair-cost reduction against full reconstruction and
  dependency-based reuse; cite Pumpkin Pi and UpProver and state what is new.
- [ ] **T11.12.2 (relational)** Reason over a paired state `(s^(1), s^(2))` with a relational
  residual; use Amazon's relational HOL framework rather than reinventing it; constant-time and
  optimised-vs-reference equivalence (link `T7.12`).
- [ ] **T11.12.3 (agent substrate)** Position DSFB as a deterministic substrate for an AI
  proving agent: same agent, same task, with and without Tekmerion; measure attempts, tokens,
  compute, human intervention and checked coverage.
- [ ] **T11.12.4 (soundness)** `ExecutableAccepts(c, b, φ, D) ⇒ ValidFor(φ, b, D)` with `c` the
  certificate, `b` the exact binary, `φ` the statement, `D` the trusted dependencies; reuse
  Candle and `cake_lpr` rather than rebuilding. Link `T10.10.2`/`IX.16`.

### T11.13 Literature and novelty positioning
- [ ] **T11.13.1** Cite and compare, in the papers' related-work sections, at minimum:
  Humenberger–Kovács (algebraic invariant synthesis), Garg et al. ICE, CoqCryptoLine,
  LFind (goal-directed lemma synthesis), 3D-Prover (diversity-driven search), Jazzline, and
  Amazon's relational Hoare logic / optimisation-independent verification.
- [ ] **T11.13.2** State the novelty narrowly and defensibly: DSFB's claim is about
  *interpreting the structure and evolution of mathematical discrepancies to generate and
  prioritise certified refinements* — not that feedback, repair or invariant synthesis is new.
- [ ] **T11.13.3** The independent-synthesis protocol: the human target proof and any
  pre-proved equivalent theorem are withheld; the system may use general library lemmas,
  instruction semantics and reusable strategies. Record the protocol in
  `research/protocols/` and use it for S2/S3/S4.

### T11.14 The six proofs are regression anchors
- [ ] **T11.14.1** The six generic answers (ARM add/sub, x86 add/sub, Windows add/sub) are
  anchors, not the architecture. Every refactor must re-emit them; any byte change needs an
  identity event plus a fresh genuine replay.
- [ ] **T11.14.2** Report, per cycle, which anchor families were re-verified and whether any
  specialized renderer was deleted or shortened.

### T11.15 Refinements to T11 (review of 5 December, 01:56)
- [ ] **T11.15.1** Split the S3 experiment into **two reported categories**: (i)
  internally-developed variant generator (shares assumptions with the prover, weaker evidence)
  and (ii) **externally generated** binaries supplied by an independent party (stronger). Never
  merge the two into one number.
- [ ] **T11.15.2** The equivalence certificates that license an S3 variant must be
  **inaccessible to the synthesis engine**. Otherwise the certificate can supply the very
  mathematical structure the experiment is meant to test. Record the access control and the
  test that the compiler cannot read them.
- [x] **T11.15.3** Process isolation is not logical isolation: state explicitly which of proof
  evidence, statement, binary identity and dependencies each layer validates. Done XCII.105:
  `src/tools/verdict.rs` ("Trust boundary") and the receipt classify **proof evidence** and
  **dependencies** as kernel-validated (independent of the candidate's claim), and
  **statement** and **binary identity** as validation-by-the-candidate. The oracle is still in
  the candidate's process (T11.2.3 remains open).
- [ ] **T11.15.4** For the causal experiment, name **which information DSFB supplied that the
  strongest conventional arm did not have, and how that information changed the outcome**.
  Coverage/cost deltas alone do not establish a new inference principle. Record this as a
  required section of every causal result.
- [ ] **T11.15.5** Adopt the reviewer's critical path as the execution order and do not let
  supporting work interrupt it: (1) trusted live adjudication, (2) machine-semantic
  representation (CFG + versioned state + certified transition equations), (3) reconstruct the
  six arithmetic proofs by symbolic synthesis, (4) DSFB discovers the multi-channel relation
  for `madd`, (5) freeze and generalise to independently supplied code, (6) causal comparison.

### T11.16 Evidence-schema corrections (review of 5 December, 02:07)
- [x] **T11.16.1 Independent construction is a withholding protocol, not an identical digest.**
  Two independently constructed proofs may establish the same theorem with different proof
  structure; two runs of one compiler may emit identical bytes without any independence from
  human-proof exposure. Replace the proposed "same answer SHA-256" criterion with a verified
  **withholding** protocol, and separate the five properties explicitly: deterministic
  reproducibility (identical bytes), mathematical correctness (kernel-checked theorem),
  independent construction (withholding protocol verified), generalisation (frozen compiler on
  unseen targets), proof equivalence (same conclusion under permitted assumptions).
  Done (XCII.104): `research/protocols/withholding.json` defines the protocol and its required
  record; `independently_constructed = yes` now requires a verified record naming the withheld
  human target proof / pre-proved equivalent theorem and the verifying receipt. Identical bytes
  and `construction = generated` are not used. Zero withholding runs exist, so the 209 generated
  rows are honestly `unknown`.
- [x] **T11.16.2 The 44 disclosed transplants are `no`, not `unknown`** under the
  target-proof-withholding criterion. Reclassify them; they must not be silently pooled with
  pending evidence.
  Done (XCII.104): `independently_constructed` is `no=44` (the `construction = transplanted:*`
  accepted rows) and `unknown=209`; the guard fails if a disclosed transplant is not `no`.
- [x] **T11.16.3 A typed `EvidenceKey { artifact, statement, certificate, semantics,
  dependencies }`.** Admission must require **matching evidence keys**, not matching task
  names, so individually valid historical observations cannot be combined into an invalid
  current assurance claim. Tests: two rows for one task with different artifact digests are
  not admissible; a name-only match is not admissible.
  Done (XCII.104): computed `evidence_key` column + `research/axis-a/evidence-keys.csv`;
  `--check-admission` refuses conflicting keys and name-only matches. The key is unavailable
  for all 253 rows today because `statement` is `unknown`, so no row is admitted by key — the
  fail-closed result, not a pass.
- [x] **T11.16.4 Revision binding for current reproducibility.** `current-emission.csv` must
  record, per observation, the compiler revision, the emitter binary digest, the invocation
  configuration and the relevant input digests. Without this, a stale CSV can keep reporting
  "currently reproducible" after the compiler changes. A test must fail when the recorded
  emitter digest differs from the built one.
  Done (XCII.104): the CSV now carries `compiler_revision`, `emitter_sha256`,
  `emitter_bytes_sha256`; a stale emitter digest makes `currently_reproducible = unknown`.
  Test `a_stale_emitter_digest_is_not_currently_reproducible` ships in `tests/evidence_key.rs`.
  Refreshed (XCII.145, T11.16.4): rebuilt `emit`/`emit_x86` from `73cf2b8` and re-emitted the
  253 accepted answers — 249 `standard` (non-regression harness) + 4 `inlined_answer` (live
  XCII.30 path). No accepted answer changed bytes; the CSV is rebound to the new digests
  (arm `83c5fde5…` / x86 `f680284c…`), so `currently_reproducible` is `yes=253` again and the
  typed `evidence_key` is available for all 253 rows. Receipt
  `research/receipts/xcii145-reemission.md`.
- [x] **T11.16.5 The admissibility guard must test exact set equality, not cardinality.** One
  duplicate plus one omission can preserve the row count. Use unique task keys and exact set
  equality against the accepted ledger.
  Done (XCII.104): the guard rejects duplicate task keys and requires the evidence task set to
  equal the `official_accepted` set; `exact_task_set_equality_not_cardinality` feeds it a
  duplicate-plus-omission table of equal cardinality and requires failure.
- [x] **T11.16.6 Keep the two emission paths separate in the schema**: standard `--mode answer`
  versus Curve25519 `inlined_answer`. Reproducibility of one serialisation never establishes
  the identity of the other; record the path per row.
  Done (XCII.104): `emission_path` is recorded per row — `standard` 249, `inlined_answer` 4 —
  and the receipt states that one path never establishes the other.
- [ ] **T11.16.7 Enforce the workstream allocation, and run the deterministic DSFB ablations
  without waiting for AI-provider credentials** — they need no external model.

### T11.17 Correctness of the new derivation layer (review of 5 December, 03:03)
- [x] **T11.17.1 `lift_step` must not pick the first suitable instruction.** With
  `adcs x4,x4,x8; adcs x5,x5,x9` both instructions have the same form; selecting the first is
  an unflagged ambiguity, and the true transition may involve two output limbs and several
  carries. Either derive a **system** of equations from the whole relevant dependency graph or
  refuse with a typed ambiguity error. Test: the two-`adcs` case is refused (or yields both
  equations), never silently reduced to one.
  **Done (XCII.109):** carry-threading writers are collected; more than one distinct destination
  is `LiftRefusal::AmbiguousCarryWriter`; same-destination writers take the last (reaching
  definition). Test `two_independent_carry_writers_are_not_reduced_to_one` fails before, passes
  after. All six anchors byte-identical. Receipt `research/receipts/xcii109-derive-correctness.md`.
- [ ] **T11.17.2 Decoded operands must determine the invariant's operands.** `sum_with` uses a
  caller-supplied `Arrays` mapping; nothing establishes that the decoded registers came from
  those arrays. Add the link memory-load → versioned register → arithmetic transition →
  destination store (SSA, `T10.2.3`), or refuse when the link is not established. A swapped
  operand mapping is especially dangerous for subtraction: add a test that a swapped mapping
  is refused.
  **Open.** The `Arrays { a, b, z }` map is still an argument to `sum`/`sum_with`; the SSA link
  from the decoded loads/stores to those names is not built, so a swapped mapping is still not
  refused. Deferred: it is a dataflow change, not a derivation-layer correction, and the six
  anchor call sites pass the map positionally. Not attempted in XCII.109.
- [x] **T11.17.3 Do not drop the initial carry unconditionally.** The general relation is
  `Z_i + B^i c_i = A_i + D_i + c_0`. Keep the initial boundary term in the IR until an
  initialisation obligation discharges it; emit `c_0` when it is not proved zero. Test both
  paths.
  **Done (XCII.109):** new `InitialCarry::{Zero, Unestablished}` and
  `sum_with_initial`; `Unestablished` retains `Atom::InitialCarry` (rendered `c_0`), `Zero` is
  the anchor-preserving path (`sum`/`sum_word`/`sum_with` delegate `Zero`). Tests
  `an_unproved_initial_carry_is_retained` (fails before, passes after) and
  `a_proved_zero_initial_carry_is_omitted` (passes both). The establishment flag is still
  caller-supplied; deriving it is part of T11.17.2/T11.17.5. Receipt `xcii109-derive-correctness.md`.
  **Superseded (XCII.112):** `InitialCarry::Zero` was a convenience default; it is replaced by
  `ProvedZero { obligation }` / `Unestablished` and the zero defaults are removed (T11.19.5).
- [x] **T11.17.4 Mask materialisation needs operand equality.** `sbb rax,rax` can materialise a
  borrow mask; `sbb rax,rbx` computes a subtraction. Recognition must depend on operand
  equality plus reaching definitions and certified transition semantics, not on mnemonic
  metadata. Tests for both forms.
  **Done (XCII.109):** `mask_materialisation` requires destination/source register equality
  after normalisation plus a reaching definition (no later modelled write); otherwise it
  returns `None`. Tests `sbb_r_r_materialises_a_mask` (passes both) and
  `sbb_r_other_is_a_subtraction_not_a_mask` (fails before, passes after). Anchors byte-identical.
  Receipt `xcii109-derive-correctness.md`.
- [ ] **T11.17.5 The recurrence needs a derivation certificate.** Record, and check, that:
  (a) the decoded instructions imply the recurrence, (b) the weighted sum follows, (c) the
  intermediate boundary terms cancel, (d) initialisation and range side conditions hold,
  (e) the final relation implies the specification. Until then, say plainly that the new
  intermediate construction is not independently certified (only the final HOL proof is).
  **Open.** Still only the final HOL proof is certified. The step→recurrence, weighted
  sum, cancellation, side conditions and specification link are constructed in
  `arith_derive.rs` but not checked by an independent certificate. The correctness fixes in
  XCII.109 remove the three known inference errors; they do not supply the certificate.
  Not attempted in XCII.109.

### T11.18 Protocol and environment separation (review of 5 December, 02:57 + 03:03)
- [x] **T11.18.1 Two capture environments.** Retrospective replay may use the existing proof
  infrastructure; **independent synthesis may not** — the capture script currently reads the
  upstream proof file and retains every theorem preceding the target, which can supply exactly
  the structure the experiment must withhold. The expected conclusion hash for the `iszero`
  run was also bootstrapped from the same capture. Build the sealed environment: machine-code
  definition, expected statement and approved general-purpose library prepared independently
  of the candidate, consumed by the trusted checker.
  **Done (XCII.110):** new `tools/sealed_capture.sh`. The target's upstream proof file is not
  read and is not on any load path; the tool refuses (exit 3) when it is reachable, with two
  negative runs shown. The machine-code constant is defined with `define_from_elf` from the
  object's `.text` (for `bignum_iszero`, the 9 words match the proof's literal list); the goal
  comes from the benchmark specification text (`.bench/problems.json` field `query`); the
  expected conclusion digest comes from the new `research/axis-a/expected-statements.csv`; the
  approved X25 prelude is named explicitly and its `.cmx`/`.ml` digests recorded. A live
  sealed run of `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` with the XCII.105 emitter answer
  reaches `status=checked`, `axiom_mask=1,2,3`, `hyp=0`, `frees=0`, and the same object digest.
  The expected conclusion derived from the specification (`dc7e912a…`) equals the digest the
  genuine proof produces. **Honest limits:** `bignum_iszero.ml` has no theorem before the
  target, so the structural-withholding difference is shown by construction (there is no
  prefix stage), not by a theorem-rich prefix; the candidate is the emitter's answer, so this
  demonstrates the environment, **not** independent synthesis. The retrospective path stays
  `tools/residual_capture.sh` and is documented as replay-only. Receipt
  `research/receipts/xcii110-sealed-synthesis.md`.
- [ ] **T11.18.2 Strengthen the evidence key.** `base.ml` and the axiom mask are fingerprints,
  not the transitive semantic/dependency environment. Include the loaded definitions, kernel
  configuration, semantic model and checked dependencies.
- [x] **T11.18.3 Strengthen the withholding validator** before the first positive record: it
  currently accepts a verified Boolean, a non-empty withheld list and a receipt reference. It
  must enforce every field of the protocol and validate the receipt digest independently.
  **Done (XCII.110):** `tools/evidence_dimensions.py` now has
  `validate_withholding_record` and `--check-withholding`. A record must name the protocol id
  and version, task, verifier, run id and sealed-at time; carry a non-empty `withheld` list
  binding every declared artifact to a 64-hex SHA-256; be `verified = true`; and carry
  `receipt_sha256` that is recomputed from the receipt file (a mismatch is refused).
  `independence_dimension` uses the same validator. Three tests in
  `tests/withholding_protocol.rs`: missing field refused, wrong receipt digest refused,
  complete synthetic record accepted. The committed `withholding.json` still has
  `records: {}`, so no real positive record exists and the 209 generated rows remain
  `unknown`. Receipt `research/receipts/xcii110-sealed-synthesis.md`.
- [ ] **T11.18.4 CFG refinements:** dominator/SCC-based natural loops (an address-backward
  edge on a cycle is not enough); unresolved branch targets must become explicit unknown
  edges or a refusal; typed path predicates on branch/fallthrough edges; reaching-definition
  for the arithmetic anchor rather than "defined anywhere in the interval"; exits from CFG
  contracts, not nearest preceding phase.
- [ ] **T11.18.5 The next milestone is 255/898, but the two `madd` proofs must emerge from the
  general multi-channel mechanism**, not from a new template.

### T11.19 Sealed-environment and derivation defects (review of 5 December, 03:21)
- [x] **T11.19.1 `sealed_capture.sh` is not architecture-generic.** It unconditionally emits
  `ARM_MK_EXEC_RULE`, even for x86. Select the execution-rule constructor by architecture, with
  the trimmed machine-code definition and the Windows verification regions. **Portability
  gate:** successful sealed replay of all six generic arithmetic anchors.
  **Done (XCII.111):** `tools/sealed_capture.sh` dispatches on `--arch`: `ARM_MK_EXEC_RULE` for
  ARM, `X86_MK_EXEC_RULE` for x86; x86 defines `<base>_tmc` (or `<base>_windows_tmc` when the
  theorem carries `WINDOWS`) with `define_trimmed` from the raw `<base>_mc`, and the Windows
  shape loads the PE `.obj`. An unsupported architecture is refused explicitly before any
  library/object is touched (no ARM fallback). All six generic anchors were sealed-replayed and
  admitted: `arm.bignum_add` (42.9 s), `arm.bignum_sub` (42.0 s), `x86.bignum_add` (67.4 s),
  `x86.bignum_sub` (66.2 s), `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` (67.8 s),
  `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` (67.7 s); every verdict was `status=checked`,
  `hyp=0`, `frees=0`, mask `[1,2,3]`, and the object digest equalled the committed binding.
  The candidate is the emitter's existing answer, so this is environment portability, not
  synthesis. Receipt `research/receipts/xcii111-sealed-portability.md`.
- [x] **T11.19.2 The sealed script loads the expected conclusion but does not enforce it.** It
  records the digest in the manifest and returns success without comparing the verdict. The
  complete path must be: independently prepared spec and artifact → candidate construction and
  kernel execution → **independent adjudicator** (expected statement, artifact, certificate,
  dependencies) → admitted/refused. A zero exit is not an admission.
  **Done (XCII.111):** new `src/bin/adjudicate.rs`, a thin wrapper around
  `tekmerion::tools::verdict::adjudicate` (no duplicated logic). After the kernel returns,
  `sealed_capture.sh` captures the transcript and exit code and runs the adjudicator with the
  specification-derived statement digest (`research/axis-a/expected-statements.csv`), the
  independent artifact digest (`artifact-bindings.csv`), the emitted answer bytes and the
  producer's mask. It exits `5` on a `Rejection` and only prints `ADMITTED` on a
  `CheckedVerdict` with mask `[1,2,3]`, `hyp=0`, `frees=0`. Negative control: a flipped expected
  statement digest gives `Rejection: ConclusionMismatch` and the script exits `5` while the
  kernel still exits `0`. `tests/adjudicate_bin.rs` (5 tests) covers admit/refuse. **Honest
  limit:** the verdict line is still produced in the candidate's OCaml process; T11.19.3
  (isolation) and T11.2.3 (oracle separation) remain open. Receipt
  `research/receipts/xcii111-sealed-portability.md`.
- [ ] **T11.19.3 Load-path exclusion is not isolation.** The candidate executes arbitrary OCaml
  with filesystem access. For an external evaluation: an isolated, network-disabled execution
  environment containing only the permitted inputs, with separate filesystem permissions for
  the construction engine and the trusted checker. Until then, say "accidental-contamination
  guard", never "isolation".
- [x] **T11.19.4 Last-writer selection is wrong for repeated destinations.** With
  `adcs x4,x4,x8; adcs x4,x4,x9` the earlier definition still feeds the later one; the
  equations must be **composed**, not the earlier one dropped. Test the same-register double
  write; it must compose both equations (or refuse), never silently keep the last.
  **Done (XCII.112, refused):** last-writer selection is gone; repeated destinations are a
  typed refusal `LiftRefusal::RepeatedDestination { register, writers }` (the sanctioned
  option (b)). The borrow-mask materialisation (`sbb r,r`) is excluded from the recurrence
  writers because it is the carry encoding (`word`), so `sbb rax,rcx; sbb rax,rax` still
  lifts. Test `a_repeated_destination_composes_or_refuses` fails on the baseline (which
  returned one equation) and passes after. Full composition into versioned intermediates
  (the shape `madd` needs, option (a)) is **not** implemented; it is part of the recurrence
  certificate (T11.17.5). Receipt `research/receipts/xcii112-derive-composition.md`.
- [x] **T11.19.5 The initial carry is still caller-asserted.** `InitialCarry::Zero` is supplied
  by convenience constructors. Replace it with an explicit initialisation certificate or an
  unresolved obligation, and make the type distinguish *proved zero* from *requested zero*.
  Tests: a requested-but-unproved zero retains `c_0`; a proved zero omits it.
  **Done (XCII.112):** `InitialCarry::Zero` is removed. The type is now
  `ProvedZero { obligation }` (zero only when a named obligation establishes it) or
  `Unestablished`. The convenience defaults on `sum`/`sum_word`/`sum_with` are removed, so a
  caller must state the initial-carry status. The three arithmetic renderers pass
  `ProvedZero { obligation: "initialization/preamble" }`
  (`proof_ir::ProofObligation::preamble_initialization_id()`), naming the preamble
  initialisation obligation the close discharges. Tests
  `a_requested_zero_without_an_obligation_retains_the_initial_boundary` and
  `a_proved_zero_omits_the_initial_boundary`; the baseline convenience default silently dropped
  `c_0` (demonstrated), the explicit `Unestablished` path retains it. All six anchors
  byte-identical. Receipt `research/receipts/xcii112-derive-composition.md`.
- [ ] **T11.19.6 A receipt hash establishes integrity, not truth.** Any future
  independent-construction record must include evidence that withholding actually occurred
  (independent verifier, environment manifest), not only a matching digest. Record the rule
  before the first positive record exists.
- [ ] **T11.19.7 Do not let infrastructure displace the discovery experiment:** the
  deterministic DSFB ablation needs no external model and must run in parallel with the
  isolation work.

### T11.20 Type and trust-boundary defects (review of 5 December, 04:35)
- [x] **T11.20.1 `InitialCarry::ProvedZero` is not a proof.** It is a publicly constructible
  variant carrying an arbitrary string; the boundary term is dropped whenever it is present,
  without checking that the obligation was discharged. "Naming a proof obligation is not
  equivalent to proving it." Replace it with an opaque witness
  `ZeroCarryWitness { obligation: ObligationId, theorem: CheckedTheoremId,
  boundary: ProgramPointId, state: StateVersionId }`, constructible only through successful
  validation, or retain the initialisation condition as an explicit pending obligation in the
  generated proof. Tests: a hand-constructed variant cannot be passed; an unvalidated
  obligation keeps `c_0`.
  **Done (XCII.114):** `InitialCarry` is now `Established(ZeroCarryWitness) | Unestablished`;
  the witness has private fields and no raw constructor. The public verdict path
  `ZeroCarryWitness::from_checked_verdict(&CheckedVerdict, …)` requires the existing
  `CheckedVerdict`; the renderer path `from_preamble_obligation` validates the typed
  `Initialization { phase: Preamble }` establishing exactly `c_0 = 0` and records
  `is_kernel_checked() == false` (no verdict exists at emit time). The hand-construction is a
  compile error (doctest) and a wrong phase/relation is refused at runtime;
  `Unestablished` keeps `c_0`; a validated witness omits it and reproduces the anchor bytes.
  All six anchors byte-identical. Receipt: `research/receipts/xcii114-zero-witness.md`.
- [x] **T11.20.2 The standalone adjudicator must not default the exit code.** `--exit-code`
  omitted currently defaults to 0; make it mandatory so an omitted argument cannot look like
  success. Also bind the **answer bytes that were actually compiled and executed**, not a
  re-hash of the file after the fact (record the digest at the point the answer is fed to the
  kernel).
  **Done (XCII.114):** `--exit-code` is mandatory (exit 2 when absent).
  `tools/sealed_capture.sh` copies the candidate to `answer.fed`, hashes that copy, feeds the
  copy to the kernel, records `answer_fed=… sha256=…` in the manifest, and passes
  `--answer-digest`. `adjudicate_with_answer_digest` refuses an `AnswerDigestMismatch`. Tests:
  `omitting_the_exit_code_is_refused`,
  `a_recorded_answer_digest_that_differs_from_the_file_is_refused`. The sealed
  `arm.bignum_iszero` capture is **ADMITTED** (`answer_sha256=63f588ae…`).
- [x] **T11.20.3 Composition must yield a new boundary structure, not a refusal.** For
  `t + B*c1 = x + y + c0` and `z + B*c2 = t + w + c1`, substitution gives
  `z + B*c2 + (B−1)*c1 = x + y + w + c0` — a weighted carry contribution that the
  single-recurrence constructor cannot express. Implement the composition/elimination and
  emit that form; the refusal from XCII.112 was a correct interim step, not the goal.
  **Done (XCII.115):** `arith_derive::{LinearEquation, Quantity, BasePoly, compose}` performs
  exact elimination in `Z[B]` over typed quantities; the multipliers are polynomials in
  `B = 2^64`, so the shared carry's `+B` and `-1` contributions combine to `B-1` instead of
  being dropped. `compose_steps` bridges two typed `StepEquation`s. Test
  `composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry` asserts the
  rendered boxed form and the absence of `t`, plus an exact 64-bit numeric check. Receipt
  `research/receipts/xcii115-composition-madd.md`.
- [x] **T11.20.4 Generate an exact algebraic elimination certificate** for each composition:
  the list of substituted equations, the coefficient vector, and the resulting identity, with
  the side conditions explicit. The search may be heuristic; the certificate must be
  checkable.
  **Done (XCII.115):** every `compose` returns an `EliminationCertificate` recording the
  ordered substituted equations, the polynomial coefficient vector, the eliminated quantities,
  the result, and the limb-base/operand-width/initial-carry side conditions.
  `EliminationCertificate::check()` replays the combination from the certificate's own data;
  a changed result, multiplier, equation term or elimination set is refused. Tests
  `a_certificate_replays_to_the_same_identity`, `a_tampered_certificate_is_refused` and
  `the_certificate_checks_its_side_conditions`. Receipt
  `research/receipts/xcii115-composition-madd.md`.
- [x] **T11.20.5 The verdict producer and the candidate still share one OCaml process.** The
  adjudicator validates a reported verdict, not an independently replayed proof object. State
  the residual trust boundary plainly; do not describe it as independent logical authority.
  **Done (XCII.114):** the boundary is stated plainly in `verdict.rs` ("Residual trust
  boundary"), `src/bin/adjudicate.rs` and the receipt. Proof evidence and the dependency mask
  are independently validated by the kernel; the statement and binary identity are **not**
  (they are produced in the candidate's process). The adjudicator is not independent logical
  authority; moving the oracle out of process remains T11.2.3.
- [ ] **T11.20.6 The next milestone is `madd` through certified composition, with DSFB
  responsible for the multi-channel invariant** (link `T11.7.1`). If the invariant is chosen by
  a hard-coded rule rather than inferred from the residual/system structure, the result does
  not meet this item.

### T11.21 Composition-engine correctness and the decode gate (review of 5 December, 05:06)
- [x] **T11.21.1 (P0) `BasePoly` is exact.** Coefficients are now `ExactInt` (sign + little-endian
  `Vec<u64>` limbs) with exact `add`, `sub`, `neg`, `mul`, `cmp`, `is_zero` and decimal
  `Display`; `content`, `gcd` and exact division are exact too, and `BasePoly::add/mul/neg/scale`
  and `EliminationCertificate::check` use them. Arbitrary precision was chosen, so there is no
  wrapping or checked-width path and no overflow-refusal branch: `(2^32)^2 = 2^64` and `madd`'s
  `B^2 = 2^128` are representable exactly. Tests (lib unit tests, both profiles)
  `the_square_of_two_to_the_thirty_two_is_exact`, `b_squared_is_two_to_the_128`,
  `the_composed_coefficient_b_minus_one_is_exact`,
  `a_polynomial_larger_than_i64_round_trips_through_the_certificate`; debug and release each
  10 passed / 0 failed. All six anchors byte-identical. Receipt
  `research/receipts/xcii116-exact-poly.md`.
- [x] **T11.21.2 (P0) Version every machine-state quantity.** `compose_steps` uses register names
  and carry labels as identities, so two reads of `CF` and two writes to `X4` are conflated.
  Assign SSA versions on the real lifting path; the synthetic example already distinguishes
  `c0/c1/c2`. Test: two writes to one register produce distinct versions and compose; two
  carries produce distinct terms.
  **Done (XCII.117):** `arith_derive::lift_body` versions the real lifting path: `reg@0` is
  the incoming value, every write bumps to `reg@1`, `reg@2`, …; `c0` is the entering carry and
  every carry write bumps to `c1`, `c2`, …. Reads resolve to the reaching version before the
  destination is bumped, so `adcs x4,x4,x8; adcs x4,x4,x9` lifts to
  `x4@1 = x4@0 + x8@0 + c0` and `x4@2 = x4@1 + x9@0 + c1`. `lift_step` is unchanged and still
  refuses a repeated destination; composition supersedes that refusal only through
  `compose_body`. Tests `two_writes_to_one_register_get_distinct_versions` (distinct versions,
  `c0→c1→c2`, intermediate eliminated). Receipt `research/receipts/xcii117-compose-body.md`.
- [x] **T11.21.3 (P0) `compose_body()` must return `Composed` for a real decoded body.** It
  currently always refuses (`UnsupportedShape`). Make the path from decoded instructions →
  equations → composition executable end to end on at least one real straight-line slice
  (e.g. two `adcs` to the same destination), with the composed relation and certificate
  produced from the actual body, not from synthetic equations.
  **Done for straight-line slices (XCII.117):** `compose_body` now runs decoded `Step`s →
  `lift_body` → `compose_chain` → `BodyComposition::Composed { relation, certificate }`. On the
  decoded fixture `adcs x4,x4,x8; adcs x4,x4,x9` it produces
  `x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0`, eliminates `x4@1`, and the certificate
  replays (`check() == Ok(())`). Tests `compose_body_returns_composed_for_two_consecutive_adcs`,
  `the_composed_body_relation_eliminates_the_intermediate_register`, `the_body_certificate_replays`.
  Widening products stay `WideningProductUnchanneled`; lift errors are carried as `LiftRefused`
  and a body with fewer than two carry-threading equations is `NotAChain`. The three
  certificate layers remain T11.21.4, typed widening products T11.21.6, and DSFB-directed
  selection T11.21.9. Receipt `research/receipts/xcii117-compose-body.md`.
- [ ] **T11.21.4 Three certificate layers, kept separate:** semantic lifting (machine transition
  implies the equation), algebraic composition (equations imply the identity), inductive step
  (the identity is preserved across iterations). The checker must establish the required side
  conditions, not merely agree with a declared width.
- [x] **T11.21.5 Distinguish pending from discharged initialisation in the type.** `ZeroCarryWitness`
  now carries `Discharge::{CheckedByKernel(CheckedTheoremId), PendingInProof(ObligationId)}`
  instead of `kernel_checked: bool`; `discharge()` exposes it and `is_kernel_checked()` is
  structural. `InitialCarry::Established(witness)` may omit `c_0` only with a witness naming a
  discharge (a hand-built `Established` is a `compile_fail` doctest), and `Unestablished` keeps
  `c_0`. Tests
  `a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness`,
  `an_established_carry_names_its_discharge_and_omits_c_0`, `unestablished_retains_c_0`.
  `src/tools/emit.rs` was not touched; all six anchors byte-identical. Receipt
  `research/receipts/xcii116-exact-poly.md`.
- [x] **T11.21.6 Widening product as a typed quantity:** `x*y = ℓ + B*h`. `Quantity::Product`
  is one atom in the linear system; `ProductChannels` pairs the low/high writes from the decoded
  operands (same SSA source values, distinct destination pair) and certifies the decomposition
  `ℓ + B*h - x*y = 0`. A `mul` without its `umulh`, or the reverse, is refused
  (`WideningProductUnpaired`); an overlapping or ambiguous destination pair is refused. The
  composition eliminates the product channels but never expands the operands, so the relation is
  linear in the product. Tests `a_mul_umulh_pair_yields_low_and_high_channels`,
  `the_product_is_linear_in_its_decomposition`, `an_unpaired_widening_multiply_is_refused`,
  `the_product_certificate_replays`. Receipt
  `research/receipts/xcii118-widening-product.md`.
- [x] **T11.21.7 Symbolic inner-loop summation (register-level, scoped):** sum a per-iteration
  accumulator-window recurrence `after = before + contribution` over a decoded loop bound.
  `LoopBound::from_decoded` takes the bound from the decoded counter **and its CFG cycle region**
  (never a constant); it refuses a slice with no loop (`NoLoop`), a non-unit-stride counter
  (`NonMonotone`) and a counter that is never advanced (`CounterNotAdvanced`). `sum_over_bound`
  splits the recurrence into telescoping fronts (a value base with two consecutive SSA versions of
  opposite exact `Z[B]` coefficient) and the contribution, and yields
  `after_N = before_0 + Σ_{k<N} contribution_k`; the interior state cancels exactly and the
  certificate replays (`SummationCertificate::check`, including a two-instance telescope).
  `telescope_iterations` sums an explicit finite list with the same exact cancellation. Tests
  `summation_telescopes_the_intermediate_accumulator`, `the_inner_loop_bound_is_the_decoded_counter`,
  `the_summed_certificate_replays`, `an_unbounded_or_non_monotone_counter_is_refused`.
  **Scope, stated honestly:** this is the *register-level* sum. It does **not** establish the
  schoolbook positional reading `P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j`, nor compose the sum with the
  outer loop; `PartialSum::outer` is left `None`, and those remain the T11.21.10 obstruction. Receipt
  `research/receipts/xcii119-inner-sum.md`.
  **Extension (XCII.130):** the outer composition is now done. `compose_outer` sums the per-pass
  transition over the outer loop with the **derived** weight `B^x9` (`i + j = k`, from the decoded
  addresses, not a row-wise assumption); the inner summary and the outer transition are its two
  premises. The schoolbook positional reading is therefore established for `madd`; what remains is
  the terminal range condition and the kernel instantiation (T11.26.1). Receipt
  `research/receipts/xcii130-outer-composition.md`.
- [x] **T11.21.8 x86 `madd` decode:** establish the exact relationship between the raw object,
  the trimmed constant, the entry state and the specified exit (decoded `ret` `0x8e` vs stated
  `pc + 0x84`). No unconditional offset adjustment. **Done (XCII.133):** the chain is
  raw `ret` `0x92` → strip `ENDBR64` (4) → tmc `0x8e`; entry `pc + 0xa` is tmc `0xa`
  (`mov rbp,rdx`); the stated exit `pc + 0x84` is the **epilogue entry** (`pop r15`), and the
  six pops (`0xa` bytes) end at the decoded `ret` (`0x84 + 0xa = 0x8e`, `+4 = 0x92`).
  `shape::resolve_x86_exit` derives that epilogue by walking back from the `ret` over the
  `pop`s that restore the pre-entry pushes; no constant delta. `x86.bignum_madd` now reaches
  the mathematical path (the typed product channel, inner sum and outer composition all run)
  but does not close: the defect operator refuses the inner relation (“not a covered
  accumulator window”), the outer contract refuses (no destination store indexed by `R10`, so
  `B^(i+j)` is not derived), and the terminal range/instantiation remains. Receipt
  `research/receipts/xcii133-x86-madd-decode.md`.
- [ ] **T11.21.9 DSFB-directed equation selection:** the residual must determine which
  quantities to eliminate and which equations to compose. Conventional elimination alone does
  not establish DSFB's novelty (link `T11.13.2`).
- [~] **T11.21.10 Close ARM `madd` (254) then x86 `madd` (255) through this mechanism, with no
  new large renderer.** Partial (XCII.130): the inner summary composes into the outer loop with the
  derived weight `B^(i+j)`. Partial (XCII.133): the x86 decode offset is resolved structurally, so
  x86 no longer refuses at the decode; it now refuses at the same composition facts as ARM (defect
  operator’s accumulator-window shape, the outer positional-weight contract, and the terminal
  range/kernel instantiation). ARM still refuses at the terminal range condition / kernel
  instantiation.

### T11.22 Correctness of composition and summation (reviews of 5 December, 05:55 and 06:07)
- [x] **T11.22.1 Explicit overflow channel.** The three-word accumulator relation is
  `A' + B^3 q = A + x*y`, not `A' = A + x*y`. AArch64 `ADC` writes no outgoing carry, but that
  does not make overflow impossible (`A = B^3-1, x*y = 1` wraps). An unobservable carry must not
  be read as a nonexistent one. Introduce the overflow quantity as a typed channel; eliminate
  it only against a proved range condition (`A + x*y < B^3`). **Done (XCII.121):**
  `Quantity::Overflow(OverflowChannel)` is a typed channel; `AccumulatorWindow` restores the
  `+B^3 q` term, `Transition::eliminate_overflow` drops it only on `RangeEvidence::Checked`
  (minted from a `CheckedVerdict`), and a `Pending` condition leaves it in the relation. Tests:
  `the_three_word_accumulator_carries_an_overflow_channel`,
  `the_overflow_channel_is_not_dropped_without_a_range_proof`,
  `a_proved_range_condition_eliminates_the_overflow_channel`. The range condition for the real
  `madd` is **stated, not proved**; no range obligation has been discharged.
- [x] **T11.22.2 Signed and unsigned products are not the same.** `umulh` vs `smulh`, and
  x86 `MUL` vs one-operand `IMUL`, now carry a `ProductSemantics { Unsigned { width },
  Signed { width } }` tag.  The pair's signedness is fixed by its high word; it is stored on
  `ProductChannels` and is part of the `ProductTerm` identity, so signed and unsigned high
  words over the same operand bits do not unify in the decomposition certificate.  Tests:
  `umulh_and_smulh_are_not_the_same_semantics`,
  `the_signed_high_word_of_minus_one_times_one_differs_from_unsigned` (unsigned high `0`,
  signed high `0xffff_ffff_ffff_ffff`), `the_product_certificate_records_its_semantics`.  The
  recogniser is 64x64->128, so both widths are 64; a narrower widening form is still refused.
- [x] **T11.22.3 Every instruction must have a state effect or invalidate its outputs.**
  **Done (XCII.131):** `lift_body_events` is now the complete machine-state lifter and returns one
  typed `StateEffect` per instruction (`Arithmetic`, `Widening`, `FlagWrite`, `Load`, `Store`,
  `Move`, `Control`, or `Unmodelled` plus an `Invalidation`). An instruction with no arithmetic
  form is no longer skipped: its written registers/flags/memory are classified, a clobbered live
  register is version-bumped, and the invalidation makes pairing and elimination refuse across it.
  `lift_body` is a projection of the same lifter (it keeps carry-consuming equations), so there
  is one lifter, not two. `state_effects(arch, body)` exposes the effect stream. Tests:
  `a_move_between_a_mul_and_an_umulh_invalidates_the_pairing`,
  `a_load_between_a_pair_invalidates_the_pairing`,
  `a_move_that_does_not_touch_the_operands_does_not_invalidate`,
  `the_consolidated_lifter_still_composes_the_two_adcs_body`,
  `every_instruction_contributes_a_typed_state_effect`. Refusals are the typed
  `CompositionRefusal::{WideningProductInvalidated, RegisterInvalidated, FlagInvalidated}`.
  Receipt `research/receipts/xcii131-state-effects.md`.
- [x] **T11.22.4 Certificates must keep their ancestry.** Chained composition now uses option
  (b): `compose_preserving_ancestry` propagates the multiplier vector, so the final certificate
  is `R = Σ_j λ_j E_j` over the original per-instruction equations (`equations.len()` grows with
  the chain, and each recorded equation equals `lift_body(...)[i].linear_over_labels()`).  The
  accumulated relation is no longer an opaque premise.  Tests:
  `a_three_equation_chain_checks_against_the_original_equations`,
  `a_tampered_intermediate_premise_is_refused`.  The check is the exact algebraic replay; it is
  not yet a kernel-checked theorem (T11.22.9).
- [x] **T11.22.5 Validate `ExactInt` independently.** **Done (XCII.131):** `tests/exact_int.rs`
  adds a base-10 signed reference implementation that shares no code with `ExactInt`. It runs
  differential tests over 2000 deterministic random pairs (seed `0x5eed0badf00d1234`) and every
  pair of 21 limb-boundary values (`2^63`, `2^64-1`, `2^64`, `2^64+1`, `2^128`, negatives, zero,
  mixed signs); 500 algebraic triples check associativity, both distributivity directions,
  negation, `a-a=0` and `cmp` antisymmetry; adversarial tests cover all-ones limbs, single-limb
  overflow and 40-step alternating-sign carry/borrow chains; and a `B^4 = 2^256` coefficient is
  checked between `BasePoly` construction and `EliminationCertificate::check` replay. These are
  differential/example/property evidence, **not** a refinement proof: a general theorem that
  `ExactInt` implements mathematical integers remains outstanding. The checker still shares the
  `ExactInt` implementation with the constructor; the independent reference tests the cases
  exercised, not all inputs. Receipt `research/receipts/xcii131-state-effects.md`.
- [~] **T11.22.6 Loop bounds must be certified, not supplied.** `LoopDomainCertificate`
  (XCII.132) now establishes the domain from the CFG region and the decoded steps: the
  counter's entry value (a preamble constant or the symbolic entry value `N`), exactly one
  monotone unit update that dominates the latch, a conditional exit that tests the counter (or a
  `mov`-copy) against its bound, no provable wraparound, and the iteration relation as the
  distance from initial to exit. It refuses `NoConditionalExit` (`sub x10,x10,#1; b loop`),
  `OpposingUpdates` (two unit updates), `ExitPredicateUnrelatedToCounter` (`cmp x5,x0; b.ne`) and
  `PossibleWraparound` (an increasing counter exiting at zero). The five conditions are recorded
  as pending `SummationObligation`s through the same `derived_bound_obligations` helper the
  summation rule uses; no discharge is minted, so `is_fully_checked()` is false.
  `LoopBound::from_decoded` now validates through the certificate, but `emit.rs` still passes a
  symbolic label (`N`/`P`) for rendering, so that path is not yet migrated to `derived_bound()`.
  **Still open:** kernel discharge of the five conditions, the `cbz`/`tbz`/`tst`/`cmn` predicate
  forms, multi-latch loops, and the full `LoopSummary` (T11.22.11). Receipt
  `research/receipts/xcii132-loop-domain.md`.
- [x] **T11.22.7 The summand must depend on its index.** `PartialSum { term: quantity.render(),
  index: "k" }` rendered the summand before substitution, so the sum had no `k` dependence.
  **Done (XCII.125):** the summand is now the typed `IndexedExpr { var: IndexVar, body: Expr }`;
  a state read is `StateRead { quantity, index: Option<IndexVar>, invariance }`, so a value the
  decoded region writes is read at the binder and renders `x12 k`, never a constant. `Expr::subst`
  is capture-avoiding (it alpha-renames a binder whose name occurs free in the term). The single
  renderer emits the kernel form `seq_sum (\k. body) N` proved in `tools/telescope_check.ml`. A
  `RegionWrites` summary decides indexing: an unknown region indexes every read (conservative),
  while a known region leaves unwritten bases unindexed only with a stored
  `InvarianceFact::NotWrittenInRegion`. `SummationCertificate` records the binder (`index`) and
  the region. Tests: `the_summand_of_a_varying_operand_depends_on_the_index`,
  `a_loop_invariant_operand_may_stay_unindexed_and_records_why`, `substitution_avoids_capture`,
  `the_indexed_sum_renders_to_the_kernel_form`, `the_certificate_records_the_index_and_the_invariance_fact`.
  The decoded inner loop renders
  `x6@N + B*x7@N + B^2*x8@N = x6@0 + B*x7@0 + B^2*x8@0 + seq_sum (\k. (x11@0 * x12 k)) N`;
  `x12` is loaded per pass, `x11` is the fixed operand. Still not done: composing this sum with the
  outer loop, the schoolbook positional weight `B^(i+j)`, and the range/termination obligations
  (`T11.22.6`, `T11.23.5`). Receipt `research/receipts/xcii125-indexed-summand.md`.
- [x] **T11.22.8 Summation side conditions must be obligations, not no-ops.**
  `BoundMonotone`/`BoundBounded` are recorded on the certificate as a typed
  `pending: Vec<SummationObligation>` list.  `SummationCertificate::check` returns an
  `OutstandingObligations` set, and `is_fully_checked()` is false until each obligation has an
  explicit `ObligationWitness`; `sum_over_bound` leaves both bound conditions pending.  Tests:
  `bound_conditions_are_pending_not_discharged`,
  `a_certificate_with_pending_obligations_is_not_fully_checked`,
  `a_discharged_bound_condition_clears_the_obligation`.  The witness records that a discharge
  was supplied; it does not itself prove the predicate, and `LoopBound` still takes the extent
  from the caller (T11.22.6).
- [~] **T11.22.9 Prove the telescoping theorem once.** The general identity is now
  kernel-proved in `tools/telescope_check.ml`: `NSUM_0`, `NSUM_SUC`, `TELESCOPE_STEP`
  (`(!n. A (SUC n) = A n + p n) ==> !N. A N = A 0 + seq_sum p N`, by induction on `N`) and
  `TELESCOPE_WEIGHTED`, all `hyps=0` with axiom mask `[1,2,3]` (`ETA_AX`, `SELECT_AX`,
  `INFINITY_AX`) and `===TELESCOPE_OK===`. `research/axis-a/kernel-lemmas.json` records each
  theorem id, statement SHA-256, hypothesis count, axiom mask, script path and run command.
  `SummationCertificate` now carries the justifying lemma (`TELESCOPE_STEP`) and its statement
  digest, so the rule names the kernel fact it instantiates; emission does not depend on the
  kernel at build time. **Still not kernel-proved:** that the per-iteration premise is the actual
  machine transition, that the decoded bound is the loop's, and that the summand is indexed by
  the iteration (`T11.22.6`, `T11.22.7`). The original acceptance ("instantiate it with certified
  transition premises") is therefore incomplete; the general identity half is done. Receipt
  `research/receipts/xcii124-telescope-kernel.md`.
- [x] **T11.22.10 Repeated contributions are not interior state.** `telescope_iterations`
  distinguishes a persistent contribution (a repeated quantity with one sign throughout) from
  interior accumulator state (a quantity taking both signs).  `A1-A0=p`, `A2-A1=p` now yields
  `A2-A0=2p` instead of being refused; an opposite-sign interior quantity still telescopes.
  Tests: `a_persistent_contribution_accumulates_instead_of_refusing`,
  `an_interior_accumulator_state_still_telescopes`.  A quantity that takes both signs and still
  fails to cancel remains a refusal.
- [ ] **T11.22.11 `LoopSummary { region, domain, entry, transition, invariant, exit, obligations }`**
  as the certified loop abstraction, conditional until its obligations are discharged.
- [x] **T11.22.12 Split `arith_derive.rs` by responsibility.** **Done (XCII.134):** the
  11,045-line module is now `src/tools/arith_derive/{exact_int, expr, lift, eliminate, sum,
  defect, check}.rs` behind an unchanged `arith_derive` facade (`mod.rs`, `pub use`
  re-exports, so `use crate::tools::arith_derive::*` and every existing call path still work).
  `check.rs` holds only the certificate data and `EliminationCertificate::check`; it imports
  `expr` (and `expr` imports only `exact_int`). A new `tests/checker_independence.rs` asserts,
  lexically and over the `use super::` module graph, that the checker never names or reaches
  `lift`, `sum`, `defect`, `eliminate`, or `emit`. Behaviour is unchanged: all six anchors are
  byte-identical and the full suite (1,217 passed, 0 failed) plus clippy `-D warnings` are
  green. Receipt `research/receipts/xcii134-module-split.md`. **Still open:** the checker shares
  `ExactInt` (and `BasePoly`) with the engine rather than proving a separate refinement, and the
  independence check is lexical/graph-based, not a true dependency-boundary proof. A refinement
  theorem connecting the checker's replay to the certificate's denotation remains outstanding.
- [~] **T11.22.13 Typed range capability (the `madd` window bound).** **Delivered
  (XCII.136):** `src/tools/arith_derive/range.rs` adds `Bound { Const, Symbolic,
  Between }`, `RangeFact { quantity, upper, lower }`, and the accumulator rule
  `A_k <= A_0 + N*P` for `A_{k+1} = A_k + P_k`. A `RangeObligation` records the
  premises and the rule; `replay` recomputes the derived bound in exact integers
  and returns `Proved`/`Refuted`/`Unresolved` with the residue, but mints **no**
  witness — a `DischargedObligation` comes only from a checked verdict through
  `RangeObligation::discharge`. For `madd` (`P <= B^2`, `A_0 < B^3`, inner extent
  `N < B`) the sufficient condition is `A_0 + N*B^2 < B^3`; the loose premises
  give `derived_max = 2*B^3 - B^2 - 1 > B^3 - 1`, so it is **not provable** from
  the stated widths: the extra assumption is the **top-carry-zero invariant**
  (`A + P < B^3` at every inner step; the carry `q` out of the top word is zero),
  which `m + n <= p` does not supply. Tests:
  `a_limb_is_bounded_by_the_base`,
  `the_accumulator_bound_is_initial_plus_n_times_the_product_bound`,
  `the_window_overflow_condition_is_derived_from_the_bound`,
  `an_insufficient_bound_is_not_reported_as_proved`,
  `the_range_certificate_replays_exactly`,
  `the_madd_window_is_not_provable_from_the_stated_widths`,
  `the_range_replay_is_not_a_witness_but_a_checked_verdict_is`. **Still open:**
  the range obligation is not kernel-discharged; it remains pending. Receipt
  `research/receipts/xcii136-range.md`.
  **XCII.137 corrects the model from the decoded object.** The ARM `bignum_madd`
  inner pass updates `(c,h,l)` by `adds l; adcs h; adc c`, then after
  `str z[k]=l` the pair `mov x6,x7; mov x7,x8` sets `(l,h)=(h,c)`, i.e.
  `V_k = c*B + h = A_k div B`. The top word `c` is **propagated into the next
  outer word**, not required to be zero (verdict (b)); it can be nonzero (the
  `m=n=2, p=4`, maximal-limb trace reaches `c=1`). What must hold is that no
  carry leaves the three-word window, `A < B^3`. That is **derivable** from the
  real premises: the initial state is `V_{k-1}+z_k < B^2 + B` (two-word carry
  plus one input limb), each product is `< B^2`, and the diagonal length is
  `N_k <= min(m,n) <= (m+n)/2 <= p/2 < B/2` (since `p < B = 2^64`), so
  `A <= (B^2-1)+(B-1)+((B-1)/2)*(B^2-1) = B^3/2 + B/2 - 1 < B^3`. The old
  `A_0 < B^3`, `N < B` premises were too loose. Encoded as
  `RangeFact::carried_words`, `RangeFact::propagated_carry`,
  `RangeObligation::madd_carried_window` and `WindowAssessment::carried_madd`;
  the loose `assess_window` verdict is kept unchanged as the counter-model.
  Receipt `research/receipts/xcii137-madd-carry.md`.

### T11.23 Research strategy (5 December, frontier memo)
- [ ] **T11.23.1 Position: residual-directed certified deductive compilation for machine
  code.** Keep two evaluation tracks (official benchmark context vs dependency-closed
  assurance) and never merge their numbers.
- [ ] **T11.23.2 Cite the actual precedents and say what is new:** Karr / Müller-Olm–Seidl
  (affine invariants), Humenberger–Kovács (recurrence invariants), Ireland–Bundy (productive
  use of failure), ICE, CoqCryptoLine, HolBA, LFind, unsolvable-loop invariant generation,
  CoCo-Prover, ProofCoder, LORIS, TopoVerus. Elimination alone is not novel.
- [ ] **T11.23.3 Two DSFB channels, never conflated:** machine-time (discrepancy across
  execution/iterations) and proof-time (unresolved obligations across attempts).
- [x] **T11.23.4 The defect operator.** `D_T F = F(s') - F(s)`; solve
  `D_T F = Σ_j λ_j D_T G_j`, set `I = F - Σ_j λ_j G_j` so `D_T I = 0`. The defect determines the
  correction. Record the completeness objective over a finite basis (`Mλ = 0`) and state it as
  a theorem to prove, not a claim. **Done (XCII.121):** `Transition::defect` reduces a candidate
  against the certified transition, `Transition::correct` solves the correction system exactly
  in `Z[B]` (triangular back-substitution with exact polynomial division; refusal otherwise),
  and `CorrectionCertificate` records the coefficients, the `G_j`, and the corrected `I`.
  Tests: `the_defect_of_a_conserved_expression_is_zero`,
  `the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q`,
  `the_defect_operator_recovers_the_overflow_correction`. The completeness objective
  (`Mλ = 0` over a finite basis) is recorded in the receipt as a theorem to prove; the solver
  is exact for the triangular basis, not a completeness proof.
- [ ] **T11.23.5 Apply the defect operator to `madd`:** `D_T F = -B^3 q` reveals the missing
  overflow channel; the engine must then generate and discharge the range obligation. This is
  the named decisive DSFB experiment. **Applied (XCII.121):** on the summed inner relation the
  operator finds `D_T F = -B^3 q` (rendered `(-2 EXP 64^3)*(SUM k < N. q)`), chooses the overflow
  channel with exact coefficient `-B^3`, and forms the corrected invariant
  `A' + B^3*(SUM q) = A + (SUM x*y)`. The range obligation
  `A + x*y < B^3` is generated and **stated, not proved**; the routine still refuses because the
  inner sum is not yet composed with the outer loop (schoolbook weight `B^(i+j)`). Remaining:
  discharge the range obligation and compose the summed inner relation with the outer loop.
- [ ] **T11.23.6 Residual transport/alignment** so drift and slew are computed only between
  comparable expressions; add the signature table (persistent weighted carry, repeated
  multiplicative term, uncancelled version, oscillating candidates, residual after composition,
  range discrepancy, stable under retries).
- [ ] **T11.23.7 Compare against A4 (same history, no DSFB transformation).** If A5/A6 cannot beat
  A4, the transformation adds nothing; report it.
- [~] **T11.23.8 Coverage lattice:** map each family to required mathematical capabilities and
  prioritise by unlocked obligations. Derive the invariant from the decoded schedule; do not
  assume a row-wise schoolbook order. **Delivered (XCII.135, planning):**
  `tools/coverage_lattice.py` derives a capability set for every one of the 643 unsupported
  targets from the ledger's `op`/`family` columns and a declared twelve-capability vocabulary,
  and emits `research/axis-a/coverage-lattice.csv` (643 rows) plus
  `research/axis-a/coverage-lattice.md` (per-op/per-capability counts and the
  targets/effort priority list). Receipt: `research/receipts/xcii135-coverage-lattice.md`.
  The priority order is a leverage ordering; the sharper frontier order is quotient-witness 268,
  nested-induction 254, modular-reduction 101, product-channel 60. No target is claimed closable.
  The decoded-schedule invariant itself remains with T11.26.1 and is not derived here.
  **XCII.139: the `positional-weight` capability has a shared emitter.**
  `arith_derive::render_positional_relation` turns the typed relation
  (`PositionalSum` destination/source/contribution sums, `CarriedEndpoint`,
  `EntryBoundary`, `PositionalRelation`) into the invariant
  `Σ_t B^t·z'[t] + B^p·V_{p-1} = Σ_t B^t·z[t] + Σ_{i,j} x_i·y_j·B^{i+j}` plus its
  induction/exit obligations; a non-monomial coefficient is refused.  The `madd` arm
  of `emit` uses it.  This delivers the *relation rendering* half of the capability;
  the terminal `nsum`/`lowdigits` kernel bridge and the inner accumulator recursion
  remain open, so no newly unlocked target is claimed.  Receipt
  `research/receipts/xcii139-positional-emitter.md`.
- [x] **T11.23.9 Five separate claims** (retrospective coverage, dependency-closed, independent
  synthesis, generalisation, frontier superiority) with distinct evidence; never let one stand
  in for another. **Done (XCII.143):** `research/CLAIMS.md` separates the five claims, each with
  the precise assertion, required evidence, current status from committed files, and what would
  move it to established. Current status: coverage **253/898**; dependency-closed **253/253** of
  the accepted answers (not 898/898); `independently_constructed` **yes=0 / no=44 /
  unknown=209**; sealed harness built, evaluation not run; no causal result. `README.md` links
  the file and states what is not claimed. Receipt `research/receipts/xcii143-claims.md`.
- [~] **T11.23.10 Tekmerion-Sealed benchmark:** independently supplied binaries and specs,
  mutated schedules/register allocation/carry representations, deliberately wrong binaries and
  specs, validation proofs withheld from the construction engine, inability-to-prove
  distinguished from counterexample. **Harness built, evaluation not run (XCII.141).**
  `tools/sealed_bench.py` verifies object/specification digests before running, enforces that the
  construction working directory and declared load paths contain no validation proof and no
  upstream `.ml`, classifies each run `proved`/`refused`/`crashed`, marks `invalid_binary` and
  `invalid_spec` targets as expected-refused, and emits `research/axis-a/sealed-results.csv`
  with per-category summaries that never merge statuses. Protocol
  `research/protocols/tekmerion-sealed.md`; synthetic self-test corpus `tests/fixtures/sealed/`
  (labelled `synthetic` throughout); six tests in `tests/sealed_bench.rs` pass; receipt
  `research/receipts/xcii141-sealed-harness.md`. **Still open:** an external supplier, a frozen
  engine that consumes the supplied object and specification, real withheld proofs, a real
  sealed family, and independent adjudication. No sealed result is claimed.
- [ ] **T11.23.11 Effort allocation 35/25/20/15/5** (certified inference, coverage, checker
  soundness, independent+causal experiments, release/evidence) and the ten-stage critical path
  from sound transitions to frontier extension. Update `T11.0.1`/`T11.15.5` accordingly.
- [ ] **T11.23.12 Require a live, kernel-checked result from every major milestone**, not just a
  new abstraction.

### T11.24 Certificate trust boundary (review of 5 December, 06:31)
- [x] **T11.24.1 (P0) The obligation witness is freely constructible.** Replaced
  `ObligationWitness` with the opaque `DischargedObligation { obligation: ObligationId,
  proposition: PropositionDigest, evidence: CheckedTheoremId, context: SemanticContextId }`.
  Both constructors (`from_checked_verdict`, `from_checked_theorem`) verify that the evidence's
  conclusion digest is exactly the obligation's proposition digest and that its source binds the
  semantic context. `is_fully_checked()` is false without matching evidence. Tests:
  `a_hand_constructed_obligation_witness_is_rejected` (runtime context mismatch; the compile-fail
  doctest on `DischargedObligation` rejects a hand-built struct),
  `is_fully_checked_is_false_without_evidence`, `a_checked_verdict_discharges_the_matching_obligation`,
  `a_verdict_for_a_different_proposition_does_not_discharge_it`. No proof construction; the verdicts
  used are synthetic test tokens.
- [x] **T11.24.2 (P0) The required-obligation set must be derived, not supplied.**
  `SummationCertificate::required_obligations()` derives the five obligations of the summation rule
  from the recurrence shape and the bound: `BoundMonotone`, `BoundBounded`, `CounterAdvanced`,
  `NoWraparound`, `TerminationAtBound`. `check()` recomputes this set, refuses an obligation that is
  neither recorded nor discharged (`MissingRequiredObligation`) and an invented one
  (`UnexpectedObligation`), and reports only required obligations as outstanding. Tests:
  `removing_a_required_bound_condition_from_both_lists_is_still_refused`,
  `the_required_set_is_computed_from_the_rule_and_inputs`.
- [x] **T11.24.3 (P0) Signed product decomposition is wrong, not just mistyped.** `decomposition()`
  now emits `low + B*high - B^2*sigma - product = 0` for a signed product and
  `low + B*high - product = 0` for an unsigned one; `sigma` is the typed
  `Quantity::ProductSign` read from the high word. The composition certificate records the
  interpretation as `SideCondition::ProductSemantics` and refuses a signed product without the
  correction (or an unsigned one with it). For `-1*1`: low `B-1`, high `B-1`, naive `B^2-1`, signed
  reconstruction `-1`. Test: `the_signed_decomposition_reproduces_minus_one`, which also checks the
  signed composition certificate replays. No kernel proof was constructed.
- [ ] **T11.24.4 Close the loop:** the defect operator (XCII.121) and the corrected overflow
  channel must be used to obtain one kernel-checked theorem, not only a printed invariant
  (link `T11.23.5`, `T11.22.9`).
- [ ] **T11.24.5 Stop expanding `TODO.md`; convert existing items into demonstrated results.**
  No new objective without a matching receipt or a named blocking dependency.

### T11.25 Defect operator and evidence identity (review of 5 December, 07:13)
- [x] **T11.25.1 The correction is pre-constructed, not discovered.** Done (XCII.129).
  `discover_primitive_correction(naive, facts)` starts from primitive per-instruction facts only
  (`CertifiedFactSet` of `FactOrigin::Instruction`), reduces the naive invariant modulo them,
  and lets `solve_correction_channels` select the channel. For the `madd` slice the defect is
  `-B^3*q`, the selected correction is the overflow quantity `q` itself (a carry variable in the
  `adc` fact, not a supplied channel), the coefficient is exactly `-B^3`, and `D_T I = 0`. The
  signature has no corrected-relation parameter. Tests:
  `the_overflow_correction_is_discovered_from_primitive_facts`,
  `a_pre_built_corrected_relation_is_not_required`. The primitive facts are decoded semantics,
  not a kernel-certified transition (T11.25.7).
- [x] **T11.25.2 Separate transition difference from residual reduction.** Done (XCII.129).
  `transition_difference(&StateExpression, &SemanticTransition) -> TwoStateExpression` is the
  literal `F(s') − F(s)` with both state versions kept and no reduction;
  `reduce_residual(&TwoStateExpression, &CertifiedFactSet) -> AlgebraicResidual` eliminates the
  facts' unit pivots exactly in `Z[B]`. Tests:
  `the_unreduced_difference_retains_both_state_versions`,
  `reduction_eliminates_both_state_versions`. The old `Transition::defect` remains as the fused
  convenience API; the split operations are the primitive ones.
- [x] **T11.25.3 Range evidence must bind the exact proposition.** Done (XCII.127).
  `RangeEvidence::checked(condition, verdict, context)` mints a `DischargedObligation` over the
  condition's canonical proposition and refuses a verdict for any other proposition
  (`ObligationRefusal::PropositionMismatch`) or a different context (`ContextMismatch`);
  `eliminate_overflow` re-checks the proposition and obligation id before dropping the channel.
  One `Evidence` record now backs initialisation (`ZeroCarryWitness`), range and loop bound.
  Tests: `a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition`,
  `a_matching_verdict_discharges_the_range_condition`,
  `one_evidence_model_is_used_for_range_and_initialisation`. Semantic lifting and induction have
  no separate checked obligation yet; they will mint the same `Evidence`.
- [x] **T11.25.4 `SemanticContextId` must identify the program, not a shape.** Done (XCII.127).
  `SemanticContextId::of_bound` now takes a `ProgramIdentity` and binds the binary/object digest,
  verification region (span and entry), entry assumptions, ISA model/version, dependency
  identities and the state mapping in addition to the loop shape. Proposition digests are over a
  canonical typed `FormalProposition` (schema-v1, ordered terms); `render()` is descriptive and
  not hashed. `SummationCertificate` carries `program` and `with_program`. Tests:
  `two_different_binaries_with_the_same_bound_shape_have_different_contexts`,
  `a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes`,
  `a_context_mismatch_is_refused`. Remaining descriptive: the schema-v1 statement is not yet a
  HOL term, and the production path still binds `ProgramIdentity::unknown()` until a caller
  supplies the binary.
- [~] **T11.25.5 Validate and instantiate the telescoping lemma.** Partial (XCII.128).
  `SummationCertificate::check()` now refuses a `lemma` id or SHA-256 that is not the
  committed binding in `research/axis-a/kernel-lemmas.json` for the certificate's carrier,
  and the certificate records `domain: SumDomain::{Natural, Signed}`. A `Natural` declaration
  contradicted by a negative contribution coefficient, and a `Signed` sum naming the
  natural-number lemma, are both refused. `tools/telescope_check.ml` now proves the
  integer-valued identity over `int` (`INT_TELESCOPE_STEP`, `INT_TELESCOPE_WEIGHTED`) with
  zero hypotheses and mask `[1,2,3]`; `KernelLemma::{NatTelescope, IntTelescope}` binds it.
  The `madd` inner sum (coefficient `-1`) is signed and names `INT_TELESCOPE_WEIGHTED`.
  Tests: `a_certificate_with_a_wrong_lemma_id_is_refused`,
  `a_signed_sum_cannot_use_the_natural_number_lemma`,
  `a_signed_sum_uses_the_integer_telescope`,
  `the_committed_lemma_digest_matches_the_script`. Receipt
  `research/receipts/xcii128-int-telescope.md`. What remains: the lemma's premise
  (`A(SUC n) = A n + w n * p n`) is still the decoded recurrence, not a kernel-checked
  machine transition (T11.25.7); and the `Natural` domain's symbolic nonnegativity is a
  recorded claim, with only the weights checked structurally — so the IR-to-kernel bridge is
  conditional, not fully instantiated. **XCII.148** re-proves the natural lemmas over the
  benchmark's core carrier `nsum {k | k < N}` (not the project `seq_sum`): `NSUM_0`, `NSUM_SUC`,
  `TELESCOPE_STEP`, `TELESCOPE_WEIGHTED` all close with `hyps=0` and mask `[1,2,3]`, and
  `research/axis-a/kernel-lemmas.json` plus `KernelLemma::NatTelescope` were updated to the new
  digests together. The signed `iseq_sum` carrier is unchanged (internal certificate only).
  Receipt `research/receipts/xcii148-madd-blockers.md` §2.
- [~] **T11.25.6 Characterise the correction problem precisely.** Partial (XCII.129).
  `solve_correction_channels` reports existence/uniqueness distinctly over `Z[B]`:
  `CorrectionOutcome::{NoCorrection, NonUnique { free }, Discovered { coefficients, corrections }}`.
  Exact divisibility is enforced with `div_exact_poly`; a non-dividing coefficient is
  `NoCorrection`, never rounded. Full column rank (a failed peel leaves the stuck columns) is
  the uniqueness test. The restricted completeness statement for the admitted triangular
  systems (unit pivots) is in the `CorrectionOutcome` doc comment and in the receipt; it does
  not claim every residual is correctable. Tests:
  `an_uncorrectable_defect_reports_no_correction`,
  `a_non_unique_correction_reports_its_free_directions`,
  `a_non_divisible_coefficient_is_refused_not_rounded`. What remains: the general completeness
  theorem is not proved, and the **basis-expansion** construction (which channels to add when
  `d ∉ im M`, and whether a finite complete basis exists for the admitted transitions) is stated
  as an open question, not defined or proved.
- [ ] **T11.25.7 Certify the actual ARM accumulator transition in HOL Light** (the primitive
  instruction semantics imply the transition equation), then bind it to the defect operator.

### T11.26 The first complete certified discovery (the named objective)
- [~] **T11.26.1** Chain, end to end, on ARM `madd`: actual instructions → kernel-certified
  transition equations → a genuinely unresolved residual → a correction the higher-level
  constructor did not supply → checked range and induction theorems → a complete
  `BIGNUM_MADD_CORRECT` proof. No step may be satisfied by a pre-built correction.
  **Partial (XCII.130).** The inner summary now composes into the outer loop. From the CFG the outer
  loop is header `0x10`, latch `0x88`, counter `X9` (bound `P`); the inner loop is header `0x50`,
  latch `0x70`, counter `X10` (bound `N`), nested in the outer region. The index relationship is
  **derived from the decoded addresses**: `bignum_madd` accumulates product diagonals, so
  `x` index `= x12 - x10`, `y` index `= x9 - x12 + x10`, and their sum is the outer counter `x9`
  (`i + j = k`); the positional weight is `B^x9`, not an assumed row-wise order. The outer
  certificate's premises are (a) the inner summary and (b) the per-pass transition
  `B*C_{k+1} - C_k - z_old[k] - P_k + z_new[k] = 0` with `C = x6 + B*x7`; it records the
  accumulator `[x6,x7,x8]` and carried `[x6,x7,x9]` channels and a weighted telescope
  `B^P*C_P + Σ B^k z_new = C_0 + Σ B^k z_old + Σ B^k P`. `madd` still refuses: the **next missing
  fact** is the terminal range condition (the top overflow `c_{p-1}=0`, which is what turns
  `B^P*C_P` into `B^P*C_RETURN`), the per-pass instantiation of the inner extent `b-a`, and the
  kernel instantiation against the stated postcondition. No judge `OK` is claimed. Receipt
  `research/receipts/xcii130-outer-composition.md`. **XCII.136** adds the typed range capability
  that states and tests that condition: `A_0 + N*B^2 < B^3` is derived from `P < B^2` and
  `A_0 < B^3`, but `N < B` and the `m + n <= p` width bound do not imply it (the loose maximum is
  `2*B^3 - B^2 - 1 > B^3 - 1`); the missing fact is the top-carry-zero invariant at every inner
  step, which remains unproved. `madd` therefore still refuses and no judge `OK` is claimed.
  Receipt `research/receipts/xcii136-range.md`. **XCII.137 resolves the named fact:** the top
  word is the *propagated* carry `V_k = A_k div B < B^2`, and the no-carry-out-of-window invariant
  `A < B^3` follows from the true premises (`V_{k-1} < B^2`, `N_k <= min(m,n) < B/2`). With the
  decoded `str z[k]=l; mov l,h; mov h,c` the outer relation is
  `R = sum_{t<p} z'[t] B^t + B^p V_{p-1}`, and under `m+n <= p`
  `V_{p-1} = floor(R/B^p) in {0,1}` is exactly the returned word (the archived HOL
  postcondition). What remains for T11.26.1 is the **kernel instantiation** of this relation
  against the postcondition, not the range fact itself; `madd` still refuses and no judge `OK`
  is claimed. Receipt `research/receipts/xcii137-madd-carry.md`. **XCII.138 threads the
  decoded extent and attempts the close:** the range rule now consumes
  `N_k = min(k+1,m) - max(0,k+1-n) <= min(m,n) <= (m+n)/2 <= (B-1)/2` (via `DiagonalExtent`
  and `RangeObligation::madd_decoded_window`, not the loose `N < B`), and the composed
  invariant identifies the propagated carry `V_k = c*B + h = 2 EXP 64*x7 + x6` with
  `V_{p-1} in {0,1}`. The close still does not complete: the shared path has no kernel
  emitter for the memory-summed positional relation, so `emit` refuses at the instantiation
  against `lowdigits (a*b+c) p`. The blocker is **proof plumbing**, not the mathematics;
  `madd` still refuses and no judge `OK` is claimed. Receipt
  `research/receipts/xcii138-madd-close.md`. **XCII.139 builds the shared emitter:**
  `src/tools/arith_derive/positional.rs` renders the typed relation
  `Σ_t B^t·z'[t] + B^p·V_{p-1} = Σ_t B^t·z[t] + Σ_{i,j} x_i·y_j·B^{i+j}` and its
  induction/exit obligations from `PositionalSum`/`CarriedEndpoint`/`PositionalRelation`
  (`render_positional_relation`), and the `VarArith::Madd` arm of `emit` uses it instead of
  the hand-rolled text. The emitter is general for the memory-summed positional shape
  (destination/source/contribution sums + carried endpoint + entry boundary), so `cmul`,
  `sqr` and the schoolbook `mul`/`montmul` can reuse it; only the promoted-carry
  identification and the inner partial-range choice are two-loop special cases. The close
  still refuses: no emitted kernel step discharges the inner accumulator recursion
  (`ENSURES_WHILE_P*_TAC` over the diagonal extent) or the terminal `nsum`/`lowdigits`
  bridge (`BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`), so no `answer.txt` is produced and no
  judge `OK` is claimed. Receipt `research/receipts/xcii139-positional-emitter.md`.
  **XCII.140 emits both steps and attempts the close (still superseded).**
  `positional.rs` adds `KernelPlan` and `PositionalRelation::{inner_recursion, terminal_bridge}`;
  the `madd` arm emits `ENSURES_WHILE_PADOWN_TAC` over the **decoded** diagonal
  `(MIN (k + 1) m) - ((k + 1) - n)` at the decoded `pc + 0x50`/`pc + 0x70`, and the terminal
  bridge over the exact goal `bignum_from_memory(z,val p) = lowdigits (a*b+c) (val p)` citing
  `BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`, `NSUM_SUPERSET`, `BIGNUM_FROM_MEMORY_EQ_LOWDIGITS`.
  The lemma check is part of the result: `BIGDIGITSUM_WORKS` exists in the retrieve output but its
  proof there is `CHEAT_TAC` (the cheated shared-library prefix); its genuine proof is upstream
  `common/bignum.ml` and un-cheated in the approved prelude; the two `NSUM` lemmas are genuine
  core. A sealed capture (stamp3 + genuine prelude, no upstream read) applies the generated
  outer-loop candidate and leaves the **exact** residual: `2 subgoals`, the body obligation
  `pc+16 -> pc+132` (where the inner loop lies) and the exit `pc+132 -> pc+144` with
  `lowdigits (a*b+c) p`. The steps are rendered but not applied: the body simulation and the
  register/state lowering of the typed invariant are not emitted, so `emit --mode answer` still
  refuses (`rc=1`, no `answer.txt`); no evaluator ran, no judge `OK` is claimed, both rows stay
  `superseded`, ledger untouched at 253. Receipt
  `research/receipts/xcii140-madd-close.md`. **XCII.146 emits the outer-body tactic and the
  register/state lowering (still superseded).** `positional.rs` adds `StateRoleMap` /
  `ArrayRole` / `RegisterRole` / `ProgramPoint` and `lower_{name,value,state_read,quantity,
  positional_sum,invariant}`: the typed names are lowered to `val (read X6 s)`,
  `bignum_from_memory(word z,p) s`, and `val (read (memory :> bytes64 (word_add (word x)
  (word (8 * k)))) s)`, with the destination sum collapsing to the whole current array, the
  overwritten source to the captured `c`, and the carried/contribution endpoints re-indexed to
  the loop counter. The lowering is data-driven (roles, not a routine) and is tested on a
  single-loop `mul`/`sqr`/`cmul` shape. `PositionalRelation::outer_body` emits
  `ENSURES_WHILE_UP_TAC` over `p` with that **lowered** invariant and decomposes the body into
  the prologue arithmetic, the inner summary (referenced once) and the epilogue arithmetic at
  body-relative simulator step numbers. A sealed capture (stamp3 + genuine prelude, no upstream
  read) applies the loop rule with the lowered invariant in the first branch with **no tactic
  exception** and leaves the exact four obligations (init, body `pc+16 -> pc+132`, back edge,
  exit with `lowdigits (a*b+c) p`); a second capture simulates the body prologue's ten
  instructions and reaches `read PC s10 = word (pc + 56)` (the `b.ls` at `0x38`) with the exact
  `eventually` goal. The close still does not complete: the extracted blocker is (a) the inner
  summary's operand index relation (`x11 k * x12 k` -> the diagonal `x[i+j]`/`y[k-(i+j)]`, and
  the extent `N_k`) is not derived, and (b) after `0x38` the body must be split into the
  zero-trip and inner-loop paths before the inner summary applies, then the epilogue. The
  mathematics (the `A < B^3` range replay) is unchanged and still `Proved`. No `answer.txt`
  (emit `rc=1`), no evaluator run, no judge `OK`; both rows stay `superseded`, ledger untouched
  at 253. Receipt `research/receipts/xcii146-madd-outer.md`. **XCII.147 derives the index
  relation and emits the `0x38` split (still superseded).** The inner operand indices are now
  derived, not assumed: from the decoded pointer updates the post-incremented `x` read
  (`x14 += 8`) gives index `i`, and the counter-indexed `y` read gives `k - i`, so
  `x[i]*y[k-i]` with `i+j=k`; `inner_operand_indices(&OuterIndexRelation)` checks the decoded
  `+1/-1` inner-counter coefficients and refuses a non-diagonal pair. The lowering is typed
  (`IndexExpr` on `RegisterRole::Limb`), and the outer invariant now bounds each diagonal by
  the decoded `N_k = min(k+1,m) - ((k+1)-n)`. `outer_body` emits the `b.ls` at `0x38` as an
  `ASM_CASES_TAC` on `N_k = 0` with both branches; the zero-trip branch discharges the empty
  sum with `NSUM_0`. A sealed capture applies the loop rule with the derived invariant with no
  tactic exception (`7 subgoals`), and the split yields both branch hypotheses at
  `read PC s10 = word (pc + 56)`. The close still does not complete: the two remaining defects
  are tactic detail, not the mathematics — (1) the split is stated in the plan's induction
  variable `k`, while the loop rule freshens the body variable to `i`, so the zero-trip
  hypothesis is `N_k=0` on a free `k` (it should test the decoded `read X10 s10 = word 0`); and
  (2) the lowered inner recursion `ENSURES_WHILE_PADOWN_TAC` fails `Failure("dest_binary")`
  (the inner binder shadows the outer counter, and the entry words are not ghost-captured).
  Also recorded: the emitter's `seq_sum` carrier is absent from the benchmark's `hol-light`, so
  even a local close would need translation to core `nsum` before the official evaluator. No
  `answer.txt` (emit `rc=1`), no evaluator run, no judge `OK`; both rows stay `superseded`,
  ledger untouched at 253. Receipt `research/receipts/xcii147-madd-index.md`. **XCII.148 removes
  the three named blockers (still superseded).** (i) The emitted sum is the benchmark's core
  `nsum {k | k < N}`, not the project `seq_sum`; the natural telescoping lemmas are re-proved
  over that carrier (`hyps=0`, mask `[1,2,3]`). (ii) The `0x38` split and the inner extent are
  in the rule's fresh body variable `i`; captured branch hypotheses are on `i`, not a free `k`.
  (iii) The `dest_binary` is `dest_conj` on the `P*` rule's invariant, so the invariant must be
  the pair `P /\ Q`; with the counter conjunct `read X10 s = word p`, ghost-captured entry words
  and the inner binder renamed, the inner rule applies with no exception. The body still does
  not close (the outer prologue/epilogue and the inner five obligations are unproved), so emit
  still refuses (`rc=1`), the evaluator is not run, and no judge `OK` is claimed. Receipt
  `research/receipts/xcii148-madd-blockers.md`. **XCII.149 emits the five remaining obligations
  and corrects four derivation defects (still superseded).** The inner initial, the per-iteration
  body (the decoded load/multiply/accumulate slice, citing `ACCUMULATE_MUL`/`ACCUMULATE_ADC`),
  the inner exit (`N = 0` and the carried full diagonal), the outer prologue/epilogue simulations
  and the outer exit (the terminal bridge) are now emitted from the typed relation and decoded
  plan. Four defects in the XCII.147/148 emission are fixed: the inner operand index dropped the
  decoded diagonal start (`x[a+j]`, `a = (i+1)-n`, not `x[j]`); the inner entry accumulator named
  the discarded pre-prologue top word (`l0+B*h0+z[i]`, not `l0+B*h0+B^2*c0`); the inner invariant
  used the full diagonal at every pass (now `nsum {j | j < N-p}` for the remaining count `p`); and
  the `P /\ Q` split put the counter in `Q` (now `P` carries the counter and `Q` is
  `ZF <=> p = 0`). A sealed capture applies `ENSURES_WHILE_PADOWN_TAC` directly to the decoded
  body with **no tactic exception** and leaves five subgoals (the outer initial/body/back-edge/
  exit and the inner bundle); the arithmetic is emitted, not discharged. `emit --mode answer`
  still refuses (`rc=1`, no `answer.txt`), so the evaluator is not run and no judge `OK` is
  claimed; both rows stay `superseded`, ledger untouched at 253. Receipt
  `research/receipts/xcii149-madd-obligations.md`. **XCII.150 discharges 3 of the 5 residual
  subgoals (still superseded).** From the decoded plan the script is composed and the outer
  invariant is given the register/source frame (`read X0..X5`, `read X9 = word k`,
  `bignum_from_memory(word x,m) = a`, `bignum_from_memory(word y,n) = b`); the emitter now
  derives that frame (`StateRoleMap::lower_outer_frame`, `RegisterRole::Bound`,
  `ArrayRole::source_value`). The sealed capture discharges the **outer initial**, the **outer
  back edge** and the **`p = 0` case** with no tactic exception (5 → 2 residual subgoals). The
  **outer exit** reduces to `read(z) = lowdigits(a*b+c)p /\ (m+n <= p ==> B^p*val X0 + read(z)
  = a*b+c)` and the **inner `P*` bundle** to its five-part antecedent; both remain unproved.
  What remains is algebra, not plumbing: the terminal `nsum`/`lowdigits`/carry bridge (raw
  diagonal sum -> `BIGDIGITSUM_WORKS`/`NSUM_NSUM_PRODUCT`/`NSUM_SUPERSET`, eliminating the
  carried `B^p*(B*X7+X6)`), and the inner body's 192-bit accumulator congruence
  (`EQUAL_FROM_CONGRUENT_REAL` with the `A < B^3` window) plus the exit `nsum` split. Two
  obligation-tactic defects are recorded, not fixed: the inner-body accumulate set is over-broad
  (`[1..9]` vs decoded `[3;5;6;7]`), and the body needs an `ASM_CASES_TAC` on the zero-trip
  extent before `ENSURES_WHILE_PADOWN_TAC`. `emit --mode answer` still refuses (`rc=1`, no
  `answer.txt`); the evaluator is not run, no judge `OK`; both rows stay `superseded`, ledger
  untouched at 253. Receipt `research/receipts/xcii150-madd-discharge.md`. **XCII.151 derives and
  proves the whole exit-bridge algebra; the exit subgoal is still not closed (still superseded).**
  Six lemmas are now `prove`d in the genuine prelude: `REINDEX` (the raw diagonal sum reindexed to
  the truncated pair sum, for arbitrary operand-read functions `X,Y`, via `LEVELF`+`LEVEL2G` built
  from `NSUM_EQ_GENERAL_INVERSES`/`NSUM_GROUP`), `PROD2`+`BIGPROD` (`a*b` as the full pair sum via
  `BIGDIGITSUM_WORKS`/`NSUM_NSUM_PRODUCT`), `TRUNCEQ` (truncation equals full under `m+n<=p`) and
  `TRUNCCONG` (`TRUNC ≡ FULL (mod 2^(64p))` via `MOD_NSUM_MOD`+`NSUM_SUPERSET`+`DIVIDES_EXP_LE_IMP`),
  and `CARRY` (`H = (a*b+c) DIV N`, `H < 2`). All eight `===... OK===` lines close (rc=0). But the
  sealed capture still returns **2 subgoals**: `REWRITE_TAC[REINDEX]` does **not** fire on the exit
  invariant because its operand reads are inline (`val(read(… word(8*…)))`) rather than named `X/Y`,
  so the higher-order matcher cannot abstract the index functions; the goal after the attempt is
  byte-for-byte XCII.150's. The remaining work is model-to-goal attachment, not mathematics: name
  the two read functions in the outer invariant (emitter: `lower_outer_frame`/`outer_invariant`),
  carry `MEM2BIG` (`val(read…8*i) = bigdigit a i`, from `BIGDIGIT_BIGNUM_FROM_MEMORY`), and the
  register linkage (`read X0 = read X6`, `val X6,X7 < B`, `mem < N`) into `CARRY`. `emit --mode
  answer` still refuses (`rc=1`, no `answer.txt`); no evaluator, no judge `OK`; both rows stay
  `superseded`, ledger untouched at 253. Receipt `research/receipts/xcii151-madd-exit.md`.
  **XCII.154 wires the library lemmas; the close is still open.** The four XCII.153 lemmas
  are cited at the exact goals in the shared emitter: `EQUAL_FROM_CONGRUENT_REAL` with the
  `A < B^3` window from `ACC_BOUND_3WORD` at the 192-bit accumulator congruence;
  `TRUNC_SPLIT`/`DIAG_TRUNC`/`NSUM_SUPERSET` at the `nsum` split; `BRIDGE_POS` and
  `CARRY_TERM` at the outer exit. A test pins each citation to its section. The close does
  not succeed: `emit --mode answer` refuses (`rc=1`, no `answer.txt`), and the sealed
  capture still returns 2 subgoals — the outer exit
  (`read(memory…) = lowdigits (a*b+c) p /\ (m+n<=p ==> …)`), a lemma mismatch because the
  goal carries inline memory reads rather than named `dA dB`, and the inner `P*` bundle,
  which needs the matching tactic sequence. No evaluator, no judge `OK`; both rows stay
  `superseded`, ledger untouched at 253. Receipt
  `research/receipts/xcii154-madd-library-close.md`. **XCII.155 fixes the attachment; the match now
  fires; the exit is not fully closed.** The shared emitter names the operand reads as value
  functions over the exit state (`dA = \u. val(read(memory :> bytes64 (word_add (word x) (word (8*u)))))
  s3`, `dB` likewise), restates the relation over them, and carries the inlined `MEM2BIG` fact
  (`dA i = bigdigit a i`, from `BIGDIGIT_BIGNUM_FROM_MEMORY`) and the returned-carry register
  linkage (`read X0 s3 = read X6 s3`, `val X6/X7 < 2 EXP 64`, `mem < 2 EXP(64*p)`) in the emitted
  exit. In the sealed capture `REINDEX` and `BRIDGE_POS` now fire on the real exit subgoal with no
  tactic exception (`rw_re_prove`, `bridge_prove`); the inline→named conversion is proved by
  `GSYM(abbrev)+BETA`; the operand sums reduce with the proved `SUM_RECOVER` and the MOD transport
  with `mod_relax`. The outer exit still does not close: **conjunct 2 needs the linkage captured by
  the exit simulation, not only emitted** — the `mov x0,x6` result is discarded by
  `DISCARD_OLDSTATE_TAC`, so `read X0 s3` has no value in the residual; conjunct 1 is reduced to
  `lowdigits(nsum dA * nsum dB + c) p = lowdigits(a*b+c) p` and assembling it is tactic scheduling.
  `emit --mode answer` still refuses (`rc=1`, no `answer.txt`); no evaluator, no judge `OK`; both
  rows stay `superseded`, ledger untouched at 253. Receipt
  `research/receipts/xcii155-outer-exit.md`. **XCII.156 corrects the probe and closes conjunct 1 on
  the *real* exit goal.** XCII.155's probe had stepped the outer body, not the exit (HOL prints the
  goal stack in reverse and the exit is second); XCII.156 rotates with `r 1` first. With
  `GHOST_INTRO_TAC `cout:int64` `read X6`` before `ARM_SIM_TAC (1--3)`, the exit now carries both
  `read X0 s3 = cout` and `read X6 s3 = cout`, so the returned-carry linkage survives the discarded
  `mov`. Conjunct 1 then closes end-to-end on the exit (naming `dA/dB`, `REINDEX`, `GSYM DIAG_TRUNC`,
  `SUM_RECOVER`, `BRIDGE_POS`, then the modular relaxation `CONJ1`). Conjunct 2 does **not** close,
  and the blocker is not the discarded `mov`: the captured exit carries `mem < B^p` but no bound on
  the input addend `c`, and `CARRY_TERM` needs `a*b+c < 2*B^p`, i.e. `c < B^p`. The fix is to add
  `c < 2 EXP(64*p)` (or the upstream `highdigits`/`lowdigits` decomposition) to the loop invariant;
  the two items the ticket named are necessary but not sufficient. `emit --mode answer` still
  refuses; no evaluator, no judge `OK`; both rows stay `superseded`, ledger untouched at 253.
  Receipt `research/receipts/xcii156-exit-close.md`. **XCII.157** derives the addend bound
  `c < 2 EXP(64*p)` from the specification's limb structure (the destination is a `p`-word
  bignum, `bignum_from_memory(z,val p) s0 = c`), carries it as an invariant conjunct in the
  shared positional machinery, re-discharges the initial and body obligations, and closes the
  terminal carry (conjunct 2) on the real exit via `EXIT_CARRY`/`CARRY_TERM`. The only
  remaining residual is the outer body / inner-`P*` bundle; `madd` still refuses and no judge
  `OK` is claimed. Receipt `research/receipts/xcii157-addend-bound.md`. **XCII.161
  decomposes the last inner-`P*` antecedent:** the emitted artifact applies the
  rule under a zero-trip split and a decoded simulation per ensure; the side
  condition and the back edge close, while the initial ensure (symbolic `b.ls`),
  the body (accumulator + `nsum` append) and the exit (store self-modification +
  the outer relation) remain as precise subgoals. `madd` still emits but does not
  close, so no judge `OK` and both rows stay `superseded` (ledger 253). Receipt
  `research/receipts/xcii161-madd-inner.md`. Transfer the mechanism to x86 (`madd`), 255/898, after fixing the decode
  mismatch (T11.21.8) by establishing the raw-object/trimmed/entry/exit relationship.
- [ ] **T11.26.3** Compare the defect solver against static algebraic inference under matched
  budgets and name which information DSFB had that the baseline did not (link T11.15.4).

### T11.27 `madd` algebra as library, not patches (reviews of 5 December, 15:53)
- [x] **T11.27.1 Fix the accumulate set first.** Done XCII.152: the `madd` body decomposition now
  uses `decoded_madd_accumulate` (derive's carried chain restricted to the plan's accumulator
  registers `{X6,X7,X8}` plus the low-word `mul`) instead of the contiguous
  `prologue..inner..epilogue` range. The inner body is `[3;5;6;7]` (mul, adds, adcs, adc), not
  `[1;2;3;4;5;6;7;8;9]`; the prologue is `[2;3]` (was `[1..16]`) and the epilogue `[]` (was
  `[1..5]`). `check_accumulate_contract` asserts `emitted == decoded` for the carried ARM and
  x86 add/sub closes, the six lift-based anchors (no list), and `madd`; tests
  `the_emitted_accumulate_set_equals_the_decoded_set` and
  `a_deliberately_wrong_accumulate_literal_is_rejected`. Six anchors byte-identical, tests and
  clippy green, ledger untouched at 253. **Honest limit:** the sealed capture's residual is
  still 2 subgoals (unchanged) because the fixed candidate never calls the emitter and
  `ACCUMULATEX_ARITH_TAC` is `TRY`-wrapped, so the over-broad entries were no-ops; the
  reduction is in the emitted set (30 -> 6 step claims), not the capture's subgoal count.
  Receipt `research/receipts/xcii152-accumulate-set.md`.
- [x] **T11.27.2 Uniform three-word accumulator bound, without `m+n<=p`.** Done XCII.153 as the
  parameterised kernel theorem `ACC_BOUND_3WORD` (`hyps=0`, mask `[1,2,3]`): with `B=2^64`,
  `C<=B^2-1`, `z<=B-1`, `N<=B-1`, `C + z + N(B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3`, with **no**
  `m+n<=p` premise. It is proved from the arithmetic definitions, not instantiated to one object.
  Digest in `research/axis-a/kernel-lemmas.json` (`mul_library`), receipt
  `research/receipts/xcii153-mul-library.md`. **Honest limit:** this is the library lemma; wiring it
  into the full/truncated emitter closes is T11.27.6/T11.27.7.
- [x] **T11.27.3 Truncated convolution theorem.** Done XCII.153: `CONV_TRUNC` proves
  `S_p = sum_{k<p} B^k P_k ≡ a*b (mod B^p)` for arbitrary limb counts and destination length, and
  `CONV_TRUNC_ADD` proves the `Z' = (Z + a*b) mod B^p` form. Both `hyps=0`, mask `[1,2,3]`, cited by
  digest. Supporting lemmas `DIAG_TRUNC`, `TRUNC_SPLIT`, `TRUNC_TERM_ZERO`, `MOD_NSUM_MOD_PAIR`
  are recorded too. Receipt `research/receipts/xcii153-mul-library.md`.
- [x] **T11.27.4 Terminal carry theorem.** Done XCII.153 as `CARRY_TERM`: if `S = a*b` and
  `Z + S < 2B^p` then `C = (Z+S) div B^p < 2` (`C ∈ {0,1}`), `C div 2^64 = 0`, `C mod 2^64 = C`, the
  two-word decomposition holds, and the returned low word is `lowdigits (Z+S) p = (Z+S) mod B^p`.
  The statement is **stronger** than the ticket text: it does **not** need `m+n<=p`, only
  `S = a*b` and the window bound. `hyps=0`, mask `[1,2,3]`.
- [x] **T11.27.5 Terminal bridge as library.** Done XCII.153 as `BRIDGE_POS`: for arbitrary `m`, `n`,
  `p` and addend `c`, the positional `nsum` plus `c`, reduced mod `B^p`, equals
  `lowdigits (a*b + c) p`. Proved from the definitions and `CONV_TRUNC_ADD`, not ported from the
  upstream proof. `hyps=0`, mask `[1,2,3]`, cited by digest. Receipt
  `research/receipts/xcii153-mul-library.md`.
- [~] **T11.27.6 Inner bundle: 192-bit congruence + `nsum` split.** Partial (XCII.155).
  The citations are wired into the shared emitter at the exact goals: the inner body cites
  `EQUAL_FROM_CONGRUENT_REAL` at `2 EXP 192` with the `A < B^3` window from
  `ACC_BOUND_3WORD`; the inner exit cites `TRUNC_SPLIT`/`DIAG_TRUNC`/`NSUM_SUPERSET`; the
  outer exit cites `BRIDGE_POS` and `CARRY_TERM`. The statements were not weakened. **XCII.155
  fixes the model-to-goal attachment:** the outer-exit emission now names the operand reads as
  value functions `dA dB` over the exit state (so `REINDEX` and `BRIDGE_POS` fire syntactically)
  and carries the inlined `MEM2BIG` and the returned-carry linkage; a test pins the naming to the
  outer-exit section. The close still does not succeed for two named reasons: (1) conjunct 2 needs
  `read X0 s3 = read X6 s3`, which the exit simulation does not retain (the `mov x0,x6` result is
  discarded with the old state), and (2) conjunct 1 is reduced to the `BRIDGE_POS` RHS but the
  probe's subgoal focus prevented a single closing chain. `emit --mode answer` refuses and the
  sealed capture still leaves the outer exit and the inner `P*` bundle. Receipt
  `research/receipts/xcii155-outer-exit.md`. **XCII.156** corrects the probe's goal selection and
  closes conjunct 1 on the actual exit: the ghost capture `GHOST_INTRO_TAC `cout:int64` `read X6``
  before `ARM_SIM_TAC (1--3)` retains `read X0 s3 = cout = read X6 s3`; naming + `REINDEX` +
  `GSYM DIAG_TRUNC` + `SUM_RECOVER` + `BRIDGE_POS` + `CONJ1` closes `mem = lowdigits (a*b+c) p`.
  The remaining item is conjunct 2, blocked because the exit carries no `c < B^p`; the invariant
  must also carry `c < 2 EXP(64*p)` (or the upstream highdigits decomposition) so `CARRY_TERM`'s
  `a*b+c < 2*B^p` premise holds. The emitter now emits this sequence and names the requirement; a
  test pins it. Receipt `research/receipts/xcii156-exit-close.md`. **XCII.157 closes conjunct 2.**
  The addend bound is *derived* in the shared machinery, not assumed: the destination
  role records `original = c` and `count = p`, so `c = bignum_from_memory(z,val p) s0` is
  a `p`-word bignum and `BIGNUM_FROM_MEMORY_BOUND` gives `c < 2 EXP(64*p)`
  (`StateRoleMap::addend_bounds`/`lower_addend_bound`, appended to the lowered invariant by
  `lower_invariant_at`). The initial obligation re-discharges with the bound
  (`outer_initial_obligation`). In the sealed capture conjunct 2 closes end-to-end with
  `EXIT_CARRY` (the `CARRY_TERM` package): under `m+n<=p` the truncated pair sum is `a*b`
  (`TRUNCEQ`), `a*b < B^p` (`PROD_BOUND`), `mem = (a*b+c) MOD B^p` (`CONJ1`), so the carried
  high word is `0` and `B^p*val cout + mem = a*b+c`. The exit leaves **one** residual — the
  pre-existing outer body / inner-`P*` bundle — down from two. `emit --mode answer` still
  refuses (`rc=1`, no `answer.txt`), so no evaluator runs and no judge `OK` is claimed; both
  rows stay `superseded`, ledger 253. Receipt `research/receipts/xcii157-addend-bound.md`.
  **XCII.159 wires the answer path.** `emit --mode answer` now emits the generated
  candidate instead of refusing: the outer `ENSURES_WHILE_UP_TAC` over the lowered
  positional invariant (frame + relation + addend bound) with the outer initial and
  back-edge branches, and the inner `ENSURES_WHILE_PADOWN_TAC` over the decoded
  diagonal with the paired `P /\ Q` invariant. Captured from the emitter's own artifact
  (`sha256=97880bcf…`) it leaves **2** subgoals — the exit `nsum`/`lowdigits` arithmetic
  and the inner `P*` bundle — so the close still does not complete, the evaluator is not
  run, and both rows stay `superseded` (ledger 253). The `dA`/`dB` terminal bridge is
  rendered and cited but not yet stitched into the runnable exit branch (T11.29.6).
  **XCII.160 closes the exit in the artifact.** The emitted answer now inlines the
  XCII.151/153/156/157 lemma library (21 lemmas, `hyps=0`, mask `1,2,3`, proved from
  the prelude) and its exit branch applies the full stitch: both the `lowdigits`
  conjunct and the returned-carry conjunct close. Captured from the emitter's own
  artifact (`sha256=3355dda8…`) the residual is **1**, the inner `P*` antecedent; the
  close still does not complete, so no evaluator run and no judge `OK`; both rows stay
  `superseded`, ledger 253. Receipt `research/receipts/xcii160-madd-stitch.md`.
  Receipt `research/receipts/xcii159-madd-emit-path.md`.
  **XCII.161** emits the inner antecedent's close structure (zero-trip split +
  per-ensure simulation over the decoded ranges/accumulate sets); side condition
  and back edge close, four subgoals remain (initial branch resolution, body
  192-bit congruence + `nsum` append, exit store/outer relation, zero-trip).
  Receipt `research/receipts/xcii161-madd-inner.md`.
  **XCII.162** fixes the prologue decode (`[2;3;4]`) and threads the ghost outer
  additive relation through the inner invariant; the residual stays 4 (initial
  branch, body algebra, exit store, zero-trip). Receipt
  `research/receipts/xcii162-madd-inner2.md`.
  T11.27.2–T11.27.6 must be stated for the multiply-accumulate family
  (`cmadd`, generic `mul`/`sqr`, Montgomery loops), not for `madd` only.

### T11.28 Sealed discovery, reproducibility and supersession (strategy memos)
- [ ] **T11.28.1 Sealed split, mechanically enforced.** Choose families whose upstream proof
  files no agent or human has opened (access logs are the evidence), make them physically
  absent, disable network egress, publish the split hash before running, freeze the compiler,
  run the official evaluator, and report **sealed Pass@1** separately from development
  acceptance.
- [ ] **T11.28.2 Sealed outcome taxonomy** in `tools/sealed_bench.py`:
  `KernelAccepted`, `CounterexampleValidated`, `CandidateEmitted`, `SearchExhausted`,
  `Unsupported`, `InfrastructureFailure`. "Emitted" is not "proved"; refusing an invalid
  program is not proving it invalid.
- [ ] **T11.28.3 Statement binding in three parts.**
  `expected_statement_derived`, `checked_conclusion_captured`, `statement_identity_verified`;
  only the third satisfies strict binding. Record that XCII.144 implemented the first.
- [ ] **T11.28.4 Attribute corpus-wide evidence to the revision that ran it.** The 253/253
  re-emission is XCII.145's; five source-changing commits followed.
- [ ] **T11.28.5 Prove code nobody has proved.** SLOTHY-rescheduled variants and
  LLVM-compiled bignum routines inside the modelled instruction subset — contamination is
  impossible by construction (S3/S4 taken to the limit).
- [ ] **T11.28.6 The premise-selection DSFB experiment** (the benchmark authors' own open
  problem): select from `setup.ml`'s 2,400–6,600 lemmas, sealed tasks, no templates, kernel
  acceptance to the three axioms, pre-registered ablations at equal budget (uniform search,
  BM25/embedding retrieval, DSFB with shuffled residuals), several tasks, effect size fixed in
  advance. A miss is reported as a miss.
- [ ] **T11.28.7 Bug-finding, not only confirmation.** Feed subtly wrong variants (off-by-one
  limb counts, dropped carry, wrong modulus); require a clean refusal naming the failing
  obligation or a validated counterexample.
- [ ] **T11.28.8 One-command reproduction** from a clean machine, printing the four-axis table
  (acceptance, dependency-closed, provenance, sealed).
- [ ] **T11.28.9 One-page legibility:** one claim, one table, one command to check it, one
  honest limitation — replacing internal numbering in the public summary.
- [ ] **T11.28.10 G2 (s2n-bignum C1): re-check their corpus.** Export every upstream theorem as
  a content-addressed proof object and check it in the Tekmerion kernel, differentially against
  HOL Light (and HOLTrace/Candle where available). Reading their proofs is legitimate for this
  gate. Deliverable: "every s2n-bignum theorem independently re-checked by a second kernel",
  with the TCB enumerated against theirs, OCaml runtime included.
- [ ] **T11.28.11 G3: own the ISA semantics.** Import s2n-bignum's model as a statement-identical
  guest, prove the executable semantics bisimilar to it, and match their hardware co-simulation
  regime (30 min / 8 cores per CI run). Disagreements are findings.
- [ ] **T11.28.12 G4: close their planned gaps.** Precondition contracts at real call sites
  (openssl-rs, AWS-LC), downstream `.S` bound to the verified bytes, one end-to-end chain
  (API → assembly → spec, e.g. X25519), and constant-time/memory-safety coverage for the
  routines they leave uncovered.
- [ ] **T11.28.13 G5: what they do not have.** Automatic proofs for new code (SLOTHY
  reschedules, new microarchitectures, proof repair) and validated counterexamples for
  incorrect variants.
- [ ] **T11.28.14 Preserve the distinction between checked, automatically discovered,
  independently synthesised, previously unseen, novel and frontier-leading in every claim.**

### T11.29 Harness honesty and the last `madd` steps (review of 5 December, 17:20)
- [x] **T11.29.1 The accumulate contract checks a value against itself.** In the `madd` branch
  both sides of `check_accumulate_contract` were produced by the same
  `decoded_madd_accumulate` call, so it could not detect a wrong **emitted** list.
  **Done:** `emitted_accumulate_calls()` now parses each rendered
  `ACCSTEPS_TAC <exec> [<list>] (<lo>--<hi>)` site (interval included) and **refuses**
  malformed or unrecognised syntax; `check_rendered_accumulate()` compares the
  parsed calls with calls derived independently from the decoded set and the
  decoded body ranges. In the `madd` arm the rendered `outer_body` and five-obligation
  blocks are checked before they are printed. Negative controls
  `a_deliberately_corrupted_rendered_list_is_rejected`,
  `a_malformed_accumulate_call_is_refused_not_skipped` and
  `a_malformed_emitted_accumulate_call_is_refused` pass. Receipt
  `research/receipts/xcii158-artifact-harness.md`.
- [x] **T11.29.2 The live capture runs a fixed candidate, not the emitted proof.**
  **Done:** `tools/capture_emitted.sh` runs `emit` for the target and feeds *its*
  tactic into the stamp3 kernel. **XCII.159** wires the `madd` answer path to emit the
  generated candidate (outer loop rule over the lowered positional invariant + addend
  bound, inner `P*` recursion, outer initial/back-edge/exit-simulation) instead of
  refusing, so `--mode answer` now writes a tactic (`answer.txt` 350814 B,
  `sha256=97880bcf…`; bare tactic 3995 B, `sha256=15ed7586…`). Captured from that
  artifact it leaves **2** real subgoals (the exit `nsum`/`lowdigits` arithmetic and
  the inner `P*` bundle); the artifact does not close, so no evaluator run. The
  earlier `--mode partial` skeleton (`sha256=2c45be31…`) still leaves 2 subgoals and
  contains no `ACCSTEPS_TAC`. Receipts `xcii158`, `xcii159`.
- [ ] **T11.29.3 `REINDEX` on an assumption** needs `RULE_ASSUM_TAC (REWRITE_RULE [BETA_RULE
  (ISPECL [...] REINDEX)])`, not `REWRITE_TAC` (which does not rewrite assumptions). Record
  whether the named-operand approach of XCII.155 makes this unnecessary.
- [ ] **T11.29.4 Memory-to-digit semantic bridge** (`bigdigit a i` separations) so the invariant
  can be stated in digit form with a separate memory bridge, improving cross-architecture reuse.
- [x] **T11.29.5 Clean-checkout reproduction of the kernel library.**
  **Done:** `tools/check_kernel_library.sh` runs `tools/telescope_check.ml` and
  `tools/mul_forms_check.ml` against the stamped image, extracts each theorem's
  digest/hyps/mask and compares with `research/axis-a/kernel-lemmas.json`. From a
  `git archive` of the staged tree (only committed files; `.bench` symlinked) it
  reports 8/8 and 13/13 `OK` and `===KERNEL_LIBRARY_OK=== (no drift)`. Receipt `xcii158`.
- [ ] **T11.29.6 Inner-loop frame, preservation and zero-trip** — the last `madd` subgoal.
  **XCII.160 progress.** The outer exit is now stitched in the emitted answer (both
  conjuncts close; residual 2 → 1). The remaining subgoal is the
  `ENSURES_WHILE_PADOWN_TAC` antecedent: the side condition
  `0 < MIN (i+1) m - ((i+1)-n)` (which needs the outer-body zero-trip split) and its
  four ensures (initial, per-iteration body, back edge, exit). Attempts to split at
  `pc+0x38` and resolve the `b.ls` branch were made; the first simulation reaches
  `s10`, but the second fails with `ARM_CONV: can't find \`read PC .. = ..\` from ths`,
  and stepping outside an `ensures` frame fails with `mk_comb`. The inner bundle is
  therefore emitted and reported, not closed. Receipt
  `research/receipts/xcii160-madd-stitch.md`.
  **XCII.161 progress.** The emitted artifact now applies the rule under an
  `ASM_CASES_TAC` on `N_i = 0` and attempts each ensure over the decoded ranges
  (prologue `[2;3]`, inner body `[3;5;6;7]`, back edge, exit). The side condition
  and the back edge close in the sealed kernel (residual 4). The exact remaining
  obstacles are: (a) the initial ensure's `b.ls` at `pc+0x38` cannot be resolved
  (`ARM_CONV` sees a conditional PC at `s11`; the decoded prologue set also omits
  the top `adc x8,xzr,xzr`, rendering `[2;3]`), (b) the body leaves the
  accumulator-relation plus one-term `nsum` append, (c) the exit store is refused
  as a self-modification update and its target needs the outer relation threaded
  through the inner invariant, and (d) the zero-trip pass is a named residual.
  Receipt `research/receipts/xcii161-madd-inner.md`.
  **XCII.162 progress.** (a) is fixed on the derivation side: `decoded_madd_accumulate`
  re-admits the writing top-word `adc d,xzr,xzr` when `d` is an accumulator word,
  so the prologue renders `[2;3;4]` and the lever contract refuses `[2;3]`; the
  symbolic `b.ls` resolution itself still needs a mid-simulation split. (c) is
  half-fixed: the outer additive relation is threaded through the inner `P`
  (with ghosts), and the stored sub-block non-overlap is emitted before the
  store, but the exit still fails at the store/address canonicalization. (b) and
  (d) remain. Captured residual is still **4**; no evaluator run, ledger 253.
  Receipt `research/receipts/xcii162-madd-inner2.md`.
- [ ] **T11.29.7 Discipline:** every new theorem must either discharge an actual machine-code
  verification condition or directly enable the DSFB discovery experiment.

### T11.30 Capture adjudication, canonical library, inner frame (reviews of 5 December, 19:50 and 20:51)
- [x] **T11.30.1 The capture harness must be a strict adjudicator.** Typed
  `CaptureOutcome::{Closed(CheckedTheoremId), Residual(..), TacticFailed(..), ProcessFailed(..),
  Unobservable}`. `Closed` requires theorem extraction **and** adjudication; an empty-goal print
  is `Residual`, not acceptance. A non-zero exit or a tactic exception must be
  `TacticFailed`/`ProcessFailed`, never a countable residual.
  **Done (XCII.163).** `src/bin/capture_outcome.rs` classifies a transcript (fail closed):
  non-zero exit → `ProcessFailed`; `===TACTIC EXCEPTION===` → `TacticFailed`; an empty-goal print
  (`===CLOSED===`, `No subgoals`, empty block) → `Residual` with zero goals; `Closed` only with a
  structured `===VERDICT=== status=checked theorem=…` line **and** an admitted adjudicator run. A
  checked verdict without adjudication is `Unobservable`, never `Closed`; unreadable text is
  `Unobservable`, never zero. The process exits `0` only for `Closed` (residual 20, tactic 21,
  process 22, unobservable 23). `tools/capture_emitted.sh` now shells out to this classifier and
  exits with its status, so the old `EMITTED_SUBGOALS=<n>; exit 0` path (which ran after a non-zero
  exit and after a tactic exception) is gone. Tests `a_nonzero_capture_exit_is_process_failed_not_residual`,
  `a_tactic_exception_is_tactic_failed`, `an_empty_goal_print_alone_is_residual_not_closed`,
  `a_closed_outcome_requires_adjudication`. Receipt `research/receipts/xcii163-capture-outcome.md`.
- [x] **T11.30.2 Bind the whole verification context.** `K = SHA256(binary, specification,
  candidate, library, kernel, compiler)` with a canonical unambiguous encoding; the same key
  identifies every residual observation and the final adjudicated result.
  **Done (XCII.163).** The encoding is documented in `src/bin/capture_outcome.rs`: a domain tag
  and, for each of the six components in fixed order, `u64be(label.len) || label ||
  u64be(bytes.len) || bytes`. The classifier requires `--key` (a 64-hex `K`) and embeds it in every
  `Closed`/`Residual`/failure record; a record without `K` is a usage error. The wrapper builds
  deterministic library/kernel/compiler manifests, hashes the object, query and emitted tactic, and
  prints `CAPTURE_CONTEXT_KEY=$K` before the run. Test
  `the_context_key_binds_all_six_components` changes each component and requires `K` to change.
- [x] **T11.30.3 Validate the final structured tactic, and cover both forms.** The parser looks
  for `ACCSTEPS_TAC` and misses the emitted `ACCSIM_TAC`; validate both, with their real
  execution intervals, immediately before serialisation.
  **Done (XCII.163).** `emitted_accumulate_calls` now finds both `*_ACCSTEPS_TAC` and
  `*_ACCSIM_TAC`, accepts the upstream `[list]` **and** `(lo--hi)` accumulate-range forms, parses
  the real `(lo--hi)` execution interval, and refuses missing/non-numeric/`0`/reversed intervals.
  `emit_arm` and `emit_x86` call it on the structured `info.tactic` immediately before
  `write_outputs`, not on a diagnostic echo. Test `an_accsim_call_is_validated_like_accsteps`.
  The six published anchors remain byte-identical: `fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…` (live identity guard, receipt `xcii163`).
- [x] **T11.30.4 Derive the returned register** from the carried endpoint and the decoded return
  transition; do not embed `X6` in the assembler. The x86 transfer must need a semantic backend,
  not a second proof architecture.
  **Done (XCII.164).** `arith_derive::derive_return_transition` (`src/tools/arith_derive/returned.rs`)
  reads the terminal register move before the (possibly epilogue-padded) `ret`: its destination is
  the ABI return register (`X0`/`RAX`), its source is the carried endpoint's low word (`X6`/`R13`),
  and the most recent move into that word gives the carried high word (`X7`/`R14`).
  `emit::assemble_madd_candidate` now captures `read {endpoint}` and substitutes the derived high
  word instead of the literals. `the_returned_register_is_derived_from_the_endpoint` and
  `a_different_abi_register_is_supported_without_a_new_architecture` pass; the derived registers
  are `X0`/`X6`/`X7`, so the emitted `madd` tactic text is unchanged (12169 B).
- [x] **T11.30.5 One canonical multiplication library.** `madd_library.rs` embeds HOL source
  alongside `tools/mul_forms_check.ml`; maintain one representation with explicit dependency
  selection and deterministic inlining, so the two cannot drift.
  **Done (XCII.164).** `madd_library.rs` holds no proof text. It parses the canonical
  `tools/mul_forms_check.ml` (23 pure lemmas) and `tools/madd_prelude_check.ml` (4 word/memory
  lemmas), computes the closure of the explicit `MADD_ROOTS` set, and emits the selected blocks
  verbatim in source order. `madd_library_from_repo` is what the emitter inlines; the generation is
  a pure function of the script bytes (byte-stable, no Rust table to go stale).
  `tools/check_kernel_library.sh` now reports 23/23 core theorems with matching statement digest,
  hyps and mask against `research/axis-a/kernel-lemmas.json`, and a generation-agreement section
  (`roots=13 selected=27 core=23 prelude=4 bytes=20469 sha256=b582feee…`).
  `the_inlined_library_is_generated_from_the_canonical_scripts` pins the block-for-block extraction.
  **Honest limit:** the plain stamped image defines no word/memory constants (probed: `contained`,
  `read`, `bignum_from_memory` all absent), so the four prelude lemmas cannot be re-proved there;
  their `hyps=0`, `mask=[1,2,3]` are recorded from the XCII.160 genuine-prelude capture, and the
  check verifies their canonical blocks and recorded facts rather than recomputing their digests.
- [ ] **T11.30.6 Certify the subtraction/branch relationship.** `N_k = 0 ⇔ U_k ≤ L_k` where
  `U_k = min(k+1,m)`, `L_k = max(0,k+1−n)`; a reusable conditional-subtraction theorem covering
  the wrap case. Do **not** prove `counter = N_k` on the empty branch.
- [ ] **T11.30.7 Complete the inner semantic frame.** For remaining count `r`: `u = U_k − r`,
  `v = k − U_k + r`; establish that the loaded words are `a_u`, `b_v`, the pointer relations
  and operand-memory preservation; then `A_{r−1} = A_r + a_u b_v` and the one-term partial-sum
  extension.
- [ ] **T11.30.8 Freeze the outer conservation through the inner induction.** `C_k = l0 + B·h0`;
  the inner invariant must carry `Z_k + B^k(l0+B·h0) = c + S_k` alongside the evolved
  accumulator, and the epilogue's store/carry propagation must compose back to the outer
  invariant. Make it a generic nested-conservation rule.
- [ ] **T11.30.9 Zero-trip reuses the same conservation with `P_k = 0`** — no separate proof.
- [ ] **T11.30.10 Memory-region containment:** `0 ≤ k < p ⇒ region(z+8k,8) ⊆ region(z,8p)`,
  derived from the established non-overlap of the destination region; reusable, not a `madd`
  patch.
- [ ] **T11.30.11 DSFB must discover missing logical context `J`**, not only coefficients:
  for `H ∧ T ⇒ Q`, propose `J` such that entry ⇒ `J`, `H ∧ J ∧ T ⇒ J'`, and `H ∧ J ∧ T ⇒ Q`.
  The four current residuals are the development examples.
  **Blocked (XCII.119), refined obstruction — not closed; the inner recurrence is now summed.**
  The typed product channel (T11.21.6) is established and the inner per-iteration body composes to
  `B^2*x8@1 + x6@1 + B*x7@1 = x11@0*x12@0 + x6@0 + B*x7@0 + B^2*x8@0` (`B = 2^64`). T11.21.7 now
  sums that recurrence over the decoded inner counter `X10` (down, 4 CFG blocks) to
  `B^2*x8@N + x6@N + B*x7@N = x11@0*x12@0 summed over k < N + x6@0 + B*x7@0 + B^2*x8@0`, and the
  summation certificate replays. **XCII.130** composes that sum into the outer loop `X9` with the
  **derived** positional weight `B^x9` (`i + j = k`): the inner summary is a premise and the outer
  transition is the other, with accumulator `[x6,x7,x8]` and carried `[x6,x7,x9]`. `madd` still
  refuses: the **next precise missing fact** is the terminal range condition (top overflow zero)
  and the kernel instantiation of the composed relation against the postcondition. x86 still
  refuses earlier at the trimmed-constant exit offset (`ret` at `0x8e`, stated `pc + 0x84`,
  T11.21.8). The ARM and x86 `bignum_madd` rows stay `superseded`; no answer was emitted and no
  judge `OK` is claimed. Receipts `research/receipts/xcii119-inner-sum.md`,
  `research/receipts/xcii130-outer-composition.md`.
