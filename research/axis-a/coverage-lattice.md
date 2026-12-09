# Coverage lattice (T11.23.8)

Generated from `research/axis-a/coverage.csv` by `tools/coverage_lattice.py`.
Source SHA-256: `91a805275a532235b97120e397c9f6da28df0f2301dc871bba95dac7c144be10`.
Rows: **642** unsupported targets (one row each).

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
| `mod` | 57 |
| `edwards25519` | 54 |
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
| `demont` | 14 |
| `aes` | 13 |
| `tomont` | 13 |
| `deamont` | 12 |
| `invsqrt` | 12 |
| `secp256k1` | 12 |
| `sqrt` | 12 |
| `sha3` | 10 |
| `emontredc` | 7 |
| `kmul` | 6 |
| `optneg` | 6 |
| `cdiv` | 4 |
| `madd` | 4 |
| `modinv` | 4 |
| `word` | 4 |
| `ksqr` | 3 |
| `amontifier` | 2 |
| `amontmul` | 2 |
| `amontredc` | 2 |
| `amontsqr` | 2 |
| `bitfield` | 2 |
| `cmadd` | 2 |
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
| `copy` | 1 |
| `muladd10` | 1 |

## Count per capability

| capability | targets | rarest rows | frontier rows | effort |
|---|---:|---:|---:|---:|
| `range` | 637 | 0 | 16 | 3 |
| `carry-conservation` | 558 | 0 | 14 | 3 |
| `modular-reduction` | 516 | 0 | 101 | 5 |
| `product-channel` | 462 | 1 | 59 | 4 |
| `positional-weight` | 417 | 73 | 0 | 3 |
| `quotient-witness` | 268 | 168 | 268 | 6 |
| `nested-induction` | 254 | 62 | 254 | 6 |
| `padding` | 237 | 193 | 0 | 2 |
| `lane-semantics` | 67 | 29 | 0 | 5 |
| `abi-region` | 58 | 51 | 3 | 2 |
| `relational` | 58 | 56 | 3 | 2 |
| `operand-exhaustion` | 26 | 26 | 0 | 5 |

## Priority: targets / estimated effort

| rank | capability | targets | rarest | frontier | effort | ratio |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `range` | 637 | 0 | 16 | 3 | 212.33 |
| 2 | `carry-conservation` | 558 | 0 | 14 | 3 | 186.00 |
| 3 | `positional-weight` | 417 | 73 | 0 | 3 | 139.00 |
| 4 | `padding` | 237 | 193 | 0 | 2 | 118.50 |
| 5 | `product-channel` | 462 | 1 | 59 | 4 | 115.50 |
| 6 | `modular-reduction` | 516 | 0 | 101 | 5 | 103.20 |
| 7 | `quotient-witness` | 268 | 168 | 268 | 6 | 44.67 |
| 8 | `nested-induction` | 254 | 62 | 254 | 6 | 42.33 |
| 9 | `abi-region` | 58 | 51 | 3 | 2 | 29.00 |
| 10 | `relational` | 58 | 56 | 3 | 2 | 29.00 |
| 11 | `lane-semantics` | 67 | 29 | 0 | 5 | 13.40 |
| 12 | `operand-exhaustion` | 26 | 26 | 0 | 5 | 5.20 |

The ratio is the requested ordering device. `targets` is an upper bound on unlocked targets (a shared capability is listed by many rows); `rarest` and `frontier` are sharper lower bounds. `rarest` is 0 for a capability that is never the sole bottleneck; `frontier` counts rows where it is the hardest required capability. `padding` (effort 2) ranks above `product-channel` (effort 4) precisely because it is cheap and shared, not because it is more fundamental.

Read as *where the hard work is* (rows in which the capability is the highest-effort requirement), the order is: `quotient-witness` (268), `nested-induction` (254), `modular-reduction` (101), `product-channel` (59), `range` (16), `carry-conservation` (14), `abi-region` (3), `relational` (3). This is the actionable companion to the ratio list: the ratio list says where a unit of effort has the widest reach, while the frontier list says which capability actually has to be built to close the largest number of hard targets.

## Estimated difficulty distribution

| summed effort units | targets |
|---:|---:|
| 4 | 3 |
| 7 | 2 |
| 8 | 12 |
| 9 | 2 |
| 10 | 3 |
| 13 | 20 |
| 14 | 8 |
| 15 | 34 |
| 16 | 10 |
| 17 | 63 |
| 18 | 68 |
| 19 | 17 |
| 20 | 32 |
| 21 | 4 |
| 22 | 2 |
| 23 | 69 |
| 24 | 152 |
| 25 | 15 |
| 26 | 110 |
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
