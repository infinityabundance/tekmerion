# XCII.377 — the telescope's three layers (T11.65.2)

**Task.** T11.65.2 (P1). `telescope_check` returned one boolean for three
different guarantees: a small-radix counterexample search, exact algebraic
telescoping, and universal machine-semantics certification. Passing the first
two must not imply the third. Two further defects were named: the small-radix
grid is blind to an error that vanishes at the tested radices (W2), and
`evaluate_entry_support` silently projected away monomials over unassigned
quantities, letting an error over another state quantity escape (W3).

**Outcome in one line.** The checker is split into
`falsify_small_radix` (a search), `check_symbolic_transport` (exact algebraic
telescoping) and `certify_machine_transition` (universal, and unavailable
without a kernel theorem). `telescope_check` survives only as a convenience
returning the three verdicts as separate struct fields. The numeric layer now
fails closed on unassigned quantities. The polynomial control
`e_wrong = e + (B−10)(B−16)·z0` is accepted by the grid and refused by the
symbolic layer, in one printed test.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          25          67           0          32         100
Swap:            125          42          83
```

Every allocating command below ran through `tools/cap.sh 8G --`.

## 2. The three operations and their result types

```rust
pub fn falsify_small_radix(
    pass: &CombinedPass,
    pre: &InversePrecondition,
    cancellation: &EntryCancellation,
) -> Result<Option<SmallRadixCounterexample>, MachineTransitionRefusal>;

pub fn check_symbolic_transport(
    pass: &CombinedPass,
    passes: usize,
    invariants: &[Quantity],
) -> SymbolicTransportVerdict;

pub fn certify_machine_transition(
    pass: &CombinedPass,
    pre: &InversePrecondition,
    cancellation: &EntryCancellation,
    witness: Option<&KernelTheorem>,
) -> MachineCertification;
```

- `SmallRadixCounterexample` is `{ radix, z0, w, n0, failing_relation }`;
  `Ok(None)` means the tested domain is clear, never that the transition is
  valid at `B = 2^64`.
- `SymbolicTransportVerdict` is `Telescopes` or `Refused(SymbolicTransportRefusal)`;
  `SymbolicTransportRefusal` names `EmptyPasses`, `DoesNotTelescope` or
  `RadixPolynomialCoefficient`.
- `MachineCertification` is `Certified(KernelTheorem)`,
  `Unavailable(MachineCertificationRefusal)` or `Refused(..)`. Without a witness
  it is always `Unavailable(MissingKernelTheorem)`; the grid is never consulted.
  A witness is admitted only with a non-empty name, a lowercase SHA-256 hex
  statement digest, a replaying cancellation and the canonical ratio-`B` pass.
- `telescope_check(pass, passes, invariants, pre, cancellation)` returns
  `TelescopeVerdicts { small_radix, symbolic_transport, machine_certification }`.
  It supplies no kernel witness, so `machine_certification` is always
  `Unavailable`. There is no aggregate boolean.

## 3. Fail closed on unassigned quantities (W3)

`evaluate_entry_support` skipped every monomial containing a factor the numeric
assignment did not cover. It is replaced by `evaluate_assigned_contribution`,
which returns `Err(MachineTransitionRefusal::UnassignedQuantity { monomial,
quantity })` for the first such factor. A coefficient the numeric instance cannot
bind is refused as `UnbindableCoefficient`. No contribution term is projected
away. The machine layer is therefore given the **entry contribution** (over
`z0`, `w`, `n0`, `q`, `u`, `low`, `high`, `t`, `e`, `C_inv`); a full pass
contribution carrying transport terms (`n·d`, `R·a`, the guarded source) is
refused by name and its entry target is checked as its own pass.

## 4. Adversarial controls (ordinary `#[cfg(test)]` tests)

### (a) W2 — the grid's blind spot versus the symbolic layer

Test
`tools::arith_derive::montgomery::tests::the_small_radix_grid_is_blind_to_a_radix_polynomial_the_symbolic_layer_refuses`.
`e_wrong = e + (B−10)(B−16)·z0`, i.e. the coefficient `B^2 − 26B + 160` on
`z0`. Command and verbatim output:

```
tools/cap.sh 8G -- cargo test --offline --lib \
  montgomery::tests::the_small_radix_grid_is_blind -- --nocapture
```

```
running 1 test
polynomial control: e_wrong = e + (B-10)(B-16)*z0; small_radix = Ok(None); symbolic_transport = Refused(RadixPolynomialCoefficient { monomial: "z0", coefficient: "B^2-26*B+160" })
test tools::arith_derive::montgomery::tests::the_small_radix_grid_is_blind_to_a_radix_polynomial_the_symbolic_layer_refuses ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 779 filtered out; finished in 0.00s
```

The test asserts both outcomes and also evaluates `(B^2 − 26B + 160)` exactly at
`B = 2^64` (constructed with `ExactInt`) and asserts it is non-zero. The symbolic
rule refuses a contribution coefficient that is a parameter-free polynomial in
`B` of positive degree; the required control is exactly such a coefficient.

### (b) W3 — a contribution over an unassigned quantity is refused by name

Test
`tools::arith_derive::montgomery::tests::the_transition_check_refuses_a_contribution_over_an_unassigned_quantity`.
Contribution `e + z0·x14@0`, where `x14@0` is another state quantity. Command and
verbatim output:

```
tools/cap.sh 8G -- cargo test --offline --lib \
  montgomery::tests::the_transition_check_refuses_a_contribution_over_an_unassigned_quantity -- --nocapture
```

```
running 1 test
unassigned-quantity control: Err(UnassignedQuantity { monomial: "x14@0*z0", quantity: "x14@0" })
test tools::arith_derive::montgomery::tests::the_transition_check_refuses_a_contribution_over_an_unassigned_quantity ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 779 filtered out; finished in 0.00s
```

The test asserts that the named reason contains both the quantity and the word
`unassigned`.

### (c) The old/corrected entry-carry control is not regressed

Test `tools::arith_derive::montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target`.
Command and verbatim output:

```
tools/cap.sh 8G -- cargo test --offline --lib \
  montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target -- --nocapture
```

```
running 1 test
machine-semantics grid: corrected e = z0*C_inv - u*n0 -> Ok(None); old e = z0*C_inv -> Ok(Some(SmallRadixCounterexample { radix: 10, z0: 2, w: 9, n0: 1, failing_relation: "entry support = 2, machine entry carry = 1" }))
test tools::arith_derive::montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 779 filtered out; finished in 0.00s
```

The test also asserts that `check_symbolic_transport` returns `Telescopes` for
**both** carries (it cannot distinguish them), and that the convenience's
`machine_certification` is `Unavailable(MissingKernelTheorem)` even when the
search and the transport pass — so neither layer is read as universal
certification.

## 5. Suite results

`tools/cap.sh 8G -- cargo test --offline --lib`:

```
test result: ok. 780 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=2355375 rc=0 sampled_group_peak_rss_kb=3102748 max_process_vmhwm_kb=3111168
```

`tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery`:

```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=2359904 rc=0 sampled_group_peak_rss_kb=3632300 max_process_vmhwm_kb=3519100
```

The integration test now reads the recovered relation's symbolic transport and
records, separately, that the full contribution's transport terms are refused by
the machine layer and that no certification is available. It then checks the
recovered **entry** contribution (`e_entry`) as its own pass and asserts the
small-radix search is clear.

Known-red integrity tests remain green:

```
cargo test --offline --test checker_independence      -> 4 passed; 0 failed
cargo test --offline --test xcii228_sealed_freeze     -> 4 passed; 0 failed
cargo test --offline --test xcii232_lint_gate         -> 6 passed; 0 failed
```

`tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`:

```
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.89s
cap.sh: group=2362602 rc=0 sampled_group_peak_rss_kb=3484028 max_process_vmhwm_kb=1369196
```

`cargo fmt --check` reports drift in pre-existing files only
(`src/bin/proof_dag.rs`, `src/bin/provenance_tokens.rs`, `src/episteme/*`,
`src/tools/{closed_loop,emit,lowering,proof_dag,provenance,shape,shift_ir}.rs`,
`tests/{applicability_calculus,assurance_closure,structure_dispatch,tools_derive,tools_emit,xcii210_body}.rs`).
`rustfmt --edition 2021 --check` on the edited files
(`src/tools/arith_derive/montgomery.rs`, `src/tools/arith_derive/mod.rs`,
`tests/xcii364_mont_discovery.rs`) returns no diff.

## 6. Files changed

- `src/tools/arith_derive/montgomery.rs` — module doc states the three layers;
  `falsify_small_radix`, `check_symbolic_transport`, `certify_machine_transition`
  and their result types replace the single `telescope_check` verdict;
  `evaluate_entry_support` is replaced by the fail-closed
  `evaluate_assigned_contribution`; `telescope_check` returns
  `TelescopeVerdicts`; the three adversarial controls are added/updated.
- `src/tools/arith_derive/mod.rs` — re-exports the new operations and result
  types so external callers get distinct types (the previous re-export exposed
  only the boolean-returning function).
- `tests/xcii364_mont_discovery.rs` — the recovered relation is read through the
  three separate verdicts; its entry target is checked as its own pass.
- `research/receipts/xcii377-telescope-layers.md` — this receipt.
- `TODO.md` — T11.65.2 marked done.
