# Incremental DSFB residual-intelligence fixtures (T11.116.12 / XCII.734)

These files are deterministic logical fixtures derived mechanically from the
committed T11.116.11 sparse-linear fixtures in
`research/fixtures/sparse-linear/` (themselves derived from committed
`linear_certificate.rs` / native-arith certificate fixtures).  They are inputs
to `tools/incremental_dsfb.rs`.  No human proof file and no `.bench` proof path
is used.

Each `.candidates` file is canonical
`tekmerion-incremental-candidates/v1`: it lists relationship rows with positive
costs in ascending candidate-id order.  Base systems renumber surviving facts
to contiguous `f0..` order and recompute `dims` from the base target/facts; the
dropped original fact forms are supplied as candidates (some with decoys).

## `fold4_missing_terminal`

Derived from `research/fixtures/sparse-linear/fold4.system` by dropping
original `fact=f10` (the terminal recurrence relation containing `r3`, `u3`,
`z6`, `z7`).  Base system is `10x26`; the target is out of span with exact
obstruction witness supported on `r3`.  Candidates:

- `c0` cost 1: `z7 = 0` (atom unrelated to the current witness);
- `c1` cost 2: zero row `0/1`;
- `c2` cost 7: the dropped `f10` relation (relevant to `r3`);
- `c3` cost 1: duplicate of surviving `f9` (dependent decoy).

Under the obstruction-directed `cost` schedule `c0`, `c1` and `c3` are
rejected with `r^T v = 0` before row reduction; `c2` is accepted and the target
becomes in span.

## `montmul_n4_missing_net_top`

Derived from `research/fixtures/sparse-linear/montmul_n4.system` by dropping
original `fact=f116..f123` (`8` facts; base `116x218`).  In addition to the
dropped fact rows (with differing positive costs), the candidate file includes
an atom-decoy `q_3 = 0`, a duplicate of surviving `f90` and a zero row.  Under
the `cost` schedule one dropped relation (`f117`) remains irrelevant for every
witness and is never accepted; the rest are accepted incrementally, the target
enters span, and the certificate is exactly verified against the final full
system (base facts plus accepted relationship rows).

## `montmul_n4_missing_net_top12`

Same derivation from `montmul_n4.system` dropping original `fact=f112..f123`
(`12` facts; base `112x212`) with the same decoy kinds.  All `12` dropped
relations are accepted through `12` obstruction steps; this fixture exercises
a longer addition sequence for incremental-vs-full-recomputation benchmarking.

All three fixtures are exercised by `tests/test_incremental_dsfb.py` and
`tools/incremental_dsfb_bench.py`; the committed benchmark report records the
measured operation counts and timings.
