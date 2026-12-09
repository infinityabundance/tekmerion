# xcii395 — preserving frozen artifacts by content id (T11.65.15)

Status: done. The frozen engine binaries are now stored by SHA-256 under
`research/sealed/artifacts/`, verified offline, and restorable to their exact
bytes. `research/sealed/frozen.json` is unchanged; the store is additive and the
freeze was not re-minted.

State while writing this receipt (from `tools/receipt_state.sh`):

```
base=bdc8ab2662e498fc364d2376800d4b04f9349f01 branch=staging remote=bdc8ab2662e498fc364d2376800d4b04f9349f01 worktree=dirty
```

## The defect

`frozen.json` recorded a digest and byte length for `target/release/emit` and
`target/release/emit_x86`. A digest pins an identity but does not keep the
executable: the next `cargo build --release` overwrites those files, and the
recorded bytes are unrecoverable. That already happened this week when `src`
moved and the freeze went stale.

## What was added

- `research/sealed/artifacts/sha256/<sha256>.xz` — the XZ-compressed engine
  binaries, named by the SHA-256 of the uncompressed bytes.
- `research/sealed/artifacts/README.md` — store layout and scope.
- `tools/frozen_artifact.py` — `store`, `verify`, `list`, `restore`, `--self-test`.
- One hook in `tests/xcii228_sealed_freeze.rs`
  (`the_frozen_artifacts_are_preserved_by_content_id`) that runs `verify`
  offline and asserts `verify=ok`.
- `research/sealed/SELECTION.md` §7 — construction freeze versus trusted logical
  base, store layout, verify/restore commands.

## Store contents

```
$ python3 tools/frozen_artifact.py list --manifest research/sealed/frozen.json
emit	stored	b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8	stored_bytes=1542492
emit_x86	stored	1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6	stored_bytes=1507604
store=research/sealed/artifacts total_store_bytes=3050096
```

| artifact | uncompressed bytes | stored (xz) bytes | sha256 |
|---|---|---|---|
| `emit` | 5,805,728 | 1,542,492 | `b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8` |
| `emit_x86` | 5,685,688 | 1,507,604 | `1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6` |

Total store: 3,050,096 bytes (~2.91 MiB), inside the 20 MB hard budget. Both
binaries are stored; none was skipped.

The HOL image is not stored: it is multi-gigabyte and is reconstructed from the
stamped tree at `.bench/hol-light-stamp3`. That is recorded as out of the
store's scope in `research/sealed/artifacts/README.md` and `SELECTION.md` §7.

## Size before and after

```
$ du -sh research/sealed        # before
568K	research/sealed
$ du -sh research/sealed        # after
3.5M	research/sealed
```

The added bytes are about 2.9 MB (the two compressed artifacts plus the store
README and tooling elsewhere in the tree), well under 20 MB.

## Verify (passes on the real store)

```
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8 bytes=5805728 stored=1542492 path=research/sealed/artifacts/sha256/b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8.xz
verify: emit_x86 ok digest=1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6 bytes=5685688 stored=1507604 path=research/sealed/artifacts/sha256/1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

## Negative checks (fails on missing and on mismatch)

Run against a temporary copy of the store, leaving the real store untouched.
Removing the `emit` artifact:

```
verify: emit MISSING digest=b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8
verify: emit: missing stored artifact /tmp/.../sha256/b4eab643...b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8.xz
verify=FAIL problems=1
rc=1
```

Appending a byte to the `emit_x86` artifact:

```
verify: emit_x86 BAD-ARCHIVE digest=1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6
verify: emit_x86: .../1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6.xz does not decompress: Compressed data ended before the end-of-stream marker was reached
verify=FAIL problems=3
rc=1
```

The tool's `--self-test` also covers valid/missing/mismatched/restore cases:

```
frozen_artifact self-test ok valid store verifies
frozen_artifact self-test ok missing artifact fails
frozen_artifact self-test ok mismatched artifact fails
frozen_artifact self-test ok restore reproduces the digest
frozen_artifact self-test ok (0 failure(s))
```

## Restore demonstration (emit_x86)

```
$ python3 tools/frozen_artifact.py restore \
    --manifest research/sealed/frozen.json --name emit_x86 --to /tmp/tekmerion-restore-YlU1SY/emit_x86
restore=ok name=emit_x86 digest=1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6 bytes=5685688 to=/tmp/tekmerion-restore-YlU1SY/emit_x86
$ sha256sum /tmp/tekmerion-restore-YlU1SY/emit_x86
1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6  /tmp/tekmerion-restore-YlU1SY/emit_x86
```

The restored file is executable (`test -x` -> yes), and its digest equals the
descriptor's `emit_x86` digest, so an experiment can be re-run against these
bytes instead of whatever `target/release` holds.

## Test result

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii228_sealed_freeze
running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s
cap.sh: group=3501575 rc=0 sampled_group_peak_rss_kb=84876 max_process_vmhwm_kb=49364
```

Memory check before the run: `free -g` reported 60 GB available, above 3x the
8 GB cap; disk had 112 GB free.

## Construction freeze versus trusted logical base

The **construction freeze** pins the untrusted engine for one experiment: the
exact `emit`/`emit_x86` bytes, kernel scripts and stamped HOL image. The
**trusted logical base** is HOL Light's kernel and axioms; it checks every
theorem and does not grow when the engine changes. A new engine freeze does not
widen the trusted base. This separation is now stated in `SELECTION.md` §7.

## Untouched

`research/sealed/frozen.json` is byte-for-byte unchanged (its determinism test
still passes). No engine source, spec, axis-a file, `CLAIMS.md`,
`tools/montredc_check.ml`, target proof or `frozen.json` was modified. The store
is additive.
