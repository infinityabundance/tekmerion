# XCII.112 — repeated destinations refused, initial carry proved (T11.19.4, T11.19.5)

**Task.** Two remaining defects in `src/tools/arith_derive.rs`:

1. **T11.19.4** — several instructions writing the same destination selected the
   last writer, silently dropping the earlier equation. With
   `adcs x4,x4,x8; adcs x4,x4,x9` the first writes `x4` and a carry, and the
   second consumes both; the earlier definition is not irrelevant.
2. **T11.19.5** — `InitialCarry::Zero` was a convenience default, so a caller
   could assert a zero initial carry with no evidence.

**Outcome.** The last-writer choice is gone: repeated destinations are a typed
refusal `LiftRefusal::RepeatedDestination { register, writers }` (the sanctioned
option (b)). `InitialCarry::Zero` is removed in favour of
`ProvedZero { obligation }` / `Unestablished`, and the silent zero defaults on
`sum` / `sum_word` / `sum_with` are deleted; the three arithmetic renderers pass
`ProvedZero { obligation: "initialization/preamble" }`. Both defects have a
fail→pass pair on the committed baseline. All six anchors are **byte-identical**
(`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…`
376452, `9e5fe2d5…` 373177, `035e1634…` 377206). `cargo test --offline` is green
(1110 passed, 0 failed), clippy is clean, the ledger is untouched at 253. Full
composition into versioned intermediates (T11.19.4 option (a), the shape `madd`
needs) is **not** implemented; it remains with the recurrence certificate
(T11.17.5). The operand→array link (T11.17.2) also remains open.

---

## 1. Environment and memory

`free -g` before the work (recorded, as required):

```
               total        used        free      shared  buff/cache   available
Mem:             125          35          12           1          76          89
Swap:            125           0         125
```

`free -g` after:

```
               total        used        free      shared  buff/cache   available
Mem:             125          45           3           1          74          79
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 89/3 G) = 12G`. Every build, test and
emission below ran through `tools/cap.sh`, one at a time, no network. Disk:
`163G` free on the project volume (`/dev/nvme1n1p1 … 88% /mnt/1tb_kingston`),
well above the 3 GB floor. No HOL rebuild: the emitted answers only re-render
the decoded transition, and no proof was run.

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  163G  88% /mnt/1tb_kingston
```

---

## 2. T11.19.4 — repeated destinations (refused, not last-writer)

### 2.1 Defect (baseline `ccd40c0`)

The baseline collected carry-threading writers, refused only when they had more
than one *distinct* destination, and then took `writers.last()`. Two `adcs` on
the same register therefore returned a single equation (the second), dropping
the first.

A temporary baseline-compatible assertion (which compiles against `ccd40c0` and
asserts the lift must *not* return one equation) was run against the stashed
baseline:

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii112_baseline_defects
running 2 tests
test baseline_repeated_destination_silently_returns_one_equation ... FAILED
...
thread '...' panicked at tests/xcii112_baseline_defects.rs:32:5:
a repeated destination must not silently return one equation; the baseline returned Ok
```

### 2.2 Fix

`lift_step` now counts, per destination register, how many carry-threading steps
write it. Any count greater than one is `LiftRefusal::RepeatedDestination {
register, writers }`:

```rust
let mut counts: BTreeMap<String, usize> = BTreeMap::new();
for &i in &writers {
    let info = semantic(&body[i]);
    if let Some(operand) = info.dest.and_then(|dest| body[i].operands.get(dest)) {
        *counts.entry(hol_register(operand)).or_insert(0) += 1;
    }
}
for (register, &count) in &counts {
    if count > 1 {
        return Err(LiftRefusal::RepeatedDestination {
            register: register.clone(),
            writers: count,
        });
    }
}
if counts.len() > 1 {
    return Err(LiftRefusal::AmbiguousCarryWriter { candidates: writers.len() });
}
```

The `adcs x4,x4,x8; adcs x4,x4,x9` case is therefore refused, never reduced to
one equation. Distinct destinations remain `AmbiguousCarryWriter` (T11.17.1).

**Mask exclusion.** The borrow-mask materialisation `SBB r,r` also writes the
same register it reads and is a carry-threading step, but it is the carry
*encoding* (`word`), not a digit-sum recurrence. It is recognised first and
excluded from the recurrence writers, so `sbb rax,rcx; sbb rax,rax` still lifts
(with `word = MaskThenNegate { width: 64 }`) instead of being refused as a
repeated destination. This preserves the T11.17.4 tests.

### 2.3 Fail → pass

Against the baseline the assertion above fails (the lift returned `Ok`). On the
fixed tree the shipped test passes:

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test tools_arith_derive
running 11 tests
test a_repeated_destination_composes_or_refuses ... ok
...
test result: ok. 11 passed; 0 failed; ...
```

`a_repeated_destination_composes_or_refuses` asserts the refusal reason,
`RepeatedDestination { register: "X4", writers: 2 }`, and panics if the lift
returns `Ok` (a silently returned single equation).

---

## 3. T11.19.5 — the initial carry must be proved

### 3.1 Defect (baseline `ccd40c0`)

`InitialCarry::Zero` was supplied by convenience constructors: `sum`, `sum_word`
and `sum_with` all delegated with `InitialCarry::Zero`, so a caller asserting a
zero carry was indistinguishable from one who had proved it. The second
baseline assertion called the 3-argument `sum_with` (the convenience default)
and required the boundary term to be retained:

```
test baseline_requested_zero_default_drops_the_initial_boundary ... FAILED
...
thread '...' panicked at tests/xcii112_baseline_defects.rs:44:5:
the convenience default silently dropped c_0: 2 EXP (64 * (i)) * bitval(read CF s) +
bignum_from_memory(z,i) s = lowdigits a (i) + lowdigits b (i)
```

The baseline dropped `c_0` with no evidence.

### 3.2 Fix

`InitialCarry::Zero` is removed. The type is now:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialCarry {
    /// `c_0 = 0` is established by the named initialisation obligation.
    ProvedZero { obligation: String },
    /// `c_0 = 0` is not established; the boundary term `c_0` is retained.
    Unestablished,
}
```

`sum`, `sum_word` and `sum_with` all take an explicit `InitialCarry`; there is
no default that yields zero. `sum_with_initial` omits `Atom::InitialCarry`
(rendered `c_0`) only for `ProvedZero { .. }`, and retains it otherwise. The
type makes *proved zero* and *requested zero* distinct: a caller with no
obligation must pass `Unestablished`, which keeps `c_0`.

**Obligation id used.** The three arithmetic renderers
(`arith_close_arm`, `arith_close_x86`, `arith_close_x86_sub`) pass

```rust
let initial = arith_derive::InitialCarry::ProvedZero {
    obligation: proof_ir::ProofObligation::preamble_initialization_id().to_string(),
};
```

where `proof_ir::ProofObligation::preamble_initialization_id()` returns
`"initialization/preamble"`. That id names the typed
`ProofObligation::Initialization { phase: Phase::Preamble, .. }` — the obligation
whose discharge installs `c_0 = 0`: the close simulates the preamble, which
clears the carry register, before the principal loop (the same obligation the
lowering documents at `lower_arith_close`: "the preamble clamps both operands to
`p` and installs the initial carry (clear for add, clear for sub) before the
principal loop"). The three renderers also pass it to the pad/fill invariants,
whose `c_0` is the same routine-initial carry. No `Unestablished` call site was
needed; no byte changed, so nothing was silently rebound.

### 3.3 Fail → pass

Baseline: the default dropped `c_0` (above). Fixed tree, the two shipped tests:

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test tools_arith_derive
test a_requested_zero_without_an_obligation_retains_the_initial_boundary ... ok
test a_proved_zero_omits_the_initial_boundary ... ok
test result: ok. 11 passed; 0 failed; ...
```

- `a_requested_zero_without_an_obligation_retains_the_initial_boundary` uses
  `Unestablished` and asserts `c_0` appears in the rendered term.
- `a_proved_zero_omits_the_initial_boundary` uses `ProvedZero` (via the
  `proved_zero()` test helper, which uses the same obligation id) and asserts
  `c_0` is absent and the rendering equals the anchor path.

---

## 4. Non-regression

### 4.1 Full test suite

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
...
test result: ok. 429 passed; 0 failed; ...            (lib unit tests)
...
     Running tests/tools_arith_derive.rs
test result: ok. 11 passed; 0 failed; 0 ignored; ...  (the derived-invariant tests)
...
test accepted_count_matches_the_verdict_csvs ... ok   (ledger still 253)
test x86_answers_are_byte_identical ... ok
test arm_answers_are_byte_identical ... ok
...
test result: ok. 4 passed; 0 failed; 1 ignored; ...   (doc tests)
```

Aggregate over all binaries: **1110 passed; 0 failed**; rc = 0. No `FAILED`
line; no `panicked at` in the log. The emitter fixture tests (18 ARM + 9 x86
tracked answers) are byte-identical, so no accepted family changed.

### 4.2 Anchor emissions

`emit` and `emit_x86` rebuilt, then all six anchors re-emitted from `.bench`
into `.bench/xcii112/anchors/` (each through `tools/cap.sh --timeout 300 4G`):

```
$ sha256sum .bench/xcii112/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the expected identities and byte counts. The `ProvedZero` change
omits `c_0` exactly as the old default did, so the rendered text is unchanged.

### 4.3 Clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.04s
rc=0
```

---

## 5. Diff

```
 CHANGELOG.md                |  19 +
 TODO.md                     |  25 +-
 src/tools/arith_derive.rs   | 131 +++++++++++++++++++++++++++++++++++++-------------------
 src/tools/emit.rs           |  33 +++++++++++----
 src/tools/proof_ir.rs       |  16 ++++++++
 tests/tools_arith_derive.rs |  78 +++++++++++++++++++++++++++++++++---------
 6 files changed, 238 insertions(+), 64 deletions(-)
```

plus this new receipt, `research/receipts/xcii112-derive-composition.md`.

`src/tools/emit.rs` is a call-site-only diff: the three renderers construct the
`ProvedZero` value and pass it to `sum` / `sum_word` / `sum_with`. Nothing else
in the emitter changed. The ledger/aggregates, `REPORT.md`, evaluator/setup,
README and tags were not touched.

---

## 6. What remains

- **T11.19.4 option (a) — composition.** The repeated-destination case is
  *refused*, not composed. A correct composition would carry versioned
  intermediate values (each write's input is the previous write's output) and
  fold them into one per-iteration relation; that is the shape `madd` needs. It
  is not implemented here.
- **T11.17.5 — the recurrence certificate.** The step→recurrence, weighted sum,
  interior cancellation, initialisation/range side conditions and the
  specification link are still constructed, not independently checked; only the
  final HOL proof is certified.
- **T11.17.2 — the operand→array link.** `sum`/`sum_with` still receive a
  caller-supplied `Arrays { a, b, z }`; nothing establishes the SSA chain from
  the decoded loads/stores to those names, so a swapped mapping is not yet
  refused.
- **T11.19.5 — the obligation is named, not yet derived in this module.** The
  renderers cite `"initialization/preamble"`; the establishment itself lives in
  the preamble simulation of the close and in the typed
  `ProofObligation::Initialization`, not in `arith_derive.rs`. The type now
  forbids asserting zero without naming it, but the named obligation is not
  re-checked against the emitted tactic here.
