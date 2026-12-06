# XCII.192–197 — the T11.41 intake (DSFB Hierarchical Residual Inversion)

Session date: 2026-12-06. Branch `staging`. Every item in the coarsening review was filed in
`TODO.md` §T11.41 before work began; each cycle is a separate, verified delegation.

## What changed, by cycle

| Receipt | Scope | Key result |
|---|---|---|
| `xcii192-coarsening.md` | T11.41.0–.5, .6.1 | `Level` L0–L5, the four-step lattice, exact `CoarseDefinition`, `CoarseningResult::check` replaying `lift(coarse)+detail == original`, `assess` refusing a coarse zero as evidence, the `CoarseNode` DAG. |
| `xcii193-signature-bank.md` | T11.41.6.2–.5, .7 | Eight fingerprint classes, name-independent retrieval (candidates only), exact `(worked, matched)` precision, `coarsest_level_at_least`, multiscale drift/slew. |
| `xcii194-coarse-madd.md` | T11.41.8, T11.41.1.4 | `DestinationPartition`, the coarse assembly `dZ + B^{k+1}C' − B^k C − dS = 0` with an exact replay, measured atom/provider/monomial counts, ARM/x86 shared carry signature, the family table. |
| `xcii195-configs.md` | T11.41.9, .5.3, .10 | Five configurations (A–D run, E `NotRun`), the adversarial refusal suite, literature Table E. |
| `xcii196-egraph-transport.md` | T11.41.6.4, .7.3 | Exact union-find e-graph; `define(C := X6 + B*X7)` puts both forms in one class; `transport_with` applies `coarsen` and verifies the residual is preserved. |

## Measured (actual, not asserted)

The `madd` coarse run, budget 4096, real decoded chain:

| Level | atoms | providers | monomials |
|---|---:|---:|---:|
| Flat | 5 | 2 | 4 |
| GroupCarriers | 3 | 1 | 2 |

```
flat residual:     W*x6 + B*W*x7 = B*W*x6' + B^2*W*x7'
grouped residual:  C*W = B*C'*W
coarse target:     dZ + B*2 EXP (64*x9)*C_{k+1} = 2 EXP (64*x9)*C_k + dS
```

Five-configuration table (`madd`, known target, so engineering not independent evidence):

| id | outcome | atoms | providers | monomials | human facts |
|---|---|---:|---:|---:|---:|
| A flat | `Obstruction` (`W*x6`, `W*x7`, `W*x6'`, `W*x7'`) | 5 | 2 | 4 | 0 |
| B coarse + static | `Candidate` | 3 | 1 | 2 | 1 |
| C coarse + inverse | `Candidate` (generator `C_k*W`) | 3 | 1 | 2 | 0 |
| D coarse + bank | `Candidate`, exact shape match equal to C | 3 | 1 | 2 | 1 |
| E multiresolution | `NotRun` (one observation per resolution) | — | — | — | — |

Family table: `add` derived (forward telescoping), `madd` derived, column-wise `mul` refused
(`AmbiguousCarryWriter`), `cmadd` and Montgomery `not available`. **No transfer claim.**

## Verified by the orchestrator

- Full `cargo test --offline` (cap 12 G, `mem_guard` allow): 126 test binaries report `ok`; no
  `FAILED`, no panic, no compile error.
- `xcii192` 8, `xcii193` 9, `xcii194` 6, `xcii195` 6, `xcii196` 8 — each re-run here.
- Six regression anchors re-emitted here and byte-identical: `fec6d538…` arm add,
  `74f29f03…` arm sub, `04a6a56e…` x86 add, `674d3ed9…` x86 sub, `9e5fe2d5…` x86 win add,
  `035e1634…` x86 win sub.

## Honest limits recorded

- `GhostExponents` coarsening over a present symbolic weight is `Unsupported`: the typed form is
  one `WeightedAtom`, not `W*X`, so `W` must be admitted at decode time. Recorded, not fabricated.
- The e-graph performs **only definitional unions**; no general congruence closure.
- Bank precision has **not** been measured; the pre-registration (`research/experiments/coarsening-precision.md`)
  says so, and the bank tests are synthetic.
- Configuration **E** (the decisive D-vs-E temporal test) is `NotRun`; the claim that drift/slew
  adds information is therefore untested.
- Peak memory per configuration is process-level only, not attributable per arm.
- `ADCX` is not separately lifted; the cross-ISA test is `ADCS` vs `ADC`.
- Coverage stays **253/898**; the `madd` capture is still `Residual` at 5 inner goals; no evaluator
  was run.

## What this intake changes, and what it does not

It implements the coarsening layer the review asked for: exact, evidence-preserving, with an
explicit refusal when a coarse zero hides a nonzero fine residual. It does **not** establish that
coarsening improves discovery over the flat solver beyond the single measured table, and it does
not close the `madd` proof. The next result remains the inner-loop closure (T11.40.8).
