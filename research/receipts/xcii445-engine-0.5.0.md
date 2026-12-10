# XCII.445 — Re-minting the sealed engine freeze at 0.5.0

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `a67d06ccc48c5aaea1cad41d4faf92b23356f1bf`. Working tree was clean at
  dispatch; `Cargo.toml` / `Cargo.lock` were already `0.5.0` at HEAD.
- **Task:** re-mint the sealed-engine freeze after the 0.5.0 version bump, archive the superseded
  descriptor byte-for-byte, rebuild the release engine at 0.5.0, re-freeze deterministically,
  verify authenticity, re-adjudicate the affected x86 fixture under the new freeze, and run the
  lifecycle tests.
- **Decision (recorded, not silent):** the 0.5.0 bump changed `Cargo.lock`, which is part of the
  frozen engine identity, so the freeze **must** be re-minted. The old descriptor is preserved as
  `research/sealed/frozen-superseded-81691c7.json`; **historical results stay bound to that
  archived descriptor**, and the new descriptor governs **new** captures only. This follows the
  convention established by `research/receipts/xcii370-go-freeze-decision.md`: archive byte-for-byte,
  re-freeze with the producer `tools/freeze_sealed_engine.py`, never hand-edit the JSON.
- **Result in one line:** `research/sealed/frozen.json` now pins the 0.5.0 release binaries
  (`emit` `f701d484…`, `emit_x86` `0a1b72f0…`), `cargo_lock` `342dac90…`; the
  `frozen_authenticity` line is `yes=21 no=0 unknown=0 overall=yes`; the x86 triple-P521 fixture is
  re-admitted under the new freeze; `evidence_lifecycle` is 22/22.

## 1. Resource preconditions

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          44           9           0          70          80
Swap:            125          13         111
```

Available memory 80 GB (above 3 × the 12 G proof/build cap). `df -h /mnt/1tb_kingston` reported
106 GB available (above the 3 GB floor). The release build ran under `tools/cap.sh 12G`; the tests
under `tools/cap.sh 8G`.

## 2. Archive the superseded descriptor

```console
$ cp research/sealed/frozen.json research/sealed/frozen-superseded-81691c7.json
$ cmp research/sealed/frozen.json research/sealed/frozen-superseded-81691c7.json && echo CMP_IDENTICAL
CMP_IDENTICAL
$ sha256sum research/sealed/frozen.json research/sealed/frozen-superseded-81691c7.json
81691c74b7d2962958f6e911b933125f304576c0beb5946d60ccc09f673dc77e  research/sealed/frozen.json
81691c74b7d2962958f6e911b933125f304576c0beb5946d60ccc09f673dc77e  research/sealed/frozen-superseded-81691c7.json
```

The archived descriptor is byte-identical (same SHA-256). It pins the pre-bump identity:

| field | superseded descriptor |
|---|---|
| descriptor SHA-256 | `81691c74b7d2962958f6e911b933125f304576c0beb5946d60ccc09f673dc77e` |
| `cargo_lock` | `d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a` |
| `emit` | 5805728 B, `b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8` |
| `emit_x86` | 5685688 B, `1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6` |
| `tekmerion` in closure | `0.4.1` |
| `manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` |

## 3. Release build at 0.5.0

```console
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
   Compiling tekmerion v0.5.0 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 18.17s
cap.sh: group=2101776 rc=0 sampled_group_peak_rss_kb=2188524 max_process_vmhwm_kb=2202112
```

`rc=0`; the cap did not fire (sampled group peak ≈ 2.19 GB, under 12 G). Both binaries are newer
than the newest source file, so the pins cover the current code:

```console
$ stat -c '%s %y %n' target/release/emit target/release/emit_x86
6216536 2026-12-10 17:27:05.890829414 +0000 target/release/emit
6234072 2026-12-10 17:27:05.890829414 +0000 target/release/emit_x86

$ find src -type f -printf '%TY-%Tm-%Td %TH:%TM:%TS %p\n' | sort | tail -1
2026-12-10 16:21:11.5044013220 src/tools/arith_derive/pass_close.rs
```

## 4. Re-freeze twice and compare

```console
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-regen-050.json
freeze_sealed_engine: wrote /tmp/frozen-regen-050.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen-regen-050.json && echo CMP_IDENTICAL
CMP_IDENTICAL
$ sha256sum research/sealed/frozen.json /tmp/frozen-regen-050.json
080f34e0549925f8c3d73b91437ce82c65e70ae945cdd4fdd689e642c40d3f3e  research/sealed/frozen.json
080f34e0549925f8c3d73b91437ce82c65e70ae945cdd4fdd689e642c40d3f3e  /tmp/frozen-regen-050.json
```

The producer is deterministic: two runs are byte-identical. New pins:

| field | value |
|---|---|
| descriptor SHA-256 | `080f34e0549925f8c3d73b91437ce82c65e70ae945cdd4fdd689e642c40d3f3e` |
| `cargo_lock` | `342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1` (2392 B) |
| `emit` | 6216536 B, `f701d48451874434a7992fa18a0fd6cbe762bfa827c68024271b56b295ccf72c` |
| `emit_x86` | 6234072 B, `0a1b72f0d268f6d2b839e10fcc1fa43fe82240283422e2f0f7fa6a6bb1baabed` |
| `engine_profile` | `release` |
| `manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` (unchanged) |
| `dependency_count` | 11 (unchanged) |
| `toolchain` | `rustc 1.98.0 (88d9e12ae 2026-08-18)`, `ocaml 5.4.0` |

The descriptor diff against the archived one touches exactly three fields: `cargo_lock`,
`engine_binaries`, and `dependency_closure` — and within the closure only `tekmerion`
`0.4.1 → 0.5.0` changes. The 11-package closure, the target manifest, the kernel scripts, the HOL
entry/library and the toolchain are unchanged.

## 5. Authenticity after re-freeze

```console
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
RC=0
```

All 21 recorded artifacts authenticate against the new descriptor.

## 6. Re-adjudicate the affected fixture under the new freeze

Command (as specified):

```console
$ tools/cap.sh --timeout 2400 12G -- python3 tools/re_adjudicate.py \
    --tasks x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT \
    --current-artifact --out-dir research/axis-a/observations
```

### 6.1 The known `record` shadowing bug fires (reproduced)

The pre-existing observation bound the old `cargo_lock` (`d363bbf7…`), so it no longer admits
against the new freeze (`engine.cargo_lock-disagrees-with-freeze`), and the driver correctly fell
through to a fresh capture. The capture succeeded and self-admitted, but the driver then crashed
because `main()` shadowed its own `record()` function:

```console
=== x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
  $ /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT --arch x86 --statement research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/statement.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen --answer research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/answer.fed --cap 12G --timeout 1800 --workdir /mnt/1tb_kingston/Tekmerion/.bench/x364/capture/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT
  bound_observation x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
    K_proof c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3
    K_construction c7263eed45e22a3fc541146dabd44e5cb8d61389c260d7a5638bb5a4615f26ea
    K_observation d7d87c9570bf5d92089b025c71619231d74c7813de59e6b2d192204411c35125
    engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
  admitted 1
Traceback (most recent call last):
  File "/mnt/1tb_kingston/Tekmerion/tools/re_adjudicate.py", line 1078, in <module>
    sys.exit(main(sys.argv[1:]))
             ~~~~^^^^^^^^^^^^^^
  File "/mnt/1tb_kingston/Tekmerion/tools/re_adjudicate.py", line 1063, in main
    record(capture_task(task, args, inputs, args.out_dir))
    ~~~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
TypeError: 'dict' object is not callable
cap.sh: group=2102377 rc=1 sampled_group_peak_rss_kb=125372 max_process_vmhwm_kb=190232
```

Root cause: at `if not args.force and os.path.isfile(observation_path):`, the local variable
`record = peek_observation(observation_path) or {}` rebound the `record` **function** to a dict, so
the later `record(capture_task(...))` call failed. This blocked the successful path (it prevented
the index from being written and returned a nonzero status), so a **minimal** fix was applied.

### 6.2 Minimal fix (diff)

Only the shadowing local variable is renamed; no logic, capture or admission behaviour changes.

```console
$ git --no-pager diff -- tools/re_adjudicate.py
@@ -1035,7 +1035,7 @@ def main(argv):
         observation_path = os.path.join(args.out_dir, slug(task), "observation.json")
         if not args.force and os.path.isfile(observation_path):
             rc, out = admit(observation_path)
-            record = peek_observation(observation_path) or {}
+            existing = peek_observation(observation_path) or {}
             if rc == 0:
                 print(f"  admitted (existing record) {task}")
                 record(
@@ -1043,11 +1043,11 @@ def main(argv):
                         "task": task,
                         "status": "admitted",
                         "observation": rel(observation_path),
-                        "transcript_sha256": (record.get("transcript") or {}).get("sha256"),
-                        "transcript_bytes": (record.get("transcript") or {}).get("bytes"),
-                        "K_proof": (record.get("keys") or {}).get("K_proof"),
-                        "K_observation": (record.get("keys") or {}).get("K_observation"),
-                        "peak": (record.get("resource") or {}).get("peak"),
+                        "transcript_sha256": (existing.get("transcript") or {}).get("sha256"),
+                        "transcript_bytes": (existing.get("transcript") or {}).get("bytes"),
+                        "K_proof": (existing.get("keys") or {}).get("K_proof"),
+                        "K_observation": (existing.get("keys") or {}).get("K_observation"),
+                        "peak": (existing.get("resource") or {}).get("peak"),
                         "admission": out.strip(),
                     }
                 )
```

### 6.3 Re-run after the fix (fixture admitted)

```console
$ tools/cap.sh --timeout 2400 12G -- python3 tools/re_adjudicate.py \
    --tasks x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT \
    --current-artifact --out-dir research/axis-a/observations
=== x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
  admitted (existing record) x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
=== summary
admitted x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
this_run 1
index processed 256 admitted 222 refused 34
wrote research/axis-a/observations/index.json
cap.sh: group=2115511 rc=1 sampled_group_peak_rss_kb=26068 max_process_vmhwm_kb=28664
```

The `cap.sh rc=1` reflects the driver's index-wide exit rule (`0 if refused == 0`), not this task:
the pre-existing index carries 34 historical refusals (33 `capture-refused`, 1
`no-audited-answer-identity` for `x86.bignum_madd.BIGNUM_MADD_CORRECT`). The fixture's own admission
is clean (below, `RC=0`).

```console
$ python3 tools/evidence_dimensions.py --admit-observation \
    research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json
bound_observation x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
  K_proof c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3
  K_construction c7263eed45e22a3fc541146dabd44e5cb8d61389c260d7a5638bb5a4615f26ea
  K_observation d7d87c9570bf5d92089b025c71619231d74c7813de59e6b2d192204411c35125
  engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
admitted 1
RC=0
```

### 6.4 New observation identity

The re-written `observation.json` is bound to the new freeze, and the verdict is closed:

| field | value |
|---|---|
| `engine.doc.cargo_lock` | `342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1` |
| `engine.doc.dependency_closure` | 11 packages, `tekmerion 0.5.0` |
| `engine.identity_sha256` | `1d0006c68b3386b9ec17a3f426af8084ac0c096537f02fa732f2f3f42c556546` |
| `kernel.identity_sha256` | `1ec92be247cfe39ab6ae3d32391e8672c3ef2cd345846aa73ab96e04cf288ebd` |
| `K_proof` | `c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3` (unchanged) |
| `K_construction` | `c7263eed45e22a3fc541146dabd44e5cb8d61389c260d7a5638bb5a4615f26ea` |
| `K_observation` | `d7d87c9570bf5d92089b025c71619231d74c7813de59e6b2d192204411c35125` |
| `kernel_exit` / `adjudicator_exit` | `0` / `0` |
| `nhyps` / `nfrees` / `axiom_mask_ids` | `0` / `0` / `[1, 2, 3]` |
| `verdict.conclusion_sha256` | `c3304c76cfa9ec65950c588fe437b65bc01738f78a1ec502030a7545c4188a0e` |
| `verdict.object_sha256` | `e9f9da2a044c3e5c0b37394048f6f8760d578833bbde24c8734e6de2b7a756dc` |
| `answer_sha256` | `4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404` (audited) |
| `transcript.sha256` / `.bytes` | `5931c88701a0d648563e7914595d463b127b104633d3813ed00e17b3a981ddeb` / 790010 |
| `resource.peak.max_process_vmhwm_kb` | 1458060 |

`K_proof` is unchanged from the pre-bump observation: the proof bytes are identical, so a
version-only engine change does not alter the proof identity. The emission reproduced the audited
answer byte-for-byte, so `certificate_origin` is `"audited"`.

## 7. Lifecycle tests

```console
$ tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
     Running tests/evidence_lifecycle.rs (target/debug/deps/evidence_lifecycle-22b15688187f9a11)

running 22 tests
test the_hand_choices_tool_counts_the_routine_specific_closing ... ok
test a_forged_zero_with_a_routine_specific_text_is_refused_by_name ... ok
test an_inventory_entry_without_a_source_pointer_is_refused ... ok
test a_general_template_proven_on_another_routine_does_not_add_to_the_count ... ok
test an_event_whose_artifact_digest_disagrees_with_its_receipt_is_refused ... ok
test a_construction_record_with_bad_evidence_is_refused ... ok
test a_promotion_without_cited_evidence_is_refused ... ok
test a_lifecycle_event_with_a_wrong_artifact_digest_is_refused ... ok
test an_illegal_lifecycle_transition_is_refused ... ok
test a_fabricated_policy_promotion_is_refused ... ok
test a_synthetic_no_to_yes_promotion_is_refused ... ok
test the_hand_guided_construction_record_is_valid ... ok
test the_real_event_stream_leaves_bignum_madd_accepted ... ok
test the_repeated_lifecycle_ends_superseded ... ok
test two_artifacts_of_the_same_task_keep_separate_state ... ok
test the_evidence_bundle_is_attached_and_a_tampered_file_is_refused ... ok
test a_genuine_promotion_with_a_bound_observation_passes ... ok
test the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair ... ok
test the_256th_row_keeps_historical_and_strict_assessments ... ok
test regenerated_dimensions_reproduce_the_hand_guided_row ... ok
test a_strict_change_does_not_alter_the_historical_assessment ... ok
test the_schema_refuses_admitted_without_an_admission_record ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.63s

cap.sh: group=2115588 rc=0 sampled_group_peak_rss_kb=137012 max_process_vmhwm_kb=50280
```

22 passed, 0 failed, `rc=0`. The historical-vs-new-freeze scoping was **not** forced by this suite:
no test failure required re-adjudicating the historical set.

## 8. Scope of what this receipt asserts

- **Version-only engine change.** The 0.5.0 bump changed `Cargo.lock`; the engine binaries were
  rebuilt at 0.5.0 (`emit` `f701d484…`, `emit_x86` `0a1b72f0…`). The dependency **closure is
  unchanged**: the same 11 packages, with only `tekmerion` moving `0.4.1 → 0.5.0`. No source
  behaviour, kernel script, HOL image or target manifest changed.
- **Historical results stay bound to the archived descriptor.**
  `research/sealed/frozen-superseded-81691c7.json` (`81691c74…`, `cargo_lock` `d363bbf7…`) is the
  descriptor under which the prior captures were obtained. This receipt does not rewrite that
  binding, does not re-adjudicate the 221 historical observations, and does not delete the archived
  bytes. At the time of writing, 221 observation records still bind `d363bbf7…`; 1 (this fixture)
  binds `342dac90…`.
- **The new descriptor governs new captures.** `research/sealed/frozen.json` (`080f34e0…`) is the
  identity used for captures made from this point, including the fixture re-admitted in §6.
- **Strict admission of the x86 `madd` artifact is still outstanding.** The index's single
  `no-audited-answer-identity` refusal is
  `x86.bignum_madd.BIGNUM_MADD_CORRECT`; this receipt does **not** claim that result. Nothing here
  enlarges or alters a published count.
- This is a freeze/identity record. It reports no proof. It retains `egress: unverified`: the file
  can pin the bytes but cannot prove where they were sent.

## 9. Working-tree change set

Only the re-frozen descriptor, the archived superseded descriptor, the re-adjudicated fixture and
index, the minimal `re_adjudicate.py` fix, and this receipt change. No `src/**`, no kernel, no
`tools/*.ml`, no `TODO.md`, `CLAIMS.md` or existing receipt is touched.

```console
$ git --no-optional-locks status --short
 M research/axis-a/observations/index.json
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/capture.log.gz
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/emit.log
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/run/manifest.attempt1.txt
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/run/manifest.txt
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/verdict.transcript.gz
 M research/sealed/frozen.json
 M tools/re_adjudicate.py
?? research/sealed/frozen-superseded-81691c7.json
```

```console
$ git --no-optional-locks diff --stat
 research/axis-a/observations/index.json                         |  20 +++---
 .../capture.log.gz                                              | Bin 100772 -> 100788 bytes
 .../emit.log                                                    |   4 +-
 .../observation.json                                            | 102 +++++++++++++++++++++-------
 .../run/manifest.attempt1.txt                                   |   2 +-
 .../run/manifest.txt                                            |   2 +-
 .../verdict.transcript.gz                                       | Bin 50011 -> 50006 bytes
 research/sealed/frozen.json                                     |  12 ++--
 tools/re_adjudicate.py                                          |  12 ++--
 9 files changed, 105 insertions(+), 49 deletions(-)
```

(`Cargo.toml` and `Cargo.lock` are unmodified relative to HEAD; they were already `0.5.0`.)
