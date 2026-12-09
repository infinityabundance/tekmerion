# XCII.366 — machine semantics for the Montgomery telescope check

**Task.** T11.64.1 (P0). `src/tools/arith_derive/montgomery.rs::telescope_check`
accepted **both** the corrected Montgomery entry carry `e = z0·C_inv − u·n0` and
the old, wrong `e = z0·C_inv`.  It built `Σ_j B^j·pass.relation` symbolically and
compared it with `B^N·T_N − T_0 − Σ_j B^j·contribution_j`: a self-consistency
check of the encoding that never sees the machine's truncated multiply, so the one
term that changed was invisible to it.  A checker that accepts both the wrong and
the right target is not checking the part that changed.

**Outcome in one line.** `telescope_check` now keeps the symbolic telescoping as
a secondary component and adds the decisive machine-semantics component: the pass
is instantiated on the exhaustive `B = 10` / `B = 16` small-radix grid with the
low-word multiply `q = (z0·w) MOD B` and the discarded ghost `u = (z0·w) DIV B`;
the corrected target is accepted and the old `z0·C_inv` target is refused, by the
same function, in the permanent test
`the_telescope_check_refuses_the_old_entry_carry_target`.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          28          57           0          39          97
Swap:            125          31          94
```

Every allocating command below ran through `tools/cap.sh 8G --`.

## 2. The defect and the decision criterion

The pass relation is `B·T_{j+1} = T_j + contribution_j`.  The corrected pass
folds the machine entry carry `e_entry = z0·C_inv − u·n0` into the contribution;
the old pass folds `z0·C_inv`.  Symbolic telescoping is true for either encoding,
because both are linear relations in `B`.

The strengthened check therefore evaluates the relation numerically on the
decoded small-radix transition.  For each `MachineTransition { base, n0, w, z0 }`
it computes, with machine semantics:

```
q      = (z0·w) MOD B          (the decoded low-word mul)
u      = (z0·w) DIV B          (the discarded ghost, algebraically retained)
C_inv  = (n0·w + 1) DIV B
low    = (q·n0) MOD B
high   = (q·n0) DIV B
t      = (z0 + low) DIV B
e      = z0·C_inv − u·n0
```

It then requires, exactly and for every instance in the grid:

1. every `EntryCancellation` relation (`truncation`, `product_split`,
   `scaled_precondition`, `entry_carry_definition`, `vanishing`, `low_word`,
   `carry_definition`) evaluates to zero under the assignment;
2. the pass contribution's **entry support** — every non-entry transport atom
   zeroed — equals the machine carried value `e`.

The old target's entry support is `z0·C_inv`, which differs from
`z0·C_inv − u·n0` at every grid instance with `u ≠ 0`.  The corrected target's
entry support is `e_entry`, which equals `e` at every instance.  The decision
therefore depends on the low-word multiply: if `q` were the full `z0·w` (the old
premise), `u` would be 0 and the old target would be indistinguishable.

The symbolic component remains as `telescope_check_symbolic`; it is the part that
is legitimately blind, and the permanent test records that it accepts both.

## 3. The permanent negative control

Test: `tools::arith_derive::montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target`
(ordinary `#[cfg(test)]`, runs in `cargo test --lib`, not `#[ignore]`).

Verbatim output, command
`tools/cap.sh 8G -- cargo test --offline --lib the_telescope_check_refuses_the_old_entry_carry_target -- --nocapture`:

```
running 1 test
machine-semantics telescope: corrected e = z0*C_inv - u*n0 accepted = true; old e = z0*C_inv accepted = false
test tools::arith_derive::montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 768 filtered out; finished in 0.00s
```

The test names both outcomes in its assertions:
`"ACCEPTED: the corrected target e = z0*C_inv - u*n0 closes under the machine semantics"`
and
`"REFUSED: the old target e = z0*C_inv is not the truncated machine carry"`.
It also asserts, before those, that `telescope_check_symbolic` accepts **both**
targets — the demonstration required by acceptance (b): the old target would pass
under the old symbolic-only implementation and fails under the new one.

## 4. Full-suite results

`tools/cap.sh 8G -- cargo test --offline --lib`:

```
test result: ok. 769 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
cap.sh: group=1841734 rc=0 sampled_group_peak_rss_kb=3026788 max_process_vmhwm_kb=3121004
```

`tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery`:

```
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
cap.sh: group=1846241 rc=0 sampled_group_peak_rss_kb=6446880 max_process_vmhwm_kb=3422232
```

The integration test's actual recovered relation (from the decoded ARM
`montredc`) is consumed by the strengthened call with the `InversePrecondition`
and `EntryCancellation` in scope; it still telescopes for 1, 2 and 3 passes.

`tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`:

```
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.78s
cap.sh: group=1852528 rc=0 sampled_group_peak_rss_kb=3212144 max_process_vmhwm_kb=1328572
```

`cargo fmt --check` reports drift in pre-existing files only
(`src/bin/proof_dag.rs`, `src/bin/provenance_tokens.rs`,
`src/episteme/{applicability_calculus,assurance_closure,mod}.rs`,
`src/tools/{closed_loop,emit,lowering,proof_dag,provenance,shape,shift_ir}.rs`,
`tests/{applicability_calculus,assurance_closure,structure_dispatch,tools_derive,tools_emit,xcii210_body}.rs`).
Neither edited Rust file appears; `rustfmt --edition 2021 --check` on
`src/tools/arith_derive/montgomery.rs` and `tests/xcii364_mont_discovery.rs`
returns no diff.  No unrelated drift was touched.

## 5. `tools/telescope_check.ml` — scope

`tools/telescope_check.ml` is **not** blind in the sense of this defect: it does
not model the Montgomery entry carry at all.  It proves only the general
telescoping identity, which is legitimately independent of the truncated-multiply
semantics:

- natural-number carrier, lines 54–82: `NSUM_0`, `NSUM_SUC`,
  `TELESCOPE_STEP` (`!n. A (SUC n) = A n + p n ==> !N. A N = A 0 + nsum …`) and
  `TELESCOPE_WEIGHTED`;
- integer carrier, lines 95–119: `iseq_sum`, `INT_NSUM_0`, `INT_NSUM_SUC`,
  `INT_TELESCOPE_STEP`, `INT_TELESCOPE_WEIGHTED`;
- report, lines 230–257: the list of those eight theorems and the axiom-mask check.

No line mentions Montgomery, an entry carry, `z0`, `C_inv`, `u`, modular
reduction or truncation.  The script is therefore left unchanged: it checks the
general telescope identity only, and adding an entry-carry claim there would be a
different theorem, not a fix to this one.

## 6. Files changed

- `src/tools/arith_derive/montgomery.rs` — `telescope_check` strengthened;
  `telescope_check_symbolic` keeps the old body; `MachineTransition` and the
  exact evaluators added; module doc-comment states the discipline rule; the
  stale blindness test replaced by the permanent negative control.
- `tests/xcii364_mont_discovery.rs` — the recovered-relation call passes the
  `InversePrecondition` and `EntryCancellation`; all existing assertions kept.
- `research/receipts/xcii366-telescope-machine-semantics.md` — this receipt.
- `TODO.md` — T11.64.1 marked done.
