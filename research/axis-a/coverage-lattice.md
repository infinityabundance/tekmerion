# Coverage lattice (T11.23.8)

Generated from `research/axis-a/coverage.csv` by `tools/coverage_lattice.py`.
Source SHA-256: `200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4`.
Rows: **619** unsupported targets (one row each).

## Method

- `required_capabilities` is derived by the documented `OP_CAPS` and family rules in `tools/coverage_lattice.py`. It is not hand-typed per target.
- `est_difficulty` is the sum of the declared effort weights in the vocabulary; it is an **estimate**, not a measurement.
- The counts below are computed from the CSV and its mapping. `targets` is the number of unsupported rows that list the capability; `rarest` counts only rows in which that capability is the least-common one (a sharper lower bound). Neither is a claim that a target is closable.

## Declared vocabulary and effort weights

| capability | effort | rationale |
|---|---:|---|
| `carry-conservation` | 3 | limb-wise carry/borrow conserves the integer across the chain |
| `operand-exhaustion` | 5 | every operand length/shape or recursive split is covered |
| `padding` | 2 | partial top limb or packing words are shown ignored or bounded |
| `product-channel` | 4 | 64x64->128 low/high product decomposition and its sign |
| `positional-weight` | 3 | schoolbook B^(i+j) weight / decoded index relation |
| `nested-induction` | 6 | one or more loops, or nested loops, need inductive summaries |
| `modular-reduction` | 5 | reduction modulo a fixed modulus (Montgomery/pseudo-Mersenne) |
| `quotient-witness` | 6 | an existential quotient/remainder or modulus multiple is synthesised |
| `lane-semantics` | 5 | vector/lane/word-parallel state (SIMD, Keccak lanes, AES round) |
| `abi-region` | 2 | memory region, length and aliasing/overflow ABI conditions |
| `relational` | 2 | boolean/select/conditional behaviour (compare, cneg, select) |
| `range` | 3 | numeric range/overflow bound on a result (0 <= out < p, no wrap) |

## Count per operation

| op | unsupported targets |
|---|---:|
| `edwards25519` | 54 |
| `mod` | 50 |
| `p521` | 48 |
| `montsqr` | 40 |
| `montmul` | 36 |
| `inv` | 30 |
| `p256` | 27 |
| `mldsa` | 22 |
| `mlkem` | 22 |
| `cmul` | 20 |
| `curve25519` | 20 |
| `p384` | 20 |
| `mul` | 19 |
| `sqr` | 19 |
| `montinv` | 18 |
| `sm2` | 16 |
| `aes` | 13 |
| `tomont` | 13 |
| `invsqrt` | 12 |
| `secp256k1` | 12 |
| `sqrt` | 12 |
| `sha3` | 10 |
| `deamont` | 9 |
| `emontredc` | 7 |
| `kmul` | 6 |
| `demont` | 5 |
| `cdiv` | 4 |
| `madd` | 4 |
| `modinv` | 4 |
| `word` | 4 |
| `ksqr` | 3 |
| `optneg` | 3 |
| `amontifier` | 2 |
| `amontmul` | 2 |
| `amontredc` | 2 |
| `amontsqr` | 2 |
| `bitfield` | 2 |
| `cmnegadd` | 2 |
| `cmod` | 2 |
| `coprime` | 2 |
| `divmod10` | 2 |
| `modexp` | 2 |
| `modifier` | 2 |
| `montifier` | 2 |
| `montredc` | 2 |
| `mux16` | 2 |
| `negmodinv` | 2 |
| `normalize` | 2 |
| `optsubadd` | 2 |
| `cmadd` | 1 |
| `copy` | 1 |
| `muladd10` | 1 |

## Count per capability

| capability | targets | rarest rows | frontier rows | effort |
|---|---:|---:|---:|---:|
| `range` | 614 | 0 | 12 | 3 |
| `carry-conservation` | 535 | 0 | 10 | 3 |
| `modular-reduction` | 497 | 0 | 101 | 5 |
| `product-channel` | 450 | 1 | 59 | 4 |
| `positional-weight` | 405 | 73 | 0 | 3 |
| `nested-induction` | 254 | 22 | 254 | 6 |
| `quotient-witness` | 249 | 192 | 249 | 6 |
| `padding` | 233 | 190 | 0 | 2 |
| `lane-semantics` | 67 | 29 | 0 | 5 |
| `abi-region` | 58 | 34 | 3 | 2 |
| `relational` | 54 | 52 | 3 | 2 |
| `operand-exhaustion` | 26 | 26 | 0 | 5 |

## Priority: targets / estimated effort

| rank | capability | targets | rarest | frontier | effort | ratio |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `range` | 614 | 0 | 12 | 3 | 204.67 |
| 2 | `carry-conservation` | 535 | 0 | 10 | 3 | 178.33 |
| 3 | `positional-weight` | 405 | 73 | 0 | 3 | 135.00 |
| 4 | `padding` | 233 | 190 | 0 | 2 | 116.50 |
| 5 | `product-channel` | 450 | 1 | 59 | 4 | 112.50 |
| 6 | `modular-reduction` | 497 | 0 | 101 | 5 | 99.40 |
| 7 | `nested-induction` | 254 | 22 | 254 | 6 | 42.33 |
| 8 | `quotient-witness` | 249 | 192 | 249 | 6 | 41.50 |
| 9 | `abi-region` | 58 | 34 | 3 | 2 | 29.00 |
| 10 | `relational` | 54 | 52 | 3 | 2 | 27.00 |
| 11 | `lane-semantics` | 67 | 29 | 0 | 5 | 13.40 |
| 12 | `operand-exhaustion` | 26 | 26 | 0 | 5 | 5.20 |

The ratio is the requested ordering device. `targets` is an upper bound on unlocked targets (a shared capability is listed by many rows); `rarest` and `frontier` are sharper lower bounds. `rarest` is 0 for a capability that is never the sole bottleneck; `frontier` counts rows where it is the hardest required capability. `padding` (effort 2) ranks above `product-channel` (effort 4) precisely because it is cheap and shared, not because it is more fundamental.

Read as *where the hard work is* (rows in which the capability is the highest-effort requirement), the order is: `nested-induction` (254), `quotient-witness` (249), `modular-reduction` (101), `product-channel` (59), `range` (12), `carry-conservation` (10), `abi-region` (3), `relational` (3). This is the actionable companion to the ratio list: the ratio list says where a unit of effort has the widest reach, while the frontier list says which capability actually has to be built to close the largest number of hard targets.

## Estimated difficulty distribution

| summed effort units | targets |
|---:|---:|
| 4 | 3 |
| 7 | 2 |
| 8 | 9 |
| 9 | 2 |
| 10 | 2 |
| 13 | 20 |
| 14 | 8 |
| 15 | 34 |
| 16 | 10 |
| 17 | 58 |
| 18 | 68 |
| 19 | 15 |
| 20 | 32 |
| 21 | 4 |
| 22 | 2 |
| 23 | 69 |
| 24 | 141 |
| 25 | 15 |
| 26 | 109 |
| 27 | 5 |
| 28 | 4 |
| 36 | 7 |

These are sums of the declared weights, not clock estimates.

## Blockers

| TODO id | rows |
|---|---:|
| `T11.23.5` | 4 |
| `T11.25.7` | 2 |
| `T11.26.1` | 2 |
| `T11.26.2` | 2 |

`blocked_by` is populated only where TODO.md already names an open item. An empty field means no single open id is on record, not that the row is unblocked. `T11.23.10` (Tekmerion-Sealed) is a release gate, not a capability of an ordinary s2n-bignum task; no ledger row is a sealed task, so it appears only if a future row names one.

## Caveats

- The lattice does not modify `coverage.csv` and does not mark any task closable.
- `est_difficulty` and the effort weights are declared judgements, not measurements.
- The mapping is op/family-level. Two routines with the same op/family share a capability set even if their instruction schedules differ; the decoded-schedule invariant is a separate obligation (T11.26.1).
- `rarest` allocates tied rows to every tied capability, so its column does not sum to the row count.
