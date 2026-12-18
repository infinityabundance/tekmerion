# 0010 — Raised default heavy memory cap to 16 GB

- **Status:** Accepted (explicit repository-owner decision; RLIMIT_AS headroom
  only, soundness/sealed/isolation rules unchanged)
- **Date:** 2026-12-18
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>`
- **Decision record:** `research/decisions/0010-raised-memory-cap-16gb.md`
- **Related decisions:** `research/decisions/0009-preloaded-image-trust-fence.md`
  (nearest prior numbered decision; this record does not alter its trust fence)
- **Related receipt:** `research/receipts/xcii720-raised-memory-cap-16gb.md`
- **Task:** T11.116.1 (P0)

## Context

The repository owner explicitly requested, in the T11.116.1 brief, that the
default heavy memory cap recorded in `AGENTS.md` §7a and in the primary
heavy-run tools be raised from **12 GB to 16 GB** for this host. Raising a cap
is a decision, never a convenience; therefore it is recorded here with its
host/preflight basis and scope before it becomes the default.

Host basis (recorded at decision time):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          64           6           1          48          60
Swap:           125           2         122
```

- Host total RAM: 125 GiB.
- Available memory at decision time: 60 GiB, which is at least `3 × 16 = 48`
  GiB, so the existing §7a/mem_guard preflight allows the 16G default on this
  host.
- The 3× preflight remains meaningful: at 16G it refuses when available memory
  is below **48 GiB** (exactly the refusal threshold tested in
  `tests/cap_preflight.sh` case 8 and `tests/mem_guard.sh` case 5).

## Decision

1. **New default heavy cap is 16G.** The default cap for a single HOL Light
   proof and for heavy build/test runs on this host is **16G** (raised from
   12G; a proof needs ~5G and 16G leaves headroom for OCaml's reserves).
   A future increase beyond 16G remains a separate recorded decision, never a
   convenience.
2. **This is an RLIMIT_AS headroom decision only.** It does not weaken or alter:
   - soundness, kernel checking, sealed-capture isolation, proof-reachability
     refusal, expected-statement/object binding, or adjudication rules;
   - the single heavy-session lock (`cap.sh` exit 75 on concurrency), group
     TERM/KILL timeout, fail-closed argument/mechanism handling, or the
     test-only `CAP_GUARD_OVERRIDE=1` semantics;
   - the 3× available-memory preflight (`available < 3 × cap` refuses, still
     exit 3; for 16G the required available memory is 48 GiB);
   - coverage, reserve populations, emitters, manifests, or receipts already
     recorded.
3. **`tools/cap.sh` still requires an explicit `MEM` argument.** No implicit
   default is added to the wrapper; callers pass `16G` explicitly so every
   invocation and receipt records its actual cap. Usage/help examples and the
   related docs now show `16G`.
4. **Consistent defaults in the primary heavy-run tools.** The following
   defaults/examples change to 16G (all changes are line-in-place; no
   control-flow or lock/preflight logic changes):
   - `AGENTS.md` §7a: default cap text and examples (`cap.sh 16G`), plus the
     48G preflight note.
   - `tools/sealed_capture.sh` (`TEKMERION_CAPTURE_CAP`, default 16G).
   - `tools/capture_emitted.sh` (`TEKMERION_CAPTURE_CAP`, default 16G; usage).
   - `tools/residual_capture.sh` (`TEKMERION_CAPTURE_CAP`, default 16G; its
     hardcoded compile/link `12G` caps now use the same `$CAP` as the run).
   - `tools/check_kernel_library.sh` (`TEKMERION_KERNEL_CAP`, default 16G;
     usage).
   - `tools/sealed_bench.py` (documented `--cap` examples/help show 16G; the
     `--cap` flag remains optional with no implicit default, so synthetic
     fixture runs are not forced through the host preflight).
   - `tools/re_adjudicate.py` (`--cap` default 16G; docstring).
   - `tools/bound_observation_from_capture.py` (`--cap` default 16G).
   - `tools/mem_guard.sh` (`build` and `test` classes default 16G; help and
     examples updated).
   - `tools/cap_cargo_direct.sh` (`TEKMERION_CARGO_CAP` default 16G, matching
     the build/test class; explicit env override unchanged). This raises the
     T11.113.1 cargo-guard default from 6G to 16G for consistency with the
     raised build/test cap while keeping preflight, single-session lock,
     `CARGO_BUILD_JOBS=1` and `RUST_TEST_THREADS=1`.
   - `tools/package_gate.sh` (cap ceiling `min(16G, available/3)`).
   - Other heavy-run wrappers/examples: `tools/cap.sh`, `tools/cap_cargo.sh`,
     `tools/export_proof_dag.sh`, `tools/export_proof_objects.sh`,
     `tools/run_bigdigit_correspondence.sh`,
     `tools/run_go_addmulvvw_concrete_gate.sh`, `tools/xcii319_try_muladd.sh`,
     `tools/xcii323_strict_dryrun.sh`, `tools/go_addmulvvw_freeze_gate.py`,
     `tools/go_addmulvvw_concrete_gate.ml`, `tools/cmadd_principal_check.ml`.
   - Active docs: `research/release-checklist.md`, `research/CHECKERS.md`,
     `SOUNDNESS.md` (cap examples/ceiling).
5. **Deliberate lower caps that remain lower.**
   - `tools/mem_guard.sh` task-sized classes: `capture` remains **3G** and
     `lemma` remains **6G** (smaller jobs are still sized to the task, per the
     mem_guard rule; only `build`/`test` move to 16G).
   - `tools/sealed_preflight.py` `--cap` default remains **8G** for its own
     light self-test subprocess, not a heavy proof/build.
   - Explicit test fixtures that intentionally exercise 12G remain valid and
     unchanged: `tests/cap_preflight.sh` cases 1–6, `tests/test_cargo_guard.py`
     env-override fixture, `tests/ix89/**`, `tests/failure_ir.rs`,
     `tests/spec_gate_controls.rs`, and historical receipts/TODO entries.
   - `tests/cap_preflight.sh` gains 16G boundary cases (48G allow, 47G refuse)
     and a missing-MEM refusal check; `tests/mem_guard.sh` gains 16G build/test
     and 47G/48G refusal/allow cases plus deliberate 3G/6G class checks;
     `tests/test_cargo_guard.py` default expectations move to 16G (the 12G
     override fixture stays); `tests/cap_defaults.sh` is the focused default/
     syntax check.

## What did not change

- No file under `src/` was modified.
- No frozen emitter digest, sealed manifest, expected-statement CSV, or
  proof/object binding was modified.
- No performance or speedup claim is made beyond the cap change itself; no
  coverage, reserve population, or theorem-status change.

## Verification

Executed on 2026-12-18 (full command output and counts in
`research/receipts/xcii720-raised-memory-cap-16gb.md`):

- `bash tests/cap_preflight.sh` — 9 passed, 0 failed (includes 16G at 48G
  allow, 16G at 47G refuse, and explicit-MEM refusal).
- `sh tests/mem_guard.sh` — 9 passed, 0 failed (16G build/test defaults,
  47G refusal, 48G allow, deliberate capture 3G / lemma 6G).
- `bash tests/cap_defaults.sh` — 39 passed, 0 failed (syntax + 16G defaults +
  `cap.sh` explicit-MEM requirement).
- `python3 -m unittest tests.test_cargo_guard -v` — 7 tests OK.
- `bash tests/cap_heavy_lock.sh` — 7 passed; `bash tests/cap_group_kill.sh` — PASS;
  `bash tests/sealed_capture_binding_test.sh` — failures=0.
- `tools/mem_guard.sh build|test|capture|lemma` and `--cap 16G` — allow,
  `class_cap_gb=16` for build/test/custom, `chosen_gb=3` capture, `6` lemma.
- `tools/cap.sh --timeout 10 16G -- true` — preflight
  `available_gb=60 requested_cap_kb=16777216 required_available_kb=50331648
  verdict=allow`, rc=0.
- Full Python suite under capped 6G: 222 tests, 221 passed / 1 skipped / 1
  pre-existing unrelated failure (`test_xcii708_report` report drift caused by
  T11.115.3's `src/tools/emit.rs` change, present at `HEAD` before this task
  and untouched here). Targeted relevant tests (62 tests) all OK.
