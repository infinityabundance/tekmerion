# XCII.620 — x86 `bignum_madd` evidence-admission identity discrepancy (T11.104.12)

**Branch / HEAD:** `staging` at
`9c7a6b078062d5cb3a124b25c128586a1ffe5858` (dispatch HEAD).
**Working tree at dispatch:** clean (`git --no-optional-locks status --short`
printed nothing).
**Commit policy:** No commit, push, branch switch or tag was made. All changes
are left in the working tree for the orchestrator.

## 1. Outcome in one line

The remaining discrepancy in the **audit generator** is eliminated by a
contained change to `tools/current_evidence.py`: the generated audit now names
**both** identities explicitly — the replay-ledger identity stays
`answer_sha256 = 1e78c583…`, and the committed sealed evidence bundle supplies
`certificate_answer_sha256 = ac6c4c0e…` with its manifest source and a
`certificate_matches_answer_sha256` flag — while `current-emission.csv` keeps
`matches = no` and no replay identity, census row, coverage cell or claim cell
is rewritten. The historical committed audit receipts (`xcii329…`, `xcii478…`)
were not edited (existing receipts are read-only for this task); running the
updated generator reproduces both identities in a fresh audit.

## 2. Facts verified from the committed tree (not assumed from receipts)

All values below were recomputed or read from the committed files at HEAD
`9c7a6b0`.

```
$ sha256sum research/evidence/x86.bignum_madd/answer.answer \
  research/evidence/x86.bignum_madd/verdict.txt \
  research/evidence/x86.bignum_madd/MANIFEST.json \
  research/receipts/xcii329-accepted-identity-audit.json \
  research/receipts/xcii478-current-identity-audit.json \
  research/receipts/xcii25-dependency-closed-replay.json \
  research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json \
  research/axis-a/current-emission.csv \
  research/axis-a/current-artifact-supersession.json \
  research/axis-a/evidence-dimensions.csv
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  research/evidence/x86.bignum_madd/answer.answer
5aa2932bc9883bf6f621dd1dc28ef3a47265bac8886098adb30600c7cc13bd44  research/evidence/x86.bignum_madd/verdict.txt
c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3  research/evidence/x86.bignum_madd/MANIFEST.json
5bd7cc0135306f8d1d9a1b0c768ecd4a3964b35e8992c49a551ea1e8bca7776a  research/receipts/xcii329-accepted-identity-audit.json
ecc56e3f8d112ded6e4b617dd56e47de05c2512fb2835195a5938d9a49a1db1a  research/receipts/xcii478-current-identity-audit.json
f10f6514bed865a6779d72c2168336f16b14e1f7e4fe39fd7a6d0e63388d6ad1  research/receipts/xcii25-dependency-closed-replay.json
3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71  research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
93f11a2e3a568a5ce5a9cf3f770b2b178594eea45fedfc6297345dc96c8a6199  research/axis-a/current-emission.csv
51d7f395ec54317a8f61e2c078a4c33aaf6e862e6d57052da4ea8326f446c1c6  research/axis-a/current-artifact-supersession.json
ed4733e68bcbde550102fec03a40934e36832701d766c36e5d0203b10e769f64  research/axis-a/evidence-dimensions.csv

$ wc -c research/evidence/x86.bignum_madd/answer.answer \
        research/evidence/x86.bignum_madd/verdict.txt
169177 research/evidence/x86.bignum_madd/answer.answer
   356 research/evidence/x86.bignum_madd/verdict.txt
169533 total
```

The sealed bundle MANIFEST binds the task to the certificate:

- `research/evidence/x86.bignum_madd/MANIFEST.json`:
  `task = x86.bignum_madd.BIGNUM_MADD_CORRECT`,
  `digests.answer_sha256 = ac6c4c0e…`, `files[answer.answer].sha256 = ac6c4c0e…`.
- `research/evidence/x86.bignum_madd/verdict.txt`:
  `CheckedVerdict … answer_sha256=ac6c4c0e…`.

The two committed audits still record only the replay identity:

```
research/receipts/xcii329-accepted-identity-audit.json
  {"answer_sha256": "1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278",
   "arch": "x86",
   "source": "research/receipts/xcii25-dependency-closed-replay.json",
   "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"}

research/receipts/xcii478-current-identity-audit.json
  {"answer_sha256": "1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278",
   "arch": "x86",
   "source": "research/receipts/xcii25-dependency-closed-replay.json",
   "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"}
```

The replay row and census row are unchanged and honest:

```
research/receipts/xcii25-dependency-closed-replay.json row:
  answer_sha256 = 1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278

research/axis-a/current-emission.csv row:
  emitted_sha256 = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  audit_sha256   = 1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278
  matches        = no
```

The observation and supersession records already join both identities:

```
observation.json:
  certificate.sha256            = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  certificate.audit_answer_sha256 = 1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278
  certificate_supersedes.claim  = E11.60.1-current-artifact
  certificate_supersedes.historical_audit_answer_sha256 = 1e78c583…
  certificate_supersedes.current_emission_sha256        = ac6c4c0e…

current-artifact-supersession.json:
  historical_audit_answer_sha256 = 1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278
  current_emission_sha256        = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  admitted_certificate_sha256    = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
```

The committed dimensions row also already records the supersession:

```
x86.bignum_madd.BIGNUM_MADD_CORRECT
  evidence_key              = 2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65
  evidence_key_reason       = certificate-superseded-by-current-artifact-observation:ac6c4c0e…
  currently_reproducible    = no
  currently_admissible      = yes
  independently_constructed = no
```

Note: the committed `xcii478-current-identity-audit.json` is a historical
artifact (`engine_sha256 ebc4a97a…`, `ledger_sha256 149980ff…`, 256 tasks);
freshly running `current_evidence.py` at HEAD records
`engine_sha256 3452b0ab…`, `ledger_sha256 f10f6514…`, 272 tasks, matching the
current replay/freeze. It still emits `answer_sha256 = 1e78c583…` for x86 madd,
which is the replay-ledger identity by design.

## 3. Resolution implemented (contained tooling change)

Changed only:

- `tools/current_evidence.py`
  - Added `load_evidence_certificates(root=research/evidence)`. It reads only
    committed bundles whose manifest schema is
    `tekmerion.evidence-bundle/1`, requires a non-empty `task`, a 64-hex
    `digests.answer_sha256`, an existing `answer.answer`, and a manifest
    `files[answer.answer].sha256` equal to that digest. It re-hashes
    `answer.answer`; any malformed, tampered or conflicting bundle is refused
    with `ResolveError`. It is independent of the replay ledger and of the
    derived census/table (no circular join).
  - Added optional `certificates` argument to `audit()`. For a task with a
    sealed bundle and without changing `answer_sha256`, the task entry now
    carries:
    - `certificate_answer_sha256`
    - `certificate_source`
    - `certificate_matches_answer_sha256`
  - The top-level `note` explains the companion only; it never substitutes the
    certificate for the replay identity.
  - `--out` prints `certificate_joins N` and, when the identities differ,
    `certificate_identity_split <task> answer_sha256=… certificate_answer_sha256=… source=…`.
    `--check` and `--self-test` behaviour is unchanged.
- `tests/test_current_evidence_certificate_join.py` (new)
  - 5 tests: valid bundle adds both identities without touching
    `answer_sha256`; equal digest sets `certificate_matches_answer_sha256=true`;
    tampered `answer.answer` is refused; mismatched `files[answer.answer]` is
    refused; and the real x86 madd audit names both identities while the census
    row keeps `matches=no` with `emitted_sha256 == certificate_answer_sha256`
    and `audit_sha256 == answer_sha256`.

Not changed: `research/receipts/xcii329-accepted-identity-audit.json`,
`research/receipts/xcii478-current-identity-audit.json`,
`research/receipts/xcii25-dependency-closed-replay.json`,
`research/axis-a/**`, coverage, TODO, README, `src/**`, or any existing
receipt. No full census refresh was run and no coverage/claim cell moved.
`current-emission.csv` therefore still has `matches = no` for x86 madd (honest:
the current emitter emits `ac6c4c0e…`, not the audited replay identity
`1e78c583…`).

## 4. Commands and verbatim outputs

### 4.1 New test on the changed generator

```
$ python3 tests/test_current_evidence_certificate_join.py
test_equal_certificate_is_marked_matching (__main__.CertificateJoinTests.test_equal_certificate_is_marked_matching) ... ok
test_files_entry_must_bind_manifest_digest (__main__.CertificateJoinTests.test_files_entry_must_bind_manifest_digest) ... ok
test_real_x86_madd_audit_names_both_identities_and_census_stays_honest (__main__.CertificateJoinTests.test_real_x86_madd_audit_names_both_identities_and_census_stays_honest) ... ok
test_tampered_answer_is_refused (__main__.CertificateJoinTests.test_tampered_answer_is_refused) ... ok
test_valid_bundle_supplies_certificate_without_touching_replay_identity (__main__.CertificateJoinTests.test_valid_bundle_supplies_certificate_without_touching_replay_identity) ... ok

----------------------------------------------------------------------
Ran 5 tests in 0.005s

OK
RC=0
```

### 4.2 Generator checks

```
$ python3 tools/current_evidence.py --self-test
...
self-test ok loader refuses descriptor with no target manifest
self-test ok: 75 cases
RC=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 272
EVENTS_APPLIED 158
REJECTIONS 0
ACCEPTED_TASKS 272
RESOLVED_IDENTITIES 272
MISSING 0
RC=0

$ python3 tools/current_evidence.py --out .bench/xcii620/audit-joined.json
BASE_ROWS 272
EVENTS_APPLIED 158
REJECTIONS 0
ACCEPTED_TASKS 272
RESOLVED_IDENTITIES 272
MISSING 0
ledger_sha256 f10f6514bed865a6779d72c2168336f16b14e1f7e4fe39fd7a6d0e63388d6ad1
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
certificate_joins 1
certificate_identity_split x86.bignum_madd.BIGNUM_MADD_CORRECT answer_sha256=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 certificate_answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 source=research/evidence/x86.bignum_madd/MANIFEST.json
RC=0
```

The emitted task entry in `.bench/xcii620/audit-joined.json`:

```json
{
 "answer_sha256": "1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278",
 "arch": "x86",
 "certificate_answer_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
 "certificate_matches_answer_sha256": false,
 "certificate_source": "research/evidence/x86.bignum_madd/MANIFEST.json",
 "source": "research/receipts/xcii25-dependency-closed-replay.json",
 "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
}
```

### 4.3 Evidence-dimensions checks and fold acceptance

```
$ python3 tools/evidence_dimensions.py --self-test
...
self-test ok: 93 cases
RC=0

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 272
dimensions_checked 2448
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
RC=0

$ python3 -m unittest tests.test_evidence_source_identity -v
...
----------------------------------------------------------------------
Ran 7 tests in 0.028s

OK
RC=0
```

The join-bearing audit was folded to scratch outputs only; the fold accepts it
and reproduces the x86 row's admitted key:

```
$ python3 tools/evidence_dimensions.py --audit .bench/xcii620/audit-joined.json \
      --bound-observations research/axis-a/observations \
      --out .bench/xcii620/dimensions.csv \
      --evidence-keys-out .bench/xcii620/keys.csv > .bench/xcii620/fold.log 2>&1
RC=0

x86.bignum_madd.BIGNUM_MADD_CORRECT
  evidence_key           = 2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65
  evidence_key_reason    = certificate-superseded-by-current-artifact-observation:ac6c4c0e…
  currently_reproducible = no
  currently_admissible   = yes
  independently_constructed = no
```

### 4.4 Required offline Rust tests (sequential, capped)

Resource record before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          58           0          41          99
Swap:            125          22         102
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

```
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test evidence_lifecycle
...
running 25 tests
...
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.59s

cap.sh: group=1384536 rc=0 sampled_group_peak_rss_kb=132832 max_process_vmhwm_kb=56500
RC=0
```

```
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test axis_a_ledger
...
running 7 tests
...
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1384729 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
RC=0
```

## 5. Honest boundary

- `answer_sha256` in the audit remains the replay-ledger identity
  (`1e78c583…`). It is **not** rewritten to `ac6c4c0e…`, and the XCII.25
  dependency-closure identity is untouched.
- The audit now *names both* identities through a validated join to the
  committed sealed evidence bundle: `answer_sha256` (replay) and
  `certificate_answer_sha256` (sealed certificate), with
  `certificate_matches_answer_sha256 = false` for x86 madd and its manifest
  source. This closes the "the audit names only one of the two identities" gap
  without weakening admission.
- `current-emission.csv` keeps `matches = no`; the admission table still uses
  the explicitly recorded `E11.60.1-current-artifact` supersession path, not a
  coerced match.
- Existing committed audit files were not rewritten (this task's allowed write
  set excludes existing receipts and `research/axis-a/**`). They remain the
  historical pre-change outputs; regenerating with the updated shipped tool
  produces the both-identity entries demonstrated above.
- No full census refresh, no coverage/claim-cell movement, no HOL run, no
  network. The Rust tests were wrapped in `tools/cap.sh 12G` and run one at a
  time.

## 6. Files changed and tree state

Changed / added in the working tree:

- `M tools/current_evidence.py` (`142 insertions, 9 deletions`)
- `?? tests/test_current_evidence_certificate_join.py` (181 lines)
- `?? research/receipts/xcii620-madd-evidence-admission.md` (this receipt)

Scratch under `.bench/xcii620/` (git-ignored):

- `audit-joined.json`
- `dimensions.csv`, `keys.csv`, `fold.log`

```
$ git --no-optional-locks status --short
 M tools/current_evidence.py
?? research/receipts/xcii620-madd-evidence-admission.md
?? tests/test_current_evidence_certificate_join.py
```
