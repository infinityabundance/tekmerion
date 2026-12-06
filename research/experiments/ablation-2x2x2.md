# The deconfounded 2×2×2 ablation for the `madd` discovery (XCII.217)

**Status: the eight arms run on one modern decoded input at one budget and
differ only in the three recorded levers. The full arm (frame difference + ghost
+ monomials) returns the discovered candidate `C_k*W` with potential `−1*C_k*W`.
The four pre-store arms derive relation (1) as a `Decomposition` — including the
two no-ghost arms — so the historical "no ghost ⇒ obstruction" result was a
basis artifact of the old hand-rebuilt probe, not a ghost effect. The four
difference arms without the ghost are `Unsupported` (the frame is defined from
the ghost); the ghost-plus-degree-1 arm is `Unsupported` (a degree-2 key is
refused, not projected). Nothing here runs the kernel; a `Candidate` is a
proposal.**

## 1. Why this experiment

The XCII.187 ablation was a 2×2 over the exponential ghost `W` and the monomial
keys, but its two no-ghost arms did **not** run the modern discovery. They
reconstructed the older pre-store remainder probe over a hand-built basis that
omitted the partition and the decode. Three things therefore varied between the
arms — the frame form, the ghost, and the monomial keys — and on the modern
decoded input the remainder run reports `Candidate`. The reviewer's confound is
correct. This experiment replaces the 2×2 with an explicit **2×2×2**.

## 2. Pre-registration (the design, fixed before the run)

### 2.1 The three levers

| lever | value 0 | value 1 |
|---|---|---|
| **frame form** | pre-store split, relation (1) `Z_k = B^k*z_k + R` | frame as a difference, `Z' = Z + W*z_new − W*z_old` |
| **ghost `W`** | off | on |
| **monomial keys** | degree 1 | degree 2 |

### 2.2 Frozen input and budget

Every arm is built from the **same** `decoded_madd_relations` of the real decoded
ARM `bignum_madd` (`arm/generic/bignum_madd.S`), through
`compose_body → sum_over_bound → OuterLoopContract::from_decoded → compose_outer`.
The shared decoded-relation fingerprint (703 chars) is recorded on every arm by
`AblationArm::input`; the test asserts it is identical across the eight arms.

Every arm runs at `SearchBudget { max_steps: 4096 }`, recorded as
`AblationArm::budget`.

### 2.3 Construction paths (one input, one solver)

| frame form | function |
|---|---|
| pre-store split | `discover_madd_remainder_with(outer, inner, budget, config)` — the modern remainder discovery, exact telescoper, the admitted partition/decode facts |
| frame difference | `madd_frame(outer, inner)` then `FrameSystem::discover_with(target, budget, config)` |

There is no reconstructed probe: the historical probe builder is deleted, and no
arm's construction path names it. The pre-store form is the modern function, so
the remainder split is *derived* rather than obstructed.

### 2.4 Predictions (stated before the run; not results)

- The full arm (difference, ghost on, monomials on) should again return
  `Candidate { ResidualMonomial }` with generator `C_k*W` and potential
  `−1*C_k*W`.
- The difference arm with the ghost but degree 1 should be `Unsupported` (a
  degree-2 key is refused, not projected).
- The difference arms without the ghost should not be able to build a frame and
  should be `Unsupported`.
- **Prediction, not an assumption:** the pre-store arms were *expected* to
  obstruct without `W` on the modern input. The reviewer's note says the modern
  remainder reports `Candidate`; the run decides which is true, and whatever it
  returns is recorded.

## 3. The eight arms, measured

`budget = 4096` on every arm. Outcome verbatim from the engine. `status`/`path`
are the exact solver's when the run exposed one; the modern remainder API does
not return a solve report, so the pre-store arms record `None` (stated, not
guessed). `B^k*z_k` abbreviates the rendered weighted atom
`2 EXP (64 * x9) * x1[x9]`; `R` abbreviates the rendered deleted positional sum
`nsum ({j | j < P} DELETE x9) (\j. 2 EXP (64 * j) * x1[j])`.

| # | frame form | ghost | monomials | outcome | status / path | residual directions | generators |
|---|---|---|---|---|---|---|---|
| 1 | pre-store split | off | 1 | `Candidate { Decomposition }` | — | `Z_k`, `B^k*z_k`, `R` | — |
| 2 | pre-store split | off | 2 | `Candidate { Decomposition }` | — | `Z_k`, `B^k*z_k`, `R` | — |
| 3 | pre-store split | on | 1 | `Candidate { Decomposition }` | — | `Z_k`, `B^k*z_k`, `R` | — |
| 4 | pre-store split | on | 2 | `Candidate { Decomposition }` | — | `Z_k`, `B^k*z_k`, `R` | — |
| 5 | frame difference | off | 1 | `Unsupported` | — | `Z_k`, `S_k` | — |
| 6 | frame difference | off | 2 | `Unsupported` | — | `Z_k`, `S_k` | — |
| 7 | frame difference | on | 1 | `Unsupported` | — | `C_{k+1}*W`, `C_k*W` | — |
| 8 | frame difference | on | 2 | `Candidate { ResidualMonomial }` | `Solved` / `Greedy` | `C_{k+1}*W`, `C_k*W` | `C_k*W` |

The four pre-store arms are identical: the split is a decomposition over the
admitted partition and decode and does **not** consume the ghost or the monomial
keys. Their `providers` are the same two facts on every arm:

```
pre-store partition: Z_k = B^k*z_k + R
pre-store decode: Z_k = Σ B^j*z_j
```

The reasons recorded for the difference arms, verbatim:

```
# arms 5 and 6 (ghost off)
the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe

# arm 7 (ghost on, degree 1)
max_degree = 1 does not admit the degree-2 monomial `C_{k+1}*W`; the run is Unsupported rather than projecting it
```

The full arm's `providers` (the frame facts) and monomial key:

```
derived defines W'
derived defines Z_{k+1}
derived defines S_{k+1}
derived defines x1[x9]'
generators: ["C_k*W"]        monomials: ["C_k*W (degree 2)"]
```

## 4. What the table says about the three old differences

1. **Frame form** is now an explicit lever with two values. Both values run on
   the same `decoded_madd_relations`; neither is a reconstruction. The two forms
   record different residual forms — relation (1)'s atoms `Z_k, B^k*z_k, R`
   versus the difference residual `C_{k+1}*W, C_k*W` — so the lever is
   observable.
2. **Ghost** is now set independently for both forms. It is inert for the
   pre-store split (all four arms derive it) and decisive for the difference
   form (the frame is defined from it, so the no-ghost cells are `Unsupported`).
3. **Monomial keys** are now set independently. They are inert for the
   pre-store split and decisive for the difference form with the ghost (degree 1
   is `Unsupported`; degree 2 yields the candidate).

The old confound — "no ghost" coupled to "old probe" — is gone: the no-ghost
pre-store arms are `Candidate { Decomposition }`, exactly as the reviewer said
the modern remainder would be.

## 5. What this does and does not establish

- It establishes that on the modern decoded input the pre-store split is derived
  with or without `W`, and that the difference form needs both `W` and a
  degree-2 key to produce the correction. This is a statement about the supplied
  representation and basis, not an impossibility proof.
- It does **not** run the kernel. The full arm is a proposal; there is no HOL
  verdict, no evaluator `OK`, and no ledger change.
- The `W*C` term is Harrison's line-128 term (contamination note T11.39.10): the
  `madd` case validates the mechanism and is not blind evidence.
- The pre-store `status`/`path` are `None` because the modern remainder API does
  not return the exact solver's report; that is recorded as an absence, not
  inferred.

## 6. Reproduction

```
tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii217_ablation_deconfounded -- --nocapture --test-threads=1
```

The six tests and their output are transcribed in
`research/receipts/xcii217-ablation.md`.
