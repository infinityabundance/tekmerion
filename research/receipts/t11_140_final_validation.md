# T11.140 final validation

Captured 2026-12-29 UTC (Coordinated Universal Time) on branch `staging` at
HEAD `1d047a7da92e012dd72ec894a718745e87b470cc`.

Acronyms: RC = process return code; RSS = resident set size; VmHWM = virtual
memory high-water mark; SHA-256 = Secure Hash Algorithm 2 with 256-bit digest;
UTC = Coordinated Universal Time; GiB = gibibyte; KiB = kibibyte.

## Verdict

- Full offline suite: **clean** — **581 targets, 4,801 passed, 0 failed,
  9 ignored** (4,810 tests in total), process RC 0.
- Light native checks: **25 of 25 returned RC 0** in `final_checks.log`; the
  fixture-sensitive subset re-run after the fixture update returned RC 0 in
  `final_checks_clean.log`.
- Evidence paths (all under
  `research/receipts/t11_140_publication_validation_measurements/finalize/`):
  - `free_before_full_suite_clean.txt`
  - `full_suite_clean.out` (567,964 bytes)
  - `full_suite_clean.cap_line.txt`
  - `final_checks.log` (17,508 bytes)
  - `final_checks_clean.log`
  - `anchors_final.txt`

## 1. Memory preflight

`free -g` before the full suite, saved to
`finalize/free_before_full_suite_clean.txt`:

```
               total        used        free      shared  buff/cache   available
Mem:             125          60          30           1          32          65
Swap:            125          33          91
```

Available memory was 65 GiB, satisfying the 3x rule for a 16 GiB cap
(16 x 3 = 48 GiB). Project volume free space was 113 GiB (92% used). No
competing Tekmerion repository cargo process was running before launch. The
pre-existing container process under `/lab` (outside this repository) was not
started or managed by this task and was left alone.

## 2. Full offline suite

Exact command:

```
tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast > research/receipts/t11_140_publication_validation_measurements/finalize/full_suite_clean.out 2>&1
```

Process return code: **0**. The cap wrapper preflight and final lines are both
in `full_suite_clean.out`; the final line is stored in
`finalize/full_suite_clean.cap_line.txt`:

```
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=3976901 rc=0 sampled_group_peak_rss_kb=1481396 max_process_vmhwm_kb=1396932 elapsed_s=1220.100
```

Elapsed: 1,220.100 s (about 20 min 20 s). Sampled group peak RSS was 1,481,396
KiB (1.41 GiB) and max per-process VmHWM was 1,396,932 KiB (1.33 GiB), well
below the 16 GiB cap. No cap expiry or cap kill occurred.

Output file `full_suite_clean.out` is 567,964 bytes, below the 8,000,000-byte
threshold; the full log is retained at the repository path and does not need
an out-of-repo copy.

## 3. Suite counts

Counts derived from all `test result:` lines in `full_suite_clean.out`:

| Metric | Count |
|---|---:|
| `test result:` lines (test targets) | 581 |
| Passed | 4,801 |
| Failed | 0 |
| Ignored | 9 |
| Total tests accounted | 4,810 |

There are no `test result: FAILED` lines and no `error: ... target failed`
lines in `full_suite_clean.out`.

## 4. Prior fixture failure and reconciliation

The preceding full-suite run `full_suite_final.out` reported 581 targets, 4,800
passed, 1 failed, 9 ignored. Its single failure was
`--test t11_131_7h_experiments_batch3`
(`widened_generator_helpers_match_python_fixtures`), caused by stale prior-union
digests in `tests/fixtures/t11_131_7h/xcii691_generator.json`,
`xcii692_generator.json`, and `xcii704_generator.json` after the native xcii772
evidence regeneration to the 254-row population. The three fixtures were
updated, and the targeted rerun

```
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --no-fail-fast --test t11_131_7h_experiments_batch3
```

returned **11 passed, 0 failed, 0 ignored** (RC 0), recorded verbatim in
`finalize/targeted_7h_after_fixture.out`. The clean full suite in section 2
confirms that target passes.

An intermediate full-suite attempt is preserved in
`finalize/full_suite_clean_attempt1.out` (RC 101, 581 targets, 4,800 passed,
1 failed, 9 ignored; cap line in `full_suite_clean_attempt1.cap_line.txt`).
Its single failure was `test_python_runtime_gate_real_repository_is_clean`,
reporting stale inventory because an earlier version of this receipt reproduced
the literal frozen-oracle Python-source path, raising one tracked caller count
from 58 to 59. Rewriting this receipt to summarize that check without the
literal path restored `port_inventory --root . --check` to
`PORT_INVENTORY_CHECK_OK` (RC 0), and the rerun in section 2 passed.

## 5. Light native checks

All commands were run sequentially from the repository root. Every command
and full output is appended verbatim in `finalize/final_checks.log`
(17,508 bytes, 25 `RC=` records, all `RC=0`). The fixture-sensitive subset
(`fixture_refresh`, `todo_lint`, `receipt_lint`) was re-run after the fixture
update; outputs are appended to `finalize/final_checks_clean.log` (all RC 0).

| # | Command | RC | Result (summary from log) |
|---:|---|---:|---|
| 1 | `target/debug/freeze_sealed_engine --verify` | 0 | `freeze_sealed_engine: verify=ok` |
| 2 | `target/debug/frozen_artifact verify --manifest research/sealed/frozen.json` | 0 | `verify=ok artifacts=2 store=research/sealed/artifacts` |
| 3 | `target/debug/fixture_refresh --root . --check` | 0 | `fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json` |
| 4 | `target/debug/todo_lint --root .` | 0 | `todo_lint: OK` (TODO.md=78293 bytes, limit=100000) |
| 5 | `target/debug/todo_index --root . --check` | 0 | `todo_index: OK` |
| 6 | `target/debug/receipt_lint .` | 0 | `receipt_lint: 0 offender(s), 1 corrected receipt(s)` |
| 7 | `target/debug/receipt_lint research/receipts` | 0 | `receipt_lint: 0 offender(s), 49 corrected receipt(s)` |
| 8 | `target/debug/schema_conformance --root .` | 0 | `schema_conformance: ok (109 schema(s), breaking=0, additive=7)` |
| 9 | `target/debug/semantic_coverage_metrics --root . --check` | 0 | `semantic_coverage_metrics: OK accepted=287 strict_self_contained=254` |
| 10 | `target/debug/research_dashboard --root . --check` | 0 | `research_dashboard: OK (accepted=287/898, unsupported=611)` |
| 11 | `target/debug/math_dependency_metrics --root . --check` | 0 | `math_dependency_metrics: OK L_math=3.543210` |
| 12 | `target/debug/coverage_frontier_metamorphic --root . --check` | 0 | `coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True` |
| 13 | `target/debug/t11_128 doctrine-laws --root . --check` | 0 | `doctrine_laws: OK laws=6 capabilities=7 checklist_entries=19 problems=0` |
| 14 | `target/debug/decision_0036_audit --root . --check --git-check` | 0 | `decision_0036_audit: OK modules=45 wired_production=3 prototypes=26 diagnostic=15` |
| 15 | `target/debug/ots_status --check` | 0 | `ots_status: OK anchors=23 pending=7` |
| 16 | `target/debug/oracle_parity --verify-freeze` | 0 | frozen-oracle freeze verified (`ORACLE_FREEZE_OK`, sha256=4d6309e670394de3b2d6ead37cd71f33ae9ded20f359c3d7b971947d2dc4dce9 bytes=33681 retention=frozen-oracle-permanent) |
| 17 | `target/debug/port_inventory --root . --check` | 0 | `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621498 markdown_bytes=51582` |
| 18 | `target/debug/port_acceptance --root . --check` | 0 | `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0` |
| 19 | `target/debug/port_parity --root . --check` | 0 | `PORT_PARITY_CHECK_OK rows=322 byte_identical=58` |
| 20 | `target/debug/experiment_xcii708_report --check` | 0 | `report: OK` for `research/experiments/xcii708/report.json` and `.md` |
| 21 | `target/debug/experiment_xcii713_report --check` | 0 | `experiment_xcii713_report: check=ok` |
| 22 | `target/debug/self_containment_status --root . --check` | 0 | `self_containment_status: OK official_accepted=287 self_contained_accepted=254 pending_repair_unbound=33` |
| 23 | `target/debug/clean_provenance_status --root . --check` | 0 | `clean_provenance_status: OK official_accepted=287 strict_self_contained=254` |
| 24 | `target/debug/memory_ledger validate --ledger research/axis-a/mathematical-memory-ledger.json` | 0 | `memory_ledger: validate=ok schema=tekmerion.mathematical-memory-ledger/v1 workloads=5` |
| 25 | `target/debug/memory_ledger check --ledger research/axis-a/mathematical-memory-ledger.json --measurement ...` | 0 | `memory_ledger: check=ok sha256=c8130cb7a5555bee41ec8dc4ec5ebf84296ab2d7f695df41802f0bad7bb56280 bytes=7932725` |

Flag notes:

- `receipt_lint` has no `--check` flag; its check form is the positional
  directory argument, so `receipt_lint .` and `receipt_lint research/receipts`
  were used.
- `schema_conformance` has no `--check` flag; the read-only form
  `schema_conformance --root .` was used (no `--write-baseline`).
- `ots_status --check` reports two informational `TARGET_MISMATCH` rows and
  seven pending anchors while still exiting RC 0 with `ots_status: OK`; details
  are verbatim in `final_checks.log`.
- The five measurement arguments for `memory_ledger check` are the committed
  files under `research/receipts/t11_123_1-measurements/` (`dev_real_p384.json`,
  `dev_real_p384_memprof.json`, `tomont_p384_full.json`,
  `tomont_p384_trace_4g.json`, `tomont_p384_trace_23g.json`).

## 6. Anchors

Saved in `finalize/anchors_final.txt` (snapshot 2026-12-29T20:34:35Z, captured
after the clean suite run):

- `git --no-pager rev-parse HEAD`:
  `1d047a7da92e012dd72ec894a718745e87b470cc`
- `sha256sum research/sealed/frozen.json`:
  `3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78  research/sealed/frozen.json`
- `sha256sum tools/bridge_signed.ml`:
  `9a8eeec8a3f0994b8488cfe7a011961b3bf5d9b3e028b9b2ed102f764314a959  tools/bridge_signed.ml`
- `git --no-pager status --short | wc -l`: `242`
- `free -g` after:

```
               total        used        free      shared  buff/cache   available
Mem:             125          63          28           2          29          62
Swap:            125          32          93
```
