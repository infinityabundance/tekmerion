# XCII.446 — branch cleanup for the 0.5.0 release

**Decision.** Preserve the two stale local WIP branches as annotated archive tags, then delete
the branches. No work is discarded: the tips remain reachable by tag. `staging` and `main` are
the only active branches; `origin` has no other branches.

## Superseded WIP branches

| Branch | Tip | Subject | Commits not in `main` |
|---|---|---|---:|
| `wip/t11.2-live-adjudication` | `fda4bce274b19eb75e8aaee16bd5e20158d56cda` | `WIP T11.2/T11.3: object digest from the consumed ELF, frees gate (incomplete; preserved from a cancelled run)` | 30 |
| `wip/t9.1-arm-sub` | `9464ac894a277dd034d30f7b1374136134252769` | `WIP T9.1: untested arith_sub_close_arm renderer preserved from the working tree (not landed on staging)` | 8 |

Both are explicitly incomplete and were not landed on `staging`. They are archived, not merged:
landing an untested or incomplete WIP branch during a release would violate the fail-closed
policy.

## Commands (recorded)

```sh
git tag -a archive/wip-t11.2-live-adjudication fda4bce274b19eb75e8aaee16bd5e20158d56cda \
  -m "archive: WIP T11.2/T11.3 live adjudication (superseded, not merged)"
git tag -a archive/wip-t9.1-arm-sub 9464ac894a277dd034d30f7b1374136134252769 \
  -m "archive: WIP T9.1 arm sub renderer (superseded, not merged)"
git branch -D wip/t11.2-live-adjudication wip/t9.1-arm-sub
git push origin archive/wip-t11.2-live-adjudication archive/wip-t9.1-arm-sub
```

## What this does and does not assert

- The archive tags preserve the exact WIP tips; they are not claims of correctness.
- Deleting the branches does not change `staging`, `main`, the coverage ledger, or any theorem.
- No remote branch is deleted; only the two local WIP refs are removed.
