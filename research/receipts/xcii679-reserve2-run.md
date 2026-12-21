# XCII.679 — reserve2 preregistration, anchored freeze, preflight OK, 3/3 proved at emitter (T11.109.1)

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
`84b59dba7e3a9e0da6092d7e91d288789f340dd4` (HEAD at dispatch). No commit, push, tag, or
branch switch was created. Changes are left in the working tree for the orchestrator.

**Result in one line:** the preregistration was fixed, hashed and OpenTimestamps-stamped
before spend/preflight; the 36-task reserve was archived as v2 and the 3 in-scope ids
spent; preflight passed all five gates (`PREFLIGHT OK`); the single jailed reserve run
completed with **3 proved at the emitter, 0 refused, 0 crashed**. No kernel check was run
and no coverage/synthesis claim is made.

## 0. Resource record

`free -g` at dispatch (Phase 1/2 start):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          96          18           0          11          28
Swap:            125         125           0
```

`free -g` immediately before the jailed run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          94          26           0           5          30
Swap:            125         125           0
```

`free -g` after the run/tests:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          94          26           0           5          31
Swap:            125         125           0
```

Disk `df -h .` at start: `/dev/nvme0n1p1 1.3T 1.1T 140G 89% /mnt/1tb_kingston`; before
the jailed run: `139G 89%`. No network was used except the OpenTimestamps calendar
submission described below. No HOL/HOL Light process was run.

`tools/mem_guard.sh` lines observed (verbatim):

```text
mem_guard: available_gb=28 full_avg10=0.00 class=custom class_cap_gb=13 recommended_gb=9 chosen_gb=9 verdict=refuse reason=available_lt_3x_cap_stop_and_report_instead_of_running
mem_guard: available_gb=29 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=9 chosen_gb=8 verdict=allow reason=ok
mem_guard: available_gb=31 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=10 chosen_gb=8 verdict=allow reason=ok
mem_guard: available_gb=30 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=10 chosen_gb=6 verdict=allow reason=ok
mem_guard: REFUSE: available=30G < 3 * class_cap=36G (class=custom, cap=12G); stop and report instead of running
mem_guard: available_gb=31 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=10 chosen_gb=8 verdict=allow reason=ok
```

The 13G check was an initial diagnostic and was refused; all builds/attestation/preflight
used 8G (available ≥ 24G), the jailed bench used 6G (available ≥ 18G), and the Rust tests
were run at 8G because available memory (30–31G) was below the 3×12G requirement for a
12G test cap while 3×8G was satisfied.

Ledger path: `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl`.
Verbatim ledger contents:

```json
{"elapsed_s":69.959,"epoch_s":1797418096,"group":2964280,"max_process_vmhwm_kb":2178044,"rc":0,"sampled_group_peak_rss_kb":2124280}
{"elapsed_s":69.236,"epoch_s":1797418165,"group":2966078,"max_process_vmhwm_kb":2186876,"rc":0,"sampled_group_peak_rss_kb":2102452}
{"elapsed_s":69.021,"epoch_s":1797418238,"group":2967895,"max_process_vmhwm_kb":2184352,"rc":0,"sampled_group_peak_rss_kb":2131332}
{"elapsed_s":0.083,"epoch_s":1797418271,"group":2969989,"max_process_vmhwm_kb":29240,"rc":0,"sampled_group_peak_rss_kb":29436}
{"elapsed_s":0.024,"epoch_s":1797418275,"group":2970082,"max_process_vmhwm_kb":0,"rc":0,"sampled_group_peak_rss_kb":0}
{"elapsed_s":0.023,"epoch_s":1797418275,"group":2970122,"max_process_vmhwm_kb":0,"rc":0,"sampled_group_peak_rss_kb":0}
{"elapsed_s":0.209,"epoch_s":1797418338,"group":2971171,"max_process_vmhwm_kb":6624,"rc":0,"sampled_group_peak_rss_kb":17328}
{"elapsed_s":0.289,"epoch_s":1797418338,"group":2971071,"max_process_vmhwm_kb":25112,"rc":0,"sampled_group_peak_rss_kb":25012}
{"elapsed_s":0.165,"epoch_s":1797418346,"group":2971680,"max_process_vmhwm_kb":25328,"rc":0,"sampled_group_peak_rss_kb":24464}
{"elapsed_s":10.629,"epoch_s":1797418428,"group":2974577,"max_process_vmhwm_kb":265296,"rc":0,"sampled_group_peak_rss_kb":524212}
{"elapsed_s":4.039,"epoch_s":1797418437,"group":2977401,"max_process_vmhwm_kb":65824,"rc":0,"sampled_group_peak_rss_kb":367804}
```

Mapping in order: 1–2 `tools/repro_build.sh` builds a/b; 3 `cargo build --locked
--offline --release --bin guard`; 4 `tools/freeze_sealed_engine.py`; 5 `guard --attest`;
6 `guard --verify-attestation`; 7 nested `cap.sh` in the preflight `jail_selftest` gate;
8 outer preflight `cap.sh`; 9 jailed `sealed_bench.py`; 10–11 the two invocations of the
same Rust test target set (the second was a clean re-run to capture untruncated output).
No cap fired (all rc=0).

## 1. Selection rule and preregistered ids

Phase 1 classified all 36 active ids by public query shape alone
(`research/receipts/xcii678-reserve-classification.md`; classification JSON sha256
`f794402082d7676ddf8dce48d1809a2ed17345f4f759057018e1ec17a63d4b2a`). The rule was written
before any engine run and is recorded in the preregistration:

> Among active reserve ids classified in-scope for a frozen constructor by public query
> shape alone, take all sorted by task id, up to 4 targets; if none, do not spend.

Selected (3 of 3 in-scope, sorted; expected x86 `deamont` rows verified):

```text
x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT   arch=x86  op=deamont  family=p256_alt
x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT           arch=x86  op=deamont  family=p384
x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT   arch=x86  op=deamont  family=p384_alt
```

Selection/query/manifest tooling used: `research/sealed/reserve2/select_reserve2.py`
(targets from the classification; proof identity computed by streaming hash only, never
opened for content), `research/sealed/population2/build_artifacts.py --dir
research/sealed/reserve2 extract` (queries taken verbatim from `.bench/problems.json`
`query`, source `problems.json#query`) and `... manifest` (harness manifest). The upstream
`.ml` proof path is recorded with its SHA-256 only; no proof text was read or copied.

## 2. Preregistration fixed, hashed, OTS-anchored before preflight

`research/sealed/reserve2/preregistration.json`:

- sha256 `2e41e7e8285fd42da05dca3c1e289e51d7b8fc4d4cfd1dc73f5d7b4aacd61abb`, 12024 bytes;
- mtime `2026-12-16 10:51:39.859106527 +0000`;
- contains the reserve source digest (36-task file sha256
  `8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7`, task-list sha256
  `56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`), selection rule and
  targets, expected checks, honest blindness check, both relaxations, and digests of
  targets/queries/problems/manifests/guard/frozen/freeze-attestation.

OTS stamping command (verbatim):

```sh
.bench/ots-venv/bin/ots stamp research/sealed/reserve2/preregistration.json
```

Output (verbatim, rc=0):

```text
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
```

Resulting proof: `research/sealed/reserve2/preregistration.json.ots`, 875 bytes, sha256
`e44b3c6970f6cb103e239456321da93f10e072b94fe51d8bba914ae2be987b48`, mtime
`2026-12-16 10:51:45.667706613 +0000`. `ots info` reports
`File sha256 hash: 2e41e7e8285fd42da05dca3c1e289e51d7b8fc4d4cfd1dc73f5d7b4aacd61abb` and
pending remote calendar attestations (e.g. `PendingAttestation('https://finney.calendar.eternitywall.com')`,
`PendingAttestation('https://alice.btc.calendar.opentimestamps.org')`). The proof was
pending at stamp time; `ots verify` to a Bitcoin block was not run/confirmed, and no
confirmed calendar timestamp is claimed.

Ordering evidence (`stat -c '%y %n'`, exact mtimes in UTC order):

```text
2026-12-16 10:51:39.859106527 +0000 research/sealed/reserve2/preregistration.json
2026-12-16 10:51:45.667706613 +0000 research/sealed/reserve2/preregistration.json.ots
2026-12-16 10:51:58.355047759 +0000 research/axis-a/sealed-reserve-v2.json.ots
2026-12-16 10:52:11.012680454 +0000 research/axis-a/sealed-reserve.json
2026-12-16 10:52:11.013161923 +0000 research/axis-a/sealed-reserve-spent.json
2026-12-16 10:52:18.400928735 +0000 research/sealed/reserve2/preflight-stamp.json
2026-12-16 10:52:26.523764314 +0000 research/sealed/reserve2/sealed-results.csv
```

Thus `mtime(preregistration.json) < mtime(preregistration.json.ots) <
mtime(sealed-reserve-v2.json.ots) < mtime(active reserve / spent record) <
mtime(preflight-stamp.json) < mtime(sealed-results.csv)`: preregistration bytes were
fixed, hashed and OTS-stamped before the spend and before preflight.

## 3. Reserve archive and spend (applied after prereg OTS anchor, before preflight)

- Current active 36-task reserve archived **byte-identically** as
  `research/axis-a/sealed-reserve-v2.json` (`cmp` rc=0):
  - file sha256 `8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7`, 4040
    bytes, task-list sha256 `56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`;
  - `research/axis-a/sealed-reserve-v2.json.ots` freshly stamped with the repo OTS tool
    (4 calendar submissions, rc=0), 840 bytes, sha256
    `2e87a63adf7049a16f67ff72f3e04e1f889b0d80e8e460be143ae2bf5221b760`, mtime
    `2026-12-16 10:51:58.355047759 +0000`. The pre-existing active
    `research/axis-a/sealed-reserve.json.ots` (sha256
    `80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304`) was left
    untouched.
- Active `research/axis-a/sealed-reserve.json` now has the remaining **33** ids
  (selected 3 removed; schema/seed/algorithm/filter unchanged):
  - file sha256 `656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b`,
    4524 bytes;
  - task-list sha256 `a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a`.
- `research/axis-a/sealed-reserve-spent.json` sha256
  `7cd706d5fec353156ee2b76dba6f8b56a8c9c58ca37d938cb82162ad18fadfe3` records the
  cumulative 7 spent ids (4 reserve1 + 3 reserve2), active size 33, active file/task-list
  digests, archived v1 and v2 paths/digests, preregistration path, and run_label
  `reserve2 (xcii679 / T11.109.1)`. Active/spent overlap is empty.

## 4. Freeze at immutable commit `84b59dba7e3a9e0da6092d7e91d288789f340dd4`

`tools/repro_build.sh` built release emitters twice with byte-identical results and both
matched the live `target/release` binaries (`cmp` rc=0 each):

```text
repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)
  REPRODUCIBLE emit sha256=b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc bytes=6062144
  REPRODUCIBLE emit_x86 sha256=f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b bytes=6155664
```

`cargo build --locked --offline --release --bin guard` rebuilt/confirmed
`target/release/guard` sha256
`312be17fbb0891c41c072d3d5663a8a0a2e4ac195914d921fb755c9975a7d250`.
`tools/freeze_sealed_engine.py --out research/sealed/reserve2/frozen.json` produced
sha256 `f216c5840a916138c8d777ae6b34d5c4d94e4f831dda5c72098700803ff73e22` (Cargo.lock
`0305dce811edff0a7392f16775eaf4664fca141f1b712e3215bd4196c84761ad`, emitters as above,
dependencies=11, ocaml=5.4.0). The global `research/sealed/frozen.json` was not edited.

Guard attestation at the immutable SHA (verbatim lines):

```text
ATTESTATION_WROTE path=research/sealed/reserve2/freeze-attestation.json manifest_sha256=c2bc77b8c66925a59c33027b80b75e0a609124b7225a4cf5c3eead6fb37aac5e freeze_tag=84b59dba7e3a9e0da6092d7e91d288789f340dd4 freeze_commit=84b59dba7e3a9e0da6092d7e91d288789f340dd4 source_commit=84b59dba7e3a9e0da6092d7e91d288789f340dd4 tools_tree_digest=23434370d74e9495d0ab6a0ce5595363db09c78ee31654d763da0efe060b5927 emitters=arm,x86
ATTESTATION_VERIFIED path=research/sealed/reserve2/freeze-attestation.json freeze_tag=84b59dba7e3a9e0da6092d7e91d288789f340dd4 source_commit=84b59dba7e3a9e0da6092d7e91d288789f340dd4 tools_tree_digest=23434370d74e9495d0ab6a0ce5595363db09c78ee31654d763da0efe060b5927 emitters=arm,x86
```

Artifact digests:

```text
33f7f594fa11eebf4fa841bd7773c3c963f9765d451a81edc0e976168770896e  research/sealed/reserve2/freeze-attestation.json
f216c5840a916138c8d777ae6b34d5c4d94e4f831dda5c72098700803ff73e22  research/sealed/reserve2/frozen.json
c2bc77b8c66925a59c33027b80b75e0a609124b7225a4cf5c3eead6fb37aac5e  research/sealed/reserve2/guard-manifest.json
c69221d87e2d314b3ca0adc02d99e8d85828770b40d5253eea9df610e1d95049  research/sealed/reserve2/harness-manifest.json
5c4fb5a0b24bb0603b26924cafdb3cd0aeab97ef65993e307b88f5af90e3c225  research/sealed/reserve2/harness-manifest-jail.json
4a2c19eb0f860bfe9aa05170c5617bc55f2bc633d184b8c47fc807a4d1dd1400  research/sealed/reserve2/queries.json
b779ebeeded81270e8987c38718202dd180e1ceeee38a9c78496bb409f36a3f9  research/sealed/reserve2/targets.json
```

## 5. Preflight (all gates OK)

Command (verbatim):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl \
tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py \
    --preregistration research/sealed/reserve2/preregistration.json \
    --manifest research/sealed/reserve2/harness-manifest-jail.json \
    --guards research/sealed/reserve2/guard-manifest.json \
    --freeze research/sealed/reserve2/frozen.json \
    --receipts-at 84b59dba7e3a9e0da6092d7e91d288789f340dd4 \
    --stamp research/sealed/reserve2/preflight-stamp.json \
    --spent-manifest research/axis-a/sealed-reserve-spent.json
```

Output (verbatim):

```text
PREFLIGHT CHECK blindness OK selected_tasks_named=[x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT,x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT,x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT] op_tokens_named=[deamont] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT,x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT,x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT] relaxed_ops=[deamont] relaxation_kinds=[publicly-enumerated-reserve] corpus=git:84b59dba7e3a9e0da6092d7e91d288789f340dd4
PREFLIGHT CHECK freeze_identity OK freeze_tag=84b59dba7e3a9e0da6092d7e91d288789f340dd4 resolved=84b59dba7e3a9e0da6092d7e91d288789f340dd4 source_commit=84b59dba7e3a9e0da6092d7e91d288789f340dd4
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=5c4fb5a0b24bb0603b26924cafdb3cd0aeab97ef65993e307b88f5af90e3c225 guard=c2bc77b8c66925a59c33027b80b75e0a609124b7225a4cf5c3eead6fb37aac5e freeze=f216c5840a916138c8d777ae6b34d5c4d94e4f831dda5c72098700803ff73e22 attestation=33f7f594fa11eebf4fa841bd7773c3c963f9765d451a81edc0e976168770896e
PREFLIGHT CHECK reserve OK reserve=33 selected=3 spent_sources=2 leaks=0
PREFLIGHT OK
cap.sh: group=2971071 rc=0 sampled_group_peak_rss_kb=25012 max_process_vmhwm_kb=25112 elapsed_s=0.289
```

`research/sealed/reserve2/preflight-stamp.json` sha256
`2df1962bd1a49bcc8aa787ac6b46ea150a52e5eb40c1a0e3674157d991019980`, `"ok": true`,
`failures: []`; reserve check records `reserve_size: 33`, `selected_count: 3`,
`spent_sources` = disclosed allow-list (69) + spent manifest (7), `leaks: {}`.

## 6. Jailed run (exactly one recorded bench invocation)

Command (verbatim):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl \
tools/cap.sh --timeout 1800 6G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/reserve2/harness-manifest-jail.json \
    --jail \
    --preflight research/sealed/reserve2/preflight-stamp.json \
    --out research/sealed/reserve2/sealed-results.csv \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii678/bench \
    --timeout 900
```

Output (verbatim):

```text
SEALED_GUARD manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/guard-manifest.json attestation=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/freeze-attestation.json
SEALED_PREFLIGHT stamp=research/sealed/reserve2/preflight-stamp.json ok=true
SEALED_SUMMARY synthetic=false tasks=3
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=proved count=3
SEALED_OBSERVED synthetic=false status=valid proved=3 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=3 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/sealed/reserve2/sealed-results.csv
cap.sh: group=2971680 rc=0 sampled_group_peak_rss_kb=24464 max_process_vmhwm_kb=25328 elapsed_s=0.165
```

`research/sealed/reserve2/sealed-results.csv` sha256
`11373215041b6d4a374790476ab0abc0bfc43563f618a3f8fca3077492aadd7a`, 1254 bytes, verbatim:

```csv
synthetic,task,arch,status,expected_outcome,observed_outcome,correct,exit_code,duration_s,object_sha256,statement_sha256,validation_proof_sha256,answer_sha256,detail
false,x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT,x86,valid,proved,proved,true,0,0.044,f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b,2bb79fe4e3975c596ed13645b73dc6085bebb7af67f0828a2e7f9b9f7ac34c9b,84eb301e681631249546a716358984d3569276c08d7ad9f982fb23e3dc802f0b,e523e1890a4cab165232e0e8644cd88d279e6e84b1c57ddfa9011a22f7a0e319,
false,x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT,x86,valid,proved,proved,true,0,0.039,8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc,0868d8fb0886a2e4868d52c55f85d72918824da0bc29f0c43a8c9df4c6562f94,20c683a8c7499ea40780e069e58e0d31084e8e5db959ef2fca6764a1ad888947,53f27d15eb1c0cf2539b6f8cbc07730e1884b341e1875be3fb8d740b93eaf53e,
false,x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT,x86,valid,proved,proved,true,0,0.040,d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707,71bd6b58827fbee8677f64a335478aa7d2b92891c101ae7f831d551338e221fe,5cf2e6291d0eb3ba4eed42c9c1b7a939d964ad9eb7f37d553aeeb3e02e8f6dcf,00a450ff46c7ebe2183bb0eafbd880bc6b2d91b0bf8d4aa0b4305e80e9703545,
```

Per-target outcome (read verbatim from the CSV):

- `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`: **proved** at emitter,
  exit 0, 0.044 s, answer sha256 `e523e1890a4cab165232e0e8644cd88d279e6e84b1c57ddfa9011a22f7a0e319`.
- `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT`: **proved** at emitter, exit 0,
  0.039 s, answer sha256 `53f27d15eb1c0cf2539b6f8cbc07730e1884b341e1875be3fb8d740b93eaf53e`.
- `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT`: **proved** at emitter,
  exit 0, 0.040 s, answer sha256 `00a450ff46c7ebe2183bb0eafbd880bc6b2d91b0bf8d4aa0b4305e80e9703545`.

No target was refused or crashed; no retry or suppression occurred. No kernel/HOL check
was run, and no kernel session was started.

## 7. Derived outputs and tests

```text
python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (24833 bytes), research/dashboard.json (43098 bytes), updated research/CLAIMS.md metrics block; accepted=276/898 unsupported=622
python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=276/898, unsupported=622; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

Python tests:

```text
python3 -m unittest tools.test_research_dashboard tests.test_sealed_preflight tests.test_extract_sealed_queries tests.test_sealed_report tests.test_evidence_source_identity tests.test_current_evidence_certificate_join tests.test_dependency_closure
Ran 64 tests in 7.166s
OK
python3 research/experiments/xcii678/test_classify_reserve.py -v
Ran 3 tests in 0.165s
OK
```

`tools/test_research_dashboard.py` was updated by one line to add
`research/sealed/reserve2/preregistration.json` to its canonical copy-fixture list;
without it the copied-tree test rendered `preregistration_present=false` while the
committed dashboard recorded the new canonical path as present. `research/CLAIMS.md`
bytes were unchanged by the dashboard regeneration (metrics block unchanged).

Rust tests (`cargo test --locked --offline --release ...`, run under 8G cap):

```text
tests/evidence_lifecycle.rs: test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/receipt_lint.rs: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/sealed_bench.rs: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/tools_emit.rs: test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/tools_guard.rs: test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/xcii228_sealed_freeze.rs: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2977401 rc=0 sampled_group_peak_rss_kb=367804 max_process_vmhwm_kb=65824 elapsed_s=4.039
```

## 8. Session footer

Session summary command:
`python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl --receipt research/receipts/xcii679-reserve2-run.md`.

## 9. Changed / new files (left uncommitted)

Modified tracked files:

```text
research/DASHBOARD.md
research/axis-a/sealed-reserve-spent.json
research/axis-a/sealed-reserve.json
research/dashboard.json
tools/test_research_dashboard.py
```

New files:

```text
research/axis-a/sealed-reserve-v2.json
research/axis-a/sealed-reserve-v2.json.ots
research/experiments/xcii678/README.md
research/experiments/xcii678/classify_reserve.py
research/experiments/xcii678/reserve-classification.json
research/experiments/xcii678/test_classify_reserve.py
research/receipts/xcii678-reserve-classification.md
research/receipts/xcii679-reserve2-run.md
research/sealed/reserve2/apply_spend.py
research/sealed/reserve2/blindness-check-prefreeze.txt
research/sealed/reserve2/build_preregistration.py
research/sealed/reserve2/freeze-attestation.json
research/sealed/reserve2/frozen.json
research/sealed/reserve2/guard-manifest.json
research/sealed/reserve2/harness-manifest-jail.json
research/sealed/reserve2/harness-manifest.json
research/sealed/reserve2/preflight-stamp.json
research/sealed/reserve2/preregistration.json
research/sealed/reserve2/preregistration.json.ots
research/sealed/reserve2/queries.json
research/sealed/reserve2/queries/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.txt
research/sealed/reserve2/queries/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.txt
research/sealed/reserve2/queries/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.txt
research/sealed/reserve2/sealed-results.csv
research/sealed/reserve2/select_reserve2.py
research/sealed/reserve2/targets.json
```

`.bench/xcii678/**` is git-ignored scratch. No file under `src/**` (production Rust source),
`TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts, `research/sealed/reserve1/**`,
`research/sealed/frozen.json`, `.bench/s2n-bignum/**`, or `.bench/problems.json` was
modified. `research/axis-a/sealed-reserve.md` was not modified because it was not in the
allowed write set; it still describes the 36-task/4-spent state.

## 10. Honesty and limits

- The reserve is a **protected, development-excluded evaluation reserve**, publicly
  enumerated in `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve.md`,
  and `research/receipts/xcii599-reserve.md`. This run is **task-id-selected and not
  blind**, and it is **not an independent-synthesis claim**. Preflight blindness passed
  only under the recorded `publicly-enumerated-reserve` task-id relaxation and the
  `deamont` op relaxation.
- Phase 1 classification is static, from public query shape only; no human proof file was
  opened. Proof paths in the reserve2 manifests carry SHA-256 identity computed by the
  sanctioned manifest tooling/selector by streaming hash only; no proof text was read or
  copied.
- `proved` means **the frozen emitter emitted an answer** (exit 0) for each target; it is
  not a kernel verdict, theorem closure, coverage change, or correctness adjudication. No
  kernel check was run. The 3 x86 deamont shapes matched the frozen constructor in public
  shape, and all 3 emitted answers; no coverage or synthesis claim beyond the recorded
  procedure is made.
- The OpenTimestamps proofs were pending remote calendar attestations at stamp time; no
  Bitcoin block confirmation is claimed.
- The statically classified 36-task set is the pre-spend reserve archived byte-identically
  as `research/axis-a/sealed-reserve-v2.json`; the active reserve is now 33 ids.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=11 elapsed_s=223.677 max_session_s=69.959 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
