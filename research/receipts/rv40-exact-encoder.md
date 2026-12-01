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
