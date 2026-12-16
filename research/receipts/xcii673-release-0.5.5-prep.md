# XCII.673 — 0.5.5 release candidate preparation and suite/documentation consistency

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / dispatch HEAD:** `staging` at `b0626e7c8df232e274a430653853f944a6f450ab`; working tree clean at dispatch.
- **No commit, push, tag, merge, branch switch or publication was performed.** The orchestrator owns
  git and crates.io. No network was used.
- **Scope outcomes:** version 0.5.4 → **0.5.5** in `Cargo.toml`/`Cargo.lock`; release build and
  deterministic refreeze with content-addressed artifacts; refreshed 276-row emission census and
  evidence dimensions; stale p384 construction-record `src/tools/emit.rs` evidence hash refreshed
  and derived `hand-choices.csv` ledger regenerated through the tool; README/CHANGELOG updated;
  tool-regenerated dashboard/CLAIMS; one stale test expectation corrected (`122 / 898` →
  `124 / 898`, matching its own derived assertion and README); targeted and full Rust test runs;
  Python tests; clippy; receipt lint; final diff/blob/size audit. No canonical
  coverage/evidence/ledger cell was moved by this task beyond re-deriving the existing 276/898
  state, and no historical receipt or historical experiment directory was modified.

## 0. Resource record and cap decision

The brief explicitly sets the cap for every capped command to **6G** (a lowering from the
default 12G), and `tools/mem_guard.sh --cap 6G` requires available RAM ≥ 3 × 6G = 18G.
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii673/sessions.jsonl` was used for
every `tools/cap.sh` invocation. All capped commands ran one at a time.

Before the first build (`.bench/xcii673/resource_before.txt`):

```text
=== before release build ===
Wed 16 Dec 09:38:58 UTC 2026
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         104           9           0          11          21
Swap:            125         124           1
               total        used        free      shared  buff/cache   available
Mem:          128480      106621        9616         821       12208       21858
Swap:         128479      127378        1101
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  144G  89% /mnt/1tb_kingston
mem_guard: available_gb=21 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=7 chosen_gb=6 verdict=allow reason=ok
mem_guard_rc=0
```

`free -g`, `df -h /mnt/1tb_kingston`, and `tools/mem_guard.sh --cap 6G` were re-checked before
each phase; every check returned `verdict=allow` (available 22–23G, disk 141–144G free). The
final reading (`.bench/xcii673/resource_after.txt`) is:

```text
=== final resource check ===
Wed 16 Dec 09:53:35 UTC 2026
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         102          18           0           4          22
Swap:            125         125           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  141G  89% /mnt/1tb_kingston
mem_guard: available_gb=22 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=7 chosen_gb=6 verdict=allow reason=ok
mem_guard_rc=0
```

**Cap that fired (recorded, not hidden).** The first debug test build under the 6G cap failed
inside rustc/LLVM:

```text
tools/cap.sh --timeout 1200 6G -- cargo test --offline --test xcii228_sealed_freeze
   Compiling tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
rustc-LLVM ERROR: out of memory
Allocation failed
error: could not compile `tekmerion` (lib)
Caused by:
  process didn't exit successfully: `rustc ... -C opt-level=1 ... -C codegen-units=1 -C debuginfo=2 -C debug-assertions=on ...` (signal: 6, SIGABRT: process abort signal)
cap.sh: group=2892566 rc=101 sampled_group_peak_rss_kb=4410220 max_process_vmhwm_kb=4400440 elapsed_s=98.542
```

This is a **capped** result under the 6G limit (RLIMIT_AS), not a licence to raise the cap. The
cap stayed **6G** for every subsequent command. To fit the compiler's virtual-address footprint
under the same cap, the remaining cargo commands set `CARGO_PROFILE_DEV_DEBUG=0` and
`CARGO_PROFILE_TEST_DEBUG=0` (no debug info; test semantics unaffected), and all succeeded under
6G (largest peak RSS ~2.0GB for the test build and ~2.1GB per process for the full suite). No
HOL/kernel/cargo-heavy sessions were run concurrently. The full session ledger is
`.bench/xcii673/sessions.jsonl` (25 sessions; 23 rc=0 and 2 nonzero: the capped OOM above and the
first targeted-test run whose `axis_a_ledger` expectation is documented in §5).

## 1. Version bump

`Cargo.toml` `[package] version` `0.5.4` → `0.5.5`; `Cargo.lock` `tekmerion` package version
`0.5.4` → `0.5.5`. No dependency version changed. The only other `0.5.4` literals outside
historical receipts/experiments are historical bound-observation engine records for the two p384
rows (left untouched as historical evidence) and an unrelated `T11.60.5.4` identifier.

Cargo metadata/version consistency was verified by the release build:

```text
$ tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
   Compiling tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 13s
cap.sh: group=2885792 rc=0 sampled_group_peak_rss_kb=2774204 max_process_vmhwm_kb=2156500 elapsed_s=73.173
$ sha256sum target/release/emit target/release/emit_x86
b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc  target/release/emit
f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b  target/release/emit_x86
$ stat -c '%s %n' target/release/emit target/release/emit_x86
6062144 target/release/emit
6155664 target/release/emit_x86
$ sha256sum Cargo.lock; wc -c Cargo.lock
0305dce811edff0a7392f16775eaf4664fca141f1b712e3215bd4196c84761ad  Cargo.lock
2392 Cargo.lock
```

## 2. Release refreeze, artifacts and freeze test

Freeze was run twice to temporary files under the same 6G cap:

```text
$ tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii673/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii673/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=2892237 rc=0 sampled_group_peak_rss_kb=29292 max_process_vmhwm_kb=29116 elapsed_s=0.067
$ tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii673/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii673/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=2892285 rc=0 sampled_group_peak_rss_kb=29340 max_process_vmhwm_kb=29180 elapsed_s=0.064
$ cmp .bench/xcii673/frozen_run1.json .bench/xcii673/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii673/frozen_run1.json .bench/xcii673/frozen_run2.json research/sealed/frozen.json
f216c5840a916138c8d777ae6b34d5c4d94e4f831dda5c72098700803ff73e22  .bench/xcii673/frozen_run1.json
f216c5840a916138c8d777ae6b34d5c4d94e4f831dda5c72098700803ff73e22  .bench/xcii673/frozen_run2.json
f216c5840a916138c8d777ae6b34d5c4d94e4f831dda5c72098700803ff73e22  research/sealed/frozen.json
5663 research/sealed/frozen.json
```

`research/sealed/frozen.json` records `Cargo.lock` sha256
`0305dce811edff0a7392f16775eaf4664fca141f1b712e3215bd4196c84761ad` (also in the live
comparison) and `tekmerion` version `0.5.5`.

Store, chmod, verify:

```text
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc uncompressed=6062144 stored=1749624 path=research/sealed/artifacts/sha256/b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc.xz
store: emit_x86 digest=f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b uncompressed=6155664 stored=1762184 path=research/sealed/artifacts/sha256/f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b.xz
store=ok stored=2 total_store_bytes=27501100 budget_bytes=20971520
cap.sh: group=2892395 rc=0 sampled_group_peak_rss_kb=145368 max_process_vmhwm_kb=160436 elapsed_s=1.997
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc bytes=6062144 stored=1749624 path=research/sealed/artifacts/sha256/b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc.xz
verify: emit_x86 ok digest=f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b bytes=6155664 stored=1762184 path=research/sealed/artifacts/sha256/f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b.xz
verify=ok artifacts=2 store=research/sealed/artifacts
cap.sh: group=2892463 rc=0 sampled_group_peak_rss_kb=48472 max_process_vmhwm_kb=66296 elapsed_s=0.781
```

New artifact blobs (each < 8,388,608 B):

| blob | stored bytes |
| --- | ---: |
| `research/sealed/artifacts/sha256/b58f61b7e34fbe245b540dc61e424aba1c713f494b9cfde5efcd81afa8896edc.xz` | 1,749,624 |
| `research/sealed/artifacts/sha256/f57db65b0cc6282cb894eac19509603e0a5479612d6c32842b6766fdada17c5b.xz` | 1,762,184 |

Freeze test (after the capped OOM, with the 6G cap unchanged and compiler debug info off):

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 6G -- cargo test --offline --test xcii228_sealed_freeze
running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.90s
cap.sh: group=2895353 rc=0 sampled_group_peak_rss_kb=2411172 max_process_vmhwm_kb=2046504 elapsed_s=64.882
```

## 3. Debug emitters, census, evidence dimensions and construction records

Debug emitters were rebuilt under the unchanged 6G cap with debug info off:

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
   Compiling tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.07s
cap.sh: group=2898396 rc=0 sampled_group_peak_rss_kb=1885496 max_process_vmhwm_kb=1873308 elapsed_s=14.090
$ sha256sum target/debug/emit target/debug/emit_x86
dfb89043cbe2f511ba55f67e7c2ebf6dfcf6d9ba4a75a592b5873bb94caf1c81  target/debug/emit
9469523cee9268243344060b067bf59a2fec01e5828fa48d88721a3591bdf3ca  target/debug/emit_x86
```

(Note: the later `cargo test` rebuilds `target/debug/emit*` under the test profile at
`e637b829…`/`0330c425…`. The census records the dev-profile binaries it actually executed;
evidence reproducibility is source-identity bound, and `evidence_dimensions.py` notes the debug
binary digest is reported separately and never conflated with source reproducibility.)

The 276 task ids were extracted from the pre-refresh census to `.bench/xcii673/tasks.txt` (copy
at `.bench/xcii673/emission-before.csv`). Census refresh:

```text
$ tools/cap.sh --timeout 3600 6G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii673/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=276
compiler_revision b0626e7c8df232e274a430653853f944a6f450ab
emitter_source_sha256 a36e36b7921cec1b0e1050379f2c5e258b7825dfbf7c3e51d2729838b577dc55
...
cap.sh: group=2898927 rc=0 sampled_group_peak_rss_kb=338452 max_process_vmhwm_kb=190588 elapsed_s=249.287
```

Diff summary versus the pre-refresh census:

| column | rows changed (of 276) |
|---|---:|
| `task` | 0 |
| `emission_path` | 0 |
| `emitted_sha256` | 0 |
| `audit_sha256` | 0 |
| `matches` | 0 |
| `command` | 2 |
| `compiler_revision` | 276 |
| `emitter_sha256` | 276 |
| `emitter_bytes_sha256` | 276 |
| `emitter_source_sha256` | 276 |

`matches` remains **yes 230 / no 46**. The two `command` changes add `--develop` to the
`x86.bignum_demont_p384` and `x86.bignum_demont_p384_alt` rows (their bound observations record
`development-exposed`; emitted bytes unchanged). Final identity values:
`compiler_revision b0626e7c8df232e274a430653853f944a6f450ab`,
`emitter_source_sha256 a36e36b7921cec1b0e1050379f2c5e258b7825dfbf7c3e51d2729838b577dc55`,
debug emitter digests arm `dfb89043…` / x86 `9469523c…`.

Evidence dimensions and canonical checks:

```text
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 276
  changed 0
  emitter_source_sha256 a36e36b7921cec1b0e1050379f2c5e258b7825dfbf7c3e51d2729838b577dc55
rc=0
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 276
dimensions_checked 2484
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
rc=0
$ python3 tools/current_evidence.py --check
BASE_ROWS 276
EVENTS_APPLIED 162
REJECTIONS 0
ACCEPTED_TASKS 276
RESOLVED_IDENTITIES 276
MISSING 0
rc=0
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 246 unmeasured, 275 accepted)
rc=0
```

`provenance_profiles.sh --write` was not needed (the committed `inference_profiles` block was
already fresh at the new HEAD); `evidence-dimensions.csv` and `coverage.csv` were unchanged.

Construction-record validation found two stale evidence hashes (only) in the p384 records:
`evidence[0]` for `src/tools/emit.rs` claimed `c9f849d2…` while the live file hashes to
`a6a3de87…` (later XCII.669–672 edits appended code at the end of `emit.rs`; the shift-cancel
lines cited by the record are unchanged). Following the XCII.661 precedent, a deterministic
untracked refresh script (`.bench/xcii673/refresh_p384_construction_records.py`) replaced only
that stale 64-hex hash in the two records and then regenerated `hand-choices.csv` through
`tools/evidence_dimensions.py`'s own `_regenerate_hand_choices_ledger`. No hand-choice
state/count/item was changed. The regenerated ledger also corrected the stale `record_sha256`
for the unchanged cmadd and madd records (counts unchanged: cmadd 4, madd 1). Validation:

```text
python3 tools/evidence_dimensions.py --check-construction-record <each of the 4 records>
  ... admitted 1  (rc=0 for x86.bignum_cmadd, x86.bignum_demont_p384,
                   x86.bignum_demont_p384_alt, x86.bignum_madd)
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
  rows 276; changed 0; rc=0
```

## 4. Documentation changes

- `README.md`: release sentence/tag/crates.io link updated to `0.5.5` / `v0.5.5` (date
  16 December 2026) and Quickstart tag to `v0.5.5`; Current-milestone page updated with
  p384 `human_proof_consulted=yes` (development-exposed, not clean/sealed) and the x86 madd
  XCII.669–672 36/36 sweep; honest-template-count and next-experiments current-state lines
  updated (cmadd 18/18 + 20/20 under the templated route; madd 36/36); new
  `## What has been demonstrated through 0.5.5` section covering XCII.661–XCII.673 with limits.
  Historical `## What has been demonstrated through 0.5.4`/`0.5.3` sections and all ledger bold
  counts were preserved.
- `CHANGELOG.md`: new top entry `## [0.5.5] - 2026-12-16` with coverage **276/898 (30.73%) =
  232 generated + 44 transplanted** (ARM 128/463, x86 148/435; provenance 126/78/72; solver
  207/69; 622 unsupported; official-evaluator OK 275/276), sections for cmadd genericity and
  fresh-seed sweeps, p384 decoded construction and official admission (+2 coverage), madd
  schedule verification/fix and 36/36 fresh-seed sweep, and release preparation. Historical
  entries unchanged.
- `tests/axis_a_ledger.rs`: the test's own derived assertion is `structural_generated == 124`
  and README already states `**124 / 898**`; its README containment check still hard-coded the
  previous `"122 / 898"` string and failed at HEAD. The check/message were corrected to
  `"124 / 898"` (no derived count or ledger data changed).
- `TODO.md`, historical receipts and historical experiment directories were not touched.

## 5. Dashboard, CLAIMS, tests and clippy

Dashboard/CLAIMS regenerated only through the tool:

```text
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (20117 bytes), research/dashboard.json (36246 bytes), updated research/CLAIMS.md metrics block; accepted=276/898 unsupported=622
rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=276/898, unsupported=622; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
$ python3 tools/test_research_dashboard.py
Ran 11 tests in 3.759s
OK
rc=0
```

The dashboard/CLAIMS diff is the refreshed emitter/source identity only (arm
`dfb89043…`/x86 `9469523c…`, compiler revision `b0626e7c…`, source `a36e36b7…`; accepted 276/898,
unsupported 622, matches yes 230 / no 46 unchanged).

Targeted tests (6G cap; debug info off):

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- cargo test --offline \
    --test readme_release_identity --test evidence_lifecycle --test axis_a_ledger \
    --test provenance_span --test xcii218_sealed_targets --test xcii228_sealed_freeze
axis_a_ledger:           test result: ok. 7 passed; 0 failed; 0 ignored
evidence_lifecycle:      test result: ok. 26 passed; 0 failed; 0 ignored
provenance_span:         test result: ok. 11 passed; 0 failed; 0 ignored
readme_release_identity: test result: ok. 3 passed; 0 failed; 0 ignored
xcii218_sealed_targets:  test result: ok. 5 passed; 0 failed; 0 ignored
xcii228_sealed_freeze:   test result: ok. 5 passed; 0 failed; 0 ignored
cap.sh: group=2907193 rc=0 sampled_group_peak_rss_kb=180280 max_process_vmhwm_kb=206908 elapsed_s=5.005
```

(The first targeted run failed only on the stale `axis_a_ledger` README string in §4:
`cap.sh: group=2906716 rc=101 ... elapsed_s=0.975`.)

Python tests:

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
Ran 94 tests in 8.490s
OK
cap.sh: group=2907661 rc=0 sampled_group_peak_rss_kb=214028 max_process_vmhwm_kb=189192 elapsed_s=8.540
tools/test_hf_mirror_map.py: OK
tools/test_research_dashboard.py: OK
tools/test_session_budget.py: OK
tools/test_variant_manifest.py: OK
tools/test_variant_target_manifest.py: OK
```

Clippy:

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3600 6G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.95s
cap.sh: group=2910160 rc=0 sampled_group_peak_rss_kb=2898124 max_process_vmhwm_kb=1450948 elapsed_s=9.996
```

Full test suite:

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3600 6G -- cargo test --offline --no-fail-fast
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 02s
... Doc-tests tekmerion: 8 passed; 0 failed; 1 ignored
cap.sh: group=2911666 rc=0 sampled_group_peak_rss_kb=3759732 max_process_vmhwm_kb=2136928 elapsed_s=96.034
```

**Summary:** 202 test-result lines, all `ok`; **2,499 passed, 0 failed, 9 ignored**.
The 9 documented ignores are: `a_live_stamped_capture_reaches_a_checked_verdict` (needs a live
capture), `record_fixtures_from_the_pinned_bench` (fixture bootstrap), the four real-object
Montgomery/mulx recogniser flip tests, `regenerate_the_xcii8_9_fixture`,
`regenerate_the_xcii238_madd_fixture`, and one doc-test (`tools::holes::Search`).

Receipt lint:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged)
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

`tools/__pycache__` was removed and verified absent (`find tools -name '__pycache__' | wc -l`
= 0). No other `__pycache__` under historical experiment directories was touched.

## 6. Changed files and final audit

Tracked modifications (`git status --short` / `git diff --numstat`): `CHANGELOG.md`, `Cargo.lock`,
`Cargo.toml`, `README.md`, `research/CLAIMS.md`, `research/DASHBOARD.md`,
`research/axis-a/construction-records/hand-choices.csv`,
`research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json`,
`research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json`,
`research/axis-a/current-emission.csv`, `research/dashboard.json`,
`research/sealed/frozen.json`, `tests/axis_a_ledger.rs`. New files: the two
`research/sealed/artifacts/sha256/*.xz` blobs (1,749,624 B and 1,762,184 B, both < 8,388,608 B)
and this receipt. No scratch file was added to tracked paths; all scratch is under git-ignored
`.bench/xcii673/**`. `research/axis-a/evidence-dimensions.csv` and `coverage.csv` are unchanged
(276 `official_accepted`, 622 `unsupported`, 0 failures/superseded).

**Honesty and limits:**

- Coverage remains **276 / 898 (30.73%)** (232 generated + 44 transplanted; ARM 128/463, x86
  148/435; 275/276 documented official-evaluator `OK` runs). This preparation task adds **no new
  coverage row, proof row, or sealed independent-synthesis result** beyond the already-committed
  XCII.668 state.
- The post-0.5.4 mutation sweeps are **development-exposed** robustness results under templated/
  decoded routes: cmadd is templated with 4 routine-specific hand-authored texts and 4 decisions
  (18/18 XCII.655 population; 20/20 fresh-seed schedule); madd is 36/36 on the XCII.672
  fresh-seed/remaining sweep; neither is benchmark coverage, blind evaluation or independent
  synthesis. The two p384 rows are development-exposed and their construction records record
  `human_proof_consulted=yes` (read-only diagnostic inspection), `method=emitter`,
  `independently_constructed=false`.
- Rust↔Lean executable refinement remains conditional on A1–A11/G3; no formal Rust-checker
  soundness or safety certification is claimed.
- **No commit, tag, merge or crates.io publication was performed**; the orchestrator owns the
  commit, merge to `main`, tag `v0.5.5`, and publication.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=25 elapsed_s=648.395 max_session_s=249.287 nonzero_rc=2
<!-- END TEKMERION_HARNESS_SESSIONS -->
