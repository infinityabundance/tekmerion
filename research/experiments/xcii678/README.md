# XCII.678 — static reserve classification (T11.109.1, Phase 1)

Static classification of the **36 active reserve ids** by operation family and
public query shape alone, with **no emission** and **no human proof read**.

## Method

Input files (the only files the classifier opens):

- `research/axis-a/sealed-reserve.json` — the 36 active reserve ids;
- `research/axis-a/coverage.csv` — metadata `arch`, `op`, `family`;
- `.bench/problems.json` — the public task statement (`query` field) only.

Constraints enforced in code and in the test suite:

- no `.bench/s2n-bignum/**/proofs/*.ml`, no `.ml` file, no
  `validation_proof_path`, and no `.bench/s2n-bignum` path is ever opened;
  the native classifier (`src/tools/classify_reserve.rs`) retains the
  fail-closed proof-path refusal of the retired Python prototype;
- no `emit`, `emit_x86`, `guard`, or native `sealed_refusal_census` call;
- the classifier emits nothing except its own JSON output when `--write` is
  passed.

The classifier (`src/tools/classify_reserve.rs` + `src/bin/xcii678_classify_reserve.rs`;
the Python prototype `research/experiments/xcii678/classify_reserve.py` is
retired in `research/rust-port-deletions.json`) derives one of eight shape
classes from the public query string and maps each class to frozen-constructor
scope honestly:

| class | count | frozen-constructor scope |
| --- | ---: | --- |
| `fixed_width_x86_demont_inverse_mod` | 3 | **in scope** — x86 fixed-width de-Montgomery shape `(inverse_mod p (2 EXP (64*L)) * a) MOD p`, matching the registered `MontgomeryReduction` constructor (proven at x86 demont p256/p384/p384_alt) |
| `forward_montgomery_conversion` | 3 | out of scope (`tomont`) |
| `constant_multiply_mod` | 2 | out of scope (`cmul`) |
| `variable_length_montgomery_reduction` | 1 | out of scope (`emontredc`, `val k` / `8 divides`) |
| `modular_inverse` | 1 | out of scope (`modinv`) |
| `curve_group_point_scalar` | 16 | out of scope (curve group/point/scalar ops) |
| `post_quantum_mlkem` | 7 | out of scope (ML-KEM) |
| `post_quantum_mldsa` | 3 | out of scope (ML-DSA) |

Total: **36** (`in_scope=3`, `out_of_scope=33`).

## Digests

- retired prototype `research/experiments/xcii678/classify_reserve.py` sha256
  `e161650a2dfb01f120ea69d4ac2d0ecba9fb1a7c85c739c98c54db84fd7b84a7`
  (native owner `src/tools/classify_reserve.rs`; recorded in
  `research/rust-port-deletions.json`)
- `research/experiments/xcii678/reserve-classification.json` sha256
  `f794402082d7676ddf8dce48d1809a2ed17345f4f759057018e1ec17a63d4b2a`

The 36-task pre-spend reserve bytes are archived byte-identically as
`research/axis-a/sealed-reserve-v2.json` after the anchored preregistration.
To reproduce the exact Phase 1 JSON from that snapshot:

```sh
target/debug/xcii678_classify_reserve \
  --reserve research/axis-a/sealed-reserve-v2.json \
  --record-reserve-path research/axis-a/sealed-reserve.json
```

## Selection rule (written before any engine run)

> Among active reserve ids classified in-scope for a frozen constructor by
> public query shape alone, take all sorted by task id, up to 4 targets; if
> none, do not spend.

## Selected in-scope ids (3 of 3, sorted)

- `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`
- `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT`
- `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT`

## Test

```sh
cargo test --offline --test t11_131_7g_experiments_batch2
```

The native tests check completeness (36 rows), the expected 3 in-scope ids,
byte determinism, the fail-closed proof-open refusal, and that the classifier
contains no emission/census invocation.
