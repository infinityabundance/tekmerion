# XCII.368 — The Go `addMulVVW1024` spec gate now evaluates the real term, and its power is measured by mutation

Task: **T11.64.3, part A** (T11.64.3 in `TODO.md`).
Tools: `tools/go_addmulvvw_concrete_gate.ml`,
`tools/run_go_addmulvvw_concrete_gate.sh`.
Frozen input (untouched): `research/specs/go-addmulvvw-statement-r2.txt`.
Superseded input (untouched): `research/specs/go-addmulvvw-statement.txt`.

## 1. The two weaknesses being fixed

- **W1 (generality).** The previous gate scraped `k_limbs`, `window` and the
  carry weight out of the statement text and then *rebuilt its own* total and
  recurrence equations from those numbers. It never evaluated the statement's
  own proposition, so a change to `Z + X * yv` (e.g. to `Z + X`) was invisible.
  The old behaviour is retained as `--selftest-reconstruct`, only for
  comparison (its per-limb recurrence string was missing a closing `)`, a
  latent bug fixed here so the path parses).
- **W2 (unmeasured power).** Four of the five vectors could not separate the
  defective statement from the corrected one. This receipt measures the gate
  the way a decoder is measured: by mutation.

## 2. What the freeze/selftest path does now

`--selftest`, `--freeze-check` and `--mutate`:

1. Extract the postcondition conjunct `(!s'. POST s' <=> ...)` from the
   statement file (balanced-parenthesis slice; no arithmetic is sliced).
2. `parse_term` it with HOL Light's own parser. The whole arithmetic and
   logical structure is parsed exactly as written: `Z + X * yv`, the carry sign,
   the window `i < 16`, the limb count `16`, the existential `?cc.`.
3. Instantiate it on a concrete vector. The only symbols that need the x86
   state model are the state atoms; each is replaced by the value the vector
   assigns under the declared interpretation (below). The replacement is a
   **structural term rewrite on the parsed term**: atoms are recognised by
   their head symbol and *their own arguments*, so a limb-count or window
   mutation inside an atom changes how that atom is read. The bounded
   `!i. i < W` is expanded at its parsed concrete `W`; the `?cc.` is witnessed
   by the vector's carry sequence.
4. Reduce the resulting ground proposition with `NUM_REDUCE_CONV`.
   `|- T` is ACCEPT; `|- F` is REJECT and the residue is printed; anything else
   is a REFUSAL.

No `K`/`W` is re-extracted to rebuild the equation. The statement's **PRE** is
read only to fix the free variables `Z` and `X`: `Z = bignum(z, kpre_z)`,
`X = bignum(x, kpre_x)` at the limb counts the PRE's own atoms use. That is what
lets the gate refuse the superseded statement, whose PRE reads `8*16 = 128`
limbs of `x` (so V0's `x_16 = 1` enters `X` although the routine multiplies 16
limbs).

### Declared interpretation

For a vector fixing pre-destination limbs `zpre(i)`, pre-source limbs `xpre(i)`
and multiplier `yv` (addresses `z=4096, x=8192, stk=12288, ra=16384`):

```
zout(i)  = true 16-limb recurrence output, i < 16
zpost(i) = zout(i) for i < 16, else zpre(i)        (routine writes 16 limbs)
cc(0)=0 ; cc(i+1) = (zpre(i)+xpre(i)*yv+cc(i)) div 2^64 ; c = cc(16)

bignum_from_memory (a,k) s' = sum_{i<k} 2^(64 i) * limb(a,i)
    limb(z,i)=zpost(i)   limb(x,i)=xpre(i)
val (read (memory :> bytes64 (word_add stk (word 32))) s') = c
val (read (memory :> bytes64 (word_add z (word (8*i)))) s') = zpost(i)
read RIP s' = ra ; read RSP s' = stk + 8 ; cc(i)=cc above
zi(i)=zpre(i) ; xi(i)=xpre(i)
```

In the bare stamped kernel the s2n identifiers (`bignum_from_memory`, `read`,
`val`, `word_add`, `word`, `RIP`, `RSP`) are not defined constants; the parser
invents them as free variables. The rewrite therefore matches them by
**variable name**.

## 3. The parsed postcondition (r2), verbatim from `--freeze-check`

```
PARSED_POST forall (s':?143072).
    (POST:?143072->bool) (s':?143072) <=>
    (read:?143073->?143072->?143074) (RIP:?143073) (s':?143072) =
    (ra:?143074) /\
    (read:?143073->?143072->?143074) (RSP:?143073) (s':?143072) =
    (word_add:?143078->?143077->?143074) (stk:?143078)
    ((word:num->?143077) 8) /\
    0 <=
    (val:?143074->num)
    ((read:?143073->?143072->?143074)
     ((memory:?143076->?143075->?143074->?143073) (:> :?143076)
      (bytes64:?143075)
     ((word_add:?143078->?143077->?143074) (stk:?143078)
     ((word:num->?143077) 32)))
    (s':?143072)) /\
    (val:?143074->num)
    ((read:?143073->?143072->?143074)
     ((memory:?143076->?143075->?143074->?143073) (:> :?143076)
      (bytes64:?143075)
     ((word_add:?143078->?143077->?143074) (stk:?143078)
     ((word:num->?143077) 32)))
    (s':?143072)) <=
    yv /\
    yv < 2 EXP 64 /\
    (bignum_from_memory:?143078#num->?143072->num) ((z:?143078),16)
    (s':?143072) +
    2 EXP (64 * 16) *
    (val:?143074->num)
    ((read:?143073->?143072->?143074)
     ((memory:?143076->?143075->?143074->?143073) (:> :?143076)
      (bytes64:?143075)
     ((word_add:?143078->?143077->?143074) (stk:?143078)
     ((word:num->?143077) 32)))
    (s':?143072)) =
    Z + X * yv /\
    (exists cc.
         cc 0 = 0 /\
         cc 16 =
         (val:?143074->num)
         ((read:?143073->?143072->?143074)
          ((memory:?143076->?143075->?143074->?143073) (:> :?143076)
           (bytes64:?143075)
          ((word_add:?143078->?143077->?143074) (stk:?143078)
          ((word:num->?143077) 32)))
         (s':?143072)) /\
         (forall i.
              i < 16
              ==> (val:?143074->num)
                  ((read:?143073->?143072->?143074)
                   ((memory:?143076->?143075->?143074->?143073) (:> :?143076)
                    (bytes64:?143075)
                   ((word_add:?143078->?143077->?143074) (z:?143078)
                   ((word:num->?143077) (8 * i))))
                  (s':?143072)) +
                  2 EXP 64 * cc (i + 1) =
                  zi i + xi i * yv + cc i /\
                  cc (i + 1) < 2 EXP 64))
```

## 4. Real-term verdicts: old REJECT, r2 ACCEPT

`tools/run_go_addmulvvw_concrete_gate.sh` (default `--selftest OLD NEW`):

```
GATE statement=.../go-addmulvvw-statement.txt path=real-term
VEC V0_falsifier = REJECT  [z=0, x_0..15=0, x_16=1, y=1]
  RESIDUE 0 + 2 EXP (64 * 16) * 0 =
0 +
179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137216 *
1
VEC V1_zero = ACCEPT  [z=0, x=0, y=0]
VEC V2_single = ACCEPT  [z_0=3, x_0=2, y=5]
VEC V3_max = ACCEPT  [z_i=x_i=2^64-1 for i<16, y=2^64-1]
VEC V4_carry = ACCEPT  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1]
VEC V5_beyond16 = ACCEPT  [z_0=3, x_0=2, y=5, z_16=7 (pre-destination limb beyond the window)]
VERDICT .../go-addmulvvw-statement.txt = REJECT
GATE statement=.../go-addmulvvw-statement-r2.txt path=real-term
VEC V0_falsifier = ACCEPT  [z=0, x_0..15=0, x_16=1, y=1]
VEC V1_zero = ACCEPT  [z=0, x=0, y=0]
VEC V2_single = ACCEPT  [z_0=3, x_0=2, y=5]
VEC V3_max = ACCEPT  [z_i=x_i=2^64-1 for i<16, y=2^64-1]
VEC V4_carry = ACCEPT  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1]
VEC V5_beyond16 = ACCEPT  [z_0=3, x_0=2, y=5, z_16=7 (pre-destination limb beyond the window)]
VERDICT .../go-addmulvvw-statement-r2.txt = ACCEPT
=== SELFTEST old=REJECT new=ACCEPT falsifier=V0_falsifier ===
=== CONCRETE_GATE_OK ===
```

The residue is the false total equation at V0: the left side is
`bignum(z,128)s' + 2^1024*0 = 0`; the right side is
`Z + X*yv = 0 + 2^1024*1`. The superseded PRE read 128 limbs of `x`, so
`X = 2^1024`, while the routine only ever touched 16 limbs. `0 = 2^1024` is
false.

`--freeze-check`:

```
=== FREEZE-CHECK .../go-addmulvvw-statement-r2.txt = PASS ===   (all six vectors ACCEPT)
=== FREEZE-CHECK .../go-addmulvvw-statement.txt    = FAIL ===   (V0 REJECT)
```

## 5. Reconstruction is still available and still blind (W1)

`--selftest-reconstruct OLD NEW`:

```
=== SELFTEST(recon) old=REJECT new=ACCEPT ===
```

The reconstruction still separates old from r2 (its PRE limb count is 128 vs
16), but it **accepts every postcondition mutant below**, including M6. That is
exactly the W1 defect: it rebuilds `Z + X*yv` and cannot see the text change.

## 6. Mutation table (r2: six vectors × six mutants)

`tools/run_go_addmulvvw_concrete_gate.sh --mutate`

```
MUTANT M1: limb count 16 -> 15 in the postcondition bignum_from_memory
MUTROW M1 V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT recon=ACCEPT => REJECTED
MUTANT M2: limb count 16 -> 17 in the postcondition bignum_from_memory
MUTROW M2 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT recon=ACCEPT => REJECTED
MUTANT M3: limbs vs bytes: 16 -> 8 * 16 (128 limbs)
MUTROW M3 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT recon=ACCEPT => REJECTED
MUTANT M4: flip the carry sign: `+ cc i` -> `- cc i`
MUTROW M4 V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT recon=ACCEPT => REJECTED
MUTANT M5: wrong window in the per-limb recurrence: `i < 16` -> `i < 15`
MUTROW M5 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT recon=ACCEPT => EQUIVALENT
MUTANT M6: RHS `Z + X * yv` -> `Z + X`
MUTROW M6 V0_falsifier=A V1_zero=A V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT recon=ACCEPT => REJECTED
M6_DEMO real=REJECT reconstruction=ACCEPT (reconstruction rebuilds Z + X*yv and cannot see `Z + X*yv -> Z + X`)
EQUIVALENT: M5 (total + recurrence(i<15) + cc(16)=c imply recurrence(i=15) by telescoping; with c <= yv < 2^64 the window-15 body is logically equivalent to r2, so no vector can kill it)
MUTATE_RESULT: no defective survivors (6 mutants)
=== MUTATION_GATE_OK ===
```

`A` = accept, `R` = reject, `X` = refusal. `real` is the real-term gate;
`recon` is the old reconstruction. The mutants are generated deterministically
from r2, inside the postcondition block only, and written to
`research/specs/mutants/M1.txt … M6.txt`.

- M1 is killed by V3/V4 (the 16th written limb is dropped from the sum but the
  carry weight `2^1024` stays).
- M2 and M3 are killed by **V5**, the vector added for them: V5 sets the
  pre-destination limb just beyond the written window (`z_16 = 7`, admissible
  because the PRE constrains only `bignum(z,16)` and the routine's `MAYCHANGE`
  covers only the first 16 limbs), so a 17- or 128-limb read sees an extra
  `7·2^1024`.
- M4 is killed by V3/V4 (nonzero carries expose the sign flip).
- M6 is killed by V2/V3/V4/V5.

### M6: the specific demonstration that W1 is fixed

r2's total equation line is

```
           Z + X * yv /\
```

and `research/specs/mutants/M6.txt` has

```
           Z + X /\
```

The real-term gate parses the mutated line and rejects it. At V2 the residue is

```
DUMPVEC V2_single = REJECT
  RESIDUE 13 + 2 EXP (64 * 16) * 0 = 3 + 2
```

i.e. `13 = 5`. The reconstruction accepts M6 (`recon=ACCEPT`), because it writes
its own `Z + X*yv` from the parsed dimension numbers and never reads the
statement's right-hand side.

At M4/V3 the real-term residue shows the sign flip directly:

```
DUMPVEC V3_max = REJECT
  RESIDUE 18446744073709551615 + 2 EXP 64 * 18446744073709551615 =
18446744073709551615 +
18446744073709551615 * 18446744073709551615 - 18446744073709551615
```

## 7. M5 is an equivalent mutant, not a gate defect

Every mutant except M5 is killed by a vector. M5 (`i < 16 -> i < 15` in the
per-limb recurrence) is **not killable**, because it is logically equivalent to
r2, not because the gate is weak.

Let `B = 2^64`. M5's recurrence constrains `i < 15`; it keeps `cc(0)=0`,
`cc(16)=c`, and (outside the existential) `c <= yv < B`. Write `eq_i` for
`z'_i + B·cc(i+1) = z_i + x_i·yv + cc(i)`. Multiplying `eq_i` by `B^i` and
summing `i = 0..14` telescopes to

```
Σ_{i<15} z'_i·B^i + cc(15)·B^15 = Σ_{i<15} z_i·B^i + (Σ_{i<15} x_i·B^i)·yv + cc(0).
```

The retained total equation (K=16) is

```
Σ_{i<16} z'_i·B^i + c·B^16 = Σ_{i<16} z_i·B^i + (Σ_{i<16} x_i·B^i)·yv.
```

Subtracting the first from the second and dividing by `B^15` gives

```
z'_15 + B·c = z_15 + x_15·yv + cc(15),
```

which is exactly `eq_15` with `cc(16)=c`. The retained `c <= yv < B` also gives
`cc(16) < B`. So the same `cc` satisfies r2's `i = 15` clause; the converse is
immediate (r2 has strictly more constraints). Hence the window-15 body is
logically equivalent to r2 and no concrete vector can tell them apart.

The gate therefore classifies M5 as `EQUIVALENT` (with this reason printed) and
does **not** count it as a survivor. `--mutate` exits `0` because there are no
defective survivors. This is a declared analytic classification backed by the
derivation above, not a machine-checked HOL theorem; it is recorded here so the
claim is auditable.

## 8. Reproducibility

Frozen digests, before and after the work (unchanged):

```
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e  research/specs/go-addmulvvw-statement.txt
```

`tools/cap.sh` summary lines for the runs above (all through the runner, one
process at a time):

```
selftest            cap.sh: group=1954406 rc=0 sampled_group_peak_rss_kb=62984 max_process_vmhwm_kb=63144
selftest-reconstruct cap.sh: group=1952328 rc=0 sampled_group_peak_rss_kb=75680 max_process_vmhwm_kb=75680
freeze-check r2     cap.sh: group=1953090 rc=0 sampled_group_peak_rss_kb=63628 max_process_vmhwm_kb=63724
freeze-check old    cap.sh: group=1953259 rc=1 sampled_group_peak_rss_kb=62592 max_process_vmhwm_kb=62592
mutate              cap.sh: group=1954657 rc=0 sampled_group_peak_rss_kb=70784 max_process_vmhwm_kb=70784
```

Rust regression suite (nothing in `src/` was changed):

```
$ tools/cap.sh --timeout 1500 8G -- cargo test --offline --lib
test result: ok. 774 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1953454 rc=0 sampled_group_peak_rss_kb=25968 max_process_vmhwm_kb=26256
```

## 9. Files

- `tools/go_addmulvvw_concrete_gate.ml` — real-term evaluator
  (`parse_term` + structural atom rewrite + `NUM_REDUCE_CONV`), the
  reconstruction path kept as `--selftest-reconstruct`, and `--mutate` /
  `--dump`.
- `tools/run_go_addmulvvw_concrete_gate.sh` — passes `--selftest`,
  `--selftest-reconstruct`, `--freeze-check`, `--dump` and `--mutate` through,
  still under `tools/cap.sh 12G`.
- `research/specs/mutants/M1.txt … M6.txt` — deterministic mutants of r2.
- `TODO.md` — T11.64.3 note.
- This receipt.

## 10. Scope note

Part A only. The freeze-policy enforcement "in code across every freeze writer,
not a printed verdict" is a separate part and is deliberately **not** done here;
`src/**` is untouched.
