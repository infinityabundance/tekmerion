# XCII.640 — fix the two preflight blockers from XCII.639 (T11.105.13, P0)

Task **T11.105.13 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82` at dispatch. No commit, push, branch switch,
or tag was created. Changes are left in the working tree for the orchestrator. The untracked
pre-run artifacts under `research/sealed/reserve1/**` and
`research/receipts/xcii639-reserve-run.md` were preserved; `research/axis-a/**` was **not**
modified or spent, and the sealed bench was **not** run.

**Result in one line:** `tools/sealed_jail.sh` now stages the tracked reserve manifest into
the read-only `/repo` stub in sealed mode (jail selftest rc=0, listed task reaches the real
guard/construction decision), and `tools/sealed_preflight.py` now supports explicit
task-id-level relaxations (blindness check OK with the 4 preregistered ids covered; unittests
18/18 OK).

## 0. Resource record

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          60           1          27          85
Swap:            125          44          81
```

Available RAM (85 GB) was ≥ 3× every cap used (8G). No network was used. No HOL process was
run. Every `cap.sh:` line printed in this task, verbatim:

```
cap.sh: group=3858107 rc=0 sampled_group_peak_rss_kb=17560 max_process_vmhwm_kb=6800
cap.sh: group=3858534 rc=0 sampled_group_peak_rss_kb=47848 max_process_vmhwm_kb=25256
cap.sh: group=3859608 rc=2 sampled_group_peak_rss_kb=24644 max_process_vmhwm_kb=25100
```

Mapping, in order:

1. `tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh` (`rc=0`)
2. `tools/cap.sh --timeout 300 8G -- python3 -m unittest tests.test_sealed_preflight -v` (`rc=0`)
3. `tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py ...` (`rc=2`; only the
   expected `reserve` gate failed because the active 40-task reserve is untouched by
   instruction — the two fixed gates `blindness` and `jail_selftest` are both OK)

No cap fired (all rc are process exits, not memory kills).

## 1. Changes

### 1.1 `tools/sealed_jail.sh` — stage the reserve manifest in sealed mode

- Added `stage_reserve()`, which requires the tracked
  `research/axis-a/sealed-reserve.json`, creates `$stub/research/axis-a`, and copies the file
  to `$stub/research/axis-a/sealed-reserve.json` — the exact path
  `guard::default_reserve_path` resolves relative to `/repo` (`/repo/research/axis-a/sealed-reserve.json`).
  The whole stub is already read-only-bound at `/repo`.
- Called only in the sealed-eval branch (when both
  `TEKMERION_JAIL_SEALED_MANIFEST` and `TEKMERION_JAIL_FREEZE_ATTESTATION` are set), before
  the emitter invocation. Probe/develop mode still stages no reserve and no other
  `research/` file. Proofs, `.bench/ml_files` and the rest of `research/` remain unbound.
- The mandatory-reserve rule in `guard` is unchanged (not weakened). The absence refusal is
  replaced by a real guard decision: the listed task reaches construction (see §2).

### 1.2 `tools/sealed_preflight.py` — task-id-level relaxation

- Added `task_relaxation_entries(prereg)` and `relaxation_tasks(prereg)`. A preregistration
  relaxation entry qualifies only when it is an object with a non-empty string `kind` and a
  non-empty `tasks` (or `task_ids`) list whose **every** element is a non-empty string. Any
  malformed entry (non-object, missing/empty `kind`, non-list or empty list, non-string
  element) is ignored outright and relaxes nothing (fail closed).
- `check_blindness` now fails only for named selected task ids **not** covered by a recorded
  task-id relaxation. A named selected task id covered by the exact-id relaxation passes;
  any uncovered named task id still fails with the historical
  `selected task id(s) named: ...` failure. Op-level behavior is unchanged (op tokens fail
  when no op relaxation is recorded; existing fixtures still pass).
- Check detail records `relaxed_task_ids`, `task_relaxation_entries`,
  `selected_task_ids_relaxed`, `selected_task_ids_unrelaxed`; the summary line records
  `unrelaxed_tasks_named=[...] relaxed_task_ids=[...] relaxed_ops=[...] relaxation_kinds=[...]`
  alongside the previous fields.
- Docstring updated to describe the task-id relaxation rule.

### 1.3 Tests — `tests/test_sealed_preflight.py`

Note: the brief named `tools/test_sealed_preflight.py`, but the repository's existing test
module is `tests/test_sealed_preflight.py` (run as `python3 -m unittest tests.test_sealed_preflight`);
no `tools/test_sealed_preflight.py` exists. The four required cases were added to the existing
module:

- `test_task_id_relaxation_permits_named_selected_task_id` — named selected id with a
  recorded `tasks`-key task-id relaxation passes.
- `test_task_ids_key_relaxation_permits_named_selected_task_id` — same via `task_ids`.
- `test_task_id_relaxation_for_other_id_does_not_cover_named_task` — relaxation naming a
  different id does not cover the named task; fails.
- `test_malformed_task_id_relaxation_is_ignored` — non-object / non-list / empty-kind /
  mixed-type / empty-list entries are ignored; fails and reports `relaxed_task_ids=[]`.
- Existing op-relaxation fixtures and all other tests remain unchanged and pass.

### 1.4 `research/sealed/reserve1/preregistration.json`

- Added a second relaxation entry:

  ```json
  {
    "kind": "publicly-enumerated-reserve",
    "tasks": [
      "arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT",
      "arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT",
      "x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT",
      "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT"
    ],
    "reason": "The 40 reserve ids are publicly enumerated in research/receipts/xcii599-reserve.md and research/axis-a/sealed-reserve.json, so the 4 selected task ids are already named under research/receipts/**. This task-id-level relaxation covers exactly those 4 preregistered ids. This is a protected, development-excluded reserve run, NOT a blind/independent-synthesis claim."
  }
  ```

- Kept the existing `public-reserve-enumeration-op-relaxation` entry verbatim (4 ops).
- Added `blindness_check.task_id_relaxation_note`, `status = "preflight-fixes-applied-pending-followup-run"`,
  and a `preflight_fixes` block recording the task-id relaxation and jail staging.
- Pre-run selection, targets, queries, manifests and all `digests.*` were **not** changed.
  `blindness-check-prefreeze.txt` was left unchanged (sha256
  `f2c348a6c635d32e6db1d73db896302236c73dbabf3e28c4a4209e5cc5a39b09`); it remains the
  verbatim pre-freeze selector output showing the reserve is not blind.
- New preregistration sha256: `9a6133715e3240fe9cc45d30f0fd8d9c5b30c9b6b9bbbd7feb873d1bc7cfdef9`.

## 2. Verbatim outputs

### 2.1 Jail selftest

Command:

```
tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh
```

Output:

```
HOST_CHECK (stat only, no content read)
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml
HOST_ABSENT  /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/ml_files
JAIL_CHECK task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT arch=arm
JAIL_MIRROR_PROOF /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
ALLOWED object /repo/.bench/s2n-bignum/arm/generic/bignum_amontredc.o
DENIED /mnt/1tb_kingston/Tekmerion/.bench/ml_files [absent]
DENIED /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml: No such file or directory]
SELFTEST_RESULT denied=all object=readable rc=0
REFUSED: working tree is not clean under tools or src: M tools/sealed_jail.sh
SEALED_GUARD_SELFTEST attestation=local-fallback reason=dirty-worktree
SEALED_GUARD ok listed-object accepted stage=construction rc=1
ROUTE_REASON reason=constructive-gap shape=almost_montgomery_square operands=a modulo n
REFUSED at close: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT" parses as almost_montgomery_square (operands: a modulo n); no constructor is registered - needs almost-Montgomery square congruence
SEALED_GUARD ok unlisted-task refused rc=1
refused: held-out task id "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT" is not in the sealed manifest
SEALED_GUARD ok tampered-manifest refused rc=1
refused: sealed manifest digest 3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SEALED_GUARD ok tampered-emitter refused rc=1
refused: emitter digest faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SELFTEST_RESULT denied=all object=readable sealed_guard=list+unlisted+manifest+emitter rc=0
cap.sh: group=3858107 rc=0 sampled_group_peak_rss_kb=17560 max_process_vmhwm_kb=6800
selftest_rc=0
```

The listed object now passes the guard (`SEALED_GUARD ok listed-object accepted stage=construction`)
and reaches the emitter's route decision; the old
`refused: reserve manifest research/axis-a/sealed-reserve.json is absent...` refusal is gone.

### 2.2 Unit tests

Command:

```
tools/cap.sh --timeout 300 8G -- python3 -m unittest tests.test_sealed_preflight -v
```

Output:

```
test_branch_freeze_tag_fails (tests.test_sealed_preflight.PreflightTests.test_branch_freeze_tag_fails) ... ok
test_commit_sha_freeze_tag_passes (tests.test_sealed_preflight.PreflightTests.test_commit_sha_freeze_tag_passes) ... ok
test_malformed_reserve_fails (tests.test_sealed_preflight.PreflightTests.test_malformed_reserve_fails) ... ok
test_malformed_task_id_relaxation_is_ignored (tests.test_sealed_preflight.PreflightTests.test_malformed_task_id_relaxation_is_ignored) ... ok
test_relaxation_permits_op_token (tests.test_sealed_preflight.PreflightTests.test_relaxation_permits_op_token) ... ok
test_relaxation_still_fails_on_named_selected_task_id (tests.test_sealed_preflight.PreflightTests.test_relaxation_still_fails_on_named_selected_task_id) ... ok
test_reserve_leak_in_disclosed_allowlist_fails (tests.test_sealed_preflight.PreflightTests.test_reserve_leak_in_disclosed_allowlist_fails) ... ok
test_reserve_leak_in_extra_spent_manifest_fails (tests.test_sealed_preflight.PreflightTests.test_reserve_leak_in_extra_spent_manifest_fails) ... ok
test_reserve_leak_in_selected_population_fails (tests.test_sealed_preflight.PreflightTests.test_reserve_leak_in_selected_population_fails) ... ok
test_resolvable_tag_freeze_tag_passes (tests.test_sealed_preflight.PreflightTests.test_resolvable_tag_freeze_tag_passes) ... ok
test_task_id_relaxation_for_other_id_does_not_cover_named_task (tests.test_sealed_preflight.PreflightTests.test_task_id_relaxation_for_other_id_does_not_cover_named_task) ... ok
test_task_id_relaxation_permits_named_selected_task_id (tests.test_sealed_preflight.PreflightTests.test_task_id_relaxation_permits_named_selected_task_id) ... ok
test_task_ids_key_relaxation_permits_named_selected_task_id (tests.test_sealed_preflight.PreflightTests.test_task_ids_key_relaxation_permits_named_selected_task_id) ... ok
test_unrecorded_relaxation_fails_on_op_token (tests.test_sealed_preflight.PreflightTests.test_unrecorded_relaxation_fails_on_op_token) ... ok
test_accepts_a_matching_stamp (tests.test_sealed_preflight.SealedBenchGateTests.test_accepts_a_matching_stamp) ... ok
test_refuses_a_stale_stamp (tests.test_sealed_preflight.SealedBenchGateTests.test_refuses_a_stale_stamp) ... ok
test_refuses_without_a_stamp (tests.test_sealed_preflight.SealedBenchGateTests.test_refuses_without_a_stamp) ... ok
test_warns_loudly_without_the_flag (tests.test_sealed_preflight.SealedBenchGateTests.test_warns_loudly_without_the_flag) ... ok

----------------------------------------------------------------------
Ran 18 tests in 1.175s

OK
cap.sh: group=3858534 rc=0 sampled_group_peak_rss_kb=47848 max_process_vmhwm_kb=25256
unittest_rc=0
```

### 2.3 Preflight check (no `--stamp`; active reserve untouched)

Command:

```
tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py --preregistration research/sealed/reserve1/preregistration.json --manifest research/sealed/reserve1/harness-manifest-jail.json --guards research/sealed/reserve1/guard-manifest.json --freeze research/sealed/reserve1/frozen.json --receipts-at 90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82
```

Output:

```
PREFLIGHT CHECK blindness OK selected_tasks_named=[arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT] op_tokens_named=[amontmul,cmul,deamont,emontredc] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT] relaxed_ops=[amontmul,cmul,deamont,emontredc] relaxation_kinds=[publicly-enumerated-reserve] corpus=git:90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82
PREFLIGHT CHECK freeze_identity OK freeze_tag=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 resolved=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 source_commit=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=08c4e5c2a656265c96826f818f0821cbc6f32c17902bcd443fff9e192e9fc1eb guard=abc7d99a51660e361c7a50b385711f0c5985fd1e557d2aa9bf06d58e48291b03 freeze=285eec14061b0a08ac2473a9b1443cec9ec045464b37059faea3cecfdd252a4c attestation=6c77601bfa6e0ba2c73e832990ba1d9b62260d50ad909e68bd49b080ac7c0b27
PREFLIGHT CHECK reserve FAIL reserve=40 selected=4 spent_sources=1 leaks=4
PREFLIGHT FAIL reason=reserve: reserve id in selected_population: arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT
cap.sh: group=3859608 rc=2 sampled_group_peak_rss_kb=24644 max_process_vmhwm_kb=25100
preflight_rc=2
```

Both XCII.639 blockers are fixed: `blindness` is now **OK** (the 4 named task ids are covered
by the recorded `publicly-enumerated-reserve` relaxation; `unrelaxed_tasks_named=[]`) and
`jail_selftest` is **OK** (`rc=0`). The remaining `reserve` failure is expected and
intentional: the active reserve still contains all 40 ids because this task was instructed not
to spend or modify `research/axis-a/**`; spending happens in the follow-up run after these
tool fixes are committed.

## 3. Honesty statement

- The reserve is publicly enumerated by design (`research/receipts/xcii599-reserve.md`,
  `research/axis-a/sealed-reserve.json`). The task-id relaxation records exactly the 4
  preregistered ids and explicitly states this is a protected, development-excluded reserve
  run, **not** a blind/independent-synthesis claim. No blindness claim is made.
- The mandatory-reserve rule in `guard` was not weakened; `tools/sealed_jail.sh` stages only
  the single tracked reserve manifest in sealed mode and nothing else under `research/`.
- The active reserve was not spent or modified. `sealed_bench.py` was not run; no target was
  evaluated and no result is claimed. `blindness-check-prefreeze.txt` is unchanged.
- No file under `src/**`, `research/axis-a/**`, `README.md`, `TODO.md`, existing receipts,
  `research/sealed/population*/**`, `.bench/s2n-bignum/**`, `.bench/ml_files/**` was modified.
- Pre-run selection, targets, queries, manifests and preregistered digests were not changed.

## 4. Files changed / working tree

Changed tracked files (left uncommitted):

```
tools/sealed_jail.sh
tools/sealed_preflight.py
tests/test_sealed_preflight.py
```

Updated untracked pre-run artifact:

```
research/sealed/reserve1/preregistration.json
```

New receipt:

```
research/receipts/xcii640-preflight-fixes.md
```

`git --no-optional-locks status --short` after this receipt was written:

```
 M tests/test_sealed_preflight.py
 M tools/sealed_jail.sh
 M tools/sealed_preflight.py
?? research/receipts/xcii639-reserve-run.md
?? research/receipts/xcii640-preflight-fixes.md
?? research/sealed/reserve1/
```

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
