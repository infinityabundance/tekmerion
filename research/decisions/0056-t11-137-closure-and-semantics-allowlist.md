# 0056 — T11.137 closure: live dump case conditions, locked `base.ml` hash-only allowlist and authorised emission-census refresh

- **Status:** Accepted (orchestrator finalised)
- **Date:** 2026-12-29
- **Author:** T11.137 implementation agents (T11.137.6/.8 and T11.137.7 packages); orchestrator finalisation
- **Related:**
  - `TODO.md` T11.137 (all eight items; archived in `research/todo-archive/T11.137.md`)
  - `research/receipts/t11_137_closure.md`
  - `research/receipts/t11_137_6_8_dump_case_condition.md` and
    `research/receipts/t11_137_6_8_dump_case_condition_measurements/`
  - `research/receipts/t11_137_7_byte_order_admission_base_ml_and_census.md`
    and `research/receipts/t11_137_7_measurements/`
  - `research/receipts/t11_137_2_*.md`,
    `research/receipts/t11_137_intake_and_montmul_width_regression.md`,
    `research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md`
  - `tools/bridge_fwd_mont.ml`, `src/tools/semantics_model_allowlist.rs`,
    `src/tools/admission_lifecycle.rs`, `src/tools/admit_candidates.rs`
  - `research/axis-a/isa-semantics-model-allowlist.json`,
    `research/axis-a/current-emission.csv`
  - Decisions 0002, 0016, 0034, 0038, 0042, 0043, 0050, 0055

## Defect

T11.137 left three implementation gaps beyond recorded offline work:

1. Branch dumps from `tools/bridge_fwd_mont.ml` did not state the active branch
   case assumptions, so a branch dump could be mistaken for the root state
   (T11.137.6/.8).
2. The 16 derived byte-order rows still referenced unbound sibling theorems in
   their accepted answers, the emission census was stale under decision 0034,
   and the locked `arm/proofs/base.ml` semantics model had not been classified
   or admitted by hash into the sanctioned admission path (T11.137.7).
3. The five previously failing drift tests and the honest strict count needed
   to be confirmed after the authorised census refresh (T11.137.7).

## Decision

1. **Live dump case conditions (T11.137.6/.8).** `tools/bridge_fwd_mont.ml`
   gains a bounded case-condition field: `fwd_dump_case_atoms_of_extra` extracts
   `(atom, value)` pairs from the branch split assumptions in `prove_depth extra`
   using `dest_eq` + `fwd_cert_int_lit_value` (no target, modulus, register or
   atom-name literal), capped at `fwd_dump_max_case_atoms = 64` and cleared on
   every attempt exit path. `fwd_dump_render` emits deterministic
   `case <id> <value>` body lines and header tokens `case=root|branch` and
   `case_conditions=<n>` while keeping the header starting `n_atoms=`;
   `parse_dump_text` continues to ignore unknown body lines and preserves the
   header tokens in `parsed.header`. Existing dumps remain valid. The bridge
   selftest gained three generic checks and reports
   `BRIDGE_FWD_CERT_OK checks=448 failures=0`. The native refreeze moved
   `research/sealed/frozen.json` `535daf1b…`→`840f5b0f…`,
   `tools/bridge_fwd_mont.ml` `57bbddf2…`→`c3cbbd09…` and the construction
   closure `7c03dd79…`→`92822331…`; release emitters and the artifact store are
   unchanged (`verify=ok artifacts=2`) and the full digest ripple was performed
   natively.

2. **Locked `base.ml` classification and hash-only allowlist (T11.137.7).**
   The locked proof trees were not read or unlocked. The digest-matching
   readable copies `.bench/dropin/{arm,x86}/proofs/base.ml` were read and
   classified: both contain only loader/background directives
   (`loads`/`needs`/`loadt`/`prioritize_*`/`extra_word_CONV`/`update_database`)
   and zero proving constructs (`prove`, `new_axiom`, `new_definition`,
   `theorem`, `LEMMA`, `_TAC`, `ASSUME`, `DISCH`, `let`, `load_path`), giving
   `shared_machine_semantics_loader_no_proofs` for digests `4e08e32c…` (arm,
   3,174 B) and `0883b22b…` (x86, 2,515 B), which match the recorded
   locked-tree digests in accepted observations. Committed
   `research/axis-a/isa-semantics-model-allowlist.json` records only the
   hashes, sizes, classification and provenance sources.
   `src/tools/semantics_model_allowlist.rs` validates it fail-closed and is
   wired into `admission_lifecycle::derive_semantics_model` (cross-check and
   additive derivation fields) and `admit_candidates::existing_admission_requirements`
   (a locked `base.ml` with a matching allowance no longer raises the
   `isa-semantics-model-unavailable` blocker; without a match the blocker stays).
   Tests: lib 4/0, `t11_137_7_semantics_model_allowlist` 4/0,
   `t11_139_admission_lifecycle` 9/0. The legacy `evidence_metrics`/`re_adjudicate`
   semantics reads were intentionally left untouched and are recorded as a
   boundary.

3. **Authorised 286-task emission-census refresh (T11.137.7).** With the
   owner's authorisation, `target/debug/emission_census` re-emitted all 286
   accepted rows (rc=0, rows=286, emitter source identity `f82990ba…`, cap
   peak 369,564 kB, 326.5 s): `research/axis-a/current-emission.csv` moved
   `3d5f5a41…`→`b1bfce00…`, matches yes/no `240/46`→`146/140`, with 7 command
   changes; the 94 `yes→no` rows reflect current emitter bytes (including the
   inlined `tools/bridge.ml` `blc_*` certificate block) differing from the
   accepted answer bytes, not answer regressions. The 32-command native chain
   and native fixture refreshes were run (`fixture_refresh --check` `OK
   entries=12`, citation preserved). The one stale test assertion in
   `tests/evidence_lifecycle.rs` was updated to the honest refreshed census
   (`currently_reproducible: yes=146 no=140 unknown=0`) because its own
   comment specified fail-closed until re-emission refreshed the census.

4. **Verification and honest strict count (T11.137.7).** The five previously
   failing drift tests pass (`t11_131_7h` 11/0, `t11_131_2b` 12/0,
   `evidence_lifecycle` 26/0). A bounded generation probe reports
   `self_contained=16 unbound=17`; no sanctioned repair evidence was applied
   and official coverage stays **286/898**. The strict headline stays honestly
   **253 self-contained accepted + 33 pending repair**; no strict 262/269 claim
   is made.

5. **T11.137 closure and archive.** All eight items are closed with evidence:
   `.1` seven-atom generic conflict cancellation test 3/0 plus later live
   development and sealed verdicts; `.2` verified mod-p PASS, generic
   `fwd_modular_reduce` before splits, exact remainder and tests (noting
   T11.135.1 remains open for its own broader root/per-split acceptance);
   `.3` exact montmul-width blocker and hand-guided `never_emitted` census;
   `.4` `AGENTS.md` §11 no-Python/frozen-oracle rule; `.5` priority-order audit;
   `.6/.8` offline results, exact blockers, live case field and refreeze;
   `.7` census, classification/allowlist, five tests and honest strict count.
   The section is archived to `research/todo-archive/T11.137.md`.

6. **No coverage, admission or protected-boundary change.** Coverage stays
   286/898, the 279-row historical evidence is preserved, no protected target
   or sealed outcome evidence was accessed, and no release emitter binary
   changed.

## Honest limits

- The case-condition dump field is diagnostic metadata: it does not alter the
  solver, split plan or limits, and the `case` body lines are intentionally
  ignored by the parser (header tokens are exposed).
- The `base.ml` allowlist applies only to the locked shared semantics loader;
  it does not extract or admit any proof definition, and legacy
  `evidence_metrics`/`re_adjudicate` locked-file read paths remain unchanged
  and fail closed as recorded.
- The census refresh records current debug-emitter output; 140 rows record
  `matches=no` against accepted answers. No accepted answer, coverage row or
  admission record was changed, and the 16 byte-order rows remain pending
  sanctioned repair/admission (probe `self_contained=16`; strict count
  unchanged).
- One historical accidental `python3 --version` probe during the T11.137.7
  package is disclosed in its receipt; no Python was used for any work, edit,
  build, test or measurement.
- Refreeze changes `frozen.json` and `bridge_fwd_mont.ml` only; the two release
  emitters and artifact store are unchanged and verified.
