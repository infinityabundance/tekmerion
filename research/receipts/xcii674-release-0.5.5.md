# XCII.674 — Tekmerion 0.5.5 release, tag and publication

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Release commit:** `a7088dd3ac05bae40f6b8e06f364211a722dab45` (`Release 0.5.5 prep: version bump, refreeze, census refresh, docs and verification`)
- **Tag:** annotated `v0.5.5` (tag object `e4739048159ca8c57b289c7b1b4d21e16d8da9c0`)
- **Prep receipt:** `research/receipts/xcii673-release-0.5.5-prep.md`
- **Branch state:** `main` = `a7088dd`; `staging` advanced only by post-release metadata after this receipt.

## 1. Version, build and freeze

`Cargo.toml` and `Cargo.lock` were bumped to `0.5.5` in XCII.673. `research/sealed/frozen.json` pins:
- `target/release/emit` sha256 `b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc`, 6,062,144 B;
- `target/release/emit_x86` sha256 `f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b`, 6,155,664 B;
- `Cargo.lock` sha256 `0305dce811edff0a7392f16775eaf4664fca141f1b712e3215bd4196c84761ad`, 2,392 B.

Content-addressed artifacts stored and verified (`frozen_artifact.py verify`: `verify=ok artifacts=2`):
`research/sealed/artifacts/sha256/b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc.xz` (1,749,624 B) and
`research/sealed/artifacts/sha256/f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b.xz` (1,762,184 B), both under the 8 MiB limit.

## 2. Verification actually run on the release tree

- Orchestrator full suite under the explicit 6G cap with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`:
  `cargo test --offline --no-fail-fast` -> `TEST_RC=0`, no `FAILED` lines; all targets green (XCII.673 recorded 2,499 passed, 0 failed, 9 ignored across 202 result lines).
- `cargo clippy --offline --all-targets -- -D warnings` -> `CLIPPY_RC=0`.
- `readme_release_identity` 3/3, `axis_a_ledger` 7/7, `evidence_lifecycle` 26/26, `provenance_span` 11/11, `xcii218_sealed_targets` 5/5, `xcii228_sealed_freeze` 5/5; Python suite 94 tests OK; `research_dashboard.py --check` OK; `current_evidence.py --check` OK.
- Resource record: XCII.673 cap decision and `mem_guard --cap 6G` allow outputs are in the prep receipt; the one capped dev build (rustc-LLVM OOM under 6G) is recorded there, not hidden.

## 3. Git, registry and mirror

```
$ GIT_EDITOR=true git checkout main && GIT_EDITOR=true git merge --ff-only staging
Updating 984f491..a7088dd
Fast-forward
... 114 files changed, 50639 insertions(+), 1572 deletions(-)
$ git tag -a v0.5.5 -m 'Tekmerion 0.5.5'
$ git describe --tags --exact-match
v0.5.5
```

Publication (capped 6G, ledger `.bench/xcii673/publish_sessions.jsonl`):

```
$ tools/cap.sh --timeout 1800 6G -- cargo publish
   Packaging tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
   Packaged 759 files, 24.8MiB (5.8MiB compressed)
   Verifying tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
   Compiling tekmerion v0.5.5 (...)
    Finished `dev` profile [unoptimized] target(s) in 16.42s
   Uploading tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
    Uploaded tekmerion v0.5.5 to registry `crates-io`
   Published tekmerion v0.5.5 at registry `crates-io`
cap.sh: group=2941905 rc=0 sampled_group_peak_rss_kb=2480440 max_process_vmhwm_kb=1904900 elapsed_s=22.306
PUBLISH_RC=0
```

(An earlier publish invocation exited rc=101 because untracked `tests/__pycache__` files made the tree dirty; the caches were deleted and the clean-tree publish succeeded. No `--allow-dirty` flag was used.)

Secondary mirrors: `git push gitea-ssh main:main v0.5.5` and `git push bitbucket main:main v0.5.5` both updated `main` `984f491..a7088dd` and created tag `v0.5.5`.

Hugging Face primary mirror:
- HF `staging` at filtered commit `736d26deb65cfab6bbdc60f13ef974a836a3e3d2` (tree equals canonical `a7088dd` filtered).
- HF `main` at snapshot commit `67e661a8e21dc5fc8a887c62324885be2a2ded27` (tree `895af3a53544b21fac1501126f9616e0f4ba1639`, identical to HF `staging` tree).
- `git ls-remote hf` lists exactly `refs/heads/main` and `refs/heads/staging`, zero tags.

## 4. Changed files

Committed in `a7088dd`: `Cargo.toml`, `Cargo.lock`, `README.md`, `CHANGELOG.md`, `research/CLAIMS.md`, `research/DASHBOARD.md`, `research/dashboard.json`, `research/axis-a/current-emission.csv`, the two p384 construction-record evidence hashes and derived `hand-choices.csv`, `research/sealed/frozen.json`, two new artifact `.xz` files, `tests/axis_a_ledger.rs` (stale `122 / 898` containment expectation corrected to `124 / 898`), and `research/receipts/xcii673-release-0.5.5-prep.md`. No historical receipt was edited.

## 5. Limits

Coverage remains **276 / 898 (30.73%)**; no new coverage row or proof claim is made by the release itself. The release includes historical and development-exposed construction records (cmadd templated, p384 consulted/development-exposed); no blind-synthesis, independent-construction or frontier-superiority claim is made. Abstract certificate soundness remains conditional on A1–A11/G3.

<!-- TEKMERION_HARNESS_SESSIONS -->
publish_ledger kernel_sessions=2 elapsed_s=24.349 max_session_s=22.306 nonzero_rc=1
verification_ledger kernel_sessions=8 elapsed_s=52.043 max_session_s=32.484 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
