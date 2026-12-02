# XCII.20 — x86 `AMONTMUL` closes, and the non-alt x86 Montgomery audit

- **Date:** 2026-12-02
- **Branch:** `staging`, HEAD `a187f28` (working tree only; no branch, commit or push)
- **Result:** the two pre-registered x86 almost-Montgomery targets close, and
  the six non-alt x86 Montgomery targets are **reachable without a
  target-specific cheat** and were closed and evaluated. All eight return `OK`
  under the unmodified official evaluator, one task per run, under
  `tools/cap.sh`.

  | task | route | verdict | `PROFILE` prove (s) |
  |---|---|---|---:|
  | `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported upstream almost tail | `OK` | 7.950 |
  | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported upstream almost tail; genuine `mmlemma` inlined | `OK` | 35.367 |
  | `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | ported genuine upstream `mulx` direct proof | `OK` | 6.886 |
  | `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | same | `OK` | 5.399 |
  | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | same; genuine `mmlemma` inlined | `OK` | 26.611 |
  | `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | same; genuine `mmlemma` inlined | `OK` | 19.061 |
  | `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | same; genuine P521 helpers inlined | `OK` | 65.235 |
  | `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | same; genuine P521 helpers inlined | `OK` | 28.788 |

- **What is structural.** The region decomposition, the product-engine decision
  (`legacy mul` vs `mulx`+`adcx`/`adox`) and the almost variant are
  `shape::classify_mont_x86`, reading only decoded relations and the parsed
  conclusion. The applied arithmetic body is a **port** of the genuine upstream
  proof in every task; no task id, object path or curve constant participates
  in the decision.
- **No target-specific cheat.** §2 is the audit; the applied region of every
  answer names only its own `..._EXEC` theorem (derived from the trimmed object
  by `X86_MK_CORE_EXEC_RULE`) and contains no `CORE_CORRECT`,
  `SUB_LIST_OF_MC` or `CHEAT_TAC`.
- **No regression.** Seven sampled accepted answers are byte-identical to the
  XCII.18/XCII.19 baselines, including `arm.bignum_mul_4_8_alt`
  `c7991b9a…` and `x86.bignum_montmul_p256_alt` `213dd82b…` (§6).
- Held-out discipline: no `p256k1` or `sm2` object was read or emitted.

## 1. Recogniser and emitter changes

### `shape.rs`

- `MontIdiom::MulxDualCarry` (`token = "montgomery-x86-mulx"`) is the x86
  non-`_alt` product engine: at least one `mulx` with both `adcx` (CF) and
  `adox` (OF) chains present.
- `classify_mont_x86` no longer refuses `almost` wholesale. The almost variant
  is admitted only for the legacy word-carry 4/6-limb objects; a `mulx`
  almost variant or a 9-limb almost variant is refused as
  `montgomery-x86-almost-unregistered` (no such task is registered).
- `classify_mont_x86_word` takes the product engine and the almost flag:
  multiply detection (`mul`/`mulx`), the constant-factor test (`mul`'s explicit
  operand or implicit `rax`; `mulx`'s explicit operand or implicit `rdx`), and
  the reduction carry relation (an `sbb`/`sub` borrow chain **or** the
  `adcx`/`adox` dual chain) are selected structurally.
- `classify_mont_x86_fold` takes the product engine: a `mulx` product needs no
  legacy `imul` marker and is bounded by the last `mulx`/`adcx`/`adox` before
  the first `and 0x1ff` fold mask.
- Unit tests: a synthetic `mulx` word slice is accepted as
  `MulxDualCarry`; removing the OF chain changes the verdict; the almost
  word-carry plan is recorded; the almost fold variant is refused.

### `emit.rs`

- `MONT_X86_AMONTMUL_{P256,P384}_ALT_CLOSE`: the upstream x86 almost tails.
  The p384 tail carries a local genuine `let mmlemma = prove (…)`.
- `MONT_X86_MULX_{P256,P384,P521}_{MONTMUL,MONTSQR}_CLOSE`: the upstream x86
  non-`_alt` direct bodies, extracted verbatim (script
  `.bench/xcii20-amont/gen_consts.py`, not committed). p384 inlines the genuine
  `mmlemma`; p521 inlines the genuine `P_521`, `P_521_AS_WORDLIST` and
  `BIGNUM_FROM_MEMORY_{EQ,LE,LT}_P521`.
- `mont_x86_tactic` routes the almost word-carry plans (substituting
  `AMONTMUL → MONTMUL` for the execution theorem) and the `MulxDualCarry`
  plans for 4/6/9 limbs; the ARM non-`_alt` `KaratsubaProduct` refusal
  (`montgomery-core-theorem-cheated`) is unchanged.
- Grammar tests assert that the eight routes emit, parameterise the execution
  theorem, contain `X86_ACCSTEPS_TAC`/`X86_STEPS_TAC`, and contain no
  `CHEAT_TAC`, `CORE_CORRECT` or `SUB_LIST_OF_MC`.

## 2. Cheat audit of the six non-alt x86 objects (read only, then closed)

Question: does the upstream proof or the harness supply a `…_CORE_CORRECT` or
other near-copy of the target, proved by `CHEAT_TAC`, that the route would lean
on?

- **Upstream.** None of the six upstream proof files contains `CHEAT_TAC`,
  `CORE_CORRECT` or `SUB_LIST_OF_MC`. Each target is a direct simulation
  (`X86_ACCSTEPS_TAC`, `X86_SINGLE_STEP_TAC`) of the object, not a derivation
  from a core theorem.
- **Harness.** None of the six harness files binds any `let …_CORE_CORRECT`.
  The target's own statement is present once, at `linenum + 1`, which is
  *after* the template truncation (`template_lines[0:linenum]`); the emitted
  answer is the tactic applied to `bench_run(query, …)`, not a reference to a
  prefix copy. The AMONTMUL/AMONTSQR sibling is also after the target in every
  file.
- **Object-specific helpers.** The harness cheats `mmlemma` (p384) and the
  P521 helpers (p521). Those names are in the prefix, so a naive port that
  referenced them would lean on a `CHEAT_TAC` theorem. The emitted closes
  **shadow** them with genuine local proofs.

| task | upstream theorem | upstream cheat/core/sub | harness target (statement line / `CHEAT_TAC` line) | harness `*_CORE_CORRECT` | object-specific setup cheats in prefix | reachable without target-specific cheat |
|---|---|---|---|---|---:|---|
| `x86.bignum_montmul_p256` | `x86/proofs/bignum_montmul_p256.ml:226` | none | `ml_files/x86/p256_scalarmulbase.ml:93986` / `:94003` | none | none | **yes** |
| `x86.bignum_montsqr_p256` | `…/bignum_montsqr_p256.ml:211` | none | `ml_files/x86/bignum_montsqr_p256.ml:38636` / `:38652` | none | none | **yes** |
| `x86.bignum_montmul_p384` | `…/bignum_montmul_p384.ml:446` | none | `ml_files/x86/bignum_montmul_p384.ml:38862` / `:38879` | none | `mmlemma` `CHEAT_TAC` at `:38860` (inlined genuine) | **yes** |
| `x86.bignum_montsqr_p384` | `…/bignum_montsqr_p384.ml:397` | none | `ml_files/x86/bignum_montsqr_p384.ml:38813` / `:38829` | none | `mmlemma` `CHEAT_TAC` at `:38811` (inlined genuine) | **yes** |
| `x86.bignum_montmul_p521` | `…/bignum_montmul_p521.ml:676` | none | `ml_files/x86/bignum_montmul_p521.ml:39088` / `:39109` | none | `P_521` `:39056`, `P_521_AS_WORDLIST` `:39064`, `BIGNUM_FROM_MEMORY_{EQ,LE,LT}_P521` `:39072,:39078,:39086` (all inlined genuine) | **yes** |
| `x86.bignum_montsqr_p521` | `…/bignum_montsqr_p521.ml:522` | none | `ml_files/x86/bignum_montsqr_p521.ml:38934` / `:38954` | none | same five at `:38902,:38910,:38918,:38923,:38932` (all inlined genuine) | **yes** |

The p256 pair's first `inlined_locations` candidate is the scalarmul file;
single-task evaluation therefore uses that template, and the target occurs
there only once (line 93986). The other five use their `bignum_*` template.
`swlemma` (p384) is a genuine `WORD_RULE` in the harness (`:38851`), not a
`CHEAT_TAC`; it is used as in upstream.

**Applied-region evidence.** After the final `(fun g ->` wrapper, the eight
answers contain exactly one `BIGNUM_…_EXEC` name each and zero
`CORE_CORRECT`, `SUB_LIST_OF_MC` or `CHEAT_TAC`. The only `CHEAT_TAC` string in
any answer is the prose comment in the inlined `tools/bridge.ml`.

**Residual, stated plainly.** The harness cheats the shared library wholesale.
That is environmental support for every answer in the benchmark, including the
accepted XCII.17–19 routes; the operative test here is whether the target is
derived from a setup theorem that is its core or a near-copy. None of the eight
is.

The ARM non-`_alt` Karatsuba route remains refused (`MONT_NONALT_REFUSAL`,
reason `montgomery-core-theorem-cheated`): its upstream close is
`ARM_SUB_LIST_OF_MC_TAC … <OP>_CORE_CORRECT …`, and those x86-style cores do not
exist for x86. The x86 proof shape is a different, direct one, so the refusal is
not extended to it.

## 3. Official evaluation (unmodified evaluator, one task per run)

Per task in `.bench/s2n-bignum-bench/`: copy the emitted `--mode answer` file
into a fresh single-task work dir, `combine-answer-and-setup.py <dir> 1`,
`tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`,
`cat <evaldir>/*.judge.txt`. `free -g` before: available 90 GB; disk 183 G free.
Each run printed `syntactic check PASSED`.

```
x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT: syntactic check PASSED
cap.sh: group=2302775 rc=0 sampled_group_peak_rss_kb=970124  max_process_vmhwm_kb=866252
PROFILE x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT 7.950 OK

x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT: syntactic check PASSED
cap.sh: group=2305082 rc=0 sampled_group_peak_rss_kb=974416  max_process_vmhwm_kb=872136
PROFILE x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT 35.367 OK

x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT: syntactic check PASSED
cap.sh: group=2308259 rc=0 sampled_group_peak_rss_kb=3471136 max_process_vmhwm_kb=3225048
PROFILE x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT 6.886 OK

x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT: syntactic check PASSED
cap.sh: group=2317580 rc=0 sampled_group_peak_rss_kb=897396  max_process_vmhwm_kb=865180
PROFILE x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT 5.399 OK

x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT: syntactic check PASSED
cap.sh: group=2319819 rc=0 sampled_group_peak_rss_kb=1011588 max_process_vmhwm_kb=862724
PROFILE x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT 26.611 OK

x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT: syntactic check PASSED
cap.sh: group=2322667 rc=0 sampled_group_peak_rss_kb=932304  max_process_vmhwm_kb=868884
PROFILE x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT 19.061 OK

x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT: syntactic check PASSED
cap.sh: group=2325286 rc=0 sampled_group_peak_rss_kb=1047556 max_process_vmhwm_kb=891356
PROFILE x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT 65.235 OK

x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT: syntactic check PASSED
cap.sh: group=2329259 rc=0 sampled_group_peak_rss_kb=926032  max_process_vmhwm_kb=886436
PROFILE x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT 28.788 OK
```

No cap fired. The p256 non-`alt` peak (3.47 GB) is the scalarmul-base setup
template, not the proof; it is below the 12 G per-process limit and below the
available-memory guard.

## 4. Validation (verbatim)

```
cargo test --offline                                   883 passed; 0 failed; 6 ignored
  (lib)                                                259 passed; 0 failed
  structure_dispatch                                   33 passed; 0 failed; 5 ignored
TEKMERION_REAL_OBJECTS=1 cargo test --offline --test structure_dispatch -- --include-ignored
                                                       38 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings    Finished `dev` profile, rc=0
```

The lib count grew by one (`x86_montgomery_mulx_dual_carry_is_recognised`); the
real-object flip is one additional opt-in ignored test in `structure_dispatch`.
The recogniser flip test passes on all six live non-alt objects and on the two
live almost `_alt` objects. No committed object file; `git status --short`
shows only `src/tools/emit.rs`, `src/tools/shape.rs`,
`tests/structure_dispatch.rs` and this receipt.

## 5. Solver by invocation

The applied region of every answer contains no `CSAT_TAC`/`CSAT_PROVE`/
`CSAT_REFUTE` and no `BRIDGE_*` entry point. Tokens present are
`X86_ACCSTEPS_TAC`, `X86_STEPS_TAC`, `X86_GEN_ACCSTEPS_TAC`,
`X86_SINGLE_STEP_TAC`, `ACCUMULATE_ARITH_TAC`, `DECARRY_RULE`, `DESUM_RULE`,
`BOUNDER_TAC`, `REAL_INTEGER_TAC`, `NUMBER_RULE`, `ARITH_TAC`, `MESON_TAC`,
`REAL_RING`, `REAL_POLY_CONV` and the field constants. All are HOL Light
internal. External/SAT solver invocations: **0**. Every answer still inlines
`tools/csat_lib.ml` and `tools/bridge.ml` because every answer does; this route
invokes none of it.

## 6. Non-regression hashes (SHA-256)

Sampled accepted answers, re-emitted with the final build; all seven are
byte-identical to XCII.18/XCII.19:

```
arm.bignum_mul_4_8_alt     c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649
x86.bignum_montmul_p256_alt 213dd82b9bb80c446b0964e761e4461c804da2391b12aedd41fb42b49a1faea7
x86.bignum_montsqr_p256_alt 1d573c64d3c87e572266c3e95bd5e4d0eef9cc61d67fb3eadd56ab5798b8bb5e
x86.bignum_montmul_p384_alt 69feb8d424597a35e3dec2fe9290fd95f5a2040f6499f764ac3a5c6937e11e3f
x86.bignum_montsqr_p384_alt 970467fe25e9c140fca0cd89e50e280c26c1669ee2aa8ab04c958fde1b0e9868
x86.bignum_montmul_p521_alt 5d5eb109317d95fd65e268ae05ca944e4c2da98bf9f390be1f8a7b64b5b8d068
x86.bignum_montsqr_p521_alt 6a3eb3431d56de78a2ce3af6b995cee5e983a1f2ee9a604f50365287e4ff1d9b
```

New answers (SHA-256 of the evaluated `--mode answer` files):

```
x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT  ecb8c725a6714e99d7a231b8b5e6dcc6063010af6008922f3d5459c78ef430e2
x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT  0bbeb0dd1236a07c74046a00a3e960bf914f827572978109f501d552fd979ecc
x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT           c7319337bd67e279d334adaf39c4421c314cc68066c9051c2145f890e5e5eef8
x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT           2a1e9f8091e81ee92c6b4b504c3d41d942d59985393a7f89c2880082fe8f2c2b
x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT           8c4bd8a5cae17266415cca34614c466639f132c315295e3dee468fe69a4b1537
x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT           4afffb8762c2af497d823ad3996ac39b6db99f891cb55c9035154af5d704f9ba
x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT           5f6aeb2e2a63bcd5210bab5096ef7dfab9dd91372efacd516a7746e6ac42dc9b
x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT           43961cd0e0f3f2057d3b3a27ef5057b911a162da7d7597c3dd62d1355e97b3d4
```

## 7. Files

Written (tracked):
- `src/tools/shape.rs` — `MontIdiom::MulxDualCarry`, the product-engine-aware
  x86 word/fold recognisers, the almost-variant gate, `x86_mulx_constant_multiply`,
  and three unit tests.
- `src/tools/emit.rs` — the two x86 almost tails, the six `mulx` non-alt tails
  (genuine helper proofs inlined), the route table, and updated grammar tests.
- `tests/structure_dispatch.rs` — the opt-in real-object `mulx`/almost flip
  test.
- `research/receipts/xcii20-x86-amontmul.md` (this file).

Not touched: `research/axis-a/**`, `src/episteme/**`, `src/native/**`,
`Cargo.*`, `TODO.md`, `README.md`, other receipts, `src/tools/derive.rs`, any
`tools/bridge_*.ml`, `tools/csat_lib.ml`, `tools/bridge.ml`, the evaluator,
held-out manifests, and every file under `.bench/s2n-bignum/` and
`.bench/s2n-bignum-bench/`. No object file is committed; `.bench/` is
git-ignored.

## 8. Remaining obstruction and refusals

1. **The x86 arithmetic is still a port, not a structural close.** The regions,
   engine and variant are structural; the product column→word map, a generic
   Montgomery reduction-certificate driver and the correction driver are not.
2. **The p521 rotate width is transcribed.** `55 = 64*9 - 521`, the `and 0x1ff`
   masks and `adc 0xfffffffffffffe00` should be derived from `2^521 - 1`.
3. **No p521 almost variant exists** in the benchmark; the almost gate refuses
   any 9-limb `almost` plan as `montgomery-x86-almost-unregistered`.
4. **ARM non-alt Montgomery remains unsupported**: the only offered close is
   `ARM_SUB_LIST_OF_MC_TAC` against a `CHEAT_TAC` core. The x86 non-alt objects
   are not in that class and have been closed.
5. **Held-out transfer.** `x86.bignum_mont{mul,sqr}_{p256k1,sm2}{,_alt}` share
   the decoded shapes; no object was read or emitted. They remain held out.
