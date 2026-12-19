# XCII.747 — T11.117.8 theorem/specification mutation harness and evidence

- **Task:** T11.117.8 (P0) Mutation-test the theorem/specification, not just the generator.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`; **branch:** `staging`.
- **Implementation/evidence commit:** `527bdca04547124d3d02cc78dbac4aa11d923d8c`
  (`527bdca0`), "T11.117.8: add theorem/spec mutation harness, tests and evidence".
- **State at write time (`tools/receipt_state.sh`):**

```text
base=527bdca04547124d3d02cc78dbac4aa11d923d8c branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

For the checked private dev-corpus row
`arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`, the standalone
`tools/mutation_harness.py` generated **100 deterministic instruction mutants**
(42 drop, 42 flip, 16 dependent swap; 1 dead instruction excluded), of which
**91/100 were killed** by bounded concrete counterexample search
(`proves_correct=false`; baseline correct routine `no_counterexample_found` over
260 cases) and the **9 survivors are kept as defect-ledger entries** with
precise equivalence reasons; a bounded **5-mutant kernel/adjudicator subset was
refused 5/5** (`sealed_capture_rc=5`, `TacticException`, adjudicator `rc=1`);
a **weakened-conclusion** statement and a **loosened-precondition** statement
were refused **2/2** by the digest/binding checker (`rc=4`) and by
`target/debug/adjudicate` (`ConclusionMismatch`, `rc=1`); 12 new tests pass;
no `src/**` or frozen-manifest change from this task; proof exposure log remains
**0** lines; no coverage/reserve/soundness claim is made.

## 2. Files (implementation commit `527bdca0`)

| path | role | sha256 |
|---|---|---|
| `tools/mutation_harness.py` | standalone deterministic instruction/spec mutation harness, concrete cmul task, kernel capture wrapper, statement refusal checks | `e674fa255766624cd5df8a5257585ae98a8c691c9c85149e5e9f41d1f453d3ce` |
| `tools/concrete_counterexample.py` | optional initial-flags support in `execute`/`InputCase` (backwards compatible) so entry-flag-dependent mutants are observable | `4aed38cac18e0e26884b98426c520943a70abeef225ff251569480e3c2cb2695` |
| `tests/test_mutation_harness.py` | 12 tests: generation determinism, drop/flip/swap rendering, fast kills/never proves, score/survivor ledger, statement generation/refusal, binding/adjudicator refusal, malformed inputs, forbidden proof paths, capture classification/no false acceptance, initial flags | `f88aeeb08e0f5972033f2bfe4aa470bb7aa0d0f5ce194c2f5d82226dd16b3495` |
| `research/experiments/xcii747/mutants.json` | exact definitions of all 100 mutants, excluded dead instruction, row metadata | `9de2246b147bc90b20f0395a785c031235a736a2f3b10d0ec11786bf85a9b018` |
| `research/experiments/xcii747/fast-results.json` | per-mutant concrete search result, counterexamples, coverage, timings, survivor ledger | `baad4502a4ba68a6a557e0a9c5592fef1a56ed6dbb1ce3fbf527c79c12094865` |
| `research/experiments/xcii747/statements.json` | statement mutant definitions and binding/adjudicator refusal results | `42994c76b09e5542117711df5c06caf37efede2eb64a3bd213a682eb1f6bb510` |
| `research/experiments/xcii747/kernel/*.json` | bounded kernel/adjudicator capture records for M013, M043, M050, M052, M059 | `a6ca62eb…` (M013), `90fc2031…` (M043), `2504d520…` (M050), `5dbe6a79…` (M052), `d738f40e…` (M059) |
| `research/experiments/xcii747/statement-derived.json`, `statements/*.txt`, `README.md` | derived statement conclusion digests/goals from actual logs, mutant query texts, evidence summary | see committed files |

No `src/**`, `research/sealed/frozen.json` or `research/sealed/sealed-clean`
file changed in `527bdca0`:

```text
$ git --no-pager diff --name-only 527bdca0^ 527bdca0 -- src research/sealed/frozen.json research/sealed/sealed-clean | wc -l
0
```

## 3. Tested row and inputs

- Row: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` (private dev-corpus
  committed source `research/dev-corpus/cmul/bignum_cmul_dev_n6.S`, object
  `research/dev-corpus/cmul/bignum_cmul_dev_n6.o` sha256
  `0cfb7f91a2bda3da5e1a59d1a4a956104ca2c4ad01e3e166d0773fe7151f98bc`, statement
  `research/dev-corpus/cmul/query_cmul_dev_n6.txt` sha256
  `d46ed343f8384fa9d78b3ae11f1b3b1e60a3a3170f066253743a06c3e81e2b11`, sealed
  manifest `research/dev-corpus/cmul/sealed-manifest.json`). The row was
  kernel-checked in XCII.716.
- Existing generated answer: `.bench/t111142/emit_arm_n6.answer` sha256
  `ebffdb9fb1897702a87835eb0986602e2948edb8be50036528b64f5eccf78009`
  (from the XCII.716 receipt; not a human proof file). No proof file was read.

## 4. Mutation operators and exact definitions

`tools/mutation_harness.py` parses the committed `.S` source into its 44
instructions and applies deterministic operators (all 100 exact definitions are
in `research/experiments/xcii747/mutants.json`):

- **drop** (42): delete one live instruction.
- **flip** (42): class-specific semantic flip — rotate a `ldr`/`str` limb
  offset by +8 (mod 6 limbs, format `[xN]`/`[xN, #0x..]`), swap `mul`↔`umulh`,
  turn `adds` into `subs`, turn `adc` into `add` (drop carry-in), or corrupt a
  `mov` source (`xzr`→`x1`, register source→`x21`).
- **swap** (16): swap two adjacent instructions only when they conflict
  (read-after-write, write-after-read, write-after-write, flags or
  store-memory conflict), so independent commuting loads are not mislabelled as
  semantic mutants.

Liveness excludes one dead instruction from mutation, recorded in
`mutants.json`: index 41 `mov x20, x22` (writing `x20` after the last use; not
observable). Exact operator counts from `mutants.json`: `drop=42, flip=42,
swap=16`; categories include 6 each of drop/flip for `ldr`, `mov`, `mul`,
`umulh`, `adds`, `adc`, `str`, plus dependent swaps `adds+adc=6`,
`adc+mov=5`, `str+mul=5`.

## 5. Fast concrete counterexample evidence

Concrete task validates the row's precondition `a < 2^320` (6-limb `a`, top
limb zero), checks four alias modes (`disjoint`, `exact_x`, `forward_x`,
`backward_x`), initializes unspecified registers to nonzero deterministic
values and exercises entry carry `C=0`/`C=1`. It compares `z[0..5]` against
`(val c * a) MOD (2^384 - 1)`. The baseline correct routine is bounded and
coverage-limited, never a proof:

```text
$ python3 tools/mutation_harness.py fast --out research/experiments/xcii747/fast-results.json
mutation_harness: fast killed=91/100 survivors=9
```

Actual values from `research/experiments/xcii747/fast-results.json`:

- `mutant_count=100`, `killed_fast=91`, `survived_fast=9`,
  `fast_mutation_score="91/100"`.
- Baseline: `status="no_counterexample_found"`, `proves_correct=false`,
  `bounded=true`, `coverage_limited=true`, `cases_run=260`, `cases_planned=260`,
  `total_ms=9.5128`, coverage by kind `boundary=96, carry=36, random=128`,
  non-disjoint alias cases `195`.
- Each killed mutant has an actual concrete counterexample (minimised by the
  bounded greedy pass, `global_minimum_claimed=false`); each result marks
  `proves_correct=false`.

### Survivor defect ledger (9 entries; all recorded, not dropped)

All 9 survivors have explicit `defect`/`equivalence_reason` text in
`fast-results.json`:

| survivor | operator | exact definition | reason recorded |
|---|---|---|---|
| `M011` | drop | drop instruction 10 `adc x22, x22, xzr` | first limb: `x20=0` from `mov x20,xzr` and `adds` of low product + 0 cannot carry; `adc` adds 0 |
| `M039` | drop | drop instruction 38 `umulh x22, x8, x1` | top limb: `a[5]=0` under guard, final `x22/x20` writes are not stored |
| `M041` | drop | drop instruction 40 `adc x22, x22, xzr` | top limb: `a[5]=0` under guard and final carry register dead |
| `M053` | flip | instruction 10 `adc x22, x22, xzr` → `add x22, x22, xzr` | first-limb carry-in is 0 as above |
| `M080` | flip | instruction 37 `mul x21, x8, x1` → `umulh x21, x8, x1` | top limb input `x8=a[5]=0`; both low and high are 0 |
| `M081` | flip | instruction 38 `umulh x22, x8, x1` → `mul x22, x8, x1` | top limb input `x8=a[5]=0`; both are 0 and final `x22` dead |
| `M083` | flip | instruction 40 `adc x22, x22, xzr` → `add x22, x22, xzr` | top limb carry-in is 0 and final `x22` dead |
| `M086` | swap | swap instructions 10,11 `adc x22, x22, xzr ; mov x20, x22` | first-limb `adc` adds carry 0, so order is unobservable |
| `M100` | swap | swap instructions 39,40 `adds x21, x21, x20 ; adc x22, x22, xzr` | top limb `x8=0`, only `x21=x20` is stored; `x22` is dead |

These are recorded as defect-ledger entries with precise reasons (equivalent
under this row's stated precondition/dead final carry), not silently excluded.

## 6. Bounded kernel/adjudicator refusals (sequential, capped)

The bounded representative subset spans drop, flip and mutation classes: drop
store `M013`, flip load `M043`, flip mul `M050`, flip adds `M052`, flip adc
`M059`. Each mutant was assembled from the mutated `.S` (`clang
--target=aarch64-linux-gnu -c`), bound in a temporary manifest carrying the
mutant object digest and the unchanged committed statement digest, and run
through the same `tools/sealed_capture.sh` -> HOL kernel ->
`target/debug/adjudicate` path with the existing generated answer, one at a
time. No proof file is reachable; the capture manifest records
`upstream_proof=... reachable=no read=no`.

Actual results (all five):

| mutant | exact mutation | object sha256 | kernel/adjudicator result |
|---|---|---|---|
| `M043` | `ldr x3, [x2]` → `ldr x3, [x2, #0x8]` | `7afc550987a6ce78b3a17261db2306889b0a51947583c8023643cdb07e43feee` | `sealed_capture_rc=5`, `TacticException`, adjudicator `rc=1` |
| `M050` | `mul x21, x3, x1` → `umulh x21, x3, x1` | `7f150b341e8642664644073d1124b4869774ede981aa3f156e80a5eb79314dbd` | `sealed_capture_rc=5`, `TacticException`, adjudicator `rc=1` |
| `M059` | `adc x22, x22, xzr` → `add x22, x22, xzr` (idx 16) | `bbf5fdff3aa766c6ab466afa077f5c140b90f3605283dcf0d55b922c21b029f9` | `sealed_capture_rc=5`, `TacticException`, adjudicator `rc=1` |
| `M013` | drop `str x21, [x0]` (idx 12) | `cbfd824795a51e347ba23a73c0b77aadead056ee122fee9f5d95431b4d5d65f3` | `sealed_capture_rc=5`, `TacticException`, adjudicator `rc=1` |
| `M052` | `adds x21, x21, x20` → `subs x21, x21, x20` | `e309f9f3d99720bf1562435597af00a3fa3ad17b4a1677955da481aab2094759` | `sealed_capture_rc=5`, `TacticException`, adjudicator `rc=1` |

Representative actual stderr tails from `research/experiments/xcii747/kernel/`:

```text
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2560190 rc=5 sampled_group_peak_rss_kb=39896 max_process_vmhwm_kb=6260 elapsed_s=39.765
```

```text
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2848787 rc=5 sampled_group_peak_rss_kb=39824 max_process_vmhwm_kb=6200 elapsed_s=39.401
```

All five records show `checked_line=false`, `refused_line=true`,
`adjudicator_rejected=true`, `status="killed_kernel_or_adjudicator"`, and the
kernel-subset mutation score is **5/5 killed by kernel/adjudicator**. The
remaining 95 mutants are labelled fast-counterexample-only in the evidence;
none is claimed to have a kernel check.

### Cap and resource record

`M043` and `M050` ran under the default `16G` cap with host preflight
`available_gb=50` (above `required_available_kb=50331648`). At the resumed
work the host `free -g` reported:

```text
               total        used        free      shared  buff/cache   available
Mem:             125         111           8           0           6          13
Swap:            125         125           0
/dev/nvme1n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
```

Available memory was then below the 48 GiB required by a 16G cap, so the
remaining three mutants (`M059`, `M013`, `M052`) used a justified smaller
**3G** cap (`required_available_kb=9437184`, preflight
`available_gb=13|14`, `verdict=allow`). Observed group peaks were ~30–40 MB
in the kernel runs and ~193 MB in the compile/load stage, far below 3G. One
heavy process ran at a time; no cap or timeout fired. Windows where available
was 13-14G could not run 16G under the repository 3× rule.

## 7. Specification statement mutants and refusal

`generate_statement_mutants` changes the committed query text only:

- `S1` (`weaken_conclusion`): exact output equality
  `bignum_from_memory (z,6) s = (val c * a) MOD p_cmul_dev_n6` → weaker implied
  bound `bignum_from_memory (z,6) s < 2 EXP 384`.
- `S2` (`loosen_precondition`): `a < 2 EXP 320` → `a < 2 EXP 384` (assumes less
  about the input, so the contract is weaker).

Actual derived conclusion digests were produced by the sealed parser (no proof
candidate; `--derive-expected`), recorded in
`research/experiments/xcii747/statement-derived.json`:

```text
S1 ===EXPECTED=== c9812e2b943cb7c816956b36f8a3dfb70011847f4d02c3a583a445a38dd6036d
S2 ===EXPECTED=== 9b525aa89b25d54ae885e57bf62652ec61a73c3ef920c59a22cf1fef7c7d8b10
```

Both differ from the original checked conclusion digest
`373134efc8dd56db9df57838ab6995c696ab62301ae0192394c128a75320ed48`.
Refusals from `research/experiments/xcii747/statements.json` (actual runs):

```text
$ python3 tools/mutation_harness.py statements --out-dir research/experiments/xcii747/statements \
  --binding-script tools/sealed_capture_binding.sh --adjudicator target/debug/adjudicate \
  --transcript .bench/t111142/final_arm_n6/verdict.transcript \
  --answer .bench/t111142/emit_arm_n6.answer \
  --object-sha256 0cfb7f91a2bda3da5e1a59d1a4a956104ca2c4ad01e3e166d0773fe7151f98bc \
  --mutated-digests research/experiments/xcii747/mutated-digests.json \
  --original-conclusion-sha256 373134efc8dd56db9df57838ab6995c696ab62301ae0192394c128a75320ed48 \
  --out research/experiments/xcii747/statements.json
mutation_harness: statement refused=2/2
```

- Binding checker `tools/sealed_capture_binding.sh lookup` refused both with
  `rc=4` and `query sha256 ... does not match the sealed query d46ed343...`.
- `target/debug/adjudicate` refused both with `rc=1`:
  `Rejection: ConclusionMismatch { expected: "c9812e...", found: "373134..." }`
  and `Rejection: ConclusionMismatch { expected: "9b525a...", found: "373134..." }`.
- Statement refusal score: **2/2**.

## 8. Tests and checks

Targeted tests (20 passed: 12 new mutation tests + 8 existing concrete tests):

```text
$ python3 -m unittest tests.test_mutation_harness tests.test_concrete_counterexample -v
...
Ran 20 tests in 0.477s

OK
```

The derived-report tests also pass after refresh: `python3 -m unittest
tests.test_lifecycle_perf_receipt tests.test_performance_ambitions_report -q`
was run as part of the full discovery (no derived-report failures after the
refresh).

The 12 new tests cover deterministic generation (identical IDs/definitions on
two runs, 100 unique mutants), drop/flip/swap source rendering, representative
fast kills and `proves_correct=false`, mutation score and survivor ledger,
statement generation determinism, binding checker refusal, adjudicator
`ConclusionMismatch` refusal, malformed manifests/source/inputs/precondition
violation/flags, no-false-acceptance classification (cap refusal/pre-kernel
refusal/ambiguous/checked-verdict defect), forbidden proof-path refusal before
read, and initial-flags observability.

Full discovery after derived-report refresh:

```text
$ python3 -m unittest discover -s tests -q
Ran 487 tests in 74.380s

FAILED (failures=1, skipped=1)
```

The single failure is the known timing-sensitive
`test_bounded_parallel.BoundedParallelTests.test_sparse_multi_block_parallel_and_stagger_determinism`
(`pool.max_active` observed 1 instead of >=2); its isolated rerun passed:

```text
$ python3 -m unittest tests.test_bounded_parallel.BoundedParallelTests.test_sparse_multi_block_parallel_and_stagger_determinism -v
Ran 1 test in 4.273s

OK
```

Earlier full discovery before the derived refresh reported four expected
derived-report drift failures (`lifecycle_perf_receipt`,
`performance_ambitions_report`) because the new evidence/receipt changed
committed inputs; `research_dashboard.py`, `marginal_cost.py`,
`lifecycle_perf_receipt.py` and `performance_ambitions_report.py` were then
regenerated and checked.

Derived checks:

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
```

## 9. Proof access, claims and limits

```text
$ python3 tools/proof_access.py status
"content_read": false,
"locked": true
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

- No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
  `.bench/toplevel-thms/*.ml` was opened or read; the harness refuses those
  paths before any read and tests assert the refusal. The proof consultation
  log has 0 lines.
- No `src/**` change, no sealed manifest refreeze/identity change, no coverage
  or reserve ledger change, no admission or soundness claim is made.
- Fast concrete search is a bounded development oracle, never a proof
  (`proves_correct=false`, `bounded=true`, `coverage_limited=true`); the
  mutation score is `91/100` with 9 recorded equivalent-run survivor entries.
- Only one private dev-corpus row was tested; the kernel/adjudicator subset is
  bounded to 5 representative mutants, and the other 95 mutants are
  fast-counterexample-only.
- The generated answer was the existing XCII.716 artifact under git-ignored
  `.bench`; it was not re-emitted or re-proved as part of this task.
