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

## Scope

This policy governs `research/receipts/`. It does not change the append-only
evidence store (`src/episteme/provenance.rs`), which has its own schema-level
supersession rules; the two are complementary.
