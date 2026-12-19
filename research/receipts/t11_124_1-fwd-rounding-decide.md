# T11.124.1 — integer rounding, decide-outside and explicit refusal (forward-Montgomery bridge)

- **Task:** T11.124.1 (P0) integer rounding and decide outside; close development `tomont_p384`.
- **Branch:** `staging` at base `e1744e9c9d9675c08dbcfd94751389742e2bb6bb` (no commit/push by this subagent).
- **Scope:** `tools/bridge_fwd_mont.ml` (the `FWD_CERT_STANDALONE` block and
  `fwd_try_force_atom` / `solve_residual`), plus the focused test assets
  `tests/bridge_fwd_cert_shim.ml`,
  `tests/bridge_fwd_cert_selftest_driver.ml`,
  `tests/test_bridge_fwd_cert.py`, and measurement receipts under
  `research/receipts/t11_124_1-measurements/`.
- **No answer text or human proof was read or printed.** The pinned attempt-2
  answer was recorded by hash/size only (`7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`,
  428,057 bytes, unchanged). `research/axis-a/proof-consultations.jsonl`
  remains 0 lines (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`).

## Diagnosis of the development `tomont_p384` residual

Instrumented (temporary, reverted) runs of the development `tomont_p384`
decoded close at the failure point established:

- `bad_nonempty:75`: `solve_residual` has 75 residual quotient atoms whose
  coefficient is not a multiple of the modulus.
- Classification by exact interval propagation over the selected closure rows
  and decoded bounds (measured in the diagnostic run; no atom names or target
  values are hard-coded in the implementation):
  - **32** are `&(bitval carry_s...)` atoms with decoded bounds `0..1` and
    exact integer range `0..1` (binary but not a singleton 0/1; both 0 and 1
    remain feasible under the selected 6-row closure).
  - **43** are `&(val ...)` atoms with decoded bounds `0..2^64-1`, including
    input limbs `&(val a_0)`..`&(val a_5)` and word-op atoms such as
    `word_and`, `word_xor`, `word_not`, `word_shl`, `word_ushr`,
    `word_subword`.
- The previous rational closure path failed for the binary atoms because
  rational LP cannot rule out a value such as 0.5; it also cannot decide the
  non-binary word/input atoms. A linear row-span check modulo the modulus on
  the decoded equality rows also showed the target form is not in that row
  span modulo the modulus because the free word-op atoms are unconstrained
  by the linear hypotheses.
- Therefore the exact next blocker after this task is explicit:
  the decoded closure still contains non-binary word/input atoms as free
  linear atoms, and the 32 binary carry atoms vary with the symbolic input;
  deciding a fixed 0/1 branch per free binary atom cannot rewrite the residue
  into a modulus multiple without either branch/case handling or generic
  word-operation normalisation in the decoded bridge.

## Implementation

`tools/bridge_fwd_mont.ml`:

- Added the derived discrete integer step `FWD_INT_LT_SUC_LE`
  (`x < y + 1 ==> x <= y`, proved from `INT_LT_DISCRETE` and `INT_LE_RADD`;
  no new axiom, no new `INT_ARITH_TAC` call).
- Extended the bounded explicit certificate (`fwd_cert_nonneg`) with a
  bounded Chvátal–Gomory closure:
  - source inequalities include the parsed `<=`/`<` hypotheses, both
    directions of equalities, and the goal negation;
  - single inequalities and sharing pairs are combined with nonnegative
    integer weights, divided by the coefficient gcd `g > 1`, and rounded to
    constant `floor(c/g)` only when the constant is not divisible by `g`;
  - budgets are explicit and bounded (`max_cuts = 64`, `max_pairs = 512`,
    `max_rounds = 3`), and the numeric closure runs outside the kernel;
  - only cuts actually used by the Farkas certificate are replayed, by
    derived rules (`INT_LE_MUL`, `INT_LE_ADD`, `INT_LT_RADD`,
    `INT_LT_LMUL_EQ`, `INT_LET_TRANS`, `INT_REDUCE_CONV`, `INT_RING`, and
    `FWD_INT_LT_SUC_LE`), each step linear in the cut size.
  - The base rational Farkas path is still attempted first; cuts are built
    only when it returns `FWD_CERT_NOMATCH`.
- Added generic exact integer interval reasoning inside the standalone block:
  `fwd_cert_interval_narrow` (box bounds plus linear equality rows, exact
  integer ceil/floor, at most 8 rounds) and `fwd_cert_decide_atom`, returning
  tagged outcomes `infeasible`, `decided`, `binary`, or `uncertifiable`.
- `fwd_try_force_atom` now decides outside the kernel first:
  - only a singleton decided 0/1 calls the kernel certificate, once, for that
    branch (never `try_val 0` followed by `try_val 1` with a failing proof);
  - binary-undecided and non-binary atoms are refused explicitly with the
    `FWD_UNCERTIFIABLE_ATOM` prefix.
- `solve_residual` collects explicit refusals and, when no atom progresses,
  fails with
  `FWD_UNCERTIFIABLE_ATOM: <k> of <n> residual quotient atoms not decidable to 0/1; ...`
  instead of probing with failing proofs. There is no fallback to general
  `INT_ARITH_TAC`.

The exact refusal observed on development `tomont_p384` (stored verbatim in
`research/receipts/t11_124_1-measurements/refusal_lines.txt`):

```text
ANSWER_EXCEPTION: Failure("FWD_UNCERTIFIABLE_ATOM: 75 of 75 residual quotient atoms not decidable to 0/1; first: FWD_UNCERTIFIABLE_ATOM: target range 0..1 is binary but not a singleton 0/1")
```

## Measurements

All numbers below are read from the stored JSON receipts in
`research/receipts/`; `free -g` snapshots were taken before each heavy run
(`research/receipts/t11_124_1-measurements/free_before_dev.txt`,
`free_before_target.txt`; 74 GiB available). One heavy process at a time.

### Private development witness `dev_real_p384`

Command (same as T11.123.9, new workdir/out):

```bash
python3 tools/tomont_memory_diagnosis.py --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_124_1/dev_real_p384 \
  --full-gc all --cap 2G --inner-timeout 480 --outer-timeout 600 \
  --objects 8 --top-relations 8 --limb-width 6 \
  --out .bench/t11_124_1/dev_real_p384.json
```

| Metric | Before (T11.123.9 `dev_real_p384_final.json`) | After (`dev_real_p384.json`) |
|---|---:|---:|
| run rc / verdict | 0 / checked | 0 / checked |
| conclusion sha256 / hyp / frees / axiom mask | `0a8ded2b...d9af210` / 0 / 0 / 1,2,3 | identical |
| markers | 320 | 320 |
| max marker `gc_live_bytes` | 160,605,608 | 162,322,816 |
| max marker `gc_alloc_bytes` | 119,874,824,992 | 119,875,500,280 |
| `rss_summary.max_bytes` | 373,342,208 | 425,508,864 |
| cgroup `memory.peak_bytes` | 454,541,312 | 466,337,792 |
| outer elapsed_s (`cap.sh`) | 169.463 | 169.612 |
| `phase_answer` bytes / sha256 | 447,271 / `20a895ef...` | 466,831 / `edf56089...` |

`tools/memory_ledger.py gate` (`gate_dev.json`): `overall=pass`,
`comparable=True`, `matched_workload=True`, `matched_instrumentation=True`;
metrics `peak_live_bytes` 105,263,944 -> 105,265,184,
`peak_rss_kb` 237,372 -> 237,776, `allocated_in_run_bytes`
23,175,947,064 -> 23,175,938,640, `peak_cgroup_bytes` 454,541,312 ->
466,337,792 (ratio 1.0260, below 1.10), `peak_sharing_ratio` 3.816796 ->
3.816796.

### Development `tomont_p384` under decision 0028

Command (same diagnostic scope as T11.123.9, new workdir/out):

```bash
python3 tools/tomont_memory_diagnosis.py --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_124_1/tomont_p384_trace \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 23G --policy reserve --reserve 8G \
  --decision research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md \
  --inner-timeout 240 --outer-timeout 300 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_124_1/tomont_p384_trace.json
```

| Metric | Before (T11.123.9 `tomont_p384_trace_final.json`) | After (`tomont_p384_trace.json`) |
|---|---:|---:|
| outcome | rc 5, `FWD_REAL: cannot force residual quotient atoms` | rc 5, `FWD_UNCERTIFIABLE_ATOM: 75 of 75 ...` |
| `checked` / verdict line | false / none | false / none |
| markers | 532 | 382 |
| `bridge:force_atom:prove:entry:*` markers | 150 | 0 |
| `bridge:solve_residual:force_atom:entry:*` markers | 75 | 75 |
| `bad_nonempty` / `progressed` | `75` / `0:127` | `75` / `0:127` |
| max marker `gc_live_bytes` | 488,969,632 | 443,809,128 |
| max marker `gc_alloc_bytes` | 143,494,229,128 | 142,850,511,224 |
| max marker wall_s | 20.752981 | 20.685933 |
| `rss_summary.max_bytes` | 550,875,136 | 554,663,936 |
| cgroup `memory.peak_bytes` | 570,793,984 | 556,765,184 |
| outer elapsed_s (`cap.sh`) | 61.791 | 62.091 |
| `phase_answer` bytes / sha256 | 447,210 / `2900e923...` | 466,770 / `fe7e9c5d...` |
| pinned answer hash/size | `7ea3fd16...bdb901`, 428,057 B | identical (`text_read=false`) |

`tools/memory_ledger.py gate` (`gate_target.json`): `overall=pass`,
`comparable=True`, `matched_workload=True`, `matched_instrumentation=True`;
metrics `peak_live_bytes` 488,969,632 -> 443,809,128,
`peak_rss_kb` 524,636 -> 511,184, `allocated_in_run_bytes`
47,057,404,008 -> 46,413,003,000, `peak_cgroup_bytes` 570,793,984 ->
556,765,184, `peak_sharing_ratio` 3.666692 -> 3.666692.

The run still ends in a refusal rather than a kernel-checked verdict; no OOM
(`oom=0`, `oom_kill=0`) and no failing-proof probes (`0` prove-entry markers,
down from `150`).

## Tests (verbatim in `research/receipts/t11_124_1-measurements/tests_verbatim.txt`)

OCaml selftest (`tests/bridge_fwd_cert_selftest.sh`, real HOL Light, capped
`tools/cap.sh --timeout 300 4G`) now runs 69 assertions:

```text
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=69 failures=0)
```

New kernel checks cover integer rounding through the certificate path:
`2*x <= 1` + `0 <= x` -> `x = 0`; `2*x <= 3` -> `x <= 1`; negative floor
`2*x <= -1` -> `x <= -1`; equality integrality `2*x = 1` contradiction; and
the integrality-forced quotient atom `3*x = y`, `0 <= y <= 1`, `0 <= x` ->
`x = 0`. All use 9 assumptions (above the guard 8) and check no hypotheses,
stacked-implication conclusion, axiom stamps `[1;2;3]`, MP goal and
hypothesis provenance. Exact interval decision checks cover binary-undecided,
decided-0, uncertifiable-range and integer-infeasible closures.

Python structural/behavioral tests:

```text
python3 -m unittest tests.test_bridge_fwd_cert -v
...
Ran 9 tests in 0.001s
OK
```

They verify the new rounding/decide helpers are generic, bounded and named,
that `fwd_try_force_atom` calls `fwd_cert_decide_atom` before `try_val` and
never contains the old `try_val fwd_zero` / `try_val fwd_one` branch probes,
that `FWD_UNCERTIFIABLE_ATOM` refusal is present, that trace anchors still
match once, and that the test assets contain all new cases.

## Safety and unchanged evidence

- No pinned answer, frozen/sealed evidence, or `.bench/s2n-bignum/*/proofs`,
  `.bench/ml_files`, `.bench/toplevel-thms/*.ml` was read, listed or modified.
- All heavy runs used `free -g` preflight, `tools/cap.sh`, one heavy process
  at a time, and decision 0028's reserve policy for the development row.
- `TODO.md` was not edited; publication is deferred to the orchestrator.

## Citations / verified local sources

- Chvátal–Gomory rounding principle: a nonnegative rational combination of
  integer linear inequalities whose variable coefficients are integers can
  have its right-hand side rounded down (Chvátal, *Edmonds polytopes and a
  hierarchy of combinatorial problems*, Discrete Math. 4 (1973) 305–337;
  Gomory, *An algorithm for integer solutions to linear programs*, 1958/1960).
- HOL Light integer rules used in the derived replay:
  `.bench/hol-light-stamp3/int.ml`: `INT_LT_DISCRETE` (line 235),
  `INT_EQ_IMP_LE` (372), `INT_LET_TRANS` (387), `INT_LE_RADD` (413),
  `INT_LT_RADD` (460), `INT_LT_LMUL_EQ` (449), `INT_MUL_RZERO` (496),
  `INT_LE_CONV` (871)/`INT_RING` (1123), and
  `.bench/hol-light-stamp3/bignum_zarith.ml`: `Num.floor_num` (35),
  `Num.ceiling_num` (25), `Num.quo_num` (79).
- Existing bridge helpers copied into the test shim:
  `tools/bridge.ml` `bridge_lf_term` (line 1590) and the sparse form
  helpers (1498–1568); `tools/bridge_fwd_mont.ml` `fwd_cert_lf_*`,
  `fwd_cert_lp_feasible`, `fwd_cert_nonneg`, `fwd_prove_imps`.

## Required TODO update (orchestrator to apply; TODO.md not edited here)

Update T11.124.1 to record:

```markdown
- [ ] **T11.124.1 (P0) Integer rounding and decide outside; close development
  `tomont_p384`.** Implemented bounded Chvátal–Gomory rounding in the
  certificate path (`FWD_INT_LT_SUC_LE`, bounded cut closure, derived-rule
  replay, no new `INT_ARITH_TAC`) and exact integer interval decide-outside
  with explicit `FWD_UNCERTIFIABLE_ATOM` refusal; tests
  `tests/bridge_fwd_cert_selftest.sh` (69 checks) and
  `tests/test_bridge_fwd_cert.py` (9 tests). Private p384 witness still
  checked (rc 0); development `tomont_p384` now stops with explicit refusal
  (`75 of 75 residual quotient atoms not decidable to 0/1`; 0 failing-proof
  probes vs 150; cgroup peak 556,765,184 B vs 570,793,984 B; gate pass) and
  was not closed to a verdict. Exact next blocker: 32 free binary carries and
  43 non-binary word/input atoms (`word_and`, `word_xor`, `word_not`,
  `word_shl`, `word_ushr`, `word_subword`, `val a_i`) in the decoded residual;
  needs branch/case handling for free binary atoms and/or generic decoding
  normalisation of those word operations before the quotient residue can be a
  modulus multiple. Receipt `research/receipts/t11_124_1-fwd-rounding-decide.md`.
```
