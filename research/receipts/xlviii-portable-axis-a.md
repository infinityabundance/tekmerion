# XLVIII — the portable official rerun: 36/36 with the Tekmerion simulator, 3/3 solver-free

- **Date:** 2026-11-29
- **Branch:** `staging`, start HEAD `26716f0`; tree clean before and after.
- **Question:** does the optimised Tekmerion simulator run inside the benchmark's HOL Light, and do
  the arithmetic closes hold **with no solver available**?
- **Answer:** **yes for 36/36** with the portable backend, and **yes for the three ARM p25519 closes
  with `cadical` replaced by a shim that exits 127**. One of the 36 answers (`arm.bignum_neg_p521`)
  does not use the Tekmerion simulator route at all; that is reported, not hidden.

## 1. Configuration B — portable backend, solver available

- Answers emitted with `TEKMERION_SIM_BACKEND` **unset** (the Tekmerion simulator), `--mode answer`,
  `TEKMERION_ALG_CLOSE` set for the three measured ARM p25519 tasks only.
- `.bench/s2n-bignum-bench/eval-20261129_035035`.
- **36/36 `OK`**, no `FAIL`/`ERROR`/`TIMEOUT`; all 36 `*.run.errlog` are 0 bytes.
- Combine: 36/36 `syntactic check PASSED`.
- Peak under the cap: `sampled_group_peak_rss_kb=4900084`, `max_process_vmhwm_kb=1722984`.

Answer-side checks, re-run by the orchestrator:

```
grep -rl 'inference_count' .bench/xlviii-portable/answers | wc -l   -> 0
grep -rl 'TEKMERION_MEASURE = ref false' .bench/xlviii-portable/answers | wc -l -> 17
ls -d .bench/xlviii-portable/answers/*/ | wc -l                     -> 36
```

Zero `inference_count` references is the portability condition: the benchmark's HOL Light does not
define it, and the answer no longer needs it.

**The 17/18 ARM correction.** Seventeen ARM answers carry the portable preamble. The eighteenth,
`arm.bignum_neg_p521`, does not: its emitted tactic does not contain `TEKMERION_ARM_SIMULATION`, so
`tekmerion_arm_requested` is false and the answer takes the framework simulation route. Its marker set
is `{TEKMERION_ALG_CLOSE, TEKMERION_RESIDUE_CLOSE, TEKMERION_SLICE_CONTROL, TEKMERION_SLICE_DEBUG}`
against a portable peer's additional `TEKMERION_MEASURE` ×11 and `TEKMERION_ARM_*` steps. It still
returns `OK`. So the accurate statement is **35/36 answers exercise the Tekmerion simulator; 36/36
verify**; the p521-neg route is a separate question (`XLVIII.1.6` below).

Entry points as emitted (the brief's grep pattern was wrong for sub):

```
arm.bignum_add_p25519: BRIDGE_ADD_REF_ALG_TAC ×4
arm.bignum_sub_p25519: BRIDGE_SUB_RESIDUE_ALG_TAC ×3   (not BRIDGE_SUB_REF_ALG_TAC)
arm.bignum_neg_p25519: BRIDGE_NEG_REF_ALG_TAC ×3
```

## 2. Configuration C — portable backend, **no solver available**

Three ARM p25519 answers, `cadical` shadowed by a shim that exits 127, and the real cadical directory
absent from `PATH`:

```
#!/bin/sh
echo "cadical is not available (solver-free probe)" >&2
exit 127
```

- `.bench/s2n-bignum-bench/eval-20261129_043311`.
- **3/3 `OK`** (add 3.785 s, neg 0.487 s, sub 0.310 s); all three `*.run.errlog` are 0 bytes.
- `grep -c cadical` over the six out/err logs: **0, 0, 0, 0, 0, 0**. No invocation reached the shim.

This is **positive evidence**, not a log silence: the solver could not have run, and the proofs still
closed. The three closes are the measured `ALGEBRAIC_CLOSE_TASKS` routes, not a general claim.

## 3. What this changes

| configuration | result | status |
|---|---|---|
| A: upstream backend, solver assisted | 36/36 `OK` | `xliii-axis-a.md` (regression baseline) |
| B: **Tekmerion portable backend**, solver available | **36/36 `OK`** | this receipt |
| C: **Tekmerion portable backend, solver-free** | **3/3 `OK`** (ARM p25519) | this receipt |
| D: native certificate + independent check | IX.87 only, pre-0.3.2 objects | `KF.00` |

The cost numbers and the official answers now come from the same tactics on the measured surface.
The solver-free split is **3 of 36** in this run, and it is the three routes with a measured
solver-free close; x86 p25519 is **not** claimed (`ALGEBRAIC_CLOSE_TRIALS` is defined but never
consulted — `XLVIII.0.3`).

## 4. A defect found and fixed in the harness (`tools/cap.sh`)

Every wall-clock figure in the subagent's first report equalled its `--timeout`, which is impossible.
Reproduced:

```
$ time tools/cap.sh --timeout 8 12G -- true 2>&1 | cat
real 0m8.025s
$ time tools/cap.sh --timeout 8 12G -- true >/dev/null 2>&1
real 0m0.025s
```

Cause: the RSS sampler and the timeout watchdog are background subshells that inherited the caller's
stdout/stderr. When the command finished first, the watchdog's `sleep` kept the pipe's write end open,
so a reader saw EOF only at the timeout. **Any harness timing measured through a pipe was inflated to
the timeout.**

Fix: both subshells now begin with `exec >/dev/null 2>&1`. After the fix:

```
$ time tools/cap.sh --timeout 8 12G -- true 2>&1 | cat
real 0m0.025s
$ tools/cap.sh --timeout 2 12G -- sleep 10
cap.sh: TIMEOUT after 2s; ... rc=124        (3.0 s wall, rc preserved)
$ bash tests/cap_group_kill.sh              -> CONTROL PASS
```

The real work spans, from eval-dir mtimes (not from piped `date`): B ≈ **440 s**, C ≈ **43 s**, emit
≈ **7 s**. No previous *proof* measurement is affected — those read the kernel's own counter — but any
run whose duration was inferred from a piped invocation must be re-timed.

## 5. Verification performed by the orchestrator

```
git status --short                                            -> empty
eval-20261129_035035/*.judge.txt                      -> 36 files, 36 contain OK
eval-20261129_043311/*.judge.txt                      ->  3 files,  3 contain OK
*.run.errlog with size > 0                            -> 0 files
grep -rl inference_count answers                      -> 0
```

## 6. Not established

- 862 tasks still have no answer; this run re-tests the 36, it does not extend coverage.
- Solver-free status is established for the **three** ARM p25519 routes only. The x86 p25519 rows
  cannot be exercised through the gate (`ALGEBRAIC_CLOSE_TRIALS` unused) and one earlier aborted probe
  tells us nothing (`XLVIII.0.3`).
- `arm.bignum_neg_p521` does not exercise the Tekmerion simulator. Whether it should is a new question,
  not a defect in this run.
- No comparative checker claim is made. Axis D remains at `KF.00`.
