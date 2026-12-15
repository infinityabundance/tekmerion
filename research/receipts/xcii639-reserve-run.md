# XCII.639 — first preregistered reserve run: selection, fresh freeze, **stopped at preflight** (T11.105.12, P0)

Task **T11.105.12 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82` at dispatch. No commit, push, branch switch,
or tag was created. Changes are left in the working tree for the orchestrator.

**Result in one line:** the 4 reserve targets were preregistered and the engine was freshly
frozen at `90a6d86…`, but **preflight failed two gates** — `blindness` (the public
reserve receipt `research/receipts/xcii599-reserve.md` names all 40 reserve ids at the
immutable commit) and `jail_selftest` (the jail stub does not stage the reserve manifest and
the guard now requires it fail-closed in `sealed-eval` mode) — so **`sealed_bench.py` was
not run**, no target was evaluated, no `sealed-results.csv` was produced, and the temporary
reserve spend was **reverted**, leaving the active reserve byte-identical to its original
40-task v1 state.

## 0. Resource record

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          40          42           1          43          84
Swap:            125          44          81
```

`free -g` before the build sequence (earlier in the same session):

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          40           1          48          85
Swap:            125          44          81
```

Available RAM was ≥ 3× every cap used. Disk `df -h .` at dispatch: `/dev/nvme0n1p1 1.3T
1.2T 64G 96% /mnt/1tb_kingston`. No network was used. No HOL process was run.

Every `cap.sh:` line printed in this task, verbatim:

```
cap.sh: group=3847802 rc=0 sampled_group_peak_rss_kb=23480 max_process_vmhwm_kb=23480
cap.sh: group=3848506 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3848697 rc=0 sampled_group_peak_rss_kb=2135932 max_process_vmhwm_kb=2165148
cap.sh: group=3850580 rc=0 sampled_group_peak_rss_kb=2191264 max_process_vmhwm_kb=2189020
cap.sh: group=3852686 rc=0 sampled_group_peak_rss_kb=2141652 max_process_vmhwm_kb=2181316
cap.sh: group=3855820 rc=0 sampled_group_peak_rss_kb=29104 max_process_vmhwm_kb=28872
cap.sh: group=3855964 rc=1 sampled_group_peak_rss_kb=17372 max_process_vmhwm_kb=6688
cap.sh: group=3856520 rc=1 sampled_group_peak_rss_kb=17428 max_process_vmhwm_kb=6656
```

Mapping, in order:

1. `tools/cap.sh --timeout 300 8G -- python3 research/sealed/population2/build_artifacts.py --dir research/sealed/reserve1 extract` (`rc=0`)
2. `tools/cap.sh --timeout 300 8G -- python3 research/sealed/population2/build_artifacts.py --dir research/sealed/reserve1 manifest` (`rc=0`)
3. `tools/repro_build.sh` build a (`cap.sh --timeout 1800 8G -- cargo build --locked --offline --profile release --bin emit --bin emit_x86`, `rc=0`)
4. `tools/repro_build.sh` build b (same, `rc=0`)
5. `tools/cap.sh --timeout 1800 8G -- cargo build --locked --offline --release --bin guard` (`rc=0`)
6. `tools/cap.sh --timeout 300 8G -- python3 tools/freeze_sealed_engine.py --out research/sealed/reserve1/frozen.json` (`rc=0`)
7. `tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh` (direct check, `rc=1`, the blocker below)
8. the `jail_selftest` gate inside `tools/sealed_preflight.py` (`tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh`, `rc=1`).

No cap fired (all rc are process exits, not memory kills).

## 1. Selection rule and the 4 preregistered ids

Rule written **before any engine run** in `research/sealed/reserve1/preregistration.json`
(`select_reserve1.py`): read the sorted task list of the original 40-task protected,
development-excluded evaluation reserve (`research/axis-a/sealed-reserve.json`, v1), take
the **first 2 ids prefixed `arm.` and the first 2 ids prefixed `x86.`** (4 targets, 2 per
architecture), sort the four by task id.

Selected (verbatim):

```
arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT   arch=arm  op=deamont    family=p256
arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT         arch=arm  op=emontredc  family=
x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT           arch=x86  op=amontmul   family=
x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT         arch=x86  op=cmul       family=p256
```

### Blindness check (verbatim, before the build and before the run)

Command: `python3 research/sealed/reserve1/select_reserve1.py` (saved output
`research/sealed/reserve1/blindness-check-prefreeze.txt`); needles = the 4 selected task
ids + the 4 selected op tokens over `research/receipts/**`:

```
RECEIPT_NAMES_SELECTED ['amontmul', 'arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT', 'arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT', 'cmul', 'deamont', 'emontredc', 'x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT', 'x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT']
selected_task_ids_named ['arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT', 'arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT', 'x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT', 'x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT']
selected_ops_named ['amontmul', 'cmul', 'deamont', 'emontredc']
```

**Result: not blind.** All 4 selected task ids and all 4 selected op tokens are already
named under `research/receipts/**` — `research/receipts/xcii599-reserve.md` §3c tabulates
all 40 reserved ids. The reserve is publicly enumerated by design; this is a protected,
development-excluded evaluation reserve run and **no blind/independent-synthesis claim is
made**. The preregistration records this result and an op-level relaxation for the 4 named
ops; task-id naming has no relaxation in `sealed_preflight.py`.

## 2. Reserve archive / spend attempt (reverted)

Step 2 was performed so the preflight could see the selected ids removed from the active
reserve, then reverted because preflight failed:

- Original v1 manifest file sha256
  `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61` (task-list sha256
  `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`, size 40); `.ots`
  sha256 `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304`.
- Archived byte-identically (`cmp` verified) as `research/axis-a/sealed-reserve-v1.json`
  with `research/axis-a/sealed-reserve-v1.json.ots`; temporary active list had 36 ids
  (task-list sha256 `56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`,
  file sha256 `0073317ebc60dea68581f301b09b7054bb24774e0ed12e447f89afd501734a90`);
  temporary spend record at `research/axis-a/sealed-reserve-spent.json`.
- **Reverted after preflight failed** (per the brief: stop with the blocker and do not
  half-spend): active `research/axis-a/sealed-reserve.json` restored byte-identically to
  v1 (`sha256 21a43ca7…`), `research/axis-a/sealed-reserve.md` restored to HEAD, and the
  three temporary files (`sealed-reserve-v1.json`, `sealed-reserve-v1.json.ots`,
  `sealed-reserve-spent.json`) removed. The active reserve is **unchanged** (40 ids).
  Their digests are retained in `research/sealed/reserve1/preregistration.json`
  (`addendum.spend_reverted`).

## 3. Artifacts built and fresh freeze at `90a6d86…`

`research/sealed/reserve1/` (all tracked-ready, small; no blob over 8 MB):

```
856b5451ffc068bc287a28d8793db742039335a4647a37fa428af1d1b7e4fdb4  targets.json
1d33ac13407c1e8b28c0572188a38b8a5cd94659e2d17b7caa0353c840219296  queries.json
6f32ed0d5cf7e03d9e025a75efe3b01fca0ba13ba02101f59e4c920323948169  queries/arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT.txt
07724caff2e2601592df4cbbecf95bb40698d5af75ff2d223f4176475e30bee0  queries/arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT.txt
bf7e1eb6f93c803e5644f40a42be98236936aa1552dbd19a4640bd7416f32bea  queries/x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT.txt
bf0975adffd9097a3eb3c1510dab49f397f0938151701101cf7a41c54cf9655b  queries/x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt
850cec605ae9052e141a18e61247b55c270713786ce29562b6c2d70b315aee8b  harness-manifest.json
08c4e5c2a656265c96826f818f0821cbc6f32c17902bcd443fff9e192e9fc1eb  harness-manifest-jail.json
abc7d99a51660e361c7a50b385711f0c5985fd1e557d2aa9bf06d58e48291b03  guard-manifest.json
285eec14061b0a08ac2473a9b1443cec9ec045464b37059faea3cecfdd252a4c  frozen.json
6c77601bfa6e0ba2c73e832990ba1d9b62260d50ad909e68bd49b080ac7c0b27  freeze-attestation.json
550d4e6b701be98618bcae893a3ff0b6c3d07a7e5a898f86a138e2cda4f6afd5  preflight-stamp.json
9709b857117a202d4b73e3a71c91f324ff82062c56e57d809174a49dbaf69053  preregistration.json
f2c348a6c635d32e6db1d73db896302236c73dbabf3e28c4a4209e5cc5a39b09  blindness-check-prefreeze.txt
22bf2cf86f5d300de27a25491e4b9dfadb3ef36d959bd35c325cc1493ebbeb03  select_reserve1.py
```

Queries were taken verbatim from `.bench/problems.json#query`
(`problems_sha256 74f31444…`) by `extract_sealed_queries.py --query-from-problems` through
the shipped adapter `research/sealed/population2/build_artifacts.py --dir
research/sealed/reserve1`; no proof `.ml` was opened (only its sha256 was hashed for
`validation_proof_sha256`).

### Reproducible release build (`tools/repro_build.sh`)

```
REPRO_WORKDIR=/mnt/1tb_kingston/Tekmerion/.bench/xcii639/repro-build tools/repro_build.sh
--- emit ---
  build_a sha256=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 bytes=5864040
  build_b sha256=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 bytes=5864040
  REPRODUCIBLE sha256=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72 bytes=5864040
--- emit_x86 ---
  build_a sha256=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85 bytes=5955968
  build_b sha256=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85 bytes=5955968
  REPRODUCIBLE sha256=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85 bytes=5955968
repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)
```

Installed over `target/release/{emit,emit_x86}` (`cmp` against both builds identical). The
`guard` release binary was rebuilt at the same clean tree; current `target/release` digests:

```
09617d1aab49d671d238a86c30c0516440c93b82a8c5617dbfd7adb441777971  target/release/guard
faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72  target/release/emit
86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85  target/release/emit_x86
```

The engine descriptor was regenerated at the current commit (so its `Cargo.lock` pin is
`2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d`, not the stale XCII.636
pin):

```
freeze_sealed_engine: wrote research/sealed/reserve1/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
```

Note: `tools/freeze_sealed_engine.py` pins the shared `research/sealed/targets.json`
(`manifest_sha256 4437f90f…`) as its manifest by construction; the reserve1 harness
manifest is pinned separately in the preregistration (`digests.harness_manifest_jail_sha256`).

### Freeze attestation (`guard --attest`, clean `tools/` and `src/`)

```
$ target/release/guard --attest \
    --sealed-manifest research/sealed/reserve1/guard-manifest.json \
    --freeze-tag 90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 \
    --population-manifest research/sealed/reserve1/harness-manifest-jail.json \
    --attestation-out research/sealed/reserve1/freeze-attestation.json \
    --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=research/sealed/reserve1/freeze-attestation.json manifest_sha256=abc7d99a51660e361c7a50b385711f0c5985fd1e557d2aa9bf06d58e48291b03 freeze_tag=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 freeze_commit=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 source_commit=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 tools_tree_digest=d68c8356784d8b46acb0270ff632f24d21165d396ee18ffec4c500432dfb9cb4 emitters=arm,x86
$ target/release/guard --verify-attestation research/sealed/reserve1/freeze-attestation.json \
    --freeze-tag 90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 \
    --sealed-manifest research/sealed/reserve1/guard-manifest.json \
    --population-manifest research/sealed/reserve1/harness-manifest-jail.json
ATTESTATION_VERIFIED path=research/sealed/reserve1/freeze-attestation.json freeze_tag=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 source_commit=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 tools_tree_digest=d68c8356784d8b46acb0270ff632f24d21165d396ee18ffec4c500432dfb9cb4 emitters=arm,x86
verify_rc=0
```

`guard-manifest.json` and `harness-manifest-jail.json` both carry `freeze_tag =
freeze_commit = 90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82` (immutable commit SHA, not a
branch, no tag created).

## 4. Preflight (failed — blocking)

Command (verbatim):

```
$ python3 tools/sealed_preflight.py \
    --preregistration research/sealed/reserve1/preregistration.json \
    --manifest research/sealed/reserve1/harness-manifest-jail.json \
    --guards research/sealed/reserve1/guard-manifest.json \
    --freeze research/sealed/reserve1/frozen.json \
    --receipts-at 90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 \
    --stamp research/sealed/reserve1/preflight-stamp.json
```

Output (verbatim):

```
PREFLIGHT CHECK blindness FAIL selected_tasks_named=[arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT] op_tokens_named=[amontmul,cmul,deamont,emontredc] relaxation_recorded=true corpus=git:90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82
PREFLIGHT CHECK freeze_identity OK freeze_tag=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 resolved=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82 source_commit=90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82
PREFLIGHT CHECK jail_selftest FAIL rc=1 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=08c4e5c2a656265c96826f818f0821cbc6f32c17902bcd443fff9e192e9fc1eb guard=abc7d99a51660e361c7a50b385711f0c5985fd1e557d2aa9bf06d58e48291b03 freeze=285eec14061b0a08ac2473a9b1443cec9ec045464b37059faea3cecfdd252a4c attestation=6c77601bfa6e0ba2c73e832990ba1d9b62260d50ad909e68bd49b080ac7c0b27
PREFLIGHT CHECK reserve OK reserve=36 selected=4 spent_sources=1 leaks=0
PREFLIGHT FAIL reason=blindness: selected task id(s) named: arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT,arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT,x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT,x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT | jail_selftest: jail selftest rc=1
preflight_rc=2
```

`preflight-stamp.json` records `"ok": false` with both failures. (`reserve=36` is the
temporary spent-active state described in §2; the active reserve was restored to 40 after
this failure.)

### Blocker 1 — `blindness` gate

`tools/sealed_preflight.py::check_blindness` fails whenever a selected task id is named
under `research/receipts/**`; the immutable pre-run corpus at the freeze commit
`90a6d869…` already contains `research/receipts/xcii599-reserve.md`, which tabulates all 40
reserved ids, so **every reserve id can never pass this gate** as written. The preregistered
relaxation mechanism only relaxes op tokens, never task ids. I did not use an older git ref,
an edited receipt corpus, or a stripped `--receipts` directory to make the gate pass: that
would weaken the check and falsely imply blindness.

### Blocker 2 — `jail_selftest` gate (and the jail’s sealed-eval path)

Direct run (capped):

```
$ tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh
...
SELFTEST_RESULT denied=all object=readable rc=0
ATTESTATION_WROTE path=/tmp/sealed-jail-selftest.cv0QuB/freeze-attestation.json ... freeze_tag=freeze-sealed-population2-xcii534 ...
SEALED_GUARD FAIL listed-object rc=1
refused: reserve manifest research/axis-a/sealed-reserve.json is absent and is mandatory in sealed-eval mode; refusing (fail closed)
SEALED_GUARD FAIL unlisted-task rc=1
refused: reserve manifest research/axis-a/sealed-reserve.json is absent and is mandatory in sealed-eval mode; refusing (fail closed)
SEALED_GUARD ok tampered-manifest refused rc=1
SEALED_GUARD ok tampered-emitter refused rc=1
SELFTEST_RESULT FAILED sealed-guard
cap.sh: group=3855964 rc=1 sampled_group_peak_rss_kb=17372 max_process_vmhwm_kb=6688
selftest_rc=1
```

Cause: `tools/sealed_jail.sh` builds the `/repo` stub with only the task object, query,
answer-assembly sources, guard manifest and freeze attestation; it does **not** stage
`research/axis-a/sealed-reserve.json`. After XCII.603 (`src/tools/guard.rs`), `guard` in
`sealed-eval` mode refuses an absent reserve manifest fail-closed. The jail therefore
refuses every sealed-eval invocation before construction — independent of the reserve’s
contents (the file is absent in the stub). This is a pre-existing tooling defect for any
sealed-eval run, and fixing it requires editing `tools/sealed_jail.sh` (or the guard), which
this task forbids.

## 5. Run status and results

**No run was performed.** `tools/sealed_bench.py` was not invoked because preflight failed
(`ok: false`); per the brief, a failing gate is a refusal. No `sealed-results.csv`, no answer
artifact, no `answer_sha256`, and no per-target proved/refused/crashed record exist. No
kernel check was run. `.bench/xcii639/bench` was not created; only the reproducible build
scratch `.bench/xcii639/repro-build/**` exists (git-ignored).

## 6. Honesty statement

- The reserve is a **protected, development-excluded evaluation reserve**, publicly
  enumerated in `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve.md`
  and `research/receipts/xcii599-reserve.md`. The run is **task-id-selected**, **not blind**,
  and **not an independent-synthesis claim**.
- No target was evaluated in this task; no sealed result, emitted answer, or kernel verdict
  is claimed. The only “result” is the recorded preflight failure and the exact blockers.
- The spend/archive was performed only to preflight the selected ids and was **reverted**;
  the active reserve remains the original 40-task v1 list (byte-identical to HEAD).
- Checks were not weakened: `--receipts-at` named the real immutable pre-run commit
  `90a6d869…`; the failing self-test was reported verbatim.
- No file under `src/**`, `tools/**`, `tests/**`, `TODO.md`, `README.md`, existing receipts,
  `research/sealed/population*/**`, `.bench/s2n-bignum/**`, `.bench/ml_files/**`,
  `coverage.csv`, or `research/axis-a/sealed-reserve.json` (restored) was modified.
  `research/DASHBOARD.md`, `research/dashboard.json` and `research/CLAIMS.md` were left at
  HEAD (the reserve was restored, so no dashboard refresh was warranted; `research_dashboard.py
  --check` reports pre-existing drift at HEAD, untouched by this task).

## 7. Files changed / working tree

New (left in the working tree, no commit):

```
research/sealed/reserve1/select_reserve1.py
research/sealed/reserve1/blindness-check-prefreeze.txt
research/sealed/reserve1/preregistration.json
research/sealed/reserve1/targets.json
research/sealed/reserve1/queries.json
research/sealed/reserve1/queries/*.txt (4)
research/sealed/reserve1/harness-manifest.json
research/sealed/reserve1/harness-manifest-jail.json
research/sealed/reserve1/guard-manifest.json
research/sealed/reserve1/frozen.json
research/sealed/reserve1/freeze-attestation.json
research/sealed/reserve1/preflight-stamp.json
research/receipts/xcii639-reserve-run.md (this receipt)
```

Restored/unchanged tracked files: `research/axis-a/sealed-reserve.json` (sha256
`21a43ca7…`, original 40 ids), `research/axis-a/sealed-reserve.json.ots`,
`research/axis-a/sealed-reserve.md`. Git-ignored scratch: `.bench/xcii639/repro-build/**`;
rebuilt git-ignored binaries in `target/release/{guard,emit,emit_x86}`.

`git --no-optional-locks status --short` after this receipt was written:

```
?? research/receipts/xcii639-reserve-run.md
?? research/sealed/reserve1/
```
