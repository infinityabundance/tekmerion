# TODO — Tekmerion (active open work)

Status: `[ ]` todo · `[~]` in progress · `[!]` blocked (done items are archived)

Rule: an item is done when its acceptance criterion is met with a receipt, not when it
looks finished. This file contains only active open work (T11.118–T11.138).

- Full open backlog by milestone: `research/todo-open/`
- Finished work archive by milestone: `research/todo-archive/`
- Generated index (every id -> status, source, receipt/evidence):
  `research/todo-index.md` / `research/todo-index.json`
- Size lint: `target/debug/todo_lint --root .` (fails above 100 KB)

## T11.136 — Final review intake 2026-12-23 (all outstanding review asks)

Priority order: hold new feature work until `tomont_p384` has a verdict or exact reproduced blocker; complete existing TODO and review asks sequentially. Each item is done only with a receipt and command output.

- [ ] **T11.136.1 (P0) Two-value offset rewrite before elimination and quotient/remainder columns.** Rewrite integer atoms whose certified range spans `[a,a+1]` as `lo + b` before elimination (quotient-calculus certificate where applicable) so `b` enters general elimination and branches are not spent first; split only if `b` cancels. Include quotient/remainder columns (`rem_32`, `quo_32`) in root/per-split elimination; test offline on branch-33 dump (`rem_32(sum_s157)`/`quo_32(sum_s157)` left) before a live run. *Acceptance:* generic implementation/tests + offline dump result + receipt.
  *Progress:* landed; details in `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`; box open.
- [ ] **T11.136.2 (P0) Default refusal dumps, fresh private witness, and live development target.** Make every bridge refusal write a bounded refusal dump by default (safe path guard, no protected paths). Run `dev_real_p384` then development `tomont_p384` (timeout well above 2800 s, `tools/cap.sh`); record actual kernel verdict or exact blocker. Correct partial-run tree reporting: 33 vs 59 are branches reached by incomplete runs, not totals; per-branch ~48 s -> 74 s, no collapse. *Acceptance:* implementation/tests + actual run outputs + receipt; no partial-total comparison.
  *Progress:* landed; details in `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`; box open.
- [ ] **T11.136.3 (P0) Port-closure small fixes and explanations.** Fix the two `DSFB` receipt-lint offenders (`CHANGELOG.md`, `SOUNDNESS.md`) so `receipt_lint .` is clean; record full-suite total after repairs; explain `protected_changed=True` in coverage-frontier-metamorphic receipt (test mutation vs protected-path edit). *Acceptance:* lint 0, full-suite total, receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.4 (P0) OTS target mismatches and stamped snapshots.** Identify the two mismatches (`research/axis-a/sealed-reserve.json.ots`, `research/sealed/reserve-populations-v4-eligibility.json.ots`), recover exact stamped versions from git history as read-only snapshots, verify anchors, require later changes in newly stamped files, explain preregistration impact. *Acceptance:* snapshots/check/tests/receipt.
  *Progress:* landed; details in `t11_136_4_6_10_ots_prereg_reachability.md`; box open.
- [ ] **T11.136.5 (P0) Repair the 11 drifted dev rows before citing scaling.** Regenerate/settle `montmul` n4..n9, `cmul` n6/n9 (arm+x86), and `madd` n4 via sanctioned tooling so the census reaches 55/55 reemitted (or name exact blockers); do not cite stale montmul scaling until repaired. Label widths 4..9 "hand-guided" (committed OCaml helpers, not Rust emitter); census reads "never emitted", not "drifted"; do not port hand-written OCaml strategies (decision 0038); use the mod-p solve (T11.137.2) path. *Acceptance:* census check, regenerated rows, tests/receipt.
  *Progress:* 48/55 reemitted; blockers in `t11_136_5_9_dev_rows_and_cgroup_workers.md` and T11.137.3; box open.
- [ ] **T11.136.6 (P0) Freeze attempt-2 preregistration history and reproducibility.** The attempt-2 builder/fixture must use digests recorded at the time; restore historical expected hashes so future source edits cannot move the past preregistration. The hash differs because the document hashes git-ignored `.bench/` files and local binaries: use recorded digests (as for attempt 2), commit small inputs, audit other `.bench/` dependencies. *Acceptance:* builder/fixture/tests/receipt + audit.
  *Progress:* landed partially; details in `t11_136_4_6_10_ots_prereg_reachability.md`; `.bench/` audit open; box open.
- [ ] **T11.136.7 (P0) Fixture refresh requires a written reason per file.** Add a native refresh command/tool requiring a non-empty written reason per refreshed fixture, use it for the five refreshed fixtures, fail closed without reasons. *Acceptance:* tool/tests/process docs/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.8 (P0) Trust-guard change audit and refusal rerun.** Explain why the preregistration hash moved (`sealed_clean_capture.rs`/`library_trust_guard.rs`): record the change or confirm no trust-guard edit, line for any `library_trust_guard` change, rerun tests proving sealed trust refusal holds. *Acceptance:* audit/diff/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.9 (P0) Cgroup per-child worker memory limits, not RLIMIT_AS.** Replace the 1 GiB per-worker `RLIMIT_AS` isolation with validated cgroup v2 per-child `memory.max`/`memory.swap.max=0` enforcement (or exact validated mechanism), allow heavy jobs to request higher caps under the aggregate budget, and keep fail-closed isolation. *Acceptance:* implementation/tests/measured peak/receipt.
  *Progress:* landed; details in `t11_136_5_9_dev_rows_and_cgroup_workers.md`; box open.
- [ ] **T11.136.10 (P0) Reachability excludes spent ids; rehearse untouched p521.** Exclude spent/development-exposed targets (`arm.bignum_tomont_p384`) from reserve entrypoint eligibility; add a private same-shape rehearsal record for untouched `arm.bignum_tomont_p521` without protected probing; update tests/receipt. *Acceptance:* audit/tests/rehearsal/receipt.
  *Progress:* landed; details in `t11_136_4_6_10_ots_prereg_reachability.md`; box open.
- [ ] **T11.136.11 (P0) Rename unfamiliar-implementation success to private-corpus success.** Update metric/report/schema/tests/docs so `private_corpus_success` is used and outside sealed success remains 0; remove any implied external generalisation claim. *Acceptance:* report/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.12 (P0) Theory-exploration discovery labelling and real branch combinations.** Relabel `weighted_carry_telescope` as "generalised from constructed examples", not discovered; anti-unify real elimination row combinations from branch 53 and other branches instead of fixtures; if power-of-2^64 weighting emerges, log it as discovered; grow the corpus well past 5 programs before making transfer claims; record HOL replay as the blocker for using the native induction check as a kernel theorem. *Acceptance:* report/log/corpus/tests/receipt.
- [ ] **T11.136.13 (P0) Remove stale construction-boundary entries.** `FWD_WC_TEL_2`/`FWD_WC_TEL_3` are already removed from the bridge; update `research/construction-boundary.json`, checker/tests and receipt so stale violations are resolved, not pending. *Acceptance:* boundary check/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.14 (P0) Decision 0036 compliance audit for recent modules.** Audit T11.118–T11.128 standalone modules against the no-new-prototype rule; record for each either production wiring evidence or exact blocker/integration plan in a checked ledger/decision update. *Acceptance:* ledger/check/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.15 (P0) Full-suite confirmation and receipt totals.** After all repairs, run the full capped offline Rust suite once and record exact total passed/failed/ignored plus any remaining limitation; update the closure receipt. Record `free -g` before every heavy run and apply rule 7a memory preflight. *Acceptance:* actual full-suite output/receipt; preflight recorded.

## T11.137 — Review intake 2026-12-23 (modular closure, montmul widths, no-Python frozen oracles)

Every ask in the 2026-12-23 review is captured here; each closes only with a receipt and actual command output.

- [ ] **T11.137.1 (P0) Two-value rewrite, witness and remaining 7 bad atoms.** Landed: two-value offset rewrite; `dev_real_p384` (~338 MiB, <3 min), `carry_s48` removed; stops at 4-level split limit (~1.52 GiB). Dump has 7 bad atoms: `carry_s48`/`s47`/`s35`/`s34`, 2 halves of one value, `val a_3`; all 7 must cancel. *Acceptance:* generic cancellation without splitting inputs + offline dump + live verdict/blocker + receipt.
  > Doctrine: objective=soundness; tbc_impact=unchanged
- [ ] **T11.137.2 (P0) Modular-closure linear solve mod p before splits (pulled forward; blocker for T11.135.1/T11.118.13/T11.124/T11.127).** Run exact modular closure mod p on the saved dump (41,940 B, sha256 `9182a9da…`, copy in `research/receipts/t11_137_2_measurements/`). *Acceptance:* PASS — independent check verifies integer multipliers, recomputed combination, divisibility mod p of every coefficient/constant, row validity, no special cases; or FAIL — exact remainder. Generic verified closure before splits, certificate, fail-closed remainder, tests/fixture/receipt; wiring in `T11.135.1`; one refreeze after solver work.
  *Review resolution:* wiring is part of `T11.135.1`; generic modular closure BEFORE every split, then `dev_real_p384`, then `tomont_p384`; saved branch closed offline ~7 s.
  *Progress (receipts `t11_137_2_*.md`):* dump PASS (p384 prime; 9 remainders; joint 322 rows/22 mult); root closes 3 mult (290 rows/basis 229), forcing `carry_s48=0`/`rem_32(sum_s37)=0`; `carry_s36=1` infeasible `0<=-1`; sim 3007 (`carry_s48` 2505/0 on 500 `a<p`); selftest 343; write gate 10 tests; re-frozen.
  > Doctrine: objective=soundness; tbc_impact=unchanged
- [ ] **T11.137.3 (P0) Investigate montmul dev-width regression n4..n9.** All six `montmul` widths n4..n9 are refused (n4/n6 `montgomery-word-no-nprime-multiply`; n5/n7/n8/n9 `montgomery-word-limb-count`), though 4..9 were hand-guided via OCaml helpers (`mont_help_widths.ml`/`mont_telescopes.ml`), not the Rust emitter; census rows "never emitted", not "drifted"; do NOT port OCaml strategies (decision 0038). Mod-p solve covers `tomont`/`montmul`/`montsqr` each width (one atom per `a_i*b_j`; low-limb cancellation and final bound need reasoning). *Acceptance:* root cause + labels/census + restoration or mod-p coverage + tests/receipt, or exact blocker.
  *Progress:* no recogniser narrowing: `classify_mont_word` restricted to 4|6 since `8c05be4f`; widths 4..9 hand-guided via that OCaml path; emitter `mont_tactic` has only named p256/p384/p521 closes. Exact blocker; no unsound restoration.
  > Doctrine: objective=explicit_epistemic_boundaries; tbc_impact=unchanged
- [ ] **T11.137.4 (P0) No-Python exception for frozen gate oracles.** The no-Python rule must make an exception for committed frozen gate oracles (read-only, only while still runnable), while keeping the Rust-only ban for creating/editing/relying on new Python and every other Python invocation, and preserving frozen oracles for provenance. *Acceptance:* AGENTS.md rule 11 amended unambiguously + receipt.
  *Progress (2026-12-23; receipt `research/receipts/t11_137_intake_and_montmul_width_regression.md`):* AGENTS.md rule 11 amended with the sole read-only committed frozen-gate-oracle exception; Rust-only ban retained otherwise (diff in receipt §2).
  *Progress (2026-12-26; `t11_138_pairs_off_validation_and_p384alt.md`):* owner revised §11 to "never use Python for work"; version/path probe not needed (log one line and continue); never edit `.py`; frozen-oracle exception retained.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.137.5 (P0) Maintain priority order.** Keep the priority order T11.118, T11.120, T11.122, T11.123, T11.124, T11.125, T11.127, T11.128. *Acceptance:* queue/TODO order and progress reports reflect the order; work stays sequential.
  > Doctrine: objective=explicit_epistemic_boundaries; tbc_impact=unchanged
- [ ] **T11.137.6 (P0) Root-thesis correction: case condition, re-solve without `carry_s48=0`, other top-level cases.** Review correction: the saved "root" dump is inside one case (`a < p` with top limb at max); `carry_s48=0` is assumed there (`carry_s48` is 1 in 2505/3007 global samples). Actions: (1) re-solve without `carry_s48=0`; if it still closes, generalise; (2) if not, dump and solve the other top-level cases (a handful of small certificates beats 35 branches); (3) write the case condition into every dump so a branch cannot be mistaken for root. *Acceptance:* offline re-solve result + other-case dumps/certificates or exact blockers + case-condition field in dumps + receipt.
  *Progress (2026-12-23; `t11_125_127_128_completion_audit.md`):* (1) `branch_elim --mode joint --no-joint-pin-forcing` root dump: unsplit `carry_s48`, `rem_32(sum_s37)`, `quo_32(sum_s37)`; 288 rows/basis 227, modular closure false, 14 remainders (`&(val sum_s32)` first); closure needs pin-forcing under case. (2) other cases not produced; (3) case field not written (protected WIP). Box open.
  > Doctrine: objective=soundness; tbc_impact=unchanged
- [ ] **T11.137.7 (P0) Byte-order 16-row admission path and five failing tests.** Owner authorises census refresh when reaching this item. Admission needs `arm/proofs/base.ml` (locked with human proofs): if it holds only shared machine semantics, allow that one file by hash and log it (do not unlock the folder); if it contains proofs, extract definitions. Clear the five failing tests (fixtures lag source edits); then strict 262 is within reach. *Acceptance:* authorised census refresh + `base.ml` classification and hash-allow/definition extraction + five test fixes + honest strict count/receipt.
  *Progress (2026-12-23):* intake only; no census write, no locked proof path read/unlocked, no strict-count change (strict 246, clean-provenance 1). Five failing tests are fixture drift: `t11_131_7h` 2 (`relationship_discovery.rs`), `t11_131_2b` 2 and `evidence_lifecycle` 1 (`emit.rs` sha). Box open. `t11_118_20` prereg witness fails 2 tests (`emit.rs` `459646aa…` vs frozen `957f331f…`; receipt `t11_138_governance_and_baseline_vs_new_experiment.md`).
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.137.8 (P0) `carry_s48` review follow-ups: no-pin facts, leftovers and offline case tests.** No-pin test removed two facts: keep the finding that `rem_32(sum_s37)=0` is equivalent to `carry_s36=0` (can stay). Record the leftovers pattern `sum_s33..36` vs `sum_s92..96`: two versions chosen by `carry_s48`, a real two-way choice, each side needing its own certificate. Offline tests: (a) keep `rem_32` and set `carry_s48=1` — expect contradiction; (b) dump the top-limb-not-max case and solve with `carry_s48=1` then `0`; write the case condition into every dump. *Acceptance:* offline test outputs + dumps/certificates or exact blockers + case-condition field in dumps + receipt.
  *Progress (2026-12-24):* (a) `rem_32(sum_s37)=0` + `carry_s48=1` infeasible (9 eq rows/17 bounds, `0 <= -1/2^64`; control no certificate); (b) top-limb-not-max dumps (`case=top_limb_not_max`) with `carry_s48=1`/`0` both force `rem_32(sum_s37)=1` and fail closed on `rem_32((word_sub (word 0) sum_s21))`; see T11.138.3. Box open.
  > Doctrine: objective=soundness; tbc_impact=unchanged

## T11.138 — Review intake 2026-12-23 (mission governance, controlled baseline-vs-new experiment, carry_s48 offline asks)

- [ ] **T11.138.1 (P0) Mission, authority and capability governance in AGENTS.md.** Implement the reviewer's governance exactly in `AGENTS.md` §12/§13 (mission, discipline, authority, progress, evaluation populations, priority) and update the sequential directive. *Acceptance:* AGENTS.md sections implemented; sequential directive updated; receipt.
  *Progress (2026-12-24):* landed in `AGENTS.md` §12/§13; receipt `research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md`. Box open.
- [ ] **T11.138.2 (P0) Controlled baseline-vs-new comparison experiment (`3446a71c` vs `aaeec970`).** Build a baseline worktree at `3446a71c`; run both on identical obligations/specs/budgets/caps/proof-access: `dev_real_p384` (verdict/time/memory/counters), `tomont_p384` refusal (counters/reason/residual atoms/time), transfer population `t11_118_20` (plan-only/semantic checks). Record verbatim; quantify derivable-before-branching constraints, eliminated decisions, transfer; name the smallest missing general inference. *Acceptance:* receipt with verbatim tables, derivability/eliminated-decision analysis, transfer check, smallest inference or blocker, tests verbatim.
  *Progress (2026-12-24; `t11_138_governance_and_baseline_vs_new_experiment.md`):* 3000 s `tomont_p384` baseline 35/34/46/max34, 2992.2 s, 4.51 GB, `carry_s48` depth refusal; new 1/0/0/12, 141.0 s, 0.78 GB; `dev_real_p384` checked both 4/4 (176.1 vs 203.8 s); 11 fixtures 8/3/0; 239 carries pruned. Box open.
  *Progress (2026-12-24b–h; `t11_138_*.md`):* inference/modular/parity/implication/mask switch landed; selftest 438/0; `dev_real_p384`/`tomont_p384` checked mask off. Box open.
- [ ] **T11.138.3 (P0) `carry_s48` offline asks from T11.137.8 remain.** (a) keep `rem_32(sum_s37)=0` and set `carry_s48=1` — expect contradiction; (b) dump/solve the top-limb-not-max case with `carry_s48=1` then `0`; record the case condition in every dump. Investigative starting points. *Acceptance:* offline test outputs + dumps/certificates or exact blockers + case-condition field in dumps + receipt.
  *Progress (2026-12-24; receipt `t11_138_governance_and_baseline_vs_new_experiment.md`):* (a) infeasible certificate `0 <= -1/2^64`; rem-only no certificate; carry-only timeout 120 s (not a result); (b) both dumps `case=top_limb_not_max`, fail closed with `rem_32((word_sub (word 0) sum_s21))`. Box open.
- [ ] **T11.138.4 (P0) Architecture extension gate following `e984db0`.** Do not extend the architecture following `e984db0` until the controlled comparison experiment establishes its contribution. Note: `e984db0` is not a valid object in this clone (`git cat-file -t e984db0` fails), so the gate is recorded verbatim for any architecture extension pending the baseline-vs-new experiment result. *Acceptance:* experiment establishes contribution (or exact result/blocker); no architecture extension before that.
  *Progress (2026-12-24):* experiment recorded (receipt `t11_138_governance_and_baseline_vs_new_experiment.md`); no architecture extension performed. Box open.
- [ ] **T11.138.5 (P0) Frozen-engine generalisation runs (highest value).** Use worktree `/tmp/tekmerion-frozen-beee73e9` at `beee73e9` (HF `7992ce72`); record its bridge sha256; no engine edits between runs; settings as `tomont_p384`. Run `bignum_tomont_real_x86_p384` then `bignum_tomont_real_p521`; report verdict/time/memory or exact refusal+dump; name missing inference before changing code. After any fix rerun all four (ARM dev p384, x86 p384, p521, dev_real_p384), regression set, then sealed spend protocol (never probe before preregistration). *Acceptance:* verbatim verdicts/refusals+dumps, named inference, four-run matrix, regression counts or blocker, receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* frozen bridge `0970dae1…`; frozen x86 checked 127.8 s; frozen p521 refused (`fwd_propagate: iteration limit`; exact rational Farkas fallback named, in main); main four-run checked; 898-row regression in profile receipt (no 898/898; prereg not written); spend not entered. Box open.
- [ ] **T11.138.6 (P0) Implication rows (big-M) for condition atoms.** For each condition c before the solver, probe c and ~c (ASSUME, `fwd_keep_split_tac`, propagate bounds, no certificate solver); for each atom x fixed to v under c/~c, DISCH `c ==> x=v` and derive `bitval c` rows `x-v <= (M-v)(1-b)`, `v-x <= (v-L)(1-b)` from `FWD_BINARY_PRODUCT_SIGNED`/certified bounds; add rows, solve once, split on b only if left over. Multi-atom facts get the same probe scaled by `(1-b)`; dependent conditions probed after earlier rows. *Acceptance:* generic sound implementation + tests + branch/time/memory results or exact refusal + receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* big-M rows wired; tests 4/4, selftest 438/0; 380 probes (350 ok/30 contra/0 failed), 7264 rows. Box open.
- [ ] **T11.138.7 (P0) Per-goal relevance classification.** On a branch classify each condition atom separately for (a) congruence (`fwd_modular_reduce`) and (b) range (`fwd_prove_w_lt_p`) as irrelevant/eliminable/dependent/necessary. (a) should need no conditions — assert/log exceptions; (b) add implication rows first, split only on atoms still necessary. Current: `tomont_p384` no verdict (66/104 branches at 1800 s); (a) congruence closes without conditions on saved state; (b) range needs implication rows. *Acceptance:* per-branch/goal classification logs + tests + receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* congruence 194 logs (34 eliminable, 160 necessary exceptions); range log did not fire. Box open.
- [ ] **T11.138.8 (P0) Mask-pair timing and off experiment.** Log `fwd_derive_mask_pairs` time per branch (and failures); test a p384 run with the step disabled (`TEKMERION_FWD_DISABLE_MASK_PAIRS=1`) — it must still close; use the ratchet. *Acceptance:* per-branch timing logs + disabled-run verdict/time + receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* per-branch timing + `disabled=true`; `dev_real_p384` checked 3/3 (147.3 s); `tomont_p384` checked 191/128 (2392.3 s, cgroup 833,088 KB). Box open.
  *Progress (2026-12-26; `t11_138_pairs_off_validation_and_p384alt.md`):* pairs off by default (env `=0` re-enables); p256 CLOSED; private four checked (tomont_p384 191/128, 2488.0 s); 279/279 frozen; refrozen `3e320999…`/bridge `011aae48…`. Box open.
- [ ] **T11.138.9 (P0) Mentorship asks.** Prove properties without resolving irrelevant conditions; distinguish unresolved vs genuinely independent decisions; exploit arithmetic meaning not Boolean/BDD compression (Bryant 1986); build on `95a84ba`/`77ed3e38`; demonstrate from a fresh invocation; measure eliminated conditions, independent decisions, branches, cost, memory, checked outcomes; generalise beyond P384. *Acceptance:* measurements/report + fresh-invocation demonstration + generalisation evidence or exact blocker + receipt.
- [ ] **T11.138.10 (P0) Complete T11.138 acceptance via frozen evidence and capability-expansion profile.** Compare pre-T11.138 (`3446a71c`/HF `0a044d9`) vs frozen `0a443748` under identical specs/proof-access/budgets using existing infrastructure/frozen corpora (no new subsystem): width, architecture, arithmetic family, implementation structure, composition, soundness; distinguish newly provable vs faster; name missing general capability (not routine-specific repair); no coverage change without criteria. *Acceptance:* receipt with verbatim results/blockers.
  *Progress (2026-12-25; `t11_138_279_regression_kernel_and_13_unsupported.md`):* 898 emission 292/606/0; profile/dev 48/7, cross-family 8/3, 0 false accepts; 279/279 kernel-accounted. Box open.
- [ ] **T11.138.11 (P0) Full read-only 898-row regression corpus on frozen `0a443748` (not CLI suites).** Report per-row checked/refused/errored; IDs of rows that checked before and do not now with first failure; if and only if 898/898 write preregistration for `x86.bignum_tomont_p384` pinned `0a443748` and STOP for owner authorization (no probe/spend). *Acceptance:* results + totals + prereg or blocker.
  *Progress (2026-12-25; `t11_138_279_regression_kernel_and_13_unsupported.md`):* 292 emitted/606 refused/0 errored; 279 preserved (167 identity + 112 fresh CheckedVerdict, 0 lost); 13 unsupported checked; prereg pinned 0a443748 now withdrawn unspent (T11.139). Box open.
- [ ] **T11.138.12 (P0) Keep carry-chain lemma work off the spend engine until after the spend.** Separate branch/deliverable; no bridge/engine edits pending prereg/authorization. *Acceptance:* separation recorded; spend engine untouched.
  *Progress (2026-12-25):* exploration only in `.bench/t11_138_explore/`; no integration; held. Box open.

---

## T11.118 — Provenance audit, self-containment, routing redo, snapshots and canonicalisation


New asks from the latest review messages.  Priority: provenance/self-containment
audit and the `tomont` routing redo first; then snapshots/canonicalisation,
bound synthesis, production integration, and no new standalone prototypes
without production wiring.

*Progress (2026-12-23; receipt `research/receipts/t11_118_11_canonicalisation_sequence_todo.md`):* `.9`/`.11`/`.12`/`.16`/`.18` archived to `research/todo-archive/T11.118.md`; `.9` relabelled preflight/cross-check (not production wiring; recogniser refuses real interleaved routines, shape comes from decoded plan; do NOT build product/reduction splitter — mod-p solve makes it unnecessary or names exact missing fact); `emit.rs` changed, refreeze once before any sealed run after solver work; open `.13` (OCaml WIP), `.19`–`.21` (no spend/blocked).

- [ ] **T11.118.13 (P1) Compositional width-parametric proof construction.**
  Prove per-limb/per-block lemmas once parametric in n (like `DEV_WC_TEL_N`) so
  each width is instantiation+short composition rather than full re-simulation;
  target the rising width exponent and enlarged closeable family; measure
  operation/wall time at widths 4–9+. *Acceptance:* real width-parametric
  conversion with measured scaling; pushed/mirrored.
  *Progress (receipts `t11_118_13_width_parametric.md`, `t11_118_13_hol_width_lemmas.md`, `t11_118_13_lemma_tidy.md`):* width_parametric.rs proves 8 generic + 2 block lemmas by exact polynomial certificates, instantiates widths 4–12,16,24,32; tests pass; 10 hand-supplied HOL statements checked (hyps=0, mask [1,2,3]), 10+5 checks; 0/10 discovery matches. Kernel/bridge blocked by T11.135.1/T11.137.2. Box open.

- [ ] **T11.118.19 (P1) Production convergence priorities from XCII.739–746.**
  Integrate adaptive exact solver into actual arithmetic generation; integrate
  sealed acceleration with cold/warm semantic equivalence/policy compliance;
  add executable soundness G3 coverage for new arithmetic/acceptance paths;
  certified DSFB candidate generation from admissible semantics; full modular
  cmul production path; memory-layout integration with matched peak-memory
  reductions; lifecycle benchmarking on real machine-code obligations;
  protected evaluation only after private production-path validation;
  coverage progression toward 898/898. *Acceptance:* concrete checked
  integration/measurement or named blocker; no prototype-only claim;
  pushed/mirrored.
  *Progress (2026-12-23; `research/receipts/t11_118_19_production_convergence.md`, `t11_118_19_cmul_registration.md`):* adaptive solver, sealed acceleration, 10 G3 obligations (formal refinement open), DSFB discovery, generic `cmul`, plan-only rehearsal, memory-layout 44,480 ppm, coverage 279/898, tests pass; box open.

- [ ] **T11.118.20 (P1) Transfer and compounding-knowledge experiments within linear carry arithmetic (36 generated tasks in three related families; formerly called cross-family).** Freeze constructors/primitives after private witnesses; evaluate on fresh development population (registers, schedules, widths, modulus structures, deliberately incorrect implementations, exact production entry point); measure kernel success, new handwritten text, reused primitives, DSFB obstructions, time/memory, false acceptance/contract strengthening, and matched-budget ablations A–E. *Acceptance:* preregistered protocol + measured results or honest blocker; pushed/mirrored.
  *Progress (2026-12-23; `t11_118_20_cross_family_transfer.md`):* 36 tasks/3 families; arms A–E 0/18/24/24/24, false accepts 6/0/0/0/0; 2 store-removal false accepts closed generically (0 false accepts); kernel 0; box open.

- [ ] **T11.118.21 (P1) Continue the remaining T11.116/T11.117 queue after the
  Do not silently drop open items: T11.116.26–30 (898 closure, service
  convergence, compounding experiment, G3, frontier ladder), T11.117.3–14/.16
  (cold prereg, kernel-state fingerprint, fork cgroup/session gaps, cache
  boundary/firing control, generator line provenance, mutation testing,
  prediction, attempt budget, Wilson intervals, double kernel, red-team,
  frozen-spec verdict bundle, cache transparency). *Acceptance:* sequential
  evidence; no fake completion.

---

## T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks)


All 2026-12-19 review asks are captured, closed with evidence, pushed and mirrored; overlapping items cross-ref T11.119.

- [ ] **T11.120.2 (P0) Witness families rather than single witnesses.** For
  each eligible family, write several private implementations using different
  algorithms — Montgomery multiplication by R², shift-and-fold over the
  special form, and interleaved reduction — and require eligibility to close
  every variant within a preregistered resource budget. *Acceptance:* family
  variants generated/committed, all run under preregistered budgets, per-
  variant results and eligibility rule recorded; pushed/mirrored.

- [ ] **T11.120.3 (P1) Rehearsed-path equals run-path guard.** Eliminate the
  recurring path mismatch (the copied driver `ROOT` resolving to `.bench/`):
  add absolute/canonical path resolution and a preflight assertion/test that
  the rehearsed path and the executed path are identical before launch.
  *Acceptance:* guard/tool test and receipt; pushed/mirrored.
  *Progress:* native `rehearsal_path_guard` canonicalises paths and fails closed (5 typed refusals); `sealed_spend_gate::evaluate_plan_only_target` calls it before launch; 4 tests; `research/receipts/t11_120_guards_census_metrics_adversarial.md`; Shell/OCaml drivers unchanged.

- [ ] **T11.120.6 (P0) Regenerate the drifted `cmul` dev row under the current
  contract and re-settle its 100 mutants.** Regenerate the private `cmul` dev
  row (`arm.bignum_cmul_dev_n6`) and its query/object/manifest under the current
  full-reduction guard contract (`a < p_cmul_dev_n6`), re-run the 100-mutant
  campaign, then settle every survivor through emission and the kernel with
  attempt ledgers; update the defect ledger honestly. *Acceptance:* regenerated
  row + 100-mutant results + survivor settlement + tests/receipt;
  pushed/mirrored.

- [ ] **T11.120.7 (P0) Automatic dev-row freeze-drift census check.** Add a
  census/check proving the current freeze re-emits every committed dev row
  (catches legacy-guard drift), tests/report/`--check`.
  *Acceptance:* tool/check/tests/report/receipt; pushed/mirrored.
  *Progress:* `dev_row_freeze_census` (3 tests) checks frozen digests and
  `--plan-only` on 55 rows: 44 reemitted, 11 drifted (`cmul` n6/n9 arm+x86,
  `montmul` n4..n9, `madd` n4; `research/receipts/t11_120-measurements/dev_row_freeze_census.json`);
  `--check` exits 1 until T11.120.6 repairs drift.

- [ ] **T11.120.8 (P0) Repair the 33 pending self-containment rows (review
  priority 1).** Sanctioned generation/admission repair (no raw edits), else
  exact blockers, toward 279; pending until repaired. *Acceptance:*
  plan/tooling/tests, repairs or exact blockers, honest headline, relabelled
  plan, `.bench/` audit, refreeze, receipt.
  *Progress (`t11_120_8_*.md`):* 33 pending, 0 repairable (strict 246; clean-provenance 1 separate); 16 byte-order rows 16/16 kernel `CheckedVerdict`, refreeze + fixture refresh, evaluator rehearsal 16/16 `OK`; admission **blocked** (stale census decision 0034; locked `arm/proofs/base.ml` decision 0002); 17 rows remain (8 p384 lemmas, 2 p521, 2 p256k1, 1 Karatsuba, 2 shift, 2 negmodinv).

- [ ] **T11.120.9 (P0) Production snapshot trust boundary, provenance closure
  and dependency-directed invalidation (review priorities 2 & 7; formalizes
  T11.119.9).** Implement `Restore(s,c)=Ok(v) => Valid(v) & Applicable(v,c) &
  Admissible(v,c)` with private-constructor validated snapshot types and no
  unchecked deserialization; propagate provenance transitively through every
  mathematical object (`P(v)=P_local(v) ∪ ⋃ P(u_i)`) including relationships,
  bounds, certificates, canonicalisation, DSFB, lemmas and snapshots; enforce
  knowledge-policy admissibility on the full dependency closure while keeping
  mathematical validity and knowledge admissibility separate; and investigate
  fine-grained dependency-directed invalidation that preserves unaffected work
  only when equivalence/dependency conditions are independently established.
  Move toward the production/Rust boundary where feasible or record the exact
  blocker. *Acceptance:* spec/invariant, implementation/tests, provenance-
  closure policy checks, invalidation design/prototype or blocker, measured
  checks/receipt; pushed/mirrored.
  *Progress:* `snapshot_trust_boundary`: typed Restore invariant, transitive provenance closure, closure admissibility, dependency-directed invalidation; 10 tests; `research/receipts/t11_120_9_snapshot_provenance_invalidation.md`.

- [ ] **T11.120.10 (P1) Certified canonicalisation expansion (review priority
  3).** Expand certified canonicalisation/admissible structural reuse across
  additional mathematical forms, with exact certificates and transfer tests.
  *Acceptance:* implemented checked canonicalisation extensions + tests/receipt
  or precise blockers; pushed/mirrored.

- [ ] **T11.120.11 (P1) Template replacement programme (review priority 4).**
  For each target template family (Montgomery mul/sqr, almost-Montgomery,
  P521, P256K1, Karatsuba, MADD/CMADD, carry/exit-frame, modular loops), track
  four stages — inventory (done in XCII.770), generalise, replace, validate
  transfer. Replacement requires its own admissible mathematical derivation and
  provenance; merely rewriting a historically exposed template in Rust does not
  establish independence. *Acceptance:* per-family stage ledger, at least one
  end-to-end general derivation/replacement with provenance and transfer
  validation or exact blocker; pushed/mirrored.

- [ ] **T11.120.12 (P1) Mathematical dependency-compression metrics.** Publish
  the metrics alongside 898/898: \`L_math = N_supported_obligations /
  N_specialised_construction_rules\`, routine-specific proof text, specialised
  mathematical rules, general certified primitives, obligations per primitive,
  unfamiliar-implementation success, construction effort per obligation, and
  strictly admissible coverage, with desired trajectories and honest
  denominators. *Acceptance:* deterministic derived metric tool/report/tests/
  docs; pushed/mirrored.
  *Progress:* `math_dependency_metrics` derives `L_math = 279/81 = 3.444444`, 26 certified primitives, `279/26 = 10.730769` obligations/primitive, strict coverage `246/898 = 27.394209%`, routine text `3`, private-corpus `5/5`, effort `380.649014` s / `10.017921` sessions per accepted obligation; `research/axis-a/math-dependency-compression-metrics.{json,md}`.

- [ ] **T11.120.13 (P0) Certified generalisation and integrated bound synthesis
  (review priorities 5 & 6; extends T11.119.11).** Extend exact certified bound
  synthesis to integer/congruence/nonlinear/inductive reasoning integrated with
  DSFB, incremental relational constraints, canonicalisation and persistent
  snapshots; add certified generalisation across families. *Acceptance:* checked
  extensions/tests/receipt or precise blockers per extension; pushed/mirrored.

- [ ] **T11.120.14 (P1) Integrated DSFB discovery and capability-portfolio
  execution (review priorities 8 & 9; overlaps T11.119.10/13).** Advance
  integrated DSFB discovery and execute the frozen capability portfolio on
  admissible development populations, measuring predicted vs observed unlocks.
  *Review ask (2026-12-23):* feed one of the refusal dumps (decoded
  machine-code rows) to the discovery candidate generator instead of the tiny
  `x=y`/`y=z` fixture; derive semantics from decoded code (named blocker).
  *Acceptance:* measured portfolio/discovery results or precise blockers;
  pushed/mirrored.

- [ ] **T11.120.15 (P0) Adversarial corpus mandatory across every execution
  path.** Make the permanent adversarial corpus a mandatory regression gate for
  every authoritative release and exercise the same cases across cold, warm,
  snapshot-restored, canonicalised, parallel and API-mediated execution paths;
  an invalid result must not be accepted because it enters through a different
  path. *Acceptance:* path-matrix tests/tool/report + release/issuance hook and
  receipt; pushed/mirrored.
  *Progress:* native `adversarial_path_matrix` exercises 12 categories x 6 paths (cold, warm/reused, snapshot-restored, canonicalised, parallel, API-mediated) = 72/72 refused; `research/axis-a/adversarial-path-matrix.{json,md}`. Release-gate hook refuses missing/disabled/tampered paths (3 tests); API route via `claim.assess`; broader coverage is a named limitation.

- [ ] **T11.120.16 (P0) Keep executable Rust–Lean refinement (G3), verdict
  integrity and independent evaluation continuously advanced (continuous
  foundation; overlaps T11.119.14/15).** Close concrete refinement obligations
  for new arithmetic/acceptance paths, keep verdict integrity gates current,
  and pursue independent sealed validation only after private production-path
  reachability/rehearsal; record concrete progress or named blockers.
  *Acceptance:* refinement obligations/progress, verdict-integrity evidence,
  preregistered independent evaluation or exact blocker; pushed/mirrored.

- [ ] **T11.120.17 (P1) Combined six-component unfamiliar-population demo.**
  Demonstrate snapshots, canonicalisation, generalisation, DSFB, provenance
  enforcement and permanent adversarial tests together on a substantial
  unfamiliar mathematical population, reporting honest negative results and
  ablations. *Acceptance:* preregistered protocol + measured integrated demo or
  precise blocker; pushed/mirrored.

---

## T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19)


Every requirement from the resource-corrected-continuation and memory-efficiency
review messages is captured here. Original XCII.773 evidence/outcome is preserved;
resource exhaustion is never treated as mathematical refutation.

- [ ] **T11.121.1 (P0) Resource-corrected continuation for attempt-2 pinned proof
  (separate preregistered investigation).** Preserve the original XCII.773
  experiment and evidence untouched; reopen as a separately preregistered
  resource-corrected continuation seeking an authoritative kernel verdict on the
  exact frozen engine, answer `7ea3fd16…`, theorem statement, artifact,
  admissible dependencies and sealed knowledge restrictions. Ten review
  requirements: preserve frozen inputs byte-for-byte; compare RLIMIT_AS vs
  OCaml heap/virtual vs physical RSS/cgroup; drop unnecessary virtual limits and
  use cgroup v2 physical memory with headroom; provision >=128 GiB (e.g. rented
  256+ GiB if authorised, else record exact hardware/credential blocker); record
  RSS/PSS/virtual/cgroup/allocation/GC/time/termination; avoid arbitrary
  ceilings; do not modify proof/constructor/assumptions/knowledge; execute the
  preserved proof; preserve all evidence and report the continuation separately
  without changing the original result or independence; if exhausted, identify
  the mechanism and remediation plan. Preregister/OTS-anchor memory (~200G
  cgroup `memory.max`, `memory.swap.max=0`), GC settings, wall time, follow-ups,
  1 s RSS + phase markers and outcome classes; run the private p384 witness
  first. *Acceptance:* stamped continuation preregistration, environment/
  credentials audit and provisioning result or exact blocker, witness check,
  preserved-proof execution, measurement/verdict or honest resource-limit
  report; pushed/mirrored.
  **Partial / blocked (XCII.775):** OTS-anchored continuation preregistration
  exists at `research/sealed/reserve3/attempt2/reexecution/continuation/`
  (prereg `16252b04…`, `.ots` `af4347cb…`, 200G cgroup-only plan, 6h timeout,
  witness first) but NOT executed: host total **125.45 GiB** (available ~65G)
  is below the 128 GiB minimum/200G cap headroom, and provider CLIs/credentials
  are absent. **Blocker:** authorized >=128 GiB host plus credentials/authorization.

- [ ] **T11.121.4 (P0) Bounded-live-state proof construction programme.**
  Investigate and implement the leading memory-efficiency mechanisms with
  evidence: hash-consed immutable mathematical DAGs (with certified
  correspondence), representation-amplification measurement
  `A_i = memory_after/memory_before` at boundaries, proof liveness
  `last(v)` and peak live state
  `M_peak = max_t sum_{v in L(t)} size(v)`, memory-aware topological
  scheduling, discarding dead assumptions/intermediate state, named large
  numerals, linear-combination certificates instead of general arithmetic
  decision procedures, reference-counted/arena lifetimes, bounded proof-state
  retention, streaming certificate checking, compositional proof segmentation
  and native exact certificates. Establish the 2×/10×/50×/100× peak-memory
  targets with honest measured progress and the shared representation across
  snapshots/canonicalisation/generalisation/hash-consing/liveness/incremental/
  DSFB/dependency-invalidation. *Acceptance:* measured mechanism analysis,
  prototype/implementation/tests/report and remediation plan or precise
  blockers; pushed/mirrored.

- [ ] **T11.121.5 (P0) Admissible memory-scaling development population and
  witness families.** Do not use the spent protected target for iterative
  optimisation; build an admissible development population of increasingly
  difficult arithmetic implementations and measure peak-memory scaling versus
  instruction count, limb width, expression expansion, relationship count and
  dependencies. Implement witness families with several algorithms (Montgomery
  multiplication by R², shift-and-fold over the special form, interleaved
  reduction); require closing every variant within a preregistered resource
  budget, use the family to validate generic constructor fixes, then test
  untouched reserve ids `arm.bignum_tomont_p521` and `x86.bignum_tomont_p384`
  with a preregistered memory budget. *Acceptance:* population/variants + 
  measured scaling + generic fix validation + reserve prereg/result or exact
  blockers; pushed/mirrored.

- [ ] **T11.121.6 (P0) Permanent semantic compatibility census for every
  committed development row (extends T11.120.7).** For every engine revision
  and committed dev row establish: constructible under its original
  specification, reproducible under its original engine, compatible with the
  current engine, independently checkable, and eligible for evidence reuse,
  with automatic drift detection and exact per-row reasons. *Acceptance:*
  deterministic tool/check/tests/report/receipt; pushed/mirrored.
  **Progress:** `src/tools/dev_row_freeze_census.rs` (schema `/2`) adds per-row compatibility dimensions with exact reasons, construction-record/sealed-manifest inputs and source digests; tests in `tests/t11_121_122_semantics_targets_plan.rs`, receipt `research/receipts/t11_121_122_semantics_targets_plan.md`. Only the 5 committed construction records provide original-engine/independent-verdict evidence; other rows report `unknown`. Checkbox open.

- [ ] **T11.121.7 (P1) Expand the concrete semantic model beyond 6/48 sampled
  rows.** Extend the instruction/concrete model to support more ARM/x86
  mnemonics and memory forms so mutation testing and DSFB candidate
  falsification gain leverage; keep unsupported rows explicit and honest.
  *Acceptance:* supported-set expansion, score table/tests/receipt;
  pushed/mirrored.
  **Progress:** ARM straight-line model expanded (`ldrb`/`strb`, shifts, `extr`, `umull`, `cset`/`csetm`, `cneg`/`cinv`, `mvn`, `clz`, shifted add/sub, indexed/writeback memory, SP base) with `sqr`/`sqrmod`/`half` templates and a `concrete_model_coverage` before/after report; branch/loop and x86 remain refusals. Receipt `research/receipts/t11_121_122_semantics_targets_plan.md`; checkbox open.

- [ ] **T11.121.8 (P0) Production snapshot integration as a research objective.**
  The prototype restore/cold ratio (~0.99) demonstrates no speedup yet and no
  HOL kernel-state serialization; integrate production snapshots with real
  mathematical-state reuse and measure honestly (cross-ref T11.119.9 /
  T11.120.9). *Acceptance:* production integration/prototype with measured
  restore/cold and HOL serialization blocker/result or exact blocker;
  pushed/mirrored.

- [ ] **T11.121.9 (P0) Updated priority order and continuous foundations.**
  Track the revised order explicitly: 1 production snapshots, 2 certified
  canonicalisation, 3 bounded-live-state construction, 4 repair 33 pending
  rows, 5 certified generalisation, 6 integrated bound synthesis, 7
  dependency-directed invalidation, 8 DSFB production integration, 9
  capability-portfolio execution; G3 executable refinement and independent
  adjudication remain continuous. *Acceptance:* each direction has a tracked
  task, evidence or named blocker; get the mathematical verdict first and
  optimise memory afterwards; never confuse resource failure with mathematical
  failure.
  **Progress:** native `priority_order_ledger` (`research/axis-a/priority-order-ledger.json/.md`) maps 9 directions and 2 continuous foundations to tasks/evidence/blockers and records the verdict-first principle; tests in `tests/t11_121_122_semantics_targets_plan.rs`; checkbox open.

---

## T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19)


External hardware provisioning is NOT a prerequisite. The existing 125.45 GiB
machine is the engineering constraint; the 200 GiB ceiling is an unvalidated
proposal, not an established requirement. Capture and execute every requirement.
Order of work from the review: free/identify the host memory holder and establish
the safe exclusive-host budget; run the per-phase `tomont_p384` diagnosis; fix
the constructor generically (never a branch for this one target); validate on
the private witness family; then spend one untouched `tomont` reserve id as the
sealed test. If the diagnosis shows the pinned answer levels off below ~100G,
also run the exclusive-host attempt-2 continuation. Getting the mathematical
verdict remains separate from optimising memory:

- [ ] **T11.122.3 (P0) Bounded-live-state and representation-efficiency
  programme with 2×/10×/50×/100× targets.** Implement/demonstrate asymptotic
  reductions without weakening correctness/sealed integrity/adjudication:
  hash-consed immutable mathematical DAGs, certified canonicalisation, sparse
  exact arithmetic, mathematical liveness `last(v)`/peak live-state and
  dependency-aware reclamation, phase-scoped allocation, bounded proof-state
  retention, streaming certificate checking, compositional proof segmentation,
  compact native Rust certificates, elimination of repeated symbolic expansion
  and memory-aware execution scheduling; ensure improvements survive the whole
  Rust-to-HOL pipeline and do not merely relocate amplification. Measure
  2×/10×/50×/100× peak-memory targets on matched equivalent obligations with
  honest negative results. Deeply research term sharing/proof compression/
  certifying algorithms/graph pebbling/compiler liveness/memory-aware
  scheduling/OCaml runtime in local receipts and public literature with
  verified citations. *Acceptance:* per-mechanism implementation/prototype or
  measured defect, matched baselines/regression gates, literature note, tests/
  receipt; pushed/mirrored.
  **Progress (2026-12-22):** `memory_efficiency` report extended with
  `target_ladder`: measured matched-equivalent pairs, 2x/10x/50x/100x achieved
  vs not achieved, per-mechanism status, matched regression gates, and
  `rust_to_hol_pipeline=not-measured` / no HOL memory claim; schema extended
  additively and baseline regenerated; report regenerated under
  `research/receipts/t11_123_measurements/`; tests in
  `tests/t11_121_122_semantics_targets_plan.rs`; receipt
  `research/receipts/t11_121_122_semantics_targets_plan.md`. Checkbox open.

- [ ] **T11.122.4 (P0) Resource-corrected continuation within the existing-host
  safe budget.** Replace the external-hardware prerequisite: use the justified
  exclusive-host safe cap (up to ~100G if validated) on the existing machine
  with cgroup-only enforcement, swap off, witness-first, frozen proof/engine/
  knowledge unchanged, separately preregistered and OTS-anchored; preserve the
  original XCII.773 outcome. If diagnosis shows the pinned answer levels off
  below ~100G, execute the attempt-2 exclusive-host re-execution as well. If it
  still exhausts, record the exact mechanism and evidence-driven remediation. *Acceptance:*
  revised locally feasible prereg/OTS, execution result/verdict or honest
  resource-limit, separate classification; pushed/mirrored.

- [ ] **T11.122.5 (P1) Housekeeping: upgrade the 7 pending OTS timestamps and
  run the fresh full test suite before calling batches final.** Run
  `.bench/ots-venv/bin/ots upgrade` on the 7 pending anchors (record actual
  outcomes; pending/non-confirmed claims remain honest), and run full Rust +
  Python discovery + derived checks fresh with actual outputs in the receipt.
  *Acceptance:* OTS upgrade logs/status, fresh full test outputs; pushed/
  mirrored.

- [ ] **T11.122.6 (P0) Remove hardware procurement as an execution blocker.**
  Reopen T11.121.1 from hardware-blocked to the existing-host exclusive mode
  above; keep the OTS-anchored plan but do not let 200G/128G rental become a
  dependency. Record explicitly that better algorithms reduce requirements for
  all 898 obligations. *Acceptance:* revised decision/prereg/continuation plan
  tied to T11.122.1–.4; pushed/mirrored.
  **Partial (XCII.776):** decision 0027 records the existing-host budget and
  removes hardware procurement as a prerequisite; the OTS-anchored 200G
  continuation prereg remains immutable and must be superseded by a separately
  registered existing-host plan (T11.122.4) after exclusive-host blockers are
  resolved.
  **Progress (2026-12-22):** decision 0037 and `research/sealed/reserve3/attempt2/reexecution/continuation-existing-host/plan.json` tie continuation to the safe cap (8 GiB reserve; 102.445 -> 94 GiB), witness-first, cgroup-only, swap-off, preserving XCII.773. Not executed: exclusive-host audit refuses on active swap/competitors; no new prereg/OTS; blocker recorded. Box open.

- [ ] **T11.122.7 (P1) Provenance/third-headline follow-through.** Keep the
  third headline (**1/898** post-lock clean-provenance self-contained) separate
  and grow it via clean constructions; no change to the 279 historical / 246
  strict headline without sanctioned repair. *Acceptance:* tracked in
  dashboard/receipts; pushed/mirrored.

---

## T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19)


Stock HOL Light is a fact, not a preference: the official evaluator runs stock
HOL Light, so kernel/HOL improvements are a separate track and never make an
emitted benchmark answer cheaper under the official check. Stage 0 (find the
cause by measurement) comes first; every later measurement depends on it. The
existing 125.45 GiB workstation is sufficient; no hardware procurement as a
solution; 898/898 remains non-negotiable. Memory efficiency must reinforce
snapshots, canonicalisation, generalisation, incremental exact computation,
DSFB, dependency-directed invalidation, provenance, sealed knowledge and
independent adjudication. Capture every requirement and execute sequentially:

- [ ] **T11.123.3 (P0) Persistent canonical immutable mathematical DAG.**
  Investigate/implement where justified: hash-consing, structural interning,
  certified canonicalisation, compact typed node identifiers, shared immutable
  subexpressions, content-addressed mathematical objects, efficient structural
  equality, copy-on-write state, persistent dependency graphs, weak or bounded
  interning to prevent retention leaks, compact snapshot representations;
  avoid repeatedly allocating equivalent objects; establish semantic
  equivalence through certified transformations, not assumed from hash identity.
  *Acceptance:* measured mechanism/prototype + certified correspondence/tests,
  or exact blocker; pushed/mirrored.

- [ ] **T11.123.4 (P0) Mathematical liveness analysis and bounded-live-state
  construction.** Compiler liveness, register allocation and graph pebbling for
  mathematical objects: `last(v) = max_{u:v in deps(u)} position(u)`, peak live
  state `M_peak=max_t sum_{v in L(t)} size(v)`, minimum live dependency
  frontier; dependency-directed reclamation, phase-scoped arenas, bounded
  proof-state retention, explicit ownership/lifetime boundaries, streaming
  transformations, memory-aware topological scheduling, bounded caches and safe
  release of completed branches. Optimise peak live state, not merely total
  allocation. *Acceptance:* measured mechanism/prototype + tests/report;
  pushed/mirrored.

- [ ] **T11.123.5 (P0) Compact exact arithmetic.** Measured combination of:
  sparse exact matrices, adaptive sparse/dense representations, checked native
  integer arithmetic with promotion, compact arbitrary-precision integers,
  delayed rational normalisation, fraction-free elimination, modular arithmetic
  with exact reconstruction and verification, incremental factorisation, block
  decomposition, scratch-buffer reuse, allocation-efficient arithmetic kernels,
  cache-aware layouts and structure-of-arrays where beneficial; choose by
  measured workload characteristics; preserve exactness and independent
  certificate checking. *Acceptance:* implementations/prototypes + benchmarks/
  tests or exact blockers; pushed/mirrored.

- [ ] **T11.123.6 (P0) Eliminate symbolic expression explosion.** Factored and
  sparse representations; lazy and explicit substitutions; shared symbolic
  environments; certified rewriting; memoised normalisation; compact weighted
  arithmetic relationships; generalised arithmetic identities; controlled
  equality saturation; incremental symbolic execution; compositional
  state-transition reasoning. Do not expand expressions merely to simplify them
  again; avoid exponential/superlinear duplication wherever a compact
  equivalent exists. *Acceptance:* measured hotspot fixes/tests/report;
  pushed/mirrored.

- [ ] **T11.123.7 (P0) Redesign proof construction and certificate replay.**
  Proof segmentation, explicit mathematical interface theorems, streaming
  certificate replay, dependency-aware certificate ordering, compact arithmetic
  certificates, reusable certified primitives, incremental adjudication,
  proof-producing normalisation, memory-aware proof scheduling and
  bounded-live-state checking; preserve theorem statement, machine
  correspondence, assumptions and authoritative acceptance semantics; do not
  silently replace kernel adjudication with unverified native computation.
  *Acceptance:* implementation/prototype + tests/report or exact blocker;
  pushed/mirrored.

- [ ] **T11.123.8 (P0) Profile HOL Light itself; respect stock HOL Light.**
  Profile actual term representation, theorem construction, substitutions,
  rewriting, tactic execution, arithmetic conversions, proof-state retention and
  OCaml runtime behaviour; determine whether dominant inefficiencies arise from
  emitted proof scripts, OCaml bridges, tactic algorithms, HOL Light term
  construction, repeated normalisation, retained references or subsystem
  boundary representation expansion. Prefer proof-producing improvements
  outside the trusted kernel; any kernel-affecting change needs explicit
  soundness analysis, formal refinement, versioning and independent validation.
  Stock HOL Light remains the official evaluator; a faster HOL Light is a
  separate track, never a substitute for cheaper benchmark answers under the
  official check. *Acceptance:* profile/findings + safe improvements or exact
  blockers; pushed/mirrored.

- [ ] **T11.123.9 (P0) Emitter bounded-live-state, sharing and arithmetic fixes.**
  Name each instruction result with a fresh abbreviation so symbolic state
  holds names not nested expressions; compute register/flag liveness from the
  decoded program and drop dead facts after last use so memory depends on live
  values, not routine length; never expand abbreviations across the whole goal;
  target conversions at specific subterm positions and keep terms shared
  between steps. Replace general arithmetic decision procedures on large terms
  with explicit linear-combination certificates checked in cost linear in the
  certificate; keep big constants as named numerals (`p_384`, `C=2^128+2^96−
  2^32+1`) with small precomputed multiplication lemmas; never expand a full
  product polynomial; prove per limb using the parametric carry telescope
  (`DEV_WC_TEL_N`) and per-limb lemmas so memory grows linearly with width.
  Tune OCaml GC settings last (`OCAMLRUNPARAM o` can cut peak up to ~2× at CPU
  cost; not the root fix). This changes emitted answers: refreeze, re-emit and
  re-check the whole census through strict self-containment, compare memory
  peaks across all 246 self-contained rows; keep pinned attempt-2 answer
  unchanged; next sealed run on `arm.bignum_tomont_p521` or
  `x86.bignum_tomont_p384` carries preregistered 1–2 GB memory budget.
  *Acceptance:* measured fixes + generic constructor tests + witness-family/
  census validation or exact blocker; pushed/mirrored.
  **Partial (XCII.778):** replaced giant `INT_ARITH_TAC` with bounded linear-combination certificate + guard (limit 8) in `tools/bridge_fwd_mont.ml`; selftest + 7 tests pass; `tomont_p384` no longer OOMs (570,793,984 B cgroup peak; witness 454,541,312 B). Remaining: `FWD_REAL: cannot force residual quotient atoms`, other `bridge.ml` `INT_ARITH_TAC` sites, refreeze/re-emit/census.

- [ ] **T11.123.10 (P0) Space certificates for every emitted proof (frontier).**
  Carry a certified upper bound on memory needed to check each emitted proof,
  derived from liveness analysis, term-size bounds and abbreviation structure;
  admission requires measured peak <= certified bound. This makes
  bounded-live-state checking a theorem-like property, not only a benchmark
  number; target tightness within 2× (measured peak at least half certified
  bound). *Acceptance:* bound derivation/tool/proof-carrying emission + tests/
  report or exact blocker; pushed/mirrored.

- [ ] **T11.123.11 (P0) Pebbling-optimal proof scheduling (frontier).** Treat the
  proof as a graph of theorem dependencies and compute the evaluation order
  minimising peak live theorems (register allocation applied to proof state /
  graph pebbling); make the emitter actually emit the script in that order.
  *Acceptance:* scheduler + emitted-order integration + matched measurements/
  tests or exact blocker; pushed/mirrored.

- [ ] **T11.123.12 (P0) Reflective arithmetic inside stock HOL Light (frontier).**
  Prove a compact normaliser for ring and modular arithmetic correct once
  inside HOL; each arithmetic obligation runs that verified procedure instead of
  building a huge term and rewriting it. No kernel change; works under the
  official evaluator; deepest fix for arithmetic-normalisation blow-up.
  *Acceptance:* formal soundness proof + integration + measured improvement or
  exact blocker; pushed/mirrored.

- [ ] **T11.123.13 (P0) Second memory kernel with maximal sharing (frontier).**
  Tekmerion kernel with maximal sharing, hash-consed terms and arena lifetimes
  checking the same certificates as stock HOL Light; admit a row only when both
  kernels agree. Provides frontier memory profile plus independent checking;
  preserve trusted-base/decision gates and explicit soundness analysis.
  *Acceptance:* kernel/prototype + agreement tests + soundness analysis or exact
  blocker; pushed/mirrored.

- [ ] **T11.123.14 (P0) Beat human proofs on cost (frontier).** Use upstream
  proofs' own time and memory under stock HOL Light as reference and aim to
  verify the same theorems with less memory and less time. Keep Decision 0002
  intact: run upstream only inside the jail; extract only resource numbers,
  never proof text; log each run as its own exposure class; never increment
  proof-consultation exposure. *Acceptance:* preregistered resource comparison
  protocol + measured numbers or exact blocker; pushed/mirrored.

- [ ] **T11.123.15 (P0) Permanent memory-scaling benchmark and publication
  axis.** Admissible development populations spanning limb widths, instruction
  counts, relationship counts, expression depths, coefficient bit lengths,
  dependency graph complexity, independent/coupled carry chains, modular
  reduction/inversion, Montgomery conversion/multiplication/squaring, sparse/
  dense systems, nonlinear and inductive obligations; matched workloads,
  reproducible configs, ablations and statistically defensible measurements;
  distinguish constant-factor from asymptotic improvements. Publish memory per
  theorem, growth with width and space-certificate tightness across the whole
  census; memory becomes a frontier dimension. *Acceptance:* benchmark corpus/
  protocol + deterministic reports/tests; pushed/mirrored.

- [ ] **T11.123.16 (P0) Targets, constructor bounds and permanent acceptance
  gates.** Keep the 2×/5×/10×/25×/50×/100× peak-memory ladder anchored to
  completed runs (private witness baseline ~0.39 GB, then each fixed target's
  own baseline after its first complete run); never compare incomplete
  resource-limited executions with completed ones. Frontier targets: memory
  roughly linear in width; space-certificate tightness within 2×; every row
  checkable on a 16 GB laptop. Each constructor declares a memory bound (live
  values × term-size bound × instruction count); exceeding it is a constructor
  defect caught on the private corpus before any reserve run; census records
  peak memory per row and a regression fails if any row's peak more than
  doubles; scaling tests near-linear. Preserve correctness, exact arithmetic,
  theorem/artifact binding, self-containment, provenance, sealed
  noninterference, independent adjudication, G3 executable refinement,
  deterministic reproducibility and permanent adversarial refusal behaviour;
  add regression gates preventing eliminated inefficiencies from returning.
  *Acceptance:* bound declarations/census gates/tests/report; pushed/mirrored.

- [ ] **T11.123.17 (P0) Research depth, discipline and order.** Deeply research
  hash-consing/maximal sharing, persistent functional data structures, term
  graph rewriting, proof compression, certifying algorithms, reflection/
  verified decision procedures, graph pebbling/space complexity, compiler
  liveness, register allocation, memory-aware DAG scheduling, streaming
  verification, sparse exact linear algebra, OCaml GC/allocation profiling,
  memory-efficient theorem proving, incremental computation and compact
  symbolic execution; verified citations, no fabricated references; seek
  frontier improvements rather than reproducing existing approaches. Stage 0
  diagnosis comes first; after it the six tracks (emitter bounded-live-state/
  sharing/arithmetic, space certificates, pebbling scheduling, reflective
  arithmetic in stock HOL Light, second memory kernel, human-proof cost
  comparison/publication axis) can proceed sequentially under AGENTS.md's
  one-subagent rule. Capture every requirement in TODO, implement/integrate/
  benchmark/independently validate/document, do not mark prototypes as
  production or theoretical gains as measured, never weaken sealed mode, and
  preserve all previous evidence. *Acceptance:* literature note + ordered task
  ledger + progress receipts; pushed/mirrored.
  **Native progress:** `memory_efficiency/` + CLI/schema/tests; measured `.3` DAG, `.4` liveness, `.5` exact matrices/rationals/Bareiss/CRT, `.6` symbolic DAG/substitutions/saturation, `.7` replay/space certs, `.10` space certificates, `.11` scheduler, `.13` non-authoritative shared-term kernel, `.15` scaling, `.16` gates, `.17` literature. Blockers: `.8` HOL profiling/run, `.9` WIP, `.12` HOL proof, `.14` protected proofs, `.13` stock-HOL agreement. All boxes open.

---

## T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19)


Stage 0 found one named cause (failed `INT_ARITH_TAC` probe over 46 assumptions)
and T11.123.9 reduced the development `tomont_p384` peak from 24.70 GB to
570.79 MB, but the run now stops on `FWD_REAL: cannot force residual quotient
atoms`. Rational LP cannot prove integer-quotient branches; integer rounding
and deciding outside the kernel are required. The reviewer's order is:
(1) integer rounding + decide outside, closing `tomont_p384` as a development
row with a kernel-checked verdict; (2) find the 20 GiB reference holder;
(3) apply guard/certificate path to every bridge route; (4) re-emit the full
census with peak memory per row through the strict gate. Capture every
requirement:

- [ ] **T11.124.1 (P0) Integer rounding and decide outside; close development
  `tomont_p384`.** Find each residual quotient's exact integer range by exact
  interval reasoning over decoded bounds outside HOL; decide whether the atom
  is 0/1 outside the kernel; emit one kernel-checked certificate for the true
  branch (never probe with a failing proof). Add integer rounding inside the
  certificate: derive `a*x <= b` with integer coefficients and round to
  `a*x <= floor(b)` via a Chvátal–Gomory-style kernel step (e.g. a single
  kernel step from `x < y + 1` to `x <= y`); each rounding step must be linear
  to check so memory stays bounded. Refuse uncertifiable atoms explicitly;
  never fall back to an open-ended decision procedure. Add tests across
  query/equality/inequality/quotient/rounding cases; run private p384 witness
  and development `tomont_p384` (under decision 0028/authorized dev cap only)
  to a kernel-checked verdict if possible, measuring peak memory/allocations
  and ledger gate. *Acceptance:* generic rounding+decide-outside implementation,
  tests, development run result/closed verdict or exact next blocker, receipt;
  pushed/mirrored.
  **Progress (XCII.780):** added derived `FWD_INT_LT_SUC_LE`, bounded
  Chvátal–Gomory rounding replay, exact integer interval propagation and
  decide-outside in `tools/bridge_fwd_mont.ml`; `fwd_try_force_atom` now emits
  at most one certificate and refuses uncertifiable atoms explicitly with
  `FWD_UNCERTIFIABLE_ATOM`. 69-check OCaml selftest + 9 Python tests pass;
  private p384 witness still checked (cgroup peak 466,337,792 B); development
  `tomont_p384` markers 532→382, cgroup peak 556,765,184 B, max live 443,809,128 B,
  failing-proof probes 150→0, ledger gate pass. Next blocker: 75/75 residual
  quotient atoms are not singleton 0/1 (32 free binary carry atoms 0..1 and 43
  non-binary word/input atoms); need branch/case handling of free binary atoms
  and/or generic decoded normalisation before a verdict. Receipt
  `t11_124_1-fwd-rounding-decide.md`; keep open.

- [ ] **T11.124.4 (P0) Filter relevant assumptions and decide outside the
  kernel.** For every bridge goal, select only hypotheses sharing variables
  with the goal (transitively through dependencies); usually a handful, not
  46. Keep the decision outside HOL and emit one certificate for the true
  branch; never run a general decision procedure as an oracle that must fail
  to return a verdict. Add measurement of assumption closure size and first
  successful branch. *Acceptance:* implementation/tests + measured closure
  reduction; pushed/mirrored.

- [ ] **T11.124.5 (P0) Make the guard permanent in every bridge, with explicit
  resource guarantees/classified refusal.** Apply the bounded assumption
  threshold guard and certificate path to all bridge routes, including the
  remaining direct `INT_ARITH_TAC` sites in `tools/bridge.ml` (approx lines
  1914, 1922, 3383, 3458, 3478, 4548, 4598, 4611, 6008), not just
  forward-Montgomery. Refuse above threshold fail-closed; no silent fallback
  to the expensive algorithm. Classify refusals explicitly and guarantee that
  a bounded path cannot reintroduce the original memory explosion. Add
  tests/static checks for every route. *Acceptance:* all routes routed/guarded,
  refusal classes/tests, equivalence/census validation plan or exact blocker;
  pushed/mirrored.

- [ ] **T11.124.6 (P0) Verify bounded-path measurements and full run.**
  Independently verify the 43× memory reduction (24,696,061,952 B →
  570,793,984 B cgroup peak; live heap 21,548,603,688 B → 488,969,632 B;
  runtime 110.928 s killed → 61.791 s) and resolve the 1200 s timeout issue so
  the development proof can complete instead of timing out without hitting
  the cap. Establish an authoritative kernel-checked verdict and peak memory
  per row; target sub-gigabyte / <1 GB execution where feasible. Do not
  compare incomplete resource-limited runs with completed runs. *Acceptance:*
  reproducible measurements + completed verdict or exact blocker/receipt;
  pushed/mirrored.

- [ ] **T11.124.7 (P0) Re-emit and re-check the full census with peak memory
  per row through the strict self-containment gate.** After generic fixes,
  re-freeze/re-emit/re-check census rows, record per-row peak memory and
  peak/certificate data, run strict self-containment validation, and update
  the memory ledger/scaling reports. Keep the pinned attempt-2 answer
  byte-identical; do not rewrite frozen sealed evidence; document digest/
  answer changes only. *Acceptance:* full census re-emission/validation report
  or exact authorized blocker; pushed/mirrored.

- [ ] **T11.124.8 (P0) Generalise bounded certificates across arithmetic
  families.** Make the bounded linear certificate a shared primitive for
  ADD/SUB carry/borrow conservation, CMUL weighted scalar relationships,
  CMADD/MADD product/accumulation, MUL/SQR product-lattice identities, TOMONT
  conversion, DEMONT reduction/output, MONTMUL cancellation, MONTSQR
  symmetric products, and modular quotient/remainder relationships where
  linear; identify nonlinear/inequality/machine-correspondence parts requiring
  their own certified constructions. *Acceptance:* family-stage ledger +
  at least one generic implementation/transfer validation or exact blockers;
  pushed/mirrored.

- [ ] **T11.124.9 (P0) Streaming and liveness-aware certificate replay; integrate
  certificates with architectural multipliers.** Replay certificates with
  bounded live state, release dead premises at last use, and make certificate
  objects reusable/canonicalisable/snapshottable/incrementally extendable/
  generalisable with explicit provenance and dependency invalidation. Ensure
  streaming/snapshot/canonicalisation do not retain unnecessary state or
  unbounded caches. *Acceptance:* integration prototype/measurements/tests or
  exact blockers; pushed/mirrored.

- [ ] **T11.124.10 (P0) Verified reflective checkers (frontier).** Establish a
  compact certificate-checker specification inside HOL once
  (`Check(A,b,q,c,λ) ⇒ Valid(A,b,q,c)`), run the checker on concrete
  certificates, and keep discovery outside the trusted kernel. Preserve
  executable-refinement (G3) obligations and independent adjudication; no
  unverified native computation replacing kernel acceptance. *Acceptance:*
  formal soundness proof + executable checker integration + measured memory/
  tests or exact blocker; pushed/mirrored.

- [ ] **T11.124.11 (P0) Permanent memory/scaling regression gates and census
  metrics.** Record peak memory per row, assert a regression gate for any
  row's peak >2× baseline, add near-linear width/instruction/relationship
  scaling tests, and publish memory per theorem, growth with width and
  certificate tightness across the census. Ensure gates cover all 246
  self-contained rows and fail closed on instrumentation mismatch. *Acceptance:*
  gates/tool/report/tests; pushed/mirrored.

- [ ] **T11.124.12 (P1) Mathematical information density and predictive
  memory-aware discovery.** Track bytes per unique node, allocated bytes per
  retained node, memory per established relationship, intermediate terms per
  final certificate, structural sharing ratio, unnecessary retained objects
  (target ~0), repeated normalisation work (target ~0), peak memory per
  completed proof and adjudicated coverage. Use memory ledger to predict
  likely memory of proof plans and select DSFB derivations by
  `J(d)=αT(d)+βM_peak(d)+γA(d)+δS(d)` subject to identical assurance; turn
  memory ledger into a predictive execution planner. *Acceptance:* metrics/
  planner prototype + matched workload/report/tests or exact blockers;
  pushed/mirrored.

- [ ] **T11.124.13 (P1) Integrate all multipliers and prioritise production
  memory reductions.** Integrate snapshots, certified canonicalisation,
  generalisation, hash-consing, liveness analysis, incremental computation,
  DSFB, dependency-directed invalidation and memory-aware mathematical
  planning over a common representation. Prioritise verified production
  improvements over standalone prototypes: one completed 10× reduction beats
  ten prototypes. Keep the 5×/10×/25×/50×/100× ladder anchored to completed
  runs (private witness ~0.39 GB is the bar; target sub-gigabyte execution),
  require authoritative kernel verdicts, and translate memory efficiency into
  accelerating the non-negotiable 898/898 objective. *Acceptance:* integrated
  implementation/measured progress + 898/898 tracking receipt; pushed/
  mirrored.

  **Native progress (items remain open):** added `certificate_families`, `assumption_closure`, `memory_regression_gate`, `memory_aware_planner`, `memory_reduction_ledger` + tests/receipt `t11_124_certificates_gates_planner_integration.md`. Measured `.8` ten families/transfer widths 2..9, `.11` fail-closed gate (246-row gap), `.12` density/`J(d)`, `.13` ladder 397,303,808 B and 279 accepted/246 strict, `.4` closure 46->6. Blockers: `.1`/`.5`/`.6`/`.7` WIP/verdict, `.9` wiring, `.10` HOL proof. All boxes open.

---

## T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19)


Bounded certificate execution is now the main direction: establish mathematical
primitives once, instantiate them across arithmetic families, and give
snapshots/canonicalisation/generalisation/DSFB/memory-aware execution a common
certificate representation. This revision is a roadmap update; the next
substantive milestone must be a completed authoritative proof with a fraction
of the previous memory and evidence that the improvement transfers.

*Progress (`t11_125_quotient_calculus_and_certificate_ir.md`):* native modules/CLIs/schema/tests for `.1` quotient calculus, `.2` telescope reuse 2..9, `.3` certificate IR/DAG, `.5` bounded replay (HOL checker open); concrete/symbolic only, no verdict path. Blockers: `.4` T11.135.1 WIP/no verdict; `.6` production integration. Boxes open.

- [ ] **T11.125.4 (P0) Completed bounded-certificate execution verdict and
  measured memory.** Close the remaining quotient-integer-rounding/decide-
  outside gap and obtain a completed authoritative kernel verdict with measured
  peak memory, not a prototype; verify quotient-atom range computation and
  Chvatal-Gomory-style rounding, no failing-proof oracle, filtered relevant
  assumptions, permanent guard in every bridge, and classified refusal with no
  silent fallback. *Acceptance:* completed verdict + measured memory + tests/
  receipt or exact blocker; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: no completed authoritative kernel verdict with measured peak memory; quotient-integer-rounding/decide-outside gap open; dev `tomont_p384` run3 stopped `FWD_SPLIT_LIMIT` depth 4 (`carry_s48`) with no verdict; active T11.135.1/T11.137.2 bridge WIP and protected OCaml. Box open.

- [ ] **T11.125.5 (P0) Compact certificate DAG, streaming replay and reflective
  checking.** Measure compact certificate structural sharing; replay streaming
  with bounded live state; investigate/prove a compact checker specification
  inside HOL so discovery stays outside the kernel and authoritative checking
  consumes compact certificates without weakening executable refinement or
  independent adjudication. *Acceptance:* prototype/formal soundness proof +
  measurements/tests or exact blockers; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* streaming-replay prototype/tests/measurements pass; exact blocker: HOL Light compact-checker specification and soundness proof not mechanised; no reflective HOL checker or authoritative verdict-path change. Box open.

- [ ] **T11.125.6 (P0) Production integration and coverage acceleration.**
  Integrate bounded certificates with snapshots, canonicalisation,
  generalisation, liveness, DSFB, dependency invalidation and memory-aware
  planning; avoid standalone prototypes; translate memory efficiency into new
  strict admissions toward 898/898; prioritise production measurements over
  roadmap expansion. Focus on asymptotic memory efficiency (a 10× constant
  win that retains exponential growth eventually fails). *Acceptance:*
  *Acceptance:*
  end-to-end production improvement + coverage tracking receipt or exact
  blockers; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: bounded-certificate IR/generalisation hooks are standalone modules/CLIs not wired into snapshots/canonicalisation/generalisation/liveness/DSFB/dependency invalidation/memory-aware planning; active OCaml bridge WIP; no strict admission or coverage increment measured. Box open.

## T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19)

The 75 residual quotient atoms are uncertifiable because their values depend on
inputs; do not branch on 32 binary carry atoms (2^32 cases). Define every atom
with generic exact equations the linear system can use so the final identity
holds symbolically for every input. Carry case splitting is at most a bounded
last resort (2–4 splits) and refused beyond.

---

## T11.127 — Carry-chain elimination, discovered construction level, theory exploration and evidence-driven search (review intake 2026-12-20)

The latest review says: hold off lifting the split limit and do not add a
bounded over-limit split fallback yet. The missing experiment is eliminating
binary carry atoms by general row-combination linear algebra before splitting,
and proving capabilities are discovered rather than human-supplied.

- [ ] **T11.127.4 (P0) Theory exploration and library learning.** Collect the
  system's own successful certificates across instances (chains of length
  2..9 from self-generated programs), anti-unify their shared shape (e.g.
  power-of-2^64 weighting and cancelled intermediate atoms) into a conjecture,
  prove the conjecture using the generic induction schema, file lemmas with a
  discovery log, and use library lemmas as first-class steps in later searches.
  Compare against QuickSpec/Hipster, DreamCoder and LEGO-Prover with actual
  cited sources; keep sealed provenance and no human-proof leakage. *Acceptance:*
  prototype/library/schema/tests + measured lemma reuse or exact blocker;
  pushed/mirrored.
  Progress: `src/tools/theory_exploration.rs` anti-unifies 16 self-generated width-2..9 certificates, checks the width-generic telescope conjecture by symbolic base/step induction, files a discovery-logged lemma and measures reuse (steps and certificate bytes reduced); arXiv sources recorded. Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* current 16 source certificates come from constructed fixture instances, not the system's real elimination row combinations; relabel as generalised from constructed examples, anti-unify real branch-53/other elimination rows (T11.136.12), grow corpus past 5 programs, and HOL replay of the induction check remains open. Box open.

- [ ] **T11.127.6 (P0) Measurable-progress proof search.** Treat construction
  as search over primitives (simulate, linearise, eliminate, round, split,
  apply library lemma, induct), guided by free binary atoms, rank deficiency,
  obstruction witnesses, residual degree and memory. Turn obstructions into
  subgoals rather than dead ends; measure discovered fraction (steps from
  discovered strategies/lemmas vs declared primitives), library growth/reuse,
  and transfer to sealed closures on unseen families. *Acceptance:* search
  prototype/metrics/tests + measured results or exact blocker; pushed/mirrored.
  Progress: `src/tools/progress_search.rs` implements all seven primitives with guidance metrics, obstruction-to-subgoal handling, discovered fraction, library growth/reuse and synthetic `sub_borrow_conservation` transfer; sealed-closure transfer is an exact blocker (protected targets unprobed). Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* measured transfer is synthetic only (`sub_borrow_conservation` fixtures); sealed-closure transfer was not probed; discovered-fraction counts a lemma generalised from constructed examples; real-row discovery/relabel tracked by T11.136.12. Box open.

- [ ] **T11.127.12 (P1) Memory-complexity research programme.** Build
  controlled admissible populations independently varying arithmetic width,
  instruction count, relationship density, coefficient size, dependency depth
  and speculative construction count; estimate empirical M(n) ≈ a n^k + b
  growth and reduce growth rate/asymptotics; evaluate 2x/5x/10x/25x/50x/100x
  ambitions only on completed equivalent workloads (not the incomplete 22.82
  GiB run as denominator). *Acceptance:* population/growth measurement/report/
  tests + measured result or exact blocker; pushed/mirrored.
  Progress: honest plan/blocker recorded (no fabricated measurement): controlled populations varying width, instruction count, relationship density, coefficient size, dependency depth and speculative count need repeated runs and a completed equivalent-workload denominator; the incomplete 22.82 GiB run is not a denominator. Existing hooks (`memory_efficiency` scaling, `liveness`) are substrate only. Box open.

- [ ] **T11.127.13 (P0) Coverage leverage and production integration.** Tie
  every new primitive to the coverage frontier; compute prospective marginal
  leverage L(c)=Delta accepted/C_engineering on admissible workloads with
  capability interactions accounted for; document additional required
  capabilities and translate improvements into strict authoritative admissions
  toward 898/898. *Acceptance:* leverage report + prospective evaluation/tests
  + admission progress or exact blocker; pushed/mirrored.
  Progress: honest plan/blocker recorded: prospective leverage `L(c)=Delta accepted/C_engineering` requires end-to-end strict admissions on admissible workloads and the active T11.135.1/protected-target boundaries; no admission or leverage number claimed. Native primitives exist for later attribution; box open.

- [ ] **T11.127.15 (P0) Closed-loop autonomous construction engine.** Join the existing parts (refusal -> propose facts -> test -> prove -> retry) into one unattended loop with nobody intervening. Parts: relations found by running the decoded code (not hand-enumerated), an intervention count per target measuring independence, and loop invariants. Acceptance replay: remove hand-supplied rules, run the saved dumps, and count how many the engine recovers with no human input. *Acceptance:* implementation/tests + measured replay/compression/recovery/receipt; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: existing parts are not joined into one production loop — `closed_loop.rs` is a residual-driven trait driver over a caller `Prover` with no offline concrete prover; `progress_search.rs` runs on synthetic telescope tasks; `branch_explain` consumes already-linearised saved dumps (not decoded-code simulation); no decoded-code→relations generator wired to a proof/retry loop, no kernel dump replay path, and no intervention-count/invariant ledger for a unified loop. Box open.

- [ ] **T11.127.16 (P1) Successor capabilities and constant-time proofs.** Add tracked items for code generation, search over instruction choices, cycle measurement, and constant-time properties; bring constant-time forward because working proofs exist and crypto libraries require it. *Acceptance:* tracked items/evidence or exact blockers; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* tracked items exist in backlog; working constant-time evidence exists (`relational_ct.rs`, kernel-checked XCII.697/XCII.710); exact blockers: no active promoted constant-time item, no cycle measurement, caller-supplied latency assumptions, no general verifier/certificate pipeline or coverage row. Box open.

- [ ] **T11.127.14 (P1) Separate implementation-isolated from end-to-end
  architectural comparisons.** Extend the measurement gate to distinguish
  controlled identical-workload/identical-policy implementation comparisons
  from end-to-end architectural comparisons (same theorem/assurance, different
  algorithms/certificates/strategies); require physical, managed, mathematical
  representation, execution, certificate, assurance, provenance and
  reproducibility dimensions; reject invalid comparisons automatically. Do
  not require identical intermediate representations where that would block
  evaluating better algorithms; never compare different theorem semantics.
  *Acceptance:* gate/schema/report/tests; pushed/mirrored.
  Progress: honest plan/blocker recorded: separating implementation-isolated from end-to-end architectural comparisons requires extending the measurement gate with identical-workload/policy vs architectural classes and eight dimensions; the current amplification metrics report/regression gate is structural only and does not claim the extended gate. Box open.

## T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20)

- [ ] **T11.128.1 (P0) Formal algebra of mathematical assurance.** Formally
  specify operations on evidence beyond Γ⊢P: reuse, compose, compress without
  losing mathematical meaning, applicability after change, migrate to another
  verification foundation, recover after corruption, weaken assumptions,
  independently reconstruct; give each formal semantics and mechanically
  established soundness properties; concentrate original research here.
  *Acceptance:* formal specification/soundness proofs or exact blockers +
  prototype/tests/receipt; pushed/mirrored.
  Progress: `src/tools/assurance_algebra.rs` + schema/CLI/tests + decision 0040; 9/9 invariant checks, 16 formulas/5120 rule checks/256 statements, invalid-promoted=0. Blocker: executable fragment checks, not formal HOL proof. Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: universal soundness properties are executable finite-model checks and proof sketches for a declared small fragment, not a mechanised HOL/Lean theorem; no kernel-checked algebra soundness proof. Box open.

- [ ] **T11.128.5 (P0) Formalised assurance acceptance gate.** Require all
  applicable conditions: cryptographic authenticity/authorised signer; exact
  artifact digest integrity; independent proof replay; semantic correspondence
  to the actual artifact; assumption closure; defeater closure; dependency
  applicability; policy compliance; freshness/non-revocation. Formally verify
  that no transition lets untrusted, incomplete, conditional or expired
  evidence become an unconditional assurance verdict; adversarial tests.
  *Acceptance:* formal policy/soundness proof or exact blocker + gate/tests/
  receipt; pushed/mirrored.
  Progress: `assurance_gate.rs` + schema/tests; 9 conditions, 19 adversarial refused, 512 states/9216 transitions/0 violations. Blocker: no external PKI; prototype, not parser proof. Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: formal policy/soundness proof not mechanised (exhaustive 512-state/9216-transition executable model only) and no external PKI/Fulcio identity; parser/HMAC proof absent. Box open.

- [ ] **T11.128.8 (P0) Executable checker refinement boundary extended.**
  Extend executable correspondence to `RustAccept(b) => exists c, Decode(b)=c
  and Valid(c)` covering malformed input, integer promotion, dependency
  validation, resource exhaustion and verdict serialization; prioritise
  verified procedures outside the existing trusted kernel; no unverified
  native computation replacing kernel acceptance and no TCB expansion.
  *Acceptance:* refinement statement/proof or exact blocker + tests/receipt;
  pushed/mirrored.
  Progress: `checker_refinement.rs` + schemas + 4 tests; 29 obligations (4 accept validated, 25 reject refused), serialization 11/11; no TCB expansion. Blocker: formal Lean/HOL proof open (`verification/tnps/README.md` G2/G3). Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: no mechanised Lean/HOL refinement proof connecting Rust `Certificate::parse` + `native::check` to the Lean model (`verification/tnps/README.md` G2/G3 open); executable obligation matrix only. Box open.


## T11.131 — Rust port of all Python tooling (review intake 2026-12-20)

The user directive is explicit: Python was prototyping only and everything in
Python must be ported to Rust. No new Python is permitted; T11.130 must be
implemented in Rust. Port in dependency order, preserve behaviour/exit codes/
schemas, add Rust tests, and remove Python only after its callers are ported.


## T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21)

Scope rule: no new research axis. Finish native Rust consolidation with
behavioural parity, keep assurance-boundary reference oracles, establish
Python-independent gates, benchmark the consolidated system, then direct the
resulting leverage to formal soundness closure and 898/898 coverage.


## T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21)

Review finding: reusing a verdict decides the verdict without running the old
kernel, and Kanon disallows a cache that decides a verdict. No new command
surface expansion; these are P0/P1 acceptance checks against existing
implementation first.



- [~] **T11.134.14 (P0) Run the tomont_p384 branch-53 experiment with the
  obstruction explainer first.** Classify branch 53's 12 residual `bitval`
  atoms, verify cancelling combinations, run T11.127.1 offline first; wire
  general binary elimination, remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3`, validate
  chains 2-9 + witness, run dev `tomont_p384` capped; report verdict/blocker.
  *Progress (`t11_134_14-branch53-bridge-experiment.md`):* bitvals 12->6->0;
  bounded elimination wired (`checks=270 failures=0`); dev `tomont_p384`
  timeout 59 entries; `dev_real_p384` checked.

## T11.130 — CLI observability follow-ups (2026-12-20)


---

## T11.135 — Root elimination, parity fixes and review intake 2026-12-22

- [~] **T11.135.1 (P0) Root and per-split elimination for development
  tomont_p384.** Offline joint elimination over every binary atom (carries
  first, select flags last), requiring 0 bad binary atoms and constant
  divisible by p in each select-flag split case. Add exact quota/remainder
  rows/bounds for the 32-bit split (`q = sum div 2^32`, `r = sum mod 2^32`)
  and identify atom 63 (`word_and 4294967295 sum_s157`, bounds 0..1) with an
  exact low-half mask row. Re-run branch 53 and branch 19 dumps. Move generic
  elimination ahead of every split at root and each split point in
  `tools/bridge_fwd_mont.ml`, split only on select flags where appropriate, and
  record outer branches, max binary atoms per branch and total split nodes.
  Remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3`; change
  `tests/t11_131_8d_batch/bridge_fwd_cert.rs` assertions from identifier
  presence to behaviour (short chains close, no target/modulus/atom special
  cases). Run dev `tomont_p384` under `tools/cap.sh` (one proof build at a
  time) and report actual kernel verdict or exact blocker. *Acceptance:*
  offline basis/rows + general implementation/tests + dev verdict or exact
  blocker + measurement/receipt; pushed/mirrored.
  *Progress (`t11_135_1-root-elimination.md` etc):* root/per-split elim, TEL
  removal, offset rewrite, rem/quo columns, dumps (`checks=343 failures=0`);
  dev_real checked; dev tomont refusal; mod-p closure wired.


- [ ] **T11.135.4 (P1) Branch-tree execution model for ETA.** Feed the estimator the outer branch count, branching rate per split and binary atoms remaining per branch; calibrate on actual/interrupted runs; keep cold-start honest. *Acceptance:* estimator/schema/tests/receipt; pushed/mirrored.

- [ ] **T11.135.5 (P1) Widen preemption differential tests; honest cross-platform claims.** Run controlled/pure paths over committed, malformed and red-team certificates; cancel at every checkpoint (never accepted/refused); audit the 41 Unix-only files, guard fallbacks, correct wording. *Acceptance:* tests/audit/receipt; pushed/mirrored.

---

## T11.139 — Owner decision 2026-12-25 (mulx/adcx/adox, AMONTSQR binding, withdrawn prereg, Python prevention)

Owner: sealed `x86.bignum_tomont_p384` spend NOT authorised; withdraw prereg unspent; leave `x86.bignum_tomont_p384_alt` held-out. Preserve 279-row gate and proof-access; Python refused by committed PATH shim.

- [ ] **T11.139.18 (P1) Compositional semantic lifting.** Reuse certified mask meaning (`w=(2^64-1)c`, `word_and(K,w)=Kc`, neg mask) through existing arithmetic structure compiler/product lattice/certificates; no parallel subsystem; transfer. *Acceptance:* wired code/tests + receipt.
- [ ] **T11.139.19 (P1) Counterexample-directed conjecture refinement.** Refine failed conjectures into weaker provable relations (mod 2^64, carry-difference, conditional) via DSFB/quotient/lattice machinery; deterministic bounded candidates; simulation outside trust. *Acceptance:* implementation/tests + receipt.
- [ ] **T11.139.20 (P1) General SHLD and SBB-mask semantic relationships.** Certified relationships preserving flags/widths/signedness/exact semantics; private fixtures + incorrect controls; p521 `shld` / `p256_alt` `sbb r,r` leads. *Acceptance:* code/tests/kernel validation + receipt.
- [ ] **T11.139.21 (P1) Capability monotonicity and cost accounting.** Account for `tomont_p256` runtime under comparable conditions; measure inference cost/benefit; every frozen engine proves everything the previous engine did plus something new. *Acceptance:* measurements + receipt.
- [ ] **T11.139.22 (P1) Semantic coverage and capability metrics.** Report autonomous construction, checked outcomes, semantic coverage (instructions→relationships, `FWD_MISSING_EQUATION`), residual independent atoms and computational expenditure per routine. *Acceptance:* tool/report + receipt.
- [ ] **T11.139.29 (P1) Domain-specific certificate substitution.** Audit expensive general-purpose `INT_ARITH_TAC`/search callsites in bridges; replace where exact rational/integer/modular certificates exist (Farkas rational + integer modular/divisibility where needed); reuse existing certificate calculus; tests/transfer. *Acceptance:* code/tests + receipt.
- [~] **T11.139.32 (P0) Exact sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt`.** Full pipeline with final freeze `4d3458d8` and real caps/timeouts: preregistration, launch, kernel run, CheckedVerdict, saved evidence; no protected target access/spend; no engine edits. *Acceptance:* stage-by-stage evidence + receipt.
  *Progress (`t11_139_sealed_pipeline_rehearsal.md`):* native pipeline passed at host-compliant 2G diagnostic (`CheckedVerdict` `hyp=0 frees=0 mask=[1,2,3]`, adjudicate rc=0, emission 822139 B `86bafd9c…`); real 16G/8G preflight refused at 8 GiB available; 16G rerun pending >=48 GiB; no protected access/spend.
- [ ] **T11.139.35 (P1, HOLD until after sealed spend) Additional admission to 286/898.** Sanctioned transactional admission of `x86.bignum_tomont_p256_alt`, `x86.bignum_cmul_p256`, `x86.bignum_cmul_p256_alt` after the spend; do not run before it. *Acceptance:* tool output + ledger + receipt.
- [ ] **T11.139.36 (P0) Instrumentation anchor unit-test validation.** Rebuild/run the measurement-only diagnosis anchor test on a compliant host; anchor check 45/45 already recorded. *Acceptance:* test output + receipt.
- [ ] **T11.139.37 (P0) Superseding immutable preregistration with corrected stopping rule.** Preserve `preregistration_t11_139_final_engine.json`; write new superseding prereg pinned to freeze `4d3458d8`: infrastructure failure (host-memory preflight, jail launch before target execution, independent infra) permits retry/controlled recovery under identical engine/config/target/resources/policy; target-dependent outcomes (emission refusal/timeout/resource exhaustion, construction resource exhaustion, kernel refusal/residual/timeout/resource, CheckedVerdict) are final. Experiment begins when engine accesses target (emission included). If emission completed preserve exact bytes/digest, no regeneration; no dev-agent inspection of protected intermediates during recovery. No protected access/spend; owner authorisation still required. *Acceptance:* prereg + digest + diff + receipt.
- [ ] **T11.139.40 (P0) Real-cap rehearsal, attestation finalisation and guarded protected attempt.** Wait for compliant memory (>=60GB; 16G/8G caps), rerun `x86.bignum_tomont_p384_alt` rehearsal, finalise guard/harness manifests + attestation + digests per superseding prereg, pass native preflight/spend gate, then execute ONE protected attempt only after explicit owner authorisation; preserve outcome unchanged. *Acceptance:* rehearsal/preflight verdict evidence or exact blocker; no unapproved probe.
- [ ] **T11.139.38 (P1, post-evaluation) P384/P521 CMUL obstruction + quotient-error envelope.** Compare 9-atom residual systems (36/39 rows); identify shared cause (missing quotient relation/elimination/envelope/integer-modular/mask link). Investigate `p=2^n-delta`, `N=h*2^n+ell`, `q=h+k`, `R=ell+h*delta-k*p` bound recovery; no modulus recipes/split increase/duplicate solvers; shared inference after sealed evaluation. *Acceptance:* analysis/receipt + code/tests/kernel/transfer when allowed.
- [ ] **T11.139.39 (P1, post-evaluation) Exact SBB/NOT mask composition.** Recover `sbb c,c` (`c=(2^64-1)b`) then `not c` (`c=(2^64-1)(1-b)`) via compositional lifting; fixtures/controls; kernel validation; no engine edits before sealed evaluation. *Acceptance:* code/tests/kernel + receipt.
