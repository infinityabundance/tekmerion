# XCII.370 — T11.64.5a: a recorded freeze for the Go `addMulVVW1024` r2 experiment

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `8b6ffa59edebac5c54034fa494dcd911be09b2fd`). The re-freeze is
  committed as XCII.370 (this receipt is part of that commit).
- **Task:** T11.64.5a. Supersede the stale sealed-engine freeze so the r2 experiment can run
  against release bytes that actually contain `src/tools/arith_derive/range_engine.rs`.
- **Decision:** mint a **new authenticated freeze at the current tree**, archive the
  superseded descriptor, then run the frozen release engine. The new freeze is a recorded
  decision, not a silent re-freeze. Old sealed results stay bound to the archived descriptor.
- **Result in one line:** `research/sealed/frozen.json` now pins the release binaries built
  at this HEAD (`emit` `87daeb60…`, `emit_x86` `51de3fcd…`);
  `tools/evidence_dimensions.py --verify-authenticity … --require-inventory-policy` prints
  `frozen_authenticity yes=21 no=0 unknown=0 overall=yes`; the superseded descriptor is
  preserved byte-for-byte as `research/sealed/frozen-superseded-8b6ffa5.json`.

## 1. Why the previous freeze cannot cover r2

The decisive fact is that the frozen commit predates the module the r2 statement needs:

```console
$ git cat-file -e a93f5f6:src/tools/arith_derive/range_engine.rs
fatal: path 'src/tools/arith_derive/range_engine.rs' exists on disk, but not in 'a93f5f6'
RC=128

$ git --no-pager log -1 --format='%H %ci %s' a93f5f6
a93f5f62c4afc279f9597f5d76b7cb0daf24002b 2026-12-08 02:01:31 +0000 XCII.350-351: complete the freeze dependency set and separate constructor/checker/admission

$ git --no-pager merge-base --is-ancestor a93f5f6 HEAD
ancestor_rc=0

$ git --no-pager diff --stat a93f5f6 HEAD -- src/ | tail -1
 23 files changed, 20504 insertions(+), 617 deletions(-)
```

`a93f5f6` is an ancestor of this HEAD, and `range_engine.rs` is absent at that commit. The
bytes pinned by the old descriptor therefore cannot emit the r2 candidate at all; the
authenticity failure (`target/release/emit` recorded `203227c2…`, actual `ec6fcc7b…`) was
the symptom, not the root cause. XCII.369 recorded that blocker:
`research/receipts/xcii369-go-proof-attempt.md`.

## 2. Producer identification

The descriptor names its own producer and schema:

```console
$ python3 -c "import json;d=json.load(open('research/sealed/frozen-superseded-8b6ffa5.json'));print(d['generated_by']);print(d['schema'])"
tools/freeze_sealed_engine.py
sealed-engine-freeze/v1
```

`tools/freeze_sealed_engine.py` is therefore the producer used here, with the same inventory
policy (`relative-to-recorded-inventory`) enforced by
`tools/evidence_dimensions.py --verify-authenticity`. The JSON was not hand-edited.

`target/release/freeze` is a **different** freeze tool: it owns schema
`tekmerion-freeze-closure/1` (`src/tools/freeze.rs`, e.g.
`research/receipts/freeze-closure-v6.json`), not `sealed-engine-freeze/v1`. Its verdict on
this descriptor is a schema refusal, reported verbatim for completeness:

```console
$ target/release/freeze verify --manifest research/sealed/frozen.json --runtime
REFUSED: freeze manifest has unknown key "cargo_lock"
RC=2
```

That is not a failure of the re-freeze: `freeze verify` is simply not the consumer of this
file. The consumer named in the task is `tools/evidence_dimensions.py`, and it passes (§5).

## 3. Resource preconditions

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          24          61           0          38         100
Swap:            125          38          86
```

Available memory 100 GB (well above 3 × the 8 GB build cap). `df -h /mnt/1tb_kingston`
reported 115 GB available (above the 3 GB floor).

## 4. Capped release build at HEAD

```console
$ tools/cap.sh 8G -- cargo build --release --offline
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 17.93s
cap.sh: group=1964977 rc=0 sampled_group_peak_rss_kb=2418316 max_process_vmhwm_kb=2161968
```

`rc=0`; the cap did not fire (sampled group peak ≈ 2.42 GB, under 8 G). Both pinned binaries
are newer than the newest source file:

```console
$ stat -c '%y %s %n' target/release/emit target/release/emit_x86
2026-12-09 04:12:53.456624376 +0000 5812896 target/release/emit
2026-12-09 04:12:53.085632574 +0000 5669528 target/release/emit_x86

$ find src -type f -printf '%TY-%Tm-%Td %TH:%TM:%TS %p\n' | sort | tail -1
2026-12-09 03:13:04.2769159950 src/tools/arith_derive/montgomery.rs
```

`04:12:53` > `03:13:04`, so the pins cover the current code.

## 5. Archive and new digests

The superseded descriptor was copied byte-for-byte before re-freezing:

```console
$ cp research/sealed/frozen.json research/sealed/frozen-superseded-8b6ffa5.json
$ cmp research/sealed/frozen.json research/sealed/frozen-superseded-8b6ffa5.json && echo IDENTICAL
IDENTICAL
$ sha256sum research/sealed/frozen-superseded-8b6ffa5.json
4d02fc5bbab5690dc93413c493b428e8c7b52c04c9cbfdfd5f9406aa642a3eed  research/sealed/frozen-superseded-8b6ffa5.json
```

The preserved descriptor pins the old bytes:

| field | superseded descriptor (`203227c2…` era) |
|---|---|
| `emit` | 5524440 B, `203227c26df9dacc573f30c598ac7bf218cfb35dc4867df9412fd4574d8d8f88` |
| `emit_x86` | 5380296 B, `6202a6e5eb006917427203ae5dadf70754e8f9fbaed450a4699a3c9988222f65` |
| `manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` |

The new descriptor was produced twice and compared:

```console
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-regen-r2.json
freeze_sealed_engine: wrote /tmp/frozen-regen-r2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen-regen-r2.json && echo IDENTICAL
IDENTICAL
$ sha256sum research/sealed/frozen.json
2ca89b1ce6d402937d997df9e38b71e0fc1c2d15d86b61ed0ca99aba808f4d8c  research/sealed/frozen.json
```

New pins:

| field | value |
|---|---|
| descriptor SHA-256 | `2ca89b1ce6d402937d997df9e38b71e0fc1c2d15d86b61ed0ca99aba808f4d8c` |
| `emit` | 5812896 B, `87daeb60d0db6e9722ac6d981e0bbf9284e0345a075da1fe58c3f70378487401` |
| `emit_x86` | 5669528 B, `51de3fcd03d0df69fa1fe56346038437d9f4422d3e24f071fd32a8b41364b9f7` |
| `engine_profile` | `release` |
| `manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` |
| `dependency_count` | 11 |

**Freeze tag:** `go-addmulvvw-r2`. The producer
(`tools/freeze_sealed_engine.py`) is deterministic and writes no tag field, so the tag is
recorded here rather than injected into the JSON (hand-editing the descriptor is forbidden).
**Minted at commit:** base `8b6ffa59edebac5c54034fa494dcd911be09b2fd`, the tip this commit is
built on.

## 6. Authenticity after re-freeze

```console
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
RC=0
```

Before the re-freeze the same command printed `yes=20 no=1 unknown=0 overall=no` with
`target/release/emit` failing. After it, all 21 recorded artifacts authenticate.

## 7. What this freeze does and does not assert

- **(a) Old sealed results remain bound to the superseded descriptor.**
  `research/sealed/frozen-superseded-8b6ffa5.json` is the descriptor under which any earlier
  sealed result was obtained. This receipt does not rewrite that binding and does not delete
  the archived bytes. The new descriptor is used only for the Go r2 run.
- **(b) This freeze is development-exposed for the Go task.** The engine pinned here was
  developed with knowledge of the r2 statement and of the Go object. A closure from the run
  that follows is a **transfer demonstration**, not a blind prospective result. It does not
  enlarge the published benchmark count (Go is not one of the 898), and a non-closure changes
  no published count.
- The re-freeze records bytes; it reports no proof. The freeze cannot prove where the bytes
  were sent (`egress: unverified` is retained).

## 8. Diff

```console
$ git --no-optional-locks status --porcelain
 M research/sealed/frozen.json
?? research/sealed/frozen-superseded-8b6ffa5.json
?? research/receipts/xcii370-go-freeze-decision.md
```

Only the re-frozen descriptor, the archived superseded descriptor and this receipt change.
No `src/**`, no statement, no object, no coverage or bench artefact is touched.
