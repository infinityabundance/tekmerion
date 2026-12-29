# T11.141.1 — Mathematically equivalent zero-skipping in the three exact simplex bridges

- **Date (Coordinated Universal Time, UTC):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch and base:** `staging`, base HEAD `3838fa4e53786de6e39c8d0ac45ddbe48e73e97c`
- **Write set:** `tools/bridge_cmul.ml`, `tools/bridge_fwd_mont.ml`, `tools/bridge.ml`, new `tests/simplex_zero_skip_shim.ml`, `tests/simplex_zero_skip_support.ml`, `tests/simplex_zero_skip_selftest_driver.ml`, `tests/simplex_zero_skip_selftest.sh`, `tests/simplex_zero_skip_bench_driver.ml`, `tests/simplex_zero_skip_bench.sh`, this receipt, and `research/receipts/t11_141_1_simplex_zero_skipping_measurements/`.
- **Measurements:** `research/receipts/t11_141_1_simplex_zero_skipping_measurements/` (small text logs; largest file is 13,468 bytes, below the 8,388,608-byte limit).

**Abbreviations:** LP means linear program; RHS means right-hand side; HOL means Higher Order Logic; OCaml means Objective Caml; CPU means central processing unit; GC means garbage collector; SHA-256 means Secure Hash Algorithm 256-bit; UTC means Coordinated Universal Time; RC means return code; GiB means gibibyte; MiB means mebibyte; KB means kilobyte; CMUL means constant-multiply-modulo, the engine in `tools/bridge_cmul.ml`; FWD means forward-Montgomery, the engine in `tools/bridge_fwd_mont.ml`; BLC means the bridge linear-certificate engine in `tools/bridge.ml`; CMR_CERT, FWD_CERT and BLC_CERT are the three diagnostic prefixes. P256, P384 and P521 denote the NIST P-256, P-384 and P-521 prime-order curve families. T11.141.1 is the task identifier.

## 1. Result

The dense row update in all three exact rational Phase-I simplex implementations was replaced by the same minimal equivalent zero-skipping update:

1. pivot-row normalisation leaves an exact-zero entry unchanged instead of computing `0 / piv`;
2. the nonzero column indices of the normalised pivot row are collected once per pivot (`nz_all` for indices `0..total` including the RHS column, `nz_obj` for indices `0..total-1` excluding the RHS column) and reused for every active constraint and objective row update;
3. pivot selection, tie-breaking, the Bland-rule transition at iteration 2000, `max_iterations = 20000`, objective construction, RHS sign handling, ratio test, basis updates, primal replay and every failure message are unchanged;
4. the FWD statistics calls and all surrounding code are unchanged; no tableau storage redesign or new subsystem was introduced.

All three bridge functions retain their extraction markers and passes. No modulus, target, register, task or architecture literal was added: the added source lines contain only `Num.eq_num`, list construction, `List.iter`, `total`, `q`, `i` and `piv`.

### 1.1 File digests

| File | Baseline SHA-256 | After SHA-256 |
|---|---|---|
| `tools/bridge_cmul.ml` | `c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27` | `3bbc71e9b0d43b30b3289a8ae24096414f162ef8ac4491aaefb56df2da7b729a` |
| `tools/bridge_fwd_mont.ml` | `c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83` | `e7bd1a5f10ab52eaede8f4ad19724904618e3814604c60b89a607be1ebb55176` |
| `tools/bridge.ml` | `d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e` | `b3f01a773279bac5aec44a0010ba148f853f95d37221b13984de201bd2de4e3d` |

The full unified diff is saved as `bridge_zero_skip.diff`; the three hunks are identical modulo the zero constant names (`cmr_zero`/`cmr_one`, `fwd_zero`/`fwd_one`, `num_0`/`num_1`).

### 1.2 Patch form in `tools/bridge_cmul.ml` (representative), lines 553-582

```ocaml
let piv = tab.(l).(e) in
for q = 0 to total do
  if not (Num.eq_num tab.(l).(q) cmr_zero) then
    tab.(l).(q) <- Num.div_num tab.(l).(q) piv
done;
let nz_all = ref [] and nz_obj = ref [] in
for q = total downto 0 do
  if not (Num.eq_num tab.(l).(q) cmr_zero) then begin
    nz_all := q :: !nz_all;
    if q < total then nz_obj := q :: !nz_obj
  end
done;
let nz_all = !nz_all and nz_obj = !nz_obj in
for i = 0 to m - 1 do
  if i <> l then begin
    let fac = tab.(i).(e) in
    if not (Num.eq_num fac cmr_zero) then
      List.iter (fun q ->
          tab.(i).(q) <-
            Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q)))
        nz_all
  end
done;
let fac = obj.(e) in
if not (Num.eq_num fac cmr_zero) then
  List.iter (fun q ->
      obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
    nz_obj;
```

`tools/bridge_fwd_mont.ml` has the same hunk with `fwd_zero`; `tools/bridge.ml` has the same hunk with `num_0`. The descent from `total` to `0` with cons produces ascending column order, matching the original `for q = 0 to total` order.

## 2. Mathematical equivalence

Let the entries of the exact rational tableau (in HOL Light's `Num`, a Zarith-backed rational `Q.t`) be `T_{ij}` and let the pivot row be `l`, entering column `e`, pivot `piv = T_{le}`. The ratio test only admits `piv > 0`, so `piv` is nonzero.

- **Normalisation:** for every column `q`, the old command computed `T_{lq} / piv`. With exact rationals, `0 / piv = 0`; leaving a zero entry untouched is therefore exactly equal. For a nonzero entry, the new code performs the same `Num.div_num`. Division by a nonzero rational preserves zero versus nonzero, so the zero pattern of the normalised pivot row is identical to the old pattern.
- **Row updates:** the old code computed `T'_{ij} = T_{ij} - f_i * T_{lq}` for every `q` in `0..total`. When `T_{lq} = 0`, exact rational arithmetic gives `f_i * 0 = 0` and `T_{ij} - 0 = T_{ij}`, so the update is the identity. Iterating only over the nonzero `q` therefore produces the same final entry for every column, in the same order. There is no floating-point rounding, no tolerance and no underflow; `Num.eq_num` is exact equality on `Q.t`.
- **Constraint and objective row scopes:** every active constraint row `i <> l` with `f_i <> 0` uses `nz_all`, which contains every nonzero index in `0..total` including the RHS column `total`, exactly matching the old `for q = 0 to total`. The objective row uses `nz_obj`, which contains every nonzero index in `0..total-1` and therefore excludes the RHS column, exactly matching the old `for q = 0 to total - 1` and the absence of a RHS slot in `obj` (length `total`). The `basis`, entering/leaving selection, tie-breaking (`basis.(i) < basis.(!leave)`), Bland transition at 2000 iterations, `max_iterations = 20000`, RHS sign normalisation, primal replay and all `Failure` strings are untouched.
- **Induction on pivots:** since each pivot produces the same normalised pivot row, the same reduced costs and the same tableau entries as the dense algorithm, by induction every subsequent iteration sees the same tableau, the same entering and leaving indices, the same iteration count and the same final outcome, solution vector and reduced costs. Recomputing `nz_all`/`nz_obj` after every pivot is required because fill-in changes sparsity, and is done once per pivot before the row updates.

## 3. Differential test

New extraction test: `tests/simplex_zero_skip_selftest.sh` with `tests/simplex_zero_skip_shim.ml`, `tests/simplex_zero_skip_support.ml` and `tests/simplex_zero_skip_selftest_driver.ml`.

The shell script extracts `cmr_cert_lp_feasible`, `fwd_cert_lp_feasible` and `blc_cert_lp_feasible` verbatim from the three bridge files (the same extraction pattern as the existing `tests/bridge_*_selftest.sh` scripts), prepends the shim and support file, and runs the driver in the pinned HOL Light OCaml toplevel with its Zarith-backed `Bignum.Num` module (the exact rational module used by production HOL Light). The shim defines only the three zero constants, `num_0`/`num_1` and a no-op `fwd_stat_call`; the functions under test are the extracted production text. The script skips cleanly when the pinned HOL Light build is absent.

The embedded dense reference implementation (`dense_lp_feasible` in `tests/simplex_zero_skip_support.ml`) is the pre-change algorithm with the dense loops; `skip_lp_feasible` is the new algorithm. Instrumented dense and zero-skip copies expose the pivot trace `(iteration, entering, leaving, basis-after)`, iteration count, final tableau, final reduced costs, final basis, objective-RHS sentinel and work counters.

Validation over 20 deterministic systems (handcrafted and generated, covering feasible, infeasible, degenerate, integer-cut/fractional, cert-layout and generated sparse cases) checks, for every case:

- dense reference, all three production functions and instrumented zero-skip have identical feasibility outcome and identical rational solution vector `z` (exact `Num.eq_num` entrywise);
- dense and zero-skip instrumented copies have identical pivot count/iterations, identical entering/leaving/basis trace, identical final tableau and identical final reduced costs;
- exact failure-message parity for matrix/rhs mismatch on all three bridges (`CMR_CERT`, `FWD_CERT`, `BLC_CERT`);
- the iteration-budget refusal branch at a small budget (instrumented) has identical iteration count, trace, message and absence of objective RHS update for dense and zero-skip;
- a certificate-layout system with equality `+/-` pairs, inequalities and a negated-goal column is feasible and reconstructs identical `lam`, `mu`, `nu` rational multipliers (including a non-integer `-1/2` multiplier) for dense, zero-skip and all three production bridges, and the combined linear form equals the constant `-1`;
- an explicit objective/RHS test confirms the objective update excludes the RHS column: the sentinel RHS slot is untouched in both modes and final reduced costs are identically equal.

The production functions keep the fixed 20000-iteration budget; the iteration-limited parity is exercised through the instrumented copies with the same refusal branch and exact message. The ratio-test, negative-solution and primal-replay failure branches are preserved verbatim in all three extracted functions and were confirmed by source grep; they are not reachable by valid exact-arithmetic Phase-I inputs (the Phase-I objective is bounded below by zero, and a valid basic solution gives a positive ratio-test entry), so they are not externally triggered in this test.

Command and actual result:

```text
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 300 2G -- bash tests/simplex_zero_skip_selftest.sh
RC=0 WALL=2
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=60 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=11560 max_process_vmhwm_kb=4520 elapsed_s=0.431
```

(The selftest script itself invokes `tools/cap.sh --timeout 300 2G`; the printed cap line is the outer wrapper invocation used to capture the record. Logs: `zero_skip.out`, `zero_skip.err`, `zero_skip.rc`, `zero_skip_free.txt`.)

## 4. Existing HOL Light selftests

All required existing selftests were run sequentially, one at a time, with the exact commands below; each script also uses its own internal `tools/cap.sh` (4G for CMUL/FWD certificate tests, 1G for cache retention, 2G for CMUL quotient) and prints the `OK` summary. The recorded cap lines are the outer wrapper lines; the scripts redirect their internal cap output to a temporary file.

```text
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_cert_selftest.sh
  # RC=0

tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_fwd_cert_selftest.sh
  # RC=0

tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- bash tests/bridge_cache_retention_selftest.sh
  # RC=0

tools/python_free_launch.sh -- tools/cap.sh --timeout 600 2G -- bash tests/bridge_cmul_quot_selftest.sh
  # RC=0

tools/python_free_launch.sh -- tools/cap.sh --timeout 120 1G -- bash tests/bridge_failure_selftest.sh
  # RC=0
```

| Selftest | Cap | RC | Actual summary | Recorded cap line |
|---|---|---|---|---|
| `tests/bridge_cmul_cert_selftest.sh` | 4G | 0 | `OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=244548 max_process_vmhwm_kb=221544 elapsed_s=63.859` |
| `tests/bridge_fwd_cert_selftest.sh` | 4G | 0 | `OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=344188 max_process_vmhwm_kb=321012 elapsed_s=76.460` |
| `tests/bridge_cache_retention_selftest.sh` | 1G | 0 | `OK: bridge_cache_retention_selftest (#     BRIDGE_CACHE_RETENTION_OK checks=69 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=277176 max_process_vmhwm_kb=254076 elapsed_s=70.363` |
| `tests/bridge_cmul_quot_selftest.sh` | 2G | 0 | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=262484 max_process_vmhwm_kb=239460 elapsed_s=73.027` |
| `tests/bridge_failure_selftest.sh` | 1G | 0 | `OK: bridge_failure_selftest` (48 `OK` lines including `OK bridge_failure_taxonomy`) | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=15732 max_process_vmhwm_kb=11936 elapsed_s=0.087` |

Memory readings before the heavy runs (`free -g`; available GiB in parentheses): `cmul_cert` 60, `fwd_cert` 61, `cache` 61, `quot` 59, `failure` 59, `zero_skip` 60, `bench` 59. All `tools/cap.sh` preflights reported `verdict=allow`. Full outputs and RC files are in the measurements directory (`cmul_cert.*`, `fwd_cert.*`, `cache.*`, `quot.*`, `failure.*`, and the corresponding `*_free.txt`).

## 5. OCaml benchmark

New benchmark script and driver: `tests/simplex_zero_skip_bench.sh` and `tests/simplex_zero_skip_bench_driver.ml`. It compares the shipped `cmr_cert_lp_feasible` against the embedded dense reference in the same OCaml/HOL `Num` environment, with `Gc.full_major ()` before each measured call, `Sys.time ()` CPU time, `Gc.quick_stat` words and `Gc.allocated_bytes`. It also runs the instrumented dense/zero-skip copies to report exact pivots, update slots, zero skips, multiplication counts and normalization divisions, and asserts dense/skip outcome, trace, final tableau, reduced costs and dense work accounting identities. No benchmark number was produced by a Python process.

Recorded dimensions come from saved receipts: P384-alt averages rows `15523/947 = 16.4`, columns `26878/947 = 28.4`, iterations `19376/947 = 20.5`; P521-alt averages rows `56655/3067 = 18.5`, columns `61477/3067 = 20.0`, iterations `57976/3067 = 18.9` (`t11_138_p384alt_word_congruence_measurements/`); P384-full averages rows `271017/4162 = 65.1`, columns `700074/4162 = 168.2`, iterations `785760/4162 = 188.8` (`t11_138_branch_cost_measurements/fwd_stats_final.txt`). No saved LP matrix files or P256-specific LP dimension statistics were located, and the reviewer's Python benchmark was not reproduced; all benchmark inputs are deterministic generated systems matching the recorded dimensions (P384-alt-like, P521-alt-like, P384-full-like cert layout and sparse fill-in).

Command and cap:

```text
$ tools/python_free_launch.sh -- bash tests/simplex_zero_skip_bench.sh
RC=0 WALL=138
OK: simplex_zero_skip_bench (#   SIMPLEX_ZERO_SKIP_BENCH_OK cases=6 checks=25 failures=0)
cap.sh: group=37 rc=0 sampled_group_peak_rss_kb=36264 max_process_vmhwm_kb=36264 elapsed_s=136.774
```

### 5.1 Timing and allocation (best CPU and average CPU over repetitions; `min`/`avg` columns from `bench.out`)

| Case | Rows x cols (total) | Outcome | Iters/pivots | Dense CPU min/avg (s) | Skip CPU min/avg (s) | Speedup (avg) | Dense alloc (bytes) | Skip alloc (bytes) | Alloc ratio |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `p384_alt_dim_16x28_feasible` | 16 x 28 (44) | feasible | 19 / 19 | 0.000723 / 0.000746740 | 0.000389 / 0.000402780 | 1.8540 | 235,808 | 76,024 | 3.1018 |
| `p521_alt_dim_18x20_feasible` | 18 x 20 (38) | feasible | 17 / 17 | 0.000961 / 0.001029040 | 0.000522 / 0.000539940 | 1.9058 | 307,088 | 111,648 | 2.7505 |
| `p384_full_dim_65x168_cert_sparse` | 65 x 168 (233) | feasible | 137 / 137 | 0.096659 / 0.099482900 | 0.027231 / 0.027976400 | 3.5560 | 31,422,848 | 5,521,320 | 5.6912 |
| `p384_full_dim_65x168_feasible_sparse` | 65 x 168 (233) | feasible | 93 / 93 | 0.187040 / 0.188668000 | 0.133253 / 0.134114500 | 1.4068 | 135,275,344 | 117,809,376 | 1.1483 |
| `negative_control_dense_2x50` | 2 x 50 (52) | feasible | 2 / 2 | 0.000084 / 0.000089647 | 0.000090 / 0.000095872 | 0.9351 | 22,360 | 26,688 | 0.8378 |
| `negative_control_full_1x200` | 1 x 200 (201) | feasible | 1 / 1 | 0.000113 / 0.000130249 | 0.000124 / 0.000142416 | 0.9146 | 37,704 | 47,424 | 0.7950 |
| `iteration_limited_10x25` (instrumented budget 2) | 10 x 25 (35) | failure (`FWD_CERT: simplex iteration budget exceeded`) | 3 iterations / 2 pivots | 0.000126 / 0.000126000 | 0.000064 / 0.000064000 | 1.9687 | 26,664 | 15,992 | 1.6673 |

For the two 65 x 168 cases the larger GC word deltas were also recorded in `bench.out`: `p384_full_dim_65x168_cert_sparse` dense `minor_words=3,670,002`, `major_words=373,518`, `promoted_words=373,518`; skip `minor_words=524,286`, `major_words=48,854`, `promoted_words=48,854`. `p384_full_dim_65x168_feasible_sparse` dense `minor_words=16,908,185`, `major_words=1,282,992`, `promoted_words=1,320,368`; skip `minor_words=14,548,883`, `major_words=769,325`, `promoted_words=769,325`. On small runs `Gc.quick_stat` reported zero word deltas while `Gc.allocated_bytes` still reported the exact nonzero byte deltas, so `Gc.allocated_bytes` is the primary allocation metric for those rows.

### 5.2 Work reduction (exact counters from the instrumented dense/zero-skip copies)

| Case | Dense update slots | Skip update slots | Zero-entry skips | Dense norm divs | Skip norm divs | Norm zero skips | Nonzero mults (both) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `p384_alt_dim_16x28_feasible` | 3,446 | 567 | 2,879 | 855 | 154 | 701 | 567 |
| `p521_alt_dim_18x20_feasible` | 5,209 | 1,332 | 3,877 | 663 | 152 | 511 | 1,332 |
| `p384_full_dim_65x168_cert_sparse` | 595,627 | 77,393 | 518,234 | 32,058 | 3,809 | 28,249 | 77,393 |
| `p384_full_dim_65x168_feasible_sparse` | 666,105 | 304,000 | 362,105 | 21,762 | 8,324 | 13,438 | 304,000 |
| `negative_control_dense_2x50` | 210 | 200 | 10 | 106 | 101 | 5 | 200 |
| `negative_control_full_1x200` | 201 | 201 | 0 | 202 | 202 | 0 | 201 |
| `iteration_limited_10x25` | 214 | 42 | 172 | 72 | 14 | 58 | 42 |

In every successful case, dense update slots = skip update slots + zero-entry skips; dense normalization divisions - skip normalization divisions = normalization zero skips; nonzero multiplications (multiplications by nonzero pivot-row entries) agree in both modes; and the dense/skip trace, iterations, final tableau, reduced costs and outcomes agree exactly.

### 5.3 Honest negative controls and limits

- The dense/full pivot-row controls are genuinely unfavourable: `negative_control_dense_2x50` has density `200/210 = 0.952` and speedup `0.9351`; `negative_control_full_1x200` has density `201/201 = 1.000`, zero skipped updates, speedup `0.9146`, and skip allocates `47,424` bytes versus dense `37,704` bytes (alloc ratio `0.7950`). The nonzero-index collection passes and list allocations cost time when no zero entries are skipped; this overhead is the honest price of the optimisation on dense rows.
- Fill-in strongly affects the benefit: the cert-layout 65 x 168 system had sparse pivot rows (speedup 3.5560), while the feasible sparse 65 x 168 system filled in (speedup 1.4068). The optimisation is not a sparse-matrix redesign: tableau storage remains dense arrays of `Num.num`, and only zero pivot-row entries are skipped in normalization and row updates.
- The benchmark cases are deterministic generated systems matching recorded dimensions, not the original saved CMUL LP matrices (no saved LP matrix files were found); they reproduce the structural cert-layout and sparse/dense patterns but not every coefficient distribution of the captures. The P256 family has no recorded LP dimension statistics in the receipts searched, so no P256-specific dimension row is claimed.
- No production benchmark case reached the fixed 20000-iteration budget. The iteration-limited row is an instrumented control with `max_iterations = 2` that exercises the same refusal message, iteration count and trace; production keeps `max_iterations = 20000`.
- The exact rational arithmetic is HOL Light's `Num` on Zarith `Q.t`, which normalises rationals; the zero-skip argument relies on exact zero tests and exact algebra with no rounding. HOL Light's `Num` operations can produce large rationals with fill-in; the benchmark reports the actual runtime and allocation rather than extrapolating from operation counts.

## 6. Extraction, contract and scan checks

- Extraction markers remain intact: `tools/bridge_cmul.ml` has `BEGIN/END CMR_CERT_STANDALONE` and `BEGIN/END CMR_QUOT_STANDALONE`; `tools/bridge_fwd_mont.ml` has `BEGIN/END FWD_CERT_STANDALONE`, `BEGIN/END FWD_LP_STANDALONE` and `BEGIN/END FWD_WORD_STANDALONE`; `tools/bridge.ml` has `BEGIN/END BRIDGE_FAILURE_STANDALONE`, `BEGIN/END BRIDGE_INTERVAL_STANDALONE`, `BEGIN/END BRIDGE_LC_STANDALONE` and `BEGIN/END BRIDGE_CERT_STANDALONE` (`extraction_markers.txt`).
- The existing selftest grep lists still find all required names; the three existing bridge selftests above pass their own grep loops, and a direct scan for the CMUL/FWD/cache names reported no missing names.
- Preserved contract lines were checked in all three files (`preserved_contract_lines.txt`): `max_iterations = 20000`, `iterations < 2000`, and all five failure strings per bridge.
- Added-line scan over the three bridges found no modulus, target, register, architecture, task or new-subsystem literal; only the zero-skip `Num.eq_num`/`List.iter`/`nz_*` code appears. `git diff --check` returned 0. No `.py` file was created or edited.

## 7. Literature (knowledge-based; no network access was used)

- G. B. Dantzig, *Linear Programming and Extensions*, Princeton University Press, 1963 — simplex method, tableau pivoting and objective-row/RHS semantics.
- R. G. Bland, "New finite pivoting rules for the simplex method", *Mathematics of Operations Research* 2(2), 1977, 103–107 — smallest-index pivoting and the anti-cycling transition referenced by the implementation.
- E. H. Bareiss, "Sylvester's identity and multistep integer-preserving Gaussian elimination", *Mathematics of Computation* 22(103), 1968, 565–578 — fraction-free exact elimination context for exact linear algebra.
- A. Schrijver, *Theory of Linear and Integer Programming*, Wiley, 1986 — exact rational Farkas certificates, simplex pivoting and integer rounding context.
- D. Goldfarb and M. J. Todd, "Linear Programming", in *Handbooks in Operations Research and Management Science*, Vol. 1, 1989, Chapter 2 — sparse tableau/revised-simplex update context; the present change is a local zero-skip optimisation, not a sparse-matrix redesign.
- A. Neumaier and O. Shcherbina, "Safe bounds in linear and mixed-integer linear programming", *Mathematical Programming* 99, 2004, 283–296 — exact/verified LP arithmetic context.

## 8. New test and measurement digests

`test_hashes.txt` records the SHA-256 digests of all six new test files; `bridge_hashes_before.txt` and `bridge_hashes_after.txt` record the bridge digests. The raw final benchmark output, including all reported repetitions and summary lines, is `bench.out` (13,468 bytes); full validation outputs, stderr cap lines and RC files are in the same measurements directory.
