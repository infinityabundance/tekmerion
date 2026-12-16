# XCII.682 — official-evaluator-OK `x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384` and `x86.bignum_deamont_p384_alt` admitted to the canonical coverage ledger (+3 coverage)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `9241fb96483aff99da95ffb7f768991c7efb1937` (base commit; no commit, push, branch switch, tag or stash was made)
- **Deliverable:** admit the three reserve2 deamont targets — `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`, `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` and `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` — already kernel-checked in XCII.681 (`.bench/xcii681/sealed_<name>/verdict.transcript` and `.bench/xcii681/sealed_<name>_run.log`) through the sanctioned XCII.668/XCII.649 evidence cycle: engine refreeze, frozen artifact store, official evaluator, append-only bindings, dependency-closed replay, measured provenance, ledger flip, summary, identity audit, emission census, bound observations, construction records, canonical folds, dashboard and tests.
- **Result in one line:** all three answers (`45fb3622…`, 7,323 B; `2a78216c…`, 25,817 B; `acab67c3…`, 25,821 B) are **`OK`** under the unmodified official evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped session; the ledger moves **276 → 279 / 898 accepted** (x86 **148 → 151 / 435**, unsupported **622 → 619**), and all three new rows are `official_accepted`, `solver-free`, measured `structural`, `generated:research/receipts/xcii682-deamont-admission.md`, `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`, with honest construction records recording `method=emitter`, `independently_constructed=no`, exposure `development-exposed` and `human_proof_consulted=no`.

No `TODO.md`, `CHANGELOG.md`, old receipts (`.md`), historical experiment directories, sealed inputs or reserve files were modified. `README.md` current-metric lines were updated under step 8 (see §8). Scratch lives under git-ignored `.bench/xcii682/**`.

## 0. Resource record

`free -g` and `df -h` at dispatch (`.bench/xcii682/free_before.txt`, `.bench/xcii682/df_before.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          85          36           0           4          39
Swap:            125         125           0
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  130G  90% /mnt/1tb_kingston
```

`tools/mem_guard.sh` checks before phases:

```text
mem_guard: available_gb=39 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=13 chosen_gb=8 verdict=allow reason=ok
mem_guard: available_gb=40 full_avg10=0.00 class=custom class_cap_gb=12 recommended_gb=13 chosen_gb=12 verdict=allow reason=ok
mem_guard: available_gb=39 full_avg10=0.00 class=custom class_cap_gb=12 recommended_gb=13 chosen_gb=12 verdict=allow reason=ok
mem_guard: available_gb=39 full_avg10=0.00 class=custom class_cap_gb=12 recommended_gb=13 chosen_gb=12 verdict=allow reason=ok
mem_guard: available_gb=38 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=12 chosen_gb=8 verdict=allow reason=ok
mem_guard: available_gb=38 full_avg10=0.00 class=custom class_cap_gb=12 recommended_gb=12 chosen_gb=12 verdict=allow reason=ok
```

`free -g` before the replay (`free_before_replay.txt`); `free_g_before` recorded in the replay ledger extension is the available column `39`:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          86          22           0          18          39
Swap:            125         125           0
```

Every capped command used `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii682/sessions.jsonl` and `tools/cap.sh`; no cap fired; HOL/evaluator/kernel sessions ran one at a time and sequentially. The ledger has **32** sessions, all `rc=0`:

```text
cap.sh: group=3274696 rc=0 sampled_group_peak_rss_kb=3659824 max_process_vmhwm_kb=3368848 elapsed_s=23.000
cap.sh: group=3276698 rc=0 sampled_group_peak_rss_kb=27664 max_process_vmhwm_kb=27664 elapsed_s=1.830
cap.sh: group=3276885 rc=0 sampled_group_peak_rss_kb=139620 max_process_vmhwm_kb=140504 elapsed_s=1.002
cap.sh: group=3276935 rc=0 sampled_group_peak_rss_kb=66680 max_process_vmhwm_kb=71480 elapsed_s=0.208
cap.sh: group=3277013 rc=0 sampled_group_peak_rss_kb=137324 max_process_vmhwm_kb=138204 elapsed_s=0.981
cap.sh: group=3277100 rc=0 sampled_group_peak_rss_kb=66636 max_process_vmhwm_kb=71180 elapsed_s=0.210
cap.sh: group=3277178 rc=0 sampled_group_peak_rss_kb=138144 max_process_vmhwm_kb=139016 elapsed_s=0.977
cap.sh: group=3277265 rc=0 sampled_group_peak_rss_kb=67092 max_process_vmhwm_kb=71912 elapsed_s=0.211
cap.sh: group=3277608 rc=0 sampled_group_peak_rss_kb=685916 max_process_vmhwm_kb=499232 elapsed_s=2.461
cap.sh: group=3278753 rc=0 sampled_group_peak_rss_kb=12984 max_process_vmhwm_kb=12984 elapsed_s=0.328
cap.sh: group=3278833 rc=0 sampled_group_peak_rss_kb=31128 max_process_vmhwm_kb=13768 elapsed_s=0.071
cap.sh: group=3278876 rc=0 sampled_group_peak_rss_kb=16272 max_process_vmhwm_kb=14348 elapsed_s=0.305
cap.sh: group=3278956 rc=0 sampled_group_peak_rss_kb=313068 max_process_vmhwm_kb=313068 elapsed_s=57.326
cap.sh: group=3280082 rc=0 sampled_group_peak_rss_kb=48160 max_process_vmhwm_kb=48512 elapsed_s=0.684
cap.sh: group=3280134 rc=0 sampled_group_peak_rss_kb=31108 max_process_vmhwm_kb=13712 elapsed_s=0.073
cap.sh: group=3280177 rc=0 sampled_group_peak_rss_kb=29516 max_process_vmhwm_kb=23132 elapsed_s=0.229
cap.sh: group=3280268 rc=0 sampled_group_peak_rss_kb=392680 max_process_vmhwm_kb=392680 elapsed_s=64.020
cap.sh: group=3281519 rc=0 sampled_group_peak_rss_kb=48272 max_process_vmhwm_kb=48528 elapsed_s=0.683
cap.sh: group=3281571 rc=0 sampled_group_peak_rss_kb=31092 max_process_vmhwm_kb=13804 elapsed_s=0.075
cap.sh: group=3281614 rc=0 sampled_group_peak_rss_kb=29476 max_process_vmhwm_kb=23116 elapsed_s=0.229
cap.sh: group=3281701 rc=0 sampled_group_peak_rss_kb=394116 max_process_vmhwm_kb=394116 elapsed_s=64.728
cap.sh: group=3283122 rc=0 sampled_group_peak_rss_kb=298032 max_process_vmhwm_kb=182620 elapsed_s=2.858
cap.sh: group=3283286 rc=0 sampled_group_peak_rss_kb=778220 max_process_vmhwm_kb=736048 elapsed_s=62.625
cap.sh: group=3285397 rc=0 sampled_group_peak_rss_kb=307688 max_process_vmhwm_kb=182596 elapsed_s=2.829
cap.sh: group=3285561 rc=0 sampled_group_peak_rss_kb=771892 max_process_vmhwm_kb=755360 elapsed_s=70.085
cap.sh: group=3287744 rc=0 sampled_group_peak_rss_kb=290028 max_process_vmhwm_kb=183036 elapsed_s=2.900
cap.sh: group=3287911 rc=0 sampled_group_peak_rss_kb=834592 max_process_vmhwm_kb=754876 elapsed_s=70.335
cap.sh: group=3290689 rc=0 sampled_group_peak_rss_kb=331992 max_process_vmhwm_kb=188104 elapsed_s=88.163
cap.sh: group=3294457 rc=0 sampled_group_peak_rss_kb=70852 max_process_vmhwm_kb=70208 elapsed_s=31.375
cap.sh: group=3295211 rc=0 sampled_group_peak_rss_kb=33712 max_process_vmhwm_kb=35008 elapsed_s=0.317
cap.sh: group=3296065 rc=0 sampled_group_peak_rss_kb=866236 max_process_vmhwm_kb=234692 elapsed_s=5.766
cap.sh: group=3296735 rc=0 sampled_group_peak_rss_kb=225980 max_process_vmhwm_kb=189744 elapsed_s=15.550
```

One setup typo is recorded for honesty: the first official-evaluator `combine-answer-and-setup.py` invocation was run from `.bench/s2n-bignum-bench` with relative `tools/cap.sh` and failed with `sh: tools/cap.sh: No such file or directory` before any evaluator work or cap session; it was re-run with the absolute `/mnt/1tb_kingston/Tekmerion/tools/cap.sh` and appears in the ledger as group `3283122`.

## 1. Inputs — exact adjudicated bytes

```console
$ sha256sum .bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o \
    .bench/s2n-bignum/x86/p384/bignum_deamont_p384.o \
    .bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o \
    research/sealed/reserve2/queries/*.txt
f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b  .bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o
8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc  .bench/s2n-bignum/x86/p384/bignum_deamont_p384.o
d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707  .bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o
2bb79fe4e3975c596ed13645b73dc6085bebb7af67f0828a2e7f9b9f7ac34c9b  research/sealed/reserve2/queries/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.txt
71bd6b58827fbee8677f64a335478aa7d2b92891c101ae7f831d551338e221fe  research/sealed/reserve2/queries/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.txt
0868d8fb0886a2e4868d52c55f85d72918824da0bc29f0c43a8c9df4c6562f94  research/sealed/reserve2/queries/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.txt
```

Answers produced by the rebuilt emitters (both debug and release; all three byte-identical debug vs release):

```text
45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2  .bench/xcii682/p256_alt.answer   7323 B
2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491  .bench/xcii682/p384.answer       25817 B
acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0  .bench/xcii682/p384_alt.answer   25821 B
p256_alt_debug_release_identical=yes
p384_debug_release_identical=yes
p384_alt_debug_release_identical=yes
```

Capture manifests/logs from XCII.681 (`.bench/xcii681/sealed_<short>/manifest.txt`, `.bench/xcii681/sealed_<short>_run.log`):

```text
aeefc84fc2dbbe20c0785dfc86f5036d7989a5a1214fb2181473597f206b3242  .bench/xcii681/sealed_p256_alt_run.log
4b3b1a6621d3431b3f993463e18eafd543686c8a772a45cd50ffceec941bae91  .bench/xcii681/sealed_p384_run.log
75e8153fe3d774bdaa7ce6caa62dec4347124c64e92b39d76676b235723f1b74  .bench/xcii681/sealed_p384_alt_run.log
45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2  .bench/xcii681/sealed_p256_alt/answer.fed
2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491  .bench/xcii681/sealed_p384/answer.fed
acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0  .bench/xcii681/sealed_p384_alt/answer.fed
```

Decisive capture lines (from the run logs; `===VERDICT=== … hyp=0 frees=0 axiom_mask=1,2,3`, `===RESIDUAL===`, `===CLOSED===`, `sealed: CHECKED: kernel rc=0, adjudicator rc=0`): p256_alt `conclusion_sha256=68e3e3d2e4976008ba8779b943157b87420b1837eb2fd5e13248a44138e9adcd`, object `f1893ca2…`; p384 `conclusion_sha256=cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da`, object `8c1a5a4c…`; p384_alt `conclusion_sha256=5e3c34696a5e0b6ee1e726b2483907f8b6f2f26b6ca7772859cd42b320c9c0dc`, object `d3ecfcc9…`.

## 2. Engine rebuild, refreeze, frozen artifacts

Commands under `tools/cap.sh` with the absolute ledger:

```console
$ tools/cap.sh --timeout 900 8G -- cargo build --offline
Compiling tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 22.27s
cap.sh: group=3274696 rc=0 sampled_group_peak_rss_kb=3659824 max_process_vmhwm_kb=3368848 elapsed_s=23.000

$ tools/cap.sh --timeout 900 8G -- cargo build --release --offline
Finished `release` profile [optimized] target(s) in 1.04s
cap.sh: group=3276698 rc=0 sampled_group_peak_rss_kb=27664 max_process_vmhwm_kb=27664 elapsed_s=1.830
```

Binary-digest nuance recorded honestly (as in XCII.668): after `cargo build --offline` the dev-profile debug binaries were `emit=ca148942394dfb032027d662efda8fa2b791d706b77699438a0d41b4346ea9b4`, `emit_x86=558d409f4fc8a5990c6b635b3ded8269ce7563822b3afd5389cafa348a7e737e`, `adjudicate=ad9a06890fd9645d4c96007a67e6446f2949982a679823048e5ad5e01d5277fd`; the subsequent `cargo test` placed the test-profile binaries at `target/debug/` (`emit=dce6569697ffa24e0c6b37b2ef54c76067790cc7dc14cc77795ac44bb9b782fd`, `emit_x86=c4bec60452ae9436bd4406d2be273dfcb341c4ae09aedf9572bf900b9c65a3ea`, `adjudicate=01ddeb405680b521df5b166be35c621fe55d15f911718a4c73119e7b8741a113`). Both profiles emitted byte-identical answers (debug-vs-release `cmp` above). The release binaries are unchanged by both builds: `target/release/emit=3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5` (6,094,368 B), `target/release/emit_x86=bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a` (6,187,888 B).

Refreeze (two scratch runs byte-identical, then committed):

```console
$ python3 tools/freeze_sealed_engine.py --out .bench/xcii682/frozen.first.json
freeze_sealed_engine: wrote .bench/xcii682/frozen.first.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out .bench/xcii682/frozen.second.json
freeze_sealed_engine: wrote .bench/xcii682/frozen.second.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp .bench/xcii682/frozen.first.json .bench/xcii682/frozen.second.json && echo freeze_two_runs_identical=yes
freeze_two_runs_identical=yes
$ sha256sum .bench/xcii682/frozen.first.json .bench/xcii682/frozen.second.json
3d4d749b1913fdff90246c0e8ce519a2b33fa17c779e679527b27364409d4cf6  .bench/xcii682/frozen.first.json
3d4d749b1913fdff90246c0e8ce519a2b33fa17c779e679527b27364409d4cf6  .bench/xcii682/frozen.second.json
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
3d4d749b1913fdff90246c0e8ce519a2b33fa17c779e679527b27364409d4cf6  research/sealed/frozen.json
```

Frozen artifact store (new blobs well under 8,388,608 B; `chmod 644`; verify):

```console
$ python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5 uncompressed=6094368 stored=1754596 path=research/sealed/artifacts/sha256/3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5.xz
store: emit_x86 digest=bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a uncompressed=6187888 stored=1768024 path=research/sealed/artifacts/sha256/bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a.xz
store=ok stored=2 total_store_bytes=31023720 budget_bytes=20971520
$ ls -l research/sealed/artifacts/sha256/3519ed….xz research/sealed/artifacts/sha256/bb3f34….xz
-rw-r--r-- 1 one one 1754596 ... 3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5.xz
-rw-r--r-- 1 one one 1768024 ... bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a.xz
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=3519ed58... bytes=6094368 stored=1754596 path=research/sealed/artifacts/sha256/3519ed58....xz
verify: emit_x86 ok digest=bb3f3485... bytes=6187888 stored=1768024 path=research/sealed/artifacts/sha256/bb3f3485....xz
verify=ok artifacts=2 store=research/sealed/artifacts
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok
test result: ok. 5 passed; 0 failed
cap.sh: group=3277608 rc=0 sampled_group_peak_rss_kb=685916 max_process_vmhwm_kb=499232 elapsed_s=2.461
```

New compressed blobs are 1,754,596 B and 1,768,024 B (< 8,388,608 B). `frozen_artifact.py store` reported `store=ok`; the store total includes historical blobs and exceeds the 20 MiB budget figure reported by the tool, which was not a refusal.

## 3. Official evaluator (unmodified, one run per answer)

Fresh single-task work dirs `.bench/s2n-bignum-bench/work-xcii682-<short>/<TASK>/answer.txt` with the answer hashes above. Unmodified `combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`. Each combine/run was run sequentially from `.bench/s2n-bignum-bench` under `tools/cap.sh --timeout 3000 12G`.

```console
$ python3 combine-answer-and-setup.py work-xcii682-p256_alt 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT: syntactic check PASSED
eval-20261216_140127
cap.sh: group=3283122 rc=0 sampled_group_peak_rss_kb=298032 max_process_vmhwm_kb=182620 elapsed_s=2.858
$ bash run-answers.sh eval-20261216_140127 1
.../eval-20261216_140127/ml_files_x86_bignum_deamont_p256_alt.ml: Compiling
    * HOL-Light syntax in effect *
.../eval-20261216_140127/ml_files_x86_bignum_deamont_p256_alt.ml: Running
cap.sh: group=3283286 rc=0 sampled_group_peak_rss_kb=778220 max_process_vmhwm_kb=736048 elapsed_s=62.625
$ od -c eval-20261216_140127/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261216_140127/ml_files_x86_bignum_deamont_p256_alt.run.outlog
PROFILE x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 2.709 OK
$ wc -c eval-20261216_140127/ml_files_x86_bignum_deamont_p256_alt.run.errlog
0 .../ml_files_x86_bignum_deamont_p256_alt.run.errlog
$ sha256sum eval-20261216_140127/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.judge.txt
565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3  ...judge.txt

$ python3 combine-answer-and-setup.py work-xcii682-p384 1
x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT: syntactic check PASSED
eval-20261216_140242
cap.sh: group=3285397 rc=0 sampled_group_peak_rss_kb=307688 max_process_vmhwm_kb=182596 elapsed_s=2.829
$ bash run-answers.sh eval-20261216_140242 1
cap.sh: group=3285561 rc=0 sampled_group_peak_rss_kb=771892 max_process_vmhwm_kb=755360 elapsed_s=70.085
0000000   O   K
PROFILE x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 9.494 OK
0 .../ml_files_x86_bignum_deamont_p384.run.errlog
565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3  ...judge.txt

$ python3 combine-answer-and-setup.py work-xcii682-p384_alt 1
x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT: syntactic check PASSED
eval-20261216_140404
cap.sh: group=3287744 rc=0 sampled_group_peak_rss_kb=290028 max_process_vmhwm_kb=183036 elapsed_s=2.900
$ bash run-answers.sh eval-20261216_140404 1
cap.sh: group=3287911 rc=0 sampled_group_peak_rss_kb=834592 max_process_vmhwm_kb=754876 elapsed_s=70.335
0000000   O   K
PROFILE x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 10.032 OK
0 .../ml_files_x86_bignum_deamont_p384_alt.run.errlog
565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3  ...judge.txt
```

**All three verdicts `OK`**, exit `0`, no cap fired. New receipt `research/receipts/xcii682-official-eval-demont-reserve2.csv` (sha256 `911f7cc36a806360590e6feea69e63f013421ceed0ad477090fdf80cea34f1f9`) contains the three `Problem,Verdict` rows; it was registered in `tools/evidence_dimensions.py` `VERDICT_RECEIPTS` and `tests/axis_a_ledger.rs`; `official_ok_rows()` now returns 279.

## 4. Binding rows, provenance, replay

Binding rows appended by `.bench/xcii682/append_bindings.py` from the XCII.681 capture logs/manifests and `problems.json`, refusing on any mismatch:

```text
x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT
  expected 68e3e3d2e4976008ba8779b943157b87420b1837eb2fd5e13248a44138e9adcd
  statement 2bb79fe4e3975c596ed13645b73dc6085bebb7af67f0828a2e7f9b9f7ac34c9b research/sealed/reserve2/queries/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.txt
  object f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b .bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o
x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT
  expected cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da
  statement 0868d8fb0886a2e4868d52c55f85d72918824da0bc29f0c43a8c9df4c6562f94 research/sealed/reserve2/queries/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.txt
  object 8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc .bench/s2n-bignum/x86/p384/bignum_deamont_p384.o
x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT
  expected 5e3c34696a5e0b6ee1e726b2483907f8b6f2f26b6ca7772859cd42b320c9c0dc
  statement 71bd6b58827fbee8677f64a335478aa7d2b92891c101ae7f831d551338e221fe research/sealed/reserve2/queries/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.txt
  object d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707 .bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o
appended 3 expected-statements rows
appended 3 artifact-bindings rows
```

Provenance measured by `.bench/verify-xcii65/measure.py` (solver token counts all 0):

```console
$ python3 .bench/verify-xcii65/measure.py .bench/xcii682/p256_alt.answer .bench/s2n-bignum/x86/proofs/bignum_deamont_p256_alt.ml
body=971 token_run=57 token_lcs=147 token_coverage=0.058702 lcs_coverage=0.151390
$ python3 .bench/verify-xcii65/measure.py .bench/xcii682/p384.answer .bench/s2n-bignum/x86/proofs/bignum_deamont_p384.ml
body=450 token_run=111 token_lcs=226 token_coverage=0.246667 lcs_coverage=0.502222
$ python3 .bench/verify-xcii65/measure.py .bench/xcii682/p384_alt.answer .bench/s2n-bignum/x86/proofs/bignum_deamont_p384_alt.ml
body=450 token_run=109 token_lcs=234 token_coverage=0.242222 lcs_coverage=0.520000
$ python3 .bench/xcii682/append_provenance.py
... (measured lines above)
x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT: structural (body 971, token_lcs 147, lcs_coverage 0.15139)
x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT: structural (body 450, token_lcs 226, lcs_coverage 0.502222)
x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT: structural (body 450, token_lcs 234, lcs_coverage 0.52)
before_sha256 2a91c6f0158067656386ca06ea1b346a9504ee472e84bfb3a67bfb31058d7213
after_sha256 b21b376ed4fb21d83295ba10b394a85145c14966bff55322e366c7312d2cd186
tasks 276 -> 279
existing_tasks_byte_identical True
```

Both provenance classification is `structural` (`lcs_coverage < 0.88`). `sh tools/provenance_profiles.sh --check` then reported `provenance_profiles: inference_profiles block is stale at key 'coverage'; rerun --write`; the sanctioned `--write` produced `wrote .../xcii22-provenance-audit.json: 29 measured, 249 unmeasured, 278 accepted`, and `--check` returned `OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)` (final audit sha256 `fb5c80daed815ccdced2a3100464afb147bf9c993648f2157b7ddd10eaa6f48b`).

Dependency-closed replay, adapting `.bench/xcii668/gen_x668.py`/`run_chunk.sh`/`link_gen.sh` into `.bench/xcii682/` (`gen_x682.py`; one chunk per task, sequential, 12G cap inherited from environment). The generator keeps only the ELF/`define_trimmed`/`*_EXEC` prefix, strips `needs` and the modulus `new_definition`, and strips upstream proof-local lemmas where present (p384: `swlemma`, `mmlemma`, `trivsublemma`; p384_alt: `swlemma`, `mmlemma`; p256_alt: none) because each adjudicated answer supplies its own local bindings. The located statement is cross-checked equal to `problems.json` and the answer is digest-gated.

```console
$ python3 .bench/xcii682/gen_x682.py
[X682_t_000] x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT
  block lines 105..185  answer 45fb36228b4f… (7323 B)
  stripped prefix kinds: ['needs "x86/proofs/base.ml";;', 'let p_256']
[X682_t_001] x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT
  block lines 230..316  answer 2a78216c56ac… (25817 B)
  stripped prefix kinds: ['needs "x86/proofs/base.ml";;', 'let p_384', 'swlemma', 'mmlemma', 'trivsublemma']
[X682_t_002] x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT
  block lines 226..314  answer acab67c3b97f… (25821 B)
  stripped prefix kinds: ['needs "x86/proofs/base.ml";;', 'let p_384', 'swlemma', 'mmlemma']
generated 3 task modules; moduli=['p_256', 'p_384']

$ bash .bench/xcii682/run_chunk.sh x682deamontp256alt x86 3600 X682_t_000
=== DONE x682deamontp256alt rc=0 13:58:29 ===
# .out markers:
X58_TASK_START x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 1797429506.537197
X58_TASK x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 0
X58_NFREES x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 0
X58_REGISTRY x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 3
X58_AXIOMS x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 3
X58_TASK_END x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT 1797429509.250386
X34_CHUNK x682deamontp256alt
cap.sh: group=3278956 rc=0 sampled_group_peak_rss_kb=313068 max_process_vmhwm_kb=313068 elapsed_s=57.326

$ bash .bench/xcii682/run_chunk.sh x682deamontp384 x86 3600 X682_t_001
=== DONE x682deamontp384 rc=0 13:59:38 ===
X58_TASK_START x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 1797429569.097614
X58_TASK x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 0
X58_NFREES x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 0
X58_REGISTRY x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 3
X58_AXIOMS x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 3
X58_TASK_END x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT 1797429578.648376
X34_CHUNK x682deamontp384
cap.sh: group=3280268 rc=0 sampled_group_peak_rss_kb=392680 max_process_vmhwm_kb=392680 elapsed_s=64.020

$ bash .bench/xcii682/run_chunk.sh x682deamontp384alt x86 3600 X682_t_002
=== DONE x682deamontp384alt rc=0 14:00:48 ===
X58_TASK_START x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 1797429638.479495
X58_TASK x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 0
X58_NFREES x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 0
X58_REGISTRY x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 3
X58_AXIOMS x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 3
X58_TASK_END x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT 1797429648.826857
X34_CHUNK x682deamontp384alt
cap.sh: group=3281701 rc=0 sampled_group_peak_rss_kb=394116 max_process_vmhwm_kb=394116 elapsed_s=64.728

$ python3 .bench/xcii682/append_replay.py
before_sha256 bbf11a0cbfe2ad9c1e20a017870ea966496c9940ea855f02f8c3d273007cb48c
after_sha256 0bfb34c55827992b3faa5dff5a7d9d62feaa0236d2bcef97aff6f79565730c35
rows 276 -> 279
new_top_level_key xcii682_extension
row x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT wall_s_task_local 2.713189
row x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT wall_s_task_local 9.550762
row x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT wall_s_task_local 10.347362
cap_line cap.sh: group=3278956 rc=0 sampled_group_peak_rss_kb=313068 max_process_vmhwm_kb=313068 elapsed_s=57.326
cap_line cap.sh: group=3280268 rc=0 sampled_group_peak_rss_kb=392680 max_process_vmhwm_kb=392680 elapsed_s=64.020
cap_line cap.sh: group=3281701 rc=0 sampled_group_peak_rss_kb=394116 max_process_vmhwm_kb=394116 elapsed_s=64.728
free_g_before 39
existing_rows_byte_identical True
```

`research/receipts/xcii25-dependency-closed-replay.json` grew **276 → 279** rows (append-only, verified byte-preserving; `xcii682_extension` added; final sha256 `0bfb34c55827992b3faa5dff5a7d9d62feaa0236d2bcef97aff6f79565730c35`).

## 5. Ledger flip, summary, identity audit, census

`coverage.csv` exact diff (LF preserved; three lines changed):

```diff
-"x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT","x86","deamont","p256_alt","unsupported","","",""
+"x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT","x86","deamont","p256_alt","official_accepted","solver-free","structural","generated:research/receipts/xcii682-deamont-admission.md"
-"x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT","x86","deamont","p384","unsupported","","",""
+"x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT","x86","deamont","p384","official_accepted","solver-free","structural","generated:research/receipts/xcii682-deamont-admission.md"
-"x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT","x86","deamont","p384_alt","unsupported","","",""
+"x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT","x86","deamont","p384_alt","official_accepted","solver-free","structural","generated:research/receipts/xcii682-deamont-admission.md"
```

`solver-free`: measured 0 occurrences of `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` in each answer. `provenance=structural` (§4). `construction=generated:research/receipts/xcii682-deamont-admission.md`.

`coverage-summary.json` before → after (regenerated by `.bench/xcii682/gen_summary.py`, sha256 `f09628d9894a4347da937249f6d1f572feabb48b77f12a30bf8d8accd85092c7`):

- `official_accepted`: 276 → **279**; `unsupported`: 622 → **619**; `official_failure`: 0; `superseded`: 0.
- `by_arch.arm.accepted`: 128 → 128; `by_arch.x86.accepted`: 148 → **151** (unsupported 287 → **284**).
- `provenance`: structural 126 → **129**, ported 78, mixed 72.
- `construction`: generated 232 → **235**, transplanted 44.
- solver split from `coverage.csv`: 207 → **210 solver-free / 69 solver-assisted**.
- `source` gains ` + xcii682-official-eval-demont-reserve2.csv (3; the x86 deamont reserve2 p256_alt, p384 and p384_alt closes)`.
- `coverage.csv` sha256 `200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4`.

Accepted-identity audit refreshed via the shipped resolver:

```console
$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
ledger_sha256 0bfb34c55827992b3faa5dff5a7d9d62feaa0236d2bcef97aff6f79565730c35
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 59c087669950ca62381036fc1153d0c3cd5f9e1fc5cf0d6c501c7e190d7390cb
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
certificate_joins 1
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
```

Emission census (279 tasks = the 279 `official_accepted` rows; `tools/emission_census.py --tasks-file .bench/xcii682/tasks_census.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json`, under 12G / 1800 s):

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii682/tasks_census.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision 9241fb96483aff99da95ffb7f768991c7efb1937
emitter_source_sha256 7040db5d89cd3508ce4feac5b0f32aa0bdd1fd5c448ee70465d2eec4e0ba0216
  x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT emitted=45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2 audit=45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2 matches=yes emitter=c4bec60452ae9436bd4406d2be273dfcb341c4ae09aedf9572bf900b9c65a3ea
  x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT emitted=2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491 audit=2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491 matches=yes emitter=c4bec60452ae9436bd4406d2be273dfcb341c4ae09aedf9572bf900b9c65a3ea
  x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT emitted=acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0 audit=acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0 matches=yes emitter=c4bec60452ae9436bd4406d2be273dfcb341c4ae09aedf9572bf900b9c65a3ea
cap.sh: group=3290689 rc=0 sampled_group_peak_rss_kb=331992 max_process_vmhwm_kb=188104 elapsed_s=88.163
```

Census totals: 279 rows, **233 matches=yes / 46 matches=no** (was 230/46 over 276). All rows updated to `compiler_revision=9241fb9…`, `emitter_source_sha256=7040db5d…`, arm emitter `dce65696…` (128 rows), x86 emitter `c4bec604…` (151 rows). New row commands recorded `--develop` and both `--object` and `--query` (the query cache populated `.bench/xcii349/queries/<task>.txt` from the benchmark query). Historical rows/claims in receipts were not edited. `current-emission.csv` sha256 `0173687d5f06cb9aa42d71530c4523e88608f2291c2a84a15acf1e44d23a1a6c`.

## 6. Bound observations

Built from the XCII.681 sealed captures (`.bench/xcii681/sealed_<short>` workdirs and `.bench/xcii681/sealed_<short>_run.log` logs) with `tools/bound_observation_from_capture.py`, exposure `development-exposed`, `--exposure-record research/axis-a/construction-exposure.json`, `--frozen research/sealed/frozen.json` (no drift; freeze matches `Cargo.lock`, targets.json `4437f90f…` and the XCII.681 release build). The XCII.681 capture manifests pin `adjudicator=… sha256=c07afa437bcd3a93e8bdd7c8cf493c6a318f3f1d3459878870d0a73d4b22e50b`; those exact historical bytes are preserved at `target/debug/deps/adjudicate-2d46b185a63a4e2f` (sha256 `c07afa43…`), which was passed as `--adjudicator` (the current `target/debug/adjudicate` is the test-profile rebuild of the same source and has a different binary digest). Observations were rebuilt after the identity-audit refresh so `audit_identity_same True`.

```console
$ python3 tools/bound_observation_from_capture.py --task x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT \
    --capture-workdir .bench/xcii681/sealed_p256_alt --capture-log .bench/xcii681/sealed_p256_alt_run.log \
    --capture-log-sha256 aeefc84fc2dbbe20c0785dfc86f5036d7989a5a1214fb2181473597f206b3242 \
    --observation-dir research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT \
    --adjudicator target/debug/deps/adjudicate-2d46b185a63a4e2f \
    --object .bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o \
    --statement research/sealed/reserve2/queries/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.txt \
    --answer .bench/xcii681/sealed_p256_alt/answer.fed --exposure development-exposed \
    --exposure-record research/axis-a/construction-exposure.json --frozen research/sealed/frozen.json \
    --record-name bound-observation.json --also-observation-json --cap 3G --timeout 240
artifact f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b
statement_file 2bb79fe4e3975c596ed13645b73dc6085bebb7af67f0828a2e7f9b9f7ac34c9b
statement 68e3e3d2e4976008ba8779b943157b87420b1837eb2fd5e13248a44138e9adcd
certificate 45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2
semantics 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
target_manifest 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine 3345328fc1c6d6ff56216399f9c8901e1c9f931f26acd52326f5688be62b337c
kernel fc46256acaf094478249425c1d9391adf7138959e4717486436c8dff8b75ec92
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript aeefc84fc2dbbe20c0785dfc86f5036d7989a5a1214fb2181473597f206b3242 bytes=797990
adjudicator c07afa437bcd3a93e8bdd7c8cf493c6a318f3f1d3459878870d0a73d4b22e50b
K_proof aab5f2b8fe446f0a08356c6df438b19d45c3b0a13cd11f216116d39bbc813757
K_construction ec0894b1212cd7078d2e4dd19c6c6eeaaf29223558a34748142e92314f6b20b8
K_observation 1c10c7194de638d6e7da7694fc533006c3ff13bd5049c41e1060095396b17908
audit_answer 45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2
audit_identity_same True

$ python3 tools/bound_observation_from_capture.py --task x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT \
    --capture-workdir .bench/xcii681/sealed_p384 --capture-log .bench/xcii681/sealed_p384_run.log \
    --capture-log-sha256 4b3b1a6621d3431b3f993463e18eafd543686c8a772a45cd50ffceec941bae91 \
    --observation-dir research/axis-a/observations/x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT \
    --adjudicator target/debug/deps/adjudicate-2d46b185a63a4e2f \
    --object .bench/s2n-bignum/x86/p384/bignum_deamont_p384.o \
    --statement research/sealed/reserve2/queries/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.txt \
    --answer .bench/xcii681/sealed_p384/answer.fed --exposure development-exposed \
    --exposure-record research/axis-a/construction-exposure.json --frozen research/sealed/frozen.json \
    --record-name bound-observation.json --also-observation-json --cap 3G --timeout 240
artifact 8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc
statement_file 0868d8fb0886a2e4868d52c55f85d72918824da0bc29f0c43a8c9df4c6562f94
statement cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da
certificate 2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491
semantics 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
target_manifest 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine d3bdbe344fc3cadbdaecd05f6cee9023fe14ab13a0c5ee532980fde1056f4ace
kernel 4c2542f2e35d4f1785f4074463e789048a9dd1a7215fbb22785e5d21b502ac27
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript 4b3b1a6621d3431b3f993463e18eafd543686c8a772a45cd50ffceec941bae91 bytes=805727
adjudicator c07afa437bcd3a93e8bdd7c8cf493c6a318f3f1d3459878870d0a73d4b22e50b
K_proof 97563351b7ada4d9c9591af3b8c463ca71785b5bdf6b495bd4db33355bda0436
K_construction ab0071efa3ded8ace64bd53c9a6760b6e5de2fef175035ceb85479e761755402
K_observation 188c609f1cd4444a51681f35932d4eebe15b77ca7341ef953e112062168741aa
audit_answer 2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491
audit_identity_same True

$ python3 tools/bound_observation_from_capture.py --task x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT \
    --capture-workdir .bench/xcii681/sealed_p384_alt --capture-log .bench/xcii681/sealed_p384_alt_run.log \
    --capture-log-sha256 75e8153fe3d774bdaa7ce6caa62dec4347124c64e92b39d76676b235723f1b74 \
    --observation-dir research/axis-a/observations/x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT \
    --adjudicator target/debug/deps/adjudicate-2d46b185a63a4e2f \
    --object .bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o \
    --statement research/sealed/reserve2/queries/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.txt \
    --answer .bench/xcii681/sealed_p384_alt/answer.fed --exposure development-exposed \
    --exposure-record research/axis-a/construction-exposure.json --frozen research/sealed/frozen.json \
    --record-name bound-observation.json --also-observation-json --cap 3G --timeout 240
artifact d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707
statement_file 71bd6b58827fbee8677f64a335478aa7d2b92891c101ae7f831d551338e221fe
statement 5e3c34696a5e0b6ee1e726b2483907f8b6f2f26b6ca7772859cd42b320c9c0dc
certificate acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0
semantics 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
target_manifest 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine 5897bd862299f73f95eeacd31e294e8d0d5020230cb626f7bd8bf16f81dc5510
kernel d4f295631f2ba66d7310d38e5e0fe6f39b986773afa93fc9ccf708f5a4347fcf
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript 75e8153fe3d774bdaa7ce6caa62dec4347124c64e92b39d76676b235723f1b74 bytes=806485
adjudicator c07afa437bcd3a93e8bdd7c8cf493c6a318f3f1d3459878870d0a73d4b22e50b
K_proof c313f50feb4dc399e3dae9ffd730a024dd8cf8c8975fa8e5d68a20e4c35fb755
K_construction 9327b9b68e513a524554c2a7a213d9da4fcf0f3a001499e76aceaec97f3672fd
K_observation 3ba6c10abb8fb6441cbf874c2ce2a3e14436c8108dca3eb666f5f61bd5d6974b
audit_answer acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0
audit_identity_same True
```

Observation bundles (largest file 52,160 B < 8,388,608 B):

- `research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT/`: `observation.json` = `bound-observation.json` sha256 `494d82e97259b8119e098b5648e358ec5bf7cb7891da1ecf48bf7875352b1be4` (16,502 B); `answer.fed` 7,323 B sha256 `45fb3622…`; `capture.log.gz` 51,410 B sha256 `2113c03e…`; `statement.txt` 648 B; `run/{manifest.txt,sealed.ml,sealed.mli,setup.stub}`.
- `.../x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT/`: `observation.json` = `bound-observation.json` sha256 `18508467a19b0c64cb4b15f3eb189b3ae814e0ad69ba56f086d500b0a18724fe` (16,348 B); `capture.log.gz` 52,068 B sha256 `37d85c62…`.
- `.../x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT/`: `observation.json` = `bound-observation.json` sha256 `84985c271894bc5d6aebeefcc70e15cca13312cd5c3fa9dab9e7a55788edc513` (16,504 B); `capture.log.gz` 52,160 B sha256 `191bda01…`.

All three observation identities: `sealed-capture-adjudication/dev-exposed`, `exposure=development-exposed`, `exposure_record=research/axis-a/construction-exposure.json`.

## 7. Construction records and hand choices

Created and validated with `python3 tools/evidence_dimensions.py --check-construction-record <path>` (all three `admitted 1`, rc=0):

- `research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json` sha256 `3a1bc09086fcddcdbfba36700fbd77ad6793d54c8390ee7518a7f77bc36d88c1`
- `research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json` sha256 `6949342676de0f43d118a0655450b654155dccf1cf2581900d666cdf164f1fef`
- `research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json` sha256 `0e7508fb46e91765257797dfed979ac6cf60ec5d4a58b4a67ced7df33def4ff1`

Each record states: `method="emitter"` (the general decoded x86 Montgomery-reduction constructor in `src/tools/emit.rs`, sha256 `d8eaebc6966aefc52b4feed1e0d23eab30b90a217ca739bee0e052117ccf7431`; no task id, object path, theorem name or modulus-literal branch), `independently_constructed=false`, `emitter_reproduces=true`, `answer_binding` differs=false binds `sealed_verdict_answer_sha256`, `sealed_verdict.status="CHECKED"` (hyp=0, frees=0, axiom_mask=[1,2,3], kernel_rc=0, adjudicator_rc=0), evidence re-hashed for `src/tools/emit.rs`, `research/receipts/xcii681-x86-deamont-dis-ch-tac.md`, `research/receipts/xcii682-official-eval-demont-reserve2.csv`, statement, object, observation answer, `observation.json`, `research/axis-a/sealed-reserve-spent.json` and `research/axis-a/construction-exposure.json`, and `exposure_class="development-exposed"`, `human_proof_consulted="no"` (XCII.681 §10 and decision 0002: no human proof file was opened or read during construction; the provenance token-LCS measurement is a mechanical measure.py comparison for ledger classification, not a construction input). The records also carry `reserve_context`: the three targets remain spent in `research/axis-a/sealed-reserve-spent.json` and are not returned to `research/axis-a/sealed-reserve.json`.

Per-target generic hand-authored templates (all marked `routine_specific=false`, `independently_derived=false`, `used_by_emitter=true`; they are parameterised by the decoded plan and parsed query and count 0 routine-specific texts):

- p256_alt: `MONT_UNGUARDED_CONDITIONAL_TACTIC` (`src/tools/emit.rs:5868-6021`, 154 lines; selected by `plan.x86_cmov > 0` at `4847-4865`); corrects shape conditional-select.
- p384 / p384_alt: `MONT_UNGUARDED_MASK_TACTIC` (`src/tools/emit.rs:5346-5861`, 516 lines; selected by `plan.x86_cmov == 0` at `4847-4865`), plus the generic decoded shift-cancel prefix `MONT_SHIFT_CANCEL_LEMMAS` (`4642-4686`, 45 lines) and `MONT_SHIFT_CANCEL_SIMULATION` (`4694-4708`, 15 lines). Shape is mask/carry.

Historical items: each record has 4 premises + 2 terminal stitch facts, all six `derived` (decoded from the object/query and emitted with no hand-supplied residue; `still_hand_supplied=0`, `count=0`). `python3 tools/hand_choices.py`:

```text
TOTAL: 5 hand choice(s) across 7 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 47 derived, 5 no longer needed; historical 35 premises + 17 terminal-stitch facts)
```

`research/axis-a/construction-records/hand-choices.csv` was regenerated via the sanctioned helper `evidence_dimensions._regenerate_hand_choices_ledger` (sha256 `0129ffe9fb36fff8617dfe5179e3e23bb8ca5114b4b83983dc49c2724ff59635`).

The two XCII.668 `x86.bignum_demont_p384*` construction records were also refreshed, as flagged stale by XCII.681 §8: only their `src/tools/emit.rs` evidence digest (`a6a3de87…` → `d8eaebc6…`) and stale line pointers (`decode_mont_shift_cancel` 4435-4510, `mont_shift_cancel_lemmas` 4642-4686, `mont_reduction_simulation` 4692-4729 / branch 4694-4708, `mont_shift_cancel_close` 4825-4839, call at 4895, `mont_reduction_tactic` 6028-6032) were updated; exposure (`development-exposed`, `human_proof_consulted=yes`), claims, answers and sealed verdicts are unchanged. Final record hashes: `d33dacc5c34425a81c86f7d9c00bf147a93ea680769bca7b83a01ebcce948de4` (p384) and `f52ab757f32217dea3a49101b06b27937e44c8889c0b04d345b6efda626e4de7` (p384_alt). All 7 construction records now validate (`construction_records 7 invalid 0`).

## 8. Canonical folds, checks, dashboard

```console
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 279
observation_denominator 246 admitted, 33 refused, of 279 (benchmark 246/279, extra 0/0)
current_emission_rows 279
policy_differences 0 rows 0 negative-preservation
construction_records 7 invalid 0
historically_accepted: yes=279 no=0 unknown=0
valid_proof: yes=279 no=0 unknown=0
currently_reproducible: yes=233 no=46 unknown=0
dependency_closed: yes=279 no=0 unknown=0
artifact_bound: yes=279 no=0 unknown=0
independently_constructed: yes=0 no=51 unknown=228
statement_bound: yes=279 no=0 unknown=0
revoked: yes=0 no=279 unknown=0
currently_admissible: yes=279 no=0 unknown=0
evidence_key: available=246 unavailable=33
proof_key: available=246 unavailable=33
construction_key: available=246 unavailable=33
observation_key: available=246 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=279 type=ordered-log
evidence_key_admitted 246 refused 33
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=246 unavailable=0 current_artifact_superseded=31
freeze_authenticity: yes
bindings: statement=279/279 executable=279/279 certificate=264/279 semantics=279/279 dependencies=279/279 target_manifest=279/279 kernel=246/279 engine=246/279 configuration=246/279 ledger=279/279 observation=279/279 transcript=246/279 verdict=279/279
cap.sh: group=3294457 rc=0 sampled_group_peak_rss_kb=70852 max_process_vmhwm_kb=70208 elapsed_s=31.375
```

All three new rows: `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`, `artifact_bound=yes`, `statement_bound=yes`, `independently_constructed=no` (construction record method=emitter), `currently_reproducible=yes` against the refreshed census source identity `7040db5d…`, and `engine_freeze_match=yes`; evidence keys: p256_alt `K_proof=aab5f2b8…` / `K_observation=1c10c719…`; p384 `97563351…` / `188c609f…`; p384_alt `c313f50f…` / `3ba6c10a…`.

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 7040db5d89cd3508ce4feac5b0f32aa0bdd1fd5c448ee70465d2eec4e0ba0216
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/dependency_closure.py --audit
wrote research/axis-a/evidence-record-completeness.csv
wrote research/axis-a/evidence-record-completeness.md
wrote research/axis-a/evidence-record-completeness.json
rows 279
components 17
evidence_record_complete 246/279
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (24334 bytes), research/dashboard.json (41980 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/sealed_report.py
sealed_report: populations=2 targets=47 proved=0 refused=47 crashed=0 expectation_correct=0
sealed_report: generated_from=668340c731d36ac2e96c0e4967c8e05414dfaec90a207a76beb32dc8a00f7478
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.json
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.md
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

(current_evidence output after the identity audit refresh and after final checks is shown in §5; the checked command above returned the same six lines.)

`research/CLAIMS.md` current-accounting prose was updated to the derived 279-row values (summary rows i/ii/iii, current status, generalisation table, independent construction, standing non-claims; historical 255/256-row passages remain revision-labelled). `research/axis-a/sealed-report.json/.md` was regenerated with its sanctioned tool because its `coverage.csv` source digest moved.

**README current-metric update (step 8).** `README.md` current metric lines were updated so `tests/readme_release_identity.rs` stays green; `CHANGELOG.md` and the historical release sections (`What has been demonstrated through 0.5.5/0.5.4/0.5.3`) were not modified. `git diff --numstat README.md` is `9 9 README.md` (9 lines changed, +9/-9; raw diff saved at `.bench/xcii682/readme.diff`, 37,298 B). Exact current metric values changed: 276→279 accepted / 898 (30.73%→31.07%), x86 148→151 / 435, unsupported 622→619, Counter 2 275/276→278/279, `275/276`→`278/279`, `20 post-256 rows`→`23 post-256 rows`, `1/276`→`1/279`, provenance 126→129 structural, construction 232→235 generated, solver 207 of 276→210 of 279, generated structural headline 124→127 / 898 (13.8%→14.1%), evidence-completeness denominator 276→279, and the current-milestone recent-rows sentence updated to the three x86 deamont reserve2 closes (development-exposed, `human_proof_consulted=no`) ahead of the earlier demont_p384 pair (`human_proof_consulted=yes`). File sha256 `a939b111750766cd74e498c9bbe23815cc7f474e8d2517f380793ce3c0437868`.

## 9. Tests and checks — verbatim

```console
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline \
    --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle \
    --test xcii218_sealed_targets --test xcii228_sealed_freeze --test provenance_span \
    --test readme_release_identity
running 2 tests   (admissibility_guard)       -> 2 passed; 0 failed
running 7 tests   (axis_a_ledger)             -> 7 passed; 0 failed
running 26 tests  (evidence_lifecycle)        -> 26 passed; 0 failed
running 11 tests  (provenance_span)           -> 11 passed; 0 failed
running 3 tests   (readme_release_identity)   -> 3 passed; 0 failed
running 5 tests   (xcii218_sealed_targets)    -> 5 passed; 0 failed
running 5 tests   (xcii228_sealed_freeze)     -> 5 passed; 0 failed
cap.sh: group=3296065 rc=0 sampled_group_peak_rss_kb=866236 max_process_vmhwm_kb=234692 elapsed_s=5.766

$ python3 tools/test_research_dashboard.py
Ran 11 tests in 3.692s
OK

$ tools/cap.sh --timeout 600 12G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 94 tests in 15.493s
OK
cap.sh: group=3296735 rc=0 sampled_group_peak_rss_kb=225980 max_process_vmhwm_kb=189744 elapsed_s=15.550
```

Earlier `xcii228_sealed_freeze` (step 1) also passed: 5 passed, 0 failed (`cap.sh: group=3277608 rc=0 ... elapsed_s=2.461`). `evidence_dimensions.py --check-dimensions`, `current_evidence.py --check`, `research_dashboard.py --check`, `receipt_lint.py` and `hand_choices.py` all passed (§8). The full Python discover run emitted only `ResourceWarning`s from existing tests (unclosed file handles), no failures.

## 10. Coverage before / after

| measure | before | after |
|---|---:|---:|
| accepted (`official_accepted`) | 276 / 898 | **279 / 898** (31.07%) |
| unsupported | 622 | **619** |
| ARM accepted | 128 / 463 | 128 / 463 |
| x86 accepted | 148 / 435 | **151 / 435** |
| provenance (structural / ported / mixed) | 126 / 78 / 72 | **129 / 78 / 72** |
| construction (generated / transplanted) | 232 / 44 | **235 / 44** |
| solver (free / assisted) | 207 / 69 | **210 / 69** |
| evidence rows / admissible | 276 / 276 | **279 / 279** |
| currently reproducible | 230 yes / 46 no | **233 yes / 46 no / 0 unknown** |
| independently constructed | 0 yes / 48 no / 228 unknown | **0 yes / 51 no / 228 unknown** |
| evidence-record complete | 243 / 276 | **246 / 279** |
| construction records valid | 4 / 4 | **7 / 7** (plus 2 refreshed) |
| emission census rows / matches | 276 / 230 yes | **279 / 233 yes** |

## 11. Exposure honesty, limits and boundary

- **Development-exposed, not blind or sealed.** All three targets are spent reserve2 targets (`research/axis-a/sealed-reserve-spent.json`; spent by the XCII.679 preregistered reserve2 run, XCII.680 kernel residual, XCII.681 unguarded construction). They were used as public development diagnostics and are publicly enumerated; they remain spent and are **not** returned to the active reserve (`research/axis-a/sealed-reserve.json`/`sealed-reserve-spent.json` were not edited). All observations record `exposure=development-exposed` and identity `sealed-capture-adjudication/dev-exposed`; all construction records record `exposure_class=development-exposed`, `human_proof_consulted=no`, `independently_constructed=false`, `method=emitter`. No blind-evaluation, sealed-synthesis or independent-synthesis claim is made. `research/axis-a/construction-exposure.json` was not edited: the three reserve2 targets are not members of its population2 census, and the construction records and the spent map carry the exposure/spent context; no tool required a ledger edit.
- **No human proof was read during construction (decision 0002).** XCII.681 §10 records that no human proof file was opened or read; the unguarded close was driven by failure transcripts, decoded objects/instruction semantics, public queries and emitted answers. The provenance token-LCS measurement in §4 mechanically compares answer tokens with the upstream proof using the sanctioned `.bench/verify-xcii65/measure.py` for ledger classification only; it is not a construction consultation. The dependency-closed replay generator mechanically reads the upstream module to copy the object/ELF prefix and locate the statement, stripping upstream proof-local lemmas; the answer is inserted verbatim and digest-gated.
- **Construction method and hand choices.** The answers are from the general decoded x86 Montgomery-reduction constructor in `src/tools/emit.rs` (`d8eaebc6…`) with the XCII.681 generic unguarded close templates (`MONT_UNGUARDED_MASK_TACTIC`, `MONT_UNGUARDED_CONDITIONAL_TACTIC`) plus, for p384/p384_alt, the generic decoded shift-cancel lemmas/simulation. The templates are general and parameterised by the decoded plan/query (no task id, modulus-literal or register-literal branch), recorded with `routine_specific=false`; all historical items are derived; `hand_choices.py` total is 5 across 7 records (unchanged cmadd 4 + madd 1, plus 0 for each new record). No independent synthesis is claimed.
- **Coverage numbers scoped to actual receipts.** The three rows are flipped only because the unmodified official evaluator returned `OK` for all three answers (`xcii682-official-eval-demont-reserve2.csv`, 911f7cc3…) and the genuine stamped session returned `PASS 1,2,3`, `NHYPS 0`, `NFREES 0` for all three (`xcii682_extension`, rows 279). Provenance is the measured token class (`structural`, lcs_coverage 0.151390 / 0.502222 / 0.520000), not an exposure or independence claim.
- **Historical engine / binary nuance.** `research/sealed/frozen.json` was refrozen to the release build of `9241fb9` (release binaries `3519ed58…`/`bb3f3485…`; new compressed blobs 1,754,596 B and 1,768,024 B). The XCII.681 capture manifest pinned the historical adjudicator `c07afa43…`, preserved unchanged at `target/debug/deps/adjudicate-2d46b185a63a4e2f`; the observation uses those exact bytes and records that path. The debug emitter profile alternated between cargo dev-profile and test-profile builds of the same source and emitted identical bytes; the census records the actual test-profile debug binary digest `c4bec604…` and source identity `7040db5d…`.
- **Stale XCII.668 records refreshed.** Only the stale `src/tools/emit.rs` hash/line pointers in the two `x86.bignum_demont_p384*` construction records (flagged in XCII.681 §8) were refreshed; their exposure (`human_proof_consulted=yes`), claims, answers and verdicts are unchanged. All 7 records validate.
- **README current metrics.** Only current-metric values/lines were updated (see §8); the historical release sections and `CHANGELOG.md` were not edited. `TODO.md`, old `.md` receipts, historical experiment directories, reserve files and sealed query inputs were not modified. No commit, push, branch switch, tag or stash was made.

## 12. What was touched

`git --no-optional-locks status --short` (tracked modifications):

```text
 M README.md
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/artifact-bindings.csv
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json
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
?? research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json
?? research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json
?? research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json
?? research/axis-a/observations/x86__bignum_deamont_p256_alt__BIGNUM_DEAMONT_P256_ALT_CORRECT/
?? research/axis-a/observations/x86__bignum_deamont_p384__BIGNUM_DEAMONT_P384_CORRECT/
?? research/axis-a/observations/x86__bignum_deamont_p384_alt__BIGNUM_DEAMONT_P384_ALT_CORRECT/
?? research/receipts/xcii682-official-eval-demont-reserve2.csv
?? research/sealed/artifacts/sha256/3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5.xz
?? research/sealed/artifacts/sha256/bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a.xz
```

Plus this receipt (`research/receipts/xcii682-deamont-admission.md`). New observation directories each contain `answer.fed`, `bound-observation.json`, `observation.json`, `capture.log.gz`, `statement.txt` and `run/{manifest.txt,sealed.ml,sealed.mli,setup.stub}` (largest file 52,160 B). Git-ignored scratch: `.bench/xcii682/**` (scratch scripts, manifests, replay modules/work/logs, evaluator logs, census task list/logs, frozen copies, session ledger).

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=32 elapsed_s=572.434 max_session_s=88.163 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
