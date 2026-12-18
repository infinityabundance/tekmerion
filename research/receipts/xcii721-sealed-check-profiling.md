# XCII.721 — End-to-end sealed-check profiling (dev-corpus kernel-replay capture)

T11.116.2.  This receipt records one profiled sealed development-corpus check
end to end, the measurement harness added for it, the actual capped command
outputs, the measured stage table with peak memory and CPU/allocation stats,
the verdict comparison with the normal path, and the honest measurement limits.
No file under `src/`, no frozen emitter, no `tools/sealed_capture.sh`, no
approved library/kernel/preloaded image, no emitted answer and no manifest was
changed.  The preloaded `Mont_help` image was never loaded or read; this run
uses the real kernel-replay helper library (the trust fence stays intact).  No
benchmark proof path was read or listed.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `6f4b5ae2` (this receipt follows it)
- supersedes: []
- superseded_by: null
- Task: T11.116.2 (P0), under decision 0010 (`16G` heavy cap)

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=6f4b5ae2da8e15e46b140a0b8fa3e8e3bd221e89 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Resource record

Pre-run memory and guard (the run was one heavy session at a time; available
80G ≥ 3 × 16G = 48G):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          44          31           0          47          80
Swap:           125           2         122
```

```text
$ sh tools/mem_guard.sh build
mem_guard: available_gb=80 full_avg10=0.00 class=build class_cap_gb=16 recommended_gb=26 chosen_gb=16 verdict=allow reason=ok
$ sh tools/mem_guard.sh --cap 16G
mem_guard: available_gb=80 full_avg10=0.00 class=custom class_cap_gb=16 recommended_gb=26 chosen_gb=16 verdict=allow reason=ok
```

Project-volume disk after the run:

```text
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  109G  92% /mnt/1tb_kingston
```

The outer capped command and its summary:

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t111116/sessions.jsonl \
  tools/cap.sh --timeout 1800 16G -- \
  python3 tools/profile_sealed_check.py \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111116/profile_run \
    --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii657/gen_lib \
    --cap 16G --timeout 1200 \
  > /mnt/1tb_kingston/Tekmerion/.bench/t111116/driver.out 2>&1
outer_rc=0
...
cap.sh: preflight memory available_gb=80 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=792081 rc=0 sampled_group_peak_rss_kb=71876 max_process_vmhwm_kb=41848 elapsed_s=656.391
```

The kernel process's own inner cap line (the kernel runs in its own
`setsid` group inside nested `cap.sh`; this is the authoritative kernel peak):

```text
cap.sh: group=792529 rc=0 sampled_group_peak_rss_kb=360164 max_process_vmhwm_kb=360164 elapsed_s=654.413
```

The capped `sealed.ml` compile line (from `capture/sealed.compile.log`):

```text
cap.sh: group=792241 rc=0 sampled_group_peak_rss_kb=65184 max_process_vmhwm_kb=65472 elapsed_s=1.347
```

Session ledger (`TEKMERION_CAP_LEDGER` covered probe compile, sealed compile,
link, kernel and outer wrapper; one heavy process at a time, no cap fired):

```text
$ python3 tools/session_budget.py --ledger .bench/t111116/sessions.jsonl
kernel_sessions=5 elapsed_s=1312.524 max_session_s=656.391 nonzero_rc=0
```

## 2. Representative capture and exact inner command

The representative sealed check is the committed development-corpus
width-4 Montgomery capture on the real kernel-replay helper library
(`.bench/xcii657/gen_lib`, whose `mont_help.ml` sha256 is
`de2d8fb8ca92a2f0bd7b275ef9b9d97a9b4ef0d2c90fe63973a24d8c57ddfbda`, equal to
the real-kernel `real_lib/mont_help.ml` recorded in XCII.706; the preloaded
image `34b5c7ad…` was not used).  Inputs and hashes recorded by the harness
(`meta.json` in the workdir):

| input | sha256 / value |
|---|---|
| task | `arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT` |
| statement `query_montmul_n4.txt` | `3b2f1d1e179643d3d5158e2e716a525f3f57491db4d0ae6af838446e973e54ab` |
| object `bignum_montmul_dev_n4.o` | `81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b` |
| dev manifest `research/dev-corpus/mont/sealed-manifest.json` | `3a5948a01f0fcc1965acb129cf86d8a8a0ac8f06b364da93b00071dc117010cc` |
| committed base answer `montmul_n4_base.tactic` | `47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` |
| kernel-replay `mont_help.ml` | `de2d8fb8ca92a2f0bd7b275ef9b9d97a9b4ef0d2c90fe63973a24d8c57ddfbda` |
| kernel-replay `dev_moduli.ml` | `e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4` |
| profiling-only `tek_probe.ml` | `36af350603399734e2bd2e011a4ffc745b791175d50dc9b8b5bc1d1b21cd7f86` |
| disposable profiling answer | `eff772079f9fc64f6b287b4b68d26eab768fe281216607e0b5e32b58f5512da0` (57,414 B) |

The harness invokes the unmodified `tools/sealed_capture.sh` with the recorded
command (from `run.json`):

```text
bash -x /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT \
  --arch arm \
  --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/query_montmul_n4.txt \
  --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111116/profile_run/prof_lib \
  --extra-module dev_moduli --extra-module mont_help --extra-module tek_probe \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/t111116/profile_run/profile_answer.tactic \
  --object /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/bignum_montmul_dev_n4.o \
  --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/sealed-manifest.json \
  --exec-ctor ARM_MK_EXEC_RULE --cap 16G --timeout 1200 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111116/profile_run/capture
```

Instrumentation is additive only:

- `tek_probe.ml` is a profiling-only extra module copied into a throw-away
  kernel-replay library copy; it prints the module-init end timestamp and wraps
  `define_from_elf` and `ARM_MK_EXEC_RULE` with wall-clock timers.  It contains
  no theorem, proof text or preloaded-image data.
- the disposable profiling answer is generated deterministically from the
  committed `gen_tactics.py --variant profile` (width 4) plus wall-clock
  `TIMED_TACTIC` prints in the existing `prof` probes, attempt entry/exit
  markers, and identity-tactic (`ALL_TAC`) markers around
  `ARM_ACCSTEPS_TAC`; the proof text is otherwise the committed profile
  variant.
- `sealed_capture.sh` is run unmodified with `bash -x`,
  `PS4='+@${EPOCHREALTIME} '` and `BASH_XTRACEFD` to a separate file, giving
  shell wall timestamps around guard/binding, compile, link, kernel launch,
  transcript echo and adjudicator.
- after the run the report was regenerated from the preserved raw logs with
  `python3 tools/profile_sealed_check.py --parse-only --workdir
  /mnt/1tb_kingston/Tekmerion/.bench/t111116/profile_run` (a first-pass parser
  had matched a variable assignment as the guard command, used the wrong
  `build_unit` end, and split whitespace in a marker tag; the parser was fixed
  and re-run on the same raw logs, with no kernel rerun and no capture change).

Key raw timestamp markers (actual transcript lines):

```text
TIMED_HOL module_init_end 1797604567.222910
TIMED_HOL define_from_elf 1797604567.233569 0.010632
TIMED_HOL arm_mk_exec_rule 1797604568.898051 1.664471
TIMED_TACTIC answer_start 1797604568.906260
TIMED_TACTIC before_accsteps 1797604569.058705
TIMED_TACTIC after_accsteps 1797604574.822745
TIMED_TACTIC attempt_begin_recurrence 1797604574.963262
TIMED_TACTIC attempt_end_recurrence 1797604577.152487
TIMED_TACTIC attempt_begin_correction 1797604577.152493
TIMED_TACTIC attempt_end_correction 1797604577.282118
TIMED_TACTIC answer_end 1797604582.043728
```

Verdict (actual lines from `capture.log` / `verdict.transcript`):

```text
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb answer_sha256=eff772079f9fc64f6b287b4b68d26eab768fe281216607e0b5e32b58f5512da0 object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Comparison with the normal path (XCII.706 baseline, committed base answer
`47158978…`, same task/statement/object/manifest and same real-kernel
`mont_help.ml`/`dev_moduli.ml` digests): `status=checked`,
`theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT`,
`conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb`,
`hyp=0`, `frees=0`, `axiom_mask=1,2,3`,
`object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b`
are identical.  Only `answer_sha256` differs, because the disposable profiling
answer adds timing/probe prints; no committed answer or verdict artifact was
changed.

## 3. Measured stage table

All non-N/A times are wall seconds measured on this single run (timestamps from
`EPOCHREALTIME` for shell spans and `Unix.gettimeofday` for HOL spans; the two
clocks agree to sub-second rounding).  Values are copied from
`research/receipts/xcii721-sealed-check-profile.json`; they are not hand-derived
except where explicitly stated as a sum.

| required bucket | measured stage(s) | wall s | evidence |
|---|---|---:|---|
| environment startup / helper loading | kernel launch → `TIMED_HOL module_init_end` (includes cap wrapper/preflight, spawn, OCaml runtime and module init of `Hol_lib`, `X25_prelude_arm`, `X25_defs`, `Dev_moduli`, `Mont_help`; real kernel replay) | **639.580** | `timed_hol.module_init_end − xtrace.kernel.start`; 97.73% of kernel cap 654.413 s |
| input validation (shell/driver) | `shell_validation_before_build` = guard invocation (0.026) + other arg/path/refusal/binding checks (0.050) | 0.076 | xtrace from `set -u` to `build_unit` |
| input validation (HOL) | total `module_init_end` → `answer_start` = 1.683: `define_from_elf` 0.011; statement/goal/digest residual 0.008; `ARM_MK_EXEC_RULE` (instruction decode) 1.664 | 1.683 (decode listed separately below) | `TIMED_HOL` + `TIMED_TACTIC answer_start` |
| instruction decode | `ARM_MK_EXEC_RULE` wrapper duration (builds the per-instruction `ARM_DECODES_THM` decode theorems; includes its own definition/proof setup) | **1.664** | `TIMED_HOL arm_mk_exec_rule` |
| symbolic simulation / instruction effects | `before_accsteps` → `after_accsteps` (`ARM_ACCSTEPS_TAC ... (1--256) (1--256)`) | **5.764** | `TIMED_TACTIC`; 43.87% of tactic total |
| arithmetic / rewrite / proof construction | helper lemma setup 0.127; goal intro/digitize 0.025; final-state rewrite 0.141; recurrence construction 2.189; correction construction 0.130; branch switch ~0.000 | **2.612** (sum) | `TIMED_TACTIC` markers; see subphase table below |
| certificate elimination / reconstruction | **N/A**: no external certificate elimination/reconstruction system is invoked in this capture; the closest measured phase is the final HOL tactic-justification/kernel-proof reconstruction listed under kernel final steps below | — | method/limits |
| proof emission / compile / link | no Rust emitter invocation in this pre-generated dev-corpus capture (emission N/A); compile `sealed.mli` 0.055; compile `sealed.ml` 1.351 (inner cap 1.347, peak RSS 65,184/65,472 kB); link `sealed.exe` 0.236; pre-kernel manifest 0.025 | **1.667** (build) + 0.025 manifest | xtrace spans + cap lines |
| kernel initialization / adjudication | HOL kernel/library initialization is inside helper loading 639.580; kernel final residual/verdict serialization (`answer_end` → kernel end: `===RESIDUAL===`, `top_thm`, `report_structured` conclusion/object hashes, `===VERDICT===`, `===END===`, cap teardown) 0.016; adjudicator replay 0.004 | **0.016 + 0.004** (kernel `answer_end` → exit; adjudicator xtrace) | xtrace + markers |
| evidence serialization / replay | kernel final verdict serialization 0.016; transcript echo `cat` 0.000476; post-kernel manifest/binding prep 0.019; adjudicator replay 0.004 | **~0.024** (post-kernel shell before adjudicator 0.020 + adjudicator 0.004) | xtrace |
| kernel final justification / proof reconstruction | `attempt_end_correction` → `answer_end`: HOL Light `THEN` justification evaluation when the goal list closes (kernel primitive-rule assembly across the tactic chain); not separately split inside primitive rules | **4.762** | `TIMED_TACTIC`; 36.24% of tactic total |

Closure check of the measurement: `639.580 + 1.683 + 13.137 + 0.016 =
654.416 s`, matching `kernel_xtrace_wall = 654.417 s` and the kernel cap
`elapsed_s = 654.413 s` (0.004 s cap/wrapper delta).  Shell total xtrace
`656.186 s`; outer cap `656.391 s` (includes Python harness startup and outer
cap wrapper).

### 3.1 Tactic subphase breakdown (measured `TIMED_TACTIC` spans)

| span | wall s |
|---|---:|
| `answer_start->tactic_entry` (helper lemmas p1..p4/digit/prod/VW) | 0.1269 |
| `main_tactic_begin->before_accsteps` (goal intro/digitize) | 0.0255 |
| `before_accsteps->after_accsteps` (256-step symbolic simulation/effects) | 5.7640 |
| `after_accsteps->attempt_begin_recurrence` (final-state rewrite) | 0.1405 |
| `attempt_begin_recurrence->derive_start` (recurrence rewrites) | 0.0021 |
| `derive_start->after_splits` | 0.0754 |
| `after_splits->after_cells` | 0.0305 |
| `after_cells->after_pins` | 0.5772 |
| `after_pins->after_lows` | 0.0067 |
| `after_lows->after_bnds` | 0.0087 |
| `after_bnds->before_rounds` | 0.1995 |
| `before_rounds->after_round_data` | 0.0001 |
| `after_round_data->after_rounds` (includes probe-timed linear solves) | 0.8965 |
| `after_rounds->after_pcells` | 0.0840 |
| `after_pcells->after_rows` | 0.0598 |
| `after_rows->after_prod` | 0.1033 |
| `after_prod->after_final_hyps` / `->derive_return` | 0.0000 |
| `before_final_prove->after_final_prove` (`linear_prove "final"`) | 0.1454 |
| `after_final_prove->attempt_end_recurrence` | 0.0000 |
| `attempt_end_recurrence->attempt_begin_correction` (branch switch) | 0.0000 |
| `attempt_begin_correction->correction_start` | 0.0003 |
| `correction_start->correction_after_cell_entries` | 0.0486 |
| `correction_after_cell_entries->correction_after_add_entries` | 0.0596 |
| `correction_after_add_entries->correction_before_apply` | 0.0210 |
| `correction_before_apply->correction_done` | 0.0002 |
| `correction_done->attempt_end_correction` | 0.0000 |
| `attempt_end_correction->answer_end` (final kernel justification assembly) | 4.7616 |

### 3.2 Memory, CPU and allocation stats (actual)

| metric | value | source |
|---|---:|---|
| kernel peak group RSS / max process VmHWM | 360,164 kB / 360,164 kB | inner `cap.sh` summary |
| compile `sealed.ml` peak RSS / VmHWM | 65,184 kB / 65,472 kB | `sealed.compile.log` |
| probe compile peak RSS / VmHWM | 31,276 kB / 13,724 kB | probe cap line |
| outer cap group RSS / VmHWM | 71,876 kB / 41,848 kB | outer `cap.sh` (excludes nested `setsid` groups) |
| children rusage (capture tree, incl. probe compile) | user 658.553 s, system 11.028 s, maxrss 359,440 kB | `run.json` |
| tactic GC probes (173 `PROF` markers) | first `tactic_entry` heap 30,117,375 / live 26,391,040 words; last `correction_done` heap 40,627,711 / live 39,473,957 words; peak heap 40,627,711; peak top_heap 44,330,491 words; VmHWM 360,164 kB | `profile-report.json` `gc_stats` |
| tactic GC allocation delta (`tactic_entry` → `correction_done`) | minor 2,896,913,521 words; major 59,541,377 words (byte totals not recorded separately; OCaml word size 8 B on this host) | derived from the two recorded `PROF` counters |
| printed simulation CPU (`CPU time (user)` from `time` around `ARM_VERBOSE_STEP_TAC`) | 256 lines, sum 2.811971 s, max 0.034012 s | transcript; all 327 such lines in transcript sum 2.847261 s |

## 4. Top bottleneck by evidence

**Environment startup / helper loading** is the top bottleneck: **639.580 s
= 97.73%** of the kernel's 654.413 s capped wall time (97.44% of the outer
656.391 s).  That interval is kernel launch → end of module initialization,
i.e. `Hol_lib` + `X25_prelude_arm` + `X25_defs` + `Dev_moduli` + real-kernel
`Mont_help` replay (the preloaded image is forbidden here and was not used).
Inside the 13.137 s HOL tactic, the two largest measured pieces are symbolic
simulation/instruction effects 5.764 s (43.87%) and final kernel
justification/proof reconstruction 4.762 s (36.24%); the remaining arithmetic/
rewrite/proof-construction phases are 2.612 s, and build/compile/link is
1.667 s (<0.3% of outer wall).  Evidence for any optimization choice should
therefore target helper/library initialization first and the HOL simulation +
final justification second; no optimization was implemented in this task.

## 5. Files changed / checks

| path | change | sha256 |
|---|---|---|
| `tools/profile_sealed_check.py` | new profiling-only harness (commit `6f4b5ae2`) | `b233349214aa21ac36594699bada535f1964e98fd39400ca268c3b5311be9d36` |
| `research/receipts/xcii721-sealed-check-profile.json` | committed parsed report from this run (64,380 B) | `b6e47abe4a6e5ef15eaf0a83e199ad254ad476ca5b0df640c8679bd4c3637070` |
| `research/receipts/xcii721-sealed-check-profiling.md` | this receipt | — |
| `TODO.md` | T11.116.2 marked done in the same commit as this receipt | — |

No `src/**` or `research/sealed/**` file changed in commit `6f4b5ae2`:

```text
$ git --no-optional-locks diff --name-only 6f4b5ae2^ 6f4b5ae2 -- src research/sealed | wc -l
0
```

Harness/instrumentation checks actually run:

```text
$ python3 -m py_compile tools/profile_sealed_check.py
rc=0
$ python3 tools/profile_sealed_check.py --check-instrumentation --workdir .bench/t111116/instrumentation_check_final
{
  "commitment": "instrumentation-only preview; no capture run",
  "profile_answer_bytes": 57414,
  "profile_answer_sha256": "eff772079f9fc64f6b287b4b68d26eab768fe281216607e0b5e32b58f5512da0"
}
$ python3 research/dev-corpus/mont/test_constructor.py -v
Ran 7 tests in 0.111s
OK
```

Receipt/lint/evidence checks (actual outputs, rc):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=43 measured_kernel_sessions=2468 measured_elapsed_s=102421.085 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
rc=0
$ python3 tools/arith_boundary.py --check
arith_boundary: refusals=0
arith_boundary: check=ok
rc=0
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Focused existing tests (capped 4G):

```text
$ tools/cap.sh --timeout 120 4G -- python3 -m unittest tests.test_sealed_verdict_wording tests.test_mont_help_preloaded_image -v
Ran 15 tests in 0.736s
OK
cap.sh: group=837067 rc=0 sampled_group_peak_rss_kb=54140 max_process_vmhwm_kb=31444 elapsed_s=0.782
rc=0
```

(If `marginal_cost.py --check` reports a stale `measured_receipts` count after
this receipt adds its session footer, the follow-up refresh commit updates
`research/axis-a/marginal-cost.{json,md}` from the same ledger; no
performance claim depends on that refresh.)

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=5 elapsed_s=1312.524 max_session_s=656.391 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->

## 6. Honest limits

- One representative development-corpus capture (width-4 synthetic
  `bignum_montmul_dev_n4`, ARM) was profiled once.  No width 5–9, x86,
  production/held-out/reserve target, or coverage claim is made; timing is
  host/load/run dependent and single-run, with no variance or confidence
  interval.
- `environment_startup_and_helper_loading` is the wall interval from the shell
  launch of the kernel `cap.sh` command to the first timestamp emitted after
  all linked module initializers finish (`tek_probe` initializer).  It includes
  `cap.sh` preflight/spawn, OCaml runtime startup, and the approved
  library/kernel/helper module initialization; it cannot be split into
  per-module init times without changing the prelude/library or adding
  per-module probes, and no such split is claimed.
- `ARM_MK_EXEC_RULE` is measured as a whole wrapper interval; it includes
  `ARM_DECODES_THM` decode-theorem construction plus the function's own
  definition/proof setup, not raw decoder CPU alone.
- `ARM_ACCSTEPS_TAC` is measured as one tactic span.  It contains both
  per-instruction effect application and the tactic's arithmetic accumulator
  work; these cannot be separated without changing the simulation tactic.
  The `CPU time (user)` lines printed by HOL Light wrap only
  `ARM_VERBOSE_STEP_TAC` (256 lines, 2.812 s user sum), not the full 5.764 s
  wall simulation span.
- The final HOL interval `attempt_end_correction -> answer_end` (4.762 s) is
  the tactic-chain justification evaluation triggered when the goal list
  closes (`THEN`/`tacsequence` in HOL Light), i.e. kernel primitive-rule
  assembly of the final theorem.  Individual rule justifications were not
  instrumented; the interval is not split further and is not a separate
  external certificate-elimination system.
- No external certificate elimination/reconstruction, LRAT/DSFB replay, or
  Rust proof-emission step occurs in this pre-generated dev-corpus sealed
  capture; those required buckets are honestly marked N/A where applicable
  rather than assigned guessed numbers.  Proof compilation/linking of the
  sealed unit and the adjudicator's transcript replay are measured instead.
- The answer used for profiling is a disposable instrumented copy of the
  committed `gen_tactics.py --variant profile` width-4 tactic
  (`eff772…`), not the committed base answer (`47158978…`); it adds only
  timing/probe prints and identity-tactic markers.  The verdict fields
  (status, theorem, conclusion hash, hyp, frees, axiom mask, object digest)
  match the XCII.706 normal baseline, while `answer_sha256` necessarily
  reflects the profiling copy.
- The outer `cap.sh` group sampler does not include nested `cap.sh` children
  that call `setsid`; the kernel's own inner `cap.sh` line (360,164 kB) is the
  reported peak.  `sampled_group_peak_rss_kb` is a 0.5 s sample; VmHWM is the
  per-process high-water mark observed alive.
- The parser was corrected after the run and re-run with `--parse-only` on the
  preserved raw xtrace/transcript/capture logs; the capture itself was run once
  and no kernel or answer artifact was regenerated.
