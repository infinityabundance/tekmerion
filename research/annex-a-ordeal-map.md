# Annex A — Ordeal superset map (XI.A.0)

**Status: draft.** This maps each regime in `06-TNPS-CHARTER.md` §2 to at least one Ordeal clause
(O1–O14) and records whether a **firing control** exists — i.e. a test or build step that fails
when the clause is violated. "Absent" means the clause is prose only. Per XI.A.0, every clause is
supposed to carry a planted defect its check catches on every build; that is **not** yet true.

## Regime → clause map

| Regime | Requirement it supplies | Ordeal clause(s) | Firing control | Status |
|---|---|---|---|---|
| **DO-330** | tool qualification objectives | O7 (toolchain), O11 (review), O14 (longevity) | none | **absent** |
| **DO-333** | formal-methods supplement: proofs as evidence | O2 (derivation), O4 (context closure) | axiom-stamp test (`ix57`); no empty-kernel re-check | **partial** |
| **DO-178C** | software life-cycle objectives | not applicable to a proof-producing tool except through DO-330; recorded, not claimed | — | **n/a (justified)** |
| **NASA-STD-8739.8B / 8739.8C (draft)** | software assurance | O1 (statement fidelity), O11 | none | **absent** |
| **ECSS-E-ST-40C / Q-ST-80C** | space-software assurance | O7, O14 | none | **absent** |
| **Common Criteria EAL7** | formally verified design | O3 (logical diversity), O7 | none | **absent** |
| **ARP4754B** | systems-context assurance | outside the tool boundary; recorded only | — | **n/a (justified)** |
| **Candle / CakeML / CakeLPR / CakePB** | verified checker / kernel to machine code | O2.3 (a checker verified to machine code) | none; `cake_lpr` is absent | **absent** |
| **seL4 / CompCert** | machine-checked binary correctness / compiler semantics | O5 (artifact binding), O6 (machine-model validity) | digest and revocation tests (`src/lib.rs`, `src/proofs.rs`); no vendor model | **partial** |
| **OpenTheory / Dedukti** | proof export and cross-kernel translation | O3, O14.1 (plain versioned text) | `08-TNPS-SEMANTICS.md` v0.1; no translator | **partial** |
| **SLSA / in-toto / Sigstore** | supply-chain provenance of the checking program | O7.3 | none | **absent** |
| **NIST SP 800-193 / SSDF** | platform resilience / secure development | O8 (execution integrity), O5 | none | **absent** |
| **GSN community standard** | structured assurance argument | XI.C.6 (defeater ledger) | none | **absent** |
| **CUDA / Compute Sanitizer / GPUVerify / Kontroli** | GPU fault models and device-error handling | O8, IX.28 | none | **absent** |
| **online LRAT checking** | checked refutations at scale | O2.3, O4 | native LRAT checker and 19 tamper cases; not a verified checker | **partial** |
| **s2n-bignum `SOUNDNESS.md` B1** | co-simulation against an independent execution backend | O6.1 | upstream runs it; results are not imported or digest-bound here | **partial** |

## Firing controls that do exist

These are real, run on every build, and fail closed:

| Control | Where | What it catches |
|---|---|---|
| Portability scan | `tests/portability_scan.rs` | `/mnt/`, `/home/`, drive letters in executable/config files |
| Refusal-site mutation, Rust | `src/tools/mutate.rs` | a disabled `refuse!(Rnn, …)` that the suite does not notice (16/16) |
| Refusal-site mutation, lifecycle | `src/tools/mutate_lifecycle.rs` | lifecycle guards (5/5) |
| Refusal-site mutation, parser/guard | `src/tools/mutate_guard.rs` | parser 16/16; Python guard 66/66 non-equivalent |
| Native tamper suite | `tests/native.rs` | 19 malformed/transplanted/ill-typed certificates |
| Freeze verification | `verify_freeze` / `src/tools/freeze.rs` | a freeze whose `tools/` differs from the tagged code |
| Curve-constant check | `research/receipts/bridge/curve_check` | a bridge lemma naming a curve |
| Axiom stamp | `ix57-axiom-stamp*` | an extra axiom in the answer |
| Structural isolation | `tools/isolate_heldout.sh` | held-out proof text reachable in a development checkout |

## What this Annex does and does not establish

- It **does** map every named authority to a clause and state, per row, whether a control exists.
- It **does not** establish the superset claim: several regimes map to clauses whose controls are
  absent, and no clause yet has the "planted defect caught on every build" that XI.A.0 requires.
- It **does not** claim any regime is satisfied. The two `n/a` rows are justified by scope, not by
  compliance.

XI.A.0 is therefore `[~]`: the map exists; the superset-plus-firing-control requirement does not.
