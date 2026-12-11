# XCII.499 — declared capability prerequisite hypergraph

- **Generated file.** `research/assessments/xcii472-capability-hypergraph.json` and this document are emitted by the scheduler; neither is hand-edited.
- **Label.** `declared_prerequisite_hypergraph`. The prerequisite edges are **declared**, not measured; this is a hypothesis about what each capability requires, not a causal graph.
- **Status.** Advisory only. It changes no coverage, admits no proof, and infers zero impossibilities. The priors in the score ranking remain **uncalibrated**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py --hypergraph
```

Content hash of `research/assessments/xcii472-capability-hypergraph.json`:

```
sha256(research/assessments/xcii472-capability-hypergraph.json) = adc38e6278c49006e344b12d38b9e3bc465521afd13aed6336d242a7409f5e26
```

## 1. Declared prerequisite edges

Each edge is a directed declaration: the *dependent* capability requires the *prerequisite* capability. 11 edge(s) across 12 capabilities; 5 capabilit(ies) declare no prerequisite.

| prerequisite | dependent | kind |
|---|---|---|
| `bignum-multiplication-and-squaring` | `polynomial-and-lattice-arithmetic` | declared_prerequisite |
| `certified-quotient-witness-synthesis` | `fixed-modulus-reduction` | declared_prerequisite |
| `certified-quotient-witness-synthesis` | `modular-inversion-and-exponentiation` | declared_prerequisite |
| `certified-quotient-witness-synthesis` | `montgomery-arithmetic` | declared_prerequisite |
| `fixed-modulus-reduction` | `elliptic-curve-group-operations` | declared_prerequisite |
| `fixed-modulus-reduction` | `modular-inversion-and-exponentiation` | declared_prerequisite |
| `fixed-modulus-reduction` | `montgomery-arithmetic` | declared_prerequisite |
| `fixed-modulus-reduction` | `prime-field-scalar-multiplication` | declared_prerequisite |
| `fixed-modulus-reduction` | `square-root-and-quadratic-residue` | declared_prerequisite |
| `modular-inversion-and-exponentiation` | `square-root-and-quadratic-residue` | declared_prerequisite |
| `prime-field-scalar-multiplication` | `elliptic-curve-group-operations` | declared_prerequisite |

Capabilities with no declared prerequisite: `bignum-multiplication-and-squaring`, `bitfield-scan-and-selection`, `certified-quotient-witness-synthesis`, `constant-time-conditional-arithmetic`, `symmetric-cryptographic-permutations`.

## 2. Shared leverage per capability

Primary `R` is the capability's own blocked task count. *Shared leverage* is every task in the capability and in every capability that requires it directly or transitively through the declared edges. Leverage sets overlap, so they do not sum to a total; the primary task total across capabilities is **641** (all of them, disjoint).

| capability | primary R | declared prerequisites | direct dependents | transitive dependents | shared leverage tasks | leverage families | leverage archs |
|---|---:|---|---:|---:|---:|---:|---:|
| `certified-quotient-witness-synthesis` | 12 | — | 3 | 6 | 504 | 82 | 2 |
| `fixed-modulus-reduction` | 59 | `certified-quotient-witness-synthesis` | 5 | 5 | 492 | 79 | 2 |
| `prime-field-scalar-multiplication` | 20 | `fixed-modulus-reduction` | 1 | 1 | 217 | 58 | 2 |
| `elliptic-curve-group-operations` | 197 | `fixed-modulus-reduction`, `prime-field-scalar-multiplication` | 0 | 0 | 197 | 45 | 2 |
| `montgomery-arithmetic` | 136 | `certified-quotient-witness-synthesis`, `fixed-modulus-reduction` | 0 | 0 | 136 | 12 | 2 |
| `bignum-multiplication-and-squaring` | 52 | — | 1 | 1 | 96 | 34 | 2 |
| `modular-inversion-and-exponentiation` | 56 | `certified-quotient-witness-synthesis`, `fixed-modulus-reduction` | 1 | 1 | 80 | 7 | 2 |
| `polynomial-and-lattice-arithmetic` | 44 | `bignum-multiplication-and-squaring` | 0 | 0 | 44 | 22 | 2 |
| `square-root-and-quadratic-residue` | 24 | `fixed-modulus-reduction`, `modular-inversion-and-exponentiation` | 0 | 0 | 24 | 2 | 2 |
| `symmetric-cryptographic-permutations` | 23 | — | 0 | 0 | 23 | 9 | 2 |
| `constant-time-conditional-arithmetic` | 12 | — | 0 | 0 | 12 | 4 | 2 |
| `bitfield-scan-and-selection` | 6 | — | 0 | 0 | 6 | 1 | 2 |

## 3. Primary ranking (existing, unchanged)

This is the existing capability ranking by score `S`; the hypergraph does not replace it. It is reproduced here only for comparison.

| rank | capability | primary R | score |
|---:|---|---:|---:|
| 1 | `elliptic-curve-group-operations` | 197 | 62054.999938 |
| 2 | `montgomery-arithmetic` | 136 | 21215.999979 |
| 3 | `bignum-multiplication-and-squaring` | 52 | 3743.999996 |
| 4 | `fixed-modulus-reduction` | 59 | 3067.999997 |
| 5 | `polynomial-and-lattice-arithmetic` | 44 | 1935.999998 |
| 6 | `modular-inversion-and-exponentiation` | 56 | 1679.999998 |
| 7 | `symmetric-cryptographic-permutations` | 23 | 414.000000 |
| 8 | `prime-field-scalar-multiplication` | 20 | 260.000000 |
| 9 | `certified-quotient-witness-synthesis` | 12 | 192.000000 |
| 10 | `constant-time-conditional-arithmetic` | 12 | 192.000000 |
| 11 | `square-root-and-quadratic-residue` | 24 | 96.000000 |
| 12 | `bitfield-scan-and-selection` | 6 | 18.000000 |

## 4. Primary count ranking

Ordered by the capability's own blocked task count (primary `R`).

| rank | capability | primary R |
|---:|---|---:|
| 1 | `elliptic-curve-group-operations` | 197 |
| 2 | `montgomery-arithmetic` | 136 |
| 3 | `fixed-modulus-reduction` | 59 |
| 4 | `modular-inversion-and-exponentiation` | 56 |
| 5 | `bignum-multiplication-and-squaring` | 52 |
| 6 | `polynomial-and-lattice-arithmetic` | 44 |
| 7 | `square-root-and-quadratic-residue` | 24 |
| 8 | `symmetric-cryptographic-permutations` | 23 |
| 9 | `prime-field-scalar-multiplication` | 20 |
| 10 | `certified-quotient-witness-synthesis` | 12 |
| 11 | `constant-time-conditional-arithmetic` | 12 |
| 12 | `bitfield-scan-and-selection` | 6 |

## 5. Shared-leverage ranking (transitive)

Ordered by shared-leverage tasks through the declared prerequisite edges. This ranking is labelled separately from the primary ranking.

| rank | capability | shared leverage tasks | primary R | transitive dependents |
|---:|---|---:|---:|---:|
| 1 | `certified-quotient-witness-synthesis` | 504 | 12 | 6 |
| 2 | `fixed-modulus-reduction` | 492 | 59 | 5 |
| 3 | `prime-field-scalar-multiplication` | 217 | 20 | 1 |
| 4 | `elliptic-curve-group-operations` | 197 | 197 | 0 |
| 5 | `montgomery-arithmetic` | 136 | 136 | 0 |
| 6 | `bignum-multiplication-and-squaring` | 96 | 52 | 1 |
| 7 | `modular-inversion-and-exponentiation` | 80 | 56 | 1 |
| 8 | `polynomial-and-lattice-arithmetic` | 44 | 44 | 0 |
| 9 | `square-root-and-quadratic-residue` | 24 | 24 | 0 |
| 10 | `symmetric-cryptographic-permutations` | 23 | 23 | 0 |
| 11 | `constant-time-conditional-arithmetic` | 12 | 12 | 0 |
| 12 | `bitfield-scan-and-selection` | 6 | 6 | 0 |

Top shared leverage: `certified-quotient-witness-synthesis` with **504** tasks (declared, not measured).

## 6. Counts

| Quantity | Value |
|---|---:|
| Capabilities | 12 |
| Declared prerequisite edges | 11 |
| Capabilities without prerequisites | 5 |
| Primary task total | 641 |
| Top shared-leverage tasks | 504 |

## 7. Boundary

The prerequisite map is **declared**, not measured: it is a reviewable hypothesis, not a causal graph, and no experiment establishes an edge. Shared leverage is a property of the declaration, not of the code. The score ranking's `P`, `C`, `V` and `eps` remain **uncalibrated priors**. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.
