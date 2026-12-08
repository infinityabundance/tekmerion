# XCII.293 — re-freeze after the x86 outer/inner role changes

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Reason:** XCII.291/292 changed the engine (moved the role-X decoder into `arith_derive` and
  generalised the inner-load derivation). The release binaries therefore no longer matched
  `research/sealed/frozen.json`, and `tests/xcii228_sealed_freeze.rs::the_freeze_is_deterministic`
  failed. No sealed target has run under any freeze.

## 1. Build and freeze

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          45          50           0          30          80
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 1.83s
cap.sh: group=3188451 rc=0 sampled_group_peak_rss_kb=2613592 max_process_vmhwm_kb=247660
```

```
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen2.json
$ cmp research/sealed/frozen.json /tmp/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.288) | new (XCII.293) |
|---|---|---|
| `emit` | `6a1d3cbfc733…` | `20283d831eec…` |
| `emit_x86` | `3054b4b71130…` | `f62d6a27052c…` |

The superseded freeze is kept as `research/sealed/frozen-superseded-f94ca71.json` (the commit that
produced it). The prior `frozen-superseded-2911712.json` is unchanged. `manifest_sha256` is
`4437f90f…` (the manifest did not change); `egress: unverified` is retained.

## 2. Verification

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
running 4 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test result: ok. 4 passed; 0 failed; 0 ignored
```

## 3. Scope

The freeze is a byte pin, not an egress guarantee. No sealed target has run; the 12 targets still
refuse at the route stage with named gaps (XCII.278/279, 291/292). Coverage remains **254/898**.

## XCII.296 — re-freeze after the bridge-census change

XCII.295 added the `--bridge-census-out` API to the emitter, so the release binary was rebuilt and
the XCII.293 pin became stale. Re-frozen at `7152606`:

```
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.29s
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen3.json && cmp … && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.293) | new (XCII.296) |
|---|---|---|
| `emit` | `20283d831eec…` | `239ea3993194…` |
| `emit_x86` | `f62d6a27052c…` | `94b04a915dd5…` |

The superseded freeze is `research/sealed/frozen-superseded-88d5181.json`. `manifest_sha256` is
`4437f90f…`; `egress: unverified`. `tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed run.

## XCII.298 — re-freeze after the dependency-assembly prototype

XCII.297 added the opt-in `TEKMERION_DEPENDENCY_ASSEMBLY` judged-answer path, so the release binary
was rebuilt and the XCII.296 pin became stale. Re-frozen at `dfe408b`:

```
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 16.20s
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen4.json && cmp … && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.296) | new (XCII.298) |
|---|---|---|
| `emit` | `239ea3993194…` | `a27fdf92444a…` |
| `emit_x86` | `94b04a915dd5…` | `c5f5410b7bde…` |

Superseded freeze: `research/sealed/frozen-superseded-7152606.json`. `manifest_sha256`
`4437f90f…`; `egress: unverified`. Freeze test green (4/4). No sealed run. The default judged
artefact is unchanged (`arm.bignum_add` still `fec6d538…`, 376129 B); the prototype is opt-in.

## XCII.301 — re-freeze after the dependency-addressed default

XCII.301 made the reduced dependency-addressed answer the **default** for the seven judge-validated
tasks (see `research/receipts/xcii301-dependency-assembly-default.md`), so the release binary changed
and the XCII.298 pin became stale. The prior freeze is preserved as
`research/sealed/frozen-superseded-7877582.json` (the `7877582` commit that produced it). Re-frozen
on the XCII.301 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          53          46           0          27          72
Swap:            125          63          62
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.98s
cap.sh: group=3344388 rc=0 sampled_group_peak_rss_kb=2395372 max_process_vmhwm_kb=1952900
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen_xcii301.json
freeze_sealed_engine: wrote /tmp/frozen_xcii301.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen_xcii301.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.298) | new (XCII.301) |
|---|---|---|
| `emit` | `a27fdf92444a…` | `0399124c5aa8…` |
| `emit_x86` | `c5f5410b7bde…` | `2914a0881422…` |

Full new digests: `emit` `0399124c5aa8aeff7bc1be9a38b3493e6ee157ad4c5840e8db7d0a4197b50b45`
(5,361,152 B), `emit_x86` `2914a08814226604de94e49ae31f130933b693dfc20d42d821a159efc45af180`
(5,213,696 B). `manifest_sha256` `4437f90f…` (the manifest did not change); `egress: unverified`.

`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target has run under this freeze, and the
freeze is a byte pin, not an egress guarantee. Coverage remains **254/898**.

## XCII.303 — re-freeze after the dependency non-empty fallback

XCII.303 made the dependency-addressed reduced answer conservative: it is emitted only when
the selector's closure (seeded from the raw tactic **and** its route-support files) keeps no
`bridge.ml` phrase; a non-empty closure falls back to the full bridge (see
`research/receipts/xcii303-dependency-nonempty-fallback.md`). The release binary changed, so the
XCII.301 pin became stale. The prior freeze is preserved as
`research/sealed/frozen-superseded-06c608e.json`. Re-frozen on the XCII.303 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          60           0           7          66
Swap:            125          59          65
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.69s
cap.sh: group=3624945 rc=0 sampled_group_peak_rss_kb=2744488 max_process_vmhwm_kb=1945568
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen_xcii303.json
freeze_sealed_engine: wrote /tmp/frozen_xcii303.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen_xcii303.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.301) | new (XCII.303) |
|---|---|---|
| `emit` | `0399124c5aa8…` | `3a72abc2fbea…` |
| `emit_x86` | `2914a0881422…` | `5738b28a8be4…` |

Full new digests: `emit` `3a72abc2fbeadea6c777069fa02965572e1f2eb04166db05adcc308a39d03d7a`
(5,364,560 B), `emit_x86` `5738b28a8be447ef17956a89cf73ca379a2dc8d4cf23cc8c4eca7ef80825d7f6`
(5,217,096 B). `manifest_sha256` `4437f90f…` (the manifest did not change); `egress: unverified`.

`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target has run under this freeze, and
the freeze is a byte pin, not an egress guarantee. Coverage remains **254/898**. The seven
XCII.301 default answers and all 210 flagless default emissions are byte-identical to before.

## XCII.304 — re-freeze after the structural dependency default

XCII.304 made the dependency-addressed rule structural and task-id independent: an **empty**
kept set selects the reduced answer for every task, while a non-empty set or a SAT-reaching
tactic keeps the full bridge (see `research/receipts/xcii304-structural-dependency-default.md`).
The release binary changed, so the XCII.303 pin became stale. The prior freeze is preserved as
`research/sealed/frozen-superseded-df8ddca.json`. Re-frozen on the XCII.304 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          65          49           0          11          59
Swap:            125          60          65
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.75s
cap.sh: group=3708815 rc=0 sampled_group_peak_rss_kb=2749620 max_process_vmhwm_kb=1916596
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/depstruct/frozen2.json
freeze_sealed_engine: wrote /tmp/depstruct/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/depstruct/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.303) | new (XCII.304) |
|---|---|---|
| `emit` | `3a72abc2fbea…` | `0891f5139227…` |
| `emit_x86` | `5738b28a8be4…` | `951697bc726c…` |

Full new digests: `emit` `0891f51392278f2fa819c9501b3721d03dcdd244ec33328750c7764873fb6215`
(5,364,128 B), `emit_x86` `951697bc726cd8c5a97965e71580ec8b5b1484364072aeb6a75c3f60391981f1`
(5,216,792 B). `manifest_sha256` `4437f90f…` (the manifest did not change); `egress: unverified`.

`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target has run under this freeze, and
the freeze is a byte pin, not an egress guarantee. Coverage remains **254/898**. The 141 empty-set
tasks now default to the reduced answer; the 25 non-empty and 44 solver-assisted emissions are
byte-identical to their previous defaults.

## XCII.308 — re-freeze after the positional-offset and x86 RMW-read changes

XCII.306/307 changed the derive analysis, so the release engine was rebuilt at `5514519` and the
XCII.304 pin became stale. Re-frozen:

```
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.63s
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen5.json && cmp … && echo CMP_IDENTICAL
CMP_IDENTICAL
```

New pins: `emit 8191eb23cadc…`, `emit_x86 0fba72c2d008…`; superseded freeze preserved as
`research/sealed/frozen-superseded-384cc47.json`. `manifest_sha256 4437f90f…`; `egress: unverified`.
Freeze test green (4/4). No sealed target ran. The default answers are unchanged (derive analysis
only; x86 `madd` still refuses).

## XCII.310 — re-freeze after the positional reindex

XCII.309 changed the positional renderer, so the release engine was rebuilt at `17faad8` and the
XCII.308 pin became stale. Re-frozen:

```
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.58s
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen6.json && cmp … && echo CMP_IDENTICAL
CMP_IDENTICAL
```

New pins: `emit a5674fba2abf…`, `emit_x86 8535355f0453…`; superseded freeze preserved as
`research/sealed/frozen-superseded-5514519.json`. `manifest_sha256 4437f90f…`; `egress: unverified`.
Freeze test green (4/4). No sealed target ran; the default answers are unchanged.

## XCII.321 — re-freeze after the muladd_const answer promotion

XCII.321 made the decoded `muladd_const` route reachable on the default `--mode answer`
path (`src/tools/emit.rs`), so the release engine was rebuilt and the XCII.312 pin
became stale. The superseded freeze is preserved as
`research/sealed/frozen-superseded-2b26cae.json` (it carried the XCII.312 binaries
`47870301…` / `96652357…` unchanged through `2b26cae`). Re-frozen on the XCII.321 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          71          46           0           8          54
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 16.28s
cap.sh: group=829000 rc=0 sampled_group_peak_rss_kb=2975352 max_process_vmhwm_kb=1908816
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=830872 rc=0 sampled_group_peak_rss_kb=21892 max_process_vmhwm_kb=28536
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/frozen-x321d.json
freeze_sealed_engine: wrote /tmp/frozen-x321d.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=830911 rc=0 sampled_group_peak_rss_kb=28976 max_process_vmhwm_kb=42296
$ cmp research/sealed/frozen.json /tmp/frozen-x321d.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

The frozen file records the final source tree (after the fail-closed gate, the
`TEKMERION_MULADD_ANSWER` config-registry entry, and the selector freeze-epoch inputs).

| | superseded (XCII.312) | new (XCII.321) |
|---|---|---|
| `emit` | `4787030171f8…` | `c727eff893e3…` |
| `emit_x86` | `9665235773a2…` | `bcacec60894d…` |

Full new digests: `emit` `c727eff893e3face6166dbae19c414ad4f9ad8769d9364f1090b48c99138a6e5`
(5,417,048 B), `emit_x86` `bcacec60894dcce02c3414ddd9f37344e5b31584c268ffb28cd203ea8a444655`
(5,273,864 B). `manifest_sha256` is `4437f90f…` (the frozen target selection did not
change); `egress: unverified`.

`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target has run under this
freeze, and the freeze is a byte pin, not an egress guarantee. Coverage is **255/898**
(the XCII.321 exposed-analogue acceptance), and the sealed ARM `muladd10` was **not**
probed.

## XCII.322 — re-freeze after the x86 muladd10 task-id dispatch

XCII.322 admits `x86.bignum_muladd10…` through `op_of` (an `x86.`-gated token in
`src/tools/emit.rs`; the sealed ARM target still refuses), so the release engine changed and
the XCII.321 pin became stale. The superseded freeze is preserved as
`research/sealed/frozen-superseded-0c75301.json` (sha256
`7d6ba8bb5ae0252e42edf13e830f60edfd148920ad233046f69b6ab4207ef83b`; it carried the
XCII.321 binaries `c727eff8…` / `bcacec60…`). Re-frozen on the XCII.322 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          79          21           0          25          45
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 17.28s
cap.sh: group=954867 rc=0 sampled_group_peak_rss_kb=2644704 max_process_vmhwm_kb=1891932
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=956887 rc=0 sampled_group_peak_rss_kb=22384 max_process_vmhwm_kb=28660
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/frozen-x322b.json
freeze_sealed_engine: wrote /tmp/frozen-x322b.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=956925 rc=0 sampled_group_peak_rss_kb=23812 max_process_vmhwm_kb=42204
$ cmp research/sealed/frozen.json /tmp/frozen-x322b.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.321) | new (XCII.322) |
|---|---|---|
| `emit` | `c727eff893e3…` | `c6fe646e008e…` |
| `emit_x86` | `bcacec60894d…` | `61c6a05fcf77…` |

Full new digests: `emit` `c6fe646e008e8064c7bc01000296571dec2f5c12365060cb510fd3a2066326dc`
(5,417,256 B), `emit_x86` `61c6a05fcf7765ba81528cc5fba6521405b6acd2e58b6302f3f761b247e565c8`
(5,274,064 B). `frozen.json` sha256 is
`5b069cff7798b1d4037baaa4a25cef62b017c2dd8c8749bf634c8ff13a238f17`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze, and
the sealed ARM `muladd10` was **not** probed.

## XCII.323 — re-freeze after the strict `muladd_const` route

XCII.323 applies the generic `strict_cert_wrap` to the decoded `muladd_const` close and adds the
five per-obligation ledger records, so both release engine binaries changed and the XCII.322 pin
became stale. The superseded freeze is preserved as
`research/sealed/frozen-superseded-8a552a3.json` (the `8a552a3` commit that produced it; it
carried `emit` `c6fe646e…` / `emit_x86` `61c6a05f…`). Re-frozen on the XCII.323 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          81          12           0          31          43
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 15.53s
cap.sh: group=1063785 rc=0 sampled_group_peak_rss_kb=1937648 max_process_vmhwm_kb=1946544
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1064461 rc=0 sampled_group_peak_rss_kb=28940 max_process_vmhwm_kb=42264
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/x323/frozen2.json
freeze_sealed_engine: wrote /tmp/x323/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1064500 rc=0 sampled_group_peak_rss_kb=28628 max_process_vmhwm_kb=42028
$ cmp research/sealed/frozen.json /tmp/x323/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.322) | new (XCII.323) |
|---|---|---|
| `emit` | `c6fe646e008e…` | `433456bfec94…` |
| `emit_x86` | `61c6a05fcf77…` | `056adc35c2dc…` |

Full new digests: `emit` `433456bfec94a446a9f02fbc8d6a55772ee63430ab6d09d5e3ae6a68b694fb7c`
(5,419,184 B), `emit_x86` `056adc35c2dcd26c18e63eb703f2b50e5b385a210139fe62275ab04091201a72`
(5,276,032 B). `frozen.json` sha256 is
`c78af15e81a1fabd62defea5b2234cb4a0be2ba7e998c539d2ea824d18ce5fc9`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze, and
the sealed ARM `muladd10` was **not** probed.

## XCII.326 — re-freeze after the honest strict ledger

XCII.326 threads `strict_applied` through the answer ledger (emitted bytes are unchanged) and
rebuilds both release engine binaries, so the XCII.323 pin became stale. The superseded freeze is
preserved as `research/sealed/frozen-superseded-774c141.json` (the `774c141` commit that produced
it; it carried `emit` `433456bf…` / `emit_x86` `056adc35…`). Re-frozen on the XCII.326 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          90          17           0          17          34
Swap:            125         124           1
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 59.75s
cap.sh: group=1279427 rc=0 sampled_group_peak_rss_kb=1413852 max_process_vmhwm_kb=1405156
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1281302 rc=0 sampled_group_peak_rss_kb=28500 max_process_vmhwm_kb=33256
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/t326/frozen2.json
freeze_sealed_engine: wrote /tmp/t326/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1281353 rc=0 sampled_group_peak_rss_kb=28556 max_process_vmhwm_kb=42920
$ cmp research/sealed/frozen.json /tmp/t326/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.323) | new (XCII.326) |
| --- | --- | --- |
| `emit` | `433456bfec94…` | `91c72a2b7c9d…` |
| `emit_x86` | `056adc35c2dc…` | `0b867ff4e897…` |

Full new digests: `emit` `91c72a2b7c9dd74f4cc953dfde3920c363ee1ac88b64863eaa80e63cefbc6e59`
(5,399,760 B), `emit_x86` `0b867ff4e8979b18c9f410a03186d373483a9b62b886162f83d298cbbf9784cb`
(5,256,496 B). `frozen.json` sha256 is
`65a935fce521d607c4ba2ca508677672c3be297b94934c7b38de5c087059f080`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze, and the
sealed ARM `muladd10` was **not** probed.

## XCII.339 — re-freeze after the x86-state `madd` support library

XCII.339 adds `tools/madd_prelude_x86_check.ml`, selects it by the answer's state type, and touches
`src/tools/emit.rs` / `src/tools/arith_derive/madd_library.rs`, so both release engine binaries
changed and the XCII.326 pin became stale. The superseded freeze is preserved as
`research/sealed/frozen-superseded-aa01c16.json` (the freeze carried by HEAD `aa01c16`; it carried
`emit` `91c72a2b…` / `emit_x86` `0b867ff4…`). Re-frozen on the XCII.339 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          74          42           0           9          51
Swap:            125          84          40
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 16.04s
cap.sh: group=1450203 rc=0 sampled_group_peak_rss_kb=1864468 max_process_vmhwm_kb=1917568
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/x339/frozen1.json
freeze_sealed_engine: wrote /tmp/x339/frozen1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1450828 rc=0 sampled_group_peak_rss_kb=19844 max_process_vmhwm_kb=21408
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/x339/frozen2.json
freeze_sealed_engine: wrote /tmp/x339/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1450880 rc=0 sampled_group_peak_rss_kb=28836 max_process_vmhwm_kb=42156
$ cmp /tmp/x339/frozen1.json /tmp/x339/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.326, `aa01c16`) | new (XCII.339) |
| --- | --- | --- |
| `emit` | `91c72a2b7c9d…` | `4b1dd7b69353…` |
| `emit_x86` | `0b867ff4e897…` | `27374df3aff0…` |

Full new digests: `emit` `4b1dd7b693536a8fde13a53baad795f9672c94f5dafc2e7d69e4171a18548a7b`
(5,429,920 B), `emit_x86` `27374df3aff0329377bea45067a4769ef078058f97923b5d6102258234be8c6e`
(5,285,216 B). `frozen.json` sha256 is
`3dae04fc11b709b8597d05d6b96823db7f54be7326832691c1f9efb4dd58d883`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze, and the
sealed ARM `muladd10` was **not** probed. `tools/madd_prelude_x86_check.ml` is a non-sealed script
and is intentionally not added to the sealed kernel-script set; the sealed set is ARM.

## XCII.340 — re-freeze after the x86 `madd` operand/carry lowering

XCII.340 changes `src/tools/arith_derive/positional.rs` (inner-operand index guard,
`xor r,r` entry zeroing, entry-boundary lowering, prelude-constant binder freshness,
the `x86_inner_operand_arrays` helper) and `src/tools/emit.rs` (x86 operand-role
registration, reserved binders, trimmed core exec rule), so both release engine
binaries changed and the XCII.339 pin became stale. The superseded freeze is
preserved as `research/sealed/frozen-superseded-ca50d50.json` (the freeze carried by
HEAD `ca50d50`; it carried `emit` `4b1dd7b69353…` / `emit_x86` `27374df3aff0…`).
Re-frozen on the XCII.340 tree:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          87          35           0           4          38
Swap:            125          74          51
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 15.84s
cap.sh: group=1683092 rc=0 sampled_group_peak_rss_kb=1878472 max_process_vmhwm_kb=1896380
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii340/freeze/frozen1b.json
freeze_sealed_engine: wrote .bench/xcii340/freeze/frozen1b.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1683730 rc=0 sampled_group_peak_rss_kb=28880 max_process_vmhwm_kb=42204
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii340/freeze/frozen2b.json
freeze_sealed_engine: wrote .bench/xcii340/freeze/frozen2b.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1683769 rc=0 sampled_group_peak_rss_kb=28860 max_process_vmhwm_kb=42184
$ cmp .bench/xcii340/freeze/frozen1b.json .bench/xcii340/freeze/frozen2b.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.339, `ca50d50`) | new (XCII.340) |
| --- | --- | --- |
| `emit` | `4b1dd7b69353…` | `ca19339a4e0d…` |
| `emit_x86` | `27374df3aff0…` | `74c4119ba1d4…` |

Full new digests: `emit` `ca19339a4e0d3262888095530f74bb4b8d562f30f207e63d8f69d4326d02413f`
(5,428,280 B), `emit_x86` `74c4119ba1d4fc32b8c07062908c8e94d81df5a2880e61ea81622cd4284ad343`
(5,285,072 B). `frozen.json` sha256 is
`e8adfaba7b03d844c8c6ae52b1e2ac468df9f31a5c7eea5611ba0cfca6b1b32b`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze, and the
sealed ARM `muladd10` was **not** probed. The new x86 helper and binder-freshness code are
non-sealed renderer paths; the sealed set remains ARM.

## XCII.342 — re-freeze after removing the muladd10 task-name gate

XCII.342 deletes the `x86.bignum_muladd10` task-id gate from `op_of` and selects the
single-object route from the parsed `VarArith::MulAddConst` conclusion plus the decoded
shape gate, deriving the operation token from the resolved object (`single_object_op`).
Both release engine binaries changed, so the XCII.341 pin became stale. The superseded
freeze is preserved as `research/sealed/frozen-superseded-a529470.json` (sha256
`e8adfaba7b03d844c8c6ae52b1e2ac468df9f31a5c7eea5611ba0cfca6b1b32b`; it carried
`emit` `ca19339a…` / `emit_x86` `74c4119b…`). Re-frozen on the XCII.342 tree:

```
$ free -g   # sampled at the freeze step
               total        used        free      shared  buff/cache   available
Mem:             125          81          19           0          25          44
$ tools/cap.sh 12G -- cargo build --release --offline -j 1 --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 1m 01s
cap.sh: group=1811813 rc=0 sampled_group_peak_rss_kb=1380608 max_process_vmhwm_kb=1361880
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1813771 rc=0 sampled_group_peak_rss_kb=23484 max_process_vmhwm_kb=42080
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/x342/frozen2.json
freeze_sealed_engine: wrote /tmp/x342/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1813810 rc=0 sampled_group_peak_rss_kb=28876 max_process_vmhwm_kb=42196
$ cmp research/sealed/frozen.json /tmp/x342/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.341) | new (XCII.342) |
|---|---|---|
| `emit` | `ca19339a4e0d…` | `b5729e63a21b…` |
| `emit_x86` | `74c4119ba1d4…` | `c38690936ce0…` |

Full new digests: `emit` `b5729e63a21b7eb9b1afcd675516c3b1e97c26a98f8b72d9a9cece722e367319`
(5,428,120 B), `emit_x86` `c38690936ce00f09a12dcb6d09f31b1f0a6723c98a93c74295ab2612a3f18da5`
(5,285,504 B). `frozen.json` sha256 is
`7091491051246c6f548247429d94953185a014bf1d1d6e19df0b38b889fdc6db`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze,
and the sealed ARM `muladd10` was **not** probed.

## XCII.344 — re-freeze after the ARM Montgomery-reduction partial route

XCII.344 adds `arith_derive::decode_montredc` and `montredc_partial_tactic`, both compiled
into both engine binaries, so the XCII.342 pin became stale. The superseded freeze is
preserved as `research/sealed/frozen-superseded-1916c8a.json` (the freeze carried by HEAD
`1916c8a`; it carried `emit` `b5729e63…` / `emit_x86` `c3869093…`). Re-frozen on the
XCII.344 tree:

```
$ free -g   # sampled at the freeze step
               total        used        free      shared  buff/cache   available
Mem:             125          89           8           0          26          35
$ tools/cap.sh 12G -- cargo build --release --offline -j 1 --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 1m 01s
cap.sh: group=1931958 rc=0 sampled_group_peak_rss_kb=1435996 max_process_vmhwm_kb=1427368
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/xcii344/freeze/frozen2.json
freeze_sealed_engine: wrote /tmp/xcii344/freeze/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/xcii344/freeze/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.343, `1916c8a`) | new (XCII.344) |
| --- | --- | --- |
| `emit` | `b5729e63a21b…` | `331e13ebe599…` |
| `emit_x86` | `c38690936ce0…` | `8cf9b0744350…` |

Full new digests: `emit` `331e13ebe599d08eea2817ebd91178583da23c957e49b29cade27c1408deeebb`
(5,510,320 B), `emit_x86` `8cf9b0744350b2f24742475dbe5c8d8c38d77b88e0891adec88a30ad3ebe982e`
(5,368,520 B). `frozen.json` sha256 is
`62e014ae5bd2dd45cbf59ae81d009953ba22de2b3a2695910046bdcf3079d13a`; `manifest_sha256` is
`4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` (unchanged);
`egress: unverified`. `tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran
under this freeze, and the sealed `x86.bignum_montredc` and ARM `amontredc`/`montifier`
were **not** probed. The new path is an ARM partial route on the exposed analogue only.

## XCII.350 — freeze completeness: the x86 support library and the "sealed set is ARM" wording

The XCII.339 and XCII.340 sections say "the sealed set is ARM". Read carefully, that sentence is
about the **kernel-script set** (`kernel_library`), not about the Pilot A target set: Pilot A
includes x86 targets (`research/sealed/endpoint.json`: `x86.bignum_cdiv`, `cmnegadd`, `cmod`,
`kmul_16_32`, `modexp`, `montredc`). An ARM-only kernel-script set therefore understates what a
supported x86 route reads at run time.

**Change.** `tools/freeze_sealed_engine.py` `KERNEL_SCRIPTS` now pins six scripts:

```
tools/madd_prelude_check.ml
tools/madd_prelude_x86_check.ml
tools/muladd_check.ml
tools/montredc_check.ml
tools/mul_forms_check.ml
tools/telescope_check.ml
```

`madd_prelude_x86_check.ml` is a live dependency of the x86 `madd` support library (XCII.339);
`muladd_check.ml`/`montredc_check.ml` are the arithmetic check scripts a supported partial/capture
can load. Pinning them is conservative — a sealed run that reads a script not in this list is void.

**Re-freeze (no engine rebuild).** The engine binaries did not change; only the pinned library
list did. The previous pin is preserved as `research/sealed/frozen-superseded-12dbfc4.json`.

```
$ python3 tools/freeze_sealed_engine.py --out /tmp/f1.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/f2.json
$ cmp /tmp/f1.json /tmp/f2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
$ sha256sum research/sealed/frozen.json
4d02fc5bbab5690dc93413c493b428e8c7b52c04c9cbfdfd5f9406aa642a3eed
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed
```

`manifest_sha256` is unchanged (`4437f90f…`); `egress: unverified` is retained. The freeze is a
byte pin, not a sandbox. The physical read barrier (mounts/permissions/access log) remains
T11.55.6.3.
