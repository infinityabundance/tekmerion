# XCII.588 — the x86 private-corpus quotient witness: wordlist expansion and the missing atom

Branch `staging`, starting HEAD `02683b8`, tree clean. No commit, push, branch
switch or tag was made. One subagent (this one) ran; no other agent was spawned.

Writes: this receipt and `.bench/xcii588/**` (git-ignored scratch). `src/`,
`tools/dev_corpus_mont.py`, `research/dev-corpus/**` and `tests/` were **not**
modified — no certificate closes, so there is nothing to wire. No benchmark
target was touched (private corpus only). No human proof was read.

## 0. Resource record

`free -g` before the work: `total 125 used 28 free 84 available 96` (≥ 3× the
3 G cap used for every run). No kernel capture was needed: **0 of 6** HOL
processes consumed. The rank analysis is exact `QQ` arithmetic in Python
(`.bench/xcii588/sf_rank.py`), and the emitter re-runs (below) ran under
`tools/cap.sh 8G`.

## 1. The decoded atom inventory (from the capture, not prose)

Source: the XCII.587 kernel capture transcript
`.bench/xcii587/capture-sf-n4b/verdict.transcript` — the sf n=4 routine stepped
`s1 … s72`, printed `PRODMODS=8`, and left the named identity as the single
residual. Its **84 hypotheses** decompose as:

* indices 0–31 — state/word-level (`read R9 s72 = sum_s65`, `read RIP …`,
  `a < p_dev_sfx_n4`, the `word_sub`/`word_zx` DECARRY rewrites, `~…` negations);
* indices 32–75 — **44 real-linear facts**: the borrow chain
  (`−B·carry + sum = …`), the `u = d + (d<<32)` carry facts
  (`B·carry + u = val(word_shl d 32) + d`), the two product pins per round
  (`B·mulhi + mullo = u·K`, `K ∈ {K1=2^64−2^32+1, K2=2^32−1}`), and the `adc`
  chain;
* indices 76–83 — **8 product-`MOD` facts** the close already derives
  (`val mullo = (val u · K) MOD 2^64`).

The target (the residual) is

```
2^256 · t = a + p_dev_sfx_n4 · q ,
t = sum_s64 + B·sum_s65 + B²·sum_s66 + B³·sum_s68 ,
a = x_0 + B·x_1 + B²·x_2 + B³·x_3 ,
q = sum_s7 + B·(sum_s23 + B·(sum_s39 + B·sum_s55))   (bignum_of_wordlist).
```

## 2. The wordlist-expansion question (rank pair, exact `QQ`)

The target writes `q` as `bignum_of_wordlist[…]` while the facts carry the
individual limbs. Tested both ways, 44 facts:

```
[E_before: q is ONE fresh atom Q]      facts=44  atoms=97  rank(A)=44  rank([A;E])=45  in_span=False
[E_after : q = Σ_i B^i·val(u_i)]        facts=44  atoms=96  rank(A)=44  rank([A;E])=45  in_span=False
```

**The wordlist expansion does not change the rank pair: 44/45 before and after.**
The gap is already present with the limbs, so `bignum_of_wordlist` is not the
missing atom.

Adding only decoder-computed rows:

```
[+ shift split]      facts=52  atoms=104  rank(A)=52  rank([A;E])=53  in_span=False
[+ product MOD facts] facts=52 atoms=104  rank(A)=52  rank([A;E])=53  in_span=False
[+ shift + MOD]      facts=60  atoms=112  rank(A)=60  rank([A;E])=61  in_span=False
```

The 8 product-`MOD` facts add **no** linear power (identifying
`mullo = (u·K) MOD B` just renames a fresh variable), and the exact shift split
adds rank but not the missing direction. **Every pair keeps gap 1.**

## 3. The exact missing atom row

Reducing `E0` by all 60 rows (44 linear + 8 MOD + 8 shift-split) leaves one
direction (exact integer coefficients; full trace in
`.bench/xcii588/sf_rank.out`):

```
val:sum_s68       +7268387242956068905…601628614656
val:sum_s66       +3940200619639447921…896627990306816
val:sum_s65       +2135987035920910082…2022086936576
val:sum_s64       +1157920892373161954…407913129639936
bit:carry_s55     +1340780792994259709…91138515451904
bit:carry_s39     +7268387242956068905…745741881344
bit:carry_s23     +3940200619639447921…985414749184
bit:carry_s7      +2135987035920910082…9152361954279424
val:x_3           −6277101735386680763…14034512896
val:x_2           −34028236692093846…8211456
val:x_1           −18446744073709551616
shi/slo:x_0:32    −4973232364097866421…519384330240  /  −4973232365255787313…407201808384
shi/slo:sum_s16:32 −9173994463960286046…17325717504  /  −9173994466096273082…35279996928
shi/slo:sum_s32:32 −1692303280103036413…012269810341322686464 / −1692303280497056475…662540176737435648
shi/slo:sum_s48:32 −3121748550315992231…01629992525824 / −3121748551042830955…75734407168
```

The direction is the **nonlinear product assembly**: the `mulx` high words
`mulhi = (u·K) DIV B` and the `(C·u)>>64` three-word carry chain. Those are the
`DIV` sides of the products, which the decoder computes but which are not linear
in `q`; treating `(u·K) DIV B` as a fresh variable (with the split equation
`u·K = B·((u·K) DIV B) + ((u·K) MOD B)`) is definitionally the existing product
pin, so it adds no rank. No further fact the decoder computes removes the gap —
this is a genuine named residual, not a missing wordlist or shift row.

New pair: **`rank(A)=60`, `rank([A;E0])=61`, gap 1** (base 44/45). No λ exists.

## 4. Per-round round-0 identity (also short)

Round 0 alone (10 decoded facts, `T0 = x_0 + B·x_1 + B²·x_2 + B³·x_3`,
`T1 = sum_s16 + B·sum_s17 + B²·sum_s18 + B³·sum_s20`, `q0 = sum_s7`):

```
facts=10  rank(A)=10  rank([A;E1])=11  in_span=False
residual (10 atoms): sum_s{16,17,18,20} + carry_s7 + shi/slo:x_0:32 − (x_1,x_2,x_3)
```

So even the round identity carries the same `u = d + (d<<32)`-carry / product
nonlinearity; unlike the multiplier fold's `B·f4 − f0` two-fact certificate, the
special-form bulk is not a linear consequence of its decoded atoms.

## 5. Outcome

* **No new mechanism was invented and no `src/` was changed.** The finder was run
  exactly as the brief asks; the wordlist expansion is not the gap; the rank is
  still short by 1 and the missing atom row is recorded above.
* The quotient-witness close is unchanged, so the 18 x86 corpus emissions are
  byte-identical to XCII.587 (verified, §6). The x86 sf path still reduces to the
  named identity and does not close.
* **Census: not refreshed.** `src/**` and the emitter source are unchanged, so
  `evidence_source_sha256` is unchanged; `cargo test --test evidence_lifecycle`
  stays green with the committed census (verified, §6).

## 6. Non-regression (verbatim)

Emission census tasks (debug emitter, current build):

```
x86 madd            ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  169177 B  MATCH
arm demont p256  partial f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638   1681 B  MATCH
arm demont p256k1 partial 0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40   5686 B  MATCH
arm demont sm2   partial 43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7   1680 B  MATCH
arm demont p521  partial eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7   6614 B  MATCH
x86 p256_alt             bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7   2054 B  MATCH
```

All **18 x86 corpus** emissions (old = XCII.587, new = this session; `.o`
unchanged, close unchanged) — **old == new, all MATCH**:

```
lg  n=4 1ed90f19…  adx n=4 c4f22d06…  sf n=4 450fe532…
lg  n=5 d270ca8c…  adx n=5 c6c33223…  sf n=5 fc4ab5ae…
lg  n=6 49c3f7e9…  adx n=6 68c536db…  sf n=6 8426154c…
lg  n=7 5aa5ecdd…  adx n=7 b86f3257…  sf n=7 6fb07c20…
lg  n=8 b2efd8e2…  adx n=8 583534da…  sf n=8 616961f3…
lg  n=9 7310beca…  adx n=9 c960cedb…  sf n=9 20eb7a59…
```

Tests / clippy:

```
cargo test --offline --lib arith                     349 passed; 0 failed
cargo test --offline --lib constructive_shape_tests   21 passed; 0 failed
cargo test --offline --test evidence_lifecycle         25 passed; 0 failed
cargo test --offline --test axis_a_ledger               7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings   rc=0 (Finished, no warnings)
```

## 7. Working tree

```
$ git --no-optional-locks status --short
?? research/receipts/xcii588-x86-witness.md
```

`.bench/xcii588/**` is git-ignored scratch: `sf_rank.py`, `sf_rank.out`,
`emit_all18.py`, and the 18 re-emitted answer files.

Exposure: private, generated corpus only (`p_dev_sfx_n4` and the sf family). No
benchmark target, sealed row, or coverage claim was touched.
