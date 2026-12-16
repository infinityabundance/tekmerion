# XCII.672 — fresh-seed x86 `bignum_madd` schedule-reordering validation (T11.108.11)

Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging` at base commit
`58032b2` (`58032b289b674ddf2b88dad4b2007745b93d8f6c`). No commit, push, tag or
branch switch was performed. The existing blocked-attempt receipt
`research/receipts/xcii671-madd-fresh-seed.md` was left untouched.

Every capped command in this task used **8G** (the brief's explicit cap, lowering
the default 12G; no cap raise was requested) and
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl`.
All kernel sessions ran sequentially, one at a time, with absolute statement,
object, answer and workdir paths.

## 1. Resources and the 8G cap

Cap decision: the task brief explicitly sets the cap for every capped command to
**8G**; `tools/mem_guard.sh --cap 8G` requires `available ≥ 3 × 8G = 24G`.

Before any build (`.bench/xcii672/resource_before.txt`):

```
=== before build ===
2026-12-16T08:11:37Z
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         101          20           0           5          24
Swap:            125         124           0
$ free -m
               total        used        free      shared  buff/cache   available
Mem:          128480      103623       20503         808        5248       24857
Swap:         128479      127903         576
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  145G  89% /mnt/1tb_kingston
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=272988081
full avg10=0.00 avg60=0.00 avg300=0.00 total=271253109
$ tools/mem_guard.sh --cap 8G
mem_guard: available_gb=24 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=8 chosen_gb=8 verdict=allow reason=ok
mem_guard_rc=0
```

Phase boundary before Part B (`.bench/xcii672/resource_phase_b.txt`):

```
=== phase B boundary ===
2026-12-16T08:13:29Z
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         100          19           0           5          24
Swap:            125         124           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  145G  89% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 8G
mem_guard: available_gb=24 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=8 chosen_gb=8 verdict=allow reason=ok
mem_guard_rc=0
```

Phase boundary before the Part C sweep (`.bench/xcii672/resource_before_sweep.txt`):

```
=== before Part C sweep ===
2026-12-16T08:48:19Z
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         101          18           0           6          24
Swap:            125         124           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  145G  89% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 8G
mem_guard: available_gb=24 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=8 chosen_gb=8 verdict=allow reason=ok
mem_guard_rc=0
```

Resource readings at sweep chunk boundaries: available hovered at the threshold
(23–24 GB as integer `free -g`). Mid-sweep, the chunk-2 pre-check returned
`verdict=refuse` (`available=23G < 3*8G=24G`). **Procedural deviation, recorded
plainly:** that check and the sweep were in one shell line separated by `;`, so
the chunk-2 sweep still ran 5 variants while `available=23G`. The cap remained
8G, no OOM occurred and all five checks completed `rc=0`. After that, every
chunk was guarded with `until tools/mem_guard.sh --cap 8G; do sleep 10; done &&
...`; chunk 3 was held by one refusal before allowing, and chunk 4 was held by
two refusals before allowing. No further allocating command was run after a
refusal.

After the sweep (`.bench/xcii672/resource_after_sweep.txt`):

```
=== after sweep ===
2026-12-16T09:32:10Z
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         101          16           0           7          23
Swap:            125         124           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  144G  89% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 8G
mem_guard: REFUSE: available=23G < 3 * class_cap=24G (class=custom, cap=8G); stop and report instead of running
mem_guard: available_gb=23 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=7 chosen_gb=7 verdict=refuse reason=available_lt_3x_cap_stop_and_report_instead_of_running
mem_guard_rc=3
```

The final reading is after all runs finished; it triggered no additional capped
command. Disk stayed at 144–145G available, far above the 3 GB floor.

## 2. Part A — build, refreeze, artifacts

### 2.1 Release build

```
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl \
    tools/cap.sh --timeout 3600 8G -- cargo build --release --offline
Finished `release` profile [optimized] target(s) in 0.02s
cap.sh: group=2607014 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.035
```

Cargo reported the release profile up to date (no crate recompilation in this
invocation); the live binaries are the HEAD (`58032b2`) release build, with
digests below.

### 2.2 Freeze determinism, refreeze, store, verify, freeze test

```
$ python3 tools/freeze_sealed_engine.py --out .bench/xcii672/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii672/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out .bench/xcii672/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii672/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp .bench/xcii672/frozen_run1.json .bench/xcii672/frozen_run2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
$ sha256sum .bench/xcii672/frozen_run1.json .bench/xcii672/frozen_run2.json research/sealed/frozen.json
ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15  .bench/xcii672/frozen_run1.json
ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15  .bench/xcii672/frozen_run2.json
ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15  research/sealed/frozen.json
```

New release engine identity (recorded in `research/sealed/frozen.json`):

| item | sha256 | bytes |
| --- | --- | ---: |
| `target/release/emit_x86` | `03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446` | 6,155,664 |
| `target/release/emit` | `ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3` | 6,062,144 |
| `Cargo.lock` | `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d` | 2,392 |
| `research/sealed/frozen.json` | `ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15` | — |

Store, chmod and verify:

```
$ python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3 uncompressed=6062144 stored=1749024 path=research/sealed/artifacts/sha256/ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3.xz
store: emit_x86 digest=03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446 uncompressed=6155664 stored=1761808 path=research/sealed/artifacts/sha256/03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446.xz
store=ok stored=2 total_store_bytes=23989292 budget_bytes=20971520
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3 bytes=6062144 stored=1749024 path=research/sealed/artifacts/sha256/ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3.xz
verify: emit_x86 ok digest=03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446 bytes=6155664 stored=1761808 path=research/sealed/artifacts/sha256/03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

New artifact blob sizes (each < 8,388,608 bytes):

| blob | stored bytes |
| --- | ---: |
| `research/sealed/artifacts/sha256/03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446.xz` | 1,761,808 |
| `research/sealed/artifacts/sha256/ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3.xz` | 1,749,024 |

Freeze test:

```
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl \
    tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii228_sealed_freeze
    Finished `test` profile [optimized + debuginfo] target(s) in 0.35s
     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-3d668cacf0b3f41c)
running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.69s
cap.sh: group=2607251 rc=0 sampled_group_peak_rss_kb=83568 max_process_vmhwm_kb=51568 elapsed_s=1.052
```

### 2.3 Original madd and cmadd answer identity

Emitted once each with the refrozen release engine (capped 8G; `.bench/xcii672/baseline/`):

```
$ tools/cap.sh --timeout 300 8G -- target/release/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query /mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii672/baseline/madd.answer
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii672/baseline/madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2607410 rc=0 sampled_group_peak_rss_kb=67688 max_process_vmhwm_kb=73284 elapsed_s=0.220
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii672/baseline/madd.answer
169177 .bench/xcii672/baseline/madd.answer

$ tools/cap.sh --timeout 300 8G -- target/release/emit_x86 \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query /mnt/1tb_kingston/Tekmerion/.bench/xcii522/cmadd.statement.txt \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii672/baseline/cmadd.answer
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii672/baseline/cmadd.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
cap.sh: group=2607455 rc=0 sampled_group_peak_rss_kb=68144 max_process_vmhwm_kb=73744 elapsed_s=0.207
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii672/baseline/cmadd.answer
249701 .bench/xcii672/baseline/cmadd.answer
```

Both match the brief's expected digests and byte lengths exactly. No sealed
kernel check of the two original answers was run in this task; identity was
checked by re-emission and byte comparison. Input digests:

```
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  .bench/s2n-bignum/x86/generic/bignum_madd.o
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii339/x86madd/query.txt
88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1  .bench/s2n-bignum/x86/generic/bignum_cmadd.o
662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8  .bench/xcii522/cmadd.statement.txt
```

### 2.4 Live frozen-engine equality before/after generation and sweeps

Final explicit check (`.bench/xcii672/final_checks.out`):

```
emit target/release/emit expected ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3 live ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3 bytes_expected 6062144 bytes_live 6062144 MATCH True
emit_x86 target/release/emit_x86 expected 03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446 live 03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446 bytes_expected 6155664 bytes_live 6155664 MATCH True
Cargo.lock expected 259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d live 259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d bytes_expected 2392 bytes_live 2392 MATCH True
```

The generator verified the live freeze before and after generation
(`generator-manifest.json`: `freeze_identical_before_after=true`, both
`frozen_json_sha256=ee004a...`, checks `emit_x86`, `emit`, `Cargo.lock` all
`match=true`); the Part B manifest records `freeze_unchanged=true`; the Part C
sweep manifest and `sweep-freeze.json` record `freeze_unchanged=true`.

## 3. Part B — re-check of the 16 XCII.669 passing variants not rerun by XCII.670

Derivation from the committed manifests: XCII.669 has 47 variants, 26
`checked`; XCII.670 reran 31 rows (21 previously failing + 10 previously
passing), leaving 16 previously passing variants not rerun: 9 fresh
(`fresh_001, 003, 004, 009, 010, 011, 012, 013, 014`) and 7 transferred
(`transferred_007, 008, 011, 012, 013, 014, 022`). Each was emitted once with
the frozen release `emit_x86` via `tools/cap.sh --timeout 300 8G`, then
sequentially kernel-checked via `tools/cap.sh --timeout 900 8G --
tools/sealed_capture.sh ... --cap 8G --timeout 900 --exec-ctor
X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii672/b_<part>_<idx>`.
Command/output for the first row, verbatim summary:

```
$ python3 research/experiments/xcii672/run_part_b.py --max 4
part-b freeze before: ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15 03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446 ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3 259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d
[ 1/16] fresh_001          status=checked checked=True hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch ans_eq_669=True rc=5 127.0s
...
[16/16] transferred_022    status=checked checked=True hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch ans_eq_669=True rc=5 127.1s
part-b counts: {"admission_classes": {"ObjectMismatch": 16}, "answer_differs_xcii669": 0, "answer_matches_xcii669": 16, "checked": 16, "not_checked": 0, "total": 16}
part-b freeze unchanged: True
```

Decision rule for `checked`: verdict line
`status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3` and
verdict `object_sha256` equal to the variant's own object digest. All 16 meet it;
all 16 new answer digests equal their XCII.669 answer digests (and bytes); zero
failures, zero tactic exceptions, zero residual goals, zero capped runs. The
wrapper `sealed_rc=5` is the expected adjudicator identity refusal because the
pinned expected object is the original:

```
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "<variant object sha256>" }
```

### Part B per-variant table (`research/experiments/xcii672/part_b-manifest.json`)

| tag | object_sha256 | XCII.669 answer sha256 | new answer sha256 | match | verdict | residual | admission | rc | elapsed_s |
| --- | --- | --- | --- | --- | --- | --- | --- | ---: | ---: |
| `fresh_001` | `9751463660f3e19e27a8fe81e77b5aa988d3829d8e48fb089ccb7e7711db48e0` | `7139899c16395feacc11bff357a33963b2530e21c17baf0d95bae14607ddd583` | `7139899c16395feacc11bff357a33963b2530e21c17baf0d95bae14607ddd583` | True | checked | none (closed) | ObjectMismatch | 5 | 126.957 |
| `fresh_003` | `3e9728a0cf1714771d14951320b99ace96abba98ab47c78edd48cc4b0ec9081d` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | True | checked | none (closed) | ObjectMismatch | 5 | 127.176 |
| `fresh_004` | `ec8597e7275c66cc7469632c387f4f9135410e3f96b7f5bc66ec7acf5ae4beec` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | True | checked | none (closed) | ObjectMismatch | 5 | 126.920 |
| `fresh_009` | `7367fd8410232140a94b6a5e890fa5d4e0d466914f57e1a441c4fdbe4752e612` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | True | checked | none (closed) | ObjectMismatch | 5 | 126.866 |
| `fresh_010` | `7694638a5abce01121ace6c39d0909366bd19ed7e10c0968e852bcb6bf4d7a9a` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | True | checked | none (closed) | ObjectMismatch | 5 | 126.676 |
| `fresh_011` | `1f77daf1facbba4214dc1e2dda3df2bd6c445c645cd0d4f7e0b732e4ba78b212` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | True | checked | none (closed) | ObjectMismatch | 5 | 126.809 |
| `fresh_012` | `d8805e44cd2ba7bda0f48455ab40e1034c4fc23b92aa936c2fa8c4aee67378ed` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | True | checked | none (closed) | ObjectMismatch | 5 | 127.111 |
| `fresh_013` | `88d76a5d402ac2e31b6e5d3349cbdb424d64599d21c8257080b87a3afdf7f01c` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | True | checked | none (closed) | ObjectMismatch | 5 | 127.707 |
| `fresh_014` | `e6f14b10dd96321d20c753e371ae55d64f1eed2b5a006089297433a9708bdeb5` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | True | checked | none (closed) | ObjectMismatch | 5 | 127.316 |
| `transferred_007` | `37165fe17dc29aada7812b27607137dede221d7bf9e653154622743db46a1f86` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 126.793 |
| `transferred_008` | `cbaafc3c91c2566d6eda8bf9be95a77e4e9bfde8654bff3c5bda2d36dfd4ed57` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 126.774 |
| `transferred_011` | `68fda7eab40e4162eae5a8831ca40ff6e64a17c58630a6b946004b5ed08ce8b0` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 126.103 |
| `transferred_012` | `06c730025204e2b3dc995a1cbe3005cd65b4c223d4be080d5f872a14e08bf1ce` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 127.152 |
| `transferred_013` | `4148976f44e991630dd56c3cc202ab79947b60e96428ad95bb371db07fc47f82` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 127.169 |
| `transferred_014` | `21b8deccd3749a10b92b5fe47068b0072910639571b362ea4a485ad5d16b7430` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 126.534 |
| `transferred_022` | `a5d5c501f7f645f308265ca29a147b67f53ffbea4f56f1f440f0e0a46e1410fb` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 127.130 |

## 4. Part C — fresh-seed schedule-reordering population (seed 6721)

Fresh seed `6721` is distinct from prior madd seeds `[464, 4641, 4661, 5331,
5332, 5333, 5334, 5335, 5336, 6692]` and prior cmadd seeds `[6551, 6552, 6553,
6641, 6642, 6643, 6661, 6662, 6663]` (inspected in committed manifests/receipts
for XCII.464/533/534/548/669/670). Target 20 distinct objects from a 200-candidate
budget, window 3, conservative independence-checked `generate_reorders`.

Dedupe sets used (object digests from each committed manifest):

| manifest | sha256 | digests |
| --- | --- | ---: |
| `research/experiments/xcii464/manifest.json` | `c3c6986b17004210279575d9e91a358c0ac62bfc72ff482023c97c6b23ebc28c` | 150 |
| `research/experiments/xcii533/variant-manifest.json` | `c96b5ee969dd0d26fd06e65e4a08fcd9aa48a07387092f81a2fc27681b298a83` | 150 |
| `research/experiments/xcii534/generator-manifest.json` | `b151fc898ab44f48e71ce3b5228517ba5ca319610e754b36b6b408ce0762c595` | 50 |
| `research/experiments/xcii548/generator-manifest.json` | `ef60ddd95455636d89ae74dfa4598ceb262fe151f5aa1e60f216cef45f54be2d` | 148 |
| `research/experiments/xcii669/generator-manifest.json` | `93bff6386900b3d78e0d5a36f33ba09871e3becf6ab67b31457f2eee9c51ec42` | 20 |
| `research/experiments/xcii669/variant-manifest.json` | `51f71fe2dbe034d0c50aefe7755b807d0e63aa44930f29fd68eab8398ba94bb9` | 47 |
| union prior | — | 481 |
| plus original object | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` | 1 |

`research/experiments/xcii464/variant-manifest.json` carries the same 150-digest
set as `xcii464/manifest.json`; XCII.670's 31 rerun digests are a subset of the
XCII.669 variant-manifest set, so no extra prior digests arise from XCII.670.

Generation (`python3 research/experiments/xcii672/generate_madd_variants.py`,
with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl`):

```
schedule_reordering: 200 candidates (seed=6721, window=3, target=20)
...
schedule_reordering        attempts=36 generated=200 consumed=36 selected=20 emitted=20 refused=0 duplicates=16 skipped=16 classes={}
total_variants=20 distinct=20
manifest=research/experiments/xcii672/generator-manifest.json
```

16 duplicates were skipped, all `prior-manifest` (0 original, 0
previously-selected-this-run); 20 distinct objects selected, 20/20 emitted once
through `tools/cap.sh --timeout 300 8G`; 0 assemble/source/layout/control-flow
failures; all labels/branch targets/source-control instructions and decoded
control flow preserved; all 20 have `layout_changed=false`, `ret=0x8e`,
`span=0x8f`, `exit=0x84`, so all generated queries equal the frozen query
(sha256 `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`).
Baseline original emission inside the generator reproduced
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` / 169,177 B.
`test_generator.py`: 10 tests, OK.

Sequential kernel sweep (`research/experiments/xcii672/run_sweep.py`, workdirs
`/mnt/1tb_kingston/Tekmerion/.bench/xcii672/fresh_<idx>`, capped 8G, timeout
900; first 5 per chunk, guarded by `mem_guard` after the chunk-2 incident
above):

```
sweep: ledger=.bench/xcii672/sessions.jsonl records_before=165
sweep: freeze ok emit_x86=03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446 emit=ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d frozen_json=ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15 rev=58032b289b67
[16/20] fresh schedule_reordering  015 checked      hyp=0 frees=0 mask=1,2,3 theorem=BIGNUM_MADD_CORRECT bound=True adm=ObjectMismatch rc=5 127.4s
...
[20/20] fresh schedule_reordering  019 checked      hyp=0 frees=0 mask=1,2,3 theorem=BIGNUM_MADD_CORRECT bound=True adm=ObjectMismatch rc=5 126.7s
sweep: freeze unchanged after run
counts: {"fresh": {"capped": 0, "compile_or_link_failed": 0, "emitted": 20, "kernel_checked": 20, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 20}, "overall": {...same...}}
pass_rates: {"fresh": {"emitted_over_total": "20/20", "emitted_percent": 100.0, "kernel_checked_over_emitted": "20/20", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "20/20", "kernel_checked_over_total_percent": 100.0}, ...}
admission_class_counts: {"ObjectMismatch": 20}
stop: completed all 20 variants
```

### Part C per-variant table (`research/experiments/xcii672/variant-manifest.json`)

Full mutation operation lists (`mutations.operations`) and source diffs
(`mutations.source_diff`) are recorded per variant in
`generator-manifest.json` and `variant-manifest.json`. All variants are
`walk` schedules under seed 6721, window 3.

| idx | cand | mutations | seed | object_sha256 | query | answer_sha256 | answer=std | verdict | residual | admission | rc | elapsed_s |
| ---: | ---: | --- | ---: | --- | --- | --- | --- | --- | --- | --- | ---: | ---: |
| 000 | 14 | walk(ops=2) | 6721 | `64571167d37b1bc502cc94305305010c09095b0aaf298fb90e468b16855e7766` | =frozen (`2d220a2899fe`) | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 126.908 |
| 001 | 15 | walk(ops=3) | 6721 | `6345910464a07efaf194532cec359176841c8c4b60ce5c6862408a7790548438` | =frozen (`2d220a2899fe`) | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | True | checked | none (closed) | ObjectMismatch | 5 | 126.725 |
| 002 | 16 | walk(ops=4) | 6721 | `08f031745446340981cfffb0d46c18e66c1edfd27e7a31a4cce9ab409b14210b` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 126.641 |
| 003 | 17 | walk(ops=5) | 6721 | `dc6ad1dfc1a5e4e5ddbcd54276d7309fc04d9332da206bd34ef97a5facb120d8` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 126.603 |
| 004 | 18 | walk(ops=6) | 6721 | `2f986ad914cf66e4fcde50568f3cefb2e17e30997003f10dec7f22bc8259910b` | =frozen (`2d220a2899fe`) | `612bd97e2434f647517357ffd9d3fdc788add6606853c274921552310be0c571` | False | checked | none (closed) | ObjectMismatch | 5 | 126.904 |
| 005 | 19 | walk(ops=7) | 6721 | `dd9bba5b6cb76674fcb4ce026931fcfc5c46bf0be678e784df52120a5d65902d` | =frozen (`2d220a2899fe`) | `612bd97e2434f647517357ffd9d3fdc788add6606853c274921552310be0c571` | False | checked | none (closed) | ObjectMismatch | 5 | 126.864 |
| 006 | 20 | walk(ops=8) | 6721 | `b4ff77d5b42907f724d0276446d746c7ea0ab08ad024ed6559bf7766e7348bb8` | =frozen (`2d220a2899fe`) | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` | False | checked | none (closed) | ObjectMismatch | 5 | 126.438 |
| 007 | 21 | walk(ops=9) | 6721 | `b7cd2e1549882a55b4e3e51435913748af9f6041646d3385d7c17e2ebb80b6ef` | =frozen (`2d220a2899fe`) | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` | False | checked | none (closed) | ObjectMismatch | 5 | 127.018 |
| 008 | 22 | walk(ops=10) | 6721 | `719ac2be5b0bb514d92f08a21f8155c0407589630adf122ef2b6a7fa9e222476` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 127.042 |
| 009 | 23 | walk(ops=11) | 6721 | `a1e883bc124ed8015af8126fae7d3b3d1324e1f3aa35f087b56cc3b9f23308ab` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 126.908 |
| 010 | 24 | walk(ops=13) | 6721 | `b5d3ce374522c04fcdc5abb9d3ca85b83ed25a15cc95e57a6965ff8751b8dbfd` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 125.976 |
| 011 | 25 | walk(ops=14) | 6721 | `455dadb2e87e4ff1e9349ae3e667faf0fe89f3baa338af68e550c515df59ebf1` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 126.787 |
| 012 | 26 | walk(ops=15) | 6721 | `9ac0ea73edaef95775f91bba7cc9dff698e46c4df65a4bd9ad436b61b2c8aaa9` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 126.536 |
| 013 | 27 | walk(ops=16) | 6721 | `3c134dabdd5214d0bec09fbbbd4bb73d8820b86e64af95e4e7c5504ddc77ceb1` | =frozen (`2d220a2899fe`) | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` | False | checked | none (closed) | ObjectMismatch | 5 | 128.107 |
| 014 | 29 | walk(ops=3) | 6721 | `5f70d05c310513396a27d388eda0db2769c848683a801e3c1d748a897bc2303b` | =frozen (`2d220a2899fe`) | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | False | checked | none (closed) | ObjectMismatch | 5 | 126.904 |
| 015 | 30 | walk(ops=4) | 6721 | `f47779255897201df33cb06c5823d18cd1052e9a558196a2ce74c2fb3d5b1350` | =frozen (`2d220a2899fe`) | `612bd97e2434f647517357ffd9d3fdc788add6606853c274921552310be0c571` | False | checked | none (closed) | ObjectMismatch | 5 | 127.411 |
| 016 | 32 | walk(ops=5) | 6721 | `912aa1683d10b77fdd8cdb90583333078c4e9d1523c8ee5b72bd5132e86045a6` | =frozen (`2d220a2899fe`) | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` | False | checked | none (closed) | ObjectMismatch | 5 | 126.844 |
| 017 | 33 | walk(ops=6) | 6721 | `5d6dfeea03eb304551561755e1295425173d4dfa416ae5d4f22d990025020356` | =frozen (`2d220a2899fe`) | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` | False | checked | none (closed) | ObjectMismatch | 5 | 126.146 |
| 018 | 34 | walk(ops=7) | 6721 | `d88016efb40095a67c52c60e096fc8707effde3c251fda524066028838a22dd5` | =frozen (`2d220a2899fe`) | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` | False | checked | none (closed) | ObjectMismatch | 5 | 127.510 |
| 019 | 35 | walk(ops=8) | 6721 | `8a3053f7bb44d0565fe32fd1d86741fbc5fb6dc26cf4666fe659f2d7fa288a4c` | =frozen (`2d220a2899fe`) | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` | False | checked | none (closed) | ObjectMismatch | 5 | 126.685 |

All 20 queries equal the frozen query (unique query sha256 count 1:
`2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`). Answer
digest groups (recorded, not used as verdicts): 2 variants share the standard
answer `ac6c...`, and the other 18 fall into 4 groups
(`13ceb9020acd` x8, `f757de365836` x4, `612bd97e2434` x3, `7a9307409fcf` x3).

## 5. Overall pass rates and failures

| part | emitted | kernel checked | checked/emitted | admission classes |
| --- | ---: | ---: | ---: | --- |
| Part B re-check | 16/16 | 16/16 | 16/16 (100.0%) | `{'ObjectMismatch': 16}` |
| Part C fresh (seed 6721) | 20/20 | 20/20 | 20/20 (100.0%) | `{'ObjectMismatch': 20}` |
| overall B+C | 36/36 | 36/36 | 36/36 (100.0%) | `{'ObjectMismatch': 36}` |

Exact failure text: **none**. There were zero capped, compile/link, not-emitted,
residual-goal, or tactic-failure verdicts in Part B or Part C. Every checked
verdict line has the form below (sample from Part C variant 000):

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=64571167d37b1bc502cc94305305010c09095b0aaf298fb90e468b16855e7766
```

For checked variants the wrapper rc=5 is the expected adjudicator identity
refusal (`ObjectMismatch`: expected original object digest, found the variant's
own object digest), and the kernel verdict's `object_sha256` equals the variant
object digest.

## 6. Commands and artifacts

Key commands (all capped commands carried `TEKMERION_CAP_LEDGER=
/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl` and `8G`):

```
tools/cap.sh --timeout 3600 8G -- cargo build --release --offline
python3 tools/freeze_sealed_engine.py --out .bench/xcii672/frozen_run1.json
python3 tools/freeze_sealed_engine.py --out .bench/xcii672/frozen_run2.json
cmp .bench/xcii672/frozen_run1.json .bench/xcii672/frozen_run2.json
python3 tools/freeze_sealed_engine.py
python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
chmod 644 research/sealed/artifacts/sha256/*.xz
python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii228_sealed_freeze
python3 research/experiments/xcii672/test_generator.py
python3 research/experiments/xcii672/generate_madd_variants.py
python3 research/experiments/xcii672/run_part_b.py            # --max 4 x4 chunks
python3 research/experiments/xcii672/run_sweep.py             # --max 5 x4 chunks
python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl \
  --receipt research/receipts/xcii672-madd-fresh-seed.md
```

Committed/working-tree files changed or added (git status; `.bench/**` is
scratch and git-ignored):

```
 M research/sealed/frozen.json
?? research/experiments/xcii672/               (generate_madd_variants.py, run_sweep.py,
                                                run_part_b.py, test_generator.py, README.md,
                                                generator-manifest.json, variant-manifest.json,
                                                part_b-manifest.json, sweep-freeze.json)
?? research/receipts/xcii671-madd-fresh-seed.md  (pre-existing blocked receipt, untouched)
?? research/receipts/xcii672-madd-fresh-seed.md  (this receipt)
?? research/sealed/artifacts/sha256/03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446.xz
?? research/sealed/artifacts/sha256/ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3.xz
```

Staged scratch objects live under `.bench/s2n-bignum/x86/generic/bignum_madd_xcii672_schedule_reordering_*.o`
(git-ignored). The historical experiment dirs/receipts listed in the brief were
not modified.

## 7. Honesty, limits and boundary

- All Part C mutations are development-exposed same-algorithm schedule mutations
  only (conservative independence-checked reorderings, window 3, seed 6721).
  This is **not** coverage, **not** blind synthesis, and **not** independent
  construction; seed 6721 becomes development-exposed after this run.
- Part B re-checks previously development-exposed XCII.669 variants. Verdicts
  bind to the variant object (`verdict object_sha256 == variant object_sha256`);
  no inference is drawn from answer-digest equality with the standard answer.
- All 20 fresh variants preserve the original layout, so every generated query
  equals the frozen query; this task does not exercise layout-numeral changes.
- The chunk-2 resource-gate incident is reported in §1: `mem_guard` refused at
  `available=23G`, but a non-guarded shell line started the 5-variant chunk
  anyway; cap remained 8G, no OOM, all rc=0. Subsequent chunks were strictly
  gated and held until `verdict=allow`. The post-sweep reading again returned
  `refuse` at 23G after all runs had completed.
- No claim is made about official benchmark pass@1; a generated query is a
  specification-layout adaptation. The 8G cap is the brief's explicit choice;
  no cap raise was requested or used.
- No commit, push, tag or branch switch was performed.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=185 elapsed_s=9139.175 max_session_s=128.103 nonzero_rc=36
<!-- END TEKMERION_HARNESS_SESSIONS -->
