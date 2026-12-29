# 0055 — T11.136 final review intake: hand-guided dev rows, pinned attempt-2 inputs and real-row theory evidence

- **Status:** Accepted (orchestrator finalised)
- **Date:** 2026-12-29
- **Author:** T11.136 implementation agents; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.136 (all 15 items, now archived in
    `research/todo-archive/T11.136.md`)
  - `research/receipts/t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`,
    `t11_136_3_7_8_11_13_14_governance_fixes.md`,
    `t11_136_4_6_10_ots_prereg_reachability.md`,
    `t11_136_5_9_dev_rows_and_cgroup_workers.md`,
    `t11_136_5_harness_gap_census.md`,
    `t11_136_6_pinned_inputs_audit.md`,
    `t11_136_12_theory_exploration_real_rows.md`,
    `t11_136_completion_audit.md`,
    `t11_136_closure.md` and their measurement directories
  - `research/dev-corpus/mont/hand-guided-rows.json`
  - `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/pinned-inputs.json`
  - `src/tools/theory_exploration.rs`, `src/tools/progress_search.rs`,
    `src/tools/construction_boundary.rs`, `src/tools/dev_row_freeze_census.rs`,
    `src/tools/worker_cgroup.rs`, `src/tools/decision_0036_audit.rs`
  - Decisions 0036, 0038, 0027, 0045, 0050

## Defect

Three categories of defect were open after the 2026-12-23 review intake:

1. **Dev-corpus truthfulness.** Seven rows (`arm.bignum_madd_dev_n4`,
   `arm.bignum_montmul_dev_n4..n9`) were counted as "drifted" although the
   widths 4..9 were produced by committed hand-guided OCaml helpers, not the
   Rust emitter; the census could not distinguish "never emitted by this
   emitter" from "drifted from a prior emission".
2. **Attempt-2 preregistration reproducibility.** The attempt-2 builder hashed
   live, git-ignored `.bench/` files and local binaries, so later source edits
   could move the historical expected document; there was no committed list of
   the exact pinned inputs.
3. **Theory-exploration overclaim.** The `weighted_carry_telescope` discovery
   log labelled a lemma generalised from 16 constructed fixture certificates as
   "discovered", had no real branch-row corpus and no real elimination-row
   anti-unification, and the native symbolic induction check was not clearly
   distinguished from a HOL Light kernel theorem.

## Decision

1. **Hand-guided vs emitted census status.** `research/dev-corpus/mont/hand-guided-rows.json`
   marks the seven rows and `dev_row_freeze_census` reports
   `status: "never_emitted"` only when the emitter refusal matches the recorded
   signature; unmarked drift, a wrong refusal signature, input drift, or a real
   emission still count as drift. The census truthfully reports
   `rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0
   all_rows_reemitted=false`; hand-guided rows are labelled in
   `research/dev-corpus/mont/README.md`. No OCaml strategy is ported into Rust
   (decision 0038) and no scaling claim is made from those rows.

2. **Pinned attempt-2 inputs and historical immutability.** All 33 fixture
   files are pinned with provenance in
   `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/pinned-inputs.json`
   (schema `tekmerion.attempt2-prereg-pinned-inputs/v1`), distinguishing the
   hashed `.bench/problems.json` and local `target/release/{emit,emit_x86,guard,adjudicate}`
   inputs from the 13 `.bench` command/document occurrences. Later source edits
   leave the historical expected document byte-identical (SHA-256 `cfe29b83…`);
   the anchored preregistration `f9855d0b…` and `.ots` `de115b07…` are
   unchanged. The historical expected hash is restored as a fixed expected
   value, not recomputed from live files.

3. **Honest origin vocabulary and real-row corpus.** `theory_exploration`
   introduces `origin_kind` (`generalised_from_constructed_examples`,
   `discovered`), `source_provenance` and `kernel_theorem_status` on discovery
   logs; `weighted_carry_telescope` is relabelled
   `generalised_from_constructed_examples`. The real-row collector parses
   committed dumps and `rows_raw` JSON with exact `BigInt` arithmetic and
   sha256 provenance: 35 listed files = 27 dumps (17 canonical digests + 10
   duplicates) + 8 rows_raw JSON, 25 distinct source digests, 17 documented
   programs/branch states, 5,162 real dump rows, 114 real elimination
   combinations, 5,276 real instances, with 16 constructed fixtures kept
   separate. Real-row anti-unification and a `signed_power_of_two_64`
   classifier run over that corpus; the emergent power-of-2^64 weighting is
   logged as discovered (`discovery-0002-power-of-two-64-weighting`,
   `emerged=true logged_as_discovered=true`; 20 provenance certificates + 35
   file entries; 2,492/5,162 rows carry a power-of-2^64 coefficient; all
   source-row multipliers are signed powers `(2^64)^k`, k 0..3; 94
   combinations with positive exponent, 111 with positive 2^64-power
   coefficient). `progress_search` uses the same honest
   `generalised_from_constructed_examples` origin and renamed fields.

4. **HOL replay blocker recorded, not claimed.** The generic induction check is
   exact symbolic algebra in the native Rust checker, not a HOL Light kernel
   theorem. The report records `native_check_is_hol_kernel_theorem=false`,
   `kernel_theorem_claimed=false` and an open `hol_replay_blocker`; no HOL
   Light or OCaml build/run was performed and no kernel theorem is claimed.

5. **Supporting governance repairs in the same intake.** Residual-directed
   discovery (DSFB) acronym definitions in `CHANGELOG.md` and `SOUNDNESS.md`
   make `receipt_lint .` clean; `fixture_refresh` requires a non-empty written
   reason per file (`fixture_refresh --check` reports `OK entries=12`); the
   trust-guard audit records `library_trust_guard.rs` unchanged around the hash
   move and attributes it to the `sealed_clean_capture.rs` commit;
   `math_dependency_metrics` renames the metric to `private_corpus_success`
   with `outside_private_corpus_success: 0`; `construction_boundary` records
   the two stale `FWD_WC_TEL_2`/`FWD_WC_TEL_3` violations as resolved and
   verifies their tokens are absent; the decision 0036 audit ledger records 45
   modules (`wired_production=3 wired_shared=1 prototypes=26 diagnostic=15`);
   per-child worker memory isolation moves from `RLIMIT_AS` to validated
   cgroup v2 `memory.max`/`memory.swap.max=0` (`src/tools/worker_cgroup.rs`,
   `tools/sealed_clean_fork_server.ml`); reserve entrypoint reachability
   excludes the spent `arm.bignum_tomont_p384` and rehearses the untouched
   `arm.bignum_tomont_p521` with `protected_target_probed=false`,
   `reserve_spend_applied=false`, `answer_written=false`. Closing the archive
   required an honest checker correction: `doctrine_laws` now accepts a
   checklist `todo_id` that is active in `TODO.md` or archived under
   `research/todo-archive/` (a completed item keeps its historical declaration),
   with a new control in `tests/t11_128_doctrine_laws.rs`; the 15 T11.136
   declarations therefore stay valid after archival and unknown ids are still
   refused.

6. **No construction freeze, release, coverage or protected-boundary change.**
   `research/sealed/frozen.json` remains `535daf1b…`, the bound bridge hashes
   are unchanged (`tools/bridge.ml` `d361e6a4…`, `tools/bridge_cmul.ml`
   `c5eb5b67…`, `tools/bridge_fwd_mont.ml` `57bbddf2…`), release emitters are
   unchanged (`8e1a911e…` / `bbc2eae1…`), `freeze_sealed_engine --verify` and
   `frozen_artifact verify` report `verify=ok` / `verify=ok artifacts=2`, and
   official coverage stays **286/898** with the 279-row historical evidence
   preserved. No protected target or sealed outcome evidence was accessed.

## Validation

- Final capped offline no-fail-fast Rust suite: **577 test targets, 4,775
  passed, 0 failed, 9 ignored** (`rc=0`, cap not fired, `free -g` preflight
  recorded); output stored under
  `research/receipts/t11_136_closure_measurements/` and the T11.136.12
  measurement directory.
- `receipt_lint .` and `receipt_lint research/receipts`: 0 offenders.
- `schema_conformance --root .`: ok, breaking 0.
- `todo_lint --root .`, `todo_index --check`, port inventory/acceptance/parity
  checks, `fixture_refresh --check`, `math_dependency_metrics --check`,
  `coverage_frontier_metamorphic --check`, `construction-boundary --check`,
  `decision_0036_audit --check --git-check` and `ots_status --check` all pass
  as recorded in `research/receipts/t11_136_closure.md`.

## Honest limits

- Two historical `.ots` anchors still report `target_match=NO`
  (`research/axis-a/sealed-reserve.json.ots`,
  `research/sealed/reserve-populations-v4-eligibility.json.ots`); the stamped
  snapshots and current-target distinction are verified and the anchors were
  not rewritten.
- The attempt-2 fixture is the synthetic reduced fixture (`cfe29b83…`), not the
  anchored full attempt-2 preregistration (`f9855d0b…`), which remains
  unchanged and anchored.
- The real-row corpus is finite (17 documented programs/branch states) and is
  not an unseen population; no cross-program generalisation claim is made.
- The power-of-2^64 weighting finding is an exact structural observation over
  committed real rows; no width-generic induction proof or HOL kernel theorem
  is claimed for it.
- T11.136.2's development `arm.bignum_tomont_p384` row ended at the recorded
  split-depth blocker and is not replayed; later sealed evidence covers
  `x86.bignum_tomont_p384` and rehearses `x86.bignum_tomont_p384_alt`.
- `dev_row_freeze_census` still reports `all_rows_reemitted=false`; the seven
  hand-guided rows remain `never_emitted` by the Rust emitter and no
  re-emission is claimed.
