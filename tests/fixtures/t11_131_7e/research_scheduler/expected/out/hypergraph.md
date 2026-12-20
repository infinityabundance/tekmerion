# XCII.499 — declared capability prerequisite hypergraph

- **Generated file.** `out/hypergraph.json` and this document are emitted by the scheduler; neither is hand-edited.
- **Label.** `declared_prerequisite_hypergraph`. The prerequisite edges are **declared**, not measured; this is a hypothesis about what each capability requires, not a causal graph.
- **Status.** Advisory only. It changes no coverage, admits no proof, and infers zero impossibilities. The priors in the score ranking remain **uncalibrated**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py --hypergraph
```

Content hash of `out/hypergraph.json`:

```
sha256(out/hypergraph.json) = 773af2c3671de86763d9adc40d1cc5db4b5edad76a5473306b23ddf8950e008c
```

## 1. Declared prerequisite edges

Each edge is a directed declaration: the *dependent* capability requires the *prerequisite* capability. 1 edge(s) across 2 capabilities; 1 capabilit(ies) declare no prerequisite.

| prerequisite | dependent | kind |
|---|---|---|
| `alpha` | `beta` | declared_prerequisite |

Capabilities with no declared prerequisite: `alpha`.

## 2. Shared leverage per capability

Primary `R` is the capability's own blocked task count. *Shared leverage* is every task in the capability and in every capability that requires it directly or transitively through the declared edges. Leverage sets overlap, so they do not sum to a total; the primary task total across capabilities is **3** (all of them, disjoint).

| capability | primary R | declared prerequisites | direct dependents | transitive dependents | shared leverage tasks | leverage families | leverage archs |
|---|---:|---|---:|---:|---:|---:|---:|
| `alpha` | 2 | — | 1 | 1 | 3 | 2 | 2 |
| `beta` | 1 | `alpha` | 0 | 0 | 1 | 1 | 1 |

## 3. Primary ranking (existing, unchanged)

This is the existing capability ranking by score `S`; the hypergraph does not replace it. It is reproduced here only for comparison.

| rank | capability | primary R | score |
|---:|---|---:|---:|
| 1 | `alpha` | 2 | 2.133333 |
| 2 | `beta` | 1 | 0.266667 |

## 4. Primary count ranking

Ordered by the capability's own blocked task count (primary `R`).

| rank | capability | primary R |
|---:|---|---:|
| 1 | `alpha` | 2 |
| 2 | `beta` | 1 |

## 5. Shared-leverage ranking (transitive)

Ordered by shared-leverage tasks through the declared prerequisite edges. This ranking is labelled separately from the primary ranking.

| rank | capability | shared leverage tasks | primary R | transitive dependents |
|---:|---|---:|---:|---:|
| 1 | `alpha` | 3 | 2 | 1 |
| 2 | `beta` | 1 | 1 | 0 |

Top shared leverage: `alpha` with **3** tasks (declared, not measured).

## 6. Counts

| Quantity | Value |
|---|---:|
| Capabilities | 2 |
| Declared prerequisite edges | 1 |
| Capabilities without prerequisites | 1 |
| Primary task total | 3 |
| Top shared-leverage tasks | 3 |

## 7. Boundary

The prerequisite map is **declared**, not measured: it is a reviewable hypothesis, not a causal graph, and no experiment establishes an edge. Shared leverage is a property of the declaration, not of the code. The score ranking's `P`, `C`, `V` and `eps` remain **uncalibrated priors**. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.
