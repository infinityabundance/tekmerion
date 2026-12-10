# XCII.452 — T11.85.7: the README-only `0.5.1` patch release

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `ff7a788a97d2682592f54db518f550d84404c50f`. Working tree was clean at
  dispatch.
- **Task:** cut a README-only `0.5.1` patch so the immutable crates.io page carries the corrected
  README. Code, kernel, proofs and published results are unchanged.
- **Decision (recorded, not silent):** the 0.5.1 bump changes `Cargo.toml` / `Cargo.lock`, and
  `Cargo.lock` is part of the frozen engine identity, so the freeze **must** be re-minted. The old
  descriptor is archived byte-for-byte as `research/sealed/frozen-superseded-080f34e.json`;
  **historical results stay bound to that archived descriptor**, and the new descriptor governs
  **new** captures only. This follows the convention established by
  `research/receipts/xcii370-go-freeze-decision.md` and the `0.5.0` precedent
  `research/receipts/xcii445-engine-0.5.0.md`: archive byte-for-byte, re-freeze with the producer
  `tools/freeze_sealed_engine.py`, never hand-edit the JSON.
- **Result in one line:** `Cargo.toml` / `Cargo.lock` are `0.5.1`;
  `research/sealed/frozen.json` (`3ffec918…`) pins the 0.5.1 release binaries
  (`emit` `1c6bb2ec…`, `emit_x86` `d5377018…`), `cargo_lock` `ceea1699…`; authenticity is
  `yes=21 no=0 unknown=0 overall=yes`; the x86 triple-P521 fixture is re-admitted under the new
  freeze; the lib suite is 867/867, `tools_arith_derive` 154/154, `evidence_lifecycle` 22/22.

## 1. Why a patch release

The crates.io page for `0.5.0` is immutable and still renders the stale `Pass@1` label from the
README that was packaged into that tarball. The GitHub README at HEAD has already been corrected to
say **accepted in development mode (unlimited checker iterations)** and to state the headline split
as **212 generated + 44 transplanted**. The only way to carry that correction onto crates.io is a
new version, so this release is version-only: `0.5.0 → 0.5.1`, no code or proof change.

The `CHANGELOG.md` entry added for `0.5.1` records exactly: the corrected README label
(`Pass@1` → accepted in development mode), the headline split (212 generated + 44 transplanted), and
that no code or proof changed.

## 2. Version bump

```console
$ git --no-pager diff -- Cargo.toml Cargo.lock
@@ Cargo.toml @@
-version = "0.5.0"
+version = "0.5.1"
@@ Cargo.lock @@
 name = "tekmerion"
-version = "0.5.0"
+version = "0.5.1"
```

## 3. Resource preconditions

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          32           0          32          66
Swap:            125          15         110
```

Available memory 66 GB (above 3 × the 12 G proof/build cap). `df -h /mnt/1tb_kingston` reported
100 GB available (above the 3 GB floor). The release build ran under `tools/cap.sh 12G`; the tests
and the madd controls under `tools/cap.sh 8G`.

## 4. Release build at 0.5.1

```console
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
   Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 18.23s
cap.sh: group=2202991 rc=0 sampled_group_peak_rss_kb=2282244 max_process_vmhwm_kb=2280708
```

`rc=0`; the cap did not fire (sampled group peak ≈ 2.28 GB, under 12 G). Both binaries are newer
than the newest source file, so the pins cover the current code:

```console
$ stat -c '%s %y %n' target/release/emit target/release/emit_x86
6229176 2026-12-10 18:25:09.667115057 +0000 target/release/emit
6246664 2026-12-10 18:25:09.667115057 +0000 target/release/emit_x86

$ find src -type f -printf '%TY-%Tm-%Td %TH:%TM:%TS %p\n' | sort | tail -1
2026-12-10 18:17:08.9810919810 src/tools/arith_derive/lift.rs
```

`18:25:09` > `18:17:08`, so the pins cover the current code.

```console
$ sha256sum Cargo.lock
ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3  Cargo.lock
$ stat -c '%s %n' Cargo.lock
2392 Cargo.lock
```

## 5. Archive the superseded descriptor

```console
$ cp research/sealed/frozen.json research/sealed/frozen-superseded-080f34e.json
$ cmp research/sealed/frozen.json research/sealed/frozen-superseded-080f34e.json && echo CMP_IDENTICAL
CMP_IDENTICAL
$ sha256sum research/sealed/frozen.json research/sealed/frozen-superseded-080f34e.json
080f34e0549925f8c3d73b91437ce82c65e70ae945cdd4fdd689e642c40d3f3e  research/sealed/frozen.json
080f34e0549925f8c3d73b91437ce82c65e70ae945cdd4fdd689e642c40d3f3e  research/sealed/frozen-superseded-080f34e.json
```

The archived descriptor is byte-identical. It pins the pre-bump (0.5.0) identity:

| field | superseded descriptor (`080f34e0…`) |
|---|---|
| descriptor SHA-256 | `080f34e0549925f8c3d73b91437ce82c65e70ae945cdd4fdd689e642c40d3f3e` |
| `cargo_lock` | `342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1` (2392 B) |
| `emit` | 6216536 B, `f701d48451874434a7992fa18a0fd6cbe762bfa827c68024271b56b295ccf72c` |
| `emit_x86` | 6234072 B, `0a1b72f0d268f6d2b839e10fcc1fa43fe82240283422e2f0f7fa6a6bb1baabed` |
| `tekmerion` in closure | `0.5.0` |
| `manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` |

## 6. Re-freeze twice and compare

```console
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-regen-051.json
freeze_sealed_engine: wrote /tmp/frozen-regen-051.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen-regen-051.json && echo CMP_IDENTICAL
CMP_IDENTICAL
$ sha256sum research/sealed/frozen.json /tmp/frozen-regen-051.json
3ffec9187c250c8082780919484a99a4060633969fc963e4f6a41c6dbb798b86  research/sealed/frozen.json
3ffec9187c250c8082780919484a99a4060633969fc963e4f6a41c6dbb798b86  /tmp/frozen-regen-051.json
```

The producer is deterministic: two runs are byte-identical. New pins:

| field | value |
|---|---|
| descriptor SHA-256 | `3ffec9187c250c8082780919484a99a4060633969fc963e4f6a41c6dbb798b86` |
| `cargo_lock` | `ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3` (2392 B) |
| `emit` | 6229176 B, `1c6bb2ec49b0ab6adee6c189b5bec19768df6f59385201f2ce42b936512be134` |
| `emit_x86` | 6246664 B, `d5377018ff2f91093ddd27abe9cfe7d7de1311b9c83f95dd815000f1af458108` |
| `engine_profile` | `release` |
| `manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` (unchanged) |
| `dependency_count` | 11 (unchanged) |
| `toolchain` | `rustc 1.98.0 (88d9e12ae 2026-08-18)`, `ocaml 5.4.0` |

A structural diff of the two descriptors touches exactly three fields: `cargo_lock`,
`engine_binaries`, and `dependency_closure` — and within the closure only `tekmerion`
`0.5.0 → 0.5.1` changes. The 11-package closure, the target manifest, the kernel scripts, the HOL
entry/library and the toolchain are unchanged.

## 7. Authenticity after re-freeze

```console
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
RC=0
```

All 21 recorded artifacts authenticate against the new descriptor.

## 8. Re-adjudicate the affected fixture under the new freeze

```console
$ tools/cap.sh --timeout 2400 12G -- python3 tools/re_adjudicate.py \
    --tasks x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT \
    --current-artifact --out-dir research/axis-a/observations
  bound_observation x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
    K_proof c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3
    K_construction 47d18cdf7ecd9474717be2525d0e1552b4170623e96fd6b3e4f216381c107b36
    K_observation b5838b86fb4645078c627c81bec5efd1f7276bfa61197937b5c86c16922b64a0
    engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
  admitted 1
=== summary
admitted x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
this_run 1
index processed 256 admitted 222 refused 34
wrote research/axis-a/observations/index.json
cap.sh: group=2206762 rc=1 sampled_group_peak_rss_kb=229188 max_process_vmhwm_kb=197328
```

The `cap.sh rc=1` is the driver's index-wide exit rule (`0 if refused == 0`), not this task: the
pre-existing index carries 34 historical refusals (33 `capture-refused`, 1
`no-audited-answer-identity` for `x86.bignum_madd.BIGNUM_MADD_CORRECT`). The fixture's own admission
is clean:

```console
$ python3 tools/evidence_dimensions.py --admit-observation \
    research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json
bound_observation x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
  K_proof c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3
  K_construction 47d18cdf7ecd9474717be2525d0e1552b4170623e96fd6b3e4f216381c107b36
  K_observation b5838b86fb4645078c627c81bec5efd1f7276bfa61197937b5c86c16922b64a0
  engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
admitted 1
RC=0
```

### 8.1 New observation identity

The rewritten `observation.json` is bound to the new freeze, and the verdict is closed:

| field | value |
|---|---|
| `engine.doc.cargo_lock` | `ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3` |
| `engine.doc.dependency_closure` | 11 packages, `tekmerion 0.5.1` |
| `engine.identity_sha256` | `7e2206fa750cfc27378cea8517f4b1fa58b434c41f0ce3ea6d51a597979941aa` |
| `kernel.identity_sha256` | `1ec92be247cfe39ab6ae3d32391e8672c3ef2cd345846aa73ab96e04cf288ebd` |
| `K_proof` | `c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3` (unchanged) |
| `K_construction` | `47d18cdf7ecd9474717be2525d0e1552b4170623e96fd6b3e4f216381c107b36` |
| `K_observation` | `b5838b86fb4645078c627c81bec5efd1f7276bfa61197937b5c86c16922b64a0` |
| `kernel_exit` / `adjudicator_exit` | `0` / `0` |
| `nhyps` / `nfrees` / `axiom_mask_ids` | `0` / `0` / `[1, 2, 3]` |
| `verdict.conclusion_sha256` | `c3304c76cfa9ec65950c588fe437b65bc01738f78a1ec502030a7545c4188a0e` |
| `verdict.object_sha256` | `e9f9da2a044c3e5c0b37394048f6f8760d578833bbde24c8734e6de2b7a756dc` |
| `observation.answer_sha256` | `4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404` (`certificate_origin: audited`) |
| `transcript.sha256` / `.bytes` | `138d26da6799753d378ddc8a3b3b85b238229bd4b383c11a18852de41ee0a805` / 790033 |
| `resource.peak.max_process_vmhwm_kb` | 1469368 |

`K_proof` is unchanged from the 0.5.0 observation: the proof bytes are identical, so a
version-only engine change does not alter the proof identity. `K_construction` and `K_observation`
change because they bind the engine identity, whose `cargo_lock` digest moved. The emission
reproduced the audited answer byte-for-byte, so `certificate_origin` is `"audited"`.

## 9. Controls

```console
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 867 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=2219808 rc=0 sampled_group_peak_rss_kb=3161700 max_process_vmhwm_kb=3239040

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 154 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
cap.sh: group=2221711 rc=0 sampled_group_peak_rss_kb=11132928 max_process_vmhwm_kb=3577368

$ tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.68s
cap.sh: group=2229073 rc=0 sampled_group_peak_rss_kb=308396 max_process_vmhwm_kb=302360
```

All three suites pass with `rc=0`. The `tools_arith_derive` wrapper reports a sampled group peak of
11.13 GB even though no single process exceeded the 8 G `RLIMIT_AS` limit (`max_process_vmhwm_kb`
3.58 GB); the cap did not fire and the suite passed. This is recorded verbatim rather than rounded.

Madd byte controls with the freshly built release engine:

```console
$ tools/cap.sh 8G -- target/release/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out /tmp/t11857-arm.answer
wrote /tmp/t11857-arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=2229309 rc=0 sampled_group_peak_rss_kb=69160 max_process_vmhwm_kb=75340
$ sha256sum /tmp/t11857-arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  /tmp/t11857-arm.answer

$ tools/cap.sh 8G -- target/release/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out /tmp/t11857-x86.answer
wrote /tmp/t11857-x86.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2229341 rc=0 sampled_group_peak_rss_kb=69748 max_process_vmhwm_kb=76164
$ sha256sum /tmp/t11857-x86.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/t11857-x86.answer
```

ARM is unchanged at **123568 B / `3bee1769…`**; x86 madd is unchanged at **169177 B /
`ac6c4c0e…`**. Neither answer changed under the version-only bump.

## 10. Scope of what this receipt asserts

- **README-only.** The only user-visible change is the corrected README label and the explicit
  headline split. `src/**`, the kernel, the proofs, the target manifest and every published count
  are unchanged from `0.5.0`. The `0.5.1` bump changes `Cargo.toml` / `Cargo.lock` and therefore
  the freeze identity; it changes no behaviour, which the 867 lib tests, 154 `tools_arith_derive`
  tests, 22 lifecycle tests and the byte-identical madd answers demonstrate.
- **Historical results stay bound to the archived descriptor.**
  `research/sealed/frozen-superseded-080f34e.json` (`080f34e0…`, `cargo_lock` `342dac90…`) is the
  descriptor under which the prior captures were obtained. This receipt does not rewrite that
  binding, does not re-adjudicate the 221 other historical observations, and does not delete the
  archived bytes.
- **The new descriptor governs new captures.** `research/sealed/frozen.json` (`3ffec918…`,
  `cargo_lock` `ceea1699…`, `tekmerion 0.5.1`) is the identity used for captures made from this
  point, including the fixture re-admitted in §8.
- **Strict admission of the x86 `madd` artifact is still outstanding.** The index's single
  `no-audited-answer-identity` refusal is `x86.bignum_madd.BIGNUM_MADD_CORRECT`; this receipt does
  **not** claim that result. Nothing here enlarges or alters a published count.
- This is a freeze/identity record. It reports no proof. It retains `egress: unverified`: the file
  can pin the bytes but cannot prove where they were sent.

## 11. Working-tree change set

Only the version bump, the `0.5.1` changelog entry, the re-frozen descriptor, the archived
superseded descriptor, the re-adjudicated fixture and index, and this receipt change. No `src/**`,
no kernel, no `tools/*.ml`, no `TODO.md`, `CLAIMS.md` or existing receipt is touched.

```console
$ git --no-optional-locks status --short
 M CHANGELOG.md
 M Cargo.lock
 M Cargo.toml
 M research/axis-a/observations/index.json
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/capture.log.gz
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/run/manifest.attempt1.txt
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/run/manifest.txt
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/verdict.transcript.gz
 M research/sealed/frozen.json
?? research/sealed/frozen-superseded-080f34e.json
?? research/receipts/xcii452-release-0.5.1.md
```

```console
$ git --no-optional-locks diff --stat
 CHANGELOG.md                                                    |   5 ++++
 Cargo.lock                                                      |   2 +-
 Cargo.toml                                                      |   2 +-
 research/axis-a/observations/index.json                         |  19 ++++++------
 .../capture.log.gz                                              | Bin 100788 -> 100818 bytes
 .../observation.json                                            |  44 ++++++++++++++--------------
 .../run/manifest.attempt1.txt                                   |   2 +-
 .../run/manifest.txt                                            |   2 +-
 .../verdict.transcript.gz                                       | Bin 50006 -> 50041 bytes
 research/sealed/frozen.json                                     |  12 ++++----
 10 files changed, 47 insertions(+), 41 deletions(-)
```
