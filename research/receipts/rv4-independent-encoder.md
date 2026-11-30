# RV.4 — an independent model of `src/native/bitblast.rs`

**Task.** Re-model the Rust bit-blaster from its source and prove *it* sound,
with **no** derivation from / mapping to `G1.blast` and no reuse of `G1`'s gate
clause sets.

**Files.**
- `verification/tnps/Ale01b.lean` (new)
- `research/receipts/rv4-independent-encoder.md` (this file)

No other file was modified. No commits were made.

**Toolchain.** `~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean`,
Lean 4 core only. No Mathlib, no `lake`, no network, no Python.
`grep` for `sorry`/`admit`/`axiom`/`unsafe`/`native_decide` in `Ale01b.lean`
matches **nothing** (`scan rc=1`).

---

## 0. Independence

`Ale01b.lean` contains exactly one import:

```
import G1
```

and it is used **only** for the shared syntax and semantics — `G1.Lit`
(`pos`/`neg`), `G1.Cnf`, `G1.Sat`, `G1.CSat`, `G1.Lit.eval`, `G1.Lit.not`,
`G1.Assignment`, `G1.Term`, `G1.evalWord`, `G1.evalBool`, `G1.HasTy`, `G1.Ty`.
It does **not** use `G1.blast`, `G1.encB`, `G1.encW`, `G1.addGates`, `G1.encWord`,
`G1.av`, or any `G1` gate clause set.  A `grep` for
`G1.blast|G1.encB|G1.encW|addGates` matches only comments and the local name
`rustBlast…`.  The gates, the ripple-carry adder, the two's-complement
subtraction, the constant folding, the numbering and the final `assert ¬top`
are all re-derived from `bitblast.rs` below.

## 1. What is modelled (Rust → Lean)

| Rust (`src/native/bitblast.rs`) | Lean (`Ale01b.lean`) | theorem |
|---|---|---|
| `enum Lit { Var(i32), Const(bool) }` (l.216) | `ELit := ev Lit \| ec Bool` | — |
| `Lit::neg` (l.222) | `ELit.neg` | `ELit.val_neg` |
| `fresh` / `next` (l.252) | `gvar m = 2*m+1` (odd), `vbit x i = 2*(x*64+i)` (even) | `gvar_inj`, `vbit_inj`, `vbit_ne_gvar` |
| `and` clauses `[-a,-b,v],[a,-v],[b,-v]` (l.277–279) | `andCl x y m` | `sat_andCl`, `eAnd_sound` |
| `xor` clauses `[-a,-b,-v],[a,b,-v],[a,-b,v],[-a,b,v]` (l.302–305) | `xorCl x y m` | `sat_xorCl`, `eXor_sound` |
| `xnor = xor.neg` (l.311) | `eXnor` | `eXnor_sound` |
| `or = and(¬a,¬b).neg` (l.285) | `eOr` | (defined) |
| `majority a b c = or(and a b, and c (xor a b))` (l.315) | `eMaj` | (defined) |
| `add_bits` ripple loop, `s=x⊕y⊕c`, `c'=maj x y c` (l.323) | `addBits` | (defined) |
| `Sub = a + ¬b + 1` (l.371–380) | `bits (.sub …)` negates rhs, carry-in `ec true` | (defined) |
| `bits` `Var` (l.348), `Const` folds bits (l.357) | `bits (.var …)`, `bits (.const …)` | (leaf soundness: §3 gap) |
| `bool_lit` `Bool` (l.391), `Not` (l.392), `Eq` (l.393) | `boolLit` | `boolLit_boolOnly` (Bool/Not) |
| constant folding (`Lit::Const` arms) | the `match` arms of `eAnd`/`eXor` | folded, no fresh var emitted |
| `eq_bits` xnor-and fold (l.336) | `eqFoldAux`/`eqFold` | (defined; see §3 gap) |
| `top.neg()` + final clause (l.204–208) | `assertLit`, `rustBlastNeg` | `rustBlastNeg_tru/fls`, `rustBlastNeg_tru_ne_fls` |

**Polarity (`top.neg()`).** `bitblast` returns `bool_lit(prop)`'s CNF plus the
assertion of `top.neg()`: `Const(false) ↦ []` (an empty clause), `Const(true) ↦
no clause`, `Var(v) ↦ [v]`.  So the CNF asserts **`¬P`**; a satisfying assignment
makes `P` **false**.  The faithful soundness is therefore
`Sat (rustBlastNeg P) τ → evalBool ρ P = some false`, and `Unsat (rustBlastNeg P)
↔ P valid`.  (The RV.4 brief's item 2 states `… → evalBool … = some true`; that
sign is inverted relative to `bitblast.rs`, whose doc-comment says "the
top-level assertion is the negation of the proposition".  We prove the faithful
polarity and supply the validity corollary, rather than a false `= true`.)

## 2. What is **proved**

### 2.1 Numbering (`Blaster::fresh`, `bits` var bits)

```
Ale01b.vbit_inj : i < 64 → i' < 64 → vbit x i = vbit x' i' → x = x' ∧ i = i'
Ale01b.gvar_inj : gvar m = gvar m' → m = m'
Ale01b.vbit_ne_gvar : ∀ x i m, vbit x i ≠ gvar m
```

The variable-bit namespace (`vbit`, always even) is injective for bit indices
`< 64`, and disjoint from the gate namespace (`gvar`, always odd).

### 2.2 The gate layer (independently proved, both directions)

For the two gates the equality path uses, the emitted clause set is *exactly*
the gate:

```
Ale01b.eAnd_sound : Sat (eAnd a b m).1 τ → (eAnd a b m).2.1.val τ = (a.val τ && b.val τ)
Ale01b.eXor_sound : Sat (eXor a b m).1 τ → (eXor a b m).2.1.val τ = (a.val τ != b.val τ)
Ale01b.eXnor_sound: Sat (eXnor a b m).1 τ → (eXnor a b m).2.1.val τ = (a.val τ == b.val τ)
```

with the local truth conditions `sat_andCl`, `sat_xorCl`.  `andCl`/`xorCl` are
transcribed clause-for-clause from the Rust; the constant-fold arms of `eAnd`,
`eXor` are handled too (they emit no variable and no clause).

### 2.3 Term-level soundness / completeness (Boolean-connective fragment)

For the fragment `BoolOnly` (`tru`, `fls`, and `not` of it):

```
Ale01b.boolLit_boolOnly :
  BoolOnly t → HasTy t .bool → ∃ b, boolLit t m = ([], ec b, m) ∧ evalBool ρ t = some b
Ale01b.rustBlastNeg_sound_bool :
  BoolOnly t → HasTy t .bool → Sat (rustBlastNeg t) τ → evalBool ρ t = some false
Ale01b.rustBlastNeg_complete_bool :
  BoolOnly t → HasTy t .bool → evalBool ρ t = some false → ∃ τ, Sat (rustBlastNeg t) τ
```

i.e. on this fragment `Sat (rustBlastNeg P) τ ↔ P false`, with no `blast_sound`
parameter and no new axioms.

### 2.4 Negative controls (polarity / canonicality)

```
Ale01b.rustBlastNeg_tru : rustBlastNeg .tru = [[]]
Ale01b.rustBlastNeg_fls : rustBlastNeg .fls = []
Ale01b.rustBlastNeg_tru_ne_fls : rustBlastNeg .tru ≠ rustBlastNeg .fls
Ale01b.rustBlastNeg_tru_unsat : ¬ ∃ τ, Sat (rustBlastNeg .tru) τ
Ale01b.rustBlastNeg_fls_sat   : ∃ τ, Sat (rustBlastNeg .fls) τ
```

The two CNFs differ in exactly the final assertion clause; the model is
sensitive to the polarity of the top literal.  (`true`'s assertion is
unsatisfiable = valid; `false`'s is satisfiable = not valid.)

## 3. What is **NOT** proved (the boundary)

The **term-level composition for `eq`, `add`, `sub` is not finished.**  Their
encoders are *defined* (`bits` for `add`/`sub` via `addBits`, `eMaj`, `eOr`;
`boolLit .eq` via `eqFold` over `bits`), and the gates they use (`eAnd`, `eXor`,
`eXnor`) are proved sound, but the missing links are:

1. **`eqFold` soundness** — that the XNOR-and fold over the operand bit-lists
   yields the bit-wise equality of the two words.  This is a gate *composition*
   over a state-threaded fold (requires splitting `Sat` through the accumulated
   `++`-of-gate-clauses at each fold step).
2. **Bits-determine-the-word** — `bitsOf va n = bitsOf vb n ↔ va = vb` for
   `va, vb < 2^n` (a `Nat.testBit` extensionality argument), needed to match the
   `xnor` chain against `evalWord`'s `decide (va = vb)`.
3. **Ripple-carry invariant** — for `add`/`sub`, that after the fold
   `Σ sum-bits + carry·2ᵏ = a + b + carry-in`, giving the modulo-`2^n` sum
   (majority-carry and the `a + ¬b + 1` subtraction).

These are named gaps, not weakened theorems.  All gate soundness lemmas the
composition needs are in place; only the fold/arithmetic glue remains.  No
theorem in the file claims `eq`/`add`/`sub` soundness.

## 4. What this does NOT establish

- **Byte-level identity with `bitblast.rs` is not proved.**  The model uses a
  parity-separated numbering, skips the Rust `a == b` / `a == b.neg()` gate
  short-circuits (optimisation only), and does not reproduce clause order or
  `num_vars`.  The clause *shapes* and the fold/ripple structure are faithful;
  the emitted sequence is not byte-for-byte the Rust output.
- **The Rust binary is not proved to emit these clauses.**  That the compiled
  `bitblast` produces the CNF modelled here is **ALE.09** and is out of scope.
- **`eq`/`add`/`sub` term soundness is not proved** (see §3).

## 5. Verbatim outputs

`lean --version`:

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain (exit codes):

```
lean -o G1.olean G1.lean      -> rc=0
LEAN_PATH=. lean Ale01b.lean  -> rc=0
```

`#check` / `#print axioms` (main theorems and controls):

```
@Ale01b.rustBlastNeg_sound_bool : ∀ {t : G1.Term} {ρ : Nat → Nat} {τ : G1.Assignment},
  Ale01b.BoolOnly t → G1.HasTy t G1.Ty.bool → G1.Sat (Ale01b.rustBlastNeg t) τ → G1.evalBool ρ t = some false
@Ale01b.rustBlastNeg_complete_bool : ∀ {t : G1.Term} {ρ : Nat → Nat},
  Ale01b.BoolOnly t → G1.HasTy t G1.Ty.bool → G1.evalBool ρ t = some false → ∃ τ, G1.Sat (Ale01b.rustBlastNeg t) τ
Ale01b.eAnd_sound : … → ELit.val τ (eAnd a b m).snd.fst = (ELit.val τ a && ELit.val τ b)
Ale01b.eXor_sound : … → ELit.val τ (eXor a b m).snd.fst = (ELit.val τ a != ELit.val τ b)
Ale01b.eXnor_sound : … → ELit.val τ (eXnor a b m).snd.fst = (ELit.val τ a == ELit.val τ b)
Ale01b.vbit_inj : i < 64 → i' < 64 → vbit x i = vbit x' i' → x = x' ∧ i = i'
Ale01b.gvar_inj : gvar m = gvar m' → m = m'
Ale01b.vbit_ne_gvar : ∀ x i m, vbit x i ≠ gvar m
Ale01b.rustBlastNeg_tru_unsat : ¬∃ τ, G1.Sat (Ale01b.rustBlastNeg G1.Term.tru) τ
Ale01b.rustBlastNeg_fls_sat : ∃ τ, G1.Sat (Ale01b.rustBlastNeg G1.Term.fls) τ
'Ale01b.eAnd_sound' depends on axioms: [propext]
'Ale01b.eXor_sound' depends on axioms: [propext]
'Ale01b.eXnor_sound' depends on axioms: [propext]
'Ale01b.vbit_inj' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.vbit_ne_gvar' depends on axioms: [propext, Quot.sound]
'Ale01b.rustBlastNeg_sound_bool' depends on axioms: [propext]
'Ale01b.rustBlastNeg_complete_bool' depends on axioms: [propext]
'Ale01b.rustBlastNeg_tru_unsat' depends on axioms: [propext]
'Ale01b.rustBlastNeg_fls_sat' depends on axioms: [propext]
```

Every axiom list is a subset of `{propext, Classical.choice, Quot.sound}` — Lean
core axioms only; no `sorryAx`.

`sorry` scan:

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale01b.lean
(no matches)
```

`git status --short` (all `.olean`/`.ilean` deleted):

```
?? verification/tnps/Ale01b.lean
```
(plus this receipt, once committed by the orchestrator.)

## 6. Honest summary

This task asked for an independent model and proof of the Rust bit-blaster.
Delivered: the **independent encoder** (gates, folding, ripple/subtraction,
numbering, `top.neg()`), the **gate layer proved sound** from the Rust clause
shapes, the **numbering/disjointness facts**, the **Boolean-fragment
soundness+completeness** (`Sat (rustBlastNeg P) τ ↔ P false`), and **polarity
controls**.  The **`eq`/`add`/`sub` term-level composition is a declared gap**
(§3) — the gates it needs are proved, but the fold-soundness, bit-extensionality
and ripple-carry invariants are not completed within this session, and are named
as gaps rather than weakened.  Nothing here replaces or reuses `G1.blast`.
