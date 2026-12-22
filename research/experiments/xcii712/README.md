# XCII.712 — typed almost-Montgomery square (`NatAMontSqr`) production generalisation

Deterministic before/after classification of the 80 unsupported production
`montmul` / `montsqr` / `amontmul` / `amontsqr` rows after implementing the
generic typed `Conclusion::NatAMontSqr` parser and the word-carry almost-
Montgomery square closes (ARM/x86, 4/6 limbs).  The XCII.694 outputs are
preserved unchanged.

## Files

- `experiment_xcii712_classify_montmul_rows` (native; `src/tools/montmul_classify.rs`;
  Python prototypes `classify_montmul_rows.py` and `test_classifier.py` retired
  in `research/rust-port-deletions.json`) — deterministic 80-row classifier,
  same scope and public-input discipline as XCII.694, with a new output
  directory `.bench/xcii712/classification/**`.  It records emitted answer
  digests on the 22 accepted production rows (byte-identical regression is
  checked against the XCII.694 scratch answers when present).
- `classification.json`, `classification.csv` — deterministic XCII.712 outputs.
- `harness-manifest.json` and `queries/` — public query digest and public object
  digest binding for the one development-only sealed kernel capture; no human
  proof path or content is included.
- `kernel-capture.json` — derived from the sealed capture transcript/manifest:
  `===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3` for
  `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`.

## Reproduce

```sh
cargo test --offline --test t11_131_7g_experiments_batch2
target/debug/experiment_xcii712_classify_montmul_rows --check
```

The native tests cover scope, refusal distribution, only-14-changed regression,
emitted typing, verbatim refusal and determinism. No human proof is opened;
the native classifier refuses `/proofs/`, `.ml`, `.bench/ml_files` and
`s2n-bignum-bench` paths.

## Result

14 rows that previously hit `unrecognised-postcondition-equality-shape` are now
parsed: 4 ARM/x86 `_alt` word-carry rows emit (1 development kernel check), 8
ARM non-`_alt` Karatsuba rows refuse as `montgomery-karatsuba-almost-unregistered`
and 2 x86 non-`_alt` rows as `montgomery-x86-almost-unregistered`.  The other
66 rows are unchanged in refusal.  No coverage/ledger cell, held-out or
official-admission claim is made.
