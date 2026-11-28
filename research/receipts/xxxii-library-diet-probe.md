# XXXII.4.4 — library-diet probe: the 1,496,597 is not SAT machinery (negative result)

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `52e0961`
- **Status:** **probe only**; no tracked file changed; analysis artefacts under `.bench/xxxii-diet/`
  (git-ignored). This receipt exists because a negative result must be recorded next to the wins.
- **Question:** how much of the 1,496,597-inference support-library construction (L7) is inert
  SAT-route machinery that the three solver-free proofs do not need? That was the proposed only route
  to a **strict** (library-inclusive) win.

## Verdict

**None of it is SAT machinery.** Removing the entire DIMACS/CNF/LRAT/CSAT block removes about twelve
small `TAUT` calls and one `REFL` from the ledger. The 64 phrases that construct theorems hold all
**1,496,597** inferences. A strict win by deleting the SAT route is **not supported** by the data.

## Provenance caveat (important)

The measured strict answers are the **matched split**, not the committed fixtures. All three
`arm_*_p25519.phrases.ml` are byte-identical (`md5 9b17a752…`, 335,324 B, **397 phrases**), which is
why L7 is exactly 1,496,597 for all three tasks. The committed fixtures are a **different route**
(`BRIDGE_*_REF_TAC`, SAT close, 393 phrases); the measured route is `BRIDGE_*_REF_ALG_TAC`
(solver-free). Counting the fixtures would mis-size the library.

Measured values, verbatim from `.bench/ix89/matched/*.correct`:

```
add  MATCHED_L7 1496597  MATCHED_TASK 1844583  MATCHED_TOTAL 3341180
sub  MATCHED_L7 1496597  MATCHED_TASK 2641937  MATCHED_TOTAL 4138534
neg  MATCHED_L7 1496597  MATCHED_TASK  688058  MATCHED_TOTAL 2184655
```

## Census of the 397 phrases

Method: split at standalone `;;` (`tests/ix89/matched_split.awk`), strip comments, classify
`let NAME =` (evaluated at load) vs `let f x =` (closure); a theorem-producing phrase is one whose
first-line right-hand side is `prove (` or `new_definition`. `inference_count` bumps only in the 13
primitive rules, so a `let` definition costs 0.

| class | count |
|---|---:|
| total phrases | **397** |
| theorem-producing at load (`prove` 61 + `new_definition` 3) | **64** |
| SAT-route **only** (never referenced by a task closure: phrases 1–34, 42–48) | **41** |
| … of which pure OCaml (0 kernel steps) | 37 |
| … of which run rules at load (14 `GCONJUNCTS`, 22 `definitionalize`, 24 `LRAT_PROVE_GEN`, 44 `CSAT_PROVE`) | 4 (≈12 `TAUT` + 1 `REFL`) |
| SAT glue the task does call (`csat_mark*`, 35–41) | 7 (0 kernel steps) |
| phrases with no kernel step at all | **329** |
| **theorem-producing phrases that are SAT-route** | **0** |

The first theorem-producing phrase is 49 (`ADD_MOD_LT`); every SAT-route phrase precedes it.

## Import closure

The proof objects give **counts only, for the wrong route**: add **612**, sub **587**, neg **545**
(`research/receipts/ix87-objects.json`), exported from the ix83 aggregate answers (5.75M/9.03M/5.68M),
not the strict answers. Objects store sequent digests, not names, so there is no import closure and no
SAT split from them. The spent manifest has none either.

Substituting a static text closure over the 397 phrases (sequential scope, an over-approximation):

| task | closure (phrases) | theorem-producing in closure | SAT block in closure |
|---|---:|---:|---|
| add | 238 | **17** | 35–41 only |
| sub | 246 | **19** | 35–41 only |
| neg | 239 | **12** | 35–41 only |

So at most 17/19/12 of the 64 theorem phrases are even textually reachable; the other 47/45/52 are
candidates. Their individual costs are **not measured**.

## What a strict win would require

`strict − L7 + retained_library` vs the human task-only count:

| task | task-only | human | slack | condition for a strict win |
|---|---:|---:|---:|---|
| add | 1,844,583 | 1,848,494 | +3,911 | retained library **< 3,911** |
| neg | 688,058 | 721,473 | +33,415 | retained library **< 33,415** |
| sub | 2,641,937 | 1,283,174 | −1,358,763 | **impossible** |

Deleting the SAT route removes ~0. Even a perfect closure diet would have to cut **99.7 % (add)** and
**97.8 % (neg)** of L7, and **>100 %** for sub. With 64 theorem phrases and L7/64 ≈ 23,384 per phrase,
those thresholds are implausible — an inference from an aggregate, not a measurement.

## The decisive missing measurement

A **per-phrase ledger**: wrap the measured `library.ml` with `PHRASE_INF i (inference_count())` after
each `;;`, build through the existing `make -j1` target under `tools/cap.sh 12G`, and diff cumulative
counts. That settles the per-phrase costs and the closure question. Re-exporting the ix89 strict
answers with `tools/export_proof_objects.sh` gives import names; a closure-only rebuild measures
`L7_closure` directly.

## Consequence for the programme

The **matched-session** comparison is the fair one: both proofs run in the same session with the
support library already loaded, so the library construction is charged once to both. `strict` charges
our library construction to us and not to the human proof, because the human baseline was measured as
task-only. A strict win is therefore not an arithmetic target; it is a question about how a proof
system should amortise a shared library. That is recorded in `TODO.md` `XXXII.4.4`/`P5`.

## One-line verdict

```
LIBRARY DIET PROBE: L7 1,496,597 lives in 64 theorem phrases; the SAT route owns ~0 of it. Strict win needs retained library <3,911 (add) / <33,415 (neg) / impossible (sub). Matched-session is the fair accounting. Per-phrase ledger is the missing measurement.
```
