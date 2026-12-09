#!/bin/sh
# tools/receipt_state.sh — print the repository state a receipt must record.
#
# Prints exactly one line:
#
#   head=<sha> branch=<branch> remote=<sha> worktree=<clean|dirty>
#
#   head     : the checked-out commit (HEAD)
#   branch   : the current branch, or "detached" when HEAD is not on a branch
#   remote   : the commit of the branch's upstream (falling back to
#              origin/<branch>), or "none" when neither resolves
#   worktree : "clean" when `git status --porcelain` is empty, else "dirty"
#              (untracked files count as dirty; .gitignored trees do not)
#
# Generate the repository-state line with this script *after* any commit, and
# paste its output verbatim into the receipt. Do not hand-type the hashes.
# See research/receipts/README.md, "Repository-state lines".

set -eu

cd "$(git rev-parse --show-toplevel)"

head=$(git rev-parse --verify HEAD 2>/dev/null || echo none)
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

printf 'head=%s branch=%s remote=%s worktree=%s\n' \
  "$head" "$branch" "$remote" "$worktree"
