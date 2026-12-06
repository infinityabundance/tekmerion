# XCII.187 — the equal-budget ablation for the `madd` discovery (T11.40.9.3) and one ghost per memory-index expression (T11.40.10.1)

**Status: the pre-registered 2×2 ablation runs at equal budget on the real
decoded `madd` chain and reproduces the expectation. A3 (ghost + monomials)
returns a `Candidate` on the `ResidualMonomial` branch with the generator
`C_k*W`; A0 and A2 (no ghost) return an `Obstruction` naming
`{Z_k, B^k*z_k, R}`; A1 (ghost without monomials) is `Unsupported` because a
degree-2 key `C_{k+1}*W` is refused rather than projected. The memory-index plan
maps `i+j` to exactly one ghost that resets at the outer step. Nothing here runs
the kernel; a `Candidate` is a proposal.**

Branch `staging`. This change adds `src/tools/arith_derive/ablation.rs`, the
`DiscoveryConfig` / `discover_with` surface and the memory-index plan in
`src/tools/arith_derive/ghost.rs`, its registration in `mod.rs`,
`tests/xcii187_ablation.rs`, and this receipt. No other source file is touched.
No branch is created, nothing is committed, and nothing is pushed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **107 GB**; cap **12G**, the build/test
class, far below `min(32G, available/3)`):

```
              total        used        free      shared  buff/cache   available
Mem:             125          18          93           0          15         107
Swap:            125          23         102
```

`/proc/pressure/memory` before the first run:

```
some avg10=1.11 avg60=3.50 avg300=1.55 total=1052229828
full avg10=1.09 avg60=3.43 avg300=1.51 total=1043676511
```

`free -g` after the last run (available **106 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          18          92           0          15         106
Swap:            125          22         103
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.73 avg60=0.49 avg300=0.58 total=1053132297
full avg10=0.73 avg60=0.46 avg300=0.55 total=1044512530
```

Disk after the last run: `158G` available on the project volume (≥ 3 GB
required). Every command ran through `tools/cap.sh`, one process at a time, at
12G. No cap fired. Cap lines, verbatim:

```
cap.sh: group=864178 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0        # xcii176 remainder probe (pre-check)
cap.sh: group=888219 rc=0 sampled_group_peak_rss_kb=5726048 max_process_vmhwm_kb=3053488  # xcii187 --no-run
cap.sh: group=890713 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0        # xcii187 --nocapture
cap.sh: group=901694 rc=0 sampled_group_peak_rss_kb=265416 max_process_vmhwm_kb=235564   # full suite --test-threads=1
cap.sh: group=905308 rc=0 sampled_group_peak_rss_kb=2179656 max_process_vmhwm_kb=1087196  # clippy -D warnings
cap.sh: group=906417 rc=0 sampled_group_peak_rss_kb=265652 max_process_vmhwm_kb=236124   # full suite (default threading)
```

## 2. The four arms, measured

All four arms ran with one shared `SearchBudget { max_steps: 4096 }` on the same
decoded `outer`/`inner`. The direction list is each residual monomial rendered;
the missing set is the obstruction's `missing` dependencies.

| arm | ghost | monomials | probe | outcome | status | path | residual directions | generators | budget |
|---|---|---|---|---|---|---|---|---|---|
| A0 `A0NoGhostNoMonomials` | off | off | XCII.175 pre-store remainder probe | `Obstruction` | `ProvenInconsistent` | `GreedyThenBareiss` | `Z_k`, `B^k*z_k`, `R` | — | 4096 |
| A1 `A1GhostNoMonomials` | on | off (1) | frame `discover_with` | `Unsupported` | — | — | `C_{k+1}*W`, `C_k*W` | — | 4096 |
| A2 `A2NoGhostMonomials` | off | on (2) | XCII.175 pre-store remainder probe | `Obstruction` | `ProvenInconsistent` | `GreedyThenBareiss` | `Z_k`, `B^k*z_k`, `R` | — | 4096 |
| A3 `A3GhostAndMonomials` | on | on (2) | frame `discover_with` | `Candidate { ResidualMonomial }` | `Solved` | `Greedy` | `C_{k+1}*W`, `C_k*W` | `C_k*W` | 4096 |

In the table `B^k*z_k` abbreviates the rendered weighted atom
`2 EXP (64 * x9) * x1[x9]` and `R` abbreviates the rendered deleted positional
sum; the exact strings are given below.

Residual directions and generators, verbatim from the run:

```
A0 residual directions: ["Z_k", "2 EXP (64 * x9) * x1[x9]",
  "nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])"]
A0 generators: []
A0 missing: Z_k, 2 EXP (64 * x9) * x1[x9],
  nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])   -- i.e. {Z_k, B^k*z_k, R}

A1 residual directions: ["C_{k+1}*W", "C_k*W"]
A1 generators: []
A1 reason: max_degree = 1 does not admit the degree-2 monomial `C_{k+1}*W`;
  the run is Unsupported rather than projecting it

A2 residual directions: ["Z_k", "2 EXP (64 * x9) * x1[x9]",
  "nsum ({j | j < P} DELETE x9) (\\j. 2 EXP (64 * j) * x1[j])"]
A2 generators: []

A3 residual directions: ["C_{k+1}*W", "C_k*W"]
A3 generators: ["C_k*W"]
A3 potential: -C_k*W        A3 invariant: Z_k + C_k*W - S_k
```

A3 is the correction `I = Z_k + W*C_k - S_k` discovered from the residual
monomials: the residual is `C_k*W - B*C_{k+1}*W`, the generator `C_k*W` is read
off it, and the potential is `-C_k*W`.

The observed outcomes match the pre-registration: A0/A2 `Obstruction`, A3
`Candidate`, A1 `Unsupported` (the pre-registration allowed
"obstruction/unsupported" for A1). The experiment was not adjusted to produce
this.

## 3. How the no-ghost arms are defined (and a recorded difference)

A `FrameSystem` is defined **from** the exponential ghost, so the two no-ghost
arms are not frame runs. Per the brief they use the pre-store remainder probe
`Z_k = B^k*z_k + R`, the probe XCII.175 ran. That probe admits only the decoded
per-pass step and the decoded inner summary as local facts and omits `R` and the
positional weight from its basis; it obstructs with `{Z_k, B^k*z_k, R}`.

The modern `discover_madd_remainder` (XCII.176/177) **derives** the remainder
because it additionally admits the memory partition and the decode as justified
local facts. Running it for A0/A2 would report `Candidate`, not the
pre-registered `Obstruction`. Measured, from
`tests/xcii176_symbolic_weights::the_remainder_is_derived_when_the_basis_contains_the_partition`:

```
Z_k = B^k*z_k + R discovered from:
  (1)*[pre-store partition: Z_k = B^k*z_k + R] + (1)*[pre-store decode: Z_k = Σ B^j*z_j]
```

So the harness reconstructs the XCII.175 probe from `decoded_madd_relations` — the
ghost-free decoding half of `discover_madd_remainder` — with the XCII.175 basis
(accumulator words, carried low/high, destination limb old/new, partial sum, and
the memory-array quantity `Z_k`). This keeps the no-ghost arms genuinely free of
`W`; the difference between the historical probe and the modern function is
recorded here, not hidden.

A0 and A2 are structurally identical: the monomial lever (`max_degree`) is only
consumed by the frame path, so monomial keys without the ghost do nothing. That
is itself the result — monomials alone do not name the correction.

## 4. The two levers are switchable without changing defaults

`src/tools/arith_derive/ghost.rs`:

* `DiscoveryConfig { exponential_ghost: bool, max_degree: u8 }`, with
  `full()` (`true`, 2) and `ablated(exponential_ghost, monomials)` (`max_degree`
  is 2 when monomials are on, 1 when off); `Default` is `full()`.
* `FrameSystem::discover_with(target, budget, config)`; `discover(target, budget)`
  delegates to `discover_with(..., DiscoveryConfig::full())`, so default
  behaviour is unchanged.
* `max_degree < 2` finds the first key with more than one factor in the target or
  the reduced residual and returns `DiscoveryOutcome::Unsupported` with the
  offending monomial recorded in `FrameDiscoveryResult::reason`; it never
  projects the key. Example (A1): `max_degree = 1 does not admit the degree-2
  monomial C_{k+1}*W`.
* `exponential_ghost == false` returns `Unsupported` from `discover_with` (a
  frame cannot be built without the ghost); the harness uses the remainder probe
  for those arms instead.

## 5. One ghost per memory-index expression (T11.40.10.1)

`ghost.rs` defines the typed plan:

```rust
pub struct MemoryIndexGhost {
    pub index_expression: String,
    pub ghost: ExponentialGhost,
    pub resets_at_outer_step: bool,
}
pub fn plan_memory_index_ghosts(indices: &[String], outer_counter: &str)
    -> Vec<MemoryIndexGhost>;
```

`plan_memory_index_ghosts(&["i+j".to_string()], "i")` yields exactly one ghost
whose `index_expression` is `i+j`, whose `ghost.index()` is `i+j`, and whose
`resets_at_outer_step` is `true`; it is not split into `i` and `j`, so the frame
degree stays 2 rather than 3. Duplicate expressions are deduplicated, and the
pure outer-counter ghost (`"i"` with outer `"i"`) does not reset. **This is a
typed plan and a unit test only; it is not asserted to be used by `emit`.**

## 6. Tests and acceptance

`tests/xcii187_ablation.rs` (6 tests), verbatim summary from
`cargo test --offline --test xcii187_ablation -- --nocapture --test-threads=1`:

```
running 6 tests
test degree_one_admits_no_degree_two_monomial ... ok
test one_ghost_per_memory_index_expression ... ok
test the_ablation_has_four_arms_at_equal_budget ... ok
test the_default_behaviour_is_unchanged ... ok
test the_full_configuration_finds_the_candidate ... ok
test without_the_ghost_the_remainder_probe_obstructs ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=890713 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The six behaviours map to the brief:

1. `the_ablation_has_four_arms_at_equal_budget` — four arms, each records
   `budget = 4096`.
2. `the_full_configuration_finds_the_candidate` — A3 is `Candidate` on
   `DiscoveryBranch::ResidualMonomial`, `Solved`/`Greedy`.
3. `without_the_ghost_the_remainder_probe_obstructs` — A0 is `Obstruction` with
   the `{Z_k, B^k*z_k, R}` directions.
4. `degree_one_admits_no_degree_two_monomial` — `max_degree = 1` on the degree-2
   system is `Unsupported`, with the reason recorded.
5. `one_ghost_per_memory_index_expression` — `["i+j"]` yields one resetting ghost.
6. `the_default_behaviour_is_unchanged` — `discover == discover_with(full)` on the
   `madd` input.

Full suite, `tools/cap.sh --timeout 3600 12G -- cargo test --offline`
(default threading):

```
rc=0
ok-blocks: 120          # `test result: ok` blocks
failure-lines: (none)   # no FAILED / panicked at / ^error / test result: FAILED
cap.sh: group=906417 rc=0 sampled_group_peak_rss_kb=265652 max_process_vmhwm_kb=236124
```

The same suite with `--test-threads=1` also passes (`rc=0`, 120 blocks, no
failures; `cap.sh: group=901694 rc=0 sampled_group_peak_rss_kb=265416
max_process_vmhwm_kb=235564`). Summing the per-binary `test result` lines gives
`passed_total=1384`, `ignored_total=7` (computed from the log, not typed).

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.37s
cap.sh: group=905308 rc=0 sampled_group_peak_rss_kb=2179656 max_process_vmhwm_kb=1087196
```

`git diff --stat` (tracked files; the two new files are untracked):

```
 src/tools/arith_derive/ghost.rs | 214 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/tools/arith_derive/mod.rs   |   2 +
 2 files changed, 214 insertions(+), 2 deletions(-)
```

Untracked additions: `src/tools/arith_derive/ablation.rs`,
`tests/xcii187_ablation.rs`, and this receipt. No other file is modified: no
`emit.rs`, no `inverse/solve/remainder/expr/construct`, no `capture_outcome.rs`,
no `coverage.csv`, no `TODO.md`, no HOL file, and no existing test is weakened or
deleted. `inverse.rs` needed no change (the existing `discover_with_report`
supplies the solver status/path for the probe arms).

## 7. What this does and does not establish

* It establishes that, at equal budget on the real decoded `madd` chain, the
  ghost and monomial keys are jointly necessary for the `ResidualMonomial`
  candidate: removing either removes the candidate. This is a statement about
  the supplied representation and basis, not an impossibility proof.
* It does **not** run the kernel. A3 is a proposal; no HOL verdict, no evaluator
  `OK`, no ledger change.
* The `W*C` term is Harrison's line-128 term (contamination note T11.39.10): the
  `madd` case validates the mechanism and is not blind evidence.
* The memory-index plan is a typed plan and a test; no emitter integration is
  claimed.
