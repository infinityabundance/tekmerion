# Native exact linear-certificate fixtures (T11.116.8)

`montmul_n4.cert` is the canonical scaled linear certificate for the committed
width-4 Montgomery-multiply linear system fixture in
`src/tools/arith_derive/linear_certificate.rs` (`montmul_system(4)` in the
module's tests, also exercised by
`the_montmul_product_reduction_telescope_is_an_integer_certificate`).

It records the exact identity

```text
    D * target = sum_i mu_i * fact_i ,   D > 0, mu_i in Z
```

over the named atoms and rational constants of that fixture.  The file was
produced by a temporary `rustc` harness (kept out of the tree under `.bench/`)
that included the committed `exact_int.rs` and `linear_certificate.rs` modules
read-only, reproduced the committed `montmul_system(4)` construction, called
`find_certificate`, and serialized the returned `denominator` and `lambda`
with the canonical certificate grammar:

```text
tekmerion-native-arith-cert/v1
claim=scaled-linear-identity
scale=<positive decimal integer>
target <const-rat> [<atom>=<rat> ...]
fact=f0 <const-rat> [<atom>=<rat> ...]
...
coeff=f0 <signed decimal integer>
...
digest=sha256:<64 lowercase hex of all preceding lines, including trailing LF>
```

Property values: `facts=124`, `nonzero_coeffs=116`, `atoms=224`, `scale=1`,
`payload_bytes=21944`, certificate size 22,023 bytes.  The committed file is
verified independently by `tools/native_arith_check.rs` and by
`tests/test_native_arith_check.py`; no HOL proof or human proof file is used.
