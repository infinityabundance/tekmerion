#!/bin/sh
# T11.77.5 — install the repository's git hooks.
#
# Sets core.hooksPath=.githooks locally.  This supersedes any global
# core.hooksPath for this repository; the script prints a note when one exists.
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

if [ ! -d .githooks ]; then
  echo "install_git_hooks: .githooks is missing" >&2
  exit 1
fi

for hook in pre-commit commit-msg; do
  if [ -f ".githooks/$hook" ]; then
    chmod +x ".githooks/$hook"
  fi
done

previous=$(git config --global --get core.hooksPath 2>/dev/null || true)
if [ -n "$previous" ]; then
  echo "note: local core.hooksPath=.githooks overrides global core.hooksPath=$previous for this repository" >&2
fi

git config --local core.hooksPath .githooks
echo "core.hooksPath=$(git config --local --get core.hooksPath)"
