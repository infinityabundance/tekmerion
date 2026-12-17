# XCII.701 — Hugging Face direct canonical-ref/LFS sync attempt and named blocker (T11.112.7)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `74e39b51f375f3feeaddd316274bd2948049eca1` (short `74e39b51`)
- **supersedes:** `[]`
- **superseded_by:** `null`
- **Deliverable:** T11.112.7 — stop the single-commit-diff replay/mirror rewrite, configure Git LFS on the canonical side, push canonical refs directly to Hugging Face, verify hashes/refs/tags, retire the mirror map honestly, and record the transition and blocker.
- **Outcome in one line:** Direct canonical push to HF was attempted and hard-rejected by HF pre-receive because the historical 14.8 MiB non-LFS blob `research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz` is in pushed history; HF refs stayed at `main ee5e93b7…` / `staging 374f0921…` (zero tags), canonical history was not rewritten, no replay was run, and direct-sync tooling/tests, canonical LFS config for future large formats, historical-map retirement notes and decision 0003 are committed.

No proof, kernel or HOL Light work; no human proof read; no heavy cargo run.

## 1. Resource record and limits

Memory before the capped validation runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          46          59           1          17          79
Swap:            125           8         117
```

The Python validation commands ran through `tools/cap.sh --timeout … 6G -- …` with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii701/sessions.jsonl`;
each preflight reported `available_gb=79/78 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0`.
No cap fired and all four capped commands returned rc=0. The HF push attempts ran
under `timeout 900` with `GIT_TERMINAL_PROMPT=0` (pack 113.52 MiB, LFS upload 97 MB);
they were not wrapped in `cap.sh` because git transport was the largest process.
`.bench/xcii701/**` is git-ignored scratch. The proof tree was never opened or
mode-changed; exposure ledger untouched.

## 2. Before state (verbatim)

```text
$ git --no-optional-locks status --short --branch
## staging...origin/staging [ahead 127]
$ git rev-parse staging main
74e39b51f375f3feeaddd316274bd2948049eca1
39b19efd575d3767826b97c580d1e91e6c87b813
$ git ls-remote --heads huggingface
ee5e93b760dab4428a40de8e497f8d9b6e71aa3c	refs/heads/main
374f0921241d39ea7315315a9ccb3886ea5a1ebd	refs/heads/staging
$ git ls-remote --tags huggingface
$ git ls-remote --heads gitea-ssh
39b19efd575d3767826b97c580d1e91e6c87b813	refs/heads/main
74e39b51f375f3feeaddd316274bd2948049eca1	refs/heads/staging
$ git ls-remote --heads bitbucket
39b19efd575d3767826b97c580d1e91e6c87b813	refs/heads/main
74e39b51f375f3feeaddd316274bd2948049eca1	refs/heads/staging
$ git lfs version
git-lfs/3.8.1 (GitHub; linux amd64; go 1.27.3; git a662a6db)
$ git lfs env
Endpoint (huggingface)=https://huggingface.co/riaandebeer/tekmerion.git/info/lfs (auth=basic)
```

HF API before the attempt reported `sha=ee5e93b7…`, `usedStorage=83101299`,
`tags=[]`, branches `main` and `staging`. No `.gitattributes` existed on canonical;
`git lfs ls-files` was empty. Canonical history contains one blob larger than
10 MiB, introduced in `0b2694de055cc8f5aa555b34123c455acb9bb325`:

```text
$ git cat-file -s 6b97e0217eaa7b837ffec3566ef3bf2ae36d224d
14837688
$ git --no-pager log --format='%H %s' --diff-filter=A -- research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz
0b2694de055cc8f5aa555b34123c455acb9bb325 T11.86.4: reconstruct the sealed capture observation
```

## 3. Direct canonical push attempts and exact rejection (verbatim)

A canonical-side `.gitattributes` matching the mirror patterns was committed
locally (`8d8a570`, subject `T11.112.7: track large binary artifacts with Git LFS
on canonical`) and the canonical `staging` ref was pushed directly to HF using a
leased force on `staging` only (never `main`). The push was rejected:

```text
$ GIT_TERMINAL_PROMPT=0 timeout 900 git push --force-with-lease=refs/heads/staging:374f0921241d39ea7315315a9ccb3886ea5a1ebd huggingface staging:refs/heads/staging
Enumerating objects: 20987, done.
Counting objects: 100% (20987/20987), done.
Delta compression using up to 16 threads
Compressing objects: 100% (9850/9850), done.
Writing objects: 100% (20987/20987), 113.52 MiB | 1.25 MiB/s, done.
Total 20987 (delta 15264), reused 15111 (delta 11007), pack-reused 0 (from 0)
remote: Resolving deltas: 100% (15264/15264), done.
remote: -------------------------------------------------------------------------
remote: Your push was rejected because it contains files larger than 10 MiB.
remote: Please use https://git-lfs.github.com/ to store large files.
remote: See also: https://hf.co/docs/hub/repositories-getting-started#terminal
remote:
remote: Offending files:
remote:   - research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz (ref: refs/heads/staging)
remote: -------------------------------------------------------------------------
To https://huggingface.co/riaandebeer/tekmerion
 ! [remote rejected] staging -> staging (pre-receive hook declined)
error: failed to push some refs to 'https://huggingface.co/riaandebeer/tekmerion'
push_rc=1
$ git ls-remote --heads huggingface
ee5e93b760dab4428a40de8e497f8d9b6e71aa3c	refs/heads/main
374f0921241d39ea7315315a9ccb3886ea5a1ebd	refs/heads/staging
$ git ls-remote --tags huggingface
```

To distinguish a tip-vs-history check, the current canonical tip's 580 tracked
binary artefacts were then converted to LFS pointer blobs in a local-only commit
(`b77c394`, subject `T11.112.7: store canonical binary artifacts as Git LFS
pointers`; `git add --renormalize .`, 97 MB in `.git/lfs/objects`) and pushed with
the same leased force. HF accepted and stored the 579 LFS objects but rejected the
push for the same historical blob:

```text
$ GIT_TERMINAL_PROMPT=0 timeout 900 git push --force-with-lease=refs/heads/staging:374f0921241d39ea7315315a9ccb3886ea5a1ebd huggingface staging:refs/heads/staging
Uploading LFS objects: 100% (579/579), 97 MB | 1.8 MB/s, done.
Enumerating objects: 21883, done.
Counting objects: 100% (21883/21883), done.
Delta compression using up to 16 threads
Compressing objects: 100% (10744/10744), done.
Writing objects: 100% (21883/21883), 114.33 MiB | 1.93 MiB/s, done.
Total 21883 (delta 15518), reused 14893 (delta 11007), pack-reused 0 (from 0)
remote: Resolving deltas: 100% (15518/15518), done.
remote: -------------------------------------------------------------------------
remote: Your push was rejected because it contains files larger than 10 MiB.
remote: Please use https://git-lfs.github.com/ to store large files.
remote: See also: https://hf.co/docs/hub/repositories-getting-started#terminal
remote:
remote: Offending files:
remote:   - research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz (ref: refs/heads/staging)
remote: -------------------------------------------------------------------------
To https://huggingface.co/riaandebeer/tekmerion
 ! [remote rejected] staging -> staging (pre-receive hook declined)
error: failed to push some refs to 'https://huggingface.co/riaandebeer/tekmerion'
push_rc=1
$ git ls-remote --heads huggingface
ee5e93b760dab4428a40de8e497f8d9b6e71aa3c	refs/heads/main
374f0921241d39ea7315315a9ccb3886ea5a1ebd	refs/heads/staging
$ git ls-remote --tags huggingface
```

The rejection therefore covers the pushed history, not just the tip tree:
converting tip files to LFS pointers does not remove the raw 14.8 MiB blob from
earlier commits (`0b2694de…` through the pre-conversion tip). Making HF accept
canonical hashes would require rewriting canonical history (forbidden by decision
0001 Decision 2 and the task brief) or an HF-side exemption/limit change (not
available). No HF ref moved; both refs and zero tags are unchanged.

## 4. Canonical-side pointer attempt vs secondary mirrors (verbatim)

The local-only pointer tip (`b77c394`) was also tested against the secondary
mirrors, which preserve canonical hashes. Gitea rejected the 14.8 MiB LFS object
with HTTP 502; Bitbucket has no usable LFS endpoint/credentials:

```text
$ GIT_TERMINAL_PROMPT=0 timeout 900 git push gitea-ssh staging:staging
Locking support detected on remote "gitea-ssh". Consider enabling it with:
  $ git config lfs.https://gitea.com/riaandebeer/tekmerion.git/info/lfs.locksverify true
Fatal error: Server error https://gitea.com/riaandebeer/tekmerion.git/info/lfs/objects/43c669246f8b0ed8ca3c1c60144115dfd8c62099786f5f0a9c006c2bc2b28955/14837688 from HTTP 502
Uploading LFS objects: 100% (578/579), 82 MB | 209 KB/s, done.
error: failed to push some refs to 'ssh://gitea.com/riaandebeer/tekmerion.git'
gitea_push_rc=1
$ curl -sS -m 20 -o /tmp/bb_lfs.txt -w 'sshhost_http=%{http_code}\n' https://ssh.bitbucket.org/riaandebeer/tekmerion.git/info/lfs/locks/verify
curl: (28) Connection timed out after 20001 milliseconds
sshhost_http=000
$ curl -sS -m 20 -o /tmp/bb_lfs2.txt -w 'bbhost_http=%{http_code}\n' https://bitbucket.org/riaandebeer/tekmerion.git/info/lfs/locks/verify
bbhost_http=404
$ GIT_TERMINAL_PROMPT=0 timeout 60 git lfs locks --remote bitbucket
Error while retrieving locks: Repository or object not found: https://bitbucket.org/%7B%7D/%7Bdd9d159b-391c-4b1e-8515-fa9c80c158aa%7D/info/lfs/locks?refspec=refs%2Fheads%2Fstaging
Check that it exists and that you have proper access to it
```

Both `gitea-ssh` and `bitbucket` staging refs stayed at
`74e39b51f375f3feeaddd316274bd2948049eca1` (verified with
`git ls-remote --heads gitea-ssh` / `bitbucket` above). The two local-only
exploratory commits (`8d8a570`, `b77c394`) were therefore dropped by
`git reset --hard 74e39b51f375f3feeaddd316274bd2948049eca1`; they were never
pushed to any remote, and no published canonical history or ref was rewritten.
Canonical commit `74e39b51…` remains the base; the final `.gitattributes`
tracks only future large model/dataset formats (`*.safetensors`, `*.gguf`,
`*.parquet`, `*.arrow`, `*.pt`, `*.pth`, `*.onnx`) so existing raw artefacts are
not converted and secondary mirror pushes stay clean.

## 5. Tooling, tests, decision and historical map

New `tools/hf_direct_sync.py` implements:

- `--preflight` (and `sync` preflight): scan every blob reachable from canonical
  `staging` with `git rev-list --objects` + `git cat-file --batch-check` and
  refuse if a non-LFS blob exceeds HF's 10 MiB limit;
- `sync`: fast-forward direct push of `refs/heads/staging` only; the one-time
  transition from a rewritten mirror requires explicit
  `--transition-force --expect-old-staging <sha>` (leased force); `main` is never
  pushed by the tool;
- `--check`: deterministic remote verification (remote staging equals canonical
  staging, only `main` and `staging` heads, zero tags), using fixtures in tests.

Current real preflight and direct check outputs (honest failures):

```text
$ python3 tools/hf_direct_sync.py --preflight
hf_direct_sync: preflight BLOCKED staging=74e39b51f375f3feeaddd316274bd2948049eca1 limit_bytes=10485760 oversized_non_lfs=1 largest=research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz size=14837688 oid=6b97e0217eaa7b837ffec3566ef3bf2ae36d224d
hf_direct_sync: blocker path=research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz size=14837688 oid=6b97e0217eaa7b837ffec3566ef3bf2ae36d224d
preflight_rc=2
$ python3 tools/hf_direct_sync.py --check --remote huggingface
hf_direct_sync: verify FAIL canonical_staging=74e39b51f375f3feeaddd316274bd2948049eca1 remote_staging=374f0921241d39ea7315315a9ccb3886ea5a1ebd remote_main=ee5e93b760dab4428a40de8e497f8d9b6e71aa3c errors=staging hash mismatch: canonical 74e39b51f375f3feeaddd316274bd2948049eca1 != remote 374f0921241d39ea7315315a9ccb3886ea5a1ebd
check_rc=1
```

`tools/hf_mirror_map.py` is marked historical/superseded (docstring and output
suffix `historical=true superseded_by=research/decisions/0003-hf-direct-canonical-sync.md`);
its `--check` still audits the original 1,517-pair map, and new `--verify-direct`
performs the active equality/refs/tags check instead of mapping. The committed
`research/hf-mirror-map.json` and `.ots` were left byte-identical (the `.ots`
anchors the original map bytes; no restamp is claimed):

```text
$ python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json
hf_mirror_map: OK pairs=1517 mapped_canonical=90d21a57f685ae7622fae6bcaf185b2daa54da44 mapped_hf=8c4108312863ba48d1ddba5a7f50572e7d305b0c tree_equals=true historical=true superseded_by=research/decisions/0003-hf-direct-canonical-sync.md
$ python3 tools/hf_mirror_map.py --verify-direct --remote huggingface
hf_mirror_map: direct-check FAIL canonical_staging=74e39b51f375f3feeaddd316274bd2948049eca1 remote_staging=374f0921241d39ea7315315a9ccb3886ea5a1ebd errors=staging hash mismatch: canonical 74e39b51f375f3feeaddd316274bd2948049eca1 != remote 374f0921241d39ea7315315a9ccb3886ea5a1ebd
map_verify_rc=1
```

Decision `research/decisions/0003-hf-direct-canonical-sync.md` records the
transition from the rewritten mirror/map to direct canonical refs, supersedes
decision 0001's mirror/map clauses prospectively, retains 0001's never-rewrite-
canonical rule and publishing priority, and records the historical-blob blocker
and exact handling. Decision 0001's status line was amended in part by 0003.

## 6. Tests and validation (verbatim; capped under 6G with ledger)

```text
$ tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
Ran 132 tests in 16.163s

OK
cap.sh: group=309243 rc=0 sampled_group_peak_rss_kb=209240 max_process_vmhwm_kb=234788 elapsed_s=16.221
$ tools/cap.sh --timeout 300 6G -- python3 tools/test_hf_mirror_map.py
.......
----------------------------------------------------------------------
Ran 7 tests in 0.622s

OK
cap.sh: group=315553 rc=0 sampled_group_peak_rss_kb=87128 max_process_vmhwm_kb=39452 elapsed_s=0.662
$ tools/cap.sh --timeout 300 6G -- python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
cap.sh: group=316516 rc=0 sampled_group_peak_rss_kb=21360 max_process_vmhwm_kb=21360 elapsed_s=0.625
$ tools/cap.sh --timeout 300 6G -- python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
cap.sh: group=316579 rc=0 sampled_group_peak_rss_kb=25296 max_process_vmhwm_kb=33072 elapsed_s=0.251
$ python3 tests/test_hf_direct_sync.py
..........
----------------------------------------------------------------------
Ran 10 tests in 0.178s

OK
```

`tools/research_dashboard.py` regenerated `research/DASHBOARD.md` and
`research/dashboard.json` for the TODO checkbox change (`CLAIMS.md` metrics block
unchanged). After the receipt commit, `python3 tools/marginal_cost.py` is rerun
and its derived outputs are committed separately, as for prior receipts.

## 7. Changed and new files

New:
- `.gitattributes` (future large-binary-format LFS tracking plus blocker note)
- `tools/hf_direct_sync.py`
- `tests/test_hf_direct_sync.py`
- `research/decisions/0003-hf-direct-canonical-sync.md`
- `research/receipts/xcii701-hf-direct-lfs-sync.md` (this receipt)

Modified:
- `TODO.md` (T11.112.7 checkbox and done/blocked note only)
- `research/decisions/0001-canonical-history-and-mirror-provenance.md` (status amended in part by 0003)
- `tools/hf_mirror_map.py` (historical status/output + `--verify-direct`)
- `research/DASHBOARD.md`, `research/dashboard.json` (regenerated derived outputs for the TODO change)

Follow-up derived refresh (separate commit): `research/axis-a/marginal-cost.json`,
`research/axis-a/marginal-cost.md`.

Not modified: `research/hf-mirror-map.json` and `.ots` (preserved historical
bytes), source code, proof files, ledger/coverage data, frozen engine artefacts,
other TODO items, `README.md`, `CHANGELOG.md`, `Cargo.toml`.

Limits: LFS upload to Gitea/Bitbucket was not made to work for existing binary
artefacts; HF's 10 MiB historical-blob rejection is recorded exactly and blocks
direct canonical refs until a policy decision; binary-file handling below 10 MiB
was not separately tested because the size check rejects first. The HF LFS store
may retain unreferenced objects uploaded during the rejected attempts (97 MB);
HF refs are unchanged.

## 8. Repository state

```text
$ tools/receipt_state.sh
base=74e39b51f375f3feeaddd316274bd2948049eca1 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

No successful ref update, commit, tag, branch switch or publish was performed
while writing; the HF push attempts were rejected and left HF refs unchanged.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=4 elapsed_s=17.759 max_session_s=16.221 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
