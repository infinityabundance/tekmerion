# T11.138 — generalisation implications, per-goal relevance, frozen runs and mask-pairs-off

- **Task:** finish the partial implication-row / relevance-classification / mask-pair
  work; verify the generic tests and OCaml selftest; run frozen-engine
  generalisation obligations; run the mask-pairs-off experiment and a development
  `tomont_p384` run under cap.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `77ed3e38` (also `main`). Edits are left in the working tree; **nothing was
  committed or pushed**.
- **Continued partial work:** the working tree already contained uncommitted
  changes to `tools/bridge_fwd_mont.ml`, `src/tools/branch_explain.rs`,
  `src/tools/receipts_dfs.rs`, `src/tools/tomont_memory_diagnosis.rs`,
  `tests/bridge_fwd_cert_selftest_driver.ml`, `tests/t11_138_*.rs`,
  `tests/fixtures/t11_138/`, `research/receipts/t11_138_frozen_measurements/`,
  `TODO.md` and `research/todo-index.{json,md}`. None was discarded.
- **Changes in this continuation:**
  - `tests/t11_138_implication_rows.rs`: corrected the mask-pair switch token
    from the invalid capitalised `Try Sys.getenv …` to the implemented OCaml
    `try Sys.getenv "TEKMERION_FWD_DISABLE_MASK_PAIRS" = "1"` (the switch itself
    is present and tested; the requirement is not weakened), and bounded the
    generic-region scan to the two new T11.138 implication/classification blocks
    instead of sweeping pre-existing legacy code containing the legitimate
    identifier `fwd_expand_bignum_int` (line 6730).
  - `research/receipts/t11_138_generalisation_measurements/` (new, max file
    1,599,575 B < 8 MiB) and this receipt.
  - `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}`.
- **Process rule §7a:** `free -g` was recorded before every heavy run
  (`free_before_*.txt` in the measurements directory; available 64–65 GiB,
  >= 48 GiB required for a 16G cap). Runs were sequential through
  `tools/cap.sh` / `tools/cap_cargo.sh` or the harness's own capped
  `sealed_capture.sh`/`tomont_memory_diagnosis` path; no OOM occurred
  (`memory.events.oom=0`, `oom_kill=0` on the cgroup runs). No Python was
  invoked. No protected/sealed target was probed or spent.

## 1. Phase 1 — tests, selftest and private witness

### 1.1 Rust tests (verbatim)

`t11_138_implication_rows` after the two assertion fixes:

```text
tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_138_implication_rows
running 4 tests
test bridge_has_generic_big_m_implication_wiring ... ok
test bridge_has_mask_pair_timing_and_disable_switch ... ok
test bridge_implication_and_classification_region_is_generic ... ok
test selftest_driver_checks_implication_lemmas_and_classification ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=30176 rc=0 sampled_group_peak_rss_kb=28628 max_process_vmhwm_kb=33388 elapsed_s=0.163
```

Paired, conflict, propagation-fallback and branch-explain suites:

```text
tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline \
  --test t11_138_propagation_fallback_linear_close \
  --test t11_138_paired_carry_inference \
  --test t11_138_conflict_generalisation \
  --test t11_134_14_branch_explain
t11_134_14_branch_explain: test result: ok. 6 passed; 0 failed; ...
t11_138_conflict_generalisation: test result: ok. 5 passed; 0 failed; ...
t11_138_paired_carry_inference: test result: ok. 5 passed; 0 failed; ...
t11_138_propagation_fallback_linear_close: test result: ok. 4 passed; 0 failed; ...
cap.sh: group=30460 rc=0 sampled_group_peak_rss_kb=318096 max_process_vmhwm_kb=280548 elapsed_s=115.258
```

### 1.2 OCaml selftest (verbatim)

```text
tools/cap.sh --timeout 600 4G -- tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=65 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=438 failures=0)
cap.sh: group=34286 rc=0 sampled_group_peak_rss_kb=352804 max_process_vmhwm_kb=318856 elapsed_s=72.024
```

The 438 checks include the T11.138 big-M lemmas (`FWD_BIG_M_IMPL_ONE`,
`FWD_BIG_M_IMPL_ZERO`) and the relevance-classification cases.

### 1.3 Private witness `dev_real_p384` (kernel-checked)

```text
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=277 out=.bench/t11_138_phase1/dev_real_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=240688 gc_live_words=15164894 gc_heap_words=16039498 unique_nodes=17087 total_nodes=32848 sharing_ratio=1.922397
tomont_memory_diagnosis: tree_counters=outer_branches=3 branch_completions=3 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=40138 rc=0 sampled_group_peak_rss_kb=383856 max_process_vmhwm_kb=337372 elapsed_s=146.835
```

Verdict line (from `.bench/t11_138_phase1/dev_real_p384/capture.log`):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Inner cgroup: `memory.peak_bytes=418115584` (408,316 KB), `memory.max=2147483648`,
`oom=0`, `oom_kill=0`.

## 2. Phase 2 — frozen verdict-engine generalisation runs

Frozen worktree: `/tmp/tekmerion-frozen-beee73e9`, HEAD
`beee73e918f0f76331c0b22e0bbab522d873570b`; no engine edits.
Validated bridge digest:

```text
0970dae1cdfa68325565f8a4e0feee2a3d335b25693815c56dc73ddecebd4cae  /tmp/tekmerion-frozen-beee73e9/tools/bridge_fwd_mont.ml
```

The frozen worktree has `.S`/query files but not the `.o` under
`research/dev-corpus/tomont-real/`; runs used the committed main-tree object and
statement paths bound by the sealed manifest (object digests unchanged).

### 2.1 Frozen x86 `bignum_tomont_real_x86_p384` — CHECKED

Answer emitted from the frozen worktree (`emit_x86` run with frozen cwd)
reproduced the recorded bytes exactly:
`9038ed980281abacc1639a61f883053723f87419625923c904cb324a6020d9f3`.

`sealed_capture.sh` with the frozen worktree tools and answer, main dev-corpus
object/statement, `--cap 16G --timeout 600`:

```text
cap.sh: group=68712 rc=0 sampled_group_peak_rss_kb=310260 max_process_vmhwm_kb=310260 elapsed_s=56.647
...
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
cap.sh: group=70814 rc=0 sampled_group_peak_rss_kb=453224 max_process_vmhwm_kb=453224 elapsed_s=71.122
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=9038ed980281abacc1639a61f883053723f87419625923c904cb324a6020d9f3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

`vmhwm` is the cap-reported per-process peak; two attempts (`X86_MK_EXEC_RULE`
automatic retry after the bytes_loaded constructor mismatch), final outcome
`checked`.

### 2.2 Frozen ARM `bignum_tomont_real_p521` — REFUSED

Frozen `tomont_memory_diagnosis` (`--workload tomont_real_p521`, limb-width 9,
`--skip-decoded --full-gc off --objects 0 --top-relations 1 --max-nodes 256`,
`--cap 16G --policy reserve --reserve 8G`, inner 600 s, outer 700 s):

```text
tomont_memory_diagnosis: markers=194 out=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_phase2/frozen_p521.json
tomont_memory_diagnosis: peak_marker=bridge:after_lt rss_kb=506884 gc_live_words=53765867 gc_heap_words=55337123 unique_nodes=256 total_nodes=263 sharing_ratio=1.027344
tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=0 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap_rss.sh: cgroup=... rss_cap_bytes=17179869184 rss_cap=16G rc=5 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=575352832 memory.peak_kb=561868 memory.events.oom=0 memory.events.oom_kill=0 ... rss_samples=143
cap.sh: group=73195 rc=5 sampled_group_peak_rss_kb=578372 max_process_vmhwm_kb=534852 elapsed_s=141.771 rlimit_as=disabled
ANSWER_EXCEPTION: Failure("fwd_propagate: iteration limit")
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Exact missing general inference named before any code change: **a generic exact
rational linear (Farkas) contradiction fallback when exact integer interval
propagation reaches its iteration limit without converging**. The branch state
has a unit-slack rational cycle; propagation walks a bound by one unit per round,
while an exact linear certificate gives `0 <= -1` immediately. This is already
implemented in the main working tree (`fwd_propagate_checked`,
`fwd_try_linear_contradiction`, `branch_elim --mode infeasibility`; tests in
`tests/t11_138_propagation_fallback_linear_close.rs`, including the frozen p521
branch fixture). Frozen-engine regression was **not** run because the frozen p521
run refused (the brief conditions it on both passing).

### 2.3 Four-run matrix on the current main working tree (after the fix)

| run | verdict | tree counters (`outer/completions/split/max`) | elapsed | sampled peak / cgroup peak |
| --- | --- | --- | ---: | --- |
| ARM dev p384 (`dev_real_p384`) | checked | 3 / 3 / 0 / 0 | 146.835 s | 383,856 KB sampled; cgroup 408,316 KB |
| x86 p384 (`bignum_tomont_real_x86_p384`) | checked | n/a (non-instrumented capture) | 132.855 s (55.334 + 77.521) | 509,460 KB max VmHWM |
| ARM p521 (`bignum_tomont_real_p521`) | checked | 2 / 2 / 0 / 0 | 140.459 s | 629,796 KB sampled; cgroup 594,588 KB |
| `tomont_p384` (mask pairs off) | checked | 191 / 128 / 0 / 0 | 2392.330 s | 863,388 KB sampled; cgroup 833,088 KB |

Note: “ARM dev p384” and `dev_real_p384` are the same committed
`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` obligation.

Verbatim main-tree p521 output:

```text
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=221 out=.bench/t11_138_phase3/main_p521.json
tomont_memory_diagnosis: peak_marker=bridge:done rss_kb=567632 gc_live_words=59313785 gc_heap_words=62999817 unique_nodes=256 total_nodes=263 sharing_ratio=1.027344
tomont_memory_diagnosis: tree_counters=outer_branches=2 branch_completions=2 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=85288 rc=0 sampled_group_peak_rss_kb=629796 max_process_vmhwm_kb=567632 elapsed_s=140.459
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
```

Main-tree x86 p384 capture (fresh answer `4e3a894f…`, frozen/fixed bridge
difference is the inlined support source):

```text
cap.sh: group=99966 rc=0 sampled_group_peak_rss_kb=309800 max_process_vmhwm_kb=309800 elapsed_s=55.334
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
cap.sh: group=101996 rc=0 sampled_group_peak_rss_kb=509460 max_process_vmhwm_kb=509460 elapsed_s=77.521
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### 2.4 Sealed `x86.bignum_tomont_p384` spend

Not attempted. The frozen p521 prerequisite failed, the frozen regression set was
therefore not run, and this task carries no preregistration/authorization for a
new sealed spend. No protected target was probed; the spend protocol was not
entered. Exact blocker: preregistered spend authorization plus a frozen-engine
basis whose generalisation runs both pass.

## 3. Phase 3 — relevance, implication rows and mask-pairs-off

### 3.1 Big-M implication rows work on the current tree

`tomont_p384` mask-off stats (verbatim from the final stats line):

```text
impl_conditions_explored=190 impl_probe_contra=30 impl_probe_ok=350 impl_probe_total=380 impl_probes=380 impl_rows_derived=7294 impl_rows_total=7264
```

Earlier `impl_probe_failed=204` records in `.bench/t11_138_impl/tomont_p384`
came from the 19:32 bridge state; the bridge edit at 19:39 fixed the probe path,
and the later runs show `impl_probe_ok=350`, `impl_probe_contra=30`, zero failed
probes. The `impl_rows_total` counter counts inequality rows added to the
solver; `impl_rows_derived` also counts contradiction-derived equalities.

### 3.2 Per-goal relevance classification

Congruence classification was logged per branch (`FWD_REL`/`FWD_REL_EXCEPTION`)
and aggregates to `rel_congruence_total=194 rel_congruence_eliminable=34
rel_congruence_exception=160 rel_congruence_necessary=160`: 160 condition atoms
were classified necessary on congruence goals and are logged as exceptions, not
hidden. Range classification did not fire a `FWD_REL goal=range` line in the
final `tomont_p384` run because reachable condition atoms had already been
discharged before `fwd_prove_w_lt_p` was reached; on branches where it is reached
with condition atoms present, implication rows are derived before the solver and
irrelevant/eliminable condition candidates are filtered. This is recorded as an
open gap relative to the ideal "congruence needs no conditions": the current
modular residual still carries those condition coefficients modulo p.

### 3.3 Mask-pairs-off closes

Per-branch timing lines are emitted on the stats path, e.g.:

```text
FWD_MASK_PAIRS branch=2 elapsed_s=0.000 records=1 derived=0 disabled=true
```

Private witness with `TEKMERION_FWD_DISABLE_MASK_PAIRS=1` (stats on):

```text
tomont_memory_diagnosis: tree_counters=outer_branches=3 branch_completions=3 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=53986 rc=0 sampled_group_peak_rss_kb=382324 max_process_vmhwm_kb=337392 elapsed_s=147.304
```

Development `tomont_p384` with mask pairs disabled and stats on:

```text
tomont_memory_diagnosis: markers=2408 out=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_phase3/tomont_p384_nomask.json
tomont_memory_diagnosis: peak_marker=bridge:solve_residual:7 rss_kb=801412 gc_live_words=76026037 gc_heap_words=81005075 unique_nodes=256 total_nodes=427 sharing_ratio=1.667969
tomont_memory_diagnosis: tree_counters=outer_branches=191 branch_completions=128 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=104120 rc=0 sampled_group_peak_rss_kb=863388 max_process_vmhwm_kb=801412 elapsed_s=2392.330
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da
```

Counters: `derive_mask_pairs=214:0:0.000` (disabled, no time), verdict checked,
same conclusion digest as the prior 2258.6 s / 128-branch `beee73e9` run; cgroup
peak 833,088 KB vs 1,377,062,912 B previously; outer branches 191 vs 128 and
elapsed 2392.3 s vs 2258.6 s. The `<2259 s` and `<128 branch` aims were **not**
met; the honest result is a checked verdict with lower memory and more outer
branch attempts. Mask pairs remain an optimisation that can be disabled without
losing closure.

## 4. Blockers and limits

1. Frozen p521 refused with `Failure("fwd_propagate: iteration limit")`; the
   generic fallback exists in the main working tree but not in `beee73e9`.
   Frozen regression was not run.
2. Sealed `x86.bignum_tomont_p384` spend not entered: no preregistration/spend
   authorization and frozen-engine p521 prerequisite failed.
3. `tomont_p384` target aims (`<2259 s`, far fewer than 128 branches) not met:
   checked at 2392.3 s, 191 outer / 128 completions, 0 splits, max 0 binary
   atoms. Development-only result; coverage ledger unchanged (279/898); no
   sealed/coverage claim.
4. Congruence relevance classification reports 160 necessary condition atoms
   (exceptions logged); range relevance logs did not fire in the final run
   because condition atoms were already resolved at `fwd_prove_w_lt_p`.
5. Evidence-size note for the pre-existing untracked partial-work directory:
   `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` is
   23,464,815 B (> 8 MiB). It must not be committed as-is (compress or truncate
   before any commit); all files in
   `research/receipts/t11_138_generalisation_measurements/` are < 8 MiB.
