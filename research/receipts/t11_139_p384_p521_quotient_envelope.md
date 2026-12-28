# T11.139.38 Stage A — P384/P521 CMUL obstruction and general quotient-error envelope recovery

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, revision
  `f05d433b66d0bc0a7ba943363f55ad9f1bce03ff`.
- **Status:** Stage-A diagnosis/design draft; no git write operation was
  performed. The two pre-existing scratch files named in the brief were not
  read or modified. No production source, tool, test, sealed manifest,
  coverage/admission ledger, `TODO.md`, `README.md`, `CHANGELOG.md`, decision
  record or historical receipt was modified.
- **Scope:** Stage A only: exact residual-system dumps for `p384_alt` and
  `p521_alt` (with `p256`/`p256_alt` baselines), exact rational and modular
  span analysis, bounded certificate probes and scratch dry-runs, obstruction
  classification, general quotient-error-envelope derivation, and the proposed
  Stage-B kernel lemmas, shape recognition, tests and transfer targets.
- **Measurement directory:**
  `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/`
  (113 files; largest blob 855,787 bytes; total 7,030,126 bytes; every blob is
  below 8,388,608 bytes).

## 0. Anchors and execution conditions

Anchors before work (verbatim):

```text
$ sha256sum research/sealed/frozen.json tools/bridge_cmul.ml
ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6  research/sealed/frozen.json
57655a1d87a42a763f8e5b8ad905338f7856c4bbd23cb9b279f8d4af10e0ca59  tools/bridge_cmul.ml
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

Anchors after work (same values; verified at the end of this Stage-A run):

```text
ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6  research/sealed/frozen.json
57655a1d87a42a763f8e5b8ad905338f7856c4bbd23cb9b279f8d4af10e0ca59  tools/bridge_cmul.ml
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

Resource state before the first run and before every heavy run is recorded in
`free_before_*.txt` under the measurement directory. Every recorded run shows
`available` 63–64 GiB and `Swap` 0 used. All HOL Light captures ran one at a
time through
`tools/cap.sh --timeout 900 2G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh ...`
with `tools/python_free_launch.sh -- ...` around the shell command; no two heavy
commands ran concurrently. No Python command or `.py` edit was used; all
numeric analysis used Perl `Math::BigInt`/`Math::BigRat` or `Math::BigInt`-only
fraction-free elimination. The capture driver compiled and ran the preserved
`tools/tomont_memory_probe.ml` and each scratch tactic under the 2 GiB cap.
The largest measured capture peak in these runs was `max_process_vmhwm_kb=473352`
(≈0.45 GiB), well below the 2 GiB cap.

The instrumentation patches were applied only to scratch copies under
`.bench/t11_139_38/` derived from the saved emitted tactics in
`research/receipts/t11_139_shld_sbb_mask_measurements/`; repository
`tools/bridge_cmul.ml` was never edited. The patch scripts are
`instrument_tactic.pl`, `instrument_probes.pl` and `instrument_dryrun.pl` in the
measurement directory.

## 1. Summary

1. The two obstruction states are **not equivalent**, despite both showing
   `count=4` bad residual atoms. `p384_alt` has 42 rows and its quotient
   candidate `&(val sum_s30)` is already returned by
   `cmr_q_quotient_candidates` (two signs); `p521_alt` has 43 rows and
   `cmr_q_quotient_candidates` returns **0** candidates.
2. The omitted constant term was captured from the scratch dump:
   - `p384_alt`: `c = -18446744073709551616 = -2^64`;
   - `p521_alt`: `c = 2^521 - 2^576 = -(2^55 - 1) * 2^521`
     (`c_div_p = -36028797018963968`, `c_mod_p = p - (2^55 - 1)`).
3. The exact identity `target - residual ∈ span_Q(rows)` verifies with
   fraction-free exact elimination for all four systems, and the exact
   reduction of `target` against the rational row basis reproduces the parsed
   residual constant and terms. The `Q` row ranks are `p384_alt=40`,
   `p521_alt=43`, `p256=29`, `p256_alt=35`.
4. Modular row-span results (`Math::BigInt` over `Z/pZ`) are:
   - all four base row sets: **NO**;
   - `p384_alt`: **YES** (`rank=43`) exactly with
     `carry_s63=0`, `carry_s30=0`, `carry_s51+carry_s45=1`; the two complete
     assignments that give **YES** are `(c63=0,c30=0,c51=0,c45=1)` and
     `(c63=0,c30=0,c51=1,c45=0)`;
   - `p521_alt`: **YES** (`rank=47`) only with the two full branch endpoint
     sets: `(c60=0,c77=0,u45=0,u77=2^55-1)` or
     `(c60=1,c77=1,u45=0,u77=0)`;
   - `p256` and `p256_alt`: base **NO**; the positive and negative branch
     endpoint sets give **YES** (`rank=36` and `rank=43` respectively).
5. Bounded kernel-certificate probes at refusal, and scratch dry-runs that add
   provable intermediate obligations, locate the actual blockers:
   - `p384_alt`: `carry_s30=0` and `carry_s51+carry_s45=1` each have an exact
     linear certificate, and the `q_mulhi_s27_plus1` envelope has
     `r_ge=OK`, `r_lt=OK`. Nevertheless `q_sum_s30_r_lt` fails with
     `CMR_CERT_NOMATCH`. Adding `carry_s30=0` and `carry_s51+carry_s45=1`
     makes the `q_sum_s30` envelope pass, after which the negative branch
     fails at `cmr_q_final_neg` (220 assumptions) with only `carry_s29=0`
     forced. `carry_s63=0` and individual `c51`/`c45` endpoints fail even
     with the full 217-assumption context.
   - `p521_alt`: `u45=0`, `sum_s45<=511`, `mulhi_s42<=510` and
     `mulhi_s42<=511` all have exact certificates; `c60=0/1`, `c77=0/1`,
     `u77=0/max` fail unguarded. Adding `u45=0`, `mulhi_s42<=510` and
     `sum_s45<=511`, and injecting the structurally recovered folded-join
     candidate `H+1` where
     `H = &(val (word_subword (word_join sum_s45 sum_s44) (9,64)))`, makes its
     envelope pass and reaches branch forcing; the negative branch forces
     `carry_s77=0` and `word_ushr sum_s77 9 = 36028797018963967`, then fails
     at `cmr_q_final_neg` (258 assumptions), missing the remaining branch
     endpoint (`carry_s60=0` and the word-wrap endpoint relation).
6. Obstruction classification:
   - `p384_alt`: **insufficient elimination / certificate composition**,
     together with **failure to connect the product/guard bound and the
     correction-mask relation to the machine carry atoms**. The quotient
     relation exists and the envelope is mathematically valid; a staged
     derivation of existing certificates plus binary correction-complement
     reasoning is what is missing.
   - `p521_alt`: **missing quotient relation recognition** (0 candidates;
     the folded high part is a shifted `word_subword(word_join ...)` atom and
     its rounded quotient is `H+1`), plus **unsupported envelope / word-width
     semantics** for the conditional wrap term in row 11 and the two-branch
     high-word mask, plus missing binary branch endpoints.
   - `p256`/`p256_alt` succeed because the three-atom product rows with the
     modulus limb constants yield `q_atom = sum_s18` / `sum_s28` directly, the
     `[-p,p)` envelope has direct linear certificates, and the sign split
     drives endpoint forcing to the final identities.
7. Stage B design is stated in sections 7–9: generic recovered quotient /
   envelope derivation, four envelope-class-to-correction mappings, exact
   proposed zero-hypothesis kernel lemmas, shape-based recognition rules,
   staged certificate closure using the existing exact machinery without
   increasing split or guard limits, and tests/fixtures/transfer targets.

## 2. Exact dumped residual systems

The scratch instrumentation printed decoded rows `(th, form)` as integer
equations, target form, free atoms, full residual `(xs, c)`, bad atoms with
bounds, forced atoms, every table bound and `extra_facts`. Continuation lines
of HOL pretty-printed terms are joined by the parser; the canonical files are
`p384_alt_system.txt`, `p521_alt_system.txt`, `p256_system.txt`,
`p256_alt_system.txt`, the `*_rows.tsv` files and the compact listings
`*_rows_compact.txt`. The refusal exception lines in the new captures are
byte-identical to the saved T11.139.20 refusal lines.

Note on row counts: `TODO.md` line 1052 says "36/39 rows"; the current measured
forced-closure states are **42 rows for p384_alt** (38 decoded base rows + 4
forced carry-zero rows) and **43 rows for p521_alt** (35 decoded base rows + 8
forced carry-zero rows). The measured refusal lines themselves show `rows=42`
and `rows=43`.

### 2.1 `p384_alt` (42 rows, 81 atoms, 6 residual atoms, 4 bad atoms)

The modulus is `p_384 = 2^384 - 2^128 - 2^96 + 2^32 - 1`
(`39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319`).
`delta = 2^384 - p_384 = 340282367000166625977638945021017194497`.

Residual equation (verbatim from `p384_alt_residual_compact.txt`; constant first):

```text
const = -18446744073709551616
39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319 * &(val mulhi_s27)
-39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816 * &(bitval carry_s63)
18446744073709551616 * &(bitval carry_s51)
39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258956448605680682663935 * &(bitval carry_s45)
6277101736848182401166692341332123086322820870600132657152 * &(bitval carry_s30)
39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319 * &(bitval carry_s29)
```

Exact coefficient identities verified by `check_arith.pl` and
`analyze_residual.pl`:

- `coeff(&(val mulhi_s27)) = p_384` and `coeff(&(bitval carry_s29)) = p_384`;
- `coeff(&(bitval carry_s63)) = -2^384`;
- `coeff(&(bitval carry_s51)) = 2^64`;
- `coeff(&(bitval carry_s45)) = p_384 + 2^64`;
- `coeff(&(bitval carry_s30)) = 2^64 * (2^384 - p_384) = 2^192 + 2^160 - 2^96 + 2^64`;
- constant `c = -2^64`.

Reduced modulo `p_384`:

```text
2^64*(carry_s51 + carry_s45 - 1) + delta*(2^64*carry_s30 - carry_s63)
```

which for bit-valued `c63,c30,c51,c45` has exact magnitude far below `p_384`,
so the modular condition is the exact integer equation. Its zero solutions are
`(c63=0,c30=0,c51=0,c45=1)` and `(c63=0,c30=0,c51=1,c45=0)`, i.e.
`c63=0`, `c30=0`, `c51+c45=1`.

Bad atoms and bounds:

```text
&(bitval carry_s63)   coeff=-39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816 lo=0 hi=1
&(bitval carry_s51)   coeff=18446744073709551616 lo=0 hi=1
&(bitval carry_s45)   coeff=39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258956448605680682663935 lo=0 hi=1
&(bitval carry_s30)   coeff=6277101736848182401166692341332123086322820870600132657152 lo=0 hi=1
```

Forced atoms (from `p384_alt_forced.tsv`): `carry_s10=0`, `carry_s15=0`,
`carry_s20=0`, `carry_s24=0`. Free atoms: `&(val a_0)` … `&(val a_5)`, each
`0..18446744073709551615`.

Key rows (exact from `p384_alt_system.txt`; the full 42-row set is in that
file and `p384_alt_rows.tsv`):

```text
ROW 0  const=0  TH=-- 2^64 * &(bitval carry_s63) + &(val sum_s63) = &(val sum_s45) - &0 - &(bitval carry_s61)
ROW 6  const=0  TH=-- 2^64 * &(bitval carry_s51) + &(val sum_s51) = &0 - &(val (word_and (word 4294967295) (word_not (word_neg (word (bitval carry_s45))))))
ROW 7  const=0  TH=2^64 * &(bitval carry_s45) + &(val sum_s45) = &(val sum_s29) + &(bitval carry_s44)
ROW 12 const=0  TH=2^64 * &(val mulhi_s40) + &(val mullo_s40) = &(val sum_s30) * &4294967295
ROW 13 const=0  TH=2^64 * &(bitval carry_s35) + &(val sum_s35) = &(val sum_s14) + &(val sum_s30) + &(bitval carry_s34)
ROW 16 const=0  TH=2^64 * &(val mulhi_s32) + &(val mullo_s32) = &18446744069414584321 * &(val sum_s30)
ROW 17 const=-1 TH=2^64 * &(bitval carry_s30) + &(val sum_s30) = &1 + &(val mulhi_s27) + &(bitval carry_s29)
ROW 28 const=-9223372036854775807 TH=&(val (word_ushr (word_not (word_neg (word (bitval carry_s45)))) 1)) = &9223372036854775807 * (&1 - &(bitval carry_s45))
ROW 29 const=-1 TH=&(val (word_subword (word_not (word_neg (word (bitval carry_s45)))) (0,1))) = &1 * (&1 - &(bitval carry_s45))
ROW 34 const=-18446744073709551615 TH=&(val (word_not (word_neg (word (bitval carry_s45))))) = &18446744073709551615 * (&1 - &(bitval carry_s45))
ROW 35 const=0  TH=&(val (word_not (word_neg (word (bitval carry_s45))))) = 2^32 * &(val (word_ushr (word_not (word_neg (word (bitval carry_s45)))) 32)) + &(val (word_subword (word_not (word_neg (word (bitval carry_s45)))) (0,32)))
ROW 36 const=0  TH=&(val (word_and (word 4294967295) (word_not (word_neg (word (bitval carry_s45)))))) = &(val (word_subword (word_not (word_neg (word (bitval carry_s45)))) (0,32)))
ROW 37 const=0  TH=&(val (word_neg (word_neg (word (bitval carry_s35))))) = &(bitval carry_s35)
ROW 38..41 const=0 TH=&(bitval carry_s10)=&0, &(bitval carry_s15)=&0, &(bitval carry_s20)=&0, &(bitval carry_s24)=&0
```

Rows 12 and 16 are the machine reduction-stage product rows for the quotient
word `sum_s30`: the constants `4294967295 = 2^32-1` and
`18446744069414584321 = 2^64 - 2^32 + 1` are the two nonzero limb patterns of
`p_384`. Row 17 is the quotient-accumulator relation
`2^64*c30 + sum_s30 = 1 + mulhi_s27 + c29`, i.e.
`sum_s30 = 1 + mulhi_s27 + c29 - 2^64*c30`. Rows 28–36 are the exact word-op
semantics of the SBB/NOT-style mask word
`word_not(word_neg(word(bitval carry_s45))) = (2^64-1)*(1-carry_s45)` and its
32/1-bit splits.

### 2.2 `p521_alt` (43 rows, 95 atoms, 7 residual atoms, 4 bad atoms)

The modulus is `p_521 = 2^521 - 1`
(`6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057151`).

Residual equation (verbatim from `p521_alt_residual_compact.txt`):

```text
const = -247330401473104527195704860889037475053230550019818622644627755949591815712068407984773217663586992867038030764561584362055053642825893172845558155385249355342578481033641984
247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167880577975129735168 * &(val mulhi_s42)
-1 * &(bitval carry_s60)
6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057151 * &(val (word_ushr sum_s44 9))
18446744073709551616 * &(val (word_ushr sum_s45 9))
247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167880577975129735168 * &(bitval carry_s44)
6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057152 * &(val (word_ushr sum_s77 9))
247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136 * &(bitval carry_s77)
```

Exact coefficient identities verified by `check_arith.pl` and
`analyze_residual.pl`:

- `coeff(&(val mulhi_s42)) = 247330...735168 = 2^55 * p_521 = 2^576 - 2^55`;
- `coeff(&(bitval carry_s44)) = 2^55 * p_521`;
- `coeff(&(val (word_ushr sum_s44 9))) = p_521`;
- `coeff(&(val (word_ushr sum_s45 9))) = 2^64`;
- `coeff(&(val (word_ushr sum_s77 9))) = 2^521 = p_521 + 1`;
- `coeff(&(bitval carry_s77)) = 247330...699136 = 2^576`;
- `c = 2^521 - 2^576 = -(2^55 - 1)*2^521`;
- `c_div_p = -36028797018963968 = -2^55`;
- `c_mod_p = p_521 - (2^55 - 1)`.

Reduced modulo `p_521` the residual is

```text
2^64*u45 + u77 + 2^55*(c77 - 1) + (1 - c60)     (mod p_521)
```

where `u45 = &(val (word_ushr sum_s45 9))`,
`u77 = &(val (word_ushr sum_s77 9))`. The value has magnitude far below
`p_521`, and its zero assignments under `0<=u45,u77<=2^55-1` are exactly
`(c60=0,c77=0,u45=0,u77=2^55-1)` and
`(c60=1,c77=1,u45=0,u77=0)`. Substituting either branch into the full residual
gives an exact nonnegative multiple of `p_521`:

```text
branch_hi: p_521 * (2^55*mulhi_s42 + 2^55*carry_s44 + ushr44)
branch_lo: p_521 * (2^55*mulhi_s42 + 2^55*carry_s44 + ushr44 + 1)
```

where `ushr44 = &(val (word_ushr sum_s44 9))`.

Bad atoms and bounds:

```text
&(bitval carry_s60)          coeff=-1 lo=0 hi=1
&(val (word_ushr sum_s45 9)) coeff=18446744073709551616 lo=0 hi=36028797018963967
&(val (word_ushr sum_s77 9)) coeff=686479...5057152 lo=0 hi=36028797018963967
&(bitval carry_s77)          coeff=247330...699136 lo=0 hi=1
```

Forced atoms: `carry_s10=0`, `carry_s15=0`, `carry_s20=0`, `carry_s25=0`,
`carry_s30=0`, `carry_s35=0`, `carry_s41=0`, `carry_s45=0`. Free atoms:
`&(val a_0)` … `&(val a_7)` with `0..18446744073709551615`, and `&(val a_8)`
with `0..511`.

Key rows (exact from `p521_alt_system.txt`; full 43-row set in that file and
`p521_alt_rows.tsv`):

```text
ROW 0  const=0 TH=2^64 * &(bitval carry_s77) + &(val sum_s77) = &(val (word_or sum_s44 (word 18446744073709551104))) + &(bitval carry_s75)
ROW 7  const=0 TH=2^64 * &(bitval carry_s63) + &(val sum_s63) = &(val sum_s9) + &(bitval carry_s61)
ROW 8  const=0 TH=2^64 * &(bitval carry_s61) + &(val sum_s61) = &(val mullo_s3) + &(val (word_subword (word_join sum_s45 sum_s44) (9,64))) + &(bitval carry_s60)
ROW 9  const=0 TH=2^64 * &(bitval carry_s60) + &(val sum_s60) = &(val (word_or sum_s44 (word 18446744073709551104))) + &(bitval carry_s58)
ROW 10 const=0 TH=2^64 * &(bitval carry_s58) + &(val sum_s58) = &(val (word_and (word_and (word_and (word_and (word_and (word_and sum_s9 sum_s14) sum_s19) sum_s24) sum_s29) sum_s34) sum_s38)) + &(bitval carry_s56)
ROW 11 const=0 TH=2^64 * &(bitval carry_s56) + &(val sum_s56) = (if &(val (word_subword (word_join sum_s45 sum_s44) (9,64))) + &1 < &18446744073709551616 then &(val (word_subword (word_join sum_s45 sum_s44) (9,64))) + &1 else (&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) + &1) - &18446744073709551616) + &(val mullo_s3)
ROW 12 const=0 TH=2^64 * &(bitval carry_s45) + &(val sum_s45) = &(val mulhi_s42) + &(bitval carry_s44)
ROW 13 const=0 TH=2^64 * &(bitval carry_s44) + &(val sum_s44) = &(val sum_s41) + &(val mullo_s42)
ROW 29 const=0 TH=&(val sum_s45) = &512 * &(val (word_ushr sum_s45 9)) + &(val (word_subword sum_s45 (0,9)))
ROW 30 const=0 TH=&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) = &36028797018963968 * &(val (word_subword sum_s45 (0,9))) + &(val (word_ushr sum_s44 9))
ROW 31 const=0 TH=&(val sum_s44) = &512 * &(val (word_ushr sum_s44 9)) + &(val (word_subword sum_s44 (0,9)))
ROW 32 const=-18446744073709551104 TH=&(val (word_or sum_s44 (word 18446744073709551104))) = &18446744073709551104 + &(val (word_subword sum_s44 (0,9)))
ROW 33 const=0 TH=&(val sum_s77) = &512 * &(val (word_ushr sum_s77 9)) + &(val (word_subword sum_s77 (0,9)))
ROW 34 const=0 TH=&(val (word_and sum_s77 (word 511))) = &(val (word_subword sum_s77 (0,9)))
ROW 35..42 const=0 TH=forced carry-zero rows for carry_s10, s15, s20, s25, s30, s35, s41, s45
```

Here `word_join sum_s45 sum_s44` with the subword `(9,64)` is the folded high
part `H = floor(N / 2^521)`. Row 11 contains a conditional word-wrap term atom
`if H+1 < 2^64 then H+1 else H+1-2^64` with no linear defining row; this is a
major source of the missing word-width envelope semantics in the current
linear certificate layer.

### 2.3 `p256` and `p256_alt` baseline systems

`p256` (29 rows, 63 atoms): residual constant `0`; 12 residual atoms; 9 bad
atoms; candidates from `cmr_q_quotient_candidates` are
`&(val sum_s18)` and `&(val sum_s10)` (both signs); `sum_s18 sign=1` gives
`DBG_QERR_OK`. `p256_alt` (35 rows, 71 atoms): residual constant `0`; 14
residual atoms; 11 bad atoms; candidates `&(val sum_s28)` and
`&(val sum_s20)`; `sum_s28 sign=1` gives `DBG_QERR_OK`. In both routines the
candidate atoms come from the three-atom product rows
`2^64*mulhi + mullo = (2^64 - 2^32 + 1)*sum_s18` /
`2^64*mulhi + mullo = 2^32*sum_s18` (and the analogous `sum_s28` rows in
`p256_alt`). Exact rational row reduction of the two candidate error forms is
recorded in `identity_runs.out`; the sign-branch forced endpoint logs are in
the saved `capture_p256_console.out` and `capture_p256_alt_console.out`.

## 3. Exact rational identity and modular span results

### 3.1 Exact rational identity (`qelim.pl`, fraction-free `Math::BigInt`)

Commands ran `verify_identity.pl` under
`tools/cap.sh --timeout 900 2G`. Key lines from `identity_runs.out`:

```text
=== p384_alt natoms=81 rows=42 ===
Q_BASIS rank=40 rank_skipfree=40
IDENTITY target_minus_residual_in_Q_row_span: YES
IDENTITY_SKIPFREE_REDUCTION: ZERO
TARGET_IS_D_MINUS_W: YES
=== p521_alt natoms=95 rows=43 ===
Q_BASIS rank=43 rank_skipfree=43
IDENTITY target_minus_residual_in_Q_row_span: YES
IDENTITY_SKIPFREE_REDUCTION: ZERO
TARGET_IS_D_MINUS_W: YES
=== p256 natoms=63 rows=29 ===
Q_BASIS rank=29 rank_skipfree=29
IDENTITY target_minus_residual_in_Q_row_span: YES
IDENTITY_SKIPFREE_REDUCTION: ZERO
TARGET_IS_D_MINUS_W: YES
=== p256_alt natoms=71 rows=35 ===
Q_BASIS rank=35 rank_skipfree=35
IDENTITY target_minus_residual_in_Q_row_span: YES
IDENTITY_SKIPFREE_REDUCTION: ZERO
TARGET_IS_D_MINUS_W: YES
```

For `p384_alt`, `REDUCED_R[q_mulhi_s27_plus1]` has constant `-p_384` and
terms `mullo_s3 + delta*mulhi_s27 + 2^320*mullo_s27 + ...` (the literal lower
product plus `mulhi_s27*delta - p`); `REDUCED_R[q_sum_s30]` equals that form
with `-p_384*carry_s29` and `+2^64*p_384*carry_s30` added, matching row 17.
For `p521_alt`, `REDUCED_R[q_h_plus1]` has constant `-p_521` and includes the
conditional wrap term as an atom; the original qerr probe `q_h_join_r_ge=OK`,
`q_h_join_r_lt=FAIL`, `q_h_join_plus1_r_ge=OK`, `q_h_join_plus1_r_lt=FAIL`.

### 3.2 Modular row span over `Z/pZ` (`spanlib_t38.pl`, `modspan_analysis.pl`)

All arithmetic is exact `Math::BigInt`; no floating point was used. Verbatim
key lines from `modspan_runs.out`:

```text
=== p384_alt natoms=81 rows=42 base_rank=40 ===
SPAN | base_all_rows | NO | rank=40 natoms=81 | nz=...
SPAN | c63=0 | NO | rank=41 natoms=81 | nz=...
SPAN | c30=0 | NO | rank=41 natoms=81 | nz=...
SPAN | c51+c45=1 | NO | rank=41 natoms=81 | nz=...
SPAN | c63=0+c30=0 | NO | rank=42 natoms=81 | nz=...
SPAN | c63=0+c30=0+c51+c45=1 | YES | rank=43 natoms=81
SPAN | assign c63=0 c30=0 c51=0 c45=1 | YES | rank=44 natoms=81
SPAN | assign c63=0 c30=0 c51=1 c45=0 | YES | rank=44 natoms=81
SPAN | all other 14 bit assignments | NO | rank=44 natoms=81 | nz=CONST
SPAN | c63=0+c30=0+c45=1+mask endpoints | NO | rank=44 natoms=81 | nz=&(bitval carry_s51)
SPAN | control c63=0+c30=0+c45=0+mask(ones) | NO | rank=43 natoms=81 | nz=&(bitval carry_s51),CONST
```

```text
=== p521_alt natoms=95 rows=43 base_rank=43 ===
SPAN | base_all_rows | NO | rank=43 natoms=95 | nz=...
SPAN | u45=0 | NO | rank=44 natoms=95 | nz=...
SPAN | branch_hi c60=0 c77=0 u45=0 u77=2^55-1 | YES | rank=47 natoms=95
SPAN | branch_lo c60=1 c77=1 u45=0 u77=0 | YES | rank=47 natoms=95
SPAN | u45=0+both_carries0_no_u77 | NO | rank=46 natoms=95 | nz=&(val (word_ushr sum_s77 9)),CONST
SPAN | u45=0+u77=2^55-1 | NO | rank=45 natoms=95 | nz=...
SPAN | c60=0+c77=0+u77=2^55-1 (no u45) | NO | rank=46 natoms=95 | nz=&(val (word_ushr sum_s45 9))
SPAN | branch_hi+sum_s77=2^64-1 | YES | rank=48 natoms=95
SPAN | branch_hi+split endpoints sub45=511 sub77=511 | YES | rank=49 natoms=95
SPAN | branch_lo+split endpoints sub45=0 sub77=0 | YES | rank=49 natoms=95
```

```text
=== p256 natoms=63 rows=29 base_rank=29 ===
SPAN | base_all_rows | NO | rank=29 natoms=63 | nz=...
SPAN | quiet c18=0 | NO | rank=30 natoms=63 | nz=...
SPAN | pos_branch endpoints+c18=0 | YES | rank=36 natoms=63
SPAN | neg_branch endpoints+c18=0 | YES | rank=36 natoms=63
SPAN | pos_branch no_sub/s29/no_c18 | NO | rank=33 natoms=63 | nz=&(bitval carry_s23),&(val (word_ushr sum_s29 32))
SPAN | pos_branch +c18+c23 no_sub/s29 | NO | rank=35 natoms=63 | nz=&(val (word_ushr sum_s29 32))
=== p256_alt natoms=71 rows=35 base_rank=35 ===
SPAN | base_all_rows | NO | rank=35 natoms=71 | nz=...
SPAN | quiet c28=0 | NO | rank=36 natoms=71 | nz=...
SPAN | pos_branch endpoints+c28=0 | YES | rank=43 natoms=71
SPAN | neg_branch endpoints+c28=0 | YES | rank=43 natoms=71
SPAN | pos_branch endpoints without c28 | YES | rank=42 natoms=71
```

The two bare `NO` results for `p384_alt`/`p521_alt` are not caused by atom
count. `p384_alt` has a provable linear relation `c51+c45=1` and provable
`c30=0`, but the residual only enters the modular row span when the
binary endpoint choice is also supplied (`c63=0` and the two complementary
values). `p521_alt` needs both the folded-shift endpoint `u45=0` and the
correction-branch pair (`c60,c77,u77`) at the high-word endpoint.

## 4. Certificate probes and scratch dry-run evidence

`probes_p384.out` (excerpt; full list in the file):

```text
PROBE | &(bitval carry_s63)=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_&(bitval carry_s63)=0 (217 assumptions)
PROBE | &(bitval carry_s30)=0 | OK
PROBE | &(bitval carry_s30)=1 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_&(bitval carry_s30)=1 (217 assumptions)
PROBE | &(bitval carry_s29)=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_&(bitval carry_s29)=0 (217 assumptions)
PROBE | &(bitval carry_s51)=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_&(bitval carry_s51)=0 (217 assumptions)
PROBE | &(bitval carry_s45)=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_&(bitval carry_s45)=0 (217 assumptions)
PROBE | c51+c45=1 | OK
PROBE | q_sum_s30_r_ge | OK
PROBE | q_sum_s30_r_lt | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_q_sum_s30_r_lt (217 assumptions)
PROBE | q_mulhi_plus1_r_ge | OK
PROBE | q_mulhi_plus1_r_lt | OK
PROBE | q_mulhi_r_ge | OK
PROBE | q_mulhi_r_lt | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_q_mulhi_r_lt (217 assumptions)
```

`probes_p521.out` (excerpt; the p384-numbered bit probes for absent atoms are
generic-probe skips; `sum_s45<=511` on p384 matched p384's own
64-bit `sum_s45` and is unrelated to the p521 top-word probe):

```text
PROBE | u45=0 | OK
PROBE | sum_s45<=511 | OK
PROBE | mulhi_s42<=510 | OK
PROBE | mulhi_s42<=511 | OK
PROBE | c60=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_c60=0 (252 assumptions)
PROBE | c60=1 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_c60=1 (252 assumptions)
PROBE | c77=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_c77=0 (252 assumptions)
PROBE | c77=1 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_c77=1 (252 assumptions)
PROBE | u77=max | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_u77=max (252 assumptions)
PROBE | u77=0 | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_u77=0 (252 assumptions)
PROBE | q_h_join_r_ge | OK
PROBE | q_h_join_r_lt | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_q_h_join_r_lt (252 assumptions)
PROBE | q_h_join_plus1_r_ge | OK
PROBE | q_h_join_plus1_r_lt | FAIL | CMR_CERT_NOMATCH: no explicit linear certificate for probe_q_h_join_plus1_r_lt (252 assumptions)
```

The scratch dry-runs (`dryrun_p384.out`, `dryrun_p521.out`) demonstrate the
effect of staged derivation and structural candidates without touching
production code:

```text
p384 dry-run:
DRYRUN_ADD_EQ | carry_s30=0
DRYRUN_FAIL_EQ | carry_s63=0 | CMR_CERT_NOMATCH: no explicit linear certificate for dry_carry_s63=0 (218 assumptions)
DRYRUN_ADD_SUM | c51+c45=1
DBG_QERR_EXTRA_CAND | &(val mulhi_s27) | sign=1 | form=(&(val mulhi_s27)) * 1 + const=1
DBG_QERR_FAIL | &(val sum_s30) | sign=1 | exn=CMR_CERT_NOMATCH: no explicit linear certificate for cmr_q_final_neg (220 assumptions)
DBG_QERR_FAIL | &(val sum_s30) | sign=-1 | exn=CMR_CERT_NOMATCH: no explicit linear certificate for cmr_q_r_lt (219 assumptions)
DBG_BRANCH_FORCE | cmr_q_neg | &(bitval carry_s29) | v=0
DBG_QERR_FAIL | &(val mulhi_s27) | sign=1 | exn=CMR_CERT_NOMATCH: no explicit linear certificate for cmr_q_final_neg (221 assumptions)
DBG_QERR_NONE
```

```text
p521 dry-run:
DRYRUN_ADD_EQ | u45=0
DRYRUN_ADD_LE | mulhi_s42<=510
DRYRUN_ADD_LE | sum_s45<=511
DRYRUN_FAIL_EQ | c60=0 | CMR_CERT_NOMATCH: no explicit linear certificate for dry_c60=0 (255 assumptions)
DRYRUN_EXTRA_CAND | &(val (word_subword (word_join sum_s45 sum_s44) (9,64))) | sign=1 | form=(...)*1 + const=1
DBG_BRANCH_FORCE | cmr_q_neg | &(bitval carry_s77) | v=0
DBG_BRANCH_FORCE | cmr_q_neg | &(val (word_ushr sum_s77 9)) | v=36028797018963967
DBG_QERR_FAIL | &(val (word_subword (word_join sum_s45 sum_s44) (9,64))) | sign=1 | exn=CMR_CERT_NOMATCH: no explicit linear certificate for cmr_q_final_neg (258 assumptions)
DBG_QERR_NONE
```

This shows concretely that the `p384_alt` envelope failure is not absence of a
quotient or a linear relation: both `carry_s30=0` and `c51+c45=1` have exact
certificates, and adding them clears `r_ge`/`r_lt`; the next blocker is the
branch final identity, where the correction-bit endpoint
(`carry_s45=0` and the complementary `carry_s51=1`) and `carry_s63=0` are not
derived by the bounded branch-forcing pass. For `p521_alt`, the three
endpoint/bound facts have certificates and clear the folded-join envelope; the
negative branch forces two word/carry endpoints, and the remaining failure is
the opposite correction endpoint `carry_s60=0` together with the word-wrap
relation around the row-11 conditional term.

## 5. Obstruction classification (evidence-based)

The five candidate causes from the TODO are distinguished as follows.

### 5.1 `p384_alt`: insufficient elimination/certificate composition + bound-to-correction connection

- **Quotient relation:** present. Row 12/16 define `sum_s30` as the reduction
  quotient word; `cmr_q_quotient_candidates` returns two candidates
  (`sum_s30` ±). The assembly comment in the development
  `bignum_cmul_p384_alt.S` reads "producing q = h + 1, our quotient
  approximation"; row 17 gives
  `sum_s30 = 1 + mulhi_s27 + carry_s29 - 2^64*carry_s30`.
- **Envelope:** mathematically the envelope `-p_384 <= R < p_384` holds. The
  linear `r_lt` query for `sum_s30` fails at the certificate layer even though
  `carry_s30=0` and `c51+c45=1` each have exact certificates with the same
  full context. Adding those two facts to the scratch dry-run makes `r_ge`
  and `r_lt` succeed. This is an elimination/composition gap: the envelope
  certificate does not compose separately derivable lower-dimensional
  consequences, and the residual-forcing pass (`cmr_try_force_atom`) uses a
  small relevance closure that drops product-fact atoms and cannot produce
  the pair relation `c51+c45=1`.
- **Integer/binary correction reasoning:** the residual mod-p span is **NO**
  without the binary complement `c51+c45=1` and `c63=0`. The current residual
  path tries only individual atom endpoints `0`/`1`, not the pair complement
  relation; the sign-branch forcing is reached only after the envelope, and
  its current closure derives only `carry_s29=0`, leaving `c63=0` and the
  correction-mask endpoint unforced at `cmr_q_final_neg`.
- **Bound-to-correction connection:** the product/guard bound
  (from `a < p` and each decoded limb product bound) is needed to bound
  `h = floor(N/2^384)` and the carries; the extra product facts mention input
  atoms (`a_i`, `c`) whose bounds are absent from the relevance closure
  (`&(val c)` is not even an atom in the `atoms` list of `p384_alt`). The
  machine correction mask, certified by rows 28–36 as
  `(2^64-1)*(1-carry_s45)`, is tied to `carry_s45` and `carry_s51` only via the
  unrecovered complement relation.

**Primary classification:** insufficient elimination/certificate composition,
with failure to connect the valid guard/product bound and correction
complement to the machine carry atoms; not missing quotient relation and not
an invalid envelope.

### 5.2 `p521_alt`: missing quotient relation recognition + unsupported folded/shift envelope and word-wrap semantics

- **Quotient relation:** missing from the current candidate finder.
  `cmr_q_quotient_candidates` returns `0` candidates because no row has
  coefficient `±p_521` and no three-atom row has the product pattern. The
  machine quotient is the folded high part
  `H = &(val (word_subword (word_join sum_s45 sum_s44) (9,64)))`, i.e.
  `floor(N/2^521)`, with rounded quotient `H+1` (or `H` for the
  `0<=r<2p` envelope); the `word_subword`/`word_join` row is present
  (row 30) but the recognizer only scans row coefficients, not shifted word
  atoms.
- **Folded envelope:** with `H+1`, the raw probes give `r_ge=OK`,
  `r_lt=FAIL`. Adding `u45=0`, `mulhi_s42<=510` and `sum_s45<=511` (all three
  derivable with exact certificates from the full context) makes the envelope
  pass in the dry-run. Thus the missing piece is connecting the word-split /
  product upper bounds into the envelope certificate, not an invalid bound.
- **Word-width and correction semantics:** row 11 contains the conditional
  wrap atom
  `if H+1 < 2^64 then H+1 else H+1-2^64`, whose table bounds are
  `lo=-18446744073709551615`, `hi=36893488147419103231` (loose, not the
  word-width bound `0..2^64-1`), and there is no linear defining row tying it
  to `H+1` under the product/guard bound. The high-ones mask rows 0, 9, 32 and
  the top mask row 34 are present, but the two correction branches
  (`c60=0,c77=0,u77=2^55-1` and `c60=1,c77=1,u77=0`) are binary endpoint
  decisions not derived unguarded; the dry-run negative branch forced
  `c77=0` and `u77=2^55-1` then failed `cmr_q_final_neg` missing `c60=0`.
- **Residual mod-p span:** **NO** until the folded endpoint `u45=0` and the
  selected full branch endpoint set are supplied; partial sets remain **NO**
  (see section 3.2).

**Primary classification:** missing quotient relation recognition, with
unsupported folded-shift/conditional-wrap envelope machinery and missing
two-branch integer endpoint reasoning. Again, the `count=4` match with
`p384_alt` does not imply the same obstruction.

### 5.3 Successful `p256` / `p256_alt` comparison witness

- `p256` row 7 (`2^64*mulhi_s27 + mullo_s27 = (2^64 - 2^32 + 1)*sum_s18`)
  and row 12 (`... = 2^32*sum_s18`) expose the quotient word directly; the
  candidate finder adds `sum_s18`. `q_sum_s18_r_ge` and `r_lt` are certified
  in the existing context, the sign split forces the correction carries/mask
  (including `mask=0` on the nonnegative branch and `4294967295` on the
  negative branch), and the final identities succeed. `p256_alt` has the same
  structure with `sum_s28`. Both have modular span **YES** only after the
  branch endpoints (section 3.2), confirming that binary branch reasoning is
  part of the successful template.

## 6. General quotient-error envelope mechanism

### 6.1 Recovered semantics and identification rules (no modulus names, no literals)

For a modulus numeral `p` of bit width `n = ceil(log2 p)` and derived
`delta = 2^n - p` (`0 < delta < 2^n`), a product `N = c*a` with
`0 <= a < p`, `0 <= c < 2^w` is represented in the decoded target linear form
as a weighted sum of decoded product words. The following shapes are recovered
structurally:

1. **Base/shift relation.** `n` and `delta` come from `pterm` via exact `Num`
   arithmetic. If `n = q_words*w + r` with `0 < r < w`, the machine's folded
   high part is a word atom of the form
   `H = word_subword (word_join hi lo) (r, w)`, produced by an existing
   `CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN` row and linked into the low accumulator by
   a row with coefficient `+1` on `H`; for `r = 0` (word-aligned modulus) the
   high part is the top product word appearing in `d_form` with coefficient
   `2^n`. In `p521_alt`, `n=521`, `r=9`, and
   `H = word_subword (word_join sum_s45 sum_s44) (9,64)` with row 30 and
   row 8 linking it.
2. **Quotient accumulator.** A four-atom row of shape
   `2^w*c + q - h - c' - k0 = 0` with `c,c'` width-one bitval atoms, `q` a
   word atom, `h` the top/folded product atom and small `k0` gives the
   quotient relation `q = h + c' + k0 - 2^w*c`. In `p384_alt` row 17 has
   `2^64*c30 + sum_s30 - mulhi_s27 - c29 - 1 = 0`.
3. **Product split.** From the decoded target form, write
   `N = h*2^n + ell` with `h` the top/folded part (including any recovered
   carry bit such as `carry_s29` in `p384_alt` via the row-17 relation) and
   `ell = N - h*2^n` a linear form in the decoded atoms. The guard
   `a < p`, product bounds
   `2^w*mulhi_i + mullo_i <= (2^w-1)*a_i`, the digit relation
   `sum a_i*2^{w*i} = a`, and the new generic product-split bound
   `h <= 2^w - 2` are certified by the existing linear certificate layer.
4. **Quotient approximation.** Candidate quotient forms are generated from:
   rows `±p`; existing three-atom scaled-product rows; quotient-accumulator
   rows; and top/folded atoms `h` with offsets `k in {-1,0,1}`. The quotient
   error is `R = N - q*p = ell + h*delta - k*p` with `q = h + k`.
5. **Word masks.** The correction mask / word-split atoms are recognised from
   the existing word-op rows: SBB/NOT mask
   `word_not(word_neg(word(bitval b))) = (2^w-1)*(1-b)`,
   high-ones `word_or x (word (2^w - 2^r))`, low mask
   `word_and x (word (2^r-1))`, `word_ushr`/`word_subword` splits, and
   conditional wrap terms `if t < 2^w then t else t - 2^w`.

### 6.2 Certified envelope derivation and correction-class mapping

Given recovered bounds `h in [hL,hU]`, `ell in [ellL,ellU]`, `k in [kL,kU]`
and exact `delta`, the interval for `R = ell + h*delta - k*p` is computed
symbolically in exact `Num` arithmetic (product sign cases handled
explicitly). The interval is then certified as an implication in the HOL
kernel with `cmr_q_prove_all` (reusing the exact linear certificate layer).
The four correction classes map as follows:

| Certified interval on `R = N - q*p` | Permitted correction | Kernel branch | Machine mask connection |
|---|---|---|---|
| `0 <= R < p` | none | no split; `w = R` | mask identically 0; high word zero |
| `-p <= R < p` | at most one addition | split `R<0` / `0<=R`; `R<0 ⇒ Q=q-1,w=R+p`; `0<=R ⇒ Q=q,w=R` | SBB/NOT mask `(2^w-1)*(1-b)` or high-ones branch; existing `CMQ_VAL_WORD_NOT_NEG_BITVAL` |
| `0 <= R < 2p` | at most one subtraction | shift `q' = q+1`; then `R'=R-p in [-p,p)` uses the add-class split (`R' < 0` ⇒ no subtraction `Q=q,w=R`; `R' >= 0` ⇒ subtraction `Q=q+1,w=R-p`) | high-ones/top-word mask and carry test; `CMQ_VAL_WORD_OR_HIGH_MASK`, `CMQ_VAL_MASK_LOW_HALF` |
| `-p <= R < 2p` | either direction | nested sign/threshold split `R<0`, `0<=R<p`, `p<=R<2p` | both mask directions and top-word splits |

This normalises monotone correction to the existing two-case qerr template
rather than adding a new solver: the at-most-one-subtract envelope becomes
the same `-p <= R' < p` template after `q' = q+1`, and the existing
`CMQ_INT_LT_LE_CASES` split plus branch identities apply.

For the measured routines the recovered ideal bounds are:
`p384_alt`: `ell in [0,2^384-1]`, `h in [0,2^64-2]`, `delta = 2^384-p_384`,
`k=1`, so `-p_384 <= ell + h*delta - p_384 < p_384` (one-add class);
`p521_alt`: `delta=1`, `q=H+1`, `R = (H+ell)-p_521 in [-p_521,p_521)`
(one-add class, matching the machine's conditional subtraction after the
fold); `p256`/`p256_alt`: `k` is the recovered shifted quotient correction
and the existing direct linear certificates supply `[-p,p)`.

### 6.3 Minimal shared-machinery extension (Stage B)

No duplicate solver and no limit increase is proposed. Changes are in the
shared `tools/bridge_cmul.ml` quotient/close path (inside
`CMR_QUOT_STANDALONE` and close helpers), reusing `cmr_q_prove_all`,
`cmr_guarded_int_arith`/`cmr_linear_cert_prove`, `CMQ_*` and `CMR_MOD_UNIQ`:

1. **Certificate context unification and staged closure.** Before the quotient
   candidate loop (and before the residual fallback), run a bounded
   saturation pass over the existing full certificate context
   (`rows_acc`, `extra_facts`, `tbl`):
   - include atoms of `extra_facts` whose product atom is in the closure, with
     their table bounds, when growing forcing closures
     (`cmr_try_force_atom_once` / `cmr_q_force_endpoint_pass`);
   - derive and cache individually provable endpoint equalities (for example
     `carry_s30=0`, `carry_s51+carry_s45=1`, `u45=0`), proved with
     `cmr_q_prove_all`, adding the resulting theorem/row to the current
     context for subsequent certificates. The caps remain the existing ones;
     only exact consequences are cached as lemmas.
   - derive product/word bounds from `extra_facts` and the new kernel lemmas
     below (for example `mulhi_s42<=510`, `sum_s45<=511`, `h<=2^64-2`,
     conditional-wrap bounds), adding proved bound theorems to `tbl` and
     `extra_facts`.
   - derive small-domain binary relations from the residual mod-`p` equation:
     enumerate bit-valued bad atoms up to a fixed small domain budget, collect
     relations that hold in all assignments solving the reduced residual
     equation (for `p384_alt`: `c51+c45=1`), attempt a certificate for each,
     and add only successful theorems.
2. **Structural quotient candidates.** Extend
   `cmr_q_quotient_candidates` with the shapes in section 6.1: top/folded
   atoms with offsets `k in {-1,0,1}`, quotient-accumulator rows, and sliced
   `word_subword(word_join ...)` atoms with shift matched to `n mod w`; keep
   all candidates subject to the existing envelope test and fail closed if no
   candidate yields a certified envelope.
3. **Derived envelope and classification.** Replace the fixed `-p<=r<p`
   attempt-only path with:
   - exact symbolic interval derivation for `R = d_form - p*q_form` from
     recovered bounds (not a table of known moduli);
   - kernel certification of `L <= R <= U` with `cmr_q_prove_all` after
     saturation;
   - exact classification against the four classes in section 6.2, including
     the `q+1` normalisation for the one-subtract class and the nested split
     for the two-direction class;
   - fail-closed refusal with the derived interval and missing certificate
     fact when no class is certified.
4. **Correction and mask connection.** Extend branch forcing to use the
   saturated context and the class-derived endpoint targets; recognise the
   correction mask words and their split endpoints with the existing
   `CMQ_VAL_WORD_NOT_NEG_BITVAL` / `CMQ_VAL_WORD_OR_HIGH_MASK` /
   `CMQ_VAL_MASK_LOW_HALF` / `CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN` lemmas; force
   only endpoints justified by the branch and the residual mod-`p` feasible
   assignments, then invoke the existing final branch certificate and
   `CMR_MOD_UNIQ`.
5. **Residual fallback repair.** Make `cmr_try_force_atom_once` include
   product-fact-connected atoms and their bounds (still capped by the existing
   `max_rows`/`fuel` attempts and guard limit), and allow cached binary
   relations from the residual mod-`p` equation to be added as rows. This
   directly addresses the observed `p384_alt` `c30=0` / `c51+c45=1` and
   `p521_alt` `u45=0` omissions while preserving fail-closed behaviour.

## 7. Proposed HOL Light kernel lemmas (Stage B)

All statements are abstract, zero-hypothesis implications (no task, register,
modulus or atom names), proved in the kernel without new axioms. Existing
`CMQ_*` lemmas are reused where possible.

```text
CMQ_COND_WRAP_BOUND:
  !t B:int. &1 <= B /\ &0 <= t /\ t <= B ==>
    &0 <= (if t < B then t else t - B) /\
    (if t < B then t else t - B) <= B - &1

CMQ_COND_WRAP_EQ:
  !t B:int. &1 <= B /\ t < B ==>
    (if t < B then t else t - B) = t

CMQ_HIGH_WORD_LT_BASE:
  !h l a c p B:int.
    &0 < p /\ p < B /\ &0 <= a /\ a < p /\ &0 <= c /\ c <= B - &1 /\
    &0 <= l /\ h * B + l = c * a
    ==> h <= B - &2

CMQ_QUOTIENT_RESIDUAL_DECOMP:
  !h l p d B k:int.
    B = p + d ==>
    (h * B + l) - (h + k) * p = l + h * d - k * p

CMQ_REM_ADD_ENVELOPE:
  !p q r:int.
    &0 < p /\ --p <= r /\ r < p ==>
    &0 <= (if r < &0 then r + p else r) /\
    (if r < &0 then r + p else r) < p /\
    (if r < &0 then q - &1 else q) * p +
      (if r < &0 then r + p else r) = q * p + r

CMQ_REM_SUB_ENVELOPE:
  !p q r:int.
    &0 < p /\ &0 <= r /\ r < &2 * p ==>
    &0 <= (if r < p then r else r - p) /\
    (if r < p then r else r - p) < p /\
    (if r < p then q else q + &1) * p +
      (if r < p then r else r - p) = q * p + r

CMQ_REM_EITHER_ENVELOPE:
  !p q r:int.
    &0 < p /\ --p <= r /\ r < &2 * p ==>
    &0 <= (if r < &0 then r + p else if r < p then r else r - p) /\
    (if r < &0 then r + p else if r < p then r else r - p) < p /\
    (if r < &0 then q - &1 else if r < p then q else q + &1) * p +
      (if r < &0 then r + p else if r < p then r else r - p) = q * p + r
```

These lemmas connect the recovered word-wrap conditional (row 11), the
product-split top-word bound `h <= B - 2`, the algebraic decomposition
`R = ell + h*delta - k*p`, and every permitted correction class to the written
remainder. Existing lemmas reused in their proofs and recognitions include
`CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`, `CMQ_VAL_USHR_HI_INT`,
`CMQ_VAL_SUBWORD_HI`, `CMQ_VAL_WORD_OR_HIGH_MASK`,
`CMQ_VAL_WORD_OR_HIGH_MASK_NOT`, `CMQ_VAL_MASK_LOW_HALF_SYM`,
`CMQ_VAL_WORD_NOT_NEG_BITVAL`, `CMQ_PROD_BOUND`, `CMQ_VAL_LE_WIDTH`,
`CMQ_VAL_NONNEG`, `CMQ_INT_LT_LE_CASES`, and `CMQ_INT_QUOTIENT_NONNEG`.

## 8. Proposed tests, fixtures and transfer targets (Stage B)

- **Kernel selftests** (extend `tests/bridge_cmul_quot_selftest.sh` and its
  driver): zero-hypothesis/stamp checks for the seven proposed lemmas at
  abstract widths `N` and concrete 16/64-bit instantiations; negative controls
  outside each antecedent; instantiate `CMQ_HIGH_WORD_LT_BASE` with
  `B=2^64` and small `B`, and `CMQ_COND_WRAP_BOUND/EQ` with `B=2^64`.
- **Recogniser fixtures:** abstract-row fixtures for (i) the three-atom
  product row (`p256` style), (ii) the four-atom quotient accumulator with
  `±1` constant (`p384` style, abstract atom names and widths 16/64), and
  (iii) the folded `word_subword(word_join ...)` candidate with `r = n mod w`
  and conditional wrap (`p521` style). Positive expectations for candidate
  forms and negative controls for non-candidate rows; ensure no modulus or
  target literals appear in source scans.
- **Envelope-classifier fixtures:** synthetic linear forms and bounds for all
  four intervals (`0..p`, `-p..p`, `0..2p`, `-p..2p`) plus refusal cases
  outside all classes; assert the selected correction class, the `q+1`
  normalisation, and the branch split count.
- **Regression gates:** re-run the existing `p256` and `p256_alt` emitted
  captures and confirm `===CLOSED===` unchanged; run the existing quotient
  selftest and certificate selftest; preserve the `receipt_lint` and
  `todo_lint` checks and the frozen-anchor checks.
- **Primary acceptance targets:** emit and capture
  `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` and
  `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` sequentially through
  `run_capture.sh` under `tools/cap.sh`; both must reach `===CLOSED===` with
  the unchanged acceptance query and no increase in split/guard/resource caps.
- **Transfer targets** (existing development objects):
  `.bench/objfiles/x86/p384/bignum_cmul_p384.o`,
  `.bench/objfiles/x86/p521/bignum_cmul_p521.o` (corresponding task names in
  earlier rehearsal records:
  `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` and
  `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT`),
  `.bench/objfiles/x86/secp256k1/bignum_cmul_p256k1.o`,
  `.bench/objfiles/x86/secp256k1/bignum_cmul_p256k1_alt.o`,
  `.bench/objfiles/x86/sm2/bignum_cmul_sm2.o`,
  `.bench/objfiles/x86/sm2/bignum_cmul_sm2_alt.o`,
  `.bench/objfiles/x86/curve25519/bignum_cmul_p25519_alt.o`.
  The mechanism is stated for any modulus numeral `p = 2^n - delta` recovered
  from the goal; this covers `p256`, `p384`, `p521`, `p256k1`, `sm2` and
  `p25519` without modulus-specific branches.

## 9. Literature check (standard vs Tekmerion-specific)

Standard literature:

- Barrett reduction and quotient approximation: P. D. Barrett,
  "Implementing the Rivest Shamir and Adleman Public Key Encryption Algorithm
  on a Standard Digital Signal Processor", CRYPTO'86, LNCS 263, pp. 311–323
  (1986): approximate quotient, residual bound, conditional correction.
- Montgomery modular multiplication: P. L. Montgomery, "Modular
  Multiplication Without Trial Division", Mathematics of Computation
  44(170), pp. 519–521 (1985): word-level carry/borrow reduction at the word
  boundary.
- Exact linear certificates and integer rounding: Farkas' lemma and
  Chvátal–Gomory cuts, as in A. Schrijver, *Theory of Linear and Integer
  Programming* (1986); exact certificate replayed in an LCF-style kernel is
  standard HOL Light proof engineering.
- Word-level borrow/conditional masks such as `sbb; not` and high-ones masks
  are standard implementation techniques for conditional add/subtract of a
  modulus.

Tekmerion-specific (not literature claims):

- the decoded-row linear form `(th, form)` representation and DSFB (residual-directed discovery) / compositional semantic lifting;
- `cmr_eliminate` exact rational quotient residual, `cmr_q_prove_all`,
  `cmr_guarded_int_arith` / `cmr_linear_cert_prove`, the `CMQ_*` lemma family,
  and `cmr_q_quotient_candidates` / `cmr_q_try_quotient_error` branch
  construction;
- the exact `Math::BigInt` mod-`p` row-span method used here (adapting the
  T11.139.28 `spanlib.pl` approach).

## 10. Honest limits and negative results

- Stage A changes no production code, tests, or ledgers; `p384_alt` and
  `p521_alt` remain at the refusal lines recorded in the captures. All
  green-lighting claims above are Stage-A findings or scratch dry-run
  observations, not production closure or acceptance.
- The scratch dry-run additions (`carry_s30=0`, `c51+c45=1`, `u45=0`, word
  bounds and injected quotient candidates) are measurement-only and were not
  wired into `tools/bridge_cmul.ml`. Even with those additions, the
  `cmr_q_final_neg` branch identity still fails for both routines; Stage B must
  complete the branch endpoint derivation and conditional-wrap certificate.
- `p521_alt` row 11's conditional wrap atom has no linear defining row in the
  dumped system; the proposed `CMQ_COND_WRAP_BOUND/EQ` lemmas are a design
  requirement to be kernel-checked in Stage B, not yet used in a closing
  certificate.
- The generic probe script matched atoms by substring in both routines, so
  some lines in `probes_p384.out`/`probes_p521.out` are skips or refer to
  unrelated same-named atoms (for example `sum_s45<=511` on `p384_alt`). The
  routine-relevant probe lines are the ones quoted in section 4.
- The exact rational and modular scripts use `Math::BigInt::Calc`; no floating
  point was used. `Math::BigInt` mutating methods return lists in list
  context; `qelim.pl` uses explicit scalar loops after fixing that parser
  pitfall during this Stage-A run.
- The saved refusal state in `TODO.md` line 1052 mentions "36/39 rows"; the
  measured current states are 42/43 rows including forced carry-zero rows.
  Both current captures reproduce the refusal counts and coefficients in the
  brief verbatim.
- No frozen-oracle replay and no protected query/outcome evidence was read or
  modified; no network was used.

## 11. Files and lints

All measurement files are under
`research/receipts/t11_139_p384_p521_quotient_envelope_measurements/`; the
index files `sha256sums.txt` and `blob_sizes.txt` are among them. The only
other files touched are scratch copies under `.bench/t11_139_38/`.

Lint outputs, verbatim from the measurement files `receipt_lint.out` and
`todo_lint.out`:

```text
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
receipt_lint: 49 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected ix52-two-guard-modes.md
  corrected t11_118_13_lemma_tidy.md
  corrected t11_118_16_construction_context.md
  corrected t11_118_19_cmul_registration.md
  corrected t11_118_19_production_convergence.md
  corrected t11_120_9_snapshot_provenance_invalidation.md
  corrected t11_125_127_128_completion_audit.md
  corrected t11_127_1_7_9_proper_completion.md
  corrected t11_131_8b-python-test-batch.md
  corrected t11_131_8c-python-test-batch.md
  corrected t11_132_1_oracle_parity.md
  corrected t11_132_4-5-7_acceptance_independence_benchmark.md
  corrected t11_132_6_rust_quality_audit.md
  corrected t11_133_4_ai_contract.md
  corrected t11_133_6_plan_estimator.md
  corrected t11_133_7_obstruction_intelligence.md
  corrected t11_133_8_flight_recorder.md
  corrected t11_133_9_evidence_intelligence.md
  corrected t11_134_1-4-7_reuse_safety.md
  corrected t11_134_5-6_receipt_lint_observability.md
  corrected t11_137_2_root_and_rows.md
  corrected t11_137_2_sum_s37_and_output_write_check.md
  corrected t11_137_intake_and_montmul_width_regression.md
  corrected t11_138_279_regression_kernel_and_13_unsupported.md
  corrected t11_138_p384alt_word_congruence.md
  corrected t11_138_pairs_off_validation_and_p384alt.md
  corrected xcii184-representation.md
  corrected xcii1b-structure-dispatch.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-bound-adjudication.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii453-modular-madd.md
  corrected xcii455-modular-close.md
  corrected xcii488-source-identity.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
  corrected xcii612-bridge-v2-live.md
  corrected xcii618-n25519-reduce-step.md
  corrected xcii640-preflight-fixes.md
  corrected xcii641-reserve-run.md
  corrected xcii646-n25519-five-round.md
  corrected xcii679-reserve2-run.md
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

```text
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
todo_lint: OK TODO.md=98610 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```
