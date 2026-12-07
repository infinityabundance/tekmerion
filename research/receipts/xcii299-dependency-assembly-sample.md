# XCII.299 — six-task official-judge sample of the dependency-addressed answer

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `7877582` (checked out; the orchestrator commits)
- **Flag:** `TEKMERION_DEPENDENCY_ASSEMBLY=1` — opt-in only, never a default.
- **Result in one line:** six zero-`bridge.ml`-phrase tasks spanning three ARM
  families and two x86 families/architectures were emitted default and reduced;
  the reduced answers are **0.19 %–7.84 %** of the default bytes, and the
  **official evaluator returns `OK` on all six (6/6)**, each `.judge.txt` exactly
  the two bytes `O K`. `SUMMARY OK,6`.

## 1. Why

XCII.297 validated the flag on `arm.bignum_add` alone (answer 376129 B → 29473 B,
in-kernel `===CLOSED===`, official judge `OK`). XCII.295
(`research/axis-a/bridge-dependencies.json`) shows **162 of 166**
selector-accepted answers keep zero `bridge.ml` phrases. This receipt samples six
of those zero-phrase tasks across families/arches to test whether the reduction
generalises and whether the reduced answers still pass the official judge.

## 2. Tasks sampled (all `kept_phrases == 0`, `refused == null`)

From `research/axis-a/bridge-dependencies.json`:

| # | task | arch | family |
| -: | --- | --- | --- |
| 1 | `arm.bignum_add.BIGNUM_ADD_CORRECT` | arm | add (control) |
| 2 | `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | arm | byte order |
| 3 | `arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | arm | scan |
| 4 | `arm.bignum_eq.BIGNUM_EQ_CORRECT` | arm | compare |
| 5 | `x86.bignum_add.BIGNUM_ADD_CORRECT` | x86 | add (cross-ISA) |
| 6 | `x86.bignum_ctz.BIGNUM_CTZ_CORRECT` | x86 | scan/word |

All six are present in `.bench/problems.json` under
`functional_correctness_arm` / `functional_correctness_x86`. No substitution was
needed; `x86.bignum_ctz` was accepted and zero-phrase as required.

## 3. Emission: default vs reduced

Arch-appropriate binary: `target/debug/emit` for `arm.*`, `target/debug/emit_x86`
for `x86.*`.

```
$ target/debug/emit --task <task> --mode answer --out /tmp/xcii299/default_<i>.answer
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 <emit> --task <task> --mode answer --out /tmp/xcii299/reduced_<i>.answer
```

All twelve emissions returned rc=0 (each printed `wrote … bytes=…`).

| # | task | default B | default sha256 | reduced B | reduced sha256 | ratio |
| -: | --- | ---: | --- | ---: | --- | ---: |
| 1 | `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` | 7.8359 % |
| 2 | `arm.bignum_bigendian_4` | 347323 | `f47a5bbcc435bed2a72bc55faf9d0f74186e56c046a47db77f0258473a9b4673` | 667 | `ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76` | 0.1920 % |
| 3 | `arm.bignum_bitsize` | 354408 | `9350ab03f39b5c3084953c34bde7cfd79db3c34b17af94812bdbffb1f9991da3` | 7752 | `749770f5ff4ca1bd399d3eb7080ca6329d1c1c25a1af0b4a64336c8a80743183` | 2.1873 % |
| 4 | `arm.bignum_eq` | 355863 | `98734388dfacce53c4f2878d4c149edf10cb007a9cf0c1a899aa30b35803fb29` | 9207 | `5eac60361314f4be57c3e1c82e7279a6b74f9259a578dbc4d0d22ad1b36c2f94` | 2.5872 % |
| 5 | `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` | 6.8927 % |
| 6 | `x86.bignum_ctz` | 352371 | `72b16723d96ef1dab6de60082afd212165d1dea0e6bf16ad8641e6967884d96e` | 5715 | `7d419f7ecf36d7d16cb6ab92acb1eb9954649370535e5af60f1067794af404f3` | 1.6219 % |

The ARM-add default (`fec6d538…`, 376129 B) and x86-add default
(`04a6a56e…`, 372319 B) match the published goldens in XCII.297 §7 exactly,
confirming default emission is unchanged by the flag.

## 4. Judge working directory

One problem per subdir, each `answer.txt` = the **reduced** answer for that task
(`/tmp/xcii299-judge/<task>/answer.txt`). The six `answer.txt` sizes equal the
reduced sizes above (29473, 667, 7752, 9207, 25663, 5715 B). `combine-answer-and-setup.py`
reads the task id from the subdirectory name; the frozen manifests are not
modified.

The mixed ARM/x86 working directory was handled in **one** evaluator run: the
script groups submitted problems by category and emits one template per
`ml_files_<arch>_<op>.ml` unit, so no split was necessary.

## 5. Official evaluator

Pre-run `free -g`:

```
               total        used        free      shared  buff/cache   available
Mem:             125          52          47           0          26          73
Swap:            125          63          61
```

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii299-judge 1)
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_add.BIGNUM_ADD_CORRECT: syntactic check PASSED
arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: syntactic check PASSED
arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT: syntactic check PASSED
arm.bignum_eq.BIGNUM_EQ_CORRECT: syntactic check PASSED
x86.bignum_add.BIGNUM_ADD_CORRECT: syntactic check PASSED
x86.bignum_ctz.BIGNUM_CTZ_CORRECT: syntactic check PASSED
eval-20261207_094736
cap.sh: group=3294633 rc=0 sampled_group_peak_rss_kb=268620 max_process_vmhwm_kb=183052

$ (cd .bench && ../tools/cap.sh --timeout 1800 12G -- bash run-answers.sh eval-20261207_094736 1)
…/eval-20261207_094736/ml_files_arm_bignum_add.ml: Compiling
…/eval-20261207_094736/ml_files_arm_bignum_add.ml: Running
…/eval-20261207_094736/ml_files_arm_bignum_bitsize.ml: Compiling
…/eval-20261207_094736/ml_files_arm_bignum_bitsize.ml: Running
…/eval-20261207_094736/ml_files_x86_bignum_add.ml: Compiling
…/eval-20261207_094736/ml_files_x86_bignum_add.ml: Running
…/eval-20261207_094736/ml_files_x86_bignum_ctz.ml: Compiling
…/eval-20261207_094736/ml_files_x86_bignum_ctz.ml: Running
…/eval-20261207_094736/ml_files_arm_bignum_bigendian_4.ml: Compiling
…/eval-20261207_094736/ml_files_arm_bignum_bigendian_4.ml: Running
…/eval-20261207_094736/ml_files_arm_bignum_eq.ml: Compiling
…/eval-20261207_094736/ml_files_arm_bignum_eq.ml: Running
cap.sh: group=3295168 rc=0 sampled_group_peak_rss_kb=880936 max_process_vmhwm_kb=839860

$ (cd .bench && python3 collect-verdicts.py eval-20261207_094736 /tmp/xcii299-verdicts.csv)
```

**Stamp:** `eval-20261207_094736` (single run; both architectures).

Per-task `PROFILE` lines from the judge output logs:

```
PROFILE arm.bignum_add.BIGNUM_ADD_CORRECT 2.163 OK
PROFILE arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT 0.006 OK
PROFILE arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT 0.178 OK
PROFILE arm.bignum_eq.BIGNUM_EQ_CORRECT 0.312 OK
PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.092 OK
PROFILE x86.bignum_ctz.BIGNUM_CTZ_CORRECT 1.230 OK
```

## 6. Judge results (verbatim)

Each `.bench/eval-20261207_094736/<task>.judge.txt` was checked with `od -c`:
every file is exactly two bytes, `O K` (no trailing newline).

```
--- eval-20261207_094736/arm.bignum_add.BIGNUM_ADD_CORRECT.judge.txt ---
0000000   O   K
0000002
--- eval-20261207_094736/arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT.judge.txt ---
0000000   O   K
0000002
--- eval-20261207_094736/arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT.judge.txt ---
0000000   O   K
0000002
--- eval-20261207_094736/arm.bignum_eq.BIGNUM_EQ_CORRECT.judge.txt ---
0000000   O   K
0000002
--- eval-20261207_094736/x86.bignum_add.BIGNUM_ADD_CORRECT.judge.txt ---
0000000   O   K
0000002
--- eval-20261207_094736/x86.bignum_ctz.BIGNUM_CTZ_CORRECT.judge.txt ---
0000000   O   K
0000002
```

CSV (`/tmp/xcii299-verdicts.csv`):

```
Problem,Verdict
arm.bignum_add.BIGNUM_ADD_CORRECT,OK
arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT,OK
arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT,OK
arm.bignum_eq.BIGNUM_EQ_CORRECT,OK
x86.bignum_add.BIGNUM_ADD_CORRECT,OK
x86.bignum_ctz.BIGNUM_CTZ_CORRECT,OK
--,
SUMMARY,
OK,6
```

`SUMMARY OK,6` → **6/6 pass**, zero failures.

## 7. Cap / memory lines

```
combine: cap.sh: group=3294633 rc=0 sampled_group_peak_rss_kb=268620 max_process_vmhwm_kb=183052
run:     cap.sh: group=3295168 rc=0 sampled_group_peak_rss_kb=880936 max_process_vmhwm_kb=839860
```

No cap fired. Peak group RSS under the 1800 s judge run was ~881 MB, far below the
12 G cap; available memory before the run was 73 G (> 3 × 12 G).

## 8. Scope — what this is and is not

- **A six-task sample, not a sweep.** Six of the 162 zero-phrase tasks were judged.
  This receipt does **not** claim the reduced answer passes for the remaining 156
  tasks, nor that it generalises across all families; it shows the mechanism held
  on these six across add / byte-order / scan / compare and across ARM/x86.
- **Default emission unchanged.** Default goldens are byte-identical to the
  published identities (ARM add `fec6d538…`, x86 add `04a6a56e…`, and four more
  default hashes above). The flag remains opt-in; the default branch of
  `assemble_judged_answer` is untouched.
- **Coverage unchanged: 254/898.** No frozen manifest, `research/axis-a/coverage.csv`,
  default answer, golden, ledger or sealed artefact was modified. These tasks were
  already accepted by the selector; the evaluator's per-task acceptance is unchanged
  (`syntactic check PASSED` for all six). The tree was clean
  (`git status --short` empty) after the runs.
- **What the judge shows.** Six official evaluator rows return `OK` on the reduced
  answers, so the reduced artefact is accepted by the same checker that accepts the
  default. It does not by itself prove the in-kernel close (XCII.297 showed that for
  `arm.bignum_add`); the evaluator's `OK` is its own verdict.

## 9. Reproduce

```
$ tools/cap.sh 12G -- cargo build --offline
$ target/debug/emit      --task arm.bignum_add.BIGNUM_ADD_CORRECT          --mode answer --out /tmp/xcii299/default_1.answer
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/debug/emit      --task arm.bignum_add.BIGNUM_ADD_CORRECT          --mode answer --out /tmp/xcii299/reduced_1.answer
# … likewise for tasks 2–4 (emit) and 5–6 (emit_x86) …
$ mkdir -p /tmp/xcii299-judge/<task> && cp /tmp/xcii299/reduced_<i>.answer /tmp/xcii299-judge/<task>/answer.txt
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii299-judge 1)
$ (cd .bench && ../tools/cap.sh --timeout 1800 12G -- bash run-answers.sh eval-20261207_094736 1)
$ (cd .bench && python3 collect-verdicts.py eval-20261207_094736 /tmp/xcii299-verdicts.csv)
$ od -c .bench/eval-20261207_094736/arm.bignum_add.BIGNUM_ADD_CORRECT.judge.txt   # O K
```
