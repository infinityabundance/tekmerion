# XCII.217 — removing the ablation confound: a clean 2×2×2 (T11.42.2)

**Status: the ablation is a 2×2×2 over frame form × ghost × monomial keys, run
on the identical modern decoded `madd` input at one budget. The no-ghost arms
no longer reconstruct the XCII.175 probe. On the modern input the pre-store split
is `Candidate { Decomposition }` with or without `W`; the frame difference
without `W` is `Unsupported` (the frame is defined from the ghost); the full arm
still returns `Candidate { ResidualMonomial }` with `C_k*W` and potential
`−1*C_k*W`. Nothing here runs the kernel.**

Branch `staging`. Files written: `src/tools/arith_derive/ablation.rs` (rewritten
as the 2×2×2), `src/tools/arith_derive/remainder.rs` (only to thread
`DiscoveryConfig`; default behaviour unchanged), `tests/xcii217_ablation_deconfounded.rs`
(new, 6 tests), `tests/xcii187_ablation.rs` (two assertions that pinned the old
confounded arms corrected — see §6), this receipt, and
`research/experiments/ablation-2x2x2.md`. No `mod.rs` change was needed (the new
items are re-exported by the existing `pub use ablation::*` / `pub use remainder::*`).
Nothing is committed or pushed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **98 GB**; cap **12G**, a build/test
class, far below `min(32G, available/3)`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          26          80           0          18          98
Swap:            125          32          92
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.08 avg60=0.15 avg300=0.11 total=1100913763
full avg10=0.08 avg60=0.13 avg300=0.08 total=1090071091
```

`tools/mem_guard.sh build`:

```
mem_guard: available_gb=96 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

`free -g` after the last run (available **103 GB**):

```
               total        used        free      shared  buff/cache   available
Mem:             125          22          85           0          18         103
Swap:            125          39          86
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.37 avg60=1.52 avg300=0.67 total=1103527284
full avg10=0.37 avg60=1.52 avg300=0.66 total=1092653548
```

Disk after the last run: `150G` available on the project volume (≥ 3 GB
required):

```
/dev/nvme1n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

Every command ran through `tools/cap.sh`, one process at a time, at 12G. No cap
fired. Cap lines, verbatim:

```
cap.sh: group=2275774 rc=0 sampled_group_peak_rss_kb=28136 max_process_vmhwm_kb=29120
cap.sh: group=2281381 rc=0 sampled_group_peak_rss_kb=26620 max_process_vmhwm_kb=90492
cap.sh: group=2281571 rc=0 sampled_group_peak_rss_kb=26724 max_process_vmhwm_kb=127220
cap.sh: group=2281696 rc=0 sampled_group_peak_rss_kb=2718704 max_process_vmhwm_kb=1100696
cap.sh: group=2282774 rc=0 sampled_group_peak_rss_kb=10533896 max_process_vmhwm_kb=1353576
cap.sh: group=2298659 rc=0 sampled_group_peak_rss_kb=4 max_process_vmhwm_kb=1408
```

In order: `cargo check --offline --all-targets`; the `xcii217` binary with
`--nocapture`; the `xcii187` + `xcii217` binaries; `cargo clippy --offline
--all-targets -- -D warnings`; the full `cargo test --offline`; and the final
`xcii217` re-run whose per-arm output is transcribed below. Two early
exploratory `xcii217` runs produced an oversized `Debug` dump that flooded the
capture buffer before the wrapper's summary line; their cap lines were not
retained, and the compact re-runs above are the decisive records.

## 2. What changed

### 2.1 `ablation.rs` — one input, three levers

- `FrameForm { PreStoreSplit, Difference }` is the first lever.
- `ArmId { frame_form, ghost, monomials }` is the arm identity — all three bits.
  The four historical names (`A0NoGhostNoMonomials`, `A1GhostNoMonomials`,
  `A2NoGhostMonomials`, `A3GhostAndMonomials`) are associated constants, all
  members of `ArmId::all()`.
- `run_madd_ablation(outer, inner, budget)` decodes the relations **once**
  (`decoded_madd_relations`), records a canonical fingerprint of them, and runs
  all eight combinations at the shared `SearchBudget`.
- The hand-rebuilt probe (`prestore_probe`, `decoded_basis`, `relabelled`,
  `single`) is deleted. The pre-store form calls
  `discover_madd_remainder_with(outer, inner, budget, config)`; the difference
  form calls `madd_frame` + `FrameSystem::discover_with(config)`.
- `AblationArm` now records `id`, `outcome`, `status`, `path`,
  `residual_directions`, `generators`, `atoms`, `providers`, `monomials`,
  `budget`, `input` (the shared fingerprint), `construction`, and `reason`.

Definitions used in the record: `atoms` are the residual/target monomials of the
form the arm acts on; `providers` are the fact/basis labels that supply them (the
decomposition labels for a pre-store candidate, the frame facts for a difference
run); `monomials` are the keys considered, rendered with their degree.

### 2.2 `remainder.rs` — thread `DiscoveryConfig`, defaults unchanged

- `discover_madd_remainder_with(outer, inner, budget, config)` is the modern body
  with `config` threaded to the frame correction.
- `discover_madd_remainder(...)` now delegates to `_with(..., DiscoveryConfig::full())`,
  so its outcome is unchanged. The existing
  `the_default_behaviour_is_unchanged` and the XCII.176/177/179/216 tests still
  pass (see §5).
- `discover_madd_correction_with(...)` similarly; `discover_madd_correction(...)`
  delegates to it at `DiscoveryConfig::full()`.

The remainder splits are decompositions over the admitted partition/decode facts
and do not consume the ghost or the monomial keys; that is measured in §3, not
assumed. `config` affects the frame correction, where the two levers act.

## 3. The three old differences, removed or isolated

The reviewer's confound: XCII.187's no-ghost arms reconstructed the XCII.175
probe, so the arms varied three things, not two.

1. **Frame form.** Old: the no-ghost arms used a hand-built pre-store probe, the
   ghost arms used the difference frame — frame form was coupled to ghost.
   **Removed.** `FrameForm` is an explicit two-valued lever; both values run on
   the same `decoded_madd_relations` through the same exact solver, and each arm
   records its construction. The two forms record different residual forms
   (`Z_k, B^k*z_k, R` versus `C_{k+1}*W, C_k*W`), so the lever is observable
   (test `the_frame_lever_is_observable`). No arm's construction path names the
   historical probe (test `the_arms_differ_only_in_the_three_levers`).

2. **Ghost.** Old: "no ghost" meant "the old probe". **Isolated.**
   `DiscoveryConfig.exponential_ghost` is set independently for both forms. The
   measurement: all four pre-store arms are `Candidate { Decomposition }`
   whether `W` is on or off; the difference form needs `W` (without it the frame
   cannot be built and the run is `Unsupported`).

3. **Monomial keys.** Old: `max_degree` only affected the frame path, but the
   comparison still credited the difference to the ghost. **Isolated.** Both
   forms run at degree 1 and degree 2. The measurement: the pre-store split is
   unaffected; the difference form with the ghost at degree 1 is `Unsupported`
   (the degree-2 key `C_{k+1}*W` is refused, not projected), while degree 2
   yields the candidate.

The eight cells are therefore the full cross of the three levers, all on one
input and one budget.

## 4. The eight arms, measured

Verbatim from `cargo test --offline --test xcii217_ablation_deconfounded --
--nocapture --test-threads=1` (`budget=4096` on every arm; the input fingerprint
is 703 chars on every arm):

```
pre-store split, ghost=false, monomials=false: outcome=Candidate{Decomposition} status=None path=None budget=4096
  residual directions: ["Z_k", "2 EXP (64 * x9) * x1[x9]", "nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])"]
  generators: []
  providers: ["pre-store partition: Z_k = B^k*z_k + R", "pre-store decode: Z_k = Σ B^j*z_j"]
pre-store split, ghost=false, monomials=true: outcome=Candidate{Decomposition} status=None path=None budget=4096
  residual directions: ["Z_k", "2 EXP (64 * x9) * x1[x9]", "nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])"]
  generators: []
pre-store split, ghost=true, monomials=false: outcome=Candidate{Decomposition} status=None path=None budget=4096
  residual directions: ["Z_k", "2 EXP (64 * x9) * x1[x9]", "nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])"]
  generators: []
pre-store split, ghost=true, monomials=true: outcome=Candidate{Decomposition} status=None path=None budget=4096
  residual directions: ["Z_k", "2 EXP (64 * x9) * x1[x9]", "nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])"]
  generators: []
frame difference, ghost=false, monomials=false: outcome=Unsupported status=None path=None budget=4096
  residual directions: ["Z_k", "S_k"]
  reason: the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe
frame difference, ghost=false, monomials=true: outcome=Unsupported status=None path=None budget=4096
  residual directions: ["Z_k", "S_k"]
  reason: the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe
frame difference, ghost=true, monomials=false: outcome=Unsupported status=None path=None budget=4096
  residual directions: ["C_{k+1}*W", "C_k*W"]
  reason: max_degree = 1 does not admit the degree-2 monomial `C_{k+1}*W`; the run is Unsupported rather than projecting it
frame difference, ghost=true, monomials=true: outcome=Candidate{ResidualMonomial} status=Some(Solved) path=Some(Greedy) budget=4096
  residual directions: ["C_{k+1}*W", "C_k*W"]
  generators: ["C_k*W"]
  monomials: ["C_k*W (degree 2)"]
```

The full arm's potential is the single term `C_k*W` with coefficient `-1` (the
test asserts the coefficient by inspecting
`potential.relation().terms()`). The pre-store arms record `status = None`
because the modern remainder API does not return the exact solver's
`SolveReport`; that is an absence in the API, not an inferred status.

## 5. Tests and acceptance

`tests/xcii217_ablation_deconfounded.rs` (6 tests), verbatim summary:

```
running 6 tests
test all_eight_arms_share_one_input_and_one_budget ... ok
test each_arm_records_its_outcome_without_claims ... ok
test the_arms_differ_only_in_the_three_levers ... ok
test the_frame_lever_is_observable ... ok
test the_full_arm_still_returns_the_discovered_candidate ... ok
test the_modern_no_ghost_arm_reports_what_it_reports ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

What each pins:

1. `all_eight_arms_share_one_input_and_one_budget` — eight arms; the same
   non-empty decoded-relation fingerprint on every arm; the same `max_steps`.
2. `the_arms_differ_only_in_the_three_levers` — the arm list is exactly
   `ArmId::all()`; each construction names the form and the configured bits; no
   construction contains the historical probe marker; the source of
   `ablation.rs` contains neither that marker nor `prestore_probe`.
3. `the_full_arm_still_returns_the_discovered_candidate` — difference + ghost +
   monomials is `Candidate { ResidualMonomial }`, `Solved`/`Greedy`, generator
   `C_k*W`, potential `−1*C_k*W`.
4. `the_frame_lever_is_observable` — the pre-store and difference residual forms
   differ; the pre-store form names `Z_k` and the deleted `R`, the difference
   form names the `W*C_k` generator.
5. `each_arm_records_its_outcome_without_claims` — every outcome is one of the
   four proposal/diagnosis variants, and the arm source has no `accepted`,
   `kernel_checked`, `is_proof`, or `verdict` field.
6. `the_modern_no_ghost_arm_reports_what_it_reports` — pins the observed
   no-ghost pre-store outcome (`Candidate { Decomposition }`, derived from the
   partition) rather than forcing the old obstruction expectation.

`tests/xcii187_ablation.rs` also passes after the corrections in §6:

```
running 6 tests
test one_ghost_per_memory_index_expression ... ok
test degree_one_admits_no_degree_two_monomial ... ok
test the_default_behaviour_is_unchanged ... ok
test the_modern_no_ghost_pre_store_split_is_derived ... ok
test the_ablation_has_eight_arms_at_equal_budget ... ok
test the_full_configuration_finds_the_candidate ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Full suite, `tools/cap.sh --timeout 3600 12G -- cargo test --offline`:

```
cap.sh: group=2282774 rc=0 sampled_group_peak_rss_kb=10533896 max_process_vmhwm_kb=1353576
```

`grep -c 'test result: ok'` on the log gives `143`; `grep -nE
'FAILED|panicked at|^error|test result: FAILED'` gives no matches.

Clippy:

```
$ tools/cap.sh --timeout 900 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.41s
cap.sh: group=2281696 rc=0 sampled_group_peak_rss_kb=2718704 max_process_vmhwm_kb=1100696
```

`git diff --stat` (tracked files; the two new documents and the new test are
untracked):

```
 src/tools/arith_derive/ablation.rs  | 512 +++++++++++++++++++++++++++++++++-----------------------
 src/tools/arith_derive/remainder.rs |  40 ++++-
 tests/xcii187_ablation.rs           |  65 ++++---
 3 files changed, 380 insertions(+), 237 deletions(-)
```

## 6. The XCII.187 suite was updated (explicitly)

Two tests in `tests/xcii187_ablation.rs` pinned the old, confounded arms and
would otherwise fail against the deconfounded API. They were corrected, not
deleted or weakened:

- `the_ablation_has_four_arms_at_equal_budget` →
  `the_ablation_has_eight_arms_at_equal_budget`: it now asserts eight arms equal
  to `ArmId::all()` at the shared budget (a stronger check than the old 2×2).
- `without_the_ghost_the_remainder_probe_obstructs` →
  `the_modern_no_ghost_pre_store_split_is_derived`: it now asserts the measured
  modern result (`Candidate { Decomposition }`, derived from the admitted
  partition), which is exactly the reviewer's point. The same three atoms
  (`Z_k`, `B^k*z_k`, `R`) are still checked.

The other four tests (candidate, degree-one refusal, one-ghost-per-index plan,
default behaviour) are unchanged and still pass. The new `xcii217` suite adds
the stricter union (one input, lever isolation, no historical probe, frame
observability, no acceptance field).

## 7. What this does and does not establish

- It establishes that the old "no ghost ⇒ obstruction" result was an artifact of
  the hand-built probe's basis, not of the absence of `W`: on the modern input
  the pre-store split is derived with or without `W`.
- It establishes that the frame difference needs both `W` and a degree-2 key to
  produce the correction, and that the frame is defined from the ghost.
- It does **not** run the kernel. The full arm is a proposal; no HOL verdict, no
  evaluator `OK`, no ledger change.
- The `W*C` term is Harrison's line-128 term (contamination note T11.39.10): the
  `madd` case validates the mechanism and is not blind evidence.
- The pre-store `status`/`path` are `None` by API limitation, recorded as such.
