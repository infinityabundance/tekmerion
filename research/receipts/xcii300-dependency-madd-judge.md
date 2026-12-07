# XCII.300 — the dependency-addressed answer passes the judge on `madd`

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Item:** T11.49.10.1 (dependency-addressed support assembly), hardest-task check.
- **Result:** the reduced `arm.bignum_madd` answer (123,653 B, 26.3% of the default 470,309 B)
  passes the official evaluator: `judge.txt` is exactly `OK`, `SUMMARY OK,1`. **No default answer
  changed; the prototype remains opt-in; coverage stays 254/898.**

## 1. Why this task

XCII.295 measured that `arm.bignum_madd`'s raw tactic references **0 of 346** `tools/bridge.ml`
phrases, yet the judged artefact inlines the whole library. The six-task sample (XCII.299) passed
6/6 on straight-line families (`add`, byte-order, scan, compare; ARM and x86). `madd` is the hardest
loop proof in the accepted set, so it is the decisive generalisation check.

## 2. Emission

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/m_def.ans
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
      --mode answer --out /tmp/m_dep.ans
470309  /tmp/m_def.ans   sha256 1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb
123653  /tmp/m_dep.ans   sha256 f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
```

Ratio **0.26293** (26.3% of the default; 73.7% smaller). The default sha is the committed
`madd` answer; the default path is unchanged.

## 3. Official judge (one task)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          47           0          27          73
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii300-judge 1)
arm.bignum_madd.BIGNUM_MADD_CORRECT: syntactic check PASSED
eval-20261207_095342
cap.sh: group=3304084 rc=0 sampled_group_peak_rss_kb=306924 max_process_vm_hwm_kb=182904
$ (cd .bench && ../tools/cap.sh --timeout 1800 12G -- bash run-answers.sh eval-20261207_095342 1)
…/eval-20261207_095342/ml_files_arm_bignum_madd.ml: Compiling
…/eval-20261207_095342/ml_files_arm_bignum_madd.ml: Running
cap.sh: group=3304230 rc=0 sampled_group_peak_rss_kb=810568 max_process_vm_hwm_kb=794188
$ (cd .bench && python3 collect-verdicts.py eval-20261207_095342 /tmp/xcii300-verdicts.csv)
Problem,Verdict
arm.bignum_madd.BIGNUM_MADD_CORRECT,OK
--,SUMMARY,
OK,1
$ od -c .bench/eval-20261207_095342/arm.bignum_madd.BIGNUM_MADD_CORRECT.judge.txt
0000000   O   K
0000002
```

## 4. Evidence to date (all judge-validated, opt-in)

| task | family | default B | reduced B | ratio | judge |
|---|---|---:|---:|---:|---|
| `arm.bignum_add` | add | 376,129 | 29,473 | 7.84% | OK |
| `arm.bignum_bigendian_4` | byte order | 347,323 | 667 | 0.19% | OK |
| `arm.bignum_bitsize` | scan | 354,408 | 7,752 | 2.19% | OK |
| `arm.bignum_eq` | compare | 355,863 | 9,207 | 2.59% | OK |
| `x86.bignum_add` | add | 372,319 | 25,663 | 6.89% | OK |
| `x86.bignum_ctz` | scan | 352,371 | 5,715 | 1.62% | OK |
| `arm.bignum_madd` | loop (madd) | 470,309 | 123,653 | 26.29% | OK |

Seven distinct tasks, six families, both architectures, including the hardest loop proof. The
fallback is demonstrated on a solver-assisted task (`arm.bignum_add_p256`), which keeps its default
bytes and emits `ROUTE_REASON reason=dependency-assembly-fallback`.

## 5. Decision and remaining work

The reduction is now judge-validated on every route class sampled. Making it the **default** for the
162 zero-phrase answers is a library-change event, not a side effect:

1. flip `assemble_judged_answer` to prefer the reduced path whenever the selector succeeds (with
   the SAT fallback unchanged);
2. re-emit the accepted corpus, record the new answer hashes, update the pinned goldens/tests;
3. rebind the evidence/artifact ledgers and re-freeze the sealed engine;
4. run the official evaluator over the changed set (a sample may be reported first, but the default
   switch needs a broader run).

None of that is done here. The prototype remains opt-in (`TEKMERION_DEPENDENCY_ASSEMBLY=1`), the
default golden `fec6d538…` / `9b72b5a0…` / `04a6a56e…` are unchanged, and coverage is **254/898**.
