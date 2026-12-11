# XCII.508 — sealed refusals in the declared capability dependency graph (T11.90.7 + T11.90.9, P1)

Date: 2026-12-11
Branch: `staging`
Scope: `dev/research_scheduler/refusal_capabilities.json` (new),
`dev/research_scheduler/schedule.py`, `dev/test_research_scheduler.py`,
`dev/assurance_lifecycle/README.md`,
`research/assessments/xcii472-sealed-refusal-graph.{json,md}` (new, generated),
this receipt (new).

## Honest label

The refusal-to-capability map is **declared, not measured**. It is a reviewable
hypothesis about which declared capability *would cover* a sealed refusal. It is
**not** evidence that implementing the capability closes the refusal, **not** a
causal graph, and **not** a prediction of proofs. Every per-capability count is
the scheduler's declared primary `R`, not a measured unlock.

This is **diagnostics only**. It changes no coverage, admits no proof, and
infers zero impossibilities. The sealed pilot remains **0/12**, unchanged. No
`src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or
frozen file is changed. No network, cargo or HOL command is run.

## 1. Declared refusal-to-capability map

`dev/research_scheduler/refusal_capabilities.json` is labelled
`declared_refusal_capability_map` and sets `declared_not_measured: true`. Each
rule matches on the refusal's reported `stage` **and** a fixed set of substrings
of its verbatim reason. A registry rule resolves the refused task's operation
through `dev/research_scheduler/capabilities.json`; an operation not declared
there is left `unmapped` with a reason, never guessed.

| rule | stage | reason contains | mapping | rationale |
|---|---|---|---|---|
| `close-div-exact` | close | `div_exact` | `certified-quotient-witness-synthesis` | long division of a k-limb value by a variable divisor (quotient/remainder witness) |
| `close-word-mod` | close | `word_mod` | `certified-quotient-witness-synthesis` | single-word modular remainder from a k-limb dividend |
| `close-linear-minus` | close | `linear_minus` | `constant-time-conditional-arithmetic` | signed linear residual `d - c*a` mod 2^(64p) with high-word carry |
| `close-pow-mod` | close | `pow_mod` | `modular-inversion-and-exponentiation` | variable-base, variable-exponent power modulo an odd modulus |
| `structure-kmul` | structure | `kmul` | `bignum-multiplication-and-squaring` | Karatsuba-family product recognition |
| `structure-montredc` | structure | `montredc` | `montgomery-arithmetic` | Montgomery epilogue recognition |
| `registry-operation` | registry | `not a bignum` | operation -> `capabilities.json` | capability of the refused task's operation if declared, else `unmapped` |

## 2. The 12 sealed refusals, mapped exactly once

| task | stage | operation | capability | rule |
|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | registry | `amontredc` | `montgomery-arithmetic` | `registry-operation` |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | registry | `cdiv` | `certified-quotient-witness-synthesis` | `registry-operation` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | registry | `divmod10` | `certified-quotient-witness-synthesis` | `registry-operation` |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | registry | `ksqr` | `bignum-multiplication-and-squaring` | `registry-operation` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | registry | `montifier` | `montgomery-arithmetic` | `registry-operation` |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | registry | `muladd10` | `bignum-multiplication-and-squaring` | `registry-operation` |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | close | `cdiv` | `certified-quotient-witness-synthesis` | `close-div-exact` |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | close | `cmnegadd` | `constant-time-conditional-arithmetic` | `close-linear-minus` |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | close | `cmod` | `certified-quotient-witness-synthesis` | `close-word-mod` |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | structure | `kmul` | `bignum-multiplication-and-squaring` | `structure-kmul` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | close | `modexp` | `modular-inversion-and-exponentiation` | `close-pow-mod` |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | structure | `montredc` | `montgomery-arithmetic` | `structure-montredc` |

All 12 are mapped to a declared capability; **0** are `unmapped` in the current
data because every operation involved is declared. The `unmapped` path is
exercised by the tests with an unknown stage/reason and with the declared-unmapped
operation `copy`.

## 3. Per-capability gaps (declared, not measured)

*Declared unsupported tasks unlocked* is the scheduler's declared primary `R`
(the capability's own blocked tasks). *Shared leverage* is read from the existing
declared prerequisite hypergraph; leverage sets overlap and do not sum to a
total.

| capability | sealed refusals | declared unsupported tasks unlocked | shared leverage tasks | declared prerequisites |
|---|---:|---:|---:|---|
| `bignum-multiplication-and-squaring` | 3 | 52 | 96 | — |
| `certified-quotient-witness-synthesis` | 4 | 12 | 504 | — |
| `constant-time-conditional-arithmetic` | 1 | 12 | 12 | — |
| `modular-inversion-and-exponentiation` | 1 | 56 | 80 | `certified-quotient-witness-synthesis`, `fixed-modulus-reduction` |
| `montgomery-arithmetic` | 3 | 136 | 136 | `certified-quotient-witness-synthesis`, `fixed-modulus-reduction` |

The declared-unlocked total across the 5 touched capabilities is 268 tasks
(52 + 12 + 12 + 56 + 136); it is a disjoint subset of the 642 unsupported tasks,
not a claim that those tasks would be proved.

## 4. Counts and reconciliation

| Quantity | Value |
|---|---:|
| Sealed refusals | 12 |
| Mapped refusals | 12 |
| Unmapped refusals | 0 |
| Distinct refusal tasks | 12 |
| Accounted exactly once | yes |
| Capabilities touched | 5 |
| Declared unlocked task total (disjoint subset) | 268 |
| Scheduler unsupported total | 642 |
| Capability-mapped tasks | 641 |
| Capability-unmapped tasks | 1 |
| Mapped + unmapped | 642 |
| Reconciles to scheduler unsupported | yes |

The reconciliation is the scheduler's own declared mapping: 641 capability-mapped
tasks plus 1 unmapped task (`copy`) equal the 642 unsupported benchmark tasks.
The generator refuses (exit 2) if any refusal is counted twice or if the
capability map does not reconcile with the unsupported total.

## 5. Lifecycle boundary (T11.90.9)

`dev/assurance_lifecycle/README.md` now states, in a dedicated section:

> `dev/assurance_lifecycle` is a **development model** of the lifecycle the
> production path needs. It is **not** a second admission authority.
>
> - Production admission remains **`tools/evidence_dimensions.py` and the
>   checker verdict**. That is the only admission authority.
> - This model must **not** be connected as a competing source of assurance
>   truth: no production tool, checker, emitter, compiler, scheduler or release
>   process may read its state to decide whether a claim is admitted.
> - It records and enforces the *state* of evidence that other tools produce. It
>   never advances a claim to `admitted` on its own authority and never
>   substitutes for the production admission path.
> - A future integration may only **consume** the production verdict; it may not
>   become an alternative origin of one. If the two ever disagree, the production
>   admission path is authoritative and the model is wrong.

This is a boundary statement only; no code change was required.

## 6. Generator command and summary (verbatim)

```sh
python3 dev/research_scheduler/schedule.py --refusal-graph --refusal-only
```

```text
sealed refusal graph: refusals=12 mapped=12 unmapped=0 capabilities_touched=5
reconcile: unsupported=642 mapped=641 unmapped=1 accounted_exactly_once=True reconciles=True
  bignum-multiplication-and-squaring         refusals=3 declared_unlocked=52 shared_leverage=96
  certified-quotient-witness-synthesis       refusals=4 declared_unlocked=12 shared_leverage=504
  constant-time-conditional-arithmetic       refusals=1 declared_unlocked=12 shared_leverage=12
  modular-inversion-and-exponentiation       refusals=1 declared_unlocked=56 shared_leverage=80
  montgomery-arithmetic                      refusals=3 declared_unlocked=136 shared_leverage=136
wrote research/assessments/xcii472-sealed-refusal-graph.json
sha256(research/assessments/xcii472-sealed-refusal-graph.json) = a6b877762aee7f7c592f7cf3fd0e7675d8bdf086216f356d3bf4eba6bf9bac3c
wrote research/assessments/xcii472-sealed-refusal-graph.md
```

`--refusal-only` keeps the generator from rewriting the pre-existing schedule
artifacts (`xcii472-schedule.json`, `xcii472-research-scheduler.md`), so only the
allowed files change.

## 7. Tests (verbatim)

```sh
python3 -m unittest dev/test_research_scheduler.py -v
```

Result: `Ran 23 tests in 0.075s` followed by `OK`. The 7 new `RefusalGraphTests`
assert the map is deterministic; an unknown stage/reason becomes `unmapped` with
a reason; a registry refusal of an undeclared operation (`copy`) becomes
`unmapped`; the 12 refusals are accounted for exactly once; per-capability counts
reconcile with the scheduler's 642 unsupported total; the required assignments
hold; and the lifecycle boundary is recorded.

## 8. `git status --short` (verbatim)

```text
 M TODO.md
 M dev/assurance_lifecycle/README.md
 M dev/research_scheduler/schedule.py
 M dev/test_research_scheduler.py
?? dev/research_scheduler/refusal_capabilities.json
?? research/assessments/xcii472-sealed-refusal-graph.json
?? research/assessments/xcii472-sealed-refusal-graph.md
?? research/receipts/xcii508-sealed-refusal-graph.md
```

`TODO.md` was already modified before this task and is not touched here. The
other changes are exactly the allowed set: the scheduler, its new declared map,
the new generated graph, the lifecycle README boundary section, and this receipt.
