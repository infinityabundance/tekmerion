# XCII.8 — x86 non-alt P-521 tripling: extracted countermodel and the missing machine-state relation

- **Date:** 2026-12-02
- **Branch / HEAD:** `staging` @ `51c6a5b` (clean at start; no branch, commit or push made)
- **Task:** `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT`
- **Artifact under diagnosis:** the emitted `--mode answer` for that task
  (363,883 bytes, accumulate set
  `[4;8;9;12;13;16;17;20;21;24;25;28;29;32;33;36;37;39;40;42;45;46;48;50;52;54;56;58;60;62]`,
  `entry=3 last=63`).
- **Outcome:** diagnosis complete; the residual obligation is **SAT on an
  under-constrained abstraction**, not a machine-code defect. Step 2 was
  attempted and is **not closed**; **no tracked source was changed**, the theorem
  statement is untouched, and `x86.bignum_triple_p521` remains
  `official_failure` in `research/axis-a/coverage.csv`.

## 1. The instruction shape (exact)

`bignum_triple_p521` (`.bench/s2n-bignum/x86/p521/bignum_triple_p521.S`) triples a
9-limb value `x[0..8]` (top limb 9 bits) modulo `p_521 = 2^521 - 1` as follows.

1. **Rotation seed.** `mov m,[x+64]; mov d8,m; shl m,54; add m,m; stc`. The
   doubling `add m,m` sets **OF** to the signed overflow of `2*(n8<<54)`, which is
   bit 8 of the top limb; `stc` forces **CF = 1**.
2. **Dual carry chain.** For the eight low limbs, `mov m,[x+8k]; mov d_k,m;
   adcx m,m; adox d_k,m`. `ADCX` (CF) computes the doubling `2*n_k + CF_in`;
   `ADOX` (OF) adds `m` to `d_k`. The two chains are independent: ADCX writes
   only CF, ADOX writes only OF (`x86_ADCX`/`x86_ADOX`, `x86/proofs/x86.ml`).
   The top limb repeats the pair on `n8`.
3. **Rotation correction + fold.** `and m,0x200; sub d8,m` removes the
   double-counted top bit; `mov m,512; and m,d8; cmp m,512` derives
   `mask2 = 512 & d8` and its borrow (CF); then `sbb d0..d7,0; sbb d8,m`
   subtracts `1` (mask2 = 0) or `2^521` (mask2 = 512) with an 8-limb borrow
   chain. Stores are `[z+0..64]`; `RIP` exits at `pc+0x117`.

Entry: `read RIP = pc+3`, `C_ARGUMENTS [z;x]`; exit: stores the 9 limbs.

## 2. Reproduction of the failure

The emitted answer's tail is, verbatim:

```
X86_ACCSTEPS_TAC BIGNUM_TRIPLE_P521_EXEC [4;8;9;12;...;62] (1--63) THEN
...
BRIDGE_TRIPLE_RAW_REF_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_521
```

Tactic chain actually invoked: `BRIDGE_TRIPLE_RAW_REF_TAC` →
`BRIDGE_FINISH_KEEP_TAC` → `BRIDGE_CSAT_TAC` → `prove(imp, CSAT_TAC)` with
`CSAT_TAC = BITBLAST_THEN (CONV_TAC o K CSAT_PROVE)` → `CSAT_PROVE` →
`CSAT_REFUTE_GEN` (CaDiCaL). `CSAT_REFUTE` and `BRIDGE_FINISH_TAC` (the
non-`KEEP` variant) are **not** invoked.

`CSAT_REFUTE_GEN` finds the negated residual satisfiable:

```
ANSWER_EXCEPTION: Failure("CSAT: cadical did not report UNSAT, exit 10")
PROFILE x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT 27.653 FAIL
```

CaDiCaL 3.1.0, `--no-binary --lrat`; no LRAT is produced on SAT, so no kernel
replay is attempted.

## 3. The countermodel (extracted, not fabricated)

Method: a scratch copy of the emitted answer (inside `.bench/`, git-ignored) that
(a) dumps the post-`BRIDGE_PREPARE` hypotheses/goal, and (b) intercepts the
solver's own `ntdcnf` CNF: on `exit 10` it runs CaDiCaL for a witness and dumps
the atom map `expat` (CNF variable → original HOL atom) from `CSAT_PROVE`. The
witness was decoded against that map (79,279 literals, 0 polarity conflicts;
19,020 distinct bit atoms, 30 carry bits). The residual goal is 8.6 KB; its 33
kept hypotheses are the `n < p` bound plus 30 linear digit equations (below).

**Input limbs of the model** (all 64 bits known, unique assignment):

| limb | value |
|---|---|
| n0 | `0xaaaaaaaaaaaaaaaa` |
| n1 | `0xaaaaaaaaaaaaaaaa` |
| n2 | `0xaaaaaaaaaaaaaaaa` |
| n3 | `0xaaaaaaaaaaaaaaaa` |
| n4 | `0xaaaaaaaaaaaaaaaa` |
| n5 | `0xfaaaaaaaaaaaaaaa` |
| n6 | `0x5b9153ffffffffff` |
| n7 | `0x8555555555555536` |
| n8 | `0x00000000000001b0` |

`n = 5799156259032047049649492637457223906976664917629416519220911588337794960372774840718583706189701045619484763354646294095933630756846039475730996198835399338 < p_521` — the model satisfies the guard.

**Carries chosen by the model** (free Boolean `carry_sN`):

```
carry_s4=F s8=T s9=F s12=T s13=F s16=T s17=F s20=T s21=F s24=T s25=F
carry_s28=T s29=T s32=F s33=T s36=T s37=F s39=F s40=F s42=F s45=F
carry_s46=F s48=F s50=F s52=F s54=F s56=F s58=F s60=F s62=F
```

**Machine steps where the model differs from the real routine:**

| step | model `sum_s` | real `sum_s` | real carry |
|---|---|---|---|
| s9  (adox w0) | `0xffffffffffffffff` | `0x0000000000000000` | T |
| s13 (adox w1) | `0xffffffffffffffff` | `0x0000000000000000` | T |
| s17 (adox w2) | `0xffffffffffffffff` | `0x0000000000000000` | T |
| s21 (adox w3) | `0xffffffffffffffff` | `0x0000000000000000` | T |
| s25 (adox w4) | `0xffffffffffffffff` | `0x0000000000000000` | T |
| s29 (adox w5) | `0xefffffffffffffff` | `0xf000000000000000` | T |
| s46..s54 (sbb lows) | `0xffffffffffffffff` | `0x0000000000000000` | F |

The model's 9 output limbs, assembled:

```
model RHS = 0x1118fffffffffffffa312b3fbffffffffffefffffffffffffffffffffffff...ffff
```

The **real machine** (executed from `bignum_triple_p521.o` on this input) and the
reference residual are

```
machine   = 0x1118fffffffffffffa312b3fbfffffffffff0000...0000
goal LHS  = 0x1118fffffffffffffa312b3fbfffffffffff0000...0000
3n mod p  = 0x1118fffffffffffffa312b3fbfffffffffff0000...0000
```

So the machine is correct; the SAT model is a state that no execution of this
routine reaches. The abstraction is under-constrained in the **low seven limbs**;
the top limbs coincide because the ADOX carries realign at word 7.

## 4. The missing machine-state relationship

The first ADOX step's carry-in is `b0 = bitval(OF_4)`, and the simulator records

```
OF_4 = ~(ival (word_shl n_8 54) + ival (word_shl n_8 54)
         = ival (word_add (word_shl n_8 54) (word_shl n_8 54)))
```

i.e. the **signed overflow of the `shl $54; add rbx,rbx` doubling**, which is
exactly the 1-bit rotation (bit 8 of `n_8`). The emitted accumulation relation
for `s9` is

```
2^64 * bitval(carry_s9) + val(sum_s9)
  = val(n_0) + val(sum_s8) + 1 - bitval(ival(...) + ival(...) = ival(...))
```

The model sets that `ival` predicate to **true (no signed overflow)** while
`n_8 = 0x1b0` has `bit 8 = 1`. Hence `b0 = 0` in the model, against `b0 = 1`
in hardware, and the whole ADOX chain is shifted by one.

Why the emitted set cannot encode it:

- `ACCUMULATE_ARITH_TAC` keeps only the **linear digit equation** for each
  arithmetic step. Its accompanying flag definition
  `(2^64 <= A) <=> carry_sN` is passed to `SUBST_ALL_TAC`, which substitutes the
  *left* side `A` by the variable `carry_sN`; the occurrence of `carry_sN` in
  the retained equation is untouched and the equivalence is discarded. Every
  `carry_sN` is therefore a free Boolean. For a plain additive residue this is
  harmless (the carries telescope), but the dual-carry `adcx`/`adox` seed does
  not.
- `BITBLAST_THEN` cannot evaluate `ival`; the signed-overflow atom is an
  uninterpreted propositional atom, so no constraint links it to the bits of the
  top limb. `overflowbit8lemma` in the human proof is precisely this missing
  link: under `val n < 2^9`,
  `~(ival(shl n 54)+ival(shl n 54) = ival(add ...)) <=> bit 8 n`.

## 5. Validation of the missing relationship (decisive)

A scratch probe added the missing fact as an antecedent and re-ran the same
`CSAT_TAC` on the same 33 hypotheses and goal:

- antecedent `E <=> bit 8 n_8` (the rotation bit): **`PROBE_ROTATION_BIT closed=true`**.
- antecedent `E <=> (bit 62 t <=> bit 63 t)` (the generic doubling-overflow
  form, with `t = word_shl n_8 54`) without the shift-bit reduction:
  **`PROBE_ROTATION_BIT closed=false`**.

Interpretation: the rotation bit is the single missing relation; supplying it
turns the residual from SAT to UNSAT. The generic form alone is insufficient
only because `bit 62 (word_shl n_8 54)` is not reduced to `bit 8 n_8`
(`BIT_WORD_SHL`) by the SAT encoding.

These are satisfiability probes in a scratch harness, not proofs; no claim of a
closed proof is made from them.

## 6. Step 2 — what was attempted, and the blocker

Designed mechanism (smallest general one, selected from recovered structure,
no task id): a bridge leaf

```
BRIDGE_DOUBLE_OF_BITS:
  !t:int64. (ival t + ival t = ival(word_add t t)) <=> (bit 62 t <=> bit 63 t)
```

together with a `BIT_WORD_SHL` reduction, applied by a new tactic whenever the
disassembled slice contains an `adox` (dual carry). That would rewrite
`BRIDGE_DOUBLE_OF_BITS` then `bit 62/63 (word_shl n 54)` to `bit 8/9 n`, leaving
a purely bit-level residue for `BRIDGE_FINISH_KEEP_TAC`.

Status: **the kernel proof of `BRIDGE_DOUBLE_OF_BITS` did not close.** The
arithmetic reduction reaches the correct statement
(`MSB` gives `bit 63 w <=> 2^63 <= &val w`; `IVAL_VAL` and
`INT_VAL_WORD_ADD_CASES` reduce `ival` to `val`; the remaining goal is linear),
but `INT_ARITH` does not discharge the conditional branch where the
double-counted top bit is present. No tracked source was changed; the
unverified scratch lemma was deleted. The tree, the theorem, and the ledger are
exactly as at `51c6a5b`.

## 7. Official evaluator (unmodified, x86, `emit_x86`)

Workdir `.bench/p521diag/official-wd`, eval `eval-20261202_020616`, `num_cores=1`,
tracked 120 s budget, timeout not raised.

```
x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT: syntactic check PASSED
/eval-20261202_020616/ml_files_x86_bignum_triple_p521.ml: Compiling
/eval-20261202_020616/ml_files_x86_bignum_triple_p521.ml: Running
ANSWER_EXCEPTION: Failure("CSAT: cadical did not report UNSAT, exit 10")
PROFILE x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT 27.653 FAIL
```

`verdicts.csv`:

```
Problem,Verdict
x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT,FAIL
--,
SUMMARY,
FAIL,1
```

## 8. Tree health (verbatim)

`free -g` at start: `total 125`, `free 80`, `available 94`. Disk: 190 G avail.

```
tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.09s
tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.48s
tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 211 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test tools_derive
test result: ok. 26 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test tools_emit
test result: ok. 14 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test structure_dispatch
test result: ok. 17 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test axis_a_ledger
test result: ok. 5 passed; 0 failed; 0 ignored
```

One capped diagnostic was recorded, not retried: a direct CNF dump of the full
implication under `cap.sh --timeout 900 12G` hit `rc=134` at
`sampled_group_peak_rss_kb=12317828` (the 12 G `RLIMIT_AS` fired). It was
abandoned in favour of intercepting the evaluator's own `ntdcnf`, which stays
inside the normal memory profile (peak ≈ 0.78–0.92 GB).

## 9. Negatives

- The residual is **satisfiable on the accumulated facts**; this is an
  under-constrained abstraction, not a machine-code defect (the object was
  executed on the model's input and returns `3n mod p`).
- The Step-2 mechanism is **designed and validated in sufficiency** but **not
  proven**, so it is **not wired**. No source file was modified and no receipted
  claim of a close is made.
- `official_failure` remains the **correct** ledger status for
  `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT`.
- The failure is the single `official_failure` in the ledger; sibling
  `x86.bignum_triple_p521_alt` and `arm.bignum_triple_p521` are unaffected.
