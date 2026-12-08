# XCII.364 / T11.60.6 — certifying transformations

This receipt records the T11.60.6 follow-up: five mechanisms that previously
*identified* a syntactic pattern now must *certify* it.  The recovered
Montgomery `N·Q` relation and the shift-frame / `R = B^K` work are unchanged;
their exact relations are quoted in §6.  Nothing here is a sealed target, no
axis-a file was edited, and no commit was made.

## 1. Scope

Files changed:

- `src/tools/arith_derive/fold.rs` — the CFG-aware reaching-definition oracle,
  the preservation certificates, the survival check, the two-path conditional
  composition, the rank-aware elimination, and the factoring gate.
- `tests/xcii364_mont_discovery.rs` — call-site updates for the two new `arch`
  parameters, plus explicit assertions that the cofactor certificate drives the
  factoring and that the conditional relation names both paths.

Not changed: `TODO.md`, `research/axis-a/**`, sealed targets, the Montgomery
`N·Q` derivation, the shift frame, `ScopedPower`/`PowerPreservation`, and the
`R = B^K` alignment.

## 2. `multiplier_invariance` — CFG-aware reaching definitions (T11.60.6.1)

Replaced "count the writes in `[head, test]`" with a forward
may-reaching-definition analysis over the decoded control-flow graph.

- `StepCfg::build` sorts the decoded steps by address, adds fall-through edges,
  branch edges for conditional/unconditional branches, no successor for `ret`,
  and **closes the region** `[head, test]` with a back-edge from its last step to
  its head.  Closing the region is what lets a clobber at the region tail reach a
  use at the head on the next iteration even when the latch branch is outside the
  decoded slice.
- `StepCfg::reaching` seeds the entry with an undefined marker and computes
  reaching definitions to a fixpoint.  It separates definitions **before the
  head** (external, certificate-eligible) from definitions that are **not before
  the head** and still reach a use (clobbers, whether inside the region or in the
  loop body after the test).
- `MultiplierInvariance` is returned only when every use is dominated by a real
  definition and no clobber reaches a use.  `writes_inside` now counts the
  definitions that reach a use (zero on success); a conditional clobber on a
  reachable arm is `FrameRefusal::ClobberedInside`.  An arm that cannot reach the
  use is not a clobber.

New tests (in `fold.rs`):

- `a_conditional_clobber_reachable_from_the_use_is_refused` — `b.hs` skips the
  clobber on one arm, but the fall-through arm reaches the use; refused with
  `ClobberedInside { writes: 1 }`.
- `a_clobber_on_an_arm_that_cannot_reach_the_use_is_not_a_clobber` — a write
  inside `[head, test]` whose arm exits the loop is accepted.

## 3. `positional_correspondence` — the index survives to the access (T11.60.6.2)

The decoded shift is now only reported after establishing that the index value
survives from its producer to the memory access that consumes it.

- `shift_of` returns the producing instruction's address (or `None` when the
  index is the counter itself).
- `find_memory_access` locates the decoded `str`/`ldr` whose address mode names
  both the role's base and index.
- Any write to the index register strictly between the producer and the access
  is refused with `CorrespondenceRefusal::IndexClobberedBeforeAccess`.  For the
  counter case the lower bound is the enclosing backward-branch body's head.
  When the decoded slice does not contain the access, there is no address to
  compare against and the survival step is skipped.

Signature: `positional_correspondence(steps, arch, bound, roles, outer_steps)`.

New test: `an_index_clobbered_before_the_access_is_refused` — `sub x12,x8,#1`,
then `mov x12,#0`, then `str …, [x1, x12, …]`; refused with
`IndexClobberedBeforeAccess { index: "X12", producer: Some(0), access: 0x8, writes: 1 }`.

## 4. `conditional_source_block` — both paths composed (T11.60.6.3)

`BranchPathCondition` now carries a composition of **both** execution paths:

- fall-through (not-taken): the steps in `(branch, then_end)`; it executes the
  guarded source load;
- taken: the steps in `[target, merge)` when the guarded block ends in an
  unconditional jump to a later merge (an explicit else), otherwise empty;
- `taken_contribution` / `not_taken_contribution`: the decoded source load on
  each path;
- `taken_relation` / `not_taken_relation`: the DAG composition of each path when
  `compose_body_general` accepts it;
- `relation`: the joined conditional equation
  `contribution - not_taken - g*(taken - not_taken) = 0`, where `g` is the
  `guard_taken@<branch>` atom.  Both path contributions are present when they
  differ; when the taken path is empty its zero contribution is named by `g`.

Signature: `conditional_source_block(steps, arch, source_base, head)`.

New test: `the_conditional_source_block_composes_both_paths` — an if/else where
the fall-through loads `x13` from `X3` and the else loads `x15` from `X6`; the
joined relation mentions both `x13` and `x15` under the guard, with
`merge == 0x1c`.

## 5. `eliminate_inner_exit` — rank-aware and verified (T11.60.6.4)

- The outer relation is one exact equation, so its rank over the exits is one.
  `pivot_rank = 1`; after one still-present exit is solved, another still-present
  exit is `InnerExitRefusal::RankDeficient { exit, rank: 1 }` — it is never
  reported as a second elimination.  A dependent exit that disappears as a
  consequence of the first substitution is observed (skipped), not claimed.
- After the solve, every claimed `(exit, coefficient)` is re-checked; a surviving
  one is `InnerExitRefusal::EliminationIncomplete { exit }`.

New test: `a_second_shared_boundary_from_one_equation_is_not_eliminated` — the
fold contains `c1@X0` and `c2@X0`, and the outer relation is
`c1@X0 - c2@X0 - k = 0`; solving for `c1` then `c2` from the same equation is
refused with `RankDeficient { exit: c2@X0, rank: 1 }`.

The real Montgomery fold still eliminates exactly what the dependent algebra
removes; its output is unchanged (§6).

## 6. The recovered Montgomery relations (unchanged)

The `the_factoring_and_ratio_b_outer_sum_yield_the_candidate` output is
byte-for-byte the same as before this task.  Exact lines:

```
factored inner fold: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + N*x9@0
modulus N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; cofactor d = x9@0
outer weighted residual N*W*d:  = N*W*x9@0
DISCOVERED coefficient N = -N
DISCOVERED correction N*Q = -N*Q_X7_x9_0
eliminated relation: R_X0*x10@2 + B*R_X0*x14@2 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k))
shift-frame relation: R_X0*x10@2 + B*R_X0*x14@2 + B*Z_x1' = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
shift invariant `W*Z - N*Q`: W*Z_x1 + N*Q_X7_x9_0 =
```

The `N·Q` term is `N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k)`, with `N`
carried as a coefficient (`BasePoly::modulus()`), and the shift frame remains
`B*Z' = Z + d*N + top-carry`.

## 7. `factor_positional_products` — preservation certificate required (T11.60.6.5)

- `RegionDefinitions` now records a `PreservationCertificate` per value:
  `invariance`, `definitions_before`, `writes_inside`, `dominated`, and
  `clobber_reachable`.
- `RegionDefinitions::from_steps` derives the certificate from the same CFG-aware
  reaching definitions as `multiplier_invariance`.  `declare` records a synthetic
  certificate; the new `declare_counts` records counts **without** a certificate.
- `factor_positional_products` requires the selected cofactor to have a
  certificate that is `LoopInvariance::Invariant`, dominated, and not
  clobber-reachable; otherwise it refuses with
  `FoldRefusal::UncertifiedCofactor { value, detail }`.  The indexed-load
  `MemoryRole` recorded as `FactoredModulus::load` remains provenance only.

New tests:

- `a_cofactor_without_a_preservation_certificate_is_refused` — a load provenance
  exists and the counts look invariant, but no certificate was derived; refused
  with `UncertifiedCofactor`.
- `a_variant_cofactor_is_refused` — `d_{i+1} = d_i + 1` (written inside the
  region) is not an invariant cofactor; refused with `NonConstantCofactor`.

In the real decoded Montgomery test the xcii test now asserts the certificate
explicitly: `region.certificate("x9")` is `Invariant`, dominated, and
`clobber_reachable == false` before the factoring consumes it.

## 8. Commands and results (verbatim)

Resource state recorded before the runs: `free -g` → `total 125`, `used 14`,
`free 101`, `buff/cache 10`, `available 110`; `df -h .` → `1.3T` total,
`120G` free.  Every run used `tools/cap.sh 8G`.

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 143 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out; finished in 0.02s
cap.sh: group=207821 rc=0 sampled_group_peak_rss_kb=2606264 max_process_vmhwm_kb=2691900
```

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
cap.sh: group=209719 rc=0 sampled_group_peak_rss_kb=4618308 max_process_vmhwm_kb=3183748
```

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 143 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.86s
cap.sh: group=212212 rc=0 sampled_group_peak_rss_kb=230672 max_process_vmhwm_kb=206548
```

```
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.01s
cap.sh: group=208517 rc=0 sampled_group_peak_rss_kb=2082024 max_process_vmhwm_kb=845708
```

## 9. What is and is not certified

- Certified: every use of a multiplier is dominated by a pre-region definition
  and no definition that is not before the head reaches a use; the index value
  survives to the decoded access; both arms of the guarded source block are in
  the relation; one equation eliminates at most one still-present exit and the
  claim is verified; a cofactor is factored only with an invariant preservation
  certificate.
- Not certified, unchanged: the closed Montgomery boundary
  `B^i Z_i = X + N Q_i` still needs the destination-array loop-carried frame and
  the top-carry closure.  The shift-frame relation here is per pass; it is not a
  live machine-code proof and no sealed target moved.

`git --no-pager diff --stat` (no commit was made):

```
 src/tools/arith_derive/fold.rs  | 1024 +++++++++++++++++++++++++++++++++++++++++++++++++++++++----
 tests/xcii364_mont_discovery.rs |   37 ++-
 2 files changed, 989 insertions(+), 72 deletions(-)
```

The receipt itself is a new untracked file
(`research/receipts/xcii364-certifying-transformations.md`); `git diff --stat`
only covers the two modified tracked files.  No commit was made.
