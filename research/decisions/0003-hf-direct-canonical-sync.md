# 0003 — Hugging Face direct canonical-ref sync (retire mirror map/replay)

- **Status:** Accepted (target policy; direct push currently blocked by the historical 14.8 MiB blob — see §Blocker)
- **Date:** 2026-12-17
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record drafted with agent assistance on 2026-12-17; no session identifier or model name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0003-hf-direct-canonical-sync.md`
- **Related decisions:** `research/decisions/0001-canonical-history-and-mirror-provenance.md` (mirror/map clauses superseded prospectively; never-rewrite-canonical retained), `research/decisions/0002-constructor-development-without-human-proofs.md` (unaffected)
- **Related receipts:** `research/receipts/xcii701-hf-direct-lfs-sync.md` (attempt, exact rejection, tooling and blocker), `research/receipts/xcii693-hf-mirror-repair.md` (last mirror repair), `research/receipts/xcii656-provenance-decisions.md` (0001 decisions), `research/receipts/xcii631-hf-sync.md` (historical mirror rebuild)
- **Related artifacts:** `tools/hf_direct_sync.py`, `tests/test_hf_direct_sync.py`, `tools/hf_mirror_map.py`, `research/hf-mirror-map.json`, `research/hf-mirror-map.json.ots`

## Context

Decision 0001 made Hugging Face the primary public publishing surface but
described it as a deterministic rewritten mirror whose hashes differ from
canonical hashes and map back through `research/hf-mirror-map.json`. The
single-commit-diff replay used after that dropped canonical commits and forced
another mirror repair (XCII.693). The reviewer requirement for T11.112.7 is to
fix the cause, not the mirror: configure Git LFS on the canonical side, push
the canonical refs directly so HF hashes equal canonical hashes, and retire the
replay/map so no further hash rewrite is needed.

## Decision — direct canonical refs are the target

1. **Hugging Face `refs/heads/staging` must equal canonical
   `refs/heads/staging` by commit hash.** Canonical history remains the
   unrewritten local/Gitea/Bitbucket graph (0001 Decision 2 unchanged). HF
   remains the primary public publishing surface (0001 publishing priority
   unchanged).
2. **No new mirror replay, hash rewrite or map generation.** The historical
   rewrite/map era is closed. `research/hf-mirror-map.json` and
   `research/hf-mirror-map.json.ots` are retained unedited as the immutable
   audit trail for the rewritten range (the `.ots` proof anchors the original
   map bytes; re-stamping or editing is not claimed). `tools/hf_mirror_map.py`
   is marked historical/superseded; its `--check` remains available only to
   audit the historical map. The active verification is
   `python3 tools/hf_mirror_map.py --verify-direct` or
   `python3 tools/hf_direct_sync.py --check`, which requires HF staging ==
   canonical staging, only `main` and `staging`, and zero tags instead of
   mapping.
3. **Direct sync is gated by a preflight.** `tools/hf_direct_sync.py`
   scans every blob reachable from canonical `staging` and refuses a push if
   any non-LFS blob exceeds Hugging Face's 10 MiB non-LFS limit. A normal
   sync is a fast-forward push of `refs/heads/staging` only; the one-time
   transition from the rewritten mirror requires the explicit
   `--transition-force --expect-old-staging <sha>` lease and never force-pushes
   `main`. Releases handle `main` per AGENTS.md §5.
4. **Canonical-side Git LFS is configured for future large binary formats.**
   `.gitattributes` tracks `*.safetensors`, `*.gguf`, `*.parquet`, `*.arrow`,
   `*.pt`, `*.pth` and `*.onnx` through Git LFS. Existing committed artefacts
   (`*.gz`, `*.xz`, `*.o`, `*.out`, `*.proof`, `*.bin`, `*.ots`, `*.crate`)
   stay raw in canonical history for the reason in the Blocker section; they
   are not converted to pointers.
5. **Conflict with decision 0001 and exact handling.** 0001 Decision 1's
   "HF is a deterministic rewritten mirror mapped back through
   `research/hf-mirror-map.json`" and 0001 Decision 2's allowance for mirror
   rewrites/map regeneration are superseded prospectively by this record.
   0001 Decision 2's prohibition on rewriting canonical history, 0001
   Decision 1's canonical-history definition and publishing priority, and
   0001 Decision 3 (agent-involvement records) remain in force. Historical
   receipts citing the old mirror map remain valid for their time; no
   historical receipt is edited.

## Blocker — direct canonical push rejected by Hugging Face

The direct canonical push was attempted on 2026-12-17 from canonical staging
`74e39b51f375f3feeaddd316274bd2948049eca1` (and from a local-only tip commit
whose binary tip files were converted to LFS pointers). Hugging Face rejected
both pushes in pre-receive with the same message:

```text
remote: Your push was rejected because it contains files larger than 10 MiB.
remote: Please use https://git-lfs.github.com/ to store large files.
remote: See also: https://hf.co/docs/hub/repositories-getting-started#terminal
remote:
remote: Offending files:
remote:   - research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz (ref: refs/heads/staging)
```

The offending object is the historical 14,837,688-byte blob
`6b97e0217eaa7b837ffec3566ef3bf2ae36d224d` for
`research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz` (first
added in canonical commit `0b2694d...`). Converting the current tip to LFS
pointers does not remove the raw blob from earlier commits, and HF rejected
the push with the pointer tip too, proving the check covers the pushed
history, not only the tip tree.

The conflict is explicit: making HF accept canonical hashes would require
either rewriting canonical history to remove/LFS-convert that blob (forbidden
by 0001 Decision 2 and the task brief) or an HF-side exemption/limit change
(not available). A local-only attempt to keep LFS pointers for the existing
binary artefacts at the canonical tip was also rejected by the secondary
mirrors: Gitea returned HTTP 502 for the 14.8 MiB LFS object, and Bitbucket
has no usable LFS endpoint/credentials (HTTP 404 / connection timeout and no
stored credential). Those local-only exploratory commits were dropped; no
canonical ref or secondary mirror was rewritten.

**Current handling:** HF refs were left undamaged at `main`
`ee5e93b760dab4428a40de8e497f8d9b6e71aa3c` and `staging`
`374f0921241d39ea7315315a9ccb3886ea5a1ebd`, zero tags. No replay was run.
Secondary mirrors (Gitea, Bitbucket) carry canonical refs and remain healthy.
The direct-sync tooling and preflight are ready; T11.112.7 remains blocked on
the historical blob decision, not on tooling.

**Minimal next action:** decide whether to change the canonical-history rule
(rewrite canonical history to exclude or LFS-convert the historical blob —
which changes canonical hashes and violates 0001 Decision 2), or obtain an HF
policy/size exemption for that historical blob, or keep HF frozen at its
rewritten staging snapshot. Any of those is a human/policy decision; this
record does not pretend direct sync succeeded.

## Consequences

- Future canonical commits continue to be pushed to Gitea/Bitbucket with
  canonical hashes; HF direct sync is refused by preflight while the 14.8 MiB
  historical blob is reachable.
- `tools/hf_direct_sync.py --check` currently exits non-zero and reports the
  exact hash mismatch (`canonical 74e39b51... != remote 374f0921...`) rather
  than hiding it; `--preflight` reports the blocker path/size/oid.
- The historical map stays byte-identical and its `.ots` anchor remains honest
  for the bytes it stamped; no new map pairs are generated.
- Canonical `.gitattributes` LFS tracking applies only to new large binary
  model/dataset formats, avoiding a dirty worktree and keeping secondary mirror
  pushes working.

## Evidence and receipts

- `research/receipts/xcii701-hf-direct-lfs-sync.md` — verbatim push rejection,
  before/after remote refs, LFS config, Gitea/Bitbucket evidence, tooling and
  tests.
- `tools/hf_direct_sync.py`, `tests/test_hf_direct_sync.py` — preflight,
  direct sync, transition lease and post-push verification.
- `tools/hf_mirror_map.py` — historical map tool plus `--verify-direct`.
- `research/hf-mirror-map.json`, `research/hf-mirror-map.json.ots` — preserved
  historical map and original OpenTimestamps proof (not restamped).
- `research/decisions/0001-canonical-history-and-mirror-provenance.md` —
  amended in part by this record.
