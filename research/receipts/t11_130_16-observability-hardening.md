# T11.130.16 — Observability hardening: preemptive budgets, partial certificate checkpointing, cross-platform (receipt)

- **Task:** T11.130.16 (P1) — preempt cooperative budgets inside long native stages where safe; decide/implement partial certificate checkpointing without caching unverified tree state as trust; document/test non-Unix signal/process-group behavior; preserve resumability and bounded memory.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `9f54511dcc08cd659d56c85d9eaf3d40099c89ce`.
- **Language/authority:** native Rust, JSON and Markdown only. No new crate dependency, no network, no `.py` file created, edited, renamed or deleted, no new trusted verdict path or axiom. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened; `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- **Measurements:** `research/receipts/t11_130_16-measurements/` (all changed/added blobs are below 8,388,608 bytes; see `blob-sizes.txt` / `blob-sizes-check.txt`).
- **Decision record:** `research/decisions/0032-no-partial-certificate-verdict-cache.md`.

## 1. Files changed / added

Modified:
- `src/native/mod.rs` — shared diagnostic-only `Controlled<T, E>`, internal `CancelControl`/`NeverCancel`/`FnCancel`, `ControlStop`; re-exports controlled entry points. Pure verdict functions use `NeverCancel` (zero-cost false) and keep their signatures/returns unchanged.
- `src/native/lrat.rs` — `lrat::check_controlled(cnf, text, &cancelled) -> Controlled<LratStats, LratError>` and internal `check_inner<C: CancelControl>` sharing the single-pass parser+replayer with `lrat::check`; bounded checkpoints every 256 LRAT lines (plus line 1), every 1024 tokens in deletion/clause/hint parsing and every 1024 RUP hints. Interruption returns `Controlled::Interrupted { checkpoint, progress }` without a logical/grammar verdict.
- `src/native/bitblast.rs` — `Cnf::parse_dimacs_controlled`, internal `parse_dimacs_inner` (checkpoints every 256 lines, every 4096 tokens, and every 1024 clauses of the canonical render), `bitblast_controlled`, internal `bitblast_inner` (checkpoint at each `bits`/`bool_lit` node). Pure `Cnf::parse_dimacs` and `bitblast` unchanged in behavior and deterministic.
- `src/native/check.rs` — `check_controlled(cert, &cancelled)` and internal `check_inner` sharing steps/rule application; checkpoint per step (every 16 and step 0) and delegating to the controlled CNF/LRAT/bitblast internals. Pure `check` remains the sole producer of the trusted `Theorem`.
- `src/tools/refcheck.rs` — `Outcome::Interrupted(String)` (`label` `"interrupted"`, `is_interrupted`); `Report::verdict` reports `INTERRUPTED AT <stage>` (never accepted/refused); new `diagnose_with_control_and_cancel(path, observer, cancelled)` with `diagnose_with_control` delegating with `|| false`; stages `cnf`, `encoding`, `lrat_grammar` and `root` call controlled native entry points at bounded checkpoints, record `Outcome::Interrupted` for the in-progress stage and `NotAttempted` (interrupted detail) for remaining stages/steps. No cancellation path can produce `Ok` for the interrupted stage or an accepted report.
- `src/tools/verify.rs` — certificate worker calls `diagnose_with_control_and_cancel(..., || control.cancelled())`; report handles `Outcome::Interrupted` explicitly (`interrupted` / `not-completed`, never a verdict); memory/CPU preflight and runtime monitors fail closed when `/proc` sampling is unavailable (structured resource-exhausted diagnostics); mechanism/cache/pause notes updated to state bounded within-stage checkpoints and the no-partial-cache policy; unit tests for preflight helpers.
- `src/tools/proc.rs` — `#[cfg(unix)]` around signal handlers, `kill(2)` process-group/liveness probes, `TIOCGWINSZ` ioctl and `sysconf(_SC_CLK_TCK)`; non-Unix fallbacks (`install_signal_handlers=false`, `signal_process_group=false`, conservative unknown-as-alive `process_alive`, terminal width env/80), `process_control_supported`/`process_liveness_supported`; unit tests for cfg and fallback contracts.
- `src/bin/tekmerion.rs` — `--detach` and `runs stop` check `proc::process_control_supported()` and return structured `unsupported` (exit 5) on non-Unix; `CommandExt::process_group` and `libc::SIGTERM` are cfg-gated to Unix.
- `src/tools/flight_recorder.rs` — process liveness is reported unavailable (null + reason) when the platform cannot probe it; wait loop does not fabricate stale liveness on unsupported platforms.
- `src/tools/subprocess.rs` — `kill_process_group` cfg-gated with non-Unix `false` fallback (direct `Child::kill` timeout fallback remains).
- `src/tools/rss_sampler.rs` — signal handler installation cfg-gated to Unix; stop-file/deadline behavior unchanged.

Added:
- `tests/t11_130_16_observability_hardening.rs` — 4 native Rust integration tests (see §5).
- `research/decisions/0032-no-partial-certificate-verdict-cache.md` — explicit no-partial-cache decision and invariant.
- `research/receipts/t11_130_16-measurements/**` — raw measurement/check outputs.
- `research/receipts/t11_130_16-observability-hardening.md` — this receipt.

No schema JSON changed and no `port_inventory --write` regeneration was needed.

## 2. Cooperative preemption inside long native stages

### 2.1 Checkpoints and semantics

- **CNF parse/canonical render** (`Stage::Cnf`): checkpoints after line 1 and every 256 lines, every 4096 tokens within a clause, and every 1024 clauses of canonical DIMACS re-rendering. Cancellation records `Outcome::Interrupted` at `cnf`, skips encoding/LRAT stages as interrupted, and yields no parse verdict.
- **Encoding / bit-blast** (`Stage::Encoding`): checkpoint at each `Term` node visited by `Blaster::bits`/`bool_lit` (width loops are bounded to `1..=64`); also checked before CNF comparison after re-encoding. Cancellation records `Outcome::Interrupted` at `encoding`, skips LRAT stages, and yields no encoding verdict.
- **LRAT grammar + replay** (`Stage::LratGrammar`): single pass with checkpoints at line 1 and every 256 lines, every 1024 deletion/clause/hint tokens, and every 1024 RUP hints. Cancellation records `Outcome::Interrupted` at `lrat_grammar` with the checkpoint name/progress and `no logical verdict`, skips `lrat_accept`, and never reports `Ok`/`Refused`.
- **Root checker replay** (`Stage::Root`): `native::check` replay checks per step (at step 0 and every 16 steps) and delegates to the same checkpointed CNF/bitblast/LRAT internals; cancellation records `Outcome::Interrupted` at `root` and skips `result`.
- **Semantic equivalence:** the pure verdict path `crate::native::check`, `native::lrat::check`, `Cnf::parse_dimacs` and `bitblast` run with `NeverCancel`; their result types and behavior are unchanged and no check can fire. `diagnose` and `diagnose_with_control` now pass a never-firing cancellation closure; the new suite asserts identical stage outcomes/details/verdict and identical controlled native results against the pure APIs on `add_comm_8.cert` and a 5,328,542-byte generated valid certificate.

### 2.2 Bounded latency (actual measurements)

New suite output (`tests-new-suite.log`):

```text
T11.130.16 preemption: stage=lrat_grammar bytes=5328542 latency_ms=0.133 verdict=INTERRUPTED AT lrat_grammar
T11.130.16 cli-timeout: bytes=5328542 exit=Some(8) elapsed_ms=181.244 verdict=resource-exhausted
```

The direct test arms the cancellation probe only after `Stage::Encoding` completes, then requests cancellation 5 ms later; the probe fires inside LRAT parse+replay and `diagnose_with_control_and_cancel` returns with measured latency 0.133 ms (repeated runs 0.082–0.133 ms). The generated certificate is built at test time in a temporary directory from the committed `add_comm_8.cert` fixture by inserting 120,000 additional valid RUP clause additions before the empty clause; it is never committed. The CLI `--timeout 120ms` run on the same certificate exits 8 (`resource-exhausted`) in 181.244 ms; `mathematical_disproof=false` and no `verified` verdict. The journal records the explicit outcome and the result is not accepted.

### 2.3 Atomic/uninterruptible stages and fallback

- `Stage::Read` (`fs::read` + whole-file SHA-256), `Stage::Parse` (`Certificate::parse`/UTF-8/canonical checks), `Stage::Digests` (`scan_blobs` hex decode and per-blob SHA-256; cancellation can only be observed at the next stage boundary, not inside a single blob hash) and `Stage::Result` (small rendering) remain atomic. `compare_cnf` is checked before it runs; its own byte comparison is bounded by the already-parsed CNF sizes.
- Claim role validation remains at role boundaries (unchanged); it was not part of the certificate native stage path.
- **Fallback/grace behavior is explicit and unchanged as fail-closed:** if an atomic remaining operation exceeds the grace window after a budget/signal request (`TEKMERION_CANCEL_GRACE_MS`, default 750 ms), the main loop sets `hard_stop`, emits the fail-closed `resource-exhausted`/`interrupted` outcome with a `hard_stop` field note, and the CLI process exits (terminating the worker thread). No in-progress stage is reported complete.

## 3. Partial certificate checkpointing decision (soundness)

**Decision 0032: no partial certificate verdict/stage cache.** The detailed rationale is in `research/decisions/0032-no-partial-certificate-verdict-cache.md`. Summary:

- The trusted verdict is produced only by `crate::native::check` / `native::lrat::check`, which re-parse/replay from the certificate input. Persisting parsed certificates, CNF/bit-blast clauses, LRAT clause databases, per-stage `Ok` rows or partial theorems and resuming from them would make unverified intermediate state part of the trusted base; no oracle can certify that state without replaying it, so such a cache is unsound as trust.
- No cache that decides a verdict was added. In-memory values live only within one worker invocation.
- Existing resumability is journal-based and honest: `runs resume` validates spec/input digests and re-executes certificate stages from `read`; the completion report records `cache_reuse.hit=false`, `hits=0`, `misses=0`, and the note states `reuse no partial verdict or partial stage state (decision 0032: no unverified tree/stage cache; no cache hit is claimed)`. The pause document note states stages re-execute and no partial verdict/unverified stage state is cached. The new suite asserts these notes and that no cache/checkpoint/partial artifact appears in the run directory.
- Sound completed-run evidence reuse (`flight_recorder::validate_reusable_evidence`) and the claim-role identity binding are unchanged and are not partial certificate state.

## 4. Cross-platform audit / limitations

Core observability hardening (supporting Linux/Unix behavior verified, non-Unix fallbacks logical but not runtime-verified):

| Surface | Unix behavior | Non-Unix behavior / limitation |
|---|---|---|
| `proc::install_signal_handlers` | installs SIGINT/SIGTERM flags; returns bool | `cfg(not(unix))` returns `false`, installs nothing; no fabricated handling |
| `proc::signal_process_group` | `kill(-pgid, sig)` | returns `false`; callers check `process_control_supported` |
| `proc::process_alive` | `kill(pid, 0)` | conservative `true` for non-zero pid (unknown-as-alive; never falsely stale); callers surfacing it use `process_liveness_supported` and report null/unavailable |
| `proc::terminal_width` | env, `TIOCGWINSZ`, 80 | env or 80 |
| `proc::process_cpu_time_ms`/memory | `/proc/self/stat`, `/proc/self/status` | returns `None`; `verify` preflight/monitor fail closed with structured `resource-exhausted` diagnostics when `--memory-limit`/`--cpu-limit` cannot be enforced; startup/runtime diagnostics record unavailability |
| `--detach` / `runs stop` | process group spawn / SIGTERM | structured `unsupported` error (exit 5), no panic/silent skip |
| `flight_recorder` liveness | sampled for running/paused | `null` plus unavailable reason; wait loop does not claim stale |
| `subprocess::kill_process_group` | group kill | returns `false` (direct child kill remains) |
| `rss_sampler` signal handlers | installs SIGTERM/SIGINT | no-op; stop-file/deadline still function |

Audit artifacts: `cross-platform-audit-core.txt` (matches in the hardened observability/core files) and `cross-platform-unix-only-files.txt` (41 source files still containing unguarded `os::unix`/`libc::`, including `cli_quality.rs` PTY/cancellation harness, `doctor.rs`, `math_state_snapshot.rs`, `mem_policy.rs`, `evidence_selftest.rs` and others). **The crate as a whole does not currently compile on non-Unix without additionally gating those modules; that was not attempted and no non-Unix compilation/runtime verification is claimed.** cfg-gated tests in `tests/t11_130_16_observability_hardening.rs` and `proc.rs` execute the Unix branch on this Linux host; the `#[cfg(not(unix))]` fallback code and assertions were written to compile logically but were not executed.

## 5. Tests (actual counts)

New suite (`tests-new-suite.log`, cap 5400M, rc=0):

```text
tools/cap.sh --timeout 900 5400M -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_130_16_observability_hardening -- --nocapture
running 4 tests
test cross_platform_process_control_contracts_are_cfg_gated_and_fail_closed ... ok
test controlled_native_entry_points_interrupt_without_verdict_and_match_pure_paths ... ok
test cli_timeout_preempts_long_certificate_and_pause_resume_reuses_no_partial_state ... ok
test within_stage_preemption_is_bounded_and_never_yields_a_verdict ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.45s
cap.sh: group=2186993 rc=0 sampled_group_peak_rss_kb=587908 max_process_vmhwm_kb=410368 elapsed_s=51.083
```

What the 4 tests cover:
1. `controlled_native_entry_points_interrupt_without_verdict_and_match_pure_paths` — controlled LRAT/CNF/bitblast/check APIs match pure paths when not cancelled and return `Controlled::Interrupted` with the expected checkpoint name when cancelled.
2. `within_stage_preemption_is_bounded_and_never_yields_a_verdict` — large valid certificate; pure vs non-cancelled controlled semantic equality; cancellation armed after encoding fires inside `lrat_grammar`, measured 0.133 ms latency, `Outcome::Interrupted` detail with `no logical verdict`, remaining stages `NotAttempted`, verdict `INTERRUPTED AT lrat_grammar`, no `Refused`, never accepted.
3. `cli_timeout_preempts_long_certificate_and_pause_resume_reuses_no_partial_state` — CLI `--timeout 120ms` exits 8 `resource-exhausted`, `mathematical_disproof=false`, wall time bounded (181.244 ms); pause/resume returns `verified`, `cache_reuse.hit=false`/`hits=0`/`misses=0` with the decision-0032 note, pause note discloses no partial cache, and no cache/checkpoint/partial file is written in the run directory.
4. `cross_platform_process_control_contracts_are_cfg_gated_and_fail_closed` — `process_control_supported`/`process_liveness_supported` match `cfg!(unix)`, non-positive pgid rejected, pid 0 not alive, terminal width clamped, signal flag set/clear; Unix branch installs handlers and probes self; `cfg(not(unix))` fallback assertions exist but were not executed here.

Existing suites (`tests-existing-suites.log`, cap 5400M, rc=0): 144 passed, 0 failed, 0 ignored total:

| Suite | Passed | Failed |
|---|---:|---:|
| `checker_layers` | 7 | 0 |
| `native` | 71 | 0 |
| `native_bounded` | 14 | 0 |
| `refcheck` | 5 | 0 |
| `t11_130_13_overhead_target` | 3 | 0 |
| `t11_130_observability` | 12 | 0 |
| `t11_133_10_cli_quality` | 6 | 0 |
| `t11_133_8_flight_recorder` | 5 | 0 |
| `t11_134_11_critical_path_eta` | 7 | 0 |
| `t11_134_12_agent_usability` | 2 | 0 |
| `t11_134_13_cli_acceptance_audit` | 5 | 0 |
| `t11_134_8_hardening_schema_lifecycle` | 7 | 0 |

Additional suites (`tests-additional.log`, cap 5400M, rc=0): `t11_130_14_estimator_signals` 4 passed, `t11_130_15_tree_themes_pty` 3 passed, `t11_134_receipt_lint` 2 passed (9 passed, 0 failed).

Library unit tests (`tests-lib-units.log`, cap 5400M, rc=0): `proc::tests` 6 passed, `tools::verify::tests` 3 passed, `tools::refcheck::tests` 2 passed, `native::` 1 passed (12 passed, 0 failed).

## 6. Resources, builds and repository checks (actual outputs)

- `free -g` before measurements (`free-g.txt`): `Mem: 125 total, 108 used, 16 free, 1 shared, 3 buff/cache, 16 available`; `MemAvailable: 17408204 kB`. Disk free stayed 29G (above 3G).
- First capped test attempt (`4500M`) failed inside rustc with `memory allocation of 42467344 bytes failed` (`process abort signal`, rc=101); this is recorded as the capped result for that cap, not retried at the same cap. Retried with the largest 3×-permitted cap given measured availability (`5400M`; preflight required 16,588,800 kB and available was above that at the successful runs). Successful build (`build.txt`):
  ```text
  tools/cap.sh --timeout 900 5400M -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build -j1 --offline --bin tekmerion --bin schema_conformance --bin port_inventory --bin receipt_lint
      Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 08s
  cap.sh: group=2180967 rc=0 sampled_group_peak_rss_kb=4044612 max_process_vmhwm_kb=4125972 elapsed_s=68.746
  ```
- Schema conformance (`schema-conformance.txt`, `schema-conformance.json`): `schema_conformance: ok (50 schema(s), breaking=0, additive=0)`; JSON `ok: true`, `breaking_changes: 0`, `schema_count: 50`, `additive_changes: 0`. No schema changed; baseline not regenerated.
- Port inventory (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516321 markdown_bytes=50998`.
- No `.py` changed (`python-files-status.txt`): `git status --porcelain -- '*.py'` prints nothing (0 bytes).
- Protected consultation ledger (`proof-consultations-lines.txt`): `0` lines in `research/axis-a/proof-consultations.jsonl`.
- Receipt lint before this receipt (`receipt-lint-before.txt`): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`; after writing this receipt (`receipt-lint-after.txt`): recorded in that file from the same native binary.
- Blob sizes (`blob-sizes.txt`, `blob-sizes-check.txt`): all changed/added blobs including this receipt are below 8,388,608 bytes.
- `git status --porcelain` for the working tree is recorded in `git-status-porcelain.txt` (only the task's changed/added files).

## 7. Honest gaps / notes

- Non-Unix compilation/runtime was not verified: the crate still contains 41 files with unguarded Unix/libc usage outside this task's core observability scope; only the hardened core files' non-Unix fallback code was written and audited.
- The generated 5.3 MB certificate and its 120,000 extra LRAT lines exist only in the test's temporary directory and are removed after each test.
- In-stage checkpoints cover Cnf, Encoding, LRAT parse+replay and Root replay; Read/Parse/Digests/single-blob hashing remain atomic with the documented fail-closed grace fallback.
- No partial certificate cache was implemented by design (decision 0032); no claim of a certificate stage cache or partial resume is made.
- No commit, push, amend, branch switch or branch creation was performed; acceptance "pushed/mirrored" is left to the orchestrator.
