# Checker inventory — one known-wrong input per checker (T11.64.11), and the guarantee each establishes (T11.65.14)

A *checker* here is a function, binary or script that returns a verdict:
**accepted / verified / checked** versus **refused / rejected / open**. This
inventory lists the checkers on the evidence path in `tools/`, `src/tools/`,
`src/bin/` and the evidence scripts, with **one concrete known-wrong input** that
the checker refuses, and the test or command that demonstrates the refusal. The
second table records, for every checker, the five properties a one-line negative
test cannot express: input domain, assumptions, exact checked property, named
refusal conditions, and adversarial controls.

> A negative test says a checker can refuse *something*. The guarantee table says
> what it accepts, what it assumes, what it establishes, and what it names when it
> refuses. One refusal is not a guarantee; the table is.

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

## The layering rule (T11.65.14)

A checker establishes exactly its own proposition. Passing one layer **never
implies** the next; the layers are named so a reader cannot merge them:

1. **falsify → symbolic transport → machine certification.** The small-radix
   search (`falsify_small_radix`) finds no counterexample in `B = 10`/`B = 16`;
   the symbolic transport (`check_symbolic_transport`) proves exact telescoping
   in the declared monomial algebra; `certify_machine_transition` is universal
   only with a kernel theorem. `Ok(None)` from the grid is not a proof, and
   `Telescopes` is not a machine certification.
2. **candidate → checked branch.** A `BranchCandidate` is a proposal. Only
   `resolve_branch` may return a `CheckedBranch`, and only after the decoded flag
   model and the evidence agree. A candidate alone is never a checked branch.
3. **arithmetic consistency → specification instance.** Arithmetic agreement
   (the certificate replays, the ranges derive) says the algebra is consistent.
   It does not say the frozen statement's postcondition holds at the concrete
   vectors. Only the specification gate's `NUM_REDUCE_CONV` instance decides
   that, and the freeze gate refuses to freeze a statement the instance gate
   rejects.

The status column therefore reports the *weakest* layer a control exercises. An
`untested` or `fail-open` row is never promoted because an adjacent layer
passes.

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
| 12 | Evidence admission — strict | `evidence_dimensions --admit-strict` (`src/tools/evidence_dimensions.rs`) | Every mandatory key component present and recomputed from the bytes it names | A substituted certificate (`certificate.sha256` replaced) | `tests/checker_controls.rs::evidence_admission_refuses_a_substituted_certificate` | controlled (new) |
| 13 | Evidence admission — table | `evidence_dimensions --check-admission` (`src/tools/evidence_dimensions.rs`) | That evidence rows are uniquely keyed | Two rows for one task with different artifact digests | `tests/evidence_key.rs::two_rows_for_one_task_with_different_artifact_digests_are_not_admissible` | controlled |
| 14 | Withholding protocol | `evidence_dimensions --check-withholding` (`src/tools/evidence_dimensions.rs`) | That a withholding receipt is complete and its digest matches | A wrong receipt digest; a missing required field | `tests/withholding_protocol.rs::a_wrong_receipt_digest_is_refused` | controlled |
| 15 | Receipt-state lint | `receipt_lint` (`src/tools/receipt_lint.rs`) | That no receipt carries a hand-typed repository-state claim contradicted by git | A "No commit or push" claim beside a commit SHA; a tracked path called untracked | `tests/receipt_lint.rs::hand_typed_no_commit_claim_is_refused` | controlled (new) |
| 16 | Todo inventory | `src/tools/todo_inventory.rs` (`validate_dispositions`) | That dispositions name exactly the open ids | Extra or missing ids | `tests/todo_inventory.rs::dispositions_reject_extra_or_missing_ids` | controlled |
| 17 | Trust cutset | `src/tools/trust_cutset.rs` | That the trust set is closed and under the candidate cap | A candidate above the cap; an unknown edge endpoint | `tests/trust_cutset.rs::fails_closed_above_the_candidate_cap` | controlled |
| 18 | Trace conformance | `src/tools/trace_conformance.rs` | That a trace record is well-formed and consistent | Duplicate alignment keys; non-tactic records | `tests/tools_trace_conformance.rs::duplicate_alignment_keys_are_refused` | controlled |
| 19 | Curve checker | `src/tools/curve_check.rs` (`check_text`) | Whether any lemma statement names a curve, a reduction shape, or a numeral of five or more digits | A statement containing `p_256` | `tests/tools_receipt.rs::curve_check_hit_changes_the_exit_code` | controlled |
| 20 | Sealed withholding guard | `tools/sealed_guard.sh` | That a command's inputs do not reach a target proof body | A `.ml` supplied as the object; an upstream proof in `--lemmas` | `tools/sealed_guard.sh --self-test` | controlled |
| 21 | Evidence self-tests | `src/tools/evidence_dimensions.rs --self-test`; `src/tools/current_evidence.rs --self-test` | In-process negative cases (72 and 75) | Stale/malformed engine identity; missing key components; artifact-byte mismatch | `target/debug/evidence_dimensions --self-test` | controlled |
| 22 | Spec gate (HOL) | `tools/go_addmulvvw_concrete_gate.ml` | The frozen statement's **own** postcondition, parsed and instantiated on concrete vectors, reduced by `NUM_REDUCE_CONV` | The old `go-addmulvvw-statement.txt` (V0, residue `0 = 2^1024`) | `tools/run_go_addmulvvw_concrete_gate.sh --selftest` | untested |
| 23 | Go freeze gate | `target/debug/go_addmulvvw_freeze_gate --statement` | That a statement may be frozen only if the concrete gate accepts it | The old statement → `REFUSED` | `target/debug/go_addmulvvw_freeze_gate --statement research/specs/go-addmulvvw-statement.txt` | untested |
| 24 | Spec-gate mutation | `tools/go_addmulvvw_concrete_gate.ml --mutate` | That the six mutants are killed (M5 is an equivalent mutant, reported as such) | M1/M3/M4/M6 defective mutants | `tools/run_go_addmulvvw_concrete_gate.sh --mutate` | untested |
| 25 | Conservation (HOL) | `tools/conservation_check.ml` | That the master radix fold and its instantiations are kernel theorems with standard axioms and no hypotheses | No parametric input; a mutated fold statement would be the control | (none yet) | fail-open |
| 26 | Package gate | `tools/package_gate.sh` | That a crate-built emitter's answer adjudicates, and a tampered answer is refused | One-byte answer tamper → `AnswerDigestMismatch` | `tools/package_gate.sh` | untested |

## The guarantee table (T11.65.14)

Five fields per checker. `Refusal conditions` names the typed reasons, not a
prose paraphrase; `Adversarial controls` cites the test or command that feeds a
known-wrong input (the same control as the inventory, plus the T11.65.14 layer
tests marked *new*).

| # | Checker | Input domain | Assumptions | Exact checked property | Refusal conditions (named) | Adversarial controls |
|---|---------|--------------|-------------|------------------------|---------------------------|----------------------|
| 1 | Montgomery telescope `telescope_check` | `CombinedPass` ratio-`B` front, `passes ≥ 1`, invariant quantities, `InversePrecondition`, `EntryCancellation`; optional `KernelTheorem` | The relation is exactly `B·T' − T − contribution = 0`; `cancellation.check()` replays; facts are `MONT_INVERSE_PRECONDITION` and `MONT_ENTRY_CARRY` | (a) the `B = 10`/`B = 16` search finds no counterexample in its tested domain (a search, not a proof); (b) the weighted passes telescope exactly and every contribution coefficient is independent of `B`; (c) universal certification only with a well-formed kernel witness. No aggregate boolean. | `MachineTransitionRefusal::{UnassignedQuantity, UnbindableCoefficient, UnboundRelation, EmptyDomain}`; `SymbolicTransportRefusal::{EmptyPasses, DoesNotTelescope, RadixPolynomialCoefficient}`; `MachineCertificationRefusal::{MissingKernelTheorem, EmptyName, MalformedDigest, MalformedCancellation, MalformedPass}` | `src/tools/arith_derive/montgomery.rs::the_telescope_check_refuses_the_old_entry_carry_target`; *new* `tests/checker_controls.rs::certify_machine_transition_without_a_kernel_witness_is_unavailable` |
| 2 | Summation certificate `SummationCertificate::check` | Certificate (step, domain, lemma id + digest, obligations) and the relation | The relation is the accumulator-window shape; the named lemma id/digest is the committed theorem for the rule and domain | The certificate replays; the lemma and declared domain bind; the interior state cancels in `Z[B]`; the required obligation set derived from the rule is exactly the recorded one | `SummationRefusal::{NoTelescopingFront, InteriorNotCancelled, NoContribution, ShapeNotCovered, MissingRequiredObligation, UnexpectedObligation, NaturalDomainWithSignedContribution, NaturalLemmaForSignedSum, LemmaMismatch}` | `tests/tools_arith_derive.rs::a_tampered_certificate_is_refused` |
| 3 | Summation premise lift | A recorded intermediate premise and the premise the lift produced | The lift is deterministic; the premise rendering is canonical | The recorded intermediate premise is exactly the one the lift produced | A premise mismatch (named by quantity) is refused | `tests/tools_arith_derive.rs::a_tampered_intermediate_premise_is_refused` |
| 4 | Range subject / adoption `RangeObligation::adopt_certificate` | `RangeObligation` and `RangeCertificate` | The certificate carries a subject/context digest; the obligation has one | The certificate's `subject_digest` equals the obligation's exact subject/context digest (quantity, bound, executable/region/state, premise) | `RefusalKind::{MissingFact, NotDerivable, ResidueNotNonnegative, MissingConservationPremise, PendingKernelLemma, DependsOnInversePrecondition, SubjectMismatch}` | `tests/range_engine.rs::a_certificate_for_one_subject_is_not_reused_for_another` |
| 5 | Range premise binding | An obligation carrying premises and its certificate | The premises are part of the subject/context digest | Same quantity and bound with a different premise still differs in the digest, so the certificate is not reused | `RefusalKind::SubjectMismatch` | `tests/range_engine.rs::the_premise_is_part_of_the_subject_digest` |
| 6 | Sealed source freeze `verify_source` | A `Closure` (sealed source list) and the working tree under `root` | Recorded paths resolve under `root`; the closure is the sealed record | Every sealed path's recomputed SHA-256 equals the record; no sealed file is missing; no extra source file lies outside the closure | `Refused`: `… differs: recorded …, actual …`; `… sealed but missing from the tree`; `… present but not in the sealed closure` | `tests/tools_freeze.rs::source_refusals` |
| 7 | Freeze configuration `verify_against` | An `EffectiveConfig` and a live-value resolver | `ALL_ENV_VARS` is the complete declared variable set; unset is distinct from an empty value | For every declared variable the recorded value equals the live value | `Refused`: `configuration mismatch: <NAME> recorded <value>, live <value>` | `src/tools/config.rs::verify_against_accepts_a_match_and_names_a_mismatch` |
| 8 | Sealed-capture adjudicator | A capture transcript plus the declared problem/attempt | Markers are unique; a `Closed` needs a structured checked verdict and an admitted adjudication; the theorem name is exact | The outcome is exactly one of `Closed`/`Residual`/`TacticFailed`/`ProcessFailed`/`Unobservable`; `Closed` holds iff a checked verdict is accompanied by an admitted adjudication | `ResidualError::{Missing, Duplicate, Unterminated, AmbiguousCount}`; a `Closed` with a `Rejection`; a theorem name that is a superstring | `tests/capture_outcome.rs::a_closed_outcome_requires_adjudication` |
| 9 | Proof-object checker `holes::search`/`verify` | A goal term, premises (blobs), a candidate `Certificate`, a policy and a budget | Premises are well-sorted Boolean propositions; blobs are present with the required kind; the candidate step is `bitblast` | The candidate derivation proves the goal with no holes, and the native certificate constructor accepts it | `HolesError::{NotProposition, NotBitblast, MissingBlob, BlobKind, Incomplete, Certificate}` | `tests/holes.rs::checker_rejects_a_complete_derivation_with_a_substituted_premise` |
| 10 | Proof-object re-hash `refcheck` | A proof-object file | The declared digests name the object's bytes; stages run in order | At each stage the declared digest equals the recomputed bytes; `accepted()` holds iff every stage is `Ok` | `Outcome::Refused(reason)` at the first failing stage (e.g. a flipped digest at `digests`); later stages are `NotAttempted` | `tests/refcheck.rs::flipped_declared_digest_refuses_at_digests` |
| 11 | Held-out guard `check_task`/`check_object` | A task id or object path, a held-out marker list, and a root | The held-out list is non-empty; markers are configured | The path contains no held-out marker and is a readable regular non-empty file under `root` | `Refused`: `empty held-out list`; `held-out marker … in …`; `outside allowed root`; `not a regular file`; `empty file` | `tests/tools_guard.rs::develop_refuses_heldout_task_and_object` |
| 12 | Evidence admission — strict | Evidence rows, observation files, and the bytes they name | Mandatory key components are present; every digest is recomputable | Every mandatory component is recomputed from the bytes it names (artifact, statement, certificate, kernel identity), and the recorded certificate digest names the certificate bytes | `refused N` with reasons such as `certificate:sha256-mismatch`, `artifact-sha256-malformed`, `*-unavailable:<path>`, `conclusion-mismatch`, `current-emission-sha256-mismatch` | `tests/checker_controls.rs::evidence_admission_refuses_a_substituted_certificate` |
| 13 | Evidence admission — table | Evidence CSV rows | Rows are the sole evidence table for the run | Rows are uniquely keyed by task; two rows for one task with different artifact digests are inadmissible | Non-zero with the duplicate key and differing digests named | `tests/evidence_key.rs::two_rows_for_one_task_with_different_artifact_digests_are_not_admissible` |
| 14 | Withholding protocol | A withholding receipt, its protocol and the expected fields | The protocol declares the required fields and version | The receipt is complete, its protocol and version match, and its claimed SHA-256 equals the receipt bytes | `protocol-mismatch`; `protocol-version-mismatch`; `receipt-sha256-mismatch`; a missing required field | `tests/withholding_protocol.rs::a_wrong_receipt_digest_is_refused` |
| 15 | Receipt-state lint | `research/receipts/*.md` and the git index | The scanned directory is inside a git repository; `README.md` is policy, not a receipt | No unexempted hand-typed repository-state claim is contradicted by git; the canonical `base=` line is accepted; the old self-referential `head=` line is refused | `state-line`; `no-commit-claim`; `untracked-but-tracked:<path>` | `tests/receipt_lint.rs::hand_typed_no_commit_claim_is_refused`; *new* `tests/receipt_lint.rs::self_referential_head_line_is_refused` |
| 16 | Todo inventory `validate_dispositions` | A disposition ledger and the inventory it was derived from | The inventory is the triaged set | Disposition ids exactly equal `triage(inventory)`; no id repeats; every state is `AWAITING_REVIEW` (no completion word) | `id … appears more than once`; `… asserts completion with state …`; `… has state …; every record must be AWAITING_REVIEW`; `… is missing from the dispositions`; `… is not a triaged item` | `tests/todo_inventory.rs::dispositions_reject_extra_or_missing_ids` |
| 17 | Trust cutset | A trust-graph JSON and a candidate list | The graph shape is declared; candidates are graph nodes | The closure is well-formed and inclusion-minimal cut sets are computed; the candidate cap is enforced before any search | `Refusal::{Malformed, TooManyCandidates}` | `tests/trust_cutset.rs::fails_closed_above_the_candidate_cap` |
| 18 | Trace conformance | Trace JSON files or directories | Records are JSON objects; alignment keys identify pairs; only tactic records are stepped | Records are well-formed and consistent; alignment keys are unique; only tactic records are replayed | `ConformanceError` naming the file: `invalid JSON`; `not a directory`; duplicate alignment key; non-tactic record | `tests/tools_trace_conformance.rs::duplicate_alignment_keys_are_refused` |
| 19 | Curve checker `check_text` | Source text | Comments are strippable; lemma statements are recognizable | Reports whether any lemma statement names a curve, a reduction shape, or a numeral of five or more digits; returns `(report, hits, statements)` | No refusal by itself: `hits > 0` is the signal, and the caller's exit code follows it | `tests/tools_receipt.rs::curve_check_hit_changes_the_exit_code` |
| 20 | Sealed withholding guard `tools/sealed_guard.sh` | A task id, an object path, lemma/prelude paths, and an optional query | The guard is lexical (it inspects names, not contents); egress cannot be proved | The object is a `.o`; no `--lemmas`/`--prelude` points at an upstream proof, a `proofs/` file, or the target routine; a query is under `research/sealed/queries/` (or explicitly allowed) and not an upstream `.ml`; egress is recorded `unverified` | `sealed_guard: … verdict=refuse reason=…`: object-not-`.o`; upstream-proof-lemma; query-outside-allowed | `tools/sealed_guard.sh --self-test` |
| 21 | Evidence self-tests | In-process fixtures for the evidence tools | The tool's own schema is the reference | The in-process negative and positive cases hold (72 in `evidence_dimensions`, 75 in `current_evidence`) | A failing self-test is named and exits non-zero | `target/debug/evidence_dimensions --self-test` |
| 22 | Spec gate (HOL) | A statement file containing `PRE` and `POST` definitions | Stamped HOL Light with `NUM_REDUCE_CONV`; `parse_post` finds exactly one `(!s'. POST s' …)` and one `(!s. PRE s …)`; the post binds `s'` | The statement's own postcondition, instantiated on concrete vectors, reduces by kernel computation to true | `Unsupported`: no `POST` conjunct; not exactly one; post binds not `s'`; `state argument … is not the post-state variable s'`; malformed read structure; wrong limb count | `tools/run_go_addmulvvw_concrete_gate.sh --selftest` (untested here); *new* source contract `tests/checker_controls.rs::spec_gate_state_keying_refuses_the_pre_state_argument` |
| 23 | Go freeze gate `--statement` | A statement file | The concrete instance gate is the authority | A statement may be frozen only if the concrete gate accepts it (`--freeze-check` exits 0) | `REFUSED …: concrete-instance gate FAIL (rc=…); not frozen` (exit 1) | `target/debug/go_addmulvvw_freeze_gate --statement research/specs/go-addmulvvw-statement.txt` (untested here) |
| 24 | Spec-gate mutation | The r2 statement and the mutant files | The gate is the frozen R2 reading; an equivalence needs a cited kernel theorem | Every proposition-changing mutant is killed; M5 is equivalent only with the cited `M5_EQUIVALENCE`; window-14 is never excused as equivalent | `MUTROW … REJECTED`; an uncited survivor is `SURVIVOR` | `tools/run_go_addmulvvw_concrete_gate.sh --mutate` (untested here) |
| 25 | Conservation (HOL) | No parametric input; a fixed theorem set | HOL Light kernel; standard axioms | The master radix fold and its instantiations are kernel theorems with `hyps=0` and `stamp=[1;2;3]`, and axiom/hypothesis hygiene holds | `failwith` on a nonstandard axiom or a non-empty hypothesis set | None yet (fail-open: no falsifier) |
| 26 | Package gate `tools/package_gate.sh` | A built `.crate`, the `.bench` asset root, and the sealed transcripts | Offline build; committed audit hashes and expected-statement digests | Emitters and adjudicator built from the unpacked crate emit the audited bytes and admit them; a one-byte answer tamper is refused | `AnswerDigestMismatch`; non-zero exit on any failed step | `tools/package_gate.sh` (untested here) |

## Untested — why, and how to run deliberately

Rows 22–24 and 26 have a known-wrong input but need an environment `cargo test`
does not have:

- **22–24 (spec gate, freeze gate, mutation).** They compile and run
  `tools/go_addmulvvw_concrete_gate.ml` against the stamped HOL Light image
  (`.bench/hol-light-stamp3`, git-ignored and absent in a clean checkout). The
  runner caps the build (`tools/cap.sh 16G`) and takes minutes. Command, from the
  repository root with the stamped image present:

  ```
  tools/run_go_addmulvvw_concrete_gate.sh --selftest        # old REJECT, r2 ACCEPT
  target/debug/go_addmulvvw_freeze_gate --statement research/specs/go-addmulvvw-statement.txt  # REFUSED
  tools/run_go_addmulvvw_concrete_gate.sh --mutate          # M1..M6, M5 EQUIVALENT
  ```

  The recorded outputs are in `research/receipts/xcii365-go-addmulvvw-concrete-gate.md`
  and `research/receipts/xcii368-spec-gate-mutation.md`.
- **26 (package gate).** It runs `cargo package --offline`, unpacks the `.crate`,
  builds the emitters and adjudicator from the unpacked crate, then tampers one
  answer byte and requires `AnswerDigestMismatch`. That is a full offline build,
  not a unit test; the command is `tools/package_gate.sh`.

**What would close these rows.**

- **22–24.** They are closed for a *recorded* run by executing the three commands
  above with `.bench/hol-light-stamp3` present and storing the verbatim output
  (already done in the cited receipts). They are closed for `cargo test` only by
  an environment that supplies the stamp to the test, or by a cheap driver that
  reproduces the state-keying and taxonomy without the ~GB image. The new
  `tests/checker_controls.rs::spec_gate_state_keying_refuses_the_pre_state_argument`
  covers the state-keying *wiring* cheaply; it does not replace the executable
  instance, so the status stays `untested` for the instance and the freeze
  authority.
- **26.** Closed by running `tools/package_gate.sh` and storing its output, or by
  a `cargo test` target that packages, unpacks and tampers offline (a full build,
  so it is not cheap). Until then the row is `untested`.
- **25 (Conservative HOL).** Closed by adding a `--mutate`/falsifier mode that
  states a wrong fold (for example, drops the `+ cin` term) and must fail
  elaboration, with its output recorded. Without a falsifier it stays
  `fail-open`.
- **Lab doctor.** Closed by a fixture with one missing core tool (an absent
  `LEAN`) whose run must exit 1 with a `FAIL` row. Without that fixture it stays
  `fail-open`.

## Fail-open — no known-wrong input yet

| Checker | Path | Why it is fail-open | What would be needed |
|---------|------|---------------------|----------------------|
| Conservation (HOL) | `tools/conservation_check.ml` | It proves a fixed set of theorems and guards axiom/hypothesis hygiene (`failwith`), but it accepts no input and has no falsifier. | A `--mutate`/falsifier mode, like the spec gate's, that states a wrong fold (e.g. drops the `+ cin` term) and must fail elaboration, with its output recorded. This is the closure condition. |
| Lab doctor | `tools/lab_doctor.sh` | It reports environment rows and exits 1 on a core failure, but no fixture exercises that path. | A fixture with one missing core tool (e.g. an absent `LEAN`) whose run must exit 1 with a `FAIL` row. This is the closure condition. |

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
