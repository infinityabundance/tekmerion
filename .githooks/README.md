# Repository git hooks (T11.77.5)

Install with:

```
tools/install_git_hooks.sh
```

The installer sets `core.hooksPath=.githooks` locally. It prints a note when a
global `core.hooksPath` exists, because the local setting supersedes it for this
repository.

`commit-msg` is the enforcing hook: git passes it the proposed message file, and
it refuses a claim-bearing subject unless the index stages a receipt under
`research/receipts/` that quotes a `CheckedVerdict` record or a kernel-theorem
line. Modern git does not pass the pending message to `pre-commit`; verified on
this host, stdin is empty and `.git/COMMIT_EDITMSG` is either empty (first
commit) or the previous/aborted message. Reading that file in `pre-commit`
refuses the wrong subject, so `pre-commit` checks stdin only when a wrapper
supplies a message and otherwise defers to `commit-msg`.

Refusal is by name: `subject-claim-without-verdict` for a closure word with no
`CheckedVerdict`/kernel-theorem line, `subject-admission-without-strict-admission`
for an admission word with no `sealed: ADMITTED`/`status=admitted` line, and
`subject-verdict-theorem-mismatch` when the qualifying line does not name the
subject's theorem/candidate. The rule is stated verbatim in
`research/receipts/README.md`.
