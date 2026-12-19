# XCII.752 — T11.118.7 log every kernel attempt and execution-constructor switch

T11.118.7 (P0). This receipt records the audit of the x86 witness pattern
(XCII.719/720/727): a default `X86_MK_EXEC_RULE` attempt that failed at the
`bytes_loaded` constructor signature, followed by a retry with
`X86_MK_CORE_EXEC_RULE`, where previously only the passing run was recorded.
Every attempt (failed and passing) is now written to a structured attempt
ledger with its constructor, exit code, reason, transcript digest and switch
classification; missing transcripts or attempts are refused. Both capture
drivers perform the generic structural retry without task, register, modulus or
proof-name specialisation, and historical manual switches are accounted as hand
choices.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.7 (P0)
- Related: `research/receipts/xcii719-tomont-real-witnesses.md`,
  `research/receipts/xcii720-cmul-real-witnesses.md`,
  `research/receipts/xcii727-sealed-clean-tomont-reclose.md` (historical
  receipts are not edited: their bytes are pinned by witness/evidence
  records; the manual-switch hand-choice accounting correction is recorded
  here and in the dev-corpus construction records), `AGENTS.md` §4/§7b/§7a.
- supersedes: [] (adds accounting; historical receipts left byte-unchanged)
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=45d5fa8d330759ae76819f1ae58be864d14b8abf branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Audit findings

- `tools/sealed_capture.sh` already retried once on the structural
  `can't find ... bytes_loaded` signature when no `--exec-ctor` was given, but
  it recorded only `manifest.attempt1.txt`/`verdict.attempt1.transcript` as
  loose workdir files and printed `===EXEC CTOR=== ctor=... retried=N`. There
  was no structured ledger with attempt index, kernel rc, reason, transcript
  hash or default/automatic/manual classification, and a passing first
  attempt's file was renamed so it was no longer separately addressable.
- `tools/sealed_clean_capture.py` (used by the XCII.727 cold x86 re-close) had
  no automatic retry at all: it printed `===EXEC CTOR=== ctor=... retried=0`
  and required the operator to supply `--exec-ctor X86_MK_CORE_EXEC_RULE`
  manually. The XCII.727 and XCII.720 x86 captures used that explicit manual
  switch, and no hand-choice accounting recorded it.
- `tools/sealed_jail.sh` is an emitter jail wrapper: it stages the object,
  query, allowlisted non-proof sources and invokes the Rust emitter. It starts
  no kernel attempt and chooses no execution constructor, so it needs no
  attempt ledger of its own; the kernel attempts are driven by the capture
  scripts it fronts.
- `tools/re_adjudicate.py` parsed only the final `===EXEC CTOR===` line and
  persisted only the winning `verdict.transcript.gz`, so a failed attempt was
  not preserved in the bound observation. `tools/evidence_dimensions.py`
  configuration identity did not see switch classification or hand-choice
  accounting, and the construction records counted only templates/premises.
  `tools/sealed_clean_batch.py` (development-only warm fork-server path)
  logged per-job rc/transcript in its batch manifest but not an attempt ledger.

## 2. Implementation

### 2.1 Shared ledger (`tools/attempt_ledger.py`)

Schema `tekmerion.kernel-attempt-ledger/v1`: top-level `task`, `arch`,
`default_constructor`, `attempts`, `final_attempt_index`, `outcome`
(`incomplete`/`checked`/`refused`), `hand_choice_count`, `hand_choices`. Each
attempt carries:

`attempt_index`, `constructor`, `default_constructor`,
`explicit_constructor`, `switch_kind` (`default`/`automatic_retry`/
`manual_switch`), `switch_reason`, `automatic_retry`, `manual_switch`,
`hand_choice`, `hand_choice_kind`, `status`
(`failed`/`passing`/`unknown`), `kernel_rc`, `adjudicator_rc`, `reason`,
`transcript`, `transcript_sha256`, `transcript_bytes`, `transcript_retained`.

The mismatch detector is the structural regex
`can['’]?t find [^\r\n]*bytes_loaded` (the same failure signature already used
in the evidence logs). It never inspects a task id, register, modulus or proof
name. `classify_switch` enforces:

- `automatic_retry` requires the architecture's alternate constructor
  (`X86_MK_CORE_EXEC_RULE` for x86), no explicit override, and a preceding
  failed `default` attempt whose reason is
  `bytes_loaded-constructor-mismatch`;
- `manual_switch` requires an explicit non-default constructor,
  `manual_switch=true`, `hand_choice=true` and
  `hand_choice_kind=exec-ctor-manual-switch`; asking for a manual switch with
  `hand_choice=false` is refused;
- `validate_ledger_file` fails closed on a missing or malformed ledger, a
  missing/empty attempts array, non-contiguous attempt indices, missing
  transcript files, transcript digest/byte mismatches, missing reason/rc, or a
  manual switch whose hand-choice accounting is absent. The CLI exits non-zero
  on any problem; `record` refuses a missing transcript before writing.

### 2.2 Capture drivers

- `tools/sealed_capture.sh` now saves both attempt transcripts
  (`verdict.attempt1.transcript`, `verdict.attempt2.transcript`) and never
  discards the failed one; it appends every kernel attempt to
  `$workdir/attempt-ledger.json` via `tools/attempt_ledger.py`, labels the
  structural retry `automatic_retry`, labels an explicit non-default
  `--exec-ctor` `manual_switch` with hand-choice accounting, records the
  final adjudication outcome (`checked`/`refused` with adjudicator rc), prints
  `attempts=`, `manual_switch=` and `hand_choice_count=` on the
  `===EXEC CTOR===` line, and refuses before success when the ledger or any
  transcript is missing/invalid. `--derive-expected` also records its attempt.
- `tools/sealed_clean_capture.py` (cold and warm single-obligation path) now
  performs the same generic structural retry with no explicit `--exec-ctor`
  (`automatic_retry_decision`), retains attempt1's transcript, plugin source
  and compile log, rebuilds with `X86_MK_CORE_EXEC_RULE`, logs both attempts
  (and final adjudication outcome), validates the ledger before and after
  adjudication, and records the same fields in the manifest and plan. An
  explicit non-default constructor is labelled `manual_switch` and counted as
  a hand choice.
- `tools/sealed_clean_batch.py` records one attempt-ledger entry per obligation
  job (the batch plan fixes the constructor; there is no plan-level
  constructor-discovery retry) with the same manual-switch hand-choice fields;
  plugin-only jobs remain non-kernel.

### 2.3 Evidence flow and construction accounting

- `tools/re_adjudicate.py` requires a valid attempt ledger with
  `expected_outcome=checked` before writing a bound observation, refuses if
  the ledger or a transcript is missing, copies `attempt-ledger.json` and one
  `attempt-<n>.transcript.gz` per attempt into the observation directory, and
  preserves them on capture refusal too. `load_exec_ctor` derives the final
  constructor, retry/switch/hand-choice fields and ledger digest from the
  ledger (with a legacy capture-log fallback only for forensic rebuilds of
  historical captures).
- `tools/evidence_dimensions.py` includes the new switch/hand-choice fields in
  configuration identity only when present (historical configuration identities
  are unchanged), validates optional `attempt_accounting` in construction
  records, and counts `hand_choices.manual_switch_hand_choices` in
  `hand_choices.count`; `tools/hand_choices.py` applies the same count rule and
  reports manual-switch hand choices explicitly. `schema.json` documents the
  new optional fields.
- The three historical x86 dev-corpus records that used a manual constructor
  switch (XCII.727 x86 `tomont-real`; XCII.720 x86 `cmul-real` p384/p521) now
  carry `hand_choices.manual_switch_hand_choices = 1`, `hand_choices.count = 4`
  and an `attempt_accounting` object listing every known attempt (including a
  failed default attempt for XCII.727 with `transcript_retained=false` and an
  explicit unavailable reason; the retained passing transcript digest is
  recorded from the git-ignored scratch). Their `hand-choices.csv` rows were
  regenerated with the new record digests/counts. The ARM records remain at
  count 3. No historical receipt was edited.

## 3. Actual example (committed XCII.555 failure log; no proof files)

```text
$ grep "bytes_loaded" research/experiments/xcii555/evidence/x86-driver-excerpt.txt > /tmp/xcii752-ledger-demo/attempt1.transcript
$ python3 tools/attempt_ledger.py record --ledger /tmp/xcii752-ledger-demo/attempt-ledger.json --task x86.fixture.FIXTURE_CORRECT --arch x86 --default-constructor X86_MK_EXEC_RULE --constructor X86_MK_EXEC_RULE --switch-kind default --kernel-rc 0 --transcript /tmp/xcii752-ledger-demo/attempt1.transcript
$ python3 tools/attempt_ledger.py record --ledger /tmp/xcii752-ledger-demo/attempt-ledger.json --task x86.fixture.FIXTURE_CORRECT --arch x86 --default-constructor X86_MK_EXEC_RULE --constructor X86_MK_CORE_EXEC_RULE --switch-kind automatic_retry --kernel-rc 0 --transcript /tmp/xcii752-ledger-demo/attempt2.transcript
$ python3 tools/attempt_ledger.py finalize --ledger /tmp/xcii752-ledger-demo/attempt-ledger.json --outcome checked --status passing --reason adjudicated-checked --adjudicator-rc 0
attempts=2 final=2 outcome=checked hand_choice_count=0
attempt 1 constructor=X86_MK_EXEC_RULE rc=0 adjudicator_rc=None status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/tmp/xcii752-ledger-demo/attempt1.transcript sha256=3b510776df5f5b0c16b22d29a289e9a26f18f6b45d51ac2b0d2b5cd1567576f0
attempt 2 constructor=X86_MK_CORE_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True manual_switch=False hand_choice=False transcript=/tmp/xcii752-ledger-demo/attempt2.transcript sha256=18bbec1b95ac8b980ff90ac4ba4dcb6b95703ea5f8a3c5c222f03c9cc001db9e
$ python3 tools/attempt_ledger.py validate --ledger /tmp/xcii752-ledger-demo/attempt-ledger.json --expect-outcome checked
attempts=2 final=2 outcome=checked hand_choice_count=0
attempt 1 constructor=X86_MK_EXEC_RULE rc=0 adjudicator_rc=None status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/tmp/xcii752-ledger-demo/attempt1.transcript sha256=3b510776df5f5b0c16b22d29a289e9a26f18f6b45d51ac2b0d2b5cd1567576f0
attempt 2 constructor=X86_MK_CORE_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True manual_switch=False hand_choice=False transcript=/tmp/xcii752-ledger-demo/attempt2.transcript sha256=18bbec1b95ac8b980ff90ac4ba4dcb6b95703ea5f8a3c5c222f03c9cc001db9e
attempt_ledger: OK
$ rm /tmp/xcii752-ledger-demo/attempt1.transcript
$ python3 tools/attempt_ledger.py validate --ledger /tmp/xcii752-ledger-demo/attempt-ledger.json; echo rc=$?
attempt_ledger: problem: attempt[1]:transcript-missing:/tmp/xcii752-ledger-demo/attempt1.transcript
attempts=2 final=2 outcome=checked hand_choice_count=0
...
attempt_ledger: FAILED (1 problem(s))
rc=1
```

## 4. Tests and checks

New `tests/test_t11_118_7_attempt_ledger.py` (6 tests): both attempts logged
with automatic-retry labelling and transcript hashes; manual switch requires
hand-choice accounting; refusal of missing transcript/attempt/index gap; the
generic structural retry decision and no task-specific tokens; construction
record accounting enforcement; evidence-flow ledger/transcript persistence on
success and refusal. Captures were run under `tools/cap.sh` with a 2G cap
(available memory was 12–13G, so the 16G proof cap's 48G preflight was not
satisfied; these are light Python tests and no proof process ran):

```text
$ tools/cap.sh --timeout 300 2G -- python3 -m unittest tests.test_t11_118_7_attempt_ledger -v
cap.sh: preflight memory available_gb=12 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
test_both_attempts_logged_and_automatic_retry_labelled ... ok
test_hand_choice_construction_accounting_enforced ... ok
test_manual_switch_requires_hand_choice_accounting ... ok
test_persist_attempt_evidence_preserves_both_transcripts ... ok
test_refuses_missing_transcript_and_missing_attempt ... ok
test_structural_retry_decision_and_no_task_specialisation ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.070s

OK
cap.sh: group=2831690 rc=0 sampled_group_peak_rss_kb=22896 max_process_vmhwm_kb=25508 elapsed_s=0.121

$ tools/cap.sh --timeout 300 2G -- python3 -m unittest tests.test_sealed_verdict_wording tests.test_sealed_clean_batch -v
Ran 10 tests in 0.083s
OK
cap.sh: group=2831738 rc=0 sampled_group_peak_rss_kb=20496 max_process_vmhwm_kb=26128 elapsed_s=0.142

$ python3 -m unittest tests.test_sealed_clean_tomont -v
Ran 6 tests in 1.653s
OK

$ bash -n tools/sealed_capture.sh && python3 -m py_compile tools/attempt_ledger.py tools/sealed_clean_capture.py tools/re_adjudicate.py tools/hand_choices.py tools/evidence_dimensions.py
SYNTAX_OK
```

Construction-record and hand-choice checks (actual output excerpts):

```text
$ python3 tools/evidence_dimensions.py --check-construction-record research/dev-corpus/tomont-real/construction-records/x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json | grep -E "hand_manual_switch_choices|attempt_accounting|admitted"
  hand_manual_switch_choices 1
  attempt_accounting attempts=2 manual_switch_hand_choice_count=1 hand_choice_accounted=true
admitted 1
$ python3 tools/evidence_dimensions.py --check-construction-record research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT.construction.json | grep -E "hand_manual_switch_choices|attempt_accounting|admitted"
  hand_manual_switch_choices 1
  attempt_accounting attempts=1 manual_switch_hand_choice_count=1 hand_choice_accounted=true
admitted 1
$ python3 tools/evidence_dimensions.py --check-construction-record research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT.construction.json | grep -E "hand_manual_switch_choices|attempt_accounting|admitted"
  hand_manual_switch_choices 1
  attempt_accounting attempts=1 manual_switch_hand_choice_count=1 hand_choice_accounted=true
admitted 1

$ python3 tools/hand_choices.py --records research/dev-corpus/tomont-real/construction-records
x86 tomont_real_x86_p384: 4  (1 routine-specific hand-authored text + 2 still-hand-supplied historical items + 1 manual-switch hand choice; ...)
TOTAL: 10 hand choice(s) across 3 record(s) (3 routine-specific hand-authored texts + 6 still hand-supplied historical items + 1 manual-switch hand choice; ...)
$ python3 tools/hand_choices.py --records research/dev-corpus/cmul-real/construction-records
TOTAL: 8 hand choice(s) across 2 record(s) (2 routine-specific hand-authored texts + 4 still hand-supplied historical items + 2 manual-switch hand choices; ...)
```

Dashboard, marginal-cost, receipt-lint and evidence checks:

```text
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (39539 bytes), research/dashboard.json (66856 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
```

Rust lint-gate test attempt under the 3G cap appropriate for the 10G available
memory (recorded as `capped`, not retried without the cap; the line-number
update in `tests/xcii232_lint_gate.rs` was also verified with
`grep -n allow-fail-open tools/sealed_capture.sh` -> line 553):

```text
$ tools/cap.sh --timeout 600 3G -- cargo test --offline --test xcii232_lint_gate
cap.sh: preflight memory available_gb=10 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
rustc-LLVM ERROR: out of memory
Allocation failed
error: could not compile `tekmerion` (lib)
cap.sh: group=2834112 rc=101 sampled_group_peak_rss_kb=2598060 max_process_vmhwm_kb=2569580 elapsed_s=18.694
```

Frozen manifest and exposure checks:

```text
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-check.json && cmp -s research/sealed/frozen.json /tmp/frozen-check.json && echo FROZEN_UNCHANGED
FROZEN_UNCHANGED
$ sha256sum research/sealed/frozen.json
38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6  research/sealed/frozen.json
$ git diff --name-only -- src | wc -l
0
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 5. Scope and limits

- No `src/**` file changed and the frozen engine manifest is byte-unchanged
  (`38d6a008...`); no refreeze or identity change is needed.
- No proof file was read or listed; proof-consultation exposure remains 0
  lines. No reserve id was spent, no coverage admission was changed, and no
  HOL/kernel speed or benchmark claim is made.
- The targeted Rust lint-gate compile (`cargo test --offline --test
  xcii232_lint_gate`) hit the 3G cap's memory ceiling (`rustc-LLVM ERROR: out
  of memory`, peak 2,569,580 kB) while the host had 10G available (a 4G cap
  would require 12G by the 3x preflight rule), so it is recorded as capped and
  was not re-run uncapped; the focused Python tests, shell syntax check, lint,
  dashboard and construction-record checks above are the executed validation.
- This task added tests and accounting only; it did not re-run the heavy
  historical XCII.719/720/727 proofs. The historical failed XCII.727 attempt's
  transcript was not retained by the old driver, so its construction-record
  attempt entry says `transcript_retained=false` with an explicit unavailable
  reason and the receipt as evidence; the passing transcript digest is recorded
  from the existing git-ignored scratch.
- `tools/sealed_clean_batch.py` is a separate development-only warm-server path
  whose plan fixes one constructor per job; obligation attempts are now logged,
  but the plan-level automatic constructor discovery remains in the two
  capture drivers named above.
