# T11.139.36 — Instrumentation anchor unit-test validation (capped attempt, then compliant-window pass)

- **Date:** 2026-12-27 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`; capped attempt
  at commit `043e9bdff3cf4775a399b1405131d2e87dae16b0`, compliant-window rerun
  at HEAD `4df2b589430067f529b8620a8f7996b1a6bc585f`.
- **Scope:** measurement-only validation of the 7 unit tests in
  `src/tools/tomont_memory_diagnosis.rs` (`tools::tomont_memory_diagnosis::tests`),
  which include `cmul_mem_stage_instrumentation_anchors_and_markers`. No engine,
  bridge, admission, coverage, ledger, sealed or frozen file was modified. No
  commit or push. No protected/sealed target, query, answer or proof was read,
  and no official evaluator was run. The two pre-existing untracked files were
  not touched.
- **Measurements:**
  `research/receipts/t11_139_instrumentation_anchor_validation_measurements/`
  (prior capped attempt: `free_before_cargo_libtest5g.txt`,
  `cargo_libtest5g.out`, `anchor_check.out`, `freeze_verify.out`, largest
  72,167 bytes; compliant-window rerun: `free_before_cargo_libtest16g.txt`,
  `cargo_libtest16g.out`, `anchor_check_compliant.out`,
  `freeze_verify_compliant.out`, largest 70,230 bytes).

## 0. Status summary

- **Acceptance condition (test output + receipt) is met** by the
  compliant-window rerun in §6: `test result: ok. 7 passed; 0 failed; ...`
  under a 16 GiB cap with `rc=0`.
- The earlier capped attempt (§1) is preserved verbatim below as an honest
  capped result; it is superseded by §6, not deleted.

## 1. Capped attempt (superseded; preserved as recorded)

**The unit-test rebuild did not complete; the 5 GiB cap fired again.** No
`test result:` line was produced, so at that time the acceptance condition
("test output + receipt") was **not** met. This is recorded as a capped
result, not a pass, and no retry at a higher cap was attempted in that window.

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

## 5. Lints, index and blob sizes (capped-attempt window)

```text
TODO.md = 99390 bytes (limit 100000)
todo_lint: OK TODO.md=99390 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Largest new/changed file: `research/todo-index.json` 2,176,155 bytes; largest
measurement capture: `cargo_libtest5g.out` 72,167 bytes; receipt 5,179 bytes.
All are below the 8,388,608-byte limit. Scratch `.bench/t11_139_36` deleted.

## 6. Compliant-window rerun (HEAD `4df2b589430067f529b8620a8f7996b1a6bc585f`)

After the host restart opened the compliant window, the same measurement-only
invocation was run once at a 16 GiB cap. No source file was modified.

Host memory before the run (`free -g`, saved to
`free_before_cargo_libtest16g.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          12         105           0           8         112
Swap:            125           0         125
```

Single heavy run (one at a time; `CARGO_INCREMENTAL=0`, 16 GiB cap, 1200 s
timeout; 3x preflight needs 48 GiB and the host had 112 GiB available, then
110 GiB when cap.sh re-read it):

```text
CARGO_INCREMENTAL=0 tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --lib -- tomont_memory_diagnosis

cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=110 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
...
running 7 tests
test tools::tomont_memory_diagnosis::tests::cmul_mem_stage_instrumentation_anchors_and_markers ... ok
test tools::tomont_memory_diagnosis::tests::compile_policy_appends_to_existing ... ok
test tools::tomont_memory_diagnosis::tests::find_sim_matches_is_utf8_byte_safe ... ok
test tools::tomont_memory_diagnosis::tests::parses_mem_stage_lines ... ok
test tools::tomont_memory_diagnosis::tests::parses_tek_lines ... ok
test tools::tomont_memory_diagnosis::tests::rss_stage_attribution_splits_at_boundary ... ok
test tools::tomont_memory_diagnosis::tests::tree_counters_from_markers_are_derived_not_invented ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 1379 filtered out; finished in 0.01s

cap.sh: group=6162 rc=0 sampled_group_peak_rss_kb=6640232 max_process_vmhwm_kb=6756928 elapsed_s=117.218
```

The command exited `0`. Peak group RSS was 6,640,232 KiB (~6.33 GiB) and the
highest per-process high-water mark was 6,756,928 KiB (~6.44 GiB), so the
choice of a 16 GiB cap (decision 0010 default, within the <=16G rule) left
headroom; the prior 5 GiB cap-fire (peak 4,312,256 KiB at RLIMIT_AS 5 GiB)
and this peak show that a 5-6 GiB cap would not have sufficed.

Independent anchor recheck (Perl script, no Python), exit `0`, saved to
`anchor_check_compliant.out`:

```text
perl research/receipts/t11_139_cmul_quotient_invariant_measurements/anchor_check.pl
anchors_patch_pairs=38 checks_ok=45 checks_bad=0
```

Freeze verification, exit `0`, saved to `freeze_verify_compliant.out`:

```text
target/debug/freeze_sealed_engine --verify --manifest research/sealed/frozen.json
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json

sha256sum research/sealed/frozen.json
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
```

`git status --short --branch` immediately after the run showed the branch line
(`ahead 1226, behind 1170`) and only the two pre-existing untracked files plus
the four new measurement captures above; no tracked file was modified by the
run.

Disclosures for this window: no Python was used for any script, edit, build,
test, measurement or verification; no `.py` file was edited; no version/path
probe was run. One heavy run only, under `tools/cap_cargo.sh` at 16 GiB with a
1200 s timeout, preflight `verdict=allow`, `rc=0`; no cap override and no cap
above 16G. Disk had 138 GiB free (`df -h .`). No protected/sealed target,
query, answer or proof was read, no frozen or engine file was edited, and no
official evaluator was run.

Lints, index and blob sizes for the compliant window (all exit `0`; outputs
saved beside the measurements as `todo_index_compliant.out`,
`receipt_lint_compliant.out`, `todo_lint_compliant.out`):

```text
target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2176155 B) and research/todo-index.md (1306351 B); total=3689 open=2075 done=1614 active=120 open_backlog=1955 archive=1614

target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

target/debug/todo_lint --root .
todo_lint: OK TODO.md=99980 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

Largest new/changed files: `research/todo-index.json` 2,176,155 bytes
(unchanged content — the index does not hash progress sub-lines),
`research/todo-index.md` 1,306,351 bytes, `TODO.md` 99,980 bytes (limit
100,000), `cargo_libtest16g.out` 70,230 bytes, this receipt 9,717 bytes before
this paragraph. All are below the 8,388,608-byte limit. No scratch directory
was created in this window; the git-ignored `.bench/` held only its pre-existing
heavy-session lock file. `git status --short --branch` after the edits shows
only: modified `TODO.md` and this receipt, plus the new measurement captures
and the two pre-existing untracked files (roadmap and 23 MB
`rust_tests_fallback.out`), which were not touched.
