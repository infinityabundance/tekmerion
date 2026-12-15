# XCII.641 — first preregistered jailed reserve run: spend, c132341 refreeze, preflight OK, 4/4 refused (T11.105.14, P0)

Task **T11.105.14 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `c132341557ff25976e922e9b252c1f82b5a6abd1` at dispatch. No commit, push, branch switch,
or tag was created. Changes are left in the working tree for the orchestrator.

**Result in one line:** preflight **OK** (all 5 gates, under the recorded
`publicly-enumerated-reserve` relaxation), jailed reserve run completed with **0 proved,
4 refused, 0 crashed** (all 4 exit 1; no answer files emitted), no kernel check run.

## 0. Resource record

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          40          59           1          27          84
Swap:            125          44          81
```

`free -g` immediately before the jailed run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          41          73           1          13          84
Swap:            125          44          81
```

Available RAM (84 GB) was ≥ 3× every cap used (8G builds/preflight, 6G bench). Disk
`df -h .` at dispatch: `/dev/nvme0n1p1 1.3T 1.2T 63G 96% /mnt/1tb_kingston`. No network was
used. No HOL process was run.

Every `cap.sh:` line printed in this task, verbatim:

```
cap.sh: group=3862713 rc=0 sampled_group_peak_rss_kb=2179788 max_process_vmhwm_kb=2173996
cap.sh: group=3864569 rc=0 sampled_group_peak_rss_kb=2193828 max_process_vmhwm_kb=2173940
cap.sh: group=3866246 rc=0 sampled_group_peak_rss_kb=25044 max_process_vmhwm_kb=0
cap.sh: group=3866296 rc=0 sampled_group_peak_rss_kb=20752 max_process_vmhwm_kb=22780
cap.sh: group=3866336 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3866492 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3866524 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3866665 rc=0 sampled_group_peak_rss_kb=24544 max_process_vmhwm_kb=25084
cap.sh: group=3866831 rc=0 sampled_group_peak_rss_kb=17340 max_process_vmhwm_kb=6692
cap.sh: group=3867300 rc=0 sampled_group_peak_rss_kb=24492 max_process_vmhwm_kb=25400
```

Mapping, in order:

1. `tools/repro_build.sh` build a (`cargo build --locked --offline --profile release --bin emit --bin emit_x86`, `rc=0`)
2. `tools/repro_build.sh` build b (same, `rc=0`)
3. `tools/cap.sh --timeout 1800 8G -- cargo build --locked --offline --release --bin guard` (`rc=0`, up to date)
4. `tools/cap.sh --timeout 300 8G -- python3 tools/freeze_sealed_engine.py --out research/sealed/reserve1/frozen.json` (`rc=0`)
5. `tools/cap.sh --timeout 300 8G -- python3 research/sealed/population2/build_artifacts.py --dir research/sealed/reserve1 manifest` (`rc=0`)
6. `tools/cap.sh --timeout 300 8G -- target/release/guard --attest ...` (`rc=0`)
7. `tools/cap.sh --timeout 300 8G -- target/release/guard --verify-attestation ...` (`rc=0`)
8. outer `tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py ...` (`rc=0`)
9. nested `cap.sh` line inside the preflight `jail_selftest` gate (`tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh`, `rc=0`)
10. `tools/cap.sh --timeout 1800 6G -- python3 tools/sealed_bench.py ...` (`rc=0`)

No cap fired (all rc are process exits, not memory kills).

## 1. Selection rule and the 4 preregistered ids (unchanged)

Rule written before any engine run in `research/sealed/reserve1/preregistration.json`
(`select_reserve1.py`): read the sorted task list of the original 40-task protected,
development-excluded evaluation reserve (`research/axis-a/sealed-reserve.json`, v1), take
the **first 2 ids prefixed `arm.` and the first 2 ids prefixed `x86.`** (4 targets, 2 per
architecture), sort the four by task id. The selection rule, targets, queries and the 4 ids
were kept unchanged; the preregistered task-id relaxation `publicly-enumerated-reserve`
covering these exact 4 ids was kept unchanged.

Selected (verbatim):

```
arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT   arch=arm  op=deamont    family=p256
arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT         arch=arm  op=emontredc  family=
x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT           arch=x86  op=amontmul   family=
x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT         arch=x86  op=cmul       family=p256
```

The blindness check output `research/sealed/reserve1/blindness-check-prefreeze.txt` (sha256
`f2c348a6c635d32e6db1d73db896302236c73dbabf3e28c4a4209e5cc5a39b09`) is unchanged: the
reserve is publicly enumerated and all 4 selected ids/op tokens are named under
`research/receipts/**`. Preflight blindness is therefore OK **only** under the recorded
task-id and op-level relaxations.

## 2. Spend / archive (applied)

- Original v1 reserve archived **byte-identically** (`cmp` verified):
  - `research/axis-a/sealed-reserve-v1.json` — file sha256
    `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`, size 40,
    task-list sha256 `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`.
  - `research/axis-a/sealed-reserve-v1.json.ots` — sha256
    `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304` (copy of the
    original `research/axis-a/sealed-reserve.json.ots`, same sha256).
- Active `research/axis-a/sealed-reserve.json` now has the remaining **36** ids (same
  schema/seed/algorithm/filter; recomputed `size` and task-list `sha256`; `generated_for`
  and `note` updated to name the v1 archive/OTS, the 4 spent ids and the reserve1 run):
  - file sha256 `8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7`
  - task-list sha256 `56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`
  - size 36 (matches the task-list digest predicted in XCII.639 §2).
- Spent record `research/axis-a/sealed-reserve-spent.json` (sha256
  `faabcd066da9a315678c4eb56df11a0398f7d350a43fc530f6c70691b65ced7c`) records the original
  file/task-list digests, the 4 spent ids in a `spent` object, the v1 archive/OTS digests,
  the active 36-task digests, the preregistration path and the reserve1 run label
  (`xcii641 / T11.105.14`).
- `research/axis-a/sealed-reserve.md` updated to the 36 active ids + spend/archive details
  (sha256 `8a30afba5b0193c0874f1dfc6df55fc65ea6c9475f23767c929ce81e01c20253`).

## 3. Refreeze at immutable commit `c132341…`

### Reproducible release build (`tools/repro_build.sh`)

```
REPRO_WORKDIR=/mnt/1tb_kingston/Tekmerion/.bench/xcii641/repro-build tools/repro_build.sh
--- emit ---
  build_a sha256=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 bytes=5864040
  build_b sha256=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 bytes=5864040
  REPRODUCIBLE sha256=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 bytes=5864040
--- emit_x86 ---
  build_a sha256=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85 bytes=5955968
  build_b sha256=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85 bytes=5955968
  REPRODUCIBLE sha256=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85 bytes=5955968
repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)
repro_rc=0
```

Installed over `target/release/{emit,emit_x86}` (`cmp` against both builds identical). The
`guard` release binary was built at the same clean tree (cargo reported up to date;
`rc=0`). Current `target/release` digests:

```
09617d1aab49d671d238a86c30c0516440c93b82a8c5617dbfd7adb441777971  target/release/guard
faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72  target/release/emit
86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85  target/release/emit_x86
```

Engine descriptor regenerated at `c132341…`:

```
freeze_sealed_engine: wrote research/sealed/reserve1/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
```

Harness manifest regenerated unchanged (4 tasks, sha256
`850cec605ae9052e141a18e61247b55c270713786ce29562b6c2d70b315aee8b`); the jail manifest
was rebuilt from it with `sealed_guard.freeze_tag = c132341…`
(`6d9b76b47051989e468baf936bd5cd19ac6263233c8035385b78fa5d6728f659`). The guard manifest
(`3d61b3aeea7dbe97ed26228428af3fd9826f0ad8327e32df4a5607d382530d19`) was updated only in
`freeze_commit`/`freeze_tag`/`note` (sealed_ids unchanged).

### Freeze attestation (`guard --attest`, clean `tools/` and `src/`)

```
$ target/release/guard --attest \
    --sealed-manifest research/sealed/reserve1/guard-manifest.json \
    --freeze-tag c132341557ff25976e922e9b252c1f82b5a6abd1 \
    --population-manifest research/sealed/reserve1/harness-manifest-jail.json \
    --attestation-out research/sealed/reserve1/freeze-attestation.json \
    --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=research/sealed/reserve1/freeze-attestation.json manifest_sha256=3d61b3aeea7dbe97ed26228428af3fd9826f0ad8327e32df4a5607d382530d19 freeze_tag=c132341557ff25976e922e9b252c1f82b5a6abd1 freeze_commit=c132341557ff25976e922e9b252c1f82b5a6abd1 source_commit=c132341557ff25976e922e9b252c1f82b5a6abd1 tools_tree_digest=237064457416bd342239761513c814165bc73175b61c2af47726cbbd3959c61c emitters=arm,x86
$ target/release/guard --verify-attestation research/sealed/reserve1/freeze-attestation.json \
    --freeze-tag c132341557ff25976e922e9b252c1f82b5a6abd1 \
    --sealed-manifest research/sealed/reserve1/guard-manifest.json \
    --population-manifest research/sealed/reserve1/harness-manifest-jail.json
ATTESTATION_VERIFIED path=research/sealed/reserve1/freeze-attestation.json freeze_tag=c132341557ff25976e922e9b252c1f82b5a6abd1 source_commit=c132341557ff25976e922e9b252c1f82b5a6abd1 tools_tree_digest=237064457416bd342239761513c814165bc73175b61c2af47726cbbd3959c61c emitters=arm,x86
verify_rc=0
```

Freeze attestation sha256 `b7b390c920a7d56d86f18e6ac7e749329f08629db13138e5d6134c7478a88b89`;
frozen engine sha256 `285eec14061b0a08ac2473a9b1443cec9ec045464b37059faea3cecfdd252a4c`.
`guard-manifest.json` and `harness-manifest-jail.json` both carry `freeze_tag =
freeze_commit = c132341557ff25976e922e9b252c1f82b5a6abd1` (immutable commit SHA, not a
branch, no tag created).

### Preregistration digests (updated; selection/ids/relaxations unchanged)

`research/sealed/reserve1/preregistration.json` sha256
`4b525999facf50f1fec4b5797acbcf8c30f540c8c7b9157c5988d16360f42d3f`. The addendum records
the earlier XCII.639 aborted attempt under `addendum.xcii639_aborted` and the applied
spend/refreeze under `addendum.xcii641`. Digests now recorded:

```
active_reserve_file_sha256        8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7
active_reserve_task_list_sha256   56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac
active_reserve_size               36
archived_v1_file_sha256           21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61
archived_v1_ots_sha256            80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304
spent_manifest_sha256             faabcd066da9a315678c4eb56df11a0398f7d350a43fc530f6c70691b65ced7c
guard_manifest_sha256             3d61b3aeea7dbe97ed26228428af3fd9826f0ad8327e32df4a5607d382530d19
harness_manifest_sha256           850cec605ae9052e141a18e61247b55c270713786ce29562b6c2d70b315aee8b
harness_manifest_jail_sha256      6d9b76b47051989e468baf936bd5cd19ac6263233c8035385b78fa5d6728f659
frozen_json_sha256                285eec14061b0a08ac2473a9b1443cec9ec045464b37059faea3cecfdd252a4c
freeze_attestation_sha256         b7b390c920a7d56d86f18e6ac7e749329f08629db13138e5d6134c7478a88b89
targets_sha256                    856b5451ffc068bc287a28d8793db742039335a4647a37fa428af1d1b7e4fdb4
queries_sha256                    1d33ac13407c1e8b28c0572188a38b8a5cd94659e2d17b7caa0353c840219296
problems_sha256                   74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4
```

## 4. Preflight (all gates OK)

Command (verbatim):

```
tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py \
    --preregistration research/sealed/reserve1/preregistration.json \
    --manifest research/sealed/reserve1/harness-manifest-jail.json \
    --guards research/sealed/reserve1/guard-manifest.json \
    --freeze research/sealed/reserve1/frozen.json \
    --receipts-at c132341557ff25976e922e9b252c1f82b5a6abd1 \
    --stamp research/sealed/reserve1/preflight-stamp.json \
    --spent-manifest research/axis-a/sealed-reserve-spent.json
```

Output (verbatim):

```
PREFLIGHT CHECK blindness OK selected_tasks_named=[arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT] op_tokens_named=[amontmul,cmul,deamont,emontredc] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT] relaxed_ops=[amontmul,cmul,deamont,emontredc] relaxation_kinds=[publicly-enumerated-reserve] corpus=git:c132341557ff25976e922e9b252c1f82b5a6abd1
PREFLIGHT CHECK freeze_identity OK freeze_tag=c132341557ff25976e922e9b252c1f82b5a6abd1 resolved=c132341557ff25976e922e9b252c1f82b5a6abd1 source_commit=c132341557ff25976e922e9b252c1f82b5a6abd1
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=6d9b76b47051989e468baf936bd5cd19ac6263233c8035385b78fa5d6728f659 guard=3d61b3aeea7dbe97ed26228428af3fd9826f0ad8327e32df4a5607d382530d19 freeze=285eec14061b0a08ac2473a9b1443cec9ec045464b37059faea3cecfdd252a4c attestation=b7b390c920a7d56d86f18e6ac7e749329f08629db13138e5d6134c7478a88b89
PREFLIGHT CHECK reserve OK reserve=36 selected=4 spent_sources=2 leaks=0
PREFLIGHT OK
cap.sh: group=3866665 rc=0 sampled_group_peak_rss_kb=24544 max_process_vmhwm_kb=25084
preflight_rc=0
```

`research/sealed/reserve1/preflight-stamp.json` sha256
`a9b3b09300bbbcc2079e7caa6e829dff5877ac09b6fc4e0fdfa7da4f2cb29c8c`, `"ok": true`; the
reserve check records the disclosed allow-list (69 spent) plus the extra spent manifest
(4 spent) and `leaks: {}` (`leaks=0`). `--spent-manifest` is accepted by
`tools/sealed_preflight.py`.

## 5. Jailed run (exactly one recorded bench invocation)

Command (verbatim):

```
tools/cap.sh --timeout 1800 6G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/reserve1/harness-manifest-jail.json \
    --jail \
    --preflight research/sealed/reserve1/preflight-stamp.json \
    --out research/sealed/reserve1/sealed-results.csv \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii641/bench \
    --timeout 900
```

Output (verbatim):

```
SEALED_GUARD manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve1/guard-manifest.json attestation=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve1/freeze-attestation.json
SEALED_PREFLIGHT stamp=research/sealed/reserve1/preflight-stamp.json ok=true
SEALED_SUMMARY synthetic=false tasks=4
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=4
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=4 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=4
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/sealed/reserve1/sealed-results.csv
cap.sh: group=3867300 rc=0 sampled_group_peak_rss_kb=24492 max_process_vmhwm_kb=25400
bench_rc=0
```

`research/sealed/reserve1/sealed-results.csv` (sha256
`44ad6c8e3030d3176ab76a63386dfa671d979f9c9a0cd09163048a47640996ca`, 1665 bytes), verbatim:

```
synthetic,task,arch,status,expected_outcome,observed_outcome,correct,exit_code,duration_s,object_sha256,statement_sha256,validation_proof_sha256,answer_sha256,detail
false,arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm,valid,proved,refused,false,1,0.025,5252abeae24eff5fff9f2ebef8059cefdb5c535bd6947258b4248abdc3575fda,6f32ed0d5cf7e03d9e025a75efe3b01fca0ba13ba02101f59e4c920323948169,272937b1432315d87198c4c9920bd1a5b4efe80bd143e54130de3db449109ad9,,"not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: ""arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT"""
false,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,arm,valid,proved,refused,false,1,0.024,80138400d867501958afaa0569b8875b85cd908dbb866ad5faa3ac31546dd459,07724caff2e2601592df4cbbecf95bb40698d5af75ff2d223f4176475e30bee0,ddcee8370ed54fb3ea9c431b436bb697a1cf47435a35a4dd487bbf8a602b8301,,"not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: ""arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT"""
false,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86,valid,proved,refused,false,1,0.024,ad828d0138d3307dbc8eedca10edf3dfa59079a5e7d20ef41aa48a95fd1f097c,bf7e1eb6f93c803e5644f40a42be98236936aa1552dbd19a4640bd7416f32bea,44c54d0296e512f84696e0c45d49e8397ad5434b348839b04f7a0cdbf4455dbe,,cannot find nonoverlapping shape in query
false,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT,x86,valid,proved,refused,false,1,0.024,b316e5eb453989728fe801bd267f38dc9bd46b1fb332173d83407bdb6a729ca3,bf0975adffd9097a3eb3c1510dab49f397f0938151701101cf7a41c54cf9655b,b456dcadc1e3b35d71f169a6c3a42a7d6f11eb7dad6cbae92b28e4695074c512,,unrecognised postcondition equality shape
```

Per-target outcomes: **all 4 refused** (exit code 1 each; durations 0.024–0.025 s):

- `arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT` — refused:
  `not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT"`
- `arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT` — refused:
  `not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT"`
- `x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT` — refused:
  `cannot find nonoverlapping shape in query`
- `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` — refused:
  `unrecognised postcondition equality shape`

No answer files were emitted (`answer_sha256` is empty in every row; the run workdir
`.bench/xcii641/bench` contains no answer files). No target was kernel-checked. No coverage
ledger row was added or changed. There were no crashes (`crashed=0`).

## 6. After-run consistency

```
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (27412 bytes), research/dashboard.json (50765 bytes), updated research/CLAIMS.md metrics block; accepted=273/898 unsupported=625
dashboard_write_rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=273/898, unsupported=625; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard_check_rc=0
```

The dashboard now reports the active reserve as `36 tasks; manifest sha256
56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac;
digest_matches_tasks=true; spent status not recorded` (the dashboard generator's static
spent-status text is its own wording; the actual spend is recorded in
`research/axis-a/sealed-reserve-spent.json`).

Repo tools/tests that read the reserve were checked after the spend:

```
$ python3 -m unittest tools.test_research_dashboard tests.test_sealed_preflight -v
...
Ran 26 tests in 4.307s

OK
unittest_rc=0
```

```
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  ...
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
```

## 7. Honesty statement

- The reserve is a **protected, development-excluded evaluation reserve**, publicly
  enumerated in `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve.md`
  and `research/receipts/xcii599-reserve.md`. This run is **task-id-selected and not
  blind**, and it is **not an independent-synthesis claim**. Preflight blindness passed
  only under the recorded `publicly-enumerated-reserve` task-id relaxation and the op
  relaxation; the verbatim blindness line records `selected_tasks_named=[...]`,
  `relaxation_recorded=true`, `relaxed_task_ids=[...]`, `unrelaxed_tasks_named=[]`.
- The run produced **0 emitted answers, 4 typed refusals, 0 crashes**. No target was
  kernel-checked; no kernel verdict, theorem closure, or coverage change is claimed. The
  negative result (4/4 refused at the emitter route/parse stage) is reported as-is.
- The spend/archive was applied consistently: v1 archived byte-identically with its OTS,
  active list reduced to 36 ids with matching digests, spent record written, and the
  orphaned XCII.639 temporary spend state superseded by this recorded state.
- No file under `src/**`, `tools/**`, `tests/**`, `TODO.md`, `README.md`, existing
  receipts, `research/sealed/population*/**`, `.bench/s2n-bignum/**`, `.bench/ml_files/**`,
  or `coverage.csv` was modified. No human proof/`setup.ml` was read. `.bench/xcii641/**`
  is git-ignored scratch.

## 8. Files changed / git status

Modified tracked files (left uncommitted):

```
research/CLAIMS.md
research/DASHBOARD.md
research/axis-a/sealed-reserve.json
research/axis-a/sealed-reserve.md
research/dashboard.json
research/sealed/reserve1/freeze-attestation.json
research/sealed/reserve1/guard-manifest.json
research/sealed/reserve1/harness-manifest-jail.json
research/sealed/reserve1/preflight-stamp.json
research/sealed/reserve1/preregistration.json
```

New files (left in the working tree, no commit):

```
research/axis-a/sealed-reserve-spent.json
research/axis-a/sealed-reserve-v1.json
research/axis-a/sealed-reserve-v1.json.ots
research/receipts/xcii641-reserve-run.md
research/sealed/reserve1/sealed-results.csv
```

`git --no-optional-locks status --short` after this receipt was written:

```
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/sealed-reserve.json
 M research/axis-a/sealed-reserve.md
 M research/dashboard.json
 M research/sealed/reserve1/freeze-attestation.json
 M research/sealed/reserve1/guard-manifest.json
 M research/sealed/reserve1/harness-manifest-jail.json
 M research/sealed/reserve1/preflight-stamp.json
 M research/sealed/reserve1/preregistration.json
?? research/axis-a/sealed-reserve-spent.json
?? research/axis-a/sealed-reserve-v1.json
?? research/axis-a/sealed-reserve-v1.json.ots
?? research/receipts/xcii641-reserve-run.md
?? research/sealed/reserve1/sealed-results.csv
```
