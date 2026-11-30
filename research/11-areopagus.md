# 11 — Areopagus status (XI.C.1–C.10)

The court that administers the Ordeal. This document records what exists, what is a code task and
what requires institutions, people or hardware. It does not claim any item is satisfied.

- **Date:** 2026-11-30
- **Companions:** `annex-a-ordeal-map.md`, `receipts/ordeal-triage.md`, `defeater-ledger.json`.

## Status

| Item | What it requires | Status | Blocker |
|---|---|---|---|
| **C.1** Certification Theorem `Cert(T)` | a second theorem per result, hypotheses = residual trust assumptions | **gap** | no certified `T`; the second theorem does not exist |
| **C.2** Quantified residual risk | the Littlewood–Rushby bound with published evidence per factor | **gap** | factors unmeasured; no bare number will be published |
| **C.3** Measured diversity | pairwise coincident-failure matrix across judges | **partial** | native checker and `reference` oracle agree on 10 generated certificates and reject the same 18 of 19 mutations (one benign reordering accepted by both) — `ix43-tcb.md`; HOL Light is a third judge only for the 19-case suite; no full pairwise matrix |
| **C.4** Checker appliance | verified processor + compiler, two foundries, air-gapped | **gap** | hardware fabrication; not available |
| **C.5** Statement tribunal | dual formalisation, intent records, independent red cell | **gap** | needs people |
| **C.6** Defeater ledger | every claim carries its open defeaters | **implemented** | `research/defeater-ledger.json` + `tests/defeater_ledger.rs`; 9 entries, 8 open, 1 eliminated with a receipt |
| **C.7** Proof Safety Board | global registry of soundness incidents | **gap** | an institution, not a repository |
| **C.8** False-theorem heartbeat | a continuous stream of known-false theorems every judge rejects | **partial** | the native 19-case tamper suite is a standing known-bad set; there is no *continuous* stream and no halt-all-certification policy |
| **C.9** Two-person integrity | quorum of independent custodians with independent keys | **gap** | needs people and key custody |
| **C.10** Recompute the risk bound | at every lineage re-check, archived | **gap** | depends on C.2 and O20 |

## C.3 — what the existing diversity evidence actually is

From `research/receipts/ix43-tcb.md`:

- 10 generated certificates agreed between the native checker and the independent test oracle;
- 19 mutations: 18 rejected by both, 1 benign reordering accepted by both;
- 500 term round-trips, 2,000 fuzz inputs, 1,000 bit-flip mutations, no panic.

That is a **two-judge** agreement/rejection table for the native logic, not a pairwise matrix over
independent judges with different logics, execution technologies and architectures. In particular,
the oracle is explicitly a test-only second opinion, not a second product (IX.17). C.3 is
therefore `[~]`: the first cell of the matrix exists; the matrix does not.

## C.6 — the ledger's rule

`research/defeater-ledger.json` carries, per assurance claim, the **strongest unrefuted defeater**.
An `eliminated` defeater must name the receipt that eliminates it (`tests/defeater_ledger.rs`
enforces the path form). The validator also refuses a ledger with no open defeater, because an
assurance case with nothing open is not credible.

Current shape: **9 entries, 8 open, 1 eliminated.** The eliminated one is the portability scan's
documented exclusion of `tests/fixtures` and `research`, which is eliminated by
`xi0d-portability-scan.md`.

## What this document does not say

It does not say the Areopagus exists. It says which parts of it can be built from this repository
(the ledger, the first diversity cell, the standing known-bad set) and which need people, hardware
or institutions.
