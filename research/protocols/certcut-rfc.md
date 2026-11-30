# CERTCUT RFC — status, gates, module map and reject list

- **Date:** 2026-11-30
- **Scope:** TODO Part II §C, items C.1–C.7.
- **Status:** C.1, C.6 and C.7 are **adopted/met**; C.2 is a gate table with partial progress;
  C.3/C.4 are **blocked on F4** (no model credentials); C.5 is partly implemented, partly
  specified.

---

## C.1 — CERTCUT is the primary research bet (adopted)

The mechanism: insert an intermediate fact (a cutpoint) that is proved on its own, then use it to
close the **original, unchanged** statement. Every piece is kernel-checked.

The smallest honest instance is `research/receipts/p3-certcut-cutpoint.md`: the cutpoint
`!z. z + z = 2 * z` is proved, then `!x y. (x + y) + (x + y) = 2 * (x + y)` is closed by
rewriting with it, with the final theorem asserted `aconv` to the request and hypothesis-free.

The machine-code instance of the same idea is the arithmetic certificate programme: a residue
identity is derived from the instruction equations and kernel-checked, and the original theorem
is untouched (`lxxii-p521-shipped.md`, `lxiv-two-carry-theorem.md`).

## C.2 — gates

| gate | meaning | status | evidence |
|---|---|---|---|
| **G0** | frozen comparator | **met** | freeze manifests: `r2-freeze-manifest.md`, `r3-freeze-manifest.md`, `ix53-sealed-manifest.json`, `ix54-sealed-manifest.json`, `freeze-closure-v5…v11.json` |
| **G1** | real end-to-end tracing | **met** | `g1-failure-trace.md`, the C3 fixture, and P1 (`p1-attempt-streams.md`: three routines, 4.17M–4.42M events each) |
| **G2** | first certified cutpoint | **demonstrated on `num`**, not yet on a machine-code obligation | `p3-certcut-cutpoint.md` |
| **G3** | generalised lemma reused on a held-out family | **partial** | the seeded/residue abstraction is reused beyond Curve25519 on P-521 (`lxxii-p521-shipped.md`); this is arithmetic reuse, not a CERTCUT cutpoint on a held-out FC task |
| **G4** | benchmark confrontation | **pending** | needs arms A0–A6; blocked on F4 |
| **G5** | production-relevant theorem | **partial** | P-521 modular addition ships under the seeded structural route (`lxxii-p521-shipped.md`) |

No gate beyond G1 is claimed as a frontier result. G2 on `num` is a mechanism test, not a
machine-code result.

## C.3 — arms

A0–A6 and the leave-one-out L-x are defined in `research/02-EXPERIMENTS.md` (E2 · Arms) and
`research/protocols/fc-pivot-preregistration.md` §2. **No arm has run**: F4 records that no model
credentials exist. The budget (kernel calls, wall clock, tokens), ordering (ARM-first,
smallest-first) and endpoint (kernel-accepted FC proofs per fixed compute budget) are
preregistered so a run elsewhere is a measurement.

## C.4 — splits

- **S1** public FC, with the obfuscated variant.
- **S2** temporal hold-out by file-add date.
- **S3** `openssl-rs` rustc objects.

Sealed manifests exist for the arithmetic/evaluation runs (`r2`, `r3`, `r5`, `r6`, `ix53`,
`ix54`), so the split machinery is real. What does not exist is a model arm evaluated on them;
that is blocked on F4. Splits are never mixed: a temporal hold-out is not an exchangeable sample
(see N3).

## C.5 — types

Three types are named. Present state, stated precisely:

| type | state |
|---|---|
| `Intervention` | **implemented** — `src/episteme/intervention.rs` |
| `AttemptOutcome` | **mapping recorded, no Rust enum.** The runtime value is the attempt stream's `outcome` string, one of `proved` / `failed` / `timeout` / `unknown` (`trace/exptrace_failure.ml`, `exptrace_attempt_end`), asserted by `tests/write_through.rs`. A Rust enum is deliberately not introduced until a consumer exists; introducing one now would be dead API. |
| `KernelAccepted` | **contract recorded, not implemented.** The invariant is: it may be constructed only from a verified response of the pinned HOL Light process (a `check_axioms`/`OK` verdict for the exact statement), never from a parsed string or a user-supplied flag. Until a harness needs it, the invariant lives here, not in code that nothing calls. |

This is deliberately less than "implement all three". Over-claiming a sealed constructor that no
code path uses would be worse than recording the contract.

## C.6 — modules

The required seven roles map onto the existing tree; the programme does **not** have fourteen
crates.

| role | existing code |
|---|---|
| harness | `src/tools/run_traces_inject.rs`, `attempt_lifecycle.rs`, `attempt_id.rs` |
| trace | `trace/exptrace_failure.ml`, `src/tools/trace_conformance.rs` |
| obligation | `src/tools/emit.rs`, `src/tools/dropin.rs` |
| certcut | `tools/bridge.ml`, `tools/bridge_seeded.ml` (arithmetic close) |
| strategy | `tools/step_controller.ml` (the provider is the seam; no learned strategy yet) |
| evidence | `src/episteme/*`, `research/evidence/historical.json` |
| frontier | `research/05-FRONTIER-FACTS.md`, `research/00-VERDICT.md` |

## C.7 — reject list (adopted)

Each item is rejected as a first deliverable or as a claim, with the reason:

1. **A new Rust kernel first.** Candle already gives a HOL-Light-compatible prover verified to
   machine code; a new kernel buys no measurable assurance and costs years
   (`00-VERDICT.md`).
2. **Forecast accuracy as a frontier claim.** Diagnostics only; the endpoint is kernel-accepted
   proofs per fixed compute budget (`02-EXPERIMENTS.md` E4, D5).
3. **6.35 % vs 10.26 % as like-for-like.** Different attempt budgets; never compared
   (`02-EXPERIMENTS.md` comparators).
4. **Counting near-duplicate proofs independently.** Undercounts reuse and inflates a solve rate.
5. **Calling a replay a security theorem.** Replay establishes the logical claim under stated
   assumptions, not a security property.
6. **Speculative constant time from a sequential model without a hardware contract.** The
   sequential model excludes speculation; a constant-time claim needs the hardware contract
   (`SOUNDNESS.md` B3).
