# Receipt — V7/V8 measurement-honesty corrections

- **Date:** 2026-11-30
- **Purpose:** record the reporting/protocol corrections in Part VIII that need no new run, so
  the claims in receipts and messages stay scoped.

## V7.6 — per-goal SAT times are not end-to-end proof times

`research/receipts/csat-close.md` lists per-word-goal solve times (0.807 s for `word64_carry`
through 5.858 s for `word320_carry`) against a 120 s timeout. Those are **per goal**. The same
work records about 78 s for the probe process and about 167 s for the post-simulation experiment.
Therefore "120 s timeout headroom" must not be advertised as end-to-end: the end-to-end cost is
the whole attempt, including build, simulation, bridge and replay.

## V7.7 — SATISFIABLE on a partially abstracted formula is not a counterexample

Before the bridge, a SAT result meant the encoding was insufficient (the `num`/`MOD`/`bignum`
atoms were opaque to the solver). After the bridge, a SAT result **is** a real counterexample on
the bit-level problem. That same machinery is therefore the cheapest falsifier for a wrong
reference function or wrong preconditions — a use, not a failure.

## V7.14 — certified HOL machinery stays in OCaml

The architecture already follows this: the certified tactics and conversions live in
`tools/bridge.ml` / `tools/bridge_seeded.ml` and are inlined into the answer; the Rust tree is the
typed witness/evidence/orchestration layer. `src/tools/mod.rs` states the boundary in its header:
*"Tekmerion-owned tooling. **Not on the native verdict path.** … `native::check` never calls
them."* No trusted proof interface is being rewritten in Rust.

## V8.17 — the lossy condition split is documented and a keeping variant exists

`tools/bridge.ml` line 620 is `BRIDGE_SPLIT_CONDITIONS_TAC`, which rewrites the case hypothesis to
`true`. The file now says why (lines 634–640) and provides
`BRIDGE_SPLIT_CONDITIONS_KEEP_TAC`, which retains the branch condition as a hypothesis. The
reference routes use the **KEEP** variant (lines 4658, 4695, 5735); the lossy variant remains only
where the condition is restated arithmetically. The defect named in V8.17 is addressed by the
documented separation, not by silently changing the lossy tactic.

## V7.5 — production path is not `csat_bridge.ml`

`csat_bridge.ml` still contains three hardcoded P-256 machine-code definitions and simulation
prefixes; it is the reference/C-SAT route. The production path is `tools/bridge.ml` and
`tools/bridge_seeded.ml`, driven by the machine-code analysis, and the curve-constant check on it
reports `statements=… hits=0` (`curve_check.log`). De-hardcoding `csat_bridge.ml` itself cannot be
measured here because `cadical` is absent, so the reference route cannot be run.

## Correction — 2026-11-30 (V8.21)

An earlier version of this receipt recorded a message improvement in `tools/csat_lib.ml` that
distinguished exit 127 (cadical absent), exit 10 (SATISFIABLE) and other exits. That change was
**reverted**: `tools/csat_lib.ml` is inlined into every generated answer, so editing it moves all
30 answer fixtures — observed as `arm_answers_are_byte_identical` failing at byte 30047. A
message-only improvement is not worth re-recording and re-verifying every fixture, so the original
message stands and the dependency is documented here instead.
