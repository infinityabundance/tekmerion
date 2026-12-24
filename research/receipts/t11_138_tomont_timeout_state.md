# T11.138 — generic bounded timeout-state dump and extended `tomont_p384` run

- **Task:** T11.138 follow-up (development `tomont_p384` timeout blocker; generic
  bounded timeout/signal branch-state dump; extended live run; offline solve of
  the new timeout state).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`; base HEAD
  `32455f0f`. Edits are left in the working tree; **nothing was committed or
  pushed**.
- **Date:** 2026-12-24.
- **Scope:** `tools/bridge_fwd_mont.ml`,
  `tests/bridge_fwd_cert_selftest_driver.ml`,
  `tests/bridge_fwd_cert_selftest.sh`,
  `tests/t11_138_conflict_generalisation.rs`,
  fixture `tests/fixtures/t11_138/tomont_timeout_dump.txt`, `TODO.md`,
  `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}`, this receipt
  and `research/receipts/t11_138_timeout_measurements/`. No dependency was
  added. No protected/sealed path was read, named or spent; the live
  development run used the development copies under `.bench/t11_138_exp/` and
  public development corpus data. No Python was invoked (no `python`,
  `python3`, `pytest`, `pip`, `venv`, or Python script/hook).
- **Process notes (reported, not hidden):**
  1. One `cap_cargo.sh` invocation pair was issued in the same message (8d and
     8b); the heavy-session lock refused the second before launch
     (`cap.sh: heavy-session lock busy ... refusing to launch`). No two heavy
     runs ran concurrently; every completed run was one at a time.
  2. The re-run `dev_real_p384` used the 16G outer wrapper cap with the
     unchanged 2G inner cgroup cap; `cap_rss.sh` printed its inherited
     `RLIMIT_AS=16777216` warning and still recorded the 2G cgroup cap with
     `oom=0`.

## 1. Generic bounded timeout/interval dump (`tools/bridge_fwd_mont.ml`)

Added in the `FWD_WORD_STANDALONE` block (diagnostic only; proof state is never
modified):

- `fwd_timeout_dump_resolve` / `fwd_timeout_dump_select_path`: choose the
  timeout destination from `TEKMERION_FWD_TIMEOUT_DUMP` when nonempty,
  otherwise fall back to the existing `TEKMERION_FWD_DUMP` resolution
  (default `.bench/fwd_refusal_dump.txt`). All writes go through the existing
  shared bounded writer `fwd_dump_write_to` and the existing safe path guard
  `fwd_dump_path_ok`, so protected paths are refused.
- `fwd_timeout_interval_resolve` / `fwd_timeout_phases_resolve` and
  `fwd_timeout_due`: parse `TEKMERION_FWD_DUMP_INTERVAL` (positive finite
  seconds) and `TEKMERION_FWD_DUMP_PHASES` (positive integer phases); either
  triggers a bounded dump with tag `phase_state`.
- `fwd_timeout_register` / `fwd_timeout_reset` / `fwd_timeout_tick`: keep the
  latest branch-state writer, install `SIGTERM`/`SIGINT`/`SIGALRM` handlers
  once, and tick at branch/solve phases. On a signal the handler writes the
  latest state with tag `timeout_signal_<n>` through the same bounded writer
  and exits with `fwd_timeout_signal_code` (SIGTERM 143, SIGINT 130, SIGALRM
  142). A re-entrancy guard prevents double writes; no active state is a no-op;
  writer errors are swallowed. No target, modulus, literal or atom-name
  special case is used.
- `prove_depth` resets the phase clock and registers an early branch state
  after linearisation/propagation; `solve_residual` registers the current
  `rows/forced/tbl/residual/bad/split` state and ticks as residuals are
  computed and before inference/split; `fwd_close_branch_tac` clears the active
  state on both normal and exception paths. `fwd_split_limit = 4` is unchanged
  and remains fail-closed. Existing refusal dumps and root dumps are unchanged.

Selftest additions cover timeout path resolution, interval/phase parsing, due
predicate, signal exit codes, bounded writer via a registered state closure,
protected-destination refusal, and cleared-state no-write. Verbatim selftest:

```text
$ tools/cap.sh --timeout 900 16G -- tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=80 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=428 failures=0)
cap.sh: group=812456 rc=0 sampled_group_peak_rss_kb=285344 max_process_vmhwm_kb=316756 elapsed_s=72.344
```

## 2. Extended live development `tomont_p384` run (one heavy run)

`free -g` before run (`research/receipts/t11_138_timeout_measurements/free_before.txt`):
`available 79` GiB (`Mem: total 125 used 45 free 61 shared 2 buff/cache 21
available 79`). Command (16G outer cap, 5900 s inner / 5950 s outer timeout,
development copies under `.bench/t11_138_exp/`, timeout dump env set to an
absolute path):

```bash
TEKMERION_FWD_DUMP=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_timeout/tomont_refusal_dump.txt \
TEKMERION_FWD_TIMEOUT_DUMP=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_timeout/tomont_timeout_dump.txt \
TEKMERION_FWD_DUMP_INTERVAL=1200 \
tools/cap.sh --timeout 6100 16G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest .bench/t11_138_exp/harness-manifest.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_138_timeout/tomont_p384 --full-gc off --trace --skip-decoded \
  --objects 0 --top-relations 1 --cap 16G --policy reserve --reserve 8G \
  --inner-timeout 5900 --outer-timeout 5950 --limb-width 6 \
  --out .bench/t11_138_timeout/tomont_p384.json
```

Verbatim output (`tomont_p384.out`):

```text
cap.sh: preflight memory available_gb=79 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=54942 out=.bench/t11_138_timeout/tomont_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=1053980 gc_live_words=81182706 gc_heap_words=95246194 unique_nodes=13647 total_nodes=25779 sharing_ratio=1.888987
tomont_memory_diagnosis: tree_counters=outer_branches=39 branch_completions=38 split_nodes=4 max_binary_atoms_per_branch=12
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=818319 rc=1 sampled_group_peak_rss_kb=1884356 max_process_vmhwm_kb=1884356 elapsed_s=6069.475
```

Capture log lines (verbatim):

```text
cap.sh: TIMEOUT after 5900s; process group 819742 signalled (TERM then KILL)
attempt 1 constructor=ARM_MK_EXEC_RULE rc=124 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_timeout/tomont_p384/capture/verdict.attempt1.transcript sha256=ab3873b91af83cd67dfc3475ee2e6c53abcff77fea9ae71758b6fa9bb2af0f15 failure_class=process_failure message_bytes=451 message_lines=4
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p818533-i38505490.scope rss_cap_bytes=17179869184 rss_cap=16G rc=5 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=1220722688 memory.peak_kb=1192112 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_timeout/tomont_p384/rss-samples.jsonl rss_samples=6066 rss_sampler_rc=0 decision=none rlimit_as=16777216
```

The SIGTERM handler wrote the fresh timeout-state dump during the 1 s TERM/KILL
grace. The same file also received periodic interval writes before the signal;
the final file is the signal-time state:

```text
path: .bench/t11_138_timeout/tomont_timeout_dump.txt
bytes: 55673
sha256: 8a9fef9678a8a9234cbe04d8a7bcefa4f5de6d5154166f0df5460a5df49bd0c2
header: n_atoms=295 n_rows=333 n_bounds=590 bad=10 split=10 forced=95 tag=timeout_signal_-11
counts: atoms=295 rows=333 bounds=590
```

No kernel verdict; this is a timeout, **not** a mathematical infeasibility.

## 3. Offline exact solve of the new timeout state

The dump is copied byte-identically to
`tests/fixtures/t11_138/tomont_timeout_dump.txt` and
`research/receipts/t11_138_timeout_measurements/tomont_timeout_dump.txt`
(55,673 B, sha256 `8a9fef96…` above). Results:

| mode | wrapper line | result |
| --- | --- | --- |
| `paired` | `rc=0 ... elapsed_s=0.498` | 6 facts derived, `met=false`, remainder 1 entry: atom 241 `&(val (word_and (word 4294967295) sum_s157))`; rows 333 -> 339 |
| `modular` | `rc=0 ... elapsed_s=0.119` | `closed=false`, remainder entries 22 |
| `joint` | `rc=0 ... elapsed_s=3.593` | `closed=false`, remainder entries 15 |
| `conflict` | `rc=0 ... elapsed_s=89.183` | **PASS**: `facts_derived=40`, rows 333 -> 373, `closed=true`, `status=closed_by_exact_modular_row_combination`, `multiplier_count=9`, `new_residual_bad_count=0`, `new_residual_binary_bad_count=0`; certificate verification `all_ok=true`, `coefficients_checked=20`, `rows_checked=373`, `multipliers_are_integers=true`, `row_indices_valid=true`, `rows_valid=true`, `recomputed_combination_identity=true`, `residual_minus_combination_divisible_by_modulus=true`, `constant_divisible_by_modulus=true`; criterion `explanations_verified=true`, `affine_identity_verified=true`, `modular_closure_closed=true`, `certificate_verification_all_ok=true`, `met=true` |

Verbatim wrapper lines for the exact solve commands
(`research/receipts/t11_138_timeout_measurements/{paired,modular,joint,conflict}.json`
and `.err`):

```text
paired:   cap.sh: preflight memory available_gb=77 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
          cap.sh: group=1337310 rc=0 sampled_group_peak_rss_kb=5668 max_process_vmhwm_kb=5760 elapsed_s=0.498
conflict: cap.sh: preflight memory available_gb=78 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
          cap.sh: group=1337435 rc=0 sampled_group_peak_rss_kb=14212 max_process_vmhwm_kb=14212 elapsed_s=89.183
modular:  cap.sh: preflight memory available_gb=79 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
          cap.sh: group=1339658 rc=0 sampled_group_peak_rss_kb=5284 max_process_vmhwm_kb=5304 elapsed_s=0.119
joint:    cap.sh: preflight memory available_gb=79 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
          cap.sh: group=1339776 rc=0 sampled_group_peak_rss_kb=8908 max_process_vmhwm_kb=8920 elapsed_s=3.593
```

The conflict certificate multiplier row ids are `333..340` and `344`; every
emitted fact carries an independently verified, single-deletion-minimal
sufficient-cause explanation (`facts.iter().all(explanation_verified)` passes).
A new Rust regression test
`t11_138_t2_timeout_state_dump_closes_with_verified_multipliers` independently
reconstructs the 333 dump rows plus the 40 emitted fact rows and recomputes
`residual - sum(multiplier_i * row_i)` with exact `BigRat`, requiring all 9
multipliers to be integers, all row ids valid, and every difference coefficient
and constant divisible by the candidate modulus (remainder zero).

**Conclusion:** no new general inference was required. The existing generic
`--mode conflict` rule (`fwd_cert_explain`, cross-residue pairs, forced-binary
probing, non-binary affine elimination, exact modular closure) closes the new
timeout state with verified multipliers. The live engine is still bounded by
time: with the 5900 s inner timeout it reached 39 outer branches / 38
completions / 4 split nodes / max 12 binary atoms and was interrupted on a
branch whose state is offline-solvable by that rule. The exact remaining
blocker is live kernel replay/throughput (the 40 conflict facts and
9-multiplier closure take ~89 s offline, while the live run replays kernel
proofs and restarts branches); no mathematical infeasibility is claimed either
way.

## 4. Re-run `dev_real_p384` (bridge changed)

`free -g` before run (`free_before_dev.txt`): `available 78` GiB. Same command
shape as the T11.138 paired receipt with 16G outer wrapper cap and unchanged
2G inner cgroup cap (`--inner-timeout 480 --outer-timeout 600`). Verbatim
output (`dev_real_p384_b.out`):

```text
cap.sh: preflight memory available_gb=78 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_138_timeout/dev_real_p384_b.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239660 gc_live_words=15076791 gc_heap_words=16047297 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=1340199 rc=0 sampled_group_peak_rss_kb=338340 max_process_vmhwm_kb=296656 elapsed_s=199.516
```

Verdict (verbatim):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Inner cgroup: `memory.peak_bytes=390021120` (380,880 KB), `memory.max=2147483648`,
`oom=0`, `oom_kill=0`.

## 5. Relevant Rust tests

New test added to `tests/t11_138_conflict_generalisation.rs` (5 tests in that
target). Verbatim result lines:

```text
t11_127_branch53_elimination:       test result: ok. 3 passed; 0 failed; ... finished in 6.72s
t11_134_14_branch_elim:             test result: ok. 6 passed; 0 failed; ... finished in 10.56s
t11_137_2_modular_closure_solve:    test result: ok. 5 passed; 0 failed; ... finished in 3.52s
t11_137_2_synthetic_bounds:         test result: ok. 4 passed; 0 failed; ... finished in 1.74s
t11_138_conflict_generalisation:    test result: ok. 5 passed; 0 failed; ... finished in 112.10s
t11_138_paired_carry_inference:     test result: ok. 5 passed; 0 failed; ... finished in 1.13s
t11_131_8b_python_test_batch (filter bridge_cache_retention): test result: ok. 9 passed; 0 failed; ... finished in 0.00s
t11_131_8e_python_test_batch (filter mathematical_transaction): test result: ok. 9 passed; 0 failed; ... finished in 0.01s
t11_131_8d_python_test_batch (filter bridge_fwd_cert): test result: FAILED. 16 passed; 1 failed; ... finished in 0.05s
```

The single 8d failure is pre-existing and unrelated:
`bridge_fwd_cert::bridge_call_sites_route_through_dispatcher` panics at
`tests/t11_131_8d_batch/bridge_fwd_cert.rs:361` on `!after.contains("INT_ARITH_TAC")`.
At base HEAD `32455f0f`, `git show HEAD:tools/bridge_fwd_mont.ml` already
contains `ASM_INT_ARITH_TAC` at lines 2233 and 2241 after
`(* END FWD_CERT_STANDALONE *)`, and the test at HEAD is identical; it was not
introduced or hidden by this change.

## 6. Queue, docs and final checks

`TODO.md` progress added under T11.138.2; `README.md` and `CHANGELOG.md` record
this result. Verbatim:

```text
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99750 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
```

Changed/added files (working tree, uncommitted):

- `tools/bridge_fwd_mont.ml` — generic bounded timeout/interval dump helpers,
  signal handlers, phase hooks and cleanup.
- `tests/bridge_fwd_cert_selftest_driver.ml`, `tests/bridge_fwd_cert_selftest.sh` — timeout dump selftests and extracted-token checks.
- `tests/t11_138_conflict_generalisation.rs` — regression test for the new timeout fixture.
- `tests/fixtures/t11_138/tomont_timeout_dump.txt` — small committed fixture (55,673 B).
- `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}` — progress/docs/index.
- `research/receipts/t11_138_tomont_timeout_state.md` and
  `research/receipts/t11_138_timeout_measurements/` (`tomont_timeout_dump.txt`,
  `paired.json`, `conflict.json`, `modular.json`, `joint.json`, `selftest.out`,
  `tomont_p384.out`, `dev_real_p384_b.out`, `free_before*.txt`,
  `rust_tests*.out`, `.err` files; all < 8 MB).
