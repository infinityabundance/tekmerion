# XCII.693 — Hugging Face primary mirror history repair and map refresh

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Canonical base at repair:** `90d21a57f685ae7622fae6bcaf185b2daa54da44`
- **Mirror repaired tail:** canonical `90d21a57…` → HF `8c4108312863ba48d1ddba5a7f50572e7d305b0c`

## 1. Finding

`/tmp/hf_sync_one.sh` applies only the diff of the single commit passed to
it. For multi-commit work batches where the sync was run at the final commit,
three canonical staging commits were not applied to the HF mirror:

- `8f1677bf0c89e16b8b547607c23e54b90b36db28` — T11.111.5 done: shared semantic normaliser and state-transition calculus
- `2714fdfc0c7c484e52ac432970003cc453e4ac77` — T11.109.2 done: widened held-out cmadd operator populations
- `b36c55aabc416caf9cde97bce2a536335fdf409a` — T11.109.2 follow-up: cmadd decoded register frame and fresh-seed sweep

The mirror staging tree was missing the corresponding files
(`state_transition.rs`, `tests/state_transition.rs`,
`research/experiments/xcii691/**`, `research/experiments/xcii692/**`,
`cmadd_frame.rs`, receipts `xcii690`–`xcii692`, and the associated sealed
artifacts) and had three fewer commits than canonical (1513 vs 1516 at the
point of repair; 1517 vs 1517 after the XCII.692 TODO commit).

The canonical tree and the HF mirror's older complete prefix at mirror commit
`96c0687826eb621cfb391d6b38a663d8658dea31` matched filtered canonical
`ebf2cc3e89ba966c3c9005c1fef40b45fed2a3f5` (only the intentional differences:
`.gitattributes`, the excluded historical 14.8 MB `.xz`, and LFS pointers for
`*.gz`/`*.xz`/etc.).

## 2. Repair performed

1. `git reset --hard 96c06878` in `/tmp/hf-rebuild2`.
2. Replayed every canonical commit in `ebf2cc3..90d21a5` in order, using each
   commit's `diff-tree --name-status` against the canonical repository, writing
   the exact canonical file bytes (the mirror's Git LFS clean filters turn
   `*.xz`/`*.gz`/etc. into pointers as before), preserving `.gitattributes`,
   committing with the normalised single author
   `Riaan de Beer <rdebeer.infinityabundance@gmail.com>` and the canonical
   subject. Replayed commits:

   | canonical | mirror | subject |
   | --- | --- | --- |
   | `8f1677b` | `60afa75d` | T11.111.5 done: shared semantic normaliser and state-transition calculus |
   | `ce6376a` | `ba4d7514` | Refresh marginal-cost derived outputs after XCII.690 receipt |
   | `2714fdf` | `1b5d50cd` | T11.109.2 done: widened held-out cmadd operator populations |
   | `150ee71` | `6f9e06c2` | Refresh marginal-cost derived outputs after XCII.691 receipt |
   | `b36c55a` | `ff467b58` | T11.109.2 follow-up: cmadd decoded register frame and fresh-seed sweep |
   | `87dd20c` | `9dc13ab0` | Refresh marginal-cost derived outputs after XCII.692 receipt |
   | `90d21a5` | `8c410831` | TODO: record XCII.692 cmadd register-frame follow-up |

3. Verified commit counts both `1517` and the filtered file list differs only by
   `.gitattributes` (mirror) and the intentionally excluded historical
   `research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz`.
4. Force-updated only HF `refs/heads/staging` with expected old value
   `807cec7e9966693a3f563fef7ed31edf3e36818f`:
   `+ 807cec7e...8c410831 staging -> staging (forced update)`.
   HF `main` remained the published 0.5.6 snapshot `ee5e93b760dab4428a40de8e497f8d9b6e71aa3c`.
5. Regenerated `research/hf-mirror-map.json` through the repository tool:

```text
$ python3 tools/hf_mirror_map.py
hf_mirror_map: wrote research/hf-mirror-map.json pairs=1517 mapped_canonical=90d21a57f685ae7622fae6bcaf185b2daa54da44 mapped_hf=8c4108312863ba48d1ddba5a7f50572e7d305b0c tree_equals=true
$ python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json
hf_mirror_map: OK pairs=1517 mapped_canonical=90d21a57f685ae7622fae6bcaf185b2daa54da44 mapped_hf=8c4108312863ba48d1ddba5a7f50572e7d305b0c tree_equals=true
```

## 3. Limits

- Only the HF mirror was rewritten; canonical local/Gitea/Bitbucket history was
  not rewritten. HF `main` was left at the published 0.5.6 snapshot.
- The map was re-stamped with `.bench/ots-venv/bin/ots stamp research/hf-mirror-map.json`
  (`ots_rc=0`, new 1,120-byte `.ots`); it is **pending/unverified** and this
  receipt makes no blockchain-confirmation claim. The old proof was backed up
  outside the repository only.
- Future syncs must replay each canonical commit individually (or replay a
  commit range) rather than only the final commit's diff.
