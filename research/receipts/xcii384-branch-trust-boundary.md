# XCII.384 — the branch trust boundary (T11.65.7)

- **Task:** T11.65.7 (P1) — separate a branch candidate from a checked branch.
- **Base:** `staging` at `25d880d`.
- **Scope:** `src/tools/arith_derive/branch.rs`, its re-exports, the emitter
  caller, the branch tests, this receipt, and the T11.65.7 queue entry.
- **Not touched:** `tools/x86_madd_exit.capture.ml`, `tools/conservation_check.ml`,
  `research/sealed/**`, `research/axis-a/**`, `research/CLAIMS.md`,
  `tools/montredc_check.ml`, `research/specs/go-*`, target proofs.

## 1. The defect

`branch.rs` defined `BranchCertificate { edge, numeric, premise }` and
`resolve_branch` accepted the supplied `edge` and built the corresponding flag
assumption without checking the numeric proposition or its premise.  A
`BranchCertificate` declaring `BranchEdge::Taken` was therefore enough for the
resolver to emit the taken-edge relationship — including for `cmp rax, rax;
jne`, which cannot be taken under ordinary x86 semantics (a self-compare sets
`ZF`, and `jne` reads `ZF = 0`).

The emitted HOL tactic discharges its assumptions, so this was **not** a kernel
soundness bug.  It was a naming/trust-boundary bug: the input object read as a
certificate when it was only a candidate.

## 2. The three surfaces

The module header now states the rule:

1. **Candidate** (`BranchCandidate`) — a proposal.  Caller-supplied, no
   authority.
2. **Checked branch** (`CheckedBranch`) — a bound result, minted only by
   `check_branch`, which takes the checked predicate evidence (`BranchEvidence`).
3. **Kernel** — the authority.  The emitted HOL tactic discharges the
   assumptions a `CheckedBranch` names.

## 3. The new types and constructor

`BranchCandidate { edge, numeric, premise }` is the input (renamed from
`BranchCertificate`).

`CheckedBranch` binds the five required items; a private seal
(`sealed::Sealed`) makes it unconstructible by struct literal outside the module
even within the same crate:

```rust
pub struct CheckedBranch {
    pub executable: String,
    pub compare_index: usize,
    pub compare_address: i64,
    pub branch_index: usize,
    pub branch_address: i64,
    pub flag_definitions: Vec<FlagDefinition>,
    pub state: String,
    pub flag_predicate: String,
    pub predicate: String,
    pub premise: String,
    pub edge: BranchEdge,
    pub theorem: String,
    pub statement_digest: String,
    _seal: sealed::Sealed,
}
```

`BranchEvidence { theorem, statement, statement_digest }` is the checked
predicate evidence; `BranchEvidence::new(theorem, statement)` derives the
SHA-256, and `check_branch` recomputes it.

The constructor:

```rust
pub fn check_branch(
    compare: &Step,
    branch: &Step,
    site: &BranchSite<'_>,
    candidate: &BranchCandidate,
    evidence: &BranchEvidence,
) -> Result<CheckedBranch, BranchRefusal>
```

`BranchSite { executable, state }` binds the executable id and the pre-branch
state binder.  `resolve_branch` now returns
`Result<BranchResolution, BranchRefusal>` where `BranchResolution::Resolved`
carries a `CheckedBranch`; a candidate with no evidence is refused with
`MissingEvidence`.

`check_branch` refuses, in order:

- a pair the flag model rejects (`decode_branch`), unchanged;
- an edge the decoded compare makes unreachable (`UnreachableEdge`) — this is
  the Rust-level refusal of `cmp rax, rax; jne` taken;
- evidence with no theorem (`EmptyTheoremName`), an empty statement
  (`EmptyEvidenceStatement`), a statement unequal to the proposed predicate
  (`EvidenceNotAboutPredicate`), or a digest that does not match the statement
  (`EvidenceDigestMismatch`).

`UnreachableEdge` is decided from the flags a self-compare fixes: `cmp a,a`,
`sub a,a` and `xor a,a` produce zero, so `ZF = 1` and `CF = SF = OF = 0`; the
branch condition is evaluated under those flags and a contradicting edge is
refused.  Memory operands are skipped rather than assumed.  The kernel remains
the authority for the numeric proof; the Rust check only rejects an edge the
decoded compare fixes as unreachable.

## 4. The refusal test (verbatim)

`tests/xcii364_branch_resolution.rs`:

```
running 1 test
test a_self_compare_cannot_take_the_inequality_edge ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s

cap.sh: group=2970276 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The test matches `BranchRefusal::UnreachableEdge { branch: "jne", compare:
"cmp", edge: BranchEdge::Taken, taken_truth: false, .. }`.  Its `Display`
string (from `branch.rs`) is:

```
`cmp rax, rax` fixes the flags, so `jne` is not taken, but the taken edge was proposed
```

The same case is refused by the unit test
`tools::arith_derive::branch::tests::a_self_compare_cannot_take_the_inequality_edge`
(13 branch unit tests, below).

## 5. Emitted tactic

The rendered HOL text is unchanged in meaning.  The emitter now binds `exec` as
the executable id and supplies `BranchEvidence::new("INNER_JBE_WORD", numeric)`
for the not-taken edge; the text passed to HOL does not interpolate the new
binding.

## 6. Commands and output (verbatim)

`free -g` before the runs:

```
              total        used        free      shared  buff/cache   available
Mem:             125          30          92           0           2          94
Swap:            125          40          84
```

`tools/cap.sh 8G -- cargo test --offline --lib`:

```
test result: ok. 792 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s

cap.sh: group=2965992 rc=0 sampled_group_peak_rss_kb=2778004 max_process_vmhwm_kb=2846712
```

The 13 branch unit tests:

```
test tools::arith_derive::branch::tests::a_candidate_without_evidence_is_refused ... ok
test tools::arith_derive::branch::tests::a_compare_that_does_not_write_the_read_flag_is_refused ... ok
test tools::arith_derive::branch::tests::a_checked_branch_binds_the_five_items ... ok
test tools::arith_derive::branch::tests::a_tampered_statement_digest_is_refused ... ok
test tools::arith_derive::branch::tests::a_self_compare_may_fall_through_the_inequality_edge ... ok
test tools::arith_derive::branch::tests::a_self_compare_cannot_take_the_inequality_edge ... ok
test tools::arith_derive::branch::tests::evidence_about_another_predicate_is_refused ... ok
test tools::arith_derive::branch::tests::an_undefined_comparison_is_refused ... ok
test tools::arith_derive::branch::tests::no_candidate_splits_into_two_paths ... ok
test tools::arith_derive::branch::tests::non_compare_and_non_conditional_forms_are_refused ... ok
test tools::arith_derive::branch::tests::not_taken_edge_continues_on_the_complement ... ok
test tools::arith_derive::branch::tests::taken_edge_continues_on_the_predicate ... ok
test tools::arith_derive::branch::tests::width_suffixed_mnemonics_resolve ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 779 filtered out; finished in 0.00s

cap.sh: group=2970233 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

`tools/cap.sh 8G -- cargo test --offline --test xcii364_branch_resolution`:

```
running 12 tests
test a_candidate_without_evidence_is_refused ... ok
test a_checked_branch_binds_the_executable_and_addresses ... ok
test a_non_conditional_branch_is_refused ... ok
test a_self_compare_cannot_take_the_inequality_edge ... ok
test a_compare_that_does_not_produce_the_flag_is_refused ... ok
test not_taken_edge_continues_on_the_complement ... ok
test an_undefined_comparison_is_refused ... ok
test taken_edge_continues_on_the_certified_predicate ... ok
test the_emitter_refuses_a_branch_whose_flag_is_not_produced ... ok
test the_x86_clamp_branch_is_recognised_and_the_arm_predicate_is_not_used ... ok
test the_x86_emitter_renders_the_flag_assertion ... ok
test without_a_candidate_the_branch_splits_into_two_paths ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=2970309 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

`tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive`:

```
test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s

cap.sh: group=2969907 rc=0 sampled_group_peak_rss_kb=442728 max_process_vmhwm_kb=416824
```

`tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.39s
cap.sh: group=2964866 rc=0 sampled_group_peak_rss_kb=3086216 max_process_vmhwm_kb=988812
```

Integrity targets (must stay green):

```
checker_independence:  test result: ok. 4 passed; 0 failed; 0 ignored
xcii228_sealed_freeze: test result: ok. 4 passed; 0 failed; 0 ignored
xcii232_lint_gate:     test result: ok. 6 passed; 0 failed; 0 ignored
```

## 7. Limits

- The Rust check is a determinacy check on the decoded compare (self-compare
  flags), not a general theorem prover.  The kernel remains the authority for
  the numeric proof; the evidence binds the proposition and its digest.
- The statement digest is over the canonical numeric predicate (the evidence's
  `statement`, which must equal the candidate's `numeric`), not over the whole
  lemma text.  The theorem name (`INNER_JBE_WORD`) names the kernel lemma the
  emitted tactic invokes.
- The historical quote of `BranchCertificate` in
  `research/receipts/xcii364-x86-madd.md` §20.2 is corrected by an appended note,
  not rewritten.
