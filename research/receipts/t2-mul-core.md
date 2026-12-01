# T2 multiplication-slice — kernel-checked column-sum core (0 hypotheses)

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Artefacts:** `tools/bridge_mul.ml` (certificates) and
  `tools/bridge_mul_check.ml` (driver: `needs "arm/proofs/base.ml"` + the
  verbatim body + per-lemma `hyps` prints).
- **Status:** the reusable **algebraic core** of the multiplication column sum is
  proven and checkable in the full word environment. This is a *lemma library*,
  not a closure: no emitted task was closed (see *Scope*).

## What is proven (all 0 hypotheses)

| lemma | content |
|---|---|
| `DIV_LT_SELF` | `0<n /\ m<n*n ==> m DIV n < n` (bound so a high limb fits) |
| `MUL_LIMB_REGROUP` | `(2^(64i)·a)·(2^(64j)·b) = 2^(64(i+j))·(a·b)` (EXP_ADD regroup) |
| `MUL_PARTIAL_LIFT` | `val lo + 2^64·val hi = val a·val b` for the `mul`/`umulh` split of a 64×64 product |
| `BIGNUM_OF_WORDLIST_LIMB_SUM` | `bignum_of_wordlist l = nsum {i<len l} 2^(64i)·val(EL i l)` (via `BIGDIGITSUM_WORKS_GEN` + `BIGDIGIT_BIGNUM_OF_WORDLIST`) |
| `LIMB_POLY_EXPAND` | `bignum A · bignum B = nsum_i nsum_j 2^(64(i+j))·(A_i·B_j)` — the checked convolution |
| `MOD_CANCEL_COPRIME` | T6 general form: `coprime(c,p) /\ a,b<p /\ (c·a)MOD p=(c·b)MOD p ==> a=b` |

`MUL_PARTIAL_LIFT` is exactly the `arm_MUL`/`arm_UMULH` split
(`arm_MUL` writes `word(val a·val b)`, `arm_UMULH` writes
`word((val a·val b) DIV 2^64)`; `val` of the low word is `(val a·val b) MOD 2^64`
by `VAL_WORD`, and the high word is `< 2^64` by `DIV_LT_SELF`, so
`VAL_WORD_EQ` applies). `LIMB_POLY_EXPAND` distributes the product of the two
limb sums into a double sum (`NSUM_RMUL`/`NSUM_LMUL`), regroups each term
(`MUL_LIMB_REGROUP`), and that is the sum the column route needs.

**Formulation note (measured).** The convolution is stated as a **nested double
`nsum`**, `nsum {i} (\i. nsum {j} (\j. 2^(64(i+j))·A_i·B_j))`, not as a single
pair-set `nsum {i,j | …}`. Reason: the library's `NSUM_NSUM_PRODUCT` states the
pair-set form with a *dependent* inner set `t i`; matching a constant inner set
against `t i` is a higher-order match that HOL Light's `MATCH_MP_TAC` declines
(`Failure("MATCH_MP_TAC: No match")`). The nested form is the same sum over the
same `(i,j)` and is what the column route iterates, so this is a presentation
choice, not a weaker statement.

## Kernel check (command run, verbatim output)

The driver is inlined with `inline_load.ml` (so `needs` resolve at compile time),
compiled against the pinned native `hol_lib.cmxa`, and run under the mandatory
cap. `.bench/mul-bridge/run.sh` performs exactly:

```
HOLLIGHT_DIR=.bench/hol-light-stamp2
HOLLIGHT_LOAD_PATH=.bench/s2n-bignum
eval "$(opam env --switch $HOLLIGHT_DIR --set-switch)"
ocaml $HOLLIGHT_DIR/inline_load.ml .bench/mul-bridge/driver.ml .bench/mul-bridge/inlined.ml
OCAMLRUNPARAM=l=2000000000 ocamlopt.byte -pp "$($HOL/hol.sh -pp)" -I $HOL -I +unix \
  -c $HOL/hol_lib.cmxa inlined.ml -o inlined.cmx -w -a
ocamlfind ocamlopt -package zarith,unix -linkpkg $HOL/hol_lib.cmxa -I $HOL inlined.cmx -o check.exe
tools/cap.sh 12G -- check.exe
```

Verbatim stdout/rc (`free -g` before: 88 GB available):

```
INLINED lines=43847
COMPILED check.exe
RUN rc=0
DIV_LT_SELF hyps=0
MUL_LIMB_REGROUP hyps=0
MUL_PARTIAL_LIFT hyps=0
BIGNUM_OF_WORDLIST_LIMB_SUM hyps=0
LIMB_POLY_EXPAND hyps=0
MOD_CANCEL_COPRIME hyps=0
BRIDGE_MUL_CHECKS_DONE
cap.sh: group=931174 rc=0 sampled_group_peak_rss_kb=146836 max_process_vmhwm_kb=146900
```

`hyps=0` = genuine HOL Light kernel theorems. **Inference count not reported:**
this kernel's `thm` carries a dependency mask, not an inference counter, and the
TacticTrace `tracer` is absent in this tree (same limitation as
`t2-mul-human-baseline.md`).

## Scope — what is and is not done

- **Done:** the algebraic engine the column sum needs, kernel-checked, plus the
  T6 coprime-cancellation general form.
- **Not done (P3, stretch):** no end-to-end close. `src/tools/emit.rs` has **no
  `mul`/`sqr` operation** (`post_text_entry` handles only
  `add/sub/neg/triple/half`; op dispatch has no multiplication branch), and
  `emit.rs` was left byte-identical per the brief. The blocking subgoals for a
  close are therefore two, in order: (1) an additive emitter/wiring change to
  route `arm.bignum_sqr_4_8`/`arm.bignum_mul_4_8` (`a EXP 2` / `a*b`); (2) a
  tactic that, after `ARM_ACCSTEPS_TAC` simulation of the Karatsuba object,
  applies `MUL_PARTIAL_LIFT` to each partial product, telescopes the carries,
  and hands the surviving polynomial identity to `LIMB_POLY_EXPAND`. The range
  obligation (limbs < 2^64, accumulators not silently overflowing) must be
  discharged by a separate check — the algebraic identity alone does not catch a
  silently-overflowing register (the CryptoLine trap named in the T2 controls).
