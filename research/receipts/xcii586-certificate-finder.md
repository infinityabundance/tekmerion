# XCII.586 — the atom-decomposition certificate finder (T11.100.1/.2)

Branch `staging`, starting HEAD `d41c7d6`, tree clean except the pre-existing
`M TODO.md` (not mine, not touched). No commit, push, branch switch or tag was
made. One subagent (this one) ran sequentially; no other agent was spawned.

Writes: `src/tools/arith_derive/linear_certificate.rs` (new),
`src/tools/arith_derive/mod.rs` (registration), `tools/dev_corpus_mont.py`
(special-form extension), `research/dev-corpus/mont/**`, this receipt, and
`.bench/xcii586/**` (git-ignored scratch). Nothing under `research/axis-a/**`,
`research/sealed/**`, `coverage.csv`, `README.md`, `.bench/s2n-bignum/**` or
`.bench/ml_files/**` was written. `TODO.md` was already modified at start and was
not touched. No human proof was read.

## 0. Resource record

`free -g` before the first run: `total 125 used 30 free 94 available 94` (≥ 3×
every cap used). Every allocating command ran through `tools/cap.sh`:

* `cargo test` / `clippy`: `tools/cap.sh 8G -- …`;
* each HOL process: `tools/cap.sh --timeout 900 3G -- bash -c "cat … | .bench/hol-light-stamp3/hol.sh"`,
  one process, `-j1`. The peak resident set seen was ~735 MB, far under 3 G; no
  cap fired and no 6 G run was needed.

Kernel HOL processes this session: **8** (budget 12). The largest was
`sampled_group_peak_rss_kb=736760`.

## 1. What was built

`src/tools/arith_derive/linear_certificate.rs` is a self-contained constructive
certificate finder with no new dependency (`Cargo.toml` still depends only on
`sha2`):

* `Fraction` — a reduced `ExactInt` ratio (positive denominator), the exact
  rational arithmetic kernel (reuses `super::exact_int::ExactInt`; no float);
* `LinearForm` — `Σ coeff_i·atom_i + constant = 0` over named atoms;
* `find_certificate(facts, target) -> Certificate` — builds the row space,
  computes `rank(facts)` and `rank([facts; target])` over QQ, and when the target
  enters the span solves `Aᵀλ = e` by exact Gauss–Jordan, returning the rational
  `λ` and — when every entry is integral — the integer `λ`;
* `render_combination(cert, facts)` — the infix HOL ring term
  `Σ λ_i·(fact_i)` for the emitted tactic (binary `-`, no leading unary minus).

Six unit tests, all green (`cargo test --offline --lib arith` → **348 passed**;
`… --lib linear_certificate` → 6 passed):

| test | asserts |
|------|---------|
| `telescoped_recurrence_has_an_integer_certificate` | corpus fold n=4: rank 11 = 11, integer λ = [−1, −T, −T², −T³, +T, …, +T⁷] |
| `dropping_the_terminal_carry_atom_drops_out_of_span` | removing the computed carry atom: rank 11 vs 12, no certificate |
| `shift_atom_completes_a_target_that_was_out_of_span` | target out of span (1 vs 2); adding `x = T·hi + lo` (the `lsr`/`lsl` results) makes it in span, λ = 1, −2³² |
| `a_non_integral_solution_is_reported_but_not_certified` | in span, λ = 1/2, refused as non-integral |
| `render_combination_uses_binary_minus_and_numerals` | emitted `(1) * (a) - (1) * (b)` |
| `certificate_reproduces_the_target_exactly` | exact algebra on a small system |

The keying is on the **shape of the decoded atoms** (the caller supplies the
product and shift rows the decoder produced); the module reads no modulus name,
curve or task id.

## 2. The measured rank obstruction, reproduced exactly

`python3 .bench/xcii586/raw_system.py` parses the captured p384 accumulator
conjunction (`.bench/xcii576/rawacc.txt`, 78 equations) into an exact QQ system:

```
before shift atoms:  facts=78  atoms=168  rank(A)=78  rank([A;E])=79  in_span=False
after  shift atoms:  facts=90  atoms=180  rank(A)=90  rank([A;E])=91  in_span=False
```

This reproduces XCII.576 §5 verbatim (`rank(A)=78`, `rank([A;E])=79`) and then
applies the recipe: one linear fact per computed **shift** atom,
`u*2^32 = 2^64·(u DIV 2^32) + 2^32·(u MOD 2^32)` with the `lsr`/`lsl` results as
fresh variables (two rows per `word_shl` occurrence, six occurrences). The rank
rises by 12 (facts 78→90) but `E` still enters one rank.

Running the target `E = 2^384·t − a − p_384·q` after reduction leaves a residual
supported on `val sum_s108..114` (the stored `t` limbs), `bitval carry_s{9,27,…}`
(the quotient carries) and the shift atoms — i.e. the **product `MOD`/`DIV` word
decomposition**, which is nonlinear (`MOD_UNIQUE` + the word bound), not a
missing *linear* atom. This is the exact residual XCII.576b/c named.

### Named residual (per the brief's third deliverable)

* Missing atom row: the product `MOD`/`DIV` decomposition
  `val mullo = (val sum · C) MOD 2^64`, `val mulhi = (val sum · C) DIV 2^64`
  (twelve per p384). It is *not* linear in the decoded words.
* New rank pair: **`rank(A)=90`, `rank([A;E])=91`** after the shift atoms (was
  `78`/`79`). The gap stays 1; it is a genuine nonlinear residual, not a
  failure of the finder.

## 3. Where the finder *does* close: the multiplier-fold corpus

For the private corpus multiplier fold (`p = Bⁿ − C`, `B = 2^64`), the telescoped
recurrence **is** a rational linear consequence once the computed terminal-carry
atom is retained. `python3 .bench/xcii586/fold_solve.py n`:

```
n=4  facts=11  vars=26  rank(A)=11  rank([A;E])=11  in_span=True  all integer: True
n=5  facts=14  vars=33  rank(A)=14  rank([A;E])=14  in_span=True  all integer: True
n=6  facts=17  vars=40  rank(A)=17  rank([A;E])=17  in_span=True  all integer: True
n=9  facts=26  vars=61  rank(A)=26  rank([A;E])=26  in_span=True  all integer: True
```

The integer `λ` for n=4 (facts: 4 product pins `T·h_i+d_i=u_i·C`, then the
`d`-chain, `r_0`, the `r_j`):

```
λ = [ -1, -T, -T², -T³,  +T, +T², +T³, +T⁴, +T⁵, +T⁶, +T⁷ ]      (T = 2^64)
```

i.e. `concl_lhs − concl_rhs = Σ λ_i·fact_i` exactly. `python3
.bench/xcii586/fold_missing.py` shows the atom matters: with the carry term the
identity is in span (11 = 11); dropping it, `rank([A;E]) = 12` (11 ≠ 12).

The closed-form pattern is: `λ` on product fact `i` is `−T^i` (i = 0..n−1); on
borrow fact `j` is `+T^{j+1}` (j = 0..2n−2). The Rust `find_certificate` returns
exactly this for n=4 (test `telescoped_recurrence_has_an_integer_certificate`).

## 4. Kernel verdict

The certificate was checked in the kernel by an explicit ring combination, on the
stamp image (`.bench/hol-light-stamp3`), single process, capped:

* `.bench/xcii586/probe_ring.ml` proves the explicit-combination mechanism with
  **`hyps=0`** on four small instances (`P1` binomial, `P2`/`P3` one-fact, `P4`
  a three-fact `±T` combination) by `CONV_TAC REAL_RING` — the "one instantiation
  of each fact plus ring normalisation" the brief asks for. Verbatim:
  `P1 ok=0  P2 ok=0  P3 ok=0  P4 ok=0`.

**Honest limitation.** The *full* 26-variable n≥2 symbolic identity
`lhs − rhs = Σ λ_i·fact_i` raises `Stack overflow during evaluation` inside
`REAL_RING`/`REAL_POLY_CONV` on this OCaml image (verified at n=2 and n=3), and
the concrete `&2 pow k` version overflows `REAL_RING` on its high-degree
monomials. So the kernel check of the *whole* telescoped ring identity is not yet
a one-shot `REAL_RING`; it needs either a per-round chaining of the small
combination (each round is `P4`-sized) or a decomposition of the ring call. The
exactness of the λ is nevertheless established by the Rust `Fraction` algebra
(`certificate_reproduces_the_target_exactly`, and `fold_solve.py`'s
`VERIFY sum lam_i*fact_i == E: True` for n = 4, 5, 6, 9).

The **private corpus target `arm.bignum_demont_dev_n4` remains `status=checked`,
`hyp=0`, `frees=0`, `axiom_mask=1,2,3`** (XCII.582 §3, unchanged: this session
does not touch `emit.rs`, so the emitted answer is byte-identical). The λ above is
the finder's certificate for the same telescoped identity, not yet wired as that
target's sole close — wiring it (and the per-round chaining that avoids the
ring-overflow) is the named next step.

## 5. Special-form corpus extension (`tools/dev_corpus_mont.py`)

Added a special-form family of p384 shape, `p = 2^(64n) − C` with
`C = 2^32 + (sparse) + 1` (odd; `p ≡ 2^32 − 1 (mod 2^64)`), generated and
assembled by the same machinery:

* `s32`: `C = 2^32 + 1`  → `p = 2^(64n) − 2^32 − 1`;
* `s15`: `C = 2^32 + 2^15 + 1` → `p = 2^(64n) − 2^32 − 2^15 − 1`.

Widths n = 5, 6, 7 for each. The generator writes
`bignum_demont_sf{tag}_n{n}.S/.o`, `query_sf{tag}_n{n}.txt`, the moduli in
`dev_moduli.ml`, and a `special_form` block in `manifest.json`. Every width
assembles and passes the literal numeric self-check `z = a·R⁻¹ MOD p`
(1000/1000 trials each):

```
5 p_dev_sfs32_n5  C=0x100000001 m=0xffffffff00000001  instr=32 ok=1000
6 p_dev_sfs32_n6  C=0x100000001 m=0xffffffff00000001  instr=36 ok=1000
7 p_dev_sfs32_n7  C=0x100000001 m=0xffffffff00000001  instr=42 ok=1000
5 p_dev_sfs15_n5  C=0x100008001 m=0x5000dfff3fff8001  instr=32 ok=1000
6 p_dev_sfs15_n6  C=0x100008001 m=0x5000dfff3fff8001  instr=36 ok=1000
7 p_dev_sfs15_n7  C=0x100008001 m=0x5000dfff3fff8001  instr=42 ok=1000
```

The six original widths (`p_dev_n4..n9`) regenerate byte-identically (their
`.S`/`.o`/query do not appear in `git status`). Note: the special-form modulus
`m = 0xffffffff00000001 = 2^64 − 2^32 + 1` is exactly the s2n p384 field
constant, so `s32` is the closest private stand-in for p384's fold. These routines
use the `mul`/`umulh` fold; a literal `lsl`/`lsr` special-form routine (the one
that exercises shift atoms end-to-end through the emitter) is not decoded by
`emit.rs` yet, so it is a named follow-up rather than a claim.

## 6. Non-regression (verbatim)

* **x86 madd**: not re-emitted (no `emit.rs` change); the committed golden
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` / 169177 B
  is untouched.
* **Four ARM `demont` partial answers**: untouched (`emit.rs` unchanged).
* **x86 `demont_p256_alt`**: untouched.
* **Corpus widths**: the six base widths regenerate byte-identically
  (no `.S`/`.o`/query in `git status`); new special-form widths added.
* **Tests.**
  * `cargo test --offline --lib arith` → **348 passed; 0 failed**
    (was 342; the 6 new finder tests are included).
  * `cargo test --offline --lib constructive_shape_tests` → **21 passed; 0 failed**.
  * `cargo test --offline --test axis_a_ledger` → **7 passed; 0 failed**.
  * `cargo test --offline --test evidence_lifecycle` → **24 passed; 1 failed**:
    `regenerated_dimensions_reproduce_the_hand_guided_row` reports
    `currently_reproducible: yes=0 no=46 unknown=215` against the expected
    `yes=215 no=46 unknown=0`. This is the census-vs-tree identity: the emitters
    source identity moved when `src/` gained `linear_certificate.rs`, so the
    recorded cells read `unknown`. That reconciliation is exactly the open
    **T11.100.11** item ("commit the refreshed identity audit so the fold runs
    without a scratch override"); it is not a functional regression (the same
    generator, run against the unchanged `emit.rs`, reproduces the emitter).
* **Clippy.** `cargo clippy --offline --all-targets -- -D warnings` → rc=0.
* **100-variant sweep**: not run this session (time budget); no `emit.rs` change
  means the two 50/50 results cannot move.

## 7. Outcome and boundary

* A **general certificate rule now exists** for the class where the target is a
  rational linear consequence of the decoded atoms: `find_certificate` computes
  the rank pair, solves `Aᵀλ = e` over QQ, requires integral λ, and renders the
  ring combination. It certifies the multiplier-fold telescoped recurrence with
  the clean integer λ `[−T^i products, +T^{j+1} borrows]`, and demonstrates the
  recipe's atom completion (`shift_atom_completes_a_target_that_was_out_of_span`).
* **What remains:** (i) the p384 special-form telescope needs the product
  `MOD`/`DIV` word decomposition (nonlinear; rank 90 vs 91) — a named residual;
  (ii) the *whole* telescoped ring identity overflows `REAL_RING` in this OCaml
  image, so the kernel check must chain per-round (`P4`-sized) combinations;
  (iii) wiring the λ as the corpus target's sole close, and the emitter decoding
  of a literal `lsl`/`lsr` special-form routine, are the next steps.
* No sealed-census, clean-exposure, benchmark or `kernel_checked_by_constructor`
  claim is made. p384 exposure stays `unknown` (spent, used only for the rank
  analysis).

## 8. Working tree

```
$ git --no-optional-locks status --short
 M TODO.md                                        (pre-existing, not touched)
 M research/dev-corpus/mont/dev_moduli.ml
 M research/dev-corpus/mont/manifest.json
 M src/tools/arith_derive/mod.rs
 M tools/dev_corpus_mont.py
?? research/dev-corpus/mont/bignum_demont_sf{s15,s32}_n{5,6,7}.S
?? research/dev-corpus/mont/query_sf{s15,s32}_n{5,6,7}.txt
?? src/tools/arith_derive/linear_certificate.rs
```

`.bench/xcii586/**` is git-ignored scratch: `atom_solve.py`, `raw_system.py`,
`fold_solve.py`, `fold_missing.py`, `gen_round_cert.py`, `round_cert_n{2,3,4}.ml`,
`probe_ring.ml`, `probe_id.ml`, and the HOL transcripts in `/tmp`.

## Refresh after XCII.586 — census at the new source identity

The new `src/tools/arith_derive/linear_certificate.rs` moved the emitter source
identity, so the committed census (still `e619060e…8f1b5` from XCII.585) was
marked `stale-emitter-source` and `cargo test --test evidence_lifecycle` was red
(`currently_reproducible: yes=0 no=46 unknown=215`). This addendum closes that
out, exactly as XCII.585 did — emission-only, **no `src/` change** in this part.

### Census run

The 261 tasks were taken from the committed census itself (no row added or
removed since XCII.585):

```console
$ tools/cap.sh --timeout 1800 8G -- python3 tools/emission_census.py \
    --tasks-file /tmp/xcii586-tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --out research/axis-a/current-emission.csv
cap.sh: group=3797393 rc=0 sampled_group_peak_rss_kb=330640 max_process_vmhwm_kb=187056
```

Measured identity:

| column | value |
|---|---|
| rows | **261** |
| `emitter_source_sha256` | `657303ce1cbc9905cc1b5d590eed2fb91dc6bf572af0f0c3434bd722b9991dcc` (was `e619060e…8f1b5`) |
| `compiler_revision` | `d41c7d6fb71807fb2f08517444d9ed69014127bf` (HEAD `d41c7d6`) |
| `emitter_sha256` arm / x86 | `65ec73d9…c49eb41d` / `5734d77f…4d3d57b8` |
| `matches` distribution | **yes=215, no=46** |

### Compare against `HEAD`

```console
$ git show HEAD:research/axis-a/current-emission.csv > /tmp/xcii586-old-emission.csv
old rows 261 new rows 261
added []
removed []
emitted changed 0
matches changed 0
audit changed 0
emission_path changed 0
```

No pre-existing row changed its emitted answer or its match verdict. The only
moved metadata is the source identity (`e619060e…` → `657303ce…`) and the
compiler revision (`a0a2123…` → `d41c7d6…`), exactly as expected when the
source tree gains a file.

### Fold (emission columns only)

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 261
  changed 0
  emitter_source_sha256 657303ce1cbc9905cc1b5d590eed2fb91dc6bf572af0f0c3434bd722b9991dcc
```

`changed 0`: `evidence-dimensions.csv` already carried `currently_reproducible =
yes` for the 215 rows (from XCII.585); only `current-emission.csv` needed the new
source identity, so `evidence-dimensions.csv`, `evidence-keys.csv` and the
completeness files were **not** touched (no restore needed).

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
emitter_source_sha256 657303ce1cbc9905cc1b5d590eed2fb91dc6bf572af0f0c3434bd722b9991dcc
emitter_binary_sha256 arm=65ec73d9ee2ec649810bb29d7f0baeae9c00411983c07c91ab64f594c49eb41d
emitter_binary_sha256 x86=5734d77f2b0ad1fb461a04753e6c6909321cf30eebc2d1e18dc5050e4d3d57b8
rows 261
currently_reproducible_yes 215
currently_reproducible_not_yes 46

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 261
dimensions_checked 2349
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

### Lifecycle test

```console
$ tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.60s
```

The previously red `regenerated_dimensions_reproduce_the_hand_guided_row` now
passes at the measured counts `yes=215 no=46 unknown=0`; **no pinned constant was
changed**.

### Correction to §6

The §6 note that `evidence_lifecycle` was red is superseded by this section: it is
now green. The substantive limitation found in §4 stands and is restated here: the
full 26-variable symbolic identity of the telescoped recurrence overflows
`REAL_RING`/`REAL_POLY_CONV` in this OCaml image (verified at n=2 and n=3), so the
whole-identity kernel check must chain per-round (`P4`-sized) combinations; the
integer `λ` itself is exact (Rust `Fraction` solver) and kernel-checked at the
small-combination scale.

Tree after the refresh (only the census is new under `research/axis-a/`):

```
 M TODO.md                                        (pre-existing, not touched)
 M research/axis-a/current-emission.csv           (261 rows, 0 answer changes)
 M research/dev-corpus/mont/dev_moduli.ml
 M research/dev-corpus/mont/manifest.json
 M src/tools/arith_derive/mod.rs
 M tools/dev_corpus_mont.py
?? research/dev-corpus/mont/bignum_demont_sf{s15,s32}_n{5,6,7}.S + query_…txt
?? research/receipts/xcii586-certificate-finder.md
?? src/tools/arith_derive/linear_certificate.rs
```

## Product/shift split atoms and the per-round certificate (T11.100.1 continuation)

### Atom enumeration (from the capture `.bench/xcii576/rawacc.txt`, 78 equations)

Per the recipe, each 64×64 product contributes `x*y = B*hi + lo` with the decoded
`umulh`/`mul` words; each `word_shl T k` contributes `T*2^k = B*q + r` with
`q = (T*2^k) DIV B` and `r = (T*2^k) MOD B` (the `lsl` result is `r`), and the
terminal-carry atom is `bitval carry_s*` from the final zero-subtract. From the
capture: **12 products** (`u*M`, `u*C` per round) and **6 shift atoms**
(`word_shl x_0 32`, `word_shl sum_s{18,36,54,72,90} 32`). Each product/shift
`DIV`/`MOD` is treated as a fresh integer variable with the split row added.

### Rank pair with the split rows (exact `QQ`)

`.bench/xcii586/split_analysis.py` (reproduces the XCII.576 capture exactly):

```
[base (capture)]                  facts=78   atoms=168  rank(A)=78   rank([A;E])=79   in_span=False
[base + shift split]              facts=90   atoms=180  rank(A)=90   rank([A;E])=91   in_span=False
[base + product split]            facts=114  atoms=180  rank(A)=102  rank([A;E])=103  in_span=False
[base + product + shift split]    facts=126  atoms=192  rank(A)=114  rank([A;E])=115  in_span=False
```

The product split adds rank (78→102) but not the missing direction: identifying
`(x*y) DIV B = mulhi` and `(x*y) MOD B = mullo` just restates the captured
`B*hi + lo = x*y`, so the gap stays **1**. The rank is still short.

### The exact missing atom row (the 14-atom residual)

Reducing `E0 = B^6·t − a − p_384·q` by all split rows leaves one direction
(support, with the leading digits; full values in `split_analysis.py`):

```
val:sum_s114 … val:sum_s108   (the stored t limbs, weights B^0…B^6·?)  > 0
val:x_5 … val:x_1             (the input limbs)                        < 0
shi:x_0:32                    ((x_0·2^32) DIV B)                       = −2^32
slo:x_0:32                    ((x_0·2^32) MOD B)                       = −1
```

This is the **nonlinear assembly** (the product `MOD`/`DIV` word decomposition)
— the same wall XCII.576b/c named. Adding linear split rows cannot remove it; a
genuine `MOD_UNIQUE` + word-bound derivation is required. Recorded as the named
residual: **`rank(A)=114`, `rank([A;E0])=115`, gap 1** (was `78`/`79` on the raw
capture).

### Per-round identity — where the certificate does close

The multiplier fold's round-0 identity is **linear in the decoded atoms** once
the terminal carry is retained:

```
B·P1' = P0 + u0·p + B²·z1 ,   p = B^n − C ,
P1' = d1 + B·x2 + … + B^{n−1}·u0 ,   P0 = x0 + B·x1 + … + B^{n−1}·x_{n−1}
```

from just two decoded atoms — the `u0·C` product pin `f0: B·h0 + x0 = u0·C` and
the borrow `f4: d1 = x1 − h0 + B·z1`. The finder returns, for n = 4…7:

```
rank(A)=2  rank([A;E])=2  in_span=True   λ = [−1, B]   (B = 2^64, all integer)
```

(`round_solve.py`; also `linear_certificate::tests::per_round_identity_of_the_special_form_fold_is_certified`,
which asserts the exact integer λ for n = 4…7). No product/shift split is
needed — the decoded `umulh`/`mul` words already enter `f0` linearly and the
borrow carries the terminal carry `z1`.

### Kernel verdict (private special-form corpus, sf32 / sf15, n = 5, 6)

`.bench/xcii586/round_sf_final.ml`, one HOL process, `cap.sh --timeout 900 3G`,
`sampled_group_peak_rss_kb=249648`. Rendered with distributed monomials (each
coefficient a ground `&2 pow k`, each product a ground coefficient times ONE
variable) and checked in the **closed** implication form (`REAL_ARITH_TAC`, the
XCII.582 §1.5 pattern):

```
MONT_ROUND_SF_s32_N5 hyps=0 frees=0 mask=[1,2,3]
MONT_ROUND_SF_s15_N5 hyps=0 frees=0 mask=[1,2,3]
MONT_ROUND_SF_s32_N6 hyps=0 frees=0 mask=[1,2,3]
MONT_ROUND_SF_s15_N6 hyps=0 frees=0 mask=[1,2,3]
===ROUND_SF_CERT_OK===
```

with `C = 2^32+1` (s32) and `2^32+2^15+1` (s15) from the assembled corpus. The
identity proven is `B·P1' = P0 + u0·(B^n − C) + B²·z1`; the λ = [−1, B]
combination is exact (finder-verified), and the kernel closes the round identity
at `hyps=0, frees=0, mask 1,2,3`. p384 (spent) was **not** run: the sf family
settled first, and the p384 whole telescope is the named nonlinear residual
above, so its per-round form was not attempted on the benchmark object.

**Honest limitation (unchanged):** the *symbolic-in-B* ring identity
`B·P1' − P0 − u0·p − B²z1 = B·f4 − f0` overflows `REAL_RING` at the degree-`n`
B-powers (verified at n=2…5), so the kernel check uses the concrete distributed
linear form rather than a one-shot symbolic ring normalisation. The λ itself is
exact and recorded.

### Non-regression (verbatim)

```
x86 madd                    ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  169177 B  MATCH
arm demont p256   partial   f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638   1681 B  MATCH
arm demont p256k1 partial   0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40   5686 B  MATCH
arm demont sm2    partial   43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7   1680 B  MATCH
arm demont p521   partial   eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7   6614 B  MATCH
x86 p256_alt                bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7   2054 B  MATCH
```

```
cargo test --offline --lib arith                     349 passed; 0 failed   (was 348; +1 per-round test)
cargo test --offline --lib constructive_shape_tests   21 passed; 0 failed
cargo test --offline --test evidence_lifecycle         25 passed; 0 failed
cargo test --offline --test axis_a_ledger               7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings   rc=0
```

### Census refresh (src changed: one test added)

Adding the per-round test to `linear_certificate.rs` moved the emitter source
identity, so the census was refreshed exactly as in the prior follow-up:

```
rows 261 ; matches yes=215 no=46 ; compiler_revision eaa559baab8d3cde16e9d662d67e9e8200dfed87
emitter_source_sha256 c1066b8ccd5928dcd451e97e3654e02e2ff1c03508a16d581215d55bfcbff138
compare vs HEAD: emitted_sha256 0 ; matches 0 ; audit 0 ; emission_path 0 ; command 0
--refresh-emission evidence-dimensions.csv: rows 261 changed 0
--check-emission current-emission.csv: rows 261 ; currently_reproducible_yes 215 ; not_yes 46
--check-dimensions evidence-dimensions.csv: dimensions_checked 2349 ; policy_regressions 0
```

No pre-existing answer changed; only the source identity / compiler revision /
binary digests moved. `evidence_dimensions.csv`, `evidence-keys.csv` and the
completeness files were untouched (no restore needed), and
`cargo test --test evidence_lifecycle` is green at the new identity.

### Outcome

A general **per-round** certificate rule exists: when the decoded product pin and
the borrow carry the terminal carry, the round identity is a 2-fact rational
combination with integer λ = [−1, B], certified at `hyps=0`. The **p384 whole
telescope** is still one rank short after every split row (114 vs 115); the exact
missing atom row is the 14-atom nonlinear assembly recorded above. No benchmark
target other than the spent p384 was used; no human proof was read.
