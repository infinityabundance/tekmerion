# XCII.628 — sealed verdict wording: `CHECKED` instead of `ADMITTED` (T11.105.1, P0)

Branch: `staging`
HEAD at dispatch: `21774fe` (`21774fe (HEAD -> staging, gitea-ssh/staging, bitbucket/staging) TODO: capture 2026-12-15 review asks in T11.105 intake`)

No commit, push, branch switch or tag was made.

## Files changed

- `tools/sealed_capture.sh` — the successful kernel-verdict line now prints
  `sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0`; refusal paths unchanged.
- `tools/evidence_dimensions.py` — `SEALED_VERDICT_RE` accepts both historical
  `sealed: ADMITTED:` and new `sealed: CHECKED:` (kept alias `ADMITTED_RE`); the
  synthetic bound-observation fixture now emits `sealed: CHECKED:`; self-test
  covers both banners.
- `tools/re_adjudicate.py` — accepts both banners through `has_verdict_line`
  (`ADMITTED_LINE` retained, `CHECKED_LINE` added); refusal reason unchanged.
- `tests/test_sealed_verdict_wording.py` — new regression test (unittest) for the
  script line, parser equivalence, adjudication-event entry equivalence, and the
  re-adjudicator banner check.
- `research/receipts/xcii628-sealed-checked-wording.md` — this receipt (new).

Also searched all of `tools/` and `tests/` for `sealed: ADMITTED`. The remaining
matches in `tools/commit_subject_check.py` and `tests/commit_subject.rs` are
receipt-banner refusal fixtures/documentation (a bare admission banner is not
authority), not capture-log parsers, and were left unchanged. Historical receipts
under `research/receipts/**` and existing `.bench/**` were not edited. Historical
experiment scripts `research/experiments/xcii533/run_sweep.py`,
`research/experiments/xcii534/run_sweep.py`, and
`research/experiments/xcii548/run_sweep.py` still match `sealed: ADMITTED`; they
are historical experiment scripts outside the files allowed for this task and
were not edited.

## Commands and verbatim outputs

### Grep before / after

```
$ git show HEAD:tools/sealed_capture.sh | grep -n "sealed: ADMITTED\|sealed: CHECKED"
688:echo "sealed: ADMITTED: kernel rc=$kernel_rc, adjudicator rc=0"
```

```
$ grep -n "sealed: ADMITTED\|sealed: CHECKED" tools/sealed_capture.sh
689:# sealed line says CHECKED; historical capture logs printed `sealed: ADMITTED:`
691:echo "sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0"
```

```
$ grep -rn "sealed: ADMITTED\|sealed: CHECKED" tools/*.py tools/*.sh tests/*.py
tools/commit_subject_check.py:24:  shape and identities are checked here.  A bare ``sealed: ADMITTED`` or
tools/commit_subject_check.py:30:    A claim-bearing subject requires a receipt block that names the exact evidence file and its SHA-256; a bare `sealed: ADMITTED`/`status=admitted` banner, a `prove (` block, or a `CheckedVerdict` in an unrelated receipt is not authority.
tools/commit_subject_check.py:1301:                "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT "
tools/commit_subject_check.py:1382:            ("a.md", "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT\n"),
tools/evidence_dimensions.py:5297:# Historical capture logs printed `sealed: ADMITTED:`; from T11.105.1 a fresh
tools/evidence_dimensions.py:5298:# kernel verdict prints `sealed: CHECKED:`.  Both forms parse identically.
tools/evidence_dimensions.py:7519:            "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
tools/evidence_dimensions.py:7688:            # T11.105.1: the historical `sealed: ADMITTED:` line and the new
tools/evidence_dimensions.py:7689:            # `sealed: CHECKED:` line parse to the same exit codes.
tools/evidence_dimensions.py:7691:                ("ADMITTED", "sealed: ADMITTED: kernel rc=0, adjudicator rc=0\n"),
tools/evidence_dimensions.py:7692:                ("CHECKED", "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"),
tools/re_adjudicate.py:84:# Historical capture logs printed `sealed: ADMITTED:` on success; from
tools/re_adjudicate.py:85:# T11.105.1 a kernel verdict prints `sealed: CHECKED:`.  Accept both.
tools/re_adjudicate.py:86:ADMITTED_LINE = "sealed: ADMITTED:"
tools/re_adjudicate.py:87:CHECKED_LINE = "sealed: CHECKED:"
tools/sealed_capture.sh:689:# sealed line says CHECKED; historical capture logs printed `sealed: ADMITTED:`
tools/sealed_capture.sh:691:echo "sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0"
tests/test_sealed_verdict_wording.py:4:`tools/sealed_capture.sh` now prints `sealed: CHECKED:` for a successful kernel
tests/test_sealed_verdict_wording.py:6:capture logs printed `sealed: ADMITTED:` and must keep parsing identically.
tests/test_sealed_verdict_wording.py:61:            'echo "sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0"',
tests/test_sealed_verdict_wording.py:64:        self.assertNotIn('echo "sealed: ADMITTED:', script)
```

### Syntax checks

```
$ bash -n tools/sealed_capture.sh && echo "bash -n ok"
bash -n ok
$ python3 -m py_compile tools/evidence_dimensions.py tools/re_adjudicate.py tests/test_sealed_verdict_wording.py && echo "py_compile ok"
py_compile ok
```

### Resource record

```
$ free -g
total        used        free      shared  buff/cache   available
Mem:             125          32          52           0          38          92
Swap:            125          37          88
```

The capped Rust test ran with 92 GB available (well above 3 x 12 G).

### Regression tests and evidence check

```
$ python3 -m unittest tests.test_sealed_verdict_wording -v
test_both_banners_build_the_same_adjudication_entry (tests.test_sealed_verdict_wording.SealedVerdictWordingTests.test_both_banners_build_the_same_adjudication_entry) ... ok
test_both_banners_parse_to_the_same_verdict_codes (tests.test_sealed_verdict_wording.SealedVerdictWordingTests.test_both_banners_parse_to_the_same_verdict_codes) ... ok
test_re_adjudicate_accepts_both_banners (tests.test_sealed_verdict_wording.SealedVerdictWordingTests.test_re_adjudicate_accepts_both_banners) ... ok
test_success_line_says_checked_not_admitted (tests.test_sealed_verdict_wording.SealedVerdictWordingTests.test_success_line_says_checked_not_admitted) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.002s

OK
```

```
$ python3 tools/evidence_dimensions.py --self-test
...
self-test ok the ADMITTED sealed verdict line parses its exit codes
self-test ok the CHECKED sealed verdict line parses its exit codes
...
self-test ok: 95 cases
```

```
$ python3 tools/current_evidence.py --check
BASE_ROWS 272
EVENTS_APPLIED 158
REJECTIONS 0
ACCEPTED_TASKS 272
RESOLVED_IDENTITIES 272
MISSING 0
```

```
$ tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle
Finished `test` profile [optimized + debuginfo] target(s) in 0.02s
     Running tests/evidence_lifecycle.rs (target/debug/deps/evidence_lifecycle-af94051c9f8c7ca7)

running 25 tests
test the_committed_bundle_tracks_its_object_file ... ok
test a_forged_zero_with_a_routine_specific_text_is_refused_by_name ... ok
test a_general_template_proven_on_another_routine_does_not_add_to_the_count ... ok
test a_construction_record_with_bad_evidence_is_refused ... ok
test an_inventory_entry_without_a_source_pointer_is_refused ... ok
test a_fabricated_policy_promotion_is_refused ... ok
test an_illegal_lifecycle_transition_is_refused ... ok
test a_promotion_without_cited_evidence_is_refused ... ok
test an_event_whose_artifact_digest_disagrees_with_its_receipt_is_refused ... ok
test the_hand_choices_tool_counts_the_routine_specific_closing ... ok
test the_committed_evidence_bundle_passes_check_bundle ... ok
test a_lifecycle_event_with_a_wrong_artifact_digest_is_refused ... ok
test a_synthetic_no_to_yes_promotion_is_refused ... ok
test the_hand_guided_construction_record_is_valid ... ok
test two_artifacts_of_the_same_task_keep_separate_state ... ok
test the_repeated_lifecycle_ends_superseded ... ok
test the_real_event_stream_leaves_bignum_madd_accepted ... ok
test a_genuine_promotion_with_a_bound_observation_passes ... ok
test the_evidence_bundle_is_attached_and_a_tampered_file_is_refused ... ok
test the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair ... ok
test the_check_bundle_refuses_each_role_binding_defect ... ok
test regenerated_dimensions_reproduce_the_hand_guided_row ... ok
test the_256th_row_keeps_historical_and_strict_assessments ... ok
test a_strict_change_does_not_alter_the_historical_assessment ... ok
test the_schema_refuses_admitted_without_an_admission_record ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.66s

cap.sh: group=1939954 rc=0 sampled_group_peak_rss_kb=138960 max_process_vmhwm_kb=56528
```

```
$ python3 tools/current_evidence.py --self-test
...
self-test ok: 75 cases
```

### Final status

```
$ git --no-optional-locks status --short
 M tools/evidence_dimensions.py
 M tools/re_adjudicate.py
 M tools/sealed_capture.sh
?? research/receipts/xcii628-sealed-checked-wording.md
?? tests/test_sealed_verdict_wording.py
```

```
$ free -g
total        used        free      shared  buff/cache   available
Mem:             125          33          52           0          38          92
Swap:            125          36          88
```
