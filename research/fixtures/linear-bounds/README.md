# Linear inequality bound-certificate fixture (T11.118.14 / XCII.756)

This deterministic fixture exercises `tools/linear_bound_cert.py`, the
standalone prototype that extends relational equality certificates to rational
linear inequality bounds.  The input grammar is
`tekmerion-linear-bound-system/v1`:

```text
tekmerion-linear-bound-system/v1
claim=linear-inequality-system
vars=<sorted unique atoms>
equalities=<m>
equality=e0 <lhs> = <rhs>
...
inequalities=<k>
inequality=i0 <lhs> <= <rhs>
...
target <lhs> <= <rhs>
```

Each `<lhs>` is either `0/1` or sorted `atom=rational` tokens; rationals are
canonical `num/den` with `den > 0`, reduced, and no leading zeros.  A bound
certificate additionally contains an exact feasible point witness and the exact
rational equality multipliers `lambda=e*` and nonnegative inequality
multipliers `mu=i*`, sealed by a canonical SHA-256 payload digest.

## Cases

`cases.json` contains 11 cases: 6 certified bounds and 5 typed refusals.  The
same systems are also present as standalone `.system` files for direct CLI use.

### Committed-fixture-derived bounds

* `folded_correction_carry.system` — carry bound `c <= 15`, using facts `s0`
  (`c + x_c = 7`), `s1` (`cr - x_c = 8`) and the nonnegativity witness
  `n0: cr >= 0` (written as `-cr <= 0`) from the committed residual-directed
  discovery (DSFB) fixture
  `research/fixtures/dsfb-discovery/folded_correction.semantics`.  Exact
  multipliers: `lambda = (1, 1)`, `mu = (1)`; derived bound `15/1`.
* `folded_correction_quotient.system` — quotient bound `q <= 1`, using facts
  `s6` (`q + y_q = 0`), `s7` (`qr - y_q = 1`) and `n1: qr >= 0` from the same
  committed semantics file.  Exact multipliers: `lambda = (1, 1)`, `mu = (1)`;
  derived bound `1/1`.
* `folded_correction_correction.system` — conditional-correction identity
  `raw - corr = 11*d` with `d = 0` from facts `s2`, `s3`, `s8`, `s9`, giving
  the bound `raw - corr <= 0`.  Exact equality multipliers:
  `lambda = (11, -22, 1, -1)`; derived bound `0/1`.
* `barrett_relaxed_bound.system` — the rational linear relaxation of the
  committed Barrett error-2 boundary case `bar17_error2_2703`
  (`p = 17`, `base = 8`, `n = 2`, `x = 2703`) from
  `research/fixtures/modular-arithmetic/cases.json`.  The linear constraints
  encode the exact division/remainder equations
  `x = 8*x1 + x0`, `240*x1 = 512*q_hat + t`, `x = 17*q + r`, `x = 2703`, with
  `0 <= x0 <= 7`, `0 <= t <= 511`, `0 <= r <= 16`.  The bound engine derives
  exactly `q - q_hat <= 1039/512` (`= 2.029296875`, exact rational endpoint).
* `barrett_integer_target.system` — the same system with the integer error
  target `q - q_hat <= 2`.  The rational linear relaxation does **not** entail
  this stronger bound (`1039/512 > 2`), so the tool refuses `NotCertified`.
  The committed modular-arithmetic derivation proves the integer bound `2`
  using floor/integrality reasoning (`q_hat = floor(...)`, integer quotient and
  remainder); that reasoning is outside this exact linear rational fragment and
  is deliberately not faked here.

### Correlated variables

* `correlated_equality_transfer.system` — `x - y = 0`, `x <= 3`, target
  `y <= 3`.  The certificate uses the equality with multiplier `-1` and the
  inequality with multiplier `1`; a naive interval abstraction that discards
  the `x`/`y` correlation would lose the upper bound on `y`.
* `correlated_sum_tight.system` — `x + y = 5`, `x <= 7`, `y <= 7`, target
  `2*x + 2*y <= 10`; the equality alone yields the tight bound with multiplier
  `2`.

### Infeasible, unbounded and non-implied controls

* `infeasible_equalities.system` — `x = 0` and `x = 1`; the engine reports
  `Infeasible` with an independently checked Farkas witness
  `lambda = (1, -1)`, constant `-1/1 < 0`.
* `infeasible_inequalities.system` — `x <= 0` and `-x <= -1`; refused
  `Infeasible` with a Farkas witness.
* `unbounded_target.system` — `x >= 0`, target `x <= 5`; refused `Unbounded`
  with the exact verified ray `r = (1, 0)`, `q^T r = 1/1`.
* `not_certified_tighter_bound.system` — `x <= 3`, target `x <= 2`; feasible
  and bounded above, but the requested bound is tighter than the implication,
  so refused `NotCertified` (no certificate fabricated).

## Exact fragment and limits

The prototype covers rational linear equalities and non-strict linear
inequalities over finitely many free rational variables (the linear rational
LP/Farkas fragment), with exact feasible-witness verification.  It does not
cover nonlinear arithmetic, bilinear carry/product terms, floor/modular or
integer congruences, strict inequalities, mixed-integer or disjunctive
reasoning, or quantified formulas.  In particular the stronger integer Barrett
bound `q - q_hat <= 2` is outside this fragment and is refused rather than
claimed.  No human proof file or `.bench` proof tree is used.
