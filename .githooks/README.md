# Repository git hooks (T11.77.5, hardened by T11.83)

Install with:

```
tools/install_git_hooks.sh
```

The installer sets `core.hooksPath=.githooks` locally. It prints a note when a
global `core.hooksPath` exists, because the local setting supersedes it for this
repository.

`commit-msg` is the enforcing hook: git passes it the proposed message file, and
it first refuses any `Co-authored-by:` trailer through the native Rust
`commit_attribution` binary (`src/bin/commit_attribution.rs`), then refuses a
claim-bearing subject unless the index stages a receipt that binds the exact
evidence it names. Both hooks run native binaries through
`tools/run_native.sh`; no Python runtime is required. Modern git does not pass the pending message to
`pre-commit`; verified on this host, stdin is empty and `.git/COMMIT_EDITMSG` is
either empty (first commit) or the previous/aborted message. Reading that file in
`pre-commit` refuses the wrong subject, so `pre-commit` checks stdin only when a
wrapper supplies a message and otherwise defers to `commit-msg`.

A claim-bearing subject requires a receipt block that names the exact evidence file and its SHA-256; a bare `sealed: ADMITTED`/`status=admitted` banner, a `prove (` block, or a `CheckedVerdict` in an unrelated receipt is not authority.

* A closure claim (`prove`/`close`/`closes`/`closed`/`completes`/`completed`)
  needs `claim_evidence=<path>`, `claim_evidence_sha256=<64 hex>`,
  `transition=checked` and, when the subject names a target, `target=<theorem or
  candidate>`. The named file must contain a `CheckedVerdict` record or a
  kernel-theorem line (`THEOREM hyps=0 ...`). A `let th = prove (...)` block is a
  proof attempt, not a closure record.
* An admission claim (`admit`/`admits`/`admitted`/`admission`) needs
  `admission_record=<path>`, `record_sha256=<64 hex>`,
  `answer_sha256=<64 hex>`, `object_sha256=<64 hex>`,
  `transition=admitted` (or `status=admitted`) and `target=`. The named JSON
  record (for example a `bound-observation/v1` record under
  `research/axis-a/observations/`) is validated against the block; a banner
  alone never suffices.

The named evidence is read from the index in `--staged` mode and from the named
commit in `--commit` mode, never from the working tree, so a post-stage or
post-commit edit cannot retroactively satisfy a commit.

Refusal is by name: `subject-claim-without-verdict`,
`subject-claim-evidence-digest-mismatch`,
`subject-claim-evidence-without-verdict`,
`subject-admission-without-strict-admission`,
`subject-admission-record-digest-mismatch`,
`subject-admission-record-identity-mismatch`,
`subject-admission-record-target-mismatch`, and
`subject-verdict-theorem-mismatch`. The full list and the rule are stated
verbatim in `research/receipts/README.md` and in the native
`commit_subject_check` binary (`src/tools/commit_subject_check.rs`, native
replacement for the retired Python prototype recorded in
`research/rust-port-deletions.json`).

The GitHub mirror is rebuilt with the native `commit_attribution mirror-commit`,
which deterministically deletes every `Co-authored-by:` trailer line while
preserving the tree, mirror parent, author, committer and all other message
lines (Decisions 0001 and 0023). Use
`commit_attribution check-refs --all-refs` on the mirror before pushing
to confirm no trailer is reachable.
