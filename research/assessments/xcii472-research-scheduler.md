# XCII.472 — deterministic research scheduler (T11.81.9 / T11.86.3.3–.5)

- **Generated file.** This document and `research/assessments/xcii472-schedule.json` are emitted by the scheduler; neither is hand-edited.
- **Status.** Development tool, advisory only. It does **not** change coverage, does **not** admit a proof, and infers **zero** certified impossibilities.
- **Inputs.** Measured coverage CSV and failure store; every prior is labelled **uncalibrated prior**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py --hypergraph
```

Content hash of `research/assessments/xcii472-schedule.json`:

```
sha256(research/assessments/xcii472-schedule.json) = bc1caa05d2561c013bde475bb70401321c9920b9723239626a19368d07fee6df
```

## 1. Formula and labels

```text
S = P * G * R * V / (C + eps)
```

`R` is measured (unsupported tasks in the cluster). `G` is measured (`distinct families x distinct architectures`). `P`, `C`, `V` and `eps` are **uncalibrated priors** from `dev/research_scheduler/priors.json`; they are not measurements. Ties break by larger `R`, then larger `G`, then cluster name. No timestamp, randomness or hash-order iteration enters the ranking.

| Prior | Value | Label | Source | Rationale |
|---|---:|---|---|---|
| `P` | 0.5 | **uncalibrated_prior** | author-set default in dev/research_scheduler/priors.json | A neutral probability that a cluster is tractable with the current proof pipeline. It is a scheduling placeholder, not a measured success rate. |
| `C` | 1.0 | **uncalibrated_prior** | author-set default in dev/research_scheduler/priors.json | Relative cost of one cluster in cluster-task units. 1.0 makes the division neutral; no per-cluster cost measurement exists. |
| `V` | 1.0 | **uncalibrated_prior** | author-set default in dev/research_scheduler/priors.json | Uniform research value. Raising it for a cluster is a research decision and must be recorded as an override in this file. |
| `eps` | 1e-09 | **uncalibrated_prior** | author-set constant in dev/research_scheduler/priors.json | Guard in the denominator so that C = 0 cannot divide by zero. It is not a measured quantity. |

## 2. Measured totals

| Quantity | Value | Source |
|---|---:|---|
| Coverage rows | 898 | `coverage.csv` |
| Unsupported tasks | 642 | `coverage.csv` (`status=unsupported`) |
| Official accepted | 256 | `coverage.csv` |
| arm unsupported | 343 | `coverage.csv` |
| x86 unsupported | 299 | `coverage.csv` |
| op clusters | 52 | derived |
| (op, family) subclusters | 248 | derived; sums to 642 tasks |
| empty-family unsupported tasks | 57 | labelled `(unassigned)` |

The cluster task sum is **642**, equal to the unsupported total; `coverage-summary.json` is checked at load time and a mismatch is a refusal.

## 2b. Capability-level ranking (T11.87.4)

The capability map is declared in `dev/research_scheduler/capabilities.json` (schema `tekmerion-research-capabilities/v1`, label `declared_capability_map`). It groups the unsupported operations into mathematical capabilities. An operation is assigned only where the map records a `source` and `rationale`; an operation whose name does not identify one mathematical capability is listed as `unmapped` with a reason and is not scored. Both rankings are emitted in `research/assessments/xcii472-schedule.json`.

| Quantity | Value |
|---|---:|
| Capabilities | 12 |
| Mapped operations | 51 |
| Unmapped operations (explicit) | 1 |
| Mapped tasks | 641 |
| Unmapped tasks | 1 |
| Total tasks | 642 |
| Unsupported tasks | 642 |

Reconciliation: mapped tasks **641** + unmapped tasks **1** = **642**, equal to the unsupported total **642** (checked at load time).

### Declared capability map

| capability | ops | source | rationale |
|---|---|---|---|
| `bignum-multiplication-and-squaring` | `kmul`, `ksqr`, `madd`, `mul`, `muladd10`, `sqr` | tools/coverage_lattice.py section 'plain arithmetic' for mul, sqr, kmul, ksqr, muladd10, madd | These are integer product and sum-of-products routines: schoolbook multiply/square, Karatsuba multiply/square (kmul/ksqr), multiply-accumulate by ten (muladd10) and a general multiply-add (madd). The lattice assigns them carry, product-channel, positional-weight and range obligations, not modular reduction. |
| `bitfield-scan-and-selection` | `bitfield`, `mux16`, `normalize` | tools/coverage_lattice.py section 'predicates / selection' for bitfield and mux16; upstream s2n-bignum comments for bignum_bitfield, bignum_mux16 and bignum_normalize | bignum_bitfield extracts a one-word bitfield, bignum_mux16 selects one element from a 16-element table, and bignum_normalize shifts a bignum left until its top bit is set and returns the shift count (a leading-zero scan). These are bit/scan/selection operations, not arithmetic on field elements. |
| `certified-quotient-witness-synthesis` | `cdiv`, `coprime`, `divmod10`, `word` | tools/coverage_lattice.py OP_CAPS and family rules; upstream s2n-bignum comments for bignum_cdiv, bignum_coprime, bignum_divmod10, word_divstep59 and word_recip | Each routine's proof must synthesize an existential quotient/remainder, gcd, division step or reciprocal witness. bignum_cdiv returns the true remainder of a bignum divided by a word, bignum_coprime tests gcd(x,y)=1, bignum_divmod10 divides by ten, and the `word` families are divstep59 and recip. The lattice family rules add quotient-witness for divstep59 and recip. This is the capability the lattice calls the quotient-witness frontier. |
| `constant-time-conditional-arithmetic` | `cmadd`, `cmnegadd`, `optneg`, `optsubadd` | tools/coverage_lattice.py section 'conditional / constant-time variants' for cmadd, cmnegadd, optneg, optsubadd | These routines provide optional negation, optional addition/subtraction and constant-time conditional add variants. The lattice assigns them carry, relational (select/conditional) and range obligations; they do not perform an unconditional field product or reduction. |
| `elliptic-curve-group-operations` | `curve25519`, `edwards25519`, `p256`, `p384`, `p521`, `secp256k1`, `sm2` | tools/coverage_lattice.py section 'curves' and CURVE_OPS; coverage.csv families (jadd/jdouble/jmixadd/jscalarmul, ladderstep/x25519, epadd/epdouble, encode/decode, scalarmulbase/scalarmuldouble) | These operations are the point group law, scalar multiplication and point serialisation for named elliptic curves (Edwards25519, Curve25519, P-256, P-384, P-521, secp256k1, SM2). Their families are point-addition, doubling, mixed addition, ladder and scalar-multiplication steps, not generic field reduction. |
| `fixed-modulus-reduction` | `cmod`, `mod` | tools/coverage_lattice.py OP_CAPS for mod and cmod; upstream s2n-bignum comments for bignum_cmod and bignum_mod_p* | Every unsupported `mod` row is a fixed-modulus reduction (bignum_mod_p256, ...; the length-parameterised bignum_mod is already accepted). bignum_cmod returns a bignum modulo a single word. Both reduce an integer modulo a fixed modulus and require modular-reduction and quotient-witness obligations, without Montgomery-domain products. |
| `modular-inversion-and-exponentiation` | `inv`, `modexp`, `modinv`, `montinv`, `negmodinv` | tools/coverage_lattice.py section 'inversion / exponentiation' for inv, montinv, modinv, negmodinv, modexp | Each routine computes a modular inverse (inv, montinv, modinv, negmodinv) or a modular power (modexp). The lattice groups them together because their proofs share a divstep/Binary-GCD or exponentiation loop with modular reduction and a quotient/Bezout witness. |
| `montgomery-arithmetic` | `amontifier`, `amontmul`, `amontredc`, `amontsqr`, `deamont`, `demont`, `emontredc`, `modifier`, `montifier`, `montmul`, `montredc`, `montsqr`, `tomont` | tools/coverage_lattice.py section 'Montgomery family'; upstream s2n-bignum comments for bignum_modifier, bignum_tomont, bignum_demont and the amont variants | These routines multiply, square, reduce or convert representation in the Montgomery domain. bignum_modifier computes 2^(64k) mod m, the identity constant for Montgomery multiplication; tomont/demont/deamont/montifier/amontifier convert to or from the domain; montmul/montsqr/montredc and the amont/emont variants perform the domain product and reduction. |
| `polynomial-and-lattice-arithmetic` | `mldsa`, `mlkem` | tools/coverage_lattice.py section 'post-quantum' and the mldsa/mlkem OP_CAPS; coverage.csv families (ntt, intt, basemul, pointwise, reduce, rej_uniform, tobytes/frombytes) | ML-DSA and ML-KEM are polynomial-ring/lattice schemes. Their unsupported families are number-theoretic transforms (ntt/intt), pointwise and basemul products, coefficient reduction and packed polynomial I/O, not integer bignum or curve arithmetic. |
| `prime-field-scalar-multiplication` | `cmul` | research/receipts/v4-protocol-notes.md:54 ('small-constant cmul'); research/receipts/xcii67-shr-add-sub.md:370 ('scalar multiply (cmul)'); tools/coverage_lattice.py OP_CAPS for cmul; upstream s2n-bignum comments for bignum_cmul_p25519/p256/p256k1/p384/p521/sm2 ('multiply by a single word modulo p') | bignum_cmul_* computes z := (c * x) mod p for a single-word scalar c and a reduced field element x. Committed receipts describe it as a scalar/small-constant multiply, and the upstream comment fixes the modulo-p reduction. It is a modular scalar multiplication, distinct from full-width bignum multiplication and from Montgomery-domain products. The lattice records product-channel, positional-weight and relational obligations. |
| `square-root-and-quadratic-residue` | `invsqrt`, `sqrt` | tools/coverage_lattice.py OP_CAPS for sqrt and invsqrt; coverage.csv families p25519 and p25519_alt | sqrt and invsqrt compute a square root and inverse square root in the p25519 field. Their proofs share exponentiation-by-(p+1)/4-style exponent chains and a residue/range obligation distinct from general inversion. |
| `symmetric-cryptographic-permutations` | `aes`, `sha3` | tools/coverage_lattice.py section 'symmetric' for aes and sha3; coverage.csv families (xts_encrypt/xts_decrypt, keccak*_f1600) | AES-XTS rounds and Keccak-f[1600] permutations are lane-structured symmetric primitives. Their unsupported families are the AES XTS encrypt/decrypt paths and the Keccak f1600 permutations, not integer or field arithmetic. |
| `unmapped` | `copy` (1 task(s)) | — | The operation token `copy` conflates two routines: `bignum_copy` (a plain zero-extending/truncating memory copy) and `bignum_copy_row_from_table` (a constant-time table-row selection, the only unsupported family). The declared lattice assigns this op only the proof obligations `abi-region` and `relational`, which are not a mathematical capability. Because the operation-level name does not identify one mathematical capability, it is left unmapped rather than guessed. |

### Top 10 capabilities by score

| rank | capability | R | ops | families | archs | G | P | C | V | Score | rare | failure verdict |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| 1 | `elliptic-curve-group-operations` | 197 | 7 | 45 | 2 | 630 | 0.5 | 1.0 | 1.0 | 62054.999938 | false | no_recorded_failure |
| 2 | `montgomery-arithmetic` | 136 | 13 | 12 | 2 | 312 | 0.5 | 1.0 | 1.0 | 21215.999979 | false | no_recorded_failure |
| 3 | `bignum-multiplication-and-squaring` | 52 | 6 | 12 | 2 | 144 | 0.5 | 1.0 | 1.0 | 3743.999996 | false | empirical_negative_knowledge_only |
| 4 | `fixed-modulus-reduction` | 59 | 2 | 26 | 2 | 104 | 0.5 | 1.0 | 1.0 | 3067.999997 | false | no_recorded_failure |
| 5 | `polynomial-and-lattice-arithmetic` | 44 | 2 | 22 | 2 | 88 | 0.5 | 1.0 | 1.0 | 1935.999998 | false | no_recorded_failure |
| 6 | `modular-inversion-and-exponentiation` | 56 | 5 | 6 | 2 | 60 | 0.5 | 1.0 | 1.0 | 1679.999998 | false | no_recorded_failure |
| 7 | `symmetric-cryptographic-permutations` | 23 | 2 | 9 | 2 | 36 | 0.5 | 1.0 | 1.0 | 414.000000 | false | no_recorded_failure |
| 8 | `prime-field-scalar-multiplication` | 20 | 1 | 13 | 2 | 26 | 0.5 | 1.0 | 1.0 | 260.000000 | false | no_recorded_failure |
| 9 | `certified-quotient-witness-synthesis` | 12 | 4 | 4 | 2 | 32 | 0.5 | 1.0 | 1.0 | 192.000000 | true | no_recorded_failure |
| 10 | `constant-time-conditional-arithmetic` | 12 | 4 | 4 | 2 | 32 | 0.5 | 1.0 | 1.0 | 192.000000 | true | established_resolution_available |

`G` at capability level is measured as `distinct_ops x distinct_families x distinct_architectures`; `R` is the blocked task count. `P`, `C`, `V` and `eps` are the same **uncalibrated_prior** values used by the operation ranking.

### Capability exploration quota

The same quota is reused: rare capabilities are those at or below **12** tasks (the lowest 25% by count; ties included: 3 capabilities). The shortlist is **12** with **20% = 2** reserved slot(s).

Result: 1 rare slot(s) reserved; 3 rare capabilities in the shortlist; quota satisfied: **true**.

| # | Capability | rank | R | G | score | rare | reason |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | `elliptic-curve-group-operations` | 1 | 197 | 630 | 62054.999938 | false | score_rank |
| 2 | `montgomery-arithmetic` | 2 | 136 | 312 | 21215.999979 | false | score_rank |
| 3 | `bignum-multiplication-and-squaring` | 3 | 52 | 144 | 3743.999996 | false | score_rank |
| 4 | `fixed-modulus-reduction` | 4 | 59 | 104 | 3067.999997 | false | score_rank |
| 5 | `polynomial-and-lattice-arithmetic` | 5 | 44 | 88 | 1935.999998 | false | score_rank |
| 6 | `modular-inversion-and-exponentiation` | 6 | 56 | 60 | 1679.999998 | false | score_rank |
| 7 | `symmetric-cryptographic-permutations` | 7 | 23 | 36 | 414.000000 | false | score_rank |
| 8 | `prime-field-scalar-multiplication` | 8 | 20 | 26 | 260.000000 | false | score_rank |
| 9 | `certified-quotient-witness-synthesis` | 9 | 12 | 32 | 192.000000 | true | score_rank |
| 10 | `constant-time-conditional-arithmetic` | 10 | 12 | 32 | 192.000000 | true | score_rank |
| 11 | `bitfield-scan-and-selection` | 12 | 6 | 6 | 18.000000 | true | exploration_quota |
| 12 | `square-root-and-quadratic-residue` | 11 | 24 | 8 | 96.000000 | false | rank_fill |

### Full capability ranking (all 12 capabilities)

| rank | capability | R | ops | families | architectures | arch_n | G | P | C | V | eps | Score | rare |
|---:|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|
| 1 | `elliptic-curve-group-operations` | 197 | 7 | 45 | arm, x86 | 2 | 630 | 0.5 | 1.0 | 1.0 | 1e-09 | 62054.999938 | false |
| 2 | `montgomery-arithmetic` | 136 | 13 | 12 | arm, x86 | 2 | 312 | 0.5 | 1.0 | 1.0 | 1e-09 | 21215.999979 | false |
| 3 | `bignum-multiplication-and-squaring` | 52 | 6 | 12 | arm, x86 | 2 | 144 | 0.5 | 1.0 | 1.0 | 1e-09 | 3743.999996 | false |
| 4 | `fixed-modulus-reduction` | 59 | 2 | 26 | arm, x86 | 2 | 104 | 0.5 | 1.0 | 1.0 | 1e-09 | 3067.999997 | false |
| 5 | `polynomial-and-lattice-arithmetic` | 44 | 2 | 22 | arm, x86 | 2 | 88 | 0.5 | 1.0 | 1.0 | 1e-09 | 1935.999998 | false |
| 6 | `modular-inversion-and-exponentiation` | 56 | 5 | 6 | arm, x86 | 2 | 60 | 0.5 | 1.0 | 1.0 | 1e-09 | 1679.999998 | false |
| 7 | `symmetric-cryptographic-permutations` | 23 | 2 | 9 | arm, x86 | 2 | 36 | 0.5 | 1.0 | 1.0 | 1e-09 | 414.000000 | false |
| 8 | `prime-field-scalar-multiplication` | 20 | 1 | 13 | arm, x86 | 2 | 26 | 0.5 | 1.0 | 1.0 | 1e-09 | 260.000000 | false |
| 9 | `certified-quotient-witness-synthesis` | 12 | 4 | 4 | arm, x86 | 2 | 32 | 0.5 | 1.0 | 1.0 | 1e-09 | 192.000000 | true |
| 10 | `constant-time-conditional-arithmetic` | 12 | 4 | 4 | arm, x86 | 2 | 32 | 0.5 | 1.0 | 1.0 | 1e-09 | 192.000000 | true |
| 11 | `square-root-and-quadratic-residue` | 24 | 2 | 2 | arm, x86 | 2 | 8 | 0.5 | 1.0 | 1.0 | 1e-09 | 96.000000 | false |
| 12 | `bitfield-scan-and-selection` | 6 | 3 | 1 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 18.000000 | true |

Every capability row's `P`, `C`, `V` and `eps` carry the **uncalibrated_prior** label. `R`, `distinct_ops`, `family_spread`, `architecture_spread` and `G` are measured from `coverage.csv`. No capability is removed because of an empirical failure; `scheduler_inferred_impossibilities` is 0 for every capability.

## 3. Exploration quota

Rare clusters are those whose measured task count is at or below **2** (the lowest 25% of clusters by count; ties included: 20 clusters). The shortlist size is **20** and the reserved quota is **20% = 4 slot(s)**. The top 16 slots go to the highest score; rare clusters outside that base are then taken in score order, so frequency cannot starve them.

Result: 4 rare slots were reserved; 4 rare clusters are in the shortlist; quota satisfied: **true**.

### Selected shortlist

| # | Cluster | rank | R | G | Score | rare | reason |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | `mod` | 1 | 57 | 50 | 1424.999999 | false | score_rank |
| 2 | `edwards25519` | 2 | 54 | 30 | 809.999999 | false | score_rank |
| 3 | `montsqr` | 3 | 40 | 20 | 400.000000 | false | score_rank |
| 4 | `p521` | 4 | 48 | 16 | 384.000000 | false | score_rank |
| 5 | `p256` | 5 | 27 | 24 | 324.000000 | false | score_rank |
| 6 | `mldsa` | 6 | 22 | 28 | 308.000000 | false | score_rank |
| 7 | `montmul` | 7 | 36 | 16 | 288.000000 | false | score_rank |
| 8 | `mlkem` | 8 | 22 | 24 | 264.000000 | false | score_rank |
| 9 | `cmul` | 9 | 20 | 26 | 260.000000 | false | score_rank |
| 10 | `curve25519` | 10 | 20 | 24 | 240.000000 | false | score_rank |
| 11 | `p384` | 11 | 20 | 16 | 160.000000 | false | score_rank |
| 12 | `mul` | 12 | 19 | 16 | 152.000000 | false | score_rank |
| 13 | `sqr` | 13 | 19 | 16 | 152.000000 | false | score_rank |
| 14 | `inv` | 14 | 30 | 10 | 150.000000 | false | score_rank |
| 15 | `sm2` | 15 | 16 | 16 | 128.000000 | false | score_rank |
| 16 | `demont` | 16 | 14 | 16 | 112.000000 | false | score_rank |
| 17 | `amontifier` | 33 | 2 | 2 | 2.000000 | true | exploration_quota |
| 18 | `amontmul` | 34 | 2 | 2 | 2.000000 | true | exploration_quota |
| 19 | `amontredc` | 35 | 2 | 2 | 2.000000 | true | exploration_quota |
| 20 | `amontsqr` | 36 | 2 | 2 | 2.000000 | true | exploration_quota |

### Top 15 by score

| rank | Cluster | R | families | archs | G | P | C | V | Score | rare | failure verdict |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| 1 | `mod` | 57 | 25 | 2 | 50 | 0.5 | 1.0 | 1.0 | 1424.999999 | false | no_recorded_failure |
| 2 | `edwards25519` | 54 | 15 | 2 | 30 | 0.5 | 1.0 | 1.0 | 809.999999 | false | no_recorded_failure |
| 3 | `montsqr` | 40 | 10 | 2 | 20 | 0.5 | 1.0 | 1.0 | 400.000000 | false | no_recorded_failure |
| 4 | `p521` | 48 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 384.000000 | false | no_recorded_failure |
| 5 | `p256` | 27 | 12 | 2 | 24 | 0.5 | 1.0 | 1.0 | 324.000000 | false | no_recorded_failure |
| 6 | `mldsa` | 22 | 14 | 2 | 28 | 0.5 | 1.0 | 1.0 | 308.000000 | false | no_recorded_failure |
| 7 | `montmul` | 36 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 288.000000 | false | no_recorded_failure |
| 8 | `mlkem` | 22 | 12 | 2 | 24 | 0.5 | 1.0 | 1.0 | 264.000000 | false | no_recorded_failure |
| 9 | `cmul` | 20 | 13 | 2 | 26 | 0.5 | 1.0 | 1.0 | 260.000000 | false | no_recorded_failure |
| 10 | `curve25519` | 20 | 12 | 2 | 24 | 0.5 | 1.0 | 1.0 | 240.000000 | false | no_recorded_failure |
| 11 | `p384` | 20 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 160.000000 | false | no_recorded_failure |
| 12 | `mul` | 19 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 152.000000 | false | no_recorded_failure |
| 13 | `sqr` | 19 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 152.000000 | false | no_recorded_failure |
| 14 | `inv` | 30 | 5 | 2 | 10 | 0.5 | 1.0 | 1.0 | 150.000000 | false | no_recorded_failure |
| 15 | `sm2` | 16 | 8 | 2 | 16 | 0.5 | 1.0 | 1.0 | 128.000000 | false | no_recorded_failure |

## 4. Full ranking (all 52 op clusters)

| rank | Cluster | R | families | architectures | arch_n | G | P | C | V | eps | Score | rare | labels |
|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|---|
| 1 | `mod` | 57 | 25 | arm, x86 | 2 | 50 | 0.5 | 1.0 | 1.0 | 1e-09 | 1424.999999 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 2 | `edwards25519` | 54 | 15 | arm, x86 | 2 | 30 | 0.5 | 1.0 | 1.0 | 1e-09 | 809.999999 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 3 | `montsqr` | 40 | 10 | arm, x86 | 2 | 20 | 0.5 | 1.0 | 1.0 | 1e-09 | 400.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 4 | `p521` | 48 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 384.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 5 | `p256` | 27 | 12 | arm, x86 | 2 | 24 | 0.5 | 1.0 | 1.0 | 1e-09 | 324.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 6 | `mldsa` | 22 | 14 | arm, x86 | 2 | 28 | 0.5 | 1.0 | 1.0 | 1e-09 | 308.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 7 | `montmul` | 36 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 288.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 8 | `mlkem` | 22 | 12 | arm, x86 | 2 | 24 | 0.5 | 1.0 | 1.0 | 1e-09 | 264.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 9 | `cmul` | 20 | 13 | arm, x86 | 2 | 26 | 0.5 | 1.0 | 1.0 | 1e-09 | 260.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 10 | `curve25519` | 20 | 12 | arm, x86 | 2 | 24 | 0.5 | 1.0 | 1.0 | 1e-09 | 240.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 11 | `p384` | 20 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 160.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 12 | `mul` | 19 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 152.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 13 | `sqr` | 19 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 152.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 14 | `inv` | 30 | 5 | arm, x86 | 2 | 10 | 0.5 | 1.0 | 1.0 | 1e-09 | 150.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 15 | `sm2` | 16 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 128.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 16 | `demont` | 14 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 112.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 17 | `tomont` | 13 | 8 | arm, x86 | 2 | 16 | 0.5 | 1.0 | 1.0 | 1e-09 | 104.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 18 | `deamont` | 12 | 7 | arm, x86 | 2 | 14 | 0.5 | 1.0 | 1.0 | 1e-09 | 84.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 19 | `secp256k1` | 12 | 6 | arm, x86 | 2 | 12 | 0.5 | 1.0 | 1.0 | 1e-09 | 72.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 20 | `sha3` | 10 | 7 | arm, x86 | 2 | 14 | 0.5 | 1.0 | 1.0 | 1e-09 | 70.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 21 | `montinv` | 18 | 3 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 54.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 22 | `invsqrt` | 12 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 24.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 23 | `sqrt` | 12 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 24.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 24 | `emontredc` | 7 | 3 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 21.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 25 | `optneg` | 6 | 3 | arm, x86 | 2 | 6 | 0.5 | 1.0 | 1.0 | 1e-09 | 18.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 26 | `aes` | 13 | 2 | arm | 1 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 13.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 27 | `kmul` | 6 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 12.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 28 | `cdiv` | 4 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 8.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 29 | `madd` | 4 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 8.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 30 | `word` | 4 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 8.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 31 | `ksqr` | 3 | 2 | arm, x86 | 2 | 4 | 0.5 | 1.0 | 1.0 | 1e-09 | 6.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 32 | `modinv` | 4 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 4.000000 | false | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 33 | `amontifier` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 34 | `amontmul` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 35 | `amontredc` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 36 | `amontsqr` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 37 | `bitfield` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 38 | `cmadd` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 39 | `cmnegadd` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 40 | `cmod` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 41 | `coprime` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 42 | `divmod10` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 43 | `modexp` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 44 | `modifier` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 45 | `montifier` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 46 | `montredc` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 47 | `mux16` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 48 | `negmodinv` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 49 | `normalize` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 50 | `optsubadd` | 2 | 1 | arm, x86 | 2 | 2 | 0.5 | 1.0 | 1.0 | 1e-09 | 2.000000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 51 | `copy` | 1 | 1 | x86 | 1 | 1 | 0.5 | 1.0 | 1.0 | 1e-09 | 0.500000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |
| 52 | `muladd10` | 1 | 1 | arm | 1 | 1 | 0.5 | 1.0 | 1.0 | 1e-09 | 0.500000 | true | P/C/V/eps **uncalibrated_prior**; G/R measured |

The exact family lists and per-family task counts for every op cluster, plus the complete 248-entry `(op, family)` view, are in `research/assessments/xcii472-schedule.json` under `family_subclusters`; both views sum to 642 tasks.

Every row's `P`, `C`, `V` and `eps` carry the **uncalibrated_prior** label; `R` and `G` are measured from `coverage.csv`.

## 5. Failure awareness

Failure-store counts: 10 event(s), 11 diagnoses, 7 link(s) (5 established), 3 negative-knowledge entr(ies). Certified impossibilities: **0**. Impossibilities inferred by the scheduler: **0**.

Empirical negative knowledge with `may_exclude_in_its_domain=false` is preserved as empirical only; it never excludes a cluster and is never phrased as impossibility. Events are matched by the task id before the first `/` in the attempt, so an event about an accepted sibling task is still reported under its op; the event's task status is shown beside it and is never hidden.

| Cluster | R | events | negative | established resolved_by | verdict |
|---|---:|---:|---:|---:|---|
| `madd` | 4 | 7 | 1 | 0 | empirical_negative_knowledge_only |
| `cmadd` | 2 | 3 | 2 | 2 | established_resolution_available |

### `madd`

Recorded failures are empirical negative knowledge only. may_exclude_in_its_domain is false: this is not an impossibility.
- event `05e23172d22c97c7` (assurance_refusal, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/strict-admission`
- event `317fe20b63c46783` (implementation_defect, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-11G`
- event `5020694644ce42d2` (mathematical_residual, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/schedule_reordering_000/outer-composition`
- event `90ad1a7542b59456` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close`
- event `b893cbf384ffe15e` (resource_exhaustion, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-after-order-fix`
- event `c39def44e61a0dd2` (implementation_defect, task status `official_accepted`, logical status `not-refuted`) via `x86.bignum_madd.BIGNUM_MADD_CORRECT/schedule_reordering_000/kernel`
- event `fec8911586718224` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close-refined`
- negative knowledge `9e95b3d62d764244`: register-token order is not significance order for a renamed accumulator window (authority `empirical_strategy_failure`, may_exclude=False)

### `cmadd`

An established resolved_by edge connects recorded events in this cluster. That is a recorded mechanism, not a coverage change.
- event `0de24003b469fc87` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii456`
- event `2f147c56a505cd0c` (semantic_gap, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/lift-before-xcii456`
- event `742c3fc71843f985` (mathematical_residual, task status `unsupported`, logical status `not-refuted`) via `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii457`
- negative knowledge `262769c80deebfff`: a memory destination without a typed stored-limb address cannot be lifted into the carry recurrence (authority `empirical_strategy_failure`, may_exclude=False)
- negative knowledge `92152724023468a4`: requiring a nested phase pair leaves disjoint sequential phases unassembled in the madd answer path (authority `empirical_strategy_failure`, may_exclude=False)
- established `resolved_by` mechanism recorded: `2f147c56a505cd0c` -> `0de24003b469fc87`, `0de24003b469fc87` -> `742c3fc71843f985`

## 6. Inputs and provenance

| Input | sha256 | bytes |
|---|---|---:|
| `capability_map` | `38cee91ef80d8e7aee2ee605decc939df33187725adbd11f02eba163ebb140fb` | 10427 |
| `coverage` | `91a805275a532235b97120e397c9f6da28df0f2301dc871bba95dac7c144be10` | 108426 |
| `coverage_by_family` | `242ae2696c54cc1dc4e54dcc6e21f6a915335bb9780936a427d2afdb9276ea7b` | 2612 |
| `coverage_by_op` | `97b73b5c10d38d81830a245abefbf1d25174a4843f4078cebbe5dcf0ba6080f4` | 1419 |
| `coverage_summary` | `bd8501756760e675c47cf4b6a07c6a750eb08856d9d96633ec90f2066d280201` | 2863 |
| `failure_index` | `e0e47d5144efcbc6be01c7c58f3cdf0c736652c21657cb45e1ee0a5e1e4e6907` | 15481 |
| `failure_store` (records) | `f347f77322437754b956e5f5d103ad2988eb242a0ad18c2935328b757d569850` | 31 records |
| `priors` | `1ae4fe4f73baf044ec5e6f0e3da3bcd11c16cc0aae9c604f705e436575ad7561` | 2151 |

The failure index is additionally checked against every content-addressed record (file name must equal SHA-256 of its bytes). The `xcii464` 50-variant manifest is not read: it is a generality experiment, not coverage.

## 7. Boundary

Advisory scheduling output only. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.
