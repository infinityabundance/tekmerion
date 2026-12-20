# T11.126.10 — bounded generic binary-force/carry-chain aggregate for residual bitval atoms

- **Date:** 2026-12-20
- **Base:** `staging` at `e398d6b7` (working tree edits only; branch unchanged)
- **Scope:** close the 11th outer branch of development `tomont_p384` (the
  branch that stopped with `FWD_SPLIT_LIMIT: refusing to split 10 residual
  binary atoms (limit 4)`) using a bounded generic aggregate for residual
  binary bitval atoms, without target/modulus/atom special cases and without
  new axioms; report the exact remaining bounded blocker otherwise.
- **Constraints observed:** machine memory checked before runs (`free -g`:
  available 77 GiB; recorded in `measurements/free_before_*.txt`); all heavy
  runs through `tools/cap.sh` (selftest/dev witness 4G outer / 2G harness;
  target 8G with `--policy reserve --reserve 8G`); one heavy process at a
  time; no network; no protected proof path, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml`, or answer text was read/listed/modified;
  `research/axis-a/proof-consultations.jsonl` remains 0 lines; pinned witness
  baseline (404,275,200 B cgroup peak) was not modified. No new axiom, oracle,
  or unchecked native computation is used in the proof path.
- **Evidence blob sizes:** all files under
  `research/receipts/t11_126_10-measurements/` are below 8 MiB; largest is
  `dev_real_p384_summary.json` (712,317 B). Target measurement JSONs exceed
  8 MiB and are referenced out-of-band by path/sha256/size in
  `target_500.reference.txt` and `target_900.reference.txt`.

## Files changed

- `tools/bridge_fwd_mont.ml`
- `tests/bridge_fwd_cert_selftest_driver.ml`
- `tests/test_bridge_fwd_cert.py`
- `research/receipts/t11_126_10-fwd-integrality-aggregate.md` (this receipt)
- `research/receipts/t11_126_10-measurements/` (compact evidence listed below)

## What changed

- Added `fwd_cert_probe_binary` to `FWD_CERT_STANDALONE`: given rows, bounds
  and a target atom whose bounds are exactly integer `0..1`, it pins one of
  the two values and calls the existing exact integer interval closure
  `fwd_cert_interval_narrow`; if one pinned branch is infeasible it returns the
  other value as the forced candidate. It is only a candidate hint; the
  caller still has to prove the equality in the kernel.
- Added a bounded aggregate in `tools/bridge_fwd_mont.ml`:
  - Explicit caps: `fwd_binary_probe_cap = 16` attempts,
    `fwd_binary_probe_rows = 24` closure rows, `fwd_binary_probe_fuel = 6`
    growth rounds.
  - `fwd_binary_probe_closure`: grows a bounded carry-row closure around the
    target using shared atoms (same bounded grow shape as
    `fwd_try_force_atom`).
  - `fwd_try_prove_binary_force`: builds the closure's equality and bound
    theorem list (plus `fwd_extra_ineq_ths`), orders candidate values using
    `fwd_cert_probe_binary`, and attempts to prove
    `target = &0` / `target = &1` through the existing guarded
    linear/integrality certificate engine `fwd_prove_imps`
    (`fwd_binary_force` label; includes the existing bounded CG rounding
    closure). Every failure returns `None`; the original refusal is kept.
  - At the split-limit refusal path in `solve_residual`, the bounded probe is
    tried over `split_cands` before the original `FWD_SPLIT_LIMIT` failure.
    A proved forced equality is added as a row/forced equality, then a bounded
    `fwd_propagate` on the current rows/bounds derives the newly forced bounds
    and `fwd_forced_eqs` adds their equality rows before resuming
    `solve_residual`. The attempt counter is bounded; no atom names,
    modulus, literals or target branch are inspected.
- No new lemma or axiom was added; all new reasoning is replayed through the
  existing guarded linear/rounded certificate engine and derived kernel rules.
- Selftest driver adds four checks for the bounded binary probe and the Python
  structural test adds one test covering the aggregate caps, closure, proof
  label, call-site bound and fail-closed tokens.

## Tests and selftest (verbatim)

Full verbatim transcript: `measurements/tests_verbatim.txt`; individual logs:
`measurements/unittest_final.out`, `measurements/selftest_final.out`.

```text
$ python3 -m unittest tests.test_bridge_fwd_cert -v
...
Ran 14 tests in 0.003s

OK

$ tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=77 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=140 failures=0)
cap.sh: group=2870082 rc=0 sampled_group_peak_rss_kb=272936 max_process_vmhwm_kb=239192 elapsed_s=63.586
```

(An earlier selftest run of the same certificate/word blocks after the probe
helper was added is in `selftest_before_propagation.out`: `checks=140
failures=0`.)

## Development `tomont_p384` target

### 1. Exact requested extended pattern (cap 8G, inner 500 / outer 550)

Command (exact prior extended pattern, workdir/out under
`.bench/t11_126_10/`):

```bash
tools/cap.sh --timeout 600 8G -- python3 tools/tomont_memory_diagnosis.py \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_126_10/final_target2 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 500 --outer-timeout 550 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_126_10/final_target2.json
```

Actual output (`target_500.out`, `target_500_summary.json`):

```text
cap.sh: preflight memory available_gb=77 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=34512 out=.bench/t11_126_10/final_target2.json
tomont_memory_diagnosis: peak_marker=bridge:prove_bound:0:4:exit rss_kb=1070976 gc_live_words=93299365 gc_heap_words=95718717 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=2761027 rc=1 sampled_group_peak_rss_kb=1163028 max_process_vmhwm_kb=1070976 elapsed_s=525.386
```

Metrics from `target_500_summary.json`: `bridge:entry` 13, `bridge:done` 12,
`max_marker_gc_live_bytes` 774,963,104, `max_marker_gc_alloc_bytes`
351,334,929,624, `max_marker_rss_kb` 1,070,976, `rss_summary.max_bytes`
1,205,108,736, `rss_summary.max_peak_bytes` 1,207,267,328, cgroup
`memory.peak_bytes` 1,207,267,328, compile cap elapsed 7.007 s. The 500 s
inner timeout fired at the 13th outer branch after 12 branches closed
(`target_500_refusal_lines.txt`: `cap.sh: TIMEOUT after 500s; process group
2762216 signalled (TERM then KILL)`). This run already shows the formerly
blocked 11th branch closes.

### 2. Further bounded iteration (cap 8G, inner 900 / outer 950)

Since the 500 s run timed out at the next branch, one further bounded run was
made with the same 8G reserve policy and workdir/out
`.bench/t11_126_10/final_target3{,.json}`:

```text
cap.sh: preflight memory available_gb=77 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=51824 out=.bench/t11_126_10/final_target3.json
tomont_memory_diagnosis: peak_marker=bridge:prove_bound:1:3:entry rss_kb=1068844 gc_live_words=89087714 gc_heap_words=95840497 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=2807242 rc=1 sampled_group_peak_rss_kb=1173232 max_process_vmhwm_kb=1134440 elapsed_s=719.822
```

Metrics from `target_900_summary.json`: `bridge:entry` 19, `bridge:done` 18,
`max_marker_gc_live_bytes` 779,881,472, `max_marker_gc_alloc_bytes`
456,306,497,136, `max_marker_rss_kb` 1,068,844, `rss_summary.max_bytes`
1,230,745,600, `rss_summary.max_peak_bytes` 1,233,027,072, cgroup
`memory.peak_bytes` 1,233,027,072, compile cap elapsed 7.058 s. The target
measurement JSON is 192,182,696 B (over 8 MiB), stored out-of-band at
`.bench/t11_126_10/final_target3.json` (sha256
`d75687d24f798daa99063d024cc48b6fdcd8b23d72261f794076255fd975a978`).

Actual remaining failure (`target_900_refusal_lines.txt`, from the final
capture transcript):

```text
74696:ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
74698:Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
```

So branches 11 through 18 now close (19 encountered, 18 closed); the
remaining bounded blocker is the 19th outer branch's residual with 12 binary
atoms exceeding `fwd_split_limit = 4`. The bounded probe (24-row/6-fuel
closure, 16 attempts) did not produce a kernel-checked forced equality on
that branch's residual within those caps.

### 3. Honest memory gate (pinned baseline, not waived)

`tools/memory_ledger.py gate` on the final target candidate with the prior
T11.123.9 target baseline (`research/receipts/t11_123_9-measurements/tomont_p384_trace_final.json`)
reports `overall=not_comparable`, `comparable=False`,
`matched_workload=True`, `matched_instrumentation=False` because the baseline
options cap is 23G while this task required cap 8G. Raw metric pairs
(`gate_target.json`): `peak_live_bytes` 488,969,632 -> 779,881,472,
`peak_rss_kb` 524,636 -> 1,068,844, `allocated_in_run_bytes`
47,057,404,008 -> 359,714,426,424, `peak_cgroup_bytes` 570,793,984 ->
1,233,027,072, `peak_sharing_ratio` 3.666692 -> 3.862709. Reported honestly
as not comparable under the pinned baseline instrumentation; no baseline pin
was changed.

## Private development witness `dev_real_p384`

Command (final code; harness cap 2G, outer wrapper 4G):

```bash
tools/cap.sh --timeout 900 4G -- python3 tools/tomont_memory_diagnosis.py \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_126_10/dev_real_p384_final --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_126_10/dev_real_p384_final.json
```

Actual output (`dev_real_p384.out`, `dev_real_p384_summary.json`):

```text
cap.sh: preflight memory available_gb=77 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_10/dev_real_p384_final.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239592 gc_live_words=14418505 gc_heap_words=15568065 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2875169 rc=0 sampled_group_peak_rss_kb=385208 max_process_vmhwm_kb=287740 elapsed_s=176.069
```

Verdict (verbatim from `dev_real_p384_summary.json`):
`status=checked theorem=P_TOMONT_REAL_P384_CORRECT
conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210
hyp=0 frees=0 axiom_mask=1,2,3` (same conclusion hash as previous runs).
Metrics: `bridge:entry` 4, `bridge:done` 4, `max_marker_gc_live_bytes`
162,279,032, `max_marker_gc_alloc_bytes` 121,269,767,576,
`max_marker_rss_kb` 239,592, `rss_summary.max_bytes` 303,128,576,
`rss_summary.max_peak_bytes` 354,222,080, cgroup `memory.peak_bytes`
354,222,080, compile cap elapsed 7.043 s.

Gate (`gate_dev.json`, pinned pre-programme baseline 404,275,200 B, not
waived): `overall=pass`, `comparable=True`, `matched_workload=True`,
`matched_instrumentation=True`. Metrics: `peak_live_bytes` 105,262,376 ->
105,298,984 pass, `peak_rss_kb` 237,560 -> 239,592 pass,
`allocated_in_run_bytes` 23,175,948,472 -> 24,415,643,688 pass,
`peak_cgroup_bytes` 404,275,200 -> 354,222,080 pass, `peak_sharing_ratio`
3.816,796 -> 3.815,704 pass. The baseline pin is unchanged.

## Remaining bounded blocker (exact next step)

Branches 1–18 of development `tomont_p384` close (`bridge:entry` 19,
`bridge:done` 18). The 19th outer branch stops with:

```text
FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)
```

The new bounded probe needed 24-row/6-fuel closure and 16 attempts (bounded,
fail-closed); it closed the former 11th branch and subsequent branches
through 18, but no residual binary atom on the 19th branch was proved forced
within those caps. Precise next step: capture the 19th-branch `rows_acc` /
`tbl_ref` state as a compact dump, then either (a) extend the bounded carry
closure / CG-rounding proof for the branch's residual bitvals within explicit
new caps, or (b) derive a concrete bounded carry-chain contradiction
certificate for that branch through the existing derived-rule certificate
engine, keeping the 8G memory and 4-limit split policies fail-closed.

## Measurement file index

`research/receipts/t11_126_10-measurements/`:

- `unittest_final.out`, `selftest_final.out`, `selftest_before_propagation.out`, `tests_verbatim.txt`
- `free_before_selftest.txt`, `free_before_target_500.txt`, `free_before_target_500b.txt`, `free_before_target_900.txt`, `free_before_dev.txt`
- `target_500.out`, `target_500_summary.json`, `target_500.reference.txt`, `target_500_refusal_lines.txt`
- `target_900.out`, `target_900_summary.json`, `target_900.reference.txt`, `target_900_refusal_lines.txt`
- `dev_real_p384.out`, `dev_real_p384_summary.json`, `dev_real_p384.reference.txt`, `gate_dev.json`, `gate_dev.stdout`, `gate_target.json`, `gate_target.stdout`
