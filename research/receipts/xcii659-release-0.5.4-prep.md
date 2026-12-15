# XCII.659 — 0.5.4 release candidate preparation and suite/documentation consistency

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / dispatch HEAD:** `staging` at `cd52c9a` (`T11.106.8 done`); working tree clean at dispatch.
- **No commit, push, tag, merge, branch switch or publication was performed.** The orchestrator owns
  git and crates.io. No network was used.
- **Scope outcomes:** ENV_VARS source-match fix; refreshed 274-row emission census and evidence
  dimensions; version 0.5.3 → 0.5.4 and README/CHANGELOG; tool-regenerated dashboard/CLAIMS;
  release build and deterministic refreeze with content-addressed artifacts; targeted and full
  test runs; clippy; final diff/blob/size audit. No canonical coverage/evidence/ledger cell was
  edited by hand, and no historical receipt was modified.

## 0. Resource record

Before work:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          35          67           0          23          90
Swap:            125          71          53
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.3T   26G  98% /mnt/1tb_kingston
```

Available RAM was 90 GiB (≥ 3 × 12G = 36 GiB) and disk free was 26 GB (≥ 3 GB). Every
cargo/test/clippy/release command ran through `tools/cap.sh` with the 12G cap, one heavy command
at a time; no cap fired.

**Disk event during the first full-suite attempt.** `target/debug` had accumulated 188 GB
(154 GB stale `deps`, 33 GB `incremental`), so the first `cargo test --offline` failed while
linking with `No space left on device` / `ld terminated with signal 7 [Bus error]` when the
partition reached 312 MB free. The git-ignored debug build cache
(`target/debug/{deps,incremental,examples,build}`) was cleared, keeping `target/release`; disk
returned to 183 GB free and the full suite was re-run successfully (see §5). No tracked file was
affected.

Final resource check after all runs:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          26          70           0          29          99
Swap:            125          83          41
/dev/nvme0n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

Note for the harness-accounting rule (XCII.654b): `TEKMERION_CAP_LEDGER` was not exported for
this round, so there is no JSONL session ledger/footer for this receipt; the `elapsed_s=` field
from each `cap.sh` summary is quoted verbatim below. This is recorded as a limitation, not
back-filled.

## 1. Config fix — `TEKMERION_CERT_TRACE`

`TEKMERION_CERT_TRACE` is read at `src/tools/emit.rs:18464` (`std::env::var_os`) but was absent
from `ENV_VARS` / `ALL_ENV_VARS` in `src/tools/config.rs`. It was added in sorted position to both
lists, and the `sample()` test fixture was updated to include it (the only test expectation moved
because of the added env variable; no test was weakened).

Config unit test (verbatim):

```text
tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib tools::config::tests
running 7 tests
test tools::config::tests::an_incomplete_or_over_complete_set_is_refused ... ok
test tools::config::tests::describe_prints_unset_and_the_flags ... ok
test tools::config::tests::verify_against_accepts_a_match_and_names_a_mismatch ... ok
test tools::config::tests::render_json_round_trips_the_declared_set ... ok
test tools::config::tests::declared_bridge_vars_match_the_bridge ... ok
test tools::config::tests::declared_test_vars_match_the_recorder ... ok
test tools::config::tests::declared_binary_vars_match_the_source ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.03s
cap.sh: group=259135 rc=0 sampled_group_peak_rss_kb=4378548 max_process_vmhwm_kb=4763748 elapsed_s=71.147
```

The config change is included in the emitter source identity and in the refrozen engine metadata.

## 2. Emission census and evidence dimensions refresh

A copy of the pre-refresh census was kept at `/tmp/xcii659-emission-before.csv`, and the 274 task
ids were extracted in order to `/tmp/xcii659-tasks.txt`.

Debug emitters were rebuilt and the census was run with the sanctioned tool (exact command):

```text
tools/cap.sh --timeout 1800 12G -- cargo build --offline
Finished `dev` profile [unoptimized + debuginfo] target(s) in 17.02s
cap.sh: group=261089 rc=0 sampled_group_peak_rss_kb=6284440 max_process_vmhwm_kb=3666248 elapsed_s=17.050

tools/cap.sh --timeout 3600 12G -- python3 tools/emission_census.py \
  --tasks-file /tmp/xcii659-tasks.txt \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=274
cap.sh: group=262875 rc=0 sampled_group_peak_rss_kb=336292 max_process_vmhwm_kb=191308 elapsed_s=273.498
```

The census was re-run after the 0.5.4 version bump (because `emitter_source_sha256` hashes
`Cargo.toml`/`Cargo.lock` and `src/**/*.rs`) with debug emitters rebuilt first; the command form
was identical (cap rows `group=274032 … elapsed_s=24.200` for `cargo build --offline`,
`group=276110 … elapsed_s=272.590` for the census).

Diff summary versus `/tmp/xcii659-emission-before.csv` (final run):

| column | rows changed (of 274) |
|---|---:|
| `task` | 0 |
| `emission_path` | 0 |
| `emitted_sha256` | 0 |
| `audit_sha256` | 0 |
| `matches` | 0 |
| `command` | 0 |
| `compiler_revision` | 274 |
| `emitter_sha256` | 274 |
| `emitter_bytes_sha256` | 274 |
| `emitter_source_sha256` | 274 |

Non-identity changes: **0**. `matches`: **yes 228 / no 46** (unchanged). Final identity values:
`compiler_revision cd52c9ae79fd036e941b256c2dca1f13b85e3a71`,
`emitter_source_sha256 89ac1d2dee56300feb0faaa3ce8f395d935c3830defe8a3ec0e7b1de7327da1c`;
debug emitter `emitter_sha256`/`emitter_bytes_sha256`: arm
`dc0074fb8505a9897d5eee0af799a258f114a17ca2e32fa7684b8afec2a2d580`, x86
`5c9470065cca79991a4a41e2704532f2bad3d5fc733c45a771dc90d7b7cdd9a2`. No accepted answer or
match flag moved; the earlier pre-version-bump refresh changed the same four columns only
(source `44935bd7…`, emitter `c9db86cb…`/`71b6e0d1…`).

Evidence dimensions (verbatim):

```text
python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 274
  changed 0
  emitter_source_sha256 89ac1d2dee56300feb0faaa3ce8f395d935c3830defe8a3ec0e7b1de7327da1c
rc=0

python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 274
dimensions_checked 2466
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
rc=0
```

`evidence-dimensions.csv` already recorded `yes 228 / no 46 / unknown 0`; the stale regeneration
was caused by the census source identity and now resolves to the test expectation (confirmed by
`evidence_lifecycle` below). Hand-choices ledger did not change; `python3 tools/hand_choices.py`
reports `TOTAL: 5 hand choice(s) across 2 record(s) (5 routine-specific hand-authored texts +
0 still hand-supplied historical items; 17 derived, 5 no longer needed; historical 15 premises +
7 terminal-stitch facts)`.

## 3. Version, docs and generated files

- `Cargo.toml` `[package] version` `0.5.3` → `0.5.4`; `Cargo.lock` `tekmerion` package version
  `0.5.3` → `0.5.4`. No dependency version changed (`git diff` is the two single-line edits;
  `Cargo.lock` sha256 `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d`,
  2392 B). `tools/cap.sh --timeout 1200 12G -- cargo check --offline` finished rc=0.
- `CHANGELOG.md`: new top entry `## [0.5.4] - 2026-12-15` with honest coverage line (unchanged
  **274/898 (30.51%) = 230 generated + 44 transplanted**, ARM 128/463, x86 146/435, provenance
  124/78/72, solver 205/69; 624 unsupported; official-evaluator `OK` counter 273/274) and sections
  for XCII.651 (checker divergence fixes, refinement still conditional on A1–A11/G3), XCII.652
  (typed `highdigits` closure gate, emitted `316f7887…` unchanged), XCII.653 (templated record,
  4 hand-authored texts/decisions, 444-manifest `reachable=no read=no`, absence-of-logs
  limitation), XCII.655 (18/18 emitted, **2/18** kernel-checked; register 0/5, schedule 2/12,
  substitution 0/1), XCII.654/654b (refreeze and automatic harness accounting; session-count
  erratum), XCII.656 (provenance decisions, canonical/Gitea history vs HF mirror, 1,470-pair map,
  OTS pending attestations), XCII.657 (shared committed Montgomery telescope library and widths
  4–9 closure, dev corpus only; reserve spend dashboard status), XCII.658 (literature sweep,
  15 verified sources), and XCII.659 release prep. Historical entries unchanged.
- `README.md`: release lines/tag/crates.io link updated to `0.5.4`/`v0.5.4`; new
  `## What has been demonstrated through 0.5.4` section; current-milestone caveats updated
  (XCII.651 divergences fixed/re-run to zero while executable refinement remains conditional on
  A1–A11/G3; `cmadd` templated + construction record/exposure + held-out mutation 2/18; reserve
  0/4 and RUST-refinement honest status); honest template count notes the cmadd 4-text record;
  next-experiments and quickstart tag updated. Historical `v0.5.3` section preserved; ledger
  counts on README untouched (`274/898`, `624`, bold counts unchanged).
- `research/release-checklist.md` left unchanged: it has no current version literal or digest
  that must be updated (it uses `<version>` and historical gate notes).
- Generated docs regenerated only through the tools:

```text
python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (16261 bytes), research/dashboard.json (30694 bytes), updated research/CLAIMS.md metrics block; accepted=274/898 unsupported=624
rc=0
python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=274/898, unsupported=624; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
python3 tools/test_research_dashboard.py
Ran 11 tests in 3.567s
OK
rc=0
```

The generated diff reflects the refreshed census identity (arm/x86 emitter digests and
`emitter_source_sha256`/`compiler_revision`) and the current `TODO.md` open count (1907 → 1905;
the committed generated state was stale at HEAD). `research/axis-a/evidence-keys.csv` and
`research/axis-a/construction-records/hand-choices.csv` were unchanged.

`python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json` currently reports
`hf_mirror_map: FAIL: research/hf-mirror-map.json differs from the regenerated map` (rc=1), as
expected/noted: the map predates T11.106.7/8 and was not modified here; the orchestrator owns
updating/publishing it during final sync.

## 4. Release build, refreeze and artifacts

```text
tools/cap.sh --timeout 3600 12G -- cargo build --release --offline
Compiling tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
Finished `release` profile [optimized + debuginfo] target(s) in 1m 09s
cap.sh: group=282991 rc=0 sampled_group_peak_rss_kb=3521520 max_process_vmhwm_kb=2201772 elapsed_s=69.749

0be33a62e637d5b08c2b08f233c3a112685c75479965d86b6270a600ecc48dd4  target/release/emit
86893d849346aef270dc2d3c35d2d2e26c9978546da9ecb398d9415c9fdf3ac0  target/release/emit_x86
  5986872 target/release/emit
  6078808 target/release/emit_x86
```

Freeze (run twice, byte-identical):

```text
tools/cap.sh --timeout 600 12G -- python3 tools/freeze_sealed_engine.py   # rc=0, elapsed_s=0.111
tools/cap.sh --timeout 600 12G -- python3 tools/freeze_sealed_engine.py   # rc=0, elapsed_s=0.062
byte_identical=yes
02f6c0eacbef40c7643d057b90d453e38b05a0328de8de28d320ffcdb40b0a97  research/sealed/frozen.json  (5663 B)
cargo_lock: bytes=2392 sha256=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d
engine release; dependency tekmerion 0.5.4
```

`research/sealed/frozen.json` now matches the current `Cargo.lock` (new sha after the version
bump) and the current release binaries. Artifact store/verify (new blobs chmod 644, each < 8 MiB):

```text
python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=0be33a62e637d5b08c2b08f233c3a112685c75479965d86b6270a600ecc48dd4 uncompressed=5986872 stored=1726720 path=research/sealed/artifacts/sha256/0be33a62e637d5b08c2b08f233c3a112685c75479965d86b6270a600ecc48dd4.xz
store: emit_x86 digest=86893d849346aef270dc2d3c35d2d2e26c9978546da9ecb398d9415c9fdf3ac0 uncompressed=6078808 stored=1739168 path=research/sealed/artifacts/sha256/86893d849346aef270dc2d3c35d2d2e26c9978546da9ecb398d9415c9fdf3ac0.xz
store=ok stored=2 total_store_bytes=9981588 budget_bytes=20971520
rc=0

python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=0be33a62e637d5b08c2b08f233c3a112685c75479965d86b6270a600ecc48dd4 bytes=5986872 stored=1726720 path=research/sealed/artifacts/sha256/0be33a62e637d5b08c2b08f233c3a112685c75479965d86b6270a600ecc48dd4.xz
verify: emit_x86 ok digest=86893d849346aef270dc2d3c35d2d2e26c9978546da9ecb398d9415c9fdf3ac0 bytes=6078808 stored=1739168 path=research/sealed/artifacts/sha256/86893d849346aef270dc2d3c35d2d2e26c9978546da9ecb398d9415c9fdf3ac0.xz
verify=ok artifacts=2 store=research/sealed/artifacts
rc=0
```

New artifact files: `0be33a62…xz` 1,726,720 B; `86893d84…xz` 1,739,168 B.

## 5. Tests and clippy (verbatim key results)

```text
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=286148 rc=0 … elapsed_s=91.980

tools/cap.sh --timeout 1200 12G -- cargo test --offline \
  --test readme_release_identity --test xcii218_sealed_targets \
  --test axis_a_ledger --test xcii627_refinement
axis_a_ledger:                test result: ok. 7 passed; 0 failed; 0 ignored
readme_release_identity:      test result: ok. 3 passed; 0 failed; 0 ignored
xcii218_sealed_targets:       test result: ok. 5 passed; 0 failed; 0 ignored
xcii627_refinement:           test result: ok. 2 passed; 0 failed; 0 ignored
cap.sh: group=289665 rc=0 … elapsed_s=7.920

tools/cap.sh --timeout 1800 12G -- cargo test --offline --test evidence_lifecycle
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=290041 rc=0 … elapsed_s=5.194
(including regenerated_dimensions_reproduce_the_hand_guided_row ... ok)

tools/cap.sh --timeout 1800 12G -- cargo test --offline --lib
test result: ok. 1036 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.05s
cap.sh: group=290380 rc=0 … elapsed_s=82.055

tools/cap.sh --timeout 3600 12G -- cargo test --offline --no-fail-fast
targets summed: passed=2479 failed=2 ignored=9
Failure target: provenance_span (9 passed; 2 failed):
  profile_comparison_is_recorded_for_every_accepted_task
    panicked at tests/provenance_span.rs:681: unmeasured tasks cover the rest of the audit
    left: 242, right: 244
  profile_block_matches_fresh_generation_when_measurements_are_present
    committed inference_profiles differs from a fresh generation:
    provenance_profiles: inference_profiles block is stale at key 'coverage'; rerun --write
cargo_rc=101
cap.sh: group=340598 rc=101 … elapsed_s=35.051

tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.99s
cap.sh: group=351077 rc=0 … elapsed_s=10.041
```

**Pre-existing failure detail (not hidden).** Both `provenance_span` failures come from the
committed historical audit block `research/receipts/xcii22-provenance-audit.json`:
`inference_profiles.coverage.accepted = 271`, `unmeasured = 242`, while the append-only audit has
274 task rows (274 − 29 − 1 superseded = 244 expected unmeasured). None of
`tests/provenance_span.rs`, `research/receipts/xcii22-provenance-audit.json`,
`research/receipts/supersession-events.json` or `tools/provenance_profiles.sh` was modified by
this task (they are outside write scope; `--write` would edit a historical receipt and was not
run). These 2 failures are reported as unrelated/pre-existing; every other target is green.

## 6. Final diff, blob-size and honesty audit

Changed tracked files (`git --no-optional-locks diff --stat`): `CHANGELOG.md`, `Cargo.lock`,
`Cargo.toml`, `README.md`, `research/CLAIMS.md`, `research/DASHBOARD.md`,
`research/axis-a/current-emission.csv`, `research/dashboard.json`,
`research/sealed/frozen.json`, `src/tools/config.rs`; new untracked files: the two
`research/sealed/artifacts/sha256/*.xz` blobs above and this receipt. Largest changed/new file is
the 1,739,168-byte artifact blob; no blob exceeds 8,388,608 bytes. `coverage.csv` is unchanged
(898 rows: 274 `official_accepted`, 624 `unsupported`); `evidence-dimensions.csv` is unchanged
(`currently_reproducible` yes 228 / no 46; `currently_admissible` yes 274). No new coverage row,
no new proof row, and no canonical ledger/evidence cell moved.

**Honesty and limits:**

- Coverage remains **274/898 (30.51%)**; no new proof row or sealed independent-synthesis result.
- Rust↔Lean checker language divergences are fixed/re-run to zero (XCII.651), but the executable
  refinement remains **conditional on A1–A11/G3**; no formal Rust-checker soundness is claimed.
- `cmadd` remains `templated`/development-exposed; held-out mutation generality is weak
  (**18/18 emitted, 2/18 kernel-checked**: register 0/5, schedule 2/12, substitution 0/1).
- **No crates.io publication, tag, commit or push was done**; publication is the orchestrator's
  next step.
- `research/hf-mirror-map.json` is stale relative to the current HEAD (check fails); left
  untouched for the orchestrator's final sync.
- Full suite has the two pre-existing `provenance_span` failures described above; no other test
  failure and clippy is clean.

## Addendum (orchestrator verification, same date)

The two `provenance_span` failures reported in §5 were a stale derived
`inference_profiles` block in `research/receipts/xcii22-provenance-audit.json`
(the block still covered 271 accepted / 242 unmeasured rows after the cmadd and
demont_p256 admissions). They were fixed through the sanctioned generator, never
by hand: `tools/provenance_profiles.sh --write` (default measurement path) wrote
`29 measured, 244 unmeasured, 273 accepted`; `--check` returns
`OK: inference_profiles is fresh (29 measured, 244 unmeasured, 273 accepted)`.
`cargo test --offline --test provenance_span` then passed **11/11**.

Full suite re-run after the refresh:

```text
tools/cap.sh --timeout 3600 12G -- cargo test --offline --no-fail-fast
... Doc-tests tekmerion: 8 passed; 0 failed; 1 ignored
cap.sh: group=356677 rc=0 sampled_group_peak_rss_kb=602328 max_process_vmhwm_kb=544164 elapsed_s=31.313
```

All test targets passed; the 9 ignored tests are the pre-existing documented
ignores (the two formerly expected-red xcii228 freeze tests are now active and
passing). The stale `hf-mirror-map` remains an orchestrator publishing step.
