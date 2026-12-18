# Sparse linear-certificate fixtures (T11.116.11 / XCII.733)

These canonical system files are inputs to `tools/sparse_linear_cert.rs`
(grammar `tekmerion-sparse-system/v1`, see the tool documentation).  They are
small plain-ASCII fixtures; no human proof file and no `.bench` proof path is
used.

## `montmul_n4.system`

Converted mechanically from the committed XCII.730 certificate
`research/fixtures/native-arith/montmul_n4.cert` (which itself was produced
from the committed width-4 `montmul_system(4)` fixture in
`src/tools/arith_derive/linear_certificate.rs`): the target and fact lines are
kept verbatim and prefixed with the system header/claim/dimension header.  The
system is `A^T lambda = e` with `dims=124x224` (`124` facts, `224` atom
columns, no nonzero constant column), `420` structural nonzeros.  Its unique
rational solution is integral (`D = 1`, `116` nonzero coefficients), and the
canonical certificate emitted by `tools/sparse_linear_cert.rs` is byte-for-byte
identical to `research/fixtures/native-arith/montmul_n4.cert` (SHA-256
`33e004aff18a04e61dcae6198c2be7cd9e2a5b569094b969ca5a2c1f51f1932e`).

## `fold4.system`

Generated from the committed `fold_facts(4)` construction in
`src/tools/arith_derive/linear_certificate.rs` (test fixture used by
`telescoped_recurrence_has_an_integer_certificate`): dimensions `11x26`
(`11` facts, `26` atoms, no nonzero constant column), `43` structural nonzeros.
The committed expected solution is

```text
lambda = [-1, -T, -T^2, -T^3, +T, +T^2, +T^3, +T^4, +T^5, +T^6, +T^7], T = 2^64
```

so the certificate is integral (`D = 1`, `11` nonzero coefficients) with
largest coefficient `T^7 = 2^448` (449 bits).

Both fixtures are checked by `tests/test_sparse_linear_cert.py`; both solve
with `tools/sparse_linear_cert.rs` under Markowitz, Bareiss, modular and
adaptive paths and agree with the committed current path
(`linear_certificate::find_certificate`) on scale and coefficients.
