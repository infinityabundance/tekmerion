/-
  G1.lean — the bit-blaster equivalence (trusted-base gap G1), for a fragment.

  This file is a self-contained Lean 4.29+ **core-only** development.  It
  imports nothing (no Mathlib, no `lake`, no network), contains no `sorry`, no
  `admit`, no `axiom` declaration, no `unsafe`, and no `native_decide`.

  WHAT IS PROVED HERE (and what is not)
  -------------------------------------
  The target is the encoder in `src/native/bitblast.rs` for the term grammar of
  `src/native/logic.rs` (`verification/tnps/Tnps.lean` Part 1):

    Boolean terms:  tru | fls | not | eq n a b
    word terms:     var n x | const n v | add n a b | sub n a b

  This file discharges, completely and machine-checked:

    M1  the Tseitin gate layer: AND, XOR, XNOR (equality of two bits),
        ITE/mux and 3-input majority.  For each gate `sat_*` is an iff, hence
        the soundness direction (any satisfying CNF assignment makes the gate
        output equal the Boolean function of its inputs), and `extend_*` is the
        completeness direction (every assignment to the inputs extends to a
        satisfying CNF assignment with the output correct).
    M2  `blastEq`: equality of two width-`n` bit-vectors — `n` XNOR gates whose
        outputs feed a binary AND chain, with the accumulator asserted true.
        `blastEq_equiv`, `blastEq_sound`, `blastEq_complete` are the
        two-direction correspondence against the width-modular value semantics
        (`σ x % 2^n = σ y % 2^n`), under the explicit agreement relation
        `Agrees`.
    M3a ripple-carry addition, including the carry auxiliary variables:
        `addGates` builds `u = x⊕y`, `s = u⊕c`, `c' = maj(x,y,c)` per bit;
        `addGates_sat` (soundness) and `addGo_facts` (completeness, with the
        freshness/override lemma `sat_congr`) together give the Boolean
        correspondence; `bval`/`ripple_val`/`sumb_testBit` turn it into
        arithmetic; and `blastAdd_sound`/`blastAdd_complete` state it at the word
        level: the sum-bit literals are exactly the bits of `(σ x + σ y) % 2^n`.
    M3b two's-complement subtraction as `a + ¬b + 1`: `blastSub` negates the
        second operand's literals and uses carry-in `true`; `blastSub_sound` and
        `blastSub_complete` show the result bits are the bits of
        `(σ x % 2^n + 2^n - σ y % 2^n) % 2^n`, which is the `sub` semantics of
        `logic.rs` / `Tnps.lean` applied to the masked operand values.
    M5  the width/identifier/bit naming function `encWord`, proved injective
        (`encWord_inj`) and disjoint from the auxiliary gate namespace `av`
        (`encWord_ne_av`).

    M4  term-level composition, **complete** for the fragment
        `tru | fls | not | eq n a b | add n a b | sub n a b | var n x | const n v`:
        * the *both-valued* XNOR witness `eqGo` closes the `not (eq …)` gap
          (`eqGo_sat`, `eqGo_val`, with `eqLits_all_eq_decide` turning the
          `andNC` output into `decide (va = vb)`);
        * `encW_sound` and `encW_complete`: the word encoder's output literals
          are exactly the bits of `evalWord ρ t`, both directions, with the
          composition invariant "preserves every `PrimVar k` variable" and the
          freshness/allocation bound `encW_cnf_prim`;
        * `encB_sound` and `encB_complete` for the Boolean encoder over
          `tru`, `fls`, `not`, `eq` (word subterms go through `encW`);
        * `blast t := (encB t 0).1 ++ [[(encB t 0).2.1]]` and the term-level
          equivalence
          `blast_equiv : HasTy t .bool →
             ((∃ τ, Sat (blast t) τ ∧ Agrees τ ρ) ↔ evalBool ρ t = some true)`,
          plus the two named directions `blast_sound` and `blast_complete`.
        The typing hypothesis `HasTy t .bool` is required in the direction
        `→` of the equivalence (a word term has no Boolean value, so the two
        sides are not equivalent without it); it mirrors the `HasType P .bool`
        hypothesis of `Tnps.blast_sound`.  Widths are tracked precisely because
        `eq n a b` compares the full values, while the CNF only sees bits
        `0 … n-1`; well-typedness at the *same* width is what makes the
        comparison agree (`evalWord_lt`).

  THE FRAGMENT.  Everything above is for terms built from the eight
  constructors of `Term` (equivalently: every well-typed term of `logic.rs`).
  `HasTy` drops the `1 ≤ n ≤ 64` side conditions, so the result is for
  arbitrary widths — see the width note below.

  WIDTH BOUND (M5 caveat).  `src/native/logic.rs` (`check_width`) enforces
  `1 ≤ width ≤ 64`.  The injectivity proof and every theorem in this file make
  **no width assumption at all**: `encWord_inj` holds for every `n`,
  `blastEq_equiv` holds for every `n ≥ 0` (the `n = 0` case is the vacuous
  equality), and `blast_equiv` holds for arbitrary widths because `HasTy` has
  no width side condition.  This is strictly stronger than the `1..=64` the
  Rust code enforces, so the Rust bound is not assumed anywhere.  Concretely, the Rust
  encoder names a bit by `(width, name, bit index)`; `encWord` is exactly that
  naming function, and its injectivity is what guarantees that distinct bits of
  distinct `(width, name)` pairs receive distinct CNF variables — without it the
  completeness witness `wordAssign` (which decodes a variable number back to its
  `(width, name, bit)` triple) would not be well defined.

  MODELLING DEVIATIONS from `bitblast.rs` (deliberate; argued in the receipt):
    * constants are not folded during gate construction; a `const` occurrence is
      encoded as fresh variables pinned by unit clauses.  Consequently no gate
      ever sees a constant operand (as in Rust), but the clause set is not the
      Rust clause set.
    * `majority` is modelled as one 6-clause Tseitin gate, whereas Rust builds
      `or(and(a,b), and(c, xor(a,b)))` from binary gates.
    * the equality accumulator is a binary AND chain seeded at a variable pinned
      to true (`av n`), whereas Rust seeds it at `Const(true)`.
    * `blastEq` asserts the equality proposition *positively* (the final
      accumulator is forced true); `bitblast.rs`'s `bitblast` asserts its
      negation, so that UNSAT means valid.  The two forms differ by one literal;
      we prove the positive form.
    * variable numbering is this model's own (`encWord` even, `av` odd); the
      byte-level variable numbering of `bitblast.rs` is not reproduced.
    * the emitted CNF is a list of clauses over `Nat`-indexed literals; the
      `Cnf { num_vars, clauses }` header and the DIMACS rendering are not
      modelled.
    * the term grammar and evaluator of `Tnps.lean` are not imported (to keep
      this file free of build artefacts); the word/Boolean evaluators here
      (`evalWord`, `evalBool`) are a local copy of `Tnps.eval` projected onto its
      two result shapes, and `blast_equiv` is stated against a valuation
      `ρ : Nat → Nat` and `Nat.testBit`.  `evalWord`/`evalBool` are definitionally
      the same computations as `Tnps.eval` on the same constructors, but no
      formal identity theorem with `Tnps.eval` is stated here.
    * in `encB`, a word term in Boolean position gets the dummy encoding
      `([], pos 0, k)`.  Such a term is unreachable under `HasTy t .bool` in
      the soundness/equivalence theorems, so the dummy never affects a proved
      statement; the Rust encoder rejects such terms by typing instead.
    * `blast t` asserts the output literal *positively* (a final unit clause),
      i.e. SAT means "evaluates to true"; Rust's `bitblast` asserts the
      negation so that UNSAT means valid.  The two differ by one literal; we
      prove the positive form (and `blast_equiv` is its exact statement).
    * clause order, variable numbering and the unused-variable policy are this
      model's own (`encWord` even, `av` odd).  A literal byte-level
      correspondence between the emitted clause lists is **not** proved; what is
      proved is that the clause *sets* of this model have the stated semantics.
-/

namespace G1

/-! ## Part 0 — literals, clauses, CNF and satisfaction -/

/-- A DIMACS-style literal.  The Rust encoder uses `i32` with a sign; here the
    polarity is a constructor and the variable is a `Nat`.  `Lit.var` and
    `Lit.not` realise the `|l|` / `-l` operations. -/
inductive Lit : Type where
  | pos (v : Nat)
  | neg (v : Nat)
deriving DecidableEq, Repr

namespace Lit

/-- Truth of a literal under a total CNF assignment `α : Nat → Bool`. -/
def eval (α : Nat → Bool) : Lit → Bool
  | .pos v => α v
  | .neg v => !α v

/-- The underlying CNF variable. -/
def var : Lit → Nat
  | .pos v => v
  | .neg v => v

/-- Literal negation. -/
def not : Lit → Lit
  | .pos v => .neg v
  | .neg v => .pos v

@[simp] theorem eval_pos (α : Nat → Bool) (v : Nat) : (pos v).eval α = α v := rfl
@[simp] theorem eval_neg (α : Nat → Bool) (v : Nat) : (neg v).eval α = !α v := rfl
@[simp] theorem var_pos (v : Nat) : (pos v).var = v := rfl
@[simp] theorem var_neg (v : Nat) : (neg v).var = v := rfl
@[simp] theorem eval_not (α : Nat → Bool) (l : Lit) : (l.not).eval α = !(l.eval α) := by
  cases l <;> simp [not, eval]
@[simp] theorem var_not (l : Lit) : l.not.var = l.var := by cases l <;> rfl
@[simp] theorem not_not (l : Lit) : l.not.not = l := by cases l <;> rfl

end Lit

abbrev Clause := List Lit
abbrev Cnf := List Clause
/-- A total CNF assignment. -/
abbrev Assignment := Nat → Bool

/-- A clause is satisfied when one of its literals is true.  Written
    recursively, so that the clause lists of the gate encodings reduce
    definitionally. -/
def CSat : Clause → Assignment → Prop
  | [], _ => False
  | l :: C, α => l.eval α = true ∨ CSat C α

/-- A CNF is satisfied when every clause is satisfied. -/
def Sat : Cnf → Assignment → Prop
  | [], _ => True
  | C :: F, α => CSat C α ∧ Sat F α

/-- Satisfiability of a CNF. -/
def Satis (F : Cnf) : Prop := ∃ α, Sat F α

theorem sat_nil (α : Assignment) : Sat [] α := trivial

/-- `CSat` as the usual existential over the clause. -/
theorem csat_exists (C : Clause) (α : Assignment) :
    CSat C α ↔ ∃ l, l ∈ C ∧ l.eval α = true := by
  induction C with
  | nil => simp [CSat]
  | cons l C ih =>
      simp only [CSat, List.mem_cons]
      constructor
      · rintro (h | h)
        · exact ⟨l, Or.inl rfl, h⟩
        · obtain ⟨x, hx, hv⟩ := ih.mp h
          exact ⟨x, Or.inr hx, hv⟩
      · rintro ⟨x, hx, hv⟩
        rcases hx with rfl | hx
        · exact Or.inl hv
        · exact Or.inr (ih.mpr ⟨x, hx, hv⟩)

/-- `Sat` as the usual universal over the clause list. -/
theorem sat_forall (F : Cnf) (α : Assignment) :
    Sat F α ↔ ∀ C, C ∈ F → CSat C α := by
  induction F with
  | nil => simp [Sat]
  | cons C F ih =>
      simp only [Sat, List.mem_cons]
      constructor
      · rintro ⟨h1, h2⟩ D (rfl | hD)
        · exact h1
        · exact ih.mp h2 D hD
      · intro h
        exact ⟨h C (Or.inl rfl), ih.mpr (fun D hD => h D (Or.inr hD))⟩

/-- Every clause of `F` is satisfied.  (The `C ∈ F → CSat C α` reading.) -/
theorem sat_mem {F : Cnf} {α : Assignment} {C : Clause} (h : Sat F α) (hm : C ∈ F) :
    CSat C α :=
  (sat_forall F α).mp h C hm

/-- Satisfaction of an appended CNF splits. -/
theorem sat_append (F G : Cnf) (α : Assignment) : Sat (F ++ G) α ↔ Sat F α ∧ Sat G α := by
  induction F with
  | nil => simp [Sat]
  | cons D F ih =>
      simp only [Sat, List.cons_append, ih]
      constructor
      · rintro ⟨h1, h2, h3⟩
        exact ⟨⟨h1, h2⟩, h3⟩
      · rintro ⟨⟨h1, h2⟩, h3⟩
        exact ⟨h1, h2, h3⟩

/-! ## Part 1 (M5) — width-indexed variable names, injective

  The Rust encoder names a bit of a word variable by `(width, name, bit index)`.
  Here the naming function `encWord` is a triple pairing into `Nat`, and it is
  **injective** (`encWord_inj`).  Auxiliary gate variables live in a disjoint
  (odd) namespace `av`, so a fresh gate variable can never collide with a
  word bit (`encWord_ne_av`).  The proof holds for *every* width `n`, not only
  `1 ≤ n ≤ 64`, which is strictly stronger than the bound the Rust code
  enforces. -/

/-- Cantor-style pairing with the triangular number doubled so that no division
    appears: `pr a b = (a+b)(a+b+1) + 2a`.  For `s = a+b`, `pr a b` lies in
    `[s(s+1), s(s+1)+2s]`, and the next block starts at `(s+1)(s+2) = s(s+1)+2s+2`. -/
def pr (a b : Nat) : Nat := (a + b) * (a + b + 1) + 2 * a

def prT (s : Nat) : Nat := s * (s + 1)

theorem prT_succ (s : Nat) : prT (s + 1) = prT s + 2 * s + 2 := by
  unfold prT
  rw [Nat.mul_succ, Nat.succ_mul]
  omega

theorem pr_eq (a b : Nat) : pr a b = prT (a + b) + 2 * a := rfl

theorem pr_ge (a b : Nat) : prT (a + b) ≤ pr a b := by
  rw [pr_eq]; omega

theorem pr_lt (a b : Nat) : pr a b < prT (a + b + 1) := by
  rw [pr_eq, prT_succ]
  have h : a ≤ a + b := Nat.le_add_right a b
  omega

theorem prT_mono {s t : Nat} (h : s ≤ t) : prT s ≤ prT t := by
  unfold prT
  exact Nat.mul_le_mul h (Nat.succ_le_succ h)

/-- `pr` is injective. -/
theorem pr_inj {a b a' b' : Nat} (h : pr a b = pr a' b') : a = a' ∧ b = b' := by
  have hs : a + b = a' + b' := by
    rcases Nat.lt_trichotomy (a + b) (a' + b') with hlt | heq | hgt
    · exfalso
      have hle : a + b + 1 ≤ a' + b' := hlt
      have hm := prT_mono hle
      have h1 := pr_lt a b
      have h2 := pr_ge a' b'
      omega
    · exact heq
    · exfalso
      have hle : a' + b' + 1 ≤ a + b := hgt
      have hm := prT_mono hle
      have h1 := pr_lt a' b'
      have h2 := pr_ge a b
      omega
  have ha : a = a' := by
    rw [pr_eq, pr_eq] at h
    rw [hs] at h
    omega
  have hb : b = b' := by omega
  exact ⟨ha, hb⟩

/-- Triple pairing: `(n, x, i) ↦ pr n (pr x i)`. -/
def pr3 (n x i : Nat) : Nat := pr n (pr x i)

theorem pr3_inj {n x i n' x' i' : Nat} (h : pr3 n x i = pr3 n' x' i') :
    n = n' ∧ x = x' ∧ i = i' := by
  unfold pr3 at h
  obtain ⟨h1, h2⟩ := pr_inj h
  obtain ⟨h2', h3⟩ := pr_inj h2
  exact ⟨h1, h2', h3⟩

/-- The CNF variable naming function for a bit of a word variable:
    `encWord width name bit`.  Always even (see `encWord_even`). -/
def encWord (n x i : Nat) : Nat := 2 * pr3 n x i

/-- The auxiliary (Tseitin gate output) variable namespace.  Always odd. -/
def av (k : Nat) : Nat := 2 * k + 1

theorem encWord_even (n x i : Nat) : encWord n x i = 2 * pr3 n x i := rfl

/-- **M5: the naming function is injective.**  Distinct `(width, name, bit)`
    triples name distinct CNF variables. -/
theorem encWord_inj {n x i n' x' i' : Nat} (h : encWord n x i = encWord n' x' i') :
    n = n' ∧ x = x' ∧ i = i' := by
  unfold encWord at h
  have h' : pr3 n x i = pr3 n' x' i' := by omega
  exact pr3_inj h'

/-- A word bit never collides with an auxiliary variable. -/
theorem encWord_ne_av (n x i k : Nat) : encWord n x i ≠ av k := by
  unfold encWord av
  omega

/-- The bit literals of a word variable occurrence at width `n`. -/
def varBits (n x : Nat) : Nat → Lit := fun i => Lit.pos (encWord n x i)

/-- Agreement between a CNF assignment `τ` and a term valuation `σ : Nat → Nat`:
    the CNF variable for bit `i` of word variable `x` at width `n` carries the
    `i`-th bit of `σ x` masked to `n` bits. -/
def Agrees (τ : Assignment) (σ : Nat → Nat) : Prop :=
  ∀ (n x i : Nat), τ (encWord n x i) = (σ x % 2 ^ n).testBit i

/-! ## Part 2 (M1) — the Tseitin gate layer

  Each gate is a clause set over variable `v` and literal inputs.  `sat_*` is
  the exact truth condition of the gate; `extend_*` is the extension
  (completeness) property.  All `sat_*` statements are *iff*, hence they give
  both the soundness direction (a satisfying assignment forces the output
  equation) and the "output equation implies satisfaction" direction. -/

/-- `v ↔ a ∧ b`. -/
def andC (a b : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .pos v], [a, .neg v], [b, .neg v]]

/-- `v ↔ a ⊕ b`. -/
def xorC (a b : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .neg v], [a, b, .neg v], [a, b.not, .pos v], [a.not, b, .pos v]]

/-- `v ↔ ¬(a ⊕ b)`. -/
def xnorC (a b : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .pos v], [a, b, .pos v], [a, b.not, .neg v], [a.not, b, .neg v]]

/-- `v ↔ if c then t else e`. -/
def muxC (c t e : Lit) (v : Nat) : Cnf :=
  [[c.not, t.not, .pos v], [c.not, t, .neg v], [c, e.not, .pos v], [c, e, .neg v]]

/-- `v ↔ majority(a,b,c)`, the Rust `or(and(a,b), and(c, xor(a,b)))` function. -/
def majC (a b c : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .pos v], [a.not, c.not, .pos v], [b.not, c.not, .pos v],
   [.neg v, a, b], [.neg v, a, c], [.neg v, b, c]]

/-- Boolean majority, defined exactly as `bitblast.rs`'
    `or(and(a,b), and(c, xor(a,b)))`. -/
def majb (a b c : Bool) : Bool := (a && b) || (c && Bool.xor a b)

theorem sat_andC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (andC a b v) α ↔ α v = (a.eval α && b.eval α) := by
  simp only [andC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all
  · intro h
    refine ⟨?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all)

theorem sat_xorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xorC a b v) α ↔ α v = Bool.xor (a.eval α) (b.eval α) := by
  simp only [xorC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor]
  · intro h
    refine ⟨?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor])

theorem sat_xnorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xnorC a b v) α ↔ α v = !(Bool.xor (a.eval α) (b.eval α)) := by
  simp only [xnorC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor]
  · intro h
    refine ⟨?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor])

theorem sat_muxC (c t e : Lit) (v : Nat) (α : Assignment) :
    Sat (muxC c t e v) α ↔ α v = (if c.eval α = true then t.eval α else e.eval α) := by
  simp only [muxC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, _⟩
    cases hc : c.eval α <;> cases ht : t.eval α <;> cases he : e.eval α <;> cases hv : α v <;>
      simp_all
  · intro h
    refine ⟨?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases hc : c.eval α <;> cases ht : t.eval α <;> cases he : e.eval α <;> cases hv : α v <;>
        simp_all)

theorem sat_majC (a b c : Lit) (v : Nat) (α : Assignment) :
    Sat (majC a b c v) α ↔ α v = majb (a.eval α) (b.eval α) (c.eval α) := by
  simp only [majC, majb, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, h5, h6, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hc : c.eval α <;> cases hv : α v <;>
      simp_all [Bool.xor]
  · intro h
    refine ⟨?_, ?_, ?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hc : c.eval α <;> cases hv : α v <;>
        simp_all [Bool.xor])

/-! ### Completeness (extension) for each gate -/

/-- `α` with variable `v` overwritten by `b`. -/
def override (α : Assignment) (v : Nat) (b : Bool) : Assignment :=
  fun m => if m = v then b else α m

@[simp] theorem override_same (α : Assignment) (v : Nat) (b : Bool) : override α v b v = b := by
  simp [override]

theorem override_ne (α : Assignment) (v : Nat) (b : Bool) {m : Nat} (h : m ≠ v) :
    override α v b m = α m := by
  simp [override, h]

/-- Overwriting the variable of a literal that does not use it changes nothing. -/
theorem eval_override (α : Assignment) (v : Nat) (b : Bool) (l : Lit) (h : l.var ≠ v) :
    l.eval (override α v b) = l.eval α := by
  cases l with
  | pos w => simp [Lit.var] at h; simp [override, h]
  | neg w => simp [Lit.var] at h; simp [override, h]

theorem extend_andC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (andC a b v) (override α v (a.eval α && b.eval α)) ∧
      override α v (a.eval α && b.eval α) v = (a.eval α && b.eval α) ∧
      (∀ m, m ≠ v → override α v (a.eval α && b.eval α) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_andC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_xorC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (xorC a b v) (override α v (Bool.xor (a.eval α) (b.eval α))) ∧
      override α v (Bool.xor (a.eval α) (b.eval α)) v = Bool.xor (a.eval α) (b.eval α) ∧
      (∀ m, m ≠ v → override α v (Bool.xor (a.eval α) (b.eval α)) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_xorC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_xnorC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (xnorC a b v) (override α v (!(Bool.xor (a.eval α) (b.eval α)))) ∧
      override α v (!(Bool.xor (a.eval α) (b.eval α))) v = !(Bool.xor (a.eval α) (b.eval α)) ∧
      (∀ m, m ≠ v → override α v (!(Bool.xor (a.eval α) (b.eval α))) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_xnorC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_muxC (c t e : Lit) (v : Nat) (α : Assignment)
    (hc : c.var ≠ v) (ht : t.var ≠ v) (he : e.var ≠ v) :
    Sat (muxC c t e v) (override α v (if c.eval α = true then t.eval α else e.eval α)) ∧
      override α v (if c.eval α = true then t.eval α else e.eval α) v
        = (if c.eval α = true then t.eval α else e.eval α) ∧
      (∀ m, m ≠ v → override α v (if c.eval α = true then t.eval α else e.eval α) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_muxC, eval_override _ _ _ c hc, eval_override _ _ _ t ht, eval_override _ _ _ e he,
      override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_majC (a b c : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) (hc : c.var ≠ v) :
    Sat (majC a b c v) (override α v (majb (a.eval α) (b.eval α) (c.eval α))) ∧
      override α v (majb (a.eval α) (b.eval α) (c.eval α)) v
        = majb (a.eval α) (b.eval α) (c.eval α) ∧
      (∀ m, m ≠ v → override α v (majb (a.eval α) (b.eval α) (c.eval α)) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_majC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, eval_override _ _ _ c hc,
      override_same]
  · intro m hm
    exact override_ne _ _ _ hm

/-! ## Part 3 (M2) — equality of two width-`n` bit-vectors

  `blastEq n x y` is `n` XNOR gates (variables `av 0 … av (n-1)`) whose outputs
  feed a binary AND chain (seed `av n` pinned true, gates at `av (n+1) …`),
  and the final accumulator is asserted true.  The top-level unit clause makes
  the CNF satisfiable exactly when all bits agree. -/

/-- `n` XNOR gates over the bit pairs `(a (off+j), b (off+j))`, outputs at
    `av (k+j)`. -/
def eqGates : Nat → Nat → Nat → (Nat → Lit) → (Nat → Lit) → Cnf
  | 0, _, _, _, _ => []
  | n + 1, off, k, a, b => xnorC (a off) (b off) (av k) ++ eqGates n (off + 1) (k + 1) a b

/-- The XNOR output literals at `av k … av (k+n-1)`. -/
def eqLits : Nat → Nat → List Lit
  | 0, _ => []
  | n + 1, k => Lit.pos (av k) :: eqLits n (k + 1)

/-- The clauses of the binary AND chain over `ls`, starting at counter `k`. -/
def andFold (acc : Lit) : List Lit → Nat → Cnf
  | [], _ => []
  | l :: ls, k => andC acc l (av k) ++ andFold (Lit.pos (av k)) ls (k + 1)

/-- The accumulator literal of the chain (kept as a separate recursion so that
    the specification talks about the same fold). -/
def andFoldLit (acc : Lit) : List Lit → Nat → Lit
  | [], _ => acc
  | _ :: ls, k => andFoldLit (Lit.pos (av k)) ls (k + 1)

/-- The equality CNF for two word variables at width `n`, asserted true.  It is
    split into named parts so that the decomposition lemmas read cleanly. -/
def blastEqA (n x y : Nat) : Cnf := eqGates n 0 0 (varBits n x) (varBits n y)

def blastEqB (n : Nat) : Cnf := [[Lit.pos (av n)]]

def blastEqC (n : Nat) : Cnf := andFold (Lit.pos (av n)) (eqLits n 0) (n + 1)

def blastEqD (n : Nat) : Cnf := [[andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)]]

def blastEq (n x y : Nat) : Cnf := blastEqA n x y ++ blastEqB n ++ blastEqC n ++ blastEqD n

/-- Soundness decomposition of `eqGates`: a satisfying assignment makes each
    XNOR output equal the XNOR of the corresponding input bits. -/
theorem eqGates_sat (n off k : Nat) (a b : Nat → Lit) (α : Assignment)
    (h : Sat (eqGates n off k a b) α) :
    ∀ j, j < n → α (av (k + j)) = !(Bool.xor ((a (off + j)).eval α) ((b (off + j)).eval α)) := by
  induction n generalizing off k with
  | zero => intro j hj; omega
  | succ m ih =>
      intro j hj
      simp only [eqGates] at h
      obtain ⟨h1, h2⟩ := (sat_append _ _ _).mp h
      have hx : α (av k) = !(Bool.xor ((a off).eval α) ((b off).eval α)) :=
        (sat_xnorC (a off) (b off) (av k) α).mp h1
      cases j with
      | zero => simpa using hx
      | succ j' =>
          have := ih (off + 1) (k + 1) h2 j' (by omega)
          simpa [Nat.add_assoc, Nat.add_comm, Nat.add_left_comm] using this

/-- The XNOR output literal at index `j < n` belongs to `eqLits n k`. -/
theorem mem_eqLits (n k j : Nat) (h : j < n) : Lit.pos (av (k + j)) ∈ eqLits n k := by
  induction n generalizing k j with
  | zero => omega
  | succ m ih =>
      cases j with
      | zero => simp [eqLits]
      | succ j' =>
          simp only [eqLits, List.mem_cons]
          right
          have h1 := ih (k + 1) j' (by omega)
          have hk : k + (j' + 1) = (k + 1) + j' := by omega
          rw [hk]
          exact h1

/-- Soundness of the AND chain: the final accumulator is the conjunction of
    the seed with all list elements. -/
theorem andFold_sat (acc : Lit) (ls : List Lit) (k : Nat) (α : Assignment)
    (h : Sat (andFold acc ls k) α) :
    (andFoldLit acc ls k).eval α = (acc.eval α && ls.all (Lit.eval α)) := by
  induction ls generalizing acc k with
  | nil => simp [andFoldLit]
  | cons l ls ih =>
      simp only [andFold, andFoldLit] at h ⊢
      obtain ⟨h1, h2⟩ := (sat_append _ _ _).mp h
      have hg : α (av k) = (acc.eval α && l.eval α) := (sat_andC acc l (av k) α).mp h1
      have hir := ih (Lit.pos (av k)) (k + 1) h2
      rw [hir, Lit.eval_pos, hg, List.all_cons, Bool.and_assoc]

/-- Completeness of the AND chain when the witness has every auxiliary variable
    set to `true` (the witness used in `blastEq_equiv`). -/
theorem andFold_true (acc : Lit) (ls : List Lit) (k : Nat) (α : Assignment)
    (hav : ∀ j, α (av j) = true) (ha : acc.eval α = true)
    (hl : ∀ l, l ∈ ls → l.eval α = true) :
    Sat (andFold acc ls k) α ∧ (andFoldLit acc ls k).eval α = true := by
  induction ls generalizing acc k with
  | nil =>
      refine ⟨trivial, ?_⟩
      simpa [andFoldLit] using ha
  | cons l ls ih =>
      simp only [andFold, andFoldLit]
      have hgate : Sat (andC acc l (av k)) α := by
        rw [sat_andC, hav k, ha, hl l (List.mem_cons_self)]
        rfl
      obtain ⟨hs, he⟩ := ih (Lit.pos (av k)) (k + 1) (by simpa using hav k)
        (fun l' hl' => hl l' (List.mem_cons_of_mem _ hl'))
      exact ⟨(sat_append _ _ _).mpr ⟨hgate, hs⟩, he⟩

/-! ### M2 — the equivalence theorem for `blastEq` -/

/-- `Bool.xor` is `false` only on equal inputs. -/
theorem xor_false_eq {a b : Bool} (h : Bool.xor a b = false) : a = b := by
  cases a <;> cases b <;> simp [Bool.xor] at h ⊢

/-- If two numbers below `2^n` have equal bits at every position `< n`, they are
    equal. -/
theorem masked_eq_of_bits (n x y : Nat)
    (h : ∀ i, i < n → (x % 2 ^ n).testBit i = (y % 2 ^ n).testBit i) :
    x % 2 ^ n = y % 2 ^ n := by
  apply Nat.eq_of_testBit_eq
  intro j
  by_cases hj : j < n
  · exact h j hj
  · have hle : 2 ^ n ≤ 2 ^ j := Nat.pow_le_pow_right (by decide) (by omega)
    have hx : x % 2 ^ n < 2 ^ j :=
      Nat.lt_of_lt_of_le (Nat.mod_lt _ (Nat.two_pow_pos n)) hle
    have hy : y % 2 ^ n < 2 ^ j :=
      Nat.lt_of_lt_of_le (Nat.mod_lt _ (Nat.two_pow_pos n)) hle
    rw [Nat.testBit_lt_two_pow hx, Nat.testBit_lt_two_pow hy]

/-- Soundness of `blastEq`: any satisfying, `σ`-agreeing assignment implies the
    two word values are equal modulo `2^n`. -/
theorem blastEq_sound (n x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastEq n x y) τ) :
    σ x % 2 ^ n = σ y % 2 ^ n := by
  unfold blastEq at h
  have h1 := (sat_append (blastEqA n x y ++ blastEqB n ++ blastEqC n) (blastEqD n) τ).mp h
  have h2 := (sat_append (blastEqA n x y ++ blastEqB n) (blastEqC n) τ).mp h1.1
  have h3 := (sat_append (blastEqA n x y) (blastEqB n) τ).mp h2.1
  simp only [blastEqA, blastEqB, blastEqC, blastEqD] at h3 h2 h1
  have hseedval : (Lit.pos (av n)).eval τ = true := by
    have hh := h3.2
    simpa [Sat, CSat] using hh
  have hfinal : (andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)).eval τ = true := by
    have hh := h1.2
    simpa [Sat, CSat] using hh
  have hchainval := andFold_sat (Lit.pos (av n)) (eqLits n 0) (n + 1) τ h2.2
  have hall : (eqLits n 0).all (Lit.eval τ) = true := by
    rw [hchainval, hseedval] at hfinal
    simpa using hfinal
  have hxnorval : ∀ j, j < n → τ (av j) = true := by
    intro j hj
    have htrue := (List.all_eq_true).mp hall _ (mem_eqLits n 0 j hj)
    simpa using htrue
  have hbits : ∀ j, j < n → (σ x % 2 ^ n).testBit j = (σ y % 2 ^ n).testBit j := by
    intro j hj
    have hx := eqGates_sat n 0 0 (varBits n x) (varBits n y) τ h3.1 j hj
    simp only [Nat.zero_add] at hx
    rw [hxnorval j hj] at hx
    have hxor : Bool.xor ((varBits n x j).eval τ) ((varBits n y j).eval τ) = false := by
      cases hh : Bool.xor ((varBits n x j).eval τ) ((varBits n y j).eval τ)
      · rfl
      · simp [hh] at hx
    have hxy := xor_false_eq hxor
    simp only [varBits, Lit.eval_pos] at hxy
    rw [hagree n x j, hagree n y j] at hxy
    exact hxy
  exact masked_eq_of_bits n (σ x) (σ y) hbits

/-- The canonical bit assignment of `σ`: it agrees with `σ` on every word bit
    (`wordAssign_agree`) and is `true` on every auxiliary variable
    (`wordAssign_av`).  Defined noncomputably because it decodes the naming
    function; the proof only needs injectivity of `encWord`. -/
noncomputable def wordAssign (σ : Nat → Nat) : Assignment := by
  classical
  exact fun m =>
    if h : ∃ p : Nat × Nat × Nat, encWord p.1 p.2.1 p.2.2 = m then
      (σ (Classical.choose h).2.1 % 2 ^ (Classical.choose h).1).testBit (Classical.choose h).2.2
    else true

theorem wordAssign_agree (σ : Nat → Nat) (n x i : Nat) :
    wordAssign σ (encWord n x i) = (σ x % 2 ^ n).testBit i := by
  unfold wordAssign
  split
  · rename_i h
    obtain ⟨h1, h2, h3⟩ := encWord_inj (Classical.choose_spec h)
    rw [h1, h2, h3]
  · rename_i h
    exact (False.elim (h ⟨(n, x, i), rfl⟩))

theorem wordAssign_av (σ : Nat → Nat) (j : Nat) : wordAssign σ (av j) = true := by
  unfold wordAssign
  split
  · rename_i h
    obtain ⟨p, hp⟩ := h
    exact False.elim (encWord_ne_av p.1 p.2.1 p.2.2 j hp)
  · rfl

/-- Completeness of the XNOR layer: when all bit pairs agree and the witness has
    every auxiliary variable `true`, the XNOR gates are satisfied. -/
theorem eqGates_complete (n off k : Nat) (a b : Nat → Lit) (α : Assignment)
    (hav : ∀ j, α (av j) = true)
    (hbits : ∀ j, j < n → (a (off + j)).eval α = (b (off + j)).eval α) :
    Sat (eqGates n off k a b) α := by
  induction n generalizing off k with
  | zero => simp [eqGates, Sat]
  | succ m ih =>
      simp only [eqGates]
      rw [sat_append]
      refine ⟨?_, ?_⟩
      · rw [sat_xnorC, hav k]
        have hb0 : (b (off + 0)).eval α = (a (off + 0)).eval α :=
          (hbits 0 (by omega)).symm
        simp only [Nat.add_zero] at hb0
        rw [hb0]
        cases (a off).eval α <;> simp [Bool.xor]
      · apply ih (off + 1) (k + 1)
        intro j hj
        have hh := hbits (j + 1) (by omega)
        have he : off + (j + 1) = (off + 1) + j := by omega
        rw [he] at hh
        exact hh

/-- Every element of `eqLits n k` is true when all auxiliary variables are. -/
theorem eqLits_true (n k : Nat) (α : Assignment) (hav : ∀ j, α (av j) = true) :
    ∀ l, l ∈ eqLits n k → l.eval α = true := by
  induction n generalizing k with
  | zero => intro l hl; simp [eqLits] at hl
  | succ m ih =>
      intro l hl
      simp only [eqLits, List.mem_cons] at hl
      rcases hl with rfl | hl
      · simpa using hav k
      · exact ih (k + 1) l hl

/-- Completeness of `blastEq`: equal word values yield a satisfying,
    `σ`-agreeing assignment. -/
theorem blastEq_complete (n x y : Nat) (σ : Nat → Nat)
    (h : σ x % 2 ^ n = σ y % 2 ^ n) :
    ∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ := by
  refine ⟨wordAssign σ, ?_, wordAssign_agree σ⟩
  unfold blastEq
  have hbits : ∀ j, j < n →
      (varBits n x (0 + j)).eval (wordAssign σ) =
        (varBits n y (0 + j)).eval (wordAssign σ) := by
    intro j hj
    simp only [varBits, Lit.eval_pos, Nat.zero_add]
    rw [wordAssign_agree, wordAssign_agree, h]
  have hx := eqGates_complete n 0 0 (varBits n x) (varBits n y) (wordAssign σ)
    (wordAssign_av σ) hbits
  have hseed : Sat [[Lit.pos (av n)]] (wordAssign σ) := by
    show CSat [Lit.pos (av n)] (wordAssign σ) ∧ Sat [] (wordAssign σ)
    exact ⟨Or.inl (by simpa using wordAssign_av σ n), trivial⟩
  have hchain := (andFold_true (Lit.pos (av n)) (eqLits n 0) (n + 1) (wordAssign σ)
    (wordAssign_av σ) (by simpa using wordAssign_av σ n)
    (eqLits_true n 0 (wordAssign σ) (wordAssign_av σ))).1
  have hfinal : Sat [[andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)]] (wordAssign σ) := by
    show CSat [andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)] (wordAssign σ) ∧
      Sat [] (wordAssign σ)
    exact ⟨Or.inl (andFold_true (Lit.pos (av n)) (eqLits n 0) (n + 1) (wordAssign σ)
      (wordAssign_av σ) (by simpa using wordAssign_av σ n)
      (eqLits_true n 0 (wordAssign σ) (wordAssign_av σ))).2, trivial⟩
  exact (sat_append (blastEqA n x y ++ blastEqB n ++ blastEqC n) (blastEqD n) (wordAssign σ)).mpr
    ⟨(sat_append (blastEqA n x y ++ blastEqB n) (blastEqC n) (wordAssign σ)).mpr
      ⟨(sat_append (blastEqA n x y) (blastEqB n) (wordAssign σ)).mpr ⟨hx, hseed⟩, hchain⟩,
     hfinal⟩

/-- **M2 — equality.**  `blastEq` is satisfiable under a `σ`-agreeing assignment
    exactly when the two width-`n` word values agree.  Both directions are
    proved: `blastEq_sound` and `blastEq_complete`. -/
theorem blastEq_equiv (n x y : Nat) (σ : Nat → Nat) :
    (∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ) ↔ σ x % 2 ^ n = σ y % 2 ^ n := by
  constructor
  · rintro ⟨τ, hsat, hagree⟩
    exact blastEq_sound n x y σ τ hagree hsat
  · exact blastEq_complete n x y σ

/-! ### Non-vacuity checks (compile-time `example`s, not named theorems) -/

/-- A true equality yields a satisfiable CNF (the encoder is not vacuously
    unsatisfiable). -/
example : ∃ τ : Assignment, Sat (blastEq 1 0 0) τ ∧ Agrees τ (fun _ => 0) :=
  (blastEq_equiv 1 0 0 (fun _ => 0)).mpr (by simp)

/-- A false equality is not satisfiable under a valuation that separates the two
    variables (`σ = id` gives `0` and `1`), so `blastEq_equiv` is not vacuous. -/
example : ¬ ∃ τ : Assignment, Sat (blastEq 1 0 1) τ ∧ Agrees τ (fun m => m) := by
  intro h
  have hh := (blastEq_equiv 1 0 1 (fun m => m)).mp h
  simp at hh

/-- The AND gate is not vacuous: forcing the output true while an input is false
    has no satisfying assignment. -/
example : ¬ Sat (andC (Lit.pos 0) (Lit.pos 1) 2) (fun m => m == 2) := by
  intro h
  have hh := (sat_andC (Lit.pos 0) (Lit.pos 1) 2 (fun m => m == 2)).mp h
  simp [Lit.eval] at hh

/-! ## Part 4 (M3) — ripple-carry addition and two's-complement subtraction -/

/-! ### 4.1 Bit values and the Boolean ripple -/

/-- A Boolean as a `Nat` bit value. -/
def b2n (b : Bool) : Nat := b.toNat

/-- The numeric value of the first `n` bits of `f` (least significant first). -/
def bval (f : Nat → Bool) : Nat → Nat
  | 0 => 0
  | n + 1 => bval f n + b2n (f n) * 2 ^ n

/-- The carry into bit `i+1` of the ripple, with carry-in `c0`. -/
def carryb (xa ya : Nat → Bool) (c0 : Bool) : Nat → Bool
  | 0 => c0
  | i + 1 => majb (xa i) (ya i) (carryb xa ya c0 i)

/-- The sum bit `i` of the ripple. -/
def sumb (xa ya : Nat → Bool) (c0 : Bool) (i : Nat) : Bool :=
  Bool.xor (Bool.xor (xa i) (ya i)) (carryb xa ya c0 i)

theorem b2n_le_one (b : Bool) : b2n b ≤ 1 := by cases b <;> simp [b2n]

theorem bval_lt (f : Nat → Bool) : ∀ n, bval f n < 2 ^ n
  | 0 => by simp [bval]
  | n + 1 => by
      have hp : 2 ^ (n + 1) = 2 ^ n * 2 := by rw [Nat.pow_succ]
      have ih := bval_lt f n
      simp only [bval]
      cases h : f n <;> simp [b2n] at * <;> omega

theorem bval_ext (f g : Nat → Bool) (n : Nat) (h : ∀ i, i < n → f i = g i) :
    bval f n = bval g n := by
  induction n with
  | zero => simp [bval]
  | succ n ih =>
      simp only [bval]
      rw [ih (fun i hi => h i (by omega)), h n (by omega)]

theorem testBit_bval (f : Nat → Bool) : ∀ {n i : Nat}, i < n → (bval f n).testBit i = f i
  | 0, i, h => by omega
  | n + 1, i, h => by
      have hlt := bval_lt f n
      have hcomm : bval f n + b2n (f n) * 2 ^ n = 2 ^ n * b2n (f n) + bval f n := by
        rw [Nat.mul_comm (b2n (f n)) (2 ^ n)]; omega
      simp only [bval]
      rw [hcomm, Nat.testBit_two_pow_mul_add (b2n (f n)) hlt i]
      by_cases hi : i < n
      · simp only [hi, ite_true]
        exact testBit_bval f hi
      · have hin : i = n := by omega
        rw [hin]
        simp only [Nat.lt_irrefl, ite_false, Nat.sub_self]
        cases hf : f n <;> simp [b2n]

theorem bval_testBit (v n : Nat) : bval (fun i => v.testBit i) n = v % 2 ^ n := by
  apply Nat.eq_of_testBit_eq
  intro j
  by_cases hj : j < n
  · rw [testBit_bval (fun i => v.testBit i) hj, Nat.testBit_mod_two_pow]
    simp [hj]
  · have hlt : bval (fun i => v.testBit i) n < 2 ^ n := bval_lt _ n
    have hle : 2 ^ n ≤ 2 ^ j := Nat.pow_le_pow_right (by decide) (by omega)
    have hx : bval (fun i => v.testBit i) n < 2 ^ j := Nat.lt_of_lt_of_le hlt hle
    rw [Nat.testBit_lt_two_pow hx, Nat.testBit_mod_two_pow]
    simp [hj]

theorem bval_comp (f : Nat → Bool) : ∀ n, bval (fun i => !(f i)) n = 2 ^ n - 1 - bval f n
  | 0 => by simp [bval]
  | n + 1 => by
      have hp : 2 ^ (n + 1) = 2 ^ n * 2 := by rw [Nat.pow_succ]
      have hlt := bval_lt f n
      simp only [bval]
      rw [bval_comp f n]
      cases h : f n <;> simp [b2n, h] at * <;> omega

theorem ripple_step_aux (x y c : Bool) :
    b2n (Bool.xor (Bool.xor x y) c) + 2 * b2n (majb x y c) = b2n x + b2n y + b2n c := by
  cases x <;> cases y <;> cases c <;> rfl

theorem ripple_step (xa ya : Nat → Bool) (c0 : Bool) (n : Nat) :
    b2n (sumb xa ya c0 n) + 2 * b2n (carryb xa ya c0 (n + 1))
      = b2n (xa n) + b2n (ya n) + b2n (carryb xa ya c0 n) :=
  ripple_step_aux (xa n) (ya n) (carryb xa ya c0 n)

theorem ripple_val (xa ya : Nat → Bool) (c0 : Bool) :
    ∀ n, bval (sumb xa ya c0) n + b2n (carryb xa ya c0 n) * 2 ^ n
      = bval xa n + bval ya n + b2n c0 := by
  intro n
  induction n with
  | zero => cases c0 <;> simp [bval, carryb, b2n]
  | succ n ih =>
      have hp : 2 ^ (n + 1) = 2 ^ n * 2 := by rw [Nat.pow_succ]
      have hs := ripple_step xa ya c0 n
      simp only [bval]
      cases hx : xa n <;> cases hy : ya n <;> cases hc : carryb xa ya c0 n <;>
        simp [sumb, carryb, majb, b2n, Bool.xor, hx, hy, hc] at ih hs ⊢ <;> omega

/-! ### 4.2 Freshness: auxiliary variables versus inputs -/

/-- A variable is "old" relative to counter `k`: even (a word bit), or below the
    first auxiliary variable `av k = 2k+1`. -/
def PrimVar (k m : Nat) : Prop := m % 2 = 0 ∨ m ≤ 2 * k

/-- The same for a literal. -/
def Prim (k : Nat) (l : Lit) : Prop := PrimVar k l.var

theorem prim_fresh {k j : Nat} {l : Lit} (h : Prim k l) (hkj : k ≤ j) : l.var ≠ av j := by
  have h' : l.var % 2 = 0 ∨ l.var ≤ 2 * k := h
  unfold av
  omega

theorem prim_mono {k j : Nat} {l : Lit} (h : Prim k l) (hkj : k ≤ j) : Prim j l := by
  have h' : l.var % 2 = 0 ∨ l.var ≤ 2 * k := h
  show l.var % 2 = 0 ∨ l.var ≤ 2 * j
  omega

theorem prim_av {k j : Nat} (h : j < k) : Prim k (Lit.pos (av j)) := by
  show (av j) % 2 = 0 ∨ av j ≤ 2 * k
  unfold av
  omega

theorem prim_varBits (k n x i : Nat) : Prim k (varBits n x i) := by
  show (varBits n x i).var % 2 = 0 ∨ (varBits n x i).var ≤ 2 * k
  show encWord n x i % 2 = 0 ∨ encWord n x i ≤ 2 * k
  unfold encWord
  omega

theorem prim_not {k : Nat} {l : Lit} (h : Prim k l) : Prim k l.not := by
  show PrimVar k l.not.var
  rw [Lit.var_not]
  exact h

theorem eval_congr {β α : Assignment} (l : Lit) (h : β l.var = α l.var) :
    l.eval β = l.eval α := by
  cases l with
  | pos w => simpa [Lit.var, Lit.eval] using h
  | neg w => simpa [Lit.var, Lit.eval] using congrArg (!·) h

theorem eval_override3 (α : Assignment) (v1 v2 v3 : Nat) (b1 b2 b3 : Bool) (l : Lit)
    (h1 : l.var ≠ v1) (h2 : l.var ≠ v2) (h3 : l.var ≠ v3) :
    l.eval (override (override (override α v1 b1) v2 b2) v3 b3) = l.eval α := by
  rw [eval_override _ _ _ l h3, eval_override _ _ _ l h2, eval_override _ _ _ l h1]

theorem csat_congr (C : Clause) (β α : Assignment) (k : Nat)
    (hC : ∀ l ∈ C, PrimVar k l.var) (hag : ∀ m, PrimVar k m → β m = α m) :
    CSat C β ↔ CSat C α := by
  induction C with
  | nil => simp [CSat]
  | cons l C ih =>
      simp only [CSat]
      have hl : l.eval β = l.eval α := eval_congr l (hag l.var (hC l List.mem_cons_self))
      have hC' : ∀ l' ∈ C, PrimVar k l'.var :=
        fun l' hl' => hC l' (List.mem_cons_of_mem _ hl')
      rw [hl, ih hC']

theorem sat_congr (F : Cnf) (β α : Assignment) (k : Nat)
    (hF : ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var) (hag : ∀ m, PrimVar k m → β m = α m) :
    Sat F β ↔ Sat F α := by
  induction F with
  | nil => simp [Sat]
  | cons C F ih =>
      simp only [Sat]
      have h1 := csat_congr C β α k (hF C List.mem_cons_self) hag
      have h2 := ih (fun D hD l hl => hF D (List.mem_cons_of_mem _ hD) l hl)
      rw [h1, h2]

/-! ### 4.3 Clause literals of a gate are "old" relative to the counter -/

theorem clause_prim_and (a b : Lit) (v k : Nat)
    (ha : PrimVar k a.var) (hb : PrimVar k b.var) (hv : PrimVar k v) :
    ∀ C ∈ andC a b v, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  simp only [andC, List.mem_cons, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl <;>
    simp only [List.mem_cons, List.not_mem_nil, or_false] at hl <;>
    rcases hl with rfl | rfl | rfl <;> simp [ha, hb, hv]

theorem clause_prim_xor (a b : Lit) (v k : Nat)
    (ha : PrimVar k a.var) (hb : PrimVar k b.var) (hv : PrimVar k v) :
    ∀ C ∈ xorC a b v, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  simp only [xorC, List.mem_cons, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl | rfl <;>
    simp only [List.mem_cons, List.not_mem_nil, or_false] at hl <;>
    rcases hl with rfl | rfl | rfl <;> simp [ha, hb, hv]

theorem clause_prim_maj (a b c : Lit) (v k : Nat)
    (ha : PrimVar k a.var) (hb : PrimVar k b.var) (hc : PrimVar k c.var)
    (hv : PrimVar k v) :
    ∀ C ∈ majC a b c v, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  simp only [majC, List.mem_cons, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl | rfl | rfl | rfl <;>
    simp only [List.mem_cons, List.not_mem_nil, or_false] at hl <;>
    rcases hl with rfl | rfl | rfl <;> simp [ha, hb, hc, hv]

/-! ### 4.4 The ripple-carry encoder (CNF) -/

/-- The three gate clause sets of the current bit: `u = XOR(x0,y0)` at `av k`,
    `s = XOR(u,c)` at `av (k+1)`, `c' = MAJ(x0,y0,c)` at `av (k+2)`. -/
def bitGates (k : Nat) (xa ya : Nat → Lit) (c : Lit) : Cnf :=
  xorC (xa 0) (ya 0) (av k)
    ++ xorC (Lit.pos (av k)) c (av (k + 1))
    ++ majC (xa 0) (ya 0) c (av (k + 2))

/-- The ripple-carry encoder.  It processes the operands least-significant bit
    first, shifting the operand functions and advancing the counter by 3 per bit. -/
def addGates : Nat → Nat → (Nat → Lit) → (Nat → Lit) → Lit → Cnf
  | 0, _, _, _, _ => []
  | n + 1, k, xa, ya, c =>
      bitGates k xa ya c
        ++ addGates n (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
            (Lit.pos (av (k + 2)))

/-- The sum-bit literal for bit `i`, when the encoder started at counter `k`. -/
def addSum (k i : Nat) : Lit := Lit.pos (av (k + 3 * i + 1))

/-- The carry-out literal after `n` bits starting at counter `k`. -/
def addCarryOut : Nat → Nat → Lit → Lit
  | 0, _, c => c
  | n + 1, k, _ => Lit.pos (av (k + 3 * n + 2))

theorem addCarryOut_succ (n k : Nat) (c : Lit) :
    addCarryOut (n + 1) k c = addCarryOut n (k + 3) (Lit.pos (av (k + 2))) := by
  cases n with
  | zero => rfl
  | succ m =>
      show Lit.pos (av (k + 3 * (m + 1) + 2)) = Lit.pos (av ((k + 3) + 3 * m + 2))
      rw [show k + 3 * (m + 1) + 2 = (k + 3) + 3 * m + 2 by omega]

/-- Shifting the carry chain by one bit. -/
theorem carryb_shift (xv yv : Nat → Bool) (cv : Bool) :
    ∀ i, carryb (fun j => xv (j + 1)) (fun j => yv (j + 1)) (majb (xv 0) (yv 0) cv) i
      = carryb xv yv cv (i + 1)
  | 0 => rfl
  | i + 1 => by
      show majb (xv (i + 1)) (yv (i + 1))
            (carryb (fun j => xv (j + 1)) (fun j => yv (j + 1)) (majb (xv 0) (yv 0) cv) i)
          = majb (xv (i + 1)) (yv (i + 1)) (carryb xv yv cv (i + 1))
      rw [carryb_shift xv yv cv i]

/-- Shifting the sum chain by one bit. -/
theorem sumb_shift (xv yv : Nat → Bool) (cv : Bool) (i : Nat) :
    sumb (fun j => xv (j + 1)) (fun j => yv (j + 1)) (majb (xv 0) (yv 0) cv) i
      = sumb xv yv cv (i + 1) := by
  simp only [sumb, carryb_shift xv yv cv i]

theorem bitGates_sat (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment)
    (h : Sat (bitGates k xa ya c) α) :
    α (av k) = Bool.xor ((xa 0).eval α) ((ya 0).eval α)
      ∧ α (av (k + 1)) = Bool.xor (Bool.xor ((xa 0).eval α) ((ya 0).eval α)) (c.eval α)
      ∧ α (av (k + 2)) = majb ((xa 0).eval α) ((ya 0).eval α) (c.eval α) := by
  simp only [bitGates] at h
  have h12 := (sat_append (xorC (xa 0) (ya 0) (av k) ++ xorC (Lit.pos (av k)) c (av (k + 1)))
    (majC (xa 0) (ya 0) c (av (k + 2))) α).mp h
  have h1 := (sat_append (xorC (xa 0) (ya 0) (av k))
    (xorC (Lit.pos (av k)) c (av (k + 1))) α).mp h12.1
  have hg1 := (sat_xorC (xa 0) (ya 0) (av k) α).mp h1.1
  have hg2 := (sat_xorC (Lit.pos (av k)) c (av (k + 1)) α).mp h1.2
  have hg3 := (sat_majC (xa 0) (ya 0) c (av (k + 2)) α).mp h12.2
  refine ⟨hg1, ?_, hg3⟩
  simp only [Lit.eval_pos] at hg2 ⊢
  rw [hg2, hg1]

/-- **M3a soundness.**  Any satisfying CNF assignment computes, at each sum-bit
    literal, the Boolean ripple sum of the input bits, and at each carry literal
    the ripple carry. -/
theorem addGates_sat (n : Nat) : ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment),
    Sat (addGates n k xa ya c) α →
    (∀ i, i < n → (addSum k i).eval α
        = sumb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) i)
      ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i))).eval α
        = Bool.xor ((xa i).eval α) ((ya i).eval α))
      ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i + 2))).eval α
        = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) (i + 1))
      ∧ (addCarryOut n k c).eval α
        = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n := by
  induction n with
  | zero =>
      intro k xa ya c α h
      refine ⟨?_, ?_, ?_, ?_⟩
      · intro i hi; omega
      · intro i hi; omega
      · intro i hi; omega
      · simp [addCarryOut, carryb]
  | succ n ih =>
      intro k xa ya c α h
      simp only [addGates] at h
      have hsplit := (sat_append (bitGates k xa ya c)
        (addGates n (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
          (Lit.pos (av (k + 2)))) α).mp h
      have hb := bitGates_sat k xa ya c α hsplit.1
      have ih' := ih (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
        (Lit.pos (av (k + 2))) α hsplit.2
      have hco : (Lit.pos (av (k + 2))).eval α
          = majb ((xa 0).eval α) ((ya 0).eval α) (c.eval α) := by
        rw [Lit.eval_pos]; exact hb.2.2
      refine ⟨?_, ?_, ?_, ?_⟩
      · intro i hi
        cases i with
        | zero =>
            simp only [addSum, Nat.mul_zero, Nat.add_zero, sumb, carryb, Lit.eval_pos]
            exact hb.2.1
        | succ j =>
            have hj := ih'.1 j (by omega)
            have hidx : addSum k (j + 1) = addSum (k + 3) j := by
              show Lit.pos (av (k + 3 * (j + 1) + 1)) = Lit.pos (av ((k + 3) + 3 * j + 1))
              rw [show k + 3 * (j + 1) + 1 = (k + 3) + 3 * j + 1 by omega]
            rw [hidx]
            rw [← sumb_shift (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) j]
            rw [← hco]
            exact hj
      · intro i hi
        cases i with
        | zero =>
            simpa using hb.1
        | succ j =>
            have hj := ih'.2.1 j (by omega)
            simpa [show k + 3 * (j + 1) = (k + 3) + 3 * j by omega] using hj
      · intro i hi
        cases i with
        | zero =>
            simp only [Nat.mul_zero, Nat.add_zero, carryb, Lit.eval_pos]
            exact hb.2.2
        | succ j =>
            have hj := ih'.2.2.1 j (by omega)
            rw [show k + 3 * (j + 1) + 2 = (k + 3) + 3 * j + 2 by omega]
            rw [← carryb_shift (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) (j + 1)]
            rw [← hco]
            exact hj
      · rw [addCarryOut_succ]
        rw [← carryb_shift (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n]
        rw [← hco]
        exact ih'.2.2.2

/-! ### 4.5 Freshness facts and the completeness witness -/

theorem primVar_mono {k k' m : Nat} (h : PrimVar k m) (hkk : k ≤ k') : PrimVar k' m := by
  unfold PrimVar at *; omega

theorem primVar_ne_av {k j m : Nat} (h : PrimVar k m) (hkj : k ≤ j) : m ≠ av j := by
  unfold PrimVar at h; unfold av; omega

theorem primVar_av {j k : Nat} (h : j < k) : PrimVar k (av j) := by
  unfold PrimVar av; omega

/-- One bit-step of the witness: overwrite the three gate variables at counters
    `k`, `k+1`, `k+2` with the Boolean values of the ripple. -/
def addStep (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment) : Assignment :=
  override
    (override
      (override α (av k) (Bool.xor ((xa 0).eval α) ((ya 0).eval α)))
      (av (k + 1)) (Bool.xor (Bool.xor ((xa 0).eval α) ((ya 0).eval α)) (c.eval α)))
    (av (k + 2)) (majb ((xa 0).eval α) ((ya 0).eval α) (c.eval α))

theorem addStep_agree (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment) (m : Nat)
    (hm : PrimVar k m) : addStep k xa ya c α m = α m := by
  simp only [addStep]
  rw [override_ne _ _ _ (primVar_ne_av hm (by omega)),
      override_ne _ _ _ (primVar_ne_av hm (by omega)),
      override_ne _ _ _ (primVar_ne_av hm (by omega))]

theorem addStep_avk (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment) :
    addStep k xa ya c α (av k) = Bool.xor ((xa 0).eval α) ((ya 0).eval α) := by
  simp only [addStep]
  rw [override_ne _ _ _ (show av k ≠ av (k + 2) by unfold av; omega),
      override_ne _ _ _ (show av k ≠ av (k + 1) by unfold av; omega), override_same]

theorem addStep_avk1 (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment) :
    addStep k xa ya c α (av (k + 1))
      = Bool.xor (Bool.xor ((xa 0).eval α) ((ya 0).eval α)) (c.eval α) := by
  simp only [addStep]
  rw [override_ne _ _ _ (show av (k + 1) ≠ av (k + 2) by unfold av; omega), override_same]

theorem addStep_avk2 (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment) :
    addStep k xa ya c α (av (k + 2)) = majb ((xa 0).eval α) ((ya 0).eval α) (c.eval α) := by
  simp only [addStep]
  rw [override_same]

/-- All clause literals of the current bit's gates are "old" relative to the
    *next* counter `k+3`. -/
theorem bitGates_prim (k : Nat) (xa ya : Nat → Lit) (c : Lit)
    (hx : Prim k (xa 0)) (hy : Prim k (ya 0)) (hc : Prim k c) :
    ∀ C ∈ bitGates k xa ya c, ∀ l ∈ C, PrimVar (k + 3) l.var := by
  intro C hC l hl
  simp only [bitGates, List.mem_append] at hC
  rcases hC with (hC | hC) | hC
  · exact clause_prim_xor (xa 0) (ya 0) (av k) (k + 3)
      (prim_mono hx (by omega)) (prim_mono hy (by omega)) (primVar_av (by omega)) C hC l hl
  · exact clause_prim_xor (Lit.pos (av k)) c (av (k + 1)) (k + 3)
      (primVar_av (by omega)) (prim_mono hc (by omega)) (primVar_av (by omega)) C hC l hl
  · exact clause_prim_maj (xa 0) (ya 0) c (av (k + 2)) (k + 3)
      (prim_mono hx (by omega)) (prim_mono hy (by omega)) (prim_mono hc (by omega))
      (primVar_av (by omega)) C hC l hl

/-- The current bit's gates are satisfied by the step assignment. -/
theorem bitGates_addStep (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment)
    (hx : Prim k (xa 0)) (hy : Prim k (ya 0)) (hc : Prim k c) :
    Sat (bitGates k xa ya c) (addStep k xa ya c α) := by
  have ex : (xa 0).eval (addStep k xa ya c α) = (xa 0).eval α :=
    eval_congr (xa 0) (addStep_agree k xa ya c α (xa 0).var hx)
  have ey : (ya 0).eval (addStep k xa ya c α) = (ya 0).eval α :=
    eval_congr (ya 0) (addStep_agree k xa ya c α (ya 0).var hy)
  have ec : c.eval (addStep k xa ya c α) = c.eval α :=
    eval_congr c (addStep_agree k xa ya c α c.var hc)
  have hg1 : Sat (xorC (xa 0) (ya 0) (av k)) (addStep k xa ya c α) := by
    rw [sat_xorC, addStep_avk, ex, ey]
  have hg2 : Sat (xorC (Lit.pos (av k)) c (av (k + 1))) (addStep k xa ya c α) := by
    rw [sat_xorC, addStep_avk1, Lit.eval_pos, addStep_avk, ec]
  have hg3 : Sat (majC (xa 0) (ya 0) c (av (k + 2))) (addStep k xa ya c α) := by
    rw [sat_majC, addStep_avk2, ex, ey, ec]
  simp only [bitGates]
  rw [sat_append, sat_append]
  exact ⟨⟨hg1, hg2⟩, hg3⟩

/-- The assignment produced by running the ripple top-down. -/
def addGo : Nat → Nat → (Nat → Lit) → (Nat → Lit) → Lit → Assignment → Assignment
  | 0, _, _, _, _, α => α
  | n + 1, k, xa, ya, c, α =>
      addGo n (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1)) (Lit.pos (av (k + 2)))
        (addStep k xa ya c α)

/-- The witness agrees with the base assignment on every "old" variable. -/
theorem addGo_agree (n : Nat) :
    ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment) (m : Nat),
      PrimVar k m → addGo n k xa ya c α m = α m := by
  induction n with
  | zero => intro k xa ya c α m hm; rfl
  | succ n ih =>
      intro k xa ya c α m hm
      simp only [addGo]
      rw [ih (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1)) (Lit.pos (av (k + 2)))
        (addStep k xa ya c α) m (primVar_mono hm (by omega))]
      exact addStep_agree k xa ya c α m hm

/-! ### 4.6 M3a completeness -/

/-- **M3a completeness.**  For every base assignment, extending by the ripple's
    gate values satisfies the CNF and makes each sum/carry literal equal the
    Boolean ripple of the base assignment. -/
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
          = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n := by
  induction n with
  | zero =>
      intro k xa ya c α hx hy hc
      refine ⟨?_, ?_, ?_, ?_, ?_⟩
      · simp [addGates, Sat]
      · intro i hi; omega
      · intro i hi; omega
      · intro i hi; omega
      · simp [addGo, addCarryOut, carryb]
  | succ n ih =>
      intro k xa ya c α hx hy hc
      simp only [addGates, addGo]
      -- hypotheses for the tail
      have hx' : ∀ j, Prim (k + 3) ((fun j => xa (j + 1)) j) := fun j => prim_mono (hx (j+1)) (by omega)
      have hy' : ∀ j, Prim (k + 3) ((fun j => ya (j + 1)) j) := fun j => prim_mono (hy (j+1)) (by omega)
      have hc' : Prim (k + 3) (Lit.pos (av (k + 2))) := prim_av (by omega)
      have ih' := ih (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
        (Lit.pos (av (k + 2))) (addStep k xa ya c α) hx' hy' hc'
      -- the three gate values under the step assignment
      have hu : addStep k xa ya c α (av k) = Bool.xor ((xa 0).eval α) ((ya 0).eval α) :=
        addStep_avk k xa ya c α
      have hs : addStep k xa ya c α (av (k + 1))
          = Bool.xor (Bool.xor ((xa 0).eval α) ((ya 0).eval α)) (c.eval α) :=
        addStep_avk1 k xa ya c α
      have hco : addStep k xa ya c α (av (k + 2))
          = majb ((xa 0).eval α) ((ya 0).eval α) (c.eval α) :=
        addStep_avk2 k xa ya c α
      -- value of the witness at the three gate variables (stable under the tail)
      have bv (j : Nat) (hj : j < k + 3) :
          addGo n (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
            (Lit.pos (av (k + 2))) (addStep k xa ya c α) (av j)
          = addStep k xa ya c α (av j) :=
        addGo_agree n (k + 3) _ _ _ _ (av j) (primVar_av hj)
      -- each input literal value is unchanged by the step
      have ex (j : Nat) : ((fun j => xa (j + 1)) j).eval (addStep k xa ya c α)
          = ((fun j => xa (j + 1)) j).eval α :=
        eval_congr _ (addStep_agree k xa ya c α _ (prim_mono (hx (j+1)) (by omega)))
      have ey (j : Nat) : ((fun j => ya (j + 1)) j).eval (addStep k xa ya c α)
          = ((fun j => ya (j + 1)) j).eval α :=
        eval_congr _ (addStep_agree k xa ya c α _ (prim_mono (hy (j+1)) (by omega)))
      have exf : (fun j => (xa (j + 1)).eval α)
          = (fun j => (xa (j + 1)).eval (addStep k xa ya c α)) := by
        funext j; exact (ex j).symm
      have eyf : (fun j => (ya (j + 1)).eval α)
          = (fun j => (ya (j + 1)).eval (addStep k xa ya c α)) := by
        funext j; exact (ey j).symm
      have hco' : (Lit.pos (av (k + 2))).eval (addStep k xa ya c α)
          = majb ((xa 0).eval α) ((ya 0).eval α) (c.eval α) := by
        rw [Lit.eval_pos, hco]
      refine ⟨?_, ?_, ?_, ?_, ?_⟩
      · -- Sat
        rw [sat_append]
        refine ⟨?_, ih'.1⟩
        exact (sat_congr (bitGates k xa ya c) (addGo n (k + 3) _ _ _ (addStep k xa ya c α))
          (addStep k xa ya c α) (k + 3) (bitGates_prim k xa ya c (hx 0) (hy 0) hc)
          (fun m hm => addGo_agree n (k + 3) _ _ _ _ m hm)).mpr
          (bitGates_addStep k xa ya c α (hx 0) (hy 0) hc)
      · -- sum bits
        intro i hi
        cases i with
        | zero =>
            simp only [addSum, Nat.mul_zero, Nat.add_zero, sumb, carryb, Lit.eval_pos]
            rw [bv (k + 1) (by omega), hs]
        | succ j =>
            have hj := ih'.2.1 j (by omega)
            have hidx : addSum k (j + 1) = addSum (k + 3) j := by
              show Lit.pos (av (k + 3 * (j + 1) + 1)) = Lit.pos (av ((k + 3) + 3 * j + 1))
              rw [show k + 3 * (j + 1) + 1 = (k + 3) + 3 * j + 1 by omega]
            rw [hidx]
            rw [← sumb_shift (fun j => (xa j).eval α) (fun j => (ya j).eval α)
              (c.eval α) j]
            rw [exf, eyf, ← hco']
            exact hj
      · -- u bits
        intro i hi
        cases i with
        | zero =>
            simp only [Nat.mul_zero, Nat.add_zero, Lit.eval_pos]
            rw [bv k (by omega), hu]
        | succ j =>
            have hj := ih'.2.2.1 j (by omega)
            have hidx : k + 3 * (j + 1) = (k + 3) + 3 * j := by omega
            rw [hidx]
            rw [← ex j, ← ey j]
            exact hj
      · -- carry bits
        intro i hi
        cases i with
        | zero =>
            simp only [Nat.mul_zero, Nat.add_zero, carryb, Lit.eval_pos]
            rw [bv (k + 2) (by omega), hco]
        | succ j =>
            have hj := ih'.2.2.2.1 j (by omega)
            rw [show k + 3 * (j + 1) + 2 = (k + 3) + 3 * j + 2 by omega]
            rw [← carryb_shift (fun j => (xa j).eval α) (fun j => (ya j).eval α)
              (c.eval α) (j + 1)]
            rw [exf, eyf, ← hco']
            exact hj
      · -- carry out
        rw [addCarryOut_succ]
        rw [← carryb_shift (fun j => (xa j).eval α) (fun j => (ya j).eval α)
          (c.eval α) n]
        rw [exf, eyf, ← hco']
        exact ih'.2.2.2.2

/-! ### 4.7 Numeric value of the sum bits -/

theorem bval_testBit_mod (v n : Nat) :
    bval (fun i => (v % 2 ^ n).testBit i) n = v % 2 ^ n := by
  rw [bval_ext (fun i => (v % 2 ^ n).testBit i) (fun i => v.testBit i) n ?_]
  · exact bval_testBit v n
  · intro i hi
    show (v % 2 ^ n).testBit i = v.testBit i
    rw [Nat.testBit_mod_two_pow]
    simp [hi]

theorem bval_sumb (n : Nat) (xv yv : Nat → Bool) (c0 : Bool) :
    bval (sumb xv yv c0) n = (bval xv n + bval yv n + b2n c0) % 2 ^ n := by
  have h := ripple_val xv yv c0 n
  have hlt := bval_lt (sumb xv yv c0) n
  rw [← h]
  rw [Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt hlt]

/-- The bits of the Boolean ripple with carry-in `false` are the bits of `x+y`. -/
theorem sumb_testBit (n x y i : Nat) (hi : i < n) :
    sumb (fun j => (x % 2 ^ n).testBit j) (fun j => (y % 2 ^ n).testBit j) false i
      = ((x + y) % 2 ^ n).testBit i := by
  rw [← testBit_bval (sumb (fun j => (x % 2 ^ n).testBit j)
    (fun j => (y % 2 ^ n).testBit j) false) hi]
  have hx : bval (fun j => (x % 2 ^ n).testBit j) n = x % 2 ^ n := bval_testBit_mod x n
  have hy : bval (fun j => (y % 2 ^ n).testBit j) n = y % 2 ^ n := bval_testBit_mod y n
  rw [bval_sumb, hx, hy, show b2n (false : Bool) = 0 from rfl, Nat.add_zero]
  rw [show (x + y) % 2 ^ n = (x % 2 ^ n + y % 2 ^ n) % 2 ^ n from Nat.add_mod x y (2 ^ n)]

/-- The bits of the Boolean ripple, with the second operand complemented and
    carry-in `true`, are the bits of `x + 2^n - y` (two's complement). -/
theorem sumbSub_testBit (n x y i : Nat) (hi : i < n) :
    sumb (fun j => (x % 2 ^ n).testBit j) (fun j => !((y % 2 ^ n).testBit j)) true i
      = (((x % 2 ^ n) + 2 ^ n - (y % 2 ^ n)) % 2 ^ n).testBit i := by
  rw [← testBit_bval (sumb (fun j => (x % 2 ^ n).testBit j)
    (fun j => !((y % 2 ^ n).testBit j)) true) hi]
  have hx : bval (fun j => (x % 2 ^ n).testBit j) n = x % 2 ^ n := bval_testBit_mod x n
  have hy : bval (fun j => !((y % 2 ^ n).testBit j)) n = 2 ^ n - 1 - (y % 2 ^ n) := by
    rw [bval_comp, bval_testBit_mod]
  rw [bval_sumb, hx, hy, show b2n (true : Bool) = 1 from rfl]
  have hY : y % 2 ^ n < 2 ^ n := Nat.mod_lt _ (Nat.two_pow_pos n)
  have hAB : x % 2 ^ n + (2 ^ n - 1 - y % 2 ^ n) + 1
      = (x % 2 ^ n) + 2 ^ n - (y % 2 ^ n) := by omega
  rw [hAB]

/-! ### 4.8 M3a at the word level: `add` -/

/-- The addition CNF for two word variables, with the carry-in pinned false at
    `av k` (unit clause `[av k]`, so the literal `¬av k` is false). -/
def blastAdd (n k x y : Nat) : Cnf :=
  [[Lit.pos (av k)]] ++ addGates n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k))

/-- The sum-bit literal of `blastAdd`. -/
def blastSum (k i : Nat) : Lit := addSum (k + 1) i

theorem blastAdd_sound (n k x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastAdd n k x y) τ) :
    ∀ i, i < n → (blastSum k i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i := by
  unfold blastAdd at h
  have hsplit := (sat_append [[Lit.pos (av k)]]
    (addGates n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k))) τ).mp h
  have hpin : τ (av k) = true := by
    have hh := hsplit.1
    simpa [Sat, CSat] using hh
  have hcv : (Lit.neg (av k)).eval τ = false := by
    rw [Lit.eval_neg, hpin]; rfl
  have hsum := (addGates_sat n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k)) τ hsplit.2).1
  have hx : (fun j => (varBits n x j).eval τ) = (fun j => (σ x % 2 ^ n).testBit j) := by
    funext j; rw [varBits, Lit.eval_pos]; exact hagree n x j
  have hy : (fun j => (varBits n y j).eval τ) = (fun j => (σ y % 2 ^ n).testBit j) := by
    funext j; rw [varBits, Lit.eval_pos]; exact hagree n y j
  intro i hi
  have hs := hsum i hi
  rw [hx, hy, hcv] at hs
  show (addSum (k + 1) i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i
  rw [hs]
  exact sumb_testBit n (σ x) (σ y) i hi

theorem blastAdd_complete (n k x y : Nat) (σ : Nat → Nat) :
    ∃ τ, Sat (blastAdd n k x y) τ ∧ Agrees τ σ
      ∧ ∀ i, i < n → (blastSum k i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i := by
  refine ⟨addGo n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k)) (wordAssign σ),
    ?_, ?_, ?_⟩
  · unfold blastAdd
    rw [sat_append]
    refine ⟨?_, ?_⟩
    · show CSat [Lit.pos (av k)] _ ∧ Sat [] _
      refine ⟨Or.inl ?_, trivial⟩
      rw [Lit.eval_pos,
        addGo_agree n (k + 1) _ _ _ _ (av k) (primVar_av (by omega)), wordAssign_av]
    · exact (addGo_facts n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k))
        (wordAssign σ) (fun j => prim_varBits _ _ _ _) (fun j => prim_varBits _ _ _ _)
        (by show PrimVar (k + 1) (av k); exact primVar_av (by omega))).1
  · intro n' x' i'
    rw [addGo_agree n (k + 1) _ _ _ _ (encWord n' x' i')
      (by show PrimVar (k + 1) (encWord n' x' i'); unfold PrimVar encWord; omega)]
    exact wordAssign_agree σ n' x' i'
  · intro i hi
    have hfacts := addGo_facts n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k))
      (wordAssign σ) (fun j => prim_varBits _ _ _ _) (fun j => prim_varBits _ _ _ _)
      (by show PrimVar (k + 1) (av k); exact primVar_av (by omega))
    have hs := hfacts.2.1 i hi
    have hx : (fun j => (varBits n x j).eval (wordAssign σ))
        = (fun j => (σ x % 2 ^ n).testBit j) := by
      funext j; rw [varBits, Lit.eval_pos]; exact wordAssign_agree σ n x j
    have hy : (fun j => (varBits n y j).eval (wordAssign σ))
        = (fun j => (σ y % 2 ^ n).testBit j) := by
      funext j; rw [varBits, Lit.eval_pos]; exact wordAssign_agree σ n y j
    have hcv : (Lit.neg (av k)).eval (wordAssign σ) = false := by
      rw [Lit.eval_neg, wordAssign_av]; rfl
    rw [hx, hy, hcv] at hs
    show (addSum (k + 1) i).eval _ = ((σ x + σ y) % 2 ^ n).testBit i
    rw [hs]
    exact sumb_testBit n (σ x) (σ y) i hi

/-! ### 4.9 M3b: subtraction as `a + ¬b + 1` -/

/-- The subtraction CNF for two word variables: `a + ¬b + 1`, with the carry-in
    pinned true at `av k` (unit clause `[¬av k]`, so `¬av k` is true). -/
def blastSub (n k x y : Nat) : Cnf :=
  [[Lit.neg (av k)]]
    ++ addGates n (k + 1) (varBits n x) (fun j => (varBits n y j).not) (Lit.neg (av k))

theorem blastSub_sound (n k x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastSub n k x y) τ) :
    ∀ i, i < n → (blastSum k i).eval τ
      = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i := by
  unfold blastSub at h
  have hsplit := (sat_append [[Lit.neg (av k)]]
    (addGates n (k + 1) (varBits n x) (fun j => (varBits n y j).not) (Lit.neg (av k))) τ).mp h
  have hpin : τ (av k) = false := by
    have hh := hsplit.1
    have hh2 : (Lit.neg (av k)).eval τ = true := by simpa [Sat, CSat] using hh
    rw [Lit.eval_neg] at hh2
    simpa using hh2
  have hcv : (Lit.neg (av k)).eval τ = true := by
    rw [Lit.eval_neg, hpin]; rfl
  have hsum := (addGates_sat n (k + 1) (varBits n x) (fun j => (varBits n y j).not)
    (Lit.neg (av k)) τ hsplit.2).1
  have hx : (fun j => (varBits n x j).eval τ) = (fun j => (σ x % 2 ^ n).testBit j) := by
    funext j; rw [varBits, Lit.eval_pos]; exact hagree n x j
  have hy : (fun j => ((varBits n y j).not).eval τ)
      = (fun j => !((σ y % 2 ^ n).testBit j)) := by
    funext j
    rw [Lit.eval_not, varBits, Lit.eval_pos]
    exact congrArg (!·) (hagree n y j)
  intro i hi
  have hs := hsum i hi
  rw [hx, hy, hcv] at hs
  show (addSum (k + 1) i).eval τ
    = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i
  rw [hs]
  exact sumbSub_testBit n (σ x) (σ y) i hi

theorem blastSub_complete (n k x y : Nat) (σ : Nat → Nat) :
    ∃ τ, Sat (blastSub n k x y) τ ∧ Agrees τ σ
      ∧ ∀ i, i < n → (blastSum k i).eval τ
        = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i := by
  refine ⟨addGo n (k + 1) (varBits n x) (fun j => (varBits n y j).not) (Lit.neg (av k))
    (override (wordAssign σ) (av k) false), ?_, ?_, ?_⟩
  · unfold blastSub
    rw [sat_append]
    refine ⟨?_, ?_⟩
    · show CSat [Lit.neg (av k)] _ ∧ Sat [] _
      refine ⟨Or.inl ?_, trivial⟩
      rw [Lit.eval_neg,
        addGo_agree n (k + 1) _ _ _ _ (av k) (primVar_av (by omega)), override_same]
      rfl
    · exact (addGo_facts n (k + 1) (varBits n x) (fun j => (varBits n y j).not) (Lit.neg (av k))
        (override (wordAssign σ) (av k) false) (fun j => prim_varBits _ _ _ _)
        (fun j => prim_not (by show PrimVar (k + 1) (varBits n y j).var; exact prim_varBits _ _ _ _))
        (by show PrimVar (k + 1) (av k); exact primVar_av (by omega))).1
  · intro n' x' i'
    rw [addGo_agree n (k + 1) _ _ _ _ (encWord n' x' i')
      (by show PrimVar (k + 1) (encWord n' x' i'); unfold PrimVar encWord; omega)]
    rw [override_ne _ _ _ (show encWord n' x' i' ≠ av k by unfold encWord av; omega)]
    exact wordAssign_agree σ n' x' i'
  · intro i hi
    have hfacts := addGo_facts n (k + 1) (varBits n x) (fun j => (varBits n y j).not) (Lit.neg (av k))
      (override (wordAssign σ) (av k) false) (fun j => prim_varBits _ _ _ _)
      (fun j => prim_not (by show PrimVar (k + 1) (varBits n y j).var; exact prim_varBits _ _ _ _))
      (by show PrimVar (k + 1) (av k); exact primVar_av (by omega))
    have hs := hfacts.2.1 i hi
    have hx : (fun j => (varBits n x j).eval (override (wordAssign σ) (av k) false))
        = (fun j => (σ x % 2 ^ n).testBit j) := by
      funext j
      rw [varBits, Lit.eval_pos,
        override_ne _ _ _ (show encWord n x j ≠ av k by unfold encWord av; omega)]
      exact wordAssign_agree σ n x j
    have hy : (fun j => ((varBits n y j).not).eval (override (wordAssign σ) (av k) false))
        = (fun j => !((σ y % 2 ^ n).testBit j)) := by
      funext j
      rw [Lit.eval_not, varBits, Lit.eval_pos,
        override_ne _ _ _ (show encWord n y j ≠ av k by unfold encWord av; omega)]
      exact congrArg (!·) (wordAssign_agree σ n y j)
    have hcv : (Lit.neg (av k)).eval (override (wordAssign σ) (av k) false) = true := by
      rw [Lit.eval_neg, override_same]; rfl
    rw [hx, hy, hcv] at hs
    show (addSum (k + 1) i).eval _
      = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i
    rw [hs]
    exact sumbSub_testBit n (σ x) (σ y) i hi

/-! ### Non-vacuity checks for M3 (compile-time `example`s) -/

example : ∃ τ : Assignment, Sat (blastAdd 2 0 0 0) τ := by
  obtain ⟨τ, h, _⟩ := blastAdd_complete 2 0 0 0 (fun _ => 0)
  exact ⟨τ, h⟩

example : ∃ τ : Assignment, Sat (blastSub 2 0 0 0) τ := by
  obtain ⟨τ, h, _⟩ := blastSub_complete 2 0 0 0 (fun _ => 0)
  exact ⟨τ, h⟩

/-- With both operands `0`, the low sum bit of `blastAdd` is forced to `false`. -/
example : ∃ τ : Assignment, Sat (blastAdd 2 0 0 0) τ ∧ (blastSum 0 0).eval τ = false := by
  obtain ⟨τ, h1, h2, h3⟩ := blastAdd_complete 2 0 0 0 (fun _ => 0)
  refine ⟨τ, h1, ?_⟩
  rw [h3 0 (by omega)]
  rfl

/-! ## Part 5 (M4) — term-level composition -/

/-! ### 5.1 Generic equality over arbitrary bit families

  `eqGates n 0 k a b` already accepts arbitrary operand bit families `a b : Nat
  → Lit`.  This section builds the equality apparatus on top of it and proves
  soundness and completeness relative to the freshness predicate `Prim k`, so
  that it composes inside the term encoder (where operands may be gate outputs
  of earlier sub-encoders). -/

def eqCnf (n k : Nat) (a b : Nat → Lit) : Cnf :=
  eqGates n 0 k a b
    ++ [[Lit.pos (av (k + n))]]
    ++ andFold (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1)

def eqOut (n k : Nat) : Lit :=
  andFoldLit (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1)

def eqAll (n k : Nat) (a b : Nat → Lit) : Cnf := eqCnf n k a b ++ [[eqOut n k]]

/-- Completeness of the XNOR layer, with the "all auxiliary variables true"
    hypothesis restricted to counters `≥ k`. -/
theorem eqGates_complete_from (n off k : Nat) (a b : Nat → Lit) (α : Assignment)
    (hav : ∀ j, k ≤ j → α (av j) = true)
    (hbits : ∀ j, j < n → (a (off + j)).eval α = (b (off + j)).eval α) :
    Sat (eqGates n off k a b) α := by
  induction n generalizing off k with
  | zero => simp [eqGates, Sat]
  | succ m ih =>
      simp only [eqGates]
      rw [sat_append]
      refine ⟨?_, ?_⟩
      · rw [sat_xnorC, hav k (by omega)]
        have hb0 : (b (off + 0)).eval α = (a (off + 0)).eval α :=
          (hbits 0 (by omega)).symm
        simp only [Nat.add_zero] at hb0
        rw [hb0]
        cases (a off).eval α <;> simp [Bool.xor]
      · apply ih (off + 1) (k + 1) (fun j hj => hav j (by omega))
        intro j hj
        have hh := hbits (j + 1) (by omega)
        have he : off + (j + 1) = (off + 1) + j := by omega
        rw [he] at hh
        exact hh

theorem eqLits_true_from (n k : Nat) (α : Assignment) (hav : ∀ j, k ≤ j → α (av j) = true) :
    ∀ l, l ∈ eqLits n k → l.eval α = true := by
  induction n generalizing k with
  | zero => intro l hl; simp [eqLits] at hl
  | succ m ih =>
      intro l hl
      simp only [eqLits, List.mem_cons] at hl
      rcases hl with rfl | hl
      · simpa using hav k (by omega)
      · exact ih (k + 1) (fun j hj => hav j (by omega)) l hl

theorem andFold_true_from (acc : Lit) (ls : List Lit) (k : Nat) (α : Assignment)
    (hav : ∀ j, k ≤ j → α (av j) = true) (ha : acc.eval α = true)
    (hl : ∀ l, l ∈ ls → l.eval α = true) :
    Sat (andFold acc ls k) α ∧ (andFoldLit acc ls k).eval α = true := by
  induction ls generalizing acc k with
  | nil =>
      refine ⟨trivial, ?_⟩
      simpa [andFoldLit] using ha
  | cons l ls ih =>
      simp only [andFold, andFoldLit]
      have hgate : Sat (andC acc l (av k)) α := by
        rw [sat_andC, hav k (by omega), ha, hl l (List.mem_cons_self)]
        rfl
      obtain ⟨hs, he⟩ := ih (Lit.pos (av k)) (k + 1) (fun j hj => hav j (by omega))
        (by simpa using hav k (by omega))
        (fun l' hl' => hl l' (List.mem_cons_of_mem _ hl'))
      exact ⟨(sat_append _ _ _).mpr ⟨hgate, hs⟩, he⟩

/-- The witness that keeps `Prim k` variables and raises everything else. -/
noncomputable def Raise (k : Nat) (α : Assignment) : Assignment := by
  classical
  exact fun m => if PrimVar k m then α m else true

theorem Raise_agree (k : Nat) (α : Assignment) (m : Nat) (h : PrimVar k m) :
    Raise k α m = α m := by
  unfold Raise
  split
  · rfl
  · rename_i hn; exact absurd h hn

theorem Raise_av (k : Nat) (α : Assignment) (j : Nat) (hj : k ≤ j) :
    Raise k α (av j) = true := by
  unfold Raise
  split
  · rename_i h
    exfalso
    unfold PrimVar at h
    unfold av at h
    omega
  · rfl

/-- **M4 (equality).**  Any satisfying assignment makes the XNOR vector agree
    bitwise. -/
theorem eq_sound (n k : Nat) (a b : Nat → Lit) (α : Assignment)
    (h : Sat (eqAll n k a b) α) :
    ∀ j, j < n → (a j).eval α = (b j).eval α := by
  unfold eqAll eqCnf at h
  have hD := (sat_append ((eqGates n 0 k a b ++ [[Lit.pos (av (k + n))]])
    ++ andFold (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1)) [[eqOut n k]] α).mp h
  have hC := (sat_append (eqGates n 0 k a b ++ [[Lit.pos (av (k + n))]])
    (andFold (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1)) α).mp hD.1
  have hB := (sat_append (eqGates n 0 k a b) [[Lit.pos (av (k + n))]] α).mp hC.1
  have hout : (eqOut n k).eval α = true := by
    have hh := hD.2
    simpa [Sat, CSat] using hh
  have hseedval : (Lit.pos (av (k + n))).eval α = true := by
    have hh := hB.2
    simpa [Sat, CSat] using hh
  have hchainval := andFold_sat (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1) α hC.2
  have hall : (eqLits n k).all (Lit.eval α) = true := by
    rw [eqOut, hchainval, hseedval] at hout
    simpa using hout
  have hxnorval : ∀ j, j < n → α (av (k + j)) = true := by
    intro j hj
    have htrue := (List.all_eq_true).mp hall _ (mem_eqLits n k j hj)
    simpa using htrue
  intro j hj
  have hx := eqGates_sat n 0 k a b α hB.1 j hj
  simp only [Nat.zero_add] at hx
  rw [hxnorval j hj] at hx
  have hxor : Bool.xor ((a j).eval α) ((b j).eval α) = false := by
    cases hh : Bool.xor ((a j).eval α) ((b j).eval α)
    · rfl
    · simp [hh] at hx
  exact xor_false_eq hxor

/-- **M4 (equality), completeness.**  When the bit pairs agree and the operands
    avoid the fresh range, `Raise k α` satisfies the CNF and makes the output
    literal true. -/
theorem eq_complete (n k : Nat) (a b : Nat → Lit) (α : Assignment)
    (ha : ∀ j, Prim k (a j)) (hb : ∀ j, Prim k (b j))
    (hbits : ∀ j, j < n → (a j).eval α = (b j).eval α) :
    (∀ m, PrimVar k m → Raise k α m = α m)
      ∧ Sat (eqAll n k a b) (Raise k α) ∧ (eqOut n k).eval (Raise k α) = true := by
  have hav : ∀ j, k ≤ j → Raise k α (av j) = true := fun j hj => Raise_av k α j hj
  have hbitsτ : ∀ j, j < n → (a (0 + j)).eval (Raise k α) = (b (0 + j)).eval (Raise k α) := by
    intro j hj
    simp only [Nat.zero_add]
    have ea : (a j).eval (Raise k α) = (a j).eval α :=
      eval_congr (a j) (Raise_agree k α (a j).var (ha j))
    have eb : (b j).eval (Raise k α) = (b j).eval α :=
      eval_congr (b j) (Raise_agree k α (b j).var (hb j))
    rw [ea, eb, hbits j hj]
  have hg := eqGates_complete_from n 0 k a b (Raise k α) hav hbitsτ
  have hseed : Sat [[Lit.pos (av (k + n))]] (Raise k α) := by
    show CSat [Lit.pos (av (k + n))] (Raise k α) ∧ Sat [] (Raise k α)
    exact ⟨Or.inl (by simpa using hav (k + n) (by omega)), trivial⟩
  have hchain := andFold_true_from (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1) (Raise k α)
    (fun j hj => hav j (by omega)) (by simpa using hav (k + n) (by omega))
    (eqLits_true_from n k (Raise k α) hav)
  refine ⟨fun m hm => Raise_agree k α m hm, ?_, ?_⟩
  · unfold eqAll eqCnf
    rw [sat_append, sat_append, sat_append]
    refine ⟨⟨⟨hg, hseed⟩, hchain.1⟩, ?_⟩
    show CSat [eqOut n k] (Raise k α) ∧ Sat [] (Raise k α)
    exact ⟨Or.inl hchain.2, trivial⟩
  · show Lit.eval (Raise k α)
      (andFoldLit (Lit.pos (av (k + n))) (eqLits n k) (k + n + 1)) = true
    exact hchain.2

/-! ### 5.2 Arithmetic glue for arbitrary bit families -/

theorem sumb_bit (n : Nat) (f g : Nat → Bool) (i : Nat) (hi : i < n) :
    sumb f g false i = ((bval f n + bval g n) % 2 ^ n).testBit i := by
  rw [← testBit_bval (sumb f g false) hi, bval_sumb, show b2n (false : Bool) = 0 from rfl,
    Nat.add_zero]

theorem sumb_sub_bit (n : Nat) (f g : Nat → Bool) (i : Nat) (hi : i < n) :
    sumb f (fun j => !(g j)) true i = ((bval f n + 2 ^ n - bval g n) % 2 ^ n).testBit i := by
  rw [← testBit_bval (sumb f (fun j => !(g j)) true) hi, bval_sumb]
  have hg : bval (fun j => !(g j)) n = 2 ^ n - 1 - bval g n := bval_comp g n
  have hlt := bval_lt g n
  rw [hg, show b2n (true : Bool) = 1 from rfl]
  rw [show bval f n + (2 ^ n - 1 - bval g n) + 1 = bval f n + 2 ^ n - bval g n by omega]

theorem bval_testBits (n v : Nat) (f : Nat → Bool) (h : ∀ j, j < n → f j = v.testBit j) :
    bval f n = v % 2 ^ n := by
  rw [bval_ext f (fun j => v.testBit j) n (fun j hj => h j hj)]
  exact bval_testBit v n

/-- Saturate a bit family with the dummy literal `pos 0` beyond `n` (which is
    even, hence `Prim` for every counter).  The dummy entries are never read by
    the encoder; saturation only lets the `∀ j, Prim k …` hypotheses of the
    ripple lemmas be discharged. -/
def fin (n : Nat) (f : Nat → Lit) : Nat → Lit := fun j => if j < n then f j else Lit.pos 0

theorem fin_apply_lt {n j : Nat} {f : Nat → Lit} (h : j < n) : fin n f j = f j := by
  simp [fin, h]

theorem fin_prim (n k : Nat) (f : Nat → Lit) (h : ∀ j, j < n → PrimVar k (f j).var) :
    ∀ j, PrimVar k (fin n f j).var := by
  intro j
  by_cases hj : j < n
  · rw [fin_apply_lt hj]; exact h j hj
  · simp [fin, hj, PrimVar]

/-- Every clause literal of `addGates n k …` is `PrimVar (k + 3n)`, given fresh
    inputs at counter `k`. -/
theorem addGates_prim (n : Nat) : ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit),
    (∀ j, Prim k (xa j)) → (∀ j, Prim k (ya j)) → Prim k c →
    ∀ C ∈ addGates n k xa ya c, ∀ l ∈ C, PrimVar (k + 3 * n) l.var := by
  induction n with
  | zero =>
      intro k xa ya c hx hy hc C hC
      simp [addGates] at hC
  | succ n ih =>
      intro k xa ya c hx hy hc C hC l hl
      simp only [addGates, List.mem_append] at hC
      rcases hC with hC | hC
      · exact primVar_mono (bitGates_prim k xa ya c (hx 0) (hy 0) hc C hC l hl) (by omega)
      · have h1 := ih (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
          (Lit.pos (av (k + 2)))
          (fun j => prim_mono (hx (j + 1)) (by omega))
          (fun j => prim_mono (hy (j + 1)) (by omega)) (prim_av (by omega)) C hC l hl
        have he : (k + 3) + 3 * n = k + 3 * (n + 1) := by omega
        rwa [he] at h1

/-! ### 5.3 The term language (mirroring `logic.rs` / `Tnps.lean`) -/

inductive Term : Type where
  | tru
  | fls
  | not (t : Term)
  | eq (n : Nat) (a b : Term)
  | add (n : Nat) (a b : Term)
  | sub (n : Nat) (a b : Term)
  | var (n : Nat) (x : Nat)
  | const (n : Nat) (v : Nat)

def wwidth : Term → Nat
  | .var n _ => n
  | .const n _ => n
  | .add n _ _ => n
  | .sub n _ _ => n
  | _ => 0

def evalWord (ρ : Nat → Nat) : Term → Option Nat
  | .var n x => some (ρ x % 2 ^ n)
  | .const n v => some (v % 2 ^ n)
  | .add n a b =>
      match evalWord ρ a, evalWord ρ b with
      | some x, some y => some ((x + y) % 2 ^ n)
      | _, _ => none
  | .sub n a b =>
      match evalWord ρ a, evalWord ρ b with
      | some x, some y => some ((x + 2 ^ n - y) % 2 ^ n)
      | _, _ => none
  | _ => none

def evalBool (ρ : Nat → Nat) : Term → Option Bool
  | .tru => some true
  | .fls => some false
  | .not t =>
      match evalBool ρ t with
      | some b => some (!b)
      | none => none
  | .eq _ a b =>
      match evalWord ρ a, evalWord ρ b with
      | some x, some y => some (decide (x = y))
      | _, _ => none
  | _ => none

/-! ### 5.4 Constant pins -/

def constPins : (n : Nat) → (k : Nat) → (v : Nat) → Cnf
  | 0, _, _ => []
  | n + 1, k, v =>
      [if v.testBit 0 then Lit.pos (av k) else Lit.neg (av k)] ::
        constPins n (k + 1) (v / 2)

theorem pin_sat {α : Assignment} {k : Nat} {b : Bool}
    (h : (if b then Lit.pos (av k) else Lit.neg (av k)).eval α = true) : α (av k) = b := by
  cases b with
  | true => simpa using h
  | false => simpa [Lit.eval_neg] using h

theorem constPins_sat (n : Nat) : ∀ (k v : Nat) (α : Assignment),
    Sat (constPins n k v) α → ∀ j, j < n → α (av (k + j)) = v.testBit j := by
  induction n with
  | zero => intro k v α h j hj; omega
  | succ n ih =>
      intro k v α h j hj
      simp only [constPins, Sat] at h
      obtain ⟨h1, h2⟩ := h
      have hclause : (if v.testBit 0 then Lit.pos (av k) else Lit.neg (av k)).eval α = true :=
        by simpa [CSat] using h1
      cases j with
      | zero =>
          show α (av (k + 0)) = v.testBit 0
          rw [Nat.add_zero]
          exact pin_sat hclause
      | succ j' =>
          show α (av (k + (j' + 1))) = v.testBit (j' + 1)
          have hrest := ih (k + 1) (v / 2) α h2 j' (by omega)
          have he : (k + 1) + j' = k + (j' + 1) := by omega
          rw [he] at hrest
          rw [hrest, Nat.testBit_succ]

/-! ### 5.5 The word encoder -/

def encW : Term → Nat → Cnf × (Nat → Lit) × Nat
  | .tru, k => ([], fun _ => Lit.pos 0, k)
  | .fls, k => ([], fun _ => Lit.pos 0, k)
  | .not _, k => ([], fun _ => Lit.pos 0, k)
  | .eq _ _ _, k => ([], fun _ => Lit.pos 0, k)
  | .var n x, k => ([], varBits n x, k)
  | .const n v, k => (constPins n k v, fin n (fun j => Lit.pos (av (k + j))), k + n)
  | .add n a b, k =>
      let ra := encW a k
      let rb := encW b ra.2.2
      let kg := rb.2.2
      ((ra.1 ++ rb.1 ++ [[Lit.pos (av kg)]])
          ++ addGates n (kg + 1) ra.2.1 rb.2.1 (Lit.neg (av kg)),
        fin n (fun j => addSum (kg + 1) j), kg + 1 + 3 * n)
  | .sub n a b, k =>
      let ra := encW a k
      let rb := encW b ra.2.2
      let kg := rb.2.2
      ((ra.1 ++ rb.1 ++ [[Lit.neg (av kg)]])
          ++ addGates n (kg + 1) ra.2.1 (fun j => (rb.2.1 j).not) (Lit.neg (av kg)),
        fin n (fun j => addSum (kg + 1) j), kg + 1 + 3 * n)

/-- The encoder only allocates variables at or beyond its starting counter. -/
theorem encW_next_ge (t : Term) : ∀ k, k ≤ (encW t k).2.2 := by
  induction t with
  | tru => intro k; simp [encW]
  | fls => intro k; simp [encW]
  | not _ ih => intro k; simp [encW]
  | eq _ _ _ => intro k; simp [encW]
  | var _ _ => intro k; simp [encW]
  | const n v => intro k; simp [encW]
  | add n a b iha ihb =>
      intro k
      simp only [encW]
      have h1 := iha k
      have h2 := ihb (encW a k).2.2
      omega
  | sub n a b iha ihb =>
      intro k
      simp only [encW]
      have h1 := iha k
      have h2 := ihb (encW a k).2.2
      omega

/-- The word encoder's result bits are all `Prim` for its `next` counter. -/
theorem encW_bits_prim (t : Term) : ∀ k j, Prim (encW t k).2.2 ((encW t k).2.1 j) := by
  induction t with
  | tru => intro k j; simp [encW, Prim, PrimVar]
  | fls => intro k j; simp [encW, Prim, PrimVar]
  | not _ ih => intro k j; simp [encW, Prim, PrimVar]
  | eq _ _ _ => intro k j; simp [encW, Prim, PrimVar]
  | var n x =>
      intro k j
      simp only [encW]
      exact prim_varBits k n x j
  | const n v =>
      intro k j
      simp only [encW]
      apply fin_prim
      intro j' hj'
      show PrimVar (k + n) (av (k + j'))
      exact primVar_av (by omega)
  | add n a b iha ihb =>
      intro k j
      simp only [encW]
      apply fin_prim
      intro j' hj'
      have hv : (addSum ((encW b (encW a k).2.2).2.2 + 1) j').var
          = av ((encW b (encW a k).2.2).2.2 + 3 * j' + 2) := by
        simp only [addSum, Lit.var_pos]; congr 1; omega
      rw [hv]
      exact primVar_av (by omega)
  | sub n a b iha ihb =>
      intro k j
      simp only [encW]
      apply fin_prim
      intro j' hj'
      have hv : (addSum ((encW b (encW a k).2.2).2.2 + 1) j').var
          = av ((encW b (encW a k).2.2).2.2 + 3 * j' + 2) := by
        simp only [addSum, Lit.var_pos]; congr 1; omega
      rw [hv]
      exact primVar_av (by omega)

/-! ### 5.6 n-ary conjunction gate (term-level equality encoder) -/

def andNC (ins : List Lit) (out : Nat) : Cnf :=
  ins.map (fun l => [Lit.neg out, l]) ++ [Lit.pos out :: ins.map Lit.not]

theorem sat_map_singleton (ins : List Lit) (f : Lit → Clause) (α : Assignment) :
    Sat (ins.map f) α ↔ ∀ l ∈ ins, CSat (f l) α := by
  induction ins with
  | nil => simp [Sat]
  | cons l ls ih => simp [Sat, ih]

theorem sat_single (C : Clause) (α : Assignment) : Sat [C] α ↔ CSat C α := by
  simp [Sat]

theorem csat_map_not (ins : List Lit) (α : Assignment) :
    CSat (ins.map Lit.not) α ↔ ∃ l ∈ ins, l.eval α = false := by
  rw [csat_exists]
  constructor
  · rintro ⟨l, hl, hv⟩
    rw [List.mem_map] at hl
    obtain ⟨l0, hl0, rfl⟩ := hl
    exact ⟨l0, hl0, by simpa [Lit.eval_not] using hv⟩
  · rintro ⟨l, hl, hv⟩
    exact ⟨l.not, by rw [List.mem_map]; exact ⟨l, hl, rfl⟩,
      by simpa [Lit.eval_not] using hv⟩

theorem csat_pair (x y : Lit) (α : Assignment) :
    CSat [x, y] α ↔ x.eval α = true ∨ y.eval α = true := by
  simp [CSat]

theorem all_eq_false {ins : List Lit} {f : Lit → Bool} :
    ins.all f = false ↔ ∃ l ∈ ins, f l = false := by
  rw [List.all_eq_false]
  constructor
  · rintro ⟨l, hl, hv⟩
    exact ⟨l, hl, Bool.eq_false_iff.mpr hv⟩
  · rintro ⟨l, hl, hv⟩
    exact ⟨l, hl, Bool.eq_false_iff.mp hv⟩

theorem sat_andNC (ins : List Lit) (out : Nat) (α : Assignment) :
    Sat (andNC ins out) α ↔ α out = ins.all (Lit.eval α) := by
  unfold andNC
  rw [sat_append, sat_map_singleton, sat_single]
  have hbig : CSat (Lit.pos out :: ins.map Lit.not) α
      ↔ α out = true ∨ ∃ l ∈ ins, l.eval α = false := by
    show ((Lit.pos out).eval α = true ∨ CSat (ins.map Lit.not) α) ↔ _
    rw [Lit.eval_pos, csat_map_not]
  have hsmall : (∀ l ∈ ins, CSat [Lit.neg out, l] α)
      ↔ (∀ l ∈ ins, α out = false ∨ l.eval α = true) := by
    constructor
    · intro h l hl
      have hh := h l hl
      rw [csat_pair, Lit.eval_neg] at hh
      rcases hh with h' | h'
      · exact Or.inl (by simpa using h')
      · exact Or.inr h'
    · intro h l hl
      rw [csat_pair, Lit.eval_neg]
      rcases h l hl with h' | h'
      · exact Or.inl (by simpa using h')
      · exact Or.inr h'
  rw [hbig, hsmall]
  constructor
  · rintro ⟨h1, h2⟩
    by_cases hout : α out = true
    · have hall : ins.all (Lit.eval α) = true := by
        rw [List.all_eq_true]
        intro l hl
        rcases h1 l hl with h' | h'
        · rw [hout] at h'; exact Bool.noConfusion h'
        · exact h'
      rw [hout, hall]
    · have houtf : α out = false := by
        cases hh : α out with
        | true => exact absurd hh hout
        | false => rfl
      rcases h2 with h' | ⟨l, hl, hv⟩
      · exact absurd h' hout
      · have hall : ins.all (Lit.eval α) = false := all_eq_false.mpr ⟨l, hl, hv⟩
        rw [houtf, hall]
  · intro h
    by_cases hout : α out = true
    · refine ⟨?_, Or.inl hout⟩
      intro l hl
      have hall : ins.all (Lit.eval α) = true := by rw [← h]; exact hout
      exact Or.inr (List.all_eq_true.mp hall l hl)
    · have houtf : α out = false := by
        cases hh : α out with
        | true => exact absurd hh hout
        | false => rfl
      refine ⟨?_, Or.inr ?_⟩
      · intro l hl; exact Or.inl houtf
      · have hall : ins.all (Lit.eval α) = false := by rw [← h]; exact houtf
        exact all_eq_false.mp hall

/-! ### 5.7 CNF-level freshness (`PrimCnf`) and list helpers

  The composition of the term-level encoder needs one further freshness notion:
  every clause literal of a CNF is "old" relative to a counter.  `PrimCnf k F`
  says exactly that, and `sat_congr` lets a satisfying assignment be transported
  along any witness that agrees on those variables. -/

/-- Every clause literal of `F` is `PrimVar k`. -/
def PrimCnf (k : Nat) (F : Cnf) : Prop := ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var

theorem primVar_even {k m : Nat} (h : m % 2 = 0) : PrimVar k m := Or.inl h

theorem even_ne_av {m k : Nat} (h : m % 2 = 0) : m ≠ av k := by
  unfold av; omega

theorem primVar_encWord (k n x i : Nat) : PrimVar k (encWord n x i) := by
  show encWord n x i % 2 = 0 ∨ encWord n x i ≤ 2 * k
  left; unfold encWord; omega

/-- The variable of a one-literal pin clause is `av k` whichever polarity it has. -/
theorem pin_var (b : Bool) (k : Nat) :
    (if b then Lit.pos (av k) else Lit.neg (av k)).var = av k := by
  cases b <;> rfl

/-- `override` at a variable unused by a clause list leaves `List.all` unchanged. -/
theorem all_eval_override (ins : List Lit) (α : Assignment) (v : Nat) (b : Bool)
    (hfresh : ∀ l ∈ ins, l.var ≠ v) :
    ins.all (Lit.eval (override α v b)) = ins.all (Lit.eval α) := by
  induction ins with
  | nil => rfl
  | cons l ls ih =>
      simp only [List.all_cons]
      rw [eval_override α v b l (hfresh l List.mem_cons_self),
        ih (fun l' hl' => hfresh l' (List.mem_cons_of_mem _ hl'))]

/-- The **both-valued** extension of the n-ary conjunction gate: any assignment
    extends, by one override of the output variable, to one satisfying `andNC`
    with the output set to the actual conjunction of the inputs. -/
theorem andNC_extend (ins : List Lit) (out : Nat) (α : Assignment)
    (hfresh : ∀ l ∈ ins, l.var ≠ out) :
    Sat (andNC ins out) (override α out (ins.all (Lit.eval α))) := by
  rw [sat_andNC, override_same, all_eval_override ins α out _ hfresh]

/-- Under an `Agrees` assignment the dummy literal `pos 0` is false. -/
theorem agree_zero {τ : Assignment} {ρ : Nat → Nat} (h : Agrees τ ρ) : τ 0 = false := by
  have hh := h 0 0 0
  have he : encWord 0 0 0 = 0 := rfl
  rw [he] at hh
  rw [show ρ 0 % 2 ^ 0 = 0 from Nat.mod_one _, Nat.zero_testBit] at hh
  exact hh

theorem clause_prim_xnor (a b : Lit) (v k : Nat)
    (ha : PrimVar k a.var) (hb : PrimVar k b.var) (hv : PrimVar k v) :
    ∀ C ∈ xnorC a b v, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  simp only [xnorC, List.mem_cons, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl | rfl <;>
    simp only [List.mem_cons, List.not_mem_nil, or_false] at hl <;>
    rcases hl with rfl | rfl | rfl <;> simp [ha, hb, hv]

/-- The XNOR layer only allocates variables below its final counter. -/
theorem eqGates_primCnf (n : Nat) :
    ∀ (off k : Nat) (a b : Nat → Lit), (∀ j, Prim k (a j)) → (∀ j, Prim k (b j)) →
      PrimCnf (k + n) (eqGates n off k a b) := by
  induction n with
  | zero => intro off k a b ha hb C hC; simp [eqGates] at hC
  | succ n ih =>
      intro off k a b ha hb C hC l hl
      simp only [eqGates, List.mem_append] at hC
      rcases hC with hC | hC
      · exact clause_prim_xnor (a off) (b off) (av k) (k + n + 1)
          (primVar_mono (ha off) (by omega)) (primVar_mono (hb off) (by omega))
          (primVar_av (by omega)) C hC l hl
      · have h1 := ih (off + 1) (k + 1) a b
          (fun j => prim_mono (ha j) (by omega))
          (fun j => prim_mono (hb j) (by omega)) C hC l hl
        rwa [show (k + 1) + n = k + (n + 1) by omega] at h1

/-- Constant pins only use variables below their final counter. -/
theorem constPins_prim (n : Nat) : ∀ (k v : Nat), PrimCnf (k + n) (constPins n k v) := by
  induction n with
  | zero => intro k v C hC; simp [constPins] at hC
  | succ n ih =>
      intro k v C hC l hl
      simp only [constPins, List.mem_cons] at hC
      rcases hC with hC | hC
      · subst hC
        simp only [List.mem_singleton] at hl
        subst hl
        show PrimVar (k + (n + 1))
          (if v.testBit 0 then Lit.pos (av k) else Lit.neg (av k)).var
        rw [pin_var]
        exact primVar_av (by omega)
      · exact primVar_mono (ih (k + 1) (v / 2) C hC l hl) (by omega)

/-- **Allocation discipline of the word encoder:** every clause literal of
    `(encW t k).1` is `PrimVar (encW t k).2.2`.  This is what lets a later
    sub-encoder's witness replace an earlier one without disturbing it. -/
theorem encW_cnf_prim (t : Term) : ∀ k, PrimCnf (encW t k).2.2 (encW t k).1 := by
  induction t with
  | tru => intro k C hC; simp [encW] at hC
  | fls => intro k C hC; simp [encW] at hC
  | not _ ih => intro k C hC; simp [encW] at hC
  | eq _ _ _ ih1 ih2 => intro k C hC; simp [encW] at hC
  | var _ _ => intro k C hC; simp [encW] at hC
  | const n v => intro k; exact constPins_prim n k v
  | add n a b iha ihb =>
      intro k
      simp only [encW]
      intro C hC l hl
      simp only [List.mem_append] at hC
      rcases hC with ((hC | hC) | hC) | hC
      · have h1 := iha k C hC l hl
        have h2 := encW_next_ge b (encW a k).2.2
        exact primVar_mono h1 (by omega)
      · have h1 := ihb (encW a k).2.2 C hC l hl
        have h2 := encW_next_ge b (encW a k).2.2
        exact primVar_mono h1 (by omega)
      · simp only [List.mem_singleton] at hC
        subst hC
        simp only [List.mem_singleton] at hl
        subst hl
        show PrimVar ((encW b (encW a k).2.2).2.2 + 1 + 3 * n)
          (av (encW b (encW a k).2.2).2.2)
        exact primVar_av (by omega)
      · have h2 := encW_next_ge b (encW a k).2.2
        have hx : ∀ j, Prim ((encW b (encW a k).2.2).2.2 + 1) ((encW a k).2.1 j) :=
          fun j => prim_mono (encW_bits_prim a k j) (by omega)
        have hy : ∀ j, Prim ((encW b (encW a k).2.2).2.2 + 1) ((encW b (encW a k).2.2).2.1 j) :=
          fun j => prim_mono (encW_bits_prim b (encW a k).2.2 j) (by omega)
        have hc : Prim ((encW b (encW a k).2.2).2.2 + 1)
            (Lit.neg (av (encW b (encW a k).2.2).2.2)) :=
          prim_not (prim_av (by omega))
        exact addGates_prim n ((encW b (encW a k).2.2).2.2 + 1) _ _ _ hx hy hc C hC l hl
  | sub n a b iha ihb =>
      intro k
      simp only [encW]
      intro C hC l hl
      simp only [List.mem_append] at hC
      rcases hC with ((hC | hC) | hC) | hC
      · have h1 := iha k C hC l hl
        have h2 := encW_next_ge b (encW a k).2.2
        exact primVar_mono h1 (by omega)
      · have h1 := ihb (encW a k).2.2 C hC l hl
        have h2 := encW_next_ge b (encW a k).2.2
        exact primVar_mono h1 (by omega)
      · simp only [List.mem_singleton] at hC
        subst hC
        simp only [List.mem_singleton] at hl
        subst hl
        show PrimVar ((encW b (encW a k).2.2).2.2 + 1 + 3 * n)
          (av (encW b (encW a k).2.2).2.2)
        exact primVar_av (by omega)
      · have h2 := encW_next_ge b (encW a k).2.2
        have hx : ∀ j, Prim ((encW b (encW a k).2.2).2.2 + 1) ((encW a k).2.1 j) :=
          fun j => prim_mono (encW_bits_prim a k j) (by omega)
        have hy : ∀ j, Prim ((encW b (encW a k).2.2).2.2 + 1)
            (((encW b (encW a k).2.2).2.1 j).not) :=
          fun j => prim_not (prim_mono (encW_bits_prim b (encW a k).2.2 j) (by omega))
        have hc : Prim ((encW b (encW a k).2.2).2.2 + 1)
            (Lit.neg (av (encW b (encW a k).2.2).2.2)) :=
          prim_not (prim_av (by omega))
        exact addGates_prim n ((encW b (encW a k).2.2).2.2 + 1) _ _ _ hx hy hc C hC l hl


/-! ### 5.8 Local typing and evaluation facts (mirroring `Tnps.HasType`) -/

/-- Sorts (`Bool` and `BitVec n`). -/
inductive Ty : Type where
  | bool
  | bitvec (n : Nat)

/-- Local typing for the term grammar.  This is `Tnps.HasType` without the
    `1 ≤ n ≤ 64` side conditions of `logic.rs`: those bound the accepted input,
    and play no role in the correctness of the encoder.  Widths *are* tracked,
    because `eq n a b` compares the full values of `a` and `b`, while the CNF
    only sees bits `0 … n-1`. -/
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

/-- A well-typed word term evaluates. -/
theorem evalWord_some {ρ : Nat → Nat} (t : Term) :
    ∀ {n : Nat}, HasTy t (.bitvec n) → ∃ v, evalWord ρ t = some v := by
  induction t with
  | tru => intro n h; cases h
  | fls => intro n h; cases h
  | not _ ih => intro n h; cases h
  | eq _ _ _ _ _ => intro n h; cases h
  | var n x => intro n' h; cases h; exact ⟨_, rfl⟩
  | const n v => intro n' h; cases h; exact ⟨_, rfl⟩
  | add n a b iha ihb =>
      intro n' h
      cases h with
      | add ha hb =>
          obtain ⟨x, hx⟩ := iha ha
          obtain ⟨y, hy⟩ := ihb hb
          exact ⟨(x + y) % 2 ^ n, by simp [evalWord, hx, hy]⟩
  | sub n a b iha ihb =>
      intro n' h
      cases h with
      | sub ha hb =>
          obtain ⟨x, hx⟩ := iha ha
          obtain ⟨y, hy⟩ := ihb hb
          exact ⟨(x + 2 ^ n - y) % 2 ^ n, by simp [evalWord, hx, hy]⟩

/-- A well-typed word term evaluates below `2^n`. -/
theorem evalWord_lt {ρ : Nat → Nat} (t : Term) :
    ∀ {n : Nat}, HasTy t (.bitvec n) → ∀ v, evalWord ρ t = some v → v < 2 ^ n := by
  induction t with
  | tru => intro n h; cases h
  | fls => intro n h; cases h
  | not _ ih => intro n h; cases h
  | eq _ _ _ _ _ => intro n h; cases h
  | var n x =>
      intro n' h v hv
      cases h
      simp only [evalWord, Option.some.injEq] at hv
      rw [← hv]
      exact Nat.mod_lt _ (Nat.two_pow_pos n)
  | const n v0 =>
      intro n' h v hv
      cases h
      simp only [evalWord, Option.some.injEq] at hv
      rw [← hv]
      exact Nat.mod_lt _ (Nat.two_pow_pos n)
  | add n a b iha ihb =>
      intro n' h v hv
      cases h with
      | add ha hb =>
          cases hx : evalWord ρ a with
          | none => simp [evalWord, hx] at hv
          | some x =>
              cases hy : evalWord ρ b with
              | none => simp [evalWord, hx, hy] at hv
              | some y =>
                  simp only [evalWord, hx, hy, Option.some.injEq] at hv
                  rw [← hv]
                  exact Nat.mod_lt _ (Nat.two_pow_pos n)
  | sub n a b iha ihb =>
      intro n' h v hv
      cases h with
      | sub ha hb =>
          cases hx : evalWord ρ a with
          | none => simp [evalWord, hx] at hv
          | some x =>
              cases hy : evalWord ρ b with
              | none => simp [evalWord, hx, hy] at hv
              | some y =>
                  simp only [evalWord, hx, hy, Option.some.injEq] at hv
                  rw [← hv]
                  exact Nat.mod_lt _ (Nat.two_pow_pos n)

/-- A well-typed Boolean term evaluates. -/
theorem evalBool_some {ρ : Nat → Nat} (t : Term) :
    ∀ (_h : HasTy t .bool), ∃ b, evalBool ρ t = some b := by
  induction t with
  | tru => intro h; exact ⟨true, rfl⟩
  | fls => intro h; exact ⟨false, rfl⟩
  | not t ih =>
      intro h
      cases h with
      | not hb =>
          obtain ⟨b, hbv⟩ := ih hb
          cases b with
          | true => exact ⟨false, by simp [evalBool, hbv]⟩
          | false => exact ⟨true, by simp [evalBool, hbv]⟩
  | eq n a b _ _ =>
      intro h
      cases h with
      | eq ha hb =>
          obtain ⟨x, hx⟩ := evalWord_some (ρ := ρ) a ha
          obtain ⟨y, hy⟩ := evalWord_some (ρ := ρ) b hb
          exact ⟨decide (x = y), by simp [evalBool, hx, hy]⟩
  | add n a b iha ihb => intro h; cases h
  | sub n a b iha ihb => intro h; cases h
  | var n x => intro h; cases h
  | const n v => intro h; cases h

/-- Option inversion for `not`. -/
theorem option_not_some {o : Option Bool} {b : Bool}
    (h : (match o with | some b' => some (Bool.not b') | none => none) = some b) :
    ∃ b', o = some b' ∧ b = Bool.not b' := by
  cases o with
  | none => simp at h
  | some b' =>
      have h1 : some (Bool.not b') = some b := h
      rw [Option.some.injEq] at h1
      exact ⟨b', rfl, h1.symm⟩

/-- Inversion for `not`: a defined Boolean evaluation of `not t` yields the
    evaluation of `t` with the flipped value. -/
theorem evalBool_not_some {ρ : Nat → Nat} {t : Term} {b : Bool}
    (h : evalBool ρ (.not t) = some b) :
    ∃ b', evalBool ρ t = some b' ∧ b = Bool.not b' :=
  option_not_some h

/-- Option inversion for `eq`. -/
theorem option_eq_some {o1 o2 : Option Nat} {b0 : Bool}
    (h : (match o1, o2 with
        | some x, some y => some (decide (x = y))
        | _, _ => none) = some b0) :
    ∃ x y, o1 = some x ∧ o2 = some y ∧ b0 = decide (x = y) := by
  cases o1 with
  | none => simp at h
  | some x =>
      cases o2 with
      | none => simp at h
      | some y =>
          have h1 : some (decide (x = y)) = some b0 := h
          rw [Option.some.injEq] at h1
          exact ⟨x, y, rfl, rfl, h1.symm⟩

/-- Inversion for `eq`: a defined Boolean evaluation yields the two word values
    and the decided equality. -/
theorem evalBool_eq_some {ρ : Nat → Nat} {n : Nat} {a b : Term} {b0 : Bool}
    (h : evalBool ρ (.eq n a b) = some b0) :
    ∃ x y, evalWord ρ a = some x ∧ evalWord ρ b = some y ∧ b0 = decide (x = y) :=
  option_eq_some h

/-! ### 5.9 Bit-level lemmas for the equality encoder -/

/-- Two distinct `n`-bit values differ in some bit below `n`. -/
theorem exists_bit_ne (n x y : Nat) (hx : x < 2 ^ n) (hy : y < 2 ^ n) (hne : x ≠ y) :
    ∃ j, j < n ∧ x.testBit j ≠ y.testBit j := by
  classical
  by_cases hex : ∃ j, j < n ∧ x.testBit j ≠ y.testBit j
  · exact hex
  · exfalso
    apply hne
    apply Nat.eq_of_testBit_eq
    intro j
    by_cases hj : j < n
    · by_cases hb : x.testBit j = y.testBit j
      · exact hb
      · exact absurd ⟨j, hj, hb⟩ hex
    · have hle : 2 ^ n ≤ 2 ^ j := Nat.pow_le_pow_right (by decide) (by omega)
      rw [Nat.testBit_lt_two_pow (Nat.lt_of_lt_of_le hx hle),
        Nat.testBit_lt_two_pow (Nat.lt_of_lt_of_le hy hle)]

theorem xnor_false_of_ne {a b : Bool} (h : a ≠ b) : (!(Bool.xor a b)) = false := by
  cases a <;> cases b <;> simp_all

theorem xnor_true_of_eq {a b : Bool} (h : a = b) : (!(Bool.xor a b)) = true := by
  rw [h]; cases b <;> rfl

/-- Membership in `eqLits n k` is membership at some index below `n`. -/
theorem eqLits_mem_iff (n k : Nat) (l : Lit) :
    l ∈ eqLits n k ↔ ∃ j, j < n ∧ l = Lit.pos (av (k + j)) := by
  induction n generalizing k with
  | zero =>
      constructor
      · intro h; simp [eqLits] at h
      · rintro ⟨j, hj, _⟩; omega
  | succ m ih =>
      simp only [eqLits, List.mem_cons]
      constructor
      · rintro (rfl | hl)
        · exact ⟨0, by omega, by simp⟩
        · obtain ⟨j, hj, rfl⟩ := (ih (k + 1)).mp hl
          exact ⟨j + 1, by omega, by rw [show k + (j + 1) = (k + 1) + j by omega]⟩
      · rintro ⟨j, hj, rfl⟩
        cases j with
        | zero => exact Or.inl (by simp)
        | succ j' =>
            refine Or.inr ?_
            rw [ih (k + 1)]
            exact ⟨j', by omega, by rw [show k + (j' + 1) = (k + 1) + j' by omega]⟩

theorem eqLits_all_true (n k : Nat) (α : Assignment) :
    (eqLits n k).all (Lit.eval α) = true ↔ ∀ j, j < n → α (av (k + j)) = true := by
  rw [List.all_eq_true]
  constructor
  · intro h j hj
    have hh := h _ ((eqLits_mem_iff n k _).mpr ⟨j, hj, rfl⟩)
    simpa using hh
  · intro h l hl
    obtain ⟨j, hj, rfl⟩ := (eqLits_mem_iff n k l).mp hl
    simpa using h j hj

theorem eqLits_all_false (n k : Nat) (α : Assignment) :
    (eqLits n k).all (Lit.eval α) = false ↔ ∃ j, j < n ∧ α (av (k + j)) = false := by
  rw [List.all_eq_false]
  constructor
  · rintro ⟨l, hl, hv⟩
    obtain ⟨j, hj, rfl⟩ := (eqLits_mem_iff n k l).mp hl
    exact ⟨j, hj, by simpa using Bool.eq_false_iff.mpr hv⟩
  · rintro ⟨j, hj, hv⟩
    refine ⟨Lit.pos (av (k + j)), (eqLits_mem_iff n k _).mpr ⟨j, hj, rfl⟩, ?_⟩
    simpa using Bool.eq_false_iff.mp hv

/-- The `andNC` output of the XNOR literals decides equality of the two values,
    provided both are below `2^n`.  This is the *both-valued* equality fact: it
    covers the `false` case needed under a `not`. -/
theorem eqLits_all_eq_decide (n kb va vb : Nat) (α : Assignment)
    (hxn : ∀ j, j < n → α (av (kb + j)) = !(Bool.xor (va.testBit j) (vb.testBit j)))
    (hva : va < 2 ^ n) (hvb : vb < 2 ^ n) :
    (eqLits n kb).all (Lit.eval α) = decide (va = vb) := by
  by_cases heq : va = vb
  · have htrue : (eqLits n kb).all (Lit.eval α) = true := by
      rw [eqLits_all_true]
      intro j hj
      rw [hxn j hj, heq]
      cases vb.testBit j <;> rfl
    have hdec : decide (va = vb) = true := by
      rw [decide_eq_true_eq]
      exact heq
    rw [htrue, hdec]
  · obtain ⟨j0, hj0, hne0⟩ := exists_bit_ne n va vb hva hvb heq
    have hfalse : (eqLits n kb).all (Lit.eval α) = false := by
      rw [eqLits_all_false]
      exact ⟨j0, hj0, by rw [hxn j0 hj0]; exact xnor_false_of_ne hne0⟩
    have hdec : decide (va = vb) = false := by
      rw [decide_eq_false_iff_not]
      exact heq
    rw [hfalse, hdec]

/-! ### 5.10 The both-valued XNOR witness for arbitrary bit families

  This is the piece that closes the `not (eq …)` gap: `eqGo` sets every XNOR
  output variable to its *actual* Boolean value, so the resulting assignment
  satisfies the XNOR layer whether the operand bits agree or not.  `eq_complete`
  (all-true witness) is the special case; `eqGo` is the general one. -/

/-- Extend an assignment with the XNOR outputs of `eqGates n off k a b`, each set
    to its actual (possibly false) Boolean value. -/
def eqGo : Nat → Nat → Nat → (Nat → Lit) → (Nat → Lit) → Assignment → Assignment
  | 0, _, _, _, _, α => α
  | n + 1, off, k, a, b, α =>
      eqGo n (off + 1) (k + 1) a b
        (override α (av k) (!(Bool.xor ((a off).eval α) ((b off).eval α))))

/-- `eqGo` leaves every "old" variable alone. -/
theorem eqGo_agree (n : Nat) :
    ∀ (off k : Nat) (a b : Nat → Lit) (α : Assignment) (m : Nat),
      PrimVar k m → eqGo n off k a b α m = α m := by
  induction n with
  | zero => intro off k a b α m hm; rfl
  | succ n ih =>
      intro off k a b α m hm
      simp only [eqGo]
      rw [ih (off + 1) (k + 1) a b _ m (primVar_mono hm (by omega))]
      exact override_ne α (av k) _ (primVar_ne_av hm (by omega))

/-- At its output variables, `eqGo` carries the XNOR of the (fixed) input bits. -/
theorem eqGo_val (n : Nat) :
    ∀ (off k : Nat) (a b : Nat → Lit) (α : Assignment),
      (∀ j, Prim k (a (off + j))) → (∀ j, Prim k (b (off + j))) →
      ∀ j, j < n → eqGo n off k a b α (av (k + j))
        = !(Bool.xor ((a (off + j)).eval α) ((b (off + j)).eval α)) := by
  induction n with
  | zero => intro off k a b α ha hb j hj; omega
  | succ n ih =>
      intro off k a b α ha hb j hj
      simp only [eqGo]
      cases j with
      | zero =>
          simp only [Nat.add_zero]
          rw [eqGo_agree n (off + 1) (k + 1) a b _ (av k) (primVar_av (by omega))]
          exact override_same α (av k) _
      | succ j' =>
          have hk : k + (j' + 1) = (k + 1) + j' := by omega
          have ho : off + (j' + 1) = (off + 1) + j' := by omega
          rw [hk, ho]
          rw [ih (off + 1) (k + 1) a b
            (override α (av k) (!(Bool.xor ((a off).eval α) ((b off).eval α))))
            (fun j => by
              have hh : Prim (k + 1) (a (off + (j + 1))) := prim_mono (ha (j + 1)) (by omega)
              rwa [show off + (j + 1) = (off + 1) + j by omega] at hh)
            (fun j => by
              have hh : Prim (k + 1) (b (off + (j + 1))) := prim_mono (hb (j + 1)) (by omega)
              rwa [show off + (j + 1) = (off + 1) + j by omega] at hh) j' (by omega)]
          have hA : Prim k (a ((off + 1) + j')) := by
            have hh := ha (j' + 1)
            rwa [show off + (j' + 1) = (off + 1) + j' by omega] at hh
          have hB : Prim k (b ((off + 1) + j')) := by
            have hh := hb (j' + 1)
            rwa [show off + (j' + 1) = (off + 1) + j' by omega] at hh
          rw [eval_congr (a ((off + 1) + j'))
                (override_ne α (av k) _ (prim_fresh hA (by omega))),
              eval_congr (b ((off + 1) + j'))
                (override_ne α (av k) _ (prim_fresh hB (by omega)))]

/-- **Completeness of the XNOR layer, both-valued.**  For *any* assignment to
    the input literals, `eqGo` extends it to a satisfying assignment of the
    XNOR gates, with each output equal to the actual XNOR. -/
theorem eqGo_sat (n : Nat) :
    ∀ (off k : Nat) (a b : Nat → Lit) (α : Assignment),
      (∀ j, Prim k (a (off + j))) → (∀ j, Prim k (b (off + j))) →
      Sat (eqGates n off k a b) (eqGo n off k a b α) := by
  induction n with
  | zero => intro off k a b α ha hb; simp [eqGates, Sat]
  | succ n ih =>
      intro off k a b α ha hb
      simp only [eqGates, eqGo]
      rw [sat_append]
      refine ⟨?_, ?_⟩
      · exact (sat_congr (xnorC (a off) (b off) (av k))
          (eqGo n (off + 1) (k + 1) a b
            (override α (av k) (!(Bool.xor ((a off).eval α) ((b off).eval α)))))
          (override α (av k) (!(Bool.xor ((a off).eval α) ((b off).eval α)))) (k + 1)
          (fun C hC l hl => clause_prim_xnor (a off) (b off) (av k) (k + 1)
            (primVar_mono (ha 0) (by omega)) (primVar_mono (hb 0) (by omega))
            (primVar_av (by omega)) C hC l hl)
          (fun m hm => eqGo_agree n (off + 1) (k + 1) a b _ m hm)).mpr
          (extend_xnorC (a off) (b off) (av k) α
            (prim_fresh (ha 0) (by omega)) (prim_fresh (hb 0) (by omega))).1
      · exact ih (off + 1) (k + 1) a b _
          (fun j => by
            have hh : Prim (k + 1) (a (off + (j + 1))) := prim_mono (ha (j + 1)) (by omega)
            rwa [show off + (j + 1) = (off + 1) + j by omega] at hh)
          (fun j => by
            have hh : Prim (k + 1) (b (off + (j + 1))) := prim_mono (hb (j + 1)) (by omega)
            rwa [show off + (j + 1) = (off + 1) + j by omega] at hh)

/-! ### 5.11 Constant pins: the completeness witness -/

/-- A pin literal is true when the assignment carries its bit. -/
theorem pin_eval {β : Assignment} {k : Nat} {b : Bool} (h : β (av k) = b) :
    Lit.eval β (if b then Lit.pos (av k) else Lit.neg (av k)) = true := by
  cases b with
  | true => simpa using h
  | false => simp [Lit.eval_neg, h]

/-- Set the pin variables of `constPins n k v` to the bits of `v`. -/
def pinGo : Nat → Nat → Nat → Assignment → Assignment
  | 0, _, _, α => α
  | n + 1, k, v, α => pinGo n (k + 1) (v / 2) (override α (av k) (v.testBit 0))

/-- The pin witness leaves every "old" variable alone. -/
theorem pinGo_agree (n : Nat) :
    ∀ (k v : Nat) (α : Assignment) (m : Nat), PrimVar k m → pinGo n k v α m = α m := by
  induction n with
  | zero => intro k v α m hm; rfl
  | succ n ih =>
      intro k v α m hm
      simp only [pinGo]
      rw [ih (k + 1) (v / 2) (override α (av k) _) m (primVar_mono hm (by omega))]
      exact override_ne α (av k) _ (primVar_ne_av hm (by omega))

/-- The pin witness satisfies the pin clauses. -/
theorem pinGo_sat (n : Nat) : ∀ (k v : Nat) (α : Assignment),
    Sat (constPins n k v) (pinGo n k v α) := by
  induction n with
  | zero => intro k v α; simp [constPins, Sat]
  | succ n ih =>
      intro k v α
      simp only [constPins, pinGo]
      have hhead : Lit.eval (pinGo n (k + 1) (v / 2) (override α (av k) (v.testBit 0)))
          (if v.testBit 0 then Lit.pos (av k) else Lit.neg (av k)) = true := by
        apply pin_eval
        rw [pinGo_agree n (k + 1) (v / 2) _ (av k) (primVar_av (by omega)), override_same]
      exact ⟨Or.inl hhead, ih (k + 1) (v / 2) (override α (av k) (v.testBit 0))⟩

/-- The pin witness sets variable `av (k+j)` to bit `j` of `v`. -/
theorem pinGo_val (n : Nat) :
    ∀ (k v : Nat) (α : Assignment) (j : Nat), j < n →
      pinGo n k v α (av (k + j)) = v.testBit j := by
  induction n with
  | zero => intro k v α j hj; omega
  | succ n ih =>
      intro k v α j hj
      simp only [pinGo]
      cases j with
      | zero =>
          simp only [Nat.add_zero]
          rw [pinGo_agree n (k + 1) (v / 2) _ (av k) (primVar_av (by omega))]
          exact override_same α (av k) _
      | succ j' =>
          have hk : k + (j' + 1) = (k + 1) + j' := by omega
          rw [hk]
          rw [ih (k + 1) (v / 2) (override α (av k) _) j' (by omega)]
          rw [Nat.testBit_succ]

/-! ### 5.12 Soundness of the word encoder -/

/-- **M4 (word encoder, soundness).**  Under any satisfying, `ρ`-agreeing
    assignment, the encoder's output literals carry exactly the bits of
    `evalWord ρ t`.  No freshness assumption is needed: soundness only reads the
    clauses. -/
theorem encW_sound (t : Term) :
    ∀ (n k : Nat) (ρ : Nat → Nat) (v : Nat) (τ : Assignment),
      HasTy t (.bitvec n) → evalWord ρ t = some v → Agrees τ ρ →
      Sat (encW t k).1 τ → ∀ i, ((encW t k).2.1 i).eval τ = v.testBit i := by
  induction t with
  | tru => intro n k ρ v τ hty hv _ _ i; cases hty
  | fls => intro n k ρ v τ hty hv _ _ i; cases hty
  | not _ ih => intro n k ρ v τ hty hv _ _ i; cases hty
  | eq _ _ _ _ _ => intro n k ρ v τ hty hv _ _ i; cases hty
  | var n0 x =>
      intro n k ρ v τ hty hv hagree hsat i
      cases hty
      simp only [evalWord, Option.some.injEq] at hv
      simp only [encW, varBits, Lit.eval_pos]
      rw [← hv]
      exact hagree n0 x i
  | const n0 v0 =>
      intro n k ρ v τ hty hv hagree hsat i
      cases hty
      simp only [evalWord, Option.some.injEq] at hv
      simp only [encW]
      by_cases hi : i < n0
      · rw [fin_apply_lt hi, Lit.eval_pos]
        have hp : τ (av (k + i)) = v0.testBit i := constPins_sat n0 k v0 τ hsat i hi
        rw [hp, ← hv, Nat.testBit_mod_two_pow]
        simp [hi]
      · simp only [fin, hi, ite_false, Lit.eval_pos]
        rw [agree_zero hagree, ← hv]
        have hlt : v0 % 2 ^ n0 < 2 ^ i := by
          have h1 : v0 % 2 ^ n0 < 2 ^ n0 := Nat.mod_lt _ (Nat.two_pow_pos n0)
          have h2 : 2 ^ n0 ≤ 2 ^ i := Nat.pow_le_pow_right (by decide) (by omega)
          omega
        rw [Nat.testBit_lt_two_pow hlt]
  | add n0 a b iha ihb =>
      intro n k ρ v τ hty hv hagree hsat i
      obtain ⟨ha, hb⟩ : HasTy a (.bitvec n0) ∧ HasTy b (.bitvec n0) := by
        cases hty with
        | add ha hb => exact ⟨ha, hb⟩
      cases hva : evalWord ρ a with
      | none => simp [evalWord, hva] at hv
      | some va =>
          cases hvb : evalWord ρ b with
          | none => simp [evalWord, hva, hvb] at hv
          | some vb =>
              simp only [evalWord, hva, hvb, Option.some.injEq] at hv
              have hsp1 : Sat ((encW a k).1 ++ (encW b (encW a k).2.2).1
                    ++ [[Lit.pos (av (encW b (encW a k).2.2).2.2)]]) τ
                  ∧ Sat (addGates n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                      (encW b (encW a k).2.2).2.1
                      (Lit.neg (av (encW b (encW a k).2.2).2.2))) τ :=
                (sat_append _ _ _).mp (by simpa only [encW] using hsat)
              have hsp2 : Sat ((encW a k).1 ++ (encW b (encW a k).2.2).1) τ
                  ∧ Sat [[Lit.pos (av (encW b (encW a k).2.2).2.2)]] τ :=
                (sat_append _ _ _).mp hsp1.1
              have hsp3 : Sat (encW a k).1 τ ∧ Sat (encW b (encW a k).2.2).1 τ :=
                (sat_append _ _ _).mp hsp2.1
              have hpin : τ (av (encW b (encW a k).2.2).2.2) = true := by
                have hh := hsp2.2
                simpa [Sat, CSat] using hh
              have hcv : (Lit.neg (av (encW b (encW a k).2.2).2.2)).eval τ = false := by
                rw [Lit.eval_neg, hpin]; rfl
              have hxA : ∀ j, ((encW a k).2.1 j).eval τ = va.testBit j :=
                iha n0 k ρ va τ ha hva hagree hsp3.1
              have hyB : ∀ j, ((encW b (encW a k).2.2).2.1 j).eval τ = vb.testBit j :=
                ihb n0 (encW a k).2.2 ρ vb τ hb hvb hagree hsp3.2
              have hsum := (addGates_sat n0 ((encW b (encW a k).2.2).2.2 + 1)
                  (encW a k).2.1 (encW b (encW a k).2.2).2.1
                  (Lit.neg (av (encW b (encW a k).2.2).2.2)) τ hsp1.2).1
              simp only [encW]
              by_cases hi : i < n0
              · rw [fin_apply_lt hi]
                show (addSum ((encW b (encW a k).2.2).2.2 + 1) i).eval τ = v.testBit i
                rw [hsum i hi, hcv]
                rw [show (fun j => ((encW a k).2.1 j).eval τ) = (fun j => va.testBit j)
                      from funext hxA,
                    show (fun j => ((encW b (encW a k).2.2).2.1 j).eval τ)
                        = (fun j => vb.testBit j) from funext hyB]
                rw [sumb_bit n0 (fun j => va.testBit j) (fun j => vb.testBit j) i hi,
                  bval_testBit va n0, bval_testBit vb n0, ← hv]
                exact congrArg (·.testBit i) (Nat.add_mod va vb (2 ^ n0)).symm
              · simp only [fin, hi, ite_false, Lit.eval_pos]
                rw [agree_zero hagree, ← hv]
                have hlt : (va + vb) % 2 ^ n0 < 2 ^ i := by
                  have h1 : (va + vb) % 2 ^ n0 < 2 ^ n0 := Nat.mod_lt _ (Nat.two_pow_pos n0)
                  have h2 : 2 ^ n0 ≤ 2 ^ i := Nat.pow_le_pow_right (by decide) (by omega)
                  omega
                rw [Nat.testBit_lt_two_pow hlt]
  | sub n0 a b iha ihb =>
      intro n k ρ v τ hty hv hagree hsat i
      obtain ⟨ha, hb⟩ : HasTy a (.bitvec n0) ∧ HasTy b (.bitvec n0) := by
        cases hty with
        | sub ha hb => exact ⟨ha, hb⟩
      cases hva : evalWord ρ a with
      | none => simp [evalWord, hva] at hv
      | some va =>
          cases hvb : evalWord ρ b with
          | none => simp [evalWord, hva, hvb] at hv
          | some vb =>
              simp only [evalWord, hva, hvb, Option.some.injEq] at hv
              have hsp1 : Sat ((encW a k).1 ++ (encW b (encW a k).2.2).1
                    ++ [[Lit.neg (av (encW b (encW a k).2.2).2.2)]]) τ
                  ∧ Sat (addGates n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                      (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                      (Lit.neg (av (encW b (encW a k).2.2).2.2))) τ :=
                (sat_append _ _ _).mp (by simpa only [encW] using hsat)
              have hsp2 : Sat ((encW a k).1 ++ (encW b (encW a k).2.2).1) τ
                  ∧ Sat [[Lit.neg (av (encW b (encW a k).2.2).2.2)]] τ :=
                (sat_append _ _ _).mp hsp1.1
              have hsp3 : Sat (encW a k).1 τ ∧ Sat (encW b (encW a k).2.2).1 τ :=
                (sat_append _ _ _).mp hsp2.1
              have hpin : τ (av (encW b (encW a k).2.2).2.2) = false := by
                have hh : (Lit.neg (av (encW b (encW a k).2.2).2.2)).eval τ = true := by
                  have h2 := hsp2.2
                  simpa [Sat, CSat] using h2
                rw [Lit.eval_neg] at hh
                simpa using hh
              have hcv : (Lit.neg (av (encW b (encW a k).2.2).2.2)).eval τ = true := by
                rw [Lit.eval_neg, hpin]; rfl
              have hxA : ∀ j, ((encW a k).2.1 j).eval τ = va.testBit j :=
                iha n0 k ρ va τ ha hva hagree hsp3.1
              have hyB : ∀ j, ((encW b (encW a k).2.2).2.1 j).eval τ = vb.testBit j :=
                ihb n0 (encW a k).2.2 ρ vb τ hb hvb hagree hsp3.2
              have hsum := (addGates_sat n0 ((encW b (encW a k).2.2).2.2 + 1)
                  (encW a k).2.1 (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                  (Lit.neg (av (encW b (encW a k).2.2).2.2)) τ hsp1.2).1
              simp only [encW]
              by_cases hi : i < n0
              · rw [fin_apply_lt hi]
                show (addSum ((encW b (encW a k).2.2).2.2 + 1) i).eval τ = v.testBit i
                rw [hsum i hi, hcv]
                rw [show (fun j => ((encW a k).2.1 j).eval τ) = (fun j => va.testBit j)
                      from funext hxA,
                    show (fun j => (((encW b (encW a k).2.2).2.1 j).not).eval τ)
                        = (fun j => Bool.not (vb.testBit j)) from by
                      funext j; rw [Lit.eval_not, hyB j]]
                rw [sumb_sub_bit n0 (fun j => va.testBit j) (fun j => vb.testBit j) i hi,
                  bval_testBit va n0, bval_testBit vb n0,
                  Nat.mod_eq_of_lt (evalWord_lt a ha va hva),
                  Nat.mod_eq_of_lt (evalWord_lt b hb vb hvb), ← hv]
              · simp only [fin, hi, ite_false, Lit.eval_pos]
                rw [agree_zero hagree, ← hv]
                have hlt : (va + 2 ^ n0 - vb) % 2 ^ n0 < 2 ^ i := by
                  have h1 : (va + 2 ^ n0 - vb) % 2 ^ n0 < 2 ^ n0 :=
                    Nat.mod_lt _ (Nat.two_pow_pos n0)
                  have h2 : 2 ^ n0 ≤ 2 ^ i := Nat.pow_le_pow_right (by decide) (by omega)
                  omega
                rw [Nat.testBit_lt_two_pow hlt]

/-! ### 5.13 Completeness of the word encoder -/

/-- **M4 (word encoder, completeness).**  If `evalWord ρ t = some v`, any
    `ρ`-agreeing base assignment `β` extends to a satisfying assignment of the
    encoder whose output literals are the bits of `v`; the extension preserves
    every `PrimVar k` variable (so it composes with later sub-encoders), and it
    keeps `Agrees` with `ρ`. -/
theorem encW_complete (t : Term) :
    ∀ (n k : Nat) (ρ : Nat → Nat) (v : Nat) (β : Assignment),
      HasTy t (.bitvec n) → evalWord ρ t = some v → Agrees β ρ →
      ∃ τ, Sat (encW t k).1 τ ∧ Agrees τ ρ ∧ (∀ m, PrimVar k m → τ m = β m)
        ∧ ∀ i, ((encW t k).2.1 i).eval τ = v.testBit i := by
  induction t with
  | tru => intro n k ρ v β hty hv _; cases hty
  | fls => intro n k ρ v β hty hv _; cases hty
  | not _ ih => intro n k ρ v β hty hv _; cases hty
  | eq _ _ _ _ _ => intro n k ρ v β hty hv _; cases hty
  | var n0 x =>
      intro n k ρ v β hty hv hβ
      cases hty
      simp only [evalWord, Option.some.injEq] at hv
      refine ⟨β, trivial, hβ, fun m hm => rfl, ?_⟩
      intro i
      simp only [encW, varBits, Lit.eval_pos]
      rw [← hv]
      exact hβ n0 x i
  | const n0 v0 =>
      intro n k ρ v β hty hv hβ
      cases hty
      simp only [evalWord, Option.some.injEq] at hv
      refine ⟨pinGo n0 k v0 β, pinGo_sat n0 k v0 β, ?_, ?_, ?_⟩
      · intro n' x' i'
        rw [pinGo_agree n0 k v0 β _ (primVar_encWord k n' x' i')]
        exact hβ n' x' i'
      · intro m hm
        exact pinGo_agree n0 k v0 β m hm
      · intro i
        simp only [encW]
        by_cases hi : i < n0
        · rw [fin_apply_lt hi, Lit.eval_pos, pinGo_val n0 k v0 β i hi, ← hv,
            Nat.testBit_mod_two_pow]
          simp [hi]
        · simp only [fin, hi, ite_false, Lit.eval_pos]
          rw [pinGo_agree n0 k v0 β 0 (by show PrimVar k 0; exact Or.inl rfl),
            agree_zero hβ, ← hv]
          have hlt : v0 % 2 ^ n0 < 2 ^ i := by
            have h1 : v0 % 2 ^ n0 < 2 ^ n0 := Nat.mod_lt _ (Nat.two_pow_pos n0)
            have h2 : 2 ^ n0 ≤ 2 ^ i := Nat.pow_le_pow_right (by decide) (by omega)
            omega
          rw [Nat.testBit_lt_two_pow hlt]
  | add n0 a b iha ihb =>
      intro n k ρ v β hty hv hβ
      obtain ⟨ha, hb⟩ : HasTy a (.bitvec n0) ∧ HasTy b (.bitvec n0) := by
        cases hty with
        | add ha hb => exact ⟨ha, hb⟩
      have hka : k ≤ (encW a k).2.2 := encW_next_ge a k
      have hge : (encW a k).2.2 ≤ (encW b (encW a k).2.2).2.2 := encW_next_ge b (encW a k).2.2
      cases hva : evalWord ρ a with
      | none => simp [evalWord, hva] at hv
      | some va =>
          cases hvb : evalWord ρ b with
          | none => simp [evalWord, hva, hvb] at hv
          | some vb =>
              simp only [evalWord, hva, hvb, Option.some.injEq] at hv
              obtain ⟨τa, hsa, haga, hpa, hba⟩ := iha n0 k ρ va β ha hva hβ
              obtain ⟨τb, hsb, hagb, hpb, hbb⟩ :=
                ihb n0 (encW a k).2.2 ρ vb τa hb hvb haga
              refine ⟨addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                  (encW b (encW a k).2.2).2.1
                  (Lit.neg (av (encW b (encW a k).2.2).2.2))
                  (override τb (av (encW b (encW a k).2.2).2.2) true), ?_, ?_, ?_, ?_⟩
              · have hW_a : ∀ m, PrimVar (encW a k).2.2 m →
                    addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                        (encW b (encW a k).2.2).2.1
                        (Lit.neg (av (encW b (encW a k).2.2).2.2))
                        (override τb (av (encW b (encW a k).2.2).2.2) true) m = τa m := by
                  intro m hm
                  rw [addGo_agree n0 _ _ _ _ _ m (primVar_mono hm (by omega)),
                    override_ne τb _ true
                      (primVar_ne_av (primVar_mono hm (by omega : (encW a k).2.2
                        ≤ (encW b (encW a k).2.2).2.2)) (by omega))]
                  exact hpb m hm
                have hW_b : ∀ m, PrimVar (encW b (encW a k).2.2).2.2 m →
                    addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                        (encW b (encW a k).2.2).2.1
                        (Lit.neg (av (encW b (encW a k).2.2).2.2))
                        (override τb (av (encW b (encW a k).2.2).2.2) true) m = τb m := by
                  intro m hm
                  rw [addGo_agree n0 _ _ _ _ _ m (primVar_mono hm (by omega))]
                  exact override_ne τb _ true (primVar_ne_av hm (by omega))
                have hW_pin : addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1
                    (Lit.neg (av (encW b (encW a k).2.2).2.2))
                    (override τb (av (encW b (encW a k).2.2).2.2) true)
                    (av (encW b (encW a k).2.2).2.2) = true := by
                  rw [addGo_agree n0 _ _ _ _ _ _ (primVar_av (by omega))]
                  exact override_same τb _ true
                have hW_add : Sat (addGates n0 ((encW b (encW a k).2.2).2.2 + 1)
                    (encW a k).2.1 (encW b (encW a k).2.2).2.1
                    (Lit.neg (av (encW b (encW a k).2.2).2.2)))
                    (addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                      (encW b (encW a k).2.2).2.1
                      (Lit.neg (av (encW b (encW a k).2.2).2.2))
                      (override τb (av (encW b (encW a k).2.2).2.2) true)) :=
                  (addGo_facts n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1
                    (Lit.neg (av (encW b (encW a k).2.2).2.2))
                    (override τb (av (encW b (encW a k).2.2).2.2) true)
                    (fun j => prim_mono (encW_bits_prim a k j) (by omega))
                    (fun j => prim_mono (encW_bits_prim b (encW a k).2.2 j) (by omega))
                    (prim_not (prim_av (by omega)))).1
                have hsa' := (sat_congr (encW a k).1 _ τa (encW a k).2.2
                    (encW_cnf_prim a k) hW_a).mpr hsa
                have hsb' := (sat_congr (encW b (encW a k).2.2).1 _ τb
                    (encW b (encW a k).2.2).2.2 (encW_cnf_prim b (encW a k).2.2)
                    hW_b).mpr hsb
                simp only [encW]
                exact (sat_append ((encW a k).1 ++ (encW b (encW a k).2.2).1
                    ++ [[Lit.pos (av (encW b (encW a k).2.2).2.2)]])
                    (addGates n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                      (encW b (encW a k).2.2).2.1
                      (Lit.neg (av (encW b (encW a k).2.2).2.2))) _).mpr
                  ⟨(sat_append ((encW a k).1 ++ (encW b (encW a k).2.2).1)
                      [[Lit.pos (av (encW b (encW a k).2.2).2.2)]] _).mpr
                    ⟨(sat_append (encW a k).1 (encW b (encW a k).2.2).1 _).mpr
                      ⟨hsa', hsb'⟩,
                     by show CSat [Lit.pos (av (encW b (encW a k).2.2).2.2)] _ ∧ Sat [] _
                        exact ⟨Or.inl hW_pin, trivial⟩⟩,
                   hW_add⟩
              · intro n' x' i'
                rw [addGo_agree n0 _ _ _ _ _ _ (primVar_encWord _ n' x' i'),
                  override_ne τb _ true (even_ne_av (by unfold encWord; omega))]
                exact hagb n' x' i'
              · intro m hm
                rw [addGo_agree n0 _ _ _ _ _ m (primVar_mono hm (by omega)),
                  override_ne τb _ true
                    (primVar_ne_av (primVar_mono hm (by omega : k
                      ≤ (encW b (encW a k).2.2).2.2)) (by omega)),
                  hpb m (primVar_mono hm (by omega)), hpa m hm]
              · have hxa : ∀ j, ((encW a k).2.1 j).eval
                    (override τb (av (encW b (encW a k).2.2).2.2) true) = va.testBit j := by
                  intro j
                  rw [eval_congr _ (override_ne τb _ true
                        (primVar_ne_av (primVar_mono (encW_bits_prim a k j) (by omega))
                          (by omega))),
                    eval_congr _ (hpb _ (encW_bits_prim a k j))]
                  exact hba j
                have hya : ∀ j, ((encW b (encW a k).2.2).2.1 j).eval
                    (override τb (av (encW b (encW a k).2.2).2.2) true) = vb.testBit j := by
                  intro j
                  rw [eval_congr _ (override_ne τb _ true
                    (primVar_ne_av (encW_bits_prim b (encW a k).2.2 j) (by omega)))]
                  exact hbb j
                intro i
                simp only [encW]
                by_cases hi : i < n0
                · rw [fin_apply_lt hi]
                  show (addSum ((encW b (encW a k).2.2).2.2 + 1) i).eval _ = v.testBit i
                  rw [(addGo_facts n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1
                    (Lit.neg (av (encW b (encW a k).2.2).2.2))
                    (override τb (av (encW b (encW a k).2.2).2.2) true)
                    (fun j => prim_mono (encW_bits_prim a k j) (by omega))
                    (fun j => prim_mono (encW_bits_prim b (encW a k).2.2 j) (by omega))
                    (prim_not (prim_av (by omega)))).2.1 i hi]
                  have hcv : (Lit.neg (av (encW b (encW a k).2.2).2.2)).eval
                      (override τb (av (encW b (encW a k).2.2).2.2) true) = false := by
                    rw [Lit.eval_neg, override_same]; rfl
                  rw [hcv,
                    show (fun j => ((encW a k).2.1 j).eval
                        (override τb (av (encW b (encW a k).2.2).2.2) true))
                      = (fun j => va.testBit j) from funext hxa,
                    show (fun j => ((encW b (encW a k).2.2).2.1 j).eval
                        (override τb (av (encW b (encW a k).2.2).2.2) true))
                      = (fun j => vb.testBit j) from funext hya,
                    sumb_bit n0 (fun j => va.testBit j) (fun j => vb.testBit j) i hi,
                    bval_testBit va n0, bval_testBit vb n0, ← hv]
                  exact congrArg (·.testBit i) (Nat.add_mod va vb (2 ^ n0)).symm
                · simp only [fin, hi, ite_false, Lit.eval_pos]
                  rw [addGo_agree n0 _ _ _ _ _ 0 (by show PrimVar _ 0; exact Or.inl rfl),
                    override_ne τb _ true (even_ne_av (by decide)),
                    hpb 0 (by show PrimVar (encW a k).2.2 0; exact Or.inl rfl),
                    hpa 0 (by show PrimVar k 0; exact Or.inl rfl), agree_zero hβ, ← hv]
                  have hlt : (va + vb) % 2 ^ n0 < 2 ^ i := by
                    have h1 : (va + vb) % 2 ^ n0 < 2 ^ n0 :=
                      Nat.mod_lt _ (Nat.two_pow_pos n0)
                    have h2 : 2 ^ n0 ≤ 2 ^ i := Nat.pow_le_pow_right (by decide) (by omega)
                    omega
                  rw [Nat.testBit_lt_two_pow hlt]
  | sub n0 a b iha ihb =>
      intro n k ρ v β hty hv hβ
      obtain ⟨ha, hb⟩ : HasTy a (.bitvec n0) ∧ HasTy b (.bitvec n0) := by
        cases hty with
        | sub ha hb => exact ⟨ha, hb⟩
      have hka : k ≤ (encW a k).2.2 := encW_next_ge a k
      have hge : (encW a k).2.2 ≤ (encW b (encW a k).2.2).2.2 := encW_next_ge b (encW a k).2.2
      cases hva : evalWord ρ a with
      | none => simp [evalWord, hva] at hv
      | some va =>
          cases hvb : evalWord ρ b with
          | none => simp [evalWord, hva, hvb] at hv
          | some vb =>
              simp only [evalWord, hva, hvb, Option.some.injEq] at hv
              obtain ⟨τa, hsa, haga, hpa, hba⟩ := iha n0 k ρ va β ha hva hβ
              obtain ⟨τb, hsb, hagb, hpb, hbb⟩ :=
                ihb n0 (encW a k).2.2 ρ vb τa hb hvb haga
              refine ⟨addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                  (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                  (Lit.neg (av (encW b (encW a k).2.2).2.2))
                  (override τb (av (encW b (encW a k).2.2).2.2) false), ?_, ?_, ?_, ?_⟩
              · have hW_a : ∀ m, PrimVar (encW a k).2.2 m →
                    addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                        (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                        (Lit.neg (av (encW b (encW a k).2.2).2.2))
                        (override τb (av (encW b (encW a k).2.2).2.2) false) m = τa m := by
                  intro m hm
                  rw [addGo_agree n0 _ _ _ _ _ m (primVar_mono hm (by omega)),
                    override_ne τb _ false
                      (primVar_ne_av (primVar_mono hm (by omega : (encW a k).2.2
                        ≤ (encW b (encW a k).2.2).2.2)) (by omega))]
                  exact hpb m hm
                have hW_b : ∀ m, PrimVar (encW b (encW a k).2.2).2.2 m →
                    addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                        (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                        (Lit.neg (av (encW b (encW a k).2.2).2.2))
                        (override τb (av (encW b (encW a k).2.2).2.2) false) m = τb m := by
                  intro m hm
                  rw [addGo_agree n0 _ _ _ _ _ m (primVar_mono hm (by omega))]
                  exact override_ne τb _ false (primVar_ne_av hm (by omega))
                have hW_pin : addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                    (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                    (Lit.neg (av (encW b (encW a k).2.2).2.2))
                    (override τb (av (encW b (encW a k).2.2).2.2) false)
                    (av (encW b (encW a k).2.2).2.2) = false := by
                  rw [addGo_agree n0 _ _ _ _ _ _ (primVar_av (by omega))]
                  exact override_same τb _ false
                have hW_add : Sat (addGates n0 ((encW b (encW a k).2.2).2.2 + 1)
                    (encW a k).2.1 (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                    (Lit.neg (av (encW b (encW a k).2.2).2.2)))
                    (addGo n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                      (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                      (Lit.neg (av (encW b (encW a k).2.2).2.2))
                      (override τb (av (encW b (encW a k).2.2).2.2) false)) :=
                  (addGo_facts n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                    (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                    (Lit.neg (av (encW b (encW a k).2.2).2.2))
                    (override τb (av (encW b (encW a k).2.2).2.2) false)
                    (fun j => prim_mono (encW_bits_prim a k j) (by omega))
                    (fun j => prim_not (prim_mono (encW_bits_prim b (encW a k).2.2 j)
                      (by omega)))
                    (prim_not (prim_av (by omega)))).1
                have hsa' := (sat_congr (encW a k).1 _ τa (encW a k).2.2
                    (encW_cnf_prim a k) hW_a).mpr hsa
                have hsb' := (sat_congr (encW b (encW a k).2.2).1 _ τb
                    (encW b (encW a k).2.2).2.2 (encW_cnf_prim b (encW a k).2.2)
                    hW_b).mpr hsb
                simp only [encW]
                exact (sat_append ((encW a k).1 ++ (encW b (encW a k).2.2).1
                    ++ [[Lit.neg (av (encW b (encW a k).2.2).2.2)]])
                    (addGates n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                      (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                      (Lit.neg (av (encW b (encW a k).2.2).2.2))) _).mpr
                  ⟨(sat_append ((encW a k).1 ++ (encW b (encW a k).2.2).1)
                      [[Lit.neg (av (encW b (encW a k).2.2).2.2)]] _).mpr
                    ⟨(sat_append (encW a k).1 (encW b (encW a k).2.2).1 _).mpr
                      ⟨hsa', hsb'⟩,
                     by show CSat [Lit.neg (av (encW b (encW a k).2.2).2.2)] _ ∧ Sat [] _
                        refine ⟨Or.inl ?_, trivial⟩
                        rw [Lit.eval_neg, hW_pin]; rfl⟩,
                   hW_add⟩
              · intro n' x' i'
                rw [addGo_agree n0 _ _ _ _ _ _ (primVar_encWord _ n' x' i'),
                  override_ne τb _ false (even_ne_av (by unfold encWord; omega))]
                exact hagb n' x' i'
              · intro m hm
                rw [addGo_agree n0 _ _ _ _ _ m (primVar_mono hm (by omega)),
                  override_ne τb _ false
                    (primVar_ne_av (primVar_mono hm (by omega : k
                      ≤ (encW b (encW a k).2.2).2.2)) (by omega)),
                  hpb m (primVar_mono hm (by omega)), hpa m hm]
              · have hxa : ∀ j, ((encW a k).2.1 j).eval
                    (override τb (av (encW b (encW a k).2.2).2.2) false) = va.testBit j := by
                  intro j
                  rw [eval_congr _ (override_ne τb _ false
                        (primVar_ne_av (primVar_mono (encW_bits_prim a k j) (by omega))
                          (by omega))),
                    eval_congr _ (hpb _ (encW_bits_prim a k j))]
                  exact hba j
                have hya : ∀ j, (((encW b (encW a k).2.2).2.1 j).not).eval
                    (override τb (av (encW b (encW a k).2.2).2.2) false)
                    = Bool.not (vb.testBit j) := by
                  intro j
                  rw [Lit.eval_not,
                    eval_congr _ (override_ne τb _ false
                      (primVar_ne_av (encW_bits_prim b (encW a k).2.2 j) (by omega)))]
                  rw [hbb j]
                intro i
                simp only [encW]
                by_cases hi : i < n0
                · rw [fin_apply_lt hi]
                  show (addSum ((encW b (encW a k).2.2).2.2 + 1) i).eval _ = v.testBit i
                  rw [(addGo_facts n0 ((encW b (encW a k).2.2).2.2 + 1) (encW a k).2.1
                    (fun j => ((encW b (encW a k).2.2).2.1 j).not)
                    (Lit.neg (av (encW b (encW a k).2.2).2.2))
                    (override τb (av (encW b (encW a k).2.2).2.2) false)
                    (fun j => prim_mono (encW_bits_prim a k j) (by omega))
                    (fun j => prim_not (prim_mono (encW_bits_prim b (encW a k).2.2 j)
                      (by omega)))
                    (prim_not (prim_av (by omega)))).2.1 i hi]
                  have hcv : (Lit.neg (av (encW b (encW a k).2.2).2.2)).eval
                      (override τb (av (encW b (encW a k).2.2).2.2) false) = true := by
                    rw [Lit.eval_neg, override_same]; rfl
                  rw [hcv,
                    show (fun j => ((encW a k).2.1 j).eval
                        (override τb (av (encW b (encW a k).2.2).2.2) false))
                      = (fun j => va.testBit j) from funext hxa,
                    show (fun j => (((encW b (encW a k).2.2).2.1 j).not).eval
                        (override τb (av (encW b (encW a k).2.2).2.2) false))
                      = (fun j => Bool.not (vb.testBit j)) from funext hya,
                    sumb_sub_bit n0 (fun j => va.testBit j) (fun j => vb.testBit j) i hi,
                    bval_testBit va n0, bval_testBit vb n0,
                    Nat.mod_eq_of_lt (evalWord_lt a ha va hva),
                    Nat.mod_eq_of_lt (evalWord_lt b hb vb hvb), ← hv]
                · simp only [fin, hi, ite_false, Lit.eval_pos]
                  rw [addGo_agree n0 _ _ _ _ _ 0 (by show PrimVar _ 0; exact Or.inl rfl),
                    override_ne τb _ false (even_ne_av (by decide)),
                    hpb 0 (by show PrimVar (encW a k).2.2 0; exact Or.inl rfl),
                    hpa 0 (by show PrimVar k 0; exact Or.inl rfl), agree_zero hβ, ← hv]
                  have hlt : (va + 2 ^ n0 - vb) % 2 ^ n0 < 2 ^ i := by
                    have h1 : (va + 2 ^ n0 - vb) % 2 ^ n0 < 2 ^ n0 :=
                      Nat.mod_lt _ (Nat.two_pow_pos n0)
                    have h2 : 2 ^ n0 ≤ 2 ^ i := Nat.pow_le_pow_right (by decide) (by omega)
                    omega
                  rw [Nat.testBit_lt_two_pow hlt]

/-! ### 5.14 The Boolean encoder -/

/-- The Boolean encoder: `(clauses, output literal, next counter)`.
    `tru`/`fls` are pinned variables (both expose the *positive* literal as the
    output, so the clause polarity sets its value); `not` flips the output
    literal in place (no gate); `eq` encodes both operands with `encW`, then an
    XNOR layer feeding an n-ary conjunction gate.  Word terms (no Boolean value)
    get the dummy `([], pos 0, k)`: unreachable under the typing hypothesis. -/
def encB : Term → Nat → Cnf × Lit × Nat
  | .tru, k => ([[Lit.pos (av k)]], Lit.pos (av k), k + 1)
  | .fls, k => ([[Lit.neg (av k)]], Lit.pos (av k), k + 1)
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

/-- **M4 (Boolean encoder, soundness).**  Under a satisfying, `ρ`-agreeing
    assignment the output literal carries the Boolean value of the term. -/
theorem encB_sound (t : Term) :
    ∀ (k : Nat) (ρ : Nat → Nat) (τ : Assignment),
      HasTy t .bool → Agrees τ ρ → Sat (encB t k).1 τ →
      ∀ b, evalBool ρ t = some b → ((encB t k).2.1).eval τ = b := by
  induction t with
  | tru =>
      intro k ρ τ hty hagree hsat b hb
      cases hty
      have hp : τ (av k) = true := by simpa [encB, Sat, CSat] using hsat
      simp only [evalBool, Option.some.injEq] at hb
      simp only [encB, Lit.eval_pos]
      rw [hp, ← hb]
  | fls =>
      intro k ρ τ hty hagree hsat b hb
      cases hty
      have hp : τ (av k) = false := by
        have h : (Lit.neg (av k)).eval τ = true := by
          simpa [encB, Sat, CSat] using hsat
        rw [Lit.eval_neg] at h
        simpa using h
      simp only [evalBool, Option.some.injEq] at hb
      simp only [encB, Lit.eval_pos]
      rw [hp, ← hb]
  | not t ih =>
      intro k ρ τ hty hagree hsat b hb
      cases hty with
      | not hbty =>
          obtain ⟨b', hb', hbeq⟩ := evalBool_not_some hb
          have hout := ih k ρ τ hbty hagree (by simpa only [encB] using hsat) b' hb'
          simp only [encB, Lit.eval_not]
          rw [hout, hbeq]
  | eq n a b _ _ =>
      intro k ρ τ hty hagree hsat b0 hb
      cases hty with
      | eq ha hbty =>
          obtain ⟨va, vb, hva, hvb, hbeq⟩ := evalBool_eq_some hb
          have hge : (encW a k).2.2 ≤ (encW b (encW a k).2.2).2.2 := encW_next_ge b (encW a k).2.2
          have hsp1 : Sat (((encW a k).1 ++ (encW b (encW a k).2.2).1)
                ++ eqGates n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1) τ
              ∧ Sat (andNC (eqLits n ((encW b (encW a k).2.2).2.2))
                    (av (((encW b (encW a k).2.2).2.2) + n))) τ :=
            (sat_append _ _ _).mp (by simpa only [encB] using hsat)
          have hsp2 : Sat ((encW a k).1 ++ (encW b (encW a k).2.2).1) τ
              ∧ Sat (eqGates n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1) τ :=
            (sat_append _ _ _).mp hsp1.1
          have hsp3 : Sat (encW a k).1 τ ∧ Sat (encW b (encW a k).2.2).1 τ :=
            (sat_append _ _ _).mp hsp2.1
          have hbitsA : ∀ i, ((encW a k).2.1 i).eval τ = va.testBit i :=
            encW_sound a n k ρ va τ ha hva hagree hsp3.1
          have hbitsB : ∀ i, ((encW b (encW a k).2.2).2.1 i).eval τ = vb.testBit i :=
            encW_sound b n (encW a k).2.2 ρ vb τ hbty hvb hagree hsp3.2
          have hxn : ∀ j, j < n →
              τ (av (((encW b (encW a k).2.2).2.2) + j))
                = !(Bool.xor (va.testBit j) (vb.testBit j)) := by
            intro j hj
            have h := eqGates_sat n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τ hsp2.2 j hj
            rw [Nat.zero_add] at h
            rw [hbitsA j, hbitsB j] at h
            simpa using h
          have houtval : τ (av (((encW b (encW a k).2.2).2.2) + n))
              = (eqLits n ((encW b (encW a k).2.2).2.2)).all (Lit.eval τ) := by
            have h := (sat_andNC (eqLits n ((encW b (encW a k).2.2).2.2))
              (av (((encW b (encW a k).2.2).2.2) + n)) τ).mp hsp1.2
            exact h
          have hdec := eqLits_all_eq_decide n ((encW b (encW a k).2.2).2.2) va vb τ hxn
            (evalWord_lt a ha va hva) (evalWord_lt b hbty vb hvb)
          simp only [encB, Lit.eval_pos]
          rw [houtval, hdec, ← hbeq]
  | add n0 a b _ _ => intro k ρ τ hty _ _ b0 _; cases hty
  | sub n0 a b _ _ => intro k ρ τ hty _ _ b0 _; cases hty
  | var n0 x => intro k ρ τ hty _ _ b0 _; cases hty
  | const n0 v0 => intro k ρ τ hty _ _ b0 _; cases hty

/-- **M4 (Boolean encoder, completeness).**  If `evalBool ρ t = some b`, any
    `ρ`-agreeing base assignment extends to a satisfying assignment whose output
    literal carries `b`; the extension preserves `PrimVar k` and `Agrees`. -/
theorem encB_complete (t : Term) :
    ∀ (k : Nat) (ρ : Nat → Nat) (b : Bool) (β : Assignment),
      HasTy t .bool → evalBool ρ t = some b → Agrees β ρ →
      ∃ τ, Sat (encB t k).1 τ ∧ Agrees τ ρ ∧ (∀ m, PrimVar k m → τ m = β m)
        ∧ ((encB t k).2.1).eval τ = b := by
  induction t with
  | tru =>
      intro k ρ b β hty hb hβ
      cases hty
      simp only [evalBool, Option.some.injEq] at hb
      refine ⟨override β (av k) true, ?_, ?_, ?_, ?_⟩
      · show CSat [Lit.pos (av k)] (override β (av k) true) ∧ Sat [] _
        exact ⟨Or.inl (by simp), trivial⟩
      · intro n' x' i'
        rw [override_ne β (av k) true (by unfold encWord av; omega)]
        exact hβ n' x' i'
      · intro m hm
        exact override_ne β (av k) true (primVar_ne_av hm (by omega))
      · simp only [encB, Lit.eval_pos]
        rw [override_same, ← hb]
  | fls =>
      intro k ρ b β hty hb hβ
      cases hty
      simp only [evalBool, Option.some.injEq] at hb
      refine ⟨override β (av k) false, ?_, ?_, ?_, ?_⟩
      · show CSat [Lit.neg (av k)] (override β (av k) false) ∧ Sat [] _
        refine ⟨Or.inl ?_, trivial⟩
        rw [Lit.eval_neg, override_same]; rfl
      · intro n' x' i'
        rw [override_ne β (av k) false (by unfold encWord av; omega)]
        exact hβ n' x' i'
      · intro m hm
        exact override_ne β (av k) false (primVar_ne_av hm (by omega))
      · simp only [encB, Lit.eval_pos]
        rw [override_same, ← hb]
  | not t ih =>
      intro k ρ b β hty hb hβ
      cases hty with
      | not hbty =>
          obtain ⟨b', hb', hbeq⟩ := evalBool_not_some hb
          obtain ⟨τ, hsat, hag, hpres, hout⟩ := ih k ρ b' β hbty hb' hβ
          refine ⟨τ, ?_, hag, hpres, ?_⟩
          · simpa only [encB] using hsat
          · simp only [encB, Lit.eval_not]
            rw [hout, hbeq]
  | eq n a b _ _ =>
      intro k ρ b0 β hty hb hβ
      obtain ⟨ha, hbty⟩ : HasTy a (.bitvec n) ∧ HasTy b (.bitvec n) := by
        cases hty with
        | eq ha hb => exact ⟨ha, hb⟩
      obtain ⟨va, vb, hva, hvb, hbeq⟩ := evalBool_eq_some hb
      have hka : k ≤ (encW a k).2.2 := encW_next_ge a k
      have hge : (encW a k).2.2 ≤ (encW b (encW a k).2.2).2.2 :=
        encW_next_ge b (encW a k).2.2
      obtain ⟨τa, hsa, haga, hpa, hba⟩ := encW_complete a n k ρ va β ha hva hβ
      obtain ⟨τb, hsb, hagb, hpb, hbb⟩ :=
        encW_complete b n (encW a k).2.2 ρ vb τa hbty hvb haga
      have hprimA : ∀ j, Prim ((encW b (encW a k).2.2).2.2) ((encW a k).2.1 j) :=
        fun j => prim_mono (encW_bits_prim a k j) (by omega)
      have hprimB : ∀ j, Prim ((encW b (encW a k).2.2).2.2)
          ((encW b (encW a k).2.2).2.1 j) :=
        fun j => encW_bits_prim b (encW a k).2.2 j
      refine ⟨override (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
            (encW b (encW a k).2.2).2.1 τb)
          (av (((encW b (encW a k).2.2).2.2) + n))
          ((eqLits n ((encW b (encW a k).2.2).2.2)).all
            (Lit.eval (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb))), ?_, ?_, ?_, ?_⟩
      · -- satisfaction
        have hτ_eqg : Sat (eqGates n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1)
              (override (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1 τb)
                (av (((encW b (encW a k).2.2).2.2) + n))
                ((eqLits n ((encW b (encW a k).2.2).2.2)).all
                  (Lit.eval (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1 τb)))) :=
          (sat_congr (eqGates n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1) _ _
              (((encW b (encW a k).2.2).2.2) + n)
              (eqGates_primCnf n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1 (fun j => by simpa using hprimA j) (fun j => by simpa using hprimB j))
              (fun m hm => override_ne _ _ _ (primVar_ne_av hm (by omega)))).mpr
            (eqGo_sat n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb (fun j => by simpa using hprimA j) (fun j => by simpa using hprimB j))
        have hsa' : Sat (encW a k).1
            (override (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb)
              (av (((encW b (encW a k).2.2).2.2) + n))
              ((eqLits n ((encW b (encW a k).2.2).2.2)).all
                (Lit.eval (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                  (encW b (encW a k).2.2).2.1 τb)))) :=
          (sat_congr (encW a k).1 _ τa (encW a k).2.2 (encW_cnf_prim a k)
            (fun m hm => by
              rw [override_ne (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1 τb) (av _) _
                  (primVar_ne_av hm (by omega)),
                eqGo_agree n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                  (encW b (encW a k).2.2).2.1 τb m (primVar_mono hm (by omega))]
              exact hpb m hm)).mpr hsa
        have hsb' : Sat (encW b (encW a k).2.2).1
            (override (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb)
              (av (((encW b (encW a k).2.2).2.2) + n))
              ((eqLits n ((encW b (encW a k).2.2).2.2)).all
                (Lit.eval (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                  (encW b (encW a k).2.2).2.1 τb)))) :=
          (sat_congr (encW b (encW a k).2.2).1 _ τb ((encW b (encW a k).2.2).2.2)
            (encW_cnf_prim b (encW a k).2.2)
            (fun m hm => by
              rw [override_ne (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1 τb) (av _) _ (primVar_ne_av hm (by omega))]
              exact eqGo_agree n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1 τb m hm)).mpr hsb
        have hfresh : ∀ l ∈ eqLits n ((encW b (encW a k).2.2).2.2),
            l.var ≠ av (((encW b (encW a k).2.2).2.2) + n) := by
          intro l hl
          obtain ⟨j, hj, rfl⟩ := (eqLits_mem_iff n ((encW b (encW a k).2.2).2.2) l).mp hl
          show av (((encW b (encW a k).2.2).2.2) + j)
            ≠ av (((encW b (encW a k).2.2).2.2) + n)
          unfold av; omega
        have hτ_and : Sat (andNC (eqLits n ((encW b (encW a k).2.2).2.2))
              (av (((encW b (encW a k).2.2).2.2) + n)))
              (override (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1 τb)
                (av (((encW b (encW a k).2.2).2.2) + n))
                ((eqLits n ((encW b (encW a k).2.2).2.2)).all
                  (Lit.eval (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                    (encW b (encW a k).2.2).2.1 τb)))) :=
          andNC_extend (eqLits n ((encW b (encW a k).2.2).2.2))
            (av (((encW b (encW a k).2.2).2.2) + n))
            (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb) hfresh
        simp only [encB]
        exact (sat_append ((encW a k).1 ++ (encW b (encW a k).2.2).1
            ++ eqGates n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1)
            (andNC (eqLits n ((encW b (encW a k).2.2).2.2))
              (av (((encW b (encW a k).2.2).2.2) + n))) _).mpr
          ⟨(sat_append ((encW a k).1 ++ (encW b (encW a k).2.2).1)
              (eqGates n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1) _).mpr
            ⟨(sat_append (encW a k).1 (encW b (encW a k).2.2).1 _).mpr ⟨hsa', hsb'⟩,
             hτ_eqg⟩,
           hτ_and⟩
      · intro n' x' i'
        rw [override_ne (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb) (av _) _ (by unfold encWord av; omega),
          eqGo_agree n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
            (encW b (encW a k).2.2).2.1 τb _ (primVar_encWord _ n' x' i')]
        exact hagb n' x' i'
      · intro m hm
        rw [override_ne (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb) (av _) _ (primVar_ne_av hm (by omega)),
          eqGo_agree n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
            (encW b (encW a k).2.2).2.1 τb m (primVar_mono hm (by omega)),
          hpb m (primVar_mono hm (by omega)), hpa m hm]
      · have hxn : ∀ j, j < n →
            eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
                (encW b (encW a k).2.2).2.1 τb
                (av (((encW b (encW a k).2.2).2.2) + j))
              = !(Bool.xor (va.testBit j) (vb.testBit j)) := by
          intro j hj
          have h := eqGo_val n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
            (encW b (encW a k).2.2).2.1 τb (fun j => by simpa using hprimA j) (fun j => by simpa using hprimB j) j hj
          rw [Nat.zero_add] at h
          rw [eval_congr ((encW a k).2.1 j) (hpb _ (encW_bits_prim a k j)), hba j,
            hbb j] at h
          exact h
        simp only [encB, Lit.eval_pos]
        rw [override_same,
          eqLits_all_eq_decide n ((encW b (encW a k).2.2).2.2) va vb
            (eqGo n 0 ((encW b (encW a k).2.2).2.2) (encW a k).2.1
              (encW b (encW a k).2.2).2.1 τb) hxn
            (evalWord_lt a ha va hva) (evalWord_lt b hbty vb hvb),
          ← hbeq]
  | add n0 a b _ _ => intro k ρ b0 β hty _ _; cases hty
  | sub n0 a b _ _ => intro k ρ b0 β hty _ _; cases hty
  | var n0 x => intro k ρ b0 β hty _ _; cases hty
  | const n0 v0 => intro k ρ b0 β hty _ _; cases hty

/-! ### 5.15 The term-level encoder and the equivalence theorem -/

/-- `blast t` is the clause set of `encB t` with its output literal asserted. -/
def blast (t : Term) : Cnf := (encB t 0).1 ++ [[(encB t 0).2.1]]

/-- **M4, soundness direction.**  A satisfying, `ρ`-agreeing assignment of
    `blast t` forces `t` to evaluate to `true`. -/
theorem blast_sound (t : Term) (ρ : Nat → Nat) (τ : Assignment)
    (hty : HasTy t .bool) (hagree : Agrees τ ρ) (h : Sat (blast t) τ) :
    evalBool ρ t = some true := by
  obtain ⟨b, hb⟩ := evalBool_some t hty
  have hsplit := (sat_append (encB t 0).1 [[(encB t 0).2.1]] τ).mp h
  have hout : ((encB t 0).2.1).eval τ = true := by
    have hh := hsplit.2
    simpa [Sat, CSat] using hh
  have hval := encB_sound t 0 ρ τ hty hagree hsplit.1 b hb
  rw [hb, ← hval, hout]

/-- **M4, completeness direction.**  If `t` evaluates to `true`, `blast t` is
    satisfiable under a `ρ`-agreeing assignment. -/
theorem blast_complete (t : Term) (ρ : Nat → Nat) (hty : HasTy t .bool)
    (h : evalBool ρ t = some true) :
    ∃ τ, Sat (blast t) τ ∧ Agrees τ ρ := by
  obtain ⟨τ, hsat, hag, _, hout⟩ :=
    encB_complete t 0 ρ true (wordAssign ρ) hty h (wordAssign_agree ρ)
  refine ⟨τ, ?_, hag⟩
  unfold blast
  rw [sat_append]
  refine ⟨hsat, ?_⟩
  show CSat [(encB t 0).2.1] τ ∧ Sat [] τ
  refine ⟨Or.inl ?_, trivial⟩
  rw [hout]

/-- **M4 — the term-level equivalence.**  For a well-typed Boolean term, the
    encoder's CNF is satisfiable under a `ρ`-agreeing assignment exactly when the
    term evaluates to `true`.  (`HasTy t .bool` is the typing hypothesis, the
    same one `Tnps.blast_sound` carries; word terms have no Boolean value, so
    the statement is only meaningful for Boolean terms.) -/
theorem blast_equiv (t : Term) (ρ : Nat → Nat) (hty : HasTy t .bool) :
    (∃ τ, Sat (blast t) τ ∧ Agrees τ ρ) ↔ evalBool ρ t = some true :=
  ⟨fun ⟨τ, hsat, hag⟩ => blast_sound t ρ τ hty hag hsat,
   fun h => blast_complete t ρ hty h⟩

/-- Non-vacuity: `eq 2 x x` (with `x` a word variable) is satisfiable. -/
example : ∃ τ : Assignment, Sat (blast (.eq 2 (.var 2 0) (.var 2 0))) τ
    ∧ Agrees τ (fun _ => 0) :=
  (blast_equiv _ _ (HasTy.eq (HasTy.var 0) (HasTy.var 0))).mpr rfl

end G1

/-! ## Axiom audit (standard Lean core axioms only) -/

#print axioms G1.encWord_inj
#print axioms G1.sat_andC
#print axioms G1.sat_xorC
#print axioms G1.sat_xnorC
#print axioms G1.sat_muxC
#print axioms G1.sat_majC
#print axioms G1.extend_andC
#print axioms G1.blastEq_sound
#print axioms G1.blastEq_complete
#print axioms G1.blastEq_equiv
#print axioms G1.addGates_sat
#print axioms G1.addGo_facts
#print axioms G1.blastAdd_sound
#print axioms G1.blastAdd_complete
#print axioms G1.blastSub_sound
#print axioms G1.blastSub_complete
#print axioms G1.eq_sound
#print axioms G1.eq_complete
#print axioms G1.sat_andNC
#print axioms G1.encW_bits_prim
#print axioms G1.encW_sound
#print axioms G1.encW_complete
#print axioms G1.encB_sound
#print axioms G1.encB_complete
#print axioms G1.blast_equiv
