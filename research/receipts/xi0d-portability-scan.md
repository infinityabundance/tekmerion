# Receipt — XI.0d: portability scan with a firing control

- **Date:** 2026-11-30
- **Scanner:** `tests/portability_scan.rs` (runs as part of `cargo test`, so CI).
- **Scope:** executable and configuration files — `src/`, `tools/`, `tests/`, `trace/`,
  `.github/`, `Cargo.toml`. Patterns: `/mnt/`, `/home/`, `C:\`, `D:\`, `E:\`.
- **Excluded by design:** `tests/fixtures/` (records bench input verbatim) and `research/`
  (receipts quote the commands actually run, including their paths).

## The firing control

`planted_absolute_path_is_flagged` proves each pattern is detected (`/mnt/elsewhere`,
`/home/someone`, `C:\work`) and that relative paths (`$HOME/.elan`, `.bench/…`) are not. The
repository test `repository_executable_files_carry_no_absolute_paths` then requires **zero**
findings in scope, so a planted absolute path fails `cargo test` and therefore CI.

```
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test portability_scan
running 2 tests
test planted_absolute_path_is_flagged ... ok
test repository_executable_files_carry_no_absolute_paths ... ok
test result: ok. 2 passed; 0 failed
```

## Leaks found and fixed

The scan found five real leaks, all now fixed by deriving the repository root from the script
location or by using a portable default:

| file | before | after |
|---|---|---|
| `src/tools/freeze.rs` | default cadical `"/home/one/.elan/…/cadical"` | `PathBuf::from("cadical")` (resolved from PATH; callers may override) |
| `tests/ix89/build_receipt_json.sh` | `ROOT=/mnt/1tb_kingston/Tekmerion` | `SCRIPT_DIR` + `ROOT="$SCRIPT_DIR/../.."` |
| `tests/ix89/run_human.sh` | `ROOT=/mnt/…`, `/home/one/.local/bin/opam`, `/home/one/.elan/…` | `SCRIPT_DIR` root, `command -v opam` fallback, `${ELAN_HOME:-$HOME/.elan}` |
| `tools/compare_checkers.sh` | `ROOT=/mnt/…`; comment names `/home/one` | `SCRIPT_DIR/..`; comment uses `$HOME` |
| `tools/export_proof_objects.sh` | `ROOT=/mnt/…` | `SCRIPT_DIR/..` |

## Verification

```
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
$ tools/cap.sh --timeout 1500 12G -- cargo test --offline
```

Every test binary reported `ok`; no failures. `cargo test --test tools_emit` was also run on its
own after a separate change was reverted (see below).

## A change that was reverted

A message-only improvement to `tools/csat_lib.ml` (distinguishing cadical exit 127/10) was written
and then reverted: that file is inlined into every generated answer, and the edit moved all 30
answer fixtures (observed as `arm_answers_are_byte_identical` failing at byte 30047). The answer
fixtures are now byte-identical again. The dependency is recorded in
`v7-v8-measurement-honesty.md`.
