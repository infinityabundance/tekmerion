# XCII.195 — five-configuration `madd` experiment: session receipt

- **Date:** 2026-12-06
- **Branch:** `staging`
- **HEAD at start:** `267a4a3`
- **Scope:** `src/tools/arith_derive/configs.rs` (new), `src/tools/arith_derive/mod.rs`
  (export), `tests/xcii195_configs.rs` (new),
  `research/experiments/five-configurations.md` (new), Table E in
  `research/04-NOVELTY-REGISTER.md`, this receipt.
- **Not touched:** `src/tools/emit.rs`; the `arith_derive` modules `coarsen`,
  `signature`, `multiscale`, `destination`, `inverse`, `solve`, `construct`,
  `ghost`, `remainder`, `lift`, `expr`; `capture_outcome.rs`; `coverage.csv`;
  `TODO.md`; HOL files.

## Resource pre-flight (before any build)

`free -g` (start):

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          92           0          16         107
Swap:            125          27          98
```

`cat /proc/pressure/memory` (start):

```
some avg10=0.00 avg60=0.21 avg300=0.62 total=1062790473
full avg10=0.00 avg60=0.21 avg300=0.60 total=1053875805
```

`tools/mem_guard.sh build`:

```
mem_guard: available_gb=105 full_avg10=0.72 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

`tools/mem_guard.sh test` (before `cargo test`):

```
mem_guard: available_gb=106 full_avg10=0.06 class=test class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

All commands ran through `tools/cap.sh 12G`, one build at a time. Verbatim cap
lines:

```
cap.sh: group=1205304 rc=0 sampled_group_peak_rss_kb=485096 max_process_vmhwm_kb=478580   # cargo check --offline --lib
cap.sh: group=1210626 rc=0 sampled_group_peak_rss_kb=2150060 max_process_vmhwm_kb=1076168  # cargo clippy --all-targets -D warnings
cap.sh: group=1211754 rc=0 sampled_group_peak_rss_kb=5424436 max_process_vmhwm_kb=1766780  # cargo test --offline (all)
cap.sh: group=1222129 rc=0 sampled_group_peak_rss_kb=301520 max_process_vmhwm_kb=277592    # cargo test --offline (all, re-run to capture log)
cap.sh: group=1225713 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0              # cargo test --offline --test xcii195_configs -- --nocapture
```

The per-arm `peak_memory_kb` is `None`: the five arms share one process, so a
per-arm high-water mark is not attributable. The process-level cap sample above
is the measured figure; it is not divided across arms in the code.

## Clippy

Command:

```
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
```

Result: `rc=0`, no diagnostics.

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.08s
```

## Tests

Command:

```
tools/cap.sh 12G -- cargo test --offline
```

Result: `rc=0`. Totals across every test binary and the doc-tests, summed from the
`test result:` lines in the captured log:

```
passed=1421 failed=0 ignored=7
```

No pre-existing test was weakened or deleted; the only changes to existing code
are the two registration lines in `src/tools/arith_derive/mod.rs`.

## The experiment output (verbatim)

Command:

```
tools/cap.sh 12G -- cargo test --offline --test xcii195_configs -- --nocapture
```

```
running 6 tests
the (q, -q) cancellation: coarse_is_zero=true detail_is_zero=false must_refuse=true
two-word carry whose errors cancel in the coarse sum: coarse_is_zero=true detail_is_zero=false must_refuse=true
memory partition whose affected and unaffected terms cancel: coarse_is_zero=true detail_is_zero=false must_refuse=true
loop-exit-only discrepancy: coarse_is_zero=true detail_is_zero=false must_refuse=true
test every_adversarial_case_must_refuse ... ok
C: Candidate { description: "residual-monomial discovery: generators [C_k*W], potential terms [-1*C_k*W]" }
D: Candidate { description: "retrieved UnmatchedWeightedBoundary at GroupCarriers (exact shape match: true); the retrieved refinement equals C's discovered refinement [-1*C_k*W]" }
AFlat: budget=4096 atoms=5 providers=2 monomials=4 human_interventions=0 coarse_is_zero=false detail_is_zero=true
  outcome: Obstruction { directions: ["W*x6", "W*x7", "W*x6'", "W*x7'"] }
BCoarsenStatic: budget=4096 atoms=3 providers=1 monomials=2 human_interventions=1 coarse_is_zero=false detail_is_zero=true
  outcome: Candidate { description: "supplied coarse generator `C*W`; solver coefficient -1; potential `-1*C*W`; no residual-monomial rule (one supplied fact)" }
CCoarsenInverse: budget=4096 atoms=3 providers=1 monomials=2 human_interventions=0 coarse_is_zero=false detail_is_zero=true
  outcome: Candidate { description: "residual-monomial discovery: generators [C_k*W], potential terms [-1*C_k*W]" }
DCoarsenSignature: budget=4096 atoms=3 providers=1 monomials=2 human_interventions=1 coarse_is_zero=false detail_is_zero=true
  outcome: Candidate { description: "retrieved UnmatchedWeightedBoundary at GroupCarriers (exact shape match: true); the retrieved refinement equals C's discovered refinement [-1*C_k*W]" }
EMultiresolution: budget=4096 atoms=0 providers=0 monomials=0 human_interventions=0 coarse_is_zero=true detail_is_zero=true
  outcome: NotRun("the madd frame yields one observation per resolution (Flat, GroupCarriers); `trajectory` refuses a mixed-resolution slice, and no second aligned observation at a single resolution is derivable from the single decoded frame. Producing drift/slew would require fabricating a trajectory, so E is not run")
human interventions: A=0 B=1 C=0 D=1 E=0
test no_configuration_accepts_a_coarse_zero_with_detail ... ok
test signature_matching_retrieves_the_discovered_refinement ... ok
test the_configurations_are_distinct_and_recorded ... ok
test human_interventions_are_counted ... ok
A: Obstruction { directions: ["W*x6", "W*x7", "W*x6'", "W*x7'"] }
C: Candidate { description: "residual-monomial discovery: generators [C_k*W], potential terms [-1*C_k*W]" }
test the_flat_arm_obstructs_where_the_coarsened_arm_candidates ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## What `human_interventions` counted

- **A = 0.** The flat solver is run with no columns; nothing target-specific is
  supplied.
- **B = 1.** The coarse generator `W*C` is supplied. This is the whole point of
  "static inference": the correction is handed in, not discovered from the
  residual support.
- **C = 0.** The residual-monomial rule derives the generator `W*C_k` from the
  reduced frame residual; no target-specific fact is supplied.
- **D = 1.** The bank entry is seeded with the `madd` coarse shape **and** C's
  discovered refinement. D is a retrieval-fidelity check, not independent
  discovery; the seeded refinement is the supplied fact.
- **E = 0.** E did not run.

## Honesty notes

- **D's class choice.** The brief names `WholeArrayWithLocalWrite` /
  `UnmatchedWeightedBoundary`. The `madd` coarse frame residual is the
  weighted-boundary shape `W*C - B*W*C'`, so D seeds the bank with
  `UnmatchedWeightedBoundary`, whose representative has that shape.
  `WholeArrayWithLocalWrite` is the destination-partition class (representative
  `Z - z`), whose shape key is different and would not retrieve this observation;
  seeding it with the weighted shape would mislabel the class. This note records
  the choice rather than hiding it.
- `madd` is a known target. This experiment is **engineering, not independent
  evidence**, and the `madd` contamination note in
  `research/04-NOVELTY-REGISTER.md` §D.3 still applies.
- No configuration claims proof acceptance; every outcome is a candidate,
  obstruction, unsupported, or not-run.
- E is `NotRun` with the exact reason; no trajectory was fabricated.
- The rebuilt flat/grouped residuals in `configs.rs` are cross-checked against
  `measure_madd_levels` by monomial count before any result is reported; a
  disagreement yields `NotRun`, not a mixed construction.

## Post-run resources

`free -g` (end):

```
               total        used        free      shared  buff/cache   available
Mem:             125          17          92           0          16         108
Swap:            125          29          96
```

`cat /proc/pressure/memory` (end):

```
some avg10=0.89 avg60=0.97 avg300=0.63 total=1064648964
full avg10=0.76 avg60=0.87 avg300=0.58 total=1055588815
```

## Tree

`git diff --stat` (tracked changes):

```
research/04-NOVELTY-REGISTER.md | 76 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/mod.rs   |  2 ++
 2 files changed, 78 insertions(+)
```

New (untracked) files:

```
src/tools/arith_derive/configs.rs
tests/xcii195_configs.rs
research/experiments/five-configurations.md
research/receipts/xcii195-configs.md
```

`research/04-NOVELTY-REGISTER.md` is modified by this session (appended `## Table E`),
and `src/tools/arith_derive/mod.rs` by two registration lines (`mod configs;` and
`pub use configs::*;`). No other tracked file changed.

`git status --porcelain` (end):

```
 M research/04-NOVELTY-REGISTER.md
 M src/tools/arith_derive/mod.rs
?? research/experiments/five-configurations.md
?? research/receipts/xcii195-configs.md
?? src/tools/arith_derive/configs.rs
?? tests/xcii195_configs.rs
```
