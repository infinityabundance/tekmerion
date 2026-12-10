# Experiment receipts — append-only policy (T11.60.7.2)

A receipt in this directory is a historical record. It is **append-only**: once
written, its recorded commands, outputs, figures and conclusions are not edited
in place. A correction is a new record, linked to the record it corrects.

## The rule

1. **Never rewrite a historical receipt.** If a number, command, verdict or
   interpretation is wrong, leave the original text intact and append a
   correction. The original stays retrievable.
2. **Corrections are appended, not substituted.** A later task adds its own
   section (or its own receipt file) and points at the earlier one. The
   Montgomery discovery receipt (`xcii364-mont-discovery.md`) is the current
   example: its later tasks were *appended* as new sections, not rewritten.
3. **Every new or corrected experiment receipt declares its lineage** with two
   metadata fields:

   ```
   supersedes: []            # receipt ids this record replaces or corrects
   superseded_by: null       # the receipt id that later corrects this one, or null
   ```

   If a receipt supersedes an earlier one, the later receipt lists the earlier
   id in `supersedes`, and the earlier receipt is **not edited**; the
   `superseded_by` back-reference lives in the new record's own index/notes, or
   in this directory's running list, never by rewriting the old file's content.
4. **A claim keeps its receipt.** A reviewer reading a different document does
   not license deleting a receipted claim. Name the document difference, cite
   the receipt, and keep the claim.
5. **Non-experiment receipts** (design notes, literature sweeps, briefs) may be
   edited for clarity, but any measured number in them follows the same rule:
   it is derived from a stored command output or a cited source.

## Subject claims (T11.77.5, hardened by T11.83)

A claim-bearing subject requires a receipt block that names the exact evidence file and its SHA-256; a bare `sealed: ADMITTED`/`status=admitted` banner, a `prove (` block, or a `CheckedVerdict` in an unrelated receipt is not authority.

A closure word (`prove`/`proves`/`proved`/`close`/`closes`/`closed`/`completes`/`completed`) requires a receipt block with `claim_evidence=<path>`, `claim_evidence_sha256=<64 hex>`, `transition=checked` and, when the subject names a theorem or candidate, `target=<theorem or candidate>`. The named evidence file must contain a `CheckedVerdict` record or a kernel-theorem line (`THEOREM hyps=0 ...`); a `let th = prove (...)` block is not closure evidence.

An admission word (`admit`/`admits`/`admitted`/`admission`) requires a receipt block with `admission_record=<path>`, `record_sha256=<64 hex>`, `answer_sha256=<64 hex>`, `object_sha256=<64 hex>`, `transition=admitted` (or `status=admitted`) and `target=<theorem or candidate>`. The named JSON record (for example a `bound-observation/v1` record under `research/axis-a/observations/`) is validated against the block; a bare `sealed: ADMITTED` or `status=admitted` banner never suffices.

When the subject names a theorem or candidate (for example `BIGNUM_MADD_CORRECT` or `madd`), the bound evidence and the block's `target=` must name the same theorem/candidate. A `CheckedVerdict` in a receipt other than the named `claim_evidence` file cannot authorise the claim; with no binding block the claim is refused rather than falling back to any staged verdict.

Refusal names are `subject-claim-without-verdict`,
`subject-claim-evidence-unreadable`, `subject-claim-evidence-digest-mismatch`,
`subject-claim-evidence-without-verdict`, `subject-verdict-theorem-mismatch`,
`subject-admission-without-strict-admission`,
`subject-admission-record-unreadable`,
`subject-admission-record-digest-mismatch`,
`subject-admission-record-identity-mismatch`,
`subject-admission-record-refused`, and
`subject-admission-record-target-mismatch`.

The check is `tools/commit_subject_check.py`. Install the hooks with
`tools/install_git_hooks.sh` (`core.hooksPath=.githooks`). In `--staged` mode the
named evidence is read from the index, and in `--commit` mode from the named
commit, never from the working tree.

## Fields a new experiment receipt should carry

At the top of each new experiment receipt:

```
- Repository: /mnt/1tb_kingston/Tekmerion
- Branch: staging, HEAD <sha> (no commit, no push unless the task says so)
- supersedes: []            # or ["xciiNNN-...", ...]
- superseded_by: null       # or "xciiNNN-..."
```

The `supersedes` / `superseded_by` values are receipt ids (the file stem). An
empty list and `null` mean "this record stands alone".

## Repository-state lines (T11.63.6)

A receipt must not assert that no commit or push was made unless the writer has
checked. The historical "No commit/push" lines are not evidence of the current
state: work described in a receipt is frequently committed after the receipt
was written, and a claim of "no commit" that sits next to an existing commit
misreports the repository.

1. **Check before asserting.** Do not write "No commit or push was made" (or a
   close variant) from memory or from the task brief. Confirm with `git log`
   and `git status` first. If the work is already committed, name the commit.
2. **Generate the repository-state line while writing the receipt.** Do not
   hand-type the state. The line has the form

   ```
   base=<sha> branch=<branch> remote=<sha> worktree=<clean|dirty>
   ```

   `base` is the SHA of `HEAD` at the moment the receipt is written, i.e. the
   **parent of the commit that adds the receipt**: a file cannot contain the
   hash of its own containing commit (T11.65.13). To generate the line, run
   from the repository root *before* committing the receipt:

   ```
   tools/receipt_state.sh
   ```

   Copy its output verbatim into the receipt, then commit. To find the commit
   that contains a receipt, use `git log -- <receipt>` (its parent commit is
   `base`). Never hand-type either hash. `remote` is the branch's upstream
   commit (falling back to `origin/<branch>`, or `none`); `worktree` is `dirty`
   when `git status --porcelain` is non-empty.

   > **T11.65.13 note (appended, not a rewrite).** Receipts written before this
   > change may carry the old form
   > `head=<sha> branch=… remote=… worktree=…`. Those lines are historical
   > records and keep their place. The old `head=` names the checked-out commit
   > at the time the helper ran, which is not necessarily the commit that
   > contains the receipt; use `git log -- <receipt>` for that. New receipts
   > use `base=`, and `tools/receipt_lint.py` refuses a non-fenced `head=` claim
   > as the self-referential form.
3. **Corrections are appended.** When an existing receipt carries a stale
   "No commit/push" line, append a correction that names the commit containing
   the work (or states `not committed at time of writing; current HEAD <sha>`,
   with `<sha>` produced by the helper). Never rewrite the historical line.

## Scope

This policy governs `research/receipts/`. It does not change the append-only
evidence store (`src/episteme/provenance.rs`), which has its own schema-level
supersession rules; the two are complementary.
