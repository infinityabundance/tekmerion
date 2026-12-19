# 0023 — GitHub mirror co-author trailer strip and release 0.5.7 publication

- **Status:** Accepted; amends Decision 0001 (`research/decisions/0001-canonical-history-and-mirror-provenance.md`) to admit a deterministic GitHub mirror history rewrite.
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>`
- **Related:** `research/receipts/xcii764-release-0.5.7-publication-and-github-mirror.md`, `research/receipts/xcii763-release-0.5.7-prep.md`, `research/receipts/xcii686-release-0.5.6.md`

## Context

Commit `f07e4c02406913391a29026f09516ff6ad38b82a` ("XCII.140: emit the madd
inner recursion and terminal bridge") carries a `Co-authored-by: Zed
<zed@users.noreply.github.com>` trailer. GitHub attributed that commit to the
GitHub user `zed` in the repository Contributors graph (`1 commit`, 849
additions / 3 deletions). The trailer is historical and the canonical history
is never rewritten under Decision 0001.

## Decision

- Canonical history (local repository, Gitea, Bitbucket) remains unrewritten.
  The trailer is not removed from canonical commits.
- The GitHub mirror is a deterministic rewritten mirror (like the Hugging Face
  mirror in Decision 0001), using a message-only filter that deletes lines
  whose folded prefix is `co-authored-by:` and leaves every tree, parent,
  author, committer and other message line unchanged. The filter is applied
  with `git filter-branch --msg-filter ... --tag-name-filter cat -- --branches
  --tags` in a git-ignored mirror clone; `main`, `staging` and the version and
  freeze tags are force-updated on GitHub to the filtered history.
- GitHub is a secondary rewritten mirror; canonical hashes remain the
  provenance identifiers in receipts and evidence. Head pairs at this
  publication: canonical `4f38bafb6e693ba37189deda8e68b4df5e6c2d59` ↔ GitHub
  `5fae2003c4eb2fd07958de90893e9391345c6a83`; canonical release commit
  `59784ba8e7e601164845decd8aeb565e1e8c2d84` (tag `v0.5.7`) ↔ GitHub
  `2fd6c47b7e3eb10b2e012e41349c463fc438b434` (tag `v0.5.7`).
- Old GitHub tags that still pointed into the pre-filter history (`v0.5.0`,
  `v0.5.1`, `freeze-sealed-population2-v1`, `-v2`, `-xcii534`, `-xcii546`)
  were updated to the corresponding filtered commits so the old co-authored
  commit is not reachable from any GitHub ref.
- Future GitHub updates repeat the same deterministic filter rebuild; they do
  not push canonical hashes to GitHub directly unless this decision is
  revisited.
