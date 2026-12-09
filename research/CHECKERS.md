# Checker inventory — one known-wrong input per checker (T11.64.11)

A *checker* here is a function, binary or script that returns a verdict:
**accepted / verified / checked** versus **refused / rejected / open**. This
inventory lists the checkers on the evidence path in `tools/`, `src/tools/`,
`src/bin/` and the evidence scripts, with **one concrete known-wrong input** that
the checker refuses, and the test or command that demonstrates the refusal.

Status legend:

- **controlled** — a test or command in this tree feeds the known-wrong input and
  asserts the refusal. The reference is a `path::test` (a Rust test function) or a
  shell command.
- **untested** — a known-wrong input and a control command exist, but the control
  cannot run cheaply in `cargo test` (it needs the stamped HOL Light image under
  `.bench/` or a full `cargo package` built from the crate). The command is given
  so it can be run deliberately; it is not invented.
- **fail-open** — no known-wrong input exists yet. These are collected in the
  final section with what would be needed. A checker in this state is treated as
  fail-open until it has one.

## The table

| # | Checker | Path | What it decides | Known-wrong input it refuses | Control | Status |
|---|---------|------|-----------------|------------------------------|---------|--------|
| 1 | Montgomery telescope `telescope_check` | `src/tools/arith_derive/montgomery.rs` | Whether a ratio-`B` pass telescopes under the machine's **truncated** multiply, with entry carry `e = z0·C_inv − u·n0` | The old target `e = z0·C_inv` (bare), which the symbolic-only transport accepts | `src/tools/arith_derive/montgomery.rs::the_telescope_check_refuses_the_old_entry_carry_target` | controlled |
| 2 | Summation certificate `SummationCertificate::check` | `src/tools/arith_derive/sum.rs` | That the telescoped certificate replays, its lemma and domain bind, and the interior state cancels | A tampered result; a natural-number lemma offered for a signed sum | `tests/tools_arith_derive.rs::a_tampered_certificate_is_refused` | controlled |
| 3 | Summation premise lift | `src/tools/arith_derive/sum.rs` | That a recorded intermediate premise is the one the lift produced | A tampered intermediate premise | `tests/tools_arith_derive.rs::a_tampered_intermediate_premise_is_refused` | controlled |
| 4 | Range subject / adoption `RangeObligation::adopt_certificate` | `src/tools/arith_derive/range_engine.rs` | That a range certificate was minted for this exact subject/context digest | A certificate minted for executable A offered to executable B (same quantity and bound) | `tests/range_engine.rs::a_certificate_for_one_subject_is_not_reused_for_another` | controlled |
| 5 | Range premise binding | `src/tools/arith_derive/range_engine.rs` | That the consumed premises are part of the subject/context digest | Same quantity and bound, different premise | `tests/range_engine.rs::the_premise_is_part_of_the_subject_digest` | controlled |
| 6 | Sealed source freeze `verify_source` | `src/tools/freeze.rs` | That the sealed source closure equals the working tree | One byte changed in a sealed source file | `tests/tools_freeze.rs::source_refusals` | controlled |
| 7 | Freeze configuration `verify_against` | `src/tools/config.rs` | That the recorded effective configuration equals the live one | A variable recorded unset that is now set (and the reverse) | `src/tools/config.rs::verify_against_accepts_a_match_and_names_a_mismatch` | controlled |
| 8 | Sealed-capture adjudicator | `src/bin/capture_outcome.rs` | The capture outcome (`Closed` / `Residual` / `Unobservable`) | A `Closed` capture whose adjudication is a `Rejection`; a theorem name that is a superstring | `tests/capture_outcome.rs::a_closed_outcome_requires_adjudication` | controlled |
| 9 | Proof-object checker | `src/tools/holes.rs` (`search` / `verify`) | That a candidate derivation proves the goal | A complete derivation whose premise is substituted (wrong CNF) | `tests/holes.rs::checker_rejects_a_complete_derivation_with_a_substituted_premise` | controlled |
| 10 | Proof-object re-hash | `src/tools/refcheck.rs` | That a proof object's declared digests match its bytes | A flipped declared digest | `tests/refcheck.rs::flipped_declared_digest_refuses_at_digests` | controlled |
| 11 | Held-out guard `check_task` / `check_object` | `src/tools/guard.rs` | That a task/object is not withheld in develop mode | A held-out task/object in develop mode | `tests/tools_guard.rs::develop_refuses_heldout_task_and_object` | controlled |
| 12 | Evidence admission — strict | `tools/evidence_dimensions.py --admit-strict` | Every mandatory key component present and recomputed from the bytes it names | A substituted certificate (`certificate.sha256` replaced) | `tests/checker_controls.rs::evidence_admission_refuses_a_substituted_certificate` | controlled (new) |
| 13 | Evidence admission — table | `tools/evidence_dimensions.py --check-admission` | That evidence rows are uniquely keyed | Two rows for one task with different artifact digests | `tests/evidence_key.rs::two_rows_for_one_task_with_different_artifact_digests_are_not_admissible` | controlled |
| 14 | Withholding protocol | `tools/evidence_dimensions.py --check-withholding` | That a withholding receipt is complete and its digest matches | A wrong receipt digest; a missing required field | `tests/withholding_protocol.rs::a_wrong_receipt_digest_is_refused` | controlled |
| 15 | Receipt-state lint | `tools/receipt_lint.py` | That no receipt carries a hand-typed repository-state claim contradicted by git | A "No commit or push" claim beside a commit SHA; a tracked path called untracked | `tests/receipt_lint.rs::hand_typed_no_commit_claim_is_refused` | controlled (new) |
| 16 | Todo inventory | `src/tools/todo_inventory.rs` (`validate_dispositions`) | That dispositions name exactly the open ids | Extra or missing ids | `tests/todo_inventory.rs::dispositions_reject_extra_or_missing_ids` | controlled |
| 17 | Trust cutset | `src/tools/trust_cutset.rs` | That the trust set is closed and under the candidate cap | A candidate above the cap; an unknown edge endpoint | `tests/trust_cutset.rs::fails_closed_above_the_candidate_cap` | controlled |
| 18 | Trace conformance | `src/tools/trace_conformance.rs` | That a trace record is well-formed and consistent | Duplicate alignment keys; non-tactic records | `tests/tools_trace_conformance.rs::duplicate_alignment_keys_are_refused` | controlled |
| 19 | Curve checker | `src/tools/curve_check.rs` (`check_text`) | Whether any lemma statement names a curve, a reduction shape, or a numeral of five or more digits | A statement containing `p_256` | `tests/tools_receipt.rs::curve_check_hit_changes_the_exit_code` | controlled |
| 20 | Sealed withholding guard | `tools/sealed_guard.sh` | That a command's inputs do not reach a target proof body | A `.ml` supplied as the object; an upstream proof in `--lemmas` | `tools/sealed_guard.sh --self-test` | controlled |
| 21 | Evidence self-tests | `tools/evidence_dimensions.py --self-test`; `tools/current_evidence.py --self-test` | In-process negative cases (72 and 75) | Stale/malformed engine identity; missing key components; artifact-byte mismatch | `python3 tools/evidence_dimensions.py --self-test` | controlled |
| 22 | Spec gate (HOL) | `tools/go_addmulvvw_concrete_gate.ml` | The frozen statement's **own** postcondition, parsed and instantiated on concrete vectors, reduced by `NUM_REDUCE_CONV` | The old `go-addmulvvw-statement.txt` (V0, residue `0 = 2^1024`) | `tools/run_go_addmulvvw_concrete_gate.sh --selftest` | untested |
| 23 | Go freeze gate | `tools/go_addmulvvw_freeze_gate.py --statement` | That a statement may be frozen only if the concrete gate accepts it | The old statement → `REFUSED` | `tools/go_addmulvvw_freeze_gate.py --statement research/specs/go-addmulvvw-statement.txt` | untested |
| 24 | Spec-gate mutation | `tools/go_addmulvvw_concrete_gate.ml --mutate` | That the six mutants are killed (M5 is an equivalent mutant, reported as such) | M1/M3/M4/M6 defective mutants | `tools/run_go_addmulvvw_concrete_gate.sh --mutate` | untested |
| 25 | Conservation (HOL) | `tools/conservation_check.ml` | That the master radix fold and its instantiations are kernel theorems with standard axioms and no hypotheses | No parametric input; a mutated fold statement would be the control | (none yet) | fail-open |
| 26 | Package gate | `tools/package_gate.sh` | That a crate-built emitter's answer adjudicates, and a tampered answer is refused | One-byte answer tamper → `AnswerDigestMismatch` | `tools/package_gate.sh` | untested |

## Untested — why, and how to run deliberately

Rows 22–24 and 26 have a known-wrong input but need an environment `cargo test`
does not have:

- **22–24 (spec gate, freeze gate, mutation).** They compile and run
  `tools/go_addmulvvw_concrete_gate.ml` against the stamped HOL Light image
  (`.bench/hol-light-stamp3`, git-ignored and absent in a clean checkout). The
  runner caps the build (`tools/cap.sh 12G`) and takes minutes. Command, from the
  repository root with the stamped image present:

  ```
  tools/run_go_addmulvvw_concrete_gate.sh --selftest        # old REJECT, r2 ACCEPT
  tools/go_addmulvvw_freeze_gate.py --statement research/specs/go-addmulvvw-statement.txt  # REFUSED
  tools/run_go_addmulvvw_concrete_gate.sh --mutate          # M1..M6, M5 EQUIVALENT
  ```

  The recorded outputs are in `research/receipts/xcii365-go-addmulvvw-concrete-gate.md`
  and `research/receipts/xcii368-spec-gate-mutation.md`.
- **26 (package gate).** It runs `cargo package --offline`, unpacks the `.crate`,
  builds the emitters and adjudicator from the unpacked crate, then tampers one
  answer byte and requires `AnswerDigestMismatch`. That is a full offline build,
  not a unit test; the command is `tools/package_gate.sh`.

## Fail-open — no known-wrong input yet

| Checker | Path | Why it is fail-open | What would be needed |
|---------|------|---------------------|----------------------|
| Conservation (HOL) | `tools/conservation_check.ml` | It proves a fixed set of theorems and guards axiom/hypothesis hygiene (`failwith`), but it accepts no input and has no falsifier. | A `--mutate`/falsifier mode, like the spec gate's, that states a wrong fold (e.g. drops the `+ cin` term) and must fail elaboration, with its output recorded. |
| Lab doctor | `tools/lab_doctor.sh` | It reports environment rows and exits 1 on a core failure, but no fixture exercises that path. | A fixture with one missing core tool (e.g. an absent `LEAN`) whose run must exit 1 with a `FAIL` row. |

The remaining verdict functions in `src/tools/arith_derive/` (`check.rs`,
`defect.rs`, `eliminate.rs`, `fold.rs`, `solve.rs`, `destination.rs`, `coarsen.rs`,
`weighted_sum.rs`, `inverse.rs`, `construct.rs`, `remainder.rs`) are covered
through their enclosing certificate checks above (rows 2–5) or by their own
`tests/tools_arith_derive.rs` refusal cases; they are not listed separately to
avoid double-counting one decision.

## How the inventory is kept honest

`tests/checker_controls.rs::checkers_inventory_references_exist` parses this file,
extracts every `path::test` reference in the Control column, and fails if the
named test function no longer exists. A renamed or deleted control breaks
`cargo test`, so the table cannot silently rot.
