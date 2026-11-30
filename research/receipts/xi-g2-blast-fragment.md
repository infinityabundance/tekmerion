# Receipt — XI.G.2 / G1: bit-blaster equivalence (M1 + M2 + M3a + M3b + M4 + M5)

- **Date:** 2026-11-30
- **Branch:** `staging`. No branch was created or switched, nothing was committed or
  pushed, and no file outside the two named below was touched.
- **Artefacts:**
  - `verification/tnps/G1.lean` — 3491 lines; this turn extended the
    phase-2 file (which already carried M1/M2/M3a/M3b/M5) with M4. All of
    M1–M5 is now discharged.
  - `research/receipts/xi-g2-blast-fragment.md` (this file; rewritten for the
    new boundary).
- **Toolchain:** Lean core only — no Mathlib, no `lake`, no network, no `import`,
  no `sorry`, no `admit`, no `axiom`, no `unsafe`, no `native_decide`.
- **Verdict:** **M1, M2, M3a, M3b, M4 and M5 are fully machine-checked.** M4 was
  completed in this turn (the earlier `NOT DONE` boundary is gone from the file
  header). Nothing in this file is stated with a weakened hypothesis to make it
  go through; the one hypothesis the main theorem carries (`HasTy t .bool`) is
  discussed in §1.3 and is the encoder's own precondition.

> Toolchain note: `/home/one/.elan/bin/lean` (the binary the brief names) reports
> **4.36.0**, not 4.29.1. The pinned
> `…/toolchains/leanprover--lean4---v4.29.1/bin/lean` is also present. **Both
> compile `G1.lean` and `Tnps.lean` with exit 0** and produce the same axiom
> audit (verified below). Keep both in the verification story.

---

## 1. The fragment actually proved

`G1.lean` is a self-contained model of `src/native/bitblast.rs` for the term
grammar of `src/native/logic.rs` / `Tnps.lean` Part 1. **The fragment is all
eight constructors**:

```
Term := tru | fls | not t | eq n a b | add n a b | sub n a b | var n x | const n v
```

### 1.1 The layer definitions (verbatim)

```lean
inductive Lit : Type where
  | pos (v : Nat)
  | neg (v : Nat)
abbrev Clause := List Lit
abbrev Cnf := List Clause
abbrev Assignment := Nat → Bool
def CSat : Clause → Assignment → Prop
def Sat  : Cnf → Assignment → Prop

def av (k : Nat) : Nat := 2 * k + 1                     -- auxiliary gate vars (odd)
def encWord (n x i : Nat) : Nat := 2 * pr3 n x i        -- bit (width, name, bit) (even)
def varBits (n x : Nat) : Nat → Lit := fun i => Lit.pos (encWord n x i)

def Agrees (τ : Assignment) (σ : Nat → Nat) : Prop :=
  ∀ (n x i : Nat), τ (encWord n x i) = (σ x % 2 ^ n).testBit i

def PrimVar (k m : Nat) : Prop := m % 2 = 0 ∨ m ≤ 2 * k
def Prim (k : Nat) (l : Lit) : Prop := PrimVar k l.var
def PrimCnf (k : Nat) (F : Cnf) : Prop := ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var

inductive Ty : Type where | bool | bitvec (n : Nat)
inductive HasTy : Term → Ty → Prop where
  | tru : HasTy .tru .bool
  | fls : HasTy .fls .bool
  | not {t : Term} : HasTy t .bool → HasTy (.not t) .bool
  | eq {n : Nat} {a b : Term} :
      HasTy a (.bitvec n) → HasTy b (.bitvec n) → HasTy (.eq n a b) .bool
  | add {n : Nat} {a b : Term} :
      HasTy a (.bitvec n) → HasTy b (.bitvec n) → HasTy (.add n a b) (.bitvec n)
  | sub {n : Nat} {a b : Term} :
      HasTy a (.bitvec n) → HasTy b (.bitvec n) → HasTy (.sub n a b) (.bitvec n)
  | var {n : Nat} (x : Nat) : HasTy (.var n x) (.bitvec n)
  | const {n : Nat} (v : Nat) : HasTy (.const n v) (.bitvec n)

def evalWord (ρ : Nat → Nat) : Term → Option Nat
  | .var n x   => some (ρ x % 2 ^ n)
  | .const n v => some (v % 2 ^ n)
  | .add n a b => (match evalWord ρ a, evalWord ρ b with
                  | some x, some y => some ((x + y) % 2 ^ n) | _, _ => none)
  | .sub n a b => (match evalWord ρ a, evalWord ρ b with
                  | some x, some y => some ((x + 2 ^ n - y) % 2 ^ n) | _, _ => none)
  | _ => none

def evalBool (ρ : Nat → Nat) : Term → Option Bool
  | .tru => some true
  | .fls => some false
  | .not t => (match evalBool ρ t with | some b => some (!b) | none => none)
  | .eq _ a b => (match evalWord ρ a, evalWord ρ b with
                  | some x, some y => some (decide (x = y)) | _, _ => none)
  | _ => none

def blast (t : Term) : Cnf := (encB t 0).1 ++ [[(encB t 0).2.1]]
```

`evalWord`/`evalBool` are the two result-shapes of `Tnps.eval`; they are *not*
imported (the file must stay free of build artefacts) and a formal identity
theorem with `Tnps.eval` is **not** proved (see §4.2).

### 1.2 Encoders (verbatim)

```lean
def blastEq (n x y : Nat) : Cnf := blastEqA n x y ++ blastEqB n ++ blastEqC n ++ blastEqD n
def blastAdd (n k x y : Nat) : Cnf :=
  [[Lit.pos (av k)]] ++ addGates n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k))
def blastSub (n k x y : Nat) : Cnf :=
  [[Lit.neg (av k)]] ++ addGates n (k + 1) (varBits n x) (fun j => (varBits n y j).not)
    (Lit.neg (av k))
def encB : Term → Nat → Cnf × Lit × Nat
  | .tru, k   => ([[Lit.pos (av k)]], Lit.pos (av k), k + 1)
  | .fls, k   => ([[Lit.neg (av k)]], Lit.pos (av k), k + 1)
  | .not t, k => ((encB t k).1, (encB t k).2.1.not, (encB t k).2.2)
  | .eq n a b, k =>
      ((encW a k).1 ++ (encW b (encW a k).2.2).1
          ++ eqGates n 0 (encW b (encW a k).2.2).2.2 (encW a k).2.1
              (encW b (encW a k).2.2).2.1
          ++ andNC (eqLits n (encW b (encW a k).2.2).2.2)
              (av ((encW b (encW a k).2.2).2.2 + n)),
        Lit.pos (av ((encW b (encW a k).2.2).2.2 + n)),
        (encW b (encW a k).2.2).2.2 + n + 1)
  | _, k => ([], Lit.pos 0, k)
```

`encW` (verbatim shape, from §5.5 of the file) handles `var` (`varBits`),
`const` (`constPins` + a padded `fin`), and `add`/`sub` (`addGates` with the
carry-in pinned by a unit clause, `Lit.neg (av kg)`). `blastEq` is the M2
binary-chain equality on two word *variables*; `encB`'s `eq` case is the
composable one (n-ary `andNC` over the XNOR outputs).

### 1.3 The typing hypothesis (declared, not sneaked in)

`blast_equiv` carries `HasTy t .bool`. It is **necessary** for the `→`
direction: a word term has no Boolean value, so without it
`(∃ τ, Sat (blast t) τ ∧ Agrees τ ρ) ↔ evalBool ρ t = some true` is false
(e.g. `t = .var 2 0`: the left side can hold, the right side is `none`).
It also supplies the *width* agreement that `eq` needs: `eq n a b` compares the
full values in `evalBool`, while the CNF only sees bits `0 … n-1`, so both
operands must be `HasTy _ (.bitvec n)` (`evalWord_lt` then gives `va, vb < 2^n`).
This is the same hypothesis `Tnps.blast_sound` carries
(`∀ P, HasType P .bool → Unsat (blast P) → Valid P`), and it is the Rust
precondition too (`bitblast` returns `SortMismatch` unless `prop.sort() ==
Sort::Bool`; `bits`/`bool_lit` return `WidthMismatch` unless the operand widths
are exactly `n`). The header of `G1.lean` states this boundary explicitly.

---

## 2. Theorem statements (verbatim Lean signatures)

### M1 — gate layer (`sat_*` = soundness iff, `extend_*` = completeness)

```lean
theorem sat_andC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (andC a b v) α ↔ α v = (a.eval α && b.eval α)
theorem sat_xorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xorC a b v) α ↔ α v = Bool.xor (a.eval α) (b.eval α)
theorem sat_xnorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xnorC a b v) α ↔ α v = !(Bool.xor (a.eval α) (b.eval α))
theorem sat_muxC (c t e : Lit) (v : Nat) (α : Assignment) :
    Sat (muxC c t e v) α ↔ α v = (if c.eval α = true then t.eval α else e.eval α)
theorem sat_majC (a b c : Lit) (v : Nat) (α : Assignment) :
    Sat (majC a b c v) α ↔ α v = majb (a.eval α) (b.eval α) (c.eval α)
theorem extend_andC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (andC a b v) (override α v (a.eval α && b.eval α)) ∧
      override α v (a.eval α && b.eval α) v = (a.eval α && b.eval α) ∧
      (∀ m, m ≠ v → override α v (a.eval α && b.eval α) m = α m)
-- extend_xorC, extend_xnorC, extend_muxC, extend_majC: same shape
```

`sat_andNC : Sat (andNC ins out) α ↔ α out = ins.all (Lit.eval α)` (n-ary
conjunction, exact truth condition) and
`andNC_extend : (∀ l ∈ ins, l.var ≠ out) → Sat (andNC ins out) (override α out (ins.all (Lit.eval α)))`
— the *both-valued* extension.

### M2 — equality of two word variables

```lean
theorem blastEq_sound (n x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastEq n x y) τ) :
    σ x % 2 ^ n = σ y % 2 ^ n
theorem blastEq_complete (n x y : Nat) (σ : Nat → Nat)
    (h : σ x % 2 ^ n = σ y % 2 ^ n) :
    ∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ
theorem blastEq_equiv (n x y : Nat) (σ : Nat → Nat) :
    (∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ) ↔ σ x % 2 ^ n = σ y % 2 ^ n
```

### M3a — ripple-carry addition (soundness + completeness, every `n`)

```lean
theorem addGates_sat (n : Nat) : ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment),
    Sat (addGates n k xa ya c) α →
    (∀ i, i < n → (addSum k i).eval α
        = sumb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) i)
      ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i))).eval α
        = Bool.xor ((xa i).eval α) ((ya i).eval α))
      ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i + 2))).eval α
        = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) (i + 1))
      ∧ (addCarryOut n k c).eval α
        = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n
theorem addGo_facts (n : Nat) :
    ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment),
      (∀ j, Prim k (xa j)) → (∀ j, Prim k (ya j)) → Prim k c →
      Sat (addGates n k xa ya c) (addGo n k xa ya c α)
        ∧ (∀ i, i < n → (addSum k i).eval (addGo n k xa ya c α)
          = sumb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) i)
        ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i))).eval (addGo n k xa ya c α)
          = Bool.xor ((xa i).eval α) ((ya i).eval α))
        ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i + 2))).eval (addGo n k xa ya c α)
          = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) (i + 1))
        ∧ (addCarryOut n k c).eval (addGo n k xa ya c α)
          = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n
theorem blastAdd_sound (n k x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastAdd n k x y) τ) :
    ∀ i, i < n → (blastSum k i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i
theorem blastAdd_complete (n k x y : Nat) (σ : Nat → Nat) :
    ∃ τ, Sat (blastAdd n k x y) τ ∧ Agrees τ σ
      ∧ ∀ i, i < n → (blastSum k i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i
```

The carry chain is `u = x ⊕ y`, `s = u ⊕ c`, `c' = maj(x,y,c)` per bit; the
carry *auxiliary variables* `av (k+3i)`, `av (k+3i+1)`, `av (k+3i+2)` are
proved to hold `xor`, `sum`, `carry` respectively (components 2–4 above), so the
freshness/override lemma `sat_congr` is only used where the composition needs it.

### M3b — subtraction as `a + ¬b + 1` (two's complement)

`blastSub` negates the second operand's literals and pins the carry-in `true`
(unit clause `[[neg (av k)]]`, so the carry literal `neg (av k)` is true):

```lean
theorem blastSub_sound (n k x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastSub n k x y) τ) :
    ∀ i, i < n → (blastSum k i).eval τ
      = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i
theorem blastSub_complete (n k x y : Nat) (σ : Nat → Nat) :
    ∃ τ, Sat (blastSub n k x y) τ ∧ Agrees τ σ
      ∧ ∀ i, i < n → (blastSum k i).eval τ
        = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i
```

This is the `sub` semantics of `logic.rs`/`Tnps.lean` (`(x + 2^n - y) % 2^n`),
matching Rust's `add_bits(&a, &b.map(neg), Lit::Const(true))`.

### M4 — generic equality over arbitrary bit families (`not (eq …)` gap closed)

```lean
theorem eq_sound (n k : Nat) (a b : Nat → Lit) (α : Assignment)
    (h : Sat (eqAll n k a b) α) :
    ∀ j, j < n → (a j).eval α = (b j).eval α
theorem eq_complete (n k : Nat) (a b : Nat → Lit) (α : Assignment)
    (ha : ∀ j, Prim k (a j)) (hb : ∀ j, Prim k (b j))
    (hbits : ∀ j, j < n → (a j).eval α = (b j).eval α) :
    (∀ m, PrimVar k m → Raise k α m = α m)
      ∧ Sat (eqAll n k a b) (Raise k α) ∧ (eqOut n k).eval (Raise k α) = true
theorem eqGo_sat (n : Nat) :
    ∀ (off k : Nat) (a b : Nat → Lit) (α : Assignment),
      (∀ j, Prim k (a (off + j))) → (∀ j, Prim k (b (off + j))) →
      Sat (eqGates n off k a b) (eqGo n off k a b α)
theorem eqGo_val (n : Nat) :
    ∀ (off k : Nat) (a b : Nat → Lit) (α : Assignment),
      (∀ j, Prim k (a (off + j))) → (∀ j, Prim k (b (off + j))) →
      ∀ j, j < n → eqGo n off k a b α (av (k + j))
        = !(Bool.xor ((a (off + j)).eval α) ((b (off + j)).eval α))
theorem eqLits_all_eq_decide (n kb va vb : Nat) (α : Assignment)
    (hxn : ∀ j, j < n → α (av (kb + j)) = !(Bool.xor (va.testBit j) (vb.testBit j)))
    (hva : va < 2 ^ n) (hvb : vb < 2 ^ n) :
    (eqLits n kb).all (Lit.eval α) = decide (va = vb)
```

`eqGo` sets every XNOR output to its actual Boolean value; `eqLits_all_eq_decide`
then turns the `andNC` output (an `all` over the XNOR literals) into
`decide (va = vb)`, for *both* values of the decision. This is the
both-valued equality witness the earlier boundary was missing.

### M4 — word encoder (soundness + completeness, composition invariant)

```lean
theorem encW_cnf_prim (t : Term) : ∀ k, PrimCnf (encW t k).2.2 (encW t k).1
theorem encW_sound (t : Term) :
    ∀ (n k : Nat) (ρ : Nat → Nat) (v : Nat) (τ : Assignment),
      HasTy t (.bitvec n) → evalWord ρ t = some v → Agrees τ ρ →
      Sat (encW t k).1 τ → ∀ i, ((encW t k).2.1 i).eval τ = v.testBit i
theorem encW_complete (t : Term) :
    ∀ (n k : Nat) (ρ : Nat → Nat) (v : Nat) (β : Assignment),
      HasTy t (.bitvec n) → evalWord ρ t = some v → Agrees β ρ →
      ∃ τ, Sat (encW t k).1 τ ∧ Agrees τ ρ ∧ (∀ m, PrimVar k m → τ m = β m)
        ∧ ∀ i, ((encW t k).2.1 i).eval τ = v.testBit i
```

`encW_complete`'s invariant `∀ m, PrimVar k m → τ m = β m` is what makes the
encoder *compose*: a later sub-encoder's witness agrees with the earlier one on
all of its variables, and `encW_cnf_prim` says those are exactly the earlier
one's variables, so `sat_congr` transports satisfaction.

### M4 — Boolean encoder and the term-level theorem

```lean
theorem encB_sound (t : Term) :
    ∀ (k : Nat) (ρ : Nat → Nat) (τ : Assignment),
      HasTy t .bool → Agrees τ ρ → Sat (encB t k).1 τ →
      ∀ b, evalBool ρ t = some b → ((encB t k).2.1).eval τ = b
theorem encB_complete (t : Term) :
    ∀ (k : Nat) (ρ : Nat → Nat) (b : Bool) (β : Assignment),
      HasTy t .bool → evalBool ρ t = some b → Agrees β ρ →
      ∃ τ, Sat (encB t k).1 τ ∧ Agrees τ ρ ∧ (∀ m, PrimVar k m → τ m = β m)
        ∧ ((encB t k).2.1).eval τ = b
theorem blast_sound (t : Term) (ρ : Nat → Nat) (τ : Assignment)
    (hty : HasTy t .bool) (hagree : Agrees τ ρ) (h : Sat (blast t) τ) :
    evalBool ρ t = some true
theorem blast_complete (t : Term) (ρ : Nat → Nat) (hty : HasTy t .bool)
    (h : evalBool ρ t = some true) :
    ∃ τ, Sat (blast t) τ ∧ Agrees τ ρ
theorem blast_equiv (t : Term) (ρ : Nat → Nat) (hty : HasTy t .bool) :
    (∃ τ, Sat (blast t) τ ∧ Agrees τ ρ) ↔ evalBool ρ t = some true
```

Non-vacuity example (compiled, not a named theorem):

```lean
example : ∃ τ : Assignment, Sat (blast (.eq 2 (.var 2 0) (.var 2 0))) τ
    ∧ Agrees τ (fun _ => 0) :=
  (blast_equiv _ _ (HasTy.eq (HasTy.var 0) (HasTy.var 0))).mpr rfl
```

### M5 — the width-indexed naming function, injective

The Rust encoder names a bit of a word variable by `(width, name, bit)`
(`vars: BTreeMap<(String, u32), Vec<Lit>>`, `bits`), i.e. **distinct
`(width, name, bit)` triples get distinct CNF variables** — that injectivity is
what keeps distinct bits distinct (and is what makes the completeness witness
`wordAssign`, which decodes a variable number back to a triple, well defined).

```lean
def encWord (n x i : Nat) : Nat := 2 * pr3 n x i
theorem encWord_inj {n x i n' x' i' : Nat} (h : encWord n x i = encWord n' x' i') :
    n = n' ∧ x = x' ∧ i = i'
theorem encWord_ne_av (n x i k : Nat) : encWord n x i ≠ av k
```

**Width bound.** `logic.rs`'s `check_width` enforces `1 ≤ width ≤ 64`. The
injectivity proof, and every theorem in this file, hold for **arbitrary `n`**:
`HasTy` has no width side condition, `encWord_inj` holds for every `n`, and
`blastEq_equiv` even for `n = 0`. The proof is therefore for all `n ≥ 1` (indeed
all `n`), strictly stronger than `1..=64`; **the Rust bound is not assumed
anywhere**. (The `1 ≤ n` case is what `logic.rs` can actually produce; the
`n = 0` extension is a harmless bonus.)

---

## 3. Encoder construct → status

| Rust (`src/native/bitblast.rs`) | Lean model | Status |
|---|---|---|
| `and(a,b)` gate | `andC` + `sat_andC` / `extend_andC` | **proved** (M1) |
| `xor(a,b)` gate | `xorC` + `sat_xorC` / `extend_xorC` | **proved** (M1) |
| `xnor(a,b)` gate | `xnorC` + `sat_xnorC` / `extend_xnorC` | **proved** (M1) |
| `or(a,b)` (built from `and`+negation in Rust) | not a primitive here; `majb`/`muxC` cover the uses; `or` is `¬(¬a∧¬b)` | **proved** indirectly (`sat_muxC`, `sat_majC`); no standalone `orC` |
| ITE/mux | `muxC` + `sat_muxC` / `extend_muxC` | **proved** (M1) |
| `majority(a,b,c)` | `majC` + `sat_majC` / `extend_majC` (6-clause Tseitin) | **proved** (M1) |
| `eq_bits` (binary `and` chain of `xnor`, seed `Const(true)`) | `blastEq` (+ `eqGates`/`andFold`) | **proved** (M2), both directions |
| `eq_bits` in a composed term (`bool_lit` → `Eq`) | `andNC` over `eqGates` + `eqGo` witness | **proved** (M4) |
| `add_bits` (ripple: `xor`,`xor`,`majority`) | `addGates` + `addGates_sat` / `addGo_facts` | **proved** (M3a), both directions |
| `add` at the term level (`bits` → `Add`) | `blastAdd`, `encW (.add …)` | **proved** (M3a/M4) |
| `sub` (`add_bits` with `b.neg()`, carry `Const(true)`) | `blastSub`, `encW (.sub …)` | **proved** (M3b/M4) |
| `not` (literal negation, no gate) | `encB (.not t) = out.not` | **proved** (M4) |
| `Term::Bool` / `Const` operand folding | `constPins` unit clauses (no folding) | modelled, **proved** semantically; see §4.2 |
| variable naming `(name,width) ↦ Vec<Lit>` | `encWord` injective triple pairing | **proved** injective (M5); see §4.2 |
| `bitblast` top-level assertion (asserts `top.neg()`) | `blast` (asserts `top` positively) | **proved** (M4), dual form; see §4.2 |
| `Cnf { num_vars, clauses }`, `to_dimacs`, `digest`, `parse_dimacs` | not modelled | **not modelled** (§4.2) |

---

## 4. Verbatim verification output

Working directory `verification/tnps`, on `staging`.

### 4.1 Version and compile

```
$ /home/one/.elan/bin/lean --version
Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)

$ /home/one/.elan/bin/lean G1.lean
'G1.encWord_inj' depends on axioms: [propext, Quot.sound]
'G1.sat_andC' depends on axioms: [propext]
'G1.sat_xorC' depends on axioms: [propext]
'G1.sat_xnorC' depends on axioms: [propext]
'G1.sat_muxC' depends on axioms: [propext]
'G1.sat_majC' depends on axioms: [propext]
'G1.extend_andC' depends on axioms: [propext]
'G1.blastEq_sound' depends on axioms: [propext, Quot.sound]
'G1.blastEq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastEq_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.addGates_sat' depends on axioms: [propext, Quot.sound]
'G1.addGo_facts' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_sound' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastSub_sound' depends on axioms: [propext, Quot.sound]
'G1.blastSub_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.eq_sound' depends on axioms: [propext, Quot.sound]
'G1.eq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.sat_andNC' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encW_bits_prim' depends on axioms: [propext, Quot.sound]
'G1.encW_sound' depends on axioms: [propext, Quot.sound]
'G1.encW_complete' depends on axioms: [propext, Quot.sound]
'G1.encB_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encB_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blast_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
EXIT_G1=0
```

No warnings. Every `#print axioms` line lists only `propext`,
`Classical.choice`, `Quot.sound` (or `propext` alone) — no `sorryAx`, no user
axiom.

### 4.2 The `sorry` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G1.lean
5:  imports nothing (no Mathlib, no `lake`, no network), contains no `sorry`, no
6:  `admit`, no `axiom` declaration, no `unsafe`, and no `native_decide`.
GREP_EXIT=0
```

Both matches are the file's own header comment (lines 5–6, describing the
absence of these constructs). **No match is in a proof.** No `axiom` declaration,
no `unsafe`, no `native_decide` anywhere in the file.

### 4.3 `Tnps.lean` recompiles unchanged (exit 0)

```
$ /home/one/.elan/bin/lean Tnps.lean
Tnps.lean:369:6: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead
Tnps.lean:591:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead
Tnps.lean:598:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead
'hasConflict_sound' depends on axioms: [propext]
'propagate_no_conflict' depends on axioms: [propext]
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
EXIT_TNPS=0
```

(Each `warning:` line above is emitted by Lean followed by a two-line `Hint:`
block with strikethrough unicode; the three warning lines and all six axiom
lines are reproduced here exactly as emitted. The warnings are pre-existing in
`Tnps.lean` — which this task must not touch — and are **not** caused by
`G1.lean`; `G1.lean` itself compiles with no warnings.) Exit status 0.

### 4.4 Both toolchains

```
$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean G1.lean
'G1.encWord_inj' depends on axioms: [propext, Quot.sound]
'G1.sat_andC' depends on axioms: [propext]
'G1.sat_xorC' depends on axioms: [propext]
'G1.sat_xnorC' depends on axioms: [propext]
'G1.sat_muxC' depends on axioms: [propext]
'G1.sat_majC' depends on axioms: [propext]
'G1.extend_andC' depends on axioms: [propext]
'G1.blastEq_sound' depends on axioms: [propext, Quot.sound]
'G1.blastEq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastEq_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.addGates_sat' depends on axioms: [propext, Quot.sound]
'G1.addGo_facts' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_sound' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastSub_sound' depends on axioms: [propext, Quot.sound]
'G1.blastSub_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.eq_sound' depends on axioms: [propext, Quot.sound]
'G1.eq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.sat_andNC' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encW_bits_prim' depends on axioms: [propext, Quot.sound]
'G1.encW_sound' depends on axioms: [propext, Quot.sound]
'G1.encW_complete' depends on axioms: [propext, Quot.sound]
'G1.encB_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encB_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blast_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
EXIT_G1_429=0

$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean Tnps.lean
EXIT_TNPS_429=0
```

The 4.29.1 audit is character-for-character identical to the 4.36.0 audit in
§4.1 (25 lines, same order).

### 4.5 Build artefacts

`lean X.lean` (no `-o`) emits no `.olean`/`.ilean`; `verification/tnps/` contains
only `compile.log  G1.lean  README.md  Tnps.lean`. `.gitignore` does **not**
cover `olean`/`ilean`, so this was checked explicitly.

---

## 5. What this does NOT establish

**(a) No encoder construct is left unproved — but "proved" is about a model.**
Every construct listed in §3 as *proved* is proved for the Lean clause sets
defined in `G1.lean`. The Rust ripple-carry/subtraction encoder is now proved
*semantically* (M3a/M3b/M4), so item (a) of the previous receipt
("the Rust ripple-carry/subtraction encoder is still unproved") **no longer
applies**. What remains is the modelling gap in (c).

**(b) No connection to the Rust executable is established (that is G3).**
Nothing here is extracted from or linked to Rust. There is no proof that
`src/native/bitblast.rs` computes these clause lists, no round-trip through
`to_dimacs`/`parse_dimacs`, and no `#eval`-against-Rust differential test. The
Lean file is a specification-level model. `Tnps.lean` still uses its own `opaque
blast` and the `blast_sound` *hypothesis*; wiring `G1.lean` into
`Tnps.lean`/`theorem1` is not done (and would require importing, which the
no-artefact constraint here forbids).

**(c) The Lean encoder is a faithful *model* of `bitblast.rs` only insofar as
the clause sets are argued to match; a literal byte-level correspondence is
not proved.** Deliberate simplifications:

1. **Constants** are not folded during gate construction. Rust's `bits` returns
   `Lit::Const((value >> i) & 1)` for a `Const`, so no gate ever sees a
   non-constant there; the model instead allocates fresh variables pinned by
   unit clauses (`constPins`). No gate sees a constant in the model either, but
   the clause set differs (extra pin clauses).
2. **`majority`** is one 6-clause Tseitin gate. Rust's `majority` is
   `or(and(a,b), and(c, xor(a,b)))` built from binary gates. Same Boolean
   function, different clauses.
3. **Term-level equality** uses an n-ary conjunction gate (`andNC`) over the
   XNOR outputs; Rust's `eq_bits` uses a binary `and` chain seeded at
   `Const(true)`. (The M2 `blastEq` *does* model the binary chain.)
4. **Carry-in** is modelled as a fresh variable pinned by a unit clause
   (`[[pos (av k)]]`, `[[neg (av k)]]`), not as `Lit::Const(bool)`.
5. **Polarity of the top-level assertion.** `blast t` appends the unit clause
   `[[out]]`, i.e. asserts the proposition; Rust's `bitblast` asserts
   `top.neg()` so that UNSAT means valid. The two forms differ by one literal;
   `blast_equiv` proves the positive form (SAT ⟺ evaluates to true), which is
   the dual of Rust's UNSAT ⟺ valid.
6. **Clause order, variable numbering, unused-variable policy.** Variable
   numbering is this model's own (`encWord` even by a Cantor-style triple
   pairing, `av` odd); Rust allocates sequentially. The `Cnf { num_vars,
   clauses }` header, the DIMACS rendering, and the digest are not modelled. In
   particular, the M5 injectivity is an *injectivity of the naming function*,
   which is the property that matters; the Rust `BTreeMap<(String,u32),
   Vec<Lit>>` cache achieves the same property by construction, not by an
   injective `Nat`-valued encoder.
7. **Evaluator identity.** `evalWord`/`evalBool` are a local copy of
   `Tnps.eval` projected onto `Option Nat` / `Option Bool`; they compute the
   same values on the same constructors (same width-modular rules), but no
   theorem `evalWord ρ t = … ↔ Tnps.eval ρ t = …` is stated.
8. **Typing.** `HasTy` omits `logic.rs`'s `1 ≤ n ≤ 64` and `v < 2^n` side
   conditions on `var`/`const`. This makes the theorem *stronger* in the width
   direction; it does not add hypotheses. The `HasTy t .bool` hypothesis of
   `blast_equiv` is the encoder's precondition, not an extra assumption
   smuggled in (see §1.3).
9. The Boolean-position dummy `([], pos 0, k)` for word terms is unreachable
   under `HasTy t .bool`; Rust rejects such terms by typing
   (`SortMismatch`/`WidthMismatch`) instead.

**(d) Width bounds and assumptions used:** none. Every theorem is for arbitrary
`n`; the `1..=64` bound of `logic.rs` is neither assumed nor needed. The only
non-core axioms used are Lean's `propext`, `Classical.choice`, `Quot.sound`
(listed in §4.1). No `sorry`, `admit`, `axiom`, `unsafe` or `native_decide` is
used anywhere in a proof.

---

## 6. Repository state

```
$ git status --short
 M research/receipts/xi-g2-blast-fragment.md
 M verification/tnps/G1.lean
```

Both files are the only changes. `G1.lean` shows as modified because it already
existed on `staging` at the phase-2 state and this turn extended it with M4; the
receipt likewise replaced the phase-2 version. No `.olean` or `.ilean` is
present, and no other file was touched — `Tnps.lean`, `README.md`,
`compile.log`, `.gitignore`, `TODO.md`, `src/`, `tools/` are unchanged.
