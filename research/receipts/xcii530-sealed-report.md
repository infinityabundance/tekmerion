# XCII.530 — machine-readable sealed-evaluation report (T11.86.1.5 / T11.86.1.7)

Date: 2026-12-12
Repository branch: `staging` (not switched)
HEAD at the run: `9bbd3ad497d4f544728dda94967e952bad0edc5a`

This receipt records the generation of the machine-readable sealed report from
the already-recorded pilot and population-2 files. No HOL run, no emitter run
and no proof build was performed; no `cap.sh` was needed because nothing
allocates more than a few MB. The inputs were read only and were not edited.

**Result in one line:** 47 targets, **0 proved / 47 refused / 0 crashed**, 0
expectation-correct, 0 answer bytes, 0 kernel verdicts; every recorded row
reconciled with its census and coverage row.

## 1. Resource check (verbatim)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          36          88           0           1          89
Swap:            125          26          99
```

89 GiB was available (the brief's floor was 4 GiB). The run needed no cap.

## 2. Deliverables

- `tools/sealed_report.py` — deterministic, standard-library only.
- `tests/test_sealed_report.py` — determinism, negative control, reconciliation,
  and currency of the committed report.
- `research/axis-a/sealed-report.json` — machine-readable report.
- `research/axis-a/sealed-report.md` — human-readable rendering of the same data.

SHA-256 of the four artefacts:

```
$ sha256sum research/axis-a/sealed-report.json research/axis-a/sealed-report.md \
    tools/sealed_report.py tests/test_sealed_report.py
53b239c4dc186acd2f775865a12952855b406a04f13a9699143c7bf2d06bbb84  research/axis-a/sealed-report.json
aad1146ad3a7d7cf7118020753ba2c0e21face5f8e702e7ad7fb3dd877ad37e9  research/axis-a/sealed-report.md
f44298c27be7817db93b42f723a1310633fabd6157e0a7fa61a6ae6f7ffc8286  tools/sealed_report.py
c753362413d9738a5de42dfeb58f48bb160f0977a752cf79e9c3ce5cdbe377ef  tests/test_sealed_report.py
```

## 3. Generation (verbatim)

```
$ python3 tools/sealed_report.py
sealed_report: populations=2 targets=47 proved=0 refused=47 crashed=0 expectation_correct=0
sealed_report: generated_from=56c574e43f78dc97c3cb0f416066896aa2bc0ef114b6f9e8bb3442099e918924
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.json
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.md
```

`generated_from` is SHA-256 over the fixed source list
`path:sha256\n`, in the order recorded in the JSON `sources` block. A rerun on
unchanged inputs is byte-identical (test 1).

## 4. Totals (computed from the records)

```
[pilot]
  targets=12 proved=0 refused=12 crashed=0 expectation_correct=0
  single_attempt_success=0 budget_constrained_success=None dependency_closed=0
  answer_bearing_targets=0 answer_bytes_total=0
  stages=parse:0 registry:6 structure:2 close:4 unknown:0
  cross_family ops=11 families=2 arches=2 empty_family=9 shared>=2:2 ['registry', 'structure']
[population2]
  targets=35 proved=0 refused=35 crashed=0 expectation_correct=0
  single_attempt_success=0 budget_constrained_success=None dependency_closed=0
  answer_bearing_targets=0 answer_bytes_total=0
  stages=parse:0 registry:18 structure:3 close:1 unknown:13
  cross_family ops=7 families=24 arches=2 empty_family=3 shared>=2:3 ['registry', 'structure', 'unknown']
[total]
  targets=47 proved=0 refused=47 crashed=0 expectation_correct=0
  single_attempt_success=0 budget_constrained_success=None dependency_closed=0
  answer_bearing_targets=0 answer_bytes_total=0
  stages=parse:0 registry:24 structure:5 close:5 unknown:13
  cross_family ops=18 families=26 arches=2 shared>=2:3 ['registry', 'structure', 'unknown']
```

`budget_constrained_success` is **not recorded**, not asserted as zero: every
target in the records was exercised once at the recorded 8G cap, and no
larger-budget run exists. `dependency_closed=0` follows from the absence of any
emitted answer.

### Refusal reason classes (task-normalised, verbatim from the report)

```text
[pilot]
6x[registry] not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "<task>"
1x[structure] REFUSED by structure: "<task>" returns at offset 0x17c but the postcondition names pc + 0x16e (stated exit 0x16e is not the epilogue entry: 0x16e is "add", not a pop)
1x[structure] cannot derive an x86 family from object <object> (op="")
1x[close] REFUSED at close: "<task>" parses as variable-length div_exact (phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e); no structural close is registered [exit0@0x24e phase=1 source_loads=1 pad=false] - needs long division of a k-limb value by a variable divisor, truncated to low digits
1x[close] REFUSED at close: "<task>" parses as variable-length linear_minus (phases=2 direction=down counter=RCX head=0x37 test=0x5b ret=0x8e); no structural close is registered [exit0@0x8e phase=1 source_loads=0 pad=false] - needs a signed linear residual `d - c*a` reduced mod 2^(64p) with a high-word carry return
1x[close] REFUSED at close: "<task>" parses as variable-length pow_mod (phases=27 direction=up counter=R13 head=0x507 test=0x59a ret=0x710); no structural close is registered [exit0@0x151 phase=- source_loads=0 pad=false; exit1@0x478 phase=15 source_loads=2 pad=false; exit2@0x5d6 phase=20 source_loads=1 pad=false; exit3@0x6ec phase=25 source_loads=1 pad=false; exit4@0x710 phase=26 source_loads=2 pad=false] - needs a variable-base, variable-exponent power modulo an odd modulus
1x[close] REFUSED at close: "<task>" parses as variable-length word_mod (phases=1 direction=down counter=RDI head=0xec test=0x10d ret=0x16d); no structural close is registered [exit0@0x16d phase=0 source_loads=1 pad=false] - needs a single-word modular remainder return from a k-limb dividend
[population2]
18x[registry] not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "<task>"
3x[structure] cannot derive an x86 family from object <object> (op="")
1x[close] REFUSED at close: "<task>" parses as variable-length modifier (phases=5 direction=up counter=R9 head=0x7e test=0xd1 ret=0x115); no structural close is registered [exit0@0x115 phase=4 source_loads=1 pad=false] - needs full long division of a k-limb value mod an odd n
7x[unknown] unrecognised postcondition equality shape
6x[unknown] cannot find nonoverlapping shape in query
[total]
24x[registry] not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "<task>"
4x[structure] cannot derive an x86 family from object <object> (op="")
1x[structure] REFUSED by structure: "<task>" returns at offset 0x17c but the postcondition names pc + 0x16e (stated exit 0x16e is not the epilogue entry: 0x16e is "add", not a pop)
1x[close] REFUSED at close: "<task>" parses as variable-length div_exact (phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e); no structural close is registered [exit0@0x24e phase=1 source_loads=1 pad=false] - needs long division of a k-limb value by a variable divisor, truncated to low digits
1x[close] REFUSED at close: "<task>" parses as variable-length linear_minus (phases=2 direction=down counter=RCX head=0x37 test=0x5b ret=0x8e); no structural close is registered [exit0@0x8e phase=1 source_loads=0 pad=false] - needs a signed linear residual `d - c*a` reduced mod 2^(64p) with a high-word carry return
1x[close] REFUSED at close: "<task>" parses as variable-length modifier (phases=5 direction=up counter=R9 head=0x7e test=0xd1 ret=0x115); no structural close is registered [exit0@0x115 phase=4 source_loads=1 pad=false] - needs full long division of a k-limb value mod an odd n
1x[close] REFUSED at close: "<task>" parses as variable-length pow_mod (phases=27 direction=up counter=R13 head=0x507 test=0x59a ret=0x710); no structural close is registered [exit0@0x151 phase=- source_loads=0 pad=false; exit1@0x478 phase=15 source_loads=2 pad=false; exit2@0x5d6 phase=20 source_loads=1 pad=false; exit3@0x6ec phase=25 source_loads=1 pad=false; exit4@0x710 phase=26 source_loads=2 pad=false] - needs a variable-base, variable-exponent power modulo an odd modulus
1x[close] REFUSED at close: "<task>" parses as variable-length word_mod (phases=1 direction=down counter=RDI head=0xec test=0x10d ret=0x16d); no structural close is registered [exit0@0x16d phase=0 source_loads=1 pad=false] - needs a single-word modular remainder return from a k-limb dividend
7x[unknown] unrecognised postcondition equality shape
6x[unknown] cannot find nonoverlapping shape in query
```

## 5. Independence declarations (all false)

| field | value | reason |
| --- | --- | --- |
| `independent_synthesis` | `false` | all targets are drawn from the s2n-bignum benchmark dataset and accepted-family ops; no independently written implementation population |
| `strict_blind_population` | `false` | both populations are capped by the unique-(op,family) selection rule, so neither is strict-blind (T11.86.1.3 boundary) |
| `checked_theorem` | `false` | no kernel verdict exists for any emitted answer; 0 answers were emitted across both populations |
| `route_selection_independence` | `false` | route and refusal stages are recorded from the emitter/census, not selected independently of the construction engine |

## 6. Cross-family coverage

- pilot: 11 distinct ops, 2 distinct non-empty families (`16_32`, `exact`), 2
  arches, 9 targets with an empty family field; refusal classes shared by at
  least two families: `registry`, `structure` (2).
- population2: 7 distinct ops, 24 distinct families, 2 arches, 3 targets with
  an empty family field; refusal classes shared by at least two families:
  `registry`, `structure`, `unknown` (3).
- total: 18 distinct ops, 26 distinct families, 2 arches; 3 shared classes.
- No refusal class is shared by *all* families in either population.

These are counts over the `op`/`family` fields in `research/axis-a/coverage.csv`
joined by task; they are not hand-typed.

## 7. Cross-check of the two population-2 CSVs

`research/axis-a/sealed-results-population2-sealedguard2.csv` is the primary
population-2 record (the XCII.529 sealed-guard rerun). The tool compares it with
`research/axis-a/sealed-results-population2.csv` on
`task, arch, status, expected_outcome, observed_outcome, correct, exit_code,
object_sha256, statement_sha256, validation_proof_sha256, answer_sha256`.

```
outcome-bearing fields identical: true
differences: []
```

Only run metadata (`detail`, cap group ids) differs; the outcome-bearing fields
agree row for row.

## 8. Reconciliation and the negative control

For each population the generated report satisfies, and the test asserts:

- `proved + refused + crashed == targets == number of CSV data rows`;
- `sum(refusal_classes_by_stage) == refused`;
- `sum(refusal_reasons[*].count) == refused`;
- `sum(refusal_reason_classes[*].count) == refused`;
- `expectation_correct == count(correct == "true")` in the CSV;
- the total row equals the per-population sums, stage by stage;
- each recorded source SHA-256 matches the file and `generated_from` is the
  SHA-256 of the source list.

**No input inconsistency was found.** In particular, no row has
`observed_outcome=proved` with an empty `answer_sha256`, so there are no exact
offending rows to list. The negative-control test constructs that case in a
temporary copy: the tool reports
`DATA ERROR: ... observed 'proved' but answer_sha256 is empty (not smoothed)`,
exits non-zero, and writes no report.

## 9. Tests (verbatim)

```
$ python3 -m unittest tests.test_sealed_report
....
----------------------------------------------------------------------
Ran 4 tests in 0.175s

OK
```

## 10. Working tree (verbatim)

```
$ git status --short
 M dev/todo_tracker/continuation.json
 M dev/todo_tracker/inventory.json
 M dev/todo_tracker/ledger.json
 M dev/todo_tracker/prose-review.md
 M dev/todo_tracker/report.md
?? research/axis-a/sealed-report.json
?? research/axis-a/sealed-report.md
?? tests/test_sealed_report.py
?? tools/sealed_report.py
```

The five `dev/todo_tracker/*` modifications predate this task and were not
touched. Nothing was committed or pushed.

## 11. Boundary

- `proved` means an answer was emitted, not a checked theorem. Here it is 0.
- A refusal is the emitter's controlled exit, not a counterexample.
- The report asserts no kernel verdict, independent synthesis, strict blindness,
  or route-selection independence; all four declarations are `false`.
- `budget_constrained_success` and any dependency-closed count are not invented:
  the first is "not recorded" and the second is 0 because no answer exists.
