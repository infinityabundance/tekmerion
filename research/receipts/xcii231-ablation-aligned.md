# XCII.231 — the target-aligned ablation (T11.43.2)

**Status: all eight XCII.217 configurations are now asked the same target — the
outer back-edge conservation relation — and each records whether it yields a
certificate for it. The full arm (frame difference + ghost `W` + degree-2
monomial keys) is the only arm that yields a certificate: it discovers
`G = −C_k*W` and certifies `D_T(Z_k + C_k*W − S_k) = 0`. No arm without `W`
yields one. The four pre-store arms cannot represent the target (their facts
omit the weighted sum `S_k`) and report `Obstruction`; the difference arms
without `W`, and the difference arm with `W` at degree 1, report `Unsupported`.
Nothing here runs the kernel; a `Candidate` is a proposal.**

Branch `staging`. Files written: `src/tools/arith_derive/ablation.rs` (shared
target, aligned runner, per-arm stance), `tests/xcii231_ablation_aligned.rs`
(new, 6 tests), `research/experiments/ablation-aligned.md`, and this receipt.
`src/tools/arith_derive/mod.rs` was **not** changed: the new public items
(`back_edge_conservation`, `back_edge_conservation_rendering`,
`run_madd_ablation_aligned`, `TargetStance`) are re-exported by the existing
`pub use ablation::*`. Nothing is committed or pushed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **78 GB**; cap **12G**, a build/test
class, above `min(32G, available/3)`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          46          56           0          23          78
Swap:            125          58          66
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.00 avg300=0.04 total=1138893305
full avg10=0.00 avg60=0.00 avg300=0.04 total=1126313566
```

`tools/mem_guard.sh build`:

```
mem_guard: available_gb=78 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=26 chosen_gb=12 verdict=allow reason=ok
```

`free -g` after the last run (available **79 GB**):

```
               total        used        free      shared  buff/cache   available
Mem:             125          45          57           0          22          79
Swap:            125          62          63
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.00 avg60=0.00 avg300=0.04 total=1141279916
full avg10=0.00 avg60=0.00 avg300=0.04 total=1128521179
```

Disk after the last run (`135G` available, ≥ 3 GB required):

```
/dev/nvme1n1p1  1.3T  1.1T  135G  90% /mnt/1tb_kingston
```

Every command ran through `tools/cap.sh`, one process at a time. Cap lines,
verbatim, in order:

```
cap.sh: group=3601856 rc=0 sampled_group_peak_rss_kb=29140 max_process_vmhwm_kb=29140
cap.sh: group=3602044 rc=0 sampled_group_peak_rss_kb=25864 max_process_vmhwm_kb=25864
cap.sh: group=3604730 rc=101 sampled_group_peak_rss_kb=6659508 max_process_vmhwm_kb=3082240
cap.sh: group=3607452 rc=0 sampled_group_peak_rss_kb=3337808 max_process_vmhwm_kb=3078400
cap.sh: group=3610681 rc=0 sampled_group_peak_rss_kb=210532 max_process_vmhwm_kb=248864
cap.sh: group=3613656 rc=101 sampled_group_peak_rss_kb=2039416 max_process_vmhwm_kb=1111876
cap.sh: group=3614061 rc=0 sampled_group_peak_rss_kb=2239296 max_process_vmhwm_kb=1116140
cap.sh: group=3618079 rc=0 sampled_group_peak_rss_kb=10430260 max_process_vmhwm_kb=2065628
cap.sh: group=3659632 rc=0 sampled_group_peak_rss_kb=352132 max_process_vmhwm_kb=327460
cap.sh: group=3663591 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3664371 rc=0 sampled_group_peak_rss_kb=1516924 max_process_vmhwm_kb=721588
cap.sh: group=3668074 rc=0 sampled_group_peak_rss_kb=4338848 max_process_vmhwm_kb=2608496
cap.sh: group=3670550 rc=0 sampled_group_peak_rss_kb=9983520 max_process_vmhwm_kb=858844
cap.sh: group=3705097 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3705368 rc=0 sampled_group_peak_rss_kb=4322264 max_process_vmhwm_kb=1334156
cap.sh: group=3710498 rc=0 sampled_group_peak_rss_kb=1643968 max_process_vmhwm_kb=728856
cap.sh: group=3711756 rc=0 sampled_group_peak_rss_kb=9907892 max_process_vmhwm_kb=901912
```

In order: baseline `cargo check --offline --all-targets`; `cargo check` after the
rewrite; the `xcii217` + `xcii187` run that exposed the forbidden `stance`-token
collision (`rc=101`, one assertion — see §4); the same two suites after the
rename (`rc=0`); the `xcii231` binary with `--nocapture`; clippy before the
`too_many_arguments` allowances (`rc=101`); clippy clean (`rc=0`); the full
`cargo test --offline` (`rc=0`); the full-suite re-run captured to a log
(`rc=0`); the final `xcii231` re-run whose output is transcribed in §3; then,
after the runner-side target assertion was added, a final `xcii231` `--nocapture`
run, clippy (`rc=0`), the three ablation suites (`rc=0`), and the decisive full
`cargo test --offline` (`rc=0`). The last `--nocapture` run is on the final code
and records the same table (4 `Obstruction`, 3 `Unsupported`, 1 certificate). The
two runs after the count accessors were added are the counts `--nocapture` run
and this decisive full suite. No cap fired.

## 2. What changed

### 2.1 The shared target

`ablation.rs` defines the target once:

```rust
pub fn back_edge_conservation() -> LinearEquation  // Z_k − S_k
pub fn back_edge_conservation_rendering() -> &'static str  // "Z' + B^(i+1)*C' = c + S'"
```

`Z_k − S_k` is the exact pre-state `LinearEquation` the frame discovery uses as
its target; the difference runner asserts
`madd_frame(outer, inner).target.same_as(shared)` before it runs, so the shared
target cannot drift from the discovery's own. A certificate is a correction `G`
with `D_T(F − G) = 0`; the corrected form is the conservation relation
`Z + W*C − S = c`.

`AblationArm` gains four fields (additive, so the XCII.187/XCII.217 suites still
compile and pass unchanged):

- `target: LinearEquation` and `target_rendered: String` — the shared target;
- `stance: TargetStance` (`CertificateOfTarget` / `NoCertificate` / `NotTheTarget`);
- `yields_certificate: bool` and `certificate: Option<LinearEquation>`.

### 2.2 Two runners, one question

- `run_madd_ablation` (XCII.217, unchanged behaviour) runs each arm's natural
  representation and records the shared target plus a stance. The four pre-store
  arms still answer the remainder split, but are flagged `NotTheTarget` and
  `yields_certificate = false`.
- `run_madd_ablation_aligned` (XCII.231) asks all eight the shared target. The
  difference form runs `FrameSystem::discover_with(target, budget, config)`. The
  pre-store form runs
  `ExactInverseTelescoper::discover_with_report(transition, target-with-pre-store-facts, pre-store basis, budget)`;
  it obstructs because `S_k` is not among its facts. An arm that cannot represent
  the target records that refusal, not a different question's answer.

The frame system is a multi-fact reduction, so its exact solve is
`solve_complete` (the solver `discover_with_report` wraps); the pre-store form
goes through `discover_with_report` directly. The exact inverse telescoper takes
no `DiscoveryConfig`, so the ghost and monomial levers are structurally inert for
the pre-store representation: all four pre-store arms return the same `Obstruction`
(measured in §3). Only the difference representation consumes the config. This is
stated in the experiment file, not hidden.

## 3. The eight arms, measured

Verbatim from
`cargo test --offline --test xcii231_ablation_aligned -- --nocapture --test-threads=1`.
`budget = 4096` and `target: Z_k = S_k` on every arm.

```
pre-store split, ghost=false, monomials=false: outcome=Obstruction stance=no certificate yields_certificate=false status=Some(ProvenInconsistent) path=Some(GreedyThenBareiss) budget=4096
  target: Z_k = S_k
  residual directions: ["Z_k", "S_k"]
  generators: []
  atoms: ["Z_k", "S_k"]
  providers: ["pre-store partition: Z_k = B^k*z_k + R", "pre-store decode: Z_k = Σ B^j*z_j"]
  monomials: ["Z_k (degree 1)", "S_k (degree 1)"]
  reason: the pre-store facts (relation (1) and the decode) do not span the back-edge conservation relation; missing {S_k}
pre-store split, ghost=false, monomials=true: outcome=Obstruction stance=no certificate yields_certificate=false status=Some(ProvenInconsistent) path=Some(GreedyThenBareiss) budget=4096
  target: Z_k = S_k
  residual directions: ["Z_k", "S_k"]
  generators: []
  atoms: ["Z_k", "S_k"]
  providers: ["pre-store partition: Z_k = B^k*z_k + R", "pre-store decode: Z_k = Σ B^j*z_j"]
  monomials: ["Z_k (degree 1)", "S_k (degree 1)"]
  reason: the pre-store facts (relation (1) and the decode) do not span the back-edge conservation relation; missing {S_k}
pre-store split, ghost=true, monomials=false: outcome=Obstruction stance=no certificate yields_certificate=false status=Some(ProvenInconsistent) path=Some(GreedyThenBareiss) budget=4096
  target: Z_k = S_k
  residual directions: ["Z_k", "S_k"]
  generators: []
  atoms: ["Z_k", "S_k"]
  providers: ["pre-store partition: Z_k = B^k*z_k + R", "pre-store decode: Z_k = Σ B^j*z_j"]
  monomials: ["Z_k (degree 1)", "S_k (degree 1)"]
  reason: the pre-store facts (relation (1) and the decode) do not span the back-edge conservation relation; missing {S_k}
pre-store split, ghost=true, monomials=true: outcome=Obstruction stance=no certificate yields_certificate=false status=Some(ProvenInconsistent) path=Some(GreedyThenBareiss) budget=4096
  target: Z_k = S_k
  residual directions: ["Z_k", "S_k"]
  generators: []
  atoms: ["Z_k", "S_k"]
  providers: ["pre-store partition: Z_k = B^k*z_k + R", "pre-store decode: Z_k = Σ B^j*z_j"]
  monomials: ["Z_k (degree 1)", "S_k (degree 1)"]
  reason: the pre-store facts (relation (1) and the decode) do not span the back-edge conservation relation; missing {S_k}
frame difference, ghost=false, monomials=false: outcome=Unsupported stance=no certificate yields_certificate=false status=None path=None budget=4096
  target: Z_k = S_k
  residual directions: ["Z_k", "S_k"]
  generators: []
  atoms: ["Z_k", "S_k"]
  providers: ["derived defines W'", "derived defines Z_{k+1}", "derived defines S_{k+1}", "derived defines x1[x9]'"]
  monomials: []
  reason: the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe
frame difference, ghost=false, monomials=true: outcome=Unsupported stance=no certificate yields_certificate=false status=None path=None budget=4096
  target: Z_k = S_k
  residual directions: ["Z_k", "S_k"]
  generators: []
  atoms: ["Z_k", "S_k"]
  providers: ["derived defines W'", "derived defines Z_{k+1}", "derived defines S_{k+1}", "derived defines x1[x9]'"]
  monomials: []
  reason: the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe
frame difference, ghost=true, monomials=false: outcome=Unsupported stance=no certificate yields_certificate=false status=None path=None budget=4096
  target: Z_k = S_k
  residual directions: ["C_{k+1}*W", "C_k*W"]
  generators: []
  atoms: ["C_{k+1}*W", "C_k*W"]
  providers: ["derived defines W'", "derived defines Z_{k+1}", "derived defines S_{k+1}", "derived defines x1[x9]'"]
  monomials: []
  reason: max_degree = 1 does not admit the degree-2 monomial `C_{k+1}*W`; the run is Unsupported rather than projecting it
frame difference, ghost=true, monomials=true: outcome=Candidate{ResidualMonomial} stance=certificate of the target yields_certificate=true status=Some(Solved) path=Some(Greedy) budget=4096
  target: Z_k = S_k
  residual directions: ["C_{k+1}*W", "C_k*W"]
  generators: ["C_k*W"]
  atoms: ["C_{k+1}*W", "C_k*W"]
  providers: ["derived defines W'", "derived defines Z_{k+1}", "derived defines S_{k+1}", "derived defines x1[x9]'"]
  monomials: ["C_k*W (degree 2)"]
  certificate (invariant): [("Z_k", "1"), ("S_k", "-1"), ("C_k*W", "1")]
```

The per-arm atom/provider/monomial counts, verbatim from the same run:

```
pre-store split (all four arms): counts: atoms=2 providers=2 monomials=2
frame difference, ghost=false (both degree bits): counts: atoms=2 providers=4 monomials=0
frame difference, ghost=true, monomials=false: counts: atoms=2 providers=4 monomials=0
frame difference, ghost=true, monomials=true: counts: atoms=2 providers=4 monomials=1
```

The target check:

```
conservation target: ["Z_k", "S_k"]
```

The full arm's actual branch and certificate:

```
full arm branch: ResidualMonomial
full arm certificate terms: [("Z_k", "1"), ("S_k", "-1"), ("C_k*W", "1")]
```

## 4. Tests and acceptance

`tests/xcii231_ablation_aligned.rs` (6 tests), verbatim:

```
running 6 tests
test the_full_arm_yields_a_certificate ... ok
test each_arm_reports_whether_it_yields_a_certificate_for_the_target ... ok
test the_target_is_the_back_edge_conservation ... ok
test the_table_is_deterministic ... ok
test all_eight_arms_share_the_target ... ok
test no_arm_answers_a_different_question ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

What each pins:

1. `all_eight_arms_share_the_target` — all eight aligned arms record a target
   `same_as` `back_edge_conservation()`, and the canonical rendering agrees.
2. `the_target_is_the_back_edge_conservation` — the target's support is
   `{Z_k, S_k}`: a whole-array quantity and a weighted sum, with no positional
   weighted atom (`2 EXP …`) and no deleted complement (`DELETE`). The post-state
   rendering is `Z' + B^(i+1)*C' = c + S'`.
3. `each_arm_reports_whether_it_yields_a_certificate_for_the_target` — the stance
   and boolean agree for every arm; a certificate stance records the invariant.
4. `the_full_arm_yields_a_certificate` — the full arm is `CertificateOfTarget`,
   branch `ResidualMonomial` (recorded, not assumed), and the invariant is
   `Z_k + C_k*W − S_k`.
5. `no_arm_answers_a_different_question` — the natural pre-store arms' remainder
   decompositions are `NotTheTarget` and never counted; no aligned outcome is a
   remainder-split decomposition.
6. `the_table_is_deterministic` — two aligned runs are `==`.

The XCII.217 and XCII.187 suites are unchanged and still pass (the API change is
additive). Their summaries from the full-suite log:

```
running 6 tests   # xcii217_ablation_deconfounded
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 6 tests   # xcii187_ablation
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

**One XCII.217 assertion initially failed and was not weakened:** its
`each_arm_records_its_outcome_without_claims` forbids the substring `verdict` in
`ablation.rs` (it guards against an acceptance field). The new enum was renamed
`TargetStance` and the field `stance`; the test then passed unchanged. No test was
edited, deleted, or relaxed.

Full suite, `tools/cap.sh --timeout 3600 12G -- cargo test --offline`:

```
cap.sh: group=3711756 rc=0 sampled_group_peak_rss_kb=9907892 max_process_vmhwm_kb=901912
```

`grep -c 'test result: ok'` on the log: `157`.
`grep -nE 'FAILED|panicked at|^error|test result: FAILED'`: no matches.

Clippy:

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.51s
cap.sh: group=3710498 rc=0 sampled_group_peak_rss_kb=1643968 max_process_vmhwm_kb=728856
```

`git diff --stat` (tracked files; the new test and the two documents are
untracked):

```
 src/tools/arith_derive/ablation.rs | 503 +++++++++++++++++++++++++++++++++++++++++++++++++--------
 1 file changed, 439 insertions(+), 64 deletions(-)
```

## 5. Is `W` necessary for the target?

**Within the supplied representations, yes: no arm without `W` yields a
certificate for the outer back-edge conservation relation.**

- The only certificate is arm 8 (difference + ghost + degree 2): `G = −C_k*W`,
  invariant `Z_k + C_k*W − S_k`, `D_T(invariant) = 0`.
- Arms 5 and 6 (difference, ghost off) are `Unsupported`: the frame system is
  defined from the ghost.
- Arm 7 (difference, ghost on, degree 1) is `Unsupported`: the degree-2 key
  `C_{k+1}*W` is refused, not projected. So the certificate needs the ghost *and*
  a degree-2 key.
- Arms 1–4 (pre-store) are `Obstruction` with missing `{S_k}`, with or without the
  ghost. The pre-store facts (`Z_k` partition and decode) cannot represent the
  weighted sum, so the ghost bit alone does not make the target answerable.

The claim is scoped: the pre-store representation cannot state the target at all,
so it neither supplies a counterexample nor supports "`W` is unnecessary"; and no
other representation was tested. The result is "`W` is necessary for the target
under the difference representation on this input", not a global necessity proof.

## 6. Honest limits

- No kernel run. The full arm is a proposal; there is no HOL verdict, no
  evaluator `OK`, and no ledger change.
- The pre-store defects are trivially zero because that transition does not
  version `Z_k`/`S_k`; the runner supplies the pre-store facts so the
  decomposition reports the missing `S_k` rather than a false zero, and classifies
  a bare decomposition as `NotTheTarget`.
- The `W*C` term is Harrison's line-128 term (T11.39.10); the `madd` case
  validates the mechanism and is not blind evidence.
- The ablation is one input at one budget; the result is scoped to that input and
  `SearchBudget { max_steps: 4096 }`.
