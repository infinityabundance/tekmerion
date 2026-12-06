# Coverage — 253 / 898, and the five scoreboards

Coverage is read from `research/axis-a/coverage-summary.json` and recounted from
`research/axis-a/coverage.csv` (column 5, `status`). It is a **retrospective**
number on a visible corpus; it is not evidence for independence, generalisation,
causality or assurance (`research/CLAIMS.md`, the rule at line 16).

## 1. The headline counts

| status | count |
|---|---:|
| `official_accepted` | **253** |
| `superseded` | **2** |
| `unsupported` | **643** |
| `official_failure` | **0** |
| **total** | **898** |

By architecture: ARM `official_accepted` **119 / 463**; x86 **134 / 435**
(`research/axis-a/coverage-summary.json`, `by_arch`). The two `superseded` rows
are `arm.bignum_madd.BIGNUM_MADD_CORRECT` and `x86.bignum_madd.BIGNUM_MADD_CORRECT`.

Recount (command actually run):

```
$ tail -n +2 research/axis-a/coverage.csv | wc -l
898
$ tail -n +2 research/axis-a/coverage.csv | cut -d, -f5 | sort | uniq -c
    253 "official_accepted"
      2 "superseded"
    643 "unsupported"
```

**Coverage stays 253/898.** The discovery work in this artefact changes no ledger
row; `madd` remains `superseded` because the capture is `Residual`, not closed.

## 2. The five scoreboards (kept separate)

These are five different properties; none implies another. They are never summed
or averaged into one headline (`research/16-DSFB-FRONTIER-2026-12.md:29-44`).

| # | scoreboard | status | primary evidence |
|---|---|---|---|
| 1 | Retrospective coverage | **measured: 253 / 898** (643 unsupported, 0 official failures) | `research/axis-a/coverage-summary.json`; `coverage.csv` |
| 2 | Independent synthesis | **not established** (yes = 0, no = 44, unknown = 209) | `research/axis-a/evidence-dimensions.csv`; `research/protocols/withholding.json` → `defined-no-runs` |
| 3 | Unseen-code generalisation | **not established** (no sealed run beyond S1) | `research/protocols/tekmerion-sealed.md`; `research/axis-a/sealed-results.csv` all `synthetic=true` |
| 4 | DSFB causal advantage | **not established** (no causal experiment run) | `TODO.md` T11.11 (all arms open); `research/CLAIMS.md` claim (v) |
| 5 | Executable assurance | **partial** | memory-semantic certificates exist for the exercised path; the `madd` close is incomplete (5 inner goals remain) |

## 3. What would move each scoreboard (and what would not)

- Scoreboard 1 moves only at `898/898` under one frozen compiler.
- Scoreboard 2 moves on a verified withholding run (`PROTOCOL.md`).
- Scoreboard 3 moves on a frozen, sealed family (`PROTOCOL.md`).
- Scoreboard 4 moves on a preregistered matched-budget causal experiment.
- Scoreboard 5 moves on a completed `madd` close (0 residual subgoals) **and** an
  evaluator `OK` with independent admission.

A coverage number is never evidence for dependency closure, independence,
generalisation, causality or assurance. Each move requires its own receipt.

## 4. The `madd` rows

Both `madd` rows are `superseded`, not `official_accepted`:

```
"arm.bignum_madd.BIGNUM_MADD_CORRECT","arm","madd","","superseded","","",""
"x86.bignum_madd.BIGNUM_MADD_CORRECT","x86","madd","","superseded","","",""
```

The sealed capture is `Residual` at 5 subgoals (`results/capture.json`), so no
`madd` answer has an evaluator `OK`.
