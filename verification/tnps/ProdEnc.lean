/-
  ProdEnc.lean — a faithful model of `src/native/bitblast.rs` (RV.40 / RV.45).

  This file transcribes the production Rust encoder **exactly**: the
  `(name, width)` interning map, the single `next` counter starting at `1`, the
  gate clause emission order, constant folding (constants never become
  variables), the ripple-carry adder, two's-complement subtraction, the XNOR-and
  equality chain, and the final `top.neg()` assertion.

  Structure:
  * `PLit` — a Rust `Lit` (`Var(i32)` / `Const(bool)`), where the signed integer
    literal is a `G1.Lit` (`.pos v` / `.neg v`);
  * `St` — the mutable state: `next : Nat`, interned source bits, and an
    emission-ordered clause list;
  * the gate functions `andL`/`xorL`/`orL`/`xnorL`/`majL` and the ripple-carry
    `addBitsL`, the equality `eqBitsL`, and `bitsL`/`boolLitL` — all returning
    the freshly emitted clauses (in order), the result literal and the updated
    state;
  * `enc : G1.Term → EncodedCNF` with `numVars = next - 1` (the Rust rule).

  The **empirical** half (byte agreement with the committed fixtures) is an
  `#eval` driver at the bottom; it is not a theorem and does not substitute for
  one.  The proven facts are: the structural `enc_det`, `enc_numVars`; the
  gate-level soundness directions `andL_sat`, `xorL_sat`; the completion-proof
  **invariant foundation** — `ExtBelow` (refl/mono/trans/override), `pval_ext`,
  `AgreesWithState` (+ `agreesWithState_init`), and the freshness-control theorem
  `andC_alias_no_extend`; and the **gate completeness** extensions
  `andL_extend`, `xorL_extend`, `orL_extend`, `xnorL_extend` (each with all the
  Rust folding branches `a = b`, `a = ¬b`, constant operands); the
  **state-threading invariants** `*_next_ge`, `*_res_bound`, `*_mentions` and the
  `Sat`-support lemma `sat_ext_below` (`csat_ext`, `andC_vars_below`,
  `xorC_vars_below`); the composed gate `majL_extend` (`majority`) and its
  soundness twin `majL_sat`/`orL_sat`; the **adder semantic correspondence**
  `addBitsL_val` (evaluated sum bits = `G1.sumb`, carry = `G1.carryb`, reusing
  `G1.ripple_step_aux`/`carryb`/`sumb`) together with the **numerical identity**
  `addBitsL_num` (via `G1.ripple_val` and the list↔`bval` bridge `sumFun`); the
  **`majL` state invariants** `majL_next_ge`/`majL_res_bound`/`majL_mentions`;
  the reusable transition contract `TransitionOK` (counter monotone, emitted
  clauses below the new counter, every assignment extends) and its composition
  `transitionOK_append`; and the **assignment extension** of the whole ripple
  fold `addBitsL_transitionOK`/`addBitsL_bounds` and of the equality chain
  `eqBitsL_transitionOK`/`eqBitsL_bounds`/`eqBitsL_extend` (whose `andFold`
  value is the XNOR-and chain).  The structural interning contract `WFState`
  and its history predicate `StateExtends` are defined, with `stateExtends_refl`
  /`_trans`, `wfState_initial`, `agreesWithState_ext`, the lookup-hit lemma
  `bitsL_var_hit`, `lookupVar_some_of_key_mem`, and `WFState`/`StateExtends`
  preservation for every **non-interning** transition (`andL`/`xorL`/`orL`/
  `xnorL`/`majL`, `addBitsL`, `eqBitsL`) via `wfState_mono`.

  The `bitsL` **variable-interning miss** is closed: the explicit witness
  `missAssign` (no `Classical.choice`), the interval lemmas
  (`allocBits_len`/`_get`/`_mem_bounds`/`_nodup`), the key-uniqueness
  bridge `lookupVar_finds`/`vars_flatMap_lt`, and the miss-preservation lemmas
  `stateExtends_missSt`/`wfState_missSt`/`agreesWithState_missSt`.

  The **completion proof is now closed**: the full `bitsL_extend` — with a
  bits-bound conjunct threaded through the induction — covers `var`/`const`/
  `add`/`sub`, reusing `addBitsL_transitionOK`/`_val`/`_num` and
  `eqBitsL_transitionOK`/`_extend`; the `add`/`sub` arithmetic goes through
  `bitsA_bval_len`/`bitsB_bval_len`/`bitsB_bval_neg` (the `bval`↔`BitsEval`
  `zip` bridges) and `sumb_bit`/`bval_sumb`; `BoolLitL_extend` covers
  `tru`/`fls`/`not`/`eq` (the `eq` case via the `andFold_zip_decide` bridge:
  `andFold`→`decide`), and `assertNeg_sat` closes the final assertion.  The two
  headline theorems
  `enc_complete : HasTy t .bool → evalBool ρ t = some false → ∃ τ,
     AgreesWithState (boolLitL t initialSt).2.2 τ ρ ∧ Sat (enc t).clauses τ`
  (countermodel preservation) and `enc_valid : HasTy t .bool →
     (¬ ∃ τ, Sat (enc t).clauses τ) → Valid t` are **proved**, both choice-free
  (`[propext, Quot.sound]`).  The model reproduces both fixtures byte for byte.
  See `research/receipts/rv40-exact-encoder.md` §17.

  (The Rust binary is still not proved to emit these clauses — that is ALE.09;
  byte agreement is empirical evidence, not a refinement proof.)

  Lean 4 core only: no `sorry`, no `admit`, no `axiom`, no `unsafe`, no
  `native_decide`.
-/

import G1
import G2More

namespace ProdEnc

open G1

/-! ## 1. Rust literals and the encoder state -/

/-- A Rust `Lit`: a signed CNF variable (`G1.Lit`) or a Boolean constant. -/
inductive PLit : Type where
  | pv (l : Lit)
  | pc (b : Bool)
deriving DecidableEq, Repr

namespace PLit

/-- `Lit::neg`. -/
def neg : PLit → PLit
  | .pv l => .pv l.not
  | .pc b => .pc (!b)

/-- `Lit::require_var` — only called on non-constant literals. -/
def reqVar : PLit → Lit
  | .pv l => l
  | .pc _ => Lit.pos 0

@[simp] theorem neg_pv (l : Lit) : (PLit.pv l).neg = .pv l.not := rfl
@[simp] theorem neg_pc (b : Bool) : (PLit.pc b).neg = .pc (!b) := rfl

end PLit

/-- The encoder's mutable state.  `vars` is the interning map from `(name, width)`
    to the word-variable's bit literals (Rust `Blaster::vars`), modelled as an
    association list; `next` is the fresh-variable counter (Rust `Blaster::next`,
    starting at `1`).  The emitted clauses are the return value of each function
    (kept in emission order), so the state itself only needs `next` and `vars`. -/
structure St where
  next : Nat
  vars : List ((Nat × Nat) × List Lit)

/-- The initial state: `next = 1`, empty interning map. -/
def initialSt : St := { next := 1, vars := [] }

/-- Look up the interned bits of `(name, width)`. -/
def lookupVar (x n : Nat) : List ((Nat × Nat) × List Lit) → Option (List Lit)
  | [] => none
  | ((x', n'), bits) :: rest => if x' = x ∧ n' = n then some bits else lookupVar x n rest

/-- Allocate `n` fresh variables (bits `0 … n-1`), in order, advancing `next`. -/
def allocBits (s : St) (n : Nat) : List Lit × St :=
  ((List.range n).map (fun i => Lit.pos (s.next + i)), { s with next := s.next + n })

/-! ## 2. Gate layer — transcriptions of `Blaster::{and,xor,xnor,or,majority}`

  Clause shapes and the **order in which they are emitted** follow the Rust
  exactly.  `xnor` is `xor` then negation of the result literal (Rust
  `self.xor(a,b).neg`), so it emits the four XOR clauses and returns the negated
  literal — it is *not* the 4-clause "xnor gate" (`G1.xnorC`), which would differ
  byte-for-byte.  `or` is `and(a.neg, b.neg)` then negation (Rust
  `self.and(a.neg, b.neg).neg`). -/

/-- `Blaster::and`. -/
def andL (a b : PLit) (s : St) : Cnf × PLit × St :=
  if a = b then ([], a, s)
  else if a = b.neg then ([], PLit.pc false, s)
  else
    match a, b with
    | .pc false, _ | _, .pc false => ([], PLit.pc false, s)
    | .pc true, x | x, .pc true => ([], x, s)
    | .pv x, .pv y => (andC x y s.next, PLit.pv (Lit.pos s.next), { s with next := s.next + 1 })

/-- `Blaster::xor`. -/
def xorL (a b : PLit) (s : St) : Cnf × PLit × St :=
  if a = b then ([], PLit.pc false, s)
  else if a = b.neg then ([], PLit.pc true, s)
  else
    match a, b with
    | .pc false, x | x, .pc false => ([], x, s)
    | .pc true, x | x, .pc true => ([], x.neg, s)
    | .pv x, .pv y => (xorC x y s.next, PLit.pv (Lit.pos s.next), { s with next := s.next + 1 })

/-- `Blaster::or` — `and(a.neg, b.neg)` then negation. -/
def orL (a b : PLit) (s : St) : Cnf × PLit × St :=
  let r := andL a.neg b.neg s
  (r.1, r.2.1.neg, r.2.2)

/-- `Blaster::xnor` — `xor(a, b)` then negation. -/
def xnorL (a b : PLit) (s : St) : Cnf × PLit × St :=
  let r := xorL a b s
  (r.1, r.2.1.neg, r.2.2)

/-- `Blaster::majority` — `or(and a b, and c (xor a b))`. -/
def majL (a b c : PLit) (s : St) : Cnf × PLit × St :=
  let r1 := andL a b s
  let r2 := xorL a b r1.2.2
  let r3 := andL c r2.2.1 r2.2.2
  let r4 := orL r1.2.1 r3.2.1 r3.2.2
  (r1.1 ++ r2.1 ++ r3.1 ++ r4.1, r4.2.1, r4.2.2)

/-! ## 3. Ripple-carry adder, equality chain, `bits`, `bool_lit` -/

/-- `Blaster::add_bits`: `s = x ⊕ y ⊕ c`, `c' = majority x y c`, LSB first. -/
def addBitsL : List (PLit × PLit) → PLit → St → Cnf × List PLit × PLit × St
  | [], carry, s => ([], [], carry, s)
  | (x, y) :: rest, carry, s =>
      let r1 := xorL x y s
      let r2 := xorL r1.2.1 carry r1.2.2
      let r3 := majL x y carry r2.2.2
      let rt := addBitsL rest r3.2.1 r3.2.2
      (r1.1 ++ r2.1 ++ r3.1 ++ rt.1, r2.2.1 :: rt.2.1, rt.2.2.1, rt.2.2.2)

/-- `Blaster::eq_bits`: left-to-right XNOR-and accumulation. -/
def eqBitsL : List (PLit × PLit) → PLit → St → Cnf × PLit × St
  | [], acc, s => ([], acc, s)
  | (x, y) :: rest, acc, s =>
      let r1 := xnorL x y s
      let r2 := andL acc r1.2.1 r1.2.2
      let rt := eqBitsL rest r2.2.1 r2.2.2
      (r1.1 ++ r2.1 ++ rt.1, rt.2.1, rt.2.2)

/-- `Blaster::bits`: the bit literals of a word term.  `var`-bits are interned
    on first use; `const` bits are folded constants. -/
def bitsL : Term → St → Cnf × List PLit × St
  | .var n x, s =>
      match lookupVar x n s.vars with
      | some bits => ([], bits.map PLit.pv, s)
      | none =>
          let r := allocBits s n
          let s' := { r.2 with vars := ((x, n), r.1) :: r.2.vars }
          ([], r.1.map PLit.pv, s')
  | .const n v, s => ([], (List.range n).map (fun i => PLit.pc (v.testBit i)), s)
  | .add n a b, s =>
      let r1 := bitsL a s
      let r2 := bitsL b r1.2.2
      let r3 := addBitsL (r1.2.1.zip r2.2.1) (PLit.pc false) r2.2.2
      (r1.1 ++ r2.1 ++ r3.1, r3.2.1, r3.2.2.2)
  | .sub n a b, s =>
      let r1 := bitsL a s
      let r2 := bitsL b r1.2.2
      let r3 := addBitsL (r1.2.1.zip (r2.2.1.map PLit.neg)) (PLit.pc true) r2.2.2
      (r1.1 ++ r2.1 ++ r3.1, r3.2.1, r3.2.2.2)
  | _, s => ([], [], s)

/-- `Blaster::bool_lit`. -/
def boolLitL : Term → St → Cnf × PLit × St
  | .tru, s => ([], PLit.pc true, s)
  | .fls, s => ([], PLit.pc false, s)
  | .not t, s =>
      let r := boolLitL t s
      (r.1, r.2.1.neg, r.2.2)
  | .eq n a b, s =>
      let r1 := bitsL a s
      let r2 := bitsL b r1.2.2
      let r3 := eqBitsL (r1.2.1.zip r2.2.1) (PLit.pc true) r2.2.2
      (r1.1 ++ r2.1 ++ r3.1, r3.2.1, r3.2.2)
  | _, s => ([], PLit.pc false, s)

/-! ## 4. `bitblast` and the encoded CNF (RV.45) -/

/-- The encoder's output: a variable count and a clause list. -/
structure EncodedCNF where
  numVars : Nat
  clauses : List Clause

/-- The final assertion of `¬top` (Rust `match top.neg() { … }`). -/
def assertNeg (top : PLit) : Cnf :=
  match top.neg with
  | .pc false => [[]]
  | .pc true => []
  | .pv l => [[l]]

/-- **`enc P`** — bit-blast `P` and assert its negation.  `numVars = next - 1`
    exactly as in `bitblast.rs`. -/
def enc (P : Term) : EncodedCNF :=
  let r := boolLitL P initialSt
  { numVars := r.2.2.next - 1, clauses := r.1 ++ assertNeg r.2.1 }

/-! ## 5. Canonical DIMACS rendering (matches `Cnf::to_dimacs`) -/

def litToString : Lit → String
  | .pos v => toString v
  | .neg v => "-" ++ toString v

def clauseToString (c : Clause) : String :=
  c.foldl (fun acc l => acc ++ litToString l ++ " ") "" ++ "0\n"

def toDimacs (e : EncodedCNF) : String :=
  "p cnf " ++ toString e.numVars ++ " " ++ toString e.clauses.length ++ "\n"
    ++ e.clauses.foldl (fun acc c => acc ++ clauseToString c) ""

/-! ## 6. Structural theorems -/

/-- Determinism: `enc` is a function, so a given term has a unique encoded CNF. -/
theorem enc_det (t : Term) {c c' : EncodedCNF} (h : enc t = c) (h' : enc t = c') : c = c' :=
  h.symm.trans h'

/-- The reported variable count is the Rust rule `next - 1`. -/
theorem enc_numVars (t : Term) : (enc t).numVars = (boolLitL t initialSt).2.2.next - 1 := rfl

/-! ## 6b. Gate-layer soundness (transcribed `Blaster::and`/`xor`)

  These are the exact truth conditions of the emitted gate clauses: under any
  satisfying assignment the result literal carries `a ∧ b` (resp. `a ⊕ b`).
  They are the soundness half of the two-direction gate correspondence; the
  completeness half (assignment extension) is not yet proved — see the receipt. -/

/-- The Boolean value of a Rust literal under a CNF assignment. -/
def pval (τ : Assignment) : PLit → Bool
  | .pv l => l.eval τ
  | .pc b => b

@[simp] theorem pval_pv (τ : Assignment) (l : Lit) : pval τ (.pv l) = l.eval τ := rfl
@[simp] theorem pval_pc (τ : Assignment) (b : Bool) : pval τ (.pc b) = b := rfl

@[simp] theorem pval_neg (τ : Assignment) (x : PLit) : pval τ x.neg = !(pval τ x) := by
  cases x with
  | pv l => simp [PLit.neg, pval, Lit.eval_not]
  | pc b => cases b <;> simp [PLit.neg, pval]

/-- `Blaster::and` soundness: a satisfying assignment makes the result literal
    carry `a ∧ b`. -/
theorem andL_sat (a b : PLit) (s : St) (τ : Assignment)
    (h : Sat (andL a b s).1 τ) : pval τ (andL a b s).2.1 = (pval τ a && pval τ b) := by
  unfold andL at h ⊢
  by_cases h1 : a = b
  · rw [if_pos h1] at h ⊢; subst h1; simp
  · rw [if_neg h1] at h ⊢
    by_cases h2 : a = b.neg
    · rw [if_pos h2] at h ⊢; subst h2; simp [pval_neg]
    · rw [if_neg h2] at h ⊢
      cases a with
      | pc ba => cases ba <;> (cases b with
        | pc bb => cases bb <;> simp_all [pval]
        | pv y => simp_all [pval])
      | pv x => cases b with
        | pc bb => cases bb <;> simp_all [pval]
        | pv y => exact (sat_andC x y s.next τ).mp h

/-- `Blaster::xor` soundness: a satisfying assignment makes the result literal
    carry `a ⊕ b`. -/
theorem xorL_sat (a b : PLit) (s : St) (τ : Assignment)
    (h : Sat (xorL a b s).1 τ) : pval τ (xorL a b s).2.1 = Bool.xor (pval τ a) (pval τ b) := by
  unfold xorL at h ⊢
  by_cases h1 : a = b
  · rw [if_pos h1] at h ⊢; subst h1; simp [Bool.xor]
  · rw [if_neg h1] at h ⊢
    by_cases h2 : a = b.neg
    · rw [if_pos h2] at h ⊢; subst h2; simp [pval_neg, Bool.xor]
    · rw [if_neg h2] at h ⊢
      cases a with
      | pc ba => cases ba <;> (cases b with
        | pc bb => cases bb <;> simp_all [pval, Bool.xor]
        | pv y => simp_all [pval, Bool.xor])
      | pv x => cases b with
        | pc bb => cases bb <;> simp_all [pval, Bool.xor]
        | pv y => exact (sat_xorC x y s.next τ).mp h

/-! ## 6c. Invariant foundation (RV.49)

  The completion (countermodel-preservation) proof threads a single assignment
  that assigns every variable `< next` and satisfies everything emitted so far.
  The two predicates below are its contract:
  * `ExtBelow k τ' τ` — the extended assignment agrees with the old one on every
    variable `< k` (so old values are preserved when a fresh gate is added);
  * `AgreesWithState s τ ρ` — relative to the **final interned map**, the CNF
    assignment `τ` carries the `i`-th bit of `ρ x` on each interned word bit.

  These are proved below, together with `pval_ext` (values are preserved under
  `ExtBelow`) and `agreesWithState_init`.  The gate-level *completeness* (the
  per-gate extension producing a satisfying assignment) and the lift through
  `addBitsL`/`eqBitsL`/`bitsL`/`boolLitL` to `enc_complete`/`enc_valid` are the
  declared boundary — see the receipt; they are **not** proved here. -/

/-- `ExtBelow k τ' τ`: `τ'` agrees with `τ` on every variable `< k`. -/
def ExtBelow (k : Nat) (τ' τ : Assignment) : Prop := ∀ v, v < k → τ' v = τ v

theorem extBelow_refl (k : Nat) (τ : Assignment) : ExtBelow k τ τ := fun _ _ => rfl

theorem extBelow_mono {k k' : Nat} (h : k' ≤ k) {τ' τ : Assignment}
    (e : ExtBelow k τ' τ) : ExtBelow k' τ' τ :=
  fun v hv => e v (Nat.lt_of_lt_of_le hv h)

theorem extBelow_trans {k : Nat} {τ₁ τ₂ τ₃ : Assignment}
    (h1 : ExtBelow k τ₂ τ₁) (h2 : ExtBelow k τ₃ τ₂) : ExtBelow k τ₃ τ₁ :=
  fun v hv => (h2 v hv).trans (h1 v hv)

/-- Overriding the variable `k` itself preserves agreement below `k`. -/
theorem extBelow_override {k : Nat} (τ : Assignment) (b : Bool) :
    ExtBelow k (override τ k b) τ :=
  fun v hv => override_ne τ k b (by omega)

/-- A literal below `k` evaluates the same under an `ExtBelow k` extension. -/
theorem lit_eval_ext {k : Nat} {τ' τ : Assignment} (h : ExtBelow k τ' τ)
    (l : Lit) (hl : l.var < k) : l.eval τ' = l.eval τ := by
  cases l with
  | pos v => simp only [Lit.eval_pos]; exact h v hl
  | neg v => simp only [Lit.eval_neg]; rw [h v hl]

/-- A Rust literal whose variables are all `< k`. -/
def VarsBelow (k : Nat) : PLit → Prop
  | .pv l => l.var < k
  | .pc _ => True

/-- The value of a below-`k` literal is preserved under an `ExtBelow k`
    extension. -/
theorem pval_ext {k : Nat} {τ' τ : Assignment} (h : ExtBelow k τ' τ)
    (l : PLit) (hl : VarsBelow k l) : pval τ' l = pval τ l := by
  cases l with
  | pc b => rfl
  | pv l => exact lit_eval_ext h l hl

/-- Agreement of a CNF assignment with the term valuation, **relative to the
    state's interning map**: each interned word bit carries the corresponding
    bit of `ρ x`. -/
def AgreesWithState (s : St) (τ : Assignment) (ρ : Nat → Nat) : Prop :=
  ∀ (x w : Nat) (bits : List Lit), lookupVar x w s.vars = some bits →
    ∀ (i : Nat) (l : Lit), bits[i]? = some l → l.eval τ = (ρ x).testBit i

/-- The initial (empty) interning map vacuously agrees with any `ρ`. -/
theorem agreesWithState_init (τ : Assignment) (ρ : Nat → Nat) :
    AgreesWithState initialSt τ ρ := by
  intro x w bits h
  simp [initialSt, lookupVar] at h

/-- **Freshness is load-bearing.**  If the `and` gate's output aliased one of
    its inputs (`v`), then for some valuation no extension preserving the old
    variables (`ExtBelow (v+1)`) can satisfy the gate.  Concretely, with
    `w < v`, `τ v = true`, `τ w = false`, `andC (pos v) (pos w) v` has no
    `ExtBelow (v+1)`-extension — the gate equation would force `true = false`.
    This is why the encoder's `next` counter must be strictly above every
    variable it has emitted. -/
theorem andC_alias_no_extend (v w : Nat) (τ : Assignment)
    (hwv : w < v) (hv : τ v = true) (hw : τ w = false) :
    ¬ ∃ τ' : Assignment, ExtBelow (v + 1) τ' τ ∧ Sat (andC (Lit.pos v) (Lit.pos w) v) τ' := by
  rintro ⟨τ', hext, hsat⟩
  have hv' : τ' v = true := by rw [hext v (by omega)]; exact hv
  have hw' : τ' w = false := by rw [hext w (by omega)]; exact hw
  have heq := (sat_andC (Lit.pos v) (Lit.pos w) v τ').mp hsat
  simp only [Lit.eval_pos] at heq
  rw [hv', hw'] at heq
  simp at heq

/-! ## 6d. Gate completeness — the per-gate extension lemmas (RV.49 cont.)

  For each gate, given that every input variable is below `s.next` (`VarsBelow`),
  there is an assignment `τ'` that agrees with `τ` on every old variable
  (`ExtBelow s.next`) and satisfies the freshly emitted clauses, with the result
  literal carrying the gate's Boolean function.  The folding branches of the
  Rust `and`/`xor` (`a = b`, `a = ¬b`, constant operands) emit nothing and return
  a value that already equals the function — the witness is `τ` itself.  The
  gate branch extends by `override τ s.next (...)` (`extBelow_override`), so the
  extension never disturbs an old variable. -/

/-- `x && x = x`. -/
theorem band_self (x : Bool) : (x && x) = x := by cases x <;> rfl

/-- `!x && x = false`. -/
theorem bnot_and (x : Bool) : (!x && x) = false := by cases x <;> rfl

/-- `VarsBelow` is monotone in the counter. -/
theorem VarsBelow_mono {k k' : Nat} (h : k ≤ k') {a : PLit} (ha : VarsBelow k a) :
    VarsBelow k' a := by
  cases a with
  | pc _ => trivial
  | pv l => exact Nat.lt_of_lt_of_le ha h

/-- Negation preserves `VarsBelow`. -/
theorem VarsBelow_neg {k : Nat} {a : PLit} (h : VarsBelow k a) : VarsBelow k a.neg := by
  cases a with
  | pc b => trivial
  | pv l =>
      show l.not.var < k
      rw [Lit.var_not]
      exact h

/-- **Gate completeness: `and`.**  There is a satisfying extension. -/
theorem andL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (andL a b s).1 τ'
      ∧ pval τ' (andL a b s).2.1 = (pval τ' a && pval τ' b) := by
  unfold andL
  by_cases h1 : a = b
  · rw [if_pos h1]; subst h1
    exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp⟩
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; subst h2
      exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval_pc, pval_neg]⟩
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
        | true => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
      | pv x => cases b with
        | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
        | pv y =>
          have ha' : x.var < s.next := ha
          have hb' : y.var < s.next := hb
          refine ⟨override τ s.next (x.eval τ && y.eval τ), extBelow_override τ _, ?_, ?_⟩
          · rw [sat_andC, override_same, lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']
          · simp only [pval_pv, Lit.eval_pos, override_same]
            rw [lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']

/-- **Gate completeness: `xor`.** -/
theorem xorL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (xorL a b s).1 τ'
      ∧ pval τ' (xorL a b s).2.1 = Bool.xor (pval τ' a) (pval τ' b) := by
  unfold xorL
  by_cases h1 : a = b
  · rw [if_pos h1]; subst h1
    exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; subst h2
      exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval_pc, pval_neg, Bool.xor]⟩
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
        | true => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
      | pv x => cases b with
        | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
        | pv y =>
          have ha' : x.var < s.next := ha
          have hb' : y.var < s.next := hb
          refine ⟨override τ s.next (Bool.xor (x.eval τ) (y.eval τ)), extBelow_override τ _, ?_, ?_⟩
          · rw [sat_xorC, override_same, lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']
          · simp only [pval_pv, Lit.eval_pos, override_same]
            rw [lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']

/-- **Gate completeness: `or`** (`or = and(a.neg,b.neg).neg`, so this is
    `andL_extend` under negation). -/
theorem orL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (orL a b s).1 τ'
      ∧ pval τ' (orL a b s).2.1 = (pval τ' a || pval τ' b) := by
  unfold orL
  obtain ⟨τ', hext, hsat, hval⟩ :=
    andL_extend a.neg b.neg s τ (VarsBelow_neg ha) (VarsBelow_neg hb)
  exact ⟨τ', hext, hsat, by
    rw [pval_neg, hval, pval_neg, pval_neg]
    cases h1 : pval τ' a <;> cases h2 : pval τ' b <;> simp_all⟩

/-- **Gate completeness: `xnor`** (`xnor = xor(a,b).neg`). -/
theorem xnorL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (xnorL a b s).1 τ'
      ∧ pval τ' (xnorL a b s).2.1 = (pval τ' a == pval τ' b) := by
  unfold xnorL
  obtain ⟨τ', hext, hsat, hval⟩ := xorL_extend a b s τ ha hb
  exact ⟨τ', hext, hsat, by
    rw [pval_neg, hval]
    cases h1 : pval τ' a <;> cases h2 : pval τ' b <;> simp_all [Bool.xor]⟩


theorem csat_ext {k : Nat} {τ' τ : Assignment} (h : ExtBelow k τ' τ) :
    ∀ (C : Clause), (∀ l ∈ C, l.var < k) → (CSat C τ ↔ CSat C τ') := by
  intro C
  induction C with
  | nil => intro _; simp [CSat]
  | cons l C ih =>
      intro hC
      have hl : l.var < k := hC l (by simp)
      have hC' : ∀ l' ∈ C, l'.var < k := fun l' hl' => hC l' (by simp [hl'])
      have this := ih hC'
      simp only [CSat]
      constructor
      · rintro (h1 | h2)
        · exact Or.inl (by rw [lit_eval_ext h l hl]; exact h1)
        · exact Or.inr (this.mp h2)
      · rintro (h1 | h2)
        · exact Or.inl (by rw [← lit_eval_ext h l hl]; exact h1)
        · exact Or.inr (this.mpr h2)

theorem sat_ext_below {F : Cnf} {k : Nat} {τ' τ : Assignment} (h : ExtBelow k τ' τ)
    (hb : ∀ C ∈ F, ∀ l ∈ C, l.var < k) : Sat F τ ↔ Sat F τ' := by
  induction F with
  | nil => simp [Sat]
  | cons C F ih =>
      simp only [Sat]
      rw [csat_ext h C (hb C (by simp))]
      rw [ih (fun C' hC' => hb C' (by simp [hC']))]

theorem andC_vars_below {k v : Nat} {x y : Lit} (hx : x.var < k) (hy : y.var < k) (hv : v < k) :
    ∀ C ∈ andC x y v, ∀ l ∈ C, l.var < k := by
  intro C hC l hl
  simp only [andC, List.mem_cons, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl <;>
    (simp only [List.mem_cons, List.not_mem_nil, or_false] at hl
     rcases hl with rfl | rfl | rfl <;>
       (first | simpa using hx | simpa using hy | simpa using hv
              | simpa [Lit.var_not] using hx | simpa [Lit.var_not] using hy))

theorem xorC_vars_below {k v : Nat} {x y : Lit} (hx : x.var < k) (hy : y.var < k) (hv : v < k) :
    ∀ C ∈ xorC x y v, ∀ l ∈ C, l.var < k := by
  intro C hC l hl
  simp only [xorC, List.mem_cons, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl | rfl <;>
    (simp only [List.mem_cons, List.not_mem_nil, or_false] at hl
     rcases hl with rfl | rfl | rfl <;>
       (first | simpa using hx | simpa using hy | simpa using hv
              | simpa [Lit.var_not] using hx | simpa [Lit.var_not] using hy))

theorem andL_next_ge (a b : PLit) (s : St) : s.next ≤ (andL a b s).2.2.next := by
  unfold andL
  by_cases h1 : a = b
  · rw [if_pos h1]; exact Nat.le_refl _
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; exact Nat.le_refl _
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b <;> exact Nat.le_refl _
        | true => cases b with
          | pc bb => cases bb <;> exact Nat.le_refl _
          | pv y => exact Nat.le_refl _
      | pv x => cases b with
        | pc bb => cases bb <;> exact Nat.le_refl _
        | pv y => exact Nat.le_succ s.next

theorem xorL_next_ge (a b : PLit) (s : St) : s.next ≤ (xorL a b s).2.2.next := by
  unfold xorL
  by_cases h1 : a = b
  · rw [if_pos h1]; exact Nat.le_refl _
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; exact Nat.le_refl _
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b <;> exact Nat.le_refl _
        | true => cases b with
          | pc bb => cases bb <;> exact Nat.le_refl _
          | pv y => exact Nat.le_refl _
      | pv x => cases b with
        | pc bb => cases bb <;> exact Nat.le_refl _
        | pv y => exact Nat.le_succ s.next

theorem andL_res_bound (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    VarsBelow (andL a b s).2.2.next (andL a b s).2.1 := by
  unfold andL
  by_cases h1 : a = b
  · rw [if_pos h1]; subst h1; exact ha
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; exact trivial
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b <;> exact trivial
        | true => cases b with
          | pc bb => cases bb <;> exact trivial
          | pv y => exact hb
      | pv x => cases b with
        | pc bb => cases bb with
          | false => exact trivial
          | true => exact ha
        | pv y => exact Nat.lt_succ_self s.next

theorem xorL_res_bound (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    VarsBelow (xorL a b s).2.2.next (xorL a b s).2.1 := by
  unfold xorL
  by_cases h1 : a = b
  · rw [if_pos h1]; exact trivial
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; exact trivial
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b with
          | pc bb => cases bb <;> exact trivial
          | pv y => exact hb
        | true => cases b with
          | pc bb => cases bb <;> exact trivial
          | pv y => exact VarsBelow_neg hb
      | pv x => cases b with
        | pc bb => cases bb with
          | false => exact ha
          | true => exact VarsBelow_neg ha
        | pv y => exact Nat.lt_succ_self s.next

theorem andL_mentions (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∀ C ∈ (andL a b s).1, ∀ l ∈ C, l.var < (andL a b s).2.2.next := by
  unfold andL
  by_cases h1 : a = b
  · rw [if_pos h1]; intro C hC; simp at hC
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; intro C hC; simp at hC
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b <;> (intro C hC; simp at hC)
        | true => cases b with
          | pc bb => cases bb <;> (intro C hC; simp at hC)
          | pv y => intro C hC; simp at hC
      | pv x => cases b with
        | pc bb => cases bb <;> (intro C hC; simp at hC)
        | pv y =>
            have hx0 : x.var < s.next := ha
            have hy0 : y.var < s.next := hb
            intro C hC l hl
            exact andC_vars_below (k := s.next + 1) (v := s.next)
              (Nat.lt_trans hx0 (Nat.lt_succ_self _)) (Nat.lt_trans hy0 (Nat.lt_succ_self _))
              (Nat.lt_succ_self _) C hC l hl

theorem xorL_mentions (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∀ C ∈ (xorL a b s).1, ∀ l ∈ C, l.var < (xorL a b s).2.2.next := by
  unfold xorL
  by_cases h1 : a = b
  · rw [if_pos h1]; intro C hC; simp at hC
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; intro C hC; simp at hC
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b <;> (intro C hC; simp at hC)
        | true => cases b with
          | pc bb => cases bb <;> (intro C hC; simp at hC)
          | pv y => intro C hC; simp at hC
      | pv x => cases b with
        | pc bb => cases bb <;> (intro C hC; simp at hC)
        | pv y =>
            have hx0 : x.var < s.next := ha
            have hy0 : y.var < s.next := hb
            intro C hC l hl
            exact xorC_vars_below (k := s.next + 1) (v := s.next)
              (Nat.lt_trans hx0 (Nat.lt_succ_self _)) (Nat.lt_trans hy0 (Nat.lt_succ_self _))
              (Nat.lt_succ_self _) C hC l hl

theorem orL_next_ge (a b : PLit) (s : St) : s.next ≤ (orL a b s).2.2.next := by
  unfold orL; exact andL_next_ge a.neg b.neg s
theorem xnorL_next_ge (a b : PLit) (s : St) : s.next ≤ (xnorL a b s).2.2.next := by
  unfold xnorL; exact xorL_next_ge a b s
theorem orL_res_bound (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    VarsBelow (orL a b s).2.2.next (orL a b s).2.1 := by
  unfold orL
  exact VarsBelow_neg (andL_res_bound a.neg b.neg s (VarsBelow_neg ha) (VarsBelow_neg hb))
theorem xnorL_res_bound (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    VarsBelow (xnorL a b s).2.2.next (xnorL a b s).2.1 := by
  unfold xnorL; exact VarsBelow_neg (xorL_res_bound a b s ha hb)
theorem orL_mentions (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∀ C ∈ (orL a b s).1, ∀ l ∈ C, l.var < (orL a b s).2.2.next := by
  unfold orL; exact andL_mentions a.neg b.neg s (VarsBelow_neg ha) (VarsBelow_neg hb)
theorem xnorL_mentions (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∀ C ∈ (xnorL a b s).1, ∀ l ∈ C, l.var < (xnorL a b s).2.2.next := by
  unfold xnorL; exact xorL_mentions a b s ha hb


theorem majL_extend (a b c : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) (hc : VarsBelow s.next c) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (majL a b c s).1 τ'
      ∧ pval τ' (majL a b c s).2.1 = G1.majb (pval τ' a) (pval τ' b) (pval τ' c) := by
  unfold majL
  -- stage facts
  obtain ⟨τ1, he1, hs1, hv1⟩ := andL_extend a b s τ ha hb
  have h01 : s.next ≤ (andL a b s).2.2.next := andL_next_ge a b s
  obtain ⟨τ2, he2, hs2, hv2⟩ :=
    xorL_extend a b (andL a b s).2.2 τ1 (VarsBelow_mono h01 ha) (VarsBelow_mono h01 hb)
  have h12 : (andL a b s).2.2.next ≤ (xorL a b (andL a b s).2.2).2.2.next :=
    xorL_next_ge a b (andL a b s).2.2
  have hab1 : VarsBelow (andL a b s).2.2.next (andL a b s).2.1 := andL_res_bound a b s ha hb
  have haxb2 : VarsBelow (xorL a b (andL a b s).2.2).2.2.next (xorL a b (andL a b s).2.2).2.1 :=
    xorL_res_bound a b (andL a b s).2.2 (VarsBelow_mono h01 ha) (VarsBelow_mono h01 hb)
  obtain ⟨τ3, he3, hs3, hv3⟩ :=
    andL_extend c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2 τ2
      (VarsBelow_mono (Nat.le_trans h01 h12) hc) haxb2
  have h23 : (xorL a b (andL a b s).2.2).2.2.next
      ≤ (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next :=
    andL_next_ge c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2
  have hab3 : VarsBelow (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next
      (andL a b s).2.1 :=
    VarsBelow_mono (Nat.le_trans h12 h23) hab1
  have hcab3 : VarsBelow (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next
      (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1 :=
    andL_res_bound c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2
      (VarsBelow_mono (Nat.le_trans h01 h12) hc) haxb2
  obtain ⟨τ4, he4, hs4, hv4⟩ :=
    orL_extend (andL a b s).2.1
      (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1
      (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2 τ3 hab3 hcab3
  -- ExtBelow chains
  have e14 : ExtBelow (andL a b s).2.2.next τ4 τ1 :=
    extBelow_trans he2 (extBelow_trans (extBelow_mono h12 he3) (extBelow_mono (Nat.le_trans h12 h23) he4))
  have e24 : ExtBelow (xorL a b (andL a b s).2.2).2.2.next τ4 τ2 :=
    extBelow_trans he3 (extBelow_mono h23 he4)
  refine ⟨τ4, extBelow_trans he1 (extBelow_mono h01 e14), ?_, ?_⟩
  · -- Sat of concatenated clause lists
    have s1' : Sat (andL a b s).1 τ4 :=
      (sat_ext_below e14 (andL_mentions a b s ha hb)).mp hs1
    have s2' : Sat (xorL a b (andL a b s).2.2).1 τ4 :=
      (sat_ext_below e24 (xorL_mentions a b (andL a b s).2.2 (VarsBelow_mono h01 ha)
        (VarsBelow_mono h01 hb))).mp hs2
    have s3' : Sat (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).1 τ4 :=
      (sat_ext_below he4 (andL_mentions c (xorL a b (andL a b s).2.2).2.1
        (xorL a b (andL a b s).2.2).2.2 (VarsBelow_mono (Nat.le_trans h01 h12) hc) haxb2)).mp hs3
    rw [G1.sat_append, G1.sat_append, G1.sat_append]
    exact ⟨⟨⟨s1', s2'⟩, s3'⟩, hs4⟩
  · -- value
    have vab : pval τ4 (andL a b s).2.1 = (pval τ4 a && pval τ4 b) := by
      rw [pval_ext e14 (andL a b s).2.1 hab1, hv1,
          ← pval_ext e14 a (VarsBelow_mono h01 ha), ← pval_ext e14 b (VarsBelow_mono h01 hb)]
    have vaxb : pval τ4 (xorL a b (andL a b s).2.2).2.1
        = Bool.xor (pval τ4 a) (pval τ4 b) := by
      rw [pval_ext e24 (xorL a b (andL a b s).2.2).2.1 haxb2, hv2,
          ← pval_ext e24 a (VarsBelow_mono (Nat.le_trans h01 h12) ha),
          ← pval_ext e24 b (VarsBelow_mono (Nat.le_trans h01 h12) hb)]
    have vcab : pval τ4 (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1
        = (pval τ4 c && Bool.xor (pval τ4 a) (pval τ4 b)) := by
      rw [pval_ext he4 _ hcab3, hv3,
          ← pval_ext he4 (xorL a b (andL a b s).2.2).2.1 (VarsBelow_mono h23 haxb2), vaxb,
          ← pval_ext he4 c (VarsBelow_mono (Nat.le_trans h01 (Nat.le_trans h12 h23)) hc)]
    rw [hv4, vab, vcab]
    simp only [G1.majb]



theorem orL_sat (a b : PLit) (s : St) (τ : Assignment) (h : Sat (orL a b s).1 τ) :
    pval τ (orL a b s).2.1 = (pval τ a || pval τ b) := by
  unfold orL
  have hv := andL_sat a.neg b.neg s τ h
  rw [pval_neg, hv, pval_neg, pval_neg]
  cases h1 : pval τ a <;> cases h2 : pval τ b <;> simp_all

theorem majL_sat (a b c : PLit) (s : St) (τ : Assignment) (h : Sat (majL a b c s).1 τ) :
    pval τ (majL a b c s).2.1 = G1.majb (pval τ a) (pval τ b) (pval τ c) := by
  unfold majL at h ⊢
  rw [G1.sat_append] at h
  obtain ⟨h123, h4⟩ := h
  rw [G1.sat_append] at h123
  obtain ⟨h12, h3⟩ := h123
  rw [G1.sat_append] at h12
  obtain ⟨h1, h2⟩ := h12
  have v1 := andL_sat a b s τ h1
  have v2 := xorL_sat a b (andL a b s).2.2 τ h2
  have v3 := andL_sat c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2 τ h3
  have v4 := orL_sat (andL a b s).2.1
    (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1
    (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2 τ h4
  rw [v4, v1, v3, v2]
  simp only [G1.majb]

def bitsA (τ : Assignment) : List (PLit × PLit) → Nat → Bool
  | p :: _, 0 => pval τ p.1
  | _ :: rest, i + 1 => bitsA τ rest i
  | [], _ => false
def bitsB (τ : Assignment) : List (PLit × PLit) → Nat → Bool
  | p :: _, 0 => pval τ p.2
  | _ :: rest, i + 1 => bitsB τ rest i
  | [], _ => false

theorem carryb_succ (X Y : Nat → Bool) (c0 : Bool) (i : Nat) :
    carryb (fun j => X (j + 1)) (fun j => Y (j + 1)) (carryb X Y c0 1) i
      = carryb X Y c0 (i + 1) := by
  induction i with
  | zero => rfl
  | succ i ih =>
      show majb (X (i + 1)) (Y (i + 1))
        (carryb (fun j => X (j + 1)) (fun j => Y (j + 1)) (carryb X Y c0 1) i)
        = carryb X Y c0 (i + 1 + 1)
      rw [ih]
      rfl

theorem sumb_succ (X Y : Nat → Bool) (c0 : Bool) (i : Nat) :
    sumb (fun j => X (j + 1)) (fun j => Y (j + 1)) (carryb X Y c0 1) i
      = sumb X Y c0 (i + 1) := by
  unfold sumb
  rw [carryb_succ]

theorem addBitsL_val : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St) (τ : Assignment),
    Sat (addBitsL ps carry s).1 τ →
    (∀ (i : Nat) (l : PLit), (addBitsL ps carry s).2.1[i]? = some l →
        pval τ l = sumb (bitsA τ ps) (bitsB τ ps) (pval τ carry) i)
    ∧ pval τ (addBitsL ps carry s).2.2.1 = carryb (bitsA τ ps) (bitsB τ ps) (pval τ carry) ps.length
  | [], carry, s, τ, h => by
      refine ⟨?_, ?_⟩
      · intro i l hl; simp only [addBitsL, List.getElem?_nil] at hl; exact absurd hl (by simp)
      · simp [addBitsL, carryb]
  | (x, y) :: rest, carry, s, τ, h => by
      simp only [addBitsL] at h ⊢
      rw [G1.sat_append] at h; obtain ⟨h123, h4⟩ := h
      rw [G1.sat_append] at h123; obtain ⟨h12, h3⟩ := h123
      rw [G1.sat_append] at h12; obtain ⟨h1, h2⟩ := h12
      have v1 := xorL_sat x y s τ h1
      have v2 := xorL_sat (xorL x y s).2.1 carry (xorL x y s).2.2 τ h2
      have v3 := majL_sat x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2 τ h3
      obtain ⟨ihs, ihc⟩ :=
        addBitsL_val rest
          (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1
          (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2 τ h4
      have hcarry : pval τ (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1
          = carryb (bitsA τ ((x, y) :: rest)) (bitsB τ ((x, y) :: rest)) (pval τ carry) 1 := by
        rw [v3]; rfl
      have hA : bitsA τ rest = (fun j => bitsA τ ((x, y) :: rest) (j + 1)) := funext (fun j => rfl)
      have hB : bitsB τ rest = (fun j => bitsB τ ((x, y) :: rest) (j + 1)) := funext (fun j => rfl)
      refine ⟨?_, ?_⟩
      · intro i l hl
        cases i with
        | zero =>
            simp only [List.getElem?_cons_zero, Option.some.injEq] at hl
            subst hl
            rw [v2, v1]; rfl
        | succ i =>
            simp only [List.getElem?_cons_succ] at hl
            rw [ihs i l hl, hcarry, hA, hB]
            exact sumb_succ (bitsA τ ((x, y) :: rest)) (bitsB τ ((x, y) :: rest)) (pval τ carry) i
      · rw [ihc, hcarry, hA, hB]
        simp only [carryb_succ, List.length_cons]

/-- The evaluated bits of a list of `PLit`s (out of range = `false`). -/
def sumFun (τ : Assignment) (ss : List PLit) (i : Nat) : Bool :=
  ((ss[i]?).map (pval τ)).getD false

theorem addBitsL_len : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St),
    (addBitsL ps carry s).2.1.length = ps.length
  | [], _, _ => rfl
  | (x, y) :: rest, carry, s => by
      simp only [addBitsL, List.length_cons]
      rw [addBitsL_len rest]

theorem addBitsL_num (ps : List (PLit × PLit)) (carry : PLit) (s : St) (τ : Assignment)
    (h : Sat (addBitsL ps carry s).1 τ) :
    bval (sumFun τ (addBitsL ps carry s).2.1) ps.length
      + b2n (pval τ (addBitsL ps carry s).2.2.1) * 2 ^ ps.length
      = bval (bitsA τ ps) ps.length + bval (bitsB τ ps) ps.length + b2n (pval τ carry) := by
  obtain ⟨ihs, ihc⟩ := addBitsL_val ps carry s τ h
  have hsumfun : ∀ i, i < (addBitsL ps carry s).2.1.length →
      sumFun τ (addBitsL ps carry s).2.1 i = sumb (bitsA τ ps) (bitsB τ ps) (pval τ carry) i := by
    intro i hi
    unfold sumFun
    rw [List.getElem?_eq_getElem hi]
    simp only [Option.map_some, Option.getD_some]
    exact ihs i _ (List.getElem?_eq_getElem hi)
  have hS : bval (sumFun τ (addBitsL ps carry s).2.1) ps.length
      = bval (sumb (bitsA τ ps) (bitsB τ ps) (pval τ carry)) ps.length :=
    bval_ext _ _ ps.length (fun i hi => hsumfun i (by rw [addBitsL_len]; exact hi))
  have hC : pval τ (addBitsL ps carry s).2.2.1 = carryb (bitsA τ ps) (bitsB τ ps) (pval τ carry) ps.length := ihc
  rw [hS, hC]
  exact G1.ripple_val (bitsA τ ps) (bitsB τ ps) (pval τ carry) ps.length


theorem majL_next_ge (a b c : PLit) (s : St) : s.next ≤ (majL a b c s).2.2.next := by
  simp only [majL]
  exact Nat.le_trans (andL_next_ge a b s)
    (Nat.le_trans (xorL_next_ge a b (andL a b s).2.2)
      (Nat.le_trans
        (andL_next_ge c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2)
        (orL_next_ge (andL a b s).2.1
          (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1
          (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2)))

theorem majL_res_bound (a b c : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b)
    (hc : VarsBelow s.next c) :
    VarsBelow (majL a b c s).2.2.next (majL a b c s).2.1 := by
  simp only [majL]
  have h01 : s.next ≤ (andL a b s).2.2.next := andL_next_ge a b s
  have h12 : (andL a b s).2.2.next ≤ (xorL a b (andL a b s).2.2).2.2.next :=
    xorL_next_ge a b (andL a b s).2.2
  have h23 : (xorL a b (andL a b s).2.2).2.2.next
      ≤ (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next :=
    andL_next_ge c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2
  refine orL_res_bound _ _ _ ?_ ?_
  · exact VarsBelow_mono (Nat.le_trans h12 h23) (andL_res_bound a b s ha hb)
  · exact andL_res_bound c _ _ (VarsBelow_mono (Nat.le_trans h01 h12) hc)
      (xorL_res_bound a b (andL a b s).2.2 (VarsBelow_mono h01 ha) (VarsBelow_mono h01 hb))

theorem majL_mentions (a b c : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b)
    (hc : VarsBelow s.next c) :
    ∀ C ∈ (majL a b c s).1, ∀ l ∈ C, l.var < (majL a b c s).2.2.next := by
  simp only [majL]
  have h01 : s.next ≤ (andL a b s).2.2.next := andL_next_ge a b s
  have h12 : (andL a b s).2.2.next ≤ (xorL a b (andL a b s).2.2).2.2.next :=
    xorL_next_ge a b (andL a b s).2.2
  have h23 : (xorL a b (andL a b s).2.2).2.2.next
      ≤ (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next :=
    andL_next_ge c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2
  have h34 : (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next
      ≤ (orL (andL a b s).2.1
          (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1
          (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2).2.2.next :=
    orL_next_ge _ _ _
  have hb1 : VarsBelow (andL a b s).2.2.next (andL a b s).2.1 := andL_res_bound a b s ha hb
  have hb3 : VarsBelow (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2.next
      (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1 :=
    andL_res_bound c _ _ (VarsBelow_mono (Nat.le_trans h01 h12) hc)
      (xorL_res_bound a b (andL a b s).2.2 (VarsBelow_mono h01 ha) (VarsBelow_mono h01 hb))
  have m1 := andL_mentions a b s ha hb
  have m2 := xorL_mentions a b (andL a b s).2.2 (VarsBelow_mono h01 ha) (VarsBelow_mono h01 hb)
  have m3 := andL_mentions c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2
    (VarsBelow_mono (Nat.le_trans h01 h12) hc)
    (xorL_res_bound a b (andL a b s).2.2 (VarsBelow_mono h01 ha) (VarsBelow_mono h01 hb))
  have m4 := orL_mentions (andL a b s).2.1
    (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.1
    (andL c (xorL a b (andL a b s).2.2).2.1 (xorL a b (andL a b s).2.2).2.2).2.2
    (VarsBelow_mono (Nat.le_trans h12 h23) hb1) hb3
  intro C hC l hl
  rcases List.mem_append.mp hC with hC | hC4
  · rcases List.mem_append.mp hC with hC | hC3
    · rcases List.mem_append.mp hC with hC | hC2
      · exact Nat.lt_of_lt_of_le (m1 C hC l hl) (Nat.le_trans h12 (Nat.le_trans h23 h34))
      · exact Nat.lt_of_lt_of_le (m2 C hC2 l hl) (Nat.le_trans h23 h34)
    · exact Nat.lt_of_lt_of_le (m3 C hC3 l hl) h34
  · exact m4 C hC4 l hl

def TransitionOK (s s' : St) (F : Cnf) : Prop :=
  s.next ≤ s'.next ∧
  (∀ C ∈ F, ∀ l ∈ C, l.var < s'.next) ∧
  (∀ τ : Assignment, ∃ τ', ExtBelow s.next τ' τ ∧ Sat F τ')

theorem transitionOK_append {s sm s' : St} {F1 F2 : Cnf}
    (h1 : TransitionOK s sm F1) (h2 : TransitionOK sm s' F2) :
    TransitionOK s s' (F1 ++ F2) := by
  obtain ⟨hge1, hm1, he1⟩ := h1
  obtain ⟨hge2, hm2, he2⟩ := h2
  refine ⟨Nat.le_trans hge1 hge2, ?_, ?_⟩
  · intro C hC l hl
    rcases List.mem_append.mp hC with hC | hC
    · exact Nat.lt_of_lt_of_le (hm1 C hC l hl) hge2
    · exact hm2 C hC l hl
  · intro τ
    obtain ⟨τm, hm, hsat1⟩ := he1 τ
    obtain ⟨τ', h', hsat2⟩ := he2 τm
    have hstep : ExtBelow s.next τ' τm := extBelow_mono hge1 h'
    refine ⟨τ', extBelow_trans hm hstep, ?_⟩
    rw [G1.sat_append]
    exact ⟨(sat_ext_below h' hm1).mp hsat1, hsat2⟩

theorem andL_transitionOK (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    TransitionOK s (andL a b s).2.2 (andL a b s).1 :=
  ⟨andL_next_ge a b s, andL_mentions a b s ha hb, fun τ => by
    obtain ⟨τ', he, hsat, _⟩ := andL_extend a b s τ ha hb
    exact ⟨τ', he, hsat⟩⟩

theorem xorL_transitionOK (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    TransitionOK s (xorL a b s).2.2 (xorL a b s).1 :=
  ⟨xorL_next_ge a b s, xorL_mentions a b s ha hb, fun τ => by
    obtain ⟨τ', he, hsat, _⟩ := xorL_extend a b s τ ha hb
    exact ⟨τ', he, hsat⟩⟩

theorem orL_transitionOK (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    TransitionOK s (orL a b s).2.2 (orL a b s).1 :=
  ⟨orL_next_ge a b s, orL_mentions a b s ha hb, fun τ => by
    obtain ⟨τ', he, hsat, _⟩ := orL_extend a b s τ ha hb
    exact ⟨τ', he, hsat⟩⟩

theorem xnorL_transitionOK (a b : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    TransitionOK s (xnorL a b s).2.2 (xnorL a b s).1 :=
  ⟨xnorL_next_ge a b s, xnorL_mentions a b s ha hb, fun τ => by
    obtain ⟨τ', he, hsat, _⟩ := xnorL_extend a b s τ ha hb
    exact ⟨τ', he, hsat⟩⟩

theorem majL_transitionOK (a b c : PLit) (s : St) (ha : VarsBelow s.next a) (hb : VarsBelow s.next b)
    (hc : VarsBelow s.next c) :
    TransitionOK s (majL a b c s).2.2 (majL a b c s).1 :=
  ⟨majL_next_ge a b c s, majL_mentions a b c s ha hb hc, fun τ => by
    obtain ⟨τ', he, hsat, _⟩ := majL_extend a b c s τ ha hb hc
    exact ⟨τ', he, hsat⟩⟩


theorem addBitsL_next_ge : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St),
    s.next ≤ (addBitsL ps carry s).2.2.2.next
  | [], carry, s => Nat.le_refl s.next
  | (x, y) :: rest, carry, s => by
      simp only [addBitsL]
      exact Nat.le_trans (xorL_next_ge x y s)
        (Nat.le_trans (xorL_next_ge _ _ (xorL x y s).2.2)
          (Nat.le_trans (majL_next_ge _ _ _ _) (addBitsL_next_ge rest _ _)))

theorem addBitsL_transitionOK : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St),
    (∀ p ∈ ps, VarsBelow s.next p.1 ∧ VarsBelow s.next p.2) → VarsBelow s.next carry →
    TransitionOK s (addBitsL ps carry s).2.2.2 (addBitsL ps carry s).1
  | [], carry, s, hps, hc => by
      simp only [addBitsL]
      exact ⟨Nat.le_refl s.next, (by intro C hC; simp at hC), (fun τ => ⟨τ, extBelow_refl _ _, by simp [Sat]⟩)⟩
  | (x, y) :: rest, carry, s, hps, hc => by
      simp only [addBitsL]
      have hx : VarsBelow s.next x := (hps (x, y) (by simp)).1
      have hy : VarsBelow s.next y := (hps (x, y) (by simp)).2
      have h01 : s.next ≤ (xorL x y s).2.2.next := xorL_next_ge x y s
      have h12 : (xorL x y s).2.2.next
          ≤ (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2.next := xorL_next_ge _ _ _
      have h23 : (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2.next
          ≤ (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next :=
        majL_next_ge _ _ _ _
      have t1 := xorL_transitionOK x y s hx hy
      have t2 := xorL_transitionOK (xorL x y s).2.1 carry (xorL x y s).2.2
          (xorL_res_bound x y s hx hy) (VarsBelow_mono h01 hc)
      have t3 := majL_transitionOK x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2
          (VarsBelow_mono (Nat.le_trans h01 h12) hx)
          (VarsBelow_mono (Nat.le_trans h01 h12) hy)
          (VarsBelow_mono (Nat.le_trans h01 h12) hc)
      have hcarry3 : VarsBelow
          (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next
          (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1 :=
        majL_res_bound x y carry _ (VarsBelow_mono (Nat.le_trans h01 h12) hx)
          (VarsBelow_mono (Nat.le_trans h01 h12) hy) (VarsBelow_mono (Nat.le_trans h01 h12) hc)
      have hrest : ∀ p ∈ rest,
          VarsBelow (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next p.1
          ∧ VarsBelow (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next p.2 := by
        intro p hp
        obtain ⟨h1, h2⟩ := hps p (by simp [hp])
        have H : s.next ≤ (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next :=
          Nat.le_trans h01 (Nat.le_trans h12 h23)
        exact ⟨VarsBelow_mono H h1, VarsBelow_mono H h2⟩
      have trt := addBitsL_transitionOK rest
        (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1
        (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2 hrest hcarry3
      exact transitionOK_append (transitionOK_append (transitionOK_append t1 t2) t3) trt

theorem addBitsL_bounds : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St),
    (∀ p ∈ ps, VarsBelow s.next p.1 ∧ VarsBelow s.next p.2) → VarsBelow s.next carry →
    (∀ l ∈ (addBitsL ps carry s).2.1, VarsBelow (addBitsL ps carry s).2.2.2.next l) ∧
    VarsBelow (addBitsL ps carry s).2.2.2.next (addBitsL ps carry s).2.2.1
  | [], carry, s, hps, hc => by
      simp only [addBitsL]
      exact ⟨(by intro l hl; simp at hl), hc⟩
  | (x, y) :: rest, carry, s, hps, hc => by
      simp only [addBitsL]
      have hx : VarsBelow s.next x := (hps (x, y) (by simp)).1
      have hy : VarsBelow s.next y := (hps (x, y) (by simp)).2
      have h01 : s.next ≤ (xorL x y s).2.2.next := xorL_next_ge x y s
      have h12 : (xorL x y s).2.2.next
          ≤ (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2.next := xorL_next_ge _ _ _
      have h23 : (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2.next
          ≤ (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next :=
        majL_next_ge _ _ _ _
      have hrest : ∀ p ∈ rest,
          VarsBelow (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next p.1
          ∧ VarsBelow (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next p.2 := by
        intro p hp
        obtain ⟨h1, h2⟩ := hps p (by simp [hp])
        have H : s.next ≤ (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next :=
          Nat.le_trans h01 (Nat.le_trans h12 h23)
        exact ⟨VarsBelow_mono H h1, VarsBelow_mono H h2⟩
      have hcarry3 : VarsBelow
          (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next
          (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1 :=
        majL_res_bound x y carry _ (VarsBelow_mono (Nat.le_trans h01 h12) hx)
          (VarsBelow_mono (Nat.le_trans h01 h12) hy) (VarsBelow_mono (Nat.le_trans h01 h12) hc)
      obtain ⟨ihs, ihc⟩ := addBitsL_bounds rest
        (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1
        (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2 hrest hcarry3
      have hrt_next : (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2.next
          ≤ (addBitsL rest (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1
              (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2).2.2.2.next :=
        addBitsL_next_ge rest _ _
      have hhead : VarsBelow
          (addBitsL rest (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.1
            (majL x y carry (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.2).2.2).2.2.2.next
          (xorL (xorL x y s).2.1 carry (xorL x y s).2.2).2.1 :=
        VarsBelow_mono (Nat.le_trans h23 hrt_next)
          (xorL_res_bound _ _ _ (xorL_res_bound x y s hx hy) (VarsBelow_mono h01 hc))
      refine ⟨?_, ihc⟩
      intro l hl
      rcases List.mem_cons.mp hl with rfl | hl
      · exact hhead
      · exact ihs l hl

theorem eqBitsL_transitionOK : ∀ (ps : List (PLit × PLit)) (acc : PLit) (s : St),
    (∀ p ∈ ps, VarsBelow s.next p.1 ∧ VarsBelow s.next p.2) → VarsBelow s.next acc →
    TransitionOK s (eqBitsL ps acc s).2.2 (eqBitsL ps acc s).1
  | [], acc, s, hps, hacc => by
      simp only [eqBitsL]
      exact ⟨Nat.le_refl s.next, (by intro C hC; simp at hC), (fun τ => ⟨τ, extBelow_refl _ _, by simp [Sat]⟩)⟩
  | (x, y) :: rest, acc, s, hps, hacc => by
      simp only [eqBitsL]
      have hx : VarsBelow s.next x := (hps (x, y) (by simp)).1
      have hy : VarsBelow s.next y := (hps (x, y) (by simp)).2
      have h01 : s.next ≤ (xnorL x y s).2.2.next := xnorL_next_ge x y s
      have h12 : (xnorL x y s).2.2.next
          ≤ (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next := andL_next_ge _ _ _
      have t1 := xnorL_transitionOK x y s hx hy
      have t2 := andL_transitionOK acc (xnorL x y s).2.1 (xnorL x y s).2.2
          (VarsBelow_mono h01 hacc) (xnorL_res_bound x y s hx hy)
      have hrest : ∀ p ∈ rest,
          VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next p.1
          ∧ VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next p.2 := by
        intro p hp
        obtain ⟨h1, h2⟩ := hps p (by simp [hp])
        have H : s.next ≤ (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next :=
          Nat.le_trans h01 h12
        exact ⟨VarsBelow_mono H h1, VarsBelow_mono H h2⟩
      have hacc2 : VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next
          (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1 :=
        andL_res_bound acc _ _ (VarsBelow_mono h01 hacc) (xnorL_res_bound x y s hx hy)
      have trt := eqBitsL_transitionOK rest
        (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1
        (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2 hrest hacc2
      exact transitionOK_append (transitionOK_append t1 t2) trt

theorem eqBitsL_bounds : ∀ (ps : List (PLit × PLit)) (acc : PLit) (s : St),
    (∀ p ∈ ps, VarsBelow s.next p.1 ∧ VarsBelow s.next p.2) → VarsBelow s.next acc →
    VarsBelow (eqBitsL ps acc s).2.2.next (eqBitsL ps acc s).2.1
  | [], acc, s, hps, hacc => hacc
  | (x, y) :: rest, acc, s, hps, hacc => by
      simp only [eqBitsL]
      have hx : VarsBelow s.next x := (hps (x, y) (by simp)).1
      have hy : VarsBelow s.next y := (hps (x, y) (by simp)).2
      have h01 : s.next ≤ (xnorL x y s).2.2.next := xnorL_next_ge x y s
      have h12 : (xnorL x y s).2.2.next
          ≤ (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next := andL_next_ge _ _ _
      have hrest : ∀ p ∈ rest,
          VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next p.1
          ∧ VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next p.2 := by
        intro p hp
        obtain ⟨h1, h2⟩ := hps p (by simp [hp])
        have H : s.next ≤ (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next :=
          Nat.le_trans h01 h12
        exact ⟨VarsBelow_mono H h1, VarsBelow_mono H h2⟩
      have hacc2 : VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next
          (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1 :=
        andL_res_bound acc _ _ (VarsBelow_mono h01 hacc) (xnorL_res_bound x y s hx hy)
      exact eqBitsL_bounds rest _ _ hrest hacc2


def andFold (τ : Assignment) : List (PLit × PLit) → Bool → Bool
  | [], b => b
  | p :: rest, b => andFold τ rest (b && (pval τ p.1 == pval τ p.2))

theorem eqBitsL_extend : ∀ (ps : List (PLit × PLit)) (acc : PLit) (s : St) (τ : Assignment),
    (∀ p ∈ ps, VarsBelow s.next p.1 ∧ VarsBelow s.next p.2) → VarsBelow s.next acc →
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (eqBitsL ps acc s).1 τ'
      ∧ pval τ' (eqBitsL ps acc s).2.1 = andFold τ' ps (pval τ' acc)
  | [], acc, s, τ, hps, hacc => by
      simp only [eqBitsL]
      exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [andFold]⟩
  | (x, y) :: rest, acc, s, τ, hps, hacc => by
      simp only [eqBitsL]
      have hx : VarsBelow s.next x := (hps (x, y) (by simp)).1
      have hy : VarsBelow s.next y := (hps (x, y) (by simp)).2
      have h01 : s.next ≤ (xnorL x y s).2.2.next := xnorL_next_ge x y s
      have h12 : (xnorL x y s).2.2.next
          ≤ (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next := andL_next_ge _ _ _
      obtain ⟨τ1, e1, s1, v1⟩ := xnorL_extend x y s τ hx hy
      obtain ⟨τ2, e2, s2, v2⟩ := andL_extend acc (xnorL x y s).2.1 (xnorL x y s).2.2 τ1
          (VarsBelow_mono h01 hacc) (xnorL_res_bound x y s hx hy)
      have hrest : ∀ p ∈ rest,
          VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next p.1
          ∧ VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next p.2 := by
        intro p hp
        obtain ⟨h1, h2⟩ := hps p (by simp [hp])
        have H : s.next ≤ (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next :=
          Nat.le_trans h01 h12
        exact ⟨VarsBelow_mono H h1, VarsBelow_mono H h2⟩
      have hacc2 : VarsBelow (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2.next
          (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1 :=
        andL_res_bound acc _ _ (VarsBelow_mono h01 hacc) (xnorL_res_bound x y s hx hy)
      obtain ⟨τ3, e3, s3, v3⟩ := eqBitsL_extend rest
        (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1
        (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.2 τ2 hrest hacc2
      have e12 : ExtBelow s.next τ2 τ := extBelow_trans e1 (extBelow_mono h01 e2)
      have e23 : ExtBelow s.next τ3 τ := extBelow_trans e12 (extBelow_mono (Nat.le_trans h01 h12) e3)
      refine ⟨τ3, e23, ?_, ?_⟩
      · have hτ3τ1 : ExtBelow (xnorL x y s).2.2.next τ3 τ1 :=
          extBelow_trans e2 (extBelow_mono h12 e3)
        have sr1 : Sat (xnorL x y s).1 τ3 :=
          (sat_ext_below hτ3τ1 (xnorL_mentions x y s hx hy)).mp s1
        have sr2 : Sat (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).1 τ3 :=
          (sat_ext_below e3 (andL_mentions acc (xnorL x y s).2.1 (xnorL x y s).2.2
            (VarsBelow_mono h01 hacc) (xnorL_res_bound x y s hx hy))).mp s2
        rw [G1.sat_append, G1.sat_append]
        exact ⟨⟨sr1, sr2⟩, s3⟩
      · have hτ3τ1 : ExtBelow (xnorL x y s).2.2.next τ3 τ1 :=
          extBelow_trans e2 (extBelow_mono h12 e3)
        have hv2' : pval τ3 (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1
            = (pval τ3 acc && pval τ3 (xnorL x y s).2.1) := by
          rw [pval_ext e3 _ hacc2, v2,
            ← pval_ext e3 acc (VarsBelow_mono (Nat.le_trans h01 h12) hacc),
            ← pval_ext e3 (xnorL x y s).2.1 (VarsBelow_mono h12 (xnorL_res_bound x y s hx hy))]
        have hv1' : pval τ3 (xnorL x y s).2.1 = (pval τ3 x == pval τ3 y) := by
          rw [pval_ext hτ3τ1 _ (xnorL_res_bound x y s hx hy), v1,
            ← pval_ext hτ3τ1 x (VarsBelow_mono h01 hx),
            ← pval_ext hτ3τ1 y (VarsBelow_mono h01 hy)]
        have key : pval τ3 (andL acc (xnorL x y s).2.1 (xnorL x y s).2.2).2.1
            = (pval τ3 acc && (pval τ3 x == pval τ3 y)) := by rw [hv2', hv1']
        rw [v3, key]
        rfl

/-- Structural well-formedness of the interning state (no history).  Note:
    `AgreesWithState` alone is *not* enough — an empty vector, or a vector of
    the wrong length, satisfies it vacuously — so the length, range, key and
    bit-distinctness fields below are load-bearing for the `bitsL` interning. -/
def WFState (s : St) : Prop :=
  (1 ≤ s.next)
  ∧ (∀ (x w : Nat) (bits : List Lit), lookupVar x w s.vars = some bits → bits.length = w)
  ∧ (∀ (x w : Nat) (bits : List Lit), lookupVar x w s.vars = some bits →
        ∀ l ∈ bits, 0 < l.var ∧ l.var < s.next)
  ∧ (s.vars.map (fun p => p.1)).Nodup
  ∧ (s.vars.flatMap (fun p => p.2.map Lit.var)).Nodup

/-- `s'` extends `s`: the counter is monotone and every existing mapping is
    unchanged.  History, if any, lives here, never inside `WFState`. -/
def StateExtends (s s' : St) : Prop :=
  s.next ≤ s'.next
  ∧ (∀ (x w : Nat) (bits : List Lit), lookupVar x w s.vars = some bits → lookupVar x w s'.vars = some bits)

theorem stateExtends_refl (s : St) : StateExtends s s :=
  ⟨Nat.le_refl _, fun _ _ _ h => h⟩

theorem stateExtends_trans {s1 s2 s3 : St} (h1 : StateExtends s1 s2) (h2 : StateExtends s2 s3) :
    StateExtends s1 s3 :=
  ⟨Nat.le_trans h1.1 h2.1, fun x w bits h => h2.2 x w bits (h1.2 x w bits h)⟩

theorem wfState_initial : WFState initialSt := by
  refine ⟨by decide, ?_, ?_, ?_, ?_⟩
  · intro x w bits h; simp [initialSt, lookupVar] at h
  · intro x w bits h; simp [initialSt, lookupVar] at h
  · simp [initialSt]
  · simp [initialSt]

/-- Agreement is preserved by any `ExtBelow`-compatible reassignment, provided
    every interned variable is below the counter (`WFState`). -/
theorem agreesWithState_ext {s : St} (hwf : WFState s) {τ' τ : Assignment}
    (h : ExtBelow s.next τ' τ) (hρ : AgreesWithState s τ ρ) : AgreesWithState s τ' ρ := by
  intro x w bits hlk i l hl
  rw [← hρ x w bits hlk i l hl]
  exact lit_eval_ext h l (hwf.2.2.1 x w bits hlk l ((List.mem_iff_getElem?).mpr ⟨i, hl⟩)).2

/-- A successful lookup returns the interned bits, emits nothing and leaves the
    state unchanged. -/
theorem bitsL_var_hit (n x : Nat) (s : St) (bits : List Lit)
    (h : lookupVar x n s.vars = some bits) :
    bitsL (.var n x) s = ([], bits.map PLit.pv, s) := by
  simp only [bitsL, h]

/-- A key present in the map is found by `lookupVar`. -/
theorem lookupVar_some_of_key_mem {x w : Nat} :
    ∀ {vars : List ((Nat × Nat) × List Lit)},
      (x, w) ∈ vars.map (fun p => p.1) → ∃ bits, lookupVar x w vars = some bits
  | [], h => by simp at h
  | ((k, bits) :: rest), h => by
      by_cases hk : k = (x, w)
      · subst hk; exact ⟨bits, by simp [lookupVar]⟩
      · have hrest : (x, w) ∈ rest.map (fun p => p.1) := by
          rcases List.mem_map.mp h with ⟨p, hp, hpk⟩
          rcases List.mem_cons.mp hp with rfl | hp
          · exact absurd hpk hk
          · exact List.mem_map.mpr ⟨p, hp, hpk⟩
        obtain ⟨b, hb⟩ := lookupVar_some_of_key_mem (vars := rest) hrest
        refine ⟨b, ?_⟩
        simp only [lookupVar]
        rw [if_neg]
        · exact hb
        · intro hc
          exact hk (Prod.ext hc.1 hc.2)

theorem wfState_mono {s s' : St} (hwf : WFState s) (hv : s'.vars = s.vars) (hn : s.next ≤ s'.next) :
    WFState s' := by
  obtain ⟨h1, hlen, hrange, hkey, hbit⟩ := hwf
  refine ⟨Nat.le_trans h1 hn, ?_, ?_, ?_, ?_⟩
  · intro x w bits hlk; rw [hv] at hlk; exact hlen x w bits hlk
  · intro x w bits hlk l hl
    rw [hv] at hlk
    obtain ⟨hpos, hlt⟩ := hrange x w bits hlk l hl
    exact ⟨hpos, Nat.lt_of_lt_of_le hlt hn⟩
  · rw [hv]; exact hkey
  · rw [hv]; exact hbit

theorem stateExtends_of_vars_eq {s s' : St} (hv : s'.vars = s.vars) (hn : s.next ≤ s'.next) :
    StateExtends s s' :=
  ⟨hn, fun x w bits h => by rw [hv]; exact h⟩

theorem andL_vars (a b : PLit) (s : St) : (andL a b s).2.2.vars = s.vars := by
  unfold andL
  by_cases h1 : a = b
  · rw [if_pos h1]
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba <;> (cases b with
        | pc bb => cases bb <;> rfl
        | pv y => rfl)
      | pv x => cases b with
        | pc bb => cases bb <;> rfl
        | pv y => rfl

theorem xorL_vars (a b : PLit) (s : St) : (xorL a b s).2.2.vars = s.vars := by
  unfold xorL
  by_cases h1 : a = b
  · rw [if_pos h1]
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba <;> (cases b with
        | pc bb => cases bb <;> rfl
        | pv y => rfl)
      | pv x => cases b with
        | pc bb => cases bb <;> rfl
        | pv y => rfl

theorem orL_vars (a b : PLit) (s : St) : (orL a b s).2.2.vars = s.vars := by
  unfold orL; exact andL_vars a.neg b.neg s
theorem xnorL_vars (a b : PLit) (s : St) : (xnorL a b s).2.2.vars = s.vars := by
  unfold xnorL; exact xorL_vars a b s
theorem majL_vars (a b c : PLit) (s : St) : (majL a b c s).2.2.vars = s.vars := by
  unfold majL
  rw [orL_vars, andL_vars, xorL_vars, andL_vars]

theorem wfState_andL (a b s) (hwf : WFState s) : WFState (andL a b s).2.2 :=
  wfState_mono hwf (andL_vars a b s) (andL_next_ge a b s)
theorem wfState_xorL (a b s) (hwf : WFState s) : WFState (xorL a b s).2.2 :=
  wfState_mono hwf (xorL_vars a b s) (xorL_next_ge a b s)
theorem wfState_orL (a b s) (hwf : WFState s) : WFState (orL a b s).2.2 :=
  wfState_mono hwf (orL_vars a b s) (orL_next_ge a b s)
theorem wfState_xnorL (a b s) (hwf : WFState s) : WFState (xnorL a b s).2.2 :=
  wfState_mono hwf (xnorL_vars a b s) (xnorL_next_ge a b s)
theorem wfState_majL (a b c s) (hwf : WFState s) : WFState (majL a b c s).2.2 :=
  wfState_mono hwf (majL_vars a b c s) (majL_next_ge a b c s)

theorem stateExtends_andL (a b s) : StateExtends s (andL a b s).2.2 :=
  stateExtends_of_vars_eq (andL_vars a b s) (andL_next_ge a b s)
theorem stateExtends_xorL (a b s) : StateExtends s (xorL a b s).2.2 :=
  stateExtends_of_vars_eq (xorL_vars a b s) (xorL_next_ge a b s)
theorem stateExtends_orL (a b s) : StateExtends s (orL a b s).2.2 :=
  stateExtends_of_vars_eq (orL_vars a b s) (orL_next_ge a b s)
theorem stateExtends_xnorL (a b s) : StateExtends s (xnorL a b s).2.2 :=
  stateExtends_of_vars_eq (xnorL_vars a b s) (xnorL_next_ge a b s)
theorem stateExtends_majL (a b c s) : StateExtends s (majL a b c s).2.2 :=
  stateExtends_of_vars_eq (majL_vars a b c s) (majL_next_ge a b c s)

theorem addBitsL_vars : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St),
    (addBitsL ps carry s).2.2.2.vars = s.vars
  | [], _, _ => rfl
  | (x, y) :: rest, carry, s => by
      simp only [addBitsL]
      rw [addBitsL_vars, majL_vars, xorL_vars, xorL_vars]

theorem eqBitsL_vars : ∀ (ps : List (PLit × PLit)) (acc : PLit) (s : St),
    (eqBitsL ps acc s).2.2.vars = s.vars
  | [], _, _ => rfl
  | (x, y) :: rest, acc, s => by
      simp only [eqBitsL]
      rw [eqBitsL_vars, andL_vars, xnorL_vars]

theorem eqBitsL_next_ge : ∀ (ps : List (PLit × PLit)) (acc : PLit) (s : St),
    s.next ≤ (eqBitsL ps acc s).2.2.next
  | [], _, s => Nat.le_refl s.next
  | (x, y) :: rest, acc, s => by
      simp only [eqBitsL]
      exact Nat.le_trans (xnorL_next_ge x y s)
        (Nat.le_trans (andL_next_ge acc _ _) (eqBitsL_next_ge rest _ _))

theorem wfState_addBitsL (ps : List (PLit × PLit)) (carry : PLit) (s : St) (hwf : WFState s) :
    WFState (addBitsL ps carry s).2.2.2 :=
  wfState_mono hwf (addBitsL_vars ps carry s) (addBitsL_next_ge ps carry s)

theorem wfState_eqBitsL (ps : List (PLit × PLit)) (acc : PLit) (s : St) (hwf : WFState s) :
    WFState (eqBitsL ps acc s).2.2 :=
  wfState_mono hwf (eqBitsL_vars ps acc s) (eqBitsL_next_ge ps acc s)

theorem stateExtends_addBitsL (ps : List (PLit × PLit)) (carry : PLit) (s : St) :
    StateExtends s (addBitsL ps carry s).2.2.2 :=
  stateExtends_of_vars_eq (addBitsL_vars ps carry s) (addBitsL_next_ge ps carry s)

theorem stateExtends_eqBitsL (ps : List (PLit × PLit)) (acc : PLit) (s : St) :
    StateExtends s (eqBitsL ps acc s).2.2 :=
  stateExtends_of_vars_eq (eqBitsL_vars ps acc s) (eqBitsL_next_ge ps acc s)

def missAssign (k w x : Nat) (ρ : Nat → Nat) (τ : Assignment) : Assignment :=
  fun v => if k ≤ v ∧ v < k + w then (ρ x).testBit (v - k) else τ v

theorem missAssign_ext (k w x : Nat) (ρ : Nat → Nat) (τ : Assignment) :
    ExtBelow k (missAssign k w x ρ τ) τ := by
  intro v hv
  unfold missAssign
  rw [if_neg]
  intro hc; omega

theorem missAssign_val (k w x : Nat) (ρ : Nat → Nat) (τ : Assignment) (i : Nat) (hi : i < w) :
    missAssign k w x ρ τ (k + i) = (ρ x).testBit i := by
  unfold missAssign
  rw [if_pos (show k ≤ k + i ∧ k + i < k + w from ⟨Nat.le_add_right k i, by omega⟩)]
  congr 1
  omega

def missSt (s : St) (x w : Nat) : St :=
  { next := s.next + w, vars := ((x, w), (allocBits s w).1) :: s.vars }

theorem allocBits_len (s : St) (w : Nat) : (allocBits s w).1.length = w := by
  simp only [allocBits, List.length_map, List.length_range]

theorem allocBits_get (s : St) (w i : Nat) (hi : i < w) :
    (allocBits s w).1[i]? = some (Lit.pos (s.next + i)) := by
  simp only [allocBits, List.getElem?_map, List.getElem?_range hi, Option.map_some]

theorem allocBits_mem_bounds (s : St) (w : Nat) (l : Lit) (hl : l ∈ (allocBits s w).1) :
    s.next ≤ l.var ∧ l.var < s.next + w := by
  rw [List.mem_iff_getElem?] at hl
  obtain ⟨i, hi⟩ := hl
  have hiw : i < w := by
    obtain ⟨hl', _⟩ := List.getElem?_eq_some_iff.mp hi
    rwa [allocBits_len] at hl'
  rw [allocBits_get s w i hiw] at hi
  rw [Option.some.injEq] at hi
  subst hi
  refine ⟨?_, ?_⟩ <;> (simp only [Lit.var]; omega)

/-- `(range w).map (·+k)` has pairwise-distinct entries, proved without the
    classical choice that the core `List.nodup_range` carries. -/
theorem rangeMap_pairwise (k : Nat) :
    ∀ w, ((List.range w).map (fun i => k + i)).Pairwise (· ≠ ·)
  | 0 => by simp
  | w + 1 => by
      rw [List.range_succ, List.map_append, List.pairwise_append]
      refine ⟨rangeMap_pairwise k w, by simp, ?_⟩
      intro a ha b hb
      rw [List.mem_map] at ha
      obtain ⟨i, hi, rfl⟩ := ha
      rw [List.mem_range] at hi
      simp only [List.map_cons, List.map_nil, List.mem_cons, List.not_mem_nil, or_false] at hb
      subst hb
      omega

theorem allocBits_nodup (s : St) (w : Nat) : ((allocBits s w).1.map Lit.var).Nodup := by
  simp only [allocBits, List.map_map]
  exact rangeMap_pairwise s.next w

theorem lookupVar_cons_self (x w : Nat) (bits : List Lit) (rest : List ((Nat × Nat) × List Lit)) :
    lookupVar x w (((x, w), bits) :: rest) = some bits := by
  simp [lookupVar]

theorem lookupVar_cons_other (x w y u : Nat) (bits : List Lit) (rest : List ((Nat × Nat) × List Lit))
    (h : ¬(y = x ∧ u = w)) : lookupVar x w (((y, u), bits) :: rest) = lookupVar x w rest := by
  simp only [lookupVar, if_neg h]

theorem lookupVar_finds {vars : List ((Nat × Nat) × List Lit)}
    (hnd : (vars.map (fun p => p.1)).Nodup) :
    ∀ {k : Nat × Nat} {bits : List Lit}, (k, bits) ∈ vars → lookupVar k.1 k.2 vars = some bits := by
  induction vars with
  | nil => intro k bits hm; simp at hm
  | cons q rest ih =>
      intro k bits hm
      obtain ⟨qk, qb⟩ := q
      rw [List.mem_cons] at hm
      simp only [List.map_cons, List.nodup_cons] at hnd
      obtain ⟨hqnotin, hndrest⟩ := hnd
      rcases hm with heq | hm
      · rw [Prod.mk.injEq] at heq; obtain ⟨hk, hbits⟩ := heq
        rw [hk, hbits]
        exact lookupVar_cons_self qk.1 qk.2 qb rest
      · have hne : ¬(qk.1 = k.1 ∧ qk.2 = k.2) := by
          intro hc
          have hqk : qk = k := Prod.ext hc.1 hc.2
          apply hqnotin
          rw [hqk]
          exact List.mem_map.mpr ⟨(k, bits), hm, rfl⟩
        rw [lookupVar_cons_other k.1 k.2 qk.1 qk.2 qb rest hne]
        exact ih hndrest hm

theorem vars_flatMap_lt {s : St} (hwf : WFState s) :
    ∀ v ∈ s.vars.flatMap (fun p => p.2.map Lit.var), v < s.next := by
  intro v hv
  rw [List.mem_flatMap] at hv
  obtain ⟨p, hp, hv⟩ := hv
  rw [List.mem_map] at hv
  obtain ⟨l, hl, rfl⟩ := hv
  obtain ⟨k, bits⟩ := p
  have hfinds : lookupVar k.1 k.2 s.vars = some bits := lookupVar_finds hwf.2.2.2.1 hp
  exact (hwf.2.2.1 k.1 k.2 bits hfinds l hl).2

theorem lookupVar_missSt_new (s : St) (x w : Nat) :
    lookupVar x w (missSt s x w).vars = some (allocBits s w).1 := by
  simp only [missSt]; exact lookupVar_cons_self x w _ _

theorem lookupVar_missSt_old (s : St) (x w y u : Nat) (b : List Lit)
    (hmiss : lookupVar x w s.vars = none) (hb : lookupVar y u s.vars = some b) :
    lookupVar y u (missSt s x w).vars = some b := by
  simp only [missSt]
  rw [lookupVar_cons_other]
  · exact hb
  · intro hc
    obtain ⟨hxy, hwu⟩ := hc
    rw [← hxy, ← hwu] at hb
    rw [hb] at hmiss; simp at hmiss

theorem stateExtends_missSt (s : St) (x w : Nat) (hmiss : lookupVar x w s.vars = none) :
    StateExtends s (missSt s x w) :=
  ⟨by simp only [missSt]; omega,
   fun y u bits hb => lookupVar_missSt_old s x w y u bits hmiss hb⟩

theorem wfState_missSt {s : St} (x w : Nat) (hwf : WFState s) (hmiss : lookupVar x w s.vars = none) :
    WFState (missSt s x w) := by
  have hwfkeep := hwf
  obtain ⟨h1, hlen, hrange, hkey, hbit⟩ := hwf
  have hkeyAbsent : (x, w) ∉ s.vars.map (fun p => p.1) := by
    intro hmem
    obtain ⟨b, hb⟩ := lookupVar_some_of_key_mem hmem
    rw [hb] at hmiss; simp at hmiss
  refine ⟨by simp only [missSt]; omega, ?_, ?_, ?_, ?_⟩
  · intro y u bits hlk
    simp only [missSt] at hlk ⊢
    by_cases hxy : y = x ∧ u = w
    · obtain ⟨hy, hu⟩ := hxy
      rw [hy, hu] at hlk
      rw [lookupVar_cons_self] at hlk
      rw [Option.some.injEq] at hlk
      rw [← hlk, allocBits_len]
      exact hu.symm
    · rw [lookupVar_cons_other] at hlk
      · exact hlen y u bits hlk
      · intro hc; exact hxy ⟨hc.1.symm, hc.2.symm⟩
  · intro y u bits hlk l hl
    simp only [missSt] at hlk ⊢
    by_cases hxy : y = x ∧ u = w
    · obtain ⟨hy, hu⟩ := hxy
      rw [hy, hu] at hlk
      rw [lookupVar_cons_self] at hlk
      rw [Option.some.injEq] at hlk
      rw [← hlk] at hl
      obtain ⟨hge, hlt⟩ := allocBits_mem_bounds s w l hl
      exact ⟨by omega, hlt⟩
    · rw [lookupVar_cons_other] at hlk
      · obtain ⟨hp, hlt⟩ := hrange y u bits hlk l hl
        exact ⟨hp, Nat.lt_of_lt_of_le hlt (by omega)⟩
      · intro hc; exact hxy ⟨hc.1.symm, hc.2.symm⟩
  · simp only [missSt, List.map_cons]
    exact List.nodup_cons.mpr ⟨hkeyAbsent, hkey⟩
  · simp only [missSt, List.flatMap_cons]
    rw [List.nodup_append]
    refine ⟨allocBits_nodup s w, hbit, ?_⟩
    intro a ha b hb hab
    have hage : s.next ≤ a := by
      rw [List.mem_map] at ha; obtain ⟨l, hl, rfl⟩ := ha
      exact (allocBits_mem_bounds s w l hl).1
    have hblt : b < s.next := vars_flatMap_lt hwfkeep b hb
    omega

theorem agreesWithState_missSt {s : St} {x w : Nat} (hwf : WFState s)
    (hmiss : lookupVar x w s.vars = none) {τ : Assignment} {ρ : Nat → Nat}
    (hρ : AgreesWithState s τ ρ) :
    AgreesWithState (missSt s x w) (missAssign s.next w x ρ τ) ρ := by
  intro y u bits hlk i l hl
  simp only [missSt] at hlk
  by_cases hxy : y = x ∧ u = w
  · obtain ⟨hy, hu⟩ := hxy
    rw [hy, hu] at hlk
    rw [lookupVar_cons_self] at hlk
    rw [Option.some.injEq] at hlk
    rw [← hlk] at hl
    have hiw : i < w := by
      obtain ⟨hl', _⟩ := List.getElem?_eq_some_iff.mp hl
      rwa [allocBits_len] at hl'
    rw [allocBits_get s w i hiw] at hl
    rw [Option.some.injEq] at hl
    rw [← hl, Lit.eval_pos, missAssign_val s.next w x ρ τ i hiw, hy]
  · rw [lookupVar_cons_other] at hlk
    · have hlt : l.var < s.next :=
        (hwf.2.2.1 y u bits hlk l ((List.mem_iff_getElem?).mpr ⟨i, hl⟩)).2
      have hev : l.eval (missAssign s.next w x ρ τ) = l.eval τ :=
        lit_eval_ext (missAssign_ext s.next w x ρ τ) l hlt
      exact hev.trans (hρ y u bits hlk i l hl)
    · intro hc; exact hxy ⟨hc.1.symm, hc.2.symm⟩

def BitsEval (τ : Assignment) (bs : List PLit) (n v : Nat) : Prop :=
  bs.length = n ∧ ∀ i, i < n → ∀ l, bs[i]? = some l → pval τ l = v.testBit i

theorem testBit_mod (v n i : Nat) (hi : i < n) : (v % 2 ^ n).testBit i = v.testBit i := by
  rw [Nat.testBit_mod_two_pow]; simp [hi]

theorem bitsL_var_miss (n x : Nat) (s : St) (h : lookupVar x n s.vars = none) :
    bitsL (G1.Term.var n x) s = ([], (allocBits s n).1.map PLit.pv, missSt s x n) := by
  simp only [bitsL, h]; rfl

theorem bitsL_var_extend (n x : Nat) (ρ : Nat → Nat) (s : St) (τ : Assignment)
    (hwf : WFState s) (hρ : AgreesWithState s τ ρ) :
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (bitsL (G1.Term.var n x) s).1 τ'
      ∧ WFState (bitsL (G1.Term.var n x) s).2.2 ∧ StateExtends s (bitsL (G1.Term.var n x) s).2.2
      ∧ AgreesWithState (bitsL (G1.Term.var n x) s).2.2 τ' ρ
      ∧ BitsEval τ' (bitsL (G1.Term.var n x) s).2.1 n (ρ x % 2 ^ n) := by
  cases hlk : lookupVar x n s.vars with
  | none =>
      refine ⟨missAssign s.next n x ρ τ, missAssign_ext s.next n x ρ τ, ?_, ?_, ?_, ?_, ?_⟩
      · rw [bitsL_var_miss n x s hlk]; simp [Sat]
      · rw [bitsL_var_miss n x s hlk]; exact wfState_missSt x n hwf hlk
      · rw [bitsL_var_miss n x s hlk]; exact stateExtends_missSt s x n hlk
      · rw [bitsL_var_miss n x s hlk]; exact agreesWithState_missSt hwf hlk hρ
      · rw [bitsL_var_miss n x s hlk]
        refine ⟨by simp only [List.length_map, allocBits_len], ?_⟩
        intro i hi l hl
        rw [List.getElem?_map, Option.map_eq_some_iff] at hl
        obtain ⟨b, hb, hbl⟩ := hl
        rw [allocBits_get s n i hi, Option.some.injEq] at hb
        rw [← hbl, ← hb]
        simp only [pval_pv, Lit.eval_pos, missAssign_val s.next n x ρ τ i hi, testBit_mod (ρ x) n i hi]
  | some bits =>
      refine ⟨τ, extBelow_refl _ _, ?_, ?_, ?_, ?_, ?_⟩
      · rw [bitsL_var_hit n x s bits hlk]; simp [Sat]
      · rw [bitsL_var_hit n x s bits hlk]; exact hwf
      · rw [bitsL_var_hit n x s bits hlk]; exact stateExtends_refl s
      · rw [bitsL_var_hit n x s bits hlk]; exact hρ
      · rw [bitsL_var_hit n x s bits hlk]
        refine ⟨by rw [List.length_map]; exact hwf.2.1 x n bits hlk, ?_⟩
        intro i hi l hl
        rw [List.getElem?_map, Option.map_eq_some_iff] at hl
        obtain ⟨b, hb, hbl⟩ := hl
        rw [← hbl]
        simp only [pval_pv]
        rw [hρ x n bits hlk i b hb, testBit_mod (ρ x) n i hi]

theorem bitsL_const_extend (n v0 : Nat) (ρ : Nat → Nat) (s : St) (τ : Assignment)
    (hwf : WFState s) (hρ : AgreesWithState s τ ρ) :
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (bitsL (G1.Term.const n v0) s).1 τ'
      ∧ WFState (bitsL (G1.Term.const n v0) s).2.2 ∧ StateExtends s (bitsL (G1.Term.const n v0) s).2.2
      ∧ AgreesWithState (bitsL (G1.Term.const n v0) s).2.2 τ' ρ
      ∧ BitsEval τ' (bitsL (G1.Term.const n v0) s).2.1 n (v0 % 2 ^ n) := by
  refine ⟨τ, extBelow_refl _ _, by simp [bitsL, Sat], ?_, ?_, ?_, ?_⟩
  · simp only [bitsL]; exact hwf
  · simp only [bitsL]; exact stateExtends_refl s
  · simp only [bitsL]; exact hρ
  · simp only [bitsL]
    refine ⟨by simp only [List.length_map, List.length_range], ?_⟩
    intro i hi l hl
    rw [List.getElem?_map, Option.map_eq_some_iff] at hl
    obtain ⟨b, hb, hbl⟩ := hl
    rw [List.getElem?_range hi, Option.some.injEq] at hb
    rw [← hbl, ← hb]
    simp only [pval_pc, testBit_mod v0 n i hi]

theorem bitsA_getElem? (τ : Assignment) : ∀ (ps : List (PLit × PLit)) (i : Nat),
    bitsA τ ps i = ((ps[i]?).map (fun p => pval τ p.1)).getD false
  | [], i => by simp [bitsA]
  | p :: rest, 0 => by simp [bitsA]
  | p :: rest, i + 1 => by
      simp only [bitsA, List.getElem?_cons_succ]
      exact bitsA_getElem? τ rest i

theorem bitsB_getElem? (τ : Assignment) : ∀ (ps : List (PLit × PLit)) (i : Nat),
    bitsB τ ps i = ((ps[i]?).map (fun p => pval τ p.2)).getD false
  | [], i => by simp [bitsB]
  | p :: rest, 0 => by simp [bitsB]
  | p :: rest, i + 1 => by
      simp only [bitsB, List.getElem?_cons_succ]
      exact bitsB_getElem? τ rest i

theorem bitsA_zip (τ : Assignment) : ∀ (l1 l2 : List PLit) (i : Nat), i < l2.length →
    bitsA τ (l1.zip l2) i = ((l1[i]?).map (pval τ)).getD false
  | [], l2, i, hi => by simp [bitsA]
  | a :: as, [], i, hi => by simp at hi
  | a :: as, b :: bs, 0, hi => by simp [bitsA]
  | a :: as, b :: bs, i + 1, hi => by
      simp only [bitsA, List.zip_cons_cons, List.getElem?_cons_succ]
      exact bitsA_zip τ as bs i (by simpa using hi)

theorem bitsB_zip (τ : Assignment) : ∀ (l1 l2 : List PLit) (i : Nat), i < l1.length →
    bitsB τ (l1.zip l2) i = ((l2[i]?).map (pval τ)).getD false
  | [], l2, i, hi => by simp at hi
  | a :: as, [], i, hi => by simp [bitsB]
  | a :: as, b :: bs, 0, hi => by simp [bitsB]
  | a :: as, b :: bs, i + 1, hi => by
      simp only [bitsB, List.zip_cons_cons, List.getElem?_cons_succ]
      exact bitsB_zip τ as bs i (by simpa using hi)

theorem BitsEval_ext {τ' τ : Assignment} {bs : List PLit} {n v k : Nat}
    (h : BitsEval τ bs n v) (hb : ∀ l ∈ bs, VarsBelow k l) (e : ExtBelow k τ' τ) :
    BitsEval τ' bs n v :=
  ⟨h.1, fun i hi l hl => by
    rw [pval_ext e l (hb l ((List.mem_iff_getElem?).mpr ⟨i, hl⟩))]
    exact h.2 i hi l hl⟩

theorem bitsA_bval {τ : Assignment} {l1 l2 : List PLit} {n va vb : Nat}
    (h1 : BitsEval τ l1 n va) (h2 : BitsEval τ l2 n vb) :
    bval (bitsA τ (l1.zip l2)) n = va % 2 ^ n := by
  apply bval_testBits n va
  intro i hi
  have hi1 : i < l1.length := by rw [h1.1]; exact hi
  have hi2 : i < l2.length := by rw [h2.1]; exact hi
  rw [bitsA_zip τ l1 l2 i hi2, List.getElem?_eq_getElem hi1, Option.map_some, Option.getD_some]
  exact h1.2 i hi _ (List.getElem?_eq_getElem hi1)

theorem bitsB_bval {τ : Assignment} {l1 l2 : List PLit} {n va vb : Nat}
    (h1 : BitsEval τ l1 n va) (h2 : BitsEval τ l2 n vb) :
    bval (bitsB τ (l1.zip l2)) n = vb % 2 ^ n := by
  apply bval_testBits n vb
  intro i hi
  have hi1 : i < l1.length := by rw [h1.1]; exact hi
  have hi2 : i < l2.length := by rw [h2.1]; exact hi
  rw [bitsB_zip τ l1 l2 i hi1, List.getElem?_eq_getElem hi2, Option.map_some, Option.getD_some]
  exact h2.2 i hi _ (List.getElem?_eq_getElem hi2)

theorem bitsL_var_bits_bound (n x : Nat) (s : St) (hwf : WFState s) :
    ∀ l ∈ (bitsL (G1.Term.var n x) s).2.1, VarsBelow (bitsL (G1.Term.var n x) s).2.2.next l := by
  cases hlk : lookupVar x n s.vars with
  | none =>
      rw [bitsL_var_miss n x s hlk]
      intro l hl
      rw [List.mem_map] at hl
      obtain ⟨b, hb, rfl⟩ := hl
      show b.var < s.next + n
      exact (allocBits_mem_bounds s n b hb).2
  | some bits =>
      rw [bitsL_var_hit n x s bits hlk]
      intro l hl
      rw [List.mem_map] at hl
      obtain ⟨b, hb, rfl⟩ := hl
      exact (hwf.2.2.1 x n bits hlk b hb).2

theorem bitsL_var_clause_support (n x : Nat) (s : St) :
    ∀ C ∈ (bitsL (G1.Term.var n x) s).1, ∀ l ∈ C, l.var < (bitsL (G1.Term.var n x) s).2.2.next := by
  cases hlk : lookupVar x n s.vars with
  | none => rw [bitsL_var_miss n x s hlk]; intro C hC; simp at hC
  | some bits => rw [bitsL_var_hit n x s bits hlk]; intro C hC; simp at hC

theorem bitsL_const_bits_bound (n v0 : Nat) (s : St) :
    ∀ l ∈ (bitsL (G1.Term.const n v0) s).2.1, VarsBelow (bitsL (G1.Term.const n v0) s).2.2.next l := by
  intro l hl
  simp only [bitsL] at hl
  rw [List.mem_map] at hl
  obtain ⟨b, hb, rfl⟩ := hl
  exact trivial

theorem bitsL_const_clause_support (n v0 : Nat) (s : St) :
    ∀ C ∈ (bitsL (G1.Term.const n v0) s).1, ∀ l ∈ C, l.var < (bitsL (G1.Term.const n v0) s).2.2.next := by
  intro C hC; simp [bitsL] at hC

theorem zip_getElem?_fst {l1 : List PLit} {l2 : List PLit} :
    ∀ {i : Nat} {p : PLit × PLit}, (l1.zip l2)[i]? = some p → l1[i]? = some p.1
  | 0, p, h => by
      cases l1 with
      | nil => simp at h
      | cons a as => cases l2 with
        | nil => simp at h
        | cons b bs => simp only [List.zip_cons_cons, List.getElem?_cons_zero, Option.some.injEq] at h ⊢; cases h; rfl
  | i + 1, p, h => by
      cases l1 with
      | nil => simp at h
      | cons a as => cases l2 with
        | nil => simp at h
        | cons b bs =>
            simp only [List.zip_cons_cons, List.getElem?_cons_succ] at h ⊢
            exact zip_getElem?_fst h

theorem zip_getElem?_snd {l1 : List PLit} {l2 : List PLit} :
    ∀ {i : Nat} {p : PLit × PLit}, (l1.zip l2)[i]? = some p → l2[i]? = some p.2
  | 0, p, h => by
      cases l1 with
      | nil => simp at h
      | cons a as => cases l2 with
        | nil => simp at h
        | cons b bs => simp only [List.zip_cons_cons, List.getElem?_cons_zero, Option.some.injEq] at h ⊢; cases h; rfl
  | i + 1, p, h => by
      cases l1 with
      | nil => simp at h
      | cons a as => cases l2 with
        | nil => simp at h
        | cons b bs =>
            simp only [List.zip_cons_cons, List.getElem?_cons_succ] at h ⊢
            exact zip_getElem?_snd h

theorem mem_zip_fst {l1 l2 : List PLit} {p : PLit × PLit} (h : p ∈ l1.zip l2) :
    p.1 ∈ l1 := by
  rw [List.mem_iff_getElem?] at h ⊢
  obtain ⟨i, hi⟩ := h
  exact ⟨i, zip_getElem?_fst hi⟩

theorem mem_zip_snd {l1 l2 : List PLit} {p : PLit × PLit} (h : p ∈ l1.zip l2) :
    p.2 ∈ l2 := by
  rw [List.mem_iff_getElem?] at h ⊢
  obtain ⟨i, hi⟩ := h
  exact ⟨i, zip_getElem?_snd hi⟩

theorem bitsA_bval_len {τ : Assignment} {l1 l2 : List PLit} {n va : Nat}
    (h1 : BitsEval τ l1 n va) (h2 : l2.length = n) :
    bval (bitsA τ (l1.zip l2)) n = va % 2 ^ n := by
  apply bval_testBits n va
  intro i hi
  have hi1 : i < l1.length := by rw [h1.1]; exact hi
  have hi2 : i < l2.length := by rw [h2]; exact hi
  rw [bitsA_zip τ l1 l2 i hi2, List.getElem?_eq_getElem hi1, Option.map_some, Option.getD_some]
  exact h1.2 i hi _ (List.getElem?_eq_getElem hi1)

theorem bitsB_bval_len {τ : Assignment} {l1 l2 : List PLit} {n vb : Nat}
    (h2 : BitsEval τ l2 n vb) (h1 : l1.length = n) :
    bval (bitsB τ (l1.zip l2)) n = vb % 2 ^ n := by
  apply bval_testBits n vb
  intro i hi
  have hi2 : i < l2.length := by rw [h2.1]; exact hi
  have hi1 : i < l1.length := by rw [h1]; exact hi
  rw [bitsB_zip τ l1 l2 i hi1, List.getElem?_eq_getElem hi2, Option.map_some, Option.getD_some]
  exact h2.2 i hi _ (List.getElem?_eq_getElem hi2)

theorem bitsB_bval_neg {τ : Assignment} {l1 l2 : List PLit} {n vb : Nat}
    (h2 : BitsEval τ l2 n vb) (h1 : l1.length = n) :
    bval (bitsB τ (l1.zip (l2.map PLit.neg))) n = 2 ^ n - 1 - vb % 2 ^ n := by
  have hfun : ∀ i, i < n → bitsB τ (l1.zip (l2.map PLit.neg)) i = !(vb.testBit i) := by
    intro i hi
    have hi2 : i < l2.length := by rw [h2.1]; exact hi
    have hi1 : i < l1.length := by rw [h1]; exact hi
    rw [bitsB_zip τ l1 (l2.map PLit.neg) i hi1]
    simp only [List.getElem?_map, List.getElem?_eq_getElem hi2, Option.map_some, Option.getD_some, pval_neg]
    rw [h2.2 i hi l2[i] (List.getElem?_eq_getElem hi2)]
  rw [bval_ext _ (fun i => !(vb.testBit i)) n hfun]
  rw [bval_comp, bval_testBit]

theorem agreesWithState_of_vars_eq {s s' : St} (hv : s'.vars = s.vars) {τ : Assignment} {ρ : Nat → Nat}
    (h : AgreesWithState s τ ρ) : AgreesWithState s' τ ρ := by
  intro x w bits hlk; rw [hv] at hlk; exact h x w bits hlk

theorem bitsA_zip_map (τ : Assignment) (l1 l2 : List PLit) (g : PLit → PLit) (i : Nat) :
    bitsA τ (l1.zip (l2.map g)) i = bitsA τ (l1.zip l2) i := by
  by_cases hi : i < l2.length
  · rw [bitsA_zip τ l1 (l2.map g) i (by rw [List.length_map]; exact hi), bitsA_zip τ l1 l2 i hi]
  · rw [bitsA_getElem?, bitsA_getElem?]
    have h1 : (l1.zip (l2.map g))[i]? = none := by
      apply List.getElem?_eq_none
      rw [List.length_zip, List.length_map]; omega
    have h2 : (l1.zip l2)[i]? = none := by
      apply List.getElem?_eq_none
      rw [List.length_zip]; omega
    rw [h1, h2]

set_option maxHeartbeats 800000 in
theorem bitsL_extend (t : Term) :
    ∀ (n : Nat) (ρ : Nat → Nat) (v : Nat) (s : St) (τ : Assignment),
      HasTy t (.bitvec n) → evalWord ρ t = some v → WFState s → AgreesWithState s τ ρ →
      ∃ τ', ExtBelow s.next τ' τ ∧ Sat (bitsL t s).1 τ'
        ∧ WFState (bitsL t s).2.2 ∧ StateExtends s (bitsL t s).2.2
        ∧ AgreesWithState (bitsL t s).2.2 τ' ρ
        ∧ BitsEval τ' (bitsL t s).2.1 n v
        ∧ (∀ l ∈ (bitsL t s).2.1, VarsBelow (bitsL t s).2.2.next l)
        ∧ (∀ C ∈ (bitsL t s).1, ∀ l ∈ C, l.var < (bitsL t s).2.2.next) := by
  induction t with
  | tru => intro n ρ v s τ hty; cases hty
  | fls => intro n ρ v s τ hty; cases hty
  | not t ih => intro n ρ v s τ hty; cases hty
  | eq n0 a b iha ihb => intro n ρ v s τ hty; cases hty
  | var n0 x =>
      intro n ρ v s τ hty hv hwf hρ
      cases hty
      simp only [evalWord, Option.some.injEq] at hv
      subst hv
      obtain ⟨τ', he, hs, hw, hse, hag, hbe⟩ := bitsL_var_extend n0 x ρ s τ hwf hρ
      exact ⟨τ', he, hs, hw, hse, hag, hbe, bitsL_var_bits_bound n0 x s hwf, bitsL_var_clause_support n0 x s⟩
  | const n0 v0 =>
      intro n ρ v s τ hty hv hwf hρ
      cases hty
      simp only [evalWord, Option.some.injEq] at hv
      subst hv
      obtain ⟨τ', he, hs, hw, hse, hag, hbe⟩ := bitsL_const_extend n0 v0 ρ s τ hwf hρ
      exact ⟨τ', he, hs, hw, hse, hag, hbe, bitsL_const_bits_bound n0 v0 s, bitsL_const_clause_support n0 v0 s⟩
  | add n0 a b iha ihb =>
      intro n ρ v s τ hty hv hwf hρ
      cases hty with
      | add ha hbty =>
        obtain ⟨va, hva⟩ := G1.evalWord_some (ρ := ρ) a ha
        obtain ⟨vb, hvb⟩ := G1.evalWord_some (ρ := ρ) b hbty
        simp only [evalWord, hva, hvb, Option.some.injEq] at hv
        obtain ⟨τ1, he1, hs1, hw1, hse1, hag1, hbe1, hbb1, hcs1⟩ := iha n0 ρ va s τ ha hva hwf hρ
        obtain ⟨τ2, he2, hs2, hw2, hse2, hag2, hbe2, hbb2, hcs2⟩ :=
          ihb n0 ρ vb (bitsL a s).2.2 τ1 hbty hvb hw1 hag1
        have hge1 : s.next ≤ (bitsL a s).2.2.next := hse1.1
        have hge2 : (bitsL a s).2.2.next ≤ (bitsL b (bitsL a s).2.2).2.2.next := hse2.1
        have hpsb : ∀ p ∈ (bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1,
            VarsBelow (bitsL b (bitsL a s).2.2).2.2.next p.1
            ∧ VarsBelow (bitsL b (bitsL a s).2.2).2.2.next p.2 := by
          intro p hp
          exact ⟨VarsBelow_mono hge2 (hbb1 p.1 (mem_zip_fst hp)), hbb2 p.2 (mem_zip_snd hp)⟩
        have hTO := addBitsL_transitionOK ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1)
          (PLit.pc false) (bitsL b (bitsL a s).2.2).2.2 hpsb trivial
        obtain ⟨τ3, he3, hs3⟩ := hTO.2.2 τ2
        obtain ⟨hob, _⟩ := addBitsL_bounds ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1)
          (PLit.pc false) (bitsL b (bitsL a s).2.2).2.2 hpsb trivial
        have hge3 : (bitsL b (bitsL a s).2.2).2.2.next
            ≤ (addBitsL ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1)
                (PLit.pc false) (bitsL b (bitsL a s).2.2).2.2).2.2.2.next := hTO.1
        have he31 : ExtBelow (bitsL a s).2.2.next τ3 τ1 :=
          extBelow_trans he2 (extBelow_mono hge2 he3)
        have hefin : ExtBelow s.next τ3 τ := extBelow_trans he1 (extBelow_mono hge1 he31)
        have hbe1' : BitsEval τ3 (bitsL a s).2.1 n0 va := BitsEval_ext hbe1 hbb1 he31
        have hbe2' : BitsEval τ3 (bitsL b (bitsL a s).2.2).2.1 n0 vb := BitsEval_ext hbe2 hbb2 he3
        have hbA := bitsA_bval_len hbe1' hbe2'.1
        have hbB := bitsB_bval_len hbe2' hbe1'.1
        simp only [bitsL]
        refine ⟨τ3, hefin, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
        · rw [G1.sat_append, G1.sat_append]
          exact ⟨⟨(sat_ext_below he31 hcs1).mp hs1, (sat_ext_below he3 hcs2).mp hs2⟩, hs3⟩
        · exact wfState_addBitsL _ (PLit.pc false) _ hw2
        · exact stateExtends_trans hse1 (stateExtends_trans hse2 (stateExtends_addBitsL _ _ _))
        · exact agreesWithState_of_vars_eq (addBitsL_vars _ _ _) (agreesWithState_ext hw2 he3 hag2)
        · refine ⟨?_, ?_⟩
          · rw [addBitsL_len, List.length_zip, hbe1'.1, hbe2'.1, Nat.min_self]
          · intro i hi l hl
            have hsum := (addBitsL_val ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1)
              (PLit.pc false) (bitsL b (bitsL a s).2.2).2.2 τ3 hs3).1
            rw [hsum i l hl]
            simp only [pval_pc]
            rw [G1.sumb_bit n0 _ _ i hi, hbA, hbB, ← Nat.add_mod, hv]
        · exact hob
        · intro C hC l hl
          rcases List.mem_append.mp hC with hC | hC
          · rcases List.mem_append.mp hC with hC | hC
            · exact Nat.lt_of_lt_of_le (hcs1 C hC l hl) (Nat.le_trans hge2 hge3)
            · exact Nat.lt_of_lt_of_le (hcs2 C hC l hl) hge3
          · exact hTO.2.1 C hC l hl
  | sub n0 a b iha ihb =>
      intro n ρ v s τ hty hv hwf hρ
      cases hty with
      | sub ha hbty =>
        obtain ⟨va, hva⟩ := G1.evalWord_some (ρ := ρ) a ha
        obtain ⟨vb, hvb⟩ := G1.evalWord_some (ρ := ρ) b hbty
        simp only [evalWord, hva, hvb, Option.some.injEq] at hv
        have ha_lt := G1.evalWord_lt a ha va hva
        have hb_lt := G1.evalWord_lt b hbty vb hvb
        obtain ⟨τ1, he1, hs1, hw1, hse1, hag1, hbe1, hbb1, hcs1⟩ := iha n0 ρ va s τ ha hva hwf hρ
        obtain ⟨τ2, he2, hs2, hw2, hse2, hag2, hbe2, hbb2, hcs2⟩ :=
          ihb n0 ρ vb (bitsL a s).2.2 τ1 hbty hvb hw1 hag1
        have hge1 : s.next ≤ (bitsL a s).2.2.next := hse1.1
        have hge2 : (bitsL a s).2.2.next ≤ (bitsL b (bitsL a s).2.2).2.2.next := hse2.1
        have hpsb : ∀ p ∈ (bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg),
            VarsBelow (bitsL b (bitsL a s).2.2).2.2.next p.1
            ∧ VarsBelow (bitsL b (bitsL a s).2.2).2.2.next p.2 := by
          intro p hp
          refine ⟨VarsBelow_mono hge2 (hbb1 p.1 (mem_zip_fst hp)), ?_⟩
          obtain ⟨b2, hb2, hb2eq⟩ := List.mem_map.mp (mem_zip_snd hp)
          rw [← hb2eq]; exact VarsBelow_neg (hbb2 b2 hb2)
        have hTO := addBitsL_transitionOK ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg))
          (PLit.pc true) (bitsL b (bitsL a s).2.2).2.2 hpsb trivial
        obtain ⟨τ3, he3, hs3⟩ := hTO.2.2 τ2
        obtain ⟨hob, _⟩ := addBitsL_bounds ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg))
          (PLit.pc true) (bitsL b (bitsL a s).2.2).2.2 hpsb trivial
        have hge3 : (bitsL b (bitsL a s).2.2).2.2.next
            ≤ (addBitsL ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg))
                (PLit.pc true) (bitsL b (bitsL a s).2.2).2.2).2.2.2.next := hTO.1
        have he31 : ExtBelow (bitsL a s).2.2.next τ3 τ1 :=
          extBelow_trans he2 (extBelow_mono hge2 he3)
        have hefin : ExtBelow s.next τ3 τ := extBelow_trans he1 (extBelow_mono hge1 he31)
        have hbe1' : BitsEval τ3 (bitsL a s).2.1 n0 va := BitsEval_ext hbe1 hbb1 he31
        have hbe2' : BitsEval τ3 (bitsL b (bitsL a s).2.2).2.1 n0 vb := BitsEval_ext hbe2 hbb2 he3
        have hbA : bval (bitsA τ3 ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg))) n0 = va % 2 ^ n0 := by
          rw [show bitsA τ3 ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg))
                = bitsA τ3 ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1)
              from funext (fun i => bitsA_zip_map τ3 (bitsL a s).2.1 (bitsL b (bitsL a s).2.2).2.1 PLit.neg i)]
          exact bitsA_bval_len hbe1' hbe2'.1
        have hbB := bitsB_bval_neg hbe2' hbe1'.1
        simp only [bitsL]
        refine ⟨τ3, hefin, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
        · rw [G1.sat_append, G1.sat_append]
          exact ⟨⟨(sat_ext_below he31 hcs1).mp hs1, (sat_ext_below he3 hcs2).mp hs2⟩, hs3⟩
        · exact wfState_addBitsL _ (PLit.pc true) _ hw2
        · exact stateExtends_trans hse1 (stateExtends_trans hse2 (stateExtends_addBitsL _ _ _))
        · exact agreesWithState_of_vars_eq (addBitsL_vars _ _ _) (agreesWithState_ext hw2 he3 hag2)
        · refine ⟨?_, ?_⟩
          · rw [addBitsL_len, List.length_zip, hbe1'.1, List.length_map, hbe2'.1, Nat.min_self]
          · intro i hi l hl
            have hsum := (addBitsL_val ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg))
              (PLit.pc true) (bitsL b (bitsL a s).2.2).2.2 τ3 hs3).1
            rw [hsum i l hl]
            simp only [pval_pc]
            rw [← testBit_bval (sumb (bitsA τ3 ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg)))
                  (bitsB τ3 ((bitsL a s).2.1.zip ((bitsL b (bitsL a s).2.2).2.1.map PLit.neg)))
                  true) hi, bval_sumb]
            simp only [show b2n (true : Bool) = 1 from rfl]
            rw [hbA, hbB, Nat.mod_eq_of_lt ha_lt, Nat.mod_eq_of_lt hb_lt,
              show va + (2 ^ n0 - 1 - vb) + 1 = va + 2 ^ n0 - vb by omega, hv]
        · exact hob
        · intro C hC l hl
          rcases List.mem_append.mp hC with hC | hC
          · rcases List.mem_append.mp hC with hC | hC
            · exact Nat.lt_of_lt_of_le (hcs1 C hC l hl) (Nat.le_trans hge2 hge3)
            · exact Nat.lt_of_lt_of_le (hcs2 C hC l hl) hge3
          · exact hTO.2.1 C hC l hl

theorem boolBeq (a b : Bool) : (a == b) = decide (a = b) := by cases a <;> cases b <;> rfl

theorem andFold_all (τ : Assignment) : ∀ (ps : List (PLit × PLit)) (b : Bool),
    andFold τ ps b = (b && ps.all (fun p => pval τ p.1 == pval τ p.2))
  | [], b => by simp [andFold]
  | p :: rest, b => by
      simp only [andFold]
      rw [andFold_all τ rest (b && (pval τ p.1 == pval τ p.2)), List.all_cons, Bool.and_assoc]

theorem all_decide {α : Type} (l : List α) (P : α → Prop) [DecidablePred P] :
    (l.all (fun x => decide (P x))) = decide (∀ x ∈ l, P x) := by
  induction l with
  | nil => simp
  | cons a t ih =>
      rw [List.all_cons, ih, ← Bool.decide_and, decide_eq_decide]
      constructor
      · rintro ⟨ha, ht⟩ x hx
        rcases List.mem_cons.mp hx with rfl | hx
        · exact ha
        · exact ht x hx
      · intro h
        exact ⟨h a List.mem_cons_self, fun x hx => h x (List.mem_cons_of_mem a hx)⟩

theorem zip_all_pval_iff {τ : Assignment} {l1 l2 : List PLit} {n va vb : Nat}
    (h1 : BitsEval τ l1 n va) (h2 : BitsEval τ l2 n vb) :
    ((∀ p ∈ l1.zip l2, pval τ p.1 = pval τ p.2) ↔ (∀ k, k < n → va.testBit k = vb.testBit k)) := by
  constructor
  · intro h k hk
    have hi1 : k < l1.length := by rw [h1.1]; exact hk
    have hi2 : k < l2.length := by rw [h2.1]; exact hk
    have hlen : k < (l1.zip l2).length := by rw [List.length_zip, h1.1, h2.1, Nat.min_self]; exact hk
    have hmem : (l1[k], l2[k]) ∈ l1.zip l2 := by
      rw [List.mem_iff_getElem?]
      exact ⟨k, by rw [List.getElem?_eq_getElem hlen, List.getElem_zip]⟩
    have hh := h (l1[k], l2[k]) hmem
    rw [h1.2 k hk _ (List.getElem?_eq_getElem hi1), h2.2 k hk _ (List.getElem?_eq_getElem hi2)] at hh
    exact hh
  · intro h p hp
    rw [List.mem_iff_getElem?] at hp
    obtain ⟨i, hi⟩ := hp
    have hik : i < n := by
      have hh := (List.getElem?_eq_some_iff.mp hi).1
      rwa [List.length_zip, h1.1, h2.1, Nat.min_self] at hh
    exact (h1.2 i hik p.1 (zip_getElem?_fst hi)).trans (h i hik)
      |>.trans (h2.2 i hik p.2 (zip_getElem?_snd hi)).symm

theorem testBits_eq_iff {va vb n : Nat} (ha : va < 2 ^ n) (hb : vb < 2 ^ n) :
    ((∀ k, k < n → va.testBit k = vb.testBit k) ↔ va = vb) := by
  constructor
  · intro h
    apply Nat.eq_of_testBit_eq
    intro k
    by_cases hk : k < n
    · exact h k hk
    · have hle : 2 ^ n ≤ 2 ^ k := Nat.pow_le_pow_right (by decide) (by omega)
      rw [Nat.testBit_lt_two_pow (Nat.lt_of_lt_of_le ha hle),
        Nat.testBit_lt_two_pow (Nat.lt_of_lt_of_le hb hle)]
  · intro h; subst h; intro k _; rfl

theorem andFold_zip_decide {τ : Assignment} {l1 l2 : List PLit} {n va vb : Nat}
    (h1 : BitsEval τ l1 n va) (h2 : BitsEval τ l2 n vb) (ha : va < 2 ^ n) (hb : vb < 2 ^ n) :
    andFold τ (l1.zip l2) true = decide (va = vb) := by
  rw [andFold_all, Bool.true_and]
  rw [show (l1.zip l2).all (fun p => pval τ p.1 == pval τ p.2)
        = (l1.zip l2).all (fun p => decide (pval τ p.1 = pval τ p.2))
      from List.all_congr rfl (fun p => boolBeq _ _)]
  rw [all_decide, decide_eq_decide]
  exact (zip_all_pval_iff h1 h2).trans (testBits_eq_iff ha hb)

theorem assertNeg_sat {top : PLit} {τ : Assignment} (h : pval τ top = false) : Sat (assertNeg top) τ := by
  cases top with
  | pc bo =>
      cases bo with
      | false => simp [assertNeg, Sat, PLit.neg, pval]
      | true => simp [pval] at h
  | pv m =>
      simp only [pval_pv] at h
      simp only [assertNeg, PLit.neg_pv]
      show CSat [m.not] τ ∧ Sat [] τ
      refine ⟨Or.inl ?_, trivial⟩
      rw [Lit.eval_not, h]; rfl

theorem boolLitL_extend (t : Term) :
    ∀ (ρ : Nat → Nat) (b : Bool) (s : St) (τ : Assignment),
      HasTy t .bool → evalBool ρ t = some b → WFState s → AgreesWithState s τ ρ →
      ∃ τ', ExtBelow s.next τ' τ ∧ Sat (boolLitL t s).1 τ'
        ∧ WFState (boolLitL t s).2.2 ∧ StateExtends s (boolLitL t s).2.2
        ∧ AgreesWithState (boolLitL t s).2.2 τ' ρ
        ∧ pval τ' (boolLitL t s).2.1 = b := by
  induction t with
  | tru =>
      intro ρ b s τ hty hb hwf hρ
      cases hty
      simp only [evalBool, Option.some.injEq] at hb
      subst hb
      exact ⟨τ, extBelow_refl _ _, by simp [boolLitL, Sat], hwf, stateExtends_refl s, hρ, by simp [boolLitL, pval]⟩
  | fls =>
      intro ρ b s τ hty hb hwf hρ
      cases hty
      simp only [evalBool, Option.some.injEq] at hb
      subst hb
      exact ⟨τ, extBelow_refl _ _, by simp [boolLitL, Sat], hwf, stateExtends_refl s, hρ, by simp [boolLitL, pval]⟩
  | not t ih =>
      intro ρ b s τ hty hb hwf hρ
      cases hty with
      | not hbty =>
        obtain ⟨b', hb', hbeq⟩ := option_not_some hb
        obtain ⟨τ', he, hs, hw, hse, hag, hv⟩ := ih ρ b' s τ hbty hb' hwf hρ
        simp only [boolLitL]
        exact ⟨τ', he, hs, hw, hse, hag, by rw [pval_neg, hv]; exact hbeq.symm⟩
  | eq n0 a b iha ihb =>
      intro ρ b0 s τ hty hb hwf hρ
      cases hty with
      | eq ha hbty =>
        obtain ⟨va, vb, hva, hvb, hbeq⟩ := G1.evalBool_eq_some hb
        have ha_lt : va < 2 ^ n0 := G1.evalWord_lt a ha va hva
        have hb_lt : vb < 2 ^ n0 := G1.evalWord_lt b hbty vb hvb
        obtain ⟨τ1, he1, hs1, hw1, hse1, hag1, hbe1, hbb1, hcs1⟩ := bitsL_extend a n0 ρ va s τ ha hva hwf hρ
        obtain ⟨τ2, he2, hs2, hw2, hse2, hag2, hbe2, hbb2, hcs2⟩ :=
          bitsL_extend b n0 ρ vb (bitsL a s).2.2 τ1 hbty hvb hw1 hag1
        have hge1 : s.next ≤ (bitsL a s).2.2.next := hse1.1
        have hge2 : (bitsL a s).2.2.next ≤ (bitsL b (bitsL a s).2.2).2.2.next := hse2.1
        have hpsb : ∀ p ∈ (bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1,
            VarsBelow (bitsL b (bitsL a s).2.2).2.2.next p.1
            ∧ VarsBelow (bitsL b (bitsL a s).2.2).2.2.next p.2 := by
          intro p hp
          exact ⟨VarsBelow_mono hge2 (hbb1 p.1 (mem_zip_fst hp)), hbb2 p.2 (mem_zip_snd hp)⟩
        obtain ⟨τ3, he3, hs3, hval3⟩ := eqBitsL_extend ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1)
          (PLit.pc true) (bitsL b (bitsL a s).2.2).2.2 τ2 hpsb trivial
        have he31 : ExtBelow (bitsL a s).2.2.next τ3 τ1 := extBelow_trans he2 (extBelow_mono hge2 he3)
        have hefin : ExtBelow s.next τ3 τ := extBelow_trans he1 (extBelow_mono hge1 he31)
        have hbe1' : BitsEval τ3 (bitsL a s).2.1 n0 va := BitsEval_ext hbe1 hbb1 he31
        have hbe2' : BitsEval τ3 (bitsL b (bitsL a s).2.2).2.1 n0 vb := BitsEval_ext hbe2 hbb2 he3
        have hdec : andFold τ3 ((bitsL a s).2.1.zip (bitsL b (bitsL a s).2.2).2.1) true = decide (va = vb) :=
          andFold_zip_decide hbe1' hbe2' ha_lt hb_lt
        simp only [boolLitL]
        refine ⟨τ3, hefin, ?_, ?_, ?_, ?_, ?_⟩
        · rw [G1.sat_append, G1.sat_append]
          exact ⟨⟨(sat_ext_below he31 hcs1).mp hs1, (sat_ext_below he3 hcs2).mp hs2⟩, hs3⟩
        · exact wfState_eqBitsL _ (PLit.pc true) _ hw2
        · exact stateExtends_trans hse1 (stateExtends_trans hse2 (stateExtends_eqBitsL _ _ _))
        · exact agreesWithState_of_vars_eq (eqBitsL_vars _ _ _) (agreesWithState_ext hw2 he3 hag2)
        · rw [hval3]
          simp only [pval_pc]
          rw [hdec, ← hbeq]
  | add n0 a b iha ihb => intro ρ b0 s τ hty; cases hty
  | sub n0 a b iha ihb => intro ρ b0 s τ hty; cases hty
  | var n0 x => intro ρ b0 s τ hty; cases hty
  | const n0 v0 => intro ρ b0 s τ hty; cases hty

def Valid (t : Term) : Prop := ∀ ρ : Nat → Nat, evalBool ρ t = some true

theorem enc_complete (t : Term) (ρ : Nat → Nat) (hty : HasTy t .bool)
    (h : evalBool ρ t = some false) :
    ∃ τ, AgreesWithState (boolLitL t initialSt).2.2 τ ρ ∧ Sat (enc t).clauses τ := by
  obtain ⟨τ', he, hs, hw, hse, hag, hv⟩ :=
    boolLitL_extend t ρ false initialSt (fun _ => false) hty h wfState_initial (agreesWithState_init _ ρ)
  refine ⟨τ', hag, ?_⟩
  show Sat ((boolLitL t initialSt).1 ++ assertNeg (boolLitL t initialSt).2.1) τ'
  rw [G1.sat_append]
  exact ⟨hs, assertNeg_sat hv⟩

theorem enc_valid (t : Term) (hty : HasTy t .bool)
    (hunsat : ¬ ∃ τ, Sat (enc t).clauses τ) : Valid t := by
  intro ρ
  obtain ⟨b, hb⟩ := G1.evalBool_some (ρ := ρ) t hty
  cases b with
  | true => exact hb
  | false =>
      obtain ⟨τ, _, hsat⟩ := enc_complete t ρ hty hb
      exact absurd ⟨τ, hsat⟩ hunsat
end ProdEnc

/-! ## 7. Empirical half — byte agreement with the committed fixtures

  This is **not** a theorem.  It parses each certificate's proposition, encodes it
  with `enc`, and compares the canonical DIMACS and the clause list against the
  committed CNF blob.  A mismatch is reported (first differing clause), never
  "fixed" by adjusting the model or the fixture. -/

namespace ProdEnc

def u8ToFin (u : UInt8) : Fin 256 := ⟨u.toNat, u.toNat_lt⟩

def blobHex (content : String) (kind : String) : Option String :=
  ((content.splitOn "\n").filterMap (fun line =>
    match line.splitOn " " with
    | ["blob", k, _d, _n, hex] => if k == kind then some hex else none
    | _ => none)).head?

partial def namesOf : G2More.RawTerm → List G2.Str
  | .tru => []
  | .fls => []
  | .not t => namesOf t
  | .eq _ a b => namesOf a ++ namesOf b
  | .add _ a b => namesOf a ++ namesOf b
  | .sub _ a b => namesOf a ++ namesOf b
  | .var _ nm => [nm]
  | .const _ _ => []

def nameIdx (nm : G2.Str) : List G2.Str → Nat
  | [] => 0
  | y :: ys => if nm = y then 0 else 1 + nameIdx nm ys

def toG1 (nm : G2.Str → Nat) : G2More.RawTerm → G1.Term
  | .tru => .tru
  | .fls => .fls
  | .not t => .not (toG1 nm t)
  | .eq w a b => .eq w (toG1 nm a) (toG1 nm b)
  | .add w a b => .add w (toG1 nm a) (toG1 nm b)
  | .sub w a b => .sub w (toG1 nm a) (toG1 nm b)
  | .var w name => .var w (nm name)
  | .const w v => .const w v

def g2LitToG1 (l : G2.Lit) : G1.Lit :=
  if l.neg then G1.Lit.neg l.mag.val else G1.Lit.pos l.mag.val

def g2Clause (c : List G2.Lit) : G1.Clause := List.map g2LitToG1 c

def firstDiff : Nat → List G1.Clause → List G1.Clause →
    Option (Nat × Option G1.Clause × Option G1.Clause)
  | _, [], [] => none
  | i, [], (b :: _) => some (i, none, some b)
  | i, (a :: _), [] => some (i, some a, none)
  | i, (a :: as), (b :: bs) => if a = b then firstDiff (i + 1) as bs else some (i, some a, some b)

def propOf (c : G2More.RCert) : Option G2More.RawTerm :=
  c.steps.findSome? (fun s => match s.rule with
    | .bitblast _ _ => some s.concl.val.val
    | _ => none)

def report (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  match blobHex content "cnf", G2More.parseCertLoose content.toList with
  | some hex, some cert =>
    let bytes := (Sha256.bytesOfHex hex.toList).map u8ToFin
    let blobStr := String.ofList (bytes.map (fun b => Char.ofNat b.toNat))
    match G2More.parseCnf blobStr.toList, propOf cert with
    | some tyc, some raw =>
      let fclauses := tyc.val.clauses.map g2Clause
      let nm : G2.Str → Nat := fun s => nameIdx s (namesOf raw)
      let P := toG1 nm raw
      let e := enc P
      let dimacs := toDimacs e
      IO.println s!"{path}:"
      IO.println s!"  proposition = {repr raw}"
      IO.println s!"  model numVars={e.numVars} clauses={e.clauses.length}   fixture numVars={tyc.val.numVars} clauses={fclauses.length}"
      IO.println s!"  dimacs byte-equal = {dimacs == blobStr}"
      match firstDiff 0 e.clauses fclauses with
      | none => IO.println "  clauses: EQUAL (all clauses agree)"
      | some (i, m, f) =>
          IO.println s!"  FIRST DIFF at clause {i}:"
          IO.println s!"    model:   {m.map clauseToString}"
          IO.println s!"    fixture: {f.map clauseToString}"
    | _, _ => IO.println s!"{path}: CNF/prop parse failed"
  | _, _ => IO.println s!"{path}: blob/cert parse failed"

end ProdEnc

#eval ProdEnc.report "../../tests/fixtures/native/add_comm_8.cert"
#eval ProdEnc.report "../../tests/fixtures/native/sub_add_64.cert"

#check @ProdEnc.enc_det
#check @ProdEnc.enc_numVars

#check @ProdEnc.andL_sat
#check @ProdEnc.xorL_sat
#print axioms ProdEnc.enc_det
#print axioms ProdEnc.enc_numVars
#print axioms ProdEnc.andL_sat
#print axioms ProdEnc.xorL_sat

#check @ProdEnc.extBelow_override
#check @ProdEnc.pval_ext
#check @ProdEnc.agreesWithState_init
#check @ProdEnc.andC_alias_no_extend
#print axioms ProdEnc.extBelow_override
#print axioms ProdEnc.pval_ext
#print axioms ProdEnc.agreesWithState_init
#print axioms ProdEnc.andC_alias_no_extend

#check @ProdEnc.andL_extend
#check @ProdEnc.xorL_extend
#check @ProdEnc.orL_extend
#check @ProdEnc.xnorL_extend
#print axioms ProdEnc.andL_extend
#print axioms ProdEnc.xorL_extend
#print axioms ProdEnc.orL_extend
#print axioms ProdEnc.xnorL_extend

#check @ProdEnc.sat_ext_below
#check @ProdEnc.andL_next_ge
#check @ProdEnc.andL_res_bound
#check @ProdEnc.andL_mentions
#check @ProdEnc.majL_extend
#print axioms ProdEnc.andL_next_ge
#print axioms ProdEnc.andL_res_bound
#print axioms ProdEnc.andL_mentions
#print axioms ProdEnc.xorL_next_ge
#print axioms ProdEnc.majL_extend
#print axioms ProdEnc.sat_ext_below

#check @ProdEnc.orL_sat
#check @ProdEnc.majL_sat
#check @ProdEnc.addBitsL_val
#check @ProdEnc.addBitsL_num
#print axioms ProdEnc.orL_sat
#print axioms ProdEnc.majL_sat
#print axioms ProdEnc.addBitsL_val
#print axioms ProdEnc.addBitsL_num
