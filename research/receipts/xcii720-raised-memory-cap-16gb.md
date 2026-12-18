# XCII.720 — raised default heavy memory cap to 16 GB

T11.116.1.  This receipt records the explicit repository-owner decision to
raise the default heavy memory cap from 12G to 16G, the host/preflight basis,
the exact code/docs/test changes, and the actual verification outputs.  This is
an RLIMIT_AS headroom decision only: soundness, sealed isolation, the single
heavy-session lock, the 3× memory preflight, group timeout, fail-closed checks
and the test-only override are unchanged.  No file under `src/` changed; no
frozen emitter digest, sealed manifest, expected-statement CSV, proof/object
binding, coverage row or reserve population changed.  No performance/speedup
claim is made beyond the cap change itself.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `c9c8db89` (this receipt follows it)
- supersedes: []
- superseded_by: null
- Decision: `research/decisions/0010-raised-memory-cap-16gb.md`

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=c9c8db8978eacf969843a3cc35e5d1eea22c9817 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Resource basis

Host memory at decision/verification time (3 × 16G = 48G preflight threshold):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          64           6           1          48          60
Swap:           125           2         122
```

So the 16G default is allowed on this host (available 60G ≥ 48G) and the 3×
preflight remains meaningful (refuses below 48G available).

```text
$ tools/mem_guard.sh build
mem_guard: available_gb=60 full_avg10=0.00 class=build class_cap_gb=16 recommended_gb=20 chosen_gb=16 verdict=allow reason=ok
$ tools/mem_guard.sh test
mem_guard: available_gb=60 full_avg10=0.00 class=test class_cap_gb=16 recommended_gb=20 chosen_gb=16 verdict=allow reason=ok
$ tools/mem_guard.sh capture
mem_guard: available_gb=60 full_avg10=0.00 class=capture class_cap_gb=3 recommended_gb=20 chosen_gb=3 verdict=allow reason=ok
$ tools/mem_guard.sh lemma
mem_guard: available_gb=60 full_avg10=0.00 class=lemma class_cap_gb=6 recommended_gb=20 chosen_gb=6 verdict=allow reason=ok
$ tools/mem_guard.sh --cap 16G
mem_guard: available_gb=60 full_avg10=0.00 class=custom class_cap_gb=16 recommended_gb=20 chosen_gb=16 verdict=allow reason=ok
```

```text
$ tools/cap.sh --timeout 10 16G -- true
cap.sh: preflight memory available_gb=60 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=716002 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
```

`cap.sh` still requires an explicit `MEM` argument; `tools/cap.sh -- true`
exits 2 with the usage refusal (tested in `tests/cap_preflight.sh` case 9 and
`tests/cap_defaults.sh`).

## 2. Files changed (implementation commit `c9c8db89`)

30 files changed.  `git --no-optional-locks diff --name-only c9c8db89^ c9c8db89
-- src research/sealed | wc -l` → `0`.

Default changes (explicit 12G test fixtures and historical records unchanged):

| path | change |
|---|---|
| `AGENTS.md` | §7a default cap and examples 12G → 16G; 48G preflight note; decision reference |
| `research/decisions/0010-raised-memory-cap-16gb.md` | decision record (user instruction, host basis, scope, exceptions, verification) |
| `tools/sealed_capture.sh` | `TEKMERION_CAPTURE_CAP` default 12G → 16G |
| `tools/capture_emitted.sh` | `TEKMERION_CAPTURE_CAP` default and usage 12G → 16G |
| `tools/residual_capture.sh` | `TEKMERION_CAPTURE_CAP` default 12G → 16G; compile/link caps use `$CAP` instead of hardcoded 12G |
| `tools/check_kernel_library.sh` | `TEKMERION_KERNEL_CAP` default and usage 12G → 16G |
| `tools/sealed_bench.py` | `--cap` examples/help 12G → 16G (flag remains optional, no implicit default) |
| `tools/re_adjudicate.py` | `--cap` default and docstring 12G → 16G |
| `tools/bound_observation_from_capture.py` | `--cap` default 12G → 16G |
| `tools/mem_guard.sh` | `build`/`test` class 12G → 16G; help/examples; `capture` 3G and `lemma` 6G unchanged |
| `tools/cap_cargo_direct.sh` | `TEKMERION_CARGO_CAP` default 6G → 16G (matches build/test class; override unchanged) |
| `tools/package_gate.sh` | build cap ceiling `min(12G, available/3)` → `min(16G, available/3)` |
| `tools/cap.sh` | usage/help examples 12G → 16G; explicit-MEM requirement kept |
| `tools/cap_cargo.sh` | example caps 12G → 16G |
| `tools/export_proof_dag.sh`, `tools/export_proof_objects.sh` | hardcoded proof caps 12G → 16G |
| `tools/run_bigdigit_correspondence.sh`, `tools/run_go_addmulvvw_concrete_gate.sh` | `CAPMEM` default 12G → 16G |
| `tools/xcii319_try_muladd.sh` | `CAP` default 12G → 16G |
| `tools/xcii323_strict_dryrun.sh` | sealed-capture `--cap` 12G → 16G |
| `tools/go_addmulvvw_freeze_gate.py`, `tools/go_addmulvvw_concrete_gate.ml`, `tools/cmadd_principal_check.ml` | comments/examples 12G → 16G |
| `research/release-checklist.md`, `research/CHECKERS.md`, `SOUNDNESS.md` | active cap examples/ceiling 12G → 16G |
| `tests/cap_preflight.sh` | adds 16G boundary (48G allow, 47G refuse) and missing-MEM refusal cases |
| `tests/mem_guard.sh` | updates build default to 16G; adds 47G refuse, 48G allow, test 16G, capture 3G, lemma 6G cases |
| `tests/test_cargo_guard.py` | default translation expectations 6G → 16G (explicit 12G override fixture stays) |
| `tests/cap_defaults.sh` | new 39-check syntax/default/explicit-MEM test |

Deliberate lower caps kept: `mem_guard.sh` `capture` = 3G, `lemma` = 6G;
`tools/sealed_preflight.py` self-test `--cap` default = 8G; explicit 12G test
fixtures in `tests/cap_preflight.sh` cases 1–6, `tests/test_cargo_guard.py`
override, `tests/ix89/**`, `tests/failure_ir.rs`, `tests/spec_gate_controls.rs`;
historical receipts and TODO entries.

Staged blob-size check (limit 8,388,608 B): largest blob in `c9c8db89` changed
files is `tools/go_addmulvvw_concrete_gate.ml` at 161,524 B.  The other files
in the receipt commit are `TODO.md` 1,945,296 B, `research/DASHBOARD.md`
41,161 B and `research/dashboard.json` 66,696 B; the receipt blob itself is
well under the limit.  The check command was:

```text
git ls-files -s -- TODO.md research/DASHBOARD.md research/dashboard.json \
  | awk '{print $2}' | git cat-file --batch-check='%(objectsize) %(rest)' | sort -rn
1945296
66696
41161
```

## 3. Verification (actual outputs)

```text
$ bash tests/cap_preflight.sh
PASS: case 1: available=108G cap=12G -> allow and command ran
PASS: case 2: available=20G cap=12G -> refuse (exit 3), command not run
PASS: case 3: available=36G == 3x cap=12G -> allow
PASS: case 4: available=35G < 3x cap=12G -> refuse
PASS: case 5: available=20G cap=12G CAP_GUARD_OVERRIDE=1 -> override_allow
PASS: case 6: available=108G cap=12G CAP_GUARD_OVERRIDE=1 -> allow override=1
PASS: case 7: available=48G == 3x cap=16G -> allow and command ran
PASS: case 8: available=47G < 3x cap=16G -> refuse (exit 3), command not run
PASS: case 9: missing MEM -> usage refusal (exit 2)

cap_preflight tests: 9 passed, 0 failed
ALL PASS
rc=0
```

```text
$ sh tests/mem_guard.sh
PASS: case 1: available=108G build -> allow, chosen_gb=16
PASS: case 2: available=10G lemma (needs 18G) -> refuse, exit 3
PASS: case 3: available=1200G --cap 64G -> chosen_gb=32 (capped)
PASS: case 4: available=108G full avg10=42% -> allow with warning
PASS: case 5: available=47G build (16G cap needs 48G) -> refuse, exit 3
PASS: case 6: available=48G == 3x build cap 16G -> allow, chosen_gb=16
PASS: case 7: available=108G test -> class_cap_gb=16
PASS: case 8: available=108G capture -> class_cap_gb=3
PASS: case 9: available=108G lemma -> class_cap_gb=6

mem_guard tests: 9 passed, 0 failed
ALL PASS
rc=0
```

```text
$ bash tests/cap_defaults.sh
... (39 PASS lines: bash -n on 15 scripts, sh -n mem_guard.sh, Python compile
on 4 tools, 16G defaults in AGENTS/tools, explicit-MEM rc=2, deliberate 3G/6G)
cap_defaults tests: 39 passed, 0 failed
ALL PASS
rc=0
```

```text
$ python3 -m unittest tests.test_cargo_guard -v
Ran 7 tests in 0.083s
OK
rc=0

$ bash tests/cap_heavy_lock.sh
cap_heavy_lock tests: 7 passed, 0 failed
ALL PASS
rc=0

$ bash tests/cap_group_kill.sh
CONTROL PASS
cap_group_kill rc=0

$ bash tests/sealed_capture_binding_test.sh
sealed_capture_binding_test: failures=0
rc=0
```

Targeted Python tests (cargo guard, sealed wording, preflight, bench schema,
preloaded image, reserve populations):

```text
Ran 62 tests in 2.076s
OK
rc=0
```

Full Python suite under capped 6G (ledger `.bench/t111161/sessions.jsonl`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t111161/sessions.jsonl \
    tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
cap.sh: preflight memory available_gb=60 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
...
Ran 222 tests in 23.542s
FAILED (failures=1, skipped=1)
cap.sh: group=716051 rc=1 sampled_group_peak_rss_kb=223192 max_process_vmhwm_kb=238548 elapsed_s=23.612
```

The single failure is pre-existing and unrelated: `test_xcii708_report` reports
drift because `src/tools/emit.rs` changed in `1cf8a206` (T11.115.3) after the
committed XCII.708 report (the report records emit bytes 2035782 / lines 44823;
`HEAD` emit.rs is 2036693 B / 44844 lines).  No file under `src/` or
`research/experiments/xcii708/` was touched by this task.

Derived outputs refreshed after the TODO status change and checked:

```text
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (41161 bytes), research/dashboard.json (66696 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=43 measured_kernel_sessions=2468 measured_elapsed_s=102421.085 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

`python3 tools/receipt_lint.py` → `0 offender(s), 12 corrected receipt(s)`,
rc=0.  A concurrent capped suite invocation during the 16G probe was refused
with rc=75 by the heavy-session lock; the suite was rerun alone as recorded
above, confirming the one-heavy-session rule still holds.

## 4. Push and mirror

Implementation commit `c9c8db89` pushed to `gitea-ssh` and `bitbucket`
(`staging:staging`), mirrored to HF staging via `/tmp/hf_sync_one.sh`
(`e0edb366`, HF staging advanced from `63de78da` to `e0edb366`); HF `main`
remained `ee5e93b7`.  The receipt/TODO/dashboard commit is pushed and mirrored
after this receipt is written.
