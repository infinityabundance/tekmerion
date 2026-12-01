# RV.40 — exact model of `src/native/bitblast.rs`

Branch `staging`, HEAD `b8b8280`. Lean 4 core only, pinned
`leanprover--lean4---v4.29.1`. No `sorry`/`admit`/`axiom`/`native_decide` in any
proof, no Python, no commits.

## 1. What this file is

`verification/tnps/ProdEnc.lean` transcribes the production encoder
`src/native/bitblast.rs` **as written**: the `(name, width)` interning map, the
single `next` counter starting at `1`, the gate clause emission order, constant
folding (constants never become variables), the ripple-carry adder, the
two's-complement subtraction `a + ¬b + 1`, the XNOR-and equality chain, and the
final `top.neg()` assertion; `numVars = next - 1` exactly as in Rust.

The **empirical** half (a `#eval` byte comparison against the committed fixtures)
succeeds for **both** fixtures: the model reproduces the fixture CNF byte for
byte. The **semantic** theorems (`enc_complete`, `enc_valid`) are **NOT proved**
— see §6. RV.40 is therefore **not closed**; what is delivered is a faithful,
byte-exact model plus structural and gate-soundness theorems, with the semantic
obligation stated precisely.

## 2. State / invariant design

* `PLit` — a Rust `Lit`: `pv (l : G1.Lit)` (signed CNF variable) or `pc (b : Bool)`
  (constant). `PLit.neg` is `Lit::neg`; `PLit.reqVar` is `Lit::require_var`.
* `St` — the encoder state: `next : Nat` (the fresh-variable counter, starting at
  `1`) and `vars : List ((Nat × Nat) × List Lit)` (the `(name, width)` interning
  map, modelled as an association list). Emitted clauses are the **return value**
  of each function (kept in emission order), so the state object itself only
  carries `next` and `vars`.
* `initialSt` — `next = 1`, empty map.
* `lookupVar`, `allocBits` — interning lookup and `n`-at-a-time fresh allocation.

Each gate/word function returns `(freshClauses, resultLit, nextState)`; the
invariant the code obeys is: every emitted literal refers to a variable
`< next` at the point of emission, and the state is threaded so that fresh gates
are strictly increasing. This is the "invariant-first" shape the review asked
for; the formal invariant predicate and the per-transition preservation lemmas
are outlined below but only partly mechanised (see §6).

## 3. Theorem signatures (verbatim, as printed by `#check`)

```lean
ProdEnc.enc_det : ∀ (t : G1.Term) {c c' : ProdEnc.EncodedCNF},
  ProdEnc.enc t = c → ProdEnc.enc t = c' → c = c'

ProdEnc.enc_numVars : ∀ (t : G1.Term),
  (ProdEnc.enc t).numVars = (ProdEnc.boolLitL t ProdEnc.initialSt).snd.snd.next - 1

ProdEnc.andL_sat : ∀ (a b : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  G1.Sat (ProdEnc.andL a b s).fst τ →
    ProdEnc.pval τ (ProdEnc.andL a b s).snd.fst = (ProdEnc.pval τ a && ProdEnc.pval τ b)

ProdEnc.xorL_sat : ∀ (a b : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  G1.Sat (ProdEnc.xorL a b s).fst τ →
    ProdEnc.pval τ (ProdEnc.xorL a b s).snd.fst = (ProdEnc.pval τ a ^^ ProdEnc.pval τ b)
```

`#print axioms`:

```
'ProdEnc.enc_det' depends on axioms: [propext]
'ProdEnc.enc_numVars' depends on axioms: [propext]
'ProdEnc.andL_sat' depends on axioms: [propext]
'ProdEnc.xorL_sat' depends on axioms: [propext]
```

Only Lean core axioms. `enc_det` is genuine determinism (`enc` is a function;
any two encodings of a term are equal); `enc_numVars` records the Rust rule
`numVars = next - 1`.

## 4. Rust construct → model definition → covering theorem

| `bitblast.rs` construct | `ProdEnc` definition | Status / covering theorem |
|---|---|---|
| `Cnf { num_vars, clauses }` (RV.45) | `structure EncodedCNF` | defined |
| `Blaster { next, clauses, vars }` | `structure St` (+ returned `Cnf`) | defined |
| `fresh` | `allocBits` / `s.next + 1` in gates | defined |
| `and` (folding + 3 clauses) | `andL` | **soundness proved** `andL_sat`; completeness not done |
| `xor` (folding + 4 clauses) | `xorL` | **soundness proved** `xorL_sat`; completeness not done |
| `or = and(a.neg,b.neg).neg` | `orL` | defined (soundness follows from `andL`; not separately stated) |
| `xnor = xor(a,b).neg` | `xnorL` | defined |
| `majority = or(and a b, and c (xor a b))` | `majL` | defined; **no semantic theorem yet** |
| `add_bits` (ripple carry) | `addBitsL` | defined; **no semantic theorem yet** |
| `eq_bits` (XNOR-and chain) | `eqBitsL` | defined; **no semantic theorem yet** |
| `bits` (var interning / const / add / sub) | `bitsL` | defined; **no semantic theorem yet** |
| `bool_lit` | `boolLitL` | defined; **no semantic theorem yet** |
| `bitblast` + `top.neg()` | `enc` + `assertNeg` | `enc_det`, `enc_numVars` |
| `to_dimacs` | `toDimacs` | used by the byte comparison |

## 5. Byte-comparison transcript (empirical, not a theorem)

Driver: read the certificate, extract the `blob cnf` payload, parse the
certificate's proposition, translate it to `G1.Term` (injectively mapping the
source names), encode with `enc`, and compare the clause list and canonical
DIMACS against the blob.

```
../../tests/fixtures/native/add_comm_8.cert:
  proposition = G2More.RawTerm.eq 8
    (G2More.RawTerm.add 8 (G2More.RawTerm.var 8 ['x']) (G2More.RawTerm.var 8 ['y']))
    (G2More.RawTerm.add 8 (G2More.RawTerm.var 8 ['y']) (G2More.RawTerm.var 8 ['x']))
  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true
  clauses: EQUAL (all clauses agree)
../../tests/fixtures/native/sub_add_64.cert:
  proposition = G2More.RawTerm.eq 64
    (G2More.RawTerm.sub 64
      (G2More.RawTerm.add 64 (G2More.RawTerm.var 64 ['x']) (G2More.RawTerm.var 64 ['y']))
      (G2More.RawTerm.var 64 ['y']))
    (G2More.RawTerm.var 64 ['x'])
  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true
  clauses: EQUAL (all clauses agree)
```

Both fixtures agree **byte for byte** (variable counts, clause counts, every
clause, literal order). This is stronger than the required "at least
`add_comm_8`". It is empirical evidence of faithfulness, **not** a theorem.

## 6. Boundary — what this does NOT establish

- **`enc_complete` and `enc_valid` are NOT proved.** The countermodel-preservation
  statement `HasTy t .bool → evalBool ρ t = some false → ∃ τ, agrees τ ρ ∧
  Sat (enc t).clauses τ` and the acceptance statement `HasTy t .bool →
  (¬ ∃ τ, Sat (enc t).clauses τ) → Valid t` are not mechanised for the exact
  `enc`. What is proved is the **gate soundness direction** for `and`/`xor`
  (`andL_sat`, `xorL_sat`), which is the building block; the remaining lift is
  the assignment-extension (completeness) machinery across the whole state
  (`addBitsL`, `eqBitsL`, `bitsL` with interning, `boolLitL`) plus the
  constant-folding `a == b` / `a == b.neg` short-circuits, which the Rust `and`/
  `xor` apply but the existing `Ale01b` gate lemmas do not model — so the
  `Ale01b` completeness theorems cannot be transported to `enc` without
  re-deriving the folding-aware exhaustive correspondence. That is the exact
  obstruction; it is a multi-session lift, not a small gap.
- **RV.40 is therefore not closed.** The empirical byte agreement is necessary
  but not sufficient; the semantic theorems are the missing half.
- **The Rust binary is not proved to emit these clauses.** `ProdEnc.enc` is a
  transcription; that `src/native/bitblast.rs` produces exactly this output is
  **ALE.09**. The byte comparison is evidence, not a refinement proof.
- **`checkStr` composition is RV.41.** No statement here connects `enc` to the
  certificate checker's `Cert.blast` boundary; the fixture CNF equals
  `ProdEnc.enc P`, but that `ProdEnc.enc = Cert.blast` (or `checkStr` accepts) is
  a separate result.
- **Width bound.** `enc` models the Rust widths by construction (the `Nat` widths
  in `G1.Term`); the Rust `1..=64` accepted-input bound is not re-imposed here
  (it was already shown irrelevant to the encoder's correctness in `G1.lean`).

## 7. Verbatim verification outputs

Toolchain:

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Builds (`LEAN_PATH=.`, `-o <M>.olean`; `Sha256` before `G2More`):

```
Sha256 rc=0
G1 rc=0
Tnps rc=0
G2 rc=0
G2More rc=0
Ale02 rc=0
Ale04 rc=0
Replay rc=0
ProdEnc rc=0
```

`sorry` scan on `ProdEnc.lean` (`grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide'`):
only the file-header comment lines (27–28, "no `sorry`, no `admit`, no `axiom`,
no `unsafe`, no `native_decide`"). No `sorry`/`admit`/`axiom`/`unsafe`/
`native_decide` in any proof.

`git status --short`:

```
?? verification/tnps/ProdEnc.lean
```

(Oleans deleted; none remain.)

## 11. RV.49 — invariant foundation for the completion proof

This section records the RV.49 progress on `enc_complete`/`enc_valid`. The
**foundation** of the completion proof is now fully mechanised; the per-gate
*completeness* extension and the lift through `addBitsL`/`eqBitsL`/`bitsL`/
`boolLitL` to `enc_complete`/`enc_valid` remain the declared boundary (§11.4).

### 11.1 The invariant (as the review specified)

```lean
/-- `ExtBelow k τ' τ`: `τ'` agrees with `τ` on every variable `< k`. -/
def ExtBelow (k : Nat) (τ' τ : Assignment) : Prop := ∀ v, v < k → τ' v = τ v

/-- Agreement of a CNF assignment with the term valuation, **relative to the
    state's interning map**. -/
def AgreesWithState (s : St) (τ : Assignment) (ρ : Nat → Nat) : Prop :=
  ∀ (x w : Nat) (bits : List Lit), lookupVar x w s.vars = some bits →
    ∀ (i : Nat) (l : Lit), bits[i]? = some l → l.eval τ = (ρ x).testBit i
```

`AgreesWithState` is **not** `Ale01b.agrees`: it is phrased against the actual
interned map `lookupVar x w s.vars`, not the fixed parity allocation
`vbit x i = 2*(x*64+i)`. (The review forbade reusing `Ale01b.agrees`.)

### 11.2 The extension lemmas (verbatim `#check`)

```lean
ProdEnc.extBelow_refl  : ∀ (k) (τ), ExtBelow k τ τ
ProdEnc.extBelow_mono  : ∀ {k k'} (h : k' ≤ k) {τ' τ}, ExtBelow k τ' τ → ExtBelow k' τ' τ
ProdEnc.extBelow_trans : ∀ {k} {τ₁ τ₂ τ₃}, ExtBelow k τ₂ τ₁ → ExtBelow k τ₃ τ₂ → ExtBelow k τ₃ τ₁
@ProdEnc.extBelow_override : ∀ {k : Nat} (τ : G1.Assignment) (b : Bool),
  ProdEnc.ExtBelow k (G1.override τ k b) τ

ProdEnc.lit_eval_ext : ∀ {k} {τ' τ}, ExtBelow k τ' τ → ∀ (l : Lit), l.var < k → l.eval τ' = l.eval τ

ProdEnc.pval_ext : ∀ {k} {τ' τ}, ExtBelow k τ' τ →
  ∀ (l : ProdEnc.PLit), ProdEnc.VarsBelow k l → ProdEnc.pval τ' l = ProdEnc.pval τ l

ProdEnc.agreesWithState_init : ∀ (τ : G1.Assignment) (ρ : Nat → Nat),
  ProdEnc.AgreesWithState ProdEnc.initialSt τ ρ
```

These are the "transition admits an extension without disturbing the old
variables" and "the initial state satisfies the agreement" obligations of the
method (items 1 and 4): `extBelow_override` is exactly "setting the fresh
variable `k` (`override τ k b`) preserves agreement below `k`", which is the
single-gate extension step; `pval_ext` carries literal values across it; and
`agreesWithState_init` is the empty-map base case (vacuously true for any `ρ`).

`#print axioms`:

```
'ProdEnc.extBelow_override' depends on axioms: [propext, Quot.sound]
'ProdEnc.pval_ext' does not depend on any axioms
'ProdEnc.agreesWithState_init' depends on axioms: [propext]
```

Only Lean core axioms.

### 11.3 The freshness theorem (item 3)

Freshness is proved load-bearing, not assumed:

```lean
ProdEnc.andC_alias_no_extend : ∀ (v w : Nat) (τ : G1.Assignment),
  w < v → τ v = true → τ w = false →
    ¬ ∃ τ', ProdEnc.ExtBelow (v + 1) τ' τ ∧ G1.Sat (G1.andC (G1.Lit.pos v) (G1.Lit.pos w) v) τ'
```

i.e. if the `and` gate's output aliased an input variable `v` (`w < v` another
input), then for the valuation `τ v = true`, `τ w = false` **no** extension
agrees below `v + 1` and satisfies `andC (pos v) (pos w) v` — the gate equation
would force `true = false`. This is precisely why the encoder's `next` must be
strictly above every emitted variable; the injectivity of the allocation is
load-bearing.

`'ProdEnc.andC_alias_no_extend' depends on axioms: [propext, Quot.sound]`.

### 11.4 Boundary (what is still open)

- **`enc_complete` / `enc_valid` are still NOT proved.** The invariant
  foundation (§11.1–§11.3) is complete, but the **per-gate completeness
  extension** `andL_extend`/`xorL_extend` — constructing the `override`
  witness and discharging the `a == b`, `a == b.neg`, and constant-operand
  folding branches — is not closed, and the lift through `addBitsL`
  (ripple-carry arithmetic), `eqBitsL` (XNOR-and chain), `bitsL`
  (interning/`add`/`sub`), `boolLitL`, and `assertNeg` is not closed. The
  obstruction is the combinatorial folding case analysis on `PLit` pairs
  (`pv`/`pc` × `pv`/`pc`, plus the `x = y` / `x = y.neg` refinements) and the
  word-level arithmetic (`bval`/`bitsOf` equalities) — the same class of work
  `Ale01b` performs, but re-derived against the interning state and the
  folding-aware `and`/`xor` (which `Ale01b` does not model: its `eAnd`/`eXor`
  lack the `a == b` / `a == b.neg` short-circuits).
- **RV.40 remains not closed** for this reason (byte agreement is necessary but
  not sufficient).
- **RV.50 (one-based bridge) and RV.51 (enforcement) are open**, untouched here.
- **ALE.09 (Rust refinement)** is untouched: the Rust binary is still not proved
  to emit these clauses.
- **Byte equality unchanged** after RV.49 (the `enc` definition was not edited):

```
add_comm_8.cert:  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
sub_add_64.cert:  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
```

### 11.5 Verbatim builds / scan

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

```
Sha256 rc=0
G1 rc=0
Tnps rc=0
G2 rc=0
G2More rc=0
Ale02 rc=0
Ale04 rc=0
Replay rc=0
ProdEnc rc=0
```

`sorry` scan on `ProdEnc.lean`: only header comment lines (35–36). No
`sorry`/`admit`/`axiom`/`unsafe`/`native_decide` in any proof.

`git status --short`:

```
 M verification/tnps/ProdEnc.lean
```

(Oleans deleted; none remain.)

## 12. RV.49 (continued) — generic gate completeness

This section records the continuation of RV.49. The generic gate-completeness
extensions for `and`, `xor`, `or`, `xnor` are now fully mechanised, **including
all the Rust folding branches** (`a = b`, `a = ¬b`, constant operands). `majL`
and the lift to `enc_complete`/`enc_valid` are the remaining boundary (§12.4);
the stop rule was applied at the first unclosed item (`majL_extend`, inside
item 3).

### 12.1 New theorems (verbatim `#check`)

```lean
ProdEnc.andL_extend : ∀ (a b : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  ProdEnc.VarsBelow s.next a →
    ProdEnc.VarsBelow s.next b →
      ∃ τ',
        ProdEnc.ExtBelow s.next τ' τ ∧
          G1.Sat (ProdEnc.andL a b s).fst τ' ∧
            ProdEnc.pval τ' (ProdEnc.andL a b s).snd.fst = (ProdEnc.pval τ' a && ProdEnc.pval τ' b)

ProdEnc.xorL_extend : ∀ (a b : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  ProdEnc.VarsBelow s.next a →
    ProdEnc.VarsBelow s.next b →
      ∃ τ',
        ProdEnc.ExtBelow s.next τ' τ ∧
          G1.Sat (ProdEnc.xorL a b s).fst τ' ∧
            ProdEnc.pval τ' (ProdEnc.xorL a b s).snd.fst = Bool.xor (ProdEnc.pval τ' a) (ProdEnc.pval τ' b)

ProdEnc.orL_extend : ∀ (a b : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  ProdEnc.VarsBelow s.next a →
    ProdEnc.VarsBelow s.next b →
      ∃ τ',
        ProdEnc.ExtBelow s.next τ' τ ∧
          G1.Sat (ProdEnc.orL a b s).fst τ' ∧
            ProdEnc.pval τ' (ProdEnc.orL a b s).snd.fst = (ProdEnc.pval τ' a || ProdEnc.pval τ' b)

ProdEnc.xnorL_extend : ∀ (a b : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  ProdEnc.VarsBelow s.next a →
    ProdEnc.VarsBelow s.next b →
      ∃ τ',
        ProdEnc.ExtBelow s.next τ' τ ∧
          G1.Sat (ProdEnc.xnorL a b s).fst τ' ∧
            ProdEnc.pval τ' (ProdEnc.xnorL a b s).snd.fst = (ProdEnc.pval τ' a == ProdEnc.pval τ' b)
```

Supporting lemmas proved alongside: `band_self`, `bnot_and`, `VarsBelow_mono`,
`VarsBelow_neg`. `#print axioms`:

```
'ProdEnc.andL_extend' depends on axioms: [propext, Quot.sound]
'ProdEnc.xorL_extend' depends on axioms: [propext, Quot.sound]
'ProdEnc.orL_extend' depends on axioms: [propext, Quot.sound]
'ProdEnc.xnorL_extend' depends on axioms: [propext, Quot.sound]
```

Only Lean core axioms.

### 12.2 How the folding branches close

`andL_extend`/`xorL_extend` `unfold` the def and split exactly as
`bitblast.rs` does:

* `a = b` — Rust returns `a` (and) / `const false` (xor), emits nothing: witness
  `τ` (`ExtBelow` refl, `Sat [] τ`), value equation closed by `band_self` /
  `Bool.xor` case analysis;
* `a = ¬b` — Rust returns `const false` (and) / `const true` (xor): witness `τ`,
  value closed by `bnot_and` / `pval_neg` + `Bool.xor`;
* either operand a constant — Rust folds to the other operand (or a constant):
  witness `τ`, `Sat [] τ`, value by `simp [pval]` on the `PLit`/`Bool` shape;
* otherwise `pv x, pv y` — Rust allocates `s.next` and emits `andC`/`xorC`: the
  witness is `override τ s.next (…)`, `ExtBelow` from `extBelow_override`, the
  gate clauses satisfied via `sat_andC.mpr`/`sat_xorC.mpr` after rewriting the
  input values through `lit_eval_ext` (they are `< s.next`, so unchanged).

`orL`/`xnorL` are proved **in terms of** the already-proved `andL`/`xorL`
(the task's permitted shorter route): `or = and(a.neg,b.neg).neg` and
`xnor = xor(a,b).neg`, so the clauses are identical and the value is the
negation, closed by case analysis on the two Bool values.

### 12.3 `enc` unchanged; byte equality preserved

`enc` was not edited. Re-run of the `#eval` byte comparison:

```
add_comm_8.cert:  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
sub_add_64.cert:  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
```

### 12.4 Boundary — the exact remaining gap

- **`majL_extend` is not closed** (the remaining case of item 3).
  `majL a b c s = orL (and a b) (and c (xor a b))` chains four gates with the
  state advancing between them. Closing it needs three state-threading
  invariants that are not yet mechanised: (i) `andL_next_ge`/`xorL_next_ge`
  (`s.next ≤ (andL a b s).2.2.next`), so input bounds remain valid under
  `VarsBelow_mono`; (ii) a "result literal's variable is below the new `next`"
  fact for each gate, so the `xor`/`and` output can be fed as an input to the
  next gate with its `VarsBelow` hypothesis; (iii) value stability of `a`,`b`,`c`
  across the `τ` chain (`pval_ext` under the chained `ExtBelow`). Item 1 (`andL`)
  and item 2 (`xorL`) are complete; item 3 is complete for `orL`/`xnorL` and
  open for `majL`.
- **Items 4 and 5 are not attempted** (they depend on `majL_extend`):
  `addBitsL_extend` (ripple carry uses `majL` per bit), `eqBitsL_extend`,
  `bitsL_extend` (interning), `boolLitL_extend`, `assertNeg`, and hence
  `enc_complete`/`enc_valid`.
- **RV.40 remains not closed** (byte agreement necessary but not sufficient).
- **RV.50 (one-based bridge), RV.51 (enforcement), ALE.09 (Rust refinement)**
  are untouched.

### 12.5 Verbatim builds / scan

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

```
Sha256 rc=0  G1 rc=0  Tnps rc=0  G2 rc=0  G2More rc=0
Ale02 rc=0   Ale04 rc=0  Replay rc=0  ProdEnc rc=0
```

`sorry` scan on `ProdEnc.lean`: only header comment lines (37–38). No
`sorry`/`admit`/`axiom`/`unsafe`/`native_decide` in any proof.

`git status --short`:

```
 M verification/tnps/ProdEnc.lean
```

(Oleans deleted; none remain.)

## 13. RV.49 (continued) — state-threading invariants and `majL_extend`

This section records the continuation of RV.49. Item 1 (the three
state-threading invariants + `Sat` support) and item 2 (`majL_extend`) are fully
mechanised. Item 3 (`addBitsL_extend` and the rest of the lift) is the boundary;
the stop rule was applied there.

### 13.1 Item 1 — state-threading invariants (verbatim signatures)

```lean
ProdEnc.sat_ext_below : ∀ {F : Cnf} {k : Nat} {τ' τ : Assignment},
  ExtBelow k τ' τ → (∀ C ∈ F, ∀ l ∈ C, l.var < k) → (Sat F τ ↔ Sat F τ')
ProdEnc.andL_next_ge : ∀ (a b : PLit) (s : St), s.next ≤ (andL a b s).2.2.next
ProdEnc.andL_res_bound : ∀ (a b : PLit) (s : St), VarsBelow s.next a → VarsBelow s.next b →
  VarsBelow (andL a b s).2.2.next (andL a b s).2.1
ProdEnc.andL_mentions : ∀ (a b : PLit) (s : St), VarsBelow s.next a → VarsBelow s.next b →
  ∀ C ∈ (andL a b s).1, ∀ l ∈ C, l.var < (andL a b s).2.2.next
```

and the same for `xorL`, plus the derived `orL`/`xnorL` versions
(`orL_next_ge`, `orL_res_bound`, `orL_mentions`, `xnorL_*`).  Supporting lemmas:
`csat_ext` (clause satisfaction is invariant under `ExtBelow` when every literal
is below the bound), `andC_vars_below`, `xorC_vars_below` (the emitted gate
clauses only mention variables below the new counter).  `#print axioms` are
`[propext]` for all of these.

### 13.2 Item 2 — `majL_extend` (verbatim `#check`)

```lean
ProdEnc.majL_extend : ∀ (a b c : ProdEnc.PLit) (s : ProdEnc.St) (τ : G1.Assignment),
  ProdEnc.VarsBelow s.next a →
    ProdEnc.VarsBelow s.next b →
      ProdEnc.VarsBelow s.next c →
        ∃ τ',
          ProdEnc.ExtBelow s.next τ' τ ∧
            G1.Sat (ProdEnc.majL a b c s).fst τ' ∧
              ProdEnc.pval τ' (ProdEnc.majL a b c s).snd.fst =
                G1.majb (ProdEnc.pval τ' a) (ProdEnc.pval τ' b) (ProdEnc.pval τ' c)
```

Proof: chain `andL_extend`, `xorL_extend`, `andL_extend`, `orL_extend` over the
advancing state, using `VarsBelow_mono` + the `_next_ge` invariants to keep input
bounds valid and `_res_bound` to feed each gate's output into the next gate.  The
four `ExtBelow` facts are chained (`extBelow_trans` + `extBelow_mono`); each
stage's clauses are lifted to the final `τ₄` by `sat_ext_below` + `_mentions`;
the value chain `(a∧b) || (c ∧ (a⊕b)) = majb a b c` closes with `pval_ext` and
`hv1..hv4`.  `#print axioms`: `[propext, Quot.sound]` (no `Classical.choice`, no
`sorryAx`).

```
'ProdEnc.majL_extend' depends on axioms: [propext, Quot.sound]
```

### 13.3 `enc` unchanged; byte equality preserved

`enc` was not edited.  Re-run of the `#eval` byte comparison:

```
add_comm_8.cert:  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
sub_add_64.cert:  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
```

### 13.4 Boundary — the exact remaining gap

- **Item 3 (`addBitsL_extend`) is the wall.** The ripple fold reuses `majL_extend`
  per bit, but proving it requires the **word-value arithmetic** — that the sum
  bits `bval(sumBits) + carryOut·2^n = a + b + carryIn` — which must be
  re-derived for the interning state (`bval`, `bitsOf`, a `fullAdder` identity,
  `bits_val`) rather than importing `Ale01b`'s parity-based `agrees`/`vbit`
  lemmas (the task forbids that reuse). That arithmetic development (comparable
  to `Ale01b`'s `addBits_sound`/`bits_val`) did not fit this session.
- Consequently `eqBitsL_extend` (XNOR-and fold), `bitsL_extend`
  (var/const/add/sub with interning), `boolLitL_extend`, `assertNeg`, and hence
  **`enc_complete` and `enc_valid` are NOT proved.** Item 1 and item 2 are
  complete; item 3 is where the stop rule was applied.
- **RV.40 remains not closed** (byte agreement necessary but not sufficient);
  RV.50/RV.51 (one-based bridge, enforcement) and ALE.09 (Rust refinement) are
  untouched.

### 13.5 Verbatim builds / scan

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

```
Sha256 rc=0  G1 rc=0  Tnps rc=0  G2 rc=0  G2More rc=0
Ale02 rc=0   Ale04 rc=0  Replay rc=0  ProdEnc rc=0
```

`sorry` scan on `ProdEnc.lean`: only header comment lines (37–38). No
`sorry`/`admit`/`axiom`/`unsafe`/`native_decide` in any proof.

`git status --short`:

```
 M verification/tnps/ProdEnc.lean
```

(Oleans deleted; none remain.)

## 14. RV.49 (continued) — adder semantic correspondence and numerical identity (G1 arithmetic reused)

This section records the next continuation of RV.49. **Item 1** (semantic
correspondence for the adder) and **item 2** (numerical identity) are fully
mechanised. **Item 3** (`addBitsL_extend`, the assignment extension for the
ripple fold) is still the boundary; the stop rule was applied there.

### 14.1 Framing correction (this supersedes the §13.4 arithmetic paragraph)

§13.4 said the ripple arithmetic "must be re-derived for the interning state".
That was wrong. `G1.ripple_step_aux`, `G1.ripple_val`, `G1.bval_sumb`,
`G1.bval_testBit`, `G1.bval_ext` and `G1.bval_lt` are **allocation-independent**
— they speak only about `bval`/`b2n`/`carryb`/`sumb`/`majb` over arbitrary
`Nat → Bool` bit functions. The only genuinely new work for the adder is:

* the **list↔`Nat→Bool` bridge** (`bitsA`, `bitsB`, `sumFun`) turning the
  evaluated production literals into a bit function of the index; and
* the **offset shift lemmas** (`carryb_succ`, `sumb_succ`) aligning the
  production fold's `i+1` index with `G1`'s recursive `carryb`/`sumb` definition.

No third ripple theory was developed.  `Ale01b`'s parity-based
`agrees`/`vbit`/`bitsOf` are **not** imported or reused.

### 14.2 Reused-lemma list

| reused `G1` lemma | role |
|---|---|
| `G1.ripple_step_aux` | per-step full-adder identity `b2n(xor(xor x y)c) + 2·b2n(majb x y c) = b2n x + b2n y + b2n c` |
| `G1.carryb`, `G1.sumb`, `G1.majb` | abstract ripple definitions (carry / sum bit / majority, recursive in `i`) |
| `G1.ripple_val` | `bval(sumb …) n + b2n(carryb … n)·2^n = bval X n + bval Y n + b2n c0` |
| `G1.bval_sumb` | `bval` of the sum function equals the sum index |
| `G1.bval_testBit`, `G1.bval_ext`, `G1.bval_lt` | bit/value bookkeeping used in the fold and the `bval` bridge |

New supporting lemmas (all in `ProdEnc`, all complete):

* `bitsA`, `bitsB` — the evaluated first/second operand bits as `Nat → Bool`;
* `sumFun` — the evaluated sum-list bits as `Nat → Bool` (the list↔`bval` bridge);
* `carryb_succ`, `sumb_succ` — the ripple shift identities:
  `carryb (X∘(+1)) (Y∘(+1)) (carryb X Y c0 1) i = carryb X Y c0 (i+1)` and the
  twin for `sumb`;
* `addBitsL_len` — the fold emits exactly one sum bit per input pair.

### 14.3 New theorem signatures (verbatim `#check`)

```lean
ProdEnc.bitsA : G1.Assignment → List (PLit × PLit) → Nat → Bool
ProdEnc.bitsB : G1.Assignment → List (PLit × PLit) → Nat → Bool
ProdEnc.sumFun : G1.Assignment → List PLit → Nat → Bool

ProdEnc.carryb_succ : ∀ (X Y : Nat → Bool) (c0 : Bool) (i : Nat),
  G1.carryb (fun j => X (j + 1)) (fun j => Y (j + 1)) (G1.carryb X Y c0 1) i = G1.carryb X Y c0 (i + 1)
ProdEnc.sumb_succ : ∀ (X Y : Nat → Bool) (c0 : Bool) (i : Nat),
  G1.sumb (fun j => X (j + 1)) (fun j => Y (j + 1)) (G1.carryb X Y c0 1) i = G1.sumb X Y c0 (i + 1)
ProdEnc.addBitsL_len : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St),
  (addBitsL ps carry s).snd.fst.length = ps.length

ProdEnc.orL_sat : ∀ (a b : PLit) (s : St) (τ : G1.Assignment),
  G1.Sat (orL a b s).fst τ → pval τ (orL a b s).snd.fst = (pval τ a || pval τ b)
ProdEnc.majL_sat : ∀ (a b c : PLit) (s : St) (τ : G1.Assignment),
  G1.Sat (majL a b c s).fst τ →
    pval τ (majL a b c s).snd.fst = G1.majb (pval τ a) (pval τ b) (pval τ c)

ProdEnc.addBitsL_val : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St) (τ : G1.Assignment),
  G1.Sat (addBitsL ps carry s).fst τ →
    (∀ (i : Nat) (l : PLit),
        (addBitsL ps carry s).snd.fst[i]? = some l →
          pval τ l = G1.sumb (bitsA τ ps) (bitsB τ ps) (pval τ carry) i) ∧
      pval τ (addBitsL ps carry s).snd.snd.fst =
        G1.carryb (bitsA τ ps) (bitsB τ ps) (pval τ carry) ps.length

ProdEnc.addBitsL_num : ∀ (ps : List (PLit × PLit)) (carry : PLit) (s : St) (τ : G1.Assignment),
  G1.Sat (addBitsL ps carry s).fst τ →
    G1.bval (sumFun τ (addBitsL ps carry s).snd.fst) ps.length +
        G1.b2n (pval τ (addBitsL ps carry s).snd.snd.fst) * 2 ^ ps.length =
      G1.bval (bitsA τ ps) ps.length + G1.bval (bitsB τ ps) ps.length + G1.b2n (pval τ carry)
```

Proof outline. `orL_sat` and `majL_sat` are the value-carrying soundness twins of
the gates used inside the adder fold (the fold uses `xorL` twice + `majL` per bit;
`majL` expands into `and`/`and`/`xor`/`or`). `addBitsL_val` inducts on `ps`,
peeling one full adder at a time: the two `xorL` and the `majL` give the sum bit
and carry-out as `G1.sumb`/`G1.carryb`; `carryb_succ`/`sumb_succ` reindex the tail
so `G1`'s recursive `carryb`/`sumb` match the fold's `i+1` offset. `addBitsL_num`
derives the numerical identity by combining the per-index `addBitsL_val` value
facts with `G1.ripple_val` (via `bval_sumb`, `bval_ext`, `bval_testBit`) and the
`sumFun` bridge.

`#print axioms`:

```
'ProdEnc.orL_sat'    depends on axioms: [propext]
'ProdEnc.majL_sat'   depends on axioms: [propext]
'ProdEnc.addBitsL_val' depends on axioms: [propext, Quot.sound]
'ProdEnc.addBitsL_num' depends on axioms: [propext, Quot.sound]
```

No `Classical.choice`, no `sorryAx`.

### 14.4 `enc` unchanged; byte equality preserved

`enc` was not edited.  Re-run of the `#eval` byte comparison:

```
../../tests/fixtures/native/add_comm_8.cert:
  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true
  clauses: EQUAL (all clauses agree)
../../tests/fixtures/native/sub_add_64.cert:
  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true
  clauses: EQUAL (all clauses agree)
```

### 14.5 Boundary — the exact remaining gap

* **Item 3 (`addBitsL_extend`) is the wall — now for extension, not arithmetic.**
  The arithmetic is finished (§14.3). What remains is the *assignment
  extension*: producing `τ'` with `ExtBelow s.next τ' τ` that satisfies the
  fold's emitted clauses while preserving the value facts, by threading
  `majL_extend`/`xorL_extend` per bit through `*_next_ge`/`*_res_bound`/
  `_mentions`/`sat_ext_below` (`VarsBelow_mono`, `extBelow_trans`/`_mono`).  The
  pattern is `majL_extend`; the difficulty is that the fold carries a *changing
  state and carry literal* across `ps`, so each step's `VarsBelow` bound must be
  re-established from the previous step's `_res_bound`, and the per-step `τ'`s
  must be composed with `extBelow_trans` and lifted with `sat_ext_below`.  That
  composition did not fit this session.
* **Item 4 (`WFState`)** — the structural interning invariant (positivity,
  allocation bound, per-`(name,width)` vector lengths, key uniqueness, bit
  uniqueness, old-mapping stability) — is **still not started**.  It is required
  to make `bitsL`'s interning sound (hit allocates nothing, miss extends the
  assignment with the source bits); `AgreesWithState` alone is vacuous on an
  empty vector (the review flagged this explicitly).
* Consequently `eqBitsL_extend`, `bitsL_extend` (var/const/add/sub),
  `boolLitL_extend` (tru/fls/not/eq), `assertNeg`, and hence **`enc_complete` and
  `enc_valid` are NOT proved.** Items 1–2 are complete; item 3 is where the stop
  rule was applied.
* **RV.40 remains not closed** (byte agreement is necessary but not sufficient;
  the semantics `enc_complete`/`enc_valid` are the missing half).  RV.50/RV.51
  (one-based bridge, enforcement) and ALE.09 (Rust refinement) are untouched.

### 14.6 Verbatim builds / scan

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

```
Sha256 rc=0  G1 rc=0  Tnps rc=0  G2 rc=0  G2More rc=0
Ale02 rc=0   Ale04 rc=0  Replay rc=0  ProdEnc rc=0
```

`sorry` scan on `ProdEnc.lean`: only header comment lines 44–45 (the sentence
declaring that the file uses none). No `sorry`/`admit`/`axiom`/`unsafe`/
`native_decide` in any proof.

`git status --short` (verification dir after deleting oleans):

```
 M verification/tnps/ProdEnc.lean
 M research/receipts/rv40-exact-encoder.md
```

(Oleans deleted; none remain.)

## 15. RV.49 (continued) — adder extension, equality chain, and the structural invariant

This section records the next continuation of RV.49: **Phase A is complete**
(items 1–4) and **Phase B is partly complete** (item 5 fully; item 6 for every
non-interning transition; item 7 only the lookup *hit*).  The stop rule was
applied at the `bitsL` variable-interning **miss** — Phase C
(`bitsL_extend`/`boolLitL_extend`/`assertNeg` → `enc_complete`/`enc_valid`) is
**not** reached.

The arithmetic from §14 (`addBitsL_val`, `addBitsL_num`) was **not** re-proved;
this round builds the *assignment-extension* and *structural* machinery on top.

### 15.1 Phase A — what closed

**Item 1 — `majL` state invariants** (the four binary gates already had theirs):

```lean
ProdEnc.majL_next_ge : ∀ (a b c : PLit) (s : St), s.next ≤ (majL a b c s).snd.snd.next
ProdEnc.majL_res_bound : ∀ (a b c : PLit) (s : St),
  VarsBelow s.next a → VarsBelow s.next b → VarsBelow s.next c →
    VarsBelow (majL a b c s).snd.snd.next (majL a b c s).snd.fst
ProdEnc.majL_mentions : ∀ (a b c : PLit) (s : St),
  VarsBelow s.next a → VarsBelow s.next b → VarsBelow s.next c →
    ∀ (C : G1.Clause), C ∈ (majL a b c s).fst → ∀ (l : G1.Lit), l ∈ C → l.var < (majL a b c s).snd.snd.next
```

**Item 2 — the reusable transition contract** `TransitionOK` (kept minimal, no
framework) and its composition:

```lean
ProdEnc.TransitionOK : St → St → G1.Cnf → Prop
  -- := s.next ≤ s'.next ∧ (every literal of F is below s'.next)
  --    ∧ (∀ τ, ∃ τ', ExtBelow s.next τ' τ ∧ Sat F τ')
@ProdEnc.transitionOK_append : ∀ {s sm s' : St} {F1 F2 : G1.Cnf},
  TransitionOK s sm F1 → TransitionOK sm s' F2 → TransitionOK s s' (F1 ++ F2)
```

Each binary/majority gate now has a `*_transitionOK` instance (from the
`*_extend` + `*_next_ge` + `*_mentions` lemmas).  `transitionOK_append` composes
over `F1 ++ F2` with the intermediate state `sm`, using `extBelow_mono`/
`extBelow_trans` for the extension and `sat_ext_below` to lift `F1`'s clauses to
the final assignment.

**Item 3 — `addBitsL_extend`** (the ripple fold), plus its output bounds and a
bound-free counter lemma:

```lean
ProdEnc.addBitsL_next_ge : ∀ ps carry s, s.next ≤ (addBitsL ps carry s).snd.snd.snd.next
ProdEnc.addBitsL_transitionOK : ∀ ps carry s,
  (∀ p ∈ ps, VarsBelow s.next p.fst ∧ VarsBelow s.next p.snd) → VarsBelow s.next carry →
    TransitionOK s (addBitsL ps carry s).snd.snd.snd (addBitsL ps carry s).fst
ProdEnc.addBitsL_bounds : ∀ ps carry s,
  (∀ p ∈ ps, VarsBelow s.next p.fst ∧ VarsBelow s.next p.snd) → VarsBelow s.next carry →
    (∀ l ∈ (addBitsL ps carry s).snd.fst, VarsBelow (addBitsL ps carry s).snd.snd.snd.next l)
      ∧ VarsBelow (addBitsL ps carry s).snd.snd.snd.next (addBitsL ps carry s).snd.snd.fst
```

Proof: induction on `ps`, chaining `xorL`/`xorL`/`majL`/recursive-tail with
`transitionOK_append`; the per-stage input bounds come from `*_res_bound` pushed
forward by `VarsBelow_mono`, and the output bounds (`_bounds`) feed the next
stage.  No arithmetic appears in the extension itself.

**Item 4 — `eqBitsL_extend`** (the XNOR-and chain), same machinery, plus the
value-fold witness:

```lean
ProdEnc.andFold : G1.Assignment → List (PLit × PLit) → Bool → Bool
ProdEnc.eqBitsL_transitionOK : ∀ ps acc s,
  (∀ p ∈ ps, VarsBelow s.next p.fst ∧ VarsBelow s.next p.snd) → VarsBelow s.next acc →
    TransitionOK s (eqBitsL ps acc s).snd.snd (eqBitsL ps acc s).fst
ProdEnc.eqBitsL_bounds : ∀ ps acc s, (…) → VarsBelow s.next acc →
    VarsBelow (eqBitsL ps acc s).snd.snd.next (eqBitsL ps acc s).snd.fst
ProdEnc.eqBitsL_next_ge : ∀ ps acc s, s.next ≤ (eqBitsL ps acc s).snd.snd.next
ProdEnc.eqBitsL_extend : ∀ ps acc s τ,
  (∀ p ∈ ps, VarsBelow s.next p.fst ∧ VarsBelow s.next p.snd) → VarsBelow s.next acc →
    ∃ τ', ExtBelow s.next τ' τ ∧ G1.Sat (eqBitsL ps acc s).fst τ'
      ∧ pval τ' (eqBitsL ps acc s).snd.fst = andFold τ' ps (pval τ' acc)
```

`andFold` is the left-associated `acc && (x == y)` chain; the value conjunct of
`eqBitsL_extend` states the chain's output equals that fold.  (`List.foldl` was
avoided because its cons-unfolding is not a syntactic rewrite; `andFold`'s
cons equation is definitional.)

### 15.2 Phase B — the structural interning contract

**Item 5 — `WFState` (no history) and `StateExtends`:**

```lean
ProdEnc.WFState : St → Prop
  -- := 1 ≤ s.next
  --    ∧ (lookup ⇒ length = width)
  --    ∧ (lookup ⇒ every bit literal has 0 < var < s.next)
  --    ∧ (s.vars.map (·.1)).Nodup           -- unique (name,width) keys
  --    ∧ (s.vars.flatMap (·.2.map Lit.var)).Nodup   -- distinct source bits
ProdEnc.StateExtends : St → St → Prop
  -- := s.next ≤ s'.next ∧ (every mapping of s survives unchanged in s')
ProdEnc.stateExtends_refl : ∀ s, StateExtends s s
@ProdEnc.stateExtends_trans : ∀ {s1 s2 s3}, StateExtends s1 s2 → StateExtends s2 s3 → StateExtends s1 s3
```

`AgreesWithState` alone is *not* enough (an empty/garbage vector satisfies it
vacuously); the length/range/key/bit fields are load-bearing for interning, as
the comment on `WFState` records.

**Item 6 (partial) — initial state and every non-interning transition:**
`WFState` is preserved by any transition that only advances `next` and leaves
`vars` unchanged (`wfState_mono`), and such a transition is a `StateExtends`
(`stateExtends_of_vars_eq`).  Hence:

```lean
ProdEnc.wfState_initial : WFState initialSt
ProdEnc.wfState_mono : WFState s → s'.vars = s.vars → s.next ≤ s'.next → WFState s'
ProdEnc.stateExtends_of_vars_eq : s'.vars = s.vars → s.next ≤ s'.next → StateExtends s s'
-- gate/adder/equality instances:
ProdEnc.andL_vars  … ProdEnc.majL_vars          -- (and xor/or/xnor/maj) : result .vars = s.vars
ProdEnc.addBitsL_vars  ProdEnc.eqBitsL_vars
ProdEnc.wfState_andL … ProdEnc.wfState_majL  ProdEnc.wfState_addBitsL  ProdEnc.wfState_eqBitsL
ProdEnc.stateExtends_andL … ProdEnc.stateExtends_majL
ProdEnc.stateExtends_addBitsL  ProdEnc.stateExtends_eqBitsL
ProdEnc.agreesWithState_ext : WFState s → ExtBelow s.next τ' τ → AgreesWithState s τ ρ → AgreesWithState s τ' ρ
```

**Item 7 (partial) — lookup hit, and the key-membership lemma needed for the
miss:**

```lean
ProdEnc.bitsL_var_hit : ∀ n x s bits, lookupVar x n s.vars = some bits →
    bitsL (.var n x) s = ([], bits.map PLit.pv, s)
@ProdEnc.lookupVar_some_of_key_mem : ∀ {x w vars},
    (x, w) ∈ vars.map (fun p => p.fst) → ∃ bits, lookupVar x w vars = some bits
```

### 15.3 Boundary — the exact remaining gap

- **The `bitsL` variable-interning miss.** On a cache miss, `bitsL (.var n x) s`
  allocates `n` fresh variables `[s.next, …, s.next+n-1]` and prepends
  `((x,n), allocBits)` to the map.  Closing Phase B/C needs: `WFState`
  preservation (key `(x,n)` absent — provable from `lookupVar_some_of_key_mem`
  contrapositive; new interval `[s.next, s.next+n)` disjoint from the old
  variables `< s.next`, so `Nodup` of the concatenation) and an **explicit**
  assignment witness `missAssign` (no `Classical.choice`) whose `ExtBelow` and
  `AgreesWithState` facts bottom out in `(ρ x).testBit i` on the new interval.
  This, together with the `const`/`add`/`sub` cases of `bitsL`, is where the
  stop rule was applied.
- Consequently `bitsL_extend`/`boolLitL_extend`/`assertNeg`, and the headline
  **`enc_complete` (countermodel preservation) and `enc_valid` (`Unsat → Valid`)
  are NOT proved.** Phase C (item 8) was not reached.
- `enc` and its emitted bytes are unchanged: both fixtures remain byte-equal.

### 15.4 Verbatim outputs

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

Build chain (all rc=0):

```
Sha256 rc=0  G1 rc=0  Tnps rc=0  G2 rc=0  G2More rc=0
Ale02 rc=0   Ale04 rc=0  Replay rc=0  ProdEnc rc=0
```

`#print axioms` of representative new lemmas (no `Classical.choice`, no
`sorryAx`):

```
'ProdEnc.majL_res_bound'          depends on axioms: [propext]
'ProdEnc.addBitsL_transitionOK'   depends on axioms: [propext, Quot.sound]
'ProdEnc.addBitsL_bounds'         depends on axioms: [propext]
'ProdEnc.eqBitsL_transitionOK'    depends on axioms: [propext, Quot.sound]
'ProdEnc.eqBitsL_extend'          depends on axioms: [propext, Quot.sound]
'ProdEnc.wfState_initial'         depends on axioms: [propext]
'ProdEnc.agreesWithState_ext'     depends on axioms: [propext, Quot.sound]
'ProdEnc.lookupVar_some_of_key_mem' depends on axioms: [propext, Quot.sound]
'ProdEnc.wfState_addBitsL'        depends on axioms: [propext]
'ProdEnc.stateExtends_eqBitsL'    depends on axioms: [propext]
```

Byte equality (`enc` unchanged):

```
add_comm_8.cert:  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
sub_add_64.cert:  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
```

`sorry` scan on `ProdEnc.lean`: only the header comment lines declaring that no
`sorry`/`admit`/`axiom`/`unsafe`/`native_decide` is used.  No such tactic in any
proof.

`git status --short`:

```
 M verification/tnps/ProdEnc.lean
 M research/receipts/rv40-exact-encoder.md
```

(Oleans deleted; none remain.)

## 16. RV.49 (final) — the interning miss, `bitsL_var_extend`, and the `const` case

This section records the final RV.49 round. **Item 1 is complete**, **item 2 is
complete** (the `bitsL` variable-interning miss is fully closed, both hit and
miss), and **item 3 is partial**: `const` is proved, `add`/`sub` are the
boundary.  The stop rule was applied at `add`/`sub`; `boolLitL` and
`enc_complete`/`enc_valid` (items 4–5) were not reached.

### 16.1 Item 1 — the miss witness and the allocation interval

```lean
ProdEnc.missAssign : Nat → Nat → Nat → (Nat → Nat) → Assignment → Assignment
  -- := fun v => if k ≤ v ∧ v < k + w then (ρ x).testBit (v - k) else τ v
ProdEnc.missSt : St → Nat → Nat → St
  -- := { next := s.next + w, vars := ((x,w), (allocBits s w).1) :: s.vars }

ProdEnc.missAssign_ext : ∀ k w x ρ τ, ExtBelow k (missAssign k w x ρ τ) τ
ProdEnc.missAssign_val : ∀ k w x ρ τ i, i < w → missAssign k w x ρ τ (k + i) = (ρ x).testBit i

ProdEnc.allocBits_len : ∀ s w, (allocBits s w).1.length = w
ProdEnc.allocBits_get : ∀ s w i, i < w → (allocBits s w).1[i]? = some (Lit.pos (s.next + i))
ProdEnc.allocBits_mem_bounds : ∀ s w l, l ∈ (allocBits s w).1 → s.next ≤ l.var ∧ l.var < s.next + w
ProdEnc.rangeMap_pairwise : ∀ k w, ((List.range w).map (fun i => k + i)).Pairwise (· ≠ ·)
ProdEnc.allocBits_nodup : ∀ s w, ((allocBits s w).1.map Lit.var).Nodup
```

`allocBits_mem_bounds` gives the interval membership `[s.next, s.next+w)`; the
disjointness from the old variables (all `< s.next`, `vars_flatMap_lt`) is what
makes the prepended entry well-formed.  **No `Classical.choice`** is used in
constructing the witness: `missAssign` is a plain `if`, and even
`allocBits_nodup` is proved via the choice-free `rangeMap_pairwise` rather than
the core `List.nodup_range` (which carries `Classical.choice`).

### 16.2 Item 2 — miss preservation and `bitsL_var_extend`

```lean
ProdEnc.lookupVar_cons_self / _other            -- cons behaviour of the interning map
ProdEnc.lookupVar_finds : keys-nodup → (k,bits) ∈ vars → lookupVar k.1 k.2 vars = some bits
ProdEnc.vars_flatMap_lt : WFState s → every var in s.vars.flatMap … is < s.next

ProdEnc.stateExtends_missSt : lookupVar x w s.vars = none → StateExtends s (missSt s x w)
ProdEnc.wfState_missSt      : WFState s → lookupVar … = none → WFState (missSt s x w)
ProdEnc.agreesWithState_missSt :
    WFState s → lookupVar … = none → AgreesWithState s τ ρ →
      AgreesWithState (missSt s x w) (missAssign s.next w x ρ τ) ρ

ProdEnc.BitsEval : Assignment → List PLit → Nat → Nat → Prop
  -- := bs.length = n ∧ ∀ i<n, ∀ l, bs[i]? = some l → pval τ l = v.testBit i
ProdEnc.testBit_mod : i < n → (v % 2^n).testBit i = v.testBit i

ProdEnc.bitsL_var_miss : lookupVar x n s.vars = none →
    bitsL (.var n x) s = ([], (allocBits s n).1.map PLit.pv, missSt s x n)
ProdEnc.bitsL_var_extend (n x ρ s τ) (hwf : WFState s) (hρ : AgreesWithState s τ ρ) :
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (bitsL (.var n x) s).1 τ'
      ∧ WFState (bitsL (.var n x) s).2.2 ∧ StateExtends s (bitsL (.var n x) s).2.2
      ∧ AgreesWithState (bitsL (.var n x) s).2.2 τ' ρ
      ∧ BitsEval τ' (bitsL (.var n x) s).2.1 n (ρ x % 2 ^ n)
```

`bitsL_var_extend` cases on `lookupVar` and assembles both branches: the hit
branch (`bitsL_var_hit`) is refl/no-op; the miss branch uses `missAssign` as
`τ'`, `wfState_missSt`/`stateExtends_missSt`/`agreesWithState_missSt` for the
structural fields, and `allocBits_get`+`missAssign_val` for `BitsEval`.  All
fields are proved; all axioms are `[propext, Quot.sound]`.

### 16.3 Item 3 — `const` proved; `add`/`sub` is the boundary

```lean
ProdEnc.bitsL_const_extend (n v0 ρ s τ) (hwf) (hρ) :
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (bitsL (.const n v0) s).1 τ'
      ∧ WFState (bitsL (.const n v0) s).2.2 ∧ StateExtends s (bitsL (.const n v0) s).2.2
      ∧ AgreesWithState (bitsL (.const n v0) s).2.2 τ' ρ
      ∧ BitsEval τ' (bitsL (.const n v0) s).2.1 n (v0 % 2 ^ n)
```

`const` emits `pc (v0.testBit i)` literals (no state change), so `BitsEval` is
`pval (pc b) = b` plus `testBit_mod` to align `v0` with `v0 % 2^n`.

- **`add`/`sub` are NOT closed.**  Closing them needs (a) a bits-bound conjunct
  threaded through the `bitsL` induction (so the operand literals fed to
  `addBitsL` satisfy `VarsBelow`), (b) `zip` membership and the
  `bitsA`/`bitsB`–`BitsEval` correspondence, and (c) the arithmetic bridge that
  turns `addBitsL_num`'s `L + b2n(carry)·2^n = bval A + bval B + b2n(carry₀)`
  into `L = (va + vb) % 2^n` and then lifts it, via `sumFun`/`bval_testBit`,
  back to a per-literal `BitsEval`.  That arithmetic web did not fit this
  session's remaining budget; the stop rule was applied here.
- Consequently `boolLitL_extend` (item 4 — the `eq` case needs the
  `andFold`→`decide (va = vb)` bridge on top of `eqBitsL_extend`), `assertNeg`,
  and the headline **`enc_complete`/`enc_valid` (item 5) are NOT proved.**
- `enc` and its emitted bytes are unchanged (both fixtures byte-equal).

### 16.4 Verbatim outputs

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

Build chain (all rc=0):

```
Sha256 rc=0  G1 rc=0  Tnps rc=0  G2 rc=0  G2More rc=0
Ale02 rc=0   Ale04 rc=0  Replay rc=0  ProdEnc rc=0
```

`#print axioms` — every new lemma is **choice-free** (no `Classical.choice`, no
`sorryAx`):

```
'ProdEnc.rangeMap_pairwise'      depends on axioms: [propext, Quot.sound]
'ProdEnc.allocBits_nodup'        depends on axioms: [propext, Quot.sound]
'ProdEnc.missAssign_ext'         depends on axioms: [propext, Quot.sound]
'ProdEnc.missAssign_val'         depends on axioms: [propext, Quot.sound]
'ProdEnc.lookupVar_finds'        depends on axioms: [propext, Quot.sound]
'ProdEnc.vars_flatMap_lt'        depends on axioms: [propext, Quot.sound]
'ProdEnc.stateExtends_missSt'    depends on axioms: [propext, Quot.sound]
'ProdEnc.wfState_missSt'         depends on axioms: [propext, Quot.sound]
'ProdEnc.agreesWithState_missSt' depends on axioms: [propext, Quot.sound]
'ProdEnc.testBit_mod'            depends on axioms: [propext, Quot.sound]
'ProdEnc.bitsL_var_miss'         depends on axioms: [propext]
'ProdEnc.bitsL_var_extend'       depends on axioms: [propext, Quot.sound]
'ProdEnc.bitsL_const_extend'     depends on axioms: [propext, Quot.sound]
```

Byte equality (`enc` unchanged):

```
add_comm_8.cert:  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
sub_add_64.cert:  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
```

`sorry` scan on `ProdEnc.lean`: only the header comment lines declaring that no
`sorry`/`admit`/`axiom`/`unsafe`/`native_decide` is used.  No such tactic in any
proof.

`git status --short`:

```
 M verification/tnps/ProdEnc.lean
 M research/receipts/rv40-exact-encoder.md
```

(Oleans deleted; none remain.)

## 17. RV.49 (completion) — `bitsL_extend`, `boolLitL_extend`, and RV.40 closed

This section records the final RV.49 round.  **All five items are proved**: the
`bitsL` induction with a bits-bound conjunct (item 1), the `add`/`sub` arithmetic
(item 2), `bitsL_extend` for `add`/`sub` (item 3), `boolLitL_extend` +
`assertNeg` (item 4), and the two headline theorems `enc_complete`/`enc_valid`
(item 5).  Every new lemma and both headline theorems are **choice-free**
(`[propext, Quot.sound]`; no `Classical.choice`, no `sorryAx`).

### 17.1 Item 1 — plumbing (`bval`↔`BitsEval`, `zip`)

```lean
ProdEnc.bitsA_getElem? / bitsB_getElem?      -- bitsA τ ps i = ((ps[i]?).map …).getD false
ProdEnc.bitsA_zip / bitsB_zip                -- bitsA τ (l1.zip l2) i = ((l1[i]?).map (pval τ)).getD false
ProdEnc.bitsA_zip_map                        -- bitsA ignores the second component of the pairs
ProdEnc.zip_getElem?_fst / _snd ; mem_zip_fst / mem_zip_snd
ProdEnc.BitsEval_ext                         -- BitsEval under a compatible ExtBelow
ProdEnc.bitsA_bval_len (h1 : BitsEval τ l1 n va) (h2 : l2.length = n) :
    bval (bitsA τ (l1.zip l2)) n = va % 2 ^ n
ProdEnc.bitsB_bval_len (h2 : BitsEval τ l2 n vb) (h1 : l1.length = n) :
    bval (bitsB τ (l1.zip l2)) n = vb % 2 ^ n
ProdEnc.bitsB_bval_neg (h2 : BitsEval τ l2 n vb) (h1 : l1.length = n) :
    bval (bitsB τ (l1.zip (l2.map PLit.neg))) n = 2 ^ n - 1 - vb % 2 ^ n
```

### 17.2 Item 2 — the `add`/`sub` per-literal value

For `add` the ripple's sum bits satisfy, at `(addBitsL ps pc_false s).2.1[i]?`,
`pval τ l = sumb (bitsA τ ps) (bitsB τ ps) false i = ((bval A + bval B) % 2^n).testBit i`
(via `addBitsL_val`, `sumb_bit`; `bval A = va`, `bval B = vb`, then `← Nat.add_mod`).
For `sub` the carry-in is `true` and the second operands are negated;
`sumb (bitsA) (bitsB) true i = ((bval A + bval B + 1) % 2^n).testBit i`
(via `testBit_bval`, `bval_sumb`, `bitsB_bval_neg`, `bval_comp`), and
`va + (2^n - 1 - vb) + 1 = va + 2^n - vb`.

### 17.3 Items 3–4 — the extended `bitsL` and `boolLitL`

```lean
ProdEnc.bitsL_extend (t) (n ρ v s τ) :
    HasTy t (.bitvec n) → evalWord ρ t = some v → WFState s → AgreesWithState s τ ρ →
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (bitsL t s).1 τ' ∧ WFState (bitsL t s).2.2
      ∧ StateExtends s (bitsL t s).2.2 ∧ AgreesWithState (bitsL t s).2.2 τ' ρ
      ∧ BitsEval τ' (bitsL t s).2.1 n v
      ∧ (∀ l ∈ (bitsL t s).2.1, VarsBelow (bitsL t s).2.2.next l)
      ∧ (∀ C ∈ (bitsL t s).1, ∀ l ∈ C, l.var < (bitsL t s).2.2.next)

ProdEnc.boolLitL_extend (t) (ρ b s τ) :
    HasTy t .bool → evalBool ρ t = some b → WFState s → AgreesWithState s τ ρ →
    ∃ τ', ExtBelow s.next τ' τ ∧ Sat (boolLitL t s).1 τ' ∧ WFState (boolLitL t s).2.2
      ∧ StateExtends s (boolLitL t s).2.2 ∧ AgreesWithState (boolLitL t s).2.2 τ' ρ
      ∧ pval τ' (boolLitL t s).2.1 = b

ProdEnc.assertNeg_sat (h : pval τ top = false) : Sat (assertNeg top) τ
```

The `eq` case of `boolLitL_extend` uses the `andFold`→`decide` bridge:

```lean
ProdEnc.boolBeq (a b : Bool) : (a == b) = decide (a = b)
ProdEnc.andFold_all (τ) : andFold τ ps b = (b && ps.all (fun p => pval τ p.1 == pval τ p.2))
ProdEnc.all_decide (l P) : (l.all (fun x => decide (P x))) = decide (∀ x ∈ l, P x)
ProdEnc.zip_all_pval_iff (h1 h2) :
    (∀ p ∈ l1.zip l2, pval τ p.1 = pval τ p.2) ↔ (∀ k < n, va.testBit k = vb.testBit k)
ProdEnc.testBits_eq_iff (ha hb) : (∀ k < n, va.testBit k = vb.testBit k) ↔ va = vb
ProdEnc.andFold_zip_decide (h1 h2 ha hb) :
    andFold τ (l1.zip l2) true = decide (va = vb)
```

### 17.4 Item 5 — the headline theorems (RV.40 closed)

```lean
ProdEnc.Valid (t : Term) : Prop := ∀ ρ : Nat → Nat, evalBool ρ t = some true

ProdEnc.enc_complete (t) (ρ) (hty : HasTy t .bool) (h : evalBool ρ t = some false) :
    ∃ τ, AgreesWithState (boolLitL t initialSt).2.2 τ ρ ∧ Sat (enc t).clauses τ
ProdEnc.enc_valid (t) (hty : HasTy t .bool)
    (hunsat : ¬ ∃ τ, Sat (enc t).clauses τ) : Valid t
```

`enc_complete` is exactly **countermodel preservation** (`evalBool ρ t = some
false → ∃ τ, Sat`), and `enc_valid` is the acceptance direction `Unsat → Valid`.
`enc t`'s final state is `(boolLitL t initialSt).2.2` — the state `enc` itself
would project via `enc_numVars`; no equality is assumed.

### 17.5 Verbatim outputs

Toolchain: `Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)`

Build chain (all rc=0):

```
Sha256 rc=0  G1 rc=0  Tnps rc=0  G2 rc=0  G2More rc=0
Ale02 rc=0   Ale04 rc=0  Replay rc=0  ProdEnc rc=0
```

`#check` of the headline theorems:

```
ProdEnc.enc_complete : ∀ (t : G1.Term) (ρ : Nat → Nat), G1.HasTy t G1.Ty.bool →
  G1.evalBool ρ t = some false →
  ∃ τ, AgreesWithState (boolLitL t initialSt).snd.snd τ ρ ∧ G1.Sat (enc t).clauses τ
ProdEnc.enc_valid : ∀ (t : G1.Term), G1.HasTy t G1.Ty.bool →
  (¬∃ τ, G1.Sat (enc t).clauses τ) → Valid t
```

`#print axioms` — **no `Classical.choice`** anywhere; both headline theorems
choice-free:

```
'ProdEnc.enc_complete'   depends on axioms: [propext, Quot.sound]
'ProdEnc.enc_valid'      depends on axioms: [propext, Quot.sound]
'ProdEnc.bitsL_extend'   depends on axioms: [propext, Quot.sound]
'ProdEnc.boolLitL_extend' depends on axioms: [propext, Quot.sound]
'ProdEnc.assertNeg_sat'  depends on axioms: [propext]
```

Byte equality (`enc` unchanged):

```
add_comm_8.cert:  model numVars=121 clauses=370   fixture numVars=121 clauses=370
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
sub_add_64.cert:  model numVars=1018 clauses=3117   fixture numVars=1018 clauses=3117
  dimacs byte-equal = true;  clauses: EQUAL (all clauses agree)
```

`sorry` scan on `ProdEnc.lean`: only the header comment lines declaring that no
`sorry`/`admit`/`axiom`/`unsafe`/`native_decide` is used.  No such tactic in any
proof.

`git status --short`:

```
 M verification/tnps/ProdEnc.lean
 M research/receipts/rv40-exact-encoder.md
```

(Oleans deleted; none remain.)

### 17.6 Boundary — what this does NOT establish

- **The Rust binary is not proved to emit these clauses.**  This proves the
  *model* `ProdEnc.enc` is sound (countermodel-preserving / `Unsat → Valid`);
  that `src/native/bitblast.rs` produces exactly this clause list is ALE.09.
  Byte agreement with the two fixtures is by `#eval`, empirical evidence, not a
  refinement proof.
- **No byte-level identity theorem** — only the `#eval` comparison.
- RV.50 (one-based bridge) and RV.51 (enforcement) are untouched.
