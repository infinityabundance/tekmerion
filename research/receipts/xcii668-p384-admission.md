# XCII.668 — official-evaluator-OK `x86.bignum_demont_p384` and `x86.bignum_demont_p384_alt` admitted to the canonical coverage ledger (+2 coverage)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `de86d5fba48f1a280dd3979985e15b114fef319c` (base commit; no commit, push, branch switch, tag or stash was made)
- **Deliverable:** admit `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` and `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT`, already kernel-checked by the orchestrator's independent sealed runs (`.bench/xcii667/verify_sealed_p384*`, logs `.bench/xcii667/verify/p384.sealed.out` / `p384_alt.sealed.out`), through the sanctioned XCII.649/XCII.636 evidence cycle: engine refreeze, frozen artifact store, official evaluator, append-only bindings, dependency-closed replay, measured provenance, ledger flip, summary, identity audit, emission census, bound observations, construction records, canonical folds, dashboard and tests.
- **Result in one line:** both answers (`b9e361d0…`, 4,314 B; `c493b8ce…`, 4,318 B) are **`OK`** under the unmodified official evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped session; the ledger moves **274 → 276 / 898 accepted** (x86 **146 → 148 / 435**, unsupported **624 → 622**), and both new rows are `official_accepted`, `solver-free`, measured `structural`, `generated:research/receipts/xcii668-p384-admission.md`, `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`, with honest construction records recording `method=emitter`, `independently_constructed=no`, exposure `development-exposed` and `human_proof_consulted=yes`.

No `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts, sealed inputs or historical experiment directories were modified. Scratch lives under git-ignored `.bench/xcii668/**`.

## 0. Resource record

`free -g` at dispatch (`.bench/xcii668/free_before.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          56          43           0          26          69
Swap:            125         107          17
```

`df -h /mnt/1tb_kingston` at dispatch: `149G` available, `89%` used. Available RAM 69 GB ≥ 3 × 12 GB; disk 149 GB ≥ 3 GB.

After the final capped run (`.bench/xcii668/free_after.txt`, `df_after.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          54          38           0          31          70
Swap:            125         112          13
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  148G  89% /mnt/1tb_kingston
```

Every capped command used `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii668/sessions.jsonl` and `tools/cap.sh`; no cap fired; HOL/evaluator/kernel sessions ran one at a time and sequentially. Verbatim `cap.sh:` lines from the session ledger (26 sessions, 2 nonzero — the stale-README test rc=101 and the first full-Python run rc=1 before regenerating the derived sealed-report; both are recorded in §9):

```text
# cargo build debug / release (12G)
cap.sh: group=1539235 rc=0 sampled_group_peak_rss_kb=25104 max_process_vmhwm_kb=25600 elapsed_s=0.085
cap.sh: group=1539308 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.024

# xcii228_sealed_freeze (12G / 1200 s)
cap.sh: group=1540298 rc=0 sampled_group_peak_rss_kb=120876 max_process_vmhwm_kb=134260 elapsed_s=0.840

# emitter verification: debug p384 / debug alt / release p384 / release alt (12G)
cap.sh: group=1540468 rc=0 sampled_group_peak_rss_kb=64232 max_process_vmhwm_kb=68500 elapsed_s=0.248
cap.sh: group=1540505 rc=0 sampled_group_peak_rss_kb=64608 max_process_vmhwm_kb=69084 elapsed_s=0.247
cap.sh: group=1540542 rc=0 sampled_group_peak_rss_kb=67348 max_process_vmhwm_kb=72584 elapsed_s=0.205
cap.sh: group=1540579 rc=0 sampled_group_peak_rss_kb=68280 max_process_vmhwm_kb=73852 elapsed_s=0.203

# official evaluator p384: combine (12G / 3000 s), run-answers (12G / 3000 s)
cap.sh: group=1540648 rc=0 sampled_group_peak_rss_kb=310032 max_process_vmhwm_kb=182716 elapsed_s=2.821
cap.sh: group=1540787 rc=0 sampled_group_peak_rss_kb=845100 max_process_vmhwm_kb=735888 elapsed_s=66.870

# official evaluator p384_alt: combine, run-answers
cap.sh: group=1543182 rc=0 sampled_group_peak_rss_kb=262504 max_process_vmhwm_kb=183096 elapsed_s=2.777
cap.sh: group=1543312 rc=0 sampled_group_peak_rss_kb=840776 max_process_vmhwm_kb=744732 elapsed_s=67.271

# dependency-closed replay chunk p384: compile module, compile main, link, run (12G / 3600 s)
cap.sh: group=1548043 rc=0 sampled_group_peak_rss_kb=31108 max_process_vmhwm_kb=13656 elapsed_s=0.321
cap.sh: group=1548123 rc=0 sampled_group_peak_rss_kb=31204 max_process_vmhwm_kb=13648 elapsed_s=0.076
cap.sh: group=1548166 rc=0 sampled_group_peak_rss_kb=29492 max_process_vmhwm_kb=23084 elapsed_s=0.239
cap.sh: group=1548248 rc=0 sampled_group_peak_rss_kb=366076 max_process_vmhwm_kb=366076 elapsed_s=62.225

# dependency-closed replay chunk p384_alt: compile module, compile main, link, run
cap.sh: group=1551731 rc=0 sampled_group_peak_rss_kb=31080 max_process_vmhwm_kb=13664 elapsed_s=0.315
cap.sh: group=1551811 rc=0 sampled_group_peak_rss_kb=31628 max_process_vmhwm_kb=13644 elapsed_s=0.074
cap.sh: group=1551854 rc=0 sampled_group_peak_rss_kb=29476 max_process_vmhwm_kb=25360 elapsed_s=0.222
cap.sh: group=1551941 rc=0 sampled_group_peak_rss_kb=362796 max_process_vmhwm_kb=362796 elapsed_s=62.824

# emission census (276 tasks, 12G / 1800 s)
cap.sh: group=1557541 rc=0 sampled_group_peak_rss_kb=328232 max_process_vmhwm_kb=187092 elapsed_s=88.908

# canonical fold --bound-observations (8G / 1200 s)
cap.sh: group=1563637 rc=0 sampled_group_peak_rss_kb=69116 max_process_vmhwm_kb=70520 elapsed_s=44.963

# Rust tests (12G / 2400 s; readme_release_identity rc=101 on stale README, see §9)
cap.sh: group=1566684 rc=101 sampled_group_peak_rss_kb=1279916 max_process_vmhwm_kb=257972 elapsed_s=3.569

# python dependency-closure suite (12G / 600 s)
cap.sh: group=1567381 rc=0 sampled_group_peak_rss_kb=64156 max_process_vmhwm_kb=33324 elapsed_s=1.025

# xcii218_sealed_targets + xcii228_sealed_freeze (12G / 1200 s)
cap.sh: group=1567531 rc=0 sampled_group_peak_rss_kb=114696 max_process_vmhwm_kb=84816 elapsed_s=1.942

# first full Python discover (12G / 600 s; rc=1 on stale derived sealed-report, fixed in §8)
cap.sh: group=1568792 rc=1 sampled_group_peak_rss_kb=225088 max_process_vmhwm_kb=190140 elapsed_s=8.425

# final full Python discover (12G / 600 s)
cap.sh: group=1573000 rc=0 sampled_group_peak_rss_kb=250288 max_process_vmhwm_kb=206408 elapsed_s=8.242
```

## 1. Inputs — exact adjudicated bytes

```console
$ sha256sum .bench/xcii667/verify/p384.answer .bench/xcii667/verify/p384_alt.answer \
    .bench/xcii668/p384.answer .bench/xcii668/p384_alt.answer \
    .bench/s2n-bignum/x86/p384/bignum_demont_p384.o \
    .bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o \
    research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt \
    research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt
b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12  .bench/xcii667/verify/p384.answer
c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488  .bench/xcii667/verify/p384_alt.answer
b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12  .bench/xcii668/p384.answer
c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488  .bench/xcii668/p384_alt.answer
e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f  .bench/s2n-bignum/x86/p384/bignum_demont_p384.o
6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014  .bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o
5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4  research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt
7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8  research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt
$ wc -c .bench/xcii668/p384.answer .bench/xcii668/p384_alt.answer
4314 .bench/xcii668/p384.answer
4318 .bench/xcii668/p384_alt.answer
```

Capture logs and workdir manifests (orchestrator's independent sealed checks):

```console
$ sha256sum .bench/xcii667/verify/p384.sealed.out .bench/xcii667/verify/p384_alt.sealed.out \
    .bench/xcii667/verify_sealed_p384/answer.fed .bench/xcii667/verify_sealed_p384_alt/answer.fed \
    .bench/xcii667/verify_sealed_p384/manifest.txt .bench/xcii667/verify_sealed_p384_alt/manifest.txt
fe8a63a2599c79aa88d0d23b0c99fe6b598c94e33113d63d6bd294d1b7d18753  .bench/xcii667/verify/p384.sealed.out
36484dd2843655bf21956ce8c45006d48954acd8bf37442788721f0418ad4950  .bench/xcii667/verify/p384_alt.sealed.out
b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12  .bench/xcii667/verify_sealed_p384/answer.fed
c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488  .bench/xcii667/verify_sealed_p384_alt/answer.fed
d652317718418acf5cd34e5590723d94768079982b93326bdb06f846b3e3d277  .bench/xcii667/verify_sealed_p384/manifest.txt
efd76db769310318584bf126e24e340330457912d94d1520cb379a0ef70e2068  .bench/xcii667/verify_sealed_p384_alt/manifest.txt
```

Decisive capture-log lines (both logs):

```text
===EXPECTED=== 3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P384_CORRECT conclusion_sha256=3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f
===RESIDUAL===
===CLOSED===
CheckedVerdict theorem=BIGNUM_DEMONT_P384_CORRECT conclusion_sha256=3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b answer_sha256=b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12 object_sha256=e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0

===EXPECTED=== 5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P384_ALT_CORRECT conclusion_sha256=5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014
===RESIDUAL===
===CLOSED===
CheckedVerdict theorem=BIGNUM_DEMONT_P384_ALT_CORRECT conclusion_sha256=5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508 answer_sha256=c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488 object_sha256=6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

## 2. Engine rebuild, refreeze, frozen artifacts

Commands under `tools/cap.sh` (12G) with `TEKMERION_CAP_LEDGER`:

```console
$ cargo build --offline
   Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
cap.sh: group=1539235 rc=0 sampled_group_peak_rss_kb=25104 max_process_vmhwm_kb=25600 elapsed_s=0.085

$ cargo build --release --offline
   Finished `release` profile [optimized + debuginfo] target(s) in 0.00s
cap.sh: group=1539308 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.024
```

Emitter digest nuance recorded honestly: `target/debug` alternates between the cargo dev-profile and test-profile builds of the same `de86d5f` source (the repository's `[profile.test] opt-level = 1`). At dispatch the test-profile binaries were `emit=4374647cf21f…`, `emit_x86=1a58fd28d0f8…`, `adjudicate=d05785436f7d…`; `cargo build --offline` materialised the dev-profile binaries `emit=b8a1bd86d436…`, `emit_x86=c0bccd70a6db…`, `adjudicate=473d8808bc55…`; the subsequent XCII.228 `cargo test` again placed the test-profile build (`4374647c…`, `1a58fd28…`, `d0578543…`) at `target/debug/`. The release binaries were already the current-source build and are unchanged throughout: `emit=55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9` (6,054,072 B), `emit_x86=546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2` (6,147,592 B). `target/debug/adjudicate` at `d0578543…` matches the orchestrator sealed-capture manifests.

Both emitters reproduce the adjudicated answers byte-for-byte (debug and release, four runs under cap):

```console
$ target/debug/emit_x86 --task x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT \
    --query research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt \
    --object .bench/s2n-bignum/x86/p384/bignum_demont_p384.o --mode answer --out .bench/xcii668/emit/debug_p384.answer
$ target/debug/emit_x86 --task x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT ...
$ target/release/emit_x86 --task x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT ...
$ target/release/emit_x86 --task x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT ...
$ sha256sum .bench/xcii668/emit/*.answer
c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488  .bench/xcii668/emit/debug_p384_alt.answer
b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12  .bench/xcii668/emit/debug_p384.answer
c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488  .bench/xcii668/emit/release_p384_alt.answer
b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12  .bench/xcii668/emit/release_p384.answer
```

Refreeze (two scratch runs byte-identical, then committed):

```console
$ python3 tools/freeze_sealed_engine.py --out .bench/xcii668/frozen.first.json
freeze_sealed_engine: wrote .bench/xcii668/frozen.first.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out .bench/xcii668/frozen.second.json
freeze_sealed_engine: wrote .bench/xcii668/frozen.second.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp .bench/xcii668/frozen.first.json .bench/xcii668/frozen.second.json && echo freeze_two_runs_identical=yes
freeze_two_runs_identical=yes
$ sha256sum .bench/xcii668/frozen.first.json .bench/xcii668/frozen.second.json research/sealed/frozen.json
b8a53011cc2759bdd416ab57725f11daa64d5b835adc2a8a0769f5f6df42e259  .bench/xcii668/frozen.first.json
b8a53011cc2759bdd416ab57725f11daa64d5b835adc2a8a0769f5f6df42e259  .bench/xcii668/frozen.second.json
84ad7d6a2f8f5a4b3132948286c4bb4b27435afe3deb88d7bbd2013532b9195a  research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ sha256sum research/sealed/frozen.json
b8a53011cc2759bdd416ab57725f11daa64d5b835adc2a8a0769f5f6df42e259  research/sealed/frozen.json
```

Frozen artifact store (new release blobs < 8,388,608 bytes; `chmod 644`; verify):

```console
$ python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9 uncompressed=6054072 stored=1746240 path=research/sealed/artifacts/sha256/55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9.xz
store: emit_x86 digest=546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2 uncompressed=6147592 stored=1758896 path=research/sealed/artifacts/sha256/546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2.xz
store=ok stored=2 total_store_bytes=20478460 budget_bytes=20971520
$ chmod 644 research/sealed/artifacts/sha256/55b7d220....xz research/sealed/artifacts/sha256/546e88a4....xz
$ ls -l research/sealed/artifacts/sha256/55b7d220....xz research/sealed/artifacts/sha256/546e88a4....xz
-rw-r--r-- 1 one one 1758896 ... 546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2.xz
-rw-r--r-- 1 one one 1746240 ... 55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9.xz
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=55b7d220... bytes=6054072 stored=1746240 path=research/sealed/artifacts/sha256/55b7d220....xz
verify: emit_x86 ok digest=546e88a4... bytes=6147592 stored=1758896 path=research/sealed/artifacts/sha256/546e88a4....xz
verify=ok artifacts=2 store=research/sealed/artifacts
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok
test result: ok. 5 passed; 0 failed
cap.sh: group=1540298 rc=0 sampled_group_peak_rss_kb=120876 max_process_vmhwm_kb=134260 elapsed_s=0.840
```

## 3. Official evaluator (unmodified, one run per answer)

Fresh single-task work dirs `.bench/s2n-bignum-bench/work-xcii668-p384/<TASK>/answer.txt` and `work-xcii668-p384_alt/<TASK>/answer.txt` (sha256 `b9e361d0…` / `c493b8ce…`). Unmodified `combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`.

```console
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii668-p384 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT: syntactic check PASSED
eval-20261216_033639
cap.sh: group=1540648 rc=0 sampled_group_peak_rss_kb=310032 max_process_vmhwm_kb=182716 elapsed_s=2.821

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261216_033639 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261216_033639/ml_files_x86_bignum_demont_p384.ml: Compiling
    * HOL-Light syntax in effect *
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261216_033639/ml_files_x86_bignum_demont_p384.ml: Running
cap.sh: group=1540787 rc=0 sampled_group_peak_rss_kb=845100 max_process_vmhwm_kb=735888 elapsed_s=66.870

$ od -c eval-20261216_033639/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261216_033639/ml_files_x86_bignum_demont_p384.run.outlog
PROFILE x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 6.997 OK
$ wc -c eval-20261216_033639/ml_files_x86_bignum_demont_p384.run.errlog
0 eval-20261216_033639/ml_files_x86_bignum_demont_p384.run.errlog
$ sha256sum eval-20261216_033639/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.judge.txt
565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3  eval-20261216_033639/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.judge.txt

$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii668-p384_alt 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT: syntactic check PASSED
eval-20261216_033758
cap.sh: group=1543182 rc=0 sampled_group_peak_rss_kb=262504 max_process_vmhwm_kb=183096 elapsed_s=2.777

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261216_033758 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261216_033758/ml_files_x86_bignum_demont_p384_alt.ml: Compiling
    * HOL-Light syntax in effect *
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261216_033758/ml_files_x86_bignum_demont_p384_alt.ml: Running
cap.sh: group=1543312 rc=0 sampled_group_peak_rss_kb=840776 max_process_vmhwm_kb=744732 elapsed_s=67.271

$ od -c eval-20261216_033758/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261216_033758/ml_files_x86_bignum_demont_p384_alt.run.outlog
PROFILE x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 7.614 OK
$ wc -c eval-20261216_033758/ml_files_x86_bignum_demont_p384_alt.run.errlog
0 eval-20261216_033758/ml_files_x86_bignum_demont_p384_alt.run.errlog
$ sha256sum eval-20261216_033758/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.judge.txt
565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3  eval-20261216_033758/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.judge.txt
```

**Both verdicts `OK`**, exit `0`, no cap fired. New receipt `research/receipts/xcii668-official-eval-demont-p384.csv` (sha256 `d8dcebf6750ffad662b122063eb648a68b4d08ecc83c137f06bad93f1067fd1a`) registered in `tools/evidence_dimensions.py` `VERDICT_RECEIPTS` and `tests/axis_a_ledger.rs`; `official_ok_rows()` now returns 276.

## 4. Binding rows, provenance, replay

Binding rows appended by `.bench/xcii668/append_bindings.py` from the capture logs/manifests/problems.json, refusing on any mismatch:

```text
x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT
  expected 3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b
  statement 5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4 research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt
  object e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f .bench/s2n-bignum/x86/p384/bignum_demont_p384.o
x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT
  expected 5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508
  statement 7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8 research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt
  object 6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014 .bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o
appended 2 expected-statements rows
appended 2 artifact-bindings rows
```

Provenance measured with `.bench/verify-xcii65/measure.py` against the human proofs, solver-token counts all 0:

```console
$ python3 .bench/verify-xcii65/measure.py .bench/xcii668/p384.answer .bench/s2n-bignum/x86/proofs/bignum_demont_p384.ml
body=529 token_run=162 token_lcs=371 token_coverage=0.306238 lcs_coverage=0.701323
$ python3 .bench/verify-xcii65/measure.py .bench/xcii668/p384_alt.answer .bench/s2n-bignum/x86/proofs/bignum_demont_p384_alt.ml
body=529 token_run=162 token_lcs=379 token_coverage=0.306238 lcs_coverage=0.716446
$ # CSAT_TAC / CSAT_PROVE / CSAT_REFUTE / BRIDGE_FINISH_KEEP_TAC counts: 0 0 0 0 for both answers
$ python3 .bench/xcii668/append_provenance.py
x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT: structural (body 529, token_lcs 371, lcs_coverage 0.701323)
x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT: structural (body 529, token_lcs 379, lcs_coverage 0.716446)
before_sha256 1803fd8e6ba0899468d9773c7e88c7389fffd4f27e3cef8f1083b558d3642729
after_sha256 08644a64f345a739b1456293aeb6ec13c755902d58b456485ddb5b3c9cf545aa
tasks 274 -> 276
existing_tasks_byte_identical True
```

Both classify `structural` (`lcs_coverage < 0.88`). `tools/provenance_profiles.sh --check` then reported `inference_profiles block is stale at key 'coverage'; rerun --write`; the sanctioned `--write` produced `29 measured, 246 unmeasured, 275 accepted` and `--check` returned `OK: inference_profiles is fresh (29 measured, 246 unmeasured, 275 accepted)` (audit JSON final sha256 `2a91c6f0158067656386ca06ea1b346a9504ee472e84bfb3a67bfb31058d7213`).

Dependency-closed replay, adapting `gen_x649.py`/`run_chunk.sh` into `.bench/xcii668/`. The generator keeps only the ELF/`define_trimmed`/`*_EXEC` prefix and explicitly strips the upstream proof-local lemmas `swlemma`, `mmlemma`, `trivsublemma` because the adjudicated answer supplies its own local bindings (recorded in `manifest_x668.json`). One chunk per task, sequential:

```console
$ python3 .bench/xcii668/gen_x668.py
[X668_t_000] x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT
  block lines 204..267  answer b9e361d0afeb… (4314 B)
  stripped prefix: [needs, let p_384 = new_definition, stripped upstream proof-local lemma: swlemma, mmlemma, trivsublemma]
[X668_t_001] x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT
  block lines 200..265  answer c493b8ceffb7… (4318 B)
  stripped prefix: [needs, let p_384 = new_definition, stripped upstream proof-local lemma: swlemma, mmlemma, trivsublemma]
generated 2 task modules; moduli=['p_384']

$ bash .bench/xcii668/run_chunk.sh x668demontp384 x86 3600 X668_t_000
=== DONE x668demontp384 rc=0 03:41:09 ===
X58_TASK_START x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 1797392462.128801
X58_TASK x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 0
X58_NFREES x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 0
X58_REGISTRY x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 3
X58_AXIOMS x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 3
X58_TASK_END x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT 1797392469.152848
X34_CHUNK x668demontp384

$ bash .bench/xcii668/run_chunk.sh x668demontp384alt x86 3600 X668_t_001
=== DONE x668demontp384alt rc=0 03:42:16 ===
X58_TASK_START x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 1797392528.679046
X58_TASK x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 0
X58_NFREES x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 0
X58_REGISTRY x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 3
X58_AXIOMS x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 3
X58_TASK_END x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT 1797392536.371972
X34_CHUNK x668demontp384alt

$ python3 .bench/xcii668/append_replay.py
before_sha256 3c528e19cf8ccb11870242d5e5b0378d2ba7d58f30c696c81ca5d44db4c78f93
after_sha256 bbf11a0cbfe2ad9c1e20a017870ea966496c9940ea855f02f8c3d273007cb48c
rows 274 -> 276
new_top_level_key xcii668_extension
row x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT wall_s_task_local 7.024047
row x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT wall_s_task_local 7.692926
existing_rows_byte_identical True
```

## 5. Ledger flip, summary, identity audit, census

`coverage.csv` diff (exact lines; LF preserved):

```diff
-"x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT","x86","demont","p384","unsupported","","",""
-"x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT","x86","demont","p384_alt","unsupported","","",""
+"x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT","x86","demont","p384","official_accepted","solver-free","structural","generated:research/receipts/xcii668-p384-admission.md"
+"x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT","x86","demont","p384_alt","official_accepted","solver-free","structural","generated:research/receipts/xcii668-p384-admission.md"
```

`coverage-summary.json` before → after (regenerated by `.bench/xcii668/gen_summary.py`, sha256 `5e55ddfbef7ffd7ddf07d37b971884108cc7653030f5ed1c69dd4cc253b7e241`):

- `official_accepted`: 274 → **276**; `unsupported`: 624 → **622**; `official_failure`: 0; `superseded`: 0.
- `by_arch.x86.accepted`: 146 → **148** (unsupported 289 → 287); ARM unchanged 128 / 463.
- `provenance`: structural 124 → **126**, ported 78, mixed 72.
- `construction`: generated 230 → **232**, transplanted 44.
- solver split from `coverage.csv`: 205 → **207 solver-free / 69 solver-assisted**.
- `source` gains ` + xcii668-official-eval-demont-p384.csv (2; the x86 demont_p384 and demont_p384_alt closes)`.
- `coverage.csv` sha256 `7b19193734c9f844474445be198372a9c8f94d4e1fcc04102f9521c44e354326`.

Accepted-identity audit refreshed via the shipped resolver:

```console
$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
BASE_ROWS 276
EVENTS_APPLIED 162
REJECTIONS 0
ACCEPTED_TASKS 276
RESOLVED_IDENTITIES 276
MISSING 0
ledger_sha256 bbf11a0cbfe2ad9c1e20a017870ea966496c9940ea855f02f8c3d273007cb48c
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 1a7d8bdf8a0466f47c4ba9c54e0d2e63d9ddd650b085852f67d6aeef48a6a0a1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
certificate_joins 1
```

Emission census (276 tasks; debug emitter built from current source; sha256 `fcf0e13f59613149989991400052d20e241d482bca75d0ef183bd0ebcf411cad`):

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii668/tasks_census.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=276
compiler_revision de86d5fba48f1a280dd3979985e15b114fef319c
emitter_source_sha256 a708a28726d4c46aaaaa39d04fd702163d9c73c1c24f8af2285c3a7741e99733
  x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT emitted=b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12 audit=b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12 matches=yes emitter=1a58fd28d0f81e83de89ffc077eee4c45e39fef4d5b9bc7135c1d0d0f71cbfee
  x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT emitted=c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488 audit=c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488 matches=yes emitter=1a58fd28d0f81e83de89ffc077eee4c45e39fef4d5b9bc7135c1d0d0f71cbfee
cap.sh: group=1557541 rc=0 sampled_group_peak_rss_kb=328232 max_process_vmhwm_kb=187092 elapsed_s=88.908
```

Census totals: 276 rows, **230 matches=yes / 46 matches=no**. All rows updated to `compiler_revision=de86d5f…`, `emitter_source_sha256=a708a287…`, arm emitter `4374647cf21f7466855bae383f3b979c38eccda76de1e841599da59a16c41c9b` (128 rows), x86 emitter `1a58fd28d0f81e83de89ffc077eee4c45e39fef4d5b9bc7135c1d0d0f71cbfee` (148 rows). Historical rows/claims in receipts were not edited.

## 6. Bound observations

Built from the orchestrator's independent sealed captures (`.bench/xcii667/verify_sealed_p384*` workdirs and `.bench/xcii667/verify/p384*.sealed.out` logs) with `tools/bound_observation_from_capture.py`, exposure `development-exposed`, `--exposure-record research/axis-a/construction-exposure.json`, `--frozen research/sealed/frozen.json` (no drift; freeze matches Cargo.lock `259430ec…` and targets.json `4437f90f…`):

```console
$ python3 tools/bound_observation_from_capture.py --task x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT \
    --capture-workdir .bench/xcii667/verify_sealed_p384 --capture-log .bench/xcii667/verify/p384.sealed.out \
    --capture-log-sha256 fe8a63a2599c79aa88d0d23b0c99fe6b598c94e33113d63d6bd294d1b7d18753 \
    --observation-dir research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT \
    --adjudicator target/debug/adjudicate --object .bench/s2n-bignum/x86/p384/bignum_demont_p384.o \
    --statement research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt \
    --answer .bench/xcii667/verify_sealed_p384/answer.fed --exposure development-exposed \
    --exposure-record research/axis-a/construction-exposure.json --frozen research/sealed/frozen.json \
    --record-name bound-observation.json --also-observation-json --cap 3G --timeout 240
artifact e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f
statement_file 5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4
statement 3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b
certificate b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12
engine f636cecb535e89653dd012c169869c2c1636bad112b9d11fcf1c71c90e7aa8ce
kernel fbebb8161484afe736baf3af840fd028b0cca196d17b0fd39bcf4d948cc352a9
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript fe8a63a2599c79aa88d0d23b0c99fe6b598c94e33113d63d6bd294d1b7d18753 bytes=802800
adjudicator d05785436f7db844c257225a20cae80475eb2e3c80d280a2ed1926e6b51556f7
K_proof 5d22311931c1bbe88c28b4288b748681b4e9c73797fc20dd76b793b9ad59c8ed
K_construction eec747aa6f8ed393db5dbc1b2af18afeb53d4100e881f0384da6a45fe115ff5d
K_observation 931d1d78be96435fef898eaed27e3b718a7c676d1050df564fc8c9592761669f
audit_answer b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12
audit_identity_same True

$ python3 tools/bound_observation_from_capture.py --task x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT \
    --capture-workdir .bench/xcii667/verify_sealed_p384_alt --capture-log .bench/xcii667/verify/p384_alt.sealed.out \
    --capture-log-sha256 36484dd2843655bf21956ce8c45006d48954acd8bf37442788721f0418ad4950 \
    --observation-dir research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT \
    --adjudicator target/debug/adjudicate --object .bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o \
    --statement research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt \
    --answer .bench/xcii667/verify_sealed_p384_alt/answer.fed --exposure development-exposed \
    --exposure-record research/axis-a/construction-exposure.json --frozen research/sealed/frozen.json \
    --record-name bound-observation.json --also-observation-json --cap 3G --timeout 240
artifact 6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014
statement_file 7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8
statement 5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508
certificate c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488
engine 07ef7e9207b534bda5ac60fec07ec6a8b7a202bf25865ffb9e2027a9aabfc6d2
kernel 09993d9fc44a67ef802b803abb5fbca21386f3a7bcf84eddd226763d3e8f16e4
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript 36484dd2843655bf21956ce8c45006d48954acd8bf37442788721f0418ad4950 bytes=803552
adjudicator d05785436f7db844c257225a20cae80475eb2e3c80d280a2ed1926e6b51556f7
K_proof ed519a9896d0a1fe54c55eff619fa7ac235d23228b055a3a3a906ea0e0f20b19
K_construction a947e9b43f36f9a8ef163569aac006b4341788c6d120ef9428c5af578bc6a7f5
K_observation 137817e599c39cb6d0e5139a7a4d248457df882948bf5007935822e706c55d76
audit_answer c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488
audit_identity_same True
```

Observation identities: `sealed-capture-adjudication/dev-exposed`, exposure `development-exposed`, exposure_record `research/axis-a/construction-exposure.json`; `observation.json` sha256 `77c881b23b8252e9d6c105f8f7f282710f584eac04e3db78c1ae5c35dab18e3a` / `5c6cd2f1d128e57065dbd038474342855b548442f75ebcfe7c7ecf608a07de5e`. Each bundle contains `answer.fed`, `bound-observation.json`, `observation.json`, `capture.log.gz` (51,808 / 51,886 B), `statement.txt`, `run/{manifest.txt,sealed.ml,sealed.mli,setup.stub}`; largest blob 51,886 B < 8,388,608 B.

## 7. Construction records and hand choices

Created and validated with `python3 tools/evidence_dimensions.py --check-construction-record <path>` (both `admitted 1`, rc=0):

- `research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json` sha256 `6eb8e7ed0f9b5a4cf003d77ad7db2ab659e45626c42c2100b1741347084a9afb`
- `research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json` sha256 `0f56b1bf43308b0a0725fcc052ebbbb94586c9cbdea3ad0af085e524f0c9f6cc`

Both records state: `method="emitter"` (the general decoded x86 Montgomery-reduction constructor in `src/tools/emit.rs`, sha256 `c9f849d20e2d34e294ca38893d74a9fa8cecfccda9e4e69fcaf76c0d9f042df0`; no task id, object path, theorem name or modulus literal branch), `independently_constructed=false`, `emitter_reproduces=true`, `answer_binding` differs=false binds `sealed_verdict_answer_sha256`, `sealed_verdict.status="CHECKED"` (hyp=0, frees=0, axiom_mask=[1,2,3], kernel_rc=0, adjudicator_rc=0), evidence re-hashed for `src/tools/emit.rs`, `research/receipts/xcii667-x86-demont-p384.md`, statement, object, observation answer and observation.json, and `exposure_class="development-exposed"`, `human_proof_consulted="yes"` (XCII.667 §2 records both `.bench/s2n-bignum/x86/proofs/bignum_demont_p384.ml` and `_alt.ml` read read-only during diagnosis; neither is claimed clean/sealed).

Hand choices: each record reports `count 0`, `still_hand_supplied 0`, `routine_specific_hand_authored_texts 0`, 6 historical items all `derived` (4 premises + 2 terminal stitch facts). The hand-added generic shift-cancel texts in `src/tools/emit.rs` (`MONT_SHIFT_CANCEL_LEMMAS` 4627-4677, `MONT_SHIFT_CANCEL_SIMULATION` 4679-4699, `MONT_SHIFT_CANCEL_CLOSE` 4812-4830) are recorded as `kind=text`, `routine_specific=false`, `independently_derived=false`, `used_by_emitter=true`; they are general/parameterised by the decoded `MontShiftCancel` and therefore do not add to the routine-specific text count. Ledger `research/axis-a/construction-records/hand-choices.csv` regenerated via the sanctioned helper `evidence_dimensions._regenerate_hand_choices_ledger` (sha256 `4ffc6b338cd9f681967bc37797a733609b2232d37eb3830b486097646e786f64`). `python3 tools/hand_choices.py`:

```text
x86 demont_p384: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
x86 demont_p384_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
TOTAL: 5 hand choice(s) across 4 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 29 derived, 5 no longer needed; historical 23 premises + 11 terminal-stitch facts)
```

## 8. Canonical folds, checks, dashboard

```console
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 276
observation_denominator 243 admitted, 33 refused, of 276 (benchmark 243/276, extra 0/0)
current_emission_rows 276
policy_differences 1 rows 0 negative-preservation
construction_records 4 invalid 0
historically_accepted: yes=276 no=0 unknown=0
valid_proof: yes=276 no=0 unknown=0
currently_reproducible: yes=230 no=46 unknown=0
dependency_closed: yes=276 no=0 unknown=0
artifact_bound: yes=276 no=0 unknown=0
independently_constructed: yes=0 no=48 unknown=228
statement_bound: yes=276 no=0 unknown=0
revoked: yes=0 no=276 unknown=0
currently_admissible: yes=276 no=0 unknown=0
evidence_key: available=243 unavailable=33
proof_key: available=243 unavailable=33
construction_key: available=243 unavailable=33
observation_key: available=243 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=276 type=ordered-log
evidence_key_admitted 243 refused 33
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=243 unavailable=0 current_artifact_superseded=31
freeze_authenticity: yes
bindings: statement=276/276 executable=276/276 certificate=261/276 semantics=276/276 dependencies=276/276 target_manifest=276/276 kernel=243/276 engine=243/276 configuration=243/276 ledger=276/276 observation=276/276 transcript=243/276 verdict=276/276
cap.sh: group=1563637 rc=0 sampled_group_peak_rss_kb=69116 max_process_vmhwm_kb=70520 elapsed_s=44.963
```

Both new rows: `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`, `artifact_bound=yes`, `statement_bound=yes`, `independently_constructed=no` (construction record method=emitter), `engine_freeze_match=yes`, `evidence_key=5d22311931c1bbe8…` (p384) / `ed519a98…` (alt); `assessments.strict` carries the construction-record and bound-observation entries with verdict yes. The single recorded `policy_differences` cell is the pre-existing cmadd construction-record row, not a new row (new rows have empty `policy_differences`).

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 276
  changed 0
  emitter_source_sha256 a708a28726d4c46aaaaa39d04fd702163d9c73c1c24f8af2285c3a7741e99733
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 276
dimensions_checked 2484
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/dependency_closure.py --audit
wrote research/axis-a/evidence-record-completeness.csv
wrote research/axis-a/evidence-record-completeness.md
wrote research/axis-a/evidence-record-completeness.json
rows 276
components 17
evidence_record_complete 243/276
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
$ python3 tools/current_evidence.py --check
BASE_ROWS 276
EVENTS_APPLIED 162
REJECTIONS 0
ACCEPTED_TASKS 276
RESOLVED_IDENTITIES 276
MISSING 0
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (21239 bytes), research/dashboard.json (37914 bytes), updated research/CLAIMS.md metrics block; accepted=276/898 unsupported=622
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=276/898, unsupported=622; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/sealed_report.py
sealed_report: populations=2 targets=47 proved=0 refused=47 crashed=0 expectation_correct=0
sealed_report: generated_from=a9c9a41525180c3a9329df872fe3d78278c2963aa70336bcaae93c56ff366923
sealed_report: wrote research/axis-a/sealed-report.json
sealed_report: wrote research/axis-a/sealed-report.md
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

`research/CLAIMS.md` current-accounting prose was updated to the derived 276-row values (summary rows i/iii, generalisation table accepted coverage / reproducibility / evidence-record completeness, current-status and non-claim passages); historical 255/256-row passages remain revision-labelled. `research/axis-a/sealed-report.json/.md` was regenerated with its sanctioned tool because its recorded `coverage.csv` source digest moved (109,979 B, sha256 `7b191937…`; new `generated_from=a9c9a415…`).

## 9. Tests and checks — verbatim

```console
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline \
    --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle \
    --test xcii218_sealed_targets --test xcii228_sealed_freeze --test provenance_span \
    --test readme_release_identity
running 2 tests   (admissibility_guard)   -> 2 passed; 0 failed
running 7 tests   (axis_a_ledger)         -> 7 passed; 0 failed
running 26 tests  (evidence_lifecycle)    -> 26 passed; 0 failed
running 11 tests  (provenance_span)       -> 11 passed; 0 failed
running 3 tests   (readme_release_identity) ->
test readme_names_the_cargo_version_as_the_published_release ... ok
test readme_ledger_counts_equal_coverage_csv ... FAILED
test readme_coverage_ledger_matches_summary_and_csv ... FAILED
  readme_ledger_counts_equal_coverage_csv: README Total accepted must equal coverage.csv accepted (276); left: 274 right: 276
  readme_coverage_ledger_matches_summary_and_csv: README x86 accepted must equal coverage-summary.json by_arch.x86.accepted; left: 146 right: 148
cap.sh: group=1566684 rc=101 sampled_group_peak_rss_kb=1279916 max_process_vmhwm_kb=257972 elapsed_s=3.569
```

The two failures are **only** the stale `README.md` headline counts (README still records 274 accepted / x86 146; it is outside the permitted write set and was not edited). `cargo` stopped at that test binary, so the sealed tests were run separately:

```console
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii218_sealed_targets --test xcii228_sealed_freeze
running 5 tests (xcii218_sealed_targets) -> 5 passed; 0 failed
running 5 tests (xcii228_sealed_freeze)  -> 5 passed; 0 failed
cap.sh: group=1567531 rc=0 sampled_group_peak_rss_kb=114696 max_process_vmhwm_kb=84816 elapsed_s=1.942

$ tools/cap.sh --timeout 600 12G -- python3 -m unittest tests.test_dependency_closure
..........
Ran 10 tests in 0.971s
OK
cap.sh: group=1567381 rc=0 sampled_group_peak_rss_kb=64156 max_process_vmhwm_kb=33324 elapsed_s=1.025

$ python3 tools/test_research_dashboard.py
........... (11 tests)
OK
```

`tools/test_research_dashboard.py` initially failed `test_write_twice_is_byte_identical_on_copy` because its copied-tree fixture (`COPY_FILES`) did not list the two new construction-record files; the fixture list was updated to copy both records, after which all 11 tests pass. Full Python suite after that and after regenerating the derived sealed-report:

```console
$ tools/cap.sh --timeout 600 12G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 94 tests in 8.195s
OK
cap.sh: group=1573000 rc=0 sampled_group_peak_rss_kb=250288 max_process_vmhwm_kb=206408 elapsed_s=8.242
```

(The first full run, session group=1568792 rc=1, failed only `test_sealed_report.test_published_report_is_current` because `coverage.csv` changed; regenerating `sealed-report.json/.md` with `tools/sealed_report.py` fixed it.)

## 10. Coverage before / after

| measure | before | after |
|---|---:|---:|
| accepted (`official_accepted`) | 274 / 898 | **276 / 898** (30.73%) |
| unsupported | 624 | **622** |
| ARM accepted | 128 / 463 | 128 / 463 |
| x86 accepted | 146 / 435 | **148 / 435** |
| provenance (structural / ported / mixed) | 124 / 78 / 72 | **126 / 78 / 72** |
| construction (generated / transplanted) | 230 / 44 | **232 / 44** |
| solver (free / assisted) | 205 / 69 | **207 / 69** |
| evidence rows / admissible | 274 / 274 | **276 / 276** |
| currently reproducible | 228 yes / 46 no | **230 yes / 46 no / 0 unknown** |
| independently constructed | 0 yes / 45 no / 229 unknown | **0 yes / 48 no / 228 unknown** |
| evidence-record complete | 241 / 274 | **243 / 276** |

## 11. Exposure honesty, limits and boundary

- **Development-exposed / consulted, not clean or sealed.** XCII.667 §2 states that both human proof files (`.bench/s2n-bignum/x86/proofs/bignum_demont_p384.ml`, `_alt.ml`) were read read-only during diagnosis. Both observations record `exposure=development-exposed` and identity `sealed-capture-adjudication/dev-exposed`; both construction records record `exposure_class=development-exposed`, `human_proof_consulted=yes`, `independently_constructed=false`, `method=emitter`. No blind-evaluation, sealed-synthesis or independent-synthesis claim is made.
- **Construction method.** The emitted proof is from the general decoded x86 Montgomery-reduction shift-cancel constructor in `src/tools/emit.rs`, with generic parameterised lemmas (`swlemma`, `trivsublemma`, `mmlemma`, `mmlemma_comm`) added by hand in XCII.667 and the decoded-shape statement-footprint gate. The three hand-added source texts are recorded as generic (`routine_specific=false`) and count 0 routine-specific hand-authored texts; all 6 historical construction items are derived from the decoded object; `hand_choices.py` total is 5 across 4 records (unchanged cmadd 4 + madd 1, plus 0 + 0 for the two new records). No independent synthesis is claimed.
- **Coverage numbers scoped to actual receipts.** The two rows are flipped only because the unmodified official evaluator returned `OK` for both answers and the genuine stamped session returned `PASS 1,2,3`, `NHYPS 0`, `NFREES 0` for both (`PASS` lines recorded in the replay ledger extension `xcii668_extension`, rows 276). Provenance is the measured token class (`structural`, lcs_coverage 0.701323 / 0.716446), not an exposure or independence claim.
- **Replay closure note.** The replay generator strips the upstream pre-block proof-local lemmas `swlemma`/`mmlemma`/`trivsublemma` (the answer defines its own local bindings) and records this in `manifest_x668.json`; the located statement equals `.bench/problems.json` query and the answer bytes were digest-gated.
- **Out-of-scope stale file.** `README.md` still carries the prior 274/898 headline and therefore `readme_release_identity` has 2 failures; it was not edited. `TODO.md`, `CHANGELOG.md`, historical receipts and historical experiment dirs were not modified. No commit, push, branch switch, tag or stash was made.
- **Engine freeze.** `research/sealed/frozen.json` was refrozen to the release build of `de86d5f`; new compressed engine blobs are 1,746,240 B and 1,758,896 B (< 8,388,608 B). The debug emitter profile alternation between cargo dev-run and test-run builds of the same source was verified to emit identical answers; the census records the actual test-profile debug binary digest `1a58fd28…` and source identity `a708a287…`.

## 12. What was touched

`git --no-optional-locks status --short`:

```text
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/artifact-bindings.csv
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/axis-a/evidence-record-completeness.csv
 M research/axis-a/evidence-record-completeness.json
 M research/axis-a/evidence-record-completeness.md
 M research/axis-a/expected-statements.csv
 M research/axis-a/sealed-report.json
 M research/axis-a/sealed-report.md
 M research/dashboard.json
 M research/receipts/xcii22-provenance-audit.json
 M research/receipts/xcii25-dependency-closed-replay.json
 M research/receipts/xcii329-accepted-identity-audit.json
 M research/sealed/frozen.json
 M tests/axis_a_ledger.rs
 M tests/evidence_lifecycle.rs
 M tests/test_dependency_closure.py
 M tests/xcii218_sealed_targets.rs
 M tools/dependency_closure.py
 M tools/evidence_dimensions.py
 M tools/test_research_dashboard.py
?? research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
?? research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json
?? research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT/
?? research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT/
?? research/receipts/xcii668-official-eval-demont-p384.csv
?? research/sealed/artifacts/sha256/546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2.xz
?? research/sealed/artifacts/sha256/55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9.xz
```

Plus this receipt (`research/receipts/xcii668-p384-admission.md`). New observation directories:
`research/axis-a/observations/x86__bignum_demont_p384__BIGNUM_DEMONT_P384_CORRECT/{answer.fed,bound-observation.json,observation.json,capture.log.gz,statement.txt,run/{manifest.txt,sealed.ml,sealed.mli,setup.stub}}` and `research/axis-a/observations/x86__bignum_demont_p384_alt__BIGNUM_DEMONT_P384_ALT_CORRECT/...` (largest file 51,886 B). Git-ignored scratch: `.bench/xcii668/**` (generator, manifest, replay modules/work/logs, evaluator logs, census task list/log, sessions ledger, frozen copies).

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=26 elapsed_s=424.961 max_session_s=88.908 nonzero_rc=2
<!-- END TEKMERION_HARNESS_SESSIONS -->
