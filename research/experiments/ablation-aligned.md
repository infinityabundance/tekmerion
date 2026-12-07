# The target-aligned ablation: one conservation relation, eight configurations (XCII.231)

**Status: XCII.217 deconfounded the 2×2×2 but left the arms answering different
relations. This experiment fixes a single target — the outer back-edge
conservation relation — asks every arm that target, and records whether each arm
yields a certificate for it. The full arm (difference + ghost + degree 2) is the
only arm that yields a certificate. The pre-store arms cannot represent the
target at all (the weighted sum `S_k` is absent from their facts), and the
difference arms without `W` or without a degree-2 key report `Unsupported`.
Nothing here runs the kernel; a `Candidate` is a proposal.**

## 1. Why this experiment

`research/experiments/ablation-2x2x2.md` (XCII.217) removed the frame-form
confound, but the reviewer's follow-up item 2 finds a second flaw: **the arms do
not share a target**. The four pre-store arms return `Candidate{Decomposition}` —
they solve the remainder split `Z_k = B^k*z_k + R`. The difference arm with
ghost and monomials returns `Candidate{ResidualMonomial}` — the carry potential
`C_k*W`. A table of those outcomes compares answers to two different questions.

This experiment asks one question of all eight configurations:

> Does this configuration yield a certificate for the **outer back-edge
> conservation relation**?

## 2. Pre-registration (the design, fixed before the run)

### 2.1 The one target

The outer back-edge conservation relation is

```text
Z' + B^(i+1)*C' = c + S'
```

equivalently `Z + W*C − S = c` across the back edge. The discovery runs on the
exact pre-state `LinearEquation` the frame discovery already uses as its target,

```text
F = Z_k − S_k          (recorded as `Z_k = S_k` by the renderer)
```

and a **certificate for the target** is a correction `G` with

```text
D_T (F − G) = 0.
```

The corrected form `F − G` is the conservation invariant (for the full arm,
`Z_k + C_k*W − S_k`). Every arm records the same `target: LinearEquation`; the
runner and the tests assert `same_as` across all eight. This target is the exact
`LinearEquation` the difference discovery uses: the difference runner checks
`madd_frame(outer, inner).target.same_as(target)` before it runs, so the shared
target cannot drift from the discovery's own.

The target is *not* relation (1): its support is `{Z_k, S_k}`, with no positional
weighted atom `B^k*z_k` and no deleted complement `R`. Test
`the_target_is_the_back_edge_conservation` pins that.

### 2.2 The eight configurations

The three levers are the XCII.217 ones.

| lever | value 0 | value 1 |
|---|---|---|
| **frame form** | pre-store split, relation (1) `Z_k = B^k*z_k + R` | frame as a difference, `Z' = Z + W*z_new − W*z_old` |
| **ghost `W`** | off | on |
| **monomial keys** | degree 1 | degree 2 |

The **representation** each form uses to answer the target:

| frame form | representation | call |
|---|---|---|
| difference | the frame system (ghost step, frame difference, recurrence, per-pass step) | `FrameSystem::discover_with(target, budget, config)`; the exact solve is `solve_complete`, the solver `ExactInverseTelescoper::discover_with_report` wraps |
| pre-store split | relation (1) and the whole-array decode as admitted facts, over the decoded inner-summary transition | `ExactInverseTelescoper::discover_with_report(transition, target-with-pre-store-facts, pre-store basis, budget)` |

The frame system is a multi-fact reduction; it is the representation the
difference form needs, and `FrameSystem::discover_with` is exactly the XCII.179
solver under `DiscoveryConfig`. The pre-store form is the `ArithmeticRelation` /
`AdmissibleBasis` representation the exact inverse telescoper consumes. Both
record a `SolveReport` (status/path) when a solve runs.

The exact inverse telescoper takes no `DiscoveryConfig`. For the pre-store
representation the ghost and monomial levers are therefore structurally inert:
the four pre-store arms return the same obstruction regardless of the bit
(measured in §3). The difference representation is the one that consumes the
config (`exponential_ghost`, `max_degree`).

If a representation cannot state the target, the arm must say so — it must not
answer the remainder split and call it an answer. The pre-store representation
turns out to be exactly that case.

### 2.3 Frozen input and budget

Every arm is built from the **same** `decoded_madd_relations` of the real decoded
ARM `bignum_madd` (`arm/generic/bignum_madd.S`), through
`compose_body → sum_over_bound → OuterLoopContract::from_decoded → compose_outer`.
The shared decoded-relation fingerprint is recorded on every arm by
`AblationArm::input`; the tests assert it is identical. Every arm runs at
`SearchBudget { max_steps: 4096 }`, recorded as `AblationArm::budget`.

### 2.4 The verdict vocabulary

Recorded per arm as `AblationArm::stance` and `AblationArm::yields_certificate`:

| stance | meaning |
|---|---|
| `CertificateOfTarget` | the arm found a correction `G` with `D_T(F − G) = 0` for the shared target |
| `NoCertificate` | the arm asked the target and found none (obstruction, unsupported lever, exhausted budget) |
| `NotTheTarget` | the arm's recorded outcome answers a different relation (the remainder split); never counted |

### 2.5 Predictions (stated before the run; not results)

- The full arm (difference, ghost, degree 2) should yield a certificate with
  generator `C_k*W` and invariant `Z_k + C_k*W − S_k`.
- The difference arms without `W` should be `Unsupported` (the frame is defined
  from the ghost).
- The difference arm with `W` but degree 1 should be `Unsupported` (the degree-2
  key `C_{k+1}*W` is refused, not projected).
- **Prediction, not an assumption:** the pre-store representation cannot state
  `S_k`, so all four pre-store arms should fail to answer the target. Whether it
  is an obstruction or an unsupported refusal is decided by the run and recorded.

## 3. The eight arms, measured

`budget = 4096` on every arm; the shared target is `Z_k = S_k` on every arm.
Outcome, status and path are verbatim from the engine. `W*C` abbreviates the
rendered monomial `C_k*W`; `C_{k+1}*W` is the post-carry monomial.

| # | frame form | ghost | monomials | outcome | status / path | yields certificate | residual directions | generators | counts (a/p/m) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | pre-store split | off | 1 | `Obstruction` | `ProvenInconsistent` / `GreedyThenBareiss` | no | `Z_k`, `S_k` | — | 2/2/2 |
| 2 | pre-store split | off | 2 | `Obstruction` | `ProvenInconsistent` / `GreedyThenBareiss` | no | `Z_k`, `S_k` | — | 2/2/2 |
| 3 | pre-store split | on | 1 | `Obstruction` | `ProvenInconsistent` / `GreedyThenBareiss` | no | `Z_k`, `S_k` | — | 2/2/2 |
| 4 | pre-store split | on | 2 | `Obstruction` | `ProvenInconsistent` / `GreedyThenBareiss` | no | `Z_k`, `S_k` | — | 2/2/2 |
| 5 | frame difference | off | 1 | `Unsupported` | — | no | `Z_k`, `S_k` | — | 2/4/0 |
| 6 | frame difference | off | 2 | `Unsupported` | — | no | `Z_k`, `S_k` | — | 2/4/0 |
| 7 | frame difference | on | 1 | `Unsupported` | — | no | `C_{k+1}*W`, `C_k*W` | — | 2/4/0 |
| 8 | frame difference | on | 2 | `Candidate{ResidualMonomial}` | `Solved` / `Greedy` | **yes** | `C_{k+1}*W`, `C_k*W` | `C_k*W` | 2/4/1 |

The reasons, verbatim:

```text
# arms 1-4 (pre-store split)
the pre-store facts (relation (1) and the decode) do not span the back-edge conservation relation; missing {S_k}

# arms 5 and 6 (difference, ghost off)
the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe

# arm 7 (difference, ghost on, degree 1)
max_degree = 1 does not admit the degree-2 monomial `C_{k+1}*W`; the run is Unsupported rather than projecting it
```

The pre-store arms' `providers` are the two admitted facts on every arm:

```text
pre-store partition: Z_k = B^k*z_k + R
pre-store decode: Z_k = Σ B^j*z_j
```

The full arm's `providers` (frame facts), generators, monomial key and
certificate:

```text
derived defines W'
derived defines Z_{k+1}
derived defines S_{k+1}
derived defines x1[x9]'
generators: ["C_k*W"]        monomials: ["C_k*W (degree 2)"]
certificate (invariant): [("Z_k", "1"), ("S_k", "-1"), ("C_k*W", "1")]
```

The invariant is `Z_k + C_k*W − S_k`, the conservation relation; the discovered
potential is `−C_k*W`.

### 3.1 The other question, kept on the record

The XCII.217 natural runner is retained. Its four pre-store arms still return
`Candidate{Decomposition}` for the remainder split — and are now recorded with
`stance = NotTheTarget` and `yields_certificate = false`. The aligned runner never
counts them. This is exactly the fault the reviewer named, kept visible rather
than deleted.

## 4. What the table says about `W` (the actual result)

1. **No arm without `W` yields a certificate for the target.** The two difference
   arms with the ghost off are `Unsupported`: the frame system is defined from
   the ghost. The four pre-store arms obstruct even with the ghost bit on (arms
   3 and 4), because the pre-store facts name `Z_k`, not the weighted sum `S_k`.
2. **The single certificate is arm 8.** The full arm finds `G = −C_k*W` and
   certifies `D_T(Z_k + C_k*W − S_k) = 0`.
3. **`W` is necessary for the target within the difference representation, and
   the degree-2 key is necessary with it.** Arm 7 has `W` but degree 1 and is
   `Unsupported`. So on this input the certificate needs *both* the ghost and a
   degree-2 monomial key.
4. **The frame form and the ghost are not interchangeable.** The pre-store arms
   with the ghost on still do not answer the target: the ghost alone does not
   make the weighted sum `S_k` available to the pre-store representation. The
   frame difference is what makes the target representable.

The scoped statement is therefore: **on the decoded `madd` input, `W` is
necessary for a certificate of the outer back-edge conservation relation under
the difference representation; no measured arm without `W` produces one.** The
pre-store representation cannot state the target at all, so it neither supplies
a counterexample nor supports the claim that `W` is unnecessary.

### 4a. The publishable claim (T11.46.7.1, XCII.250)

Stated for citation, the claim is about **expressibility and solvability**, not
mathematical necessity:

> In this engine, the exponential ghost `W` makes the position-weighted target
> (`Z_k = S_k`, the outer back-edge conservation relation) **expressible at all**
> in the difference representation, and the degree-2 monomial key makes it
> **solvable**. The pre-store arms cannot state the weighted sum `S_k` with or
> without `W`, so they are not evidence that `W` is unnecessary; they are
> representations that cannot express the question.

This is deliberately weaker than "`W` is mathematically necessary". It does not
depend on beating a comparator that cannot state the target, and it does not
assert that no other representation could certify the target without `W`. The
next comparison must be against an **alternative representation that can express
the same relationships**, and it must be run at matched budget; until then the
result is a capability difference between the eight implemented configurations,
not a statement about the mathematical necessity of exponential ghosts or the
superiority of DSFB over competing invariant-synthesis methods.

## 5. What this does and does not establish

- It establishes that the eight XCII.217 configurations, asked one target, yield
  exactly one certificate (the full arm) and that the pre-store representation
  cannot represent the target.
- It does **not** run the kernel. The full arm is a proposal; there is no HOL
  verdict, no evaluator `OK`, and no ledger change.
- It does **not** prove that no other representation could certify the target
  without `W`. The necessity claim is scoped to the supplied representations.
- The `W*C` term is Harrison's line-128 term (contamination note T11.39.10): the
  `madd` case validates the mechanism and is not blind evidence.
- The pre-store arms' zero defect is *not* a certificate: the pre-store
  transition does not version `Z_k`/`S_k`, so `D_T(F)` is trivially zero. The arm
  supplies the pre-store facts so the decomposition path reports the missing
  `S_k` instead of a false zero; the runner classifies a bare decomposition as
  `NotTheTarget`, never a certificate.

## 6. Reproduction

```
tools/cap.sh 12G -- cargo test --offline --test xcii231_ablation_aligned -- --nocapture --test-threads=1
```

The six tests and the verbatim per-arm output are transcribed in
`research/receipts/xcii231-ablation-aligned.md`.
