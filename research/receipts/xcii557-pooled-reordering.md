# XCII.557 — pooled reordering rate and exit-region tag stratification (T11.95.8 + T11.95.9)

Branch `staging`, HEAD `76d27103fee5dc1d1ff78da0146bc08c372f5704`. No branch
switch, no commit, no push. This is an **analysis of recorded manifests and
decoded objects**: no HOL run, no emitter rebuild, no proof cleanup, no sweep
re-execution. Nothing here is a held-out measurement; seed 5332 remains a
development seed.

The analysis pools the three reordering seeds into one rate with a 95% Wilson
interval over unique objects, names the engine identity used for each seed, and
tags each decoded variant by how its reordering touches the decoded exit
region. The tag table is the T11.95.9 deliverable.

---

## 1. Resource record

```
$ date -u
Sat 12 Dec 21:27:03 UTC 2026

$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          27          85           0          12          97
Swap:            125          34          91

$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   48G  97% /mnt/1tb_kingston

$ git rev-parse HEAD
76d27103fee5dc1d1ff78da0146bc08c372f5704

$ git branch --show-current
staging

$ objdump --version | head -1
GNU objdump (GNU Binutils) 2.47
```

97 GB available at the start, well above the 4 GB floor; 48 GB free on the
volume at the end. The work is small-CPU: each build decodes the baseline and
the 150 variant objects, then reconciles 150 manifest rows in Python. No capped
allocation was needed or run.

---

## 2. Inputs

| input | sha256 |
| --- | --- |
| `research/experiments/xcii533/variant-manifest.json` | `c96b5ee969dd0d26fd06e65e4a08fcd9aa48a07387092f81a2fc27681b298a83` |
| `research/experiments/xcii534/variant-manifest.json` | `05f3b08a00818b69eb665d05d24914950b044a7c5afd7504c3531536fdf719e6` |
| `research/experiments/xcii548/variant-manifest.json` | `0434c32e01e4a593ad8bebb5441aa75598f2f429b37de2b72cb8d1975c12a8c0` |
| `.bench/s2n-bignum/x86/generic/bignum_madd.o` (baseline) | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` |
| `research/experiments/xcii557/pool.py` | `17c610ee0a4b847687bfc0fd217ad167c4ae565f0cc998cb386ed74d7010f21e` |
| `research/experiments/xcii557/test_pooled_analysis.py` | `eb26d0e49a7f0772ad66dc3dfde15b3daf79055403dd0065038e6f7fb22d1477` |
| `research/experiments/xcii557/pooled-analysis.json` | `cc765be8db7749491207d44eff0a383a814edb9d8fed5bde9450aacd6951c6ff` |
| `research/experiments/xcii557/pooled-analysis.md` | `ba9c151d20e467e6852ad0f0ccc504ec52401d91e9155fba70622a7216cef918` |

The XCII.533 manifest digest differs from the one recorded in
`research/receipts/xcii543-schedule-residuals.md`
(`2205894fb38fe836590f899933bb4aede88f73b40fadb7738b13f70e1b50e6a7`). The
manifest has been revised since that receipt (later tasks added per-row identity
and re-freeze fields). This analysis reads the **current recorded manifest** and
does not use the XCII.543 snapshot. The 25 failing schedule indices in the
current manifest are exactly the set tabulated in XCII.543
(`0,2,6,9,10,21,22,23,24,25,26,27,28,29,30,31,32,33,37,38,39,42,43,44,45`).

---

## 3. Method

### 3.1 Population

Only rows with `operator == "schedule_reordering"`.

| seed | manifest | rows used | selection |
| ---: | --- | ---: | --- |
| 5332 | XCII.533 | 50 | all rows |
| 5334 | XCII.534 | 50 | all rows |
| 5335 | XCII.548 | 50 | `phase == "pre-drift"` only |

XCII.548 contributes only pre-drift rows because `pre_drift_counts` is the
frozen measurement; the post-drift block is diagnostic and is not aggregated
under the frozen identity. All 50 of XCII.548's `schedule_reordering` rows are
pre-drift, so the frozen population is the full 50.

Pass is `kernel_status == "checked"` (the kernel closed the proof); fail is
`kernel_status == "tactic-failed"`. No row in the population has `not-run`, and
none is dropped.

XCII.533 has **no per-row `phase` field**. Its phase is the per-row
`experiment_id`, and `phases.json` maps that identity to a phase range. The
engine is therefore taken from `experiment_id`, not from a phase label.

### 3.2 Deduplication

Objects are deduplicated across seeds by `object_sha256`. A repeated object is
counted once and carries the engine(s) that checked it. In the recorded data no
digest repeats across seeds, so every one of the 150 rows is its own unique
object. The dedup pass is still executed and reconciled; a future collision is
handled and cannot silently inflate the denominator, and a status conflict
across duplicates is recorded (there are none).

### 3.3 Exit region, decoded from the baseline

The principal (outer) loop's back-edge is the backward conditional branch with
the greatest address (`jb <Lbignum_madd_outerloop>` at `0x83`). The test that
feeds it is the preceding instruction; the exit region is that test through the
final `ret`, inclusive. Verbatim decoded window:

```
  80: cmp    %rdi,%r10
  83: jb     <Lbignum_madd_outerloop>
  85: mov    %r13,%rax
  88: pop    %r15
  8a: pop    %r14
  8c: pop    %r13
  8e: pop    %r12
  90: pop    %rbp
  91: pop    %rbx
  92: ret
```

The boundary is the test's byte address (`0x80`) and is held **fixed** when a
variant is classified. An instruction is in the variant's exit region when it
starts at or after `0x80`. The baseline function ends at `0x92`; all 150
variants end at `0x92`, and every variant is a pure permutation of the 52
baseline instructions. No instruction straddles the boundary in any decoded
variant (`straddling_instructions` is empty for all 150). The exit boundary was
identified, so the stop condition's fallback (report the decoded window instead)
was not needed.

### 3.4 Tags

| tag | rule |
| --- | --- |
| `exit-unchanged` | exit-region sequence identical to baseline |
| `moved-into-exit` | a baseline body instruction now occupies the exit region |
| `moved-out-of-exit` | a baseline exit-region instruction now occupies the body |
| `within-exit` | exit instructions reordered, none crossing |
| `mixed` | more than one of the above |
| `undecodable` | the object could not be decoded; retained, never dropped |

Classification is computed from the decoded instruction sequences, not from row
indices. A variant that fails to decode, does not end in `ret`, changes the
function extent, or is not an instruction permutation of the baseline is tagged
`undecodable` and kept in every denominator. None is undecodable here.

### 3.5 Interval

95% Wilson score interval, `z = 1.959963984540054`, computed over the unique
objects in each pool.

---

## 4. Pooled rate (verbatim from `pooled-analysis.md`)

The all-seed pooled rate **mixes populations and engines**: three seeds, of
which 5332 is a blend of a pre-freeze phase (reconstructed identity, old
emitter) and a frozen phase, 5334 is a deduplicated frozen run, and 5335 is a
single-engine run restricted to pre-drift rows. It also mixes four engine
identities. It is not a single-engine number.

| pool | checked/total | rate [95% CI] |
| --- | ---: | --- |
| all seeds pooled | 68/150 = 0.4533 [0.3758, 0.5332] |
| engine 5332-phase1 (seed 5332) | 16/26 = 0.6154 [0.4253, 0.7757] |
| engine 5332-phase2 (seed 5332) | 9/24 = 0.3750 [0.2116, 0.5729] |
| engine 5334 (seed 5334) | 14/50 = 0.2800 [0.1747, 0.4167] |
| engine 5335 (seed 5335) | 29/50 = 0.5800 [0.4423, 0.7062] |

Per seed (for reconciliation; not the pooled estimate):

| seed | checked/total | rate [95% CI] |
| ---: | ---: | --- |
| 5332 | 25/50 = 0.5000 [0.3664, 0.6336] |
| 5334 | 14/50 = 0.2800 [0.1747, 0.4167] |
| 5335 | 29/50 = 0.5800 [0.4423, 0.7062] |

### Engine provenance per seed

| seed | engine `experiment_id` | phase | rows (indices) |
| ---: | --- | --- | --- |
| 5332 | `554fd911a12cadcb2e4e9aa5ae26d2e6ed0cdec9377d885d0572fe6706841c62` | phase 1 (pre-freeze, old emitter, reconstructed identity) | 26 (0–25) |
| 5332 | `b9b4fb15f7e375bcd13882e7cdb76679bbafdb1d474c7d2153291dadcc3fc20f` | phase 2 (frozen) | 24 (26–49) |
| 5334 | `dfd81ec94d643143af40a91991ac3684413c1cccb9005137a0f124176daf5ee6` | frozen, deduplicated | 50 (0–49) |
| 5335 | `03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1` | frozen, pre-drift | 50 (0–49) |

---

## 5. Tag stratification (verbatim from `pooled-analysis.md`)

### Pooled

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 36 | 71 | 107 | 0.3364 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 32 | 11 | 43 | 0.7442 |
| undecodable | 0 | 0 | 0 | 0.0000 |

### Seed 5332

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 13 | 24 | 37 | 0.3514 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 12 | 1 | 13 | 0.9231 |
| undecodable | 0 | 0 | 0 | 0.0000 |

### Seed 5334

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 7 | 34 | 41 | 0.1707 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 7 | 2 | 9 | 0.7778 |
| undecodable | 0 | 0 | 0 | 0.0000 |

### Seed 5335

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 16 | 13 | 29 | 0.5517 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 13 | 8 | 21 | 0.6190 |
| undecodable | 0 | 0 | 0 | 0.0000 |

---

## 6. Predictive statement

- Total failures: 82.
- Failures by tag: `exit-unchanged` 71, `moved-into-exit` 0,
  `moved-out-of-exit` 0, `within-exit` 0, `mixed` 11, `undecodable` 0.
- Dominant failure tag: `exit-unchanged` (0.8659 of all failures).
- Failures in crossing-only tags: 0.
- Tags with zero variants: `moved-into-exit`, `moved-out-of-exit`,
  `within-exit`, `undecodable`.

**Nearly all failures are in one tag.** 86.6% of the failures (71 of 82) are
`exit-unchanged`, and no variant at all falls in a crossing-only tag
(`moved-into-exit`, `moved-out-of-exit`, `within-exit`); the only
crossing tag that occurs is `mixed`, because every boundary-crossing reorder
exchanges one instruction in each direction.

But the concentration does not support the obvious reading. `exit-unchanged` is
also 71.3% of the population, and its pass rate is the **lower** one: 33.6%,
against 74.4% for `mixed`. The same direction holds in every seed (5332: 35.1%
vs 92.3%; 5334: 17.1% vs 77.8%; 5335: 55.2% vs 61.9%). So the exit-region tag
does **not** explain the failures as an exit-crossing event: the failures occur
predominantly where the decoded exit instructions are byte-identical to the
baseline. Cross-checking against `research/receipts/xcii543-schedule-residuals.md`:
24 of the 25 seed-5332 failures have a byte-identical exit region and 1 is
`mixed`, yet all 25 fail at the proof's Exit obligation. The proof-level Exit
obligation is not the decoded assembly exit block; body reordering can change
the symbolic state the exit tactic sees without moving any exit instruction.

This is a descriptive association under one fixed, decoded definition of the
exit region. It is not a causal claim and does not close any failure.

---

## 7. Determinism and reconciliation

`pool.py` builds the document twice with identical serialization and rendered
Markdown. Two consecutive `--write` runs produced byte-identical files
(`cc765be8…`/`ba9c151d…` both times). `--check` exits 0.

The test suite reconciles against the manifests independently of the report:
per-seed row counts, checked/failed counts, and the exact set of
`(seed, index)` rows. It also proves the guard bites: removing one row makes
`reconcile()` raise, and the report is required to cover every frozen row.

```
$ python3 research/experiments/xcii557/pool.py --check
rc=0

$ python3 research/experiments/xcii557/test_pooled_analysis.py
test_committed_artifacts_are_current (__main__.PooledAnalysisTests.test_committed_artifacts_are_current) ... ok
test_counts_reconcile_with_manifests (__main__.PooledAnalysisTests.test_counts_reconcile_with_manifests) ... ok
test_dropped_row_fails_reconciliation (__main__.PooledAnalysisTests.test_dropped_row_fails_reconciliation) ... ok
test_exit_boundary_is_decoded (__main__.PooledAnalysisTests.test_exit_boundary_is_decoded) ... ok
test_no_row_dropped (__main__.PooledAnalysisTests.test_no_row_dropped) ... ok
test_pooled_rate_reconciles_with_engine_pools (__main__.PooledAnalysisTests.test_pooled_rate_reconciles_with_engine_pools) ... ok
test_prediction_is_present_and_computed (__main__.PooledAnalysisTests.test_prediction_is_present_and_computed) ... ok
test_report_is_deterministic (__main__.PooledAnalysisTests.test_report_is_deterministic) ... ok
test_tag_tables_reconcile_with_objects (__main__.PooledAnalysisTests.test_tag_tables_reconcile_with_objects) ... ok
test_tag_tables_sum_by_seed (__main__.PooledAnalysisTests.test_tag_tables_sum_by_seed) ... ok
test_tag_vocabulary (__main__.PooledAnalysisTests.test_tag_vocabulary) ... ok
test_undecodable_variants_are_retained (__main__.PooledAnalysisTests.test_undecodable_variants_are_retained) ... ok
test_unique_object_counts (__main__.PooledAnalysisTests.test_unique_object_counts) ... ok
test_wilson_interval_contains_rate (__main__.PooledAnalysisTests.test_wilson_interval_contains_rate) ... ok

----------------------------------------------------------------------
Ran 14 tests in 1.202s

OK
```

Reconciliation (from the generated document):

```
5332: rows 50, checked 25, failed 25   (manifest counts 50/25/25)
5334: rows 50, checked 14, failed 36   (manifest counts 50/14/36)
5335: rows 50, checked 29, failed 21   (pre_drift_counts 50/29/21)
pooled unique objects: 150, duplicates removed: 0, status conflicts: 0
```

---

## 8. Reproduction

```
$ python3 research/experiments/xcii557/pool.py --write
{"dominant_failure_tag": "exit-unchanged", "pooled": {"checked": 68, "failed": 82, "other": 0, "rate": 0.453333333333, "total": 150, "wilson95": [0.375824986079, 0.533172236728]}, "tags": {"exit-unchanged": 107, "mixed": 43, "moved-into-exit": 0, "moved-out-of-exit": 0, "undecodable": 0, "within-exit": 0}, "unique_objects": 150}

$ python3 research/experiments/xcii557/pool.py --check
rc=0

$ python3 research/experiments/xcii557/test_pooled_analysis.py
... 14 tests, OK (verbatim above)
```

---

## 9. Files written

```
$ git --no-optional-locks status --short
?? research/experiments/xcii557/
```

That directory contains `pool.py`, `test_pooled_analysis.py`,
`pooled-analysis.json`, `pooled-analysis.md`, plus this receipt
(`research/receipts/xcii557-pooled-reordering.md`). Nothing was committed or
pushed. `TODO.md`, `src/**`, `tools/**`, `Cargo.*`, the input manifests,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**` and `proofs/**` were not
modified.

---

## 10. Boundary

- This is not a held-out rate. Seed 5332 is a development seed; the 5332 pool
  is a blend of a pre-freeze phase with a reconstructed identity and a frozen
  phase, and its two engine identities are reported separately for that reason.
- The 5334 and 5335 pools are the frozen held-out pools (5335 pre-drift only).
  The pooled 68/150 is an aggregate over different engines and populations and
  must not be presented as a single-engine held-out score.
- The exit-region definition is fixed and decoded from the baseline. All 150
  variants are instruction permutations of the baseline, no instruction
  straddles the boundary, and none is undecodable. A different boundary
  definition is a different analysis; this receipt states the one used and
  prints the decoded window so it can be checked.
- The tag does not explain the failures: it is negatively associated with
  failure under this definition, and the association is consistent across the
  three seeds. That is a result, not a reframed null.
- No claim is made that any reordering class is safe or unsafe; the tag is a
  descriptive partition of the recorded population.
