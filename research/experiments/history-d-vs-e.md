# Drift/slew versus plain retrieval on `madd` (XCII.197, T11.40.9.5)

**Status: pre-registration, then results.** This section fixes the expectation
**before** the recorded result table is appended. It is the expectation the
XCII.197 brief states and the one encoded in `src/tools/arith_derive/history.rs`
before the recorded run: drift and slew reorganise the residual history; they do
not add information.

**This is engineering, not independent evidence.** The target is `madd`, whose
answer already sits in the trusted corpus. Every outcome below is a candidate or
an inference, never an acceptance.

## The case

The XCII.195 experiment left configuration **E** `NotRun` because it found one
observation per resolution. The `madd` discovery does have a real aligned
sequence at one resolution, `GroupCarriers`:

| step | residual | meaning |
|---|---|---|
| `r0` | `D_T(F)`, naive `F = Z - S` | the residual before correction, `W*C - B*W*C'` |
| `r1` | `D_T(I)`, `I = Z + W*C - S` | after the discovered correction `G = -W*C` (zero) |
| `r2` | certificate residual after the per-pass fact | after certification (zero) |

All three are stated for the same transition, target and semantic context, so
they are aligned and `trajectory` accepts them. The drift is `d_t = r_t - r_{t-1}`
and the slew is the exact difference of the (zero) detail.

## Pre-registered expectation

1. The history has exactly **three** aligned steps at `GroupCarriers`.
2. `d1 = r1 - r0` and `d2 = r2 - r1` are exact differences; `d1 = -r0`, `d2 = 0`.
3. The slew is exact and vanishes on this case (every detail is zero); with two
   points there is one transition and no third slew, so three points are
   required to record `r0, r1, r2`.
4. Transporting the flat point with `transport_with` preserves
   `lift(coarse) + detail == original` exactly.
5. **D and E retrieve the identical candidate on `madd`.** The signature bank is
   keyed on coarse shape, semantic domain and level only; drift and slew
   reorganise the same residuals and cannot introduce a new shape. Therefore
   `same_candidate = true` and `drift_slew_added_information = false`.
6. Nothing is accepted. A coarse zero never counts, and
   `disqualify_on_coarse_zero` is unchanged.

If the recorded result contradicts (5), the difference is recorded as observed;
equality is not forced and no decision advantage is manufactured.

## Chronology note

The expectation above was fixed by the brief and by the `history.rs` doc
comments before the recorded run whose numbers are appended below. This file was
assembled after a compile-check run of the test binary, so it is the design of
record rather than a separately timestamped artefact. The recorded table comes
from the single run recorded in `research/receipts/xcii198-history.md`.

## Results

Produced by `cargo test --offline --test xcii197_history -- --nocapture`. All
six behaviours pass. Actual output (verbatim from `/tmp/xcii197_forms.log`):

```text
r0 at GroupCarriers = C*W = B*C'*W
r1 at GroupCarriers =  =
r2 at GroupCarriers =  =
d1 = B*C'*W = C*W
d2 =  =
D candidate = Some("-1*C_k*W")
E candidate = Some("-1*C_k*W")
same_candidate = true
drift_slew_added_information = false
justification: the drift/slew representation reorganises the same residuals; both arms retrieve `-1*C_k*W`, so no information was added
progress = Progress { local: true, global: true }
```

`ExactResidual::render` prints a residual as `lhs = rhs`; an empty rendering (as
for `r1`, `r2` and `d2`) is the zero relation.

### The recorded table

| quantity | actual form |
|---|---|
| `r0` (`D_T(F)`, grouped) | `C*W = B*C'*W`, i.e. `C*W - B*C'*W = 0` |
| `r1` (`D_T(I)`) | zero |
| `r2` (after the certificate) | zero |
| drift `d1 = r1 - r0` | `B*C'*W = C*W`, i.e. exactly `-r0` |
| drift `d2 = r2 - r1` | zero |
| slew at each point | zero (every detail is zero) |
| D candidate | `-1*C_k*W` |
| E candidate | `-1*C_k*W` |
| `same_candidate` | `true` |
| `drift_slew_added_information` | `false` |
| `Progress` | `{ local: true, global: true }` |

### Reading the result

- **The aligned sequence is real.** Three residuals of one transition, one
  target, one semantic context, all at `GroupCarriers`. `trajectory` accepts
  them; the drift is exact (`d1 = -r0`, `d2 = 0`), and the slew is exactly zero
  because every detail is zero.
- **D and E retrieve the identical candidate.** The signature bank is keyed on
  coarse shape, semantic domain and level only. The drift/slew trajectory
  reorganises the same residuals; it cannot introduce a shape the bank does not
  already have. The expectation in the pre-registration is met: `same_candidate =
  true`, `drift_slew_added_information = false`. **No decision advantage is
  claimed, because none was observed.**
- **Progress is an inference.** `classify_progress` reports `local: true` and
  `global: true` because the drift magnitude falls from `|r0|` to `0`. That is an
  inference about the observed series, not a theorem and not an acceptance.
- **Nothing is accepted.** `CoarseningResult::is_evidence_of_closure` is `false`,
  the real coarse residual is non-zero with zero detail, and
  `disqualify_on_coarse_zero` returns `Ok` on the real five-configuration run and
  `Err` on an injected coarse-zero candidate.

### A naming difference, recorded rather than hidden

`r0` is built by `coarsen`, so it is stated in the coarse namespace `C`/`C'`.
The discovered refinement comes from the frame discovery, which uses
`C_k`/`C_{k+1}`. The two are the same structure after the name-independent
`shape_key`: `madd_history` refuses if they disagree. The retrieval therefore
reports `-1*C_k*W` while `r0` is written in `C`/`C'`. This is a spelling
difference, not a different residual.
