# XCII.568 — re-inventory after `pass_close.rs` grew; observation evidence kind

Date: 2026-12-12
Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched)
Scope: reconcile the three `evidence_lifecycle` failures that followed the cmadd
terminal work and the coverage integration.

## What was stale and why

1. `tools/evidence_dimensions.py` pinned `PASS_CLOSE_LINES = 712`, the length of
   `src/tools/arith_derive/pass_close.rs` when the hand-authored inventory was
   last receipted. Work on the cmadd terminal and the exit diagnostics added
   code **below** the hand-authored block, so the file is now 791 lines while the
   block itself is unchanged (`line_start 29`, `line_end 652`, `MADD_PASS_CARRIES`
   present at line 29 and 612).
2. The construction record pinned the same file length (`"lines": 712`).
3. The construction-record schema's evidence-kind enum rejected `observation`,
   which the committed record already uses for its admitted-observation evidence.

## Changes

* `PASS_CLOSE_LINES = 791`; the record's `PASS_CLOSE_TACTIC` entry `"lines": 791`.
* Schema `evidence[].kind` enum gains `"observation"` (the record already used it).
* Test expectations that named 712 move to 791 (`evidence_lifecycle.rs`).
* No change to the hand-authored tactic text; no change to any emitted answer.

## Verification

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The inventory output now reads
`PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 791 lines, keyed on VarArith::Madd, routine-specific)`.

**Boundary:** this is a re-pin of a file-length guard to the current file. The
hand-authored block's range is unchanged, so the routine-specific text counted
is the same; only the file's total length moved. No proof or coverage claim
changes.
