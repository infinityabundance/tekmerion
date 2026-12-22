# Private loop + secret-select development-corpus routine (`n = 4`)

`dev_corpus_ct_loop_gen_loop_select` (native; retired Python prototype `gen_loop_select.py` in `research/rust-port-deletions.json`) deterministically generates
`bignum_loop_select_dev_n4.S`, its query, and with `--assemble` the object and
normalized decoded listing:

```sh
target/debug/dev_corpus_ct_loop_gen_loop_select --assemble
target/debug/dev_corpus_ct_loop_gen_loop_select --check
```

The routine computes `z[i] = min_unsigned(x[2i], x[2i+1])` for four limbs with
a public 4-iteration loop (`mov x2, #4`; backward `cbnz x2, .Lloop`) and a
secret-dependent fixed-latency selection (`cmp x5, x6`; `csel x7, x5, x6, lo`).
Load/store addresses and the loop counter are public; only the selected data
and comparison flags are secret. The event-trace safety proof and generated
two-run theorem are in `research/experiments/xcii710/` (XCII.710).

This is a private synthetic corpus source only; no production or human proof
text is used.
