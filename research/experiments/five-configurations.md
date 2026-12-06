# Five configurations for the `madd` residual (XCII.195, TODO T11.41.9)

**Status: pre-registration, then results.** The design below — the five
configurations, the frozen budget, the metrics, the D-vs-E decision test, and the
disqualification rule — was fixed in `src/tools/arith_derive/configs.rs` **before**
the `cargo test` run whose output appears in §Results. This section transcribes
that frozen design; no decision rule was changed after the run. (The prose was
written after the run from the frozen code, so this is the design of record, not a
separately timestamped artefact.)

**This is engineering, not independent evidence.** The run is on `madd` only, and
`madd` is a known target whose answer already sits in the trusted corpus
(`research/04-NOVELTY-REGISTER.md` §D.3: Harrison's
`2 EXP (64 * k) * (2 EXP 64 * val(read X7 s) + val(read X6 s))` at
`.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`). No complete
proof acceptance is claimed; every outcome is a proposal or an obstruction.

## Frozen inputs

- **Target.** The real decoded ARM `bignum_madd` inner body (`0x50..0x6c`) in the
  `arm/generic/bignum_madd.S` slice, composed and quantified exactly as the
  existing arithmetic tests do (`compose_body`, `sum_over_bound`,
  `compose_outer`, `decoded_madd_relations`).
- **Budget.** `SearchBudget::new(4096)` — 4096 elimination steps — identical for
  every configuration (A, B, C, D, E). Each result records `budget = 4096`.
- **Library.** The XCII.192–194 constructors exactly as shipped: `coarsen.rs`
  (`CoarseningPlan`, `coarsen`, `CoarseningStep`), `signature.rs` (`SignatureBank`,
  `Fingerprint`, `Observation`), `multiscale.rs` (`trajectory`, `classify_progress`,
  `transport`), `destination.rs` (`measure_madd_levels`,
  `assemble_coarse_conservation`), and the XCII.179 frame discovery
  (`madd_frame`, `discover_madd_correction`). No constructor is modified.
- **Freeze semantics.** Every configuration is a function of `(outer, inner,
  budget)` only. No configuration may read the answer from the trusted corpus, a
  certificate, or a kernel run.
- **Constructors and arity.** The five arms are returned in order A, B, C, D, E;
  each carries its outcome, budget, `atoms`, `providers`, `monomials`,
  `human_interventions`, and an optional `peak_memory_kb`.

## The five configurations

| id | name | residual it acts on | correction rule | supplied facts |
|----|------|--------------------|-----------------|----------------|
| **A** | flat algebraic solver | flat `W*x6 + B*W*x7 - B*W*x6' - B^2*W*x7'` (4 monomials) | exact solver with **no columns** — no coarsening, no generator rule | 0 |
| **B** | coarsening + static inference | grouped `W*C - B*W*C'` (2 monomials) | exact solver against a **supplied** coarse generator `W*C`; no residual-monomial rule | 1 |
| **C** | coarsening + inverse telescoping | grouped `W*C_k - B*W*C_{k+1}` | XCII.179 residual-monomial discovery (`discover_madd_correction`) | 0 |
| **D** | coarsening + signature matching | grouped `W*C - B*W*C'` | retrieve from the XCII.193 `SignatureBank`, seeded with the `madd` coarse shape and C's discovered refinement | 1 |
| **E** | full multiresolution | drift/slew over aligned observations | `trajectory` + `classify_progress` | 0 |

A is the uncoarsened baseline; B supplies the coarse generator statically; C
derives it from the residual support; D retrieves it from the bank; E is the
temporal arm.

## Metrics

1. **Complete proof acceptance.** None is claimed and none is measured. A
   `ConfigurationOutcome::Candidate` is a proposal; the kernel is the only judge.
2. **Total computation.** The frozen `budget` (4096 `max_steps`) is recorded on
   every arm. No separate wall-clock or step-count claim is made beyond the
   fields each arm reports.
3. **Peak memory.** `peak_memory_kb` is `None` for every arm. The arms share one
   process, so a per-arm high-water mark cannot be attributed without inventing a
   number; the process-level cap sample is recorded in the receipt instead.
4. **Cross-family transfer.** Not measured here: this run is a single routine
   (`madd`). No transfer claim is made.
5. **Human interventions.** The count of target-specific facts the harness
   *supplied* rather than derived. A and C derive everything (0); B supplies the
   coarse generator `W*C` (1); D supplies the seeded fingerprint's refinement (1);
   E does not run (0).

## The D-vs-E decision test (decisive temporal comparison)

D is the **non-temporal** signature arm; E is the **temporal** multiresolution
arm. E is credited with a temporal signal **iff all three hold**:

1. E produces at least **two aligned observations** at one resolution;
2. `trajectory` computes exact drift/slew for them (it refuses a mixed-resolution
   slice with `IncomparableResolutions`);
3. `classify_progress` reports a `Progress { local, global }` classification
   that is not fabricated.

If E cannot produce two aligned observations, E is `NotRun`: the temporal
comparison is **deferred**, and neither arm is credited with a temporal advantage
it did not demonstrate. D is never read as evidence for a temporal effect, and E
is never read as evidence when it did not run.

## Disqualification rule

Every configuration is disqualified if it reports a **candidate** while its coarse
residual is zero and its fine detail is non-zero:

```text
disqualify_on_coarse_zero(results) = Err  iff  ∃ r: r.is_candidate()
                                                 ∧ r.coarse.is_zero()
                                                 ∧ ¬r.detail.is_zero()
```

This is the `(q, -q)` / `C = [1 1]` cancellation: the coarse projection dropped
the residual, so a candidate built on it is empty. The adversarial suite
(`adversarial_cases`, `must_refuse`) pins the four shapes that must always refuse:
the `(q, -q)` cancellation, a two-word carry whose errors cancel in the coarse
sum, a memory partition whose affected and unaffected terms cancel, and a
loop-exit-only discrepancy.

## Results (appended after the run)

Produced by `cargo test --offline --test xcii195_configs -- --nocapture`.
All six behaviours pass. Actual outcomes:

| id | outcome | budget | atoms | providers | monomials | human interventions |
|----|---------|-------:|------:|----------:|----------:|--------------------:|
| A | `Obstruction { ["W*x6", "W*x7", "W*x6'", "W*x7'"] }` | 4096 | 5 | 2 | 4 | 0 |
| B | `Candidate` — supplied `W*C`, coefficient `-1`, potential `-1*C*W` | 4096 | 3 | 1 | 2 | 1 |
| C | `Candidate` — generators `[C_k*W]`, potential `[-1*C_k*W]` | 4096 | 3 | 1 | 2 | 0 |
| D | `Candidate` — retrieved `UnmatchedWeightedBoundary` at `GroupCarriers`, exact shape match `true`, equals C's refinement `[-1*C_k*W]` | 4096 | 3 | 1 | 2 | 1 |
| E | `NotRun` — no two aligned observations at one resolution | 4096 | 0 | 0 | 0 | 0 |

Interpretation, stated conservatively:

- **A vs C.** A, with no coarsening and no generator rule, obstructs on all four
  flat monomials. C, on the grouped residual, returns the residual-monomial
  candidate `-W*C_k`. The difference is the coarsening (4 → 2 monomials) plus the
  generator rule, not the solver.
- **B vs C.** B reaches the same potential (`-W*C`, up to atom naming) but only
  by being handed the generator; C derives it. This is the measured cost of
  removing the residual-monomial rule: one human intervention.
- **D vs C.** D's bank retrieves exactly C's discovered refinement from the real
  coarse shape (`exact_shape_match = true`). The bank is seeded with the answer,
  so this is a **retrieval-fidelity** check — the shape key recovers the stored
  refinement under a different atom spelling — **not independent discovery**.
  Class choice: the brief names `WholeArrayWithLocalWrite` /
  `UnmatchedWeightedBoundary`. The `madd` frame residual is a weighted-boundary
  shape (`W*C - B*W*C'`), so the class whose representative matches it is
  `UnmatchedWeightedBoundary`; `WholeArrayWithLocalWrite` is the
  destination-partition class (`Z - z`), whose shape key differs and would not
  retrieve this observation. Seeding a `WholeArrayWithLocalWrite` entry with the
  weighted shape would mislabel the class, so the bank is seeded with
  `UnmatchedWeightedBoundary`.
- **E.** `NotRun`. The single decoded frame gives one observation per resolution,
  and `trajectory` refuses a mixed-resolution slice. No drift/slew is computed and
  no trajectory is fabricated. The decisive D-vs-E temporal comparison is
  therefore **not decided** on `madd`; see the decision test above.
- **Disqualification.** `disqualify_on_coarse_zero` returns `Ok` on the real run
  (every candidate has a non-zero coarse residual and zero detail) and `Err` on an
  injected candidate with coarse zero and non-zero detail.

Because the target is known, none of this is independent evidence for the
contribution hypothesis. It records what the mechanism does on a routine whose
answer was already trusted.
