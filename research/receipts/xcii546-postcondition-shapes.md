# XCII.546 — typed postcondition shapes: registry recognition → named missing constructor (T11.93.6 / T11.93.7)

Date: 2026-12-12
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (not switched, not committed, not pushed)
HEAD at the run: `916f340bdd0b322cd260c2998610251509614f29`
Fresh local freeze tag: `freeze-sealed-population2-xcii546` → `916f340…` (not pushed)

**Result in one line:** all **35/35** population-2 targets now parse into a **typed
postcondition shape** and refuse at the **close** stage with the **exact missing
constructor** named; the `unknown` stage is empty. No tactic is constructed, no
placeholder is written, `proved` stays **0**, `refused` **35**, `crashed` **0**.
The ARM `demont` refusal is no longer `unknown operation`.

This is a diagnostic/typing result. It claims no proof and runs no kernel.

## 1. What the parser now types

`src/tools/emit.rs` gained `Conclusion::Constructive(ConstructiveShape)`. Each
shape carries its operands and the constructor it needs; `parse_conclusion`
tries `detect_constructive_shape(q)` first, and both `build_arm_with_spec` and
`build_x86_with_spec` refuse before any route (including the variable-length
short path) can build a tactic:

```
REFUSED at close: "<task>" parses as <shape> (operands: <operands>);
no constructor is registered - needs <missing constructor>
```

| shape (typed) | targets | missing constructor |
| --- | --- | --- |
| `modular_conditional_inverse` | `inv` ×3 ARM, `inv` ×2 x86 | modular inverse witness (`z * n == 1 (mod M)`, with the `M \| n` zero case) |
| `montgomery_conditional_inverse` | `montinv` ARM, `montinv` ×2 x86 | Montgomery inverse recurrence (`R * z == n^-1 (mod M)`) |
| `montgomery_reduction` | `demont` ×4 ARM, `demont` ×4 x86 | Montgomery reduction recurrence (`z == R^-1 * n (mod M)`) |
| `negated_modular_inverse` | `bignum_negmodinv` x86 | negated modular inverse congruence (`n * z + 1 == 0 (mod 2^(64k))`) |
| `almost_montgomery_square` | `amontsqr` ARM | almost-Montgomery square congruence |
| `modular_square_root` | `sqrt` ARM, `sqrt_p25519_alt` x86 | modular square-root witness with Jacobi parity |
| `edwards_decode` | `edwards25519_decode` ARM, `_alt` x86 | Edwards decode range/limb relation |
| `edwards_encode` | `edwards25519_encode` ARM | Edwards encode byte-list relation |
| `edwards_point` | `epadd`/`epdouble`/`pdouble`/`pepadd` ARM `_alt` and x86 | Edwards group-law/projective representation relation |
| `edwards_scalarmul` | `scalarmulbase`/`scalarmuldouble` ARM `_alt` and x86 | Edwards scalar-multiplication group-power relation |

The four x86 `demont` targets (including the variable-length
`2 EXP (64 * val k)` factor) and all four ARM `demont` targets are typed
`montgomery_reduction`; the non-`_alt` x86 object no longer reaches the generic
`variable-length modifier` route because the constructive check runs before
`parse_short_spec`.

### 1a. The non-overlapping premise is read, not spelled

`parse_nonoverlapping_result_first_at` and `parse_nonoverlapping_list_at` now
accept a **bare byte extent** as well as `L * D`, and `parse_nonoverlapping`
picks the span whose pointer is the **post-state result anchor**
(`preferred_result_pointer`: the last `bignum_{,pair_,triple_,quadruple_}from_memory(ptr,…)`
or `bytelist(ptr,…)`, which comes after the input reads). This is what admits
the real Edwards premises

```
ALL (nonoverlapping (stackpointer,B)) [(word pc,C); (p3,128); …]
nonoverlapping (p3,128) (word pc,C)
ALL (nonoverlapping (res,64)) [(word pc,C); …]
```

without treating the stack span as the result and without a hard-coded spelling.
The unit test `nonoverlap_is_extracted_from_the_real_premise` reads the real
`x86.edwards25519_epadd` query text and asserts `result_ptr == "p3"`,
`limb_factor == 8`, `digits == 16`.

### 1b. ARM `demont` placeholder bug

Before: the demont postcondition parsed as `NatModInverse`, fell through to
`post_text_entry("demont", …)`, wrote `demont: unknown operation`, and only then
failed closed with the placeholder message. Now `detect_constructive_shape` runs
before every route and returns `montgomery_reduction`; the emitted tactic is
never constructed. The census file contains **0** occurrences of
`unknown operation` (verified by `grep -c`).

## 2. Emission

No candidate was emitted (`answer_bytes = 0` for all 35; every answer SHA is
empty). No placeholder, `sorry`, or partial tactic was written. Because nothing
was emitted, no HOL Light run was made — the 3G/600 s kernel slot was not used.

## 3. Sealed rerun (verbatim)

A fresh local freeze was required because the XCII.534 tag (`88f4d74`) predates
tracked `tools/` changes on `staging`; the legacy `tools/` scope would refuse the
current tree. A **new** manifest (`guard-manifest-xcii546.json`, a new file; the
XCII.527/534 manifests are untouched) records the same 35 ids and pins
`916f340…`.

```
$ git --no-pager tag freeze-sealed-population2-xcii546 916f340bdd0b322cd260c2998610251509614f29
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-xcii546^{commit}'
916f340bdd0b322cd260c2998610251509614f29
$ git --no-pager diff --name-only 916f340bdd0b322cd260c2998610251509614f29 -- tools
(empty)
```

Bench (35 targets):

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=research/sealed/population2/guard-manifest-xcii546.json \
      TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-xcii546 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' \
    --out research/axis-a/sealed-results-population2-xcii546.csv \
    --workdir /tmp/xcii546-bench --cap 8G --timeout 900
SEALED_SUMMARY synthetic=false tasks=35
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=35
SEALED_CSV research/axis-a/sealed-results-population2-xcii546.csv
cap.sh: group=943183 rc=0 sampled_group_peak_rss_kb=203264 max_process_vmhwm_kb=25556
```

Census:

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=research/sealed/population2/guard-manifest-xcii546.json \
      TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-xcii546 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --compiler research/sealed/population2/census_compiler.sh \
    --out-json research/sealed/population2/sealed-refusals-xcii546.json \
    --out-md research/sealed/population2/sealed-refusals-xcii546.md --cap 8G
CENSUS_STAGE stage=emit count=0
CENSUS_STAGE stage=close count=35
CENSUS_STAGE stage=structure count=0
CENSUS_STAGE stage=parse count=0
CENSUS_STAGE stage=registry count=0
CENSUS_STAGE stage=unknown count=0
CENSUS_WROTE json=research/sealed/population2/sealed-refusals-xcii546.json md=research/sealed/population2/sealed-refusals-xcii546.md tasks=35
cap.sh: group=945934 rc=0 sampled_group_peak_rss_kb=48216 max_process_vmhwm_kb=24304
```

Stage distribution, before → after:

| stage | XCII.534 | XCII.546 |
| --- | ---: | ---: |
| emit | 0 | 0 |
| close | 1 | **35** |
| structure | 21 | 0 |
| parse | 0 | 0 |
| registry | 0 | 0 |
| unknown | 13 | **0** |
| total | 35 | 35 |

### Census reasons (one per target, verbatim prefix)

```
arm.bignum_amontsqr           close  REFUSED at close: … parses as almost_montgomery_square (operands: a modulo n); … needs almost-Montgomery square congruence
arm.bignum_demont_p256        close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo p_256 (factor 2 EXP 256)); … needs Montgomery reduction recurrence (…)
arm.bignum_demont_p256k1      close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo p_256k1 (factor 2 EXP 256)); … needs Montgomery reduction recurrence (…)
arm.bignum_demont_p521        close  REFUSED at close: … parses as montgomery_reduction (operands: n modulo p_521 (factor 2 EXP 576)); … needs Montgomery reduction recurrence (…)
arm.bignum_demont_sm2         close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo p_sm2 (factor 2 EXP 256)); … needs Montgomery reduction recurrence (…)
arm.bignum_inv_p25519         close  REFUSED at close: … parses as modular_conditional_inverse (operands: n modulo p_25519); … needs modular inverse witness (…)
arm.bignum_inv_p384           close  REFUSED at close: … parses as modular_conditional_inverse (operands: n modulo p_384); … needs modular inverse witness (…)
arm.bignum_inv_sm2            close  REFUSED at close: … parses as modular_conditional_inverse (operands: n modulo p_sm2); … needs modular inverse witness (…)
arm.bignum_montinv_p384       close  REFUSED at close: … parses as montgomery_conditional_inverse (operands: n modulo p_384 (factor 2 EXP 768)); … needs Montgomery inverse recurrence (…)
arm.bignum_sqrt_p25519        close  REFUSED at close: … parses as modular_square_root (operands: n modulo p_25519 -> z (4 limbs)); … needs modular square-root witness with Jacobi parity
arm.edwards25519_decode       close  REFUSED at close: … parses as edwards_decode (operands: n -> z (4 limbs)); … needs Edwards decode range/limb relation
arm.edwards25519_encode       close  REFUSED at close: … parses as edwards_encode (operands: z (32 bytes)); … needs Edwards encode byte-list relation
arm.edwards25519_epadd_alt    close  REFUSED at close: … parses as edwards_point (operands: edwards25519_exprojective add p3 (4 limbs)); … needs Edwards group-law/projective representation relation
arm.edwards25519_epdouble_alt close  REFUSED at close: … parses as edwards_point (operands: edwards25519_exprojective double p3 (4 limbs)); … needs Edwards group-law/projective representation relation
arm.edwards25519_pdouble_alt  close  REFUSED at close: … parses as edwards_point (operands: edwards25519_projective double p3 (4 limbs)); … needs Edwards group-law/projective representation relation
arm.edwards25519_pepadd_alt   close  REFUSED at close: … parses as edwards_point (operands: edwards25519_exprojective add p3 (4 limbs)); … needs Edwards group-law/projective representation relation
arm.edwards25519_scalarmulbase_alt   close  REFUSED at close: … parses as edwards_scalarmul (operands: group_pow res (4 limbs)); … needs Edwards scalar-multiplication group-power relation
arm.edwards25519_scalarmuldouble_alt close  REFUSED at close: … parses as edwards_scalarmul (operands: group_mul res (4 limbs)); … needs Edwards scalar-multiplication group-power relation
x86.bignum_demont             close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo n (factor 2 EXP (64 * val k))); … needs Montgomery reduction recurrence (…)
x86.bignum_demont_p256_alt    close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo p_256 (factor 2 EXP 256)); … needs Montgomery reduction recurrence (…)
x86.bignum_demont_p384        close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo p_384 (factor 2 EXP 384)); … needs Montgomery reduction recurrence (…)
x86.bignum_demont_p384_alt    close  REFUSED at close: … parses as montgomery_reduction (operands: a modulo p_384 (factor 2 EXP 384)); … needs Montgomery reduction recurrence (…)
x86.bignum_inv_p256           close  REFUSED at close: … parses as modular_conditional_inverse (operands: n modulo p_256); … needs modular inverse witness (…)
x86.bignum_inv_p521           close  REFUSED at close: … parses as modular_conditional_inverse (operands: n modulo p_521); … needs modular inverse witness (…)
x86.bignum_montinv_p256       close  REFUSED at close: … parses as montgomery_conditional_inverse (operands: n modulo p_256 (factor 2 EXP 512)); … needs Montgomery inverse recurrence (…)
x86.bignum_montinv_sm2        close  REFUSED at close: … parses as montgomery_conditional_inverse (operands: n modulo p_sm2 (factor 2 EXP 512)); … needs Montgomery inverse recurrence (…)
x86.bignum_negmodinv          close  REFUSED at close: … parses as negated_modular_inverse (operands: m -> z (val k limbs)); … needs negated modular inverse congruence (…)
x86.bignum_sqrt_p25519_alt    close  REFUSED at close: … parses as modular_square_root (operands: n modulo p_25519 -> z (4 limbs)); … needs modular square-root witness with Jacobi parity
x86.edwards25519_decode_alt   close  REFUSED at close: … parses as edwards_decode (operands: n -> z (4 limbs)); … needs Edwards decode range/limb relation
x86.edwards25519_epadd        close  REFUSED at close: … parses as edwards_point (operands: edwards25519_exprojective add p3 (4 limbs)); … needs Edwards group-law/projective representation relation
x86.edwards25519_epdouble     close  REFUSED at close: … parses as edwards_point (operands: edwards25519_exprojective double p3 (4 limbs)); … needs Edwards group-law/projective representation relation
x86.edwards25519_pdouble      close  REFUSED at close: … parses as edwards_point (operands: edwards25519_projective double p3 (4 limbs)); … needs Edwards group-law/projective representation relation
x86.edwards25519_pepadd       close  REFUSED at close: … parses as edwards_point (operands: edwards25519_exprojective add p3 (4 limbs)); … needs Edwards group-law/projective representation relation
x86.edwards25519_scalarmulbase   close  REFUSED at close: … parses as edwards_scalarmul (operands: group_pow res (4 limbs)); … needs Edwards scalar-multiplication group-power relation
x86.edwards25519_scalarmuldouble close  REFUSED at close: … parses as edwards_scalarmul (operands: group_mul res (4 limbs)); … needs Edwards scalar-multiplication group-power relation
```

## 4. Tests (verbatim)

New module `constructive_shape_tests` (14 tests). It includes a positive test per
new shape, a malformed-equality negative control, the real-query non-overlap
extraction, and the ARM `demont` no-placeholder assertion.

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib constructive_shape_tests
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 947 filtered out

$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib
test result: ok. 961 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh --timeout 1200 8G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.33s
```

## 5. Non-regression (verbatim)

Standard madd answer (regenerated with the release emitter):

```
$ target/release/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT \
    --op madd --mode answer --out /tmp/std.answer
$ sha256sum /tmp/std.answer .bench/xcii521/standard/madd.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/std.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii521/standard/madd.answer
IDENTICAL
```

100-variant sweep against `.bench/xcii521/sweep.json`:

```
$ tools/cap.sh --timeout 1200 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/release/emit_x86 /tmp/sweep-after.json
cap.sh: group=949705 rc=0 sampled_group_peak_rss_kb=31048 max_process_vmhwm_kb=22184
ALL 100 BYTE-IDENTICAL
counts: {'schedule_reordering': 50, 'instruction_substitution': 50}
```

## 6. Files

Changed:
- `src/tools/emit.rs` — `Conclusion::Constructive` / `ConstructiveShape`,
  `detect_constructive_shape` and its parsers, the close-stage refusal in both
  builders, the ARM final-route guard, bare-byte non-overlap spans, and the
  post-state-result span preference; `constructive_shape_tests`.

New (not committed):
- `research/sealed/population2/guard-manifest-xcii546.json`
- `research/sealed/population2/sealed-refusals-xcii546.json`
- `research/sealed/population2/sealed-refusals-xcii546.md`
- `research/axis-a/sealed-results-population2-xcii546.csv`
- `research/receipts/xcii546-postcondition-shapes.md` (this file)

Tag (local, unpushed): `freeze-sealed-population2-xcii546`.

### Artefact digests

```
8af77ea66a9e2b29880d0d748e6df292f93c298c5d06b17e9dc96f7c89445264  research/axis-a/sealed-results-population2-xcii546.csv
f405bad34abf2d7575bc12f13a6a3a08f8f3eeddc4b711e9c35d8f53a879db51  research/sealed/population2/guard-manifest-xcii546.json
ea042260583d1e02a38fb23777f2f8b90a3ed6ad13ba4ff96be51d31aa5b6787  research/sealed/population2/sealed-refusals-xcii546.json
b8bd4088bc55d8f2b41c286c70ae51ac7a5a7a9e14568f0e780e8c6c1eaea8c7  research/sealed/population2/sealed-refusals-xcii546.md
```

## 7. Boundary

- A typed shape is **not** a constructor. All 35 targets still refuse; the change
  moves them from `unknown`/`structure` to a named `close` gap. No answer was
  emitted (`answer_bytes = 0`), so no theorem is claimed and no kernel ran.
- The legacy sealed scope binds `tools/`, the 35 declared ids, the extracted
  queries and the decoded objects; it does **not** cryptographically bind
  `src/tools/emit.rs` (`research/receipts/ix59-freeze-closure.md`). This is
  reported, not papered over.
- Result scoped to population 2, `harness-manifest.json` (unchanged SHA), the two
  release emitters as built, and one run per target.
