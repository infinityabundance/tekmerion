# XCII.136 — a typed range capability, aimed at the `madd` window bound (T11.22.13)

**Task.** `research/axis-a/coverage-lattice.md` (XCII.135) ranks `range` first: 638
unsupported targets require a numeric range/overflow bound, and the `madd`
obstruction is exactly an unproved range obligation — the top word of the
three-word accumulator must not overflow, `A + x*y < B^3` per step, equivalently
the carry out of the top word is zero. Build the typed range layer, derive the
accumulator bound, and decide whether the window condition is provable from the
decoded loop domain and the routine's stated preconditions.

**Outcome.** `src/tools/arith_derive/range.rs` adds the typed range layer and a
replaying checker. For the real ARM `bignum_madd` the sufficient condition is
`A_0 + N*B^2 < B^3`; the stated widths do **not** imply it (the loose maximum is
`2*B^3 - B^2 - 1`, past the window by `B^3 - B^2`), so the verdict is **not
provable without an additional assumption** — the top-carry-zero invariant,
which `m + n <= p` does not supply. The window obligation remains pending; no
witness is minted from the replay. Six anchors byte-identical, `cargo test
--offline` green, clippy `-D warnings` clean, ledger untouched at 253.

---

## 1. Environment

`free -g` before the work (recorded, as required):

```
               total        used        free      shared  buff/cache   available
Mem:             125          34          53           0          38          91
Swap:            125          32          92
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          34          53           0          38          91
Swap:            125          32          92
```

Cap = `min(12 G, available/3) = min(12 G, 91/3 G) = 12 G`. Disk has 160 G free
(≥ 3 GB required, AGENTS §7):

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

Every build/test/clippy command ran through `tools/cap.sh`; one build at a time;
no HOL rebuild; no network.

---

## 2. The range type

```rust
pub enum Bound {
    Const(ExactInt),          // an exact integer
    Symbolic(u64),            // a bound id, resolved from a concrete assignment
    Between(ExactInt, ExactInt), // a closed interval [lo, hi]
}

pub struct RangeFact {
    pub quantity: Quantity,
    pub upper: Option<Bound>,
    pub lower: Option<Bound>,
}
```

`Bound::upper_value()`/`lower_value()` return the endpoint only when it is
concrete; a `Symbolic` bound is never defaulted and never wrapped. Symbol names
live in a separate `SymbolTable`, so a name cannot change the arithmetic.

---

## 3. Derivation rules

- **A limb is bounded by the base.** `RangeFact::limb(q, 64)` gives
  `0 <= q <= B - 1` with `B = 2^64`. Upper `B - 1`, not `B`; a limb cannot equal
  the base.
- **A widening product.** `RangeFact::product_of_limbs(q, 64)` gives
  `0 <= q <= B^2 - 1`.
- **The accumulator.** For `A_{k+1} = A_k + P_k` with `P_k <= P`, induction gives
  `A_k <= A_0 + k*P`, hence `A_N <= A_0 + N*P`. A `RangeObligation` records the
  premises and the fixed rule `AccumulatorDerivation::Accumulator { initial,
  product, iterations }`; the checker recomputes `A_0 + N*P` from the premises
  (it does not read a stored answer). A symbolic per-step product `P` is refused
  (`ProductBoundNotConcrete`): the product would be nonlinear.
- **Loop counters and extents.** The extent comes from
  `LoopDomainCertificate` (the decoded counter, direction, and iteration
  relation); it is never a caller-supplied constant. For `madd` the inner
  counter is `X10` (down, 4 CFG blocks) and the extent is at most `min(m, n)`.
- **The `m + n <= p` width bound — where it actually applies.** It bounds the
  **total** result width (`a*b + c < B^{m+n} <= B^p`). It does **not** bound the
  per-step **partial window** and it does not bound the initial accumulator `A_0`
  relative to `N`. So it is not the fact that closes `A_0 + N*B^2 < B^3` (§5).

---

## 4. The accumulator bound (numbers)

With `B = 2^64`:

```
B              = 18446744073709551616
B - 1          = 18446744073709551615
B^2            = 340282366920938463463374607431768211456
B^3            = 6277101735386680763835789423207666416102355444464034512896
B^3 - 1        = 6277101735386680763835789423207666416102355444464034512895
```

The sufficient condition for the top word not to overflow is `A_0 + N*B^2 < B^3`.
For `madd`, `P < B^2` (so `P <= B^2`), `A_0 < B^3` (so `A_0 <= B^3 - 1`), and the
inner extent `N < B` (so `N <= B - 1`). The loose maximum is

```
derived_max = (B^3 - 1) + (B - 1)*B^2
            = 2*B^3 - B^2 - 1
            = 12554203470773361527331296479494394368741336281496300814335
```

which exceeds the ceiling `B^3 - 1` by

```
shortfall = derived_max - (B^3 - 1) = B^3 - B^2
          = 6277101735386680763495507056286727952638980837032266301440
```

This is what the test `the_madd_window_is_not_provable_from_the_stated_widths`
prints and checks.

---

## 5. Verdict on provability: not provable without an additional assumption

Three outcomes are distinguished in the layer's types (`WindowVerdict` for a bound
assessment; `RangeReplay::{Proved, Refuted, Unresolved}` for a concrete replay).
For the `madd` bound assessment the result is **`RequiresAssumption`**:

- It is **not** proved from the stated preconditions. The routine's
  `val m + val n <= val p` bounds the total result width only; the per-step
  partial window requires an inductive bound on `A`, and the loose `A_0 < B^3`
  leaves the derived maximum `2*B^3 - B^2 - 1` past `B^3 - 1` by `B^3 - B^2`.
- It is **not** refuted here, because no concrete counterexample is produced:
  `A_0` is an internal accumulator state, not a free input, and `m + n <= p`
  guarantees the total fits. Producing a counterexample would require exhibiting
  an admissible input that drives the top carry nonzero; that is not done.
- The **exact missing assumption** is the **top-carry-zero invariant**: at every
  inner step the accumulator `A` and the next contribution `P` satisfy
  `A + P < B^3`, equivalently the carry `q` out of the top word `x8` is zero.
  This is a cut on the accumulator carried through the outer loop, not an input
  precondition, and it is exactly the terminal range fact T11.26.1 still names.

The routine's correctness is **not** assumed to supply the fact. `madd` still
refuses; no judge `OK` is claimed.

---

## 6. The replay is not a proof

`RangeObligation::replay(&values)` recomputes the derived bound from the
premises in exact integer arithmetic and returns:

```
Proved    { residue }    // (B^e - 1) - derived >= 0
Refuted   { shortfall }  // derived - (B^e - 1) > 0
Unresolved { symbol, reason }
```

It mints **no** witness. A `DischargedObligation` is obtained only from a
kernel-checked verdict, through `RangeObligation::discharge(verdict, context)`,
which delegates to `DischargedObligation::from_checked_verdict` over the claim's
canonical `RangeCondition` proposition (`quantity < B^exponent`) in the stated
semantic context. A successful arithmetic replay can never be promoted to a
proof, and the test
`the_range_replay_is_not_a_witness_but_a_checked_verdict_is` pins both halves:
the replay succeeds arithmetically, a matching checked verdict discharges, and a
verdict for a different proposition is refused.

---

## 7. Tests

Seven tests were added to `tests/tools_arith_derive.rs`; the five named in the
brief are the first five:

| test | what it pins |
|---|---|
| `a_limb_is_bounded_by_the_base` | a limb's upper bound is `B - 1` (and lower `0`), strictly below `B` |
| `the_accumulator_bound_is_initial_plus_n_times_the_product_bound` | the rule derives exactly `A_0 + N*B^2`; numerically `A_0=5, N=3` gives `5 + 3*B^2` |
| `the_window_overflow_condition_is_derived_from_the_bound` | the claim is `A < B^3`; `A_0 = 0, N = 3` proves it with the exact residue |
| `an_insufficient_bound_is_not_reported_as_proved` | `A_0 = B^3 - 1, N = 1` is `Refuted` with a positive shortfall |
| `the_range_certificate_replays_exactly` | the residue is exactly `(B^3 - 1) - (A_0 + N*B^2)` for `A_0 = 7, N = 5` |
| `the_madd_window_is_not_provable_from_the_stated_widths` | the loose widths yield `RequiresAssumption`, shortfall `B^3 - B^2`, and the named top-carry-zero assumption |
| `the_range_replay_is_not_a_witness_but_a_checked_verdict_is` | replay ≠ witness; `discharge` needs a matching checked verdict |

Run of the new tests (excerpt of the full suite log; see §9 for the totals):

```
test a_limb_is_bounded_by_the_base ... ok
test an_insufficient_bound_is_not_reported_as_proved ... ok
test the_accumulator_bound_is_initial_plus_n_times_the_product_bound ... ok
test the_madd_window_is_not_provable_from_the_stated_widths ... ok
test the_range_certificate_replays_exactly ... ok
test the_range_replay_is_not_a_witness_but_a_checked_verdict_is ... ok
test the_window_overflow_condition_is_derived_from_the_bound ... ok
test result: ok. 96 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The `madd` assessment's measured output:

```
madd window: A_0 + N*P < B^3 (P <= 340282366920938463463374607431768211456), numerically < 6277101735386680763835789423207666416102355444464034512896
madd window: derived_max = 12554203470773361527331296479494394368741336281496300814335
madd window: B^3 = 6277101735386680763835789423207666416102355444464034512896
```

---

## 8. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted from
`.bench`, one capped process at a time, into `/tmp/anchors136/` (nothing under
`.bench` was written):

```
$ sha256sum /tmp/anchors136/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts. `emit.rs` was not
touched; the new module is additive and changes no rendered text.

---

## 9. Test and clippy tails

```
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
     Running tests/tools_arith_derive.rs
running 96 tests
...
test result: ok. 96 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
...
   Doc-tests tekmerion
running 9 tests
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=1914050 rc=0 sampled_group_peak_rss_kb=274060 max_process_vmhwm_kb=249900
```

Aggregate over the 103 result lines: **1,224 passed, 0 failed, 7 ignored**; rc
= 0; no `FAILED` line and no `panicked at`. `accepted_count_matches_the_verdict_csvs`
passes, so the ledger is untouched at **253**.

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.66s
cap.sh: group=1903786 rc=0 sampled_group_peak_rss_kb=2935208 max_process_vmhwm_kb=826948
```

rc = 0, no warning.

---

## 10. What remains

- **The window obligation is not kernel-discharged.** The typed layer states and
  tests `A_0 + N*B^2 < B^3`; the fact that would close it — the top-carry-zero
  invariant — is not generated. The range obligation stays pending.
- **`madd` still refuses** at the terminal range/kernel instantiation (T11.26.1);
  no answer was emitted and no judge `OK` is claimed.
- **No proof ran.** The replay is exact integer arithmetic, not a theorem; the
  witness path is `RangeObligation::discharge` over a kernel-checked verdict,
  and no such verdict for the `madd` condition exists.
