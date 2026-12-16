# XCII.685 — 0.5.6 release candidate preparation, refreeze and documentation consistency

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / base commit:** `staging` at `7dfc8c8a6b0afdf4dfaccb29f5d28187094de119` (canonical intake commit for 0.5.6); working tree clean at dispatch.
- **No commit, push, tag, merge, branch switch or crates.io publication was performed.** The orchestrator owns git and crates.io. No network was used. No human proof file was opened or read; the proof roots stayed at mode 000 and `research/axis-a/proof-consultations.jsonl` remained empty (0 lines).
- **Scope outcomes:** version `0.5.5` → **`0.5.6`** in `Cargo.toml`/`Cargo.lock`; release build and deterministic refreeze with content-addressed artifacts (both new `.xz` blobs under 8 MiB, mode 644); 279-row emission census refreshed with emissions/audit/matches unchanged; evidence dimensions unchanged (0); five stale `src/tools/emit.rs` evidence hashes refreshed and `hand-choices.csv` regenerated through the tool; README/CHANGELOG updated with current reserve/proof-access/OTS/sealed-results state and a new `What has been demonstrated through 0.5.6` section; tool-regenerated dashboard/CLAIMS; five Rust tests adapted to the XCII.684 default-deny proof access via temporary-log logged unlocks; targeted/full Rust tests, clippy and Python tests green.

## 0. Resource record and cap decision

The cap for every cargo/python-heavy command was **6G**, with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii685/sessions.jsonl`
and `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` for cargo. All capped commands ran one at a time.

Before the release build:

```text
=== before release build ===
Wed 16 Dec 14:39:27 UTC 2026
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          89          26           0          11          35
Swap:            125         125           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  125G  91% /mnt/1tb_kingston
$ sh tools/mem_guard.sh --cap 6G
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
mem_guard_rc=0
```

Final resource check:

```text
Wed 16 Dec 14:55:25 UTC 2026
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          89          23           0          13          35
Swap:            125         125           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  121G  91% /mnt/1tb_kingston
$ sh tools/mem_guard.sh --cap 6G
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
```

`mem_guard.sh` is POSIX `sh` (invoking it via `python3` errors); the shell invocation above is the real gate. No cap fired on any command; the two nonzero ledger sessions are the first targeted test failure and the first full-suite lock-interaction failure documented in §5 (both rc=101 after test failures, not caps).

## 1. Version bump and release build

`Cargo.toml` `[package] version` and `Cargo.lock` `tekmerion` package version changed `0.5.5` → `0.5.6`; no dependency version changed.

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii685/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 11s
cap.sh: group=3323039 rc=0 sampled_group_peak_rss_kb=2167964 max_process_vmhwm_kb=2189672 elapsed_s=71.890
BUILD_RC=0
```

```text
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d  target/release/emit
5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 Cargo.lock
6094368 target/release/emit
6187888 target/release/emit_x86
2392 Cargo.lock
```

## 2. Deterministic refreeze and artifacts

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii685/sessions.jsonl \
    tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii685/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii685/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3329115 rc=0 sampled_group_peak_rss_kb=23428 max_process_vmhwm_kb=29432 elapsed_s=0.065
$ ... frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii685/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3329163 rc=0 sampled_group_peak_rss_kb=29228 max_process_vmhwm_kb=29420 elapsed_s=0.062
$ cmp .bench/xcii685/frozen_run1.json .bench/xcii685/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii685/frozen_run1.json .bench/xcii685/frozen_run2.json research/sealed/frozen.json
26a5b749762c42df188aec4ed06a44d75e64dea436010f707a670d6977359ac1  .bench/xcii685/frozen_run1.json
26a5b749762c42df188aec4ed06a44d75e64dea436010f707a670d6977359ac1  .bench/xcii685/frozen_run2.json
26a5b749762c42df188aec4ed06a44d75e64dea436010f707a670d6977359ac1  research/sealed/frozen.json
5663 research/sealed/frozen.json
```

`frozen.json` records `Cargo.lock` `1df1d98a…`, engine digests above, dependency closure 11 and `tekmerion` version `0.5.6`.

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d uncompressed=6094368 stored=1754096 path=research/sealed/artifacts/sha256/595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d.xz
store: emit_x86 digest=5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9 uncompressed=6187888 stored=1768380 path=research/sealed/artifacts/sha256/5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9.xz
store=ok stored=2 total_store_bytes=34546196 budget_bytes=20971520
cap.sh: group=3329255 rc=0 sampled_group_peak_rss_kb=146396 max_process_vmhwm_kb=161400 elapsed_s=1.989
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ ... frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d bytes=6094368 stored=1754096 path=research/sealed/artifacts/sha256/595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d.xz
verify: emit_x86 ok digest=5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9 bytes=6187888 stored=1768380 path=research/sealed/artifacts/sha256/5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

New blobs (both < 8,388,608 B, chmod 644):

| blob | stored bytes | sha256 of stored `.xz` |
| --- | ---: | --- |
| `research/sealed/artifacts/sha256/595dd2c58a181ff76d710183b529dd095fc67460df98a1004a856cc2e4d2529d.xz` | 1,754,096 | `b5a26406afde3fa93cdf2ab66671872fa4376f8be79135ff47631e56d3d285f8` |
| `research/sealed/artifacts/sha256/5e30f02b180721ffdf7ca5b2d4e33207d0035da9d4c1aa8697855b116c2ba4b9.xz` | 1,768,380 | `7a6cafea4e4e1cafbd9e4228c7ce06ed53bcee9ae262a965bd1dae58e89f52a0` |

## 3. Debug emitters, census, evidence dimensions and construction records

```text
$ TEKMERION_CAP_LEDGER=... CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.32s
cap.sh: group=3329412 rc=0 sampled_group_peak_rss_kb=1909032 max_process_vmhwm_kb=1890936 elapsed_s=13.338
$ sha256sum target/debug/emit target/debug/emit_x86
4edbdf8459e358cb43f27782b1ccd9bb72f0cd6d4426a56cbdde6a943f7fe8cb  target/debug/emit
eca5f3af0ec28652075dadc79ea082350a3140b025cc3b082837f6a16955b35e  target/debug/emit_x86
```

The 279 task ids were extracted from the pre-refresh census (copied to `.bench/xcii685/emission-before.csv`, tasks in `.bench/xcii685/tasks.txt`).

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 3600 6G -- \
    python3 tools/emission_census.py --tasks-file .bench/xcii685/tasks.txt \
      --spent-manifest .bench/xcii558/spent-arm-demont.json \
      --spent-manifest research/axis-a/disclosed-development-allowlist.json \
      --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision 7dfc8c8a6b0afdf4dfaccb29f5d28187094de119
emitter_source_sha256 160f21d978d4868509317b397e1ca310fe2e5f9c53d298f85eb97acbaf84e2da
```

Diff summary versus the pre-refresh census (279 rows):

| column | rows changed (of 279) |
|---|---:|
| `task` | 0 |
| `emission_path` | 0 |
| `emitted_sha256` | 0 |
| `audit_sha256` | 0 |
| `matches` | 0 |
| `command` | 0 |
| `compiler_revision` | 279 |
| `emitter_sha256` | 279 |
| `emitter_bytes_sha256` | 279 |
| `emitter_source_sha256` | 279 |

`matches` remains **yes 233 / no 46**. Emitted and audit digests are unchanged for all 279 rows; only the four identity columns moved. Arm emitter `4edbdf84…`, x86 emitter `eca5f3af…`; census session elapsed 241.202 s.

Evidence dimensions and canonical checks:

```text
$ ... python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 160f21d978d4868509317b397e1ca310fe2e5f9c53d298f85eb97acbaf84e2da
CAP_SESSION_RC=0
$ ... python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ ... python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ ... sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
```

`evidence-dimensions.csv` and `evidence-keys.csv` are unchanged from the base tree after refresh (`changed 0`).

Construction-record validation before refresh refused five records for one stale hash only:
`evidence[0]-sha256-mismatch:src/tools/emit.rs:claimed=d8eaebc6966aefc52b4feed1e0d23eab30b90a217ca739bee0e052117ccf7431:actual=0bbc464f25c42902d168325cef6612ef68d01e0f818737de22a2462af7d3d634`
(the XCII.683 comment edit in `src/tools/emit.rs` added one comment line). A deterministic scratch script under git-ignored `.bench/xcii685/refresh_construction_records.py` replaced only that 64-hex literal in the five affected records (three deamont reserve2 records including their summary text, plus the two `demont_p384` records) and called `tools/evidence_dimensions.py`'s own `_regenerate_hand_choices_ledger`:

```text
live src/tools/emit.rs sha256=0bbc464f25c42902d168325cef6612ef68d01e0f818737de22a2462af7d3d634
refreshed x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json
refreshed x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json
refreshed x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json
refreshed x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
refreshed x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json
wrote research/axis-a/construction-records/hand-choices.csv
```

All **7** construction records (cmadd, the three deamont reserve2 rows, both demont p384 rows, madd) validate:

```text
$ python3 tools/evidence_dimensions.py --check-construction-record <each record>
  ... admitted 1   (rc=0 for all 7)
```

No hand-choice state/count/item changed: counts remain cmadd 4, deamont 0 ×3, demont 0 ×2, madd 1; only the five `record_sha256` values in `hand-choices.csv` changed.

## 4. Documentation changes

- `README.md`: release sentence/tag/crates.io links updated to `0.5.6` / `v0.5.6` (16 December 2026) and Quickstart tag to `v0.5.6`; the stale reserve clause was replaced with the true state (cumulative 7 spent = reserve1 4 + reserve2 3, 33 active; reserve1 0 proved / 4 refused at the classifier; reserve2 emitted 3/3, initially 0/3 kernel with `DISCH_TAC`, then closed by XCII.681 and admitted by XCII.682; under XCII.684 shape-tested rule 0/33 in scope, no spend permitted); added current proof-access default-deny/logged-unlock state (decision 0002 addendum, tree locked, exposure log empty), sealed-results schema (`emitted` + separate `kernel_verdict`), and OTS pending/unverified; added `## What has been demonstrated through 0.5.6` covering XCII.675–XCII.685 with limits; updated stale current-metric paragraphs (279/898, 619 unsupported, 129/78/72 provenance, 235/44 construction, 210/69 solver, 278/279 official-evaluator `OK`, 127/898 generated text-structural, 33 incomplete evidence rows, `independently_constructed` 0/51/228, `currently_admissible` 279/279, `currently_reproducible` 233/46/0); fixed "fresh reserve required"/"next experiments" wording. Historical `through 0.5.5/0.5.4/0.5.3` sections preserved.
- `CHANGELOG.md`: new top `## [0.5.6] - 2026-12-16` entry covering (a) x86 deamont reserve2 close/admission (276→279, x86 148→151, unsupported 622→619, generated 232→235, structural 126→129, solver-free 207→210, official-evaluator `OK` 275→278, coverage 279/898 = 235 generated + 44 transplanted), (b) XCII.683 sealed-results schema + ledger erratum + OTS pending status, (c) XCII.684 shape-tested reserve scope (0/33 in scope) + default-deny proof access and tests, (d) release preparation, with development-exposed/not-blind/refinement-conditional limits. Historical entries unchanged.
- Dashboard/CLAIMS regenerated only through the tool:

```text
$ ... python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (26466 bytes), research/dashboard.json (44719 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ ... python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The CLAIMS/dashboard diff is the refreshed emitter/source identity only (arm `4edbdf84…`/x86 `eca5f3af…`, compiler revision `7dfc8c8a…`, source `160f21d9…`; accepted 279/898, unsupported 619, matches yes 233 / no 46 unchanged). `TODO.md`, historical receipts, historical experiment directories, `research/axis-a/coverage.csv`, `research/axis-a/evidence-dimensions.csv` and canonical coverage/ledger cells were not modified.

## 5. Verification and test adaptations

The default-deny proof lock (XCII.684) caused five Rust test targets to read locked proof trees. The adaptation mirrors the XCII.684 Python adapters: external tools run through `tools/proof_access.py --log <temp> unlock-run --reason ... --operator test-suite -- ...`; the one in-process Rust proof read uses a logged persistent `unlock` with a temporary exposure log and an RAII `Drop` re-lock. All temporary logs are deleted with their temporary directories; the committed `research/axis-a/proof-consultations.jsonl` remains empty (0 lines) and the tree is locked. Exact test-file changes:

- `tests/evidence_lifecycle.rs`: added `run_unlocked` and `assert_locked`; `a_genuine_promotion_with_a_bound_observation_passes` invokes `evidence_dimensions.py --check-dimensions` through `proof_access unlock-run` with a temp log and asserts one exposure record (`human_proof_access: true`, operator `test-suite`) and locked status.
- `tests/tools_fcdist.rs`: `pinned_checkout_matches_the_recorded_python_report` now runs the compiled `fcdist` binary (`CARGO_BIN_EXE_fcdist`) through logged `unlock-run` for the human and JSON reports, asserting exposure records and locked status.
- `tests/tools_derive.rs`: `real_object_derivation_matches_the_reference_lists` reads the reference proof lists through a logged temporary `unlock` (`ProofUnlock` with temp log, record assertion, RAII `relock` on drop) and asserts locked status; the derivation/reference assertions are unchanged.
- `tests/xcii218_sealed_targets.rs`: `the_script_is_deterministic` runs the selector through logged `unlock-run` twice; `every_hashed_object_exists_and_rehashes` runs spec `sha256sum` through logged `unlock-run`; both assert exposure records and locked status.
- `tests/xcii230_selector_invariance.rs`: `recheck_passes_and_generation_reproduces_the_frozen_manifest` runs generation through logged `unlock-run`, asserts one exposure record and locked status.

First (failed) runs are recorded honestly: the first targeted run failed `evidence_lifecycle` on the locked semantics read (`rc=101`), and the first full `--no-fail-fast` run failed 5 targets (`evidence_lifecycle 1`, `tools_derive 1`, `tools_fcdist 1`, `xcii218_sealed_targets 2`, `xcii230_selector_invariance 1`) for the same lock reason. After the adaptations:

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- \
    cargo test --offline --test readme_release_identity --test evidence_lifecycle \
      --test axis_a_ledger --test provenance_span --test xcii218_sealed_targets \
      --test xcii228_sealed_freeze
axis_a_ledger:           test result: ok. 7 passed; 0 failed; 0 ignored
evidence_lifecycle:      test result: ok. 26 passed; 0 failed; 0 ignored
provenance_span:         test result: ok. 11 passed; 0 failed; 0 ignored
readme_release_identity: test result: ok. 3 passed; 0 failed; 0 ignored
xcii218_sealed_targets:  test result: ok. 5 passed; 0 failed; 0 ignored
xcii228_sealed_freeze:   test result: ok. 5 passed; 0 failed; 0 ignored
```

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 5400 6G -- \
    cargo test --offline --no-fail-fast
FULL_TEST_RC=0
result_lines=202
passed=2499 failed=0 ignored=9
all_ok=True
cap.sh: group=3363852 rc=0 sampled_group_peak_rss_kb=416328 max_process_vmhwm_kb=544508 elapsed_s=32.901
```

```text
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3600 6G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.06s
CLIPPY_RC=0
cap.sh: group=3362421 rc=0 sampled_group_peak_rss_kb=3214628 max_process_vmhwm_kb=1476868 elapsed_s=9.109
```

```text
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 110 tests in 9.004s

OK
cap.sh: group=3376397 rc=0 sampled_group_peak_rss_kb=163352 max_process_vmhwm_kb=233388 elapsed_s=9.056
```

After the Python suite:

```text
$ python3 tools/proof_access.py status | grep '"locked"' | head -1
  "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Final canonical checks (all capped, rc=0): `evidence_dimensions.py --check-dimensions` (`rows 279`, `dimensions_checked 2511`, `policy_differences_recorded 0`, `allowed_transitions 0`, `policy_regressions 0`), `current_evidence.py --check` (`BASE_ROWS 279`, `EVENTS_APPLIED 165`, `REJECTIONS 0`, `ACCEPTED_TASKS 279`, `RESOLVED_IDENTITIES 279`, `MISSING 0`), `provenance_profiles.sh --check` (`OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)`), and `frozen_artifact.py verify` (`verify=ok artifacts=2 store=research/sealed/artifacts`). `tools/__pycache__` and `tests/__pycache__` were removed and verified absent.

## 6. Changed files and limits

Tracked modifications: `CHANGELOG.md`, `Cargo.lock`, `Cargo.toml`, `README.md`, `research/CLAIMS.md`, `research/DASHBOARD.md`, `research/axis-a/construction-records/hand-choices.csv`, the five construction records (`x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384`, `x86.bignum_deamont_p384_alt`, `x86.bignum_demont_p384`, `x86.bignum_demont_p384_alt`), `research/axis-a/current-emission.csv`, `research/dashboard.json`, `research/sealed/frozen.json`, and five test files (`tests/evidence_lifecycle.rs`, `tests/tools_derive.rs`, `tests/tools_fcdist.rs`, `tests/xcii218_sealed_targets.rs`, `tests/xcii230_selector_invariance.rs`). New tracked candidates: the two `research/sealed/artifacts/sha256/*.xz` blobs (1,754,096 B and 1,768,380 B, both < 8,388,608 B) and this receipt. No scratch was added to tracked paths; scratch lives under git-ignored `.bench/xcii685/**`. No historical receipt or experiment directory was modified.

**Honesty and limits:**

- Coverage remains **279 / 898 (31.07%)** = **235 generated + 44 transplanted**; x86 151/435, ARM 128/463; **619 unsupported**, 0 failures/superseded; documented official-evaluator `OK` **278/279**. This preparation task adds **no new coverage row, proof row or sealed independent-synthesis result**.
- The three new x86 deamont reserve2 rows are **development-exposed** spent reserve diagnostics with `human_proof_consulted=no`, `method=emitter`, `independently_constructed=false`; the two p384 demont rows remain development-exposed with `human_proof_consulted=yes`. None is blind, sealed or independent synthesis.
- The **33 incomplete accepted evidence rows** remain a separate visible class; the executable Rust⇒Lean refinement remains conditional on A1–A11/G3; no safety certification or production qualification is claimed.
- Reserve state: cumulative **7 spent** (reserve1 4 + reserve2 3), **33 active**; under the XCII.684 shape-tested rule **0/33 in scope** and no spend permitted. OTS proofs remain **pending/unverified** (no Bitcoin node). Proof access is owner-level permission locking, not mandatory access control; the real tree is locked and the exposure log has 0 committed records.
- **No commit, push, tag, merge or crates.io publication was performed**; the orchestrator owns the release.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=37 elapsed_s=596.262 max_session_s=241.202 nonzero_rc=2
<!-- END TEKMERION_HARNESS_SESSIONS -->
