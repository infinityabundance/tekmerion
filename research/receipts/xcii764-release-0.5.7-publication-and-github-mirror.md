# XCII.764 — Tekmerion 0.5.7 release, crates.io publication, GitHub mirror and fixture tracking

- **Date:** 2026-12-19
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (working tree clean)
- **Base state line** (`sh tools/receipt_state.sh` before adding this receipt):

```text
base=4f38bafb6e693ba37189deda8e68b4df5e6c2d59 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

- **Release commit / tag:** `59784ba8e7e601164845decd8aeb565e1e8c2d84` annotated tag `v0.5.7` (`5614956777b1b36899a01b4823ed661c72e5bbaa`; tag object on GitHub mirror `ec5d9cbe33802a77d5601a4417a4844b017da4f1`, filtered commit `2fd6c47b7e3eb10b2e012e41349c463fc438b434`).
- **Current canonical main / staging:** `4f38bafb6e693ba37189deda8e68b4df5e6c2d59` (post-release derived refresh `4511ab29` plus fixture tracking `4f38bafb`).
- **GitHub mirror main / staging:** `5fae2003c4eb2fd07958de90893e9391345c6a83`; only `infinityabundance` remains in the contributors API (`["infinityabundance",1703]`) and contributors graph.
- **Prep receipt:** `research/receipts/xcii763-release-0.5.7-prep.md` (`receipt_lint: 0 offender(s)`).
- **Related decision:** `research/decisions/0023-github-mirror-coauthor-trailer-strip.md`.

## 1. Documentation and release preparation

`xcii763` records the 0.5.7 prep: version `0.5.6` → `0.5.7` in `Cargo.toml` /
`Cargo.lock`; release binaries rebuilt offline and deterministically refrozen
(`emit` `2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87`,
6,174,872 B; `emit_x86`
`ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014`,
6,321,592 B); content-addressed `.xz` artifacts stored and verified; 279-row
identity-only census refresh (`matches` yes 233 / no 46); `README.md`,
`CHANGELOG.md` (new `## [0.5.7] - 2026-12-19` entry), `SOUNDNESS.md` and
`research/release-checklist.md` updated with the current 0.5.7 state; all
focused/full Rust tests, clippy, Python unittest discovery and tool checks
passed after the fixes noted below.

Final verification on the release tree included:

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
Ran 639 tests in 101.378s
OK
```

(Full capped commands and outputs are in `xcii763-release-0.5.7-prep.md` §6;
the final Python run was `cap.sh` group=267149 rc=0, 101.473 s.)

## 2. Merge, tag, canonical pushes and crates.io publication

```text
$ GIT_EDITOR=true git checkout -q main
$ GIT_EDITOR=true git merge --ff-only staging
Updating 39b19efd..4511ab29
Fast-forward
...
$ git tag -a v0.5.7 -m 'Tekmerion 0.5.7'
$ git rev-parse main staging v0.5.7^{commit}
4511ab298f87aa5b862358a1b7d2d1d54d175877
4511ab298f87aa5b862358a1b7d2d1d54d175877
59784ba8e7e601164845decd8aeb565e1e8c2d84
$ git push gitea-ssh main:main staging:staging v0.5.7
$ git push bitbucket main:main staging:staging v0.5.7
$ git ls-remote gitea-ssh refs/heads/main refs/heads/staging refs/tags/v0.5.7
4511ab298f87aa5b862358a1b7d2d1d54d175877	refs/heads/main
4511ab298f87aa5b862358a1b7d2d1d54d175877	refs/heads/staging
5614956777b1b36899a01b4823ed661c72e5bbaa	refs/tags/v0.5.7
$ git ls-remote bitbucket refs/heads/main refs/heads/staging refs/tags/v0.5.7
4511ab298f87aa5b862358a1b7d2d1d54d175877	refs/heads/main
4511ab298f87aa5b862358a1b7d2d1d54d175877	refs/heads/staging
5614956777b1b36899a01b4823ed661c72e5bbaa	refs/tags/v0.5.7
```

Crates.io publication was run through the sanctioned logged temporary unlock
path (no proof content was read; the committed exposure log stayed at 0):

```text
$ python3 tools/proof_access.py --log /tmp/xcii763-publish-unlock.jsonl unlock-run \
    --reason "release packaging: let cargo observe ignored .bench so gitignore applies cleanly (no proof content read)" \
    --operator "orchestrator" -- env \
    TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii763/publish.jsonl \
    tools/cap.sh --timeout 1800 6G -- cargo publish
   Packaging tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
   Packaged 918 files, 30.0MiB (6.9MiB compressed)
   Verifying tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion/target/package/tekmerion-0.5.7)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 25.09s
   Uploading tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
   Uploaded tekmerion v0.5.7 to registry `crates-io`
   Published tekmerion v0.5.7 at registry `crates-io`
cap.sh: group=329537 rc=0 sampled_group_peak_rss_kb=6934140 max_process_vmhwm_kb=3501392 elapsed_s=30.942
PUBLISH_RC=0
```

Registry check:

```text
$ curl -sS -A 'tekmerion-release-check/1.0' --max-time 20 https://crates.io/api/v1/crates/tekmerion/0.5.7
{"version":{"id":4270219,"crate":"tekmerion","num":"0.5.7",...,"created_at":"2026-12-19T08:18:18.357085Z",...}}
```

## 3. Fixture tracking fix

Crates.io packaging first refused because two ignored test fixture objects
were untracked on clean checkouts (the global `*.o` rule):

```text
error: 2 files in the working directory contain changes that were not yet committed into git:
tests/fixtures/tomont/bignum_tomont_devfam.o
tests/fixtures/tomont/bignum_tomont_devfamx.o
```

Fixed by adding `!tests/fixtures/tomont/*.o` to `.gitignore` and tracking both
files (`4f38bafb6e693ba37189deda8e68b4df5e6c2d59`; 808 B and 936 B, both
< 8 MiB). This was fast-forward merged to canonical `main`.

## 4. GitHub mirror and contributor removal

GitHub attributed `zed` because commit `f07e4c02` contains
`Co-authored-by: Zed <zed@users.noreply.github.com>`. Per decision 0023
(amending 0001 for a rewritten GitHub mirror), a git-ignored mirror clone was
filtered with a message-only filter deleting `Co-authored-by:` lines and pushed
to GitHub `main`, `staging`, `v0.5.7` and the six old tags that still reached
the co-authored commit:

```text
$ cd .bench/github-mirror4.git
$ FILTER_BRANCH_SQUELCH_WARNING=1 git filter-branch -f \
    --msg-filter 'python3 .../msg-filter.py' --tag-name-filter cat -- --branches --tags
$ git push --force github refs/heads/main:refs/heads/main refs/heads/staging:refs/heads/staging
To https://github.com/infinityabundance/tekmerion.git
   77328cff..5fae2003  main -> main
   77328cff..5fae2003  staging -> staging
```

Earlier tag updates on GitHub:

```text
 + f7b0df28...906701e8 freeze-sealed-population2-v1 -> freeze-sealed-population2-v1 (forced update)
 + f59117ff...50349978 freeze-sealed-population2-v2 -> freeze-sealed-population2-v2 (forced update)
 + 88f4d745...d34e95ea freeze-sealed-population2-xcii534 -> freeze-sealed-population2-xcii534 (forced update)
 + 916f340b...bb2d46de freeze-sealed-population2-xcii546 -> freeze-sealed-population2-xcii546 (forced update)
 + 1c4e93bd...17d00f5a v0.5.0 -> v0.5.0 (forced update)
 + c64e3c1b...924a5336 v0.5.1 -> v0.5.1 (forced update)
```

Verification (GitHub contributors API and contributors graph page show only the
owner):

```text
$ gh api repos/infinityabundance/tekmerion/contributors
[["infinityabundance","1703"]]
$ gh api repos/infinityabundance/tekmerion/commits?sha=main&per_page=1
5fae2003c4eb2fd07958de90893e9391345c6a83 T11.118.3: track generic tomont routing fixture objects
$ git ls-remote origin refs/heads/main refs/heads/staging refs/tags/v0.5.7
5fae2003c4eb2fd07958de90893e9391345c6a83 refs/heads/main
5fae2003c4eb2fd07958de90893e9391345c6a83 refs/heads/staging
ec5d9cbe33802a77d5601a4417a4844b017da4f1 refs/tags/v0.5.7
```

## 5. Limits and claims

- Coverage remains **279 / 898 (31.07%)**, 619 unsupported; this release adds
  no new proof, admission or reserve spend. The reserve state, self-containment
  audit (246/279 + 33 pending repair), OTS pending anchors and conditional
  Rust⇒Lean refinement (A1–A11/G3) are unchanged and documented in README,
  SOUNDNESS and `xcii763`.
- The GitHub mirror is a deterministically rewritten mirror; its commit
  hashes differ from canonical local/Gitea/Bitbucket hashes by design and the
  canonical history was not rewritten (decision 0023).
- No human proof file was read; proof access status stayed
  `content_read: false`, `locked: true`, and `research/axis-a/proof-consultations.jsonl`
  is 0 lines.
- No safety certification or production qualification is claimed.
