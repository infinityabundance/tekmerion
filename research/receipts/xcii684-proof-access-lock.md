# XCII.684 — default-deny proof access with explicit logged unlock (T11.110.4)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `021bf30a08beaa408012c0843c384944f1f68246`
- **Scope:** Implement `tools/proof_access.py`, lock the real human-proof trees, test default-denied access and logged `unlock-run` behavior in temp fixtures, report test-suite interactions under lock, and append the dated addendum to decision `0002`. No human proof content was read; the real tree was never unlocked. No git commit, push, tag, or branch switch was performed.

## 1. Tool and defaults

`tools/proof_access.py` manages these repo-relative roots:

- `.bench/s2n-bignum/arm/proofs`
- `.bench/s2n-bignum/x86/proofs`
- `.bench/ml_files`

`lock`/`relock` sets every directory and regular file in those roots to mode `000` using metadata-only traversal (`os.lstat`, `os.scandir`, `os.chmod`), saving original modes in `.bench/proof-access-state.json` (git-ignored). As the running user owns the tree, `open` and path `stat` fail with `PermissionError`. `status` reports lock state and counts from the state manifest (and metadata walk when unlocked) without opening any file.

Every `unlock-run` and persistent `unlock` requires non-empty `--reason` and `--operator`. Before permissions are relaxed, the tool automatically appends one JSONL record to `research/axis-a/proof-consultations.jsonl` containing:

- `timestamp_utc` (UTC, `Z` suffix)
- `git_head` (from `git rev-parse HEAD`, or `unknown`)
- `reason`, `operator`
- `root`, `paths_opened`
- `mode` (`unlock` or `unlock-run`), `command` when present
- `human_proof_access: true`
- a note that no proof content is logged

If the exposure log cannot be written, `append_exposure` raises before any unlock, so the tree stays locked. `unlock-run` always re-locks in a `finally` block, including on non-zero exit or exception, and returns the command's exit code.

## 2. Real repository lock and denied-access check

Commands and output:

```text
$ python3 tools/proof_access.py lock
proof_access: locked roots=3 files=1393 dirs=7 state=.bench/proof-access-state.json
```

Idempotent second lock:

```text
$ python3 tools/proof_access.py lock
proof_access: locked roots=3 files=1393 dirs=7 state=.bench/proof-access-state.json
```

Status:

```text
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    {
      "counts_source": "state-manifest",
      "dirs": 2,
      "exists": true,
      "files": 362,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
    },
    {
      "counts_source": "state-manifest",
      "dirs": 2,
      "exists": true,
      "files": 357,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
    },
    {
      "counts_source": "state-manifest",
      "dirs": 3,
      "exists": true,
      "files": 674,
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
    }
  ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json"
}
```

Denied-access check on the real locked tree (attempts only; no content obtained or printed):

```text
open_denied .bench/s2n-bignum/arm/proofs/base.ml PermissionError
stat_denied .bench/s2n-bignum/arm/proofs/base.ml PermissionError
open_denied .bench/s2n-bignum/x86/proofs/base.ml PermissionError
stat_denied .bench/s2n-bignum/x86/proofs/base.ml PermissionError
open_denied .bench/ml_files/x86/bignum_add.ml PermissionError
stat_denied .bench/ml_files/x86/bignum_add.ml PermissionError
```

No `unlock-run` or `unlock` was run on the real repository, so `research/axis-a/proof-consultations.jsonl` was created empty (0 exposure records) and the real tree was left locked.

## 3. Temp-fixture tests — verbatim

```text
$ python3 tests/test_proof_access.py -v
test_failure_command_still_relocks_and_logs (__main__.ProofAccessTests.test_failure_command_still_relocks_and_logs) ... ok
test_lock_is_default_denied_and_status_works (__main__.ProofAccessTests.test_lock_is_default_denied_and_status_works) ... ok
test_persistent_unlock_logs_and_relock_restores_lock (__main__.ProofAccessTests.test_persistent_unlock_logs_and_relock_restores_lock) ... ok
test_unlock_run_logs_record_then_relocks (__main__.ProofAccessTests.test_unlock_run_logs_record_then_relocks) ... ok
test_unlock_run_missing_reason_refuses_without_unlock_or_record (__main__.ProofAccessTests.test_unlock_run_missing_reason_refuses_without_unlock_or_record) ... ok
test_unwritable_record_fails_closed (__main__.ProofAccessTests.test_unwritable_record_fails_closed) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.598s

OK
```

The temp fixtures verify: default-denied `open`/`stat` raise `PermissionError`; `unlock-run` reads the temp proof only after logging a record with `human_proof_access: true` and then re-locks; missing reason/operator refuses without log or unlock; a failing command (exit 7) still re-locks and logs; an unwritable log path fails closed; persistent `unlock` logs and `relock` restores the lock.

## 4. Repository Python test suites under the default lock

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
...
======================================================================
FAIL: test_substitution_control_is_a_required_negative_control (test_dependency_closure.SubstitutionControlTests.test_substitution_control_is_a_required_negative_control)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "/mnt/1tb_kingston/Tekmerion/tests/test_dependency_closure.py", line 431, in test_substitution_control_is_a_required_negative_control
    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
AssertionError: 2 != 0 : refusing: baseline record is not admitted: semantics:bytes-unavailable:'.bench/s2n-bignum/arm/proofs/base.ml'; K_proof:unavailable:unavailable-components:semantics=unavailable; K_observation:unavailable:unavailable-inputs:proof_key=unavailable

======================================================================
FAIL: test_default_run_reproduces_the_frozen_manifest (test_select_sealed_targets.DefaultSelectionTest.test_default_run_reproduces_the_frozen_manifest)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "/mnt/1tb_kingston/Tekmerion/tests/test_select_sealed_targets.py", line 91, in test_default_run_reproduces_the_frozen_manifest
    self.assertEqual(sha256(first), FROZEN_SHA256)
AssertionError: '4865ee745191d29d2326f6e0ab467ce407a258d3537eafe7ab1146ff7a760e3e' != '4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605'

----------------------------------------------------------------------
Ran 110 tests in 8.679s

FAILED (failures=2)
```

These two failures are the lock working as intended, not a disabled lock:

- `tests/test_select_sealed_targets.py::DefaultSelectionTest::test_default_run_reproduces_the_frozen_manifest` invokes `tools/select_sealed_targets.py`, which hashes `<arch>/proofs/<base>.ml` when present. Under the default lock the proof hash is unavailable and the manifest digest differs. It now calls the selector through `tools/proof_access.py --log <temp> unlock-run --reason ... --operator test-suite -- ...`, asserts two exposure records in the temporary log (`human_proof_access: true`) and asserts the tree is locked again; the selector itself is unchanged and the lock is never disabled.
- `tests/test_dependency_closure.py::SubstitutionControlTests::test_substitution_control_is_a_required_negative_control` invokes `tools/dependency_closure.py`, which reads the semantics file `.bench/s2n-bignum/arm/proofs/base.ml`; under the lock it correctly refuses with `semantics:bytes-unavailable`. The test now runs the control through the same logged `unlock-run` adapter with a temporary exposure log, asserts one record and relocked status, and then checks the refusal as before.

The temporary logs are deleted with their temporary directories; the committed `research/axis-a/proof-consultations.jsonl` remains empty (0 records). Under the adapter the default selection reproduced the frozen manifest digest `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`.

Full Python suite after the adapter (verbatim tail):

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 110 tests in 8.991s

OK
```

Lock status after the suite:

```text
$ python3 tools/proof_access.py status | grep '"locked"' | head -1
  "locked": true,
```

Other Python tests passed, including the new `test_proof_access.py` and `test_reserve_scope.py` tests:

```text
$ python3 tools/test_research_dashboard.py
...........
----------------------------------------------------------------------
Ran 11 tests in 3.722s

OK
```

`python3 tools/research_dashboard.py --check` also returned:

```text
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

## 5. Decision record addendum and receipt lint

Appended a dated 2026-12-16 addendum to `research/decisions/0002-constructor-development-without-human-proofs.md` (old text preserved) describing the default-deny permission lock, the mandatory automatic JSONL exposure record path, fail-closed behavior, the two adapter-needing tools, and the owner-level/filesystem limits.

Receipt lint output after adding the XCII.684 receipts:

```text
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 6. Resources

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          88          27           0          11          37
Swap:            125         125           0
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  125G  91% /mnt/1tb_kingston
```

No HOL, cargo, or proof build was run; no cap was needed.

## 7. Changed files

- `tools/proof_access.py` (new)
- `tests/test_proof_access.py` (new)
- `tests/test_select_sealed_targets.py` (logged unlock-run adapter for the frozen-manifest test)
- `tests/test_dependency_closure.py` (logged unlock-run adapter for the substitution control)
- `research/axis-a/proof-consultations.jsonl` (new; empty, 0 exposure records)
- `research/decisions/0002-constructor-development-without-human-proofs.md` (appended dated addendum; old text preserved)
- `research/receipts/xcii684-proof-access-lock.md` (new, this file)
- `.bench/proof-access-state.json` (git-ignored lock state manifest created by `lock`)

## 8. Limits

- Enforcement is owner-level filesystem permission (`chmod 000`), not OS mandatory access control. A deliberate `chmod` back, root or another owner, a copy outside the locked roots, or reading the s2n-bignum `.git` object database is not prevented by these modes. The tool makes the normal path default-denied and makes every supported unlock write an exposure record first; a deliberate override is still an override and must be treated as a logged unlock under decision 0002.
- The lock cannot prevent a process running as the same owner from changing permissions directly; it can only make that an explicit, observable action rather than accidental reading.
- `.bench/proof-access-state.json` is git-ignored and lives on the local filesystem; on a fresh checkout `status` without a state manifest and with roots locked reports counts as unknown rather than traversing locked trees.
- `tools/select_sealed_targets.py` and `tools/dependency_closure.py` themselves are unchanged and do not call `unlock-run`; their two tests use the explicit logged `unlock-run` adapter with a temporary exposure log (no committed exposure record, no persistent unlock).
- No human proof content was read, printed, or logged while creating this receipt. The adapter test runs hashed/read the proof files only inside the logged temporary unlock, after the exposure record was appended and before the automatic re-lock; no content was printed or stored.
