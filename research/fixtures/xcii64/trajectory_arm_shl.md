# XCII.64 trajectory — `arm.bignum_shl_small`

Recorded 2026-12-04 on `staging` at base `6db97bd`. Two records are kept
separate; neither is presented as a generated close.

## A. Mechanism test — the bounded loop (`tools::closed_loop`)

`cargo test --offline --lib tools::closed_loop` and
`tools::residual::tests::closed_loop_refines_from_a_captured_residual`.

```
iteration 1 candidate=naive outcome=Failed
  residual| 1 [`a < 2 EXP (64 * n)`]
  residual| 2 EXP (c MOD 64) * lowdigits a (i + 1) = bignum_from_memory (z,i + 1) s
iteration 2 candidate=carry outcome=Closed
final candidate=carry closed=true residual_driven=true
```

The `refine` step calls `residual::refine_from_residual`, which runs
`discover_shift` and returns the discovered invariant only when the residual
names a destination/limb relation. The `Prover` in this test is a fake that
refuses `naive` and accepts `carry`; it proves the *loop wiring*, not a kernel
close.

## B. Recorded two-candidate kernel run (XCII.62, actual `PROFILE`/judge)

| iteration | candidate | invariant | `PROFILE` | judge | answer SHA-256 |
|---|---|---|---|---|---|
| 1 | ablated (naive) | `2^s A_j = Z_j` | `0.255 FAIL` | `FAIL` | `8ebb833e…a341c` |
| 2 | discovered (carry) | `2^(64j)c_j + Z_j = 2^s A_j` | `0.577 OK` | `OK` | `327e3c39…f3d8` |

The iteration-1 residual (verbatim, `.run.outlog` lines 6430–6479) is quoted in
`research/receipts/xcii62-residual-discovery.md` §1; it is the post-state
obligation `2 EXP (c MOD 64) * lowdigits a (i + 1) = bignum_from_memory (z,i+1) s`
under the 12 hypotheses listed there.

**Caveat.** Iteration 2's candidate is the fixed skeleton, byte-identical to the
disclosed port (`327e3c39…`). This record shows that consuming the residual
changes the *kernel outcome*; it does **not** show a generated close. The
structural close is still unregistered, so `emit` refuses (see the receipt §5).
