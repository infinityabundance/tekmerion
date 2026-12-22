# XCII.684 — mechanical shape-tested reserve scope (T11.110.1)

This experiment re-runs the XCII.678 public-query-shape classifier on the current
33-task active reserve (`research/axis-a/sealed-reserve.json`) and applies the
mechanical kernel-witness rule in `tools/reserve_scope.py` against
`research/axis-a/reserve-shape-witnesses.json`.

## Result

- Active reserve rows: **33**
- Rows whose shape class has a valid kernel-checked witness: **0**
- Rows in scope under the new rule: **0**
- Selected / spent: **0** — no reserve spend is permitted until a frozen
  constructor has a kernel-checked witness for a remaining typed query shape.

The only shape class with valid witnesses is
`fixed_width_x86_demont_inverse_mod` (six exposed x86 de-Montgomery targets with
`===VERDICT=== status=checked` receipt lines from XCII.570/668/681 and admission
in XCII.571/668/682). All three reserve2 ids of that class were already spent;
none of the remaining 33 has a witness.

## Files

- `experiment_xcii684_recheck_reserve_scope` (native; `src/tools/xcii684_recheck.rs`;
  Python prototype `recheck_reserve_scope.py` retired in
  `research/rust-port-deletions.json`) — deterministic recheck generator.
- `reserve-scope-recheck.json` — all 33 rows with task, arch, op, family, shape
  class, witness presence, in-scope decision, reason, plus summary counts.
- `research/axis-a/reserve-shape-witnesses.json` — canonical witness table.
- `tools/reserve_scope.py` — retained frozen oracle for fail-closed witness
  validation and selection gate.
- `sealed_reserve3_select_reserve3` (native; `src/tools/sealed_reserve3_select.rs`;
  Python prototype `research/sealed/reserve3/select_reserve3.py` retired) —
  future selector routed through the scope module; refuses to select/write
  targets without a witness.

## Reproduce

```sh
target/debug/experiment_xcii684_recheck_reserve_scope --write
target/debug/sealed_reserve3_select_reserve3
cargo test --offline --test t11_131_8f_python_test_batch reserve_scope
```
