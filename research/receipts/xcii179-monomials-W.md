# XCII.179 — monomial keys, the exponential ghost, the difference frame, and the `madd` run (T11.39.1–T11.39.3, T11.39.5)

**Status: the three representation changes are implemented and the real decoded `madd` chain now
returns the correction as a `Candidate` on the residual-monomial discovery branch.** The engine —
not a hard-coded answer — produces

```
D_T F = W*C − B*W*C'
G     = −W*C
I     = Z + W*C − S
D_T I = 0            (certificate view: W*(per-pass) = 0)
```

on the naive `F = Z − S`. The emitted exit tactic is **unchanged** (the derivation is a new probe,
not consumed by `emit`), so the sealed capture stays `Residual` at 5 subgoals; the evaluator is not
run (5 ≠ 0), both `madd` rows stay `superseded`, the ledger is untouched at 253, and the six anchors
are byte-identical. Of the three T11.39.6 acceptance criteria, **(a) holds**; (b) is not tested (no
kernel run) and (c) is not newly met.

Branch `staging`, one commit. Files: `src/tools/arith_derive/expr.rs` (monomial keys),
`src/tools/arith_derive/ghost.rs` (new), `src/tools/arith_derive/inverse.rs` (`DiscoveryBranch`),
`src/tools/arith_derive/defect.rs` (monomial substitution), `src/tools/arith_derive/remainder.rs`
(the frame run), `src/tools/arith_derive/{check,eliminate,positional,sum,mod}.rs` (degree-1 call
sites), `src/tools/emit.rs` (one degree-1 call site), `tests/xcii179_monomials_w.rs` (new),
`tests/tools_arith_derive.rs` (three type annotations), this receipt, `TODO.md`, `CHANGELOG.md`.
No branch is created. `ledger/`, aggregates, `REPORT.md`, `.bench/**`,
evaluator/setup/objects, `xcii58-madd-shifts.md`, README and tags are untouched. No `.o` is
committed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **108 GB**; `cap = min(32G, available/3)`, sized to the
task: 12G for build/test/clippy, 3G for the capture):

```
              total        used        free      shared  buff/cache   available
Mem:             125          17          92           0          17         108
Swap:            125          17         108
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.08 avg300=0.16 total=1024747079
full avg10=0.00 avg60=0.07 avg300=0.14 total=1017475766
```

`free -g` after the last run (available **111 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          14          96           0          15         111
Swap:            125          21         104
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.00 avg60=0.31 avg300=0.55 total=1028500958
full avg10=0.00 avg60=0.28 avg300=0.51 total=1021048443
```

Every build/test/clippy command ran through `tools/cap.sh`, one process at a time
(`--test-threads=1`). No cap fired. Cap lines, verbatim:

```
cap.sh: group=462486 rc=0 sampled_group_peak_rss_kb=4467092 max_process_vmhwm_kb=1388412  # cargo build --offline --bins (12G)
cap.sh: group=484533 rc=0 sampled_group_peak_rss_kb=25612 max_process_vmhwm_kb=25612      # xcii179 tests (12G)
cap.sh: group=468001 rc=0 sampled_group_peak_rss_kb=1629496 max_process_vmhwm_kb=744588   # clippy -D warnings (12G)
cap.sh: group=468986 rc=0 sampled_group_peak_rss_kb=8226648 max_process_vmhwm_kb=1756064  # full suite (12G)
cap.sh: group=484440 rc=0 sampled_group_peak_rss_kb=212992 max_process_vmhwm_kb=193972   # six anchors (12G)
cap.sh: group=484594 rc=20 sampled_group_peak_rss_kb=39376 max_process_vmhwm_kb=111292    # ARM madd capture (3G); rc=20 is Residual, not a cap
```

## 2. The three changes

### 2.1 Monomial keys (T11.39.2)

`expr::Monomial` is a canonically sorted multiset of `Quantity` factors. `LinearEquation` stores
`Vec<(Monomial, BasePoly)>`; the admitted class is degree ≤ 2 (`W*C`, `W*P`), and a higher degree is
represented exactly rather than dropped. The degree-1 surface is unchanged (`add_term`,
`coefficient`, `terms`, `canonical`, `render_with`), so every existing decode-level consumer renders
and compares as before. New surface: `add_monomial`, `coefficient_of`, `mentions`,
`multiply_monomial`, `substitute`.

`LinearEquation::substitute(pivot, replacement)` rewrites every monomial that contains `pivot`,
distributing `m*pivot ↦ m*replacement`. `defect::reduce_residual` uses it, so a pivot is substituted
wherever it is a factor — including inside `W*pivot`. That is what makes `D_T (W*C)` computable.

Test `a_pivot_substitution_inside_a_monomial_is_exact`: `(W*a)[a := b+c] = W*b + W*c`, exactly, with
no bare pivot surviving.

### 2.2 The exponential ghost (T11.39.1)

`ghost::ExponentialGhost` is introduced by `from_obstruction(&Monomial, step)` from the **obstruction
direction** `2 EXP (64 * x9) * x1[x9]` (the symbolic weighted atom in the remainder relation). Its
index (`x9`) is read from the weight; its step is the decoded outer-counter direction
(`LoopDomainCertificate` certifies a single monotone unit update), so `W' = B*W` here. It is never
built from a `madd` literal.

- `step_relation()`: `W' − B^c*W = 0` (`W' = B*W` for `madd`).
- `initial_value()`: `2 EXP (64*0) = 1`.
- `contribution()`: `W` is the positional weight of the carried entry; it contributes to `I`.
- `admission()`: the three T11.36.4 facts as typed evidence — `defined_from` (`x1[x9]`, a real
  register/array read), `initial_value` (`1`), `contributes` (`true`), plus the step.

Tests `the_exponential_ghost_steps_by_b_when_the_index_steps_by_one` and
`the_exponential_ghost_records_initial_value_and_contribution`.

### 2.3 The frame as a difference (T11.39.3)

`ghost::FrameDifference` states the whole-array update as a difference:

```
Z' − Z − W*z_new + W*z_old = 0
```

This is the update lemma minus its pre-store form: both `B^i*z_i + R` forms subtract, so `R`
cancels. `has_remainder_atom()` is `false` — no complement/deleted-sum atom is present. The
correction run never forms relation (1) `Z = B^i z_i + R`; it disappears rather than being solved.
(The legacy decomposition probe of XCII.175–177 still derives (1) as a justified partition identity;
the correction run does not use it.)

Test `the_frame_is_a_difference_and_has_no_remainder_atom`.

## 3. The real decoded `madd` run (T11.39.5)

`remainder::discover_madd_correction` builds the frame system from the **real** decode
(`compose_body` → `sum_over_bound` → `OuterLoopContract::from_decoded` → `compose_outer` →
`decoded_madd_relations`) and runs:

- facts: `W' = B*W`; `Z' = Z + W*zn − W*zo`; `S' = S + W*P`; `zn + B*C' = C + zo + P`;
- naive target: `F = Z − S`;
- versions: `Z→Z'`, `S→S'`, `W→W'`, `C→C'`.

The test prints exactly what the engine returned (verbatim):

```
D_T F = C_k*W = B*C_{k+1}*W
generators: C_k*W
chosen: (-1)*C_k*W
G =  = C_k*W
I = Z_k + C_k*W = S_k
D_T I =  =
certificate D_T I = W*x1[x9]' + B*C_{k+1}*W = W*x1[x9] + W*nsum {k | k < N} (\k. (x11 k * x12 k)) + C_k*W
```

Read through the equation renderer (a `LinearEquation` is `Σ terms = 0`, leading coefficients on
the left): `D_T F = W*C − B*W*C'`; the only proposed generator is `W*C` (the atom `C'` has no post
image `C''`, so it proposes none); the solved coefficient is `−1`, so `G = −W*C` and
`I = Z + W*C − S`; `D_T I = 0`; and the certificate view is

```
D_T I = W*(zn + B*C' − C − zo − P) = W*(per-pass) = 0
```

i.e. the pre-pass residual is the ghost weight times the per-pass left-hand side, which the per-pass
fact (also a supplied fact) sets to zero. This is the expected shape, produced by the same exact
solver the inverse telescoper uses.

`DiscoveryOutcome`: `Candidate { potential = −W*C, decomposition = [], obligations = [conservation
(D_T I = 0), non-vacuity], branch = DiscoveryBranch::ResidualMonomial }`. `DiscoveryBranch` is a new
recorded field so the branch (`Decomposition` / `BasisCorrection` / `ResidualMonomial`) is not
inferred by the caller.

## 4. Exit result (measured)

The derivation is a new probe; `emit` is not rewired to consume `I`, so the emitted tactic is
unchanged. The capture was run anyway to confirm non-change, against the stamped kernel and the
genuine prelude, **3G cap**:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii179/final2
emitted tactic: … bytes=397090 sha256=03c98200e228cf3713bb69804d7e77849821b1ab0df66e171654eb0d6eeafc72
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":5,
  "snapshot_sha256":"c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042",
  "snapshot_bytes":25975, "verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=484594 rc=20 sampled_group_peak_rss_kb=39376 max_process_vmhwm_kb=111292
```

`EMITTED_SUBGOALS=5`, so the evaluator is not run. The artifact `03c98200…` (397090 B) and the
snapshot `c2865cfa…` are exactly what XCII.178 recorded; this work does not change the emitted
tactic. (XCII.173's `2044bbc1…` / `e79ec552…` were superseded by XCII.178's emitter rewrite,
independently of XCII.179.)

## 5. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii179/anchors`):

```
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.73s
cap.sh: group=484440 rc=0 sampled_group_peak_rss_kb=212992 max_process_vmhwm_kb=193972
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii179/anchors/arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii179/anchors/arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .bench/xcii179/anchors/x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  .bench/xcii179/anchors/x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  .bench/xcii179/anchors/x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  .bench/xcii179/anchors/x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 6. Tests, clippy, full suite, ledger

The six new tests (`tests/xcii179_monomials_w.rs`):

```
running 6 tests
test a_pivot_substitution_inside_a_monomial_is_exact ... ok
test the_exponential_ghost_steps_by_b_when_the_index_steps_by_one ... ok
test the_exponential_ghost_records_initial_value_and_contribution ... ok
test the_frame_is_a_difference_and_has_no_remainder_atom ... ok
test the_madd_discovery_returns_a_candidate_with_the_discovery_branch ... ok
test the_discovered_generator_is_named_by_the_residual_monomials ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=484533 rc=0 sampled_group_peak_rss_kb=25612 max_process_vmhwm_kb=25612
```

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; 112 `test result:` blocks; 0 `FAILED`/`panicked at`/`^error` lines
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.64s
cap.sh: group=468986 rc=0 sampled_group_peak_rss_kb=8226648 max_process_vmhwm_kb=1756064
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.83s
cap.sh: group=468001 rc=0 sampled_group_peak_rss_kb=1629496 max_process_vmhwm_kb=744588
```

`research/axis-a/evidence-keys.csv` has **253** data rows (`tail -n +2 … | wc -l` → `253`) and is
not modified; no ledger or aggregate file is touched.

## 7. The T11.39.6 acceptance criteria, honestly

| criterion | status |
|---|---|
| (a) the `madd` outer back edge returns `Candidate` with the **discovery** branch recorded | **holds**: `discover_madd_correction` returns `Candidate { branch: DiscoveryBranch::ResidualMonomial }` (test `the_madd_discovery_returns_a_candidate_with_the_discovery_branch`) |
| (b) the stamped kernel accepts `D_T I = W*(pass)` | **not tested**: no kernel run here. `I = Z + W*C − S` is a proposal; the kernel obligations it generates are T11.39.7 and are not discharged |
| (c) the residual snapshot changes from `e79ec552…` | **not newly met**: the emitted tactic is unchanged, so the snapshot is `c2865cfa…`. It differs from `e79ec552…` only because XCII.178's emitter rewrite moved it; XCII.179 changes nothing here |

So one of the three holds. The representation gap XCII.175 named is now closed at the derivation
level (the correction is discovered, not obstructed), but the mechanism is not yet claimed to work
end-to-end: the invariant is not wired into the emitted exit and no kernel has accepted it.

## 8. What remains uncertified

* **No kernel verdict.** Nothing here runs the kernel for the discovered invariant; the sealed
  capture is `Residual` at 5 subgoals. No evaluator run, no judge `OK`/`PROFILE`; both `madd` rows
  stay `superseded`, ledger 253.
* **The emitted exit is not driven by `I`.** `emit` still emits the XCII.178 derived decomposition;
  `I = Z + W*C − S` is a discovered proposal. Wiring it (and the T11.39.7 obligations: init
  `W=1, C=0, S=0, Z=Z_orig`; the back-edge degree-2 identity; exactness `C + z_old + P < B^3`; exit
  `Z + B^p*C = Z_orig + S`) is the open route.
* **The generator rule is restricted.** A residual monomial proposes a generator only when its
  non-ghost factor is versioned (`C` yes, `C'` no). Generalisation (one ghost per memory-index
  expression, row-wise loops) is T11.39.8 and untested.
* **Still open:** T11.39.4 (Bareiss provenance and the separating functional certificate), T11.39.6
  (b)/(c), T11.39.7–T11.39.10; T11.38.5 (graph telescoping), T11.38.7, T11.38.9, T11.38.10; T11.34.1
  (the exit still does not close) and T11.26.1 (the `madd` rows remain `superseded`).

## 9. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1200 12G -- cargo build --offline --bins
tools/cap.sh --timeout 600 12G -- cargo test --offline --test xcii179_monomials_w -- --test-threads=1 --nocapture
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii179/final2     # EMITTED_SUBGOALS=5, snapshot c2865cfa
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii179/anchors \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii179/anchors/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
```

The capture artefacts and anchor dumps live under `.bench/xcii179/**` and are git-ignored.
