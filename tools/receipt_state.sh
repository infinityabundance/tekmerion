#!/bin/sh
# tools/receipt_state.sh — print the repository state a receipt must record.
#
# Prints exactly one line:
#
#   base=<sha> branch=<branch> remote=<sha> worktree=<clean|dirty>
#
#   base     : HEAD at the moment the receipt is written.  A file cannot contain
#              the hash of the commit that adds it, so this is the *parent* of
#              that commit.  Find the containing commit later with
#              `git log -- <receipt>`; do not hand-type either hash.
#   branch   : the current branch, or "detached" when HEAD is not on a branch
#   remote   : the commit of the branch's upstream (falling back to
#              origin/<branch>), or "none" when neither resolves
#   worktree : "clean" when `git status --porcelain` is empty, else "dirty"
#              (untracked files count as dirty; .gitignored trees do not)
#
# Run this script while writing the receipt, *before* committing the receipt, and
# paste its output verbatim. Do not hand-type the hashes. See
# research/receipts/README.md, "Repository-state lines".

set -eu

cd "$(git rev-parse --show-toplevel)"

base=$(git rev-parse --verify HEAD 2>/dev/null || echo none)
branch=$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo detached)
if [ "$branch" = "HEAD" ]; then
  branch=detached
fi

remote=$(git rev-parse --verify --quiet '@{upstream}' 2>/dev/null || true)
if [ -z "$remote" ]; then
  remote=$(git rev-parse --verify --quiet "refs/remotes/origin/$branch" 2>/dev/null || true)
fi
if [ -z "$remote" ]; then
  remote=none
fi

if [ -n "$(git status --porcelain 2>/dev/null)" ]; then
  worktree=dirty
else
  worktree=clean
fi

printf 'base=%s branch=%s remote=%s worktree=%s\n' \
  "$base" "$branch" "$remote" "$worktree"
