# XCII.81 — `bignum_madd`: two accepted rows that the current tree cannot re-emit (T8.8.1)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `1341fd0`.
- **Task:** T8.8.1 (4 Dec review, ledger hygiene). A ledger must not count an
  answer the current tree cannot produce.

## 1. The defect

`research/axis-a/coverage.csv` carried two `official_accepted` rows,
`arm.bignum_madd.BIGNUM_MADD_CORRECT` and
`x86.bignum_madd.BIGNUM_MADD_CORRECT` (XCII.58, `solver-free`, `ported`,
`transplanted:research/receipts/xcii58-madd-shifts.md`).  They are genuine
historical official `OK` verdicts, but the current compiler has no `madd` close.
Measured, not assumed:

```text
$ tools/cap.sh --timeout 120 4G -- target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/maddcheck/arm.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90); no structural close is registered [exit0@0x90 phase=1 source_loads=3 pad=false] - needs a per-limb multiply-accumulate with the two-word carry across the `m + n <= p` return
rc=1
```

The x86 row is refused the same way (same emitter path, x86 decode).  Counting
those two rows as currently accepted overstates what the shipped tree produces.

## 2. The ledger change

Only `research/axis-a/coverage.csv` rows change status; every other row is
untouched.

| task | new status | solver | provenance | construction |
|---|---|---|---|---|
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | `superseded` | empty | empty | empty |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | `superseded` | empty | empty | empty |

The three evidence columns are emptied for a `superseded` row because the row is
not accepted (the existing schema requires empty solver/provenance/construction
for non-accepted rows).  The historical facts are preserved, not deleted: both
rows remain in the frozen verdict CSV `xcii58-official-eval-madd-shifts.csv` and
in the XCII.22 provenance audit with class `ported`.

## 3. Aggregates regenerated from the ledger

`coverage-summary.json`, `coverage-by-op.csv` and `coverage-by-family.csv` were
recomputed from `coverage.csv` (one pass, in ledger order; the key sets are
unchanged).  `coverage-by-{op,family}.csv` gained a `superseded` column so that
`total = accepted + superseded + unsupported`.

- Total 898; ARM 463, x86 435.
- `official_accepted` **247** (ARM 117, x86 130), `superseded` **2** (ARM 1,
  x86 1), `official_failure` 0, `unsupported` **649**.
- Provenance over accepted rows: **114 structural / 71 ported / 62 mixed**
  (was 73 ported; the two `madd` rows were ported).
- Construction over accepted rows: **203 generated / 44 transplanted / 0
  unrecorded** (was 46 transplanted).
- `coverage-by-op.csv`: `madd,6,0,2,4` (was `madd,6,2,4`).
- `coverage-by-family.csv`: the empty-family row `,122,56,2,64` (was `,122,58,64`).
- The autonomous text-structural headline is unchanged at **113 / 898** (the two
  superseded rows were `ported`, not structural).

`REPORT.md` now states accepted **247/898 = 27.51%**, the three-state vocabulary
(`official_accepted`, `superseded`, `unsupported`), and the new aggregate
columns.

## 4. Guard tests: new status, same invariants

`tests/axis_a_ledger.rs` is the anti-rot guard.  The change adds `superseded`
without weakening the accepted-row requirements:

1. `accepted_count_matches_the_verdict_csvs` — accepted is 247; the old
   "accepted set = union of verdict `OK` sets" becomes the exact partition
   **accepted ∪ superseded = verdict-union**, with the superseded set **pinned**
   to the two `bignum_madd` rows and required to be a **subset** of the verdict
   `OK` set.  An accepted row still cannot be dropped without a real historical
   `OK` behind it.
2. `machine_readable_summary_agrees` — checks `official_accepted` 247,
   `superseded` 2, `official_failure` 0, and
   `unsupported = total - accepted - failure - superseded`; arch totals still sum
   to 898.
3. `verdicts_supersede_failures_and_use_declared_statuses` — `superseded` is an
   allowed status; `official_failure` is still exactly FAIL-without-OK.
4. `every_accepted_task_carries_a_solver_label` — every accepted row (247) still
   carries exactly one solver label; every non-accepted row carries none.
5. `accepted_rows_declare_provenance_from_the_xcii22_audit` — accepted rows 247,
   count 114/71/62; the audit still covers all 249 historical verdicts, and the
   ledger's accepted provenance must equal the audit **minus the two superseded
   tasks**.  The audit is not edited.
6. `accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports` —
   every accepted row still needs a `generated:` / `transplanted:` / `unrecorded`
   construction; counts 203/44/0; headline 113 unchanged.

No replay or audit invariant is weakened: the verdict CSVs, the XCII.22 audit,
the construction rule and the "accepted row needs solver + provenance +
construction" rule are all unchanged.  `superseded` is a declared, pinned,
receipt-backed state, not a free escape hatch.

## 5. Gates (actual output)

```text
cargo test --offline --test axis_a_ledger
  running 7 tests
  test machine_readable_summary_agrees ... ok
  test accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports ... ok
  test every_accepted_task_carries_a_solver_label ... ok
  test verdicts_supersede_failures_and_use_declared_statuses ... ok
  test ledger_has_all_898_functional_correctness_tasks ... ok
  test accepted_count_matches_the_verdict_csvs ... ok
  test accepted_rows_declare_provenance_from_the_xcii22_audit ... ok
  test result: ok. 7 passed; 0 failed

cargo test --offline --test provenance_span
  test result: ok. 11 passed; 0 failed
```

The full suite, clippy and `tests/ix89/structure_routing_contract.sh` were also
run on this tree; see the final report and `xcii75-level3-loop.md` §12.

## 6. Scope

- Edited `research/axis-a/`: `coverage.csv`, `coverage-summary.json`,
  `coverage-by-op.csv`, `coverage-by-family.csv`, `REPORT.md` — all for T8.8.1.
- No evaluator, benchmark, setup, statement, object (`.o`) or `.bench/` artefact
  was touched.  Nothing under `.bench/` is committed.
- The two rows are **superseded**, not deleted and not `unsupported`: the
  historical `OK` remains recorded, and re-emission is the condition for
  restoring `official_accepted`.
