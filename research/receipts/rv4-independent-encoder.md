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

---

# §9. Critical-path round (RV.14 / RV.15): representation fix, extension lemmas, gate completeness

This round acts on both review findings (§8) and builds the *countermodel* machinery.

## 9.1 The representation invariant chosen — option (a), and why

`vbit x i = 2*(x*64+i)` **collides**: `vbit 0 64 = vbit 1 0 = 128`. The old
`agrees τ ρ := ∀ x i, τ (vbit x i) = (ρ x).testBit i` is unsatisfiable for `i = 64`
(e.g. `ρ ≡ 1` demands `τ 128 = true ∧ τ 128 = false`), so **no** completeness
statement could hold with it. Fix adopted: **option (a)** —

```
def agrees (τ : Assignment) (ρ : Nat → Nat) : Prop :=
  ∀ x i, i < 64 → τ (vbit x i) = (ρ x).testBit i
```

plus an explicit admitted-fragment predicate (the Rust checker enforces `1..=64`;
`G1.HasTy` does not):

```
def WidthsOK : Term → Prop
  | .tru => True | .fls => True | .not t => WidthsOK t
  | .eq n a b => 1 ≤ n ∧ n ≤ 64 ∧ WidthsOK a ∧ WidthsOK b
  | .add n a b => 1 ≤ n ∧ n ≤ 64 ∧ WidthsOK a ∧ WidthsOK b
  | .sub n a b => 1 ≤ n ∧ n ≤ 64 ∧ WidthsOK a ∧ WidthsOK b
  | .var n _ => 1 ≤ n ∧ n ≤ 64 | .const n _ => 1 ≤ n ∧ n ≤ 64
```

Controls (all proved):
```
Ale01b.vbit_collision       : vbit 0 64 = vbit 1 0
Ale01b.not_widthsOK_var65   : ¬ WidthsOK (.var 65 0)
Ale01b.widthsOK_var64       : WidthsOK (.var 64 0)
```
The first shows *why* the `i < 64` restriction is necessary; the width-65 control
shows a term outside the admitted fragment. Under `WidthsOK`, a `.var w x` leaf has
`w ≤ 64`, so its `i < w` bit indices lie in `i < 64`, exactly the range `agrees`
constrains — the soundness lemmas `bits_val`/`boolLit_sound`/`rustBlastNeg_sound`
were re-stated with `WidthsOK` and still hold.

## 9.2 Extension lemmas (RV.14) — proved

The invariant is `Ext m τ τ₀` = "agree on all *old* variables `PrimVar m`" (word
bits, which are even, and gates with index `< m`). A gate at counter `m` is written
by `override`, touching only `gvar m`, which is not old, so `Ext` is preserved; later
stages never touch old variables, so `sat_ext` transports `Sat` forward.

```
Ale01b.ELit.prim (k) (l)                 -- constants old; .ev v iff PrimVar k v.var
Ale01b.prim_vbit   : PrimVar k (vbit x i)
Ale01b.prim_gvar   : j < k → PrimVar k (gvar j)
Ale01b.not_prim_gvar : ¬ PrimVar k (gvar k)
Ale01b.prim_lit_ne : PrimVar k l.var → l.var ≠ gvar k
Ale01b.ELit.prim_neg  : l.prim k → l.neg.prim k
Ale01b.ELit.prim_mono : l.prim k → k ≤ k' → l.prim k'
Ale01b.ELit.val_override : l.prim k → k ≤ m → l.val (override τ (gvar m) b) = l.val τ
Ale01b.Ext (m) (τ) (τ₀)   : ∀ v, PrimVar m v → τ v = τ₀ v
Ale01b.ext_refl  : Ext m τ τ
Ale01b.ext_mono  : a ≤ b → Ext b τ τ₀ → Ext a τ τ₀
Ale01b.ext_override : ¬ PrimVar m (gvar m) → Ext m (override τ (gvar m) b) τ
Ale01b.ext_of_chain : a ≤ b → Ext a τ₂ τ₁ → Ext b τ₃ τ₂ → Ext a τ₃ τ₁
Ale01b.sat_ext : (∀ C∈F, ∀ l∈C, PrimVar k l.var) → Ext k τ τ₀ → Sat F τ₀ → Sat F τ
Ale01b.sat_compose : two stages over disjoint increasing gate intervals compose
    Ext m τ1 τ → Sat F1 τ1 → Ext m1 τ2 τ1 → Sat F2 τ2 → m ≤ m1 →
      (∀ C∈F1, ∀ l∈C, PrimVar m1 l.var) →  Ext m τ2 τ ∧ Sat (F1 ++ F2) τ2
Ale01b.mentions_append : clause mentions are preserved by `++`
```

These are exactly the "fresh gate allocation preserves input bits and earlier gates"
(`ext_override`, `ELit.val_override`), "`Sat` depends only on mentioned variables"
(`sat_ext`), "satisfaction preserved under extension" (`sat_ext`), and "disjoint
increasing gate intervals compose" (`sat_compose`, `ext_of_chain`) lemmas RV.14 asks for.

## 9.3 Gate completeness (RV.15, gate layer) — proved

For each gate, from primitive inputs there is an extension satisfying its clauses with
the output literal primitive at the finish counter:

```
Ale01b.andCl_sat_iff / xorCl_sat_iff : Sat (·Cl x y m) τ ↔ τ (gvar m) = fn (x.eval τ) (y.eval τ)
Ale01b.andCl_mentions / xorCl_mentions : clause vars are PrimVar at the finish
Ale01b.eAnd_next / eXor_next / eXnor_next / eOr_next / eMaj_next : m ≤ finish
Ale01b.eAnd_mentions / eXor_mentions / eOr_mentions : produced clause vars PrimVar finish
Ale01b.eAnd_sat  : a.prim m → b.prim m →
    ∃ τ', Ext m τ' τ ∧ Sat (eAnd a b m).1 τ' ∧ (eAnd a b m).2.1.prim (eAnd a b m).2.2
Ale01b.eXor_sat  : (same shape for `eXor`)
Ale01b.eXnor_sat : (same shape for `eXnor`)
Ale01b.eOr_sat   : (same shape for `eOr`)
Ale01b.eMaj_sat  : a.prim m → b.prim m → c.prim m →
    ∃ τ', Ext m τ' τ ∧ Sat (eMaj a b c m).1 τ' ∧ (eMaj a b c m).2.1.prim (eMaj a b c m).2.2
```

`eMaj_sat` is the hard one: it composes `eAnd`/`eXor`/`eAnd`/`eOr` via `sat_compose`
and the `ext_of_chain` chaining across `mA ≤ mB ≤ mC`.

## 9.4 Coverage table (updated)

| Rust construct (`bitblast.rs`) | model | countermodel (completeness) |
|---|---|---|
| variable bit | `bits .var` via `vbit` | leaf, no clauses — trivial (relies on `WidthsOK` + `agrees` `i<64`) |
| constant pin | `bits .const` | leaf, no clauses — trivial |
| `and` gate | `eAnd`/`andCl` | **proved** (`eAnd_sat`, `andCl_sat_iff`, `eAnd_mentions`) |
| `xor` gate | `eXor`/`xorCl` | **proved** (`eXor_sat`, `xorCl_sat_iff`, `eXor_mentions`) |
| `xnor` | `eXnor` | **proved** (`eXnor_sat`) |
| `or` | `eOr` | **proved** (`eOr_sat`, `eOr_mentions`) |
| `majority` | `eMaj` | **proved** (`eMaj_sat`, `eMaj_next`) |
| ripple-carry `add` | `addBits` | **partly** — composition machinery ready; `addBits_sat` not written |
| subtraction `a+¬b+1` | `bits .sub` | **not** — needs `addBits_sat` + list-primitivity |
| equality `eq_bits` | `eqFold` | **partly** — `eXnor_sat`+`eAnd_sat` ready; `eqFold_sat` not written |
| word assembly | `bits` | **not** — needs `addBits_sat`/`eqFold_sat` |
| top literal | `boolLit` | **not** — needs `bits`/`eqFold` completeness (tru/fls/not trivial once inner done) |
| `rustBlastNeg_complete` / `_valid` | — | **NOT proved** (see §9.6) |

## 9.5 Verbatim outputs

`lean --version`:
```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain:
```
LEAN_PATH=. lean -o G1.olean G1.lean   ; rc=0
LEAN_PATH=. lean Ale01b.lean           ; rc=0
```

`#check` (key signatures):
```
@Ale01b.eAnd_sat : ∀ {a b : Ale01b.ELit} {m : Nat} {τ : G1.Assignment},
  Ale01b.ELit.prim m a → Ale01b.ELit.prim m b →
    ∃ τ', Ale01b.Ext m τ' τ ∧ G1.Sat (Ale01b.eAnd a b m).fst τ' ∧
      Ale01b.ELit.prim (Ale01b.eAnd a b m).snd.snd (Ale01b.eAnd a b m).snd.fst
@Ale01b.eXor_sat : (same shape)
@Ale01b.eXnor_sat : (same shape)
@Ale01b.eOr_sat : (same shape)
@Ale01b.eMaj_sat : ∀ {a b c : Ale01b.ELit} {m : Nat} {τ : G1.Assignment},
  Ale01b.ELit.prim m a → Ale01b.ELit.prim m b → Ale01b.ELit.prim m c →
    ∃ τ', Ale01b.Ext m τ' τ ∧ G1.Sat (Ale01b.eMaj a b c m).fst τ' ∧
      Ale01b.ELit.prim (Ale01b.eMaj a b c m).snd.snd (Ale01b.eMaj a b c m).snd.fst
@Ale01b.sat_compose : ∀ {F1 F2 : G1.Cnf} {m m1 : Nat} {τ τ1 τ2 : G1.Assignment},
  Ale01b.Ext m τ1 τ → G1.Sat F1 τ1 → Ale01b.Ext m1 τ2 τ1 → G1.Sat F2 τ2 → m ≤ m1 →
    (∀ C∈F1, ∀ l∈C, G1.PrimVar m1 l.var) → Ale01b.Ext m τ2 τ ∧ G1.Sat (F1 ++ F2) τ2
@Ale01b.sat_ext : ∀ {F : G1.Cnf} {k : Nat} {τ τ₀ : G1.Assignment},
  (∀ C∈F, ∀ l∈C, G1.PrimVar k l.var) → Ale01b.Ext k τ τ₀ → G1.Sat F τ₀ → G1.Sat F τ
Ale01b.vbit_collision : Ale01b.vbit 0 64 = Ale01b.vbit 1 0
Ale01b.not_widthsOK_var65 : ¬ Ale01b.WidthsOK (G1.Term.var 65 0)
```

`#print axioms` (all ⊆ `{propext, Classical.choice, Quot.sound}` — verified for every
new theorem; representative):
```
'Ale01b.eAnd_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.eXor_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.eXnor_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.eOr_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.eMaj_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.sat_compose' depends on axioms: [propext, Quot.sound]
'Ale01b.sat_ext' depends on axioms: [propext]
'Ale01b.ext_override' depends on axioms: [propext]
'Ale01b.ext_of_chain' depends on axioms: [propext, Quot.sound]
'Ale01b.ELit.val_override' depends on axioms: [propext, Quot.sound]
'Ale01b.not_widthsOK_var65' depends on axioms: [propext]
```

`sorry` scan:
```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale01b.lean
(no matches)
```

`git status --short` (oleans deleted):
```
 M verification/tnps/Ale01b.lean
```

## 9.6 What this does NOT establish (honest boundary)

* **The acceptance theorem is still not proved.** `rustBlastNeg_complete`
  (`WidthsOK t → evalBool ρ t = some false → ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg t) τ`)
  and `rustBlastNeg_valid` (`… → Unsat (rustBlastNeg P) → Valid P`) are **not** stated
  under those names. Only the Boolean-fragment `rustBlastNeg_complete_bool` (§2.3)
  predates this round. The **gate layer underneath them is now fully proved**; what is
  missing is the fold/word assembly.
* **Precise remaining work.** Next lemmas, in order, to finish `rustBlastNeg_complete`:
  1. `eMaj_mentions` (clause mentions for `eMaj` at its finish) — same pattern as
     `eAnd_mentions` via `mentions_append` + `primVar_mono`;
  2. `addBits_sat : ∀ ps carry m τ, (∀ p∈ps, p.1.prim m ∧ p.2.prim m) → carry.prim m →
     ∃ τ', Ext m τ' τ ∧ Sat (addBits ps carry m).1 τ' ∧
       (∀ l∈(addBits ps carry m).2.1, l.prim (addBits ps carry m).2.2.2) ∧
       (addBits ps carry m).2.2.1.prim (addBits ps carry m).2.2.2` — induction on `ps`,
     composing `eXor`/`eXor`/`eMaj`/recursion with `sat_compose`;
  3. `eqFold_sat` over the XNOR-and fold (compose `eXnor`/`eAnd`);
  4. `bits_sat` (`var`/`const` trivial; `add`/`sub` compose two `bits` + `addBits`, with
     the negated-list primitivity for `sub`);
  5. `boolLit_sat` (`tru`/`fls` trivial, `not` wraps, `eq` composes `bits` + `eqFold`);
  6. `rustBlastNeg_complete` (fold `boolLit_sat` into `rustBlastNeg`, split `assertLit`)
     and `rustBlastNeg_valid`.
  No failing *goal* was reached — the gate layer compiles — the shortfall is the amount of
  remaining fold/word composition, not a technical obstruction; the tools
  (`sat_compose`, `ext_of_chain`, gate `_sat`/`_next`/`_mentions`) are all in place.
* No byte-level identity with `src/native/bitblast.rs`; the Rust binary is not proved to
  emit these clauses (ALE.09); no link to any executable (G3). SHA-256 and any term
  translation are untouched here.

---

# §10. RV.15 completed — countermodel preservation and acceptance

This round closes the six composition lemmas left open in §9.6 and states the
two acceptance theorems. **`rustBlastNeg_complete` and `rustBlastNeg_valid` are now
fully proved** (no `sorry`, core axioms only).

## 10.1 The six composition lemmas (all proved)

```
Ale01b.mentions_mono  : mentions at k  →  k ≤ k'  →  mentions at k'
Ale01b.eMaj_mentions  : a.prim m → b.prim m → c.prim m →
    ∀ C∈(eMaj a b c m).1, ∀ l∈C, PrimVar (eMaj a b c m).2.2 l.var
Ale01b.addBits_next   : m ≤ (addBits ps c m).2.2.2
Ale01b.addBits_sat : ∀ ps carry m τ,
    (∀ p∈ps, p.1.prim m ∧ p.2.prim m) → carry.prim m →
    ∃ τ', Ext m τ' τ ∧ Sat (addBits ps carry m).1 τ' ∧
      (∀ l ∈ (addBits ps carry m).2.1, l.prim (addBits ps carry m).2.2.2) ∧
      (addBits ps carry m).2.2.1.prim (addBits ps carry m).2.2.2 ∧
      (∀ C ∈ (addBits ps carry m).1, ∀ l∈C, PrimVar (addBits ps carry m).2.2.2 l.var)
Ale01b.eqFoldAux_next / eqFold_next : m ≤ finish
Ale01b.eqFoldAux_sat / eqFold_sat :
    (∀ p∈ps, p.1.prim m ∧ p.2.prim m) →
    ∃ τ', Ext m τ' τ ∧ Sat (eqFold ps m).1 τ' ∧ out.prim finish ∧ clause-mentions
Ale01b.zip_mem        : p ∈ la.zip lb → p.1 ∈ la ∧ p.2 ∈ lb
Ale01b.bits_next      : m ≤ (bits t m).2.2
Ale01b.bits_sat : ∀ t n m τ, WidthsOK t → HasTy t (.bitvec n) →
    ∃ τ', Ext m τ' τ ∧ Sat (bits t m).1 τ' ∧
      (∀ l ∈ (bits t m).2.1, l.prim (bits t m).2.2) ∧
      (∀ C ∈ (bits t m).1, ∀ l∈C, PrimVar (bits t m).2.2 l.var)
Ale01b.boolLit_sat : ∀ t m τ, WidthsOK t → HasTy t .bool →
    ∃ τ', Ext m τ' τ ∧ Sat (boolLit t m).1 τ' ∧
      (boolLit t m).2.1.prim (boolLit t m).2.2 ∧ clause-mentions
```

Each composes its sub-stages with `sat_compose` / `sat_ext` / `ext_of_chain` and the
per-gate `_sat`/`_next`/`_mentions` lemmas from §9; the result carries, for every
stage, the extension `Ext`, the clause satisfaction, the primitivity of the output
literal(s), and the clause-mentions bound that the parent needs. This is the
"disjoint increasing gate intervals compose" pattern applied uniformly.

## 10.2 Acceptance (RV.15/15b) — proved

```
Ale01b.assertLit_neg_sat : l.val τ = false → Sat (assertLit l.neg) τ
Ale01b.exists_agrees : ∀ ρ, ∃ τ0, agrees τ0 ρ        (vbit x i, i<64, injective ⇒ definable)
Ale01b.Valid : Term → Prop  :=  fun t => ∀ ρ, evalBool ρ t = some true

@Ale01b.rustBlastNeg_complete : ∀ {t : Term} {ρ : Nat → Nat},
  HasTy t .bool → WidthsOK t → evalBool ρ t = some false →
    ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg t) τ

@Ale01b.rustBlastNeg_valid : ∀ {t : Term},
  HasTy t .bool → WidthsOK t → (¬∃ τ, Sat (rustBlastNeg t) τ) → Valid t
```

`rustBlastNeg_complete` is **countermodel preservation** (the contrapositive of the
acceptance direction): from a falsifying `ρ` it builds `τ` by `boolLit_sat` on the
`●`-assignment `τ0 = exists_agrees ρ`, transports agreement across `Ext 0`, and
satisfies the final `assertLit ¬top` via `assertLit_neg_sat` + `boolLit_sound`.
`rustBlastNeg_valid` then uses totality of `evalBool` on well-typed `.bool` terms
(`evalBool_some`) to conclude `evalBool ρ t = some true` for every `ρ`.

## 10.3 Coverage table (RV.15 complete)

| Rust construct | model | completeness |
|---|---|---|
| variable bit / constant pin | `bits .var` / `.const` | **proved** (`bits_sat`, leaf) |
| `and` / `xor` / `xnor` / `or` / `majority` | `eAnd`…`eMaj` | **proved** (`*_sat`, §9) |
| ripple-carry `add` | `addBits` | **proved** (`addBits_sat`) |
| subtraction `a+¬b+1` | `bits .sub` | **proved** (`bits_sat` sub arm, `ELit.prim_neg`) |
| equality `eq_bits` | `eqFold` | **proved** (`eqFold_sat`) |
| word assembly | `bits` | **proved** (`bits_sat`) |
| top literal + `top.neg()` | `boolLit` / `rustBlastNeg` | **proved** (`boolLit_sat`, `rustBlastNeg_complete`) |
| acceptance | — | **proved** (`rustBlastNeg_valid`) |

All eight constructors (`tru`, `fls`, `not`, `eq`, `add`, `sub`, `var`, `const`)
are covered.

## 10.4 Verbatim outputs

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
lean -o G1.olean G1.lean ; rc=0
LEAN_PATH=. lean Ale01b.lean ; rc=0

$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale01b.lean
(no matches)
```

`#check`:
```
@Ale01b.rustBlastNeg_complete : ∀ {t : G1.Term} {ρ : Nat → Nat},
  G1.HasTy t G1.Ty.bool →
    Ale01b.WidthsOK t → G1.evalBool ρ t = some false → ∃ τ, Ale01b.agrees τ ρ ∧ G1.Sat (Ale01b.rustBlastNeg t) τ
@Ale01b.rustBlastNeg_valid : ∀ {t : G1.Term},
  G1.HasTy t G1.Ty.bool → Ale01b.WidthsOK t → (¬∃ τ, G1.Sat (Ale01b.rustBlastNeg t) τ) → Ale01b.Valid t
Ale01b.addBits_sat : ∀ ps carry m τ, (∀ p∈ps, p.1.prim m ∧ p.2.prim m) → carry.prim m →
  ∃ τ', Ext m τ' τ ∧ Sat (addBits ps carry m).1 τ' ∧ (sum prim) ∧ (carry prim) ∧ (clause-mentions)
Ale01b.eqFold_sat : ∀ ps m τ, (∀ p∈ps, p.1.prim m ∧ p.2.prim m) →
  ∃ τ', Ext m τ' τ ∧ Sat (eqFold ps m).1 τ' ∧ (out prim) ∧ (clause-mentions)
Ale01b.bits_sat : ∀ t n m τ, WidthsOK t → HasTy t (.bitvec n) →
  ∃ τ', Ext m τ' τ ∧ Sat (bits t m).1 τ' ∧ (bits prim) ∧ (clause-mentions)
Ale01b.boolLit_sat : ∀ t m τ, WidthsOK t → HasTy t .bool →
  ∃ τ', Ext m τ' τ ∧ Sat (boolLit t m).1 τ' ∧ (out prim) ∧ (clause-mentions)
```

`#print axioms` (all ⊆ `{propext, Classical.choice, Quot.sound}`):
```
'Ale01b.addBits_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.eqFoldAux_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.eqFold_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.bits_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.boolLit_sat' depends on axioms: [propext, Quot.sound]
'Ale01b.assertLit_neg_sat' depends on axioms: [propext]
'Ale01b.exists_agrees' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.rustBlastNeg_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.rustBlastNeg_valid' depends on axioms: [propext, Classical.choice, Quot.sound]
```

`git status --short` (oleans deleted):
```
 M verification/tnps/Ale01b.lean
```

## 10.5 What this does NOT establish

* **No Rust-binary link.** The theorem is about the *model* `rustBlastNeg`. That the
  compiled `src/native/bitblast.rs` emits exactly these clauses is **ALE.09** and is
  not addressed; no byte-level or clause-order claim is made.
* **Admitted fragment only.** `WidthsOK` (widths `1 ≤ n ≤ 64`) and `agrees` restricted
  to `i < 64` are hypotheses. `G1.HasTy` alone is not enough (the numbering collides at
  `i = 64`); the width bound is what the production checker enforces.
* **`Valid`** is defined here as `∀ ρ, evalBool ρ t = some true` (the `Ale01b` analogue
  of `Tnps.Valid`); `Ale01b` imports only `G1`, so this is a local definition.
* **RV.15c (optional ShapeOK composition) is not done.** Wiring a `ShapeOK`
  `bitblast` step from `Ale04`'s certificate model into `Ale01b` would require importing
  that model into this standalone file (and a term/Cnf translation); it is left out. The
  headline acceptance theorem `rustBlastNeg_valid` stands on its own.
* **`exists_agrees` uses `Classical.choice`** (to pick the unique `(x,i)` decoding a
  word-bit variable); this is a core axiom, not a computable witness.

# §11. RV.23 — constructive initial witness (`wordAssign`)

**Supersedes** the last bullet of §10.5: `exists_agrees` is now
`Classical.choice`-free.

## 11.1 The constructive assignment

```lean
def wordAssign (ρ : Nat → Nat) (v : Nat) : Bool :=
  if v % 2 = 0 then (ρ ((v / 2) / 64)).testBit ((v / 2) % 64) else false

theorem wordAssign_agrees (ρ : Nat → Nat) : agrees (wordAssign ρ) ρ := by
  intro x i hi
  unfold wordAssign vbit
  have heven : (2 * (x * 64 + i)) % 2 = 0 := by omega
  rw [if_pos heven]
  have hdiv : (2 * (x * 64 + i)) / 2 = x * 64 + i := by omega
  rw [hdiv]
  have hx : (x * 64 + i) / 64 = x := by omega
  have hi' : (x * 64 + i) % 64 = i := by omega
  rw [hx, hi']

theorem exists_agrees (ρ : Nat → Nat) : ∃ τ0 : Assignment, agrees τ0 ρ :=
  ⟨wordAssign ρ, wordAssign_agrees ρ⟩
```

On the production variable `vbit x i = 2*(x*64+i)` (even), dividing by `2` then`64`
recovers `(x, i)` for `i < 64`, so the decode returns `(ρ x).testBit i`. The
`else false` branch (odd `v`) is never taken on a `vbit`.

## 11.2 Axiom status (verbatim)

```
'Ale01b.exists_agrees' depends on axioms: [propext, Quot.sound]
'Ale01b.wordAssign_agrees' depends on axioms: [propext, Quot.sound]
'Ale01b.rustBlastNeg_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.rustBlastNeg_valid' depends on axioms: [propext, Classical.choice, Quot.sound]
```

**Removing `Classical.choice` from the headline theorems is NOT achievable in
this round**, because it enters through the `bval`/`testBit` arithmetic lemmas,
not through the initial witness:

```
'Ale01b.vbit_inj' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.bval_bitsOf' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.bval_zip_fst' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.bval_zip_snd' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.zip_pairs_eq' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.bits_val' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.conjEq_zip_iff' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01b.boolLit_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
```

`rustBlastNeg_complete` uses `boolLit_sound` (via `bits_val` and
`conjEq_zip_iff`), which rests on the `bval` lemmas above; `rustBlastNeg_valid`
is the contrapositive. So `wordAssign` removes choice from `exists_agrees` and
from the *witness construction*, but the composition lemmas still carry it. The
theorems themselves are true and unchanged; only the axiom list is noted here.

## 11.3 What §11 does NOT establish

- `Classical.choice` is **still** in `rustBlastNeg_complete`/`rustBlastNeg_valid`
  (sources listed above). Removing it would require reworking `bval_bitsOf`,
  `bval_zip_fst/snd`, `zip_pairs_eq`, `vbit_inj` and their proofs.
- No new encoder content: `rustBlastNeg` is unchanged.
