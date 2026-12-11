# XCII.508 — sealed refusals in the declared capability dependency graph

- **Generated file.** `research/assessments/xcii472-sealed-refusal-graph.json` and this document are emitted by the scheduler; neither is hand-edited.
- **Label.** `declared_refusal_capability_map`. The refusal-to-capability map is **declared, not measured**: it is a reviewable hypothesis, not evidence that a capability closes a refusal.
- **Status.** Diagnostics only. It changes no coverage, admits no proof and infers zero impossibilities. The pilot remains **0/12 (unchanged)**.

## Reproduce

```
python3 dev/research_scheduler/schedule.py --refusal-graph --refusal-only
```

Content hash of `research/assessments/xcii472-sealed-refusal-graph.json`:

```
sha256(research/assessments/xcii472-sealed-refusal-graph.json) = a6b877762aee7f7c592f7cf3fd0e7675d8bdf086216f356d3bf4eba6bf9bac3c
```

## 1. Declared refusal-to-capability rules

Each rule matches on the refusal's reported `stage` and a fixed set of substrings of its verbatim reason. A registry rule resolves the refused task's operation through `capabilities.json`; an operation not declared there is left `unmapped`, never guessed.

| rule | stage | reason contains | mapping | rationale |
|---|---|---|---|---|
| `close-div-exact` | `close` | `div_exact` | `certified-quotient-witness-synthesis` | The close refusal parses the routine as variable-length div_exact and its `needs ...` clause asks for long division of a k-limb value by a variable divisor. That is a quotient/remainder witness, the capability the declared map calls certified-quotient-witness-synthesis. Declared, not measured. |
| `close-word-mod` | `close` | `word_mod` | `certified-quotient-witness-synthesis` | The close refusal parses the routine as word_mod and its `needs ...` clause asks for a single-word modular remainder returned from a k-limb dividend. That is a division/remainder witness, mapped to certified-quotient-witness-synthesis per the refusal's reason rather than to a fixed-modulus reduction. Declared, not measured. |
| `close-linear-minus` | `close` | `linear_minus` | `constant-time-conditional-arithmetic` | The close refusal parses the routine as linear_minus and its `needs ...` clause asks for a signed linear residual `d - c*a` reduced mod 2^(64p) with a high-word carry return. That is the conditional/constant-time linear residual capability, declared as constant-time-conditional-arithmetic. Declared, not measured. |
| `close-pow-mod` | `close` | `pow_mod` | `modular-inversion-and-exponentiation` | The close refusal parses the routine as pow_mod and its `needs ...` clause asks for a variable-base, variable-exponent power modulo an odd modulus. That is the exponentiation capability, declared as modular-inversion-and-exponentiation. Declared, not measured. |
| `structure-kmul` | `structure` | `kmul` | `bignum-multiplication-and-squaring` | The structure refusal cannot derive an operation family from a bignum_kmul_16_32 object. The named routine is a Karatsuba-family product, which the declared map calls bignum-multiplication-and-squaring. Declared, not measured. |
| `structure-montredc` | `structure` | `montredc` | `montgomery-arithmetic` | The structure refusal names bignum_montredc, whose epilogue recognition failed. The named routine is a Montgomery reduction, which the declared map calls montgomery-arithmetic. Declared, not measured. |
| `registry-operation` | `registry` | `not a bignum` | operation -> `capabilities.json` | A registry refusal means the operation is absent from the emitter's registry/route table. Its capability is taken from the operation of the refused task as declared in capabilities.json; if the operation is not declared there, the refusal is left `unmapped` with a reason rather than guessed. Declared, not measured. |

## 2. The 12 sealed refusals, mapped exactly once

| task | stage | capability | mapping basis | reason (verbatim) |
|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | `registry` | `montgomery-arithmetic` | registry rule 'registry-operation' resolved operation 'amontredc', declared as 'montgomery-arithmetic' in capabilities.json | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT" |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | `registry` | `certified-quotient-witness-synthesis` | registry rule 'registry-operation' resolved operation 'cdiv', declared as 'certified-quotient-witness-synthesis' in capabilities.json | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT" |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | `registry` | `certified-quotient-witness-synthesis` | registry rule 'registry-operation' resolved operation 'divmod10', declared as 'certified-quotient-witness-synthesis' in capabilities.json | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT" |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | `registry` | `bignum-multiplication-and-squaring` | registry rule 'registry-operation' resolved operation 'ksqr', declared as 'bignum-multiplication-and-squaring' in capabilities.json | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT" |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | `registry` | `montgomery-arithmetic` | registry rule 'registry-operation' resolved operation 'montifier', declared as 'montgomery-arithmetic' in capabilities.json | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT" |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | `registry` | `bignum-multiplication-and-squaring` | registry rule 'registry-operation' resolved operation 'muladd10', declared as 'bignum-multiplication-and-squaring' in capabilities.json | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT" |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | `close` | `certified-quotient-witness-synthesis` | stage+reason rule 'close-div-exact' declares 'certified-quotient-witness-synthesis' for stage 'close' | REFUSED at close: "x86.bignum_cdiv.BIGNUM_CDIV_CORRECT" parses as variable-length div_exact (phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e); no structural close is registered [exit0@0x24e phase=1 source_loads=1 pad=false] - needs long division of a k-limb value by a variable divisor, truncated to low digits |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | `close` | `constant-time-conditional-arithmetic` | stage+reason rule 'close-linear-minus' declares 'constant-time-conditional-arithmetic' for stage 'close' | REFUSED at close: "x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT" parses as variable-length linear_minus (phases=2 direction=down counter=RCX head=0x37 test=0x5b ret=0x8e); no structural close is registered [exit0@0x8e phase=1 source_loads=0 pad=false] - needs a signed linear residual `d - c*a` reduced mod 2^(64p) with a high-word carry return |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | `close` | `certified-quotient-witness-synthesis` | stage+reason rule 'close-word-mod' declares 'certified-quotient-witness-synthesis' for stage 'close' | REFUSED at close: "x86.bignum_cmod.BIGNUM_CMOD_CORRECT" parses as variable-length word_mod (phases=1 direction=down counter=RDI head=0xec test=0x10d ret=0x16d); no structural close is registered [exit0@0x16d phase=0 source_loads=1 pad=false] - needs a single-word modular remainder return from a k-limb dividend |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | `structure` | `bignum-multiplication-and-squaring` | stage+reason rule 'structure-kmul' declares 'bignum-multiplication-and-squaring' for stage 'structure' | cannot derive an x86 family from object /mnt/1tb_kingston/Tekmerion/research/sealed/../../.bench/s2n-bignum/x86/fastmul/bignum_kmul_16_32.o (op="") |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | `close` | `modular-inversion-and-exponentiation` | stage+reason rule 'close-pow-mod' declares 'modular-inversion-and-exponentiation' for stage 'close' | REFUSED at close: "x86.bignum_modexp.BIGNUM_MODEXP_CORRECT" parses as variable-length pow_mod (phases=27 direction=up counter=R13 head=0x507 test=0x59a ret=0x710); no structural close is registered [exit0@0x151 phase=- source_loads=0 pad=false; exit1@0x478 phase=15 source_loads=2 pad=false; exit2@0x5d6 phase=20 source_loads=1 pad=false; exit3@0x6ec phase=25 source_loads=1 pad=false; exit4@0x710 phase=26 source_loads=2 pad=false] - needs a variable-base, variable-exponent power modulo an odd modulus |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | `structure` | `montgomery-arithmetic` | stage+reason rule 'structure-montredc' declares 'montgomery-arithmetic' for stage 'structure' | REFUSED by structure: "x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT" returns at offset 0x17c but the postcondition names pc + 0x16e (stated exit 0x16e is not the epilogue entry: 0x16e is "add", not a pop) |

## 3. Per-capability gaps (declared, not measured)

*Declared unsupported tasks unlocked* is the scheduler's primary `R` for the capability (its own declared blocked tasks). *Shared leverage* is the count from the declared prerequisite hypergraph and overlaps between capabilities, so leverage sets do not sum to a total.

| capability | sealed refusals | declared unsupported tasks unlocked | shared leverage tasks | declared prerequisites |
|---|---:|---:|---:|---|
| `bignum-multiplication-and-squaring` | 3 | 52 | 96 | — |
| `certified-quotient-witness-synthesis` | 4 | 12 | 504 | — |
| `constant-time-conditional-arithmetic` | 1 | 12 | 12 | — |
| `modular-inversion-and-exponentiation` | 1 | 56 | 80 | `certified-quotient-witness-synthesis`, `fixed-modulus-reduction` |
| `montgomery-arithmetic` | 3 | 136 | 136 | `certified-quotient-witness-synthesis`, `fixed-modulus-reduction` |

## 4. Unmapped refusals

None. Every sealed refusal resolves to a declared capability; no refusal is guessed and none is left unresolved.

## 5. Counts and reconciliation

| Quantity | Value |
|---|---:|
| Sealed refusals | 12 |
| Mapped refusals | 12 |
| Unmapped refusals | 0 |
| Distinct refusal tasks | 12 |
| Accounted exactly once | yes |
| Capabilities touched | 5 |
| Declared unlocked task total (disjoint subset) | 268 |
| Scheduler unsupported total | 642 |
| Capability-mapped tasks | 641 |
| Capability-unmapped tasks | 1 |
| Mapped + unmapped | 642 |
| Reconciles to scheduler unsupported | yes |

The reconciliation is the scheduler's own declared mapping: 641 capability-mapped tasks plus 1 unmapped task(s) equal the 642 unsupported benchmark tasks. The 268 unlocked tasks above are the subset covered by the capabilities the sealed refusals touch; they are not claims that those tasks would be proved.

## 6. Lifecycle boundary (T11.90.9)

dev/assurance_lifecycle is a development model of the lifecycle, not a second admission authority. Production admission remains tools/evidence_dimensions.py and the checker verdict. It must not be connected as a competing source of assurance truth.

| boundary | state |
|---|---|
| `dev/assurance_lifecycle` role | development model |
| second admission authority | no (`not_a_second_admission_authority=true`) |
| production admission | tools/evidence_dimensions.py and the checker verdict |
| competing source of assurance truth | forbidden (`must_not_be_connected_as_a_competing_source=true`) |

## 7. Honest label

The refusal-to-capability map and every per-capability count here are **declared, not measured**. No experiment establishes that implementing a capability closes a refusal, and no proof is claimed. This is diagnostics only; the sealed pilot remains 0/12. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is changed. No network, cargo or HOL run is involved.
