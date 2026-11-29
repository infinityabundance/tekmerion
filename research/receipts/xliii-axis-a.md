# XLIII — Axis A: the first official s2n-bignum-bench result

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `503f558`
- **Benchmark:** `kings-crown/s2n-bignum-bench` at HEAD `e1c88a2`; corpus v1.1 (2,622 tasks;
  **898 functional-correctness**: 463 ARM + 435 x86), pins HOL Light `d30e823`, TacticTrace
  `7ea3808`, s2n-bignum `5e0fc782`.
- **Result:** **36 / 898 functional-correctness tasks = 4.009 % Pass@1**, all 36 `OK`; **18/463 ARM
  (3.888 %)** and **18/435 x86 (4.138 %)**. The remaining **862** FC tasks have no Tekmerion answer
  and are reported as **unsupported**, not omitted.
- **Comparison:** the published original baselines solve **0 / 864** FC tasks; the v1.1 snapshot
  records the first **five** FC successes (Grok 4.6, all smallest tasks). This run is above both, with
  the scope caveats below.

## 1. What was run

```
bash setup.sh --reuse --skip-hol arm 8
cd s2n-bignum/x86 && make -j8 && make winobj -j8
python3 collect-problems.py toplevel-thms/ problems.json ml_files
TEKMERION_SIM_BACKEND=upstream target/release/emit ... --mode answer
target/release/emit_x86 ... --mode answer
python3 combine-answer-and-setup.py <answers> 1        # 36/36 syntax PASSED
PATH=<lean-toolchain-bin>:$PATH bash run-answers.sh eval-20261128_235602 6
python3 collect-verdicts.py eval-20261128_235602 verdicts-final.csv
```

Corpus counts recorded: **463 ARM + 435 x86 = 898 FC**, total 2,622, dropped 2,230 — the expected
split.

Verdicts: 36 rows, all `OK`; no `FAIL`, `CHEATING`, `ERROR` or `TIMEOUT`; all 36 `*.run.errlog` files
empty.

## 2. Caveats that must travel with the number

1. **The 36 are the emitter's supported surface, not a held-out result.** They are exactly
   `bignum_{add,sub,neg}_{p25519,p256,p256k1,p384,p521,sm2}` on both architectures. Axis A measures
   coverage of the compiler's current surface; it is not a generalisation claim.
2. **The official run used `TEKMERION_SIM_BACKEND=upstream`.** The default Tekmerion simulation tactic
   calls `inference_count`, which does not exist in the benchmark's HOL Light `d30e823`; the official
   `ocamlc -i` gate rejects it (`Unbound value inference_count`). The upstream backend loads and passes.
   The **bridge** (including the arithmetic certificates) is still Tekmerion's; the state-engine
   advantage is not exercised in this run. A benchmark-loadable default backend is a required
   engineering fix.
3. **The answers are not solver-free at run time.** The first pass was 36/36 `FAIL` with
   `CSAT: cadical did not report UNSAT, exit 127`; exporting the benchmark's own `cadical` gave the
   final result. So at least part of the surface uses the certified-SAT route, not the arithmetic
   close. The benchmark's stated rule is no `CHEAT_TAC`/`new_axiom`, and the axiom check passed; the
   `cadical` dependency must be stated in any submission.
4. **Corpus reuse is documented, not hidden.** A fully fresh `build_proofs` runs at ~2 files/min
   (~5 h per architecture). The run stopped after 10 fresh ARM proofs and used the corpus generated at
   the identical pins. Equivalence: for all 10 fresh proofs both JSON forms are byte-identical after
   path normalisation; the `.ml` differs only in the recorded `tmp.<random>.ml` name.
5. **No p384/p521 crash on this route.** Both returned `OK` on both architectures (ARM p521 4.80–14.45 s;
   x86 p521 6.59–14.91 s). The XXXV.6 core dump / stack overflow did not reproduce here; it is specific
   to an internal fallback path, not these emitted answers.

## 3. Environment deviations (receipted)

- `aarch64-linux-gnu-as` was absent; a local shim using `clang --target=aarch64-linux-gnu` /
  `llvm-objdump` assembled all ARM objects. `setup.sh` is not executable in the clone; run as
  `bash setup.sh`.
- `cadical` was absent from `PATH`; CaDiCaL 2.1.2 in the Lean toolchain directory supplied it.
- `combine-answer-and-setup.py ... 1` is required on Python 3.14 (documented forkserver issue).

## 4. Coverage

`.bench/xliii-axisA/logs/coverage-fc.csv` has all **898** FC rows: 36 `ok`, 862 `unsupported`
(`no answer emitted`). This is the external baseline against which every later Axis A improvement is
measured: 27 (3.0 %) → 50 (5.6 %) → 100 (11.1 %) → 250 (27.8 %) → 500 (55.7 %) → 898 (100 %).

## 5. Integrity

- `git status --short` in the Tekmerion repo: **empty**.
- `.bench/hol-light-stamp2`, `.bench/s2n-bignum` and `TacticTrace` remain byte-identical at their pins
  (HEAD, status, tracked-tree digest and diff digest unchanged).
- All artefacts under `.bench/xliii-axisA/` (git-ignored): `REPORT.md`, `logs/verdicts-final.csv`,
  `logs/profiles-final.txt`, `logs/coverage-fc.csv`, `logs/answer-sha256.txt`, and the evaluator's
  `eval-20261128_235602/` judge files.

## 6. Claim, exactly scoped

> Axis A (automated proof synthesis on s2n-bignum-bench, v1.1 corpus at scaffold `e1c88a2`), Pass@1,
> official evaluator: Tekmerion solves **36/898 functional-correctness tasks (4.009 %)**, all `OK`
> (18/463 ARM, 18/435 x86), with 862 tasks unsupported. This is the compiler's **in-sample supported
> surface**, not a held-out evaluation; the run used the upstream simulation backend and the
> benchmark's `cadical` for part of the surface.

Not claimed: generality, held-out performance, solver-free answers on this surface, or a comparison
against other systems beyond the published baselines (0/864 original; 5 FC on v1.1).

## 7. One-line verdict

```
AXIS A BASELINE: 36/898 FC = 4.009% Pass@1 (18/463 ARM, 18/435 x86), all OK, 862 unsupported. Official evaluator, scaffold e1c88a2, v1.1 corpus. In-sample supported surface; upstream sim backend (inference_count absent upstream); cadical used for part of the surface. No p384/p521 crash on this route.
```

## 8. Append 2026-11-28 — disclosure and solver split (conditions for submission)

### 8.1 Disclosure: the design consulted the upstream proofs

The benchmark replaces every upstream proof with `CHEAT_TAC`; the emitted answers contain **no human
proof text**. But the **design** of the tactics for these families did consult the upstream proofs:
`SUB.1b`'s block was read from Harrison's sub proof, and the witness-compilation work was informed by
the upstream add/neg proofs. “In-sample” means the system was tuned on these tasks; it does not mean
the designers did not read the reference proofs. **Both statements belong in the submission.**

Consequence for `XXXV.7`: the held-out families must be chosen so that **nobody on the project read
their upstream proofs before the freeze was sealed**, and the reading history must be recorded as part
of the seal.

### 8.2 Solver split: 0 of 36 are solver-free

Measured from the combined `.ml` artefacts: all 36 contain `CSAT`/`cadical`, because the official
emission did **not** set `TEKMERION_ALG_CLOSE`; the emitter therefore used the certified-SAT entry
point for every task. The aggregate line must say “36 solved, **0 with no SAT solver**”.

The stronger claim is available: re-emit the six p25519 answers (add/sub/neg × ARM/x86) with
`TEKMERION_ALG_CLOSE` set and a **portable** simulation backend (no `inference_count` references, so
it loads in the benchmark's HOL Light), verify each closes without `CSAT`, and publish the split.
That is `XXXVIII.1`/`XXXVIII.2.2`.
