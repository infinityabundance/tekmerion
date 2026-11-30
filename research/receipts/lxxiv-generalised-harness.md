# LXXIV — the measurement harness is now modulus-, width- and route-independent

- **Date:** 2026-11-30
- **Branch:** `staging`, HEAD `501dec1` + this change. Tracked: `tests/ix89/matched_session.sh`,
  `tools/bridge_seeded.ml` (a marker phrase).
- **Result:** the matched-session harness takes a family argument and reports **measured** boundaries
  B0/B1/B2 plus the task, with an accounting line whose intervals sum exactly to the strict total on all
  four routes. **P-521's strict total is now decomposed, not just reported.**

## 1. The harness

`matched_session.sh <add|sub|neg> [family] [--reuse]` — the family map is identical to `run_gen.sh`
(p25519/p256/p256k1/p384/p521/sm2), `TEKMERION_IX89_FAMILY` is exported so `stmt_check.sh` follows it,
and the two-argument form (`add --reuse`) is byte-compatible with the old behaviour.

The support library is split at a **marker phrase** that `tools/bridge_seeded.ml` carries
(`let tekm_route_specific_support = "seeded-add-residue";;`, zero inferences), so the route-specific
interval is measured rather than inferred:

| boundary | quantity | how |
|---|---|---|
| B0 | session start → end of header (bootstrap + theory load) | `inference_count()` at the header/proof boundary |
| B1 | shared support (`csat_lib` + `bridge`) | delta after the shared phrases |
| B2 | route-specific support (the seeded file) | delta after the marker block |
| task | the `prove` call | delta from task start |

and `MATCHED_ACCOUNT b0=… b1=… b2=… task=… sum=…` prints the reconciliation.

## 2. The four runs

| run | `MATCHED_ACCOUNT` | sum | plain-assembly strict |
|---|---|---:|---:|
| `add` p25519 | `b0=67646907 b1=1573355 b2=0 task=740901` | 2,314,256 | **2,314,256** |
| `sub` p25519 | `b0=67670291 b1=1573355 b2=0 task=683597` | 2,256,952 | **2,256,952** |
| `neg` p25519 | `b0=67649313 b1=1573355 b2=0 task=688058` | 2,261,413 | **2,261,413** |
| `add` p521 | `b0=67710801 b1=1573355 b2=349916 task=1822068` | 3,745,339 | **3,745,339** |

All four: `MAKE_RC 0`, `STATEMENT_RC 0`, `STATEMENT_OK … aconv=1 hyps=0 axioms=3`. `B1 = 1,573,355` is
identical on all four routes, confirming that the shared block is route-independent. Three independent
cross-checks beyond self-consistency: `B0 + sum = STAMP_INF_AFTER` exactly on each route; the p25519 add
triple (67,646,907 / 69,961,163 / 2,314,256) matches the independent plain-assembly artefact; and
`B2 = 349,916` on p521 is exactly the tax measured in LXXII.

## 3. The P-521 decomposition (the point of the exercise)

| boundary | value | share of strict |
|---|---:|---:|
| B0 bootstrap + theory load | 67,710,801 | *not charged* |
| B1 shared support | 1,573,355 | 42.0 % |
| B2 route-specific (seeded) support | **349,916** | 9.3 % |
| task | **1,822,068** | 48.7 % |
| strict | **3,745,339** | 100 % |

**B0 is not proof work.** Measured directly: HOL Light's bootstrap 14,976,842 · `needs arm/proofs/base.ml`
52,605,166 · ELF + modulus 128,793 = 67,710,801. It varies with the task only in the last ~130 k.

The task interval, split by the emitter's own phase marks:

| block | Δ inferences |
|---|---:|
| goal/state presentation (5 marks) | 2,685 |
| **symbolic execution** (`06 play`, 37 instructions) | **1,374,918** (75.4 % of the task) |
| post-play rewriting + finalisation | 362,311 |
| **seeded bridge** (`11 bridge`) | **78,969** |
| `prove` entry (before the first mark) | 3,094 |
| sum | **1,822,068** |

Two honest corrections to earlier numbers:

- The shipped **seeded bridge costs 78,969**, not the probe's 43,194. The probe measured on a different
  assembly and is not the shipped split. 78,969 includes `ELIM_DIGIT_EQS_TAC`, `BRIDGE_REWRITE_MODULUS`
  and the digit-sum expansion as well as recognition+closure, so it is an **upper bound** on the
  certificate.
- **Recognition and closure are not separable on the shipped artefact.** The seeded planner records
  obligations as strings, not counter marks; the `bridge:pre-close` / `close-*` marks belong to the
  unbiased weighted-algebra close this route does not take. Separating them needs a counter marker in
  `bridge_seeded.ml`, which is a one-line change for the next dispatch.

The structural reading: at **75.4 %** of the task, symbolic execution now dominates by an order of
magnitude over both support and certificate. Further certificate optimisation cannot move the P-521
number much; execution and finalisation can.

## 4. Fail/fallback accounting

There are two refusal sites and **neither fired** on any of the four runs (`grep -c 'fallback=1'` → 0;
`TEKMERION_BIASED_CLOSE fired=1 kind=add-seeded` → 1 on p521):

1. recognition refusal → `TEKMERION_RESIDUE_CLOSE fallback=1 reason=…` and
   `LEVER modular-projection result=skipped`, then the weighted-algebra fallback;
2. close-tactic failure → `TEKMERION_BIASED_CLOSE fallback=1 reason=…`, same fallback.

The harness **does not fail on a fallback**: `stmt_check.sh` only validates `STATEMENT_OK`, and the
accounting is route-agnostic, so a refused certificate would still reconcile. A fallback is visible only
as (a) the `fallback=1`/`result=skipped` lines, (b) `MATCHED_TASK` inflating to the reference route's
order of magnitude, (c) the **absence** of `TEKMERION_BIASED_CLOSE fired=1`. Adding a guard is a
behaviour change and was not made; it is the named follow-up.

## 5. Two harness defects found and fixed

- The route-specific split used `[ "$marker" -gt 1 ]`, so a marker on line 1 would have been folded into
  the shared interval and reported `B2 = 0`. Now `-ge 1`. Verified inert for the current workloads
  (p25519 has no marker; p521's is at line 8,065 of 476 phrases).
- `MATCHED_RESULT`'s `strict=` field read `STAMP_INFERENCES`, which in a matched session counts only the
  `prove` call — it labelled the **task** as strict. It now reads `MATCHED_STRICT`. Re-ran both affected
  routes with `--reuse`: `strict=2314256` / `strict=3745339`, equal to `total=` and different from
  `task=`, with every component unchanged.

## 6. Limits

- One assembly family (ARM) per run; x86 is not exercised by this harness.
- The task interval is decomposed by emitter marks, not by logical phase; recognition vs closure is a
  single interval until a counter marker is added.
- `B0` is reported but is not part of any strict total; it is a session prefix, not a cost.
