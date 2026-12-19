# T11.123.9 — generic guarded arithmetic close and bounded explicit linear certificate (forward-Montgomery bridge)

- **Task:** T11.123.9 (generic emitter bridge arithmetic fix; Stage 0 hotspot from T11.123.1)
- **Branch:** `staging` at base `02e85e78c7f702b05c10da96c361c1b375dc672e` (no commit/push by this subagent)
- **Scope:** `tools/bridge_fwd_mont.ml` (the `BRIDGE_FWD_MONT_REF_TAC` route used by
  forward-Montgomery answers), its trace anchors in
  `tools/tomont_memory_diagnosis.py`, and new focused tests.
- **No answer text or human proof was read or printed.** Answer artifacts are
  recorded by byte size and SHA-256 only. `research/axis-a/proof-consultations.jsonl`
  remains empty (0 lines, SHA-256 `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`).
- **Measurements and test outputs:** `research/receipts/t11_123_9-measurements/`
  (all files < 8 MiB; largest is 2,111,842 bytes).

## Files changed / added

Tracked modifications:

| File | SHA-256 |
|---|---|
| `tools/bridge_fwd_mont.ml` | `3f8f69c647c9ff5c4cc2b14cde16ee434511821f34941082dec519596483d25a` |
| `tools/tomont_memory_diagnosis.py` | `d39f1e1510a9776eb08dfffe70a10d1af68f2207d81d56ae25145ec9debbf3f3` |

New tests:

| File | SHA-256 |
|---|---|
| `tests/bridge_fwd_cert_shim.ml` | `0843ec5758152cc3230f70ea388d3398b6e72c7c1f2a2940440eeb2c3bed6897` |
| `tests/bridge_fwd_cert_selftest_driver.ml` | `5bb08463d63004148f3e6fe139da2250eac67317a77e7b46a4627690a595c245` |
| `tests/bridge_fwd_cert_selftest.sh` | `13d1ce8f27169c0bf9da374559510caed5ea634f178f59dfbd51e911cec5b253` |
| `tests/test_bridge_fwd_cert.py` | `4ea1515ce2ed8003555dcb997624c23095ef173e61ffe84adb3f1dee879c1944` |

Measurement receipts added under `research/receipts/t11_123_9-measurements/`:

| File | SHA-256 |
|---|---|
| `dev_real_p384_final.json` | `e0a9e60deddef2a19456938eabce917e00dbdfa4e1c133ea8e344a4804551820` |
| `tomont_p384_trace_final.json` | `541547b7de4e1c6e5b623b2f86b97c19506be6dc8a763f48e77b2647c41b5ad4` |
| `gate_dev_final.json` | `8d885cb3970a883c6d2262482bde1d989ef6b5cc3fd857fca28497d7ee4855b5` |
| `gate_target_final.json` | `c8ac53def4125c38b14758d4d193fc3084edf31ce4014a53d555386d4d4f1620` |
| `tests_verbatim.txt` | `78e687117061f184c33ff0017f12622fbbab304be3441adf0ac78a452b6e2162` |
| `dev_real_p384_final.stdout` | `70e2f9420220d12a29f875f744757f9b8d46e0a8cb995c68f890a5706e77f251` |
| `tomont_p384_trace_final.stdout` | `0991fc1cdbabb9c6de396fffc772daf69d1399cb348e173a0b9debd51a19c012` |
| `free_before_dev_final.txt` | (free -g snapshot before final dev run) |
| `free_before_target_final.txt` | (free -g snapshot before final target run) |

No frozen/sealed evidence, pinned answer, TODO.md, or ledger file was modified.

## Implementation summary

`tools/bridge_fwd_mont.ml` now contains a standalone block delimited by
`(* BEGIN FWD_CERT_STANDALONE *)` / `(* END FWD_CERT_STANDALONE *)` with a
nested LP block `(* BEGIN FWD_LP_STANDALONE *)` / `(* END FWD_LP_STANDALONE *)`:

- `fwd_int_arith_guard_limit = 8`.
- `fwd_guarded_int_arith label ths goal`: fail-closed structural guard. If the
  assumption count `n > 8`, it raises
  `FWD_ARITH_GUARD: refusing general INT_ARITH_TAC for <label> on <n> assumptions (limit 8)`.
  Otherwise it calls `prove(bridge_mk_imps ths goal, INT_ARITH_TAC)`.
- `fwd_cert_lcm`: exact LCM via `gcd_num` (`NumExt`,
  `.bench/hol-light-stamp3/bignum_zarith.ml:157-161`).
- `fwd_cert_lp_feasible matrix rhs ncols`: exact rational Phase-I simplex for
  `A z = b, z >= 0` using `Num` (HOL Light `bignum_zarith.ml:9`), Bland's rule,
  iteration budget 20,000, and a primal replay/negative-entry check; returns
  `Some z` or `None` (infeasible). This follows the exact-rational Phase-I
  approach of the local prototype `tools/linear_bound_cert.py` (documented there
  as standalone/not wired into the kernel; only the algorithm idea is reused,
  the proof is rebuilt by HOL Light rules).
- `fwd_cert_lf_le` / `fwd_cert_lf_lt` / `fwd_cert_lf_eq`: parse integer `<=`,
  `<`, and `=` assumptions into sparse exact rational linear forms using the
  existing `bridge_lf_of_term` / `bridge_lf_add` / `bridge_lf_scale` /
  `bridge_lf_neg` helpers (`tools/bridge.ml:1498-1568`).
- `fwd_cert_nonneg hyps_terms g_tm`: sets up the Farkas feasibility problem for
  the goal negation `n_form = -g_form - 1`, solves with the bounded LP, replays
  the rational certificate exactly; it accepts only when the combined form has
  no atoms and constant `-1`, otherwise raises `FWD_CERT_NOMATCH`. It then
  clears denominators with `D = lcm`, converts to integer weights, and builds a
  kernel proof only with derived HOL Light rules:
  - equalities: `fwd_eq_scale` / `fwd_eq_add` and `INT_SUB_0`;
  - inequalities: `INT_SUB_LE`, `INT_LT_DISCRETE`, `INT_LE_MUL` (with `INT_POS`),
    `INT_LE_ADD`, `INT_LE_REFL`;
  - final closed ground inequality: `INT_LE_CONV`, `NOT_INTRO` / `DISCH` /
    `NOT_ELIM`, and the proved closed helper `FWD_NOT_NEG_GE`
    (`!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`);
  - final closed arithmetic identity via `CONV_TAC INT_RING`.
  No axiom, oracle, or unchecked native computation is introduced.
- `fwd_linear_cert_prove ths goal`: supports goal shapes `<=`, `<`, `=`. It
  stacks implications over `hyps_terms`, verifies `aconv (concl th) (bridge_mk_imps ths goal)`
  and `hyp th = []`; otherwise fails closed.
- `fwd_prove_imps label ths goal`: dispatches `n <= 8` to
  `fwd_guarded_int_arith`; `n > 8` to `fwd_linear_cert_prove`. On
  `FWD_CERT_NOMATCH` it raises
  `FWD_CERT_NOMATCH: no explicit linear certificate for <label> (<n> assumptions)`;
  other failures are wrapped as `FWD_ARITH_GUARD: refusing general INT_ARITH_TAC ...`.
  There is no fallback to general `INT_ARITH_TAC` above the limit.
- All former large-closure bridge call sites now use `fwd_prove_imps` with labels:
  `fwd_val_hi_le`, `fwd_prove_bound`, `fwd_forced_eqs`, `fwd_try_force_atom`,
  `fwd_try_force_bound`, `update_tbl_eq`, `fwd_final_certificate`.
  `fwd_try_force_atom` / `fwd_try_force_bound` preserve the historical
  failure-to-`None` behavior for certificate non-match, but re-raise
  `FWD_ARITH_GUARD` fail-closed. `fwd_contradiction` uses
  `fwd_guarded_int_arith` (2 assumptions).
- Exhaustive grep in `tools/bridge_fwd_mont.ml`: the only remaining
  `INT_ARITH_TAC` calls are inside `fwd_guarded_int_arith` (guarded implication
  close) and the closed small theorem `FWD_NOT_NEG_GE`, plus one pre-existing
  theorem-skeleton use `ASM_INT_ARITH_TAC` at line 263. No
  `prove(bridge_mk_imps ..., INT_ARITH_TAC)` exists outside the guarded helper.
- `tools/tomont_memory_diagnosis.py` patch anchors were updated to the new
  call sites (`PROVE_BOUND_OLD/NEW`, `trace_try_val`,
  `trace_force_bound_prove`, `trace_update_tbl_lo/hi`, `before_cert`).
  `python3 -m py_compile tools/tomont_memory_diagnosis.py` passes.

**Scope note / remaining bridge call sites:** `tools/bridge.ml` contains other
`INT_ARITH_TAC` call sites (e.g. lines 1914, 1922, 3383, 3458, 3478, 4548, 4598,
4611, 6008) for other bridge routes; they were not changed by this task. The
Stage 0 hotspot and the generic guard/certificate here are on the
forward-Montgomery route (`bridge_fwd_mont.ml`). Guarding the base
`bridge.ml` routes would change non-forward-Montgomery emitted answers and is
left as an explicit follow-up requiring its own equivalence/census check.

## Measurements

All numbers below are read from the stored JSON receipts under
`research/receipts/`; no hand-typed extrapolation. Runs used `free -g` first
(stored snapshots: 79 GiB available before dev, 78 GiB before target), one
heavy process at a time, and the authorized caps.

### Private development witness `dev_real_p384`
`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`, 2G legacy cap,
`--full-gc all --objects 8 --top-relations 8 --limb-width 6`.

Command (run from repo root, after the final code was in place):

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
  --workdir .bench/t11_123_9/dev_real_p384_final \
  --full-gc all --cap 2G --inner-timeout 480 --outer-timeout 600 \
  --objects 8 --top-relations 8 --limb-width 6 \
  --out .bench/t11_123_9/dev_real_p384_final.json
```

| Metric | Before (`t11_123_1-measurements/dev_real_p384.json`) | After (`dev_real_p384_final.json`) |
|---|---:|---:|
| run rc | 0 | 0 |
| `checked` | true | true |
| verdict conclusion sha256 | `0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210` | identical |
| verdict hyp / frees / axiom_mask | `0` / `0` / `1,2,3` | identical |
| markers | 320 | 320 |
| peak marker wall_s | 129.635018 | 128.811827 |
| outer elapsed_s (`cap.sh`) | 170.211 | 169.463 |
| max marker `gc_live_bytes` | 160,588,696 | 160,605,608 |
| max marker `gc_alloc_bytes` | 119,872,458,984 | 119,874,824,992 |
| `rss_summary.max_bytes` | 354,598,912 | 373,342,208 |
| `rss_summary.max_peak_bytes` / cgroup `memory.peak_bytes` | 397,303,808 | 454,541,312 |
| `phase_answer` bytes / sha256 | 430,669 / `860fbac5c2541b411bcef6c3400ca8784455726a90841f64037969e327356d39` | 447,271 / `20a895efe9ebac86dbd0b0cda49c67289815579191c78bb6736c2fcaf6ae0ab2` |

The `phase_answer` size/digest change is expected because
`tools/bridge_fwd_mont.ml` is inlined into the emitted phase answer; the
kernel verdict and conclusion digest are unchanged.

`tools/memory_ledger.py gate` on this pair reported `overall=not_comparable`
(`matched_workload=True`, `matched_instrumentation=False`) because the
committed baseline JSON predates the `skip_decoded` option key and was recorded
with a different probe source (`0db2c872...` vs current `606d4223...`; see
`gate_dev_final.json` and `tests_verbatim.txt`). The gate's computed metric
pairs were: `peak_live_bytes` 105,261,768 -> 105,263,944; `peak_rss_kb`
237,088 -> 237,372; `allocated_in_run_bytes` 23,175,940,440 ->
23,175,947,064; `peak_cgroup_bytes` 397,303,808 -> 454,541,312 (ratio 1.1441);
`peak_sharing_ratio` 3.816796 -> 3.816796. Honest note: if the instrumentation
signature were comparable, the cgroup peak ratio 1.1441 would exceed the 1.10
gate threshold; the other four metrics are unchanged/pass.

### Development `tomont_p384` row (decision 0028 diagnostic scope)
`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`, 23G reserve policy,
`--full-gc off --trace --skip-decoded --objects 0 --top-relations 1 --limb-width 6`,
pinned answer used hash/size only.

Command (run from repo root):

```bash
python3 tools/tomont_memory_diagnosis.py --workload tomont_p384_trace_23g --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_123_9/tomont_p384_trace_final2 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 23G --policy reserve --reserve 8G \
  --decision research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md \
  --inner-timeout 240 --outer-timeout 300 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_123_9/tomont_p384_trace_final2.json
```

| Metric | Before (`t11_123_1-measurements/tomont_p384_trace_23g.json`) | After (`tomont_p384_trace_final.json`) |
|---|---:|---:|
| outcome | rc 137, OOM-killed at 23 GiB cap (`memory.events.oom_kill=3`) | rc 5, tactic exception, no OOM (`oom=0`, `oom_kill=0`) |
| `checked` / verdict line | false / none | false / none |
| markers | 308 | 532 |
| first `bridge:force_atom:prove:entry:46` pair (seq 307 -> 308) alloc delta | 98,158,506,096 B | 4,018,624 B |
| same pair live delta | 21,100,829,984 B | 460,192 B |
| same pair wall delta | 44.725855 s | 0.003085 s |
| max marker `gc_live_bytes` | 21,548,603,688 (21.1 GB) | 488,969,632 (~456 MiB) |
| max marker `gc_alloc_bytes` (cumulative) | 240,981,892,600 | 143,494,229,128 (spread over 150 force-atom cert calls; max hyp 56, min hyp 40) |
| max marker wall_s | 65.041123 | 20.752981 |
| `rss_summary.max_bytes` | 24,319,205,376 | 550,875,136 |
| cgroup `memory.peak_bytes` | 24,696,061,952 (cap) | 570,793,984 |
| outer elapsed_s | 110.928 (killed) | 61.791 |
| capture/cgroup elapsed_s | — (killed) | 51.379 |
| `phase_answer` bytes / sha256 | 430,608 / `0a9689d0e8922bdefca4fc9bd3c2e12e87fe48aa60a724f9f3c6655442954538` | 447,210 / `2900e92371d7255b5c58d046e1c935d99cac7798dade11e71473d51929ae95e1` |
| pinned answer hash/size | `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`, 428,057 B | identical (`text_read=false`) |

The post-fix run no longer blows up at the arithmetic decision procedure: the
first 46-assumption `try_val` call allocates 4,018,624 B and 460,192 B live
(versus 98,158,506,096 B allocated and 21,100,829,984 B live before). The run
now reaches the residual-forcing failure after 532 markers:
`ANSWER_EXCEPTION: Failure("FWD_REAL: cannot force residual quotient atoms")`
(`verdict.transcript:23394`). This is a separate residual-forcing gap, not an
OOM and not an `FWD_ARITH_GUARD`/`FWD_CERT_NOMATCH` refusal; no such refusal
appears in the verdict transcript.

`tools/memory_ledger.py gate` on this pair: `overall=pass`, `comparable=True`,
`matched_workload=True`, `matched_instrumentation=True`
(`gate_target_final.json`):

| Gate metric | Baseline | Candidate | Status |
|---|---:|---:|---|
| `peak_live_bytes` | 21,548,603,688 | 488,969,632 | pass |
| `peak_rss_kb` | 21,355,860 | 524,636 | pass |
| `allocated_in_run_bytes` | 144,547,426,336 | 47,057,404,008 | pass |
| `peak_cgroup_bytes` | 24,696,061,952 | 570,793,984 | pass |
| `peak_sharing_ratio` | 3.666692 | 3.666692 | pass |

## Tests (verbatim outputs stored in `tests_verbatim.txt`)

`tests/bridge_fwd_cert_selftest.sh` extracts the standalone block verbatim from
`tools/bridge_fwd_mont.ml`, prepends `tests/bridge_fwd_cert_shim.ml` (exact
copies of the needed `tools/bridge.ml` helper layer) and
`tests/bridge_fwd_cert_selftest_driver.ml`, runs under
`tools/cap.sh --timeout 300 4G`, and checks 40 assertions in real HOL Light:

```text
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=40 failures=0)
```

The 40 checks cover: exact rational LP feasibility/infeasibility/empty system;
guard limit 8, 8-assumption acceptance, 9-assumption refusal with
`FWD_ARITH_GUARD: ... guard_test ... 9 assumptions ... limit 8`; bounded
certificate over 9/10/11/12/20 assumptions across `<=`, `<`, `=`, denominators
(2*x <= 0 -> x <= 0; 2*x <= 1 & 1 <= 2*x -> 2*x = 1), large constant 2^64,
equality chains, and 20 assumptions across 11 variables; for each, no
hypotheses, conclusion equals `bridge_mk_imps ths goal`, axiom stamps within
`[1;2;3]`, MP reaches the goal with hypotheses drawn from assumptions;
unprovable goal refused as `FWD_CERT_NOMATCH`; non-linear goal wrapped as
`FWD_ARITH_GUARD`.

Python structural tests:

```text
python3 -m unittest tests.test_bridge_fwd_cert -v
...
Ran 7 tests in 0.001s
OK
```

They verify marker uniqueness, guard threshold/diagnostics, `INT_ARITH_TAC` only
in the guarded helper (plus closed `FWD_NOT_NEG_GE`), generic certificate code
(no target/modulus/atom branch in stripped code), all bridge call sites routed
through `fwd_prove_imps`, exact-once trace anchors against
`tools/tomont_memory_diagnosis.py`, and presence/syntax of the test assets.

Existing memory-ledger tests:

```text
python3 -m unittest tests.test_memory_ledger -v
...
Ran 11 tests in 0.855s
FAILED (failures=1)
```

The single failure is pre-existing at HEAD, not caused by these edits:
`test_committed_ledger_if_present_is_fresh_and_valid` reports
`ledger mismatch stored_sha256=1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82 recomputed_sha256=5ca4028d39541fbac1bd90a435e52fcd1cc5de96052715c74c8a99ffcd136bfd`.
The other 10 tests pass; `test_probe_patch_is_measurement_only_and_handles_all_anchors`
passes with the updated anchors. `python3 -m py_compile tools/tomont_memory_diagnosis.py`
also passes.

## Refreeze / census status and exact blockers

**Not done in this task** (and not claimed):

1. `tools/bridge_fwd_mont.ml` is inlined into emitted forward-Montgomery
   answers; the measured `phase_answer` byte size and SHA-256 changed (see
   tables). Therefore all affected emitted answers and frozen sealed
   evidence/manifests would need to be regenerated/re-frozen/re-checked
   through strict self-containment, including the whole census of 246
   self-contained rows.
2. Exact authorization blocker: decision 0028 authorizes only the
   development-only 23G diagnostic of `tomont_p384`; the standard heavy cap is
   16G and one heavy process at a time. Re-emitting/re-checking the full census
   and rewriting frozen sealed manifests/evidence is outside this task's
   authorization and would be a separate heavy task. The pinned attempt-2
   answer was left byte-identical (hash/size above).
3. The development `tomont_p384` row after the memory fix reaches a different
   constructor gap, `FWD_REAL: cannot force residual quotient atoms`
   (`rc=5`), rather than verifying. That residual-forcing gap must be addressed
   before the row can pass again; it is not an arithmetic blow-up.
4. Other `tools/bridge.ml` routes retain direct `INT_ARITH_TAC` call sites (see
   scope note); they were not guarded here.
5. Pre-existing repository evidence drift (unrelated to these edits):
   - the committed mathematical memory ledger is stale vs the current
     lifecycle/input files (`test_committed_ledger_if_present_is_fresh_and_valid`
     failure above);
   - the committed T11.123.1 dev measurement used an older probe source
     (`0db2c872...` vs current `606d4223...`), so its ledger gate is
     `not_comparable` on instrumentation even though the workload matches.

## Required TODO update (orchestrator to apply; TODO.md not edited here)

Keep **T11.123.9** open. Suggested entry update:

```markdown
- [ ] **T11.123.9 (P0) ...**
  - [x] Forward-Montgomery generic arithmetic fix (T11.123.9 partial; receipt
    `research/receipts/t11_123_9-fwd-linear-certificate.md`): replaced
    large-closure `INT_ARITH_TAC` in `tools/bridge_fwd_mont.ml` with
    guarded fail-closed threshold 8 plus bounded exact-rational Farkas/linear
    certificate replay; tests `tests/bridge_fwd_cert_selftest.sh`,
    `tests/test_bridge_fwd_cert.py`. Measured `tomont_p384` 23G diagnosis no
    longer OOMs (peak cgroup 570,793,984 B vs 24,696,061,952 B cap; max live
    488,969,632 B vs 21,548,603,688 B; first 46-hyp call alloc delta
    4,018,624 B vs 98,158,506,096 B); dev private witness verdict unchanged;
    pinned attempt-2 answer unchanged.
  - [ ] Remaining: fix post-memory residual forcing gap
    `FWD_REAL: cannot force residual quotient atoms` on `tomont_p384`;
    guard remaining `tools/bridge.ml` route call sites if in scope; refreeze,
    re-emit and re-check full census through strict self-containment (and
    regenerate stale ledger) under separate authorization; keep pinned
    attempt-2 answer byte-identical.
```

## Verified local sources cited

- `tools/bridge.ml`: `BRIDGE_INT_LE` (line 1279), `bridge_int_add_tm`/literal
  templates (1484-1496), sparse exact rational linear forms
  `bridge_lf_coeff`/`addc`/`add`/`scale`/`neg`/`num`/`of_term` (1498-1568),
  `bridge_mk_imps` (1847).
- `tools/linear_bound_cert.py`: exact-rational Phase-I simplex / Farkas
  prototype (documented standalone, not wired into kernel).
- `src/tools/arith_derive/linear_certificate.rs`: scaled certificate and
  `EQ_MULT_LCANCEL` lemma reference (lines 15-22, 432-445, 450).
- `.bench/hol-light-stamp3/int.ml`: `INT_LT_DISCRETE` (235), `INT_LE_ADD`
  (389), `INT_LE_ANTISYM` (393), `INT_LE_MUL` (404), `INT_SUB_LE` (590),
  `INT_LE_CONV` (871), `INT_RING` (1123).
- `.bench/hol-light-stamp3/realarith.ml`: `REAL_SUB_LE` (48), `REAL_SUB_0`
  (70).
- `.bench/hol-light-stamp3/bignum_zarith.ml`: `module Num` (9), `NumExt.gcd_num`
  (157-161).
