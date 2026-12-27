# T11.139.36 — Instrumentation anchor unit-test validation attempt (capped)

- **Date:** 2026-12-27 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, commit
  `043e9bdff3cf4775a399b1405131d2e87dae16b0`.
- **Scope:** measurement-only validation of the 7 unit tests in
  `src/tools/tomont_memory_diagnosis.rs` (`tools::tomont_memory_diagnosis::tests`),
  which include `cmul_mem_stage_instrumentation_anchors_and_markers`. No engine,
  bridge, admission, coverage, ledger, sealed or frozen file was modified. No
  commit or push. No protected/sealed target, query, answer or proof was read,
  and no official evaluator was run. The two pre-existing untracked files were
  not touched.
- **Measurements:**
  `research/receipts/t11_139_instrumentation_anchor_validation_measurements/`
  (`free_before_cargo_libtest5g.txt`, `cargo_libtest5g.out`,
  `anchor_check.out`, `freeze_verify.out`; largest 72,167 bytes).

## 1. Outcome

**The unit-test rebuild did not complete; the 5 GiB cap fired again.** No
`test result:` line was produced, so the acceptance condition ("test output +
receipt") is **not** met. This is recorded as a capped result, not a pass, and
no retry at a higher cap was attempted.

Command (single heavy run, one at a time, host available memory 16 GiB, so the
3x preflight for 5 GiB passed):

```text
free -g (before):
               total        used        free      shared  buff/cache   available
Mem:             125         108          13           0           4          16
Swap:            125         103          21

CARGO_INCREMENTAL=0 tools/cap_cargo.sh --timeout 1800 5G -- cargo test --offline --lib -- tomont_memory_diagnosis

cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=16 requested_cap_kb=5242880 required_available_kb=15728640 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
memory allocation of 870912 bytes failed
stack backtrace:
...
error: could not compile `tekmerion` (lib test); 266 warnings emitted
  process didn't exit successfully: `.../rustc --crate-name tekmerion ... --test ...` (signal: 6, SIGABRT: process abort signal)
cap.sh: group=3516706 rc=101 sampled_group_peak_rss_kb=4312256 max_process_vmhwm_kb=4284776 elapsed_s=104.570
```

The failure is in the single `rustc` lib-test compilation process: peak
`max_process_vmhwm_kb=4284776` (~4.31 GiB RSS) while its address space hit the
5 GiB `RLIMIT_AS` cap and aborted. The test binary was never linked or run; no
test counts exist.

## 2. Independent anchor check (re-run)

Re-executed the unchanged measurement script with Perl (no Python):

```text
perl research/receipts/t11_139_cmul_quotient_invariant_measurements/anchor_check.pl
anchors_patch_pairs=38 checks_ok=45 checks_bad=0
```

This confirms the 45/45 anchor corroboration from T11.139.28 still holds against
`cmul_p256_emitted_new.tactic`; it is not a substitute for the Rust unit test.

## 3. Freeze and repository state

```text
target/debug/freeze_sealed_engine --verify --manifest research/sealed/frozen.json
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json

sha256sum research/sealed/frozen.json
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
```

`git status --short --branch` before this receipt showed only the two
pre-existing untracked files and no tracked changes; the freeze digest is
unchanged at `4d3458d8…`.

## 4. Disclosures and remaining blocker

- **Python:** no Python was used for any script, edit, build, test, measurement
  or verification; no `.py` file was edited; no version/path probe was run.
  Only bash, cargo/rustc, `target/debug/freeze_sealed_engine`, native lint/index
  binaries, and the existing Perl `anchor_check.pl` were run.
- **Resources:** one heavy run only, under `tools/cap_cargo.sh` with a 5 GiB cap
  and 1800 s timeout; disk had 138 GiB free. No cap override, no cap above 16G.
  The git-ignored scratch `.bench/t11_139_36` was cleaned after copying the
  measurement captures.
- **Remaining blocker:** the `tekmerion` lib-test `rustc` process requires more
  than the 5 GiB `RLIMIT_AS` cap (it aborted after ~4.31 GiB RSS; the prior
  T11.139.28 attempt aborted at ~4.24 GiB). The 3x preflight permits only a
  5 GiB cap at 16 GiB available; a larger cap (at least 6 GiB, requiring >=18
  GiB available) or a host with enough available memory for a compliant larger
  cap is needed. Per the brief, no higher-cap retry was attempted silently.

## 5. Lints, index and blob sizes

```text
TODO.md = 99390 bytes (limit 100000)
todo_lint: OK TODO.md=99390 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Largest new/changed file: `research/todo-index.json` 2,176,155 bytes; largest
measurement capture: `cargo_libtest5g.out` 72,167 bytes; receipt 5,179 bytes.
All are below the 8,388,608-byte limit. Scratch `.bench/t11_139_36` deleted.
