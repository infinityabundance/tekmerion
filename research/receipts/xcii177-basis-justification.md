# XCII.177 — justified basis facts and the weighted recurrence (T11.38.4, T11.38.5)

**Status: every admitted basis fact now carries a `Justification`, `discover`
refuses an unjustified fact with a typed error, and the real decoded `madd`
chain derives all five relations — the XCII.176 obstruction at (5) is closed by
the partial-sum extension, justified by the registered kernel lemma
`NSUM_APPEND_ONE`.**

XCII.176 admitted the memory-sum partition "as a basis fact" without saying why
it was allowed to use it, and left the weighted recurrence

```text
S_{k+1} = S_k + 2 EXP (64*x9) * nsum {k | k < N} (\k. x11 k * x12 k)     (5)
```

obstructed.  This change makes the admission explicit and machine-checked:

* `Justification` is a new typed field on every `LocalEquation` (and every
  `BasisElement`).  The justifying shapes are `Definitional { expansion }` —
  equal by unfolding a definition, with the expansion recorded — and
  `KernelLemma { binding }` — an instance of a lemma already registered in
  `research/axis-a/kernel-lemmas.json` (id + statement digest).  `Decoded` marks
  a relation derived from the transition; `Unjustified` marks an assumption.
* `discover`/`discover_detailed` **refuse** an unjustified fact with the typed
  `InverseRefusal::UnjustifiedBasisFact { label }` before any solve touches it
  (the trait maps it to `DiscoveryOutcome::Unsupported`, so no candidate is
  produced).
* The partial-sum extension `S_{k+1} = S_k + B^k P_k` is added to the admissible
  fact set of the weighted probe, justified by `NSUM_APPEND_ONE` (`hyps=0`).
  On the real chain the solver now returns a candidate for (5), so all five
  relations derive.

The emitted artifact is byte-identical (`396509` B, `sha256=2044bbc1…`), the
capture stays `Residual` at 4 subgoals (`e79ec552…`), no evaluator is run, the
ledger is untouched at 253, and the six anchors are byte-identical.  This is a
derivation-provenance and typing change, not a new formula and not a kernel
proof.

Branch `staging`.  One commit touches `src/tools/arith_derive/inverse.rs`,
`partition.rs`, `remainder.rs`, `tests/xcii177_basis_justification.rs`, the
superseded XCII.175/XCII.176 tests, this receipt, `TODO.md`, and `CHANGELOG.md
[Unreleased]`.  No branch is created.  `ledger/`, aggregates, `REPORT.md`,
`.bench/**` (read/execute only), evaluator/setup/objects, `xcii58-madd-shifts.md`,
README and tags are untouched.  No `.o` is committed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **109 GB**; `cap = min(32G,
available/3) ≈ 32G`, sized to the task — 12G build/test, 3G capture):

```
              total        used        free      shared  buff/cache   available
Mem:             125          15          96           0          13         109
Swap:            125          15         109
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.14 avg60=0.87 avg300=0.96 total=1019751847
full avg10=0.14 avg60=0.84 avg300=0.91 total=1012833095
```

`free -g` after the last run (available **110 GB**) and the final pressure:

```
              total        used        free      shared  buff/cache   available
Mem:             125          14          93           0          17         110
Swap:            125          17         107
some avg10=2.20 avg60=1.58 avg300=0.88 total=1022456697
full avg10=2.10 avg60=1.51 avg300=0.83 total=1015417679
```

Every build/test/clippy command ran through `tools/cap.sh`, one process at a
time (`--test-threads=1`), at **12G** (the build class).  The HOL capture ran at
**3G** (the `madd` proof class).  No cap fired.  Cap lines, verbatim:

```
cap.sh: group=304226 rc=0 sampled_group_peak_rss_kb=1532312 max_process_vmhwm_kb=1672480    # cargo build --lib (12G)
cap.sh: group=305658 rc=0 sampled_group_peak_rss_kb=5374376 max_process_vmhwm_kb=2832548    # xcii177 tests (12G)
cap.sh: group=308149 rc=0 sampled_group_peak_rss_kb=9904 max_process_vmhwm_kb=1668          # xcii175+xcii176 tests (12G)
cap.sh: group=308314 rc=0 sampled_group_peak_rss_kb=4568760 max_process_vmhwm_kb=363556     # cargo build --bins (12G)
cap.sh: group=310910 rc=20 sampled_group_peak_rss_kb=183928 max_process_vmhwm_kb=188476     # madd capture (3G); rc=20 is Residual, not a cap
cap.sh: group=313396 rc=0 sampled_group_peak_rss_kb=2032848 max_process_vmhwm_kb=1038720    # clippy -D warnings (12G)
cap.sh: group=314491 rc=0 sampled_group_peak_rss_kb=213076 max_process_vmhwm_kb=193376      # six anchors (12G)
cap.sh: group=314642 rc=0 sampled_group_peak_rss_kb=4159180 max_process_vmhwm_kb=1323488    # full suite (12G)
```

## 2. The justification type

`src/tools/arith_derive/inverse.rs`:

```rust
pub enum Justification {
    Unjustified,                                     // an assumption; refused
    Definitional { expansion: String },              // equal by unfolding
    KernelLemma { binding: KernelLemmaBinding },     // id + statement digest
    Decoded,                                         // derived from the transition
}
```

`is_justified()` is true for everything but `Unjustified`.  `LocalEquation`
gains `new` (decoded), `basis_fact`, `definitional`, `kernel_lemma`,
`unjustified`, and `justification()`; `IntermediateRelation` records the
justification of each used term.  `discover_detailed` checks every
`target.local()` fact up front and returns

```rust
InverseRefusal::UnjustifiedBasisFact { label }
```

for the first unjustified one — before `transition_facts` or the exact solve, so
the fact is never used.  Used `BasisElement`s are checked in `check_non_vacuous`
(after the constrained/contributing checks, so the existing non-vacuity refusals
still fire first).  A fact's justification is therefore not advisory.

The two registered bindings cited here are constants next to the existing
`KernelLemmaBinding` values:

```rust
pub const NSUM_APPEND_ONE_LEMMA = KernelLemmaBinding {
    id: "NSUM_APPEND_ONE",
    statement_digest: "a4233558681afb07ecef13a90e073853f688b4abf39a41fba675138d22c1da5c",
};
pub const BIGNUM_FROM_MEMORY_POINTWISE_FRAME_LEMMA = KernelLemmaBinding {
    id: "BIGNUM_FROM_MEMORY_POINTWISE_FRAME",
    statement_digest: "ea7b3244bfa8d0ab24327b01653a2ac4a38844a68fa29e1be9e6bd7edd8dd28e",
};
```

Both entries are in `research/axis-a/kernel-lemmas.json` with `hyps=0`, mask
`[1,2,3]`; the test `a_kernel_lemma_fact_cites_the_registered_digest` extracts
the `statement_sha256` recorded for `NSUM_APPEND_ONE` from the registry and
asserts the cited digest equals it.

## 3. Which basis facts are definitional, which cite lemmas

Explicit list, as required.  "Basis fact" here is an admitted `LocalEquation`
the decomposition solves over; the decoded per-pass step and inner summary are
`Decoded` (derived from the transition, not assumptions).

| Fact | Kind | Justification |
|---|---|---|
| pre-store partition `Z_k = B^k z_k + R` | definitional | expansion from `MemoryPartition::definitional_expansion()`: unfold `WeightedPartialSum` (`nsum` over `{j \| j < P}`) and split at `j = x9` |
| pre-store decode `Z_k = Σ_{j<P} B^j z_j` | definitional | `Z_k` is defined as the decoded whole-array quantity |
| post-store decode `Z_{k+1} = Σ_{j<P} B^j z'_j` | definitional | `Z_{k+1}` is defined as the decoded whole-array quantity |
| store-frame partition `Z_{k+1} = B^k z'_k + R` | kernel lemma | `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` (`ea7b3244…`), the pointwise store frame (a store touches only limb `x9`) |
| partial-sum extension `S_{k+1} = S_k + B^k P_k` | kernel lemma | `NSUM_APPEND_ONE` (`a4233558…`), the append law `nsum {k<SUC n} f = nsum {k<n} f + f n`, applied to the running sum `S_i = Σ_{j<i} B^j P_j` |
| decoded per-pass step, decoded inner summary | decoded | the instruction/loop semantics the run is about (not admitted) |

No window/diagonal definition fact was required for relation (5): the inner
diagonal is the decoded contribution atom `P_k` (the inner-summary partial sum),
and the extension needs only the append law over the outer pass `x9`.

## 4. The derivation completes (measured)

`tests/xcii177_basis_justification.rs::the_madd_decomposition_is_complete_or_the_obstruction_is_named`
on the real decoded `madd` chain prints:

```text
Z_k = B^k*z_k + R derived from:
  (1)*[pre-store partition: Z_k = B^k*z_k + R] (definitional)
  + (1)*[pre-store decode: Z_k = Σ B^j*z_j] (definitional)
A = z'_k + B*C_{k+1} derived from:
  (1)*[A = C_k + z_k + P_k] (decoded) + (-1)*[decoded per-pass step] (decoded)
Z_{k+1} = B^k*z'_k + R derived from:
  (1)*[store-frame partition: Z_{k+1} = B^k*z'_k + R] (kernel-lemma)
  + (1)*[post-store decode: Z_{k+1} = Σ B^j*z'_j] (definitional)
S_{k+1} = S_k + B^k*P_k derived from:
  (1)*[partial-sum extension: S_{k+1} = S_k + B^k*P_k] (kernel-lemma)
```

All four probes are `Candidate`, i.e. all five relations (the per-pass probe
carries both (2) and (3)) are derived and each decomposition replays its target
exactly (`same_as`).  `obstruction_summary()` is `None`.  Relation (5) is derived
as `(1)*[partial-sum extension]`: it is the append law, not a linear consequence
of the decoded per-pass step — the honest reading is that (5) is *definitional*
in the running sum, which is exactly what `NSUM_APPEND_ONE` states.

## 5. Exit result (measured)

Sealed capture against the stamped kernel and the genuine prelude, reusing the
existing object and query, **3G cap**:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii177/final
emitted tactic: …/emitted.tactic bytes=396509 sha256=2044bbc149c03ebeda042cc163626c12e0020418e94aa49871d65949a343d95c
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=5e2c30f42147906bd20537c128d2d97f973b83a10d4a7e498567c8f504e41f21
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5",
  "snapshot_bytes":17729, "verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=310910 rc=20 sampled_group_peak_rss_kb=183928 max_process_vmhwm_kb=188476
```

The artifact is byte-identical to XCII.176 (`396509` B, `2044bbc1…`) and the
snapshot is reproduced exactly (`e79ec552…`).  That is expected: `emit.rs` was
not changed (it already consumes the discovered remainder split, relation (1)),
and the new justification does not alter the emitted formula.  `EMITTED_SUBGOALS=4`,
so the evaluator is **not** run (the brief runs it only on 0 subgoals).  The four
remaining goals are the XCII.173 set: inner exit arithmetic, inner body tail,
outer body tail, and outer back edge — kernel arithmetic closure, not the
`Rghost` representation.

## 6. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii177/anchors`):

```
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.50s
cap.sh: group=314491 rc=0 sampled_group_peak_rss_kb=213076 max_process_vmhwm_kb=193376
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii177/anchors/arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii177/anchors/arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .bench/xcii177/anchors/x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  .bench/xcii177/anchors/x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  .bench/xcii177/anchors/x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  .bench/xcii177/anchors/x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 7. Tests, clippy, full suite, ledger

The five new tests (`tests/xcii177_basis_justification.rs`):

```
running 5 tests
test a_definitional_fact_records_its_expansion ... ok
test a_kernel_lemma_fact_cites_the_registered_digest ... ok
test an_unjustified_basis_fact_is_refused ... ok
test the_madd_decomposition_is_complete_or_the_obstruction_is_named ... ok
test the_partial_sum_extension_is_derived_from_nsum_append ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=305658 rc=0 sampled_group_peak_rss_kb=5374376 max_process_vmhwm_kb=2832548
```

The updated XCII.175/XCII.176 tests (relation (5) now derived):

```
     Running tests/xcii175_remainder.rs
running 3 tests
test the_discovered_decomposition_replays_exactly ... ok
test the_hand_written_ghost_is_no_longer_used_on_the_madd_path ... ok
test the_remainder_and_the_weighted_recurrence_are_derived ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

     Running tests/xcii176_symbolic_weights.rs
running 4 tests
test a_symbolic_exponent_is_a_weight_not_a_coefficient ... ok
test the_canonical_complement_is_not_used_when_the_derivation_succeeds ... ok
test the_partition_identity_is_available_to_the_telescoper ... ok
test the_remainder_is_derived_when_the_basis_contains_the_partition ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; final block: test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.15s
cap.sh: group=314642 rc=0 sampled_group_peak_rss_kb=4159180 max_process_vmhwm_kb=1323488
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.84s
cap.sh: group=313396 rc=0 sampled_group_peak_rss_kb=2032848 max_process_vmhwm_kb=1038720
```

`research/axis-a/evidence-keys.csv` has **253** data rows and is not modified;
no ledger or aggregate file is touched.

## 8. What remains uncertified by the kernel

* **No HOL verdict.** Nothing here runs the kernel as a proof; the capture is
  `Residual` at 4 subgoals (`e79ec552…`).  No evaluator run, no judge
  `OK`/`PROFILE`; both `madd` rows stay `superseded`, ledger 253.
* **The facts are justified, not proved here.** The definitional facts are
  recorded expansions of the finite `nsum`; the kernel-lemma facts cite
  `hyps=0` registrations (`NSUM_APPEND_ONE`,
  `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`).  The derivation *consumes* those
  registrations; it does not re-prove them.
* **Relation (5) is definitional.** It is derived as `(1)*[partial-sum
  extension]`, i.e. as the append law applied to the running weighted sum; it is
  not a linear consequence of the decoded per-pass step, and that is the point.
* **Still open:** T11.34.1 (the exit still does not close), T11.38.5 (graph
  telescoping is not implemented — only the `madd` instance is exercised),
  T11.38.7, T11.38.9, T11.38.10; T11.26.1 (the `madd` rows remain
  `superseded`).

## 9. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1800 12G -- cargo build --offline --bins
tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii177_basis_justification -- --test-threads=1 --nocapture
tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii175_remainder --test xcii176_symbolic_weights -- --test-threads=1
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii177/final     # EMITTED_SUBGOALS=4, snapshot e79ec552
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii177/anchors \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii177/anchors/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts and anchor dumps live under `.bench/xcii177/**` and are
git-ignored.
