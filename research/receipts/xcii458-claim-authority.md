# xcii458 — claim authority: bind closure and admission subjects to bytes (T11.83.1–.3)

- Repository: /mnt/1tb_kingston/Tekmerion
- Branch: staging, work on top of HEAD 43174515c3bc19110225649e61bb906962c9c4e9 (not committed by this task)
- base=43174515c3bc19110225649e61bb906962c9c4e9 branch=staging remote=43174515c3bc19110225649e61bb906962c9c4e9 worktree=dirty
- supersedes: []
- superseded_by: null

## Scope

This receipt covers **T11.83.1, T11.83.2 and T11.83.3 only**. It hardens
`tools/commit_subject_check.py` so that a commit subject cannot use a proof
attempt or a bare banner as authority.

It deliberately does **not** implement T11.83.4 (CI) and does **not** modify
`.github/workflows/ci.yml`. No proof, evidence bundle, admission record, golden
answer, query/object, `TODO.md`, top-level `README.md`, or `CLAIMS.md` was
changed.

## What changed

- `tools/commit_subject_check.py`
  - **T11.83.1:** removed `prove (` from closure evidence. Closure evidence is
    only a `CheckedVerdict` record or a kernel-theorem line (`THEOREM hyps=0 ...`).
  - **T11.83.2:** admission now requires a validated admission-record block whose fields are `admission_record=<path>`, `record_sha256=<64 hex>`, `target=<theorem/task>`, `answer_sha256=<64 hex>`, `object_sha256=<64 hex>` and `transition=admitted` (or `status=admitted`). The referenced JSON record
    (real `bound-observation/v1` schema under `research/axis-a/observations/`)
    is parsed and its shape, `answer_sha256`, `object_sha256`, task/theorem and
    any `admitted`/`admission` boolean are checked. A bare `sealed: ADMITTED`
    or `status=admitted` banner is refused.
  - **T11.83.3:** a claim must bind the exact evidence file and bytes with the fields `claim_evidence=<path>`, `claim_evidence_sha256=<64 hex>`, `transition=checked` (closure) / `transition=admitted` (admission), and `target=`. A `CheckedVerdict` in an unrelated receipt is not consulted;
    absent binding is refused rather than falling back to any staged verdict.
  - Evidence is read through a `RepoView`: working tree for explicit mode,
    the **index only** in `--staged` mode (no working-tree fallback), and the
    named commit in `--commit` mode.
  - `--selftest` expanded to 33 cases; `--commit` on legacy commits refuses
    by name without crashing.
- `tests/commit_subject.rs` — rewritten to the binding model: `prove (` refusal
  plus `CheckedVerdict`/kernel positive controls, banner-only admission refusal,
  valid admission record pass, digest/identity/target mismatch refusals,
  unrelated-receipt refusal, staged-vs-working-tree authority, and a
  non-crashing legacy commit audit.
- `.githooks/README.md` and `research/receipts/README.md` — state the new rule
  verbatim and drop the old `prove (` / banner acceptance expectations.

## Commands and output (verbatim)

### 1. Self-test

Command:

```
python3 tools/commit_subject_check.py --selftest
```

Output (exit 0):

```
commit_subject_check self-test ok benign-subject-passes
commit_subject_check self-test ok hyphenated-strict-admission-is-not-a-claim
commit_subject_check self-test ok standalone-admission-is-a-claim
commit_subject_check self-test ok admits-is-an-admission-claim
commit_subject_check self-test ok close-without-receipt-refused
commit_subject_check self-test ok close-with-bound-verdict-passes
commit_subject_check self-test ok close-with-kernel-record-passes
commit_subject_check self-test ok close-with-prove-block-alone-refused
commit_subject_check self-test ok prove-block-as-claim-evidence-refused
commit_subject_check self-test ok claim-evidence-digest-mismatch-refused
commit_subject_check self-test ok claim-evidence-unreadable-refused
commit_subject_check self-test ok unrelated-receipt-verdict-refused
commit_subject_check self-test ok unrelated-claim-evidence-refused
commit_subject_check self-test ok theorem-match-passes
commit_subject_check self-test ok theorem-mismatch-refused
commit_subject_check self-test ok candidate-match-passes
commit_subject_check self-test ok candidate-mismatch-refused
commit_subject_check self-test ok admitted-without-receipt-refused
commit_subject_check self-test ok admitted-with-only-checkedverdict-refused
commit_subject_check self-test ok admitted-with-sealed-banner-only-refused
commit_subject_check self-test ok admitted-with-status-banner-only-refused
commit_subject_check self-test ok admitted-with-valid-record-passes
commit_subject_check self-test ok admission-record-digest-mismatch-refused
commit_subject_check self-test ok admission-record-identity-mismatch-refused
commit_subject_check self-test ok admission-record-target-mismatch-refused
commit_subject_check self-test ok admission-record-refused-if-admitted-false
commit_subject_check self-test ok admission-record-unreadable-refused
commit_subject_check self-test ok both-closure-and-admission-pass
commit_subject_check self-test ok closure-without-admission-refused
commit_subject_check self-test ok negative-prose-is-not-a-verdict
commit_subject_check self-test ok prose-mentioning-hyps-is-not-a-record
commit_subject_check self-test ok hyps-alone-is-not-a-record
commit_subject_check self-test ok fabricated-receipt-refused
commit_subject_check self-test ok: 33 cases
```

### 2. Integration test

Command:

```
tools/cap.sh 8G -- cargo test --offline --test commit_subject
```

Output (exit 0):

```
    Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/commit_subject.rs (target/debug/deps/commit_subject-ca7b10f25cf49789)

running 16 tests
test hooks_are_executable_and_the_rule_is_documented ... ok
test install_git_hooks_sets_the_local_hooks_path ... ok
test self_test_passes ... ok
test a_bare_banner_is_not_an_admission ... ok
test a_fabricated_receipt_is_refused ... ok
test an_unrelated_receipt_cannot_authorize_a_claim ... ok
test staged_mode_reads_the_admission_record_from_the_index ... ok
test staged_mode_reads_the_index_not_the_working_tree ... ok
test closure_fixtures_pass_with_a_bound_checked_verdict ... ok
test closure_fixtures_are_refused_without_a_receipt ... ok
test a_prove_block_alone_is_refused_for_a_closure_subject ... ok
test admission_words_are_distinct_from_closure_words ... ok
test theorem_and_candidate_mismatches_are_refused ... ok
test the_historical_audit_refuses_the_overclaims_without_crashing ... ok
test a_benign_subject_passes ... ok
test a_valid_admission_record_passes_and_mismatches_are_named ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s

cap.sh: group=2487760 rc=0 sampled_group_peak_rss_kb=288760 max_process_vmhwm_kb=27844
```

### 3. Library tests

Command:

```
tools/cap.sh 8G -- cargo test --offline --lib
```

The full run printed 869 `... ok` lines. The final summary and wrapper line are
quoted verbatim (exit 0):

```
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=2488003 rc=0 sampled_group_peak_rss_kb=157872 max_process_vmhwm_kb=149052
```

### 4. Byte-compile

Command:

```
python3 -m py_compile tools/commit_subject_check.py
```

Output: none (exit 0).

### 5. Working tree

Command:

```
git status --short
```

Output (exit 0):

```
 M .githooks/README.md
 M research/receipts/README.md
 M tests/commit_subject.rs
 M tools/commit_subject_check.py
?? research/receipts/xcii458-claim-authority.md
```

## Acceptance checks performed

- `prove (` alone is refused for a closure subject:
  `subject-claim-without-verdict` (and `subject-claim-evidence-without-verdict`
  when named as `claim_evidence`).
- A bare `sealed: ADMITTED` / `status=admitted` banner is refused for an
  admission subject: `subject-admission-without-strict-admission`.
- A properly bound admission record passes; a digest mismatch is
  `subject-admission-record-digest-mismatch`, an identity mismatch is
  `subject-admission-record-identity-mismatch`, and a target mismatch is
  `subject-admission-record-target-mismatch`.
- An unrelated receipt's `CheckedVerdict` cannot authorize a claim:
  `subject-claim-evidence-without-verdict` / `subject-claim-without-verdict`.
- `--staged` reads the evidence from the index: a post-stage working-tree edit
  still passes, and re-staging the edited bytes fails with
  `subject-claim-evidence-digest-mismatch`.
- A real `bound-observation/v1` record
  (`research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json`)
  validates and passes when its bytes and identities are bound, and
  `research/evidence/x86.bignum_madd/MANIFEST.json` is refused
  (`subject-admission-record-refused`) because its `verdict.admitted` is false.
- Legacy `--commit` audits refuse by name and do not emit a traceback.

## Honest boundary

- **No CI change.** T11.83.4 is not started; `.github/workflows/ci.yml` is
  untouched. The hook/tool enforcement and the tests above are the only
  authority added here.
- The admission record's own schema has no `transition`/`status=admitted`
  field (a `bound-observation/v1` record reports `observation.status=checked`);
  per the task brief, the `transition=admitted` requirement is carried by the
  receipt binding block and the record is validated for shape, identities and
  any explicit `admitted`/`admission` boolean. No parallel authority or
  fabricated field was added to the evidence store.
- This work is uncommitted at the time of writing; `base` is the current HEAD
  (the parent of any commit that adds this receipt). No commit, push or tag was
  made by this task.
