# XCII.282 — re-freeze the sealed engine after the object-driven and certificate changes

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `1a35f5f`, `XCII.281b`). Re-freeze staged, then committed as
  XCII.282 (this receipt is part of that commit).
- **Task:** T11.50.0.3 / §5.2 re-freeze. The sealed-pilot freeze in
  `research/sealed/frozen.json` still pinned the **XCII.269** release binaries. The emitter
  has changed since then (object-driven CLI, fail-closed `unknown operation` guard,
  sealed-shape parsing, first-class certificate ledger), so the pin was stale. Nothing has
  run under the old freeze, so re-freezing now is legitimate: it records the current bytes
  without rewriting any earlier freeze.
- **Result in one line:** `research/sealed/frozen.json` now pins the release binaries built
  at this HEAD (`emit` `b3cf6df6…`, `emit_x86` `7ac11f01…`); the freeze tool is
  deterministic (two runs byte-identical); `manifest_sha256` is unchanged
  (`4437f90f…`); `egress: unverified` and `engine_profile: release` are retained. The
  superseded XCII.269 freeze is preserved.

## 1. Memory (`free -g`)

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          47          48           0          29          77
Swap:            125          56          69
```

`available 77` GiB; the precondition (≥ 36 GiB available) held.

## 2. Capped release build at HEAD

```console
$ tools/cap.sh 12G -- cargo build --release --offline
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 15.40s
cap.sh: group=2734395 rc=0 sampled_group_peak_rss_kb=2991628 max_process_vmhwm_kb=1978140
```

`rc=0`; the cap did not fire (`sampled_group_peak_rss_kb` ≈ 2.99 GB, well under the 12 G
`RLIMIT_AS`). The rebuilt binaries are newer than the last source change:

```console
$ ls -la --time-style=full-iso target/release/emit target/release/emit_x86
-rwxr-xr-x 2 one one 5325808 2026-12-07 07:43:54.402577943 +0000 target/release/emit
-rwxr-xr-x 2 one one 5179200 2026-12-07 07:43:54.269579970 +0000 target/release/emit_x86

$ find src -type f -printf '%TY-%Tm-%Td %TH:%TM:%TS %p\n' | sort | tail -1
2026-12-07 07:31:20.6306637850 src/bin/capture_outcome.rs
```

Binaries `07:43:54` > newest source `07:31:20`, so the pin covers the current code.

## 3. Old vs new release binaries

| binary | XCII.269 (superseded) sha256 | bytes | XCII.282 (new) sha256 | bytes |
|---|---|---|---|---|
| `emit` | `f5928913db3e05015722f59ee7e8f78256d78f41526d419731b80afe3efbdefc` | 5274320 | `b3cf6df6fca63fbf006e39799692e542821f832759342c2e0c14a1d1d3879b2f` | 5325808 |
| `emit_x86` | `79454146b4cc6bcdae032b54ff917e589458c5196746334ad3a8ee7299c94cb2` | 5126368 | `7ac11f01be42b95a83719021baaa53cfdf66721e159fa5d6f2105ca044904cbf` | 5179200 |

Both new hashes differ from the XCII.269 pin, as expected after the emitter changes.

## 4. Superseded freeze preserved

The procedure asked to confirm `research/sealed/frozen-superseded-2911712.json` was
byte-identical to the then-current `research/sealed/frozen.json`, and to copy the current
`frozen.json` over it if not. It was **not** identical: that file held the older **XCII.268**
freeze (`emit` `25e5f5ee…`/5233248 B, `emit_x86` `e869e541…`/5086016 B), created at
commit `929c43c` (XCII.269).

```console
$ cmp research/sealed/frozen.json research/sealed/frozen-superseded-2911712.json
research/sealed/frozen.json research/sealed/frozen-superseded-2911712.json differ: byte 1023, line 58
```

Per the explicit procedure, the actual old state (the XCII.269 freeze) was written to that
path before re-freezing, and then confirmed byte-identical to what it preserves:

```console
$ cp research/sealed/frozen.json research/sealed/frozen-superseded-2911712.json
$ cmp research/sealed/frozen.json research/sealed/frozen-superseded-2911712.json && echo IDENTICAL
IDENTICAL
$ sha256sum research/sealed/frozen-superseded-2911712.json
cb32cca1bf5626cca69f30ecef72d03a607b795981f748539166b250c85c85b6  research/sealed/frozen-superseded-2911712.json
```

The superseded record now pins `emit` `f5928913…`/5274320 B and `emit_x86`
`79454146…`/5126368 B — the XCII.269 state. Neither file was deleted. The older XCII.268
bytes remain in git history at commit `929c43c`; nothing was rewritten.

## 5. Two freeze runs, determinism

```console
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen2.json
freeze_sealed_engine: wrote /tmp/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen2.json && echo IDENTICAL
IDENTICAL
$ sha256sum research/sealed/frozen.json /tmp/frozen2.json
12a8a9d81a376ecdada4a776bd67fdcd118e3fcffd3c5089608b8b63bfa51e29  research/sealed/frozen.json
12a8a9d81a376ecdada4a776bd67fdcd118e3fcffd3c5089608b8b63bfa51e29  /tmp/frozen2.json
```

Both runs are byte-identical: the tool is deterministic (paths repository-relative, lists
sorted, no timestamp).

## 6. New `frozen.json` fields

```console
$ python3 -c "
import json
d=json.load(open('research/sealed/frozen.json'))
print('engine_profile:', d['engine_profile'])
print('egress:', d['egress'])
print('manifest_sha256:', d['manifest_sha256'])
print('manifest_sha256_prefix:', d['manifest_sha256_prefix'])
for b in d['engine_binaries']:
    print(' ', b['name'], b['profile'], b['sha256'], b['bytes'])
"
engine_profile: release
egress: unverified
manifest_sha256: 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
manifest_sha256_prefix: 4437f90f
  emit release b3cf6df6fca63fbf006e39799692e542821f832759342c2e0c14a1d1d3879b2f 5325808
  emit_x86 release 7ac11f01be42b95a83719021baaa53cfdf66721e159fa5d6f2105ca044904cbf 5179200
```

- The engine pins are the **new** release hashes, not `f5928913…`/`79454146…`.
- `manifest_sha256 = 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`
  — unchanged; the sealed manifest (`research/sealed/targets.json`) did not change.
- `egress: unverified` is still present.
- `engine_profile: release`.

## 7. What this freeze does and does not assert

- **No sealed target has run under any freeze.** Neither this XCII.282 freeze, the
  superseded XCII.269 freeze, nor the earlier XCII.268 freeze has been exercised by a pilot
  run. This receipt pins bytes; it reports no proof, no close, and no benchmark.
- **All 12 sealed targets remain blocked on unregistered routes.** They have not been
  constructed and cannot yet run: XCII.278 named the five ARM variable-arithmetic gaps
  (`divrem_const`, `muladd_const`, `div_exact`, `amont_lowdigits`, `const_pow_mod`) plus the
  `ksqr` missing route, and XCII.279 named the x86 gaps (`cdiv`→`div_exact`,
  `cmnegadd`→`linear_minus`, `cmod`→`word_mod`, `modexp`→`pow_mod`); x86 `kmul` and
  `montredc` refuse at the object/route layer. Coverage is unchanged at 254/898.
- **The freeze is a byte pin, not an egress guarantee.** It records SHA-256 and byte length
  for the engine, kernel scripts and dependency closure; it records `egress: unverified`
  and cannot show where those bytes were sent.
- **Withholding familiar public proof files is not the same as testing genuinely unseen
  post-freeze binaries** (T11.49.9.2 provenance caveat). The sealed pilot withholds proof
  files that are public in s2n-bignum; that measures a capability boundary under a fixed
  freeze, not generalisation to code the system has never seen. This freeze makes no claim
  of unseen-code generalisation.

## 8. Diff

```console
$ git --no-optional-locks status --porcelain
 M research/sealed/frozen-superseded-2911712.json
 M research/sealed/frozen.json
?? research/receipts/xcii282-refreeze.md
```

Only the re-frozen engine pin, the preserved superseded freeze, and this receipt change.
No source, manifest, coverage or bench artefact is touched.
