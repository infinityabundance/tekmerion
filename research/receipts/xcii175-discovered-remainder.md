# XCII.175 — the remainder, discovered from the decoded `madd` transitions (T11.38.8)

**Status: the inverse telescoper is now fed the real decoded `madd` chain. It
derives the intermediate carrier decomposition (relations (2)/(3)) exactly, and
it reports a precise, typed obstruction for the remainder split (relations
(1)/(4)): the residual names the whole-array quantity `Z_k`, the positional-weight
atom `B^k*z_k`, and the remainder `R`, and the missing directions are
`{Z_k, B^k*z_k, R}`. The sober result is therefore negative for the objective as
stated — the engine does *not* derive `R` from the decoded transitions — and that
negation is the deliverable, not a reframed success. The `emit` path no longer
contains the hand-written `Rghost` literal; it asks the discovery module, and
because the remainder is obstructed it emits the canonical complement that the
module builds from decoded quantities. The emitted artifact is byte-identical
(`396509` B, `sha256=2044bbc1…`), so the capture stays `Residual` at 4 subgoals,
the evaluator is not run, both `madd` rows stay `superseded`, the ledger is
untouched at 253, and the six anchors are byte-identical.**

Branch `staging`. One commit adds `src/tools/arith_derive/remainder.rs`, its
registration in `mod.rs`, the `emit.rs` consumption of the discovered remainder,
`tests/xcii175_remainder.rs`, this receipt, and the `TODO.md`/`CHANGELOG.md`
notes. No branch is created. `ledger/`, aggregates, `REPORT.md`, `.bench/**`,
evaluator/setup/objects, `xcii58-madd-shifts.md`, README and tags are untouched.
No `.o` is committed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **109 GB**; `cap = min(32G,
available/3) ≈ 32G`, sized to the task):

```
              total        used        free      shared  buff/cache   available
Mem:             125          15         100           0          10         109
Swap:            125          14         110
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.18 avg300=0.26 total=1010059277
full avg10=0.00 avg60=0.16 avg300=0.24 total=1003693212
```

`free -g` after the last run (available **111 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          13          98           0          13         111
Swap:            125          17         107
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.02 avg60=0.63 avg300=0.44 total=1012243636
full avg10=0.02 avg60=0.58 avg300=0.40 total=1005672438
```

Every build/test/clippy command ran through `tools/cap.sh`, one process at a
time (`--test-threads=1`), at **12G** (the build class). The HOL capture ran at
**3G** (the `madd` proof class, within the 3–8G guidance). No cap fired. Cap
lines, verbatim:

```
cap.sh: group=192527 rc=0 sampled_group_peak_rss_kb=6065672 max_process_vmhwm_kb=1661640  # cargo build --offline --bins (12G)
cap.sh: group=200508 rc=0 sampled_group_peak_rss_kb=3782704 max_process_vmhwm_kb=2707512  # xcii175 tests (12G)
cap.sh: group=203410 rc=0 sampled_group_peak_rss_kb=2011520 max_process_vmhwm_kb=844824   # clippy -D warnings (12G)
cap.sh: group=195663 rc=20 sampled_group_peak_rss_kb=133248 max_process_vmhwm_kb=128356    # ARM madd capture (3G); rc=20 is the Residual outcome, not a cap
cap.sh: group=204339 rc=0 sampled_group_peak_rss_kb=6473388 max_process_vmhwm_kb=2790896   # full suite (12G)
cap.sh: group=216899 rc=0 sampled_group_peak_rss_kb=212588 max_process_vmhwm_kb=193648     # six anchors (12G)
cap.sh: group=217010 rc=0 sampled_group_peak_rss_kb=265016 max_process_vmhwm_kb=235360     # full suite, logged (12G)
```

## 2. The decoded inputs and the basis

`src/tools/arith_derive/remainder.rs::discover_madd_remainder` builds the
discovery problem from the **real** decode of `arm/generic/bignum_madd.S`:
`compose_body` → `sum_over_bound` → `OuterLoopContract::from_decoded` →
`compose_outer` → `decoded_madd_relations`. The decoded transitions it feeds to
`InverseTelescoper::discover` are, printed by the test:

```
decoded per-pass step:
  B*x6@1 + B^2*x7@1 + x1[x9]' = x6@0 + B*x7@0 + x1[x9] + nsum {k | k < N} (\k. (x11 k * x12 k))

decoded inner summary:
  x6@N + B*x7@N + B^2*x8@N = x6@0 + B*x7@0 + B^2*x8@0 + nsum {k | k < N} (\k. (x11 k * x12 k))
```

The **basis** supplied (`AdmissibleBasis`), built from quantities actually
available on the decoded transition, is printed by the test as:

```
["accumulator word 1", "accumulator word 2", "accumulator word 3",
 "carried entry low", "carried entry high",
 "destination limb (old)", "destination limb (new)",
 "partial sum", "memory-array quantity"]
```

The remainder `R` is deliberately **not** in the basis — it is the direction the
solver must account for. The `SemanticTransition` handed to the telescoper is the
decoded inner summary; its low accumulator word `x6@N` is the unit output, so the
fact set is admissible.

## 3. The discovered intermediate decomposition (relations (2)/(3))

The per-pass probe asks the exact solver for relation (3) `A = z'_k + B*C_{k+1}`
over the locals {relation (2) `A = C_k + z_k + P_k`, the decoded per-pass step}.
It returns a `Candidate` with the **discovered** coefficients (printed):

```
discovered decomposition: (1)*[A = C_k + z_k + P_k] + (-1)*[decoded per-pass step]
```

Replay: `(A − C_k − z_k − P_k) − (B*C_{k+1} + z'_k − C_k − z_k − P_k) = A − z'_k − B*C_{k+1}`
exactly, verified by `same_as`. This is the intermediate carrier decomposition:
`A` is the shared carrier and the decoded step is the relation that ties the two
halves; the `−1` coefficient is solved, not written.

## 4. The obstruction (relations (1)/(4) and (5))

The remainder probe asks for relation (1) `Z_k = B^k*z_k + R` over the locals
{the decoded per-pass step, the decoded inner summary}. Neither local mentions
`Z_k`, the positional-weight atom `B^k*z_k`, or `R`; the positional weight `B^k`
is a symbolic exponent, not a constant `Z[B]` coefficient. The solver returns a
typed `Obstruction` (printed):

```
remainder obstruction:
  Z_k = 2 EXP (64 * x9) * x1[x9] + R
missing:
  Z_k (Unaccounted)
  2 EXP (64 * x9) * x1[x9] (Unaccounted)
  R (Unaccounted)
```

The weighted recurrence (5) is likewise obstructed (it is the definitional
`S_{k+1} = S_k + B^k*P_k` that `compose_outer` instantiates, not a linear
consequence of the per-pass step):

```
S_{k+1} = S_k + 2 EXP (64 * x9) * nsum {k | k < N} (\k. (x11 k * x12 k))
missing: S_{k+1}, S_k, 2 EXP (64 * x9) * nsum {…}
```

`obstruction_summary()`:
`relation `Z_k = B^k*z_k + R` is obstructed: residual `Z_k = 2 EXP (64 * x9) * x1[x9] + R` over missing {Z_k, 2 EXP (64 * x9) * x1[x9], R}`.

**Which relation is not derivable, and why.** Relations (2)/(3) are derivable.
Relations (1)/(4) — the remainder split — are not: the array partition
`Z = B^i z_i + R` is a memory-sum identity (`NSUM_DELETE` / the pointwise store
frame), not a decoded per-instruction linear transition, and the weight `B^i`
is a symbolic exponent outside the constant-`Z[B]` coefficients the exact solver
admits. This is a statement about the *supplied basis and solver*, not an
impossibility proof (T11.38.4 adaptive basis expansion is the missing
representation).

## 5. The emitter consumes the discovery; the artifact is byte-identical

`emit.rs::inner_padown_close` no longer writes the `Rghost` nsum literal. It
calls `arith_derive::discover_madd_remainder(outer, summation, …)`; when the
solver returns a discovered remainder term it is used verbatim, otherwise the
module builds the canonical complement from decoded quantities
(`RemainderGhost::from_decoded(result, body_index, len_p, "s1")`). On the real
`madd` chain the remainder is obstructed, so the canonical complement is emitted.
`tests/xcii175_remainder.rs::the_hand_written_ghost_is_no_longer_used_on_the_madd_path`
asserts that `src/tools/emit.rs` no longer contains `ABBREV_TAC `Rghost = nsum`,
that it calls the module, and that the module's construction is exactly

```
nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) *
  val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) (s1:armstate)))
```

The emitted artifact confirms byte-identity:

```
emitted tactic: …/emitted.tactic bytes=396509 sha256=2044bbc149c03ebeda042cc163626c12e0020418e94aa49871d65949a343d95c
```

This is the same artifact XCII.173 captured. The change is a representation change
(the decision now comes from the engine and the obstruction is recorded); it is
**not** a discovered remainder, because there is none.

## 6. Exit result (measured)

Sealed capture against the stamped kernel and the genuine prelude, reusing the
existing object and query, **3G cap**:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii175/final
emitted tactic: … bytes=396509 sha256=2044bbc149c03ebeda042cc163626c12e0020418e94aa49871d65949a343d95c
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5",
  "snapshot_bytes":17729, "verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=195663 rc=20 sampled_group_peak_rss_kb=133248 max_process_vmhwm_kb=128356
```

`EMITTED_SUBGOALS=4`, so the evaluator is **not** run (the brief runs it only on
0 subgoals). The four remaining goals are the same four XCII.173 recorded (the
snapshot `e79ec552…` is reproduced exactly):

1. inner exit arithmetic (the conservation step);
2. inner body tail (the accumulated relation at the loop end);
3. outer body tail (the typed relation at the body's end);
4. outer back edge / loop continuation.

The obstruction in §4 is the precise reason goal 1 remains: the emitted exit
still needs the array-partition / pointwise frame that the linear solver cannot
supply.

## 7. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii175/anchors`):

```
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.91s
cap.sh: group=216899 rc=0 sampled_group_peak_rss_kb=212588 max_process_vmhwm_kb=193648
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii175/anchors/arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii175/anchors/arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .bench/xcii175/anchors/x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  .bench/xcii175/anchors/x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  .bench/xcii175/anchors/x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  .bench/xcii175/anchors/x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 8. Full suite, clippy, ledger

The three new tests (`tests/xcii175_remainder.rs`):

```
running 3 tests
test the_discovered_decomposition_replays_exactly ...
     discovered decomposition: (1)*[A = C_k + z_k + P_k] + (-1)*[decoded per-pass step]
     ok
test the_hand_written_ghost_is_no_longer_used_on_the_madd_path ... ok
test the_obstruction_names_the_missing_relation ...
     decoded per-pass step: B*x6@1 + B^2*x7@1 + x1[x9]' = x6@0 + B*x7@0 + x1[x9] + nsum {k | k < N} (\k. (x11 k * x12 k))
     decoded inner summary: x6@N + B*x7@N + B^2*x8@N = x6@0 + B*x7@0 + B^2*x8@0 + nsum {k | k < N} (\k. (x11 k * x12 k))
     remainder obstruction: Z_k = 2 EXP (64 * x9) * x1[x9] + R
     ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=200508 rc=0 sampled_group_peak_rss_kb=3782704 max_process_vmhwm_kb=2707512
```

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; 108 `test result:` blocks; 0 `FAILED`/`panicked at`/`^error` lines
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=217010 rc=0 sampled_group_peak_rss_kb=265016 max_process_vmhwm_kb=235360
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.48s
cap.sh: group=203410 rc=0 sampled_group_peak_rss_kb=2011520 max_process_vmhwm_kb=844824
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 … | wc -l` → `253`) and is not modified; no ledger or aggregate file
is touched.

## 9. What remains uncertified by the kernel

* **The remainder is not discovered.** Relations (1)/(4) are an obstruction, not
  a candidate. The emitted `Rghost` is the canonical complement, built by
  `arith_derive::RemainderGhost` from decoded quantities; it is byte-identical to
  the historical literal, so this is a representation/decision change, not a new
  formula and not a proof.
* **No HOL verdict.** Nothing here runs the kernel; the capture is `Residual` at
  4 subgoals (`e79ec552…`). No evaluator run, no judge `OK`/`PROFILE`; both
  `madd` rows stay `superseded`, ledger 253.
* **The obstruction is not an impossibility proof.** It says the remainder split
  is not spanned by the supplied basis under the restricted triangular exact
  solver, with the symbolic positional weight `B^i` outside `Z[B]`. Adaptive
  basis expansion (T11.38.4) and graph telescoping (T11.38.5) are the named open
  routes.
* **Still open:** T11.38.8 itself (the remainder is not derived), T11.38.4,
  T11.38.5, T11.38.7, T11.38.9, T11.38.10; T11.34.1 (the exit still does not
  close) and T11.26.1 (the `madd` rows remain `superseded`).

## 10. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1200 12G -- cargo build --offline --bins
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii175_remainder -- --test-threads=1 --nocapture
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii175/final     # EMITTED_SUBGOALS=4, snapshot e79ec552
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii175/anchors \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii175/anchors/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts and anchor dumps live under `.bench/xcii175/**` and are
git-ignored.
