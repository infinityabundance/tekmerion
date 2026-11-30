# Receipt — R3: structural isolation of held-out proof text

- **Date:** 2026-11-30
- **Tool:** `tools/isolate_heldout.sh`
- **Source:** `.bench/s2n-bignum` (pinned); **destination:** `.bench/isolated-s2n` (git-ignored)
- **Markers:** `25519|secp256k1|p256k1|sm2` (the `guard.rs` defaults), case-insensitive.

## Why

R2/R5 disclosed that a pre-evaluation repository grep had exposed held-out digitize lines. A path
guard that refuses to *open* a held-out proof is not enough: an ordinary recursive search still
reaches the text. R3 asks for a development checkout in which the held-out proof text is
**structurally absent**, so exposure is impossible rather than discouraged.

## What the tool does

1. Copies the source tree to a new destination (`cp -a`).
2. Deletes every `*/proofs/*.ml` whose basename matches a held-out marker.
3. Prints the before/after proof-file counts and the number of held-out proof files remaining,
   and exits non-zero if any remain.

Objects, semantics and libraries are kept, so a development checkout still builds training
proofs. Only proof sources are removed.

## Measured run

```
$ tools/cap.sh --timeout 600 12G -- tools/isolate_heldout.sh .bench/s2n-bignum .bench/isolated-s2n
ISOLATE src=.bench/s2n-bignum dst=.bench/isolated-s2n proof_files_before=711 proof_files_after=498 held_out_remaining=0
cap.sh: group=2703016 rc=0 sampled_group_peak_rss_kb=10384 max_process_vmhwm_kb=6004
```

Verification (run in the same session):

```
$ grep -rl "BIGNUM_ADD_P256K1_CORRECT" .bench/s2n-bignum/arm/proofs | wc -l
1
$ grep -rl "BIGNUM_ADD_P256K1_CORRECT" .bench/isolated-s2n/arm/proofs | wc -l
0
$ test -f .bench/s2n-bignum/arm/proofs/bignum_add_p256k1.ml && echo present
present
$ test -f .bench/isolated-s2n/arm/proofs/bignum_add_p256k1.ml && echo present || echo absent
absent
$ test -f .bench/isolated-s2n/arm/proofs/bignum_add_p256.ml && echo present
present
```

The held-out proof file is gone, the token it contained is not findable in the isolated proofs
tree, and the training file `bignum_add_p256.ml` is still present.

## Scope and honest limits

- This isolates **proof text**. A shared file that merely names a held-out theorem (a comment, a
  manifest, an equivalence table) is not held-out proof text and is not removed; if such a
  reference is considered exposure, the marker set or the deletion rule must be widened.
- It does not by itself make R5 a clean claim: R5 still needs R4's coverage (P-384 `add`, P-521
  `sub`, the p25519/p256k1 folds) and a run by a process that has not seen held-out proof text.
- The destination is under `.bench/` and is not committed.

R3 is met by this tool and the verification above.

## Correction — 2026-11-30 (external review P0)

The original tool copied with `cp -a "$SRC" "$DST"`. For an ordinary checkout that copies
`.git` (the pinned source tree's `.git` is 36 MB), so a deleted held-out proof file remained
recoverable with `git show`. Deleting working-tree files is not an isolation boundary when the
history travels with them.

**Fixed.** The tool now copies with `rsync -a --exclude=.git --exclude=.gitmodules
--exclude=.gitattributes` and removes any VCS directory that survives. It also implements the
planted-token control: with `TEKMERION_ISOLATION_TOKEN` set, it searches the whole destination and
fails if the token appears anywhere.

**Verified on the real tree:**

```
$ tools/cap.sh --timeout 600 12G -- tools/isolate_heldout.sh .bench/s2n-bignum .bench/isolated-s2n
ISOLATE src=.bench/s2n-bignum dst=.bench/isolated-s2n proof_files_before=711 proof_files_after=498 held_out_remaining=0
git-in-dst: absent
held-out-token hits: 0
```

**Firing control:** `tests/isolate_heldout_selftest.sh` builds a synthetic tree with a planted
token in (a) a held-out proof and (b) `.git/objects`, runs the tool, asserts `.git` is gone, the
held-out files are gone, the training files remain, and the token is absent; then plants the token
in a surviving file and requires the tool to **fail** with `planted token survived`. The selftest
passes.

**Residual limit, stated:** this isolates a development checkout built from the pinned source. A
evaluator must still be denied network access, prior traces, receipts and any other solved
artefact; the tool cannot enforce that from inside this repository.
