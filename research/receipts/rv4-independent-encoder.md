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

---

# Addendum (RV.4 continuation) — items 1–4 and full-fragment *soundness* closed

**This addendum supersedes §3 for the `eq`/`add`/`sub` *soundness* direction and
for the three previously-named glue lemmas.**  §3 above is kept verbatim as the
earlier state of the record; where it says "not proved" it is now historical.
What remains a gap is recorded precisely at the end.

`import G1` is still used only for shared syntax/semantics (`Lit`, `Cnf`, `Sat`,
`CSat`, `Assignment`, `Term`, `evalWord`, `evalBool`, `HasTy`, `Ty`,
`evalWord_some`, `evalWord_lt`).  The independence grep is clean: the only
occurrences of the string `G1.blast` in `Ale01b.lean` are in the header comment
that says the model does *not* use it — no code references `G1.blast`, `G1.encB`,
`G1.encW`, `G1.addGates`, `G1.encWord` or `G1.av`.

## 7.1 The glue lemmas that were named in §3 — now proved

```
Ale01b.bitsOf_determine : bitsOf va n = bitsOf vb n → va % 2^n = vb % 2^n
Ale01b.bitsOf_congr     : va % 2^n = vb % 2^n → bitsOf va n = bitsOf vb n
```
(item 1 — bits determine the masked value, and the converse, via `Nat.testBit`
extensionality and `Nat.testBit_lt_two_pow`.)

```
Ale01b.eqFoldAux_prefix : Sat (eqFoldAux acc cl ps m).1 τ → Sat cl τ
Ale01b.eqFoldAux_sound  :
  Sat (eqFoldAux acc cl ps m).1 τ →
    ELit.val τ (eqFoldAux acc cl ps m).snd.fst = (ELit.val τ acc && conjEq ps τ)
Ale01b.eqFold_sound     :
  Sat (eqFold ps m).1 τ → ELit.val τ (eqFold ps m).snd.fst = conjEq ps τ
```
(item 2 — the XNOR-and fold.  The stated obstacle, "splitting `Sat` through the
accumulated clause list", is solved by `eqFoldAux_prefix`: the accumulated `cl`
is a *prefix* of the produced clause list, so `Sat` of the whole implies `Sat cl`,
which then splits the per-gate clauses.  `conjEq` is the right-fold conjunction of
pairwise XNOR values.)

```
Ale01b.conjEq_zip_iff :
  la.length = lb.length →
    (conjEq (la.zip lb) τ = true ↔
      bval (la.map (·.val τ)) = bval (lb.map (·.val τ)))
Ale01b.bits_eq : l1.length = l2.length → bval l1 = bval l2 → l1 = l2
Ale01b.bval_lt : bval l < 2 ^ l.length
Ale01b.bval_neg : bval (l.map (!·)) = 2^l.length - 1 - bval l
```
(the equality bridge: the chain is `true` exactly when the two bit-lists have
equal value; and the two's-complement bookkeeping for `sub`.)

```
Ale01b.addBits_sound :
  Sat (addBits ps carry m).1 τ →
    bval (sum) + bit (carryOut) * 2^ps.length
      = bval (ps.map fst) + bval (ps.map snd) + bit carry
Ale01b.addBits_len : (addBits ps c m).snd.fst.length = ps.length
Ale01b.bits_length : HasTy t (.bitvec n) → (bits t m).snd.fst.length = n
```
(item 3 — the ripple-carry invariant `Σ sumᵢ·2ⁱ + carry·2ᵏ = a + b + carryIn`.)

## 7.2 Item 4 — subtraction `a + ¬b + 1`

The `sub` arm of `bits` is `addBits (bits a ⋈ (bits b).map neg) (ec true)`.  Its
soundness is folded into `bits_val` (§7.3): on a satisfying assignment the
rhs literals evaluate to the complemented bits, `bval` of a complemented list is
`2^w − 1 − bval` (`bval_neg`), and the carry-in is `1`, so
`bval(sum) ≡ a + (2^w − 1 − b) + 1 ≡ a_ val + 2^w − b_val (mod 2^w)`, matching
`evalWord`'s `(x + 2^n − y) % 2^n` (two's-complement subtraction).  The width-
modulo step uses `Nat.add_mul_mod_self_right` and `bval_lt`.

## 7.3 Item 5 — term-level soundness for the **full** modelled fragment

```
Ale01b.bits_val :
  HasTy t (.bitvec n) → agrees τ ρ → evalWord ρ t = some v →
    Sat (bits t m).1 τ → bval ((bits t m).2.1.map (·.val τ)) = v
```
(word value of a `bits` result: `var`, `const`, `add`, `sub` all covered).

```
Ale01b.evalBool_some : HasTy t .bool → ∃ b, evalBool ρ t = some b
Ale01b.boolLit_sound :
  HasTy t .bool → agrees τ ρ → evalBool ρ t = some b →
    Sat (boolLit t m).1 τ → ELit.val τ (boolLit t m).2.1 = b
Ale01b.rustBlastNeg_sound :
  HasTy t .bool → agrees τ ρ → Sat (rustBlastNeg t) τ → evalBool ρ t = some false
```

The `eq` arm of `boolLit_sound` is where `conjEq_zip_iff` + `bits_val` pay off:
the final literal equals `decide (va = vb)`.  `rustBlastNeg_sound` keeps the
established polarity (`bitblast.rs` asserts `top.neg()`, so `Sat → P false`),
and covers **all eight constructors** `tru, fls, not, eq, add, sub, var, const`
(for `var`/`const` the `.bool` typing is impossible and the arm is vacuous).

### Coverage table — Rust construct → model → theorem

| Rust construct (`bitblast.rs`) | Lean model | Status | Theorem |
|---|---|---|---|
| `bits` var-bit read | `bits .var` | **proved** | `bits_val` (`var` arm) |
| constant pin (`Literal`) | `bits .const` | **proved** | `bits_val` (`const` arm) |
| `and` gate (`andCl`) | `eAnd`/`andCl` | **proved (sound)** | `sat_andCl`, `eAnd_sound` |
| `xor` gate (`xorCl`) | `eXor`/`xorCl` | **proved (sound)** | `sat_xorCl`, `eXor_sound` |
| `xnor` = `xor(...).neg()` | `eXnor` | **proved (sound)** | `eXnor_sound` |
| `or` = `and(¬,¬).neg()` | `eOr` | **proved (sound)** | `eOr_sound` |
| `majority` | `eMaj` | **proved (sound)** | `eMaj_sound` |
| ripple-carry `add` | `addBits`/`bits .add` | **proved (sound)** | `addBits_sound`, `bits_val` (`add`) |
| subtraction `a + ¬b + 1` | `bits .sub` | **proved (sound)** | `bval_neg`, `bits_val` (`sub`) |
| equality `eq_bits` | `eqFold`/`boolLit .eq` | **proved (sound)** | `eqFold_sound`, `conjEq_zip_iff`, `boolLit_sound` (`eq`) |
| Boolean top + `top.neg()` | `rustBlastNeg` | **proved (sound)** | `rustBlastNeg_sound` |
| numbering (`fresh`) | `vbit`/`gvar` | **proved** | `vbit_inj`, `gvar_inj`, `vbit_ne_gvar` |
| *completeness, full fragment* | `rustBlastNeg` | **GAP** | (see below) |

## 7.4 The remaining gap (precise)

**Completeness on the full fragment is not proved**: the theorem

```
rustBlastNeg_complete : HasTy t .bool → evalBool ρ t = some false →
  ∃ τ, Sat (rustBlastNeg t) τ
```

is **not** stated under that name (only `rustBlastNeg_complete_bool`, for the
Boolean `tru`/`fls`/`not` fragment, is proved — §2.3).  The single missing lemma
is a *witness construction*: a total assignment `τ` that agrees with `ρ` on every
`vbit x i` and sets each gate variable `gvar m` to its gate function, assembled by
recursion with the freshness invariant

```
  (∀ x i, τ (vbit x i) = τ₀ (vbit x i))  ∧  Sat (bits t m).1 τ  ∧
  (∀ k, k < m → τ (gvar k) = τ₀ (gvar k))    (* unchanged on inputs and on gates < m *)
```

so that the two sub-encoders of `add`/`eq` (with disjoint increasing gate ranges)
can be merged (`ra`'s clauses survive `rb`'s extension because `rb` never touches
`gvar k` for `k < ra`'s end), and `Sat` is transported across the extension.  The
construction needs a `Function.update`/freshness lemma and a "`Sat` depends only
on the variables a clause mentions" lemma for the merge; these are not written.
The **failing goal state** here is the merge step: from
`Sat F τa`, `Sat G τb`, `τa = τb` on `vbit` and on gates `< mA`, and every variable
of `F` is a `vbit` or `gvar k` with `k < mA`, conclude `Sat F (merged τ)` and
`Sat (F ++ G) (merged τ)`.  Note `G1.lean`'s own encoder already carries the
analogue (`G1.blastAdd_complete`, `G1.eq_complete`, `G1.encB_complete`,
`G1.blast_equiv`) for *its* encoding, so the missing work is the transport of that
argument to this independent Rust-shaped encoding, not an impossibility.

## 7.5 Verbatim outputs (this continuation)

`lean --version`:
```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain:
```
LEAN_PATH=. lean -o G1.olean G1.lean   -> G1 rc=0
LEAN_PATH=. lean Ale01b.lean           -> Ale01b rc=0
```

Axiom dependencies of every theorem in §7 (all ⊆ `{propext, Classical.choice, Quot.sound}`):
```
'Ale01b.bitsOf_determine' depends on axioms: [propext, Quot.sound]
'Ale01b.bitsOf_congr' depends on axioms: [propext, Quot.sound]
'Ale01b.addBits_sound' depends on axioms: [propext, Quot.sound]
'Ale01b.eqFoldAux_sound' depends on axioms: [propext]
'Ale01b.eqFold_sound' depends on axioms: [propext]
'Ale01b.conjEq_zip_iff' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.bval_neg' depends on axioms: [propext, Quot.sound]
'Ale01b.bits_eq' depends on axioms: [propext, Quot.sound]
'Ale01b.bits_length' depends on axioms: [propext, Quot.sound]
'Ale01b.bits_val' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.evalBool_some' depends on axioms: [propext]
'Ale01b.boolLit_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.rustBlastNeg_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Main signatures:
```
Ale01b.addBits_sound : ∀ (ps) (carry) (m) (τ), Sat (addBits ps carry m).fst τ →
  bval (addBits ps carry m).snd.fst + bit (eq).snd.snd.fst * 2^ps.length
    = bval (ps.map fst) + bval (ps.map snd) + bit carry
Ale01b.eqFold_sound : ∀ (ps) (m) (τ), Sat (eqFold ps m).fst τ →
  ELit.val τ (eqFold ps m).snd.fst = conjEq ps τ
Ale01b.bits_val : ∀ (t) (n m) (τ) (ρ) (v), HasTy t (.bitvec n) → agrees τ ρ →
  evalWord ρ t = some v → Sat (bits t m).fst τ →
    bval ((bits t m).snd.fst.map (·.val τ)) = v
Ale01b.boolLit_sound : ∀ (t) (m) (τ) (ρ) (b), HasTy t .bool → agrees τ ρ →
  evalBool ρ t = some b → Sat (boolLit t m).fst τ → ELit.val τ (boolLit t m).snd.fst = b
@Ale01b.rustBlastNeg_sound : ∀ {t} {ρ} {τ}, HasTy t .bool → agrees τ ρ →
  Sat (rustBlastNeg t) τ → evalBool ρ t = some false
```
(the `addBits_sound` line above is abbreviated; the verbatim `#check` prints the
full `Ale01b.bval (List.map (fun l => Ale01b.ELit.val τ l) …)` terms.)

`sorry` / `admit` / `axiom` / `unsafe` / `native_decide` scan:
```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale01b.lean
(no matches)
```

`git status --short` (all `.olean`/`.ilean` deleted):
```
 M verification/tnps/Ale01b.lean
```
(plus this receipt.)

## 7.6 What this does NOT establish (unchanged reminders)

- The Rust binary is **not** proved to emit these clauses — ALE.09.
- No byte-level identity with `bitblast.rs`: numbering is parity-separated (not the
  Rust `fresh` counter order), clause emission order is not modelled, and the
  Rust `a == b` / `a == b.neg()` gate short-circuits are optimisation-only and
  skipped.
- **Full-fragment *completeness*** is the gap of §7.4; only `Soundness` (the
  direction the checker needs: `Unsat ⇒ valid`) is proved for `eq`/`add`/`sub`.
- Still no link to any executable (G3 / ALE.09).

## 8. Correction (2026-11-30, review): the direction claim in §7 is wrong

§7 says the proved implication is "the direction the checker needs: `Unsat ⇒ valid`". **That is
incorrect and is retracted.**

Proved: `Sat (rustBlastNeg P) τ → agrees τ ρ → evalBool ρ P = some false` (for `HasTy P .bool`).

Required for acceptance: `Unsat (rustBlastNeg P) → Valid P`, i.e. *no countermodel exists*. Its
contrapositive is **countermodel preservation**:

    evalBool ρ P = some false  →  ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg P) τ

The proved implication does not yield it. A deliberately broken encoder that always emits `[[]]`
satisfies `Sat → P false` vacuously (there is no satisfying assignment) while making every
proposition "provable". The two directions are not interchangeable, and only
`rustBlastNeg_complete_bool` (Boolean fragment) exists at present.

This does not affect `G1` or the `Ale04` composition: those use `G1.blast`, whose countermodel
construction (`blast_complete`, `blast_equiv`) is proved and is what `Cert.blast_sound_derived`
consumes.

**Second defect, also from the review.** `vbit x i = 2 * (x * 64 + i)` is not injective on all
`(x, i)`: `vbit 0 64 = vbit 1 0 = 128`. `agrees τ ρ := ∀ x i, τ (vbit x i) = (ρ x).testBit i` is
unrestricted in `i`, so for `ρ ≡ 1` it demands `τ 128 = true` and `τ 128 = false`. No completeness
proof can hold for unrestricted agreement. `G1.HasTy` does not enforce the production width bound
`1..=64`, so the bound must be carried explicitly (or the numbering replaced by a globally
injective pairing). This is trust-relevant, not cosmetic: the acceptance theorem depends on it.

Consequences for status: RV.4 remains **partial**. The gate layer, numbering disjointness,
equality-fold, ripple invariant and term-level soundness stand; completeness, the assignment
extension lemmas and the acceptance theorem do not.
