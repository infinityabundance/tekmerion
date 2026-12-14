# XCII.589 — the private montmul corpus, its linear certificate, and the kernel boundary

Branch `staging`, starting HEAD `87466c9`, tree clean. **No commit, push, branch
switch or tag was made. No subagent was spawned. No human proof and no
`setup.ml` was read.** No benchmark target was emitted or judged (the core
attempt is gated on the corpus settling, and it did not).

Writes:

* `tools/dev_corpus_mont.py` (montmul family),
* `research/dev-corpus/mont/**` (six new `.S`, `.o`, query, manifest section; the
  existing demont artefacts regenerate byte-identically),
* `src/tools/arith_derive/linear_certificate.rs` (one certificate test),
* `research/receipts/xcii589-montmul-core.md` (this receipt),
* `.bench/xcii589/**` (git-ignored scratch),
* `research/axis-a/current-emission.csv` — **only** the mandated census refresh
  (§6); no `emitted_sha256`, `matches`, `audit_sha256` or `emission_path` cell
  moved, and no coverage/claim column was edited.

Nothing under `research/sealed/**`, `coverage.csv`, `TODO.md`, `README.md`,
`.bench/s2n-bignum/**`, `.bench/ml_files/**` or the other `research/axis-a/**`
files was written. No human proof was opened.

## 0. Resource record

`free -g` before the first run: `total 125 used 28 free 84 available 96`
(≥ 3× every cap). Disk: 42 GB free on the project volume (97 % used).

Every kernel run was one HOL process, `-j1`, under
`tools/cap.sh --timeout 900 3G`. **8 HOL processes** were used (budget 15); the
largest `sampled_group_peak_rss_kb` was **299 988 KB** (≈ 300 MB), far under the
3 G cap. No cap fired and no 6 G run was needed. Two further attempts failed at
OCaml **compile** time (a missing `dest_mul`, then a term-vs-theorem comparison)
and never started the kernel.

The montmul objects are 257–1060 instructions; the n = 4 object is the one
kernel-stepped (256 executed instructions).

## 1. The corpus scheme

For each width `n = 4..9` on `p_n = 2^(64n) − C_n`, `C_n = 0x100000000 + (2n+1)`
(odd), `m = C_n^(−1) (mod 2^64)`, `R = 2^(64n)`:

1. **Full 2n-limb product** `T = a*b`, schoolbook by rows: for each
   `i`, `T[i..i+n] += a*b_i` with one `mul`/`umulh` pair per term and a
   two-`adds`/`adcs` carry per term.
2. **n in-place Montgomery rounds**: round `i` computes
   `q_i = T_i*m (mod B)`, subtracts `q_i*C` at word `i` (a
   `subs`/`sbcs` borrow chain), adds `q_i` at word `n+i` (an
   `adds`/`adcs` chain), and updates the net top word
   `top += carry_out + CF − 1` (`CF` is the subtraction's no-borrow flag).
3. **One correction**: `S = R_low + C` (n-word `adds`/`adcs`), then a branchless
   select `z = (top | carry_S) ? S : R_low` (`neg`, `and`, `bic`, `orr`).

The invariant is `B^n * t = a*b + p_n*q` with `B = 2^64`,
`t = R_low + B^n*top`, `q = Σ q_i B^i`. The query side condition is
`a*b <= 2^(64n) * p_n`, and the postcondition is
`z = (inverse_mod p_n (2^(64n)) * a * b) MOD p_n`.

No task id, modulus name or object path is read by the construction; the
select/carry shape is the same for every width. The register map (x0=z,
x1=a, x2=b, x3=C, x4=m, x5..x11 temps, x12..x(11+2n)=T) fits n = 9 with no
stack.

## 2. Per-width objects and the numeric self-check

Emitted by `python3 tools/dev_corpus_mont.py --assemble --selfcheck-montmul
--trials 3000`. The self-check **interprets the assembled object's own
disassembly** (the corpus interpreter, extended for `adds`/`adcs`/`adc`/
`add`/`and`/`bic`/`neg`/`sub`/`eor` and the ARM condition flags) and compares
against a Python `a*b*R^(−1) MOD p` reference. Each width runs 3000 vectors,
including the boundary cases `(0,0)`, `(1,1)`, `(1,p−1)`, `(p−1,p−1)`,
`(1,R−1)` and `(p−1,p−2)`.

| n | modulus `p_n` | C | m | instr | exec | object B | object sha256 (32) | query sha256 (32) | self-check |
|---|---|---|---|---|---|---|---|---|---|
| 4 | `2^256−0x100000009` | `0x100000009` | `0x161f9add38e38e39` | 257 | 256 | 1552 | `81a432bf8f380a89…` | `3b2f1d1e179643d3…` | 3000/3000 |
| 5 | `2^320−0x10000000b` | `0x10000000b` | `0xd7cd391fba2e8ba3` | 374 | 373 | 2016 | `5d996ebed31ce045…` | `ca721845a2b0974d…` | 3000/3000 |
| 6 | `2^384−0x10000000d` | `0x10000000d` | `0x535048b5c4ec4ec5` | 512 | 511 | 2568 | `4337f75c6610a25a…` | `de1f357b3f20f387…` | 3000/3000 |
| 7 | `2^448−0x10000000f` | `0x10000000f` | `0x6789abcdeeeeeeef` | 673 | 672 | 3216 | `aa46f09e64c9d8bf…` | `df25e98c06ca381d…` | 3000/3000 |
| 8 | `2^512−0x100000011` | `0x100000011` | `0x6a4c2e0ff0f0f0f1` | 855 | 854 | 3944 | `f00dfb60056f477a…` | `70e1f31e9b03eb11…` | 3000/3000 |
| 9 | `2^576−0x100000013` | `0x100000013` | `0x849c02d6286bca1b` | 1060 | 1059 | 4760 | `393d46756262c058…` | `69779b14bce4f9e1…` | 3000/3000 |

Verbatim from the final run:

```
montmul n=4 instructions=257 trials=3000 ok=3000
montmul n=5 instructions=374 trials=3000 ok=3000
montmul n=6 instructions=512 trials=3000 ok=3000
montmul n=7 instructions=673 trials=3000 ok=3000
montmul n=8 instructions=855 trials=3000 ok=3000
montmul n=9 instructions=1060 trials=3000 ok=3000
```

Full digests, sources and queries are in
`research/dev-corpus/mont/manifest.json` (`montmul.widths[]`); the six objects
are `bignum_montmul_dev_n{4..9}.o` and the queries
`query_montmul_n{4..9}.txt`. For n = 4 the object sha256 is
`81a432bf8f380a89511770687f92b493…` and the query sha256 is
`3b2f1d1e179643d3d5158e2e716a525f…`.

## 3. The linear certificate

The mathematical target is `B^n * t − a*b − p*q = 0`, with the fact classes
requested by the brief:

* **product rows** `a_i*b_j = B*hi_ij + lo_ij` and the two carried adds per
  term;
* **reduction pins** `q_i*C = B*h_i + lo_i` with `lo_i = T_i`;
* **borrow chain** (
  `T_i − lo_i = sub_i`, `T_{i+1} − h_i − borrow_in + B*borrow_out = sub_{i+1}`,
  …);
* **terminal carry** `top = Σ add-carry_i − Σ subtract-borrow_i`.

The `−p*q` term is `−Σ q_i B^{n+i} + Σ (q_i*C) B^i`: the second sum must use
the **product atom** `q_i*C`, not a linear multiple of `q_i`. With that
substitution the system is linear and the target is in the span.

### Rank pair (exact `QQ`, n = 4..9)

```
n=4  facts=124  atoms=224   rank(A)=124  rank([A;E])=124  in_span=True
n=5  facts=185  atoms=340   rank(A)=185  rank([A;E])=185  in_span=True
n=6  facts=258  atoms=480   rank(A)=258  rank([A;E])=258  in_span=True
n=7  facts=343  atoms=644   rank(A)=343  rank([A;E])=343  in_span=True
n=8  facts=440  atoms=832   rank(A)=440  rank([A;E])=440  in_span=True
n=9  facts=549  atoms=1044  rank(A)=549  rank([A;E])=549  in_span=True
```

No missing atom: the target enters the span at every width.

### The tool, not a proxy

The rank pair and the λ are produced by the shipped
`src/tools/arith_derive/linear_certificate.rs`. The new unit test
`the_montmul_product_reduction_telescope_is_an_integer_certificate` constructs
the same decoded system at n = 4, calls `find_certificate`, and asserts

* `rank_facts == rank_with_target` (`in_span()`),
* `cert.lambda` is integral,
* `Σ λ_i·fact_i` reproduces the target coefficient-for-coefficient,

and then removes the final-carry/final-borrow rows and asserts the target
leaves the span (the net-top rows are load-bearing). The test is green
(`cargo test --offline --lib linear_certificate` → **8 passed**, including the
new one; the full `--lib arith` is **350 passed**).

### The n = 4 λ (integer, 116 non-zero entries)

The free-variables-zero solution returned by `solve_linear` is integral
(`lcm(denominators)=1`). There are 16 distinct coefficient values: powers of
`B = 2^64` with signs, plus `±1`. The full `(fact index : coefficient)` vector
is:

```
0:1, 1:B, 2:B^2, 3:B^3, 8:1, 9:-1, 10:1, 11:1, 12:B, 13:-B, 14:B, 15:B,
16:B^2, 17:-B^2, 18:B^2, 19:B^2, 20:B^3, 21:-B^3, 22:B^3, 23:B^3,
24:B^4, 25:B^4, 26:B, 27:-B, 28:B, 29:B, 30:B^2, 31:-B^2, 32:B^2, 33:B^2,
34:B^3, 35:-B^3, 36:B^3, 37:B^3, 38:B^4, 39:-B^4, 40:B^4, 41:B^4,
42:B^5, 43:B^5, 44:B^2, 45:-B^2, 46:B^2, 47:B^2, 48:B^3, 49:-B^3, 50:B^3,
51:B^3, 52:B^4, 53:-B^4, 54:B^4, 55:B^4, 56:B^5, 57:-B^5, 58:B^5, 59:B^5,
60:B^6, 61:B^6, 62:B^3, 63:-B^3, 64:B^3, 65:B^3, 66:B^4, 67:-B^4, 68:B^4,
69:B^4, 70:B^5, 71:-B^5, 72:B^5, 73:B^5, 74:B^6, 75:-B^6, 76:B^6, 77:B^6,
78:B^7, 79:B^7, 80:1, 82:-1, 83:-B, 84:-B^2, 85:-B^3, 86:-B^4, 87:-B^5,
88:-B^6, 89:-B^7, 90:B^4, 91:B^5, 92:B^6, 93:B^7, 94:B,
96:-B, 97:-B^2, 98:-B^3, 99:-B^4, 100:-B^5, 101:-B^6, 102:-B^7,
103:B^5, 104:B^6, 105:B^7, 106:B^2, 108:-B^2, 109:-B^3, 110:-B^4, 111:-B^5,
112:-B^6, 113:-B^7, 114:B^6, 115:B^7, 116:B^3, 118:-B^3, 119:-B^4,
120:-B^5, 121:-B^6, 122:-B^7, 123:B^7
```

where indices follow the builder order (init zeros; then per row the product
split, the two carried adds and the carry; then per round the `q_i*C` split,
the pin, the subtraction chain and the addition chain). The full evaluation is
in `.bench/xcii589/rank_lambda.txt`. **No missing atom.**

## 4. Kernel attempt (private corpus, n = 4): not settled

The object was bound by a scratch manifest
`.bench/xcii589/arm-manifest.json` (object sha
`81a432bf8f380a89…`, statement sha `3b2f1d1e179643d3…`), the approved library
`.bench/xcii581/gen` (`x25_prelude_arm`, `x25_defs`) and the additive helper
`dev_moduli`, through `tools/sealed_capture.sh --arch arm --exec-ctor
ARM_MK_EXEC_RULE`, one process, 3 G / 900 s.

The full simulation runs: `ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC
(1--256) (1--256)` steps `s1 … s256` at ≈ 10–34 ms per step and leaves **267
hypotheses**. The decoded names are stable and match §3:

* R (pre-correction low words) `sum_s227,s228,s229,s232`;
* S `sum_s236..239`; net top `sum_s235`; mask `sum_s242`;
* quotient `q = [mullo_s172; mullo_s191; mullo_s208; mullo_s223]`;
* the correction's z stores are `word_or (word_and S mask) (word_and R (word_not mask))`.

The telescope subgoal

```
2^256 * (val(sum_s227) + 2^64*val(sum_s228) + 2^128*val(sum_s229)
         + 2^192*val(sum_s232) + 2^256*val(sum_s235))
  = a*b + p_dev_n4 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]
```

does **not** close. After rewriting `p_dev_n4`, expanding `a` and `b` to their
digit sums, evaluating `2^64..2^512` to numerals, filtering the accumulator to
its real equations, rewriting `bitval(~c)`, and rewriting every decoded
product split (`x_i*y_j` and `q_i*C`) through its two words, `REAL_ARITH_TAC`
raises

```
Failure("REAL_ARITH `... ==> &2 pow 256 * (...) = ...`: linear_ineqs: no contradiction")
```

The residual goal still contains the **product of the two digit sums**
`(&(val x_0)+B*…+B^3*&(val x_3)) * (&(val y_0)+…+B^3*&(val y_3))`.
`REAL_ARITH`'s linear fragment does not expand that product, and
`REAL_POLY_CONV` declined it (its atoms are applications `&(val x_i)`, not
numerals or variables).

**Named residual (the smaller one):** the *nonlinear product assembly*
`(Σ x_i B^i)(Σ y_j B^j) = Σ x_i·y_j B^{i+j}`. This is the exact analogue of
the XCII.586/XCII.588 residual: the decoded facts are linear in the product
monomials, but the kernel's QE does not manufacture the monomials from the two
digit sums. It is a proof-engineering gap, not a missing linear fact — the λ in
§3 is a genuine certificate once the monomials are named.

The correction (`z = t MOD p`, bounds and the branchless select) was **not**
kernel-attempted; it sits behind the telescope. The telescope is the smaller
residual and the one to attack first.

Evidence: `.bench/xcii589/capture-dump-n4d/verdict.transcript` (fact dump),
`.bench/xcii589/capture-telescope-n4g/verdict.transcript` (the failure above),
`.bench/xcii589/residual-n4d.txt`.

## 5. The benchmark core: not attempted

Step 4 is gated on the corpus settling. It did not, so
`arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORE_CORRECT` was **not** emitted
or kernel-run. No judge row, sealed row, coverage row or
`kernel_checked_by_constructor` claim is touched.

What the corpus result does and does not unlock for the 24 rows:

* **Established:** the Montgomery product/reduction invariant is a rational —
  indeed integer — linear consequence of the decoded product, pin, borrow and
  terminal-carry facts, at every width.
* **Still needed for the core:** (i) the product-assembly step above, proved
  once (e.g. a `REAL_RING` lemma with a generic radix `B`, instantiated and
  then rewritten into the decoded monomials); (ii) the correction close
  (`0 ≤ t < 2p`, `cond ⇔ t ≥ p`, `z = t MOD p`, `INVERSE_MOD_RMUL_EQ`); (iii)
  for the *optimised* p256 core object, a SIMD/Karatsuba product certificate —
  the object is not the scalar schoolbook this corpus simulates (XCII.38 §4.1),
  so the scalar corpus alone does not decode it.

## 6. Non-regression (verbatim)

### Emissions (current `target/debug/emit` / `emit_x86`, after the `src/` test)

`.bench/xcii589/nonreg.py` re-emits all named answers; **diff = 0 / 30**.

```
x86_madd                     ac6c4c0ed89f6988  169177 B  MATCH
arm_demont_p256              f9e95c242bebbfd6   1681 B  MATCH
arm_demont_p256k1            0dd3a8169b99fd28   5686 B  MATCH
arm_demont_sm2               43e574f701658515   1680 B  MATCH
arm_demont_p521              eb8d0c4e6abca7f4   6614 B  MATCH
x86_p256_alt                 bd4904baaff7ae9d   2054 B  MATCH
```

Six ARM corpus demont answers (old = XCII.582) — **old == new**:

```
n=4 0f873a8de4078e6a  8391   n=7 0cdda523537122f1 10070
n=5 e958d3065c03a230  8959   n=8 afab3a12a03112fc 10633
n=6 8a7820afc58b5680  9512   n=9 5246160e9df83073 11191
```

18 x86 corpus answers (old = XCII.587) — **old == new, all MATCH**
(lg/adx/sf at n = 4..9; `1ed90f19…`, `c4f22d06…`, `450fe532…`, …, `20eb7a59…`).
The route did not change (the only `src/` change is a `#[cfg(test)]` test), so
none of these bytes moved.

### Tests / clippy / sweep

```
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --lib linear_certificate             8 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0 (no warnings)
```

100-variant sweep (`.bench/xcii570/sweep_debug.sh .bench/xcii589/sweep
.bench/xcii464/answer`):

```
schedule_reordering:        assembled=50 emitted=50 identical_compare=50 differ_compare=0
instruction_substitution:   assembled=50 emitted=50 identical_compare=50 differ_compare=0
```

### Census refresh (the mandated `src/` consequence)

Because `src/**/*.rs` changed (the certificate test), the committed census was
regenerated so `evidence_lifecycle` stays green. The refresh moved **only**
identity metadata:

```
rows 261
emitted_sha256 changed 0   matches changed 0   audit_sha256 changed 0
emission_path changed 0
emitter_source_sha256  c1066b8c… -> c816a5fd…  (261 rows re-measured)
```

`tools/evidence_dimensions.py --refresh-emission` → `changed 0`;
`--check-dimensions` → `policy_regressions 0`; `--check-emission` →
`currently_reproducible_yes 215 / not_yes 46`. This is the only write outside
the brief's literal file list; it is exactly the "refresh the census as before"
clause and it changes no coverage, claim or accepted-answer cell.

## 7. Outcome

* The **private montmul corpus exists and is numerically correct at n = 4..9**
  (six objects, semantic self-check over the objects' own disassembly).
* The **linear certificate exists** and is produced by the shipped tool: at
  n = 4..9 the target `B^n t = a*b + p*q` is in the span
  (`rank(A) = rank([A;E])`), the n = 4 λ is integral, and the net-top rows are
  load-bearing.
* The **kernel close does not settle**: the telescope is blocked at the
  nonlinear product assembly, recorded as the smaller named residual. The
  correction and the benchmark core sit behind that gate and were not attempted.
* Therefore the montmul core route is **not yet constructive**. The 24
  `montmul`/`montsqr` rows are still blocked by the `…_CORE_CORRECT` setup
  `CHEAT_TAC`; the corpus establishes the algebra they need, not the kernel
  tactic that discharges it.

## 8. Working tree

```
$ git --no-optional-locks status --short
 M research/axis-a/current-emission.csv
 M research/dev-corpus/mont/manifest.json
 M src/tools/arith_derive/linear_certificate.rs
 M tools/dev_corpus_mont.py
?? research/dev-corpus/mont/bignum_montmul_dev_n4.S
?? research/dev-corpus/mont/bignum_montmul_dev_n5.S
?? research/dev-corpus/mont/bignum_montmul_dev_n6.S
?? research/dev-corpus/mont/bignum_montmul_dev_n7.S
?? research/dev-corpus/mont/bignum_montmul_dev_n8.S
?? research/dev-corpus/mont/bignum_montmul_dev_n9.S
?? research/dev-corpus/mont/query_montmul_n4.txt
?? research/dev-corpus/mont/query_montmul_n5.txt
?? research/dev-corpus/mont/query_montmul_n6.txt
?? research/dev-corpus/mont/query_montmul_n7.txt
?? research/dev-corpus/mont/query_montmul_n8.txt
?? research/dev-corpus/mont/query_montmul_n9.txt
?? research/receipts/xcii589-montmul-core.md
```

`.bench/xcii589/**` is git-ignored scratch: `rank_lambda.txt`, `nonreg.py` and
its 30 answers, `dump_n4.tactic`, `telescope_n4.tactic`, the capture workdirs,
`residual-n4*.txt`, and `arm-manifest.json`. No commit or push.

# Continuation — the product expansion closes; the rank-1 abstraction residual

Same branch and HEAD; still no commit/push/tag and no subagent. This round used
**5 HOL processes** (2 further attempts failed at OCaml compile time and never
started the kernel), all one-at-a-time under `--cap 3G --timeout 900`; the
largest `sampled_group_peak_rss_kb` was **300 188 KB** (≈ 300 MB), far under the
cap. No 6 G run. No benchmark target was touched. No `src/` or
`tools/dev_corpus_mont.py` change was made in this round.

## 9.1 The product-expansion lemma (proved once, concrete n = 4)

The step is closed with a `prove(...)` ring lemma over `real` variables and the
concrete numeral radix (so the overload resolver has no ambiguity):

```
PROD4 = prove(`!x0:real x1:real x2:real x3:real y0:real y1:real y2:real y3:real.
  (x0 + &18446744073709551616*x1 + &340282366920938463463374607431768211456*x2
      + &6277101735386680763835789423207666416102355444464034512896*x3) *
  (y0 + &18446744073709551616*y1 + &340282366920938463463374607431768211456*y2
      + &6277101735386680763835789423207666416102355444464034512896*y3) =
  x0*y0
  + &18446744073709551616*(x0*y1 + x1*y0)
  + &340282366920938463463374607431768211456*(x0*y2 + x1*y1 + x2*y0)
  + &6277101735386680763835789423207666416102355444464034512896*(x0*y3 + x1*y2 + x2*y1 + x3*y0)
  + &115792089237316195423570985008687907853269984665640564039457584007913129639936*(x1*y3 + x2*y2 + x3*y1)
  + &2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576*(x2*y3 + x3*y2)
  + &39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816*(x3*y3)`,
  REPEAT GEN_TAC THEN CONV_TAC REAL_RING)`
```

The tactic then rewrites `&2 pow 64k` to the numerals (`P1..P4`), rewrites the
goal's `a*b` with `PROD4`, and rewrites the resulting `&(val x_i)*&(val y_j)`
monomials through the decoded product splits. **`TELESCOPE_OK` is printed**: the
product assembly is no longer the obstruction. The reduced goal is linear in the
decoded words (`mulhi_s*`, `mullo_s*`, `sum_s*`, carries), e.g.

```
(&18446744073709551616*&(val mulhi_s18) + &(val mullo_s18)) + ...
  + &115792089237316195423570985008687907853269984665640564039457584007913129639936*
      (&(val mullo_s172) + &18446744073709551616*(...)) = ...
```

## 9.2 The exact residual: a rank-1 linear gap, not the product step

The captured `REAL_ARITH` goal (the exact conjunction and target it received) was
parsed back into 131 linear facts over 313 atoms. Exact `QQ` rank:

```
rows=131  atoms=313  rank(A)=131  rank([A;E])=132  in_span=False
nullity of A = 182;  a null direction with E.z != 0 has support:
  bit_carry_s108   1/18446744073709551616
  val_mulhi_s105   1
```

So the unconstrained direction is `val(mulhi_s105) − B·bitval(carry_s108)`.
Adding the obvious bound fact `bitval(carry_s108) = 0` moves both ranks
(`132/133`) and **does not close the gap**.

**Diagnosis (the named residual).** The certificate of §3 is stated in the
*product-atom basis*: it needs `x_i·y_j` as a free atom, with the split
`x_i·y_j = B·hi_ij + lo_ij`. Rewriting the target's `x_i·y_j` monomials into
`B·hi+lo` (which is what lets the linear QE see them at all) *removes* the atom,
and the remaining facts admit the gauge `hi += B, carry += 1` (compensated by the
free input product). `REAL_ARITH`'s linear prover will not abstract
`&(val x_i) * &(val y_j)` into an atom, so the system it sees is short by that
direction. The check is exact and reproducible from
`.bench/xcii589/fail_ant.txt` / `fail_con.txt` and
`.bench/xcii589/capture-tel-n4g/verdict.transcript`.

Closing it needs **abstraction**, not another arithmetic fact: state the
telescope as a linear implication over fresh product variables `p_ij` (with
`p_ij = B·hi+lo` among the hypotheses), prove it once by `REAL_ARITH`, and
`MATCH_MP_TAC` it with `p_ij := &(val x_i)*&(val y_j)`, discharging the
hypotheses from the live accumulator facts. That is a new mechanism, so this
round stops here per the brief.

## 9.3 Per-width verdicts and the benchmark core

* n = 4: product assembly **closed**; corpus telescope **not settled** (the
  rank-1 abstraction residual above). No `status=checked` line.
* n = 5..9: **not attempted** (gated on n = 4 settling).
* `arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORE_CORRECT`: **not attempted**
  (gated on all corpus widths settling).

## 9.4 Non-regression (this round, verbatim)

No `src/` or emitter change was made, so the emitter bytes and all answers are
unchanged. Re-run for the record:

```
nonreg.py: total=30 diff=0   (madd, 4 ARM demont partials, x86 p256_alt,
                              6 ARM corpus demont, 18 x86 corpus demont)
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --lib linear_certificate             8 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0
sweep: schedule_reordering assembled=50 identical=50; instruction_substitution assembled=50 identical=50
```

## 9.5 Census

**Not refreshed this round** (no `src/**/*.rs` change). The census remains at
the previous identity `c816a5fd…`; `evidence_lifecycle` is green at it.

## 9.6 Working tree after this round

```
 M research/receipts/xcii589-montmul-core.md
```

(Everything else from the first round is unchanged; the tactics, parsed
goal files and capture workdirs are under the git-ignored `.bench/xcii589/**`.)

# Continuation 2 — the abstract telescope, and the phantom-carry residual

Same branch/HEAD; no commit/push/tag, no subagent, no human proof. This round
used **8 HOL processes** (the budget), one at a time under
`--cap 3G --timeout 900`; peak `sampled_group_peak_rss_kb` ≈ **300 MB**. No
benchmark target was touched. **No `src/` change was made**, so the census was
**not refreshed** (`evidence_lifecycle` is green at `c816a5fd…`).

## 10.1 The abstract telescope (statement and proof)

The telescope is stated over fresh product atoms `p_ij`, with no reference to
`x_i·y_j`:

```
MONT_ABS(n=4):
  !p00 p01 ... p33  (all hi_ij, lo_ij, product carries, sum_s*, carry_s*,
                      q0..q3, mulhi/mullo of q_i*C, R0..R3, top).
    (AND over i,j:  p_ij = 2^64 * hi_ij + lo_ij)
    AND (AND over the decoded product accumulation facts)
    AND (AND over the decoded reduction pins / borrow chain)
    AND (AND over the q_i*C splits)
    AND (AND over the top accumulation)
  ==> 2^256 * (R0 + 2^64 R1 + 2^128 R2 + 2^192 R3 + 2^256 top)
      = (sum_ij p_ij * 2^(64(i+j))) + 2^256*q
        - (2^64*(mulhi(q0*C) + 2^64 mulhi(q1*C) + ...) + (mullo(q0*C) + ...))
```

This is exactly the §3 system (`p_ij` is the `prod` atom there). It is proved
linearly, with no product of two variables:

* exact `QQ` rank at every width: `rank(A) = rank([A;E])`
  (n=4: 124/124; n=5: 185/185; n=6: 258/258; n=7: 343/343;
  n=8: 440/440; n=9: 549/549);
* an integral λ (n=4: 116 non-zeros, the vector in §3);
* `linear_certificate::find_certificate` returns the certificate for the n=4
  instance (`the_montmul_product_reduction_telescope_is_an_integer_certificate`,
  green).

So the abstract product step is settled: `p_ij` are atoms throughout, and the
linear QE never sees `x_i*y_j`.

## 10.2 Instantiation `p_ij := val(x_i)*val(y_j)` and the exact residual

The concrete `PROD4` (§9.1) closes, and instantiating the abstract telescope
with `p_ij := &(val x_i) * &(val y_j)` reduces the goal to the captured
accumulator facts. Parsing those facts back (131 linear facts, 313 atoms) gives

```
rank(A)=131   rank([A;E])=132   in_span=False
null direction: val(mulhi_s105) - 2^64*bitval(carry_s108)
```

This is **not** a product-assembly gap. It is the accumulator's *phantom*
half-carry: `adcs hi, hi, xzr` introduces a bit carry `carry_s108` that is never
consumed, so the linear facts admit the gauge `hi += 2^64, carry += 1`. The
`p_ij` atoms do not remove it (they define the product independently). Adding
the 16 product splits `p_ij = 2^64*hi+lo` and
* all **315** word/bit bounds `&(val w) < &2^64`, `&0 <= &(bitval b) <= &1`
  (for every `val`/`bitval` atom in the facts)

was tried; `REAL_ARITH` still reports `linear_ineqs: no contradiction` at the
same rank-1 direction. The bound that would kill it is the *word* upper bound on
the high word (`val(mulhi_s105) < 2^64`), which is present, but the gauge also
shifts the dead carry, and the accumulator's linear facts do not tie
`carry_s108` to the used `sum_s108`/store. Closing it needs the accumulator's
register-move/store link (a `mov`-level fact) or a direct proof that
`bitval(carry_s108)=0` from the product bound `hi*... < 2^128` — a new mechanism,
so this round stops per the brief. Evidence:
`.bench/xcii589/fail_ant.txt`, `fail_con.txt`,
`capture-tel-n4m/verdict.transcript`, and the 315 bound lines in
`.bench/xcii589/bounds_n4.txt`.

## 10.3 Per-width verdicts and the benchmark core

* n = 4: product assembly **closed** (`TELESCOPE_OK`); corpus telescope **not
  settled** (the phantom-carry rank-1 residual).
* n = 5..9: **not attempted** (gated on n = 4).
* `arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORE_CORRECT`: **not attempted**
  (gated on all six widths).

## 10.4 Non-regression (this round, verbatim)

No `src/` change, so the emitter bytes and answers are unchanged; re-run:

```
nonreg.py: total=30 diff=0
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --lib linear_certificate             8 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0
sweep: schedule_reordering assembled=50 identical=50; instruction_substitution assembled=50 identical=50
```

## 10.5 Census

**Not refreshed**: no `src/**/*.rs` change this round. The recorded source
identity remains `c816a5fd…`; `evidence_lifecycle` is green.

## 10.6 Working tree after this round

```
 M research/receipts/xcii589-montmul-core.md
```

# Continuation 3 — the numeral-bounded mechanism, its exact failure, and the kernel-proved carry lemma

Same branch/HEAD (`87466c9` start, `8e11ac0` on entry); no commit/push/tag, no
subagent, no human proof or `setup.ml`. Write set: this receipt only, plus
git-ignored scratch under `.bench/xcii589/**`. **No `src/**`, `tools/**` or
`tests/**` change**, so nothing is emitted and the census is not refreshed.

## 11.0 Resource record

`free -g` before the first run: `total 125 used 30 free 82 available 95`
(≥ 3× the cap). Disk 41 GB free. **Zero sealed captures** were spent (budget 8).
The lemma work was **14 small `hol.sh` lemma sessions** (not captures: no
object, no `sealed_capture.sh`, no task), one at a time under
`tools/cap.sh --timeout 420 3G`; peak `sampled_group_peak_rss_kb` ≈ **248 MB**,
far under 3 G. No cap fired; no 6 G run. Wall time ≈ 15 min (budget 120).

## 11.1 Mechanism 3: the premise holds, but on the wrong carry

Mechanism 3 assumes the residual carry is a `u*C` doubling carry: `u*C` is
linear in `u` (numeral `C < 2^33`), so `hi < C`, hence `2*hi < 2^34 < 2^64`,
hence the `adcs hi,hi,cf_in` carry is 0.

The decoded facts are different. The residual carry `carry_s108` comes from
`adcs x7,x7,xzr`, which computes `hi + 0 + cf_in` (the second operand is the
**zero register**), not `hi + hi + cf_in`. So the doubling premise `2*hi < 2^64`
misreads the instruction; the carry is 1 iff `hi + cf_in ≥ 2^64`. And
`mulhi_s105` is the high word of the **product** `x_1*y_2`:

```
68  &2 pow 64 * &(val mulhi_s105) + &(val mullo_s105) = &(val x_1) * &(val y_2)
72  &2 pow 64 * &(bitval carry_s108) + &(val sum_s108) =
      &(val mulhi_s105) + &(bitval carry_s107)
```

No `u*C` pin exists at `mulhi_s105`, so the `C < 2^33` bound of step 1 does not
apply to it (it is a product high word, not a `q_i*C` high word). The constants
*are* numeral-bounded — `C = 0x100000009`, `m = 0x161f9add38e38e39` — but that
bound targets the reduction products, not this carry. **This is the exact step
that fails**: mechanism 3's step 1 is not applicable to the identified residual
carry (the carry is product-side; the numeral-bounded constant is not the
multiplier of that product).

The correct premise, on the product side, is `x,y < B ⇒ x*y ≤ (B−1)² ⇒
hi ≤ B−2`. That bound is now kernel-proved.

## 11.2 The carry lemma (kernel-checked, reusable)

Proved once against the stamped image (`.bench/xcii589/lemmas.ml`,
transcript `.bench/xcii589/lemmas.log`, `LEMMAS_OK`):

```
VAL_PROD_LE_REAL
  |- !x y:int64. &(val x) * &(val y) <= &340282366920938463426481119284349108225

MULHI_LE   (* product-side strict bound; (2^64-1)^2 = 3402…108225 *)
  |- !x y hi lo:int64.
       &(val hi) * &18446744073709551616 + &(val lo) = &(val x) * &(val y)
       ==> &(val hi) <= &18446744073709551614

ADCS_HALF
  |- !hi s cf bv:real.
       &18446744073709551616 * bv + s = hi + cf /\
       &0 <= s /\ cf <= &1 /\ hi <= &18446744073709551614
       ==> bv < &1

ADCS_CARRY_ZERO   (* the reusable carry lemma *)
  |- !hi s cf:real b:bool.
       &18446744073709551616 * &(bitval b) + s = hi + cf /\
       &0 <= s /\ cf <= &1 /\ hi <= &18446744073709551614
       ==> bitval b = 0
```

Instantiating `MULHI_LE` on fact 68 gives `val(mulhi_s105) ≤ 2^64−2`;
instantiating `ADCS_CARRY_ZERO` on fact 72 then gives `bitval(carry_s108) = 0`.
So the identified dead carry **is** discharged. Three tactical facts were
learned and used (they also explain the earlier rounds' behaviour):

* plain `REAL_ARITH_TAC` consumes the goal's hypotheses; the idiom
  `DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC)` does **not** feed the
  hypotheses to `REAL_ARITH` in this image (so a lemma goal written that way
  fails `linear_ineqs: no contradiction` regardless of validity);
* `REAL_ARITH` does **not** abstract `&(val x) * &(val y)` into an atom, so every
  goal handed to it must first replace the product by an opaque variable/atom
  (`MULHI_LIN`);
* `REAL_ARITH` cannot read `&(e1*e2)` (a `*` node) as a constant — use a single
  computed numeral.

## 11.3 Necessary but not sufficient: the exact rank pair and the true residual

The captured `REAL_ARITH` system (the previous round's `fail_ant.txt` /
`fail_con.txt`) is **132 linear facts over 316 atoms**. Exact `QQ` rank, and the
rank after adding each *sound* (real consequence of the word/product bounds)
fact set:

```
baseline                               rank(A)=132  rank([A;E])=133   (gap 1)
surviving null direction:  val(mulhi_s105) - 2^64*bitval(carry_s108)

+ boundary bits (=0: val w < B)         139 / 140   (gap 1)
+ adcs-hi carries (=0: MULHI_LE+ADCS)   168 / 169   (gap 1)
+ the 4 reduction low pins (see below)  136 / 137   (gap 1)
+ adcs + boundary + pins together       179 / 180   (gap 1)
```

No combination of **sound** linear facts closes the target. Only an *unsound*
over-approximation does — zeroing **all 132** carries (including the live
`adds`-lo carries, which are genuinely 0 or 1) together with the boundary bits
and the pins gives `rank(A)=rank([A;E])=275`. Zeroing a live carry is false, so
that close is not available. Equivalently: over the *sound* fact set the target
is **out of span**, so there is **no λ** (rational or integral) and no
`MATCH_MP`-style linear certificate; the certificate's missing atoms are (a)
and (b) below.

After the sound set the exact surviving residual is:

* **(a) the reduction low-word pins** `lo(q_i*C) = T_i`:
  `mullo_s173 = mullo_s18`, `mullo_s192 = sum_s176`,
  `mullo_s209 = sum_s195`, `mullo_s224 = sum_s212`
  (from `-B*carry_s175 + sum_s175 = mullo_s18 - mullo_s173`, etc.); and
* **(b) product-low / `q_i*C` high + borrow-chain gauges**, e.g.
  `mullo_s135 + carry_s139/140/141`, and (in the product-atom basis) the 33
  directions on `mulhi_s173/…/mulhi_s224` and `carry_s176..s189`.

These are **modular** facts: `q_i*C ≡ T_i (mod B)` because `m*C ≡ 1 (mod 2^64)`.
They are not linear consequences of the captured facts. The Rust certificate §3
*assumes* the pin `qlo_i = cur_i` as a fact; the captured ARM facts carry it only
through `word(... DIV B)` / `word(...)` semantics (`word(x*y)=lo`,
`word((x*y) DIV B)=hi`), which is nonlinear and not in the linear span.

## 11.4 Per-width verdicts and the benchmark core

* **n = 4: not settled.** The carry lemma is proved and the identified dead
  carry `carry_s108` is discharged, but §11.3 proves the target still leaves the
  space on the reduction pins and borrow gauges. No new sealed capture was
  spent: the previous round's `capture-tel-n4m/verdict.transcript` already shows
  `REAL_ARITH` failing at exactly this rank-1 gap (`132/133`).
* **n = 5..9: not attempted** (gated on n = 4).
* **`arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORE_CORRECT`: not attempted**
  (gated on all six corpus widths). Note also the p256 core is a SIMD/Karatsuba
  object, not the scalar schoolbook this corpus models; its decoded shape would
  differ from the development case regardless.

Per the brief this round stops at the carry lemma and does **not** begin another
mechanism.

## 11.5 What would unlock the 24 rows

The montmul core route is **not yet constructive**. The corpus fixes the algebra
and now a kernel-proved product/carry bound, but the linear close needs an input
the captured fact basis does not carry linearly: the reduction pin
`lo(q_i*C) = T_i` (equivalently the `DIV`/`MOD` word semantics that make
`q_i*C ≡ T_i (mod B)` from `m*C ≡ 1`). That is a distinct mechanism — modular /
`DIV`-`MOD` word reasoning, or a symbolic-execution restructuring that preserves
the Rust certificate's product-atom abstraction — and it is what the 24
`montmul`/`montsqr` rows are blocked on. The `…_CORE_CORRECT` setup `CHEAT_TAC`
still supplies the close they need.

## 11.6 Non-regression (this round, verbatim)

No `src/`, `tools/` or `tests/` change, so the emitter bytes and all answers are
unchanged. Re-run for the record (`.bench/xcii589/nonreg.py`, the 100-variant
sweep `.bench/xcii570/sweep_debug.sh`, `cargo`, `clippy`):

```
nonreg.py: total=30 diff=0  (madd ac6c4c0e…/169177 B; ARM demont partials
                            f9e95c24…/0dd3a816…/43e574f7…/eb8d0c4e…;
                            x86 p256_alt bd4904ba…; 6 ARM corpus demont;
                            18 x86 corpus demont)
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --lib linear_certificate             8 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0
sweep: schedule_reordering assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
sweep: instruction_substitution assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

## 11.7 Census

**Not refreshed**: no `src/**/*.rs` change this round. The recorded source
identity remains `c816a5fd…`; `evidence_lifecycle` is green (25 passed).

## 11.8 Working tree after this round

```
 M research/receipts/xcii589-montmul-core.md
```

(Both the kernel lemma script `.bench/xcii589/lemmas.ml` and the exact-rank
scripts `.bench/xcii589/lp/{parse,probe,probe2}.py` live under the git-ignored
`.bench/xcii589/**`; the sweep output is `.bench/xcii589/sweep-variants/**`.)

# Continuation 4 — the full sound factorial: still out of span, terminal-borrow witness

Same branch/HEAD; no commit/push/tag, no subagent, no human proof. This round is
**pure exact rank over captured `QQ` systems** (Python, no HOL process, **0
sealed captures**); the only Rust/HOL work is the mandated non-regression. Write
set: this receipt plus git-ignored `.bench/xcii589/lp/sound.py` and
`.bench/xcii589/sweep-variants2/**`. No `src/`, `tools/` or `tests/` change.

## 12.1 The sound fact set and how many carry instantiations

The n=4 object contains **41 `adcs …,xzr`** instructions — the dead doubling
carries (`adcs X,X,xzr` adds 0). Only those whose operand is a **product high
word** are soundly zeroable by `MULHI_LE`+`ADCS_CARRY_ZERO` (operand `≤ 2^64−2`):
that is **36 carry atoms** in the captured facts (facts whose RHS begins with a
`mulhi` and ends with a `bitval`). The remaining `adcs` carries (second `adcs`
per term, whose operand is a first-`adcs` sum `≤ 2^64−1`, and the reduction
propagate carries) are **not** provably 0 — the operand can equal `2^64−1` and
the carry can be 1. The sound set measured is therefore:

```
  boundary atoms   bitval(2^64 <= val w + 0) = 0   7   (val w < 2^64, always)
  first-adcs carries  (MULHI_LE + ADCS_CARRY_ZERO)  36
  reduction low pins  mullo(q_i*C) = T_i            4   (shipped `mmpin`)
  -----------------------------------------------------------------------
  sound facts added                                 47
```

The 4 pins are exactly the shipped `mmpin` fact of `src/tools/emit.rs`
(`word (K*val t) = l /\ word (0 + val l*C) = q /\ (K*C) MOD 2^64 = 1 ==> val q = val t`),
which is already kernel-green in the p256k1 demont emission; `K=m`, `C=C`
(`m*C ≡ 1 (mod 2^64)`) gives `mullo(q_i*C) = T_i`. They were applied as facts
(proved, not assumed); the rank does not depend on how they were produced.

## 12.2 Rank pair (exact `QQ`)

```
baseline (132 facts, 316 atoms)              132 / 133   gap 1
STRICT sound  (boundary + first-adcs + pins) 179 / 180   gap 1
GENEROUS      (boundary + 127 bitval-adcs + pins)  270 / 271   gap 1
+ ALL 132 carries = 0 (UNSOUND)              275 / 275   closes
```

The **sound** combination does **not** enter the span in either basis (hi/lo or
product-atom: 179/180 and 195/196 respectively). Only the unsound
over-approximation that also zeroes the *live* `adds` carries closes. The exact
rank code is validated against the shipped in-span certificate: it reproduces
`montmul_system(4)` as `124 / 124`, matching the green Rust test
`the_montmul_product_reduction_telescope_is_an_integer_certificate`.

## 12.3 The exact new null direction

After adding the full requested sound set (generous), the target is short by
exactly one rank; the single basis witness with `E.z != 0` is

```
&(val sum_s235) - 2^64 * &(bitval carry_s235)        (carry_s235, sum_s235)
  E.z = -13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096
```

from the decoded terminal borrow fact 216
`-(2^64)*bitval(carry_s235) + sum_s235 = sum_s234 - 1`. This is a genuine
under-determination, not a dropped bound: within `0 <= carry_s235 <= 1` and
`0 <= sum_s235 < 2^64` the pair `(sum_s235, carry_s235)` ranges with `sum_s234`
free, so `E` is not forced. Pinning the witness (`carry_s235 = 0`) gives
`271 / 272` — still gap 1 — because the reduction's **top word `sum_s235`** then
stays free. So there is no finite set of *sound* linear facts (carry zeros,
pins, boundary, product bound) that closes this intermediate, and **no λ**
(rational or integral) exists. This is the deliverable per the brief.

## 12.4 Why this is the right stopping point (and the shipped close)

The shipped successful emissions close a **different intermediate** — the
Montgomery *recurrence* `2^f * t = a + m*q` — with
`ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
REAL_ARITH_TAC`; `DECARRY_RULE` (`src`/prelude `GEN_DECARRY_RULE`) pins each
carry by `BOUNDER_RULE` rational **interval** bounding, i.e. it derives
`carry = 0` from a bound like `carry < 1`, soundly, but for the recurrence goal,
not for the `st` subgoal built here. The current subgoal
`st` (`a*b + R*zl = accum`) is not that recurrence, and its linear span is short
by the terminal top-word row. No amount of *sound carry/pin/boundary facts*
supplies it. The honest next step (not started — this is the last mechanism for
the session) is to **re-express the target in the recurrence form the shipped
emissions prove**, not to add more sound facts to `st`.

## 12.5 Verdicts

* **n = 4: not settled** — the full sound combination is out of span (179/180
  strict, 270/271 generous), no λ; witness is the terminal borrow
  `sum_s235 − 2^64·bitval(carry_s235)`.
* **n = 5..9: not attempted.**
* **`arm.bignum_montmul_p256…CORE_CORRECT`: not attempted.**

Stop, per step 5.

## 12.6 Non-regression (verbatim)

No `src/`, `tools/` or `tests/` change, so the emitter bytes and answers are
unchanged. Re-run:

```
nonreg.py: total=30 diff=0  (madd ac6c4c0e…/169177 B; ARM demont partials
                            f9e95c24…/0dd3a816…/43e574f7…/eb8d0c4e…;
                            x86 p256_alt bd4904ba…; 6 ARM corpus demont;
                            18 x86 corpus demont)
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --lib linear_certificate             8 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0
sweep: schedule_reordering assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
sweep: instruction_substitution assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

## 12.7 Census

**Not refreshed** — no `src/**/*.rs` change. Identity remains `c816a5fd…`;
`evidence_lifecycle` green (25 passed).

## 12.8 Working tree after this round

```
 M research/receipts/xcii589-montmul-core.md
```

# Continuation 5 — the recurrence close, kernel-tested

Same branch/HEAD; no commit/push/tag, no subagent, no human proof. **1 sealed
capture** spent (budget 6). `free -g` before: 95 GB available. One HOL process,
`cap.sh --timeout 900 3G`; peak `sampled_group_peak_rss_kb` = **998 416 KB**
(≈ 1.0 G, under the 3 G cap; no 6 G run). Write set: this receipt plus
git-ignored `.bench/xcii589/{recur_n4.tactic,recur-n4a/**,recur-n4a.log,
recur-n4a/verdict.transcript}`. No `src/`, `tools/` or `tests/` change.

## 13.1 The close goal used (the recurrence, not `a·b + R·zl = accum`)

The answer (`recur_n4.tactic`) is the telescope preamble up to `REWRITE_TAC[PROD4]`,
followed directly by the shipped close
`ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
REAL_ARITH_TAC` (the same finish as the p256k1 demont). The `SUBGOAL_THEN` goal at
the close is:

```
&(a*b + 2^256 * bignum_of_wordlist[mullo_s172;mullo_s191;mullo_s208;mullo_s223]) =
&(2^256 * (val sum_s227 + 2^64·val sum_s228 + 2^128·val sum_s229
           + 2^192·val sum_s232 + 2^256·val sum_s235)
   + (2^64·(val mulhi_s173 + 2^64·val mulhi_s192 + 2^128·val mulhi_s209
            + 2^192·val mulhi_s224)
      + (val mullo_s173 + 2^64·val mullo_s192 + 2^128·val mullo_s209
         + 2^192·val mullo_s224)))
```

With `R = 2^256`, `C = 4294967305`, `p = 2^256 − C`, `t = R_low + 2^256·top`
(`R_low = sum_s227..232`, `top = sum_s235`), `q = bignum[mullo_s172…s223]` and
`C·q = 2^64·(mulhi…) + (mullo…)`, this is **exactly `R·t = a·b + p·q`**: it says
`a·b + R·q = R·t + C·q`, and since `p = R − C` the right side rearranges to
`R·t = a·b + p·q`. So the recurrence target is the same identity as the previous
round's `st` — the arrangement is correct.

## 13.2 Kernel verdict

`=FAIL` (adjudicator REFUSED, `kernel rc=0`, tactic exception). The transcript
(`.bench/xcii589/recur-n4a/verdict.transcript`) shows the symbolic execution of
all 256 steps and `PROD4` succeed; **`DECARRY_RULE` succeeds** (it rewrites the
accumulator facts to the `carry = (1/B^k)·…` form, including the correction
facts `carry_s240`, `carry_s242`, `bitval carry_s242 = …`); the failure is the
final **`REAL_ARITH_TAC`: `Failure("REAL_ARITH … : linear_ineqs: no
contradiction")`** on `DECARRY(facts) ⟹ close`. The residual goal is the original
`ensures … BIGNUM_MONTMUL_DEV_N4_CORRECT` (nothing closed).

## 13.3 Exact residual and why it fails where demont succeeds

The exact `QQ` rank of the captured system (validated: the same rank code
reproduces the shipped in-span certificate `montmul_system(4)` as `124/124`) is
out of span by one for this target in every *sound* fact set:

```
strict   (boundary + 36 first-adcs + 4 pins)   179 / 180   gap 1
generous (boundary + 127 bitval-adcs + 4 pins) 270 / 271   gap 1
```

So `DECARRY_RULE`+`REAL_ARITH` cannot close it, and the kernel confirms it. The
reason it fails **where the demont closes** is concrete:

1. `DECARRY_RULE` zeroes a carry only when `BOUNDER_RULE` bounds it below 1.
   For each `adds`/`adcs` carry `c = (A + carry − lo)/B`, the operands
   `A, carry, lo` are each **full words** in `[0, 2^64)`, so `BOUNDER_RULE`
   returns the interval `≈[−1, 2]`; it can **never** conclude `c < 1`, so it
   cannot zero these carries, and `REAL_ARITH` sees them as free `{0,1}` atoms.
   In the demont the folded operand is `< p < 2^64`, so its intermediates are
   tighter and `BOUNDER_RULE` *does* drive its carries below 1. In montmul the
   operands are the **full 128-bit products `x_i·y_j`** (up to `2^128`), so the
   intermediate carries genuinely range over `{0,1}` and are not
   linearly/boundably zero. This is the same structural gap the rank found (the
   terminal borrow / add-carry gauges); `DECARRY` does not bridge it.
2. The montmul goal additionally has the **one-shot correction** `z = t MOD p`
   (the branchless `select` on `top | carry`, plus the `S = R_low + C` add), which
   the demont fold does not have; discharging it needs the select/store
   semantics on top of the recurrence.

Therefore the recurrence arrangement does **not** settle, and per the brief this
stops. No benchmark target was touched.

## 13.4 Verdicts

* **n = 4: not settled** — the recurrence close `R·t = a·b + p·q` is out of span
  (kernel `REAL_ARITH` no contradiction; rank 179/180, 270/271).
* **n = 5..9: not attempted.**
* **`arm.bignum_montmul_p256…CORE_CORRECT`: not attempted.**

## 13.5 Non-regression (verbatim)

No `src/`, `tools/` or `tests/` change, so emitter bytes and answers are
unchanged. Re-run:

```
nonreg.py: total=30 diff=0  (madd ac6c4c0e…/169177 B; ARM demont partials
                            f9e95c24…/0dd3a816…/43e574f7…/eb8d0c4e…;
                            x86 p256_alt bd4904ba…; 6 ARM corpus demont;
                            18 x86 corpus demont)
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --lib linear_certificate             8 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0
sweep: schedule_reordering assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
sweep: instruction_substitution assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

## 13.6 Census

**Not refreshed** — no `src/**/*.rs` change. Identity remains `c816a5fd…`;
`evidence_lifecycle` green (25 passed).

## 13.7 Working tree after this round

```
 M research/receipts/xcii589-montmul-core.md
```

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentence "No commit or push." was true when written and is not the
current state; it is superseded by this appended record. Checked with `git log`
and `git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `4a529c8`
  ("T11.100.3: build the private montmul corpus and its integer certificate").
- The work described above was committed; the historical negative claim keeps its
  place (append-only).
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged.
