# XCII.262 — madd per-obligation construction, FRF calibration, and the XCII.254 provenance correction

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `b14a885`
- **Deliverable:** record the construction mix behind the flat `generated` label for
  `madd` (review item 4), record the XCII.248 transfer as one coarse-level false
  positive in FRF calibration (review FRF note), and correct the XCII.254 proof-provenance
  wording (review item 3, second half).

## 1. madd per-obligation construction

`research/axis-a/madd-obligations.json` records, without changing the 8-column ledger:

| obligation | construction | evidence |
|---|---|---|
| inner conservation premise (P3) | **discovered** | `xcii216-construction.md`, `xcii226-p3-observed.md` |
| accumulator identity (goal 0) | **certified-template** (coefficients (1,1,−1) discovered; applied by a fully instantiated `ISPECL` after the type pin) | `xcii229`, `xcii242`, `xcii254` |
| zero-trip conservation (goal 1) | **template with a discovered ghost** (`Rghost` from `RemainderGhost::from_discovered`) | `xcii245-zero-trip.md` |

The ledger `construction` value stays `generated:research/receipts/xcii245-zero-trip.md`
(origin, not mix); this file makes the interesting part visible.

## 2. FRF calibration: one coarse-level false positive

`research/forensics/calibration.json` records the XCII.248 transfer:

- coarse family **matched** ("disconnected arithmetic boundary variable");
- fine cause **differed** (P-521: a lost flag equivalence, repaired by supplying it;
  madd: a `sum_s2 : ?word` type under-constraint, repaired by a type pin);
- transfer = **no**, classification = **coarse-level false positive**.

That is the multi-level fingerprint working as designed — retrieve coarse, discriminate
fine — and a precision data point for calibration (one sample, not a measured rate).

## 3. XCII.254 provenance correction (append-only)

XCII.254 §1 said the standalone proof text came from `src/tools/emit.rs`. The check script
`tools/accum_closure_check.ml` actually carries its **own** tactic proof of
`MADD_ACC_FOLD_STATEFREE`, adapted from the `MADD_ACC_FOLD` proof in `emit.rs`; it does not
load `emit.rs`. A §10 correction was appended to the XCII.254 receipt; the kernel result
(`hyps=0`, mask `[1;2;3]`) is unchanged.

## 4. Scope

Exploration-plane documentation only. No kernel verdict, emitter, freeze, coverage row or
sealed artifact changed. Coverage stays **254/898**; the madd row remains
`dependency_closed=yes` / `artifact_bound=yes` from XCII.255.
