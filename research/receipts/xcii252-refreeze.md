# XCII.252 (T11.46.5.4) — re-freeze the sealed pilot engine at HEAD 8fc9190

**No query was retrieved. No sealed target was executed.** This receipt records a
re-freeze of the sealed-pilot engine only: a release rebuild at HEAD, a rewrite of
`research/sealed/frozen.json`, an append-only copy of the superseded freeze, and the
guards/tests that prove the new freeze reproduces byte-for-byte.

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
`8fc91906903ecfe1e5bcb7c94d9e47fda39cb531` (committed 2026-12-07 03:08:38 +0000).
`git status` was clean before work began.

Resource envelope (recorded before the build, per AGENTS.md §7a):

- `free -g`: total 125, used 46, **free 50, available 78** GB. The available memory
  (78 GB) is ≥ 3× the 12 G cap (36 GB), so the "available ≥ 3× cap" rule held.
- Disk: **144 G free** on `/mnt/1tb_kingston` (89% used).
- Cap: `12G`, one process at a time, no network (`--offline`).

## 1. Why this re-freeze is needed

The committed `research/sealed/frozen.json` pinned `target/release/emit` and
`target/release/emit_x86` as built **2025-12-05 08:39**, i.e. *before* two changes
that alter emitted code:

- **XCII.245** — `src/tools/emit.rs` goal-1 close, and
- **XCII.249** — the ghost rule admits `c = -1` in the reciprocal orientation.

The reviewer requires that the engine binary used by the pilot match the intended
frozen revision, and that a re-freeze record the superseded hash. The pre-freeze
audit **XCII.251** (`research/receipts/xcii251-madd-audit.md`) is now on record;
it was the precondition for this re-freeze. No `src/` or sealed artifact was
modified here — only the engine was rebuilt and the freeze re-recorded.

## 2. Superseded freeze (append-only)

The previous `research/sealed/frozen.json` was copied verbatim to
`research/sealed/frozen-superseded-8fc9190.json` **before** the rewrite. Both were
identical at copy time:

```
0122088d6bccc698bd31e6c385ca34d9400a2d2e2eafc2063f88d9c96627d215  research/sealed/frozen.json
0122088d6bccc698bd31e6c385ca34d9400a2d2e2eafc2063f88d9c96627d215  research/sealed/frozen-superseded-8fc9190.json
```

Superseded engine values (from `frozen-superseded-8fc9190.json`):

| binary | bytes | sha256 |
|---|---|---|
| `target/release/emit` | 4038672 | `52b06fb0d5e59a950fd78d14aae980033fa6aaca873a0ea03f25f37585d7d85a` |
| `target/release/emit_x86` | 3894976 | `5883dc9eb43a847ed537687ce98daa4e70a239391d42857c16d201d2a1d7950f` |

## 3. Rebuild at HEAD (capped, alone)

Command (one process, offline, 12 G cap, 2400 s watchdog):

```
tools/cap.sh --timeout 2400 12G -- cargo build --release --offline --bin emit --bin emit_x86
```

Tail (verbatim):

```
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 14.01s
cap.sh: group=1378739 rc=0 sampled_group_peak_rss_kb=1840284 max_process_vmhwm_kb=1884620
```

`rc=0`; the peak (~1.84 GB sampled group RSS, ~1.88 GB per-process `VmHWM`) is well
under the 12 G cap. **No cap fired, no timeout fired.** The build succeeded at HEAD;
there was no fallback to debug or an older binary.

### Rebuilt binaries postdate HEAD and the hashes changed

| binary | mtime (UTC) | bytes | sha256 |
|---|---|---|---|
| `target/release/emit` | 2026-12-07 03:09:31 | 5233248 | `25e5f5eee34d59719f4810317083ea157cbd860e963f4d7b022a75aff60fca2c` |
| `target/release/emit_x86` | 2026-12-07 03:09:31 | 5086016 | `e869e5419742a5cfe51d88d8cc68e1fd2b5e871072f675ee3aa0c9cee3ec85b3` |

The binaries were written at 03:09:31, ~53 s after the HEAD commit time (03:08:38),
so they are unambiguously newer than the HEAD commit. Both SHA-256 values differ
from the superseded values above (they must, because `emit.rs` changed under
XCII.245/XCII.249); both binaries also grew (4038672 → 5233248 and
3894976 → 5086016 bytes), consistent with a genuine rebuild, not a no-op.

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
- engine binaries both `present: true`, digests 64-hex, positive length **✔**
- no path silently missing for the engine **✔**

New engine entries (from `frozen.json`):

| binary | profile | bytes | sha256 |
|---|---|---|---|
| `target/release/emit` | release | 5233248 | `25e5f5eee34d59719f4810317083ea157cbd860e963f4d7b022a75aff60fca2c` |
| `target/release/emit_x86` | release | 5086016 | `e869e5419742a5cfe51d88d8cc68e1fd2b5e871072f675ee3aa0c9cee3ec85b3` |

The new `frozen.json` digest:

```
2ee7da4e5a7ff4f2017e3f975f1fd4d43fa2382d8bf67f06ca5486ec17886b2b  research/sealed/frozen.json
```

A structural diff of superseded vs new confirms **only** the two engine entries
changed — nothing else (manifest digest, `Cargo.lock`, dependency closure, kernel
scripts, HOL entry/library, toolchain) moved:

```
CHANGED /engine_binaries[0]/bytes 4038672 -> 5233248
CHANGED /engine_binaries[0]/sha256 '52b06fb0…' -> '25e5f5ee…'
CHANGED /engine_binaries[1]/bytes 3894976 -> 5086016
CHANGED /engine_binaries[1]/sha256 '5883dc9e…' -> 'e869e541…'
```

## 5. Guards and tests (actual output)

All runs were sequential, one process at a time, through `tools/cap.sh 12G`.

### 5.1 Seal guard — `xcii228_sealed_freeze` (re-runs the freezer and compares byte-for-byte)

```
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
```

Tail (verbatim):

```
running 4 tests
test queries_are_never_taken_from_the_proof ... ok
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

cap.sh: group=1379226 rc=0 sampled_group_peak_rss_kb=45860 max_process_vmhwm_kb=26896
```

The deterministic test re-runs `tools/freeze_sealed_engine.py` into a temp dir twice
and asserts both runs are byte-identical to each other and to the committed
`frozen.json`; it passes, so the committed freeze is reproduced exactly.

### 5.2 Regression trio — strata / targets / endpoint

```
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii227_strata --test xcii218_sealed_targets --test xcii250_pilot_endpoint
```

Tails (verbatim):

```
xcii218_sealed_targets: test result: ok. 5 passed; 0 failed; …
xcii227_strata:         test result: ok. 5 passed; 0 failed; …
xcii250_pilot_endpoint: test result: ok. 4 passed; 0 failed; …

cap.sh: group=1379312 rc=0 sampled_group_peak_rss_kb=117104 max_process_vmhwm_kb=85296
```

Total **14 passed; 0 failed**.

### 5.3 Full suite

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
```

Result: `rc=0`, **0 FAILED**. Aggregate over all test binaries: **1607 passed;
0 failed** (plus the ignored doctests/unit entries). Representative tail (verbatim):

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=1379430 rc=0 sampled_group_peak_rss_kb=448948 max_process_vmhwm_kb=432000
```

`cargo test` returns non-zero if any test binary fails; `rc=0` and the absence of
any `FAILED` line are the "0 FAILED" evidence.

## 6. Git state (acceptance 4)

```
$ git --no-optional-locks status --short
 M research/sealed/frozen.json
?? research/sealed/frozen-superseded-8fc9190.json
?? research/receipts/xcii252-refreeze.md

$ git --no-pager diff --stat
 research/sealed/frozen.json | 8 ++++----
 1 file changed, 4 insertions(+), 4 deletions(-)
```

(`research/receipts/xcii252-refreeze.md` is this file; it appears as untracked once
written.) Nothing was committed and nothing was pushed — the changes are left for
the orchestrator.

## 7. Invariants asserted

- **No query was retrieved** and **no sealed target was executed.** Only
  `cargo build`, the Python freezer, and `cargo test` ran.
- **`research/sealed/queries.json` is unchanged:**
  `5d5bc746ca4680734258b89fd195597f22b643a40040d73c8127eb61f7fbed7f`, identical to
  the `HEAD:research/sealed/queries.json` blob.
- **The target set is unchanged:** `research/sealed/targets.json` hashes to
  `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`, identical to
  the `HEAD` blob and to the manifest digest bound in the new freeze.
  `targets.json`, `strata.json`, `endpoint.json`, `src/` and `emit.rs` were not
  touched (`git status` shows them clean).
- **Append-only:** the superseded freeze is preserved at
  `research/sealed/frozen-superseded-8fc9190.json`; no evidence was deleted.

## 8. Scope note

The frozen engine now corresponds to source at HEAD `8fc9190`. **Any later source
change supersedes this freeze** and must be recorded the same way: rebuild the
release engine capped and alone, copy the current `frozen.json` to a
`frozen-superseded-<rev>.json` with the old engine hashes noted, rewrite
`frozen.json` with the freezer, and re-run the seal guard plus the suite.
