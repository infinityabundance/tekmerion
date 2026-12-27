# T11.139.17 — CMUL p256 allocation-amplification diagnosis (instrumented, bounded)

- **Date:** 2026-12-27 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, starting branch `staging`, starting
  commit `e2e5d642c614786c3f1cd2a4876683b025a10e66` (given in the brief).
- **Scope:** measurement-only diagnosis of the emitted
  `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` constant-multiply-modulo (CMUL)
  tactic allocation surge, native instrumentation in
  `src/tools/tomont_memory_diagnosis.rs`, bounded 6G instrumented captures, and this
  receipt plus measurement directory.
- **Measurement directory:**
  `research/receipts/t11_139_cmul_allocation_diagnosis_measurements/` (all files
  below 8 MiB; largest file `run2_console.out` 947,796 bytes).
- **No protected or sealed proof was read.** Only the public query from
  `.bench/problems.json`, the development object
  `.bench/objfiles/x86/p256/bignum_cmul_p256.o`, the saved emitted tactic
  `research/receipts/t11_138_mask_semantics_p256_measurements/cmul_p256_emitted.tactic`,
  and HOL Light library source `.bench/hol-light/int.ml` were inspected. No sealed
  query, answer, artifact, admission policy, coverage ledger or protected proof
  file was modified or consulted. No held-out evaluation was run. No refreeze was
  performed. No split limit was changed (`fwd_split_limit=4` unchanged). No
  task/modulus/register special case was added to production code.
- **Git:** this subagent performed no git write operation; commit/push remains with
  the orchestrator.

## 0. Rule compliance, deviations and disclosures

1. **Python:** no Python interpreter was invoked in this work (no scripts, edits,
   builds, tests, measurements or verification used Python).
2. **Allowed writes:** the tracked source change is limited to
   `src/tools/tomont_memory_diagnosis.rs` (a non-verdict native measurement
   harness), plus `TODO.md`, `research/todo-index.*`, and this receipt and its
   measurement directory. The tracked production OCaml files are unchanged:
   `tools/bridge_cmul.ml` sha256
   `afaba16b768fec63eb021aee018b44b63a0e617a3053c9ad252fca14175ff107`,
   `tools/bridge_fwd_mont.ml` sha256
   `57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2`,
   `tools/tomont_memory_probe.ml` sha256
   `606d4223a61283fe6f693f0f19c3fe3631e4307f9715fdd9d93587d76f86faa5`.
   `src/tools/tomont_memory_diagnosis.rs` sha256 after the edit is
   `ccefdef797848a4fdece735167778fb0a225c4c36ccca04a1ffe3ad848f74782`.
   No `tools/emit.rs` edit; re-emitting the answer with the current debug x86
   emitter gave the byte-identical saved tactic
   `402362d8f94e9de5b651ee9cfad0ee97c98863849a4b3814a59090ba6886fd2a`
   (417,615 bytes; `emit_fresh.out`). No frozen/re-emission invariant was changed;
   the instrumented tactics are throw-away measurement copies.
3. **Resource discipline and run sequence (disclosure of harness/build iterations):**
   - An initial accidental pair of concurrent capped cargo commands was refused
     by the heavy-session lock for the test and aborted under an 8G build cap
     (signal 6) for the build; no proof or kernel result was involved. A subsequent
     direct `cargo test` under `tools/cap.sh 12G` used the default debug profile and
     hit an LLVM out-of-memory abort at the cap; it was rerun sequentially with
     `tools/cap_cargo.sh` (debug disabled), which succeeded. All later builds/tests
     were one at a time and capped.
   - The first two attempted instrumented captures failed at OCaml compile time
     (harness-inserted syntax/type errors: parse error around the final tactic
     wrapper, then a tactic-vs-goal type error in identity markers); no HOL proof
     ran and no cap fired. Both were fixed in the native harness before the two
     reported runs.
   - **No 16G run was executed.** Both reported captures used a 6G cap after
     recording `free -g` (available 88 GiB and 84 GiB; the 3× preflight requires
     18 GiB and passed). One heavy capture ran at a time. A cap fired in both runs
     and is recorded as a bounded measurement result (not a verdict, not retried at
     a higher cap).
   - Both scratch workdirs are under `.bench/t11_139_cmul_diag/` (git-ignored);
     results were extracted into the receipt measurements directory and scratch
     was removed after extraction. Free disk remained above 7 GiB.
4. **Measurement behavior:** the stage instrumentation is applied only to a
   throw-away copy of the saved emitted tactic. It reads garbage-collection (GC),
   RSS and term-DAG (directed acyclic graph) statistics and wraps tactics with
   identity markers; it does not alter theorem results or the emitted answer. The
   `--full-gc` measurements in run 2 call `Gc.stat ()` at selected markers; that
   measurement overhead is disclosed in §3.2 and is not production behavior.

## 1. Instrumentation added

`src/tools/tomont_memory_diagnosis.rs` gains a measurement-only CMUL stage
instrumenter (native Rust, unit-tested):

- `CMUL_MEM_STAGE_HELPER`: injects compact `MEM_STAGE` lines (and `Tek_mem_probe`
  marks) as a leading binding inside the emitted tactic expression. Each line
  reports sequence, label, wall seconds, RSS in kB from `/proc/self/statm`,
  `Gc.quick_stat ()` live/heap/top-heap/free/minor/major/promoted words, minor and
  major collection counts, and (when enabled) a full-GC live measurement.
  `TEK_MEM_STAGE_FULL_GC` supports comma-separated `all`, exact labels, or
  `prefix:<text>` selectors.
- `cmul_mem_stage_patches()`: 37 strict unique-anchor insertions across the generic
  CMUL bridge stages (`BRIDGE_CMUL_TAC` pipeline boundaries, `cmr_propagate`,
  `cmr_derive_shift_facts`, `cmr_forced_eqs`, `cmr_eliminate`, `cmr_solve_linear`,
  `cmr_combine_theorems`, `cmr_split_conditions_go`, `cmr_try_force_atom_once`
  (entry/prove/prove-done/prove-failed), `cmr_try_force_atom`,
  `cmr_try_force_bound`, `cmr_try_contradiction`, `cmr_prove_w_lt_p`, and the
  close-branch stage chain). No task id, modulus literal or register name is used.
- `wrap_cmul_simulation()`: replaces the x86 `X86_ACCSTEPS_TAC <exec> [<anums>]
  (<range>)` call with an equivalent `MAP_EVERY` wrapper using the same
  `X86_ACCSTEP_TAC` arguments, printing `MEM_STAGE` before and after every step;
  no step is added or removed.
- `instrument_cmul_final_tactic()`: inserts markers around the post-simulation
  closing stages and wraps the final `BRIDGE_CMUL_TAC <modulus>` application,
  reading the modulus argument from the answer text.
- `pub fn instrument_cmul_answer(...)`: applies all anchors, refusing any mismatch
  (strict occurrence count 1) and returning metadata.
- CLI helper `--instrument-tactic-in <file> --instrument-tactic-out <file>` on the
  native `tomont_memory_diagnosis` binary; it neither generates nor runs a capture.
- Unit tests `cmul_mem_stage_instrumentation_anchors_and_markers` (instrument the
  saved CMUL answer; checks anchors, markers and refusal of non-CMUL text) and
  `parses_mem_stage_lines`. `tools/tomont_memory_probe.ml` was compiled as the
  measurement-only module `Tek_mem_probe` inside the throw-away capture to report
  `TEK_MEM` term-DAG statistics at coarse anchors.

Instrumentation command and result (`instrument.out`, `instrument_run2.out`):

```text
tools/cap.sh --timeout 60 2G -- target/debug/tomont_memory_diagnosis \
  --instrument-tactic-in research/receipts/t11_138_mask_semantics_p256_measurements/cmul_p256_emitted.tactic \
  --instrument-tactic-out research/receipts/t11_139_cmul_allocation_diagnosis_measurements/cmul_p256_instrumented_run1.tactic
tomont_memory_diagnosis: instrumented ... -> ... bytes=428076 replacements=44
cmul_p256_instrumented_run1.tactic sha256=218bc3cca64c6adf82f8fafbb6b3a7e771252c652198cf6e65a01696ddd505f3
cmul_p256_instrumented_run2.tactic sha256=f54a8db4c4a23339f79b88b9fc03d4c9e152ccf11d857733a3d5dd3b5b9eda69
```

## 2. Exact bounded commands and verbatim resource lines

Both captures used the measurement driver
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`
(derived from the saved `capture_emitted_core.sh`; it does not emit or adjudicate,
compiles `tek_mem_probe.ml`, and runs the supplied instrumented tactic through
`X86_MK_CORE_EXEC_RULE` and `.bench/hol-light-stamp3`).

### 2.1 `free -g` before each run (verbatim)

`free_before_run1.txt`:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          36          87           0           2          88
Swap:            125          87          37
```

`free_before_run2.txt`:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          40          83           0           1          84
Swap:            125          87          38
```

### 2.2 Run 1 — quick-stat GC/RSS stages, 6G cap

Command (one heavy run):

```text
TEK_MEM_PROBE_FULL_GC=off TEK_MEM_PROBE_MAX_NODES=50000 TEK_MEM_PROBE_TOP_RELATIONS=0 \
TEK_MEM_PROBE_OBJECTS=0 TEK_MEM_PROBE_SKIP_DECODED=1 \
tools/cap.sh --timeout 900 6G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p256/bignum_cmul_p256.o \
  --query research/receipts/t11_139_cmul_allocation_diagnosis_measurements/query_cmul_p256.txt \
  --tactic research/receipts/t11_139_cmul_allocation_diagnosis_measurements/cmul_p256_instrumented_run1.tactic \
  --workdir .bench/t11_139_cmul_diag/run1 --cap 6G --timeout 300 \
  > research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run1.out 2>&1
```

Verbatim preflight, final console tail and cap lines (`run1_console.out`,
`run1.out`):

```text
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
...
MEM_STAGE seq=172 label=cmr:force_atom_once:prove:ths_66:atoms_25:v_0:n_0 wall_s=2.989 rss_kb=453512 gc_live_words=52871595 gc_heap_words=53745820 gc_top_heap_words=55733755 gc_free_words=421090 gc_minor_words=15913712621 gc_major_words=253662815 gc_promoted_words=251048126 gc_minor_collections=60767 gc_major_collections=86 gc_forced_major=0 gc_compactions=0 gc_full=0 gc_full_ms=0.000 gc_full_live_words=-1 gc_full_heap_words=-1 gc_full_top_heap_words=-1 gc_full_free_words=-1
Fatal error: allocation failure during minor GC
cap.sh: group=3336770 rc=134 sampled_group_peak_rss_kb=6005092 max_process_vmhwm_kb=6005092 elapsed_s=144.930
cap.sh: group=3335721 rc=134 sampled_group_peak_rss_kb=6032868 max_process_vmhwm_kb=6005092 elapsed_s=155.897
```

Run 1 is recorded **`capped_at_6G`** (measurement-only; no verdict, no higher-cap
retry). The stage-helper wall clock is relative to the helper's creation inside
the emitted tactic expression; the cap's `elapsed_s=144.930` also includes
initialization of the linked HOL Light prelude module and the inlined answer's
definition evaluation. `MEM_STAGE seq=0 label=instrumentation:start` appears at
console line 22,042 (after 22,041 lines of prelude/prover output); the first
`TEK_MEM` mark reports `cpu_s=55.073269`, and `top:before_tactic` is at helper
`wall_s=0.722`. The cap elapsed before the helper's first mark is thus not
attributed by this instrumentation (prelude module initialization), and no
allocation surge was observed after the helper started until the final
`INT_ARITH_TAC` attempt.

### 2.3 Run 2 — focused full-GC live measurement, 6G cap

Command (one heavy run; same tactic sources, focused `TEK_MEM_STAGE_FULL_GC`
selectors):

```text
TEK_MEM_PROBE_FULL_GC=off TEK_MEM_PROBE_MAX_NODES=50000 TEK_MEM_PROBE_TOP_RELATIONS=0 \
TEK_MEM_PROBE_OBJECTS=0 TEK_MEM_PROBE_SKIP_DECODED=1 \
TEK_MEM_STAGE_FULL_GC=prefix:top:,prefix:cmr:pipe:entry,prefix:cmr:close:entry,prefix:cmr:close:before_propagate,prefix:cmr:close:after_propagate,prefix:cmr:solve_residual:entry,prefix:cmr:solve_residual:bad,prefix:cmr:force_atom:attempt,prefix:cmr:force_atom_once:entry,prefix:cmr:force_atom_once:prove \
tools/cap.sh --timeout 900 6G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p256/bignum_cmul_p256.o \
  --query research/receipts/t11_139_cmul_allocation_diagnosis_measurements/query_cmul_p256.txt \
  --tactic research/receipts/t11_139_cmul_allocation_diagnosis_measurements/cmul_p256_instrumented_run2.tactic \
  --workdir .bench/t11_139_cmul_diag/run2 --cap 6G --timeout 300 \
  > research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run2.out 2>&1
```

Verbatim preflight, final lines and cap lines (`run2_console.out`, `run2.out`):

```text
cap.sh: preflight memory available_gb=87 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
MEM_STAGE seq=182 label=cmr:force_atom_once:prove:ths_66:atoms_25:v_0:n_0 wall_s=8.459 rss_kb=359768 gc_live_words=13344950 gc_heap_words=20206910 gc_top_heap_words=43957755 gc_free_words=6792660 gc_minor_words=15913705041 gc_major_words=253773730 gc_promoted_words=251156409 gc_minor_collections=61058 gc_major_collections=236 gc_forced_major=50 gc_compactions=0 gc_full=1 gc_full_ms=105.343 gc_full_live_words=13345278 gc_full_heap_words=20206910 gc_full_top_heap_words=43957755 gc_full_free_words=6792332
Fatal error: allocation failure during minor GC
cap.sh: group=3360858 rc=134 sampled_group_peak_rss_kb=6000144 max_process_vmhwm_kb=6000144 elapsed_s=149.547
cap.sh: group=3359504 rc=134 sampled_group_peak_rss_kb=6027964 max_process_vmhwm_kb=6000144 elapsed_s=160.093
```

Run 2 is also recorded **`capped_at_6G`** (measurement-only; no verdict). Full-GC
measurements add `gc_full_ms` ~105–143 ms per selected marker and 50 forced major
collections by the last marker; this overhead is measurement-only. They do not
prevent the final failure.

## 3. Measured stages and separation of memory dimensions

All numbers below are derived from `run1_prove_deltas.txt`, `run2_full_gc.txt`,
`run1_tek_mem.txt`, `key_numbers.txt` and the saved consoles in the measurement
directory. Words are 8-byte OCaml words; `rss_kb` is the reading from
`/proc/self/statm` in the helper.

### 3.1 Stages before `solve_residual` are flat (run 1)

- `top:before_tactic` (after answer-definition evaluation): `wall_s=0.722`,
  `rss_kb=310320`, quick `gc_live_words=33,985,573`, `gc_heap_words=34,264,382`.
- Simulation steps `sim:1` through `sim:41`: RSS stays 310,384 kB; quick live
  words move from 33,985,573 to 32,854,920 (`sim:41:after`), heap from 34,264,382
  to 33,143,983. No step exceeds the baseline by more than ~20 MB of live heap.
- Post-simulation (`top:after_discard_state`): `wall_s=1.544`, `rss_kb=310412`,
  live 33,583,591, heap 33,865,816.
- CMUL pipeline (`cmr:pipe:entry` to `cmr:pipe:after_split_conditions_2`):
  `wall_s=1.560` to `2.102`, RSS 310,572 to 312,240 kB, live 33,661,229 to
  35,123,283; every step is small (the largest single step adds ~1.5 MB least-
  significant live words). `cmr:rewrite_product_tac` and
  `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` do not show a surge.
- Close entry through propagation/shift facts/forced equality: `wall_s=2.162`
  to `2.217`, `rss_kb=312368` throughout; `rows=22`, `atoms=57`, `tbl=57`,
  `propagate` iterations 0/1 change `tbl` from 57 to 57; `shift_facts` facts=6;
  `forced_eqs` forced=1.
- First `solve_residual`: `rows=23`, `forced=1`, `cmr_eliminate` basis=23,
  residual atoms=12, `bad=9`. `cmr_eliminate` itself costs ~1 ms and no net live
  growth.

Term-DAG measurements from `TEK_MEM` (run 1, `run1_tek_mem.txt`) show expression
size is small and does not explode:

| marker | unique nodes | total nodes | sharing ratio | max depth | asl count |
|---|---:|---:|---:|---:|---:|
| `top:before_tactic` | 322 | 322 | 1.000 | 29 | 0 |
| `top:after_discard_state` | 1,326 | 4,657 | 3.512 | 69 | 30 |
| `cmr:pipe:entry` | 1,326 | 4,657 | 3.512 | 69 | 30 |
| `cmr:pipe:after_split_conditions_2` | 5,004 | 9,443 | 1.887 | 261 | 30 |

Thus the failure is not term-expression expansion or retained form size in the
goal/assumption state.

### 3.2 Earliest disproportionate operation: failed `INT_ARITH_TAC` attempts in `cmr_try_force_atom_once`

`solve_residual` iterates the nine bad residual atoms and calls
`cmr_try_force_atom` on the first atom; its attempt schedule is
`(max_rows, fuel) = (2,1), (3,2), (4,2), (6,3), (8,3), (10,5), (12,6)`.
Each `cmr_try_force_atom_once` builds a closure of rows and calls
`prove(bridge_mk_imps ths goal, INT_ARITH_TAC)` twice (`v=0` and `v=1`).
The observed closure sizes and cumulative allocation deltas (run 1,
`run1_prove_deltas.txt`; `alloc_words = minor_words + major_words -
promoted_words`) are:

| stage / closure | `ths` / `atoms` | wall delta | minor words delta | major words delta | promoted words delta | RSS change |
|---|---:|---:|---:|---:|---:|---:|
| `prove` `ths_9` v0 | 9 / 4 | 0.002 s | 786,410 | 5,077 | 4,903 | 0 |
| `prove` `ths_30` v0 | 30 / 12 | 0.006 s | 3,145,684 | 13,970 | 14,406 | +16 kB |
| `prove` `ths_30` v1 | 30 / 12 | 0.005 s | 2,621,374 | 13,211 | 11,310 | +12 kB |
| `prove` `ths_33` v0 | 33 / 13 | 0.007 s | 3,669,926 | 31,418 | 31,364 | +16 kB |
| `prove` `ths_33` v1 | 33 / 13 | 0.007 s | 3,145,692 | 23,261 | 20,815 | +12 kB |
| `prove` `ths_43` v0 | 43 / 17 | 0.011 s | 4,718,464 | 74,059 | 69,469 | +20 kB |
| `prove` `ths_43` v1 | 43 / 17 | 0.010 s | 4,456,357 | 87,178 | 86,989 | +12 kB |
| `prove` `ths_57` v0 | 57 / 23 | **0.481 s** | **136,051,276** | **27,970,095** | 27,967,730 | +56,192 kB |
| `prove` `ths_57` v1 | 57 / 23 | 0.238 s | 59,506,049 | 11,619,044 | 11,614,539 | +84,864 kB |
| `prove` `ths_66` v0 (entry) | 66 / 25 | 0.001 s pre-call | 262,143 | 0 | 490 | — |

The earliest operation with disproportionate growth is the `INT_ARITH_TAC` call
for closure `ths_57` at `atoms_23`, `v=0` (pre-marker `seq=168` to pre-marker
`seq=169`): it allocates **1,088,410,208 bytes** (136,051,276 minor words) and
promotes **223,760,760 bytes** (27,970,095 major words; 27,967,730 promoted), with
net cumulative allocation **1,088,429,128 bytes** (136,053,641 words) in 0.481 s.
This is **28.8×** the minor-word allocation and **377.7×** the major-word
allocation of the immediately preceding `ths_43` v0 call
(4,718,464 minor / 74,059 major words, 37,747,712 / 592,472 bytes) for a 1.33×
increase in hypothesis count (43→57). The next attempt builds closure
`ths_66`/`atoms_25`; its first `INT_ARITH_TAC` call (`seq=172`, `v=0`) is where the
6G cap fires. All `prove` calls in this table fail (no `prove_done` marker appears;
`prove_failed` markers appear in run 2) and are caught by `try_val`'s
`with Failure _ -> None`.

Run 2 (`run2_full_gc.txt`, full-GC live measurement) separates retained state from
transient allocation:

| marker | quick live words | full-GC live words | full-GC heap words | full-GC time | RSS kB |
|---|---:|---:|---:|---:|---:|
| `top:before_tactic` | 34,070,798 | 12,722,049 | 19,580,222 | 114.865 ms | 310,832 |
| `cmr:close:before_propagate` | 13,377,402 | 13,342,652 | 20,194,622 | 107.648 ms | 311,832 |
| `cmr:solve_residual:entry` | 13,359,764 | 13,344,351 | 20,194,622 | 105.648 ms | 311,832 |
| `prove` `ths_57` v0 (before) | 13,344,887 | 13,345,183 | 20,194,622 | 105.860 ms | 311,832 |
| `prove_failed` `ths_57` v0 (after) | 41,255,834 | 13,345,166 | 20,211,006 | 143.475 ms | 359,768 |
| `prove_failed` `ths_57` v1 (after) | 24,957,613 | 13,344,934 | 20,215,102 | 121.954 ms | 359,768 |
| `prove` `ths_66` v0 (before) | 13,344,950 | 13,345,278 | 20,206,910 | 105.343 ms | 359,768 |

The retained full-GC live heap is flat at ~13.345 million words (~106.8 MB) from
after simulation through every failed attempt and up to the final marker. The
large quick-heap values after failures (e.g. 41,255,834 words) are uncollected
transient garbage, not retained theorem state; a full GC returns them to the
same ~13.345 million-word live set. Consequently:

- **Live heap vs cumulative allocation:** live heap (full-GC) is flat; cumulative
  allocation in one `INT_ARITH_TAC` call reaches >1 GB at `ths_57` and over the
  remaining cap budget at `ths_66`.
- **Retained theorem/list state:** small and bounded (`asl_count=30`, `rows=22–23`,
  `forced=1`, `tbl=57`, closure `ths` up to 66); the failed attempts retain no
  growing theorem state.
- **Expression size:** small (`unique_nodes` 1,326→5,004; `total_nodes`
  4,657→9,443; max depth 69→261); no expansion explosion.
- **Repeated construction:** the closure goals are not identical duplicates; they
  grow with the schedule (`ths` 9, 30, 33, 43, 57, 66; `atoms` 4, 12, 13, 17, 23,
  25). The cost is super-linear in a single call's hypothesis/atom count, not a
  cache miss on identical goals.

## 4. Conclusion, blocker and exact next lead

**Earliest responsible operation:** the HOL Light `INT_ARITH_TAC` call generated
by `cmr_try_force_atom_once` (inside `cmr_try_force_atom`, called from
`cmr_close_branch_tac`'s `solve_residual`) on closure `ths_57`/`atoms_23` (value
`v=0`), which allocates 1.088 GB in 0.481 s and promotes 224 MB; the next
closure `ths_66`/`atoms_25` first call exceeds the 6G cap. In this HOL Light,
`INT_ARITH` is implemented by normalizing the negated formula and calling
`REAL_ARITH` (`.bench/hol-light/int.ml` lines 674–705/2193–2317), so the observed
cost is the general real-arithmetic decision procedure's transient state on a
66-hypothesis/25-atom integer linear problem. It is not a retained theorem leak,
not term-expression expansion, and not a captured-tactic rewrite blow-up.

**No semantic fix was applied.** The evidence does not support a smallest
production correction within this brief's allowed writes:

1. A failed-proof reclamation/GC change (the pattern used in
   `tools/bridge_fwd_mont.ml`'s `fwd_reclaim_after_failure`) is directly refuted
   as a fix: run 2's full-GC measurements show retained live heap is already flat
   and that the 6G cap fires inside a single `INT_ARITH_TAC` call (its entry live
   heap is only ~13.345 million words).
2. Adding an assumption-count guard or a bounded linear-certificate prover to the
   CMUL closure search would require editing `tools/bridge_cmul.ml`, which is
   outside this brief's allowed-writes list, and a guard alone would convert the
   allocation failure into a caught tactic failure rather than closing the goal;
   there is no measured evidence it would produce a verdict for `cmul_p256`.
   Changing that file would also change emitted answer bytes and requires an
   orchestrator refreeze/re-emission decision.
3. No caching/dedup or repeated-construction fix is supported: the failing calls
   are distinct closures, and retained/list state is small.

**Exact next lead:** instrument and bound the CMUL closure proof calls in
`tools/bridge_cmul.ml` (`cmr_try_force_atom_once`, `cmr_try_force_bound`,
`cmr_try_contradiction`, and the other `prove(..., INT_ARITH_TAC)` calls in that
file) using the existing general machinery in `tools/bridge_fwd_mont.ml`
(`fwd_int_arith_guard_limit`/`fwd_guarded_int_arith` and the exact rational
linear-certificate prover `fwd_linear_cert_prove`), and/or reduce the hypothesis
bundle delivered to `INT_ARITH_TAC`: at `ths_66`, only `eq_ths` (bounded by
`max_rows`) are closure equations while `bnd_ths` attaches up to two bound
theorems for every atom in the closure; pruning bounds to atoms actually needed
by the selected rows/target or replaying a bounded certificate could shrink the
real-arithmetic problem from 66 hypotheses/25 atoms to a linear-scale one. This
needs orchestrator authorization for `tools/bridge_cmul.ml` and a re-emission /
refreeze decision; no claim is made that it closes the goal until measured.

## 5. Tests and checks (verbatim)

Native harness tests after the final edit (one capped run):

```text
$ tools/cap_cargo.sh --timeout 300 12G -- cargo test --offline --lib -- tomont_memory_diagnosis
running 7 tests
test tools::tomont_memory_diagnosis::tests::cmul_mem_stage_instrumentation_anchors_and_markers ... ok
test tools::tomont_memory_diagnosis::tests::compile_policy_appends_to_existing ... ok
test tools::tomont_memory_diagnosis::tests::find_sim_matches_is_utf8_byte_safe ... ok
test tools::tomont_memory_diagnosis::tests::parses_mem_stage_lines ... ok
test tools::tomont_memory_diagnosis::tests::parses_tek_lines ... ok
test tools::tomont_memory_diagnosis::tests::rss_stage_attribution_splits_at_boundary ... ok
test tools::tomont_memory_diagnosis::tests::tree_counters_from_markers_are_derived_not_invented ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 1379 filtered out; finished in 0.01s
cap.sh: group=3375782 rc=0 sampled_group_peak_rss_kb=26348 max_process_vmhwm_kb=26644 elapsed_s=0.052
```

Fresh emission check (unchanged emitted bytes):

```text
$ tools/cap.sh --timeout 60 2G -- target/debug/emit_x86 --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --mode answer --out .bench/t11_139_cmul_diag/fresh2.tactic
wrote .bench/t11_139_cmul_diag/fresh2.tactic mode=answer ... bytes=417615
402362d8f94e9de5b651ee9cfad0ee97c98863849a4b3814a59090ba6886fd2a  .bench/t11_139_cmul_diag/fresh2.tactic
402362d8f94e9de5b651ee9cfad0ee97c98863849a4b3814a59090ba6886fd2a  research/receipts/t11_138_mask_semantics_p256_measurements/cmul_p256_emitted.tactic
cap.sh: group=3374848 rc=0 sampled_group_peak_rss_kb=17220 max_process_vmhwm_kb=19268 elapsed_s=0.336
```

Queue/index and receipt lint results are recorded in
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/checks.out`
(verbatim from that file):

```text
=== todo_index ===
todo_index: wrote research/todo-index.json (2164080 B) and research/todo-index.md (1297967 B); total=3671 open=2071 done=1600 active=116 open_backlog=1955 archive=1600
=== todo_index --check ===
todo_index: OK
=== todo_lint ===
todo_lint: OK TODO.md=98120 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
=== receipt_lint ===
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 6. Files added or changed

- `src/tools/tomont_memory_diagnosis.rs` — measurement-only CMUL stage
  instrumentation, CLI helper, tests.
- `research/receipts/t11_139_cmul_allocation_diagnosis.md` — this receipt.
- `research/receipts/t11_139_cmul_allocation_diagnosis_measurements/` —
  `run_capture.sh`, `query_cmul_p256.txt`, `cmul_p256_instrumented.tactic`,
  `cmul_p256_instrumented_run1.tactic`, `cmul_p256_instrumented_run2.tactic`,
  `instrument.out`, `instrument_run2.out`, `emit_fresh.out`, `run1.out`,
  `run2.out`, `run1_console.out`, `run2_console.out`, `run1_mem_stage.txt`,
  `run2_mem_stage.txt`, `run1_tek_mem.txt`, `run1_prove_deltas.txt`,
  `run2_full_gc.txt`, `key_numbers.txt`, `free_before_run1.txt`,
  `free_before_run2.txt`, `checks.out`, `receipt_lint.out`, `todo_index.out`,
  `todo_lint.out`.
- `TODO.md` — T11.139.17 progress note.
- `research/todo-index.*` — regenerated by `target/debug/todo_index --root .`.

No bridge, engine, emitter, frozen, sealed, admission or coverage file was
changed by this work.
