# XCII.631 — Hugging Face mirror sync and branch cleanup (T11.105.7)

Task **T11.105.7 (P1)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, HEAD `cba7c5c448fe975b98c717aeb40ea3595bdae29c` at dispatch, working
tree clean (`git --no-optional-locks status --short --branch` printed only the
branch line). User instruction: pause, push WIP to Hugging Face primarily
(Gitea and Bitbucket secondary), and clean up branches so only `main` and
`staging` remain; then continue. No subagent was spawned for this task; this is
orchestrator git/publishing work. No code, tests, coverage, census or evidence
record was changed.

## 0. Resource record

`free -g` before the work:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          39          65           0          20          85
```

`df -h /mnt/1tb_kingston /tmp`:

```text
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   69G  95% /mnt/1tb_kingston
tmpfs            63G  292M   63G   1% /tmp
```

The mirror rebuild ran in `/tmp/hf-rebuild2`; network use was Hugging Face
HTTPS only (git push / API verification), using the configured git credential
helper. No token was printed or written to any file.

## 1. Branch cleanup

Before cleanup the remote heads were:

```text
== HF ==
bf333ba0149ea95ac91c8e1082417c0f53e23a7e	refs/heads/main
2dd642be29f650e3a03c04ba9dceeec07cadf358	refs/heads/staging
== gitea-ssh ==
1b0848654eb27c81a599c97a89607f9729bf22a2	refs/heads/main
cba7c5c448fe975b98c717aeb40ea3595bdae29c	refs/heads/staging
== bitbucket ==
6d9e480330e32e0311fcb7d6502ef92dc7fa7679	refs/heads/bitbucket-initial-gitignore
1b0848654eb27c81a599c97a89607f9729bf22a2	refs/heads/main
cba7c5c448fe975b98c717aeb40ea3595bdae29c	refs/heads/staging
```

The single extra branch was deleted on Bitbucket and pruned:

```text
$ git push bitbucket --delete bitbucket-initial-gitignore
To ssh://ssh.bitbucket.org/riaandebeer/tekmerion.git
 - [deleted]         bitbucket-initial-gitignore
```

Local branches are only `main` and `staging`. After the HF sync the live
remote heads are exactly two per remote:

```text
== huggingface ==
ba22759286c795445b5b205500a878b197d3a639	refs/heads/main
cc152860ecb8085971eeea7e9476a004d3a3af35	refs/heads/staging
== gitea-ssh ==
1b0848654eb27c81a599c97a89607f9729bf22a2	refs/heads/main
cba7c5c448fe975b98c717aeb40ea3595bdae29c	refs/heads/staging
== bitbucket ==
1b0848654eb27c81a599c97a89607f9729bf22a2	refs/heads/main
cba7c5c448fe975b98c717aeb40ea3595bdae29c	refs/heads/staging
```

Local `git --no-pager branch -a` after cleanup:

```text
  main
* staging
  remotes/bitbucket/main
  remotes/bitbucket/staging
  remotes/gitea-ssh/main
  remotes/gitea-ssh/staging
  remotes/gitea/main
  remotes/origin/HEAD -> origin/main
  remotes/origin/main
  remotes/origin/staging
```

(The `origin` remote is the suspended GitHub remote; its two remote-tracking
refs are the same branch names, no extra branches exist.)

## 2. Hugging Face mirror rebuild and push

The existing HF mirror is a rewritten-history mirror (excluded
`research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz`, LFS
pointers for binary artefacts, identity normalised). The mirror was rebuilt
from local `staging` (`cba7c5c…`, 1443 commits) in `/tmp/hf-rebuild2` with the
same filters:

1. `git clone --no-local /mnt/1tb_kingston/Tekmerion /tmp/hf-rebuild2`
   (`main` created from `origin/main`, 31 tags present);
2. `git filter-branch --index-filter "git rm --cached --ignore-unmatch
   'research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz'"
   --tag-name-filter cat -- --branches --tags`;
3. `git lfs migrate import --include='*.gz,*.o,*.ots,*.bin,*.out,*.proof,*.xz'
   --everything` then `--include='*.crate' --everything`;
4. identity/msg rewrite (`Riaan de Beer
   <rdebeer.infinityabundance@gmail.com>`, strip `Co-authored-by:`), tags
   rewritten.

Deterministic prefix check: the rebuilt commit corresponding to local
`5816298` was **exactly** `2dd642be29f650e3a03c04ba9dceeec07cadf358`, the
pre-existing HF `staging` tip, and the rebuilt release main was
`912b0ff61da3353517f4197f0d043751890024c7`, the parent of the pre-existing HF
`main` card commit `bf333ba` (verified via shallow fetch:
`parent 912b0ff61da3353517f4197f0d043751890024c7`). The current rebuilt
staging is `cc152860ecb8085971eeea7e9476a004d3a3af35`.

Push HF `staging` (fast-forward, 15 commits since the old mirror):

```text
$ git push hf staging:refs/heads/staging
To https://huggingface.co/riaandebeer/tekmerion
   2dd642be..cc152860  staging -> staging
```

HF `main` update: the existing HF main card commit `bf333ba` was fetched
(shallow) and its commit object written into the rebuilt repository; a new
commit was created with parent `bf333ba` and tree equal to the current staging
tree (`cc152860^{tree}`), then pushed fast-forward:

```text
NEW=ba22759286c795445b5b205500a878b197d3a639
$ git push hf ba22759286c795445b5b205500a878b197d3a639:refs/heads/main
To https://huggingface.co/riaandebeer/tekmerion
   bf333ba0..ba227592  ba22759286c795445b5b205500a878b197d3a639 -> main
```

Result: HF has only the two branches `main` (`ba227592…`) and `staging`
(`cc152860…`); the public main tree now contains the full current staging tree
(including `research/DASHBOARD.md`, the updated `CHANGELOG.md`,
`research/CLAIMS.md`, the T11.105 work and prior staging work). Verification:

```text
API sha=ba22759286c795445b5b205500a878b197d3a639 private=False
lastModified=2026-12-15T03:36:27.000Z
main DASHBOARD head: b'# Tekmerion research dashboard (generated)'
staging DASHBOARD head: b'# Tekmerion research dashboard (generated)'
```

No history was force-deleted: HF `staging` fast-forwarded from `2dd642be` to
`cc152860`, and HF `main` fast-forwarded from `bf333ba` to `ba227592`.

## 2a. Follow-up correction (HF primary; tags removed; single author)

The user clarified that the branch cleanup referred to Hugging Face and that
Hugging Face is the primary push target (Gitea/Bitbucket secondary). A
verification of HF showed `refs/heads` already had only `main` and `staging`,
but 31 non-branch tags were present, including archived-branch tags
(`archive/wip-*`). All HF tags were deleted so the mirror has exactly two refs:

```text
$ git ls-remote hf
3f69d5c3f6f008cd9a91a5879f656cfc45f796ea	HEAD
3f69d5c3f6f008cd9a91a5879f656cfc45f796ea	refs/heads/main
94be21b70d77b299d84e4b2a1e8385720d7a8011	refs/heads/staging
```

The latest local commit (`718cdc2`, receipt + TODO) was synced: HF `staging`
fast-forwarded `cc152860..94be21b7` and HF `main` carries the current staging
tree (`3f69d5c3`).

Author correction: the first two HF `main` snapshot commits had inherited the
machine-global `infinityabundance` identity because `git commit-tree` was run in
the temporary mirror without an identity override. Those two commits were
dropped by rebuilding HF `main` from `bf333ba` with the single author/committer
identity `Riaan de Beer <rdebeer.infinityabundance@gmail.com>` (which HF maps to
user `riaandebeer`), and force-updating `main` to `3f69d5c3`. Recent commits on
both HF branches now report author `riaandebeer` (API check: `main recent
authors: {'riaandebeer'}`, `staging recent authors: {'riaandebeer'}`); all
commits reachable in the rebuilt mirror carry that single identity. Local
git tags are unchanged; only the HF mirror's non-branch refs were removed.

## 3. Files changed

This receipt only (plus TODO marking T11.105.7 done in the orchestrator
commit). No other tracked file was changed; the rebuilt mirror and temporary
files are under `/tmp`, not in the repository.

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii631-hf-sync.md
```
