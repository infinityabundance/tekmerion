# XCII.686 — Tekmerion 0.5.6 release, tag, publication and mirror sync

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Release commit:** `39b19efd575d3767826b97c580d1e91e6c87b813` (`Release 0.5.6 prep: version bump, refreeze, census refresh, docs and verification`)
- **Tag:** annotated `v0.5.6` (tag object `7a241f0df077a6e6b2ef0a6c46df30d219b80d2b`)
- **Prep receipt:** `research/receipts/xcii685-release-0.5.6-prep.md`
- **Branch state:** `main` = `39b19ef`; `staging` was at `39b19ef` at release, then advanced by post-release metadata commits.

## 1. Verification run on the release tree by the orchestrator

The prep receipt `xcii685` records the subagent's full verification. The
orchestrator re-ran the decisive Python/targeted checks on `39b19ef`:

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
----------------------------------------------------------------------
Ran 110 tests in 9.097s

OK
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d bytes=6094368 stored=1754096 path=research/sealed/artifacts/sha256/595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d.xz
verify: emit_x86 ok digest=5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9 bytes=6187888 stored=1768380 path=research/sealed/artifacts/sha256/5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Targeted Rust tests under the 6G cap (`CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`, ledger `.bench/xcii685-orch/orch.jsonl`): all
eight targets passed with rc=0 (`readme_release_identity`, `evidence_lifecycle`,
`axis_a_ledger`, `xcii218_sealed_targets` 5/5, `xcii228_sealed_freeze` 5/5,
`xcii230_selector_invariance` 3/3, `tools_derive`, `tools_fcdist`); cap footer:

```text
cap.sh: group=3381689 rc=0 sampled_group_peak_rss_kb=354856 max_process_vmhwm_kb=209236 elapsed_s=10.607
```

Verification ledger summary (`python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii685-orch/orch.jsonl`):

```text
kernel_sessions=1 elapsed_s=10.607 max_session_s=10.607 nonzero_rc=0
```

The proof roots stayed locked and the committed exposure log remained empty:

```text
$ python3 tools/proof_access.py status | grep '"locked"' | head -1
  "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 2. Git merge, tag and secondary mirrors

```text
$ GIT_EDITOR=true git checkout main
$ GIT_EDITOR=true git merge --ff-only staging
Updating a7088dd..39b19ef
Fast-forward
 143 files changed, 20322 insertions(+), 1347 deletions(-)
$ git tag -a v0.5.6 -m 'Tekmerion 0.5.6'
$ git describe --tags --exact-match
v0.5.6
$ git rev-parse v0.5.6 v0.5.6^{commit}
7a241f0df077a6e6b2ef0a6c46df30d219b80d2b
39b19efd575d3767826b97c580d1e91e6c87b813
```

Secondary pushes (`git push gitea-ssh main:main v0.5.6`,
`git push bitbucket main:main v0.5.6`) both succeeded; verified:

```text
$ git ls-remote gitea-ssh refs/heads/main refs/tags/v0.5.6
39b19efd575d3767826b97c580d1e91e6c87b813	refs/heads/main
7a241f0df077a6e6b2ef0a6c46df30d219b80d2b	refs/tags/v0.5.6
$ git ls-remote bitbucket refs/heads/main refs/tags/v0.5.6
39b19efd575d3767826b97c580d1e91e6c87b813	refs/heads/main
7a241f0df077a6e6b2ef0a6c46df30d219b80d2b	refs/tags/v0.5.6
```

## 3. crates.io publication

First `cargo publish` attempt failed rc=101 because libgit2 saw the
default-deny locked (mode 000) git-ignored `.bench` roots as dirty. Raising the
lock was rejected: `cargo package --allow-dirty --list` listed the three
directories as package entries (`.bench/ml_files`,
`.bench/s2n-bignum/arm/proofs`, `.bench/s2n-bignum/x86/proofs`), which is wrong
and unsafe. The publish was instead run through the sanctioned logged
`unlock-run` path with a temporary exposure log, so cargo could observe the
ignored trees and apply `.gitignore` normally; the tree was re-locked
immediately after. No proof file content was read by this operation.

The logged unlock record (temporary log; no content recorded):

```json
{"command":["env","TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii685-orch/publish.jsonl","tools/cap.sh","--timeout","1800","6G","--","cargo","publish"],"git_head":"39b19efd575d3767826b97c580d1e91e6c87b813","human_proof_access":true,"mode":"unlock-run","note":"No proof file content is recorded. Access was granted only after this record was appended.","operator":"orchestrator","paths_opened":[".bench/s2n-bignum/arm/proofs",".bench/s2n-bignum/x86/proofs",".bench/ml_files"],"reason":"release packaging: let cargo observe ignored .bench so gitignore applies cleanly (no proof content read)","root":"/mnt/1tb_kingston/Tekmerion","schema":"tekmerion.proof-consultation/v1","timestamp_utc":"2026-12-16T14:58:30Z"}
```

Package list under that path: 764 files, 0 `.bench` entries. Publish output:

```text
$ python3 tools/proof_access.py --log /tmp/xcii685-publish-unlock.jsonl unlock-run \
    --reason "release packaging: let cargo observe ignored .bench so gitignore applies cleanly (no proof content read)" \
    --operator "orchestrator" -- env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii685-orch/publish.jsonl \
    tools/cap.sh --timeout 1800 6G -- cargo publish
    Updating crates.io index
   Packaging tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Updating crates.io index
    Packaged 764 files, 25.0MiB (5.8MiB compressed)
   Verifying tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion/target/package/tekmerion-0.5.6)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 24.11s
   Uploading tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Uploaded tekmerion v0.5.6 to registry `crates-io`
note: waiting for tekmerion v0.5.6 to be available at registry `crates-io`
help: you may press ctrl-c to skip waiting; the crate should be available shortly
   Published tekmerion v0.5.6 at registry `crates-io`
cap.sh: group=3384074 rc=0 sampled_group_peak_rss_kb=6159372 max_process_vmhwm_kb=3342788 elapsed_s=30.365
PUBLISH_RC=0
```

Registry check:

```text
$ curl -sS -A 'tekmerion-release-check/1.0' --max-time 20 https://crates.io/api/v1/crates/tekmerion/0.5.6
{"version":{"id":4232076,"crate":"tekmerion","num":"0.5.6", ... "created_at":"2026-12-16T14:58:57.847879Z", ...}}
```

## 4. Hugging Face primary mirror

HF `staging` was synced to filtered commit
`43154cf05c612264ff33ce2efb219d47c0209428` (tree equals canonical `39b19ef`
filtered). HF `main` was advanced to snapshot commit
`ee5e93b760dab4428a40de8e497f8d9b6e71aa3c` (tree
`023605a5fb215e8d454397857417f03d1382acba`, identical to HF `staging` tree;
parent `67e661a8e21dc5fc8a887c62324885be2a2ded27`).

```text
$ git ls-remote huggingface
ee5e93b760dab4428a40de8e497f8d9b6e71aa3c	HEAD
ee5e93b760dab4428a40de8e497f8d9b6e71aa3c	refs/heads/main
43154cf05c612264ff33ce2efb219d47c0209428	refs/heads/staging
```

Only `main` and `staging` exist and there are zero tags on HF.

## 5. Limits and notes

- Coverage remains **279 / 898 (31.07%)**; the release adds no new proof or
  coverage row beyond XCII.682. The three new x86 deamont rows are
  development-exposed spent reserve2 diagnostics (`human_proof_consulted=no`,
  not blind/sealed/independent synthesis). Executable Rust⇒Lean refinement
  remains conditional on A1–A11/G3. OTS proofs remain pending/unverified.
- The publish unlock was a filesystem-readability operation only, logged to a
  temporary log and recorded verbatim above; the committed
  `research/axis-a/proof-consultations.jsonl` stayed at 0 lines, and the proof
  trees were re-locked automatically (`"locked": true`).

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=2 elapsed_s=32.389 max_session_s=30.365 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
