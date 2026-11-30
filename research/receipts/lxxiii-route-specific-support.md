# LXXIII — the support-library tax is gone: route-specific assembly gives exactly zero

- **Date:** 2026-11-30
- **Branch:** `staging`, HEAD `f857f68` + this change.
- **Change:** `tools/bridge.ml` §11b/11c moved to `tools/bridge_seeded.ml`; `src/tools/emit.rs` inlines that
  file **only** into an answer whose bridge entry point is `BRIDGE_ADD_SEEDED_ALG_TAC`; all pins and
  goldens returned to their pre-integration values.
- **Result: zero additional support inferences on every unaffected route — exactly, not approximately.**

## 1. The measurements

| task | before LXXI | after LXXI (LXXII) | **now** |
|---|---:|---:|---:|
| add p25519 | 2,314,256 | 2,664,172 | **2,314,256** |
| sub p25519 | 2,256,952 | 2,606,868 | **2,256,952** |
| neg p25519 | 2,261,413 | 2,611,329 | **2,261,413** |
| add p521 | 421,975,664 | 3,745,339 | **3,745,339** |

Delta on the three unaffected routes: **0**. The 1,049,748-inference tax measured in LXXII is eliminated,
not reduced. `STATEMENT_OK … aconv=1 hyps=0 axioms=3` on all four; the p521 phase run is rc 0 with
`LEVER_REPORT_OK` and the same 3,745,339.

Independent confirmation that the unaffected answers are untouched: after the move, `tools/bridge.ml`
hashes to `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` — **the exact pre-LXXI
digest** — the inlined part count returns to 390, and the four inline-answer digests, the instrument
digest, the `curve_check` statement count (118) and the `curve_check` golden all return to their
pre-integration values. Re-recording the 30 answer fixtures produced byte-identical files to the ones
committed before the integration.

## 2. Why this is not "lazy"

The review warned — correctly — that lazy construction can migrate materialisation cost from support into
task-only accounting, which is not an optimisation by itself. This avoids the question entirely: for a
route that does not call the seeded close, the seeded text **is not in the answer at all**. There is no
thunk to force, so no cost can migrate, and the strict total is unchanged by construction rather than by
deferral.

It also sits at the review's preferred tier — *route-specific library assembly* rather than lazy
construction — without yet going as far as a general dependency planner.

## 3. How it works

`inlined_answer_with` already conditioned one optional source on the tactic text (`tekmerion_arm_requested`
→ the ARM simulation tactic). The seeded close joins it:

```rust
if tactic.contains("BRIDGE_ADD_SEEDED_ALG_TAC") {
    sources.push((rel, fs::read_to_string(repo.join("tools/bridge_seeded.ml"))?));
}
```

so the same rule applies in both assembly paths (`inlined_answer_with`, both modes, and
`inlined_answer_solver_free`). `tools/bridge_seeded.ml` carries the shadow of `bridge_add_residue_plan`,
so it is self-contained and changes nothing when absent.

## 4. What is still open

- **`cert_producer_source`** (`src/tools/emit.rs`, the C61 measurement-only path) builds its own source
  list and does not yet include `tools/bridge_seeded.ml`. A seeded task routed through the certificate
  producer would miss the file. It is not on the shipped path, but it is a real gap and it is now a
  one-line addition when that path is next used.
- **`inline_answer::collect`** (the standalone fixture CLI) still uses the five fixed sources and has no
  task parameter; the shipped answers do not go through it.
- **`BIASED_RESIDUE_SUB` still costs 103,439** to construct. It is now paid only by p521, where it is
  2.8 % of the 3.75 M strict total, but the review's quotient-remainder normal form would make it
  cheaper and would let the folded, seeded and two-carry mechanisms share one residue interface.
- **Materialisation accounting for p521 itself** is not split into support and task. The strict total is
  3,745,339 and is what the target was registered against; `matched_session.sh` is p25519-only, so the
  split is still unmeasured.
- The same-bridge reference control remains unmeasurable here (no `cadical` on this host).

## 5. Verification

- `cargo test --offline`: **490 passed, 0 failed**.
- `cargo clippy --offline --all-targets -- -D warnings`: clean.
- 30 answer fixtures re-recorded; `curve_check` and `instrument` goldens regenerated.
- Four measurements: p521 plain 3,745,339; add 2,314,256; sub 2,256,952; neg 2,261,413; p521 phase
  3,745,339 with `LEVER_REPORT_OK`.
