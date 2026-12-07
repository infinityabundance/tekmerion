# XCII.269 — re-freeze the sealed pilot engine at HEAD 2911712 (post-§5.2)

**No query was retrieved. No sealed target was executed. Nothing was committed and
nothing was pushed.** This receipt records a re-freeze of the sealed-pilot engine
only: a release rebuild at HEAD, a rewrite of `research/sealed/frozen.json`, an
append-only copy of the superseded freeze, and the guards/tests that prove the new
freeze reproduces byte-for-byte. The changes are left in the working tree for the
orchestrator.

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
`29117124ce7c70311ec5f17d616be8170d9966e8` (committed 2026-12-07 06:02:59 +0000).
`git status` was clean before work began.

Resource envelope (recorded before the build, per AGENTS.md §7a):

- `free -g`: total 125, used 42, **free 57, available 83** GB. The available memory
  (83 GB) is ≥ 3× the 12 G cap (36 GB), so the "available ≥ 3× cap" rule held.
- Disk: **139 G free** on `/mnt/1tb_kingston` (90% used) — above the 3 GB floor.
- Cap: `12G`, one process at a time, no network (`--offline`).

## 1. Why this re-freeze is needed

The previous freeze (XCII.252, receipt `research/receipts/xcii252-refreeze.md`)
pinned the engine binaries as built **2026-12-07 03:09:31**, i.e. *before* the §5.2
fences landed. XCII.252 predates XCII.258–268, several of which change
`src/tools/emit.rs`:

- **XCII.258** — extract the reusable store-conservation constructor;
- **XCII.265** — the decoded `adds`/`adcs` gate replaces the literal `[2,3]`/`>=4`
  fence;
- **XCII.268** — decoded `csel`/`b.ls` shape-fence, and refusal of X6/X7/X8.

(Intervening XCII.259–267 also touch the emitter: carry-chain significance,
write-set detection, fail-closed typed effects, arbitrary-radix accumulation,
generic strict certification.)

The fences are emission-neutral on the madd answer: per
`research/receipts/xcii268-fences.md`, the madd answer at HEAD is still
byte-identical (`sha256 9b72b5a0…c5f2d0`, `470313` bytes), the `bignum_add` anchor
is unchanged, and the full suite was `1663` passed / `0` failed. That receipt is
the source for the byte-identity claim in this one. This re-freeze does **not**
re-run the pilot; it only re-pins the rebuilt engine.

No `src/` or sealed artifact was modified here — only the engine was rebuilt and
the freeze re-recorded.

## 2. Superseded freeze (append-only)

The previous `research/sealed/frozen.json` was copied verbatim to
`research/sealed/frozen-superseded-2911712.json` **before** the rewrite. Both were
identical at copy time:

```
2ee7da4e5a7ff4f2017e3f975f1fd4d43fa2382d8bf67f06ca5486ec17886b2b  research/sealed/frozen.json
2ee7da4e5a7ff4f2017e3f975f1fd4d43fa2382d8bf67f06ca5486ec17886b2b  research/sealed/frozen-superseded-2911712.json
```

Superseded engine values (from `frozen-superseded-2911712.json`, the XCII.252
freeze):

| binary | bytes | sha256 |
|---|---|---|
| `target/release/emit` | 5233248 | `25e5f5eee34d59719f4810317083ea157cbd860e963f4d7b022a75aff60fca2c` |
| `target/release/emit_x86` | 5086016 | `e869e5419742a5cfe51d88d8cc68e1fd2b5e871072f675ee3aa0c9cee3ec85b3` |

The earlier `frozen-superseded-8fc9190.json` is untouched, so the chain of
superseded freezes is preserved.

## 3. Rebuild at HEAD (capped, alone)

Command (one process, offline, 12 G cap):

```
tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
```

Tail (verbatim):

```
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 13.97s
cap.sh: group=2141349 rc=0 sampled_group_peak_rss_kb=1872968 max_process_vmhwm_kb=1951204
```

`rc=0`; the peak (~1.87 GB sampled group RSS, ~1.95 GB per-process `VmHWM`) is well
under the 12 G cap. **No cap fired, no timeout fired.** The build succeeded at HEAD;
there was no fallback to debug or an older binary.

### Rebuilt binaries changed

| binary | mtime (UTC) | bytes | sha256 |
|---|---|---|---|
| `target/release/emit` | 2026-12-07 06:04:03 | 5274320 | `f5928913db3e05015722f59ee7e8f78256d78f41526d419731b80afe3efbdefc` |
| `target/release/emit_x86` | 2026-12-07 06:04:03 | 5126368 | `79454146b4cc6bcdae032b54ff917e589458c5196746334ad3a8ee7299c94cb2` |

Both were written at 06:04:03, after the HEAD commit time (06:02:59). Both SHA-256
values differ from the superseded values above (they must, because `emit.rs`
changed under XCII.258–268); both binaries also grew (5233248 → 5274320 and
5086016 → 5126368 bytes), consistent with a genuine rebuild, not a no-op.

## 4. Rewrite the freeze

Command:

```
python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
```

Output (verbatim):

```
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
```

Structural validation:

- valid JSON: **yes**
- `manifest_sha256`: `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` (prefix `4437f90f`) **✔**
- `engine_profile`: `release` **✔**
- engine binaries both `present: true`, `profile: release`, digests 64-hex, positive length **✔**
- `egress`: `unverified` **✔**
- `dependency_count`: 11; `toolchain`: ocaml `5.4.0`, rustc `rustc 1.98.0 (88d9e12ae 2026-08-18)` **✔**

New engine entries (from `frozen.json`):

| binary | profile | bytes | sha256 |
|---|---|---|---|
| `target/release/emit` | release | 5274320 | `f5928913db3e05015722f59ee7e8f78256d78f41526d419731b80afe3efbdefc` |
| `target/release/emit_x86` | release | 5126368 | `79454146b4cc6bcdae032b54ff917e589458c5196746334ad3a8ee7299c94cb2` |

The new `frozen.json` digest:

```
cb32cca1bf5626cca69f30ecef72d03a607b795981f748539166b250c85c85b6  research/sealed/frozen.json
```

A structural diff of superseded vs new confirms **only** the two engine entries
changed — nothing else (manifest digest, `Cargo.lock`, dependency closure, kernel
scripts, HOL entry/library, toolchain) moved:

```
CHANGED /engine_binaries[0]/bytes: 5233248 -> 5274320
CHANGED /engine_binaries[0]/sha256: '25e5f5ee…0fca2c' -> 'f5928913…efbdefc'
CHANGED /engine_binaries[1]/bytes: 5086016 -> 5126368
CHANGED /engine_binaries[1]/sha256: 'e869e541…ec85b3' -> '79454146…99c94cb2'
```

## 5. Guards and tests (actual output)

All runs were sequential, one process at a time, through `tools/cap.sh 12G`
(offline).

### 5.1 Seal guard + regression trio

```
tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze --test xcii227_strata --test xcii218_sealed_targets --test xcii250_pilot_endpoint
```

The `xcii228_sealed_freeze` binary (verbatim tail):

```
running 4 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
```

Per-target summaries (verbatim):

```
xcii218_sealed_targets: test result: ok. 5 passed; 0 failed; 0 ignored; …
xcii227_strata:         test result: ok. 5 passed; 0 failed; 0 ignored; …
xcii228_sealed_freeze:  test result: ok. 4 passed; 0 failed; 0 ignored; …
xcii250_pilot_endpoint: test result: ok. 4 passed; 0 failed; 0 ignored; …
```

Total **18 passed; 0 failed**. The `the_freeze_is_deterministic` test re-runs
`tools/freeze_sealed_engine.py` into a temp dir twice and asserts both runs are
byte-identical to each other and to the committed `frozen.json`; it passes, so the
committed freeze is reproduced exactly.

```
cap.sh: group=2141811 rc=0 sampled_group_peak_rss_kb=115716 max_process_vmhwm_kb=86552
```

### 5.2 Full suite

```
tools/cap.sh 12G -- cargo test --offline
```

Result: `rc=0`, **0 FAILED**. Aggregate over all 177 test binaries plus doc-tests:
**1663 passed; 0 failed; 9 ignored**. No `FAILED` line appears in the log and no
`test result` line reports a non-zero failure count. Representative tail
(verbatim):

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=2141982 rc=0 sampled_group_peak_rss_kb=419544 max_process_vmhwm_kb=401404
```

`cargo test` returns non-zero if any test binary fails; `rc=0` and the absence of
any `FAILED` line are the "0 FAILED" evidence.

## 6. Git state (acceptance 3)

```
$ git --no-optional-locks status --short
 M research/sealed/frozen.json
?? research/sealed/frozen-superseded-2911712.json
?? research/receipts/xcii269-refreeze.md

$ git --no-pager diff --stat
 research/sealed/frozen.json | 8 ++++----
 1 file changed, 4 insertions(+), 4 deletions(-)
```

(`research/receipts/xcii269-refreeze.md` is this file; it appears as untracked once
written.) Nothing was committed and nothing was pushed.

## 7. Invariants asserted

- **No query was retrieved** and **no sealed target was executed.** Only
  `cargo build`, the Python freezer, and `cargo test` ran. The pilot was not run.
- **Sealed artifacts are byte-identical to the HEAD blobs** (working tree hash = `HEAD:<path>` hash):
  - `research/sealed/targets.json` — `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` (also the manifest digest bound in the freeze) ✔
  - `research/sealed/strata.json` — `9250e4d4bd7580cba003df1680bb8d822376addeb2938602f01484333b94192d` ✔
  - `research/sealed/endpoint.json` — `e25e26b8dc29d240474b45905d16a9ba8400d3a22530f4d7bcf15a82ed80153c` ✔
  - `research/sealed/queries.json` — `431db5a8398a12ca0b62fc003d5e485daca0dc598cbd3353ecdead10e6ff8381` ✔
- **`src/` and `emit.rs` were not touched** (`git status` shows them clean).
- **Append-only:** the superseded freeze is preserved at
  `research/sealed/frozen-superseded-2911712.json`; the earlier
  `frozen-superseded-8fc9190.json` is untouched. No evidence was deleted.

## 8. Standing limitation

`frozen.json` records `egress: unverified`. This is retained deliberately: the
freeze pins the bytes but does not and cannot prove where they were sent. It is a
standing limitation of the seal, not a defect to be cleared by a later re-freeze.

## 9. Scope note

The frozen engine now corresponds to source at HEAD `2911712` including the §5.2
fences. **Any later source change — for example an object-driven dispatch change —
supersedes this freeze** and must be recorded the same way: rebuild the release
engine capped and alone, copy the current `frozen.json` to a
`frozen-superseded-<rev>.json` with the old engine hashes noted, rewrite
`frozen.json` with the freezer, and re-run the seal guard plus the suite.
