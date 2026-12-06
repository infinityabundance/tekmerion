# XCII.176 — symbolic exponent weights and memory-sum partition identities (T11.38.4)

**Status: the XCII.175 obstruction is resolved for the remainder splits (1)/(4).**
`B^i` with a *symbolic* exponent is now a first-class weighted atom (not a
coefficient in `Z[B]`), and the memory-sum partition `Σ_{j<p} B^j z_j = B^i z_i
+ Σ_{j<p, j≠i} B^j z_j` is admitted as a *basis fact*.  Re-running `discover` on
the real decoded `madd` chain now derives both

```text
Z_k     = B^k*z_k  + R        (1)
Z_{k+1} = B^k*z'_k + R        (4)
```

with a two-term decomposition each — the admitted partition plus a whole-array
decode, coefficients solved as `+1` — instead of obstructing them.  The
obstruction has **moved** to relation (5), the definitional weighted recurrence
`S_{k+1} = S_k + B^k P_k`, which is still not a linear consequence of the
per-pass step.  The emitter now takes the derivation path
(`RemainderGhost::from_discovered`); because the discovered complement coincides
with the canonical one on this chain the artifact is byte-identical
(`396509` B, `sha256=2044bbc1…`), the capture stays `Residual` at 4 subgoals
(`e79ec552…`), no evaluator is run, the ledger is untouched at 253, and the six
anchors are byte-identical.

Branch `staging`. One commit adds `src/tools/arith_derive/partition.rs`, the
symbolic-weight domain in `expr.rs`, the `positional.rs` lowering arms, the
`remainder.rs` construction, the `emit.rs` consumption of the derived split,
`tests/xcii176_symbolic_weights.rs`, updates the superseded XCII.175 tests, this
receipt, and the `TODO.md`/`CHANGELOG.md` notes. No branch is created.
`ledger/`, aggregates, `REPORT.md`, `.bench/**`, evaluator/setup/objects,
`xcii58-madd-shifts.md`, README and tags are untouched. No `.o` is committed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **110 GB**; `cap = min(32G,
available/3) ≈ 32G`, sized to the task):

```
              total        used        free      shared  buff/cache   available
Mem:             125          14          97           0          14         110
Swap:            125          16         108
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.13 avg300=0.32 total=1012468672
full avg10=0.00 avg60=0.12 avg300=0.29 total=1005892637
```

`free -g` after the last run (available **110 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          14          98           0          12         110
Swap:            125          16         108
```

`/proc/pressure/memory` after the last run:

```
some avg10=3.21 avg60=2.39 avg300=1.16 total=1019433101
full avg10=3.18 avg60=2.28 avg300=1.10 total=1012525169
```

Every build/test/clippy command ran through `tools/cap.sh`, one process at a
time (`--test-threads=1`), at **12G** (the build class). The HOL capture ran at
**3G** (the `madd` proof class, within the 3–8G guidance). No cap fired. Cap
lines, verbatim:

```
cap.sh: group=246612 rc=0 sampled_group_peak_rss_kb=869956 max_process_vmhwm_kb=436372    # cargo check --all-targets (12G)
cap.sh: group=248029 rc=0 sampled_group_peak_rss_kb=6480220 max_process_vmhwm_kb=3055652   # xcii176 tests (12G)
cap.sh: group=250654 rc=0 sampled_group_peak_rss_kb=208372 max_process_vmhwm_kb=274444     # xcii175 tests (12G)
cap.sh: group=250784 rc=0 sampled_group_peak_rss_kb=2027928 max_process_vmhwm_kb=1041916   # clippy -D warnings (12G)
cap.sh: group=257880 rc=0 sampled_group_peak_rss_kb=223476 max_process_vmhwm_kb=194292     # six anchors (12G)
cap.sh: group=258037 rc=0 sampled_group_peak_rss_kb=4024220 max_process_vmhwm_kb=2051452   # full suite (12G)
cap.sh: group=255216 rc=20 sampled_group_peak_rss_kb=195104 max_process_vmhwm_kb=187928    # madd capture (3G); rc=20 is Residual, not a cap
cap.sh: group=270948 rc=0 sampled_group_peak_rss_kb=3596760 max_process_vmhwm_kb=1334588   # cargo build --bins, final tree (12G)
cap.sh: group=273961 rc=20 sampled_group_peak_rss_kb=142212 max_process_vmhwm_kb=137468    # madd capture, final tree (3G)
cap.sh: group=276417 rc=0 sampled_group_peak_rss_kb=2028476 max_process_vmhwm_kb=751692    # clippy -D warnings, final tree (12G)
cap.sh: group=277174 rc=0 sampled_group_peak_rss_kb=4858356 max_process_vmhwm_kb=2569452   # full suite, final tree (12G)
```

## 2. The symbolic exponent is a weight, not a coefficient

`src/tools/arith_derive/expr.rs` adds the weight domain:

```rust
pub enum SymbolicWeight { Unit, Fixed(usize), Symbolic(String) }
```

`SymbolicWeight` is deliberately **not** a `BasePoly`: `BasePoly` models `B` as
the numeral `2^64` and can represent `B^i` only when `i` is a concrete `usize`.
When the exponent is a decoded index (`x9`, the outer pass counter), `B^i` is not
a polynomial in `B`. The weight is carried on the atom:

```rust
ValueTerm::WeightedAtom { weight: SymbolicWeight, atom: Box<ValueTerm> }
```

with identity *syntactic on the exponent text* (`SymbolicWeight::same_weight`,
derived `PartialEq`). The operations the telescope needs are then direct:

* **equality up to syntactic identity** — `B^i` equals `B^i`, `B^i` differs from
  `B^j` / `B^1`;
* **addition with the same weight** — a `LinearEquation` accumulates two
  `WeightedAtom`s with the same weight into one atom with a summed `Z[B]`
  coefficient, and keeps different weights as separate terms (no faked
  polynomial);
* **factoring `B^i` out of a sum over the same index** — `MemoryPartition::factor`
  returns `(B^i z_i, complement)` from the whole sum (§3).

`Quantity::weighted(weight)` wraps any value term; `ValueTerm::render` prints the
weight as `2 EXP (64 * i)`, e.g. `2 EXP (64 * x9) * x1[x9]`; `StateRoleMap`
lowers it (`positional.rs`). This is what unblocks the representation: XCII.175
reported `2 EXP (64 * x9) * x1[x9]` as `Unaccounted` because the exponent was
outside `Z[B]`.

## 3. The memory-sum partition is an admitted basis fact

`src/tools/arith_derive/partition.rs` adds `MemoryPartition`, built from an
array, a bound, and the factored index (`j` is kept as a distinct binder):

```text
whole      = Σ_{j<p} B^j z_j                     (ValueTerm::WeightedPartialSum)
term       = B^i * z_i                           (ValueTerm::WeightedAtom)
complement = Σ_{j<p, j≠i} B^j z_j                (ValueTerm::DeletedSum)
identity   = whole − term − complement = 0
store_frame= whole' − term' − (old complement) = 0
```

`ValueTerm::DeletedSum` renders the `nsum` form
`nsum ({j | j < p} DELETE i) (\j. 2 EXP (64 * j) * z[j])`.  On the decoded `madd`
chain `MemoryPartition::new("x1", "P", "x9")` gives the partition

```text
Σ_{j<P} B^j x1[j] = B^x9 x1[x9] + Σ_{j<P, j≠x9} B^j x1[j].
```

The identity is admitted **as a basis fact, not as a transition fact**: it is
true by the definition of the finite positional sum, and a linear solver over the
decoded register transitions can never reach it.  `store_frame()` is the same
partition at a fresh positional term with the *old* complement, i.e. the
pointwise store-frame fact that a store touches only the `i`-th limb. It carries
relation (4).

## 4. The discovered decomposition (1)/(4)

`discover_madd_remainder` now puts the partition and the whole-array decode among
the remainder probe's locals and hands them to the exact solver.  On the real
decoded chain the solver returns (printed by
`tests/xcii176_symbolic_weights.rs`):

```text
Z_k = B^k*z_k + R discovered from:
  (1)*[pre-store partition: Z_k = B^k*z_k + R] + (1)*[pre-store decode: Z_k = Σ B^j*z_j]

Z_{k+1} = B^k*z'_k + R discovered from:
  (1)*[store-frame partition: Z_{k+1} = B^k*z'_k + R] + (1)*[post-store decode: Z_{k+1} = Σ B^j*z'_j]
```

The coefficients `+1` are solved, and the replay reproduces each target exactly
(`same_as`).  The decoded per-pass step and inner summary are kept as locals and
receive coefficient `0`: the split is not an arithmetic identity, which is the
honest reading of XCII.175. The intermediate carrier decomposition (relations
(2)/(3)) is unchanged:

```text
(1)*[A = C_k + z_k + P_k] + (-1)*[decoded per-pass step]
```

## 5. The moved obstruction (5)

The running weighted contribution is still not derivable from the per-pass step;
the obstruction has moved here:

```text
remaining weighted obstruction:
  S_{k+1} = S_k + 2 EXP (64 * x9) * nsum {k | k < N} (\k. (x11 k * x12 k))
```

`obstruction_summary()`:

```text
relation `S_{k+1} = S_k + B^k*P_k` is obstructed: residual
`S_{k+1} = S_k + 2 EXP (64 * x9) * nsum {k | k < N} (\k. (x11 k * x12 k))`
over missing {S_{k+1}, S_k, 2 EXP (64 * x9) * nsum {k | k < N} (\k. (x11 k * x12 k))}
```

This is the definitional recurrence `compose_outer` instantiates; admitting it
would be a further basis fact, out of scope for (1)/(4). It is reported, not
hidden, and it is *not* an impossibility proof.

## 6. Exit result (measured)

Sealed capture against the stamped kernel and the genuine prelude, reusing the
existing object and query, **3G cap**:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii176/final
emitted tactic: …/emitted.tactic bytes=396509 sha256=2044bbc149c03ebeda042cc163626c12e0020418e94aa49871d65949a343d95c
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5",
  "snapshot_bytes":17729, "verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=273961 rc=20 sampled_group_peak_rss_kb=142212 max_process_vmhwm_kb=137468
```

The emitter took the **derivation path** (`from_discovered`, assertion
`is_derived()` set) and produced the byte-identical artifact XCII.175 captured.
That is expected: the discovered complement `Σ_{j<P, j≠x9} B^j x1[j]` has exactly
the canonical shape, and emit instantiates it with the decoded plan's concrete
names. `EMITTED_SUBGOALS=4`, so the evaluator is **not** run (the brief runs it
only on 0 subgoals). The four remaining goals are the same four XCII.173
recorded (the snapshot `e79ec552…` is reproduced exactly): inner exit arithmetic,
inner body tail, outer body tail, and outer back edge. They are about the
kernel's arithmetic closure, not the `Rghost` representation.

## 7. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii176/anchors`):

```
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.52s
cap.sh: group=257880 rc=0 sampled_group_peak_rss_kb=223476 max_process_vmhwm_kb=194292
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii176/anchors/arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii176/anchors/arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .bench/xcii176/anchors/x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  .bench/xcii176/anchors/x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  .bench/xcii176/anchors/x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  .bench/xcii176/anchors/x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 8. Tests, clippy, full suite, ledger

The four new tests (`tests/xcii176_symbolic_weights.rs`):

```
running 4 tests
test a_symbolic_exponent_is_a_weight_not_a_coefficient ... ok
test the_canonical_complement_is_not_used_when_the_derivation_succeeds ... ok
test the_partition_identity_is_available_to_the_telescoper ... ok
test the_remainder_is_derived_when_the_basis_contains_the_partition ...
     Z_k = B^k*z_k + R discovered from: (1)*[pre-store partition: …] + (1)*[pre-store decode: …]
     Z_{k+1} = B^k*z'_k + R discovered from: (1)*[store-frame partition: …] + (1)*[post-store decode: …]
     remaining weighted obstruction: S_{k+1} = S_k + 2 EXP (64 * x9) * nsum {k | k < N} (\k. (x11 k * x12 k))
     ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The superseded XCII.175 tests (updated to the derived outcome):

```
running 3 tests
test the_discovered_decomposition_replays_exactly ... ok
test the_hand_written_ghost_is_no_longer_used_on_the_madd_path ... ok
test the_remainder_is_derived_and_the_weighted_recurrence_is_obstructed ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; 109 `test result:` blocks; 0 `FAILED`/`panicked at`/`^error` lines
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.91s
cap.sh: group=277174 rc=0 sampled_group_peak_rss_kb=4858356 max_process_vmhwm_kb=2569452
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.56s
cap.sh: group=276417 rc=0 sampled_group_peak_rss_kb=2028476 max_process_vmhwm_kb=751692
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 … | wc -l` → `253`) and is not modified; no ledger or aggregate file
is touched.

## 9. What remains uncertified by the kernel

* **No HOL verdict.** Nothing here runs the kernel; the capture is `Residual` at
  4 subgoals (`e79ec552…`). No evaluator run, no judge `OK`/`PROFILE`; both
  `madd` rows stay `superseded`, ledger 253.
* **The partition is admitted, not proved from the transitions.** The remainder
  split is now derived from a *definitional* basis fact, which is the intended
  reading of T11.38.4 (basis expansion). It is a proposal, not a kernel lemma.
  The store-frame partition for (4) encodes the unchanged rest as an admitted
  pointwise frame; it is not a kernel lemma here (the kernel lemma is T11.34.1's
  `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64`).
* **The artifact is byte-identical.** The discovered complement coincides with the
  canonical text on this chain, so the four residual goals are unchanged. The
  change is a *representation and derivation* change, not a new formula and not a
  proof. Emit instantiates the discovered complement with the decoded plan's
  concrete names because the discovery atoms are register-level while the emitted
  statement is in HOL variable name-space; the *decision* to emit a complement
  comes from the derivation.
* **Relation (5) remains obstructed.** The weighted recurrence is a further
  definitional fact not admitted here.
* **Still open:** T11.38.4 is partial (symbolic weights + partition + (1)/(4)
  done; (5) and the graph route remain), T11.38.5, T11.38.7, T11.38.9,
  T11.38.10; T11.34.1 (the exit still does not close) and T11.26.1 (the `madd`
  rows remain `superseded`).

## 10. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1800 12G -- cargo build --offline --bins
tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii176_symbolic_weights -- --test-threads=1 --nocapture
tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii175_remainder -- --test-threads=1 --nocapture
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii176/final     # EMITTED_SUBGOALS=4, snapshot e79ec552
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii176/anchors \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii176/anchors/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts and anchor dumps live under `.bench/xcii176/**` and are
git-ignored.
