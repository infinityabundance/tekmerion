# T11.126.9 — bounded linear contradiction certificate for the forward-Montgomery carry branch

- **Date:** 2026-12-20
- **Base:** `staging` at `6e539a28` (working tree edits only; no branch switch)
- **Scope:** close the last reported forward-Montgomery outer branch
  (`carry_s78 = 0`, `carry_s66 = 1`, residual not divisible by the modulus)
  with a generic bounded linear contradiction certificate, without
  target/modulus/atom special cases, without new axioms, and with fail-closed
  refusal semantics preserved. Evidence from this task is under
  `research/receipts/t11_126_9-measurements/`.
- **Constraints observed:** machine memory checked before runs
  (`measurements/free_before_target.txt`, `free_before_dev.txt`,
  `free_before_prior240.txt`: available 78 GiB); all heavy runs through
  `tools/cap.sh` with caps at most 8G (selftest 4G, target/dev witness capped
  8G/2G inside the harness); one heavy process at a time; no network; no
  protected proof path, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`, or
  answer text was read/listed/modified; `research/axis-a/proof-consultations.jsonl`
  remains 0 lines; pinned answer was passed only as `--pinned-answer` to the
  existing diagnosis harness (hash/size metadata only). No new axiom, oracle,
  or unchecked native computation is used in the proof path.
- **Evidence blob sizes:** largest file in `measurements/` is
  `branch11_rows_bounds.txt` (33,094 B); target measurement JSONs exceed 8 MiB
  and are referenced out-of-band by path/sha256/size only
  (`target_extended_500.reference.txt`, `target_prior240.reference.txt`).

## Files changed

- `tools/bridge_fwd_mont.ml`
- `tests/bridge_fwd_cert_selftest_driver.ml`
- `tests/test_bridge_fwd_cert.py`
- `research/receipts/t11_126_9-fwd-carry-aggregate.md` (this receipt)
- `research/receipts/t11_126_9-measurements/` (compact evidence; files listed below)

## What changed

- Added to `FWD_CERT_STANDALONE` a generic bounded linear-contradiction core:
  - `fwd_lc_rref`: sparse exact rational row reduction with row-weight
    tracking; expresses every pivot atom as a rational linear form of the free
    atoms. All dimensions are capped (`fwd_lc_row_limit = 512`,
    `fwd_lc_atom_limit = 512`, `fwd_lc_free_limit = 128`,
    `fwd_lc_constraint_limit = 2048`, `fwd_lc_cell_limit = 50000`); over-limit
    or inconsistent inputs return `None` (caller keeps its fail-closed path).
  - `fwd_lc_contradiction`: translates the bounds table entries on atoms
    (lower/upper bounds with monotone signs) into linear inequalities over the
    free variables, builds the Farkas dual system
    `C^T y = 0`, `d^T y = -1`, `y >= 0`, and calls the existing exact rational
    Phase-I simplex `fwd_cert_lp_feasible`. On success it returns only the
    support equality-row indices and bound indices needed for the certificate.
    Every step uses exact `Num` rational arithmetic; no float, no new lemma,
    no target literal/modulus/atom name.
- Added `fwd_try_linear_contradiction` (generic wrapper): builds indexed row
  forms and bounds from the current `rows_acc` and `tbl_acc`, calls the core,
  replays only the selected existing equality-row theorems and bound theorems
  through the existing guarded linear-certificate engine
  (`fwd_prove_imps "fwd_linear_contradiction"`), derives `0 <= -1`, and
  converts it to `F` with `INT_LE_CONV`. Any failure returns `None` so the
  original fail-closed diagnostics remain unchanged.
- Call sites: the residual-not-divisible branch of `solve_residual` tries this
  certificate before raising `FWD_UNCERTIFIABLE_ATOM`; the split-limit and
  uncertifiable refusal paths also try it before their original refusal
  (the test on the new 11th-branch state is skipped by the bounded cell cap,
  returning `None` immediately).
- `tests/bridge_fwd_cert_selftest_driver.ml` adds checks for the bounded
  contradiction core (`lc: limits positive`, atom-limit refusal, RREF
  free/pivot split, infeasible box certificate, feasible box none,
  contradictory free bounds certificate, consistent free bounds none).
- `tests/test_bridge_fwd_cert.py` adds structural checks for the new core
  names, caps, optional fail-closed call site, and selftest tokens.

## Tests and selftest (verbatim outputs)

Full verbatim transcript: `measurements/tests_verbatim.txt`; individual logs:
`measurements/unittest_final.out`, `measurements/selftest_final.out`.

```text
$ python3 -m unittest tests.test_bridge_fwd_cert -v
...
Ran 13 tests in 0.003s

OK

$ tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=78 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=136 failures=0)
cap.sh: group=2658353 rc=0 sampled_group_peak_rss_kb=268928 max_process_vmhwm_kb=235184 elapsed_s=63.636
```

## Development `tomont_p384` target

### 1. Exact prior timeout pattern (cap 8G)

Command (same prior pattern as `research/receipts/t11_126_1-fwd-word-linearisation.md`,
with task workdir/out and cap <=8G; `--inner-timeout 240 --outer-timeout 320`):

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
  --workdir .bench/t11_126_9/prior240 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 240 --outer-timeout 320 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_126_9/prior240.json
```

Actual output (`measurements/target_prior240_summary.json`,
`measurements/prior240_refusal_lines.txt`):

```text
tomont_memory_diagnosis: markers=14206 out=.bench/t11_126_9/prior240.json
tomont_memory_diagnosis: peak_marker=bridge:atoms rss_kb=879984 gc_live_words=88509514 gc_heap_words=89465861 unique_nodes=13074 total_nodes=24627 sharing_ratio=1.883662
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=2634476 rc=1 sampled_group_peak_rss_kb=972164 max_process_vmhwm_kb=879984 elapsed_s=263.574
```

Key metrics: `bridge:entry` 7, `bridge:done` 6, `markers` 14,206,
`max gc_live_bytes` 760,666,448, `max gc_alloc_bytes` 235,680,038,208,
`max marker rss_kb` 879,984, `rss_summary.max_bytes` 958,947,328,
`max_peak_bytes` 961,282,048, cgroup `memory.peak_bytes` 961,282,048,
capture timeout line `cap.sh: TIMEOUT after 240s; process group 2636477
signalled (TERM then KILL)`. The branch described in the task
(`carry_s78 = 0`, `carry_s66 = 1`) is now closed by the new certificate
(`bridge:done` advances past it); the run then reaches further outer branches
and is cut by the 240 s inner timeout at the 7th outer branch.

### 2. Extended inner timeout to expose the remaining bounded blocker (cap 8G)

Command (same harness, `--inner-timeout 500 --outer-timeout 550`, workdir/out
under `.bench/t11_126_9/final_target` and `final_target.json`):

```text
cap.sh: preflight memory available_gb=78 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=26369 out=.bench/t11_126_9/final_target.json
tomont_memory_diagnosis: peak_marker=bridge:atoms rss_kb=1056404 gc_live_words=80059811 gc_heap_words=86322280 unique_nodes=13074 total_nodes=24627 sharing_ratio=1.883662
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=2581235 rc=1 sampled_group_peak_rss_kb=1148808 max_process_vmhwm_kb=1056404 elapsed_s=407.773
```

Full metrics: `measurements/target_extended_500_summary.json`; failure lines:
`measurements/target_refusal_lines.txt`.

```text
49238:ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 10 residual binary atoms (limit 4)")
49240:Failure("FWD_SPLIT_LIMIT: refusing to split 10 residual binary atoms (limit 4)")
```

Key metrics (verbatim from summary): `bridge:entry` 11, `bridge:done` 10,
`max_marker_gc_live_bytes` 777,654,392, `max_marker_gc_alloc_bytes`
306,555,555,960, `max_marker_rss_kb` 1,056,404, `rss_summary.max_bytes`
1,164,484,608, `max_peak_bytes` 1,166,540,800, cgroup `memory.peak_bytes`
1,166,540,800, capture inner elapsed 382.766 s, compile 14.513 s. The target
measurement JSON is 97,683,413 B (over 8 MiB) and is stored out-of-band:
`measurements/target_extended_500.reference.txt` (sha256
`4c0fe3389ee5fd58e0d0065d5791ae257d84c90d87edd8ed287738432b468d69`).

### 3. Honest memory gate (baseline pinned, not waived)

Baseline `research/receipts/t11_123_9-measurements/tomont_p384_trace_final.json`
(sha256 `541547b7de4e1c6e5b623b2f86b97c19506be6dc8a763f48e77b2647c41b5ad4`);
candidate `.bench/t11_126_9/final_target.json`. Output
`measurements/gate_target.json`: `overall=not_comparable`,
`matched_workload=true`, `matched_instrumentation=false` because the baseline
options cap is `23G` while this task required cap `<=8G` (candidate options
cap `8G`); raw metric pairs in the pinned gate are `peak_live_bytes`
488,969,632 -> 777,654,392, `peak_rss_kb` 524,636 -> 1,056,404,
`allocated_in_run_bytes` 47,057,404,008 -> 209,963,485,472,
`peak_cgroup_bytes` 570,793,984 -> 1,166,540,800, `peak_sharing_ratio`
3.666692 -> 3.862709. Reported honestly as not comparable under the pinned
baseline instrumentation.

## Private development witness `dev_real_p384`

Command (prior witness baseline pattern; harness caps 2G, outer wrapper 4G):

```bash
tools/cap.sh --timeout 750 4G -- python3 tools/tomont_memory_diagnosis.py \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_126_9/final_dev_real_p384 --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_126_9/final_dev_real_p384.json
```

Actual output (`measurements/dev_real_p384_summary.json`):

```text
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_9/final_dev_real_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239444 gc_live_words=14418471 gc_heap_words=15543489 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2617681 rc=0 sampled_group_peak_rss_kb=575700 max_process_vmhwm_kb=478140 elapsed_s=178.835
```

Verdict: `status=checked theorem=P_TOMONT_REAL_P384_CORRECT
conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210
hyp=0 frees=0 axiom_mask=1,2,3`. Key metrics: `bridge:entry` 4,
`bridge:done` 4, `max_marker_gc_live_bytes` 162,279,152,
`max_marker_gc_alloc_bytes` 121,269,767,024, `max_marker_rss_kb` 239,444,
`rss_summary.max_bytes` 494,084,096, `max_peak_bytes` 548,773,888, cgroup
`memory.peak_bytes` 548,773,888, capture inner elapsed 162.744 s, compile
14.495 s.

Gate (`measurements/gate_dev.json`, baseline
`research/receipts/t11_124_1-measurements/dev_real_p384.json`):
`comparable=true`, `matched_workload=true`, `matched_instrumentation=true`,
`overall=fail` (not waived): `peak_live_bytes` 105,265,184 -> 105,298,712
pass, `peak_rss_kb` 237,776 -> 239,444 pass, `allocated_in_run_bytes`
23,175,938,640 -> 24,415,643,448 pass, `peak_cgroup_bytes` 466,337,792 ->
548,773,888 **fail** (1.176x > 1.10 threshold), `peak_sharing_ratio`
3.816796 -> 3.815704 pass.

## Remaining bounded blocker (exact)

The reported branch (`carry_s78 = 0`, `carry_s66 = 1`, 8 residual atoms) now
closes through the generic bounded Farkas certificate; the development proof
then proceeds through **11 outer `bridge:entry` branches, closing 10**
(`bridge:entry` 11 / `bridge:done` 10 in `final_target`) before the 11th outer
branch refuses with:

```text
FWD_SPLIT_LIMIT: refusing to split 10 residual binary atoms (limit 4)
```

Evidence for that 11th-branch state: `measurements/branch11_rows_bounds.txt`
(the captured 11th-branch dump from the same bridge logic before the optional
cell-cap skip; 33,094 B; sha256 in `branch11_blocker_summary.json`) records
296 atoms, 248 linear rows, 592 bound rows. Exact rational RREF of those rows
(rank 208, 88 free variables) followed by exact `sympy.solvers.simplex.lpmin`
on the rows-plus-bounds system returned a feasible real solution (so a real
Farkas contradiction does not exist on this branch); the residual has 10
bitval atoms to split, exceeding `fwd_split_limit = 4` (the refusal is
deterministic and fail-closed; the bounded linear-contradiction pre-check
skips this oversized matrix via `fwd_lc_cell_limit = 50000`, returning the
original refusal after the bounded attempt).

Exact next bounded step: add a generic bounded integrality/carry-chain
aggregate for residual bitval quotient atoms (bounded Chvátal–Gomory cuts on
the reduced integer system / per-limb carry-chain aggregate bounds, with
kernel-derived certificates and explicit size/cut caps), so the 11th branch's
10 residual binary atoms are either decided/refuted without raising
`fwd_split_limit` or splitting more than the bounded limit. The prior 240 s
inner timeout is still binding once the proof traverses beyond the originally
observed 5 outer branches (240 s run closed 6 of 7 encountered branches before
timeout; 500 s run closed 10 of 11 before the split-limit refusal).

## Measurement file index

`research/receipts/t11_126_9-measurements/`:

- `unittest_final.out`, `selftest_final.out`, `tests_verbatim.txt`
- `free_before_target.txt`, `free_before_dev.txt`, `free_before_prior240.txt`
- `target_extended_500_summary.json`, `target_extended_500.reference.txt`,
  `target_refusal_lines.txt`
- `target_prior240_summary.json`, `target_prior240.reference.txt`,
  `prior240_refusal_lines.txt`
- `dev_real_p384_summary.json`
- `gate_target.json`, `gate_dev.json`
- `branch11_blocker_summary.json`, `branch11_rows_bounds.txt`
