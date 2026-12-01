# RV.50 + RV.51 — one-based bridge and production encoder on the acceptance path

Branch `staging`, base HEAD `d2c2f1f` (RV.49 complete). Pinned Lean **4.29.1**,
core only. No `sorry`/`admit`/`axiom`/`native_decide` in proofs, no Python, no
commits. `#eval` used for execution evidence only.

Write set: `verification/tnps/ProdBridge.lean` (new),
`verification/tnps/Ale04.lean` (RV.51 edits), this receipt.

---

## 1. Representation decision (RV.50)

`ProdEnc` emits **one-based** literals — the fresh-variable counter starts at
`1`, so every emitted variable `v` satisfies `1 ≤ v ≤ numVars` where
`numVars = next - 1`. `Tnps` uses signed `Int` literals (`Lit := Int`) with
`litTrue`.

Two conventions exist and must not be confused:

* `Tnps.Bridge.tLit : G1.Lit → Int` is **zero-based**: `.pos v ↦ Int.ofNat (v+1)`.
  It is the translation used for `G1.blast` (whose variables start at `0`).
* `ProdBridge.litToTnps : G1.Lit → Int` is **one-based**:
  `.pos v ↦ Int.ofNat v`, `.neg v ↦ Int.negSucc (v-1)`.

Passing `ProdEnc`'s literals through `Bridge.tLit`/`tCnf` would shift every
variable by one. The new bridge uses `litToTnps` throughout; the functions are
distinguished by name (the underlying `G1.Lit`/`Int` carriers are shared, so a
distinct wrapper type was not introduced). The acceptance path in `Ale04` uses
only the one-based translation for `ProdEnc` blobs.

Definitions (`ProdBridge.lean`):
```lean
def litToTnps : G1.Lit → Lit
  | .pos v => Int.ofNat v
  | .neg v => Int.negSucc (v - 1)
def clauseToTnps (C : G1.Clause) : Clause := C.map litToTnps
def cnfToTnps (F : G1.Cnf) : CNF := F.map clauseToTnps
```

## 2. Satisfiability preservation (both directions)

Proved (all choice-free, `[propext, Quot.sound]`):

```lean
litToTnps_eval  : ∀ α l, 1 ≤ l.var → litTrue α (litToTnps l) = G1.Lit.eval α l
clauseToTnps_csat : ∀ α C, (∀ l ∈ C, 1 ≤ l.var) →
                      CSat α (clauseToTnps C) ↔ G1.CSat C α
cnfToTnps_fsat : ∀ α F, (∀ C ∈ F, ∀ l ∈ C, 1 ≤ l.var) →
                   FSat α (cnfToTnps F) ↔ G1.Sat F α
cnfToTnps_sat  : ∀ F, (∀ C ∈ F, ∀ l ∈ C, 1 ≤ l.var) →
                   Sat (cnfToTnps F) ↔ ∃ τ, G1.Sat F τ
```

The positivity hypothesis `1 ≤ l.var` is exactly what `enc_bounds_pos` supplies
for the production encoding; it is required because `litToTnps (.pos 0) =
Int.ofNat 0` and `litTrue α 0 = false` do not match `G1.Lit.eval α (.pos 0) =
α 0` at the degenerate variable `0`. The production encoder never emits `0`.

## 3. The bounds theorem — and the half that is not proved

Proved: **`enc_bounds_pos`** — every literal in the production encoding has a
positive variable (this is the half `prod_accept` needs):

```lean
enc_bounds_pos : ∀ (t : G1.Term), G1.HasTy t G1.Ty.bool →
    ∀ C ∈ (ProdEnc.enc t).clauses, ∀ l ∈ C, 1 ≤ l.var
```

Its proof is a structural positivity induction over the encoder
(`PLitPos`/`ClausesPos`, `andL_pos`/`xorL_pos`/`orL_pos`/`xnorL_pos`/`majL_pos`,
`addBitsL_pos`/`eqBitsL_pos`, then `bitsL_pos`/`boolLitL_pos`/`assertNeg_pos`)
under the state invariant `PosState s := 1 ≤ s.next ∧ VarsPos s`. Only `andC`
and `xorC` emit non-constant clause literals, so `andC_pos`/`xorC_pos` (and the
fact that gate outputs are `Lit.pos s.next` with `s.next ≥ 1`) close every gate.

**Named gap — the `≤ numVars` half.** The full `enc_bounds`
(`1 ≤ v ≤ numVars`) is **not** proved. The missing piece is the *upper* bound
`l.var < next` for every clause literal of `boolLitL t initialSt` and for the
`assertNeg` result. `bitsL_extend` returns that for `bitsL`, and
`eqBitsL_transitionOK`/`addBitsL_transitionOK` return it for the folds, but
`boolLitL_extend` does **not** expose a clause-support conjunct, so a dedicated
`boolLitL` support induction (mirroring `boolLitL_extend`'s `eq` case through
`bitsL_extend` + `eqBitsL_transitionOK`) is required. That induction was judged
out of budget for this session; it is recorded here rather than faked. Note
`soundness does not depend on it`: `prod_accept`/`cnfToTnps_sat` use only the
positivity half. The upper bound is a DIMACS-header well-formedness statement
(that `numVars` dominates every variable), not part of `Unsat ⇒ Valid`.

## 4. The acceptance implication (`prod_accept`)

```lean
prod_accept : ∀ (t : G1.Term), G1.HasTy t G1.Ty.bool →
    Unsat (cnfToTnps (ProdEnc.enc t).clauses) → ProdEnc.Valid t
```

This is the **direction acceptance needs** (`Unsat ⇒ Valid`, via countermodel
preservation), not the reverse. Proof: take any `ρ`; if `evalBool ρ t = some
false`, `ProdEnc.enc_complete` yields `τ` with `G1.Sat (enc t).clauses τ`, which
`cnfToTnps_sat` lifts to `Sat (cnfToTnps (enc t).clauses)`, contradicting
`Unsat`; otherwise `evalBool ρ t = some true`. Axioms: `[propext, Quot.sound]`.
Exact equality with `Cert.blast` is **false** for the production encoder, so no
such equality is claimed or used.

## 5. RV.51 — enforcement change in `Ale04.lean`

`Ale04` now imports `ProdEnc` and `ProdBridge`. New definitions:

```lean
def conclG1 (s : MStep) : G1.Term := Bridge.tT (conclOf s)
def encCnf (c : Term) : CNF := ProdBridge.cnfToTnps (ProdEnc.enc (Bridge.tT c)).clauses
def encNumVars (c : Term) : Nat := (ProdEnc.enc (Bridge.tT c)).numVars
```

The `ShapeOK` `bitblast` case now compares the decoded blob against the
production encoding (both the clause list and the reported `numVars`), not
`Cert.blast`:

```lean
| .bitblast cnf lrat fuel =>
    cnf = encCnf (conclOf s) ∧
    fuel = encNumVars (conclOf s) ∧
    ∃ L, Ale02.HAccepted fuel lrat (initLive cnf) L ∧ ([] : Clause) ∈ L.cnf
```

(`fuel` carries the blob's declared `numVars`, which `buildStep` already threads
from `decCnfBlob`, and doubles as the `HAccepted` range bound — matching
`lrat.rs:145`'s `max_id = cnf.clauses().len()`.)

`mchecked_sound`'s `bitblast` branch now uses `ProdBridge.prod_accept`
(not `Cert.blast_sound_derived`): from the LRAT refutation it obtains
`Unsat (cnfToTnps (enc (tT concl)).clauses)`, applies `prod_accept` to get
`ProdEnc.Valid`, and transports back to `Tnps.Valid` via
`Bridge.eval_bool_bridge`. `bitblastB`/`bitblastB_iff` were updated to match;
`checkedB_iff`, `checkStr_sound`, `checkStr_bound` were re-proved and still
compile (they route through `mchecked_sound`/`ShapeOK`, unchanged in shape).

Hostile controls updated: `hostile_cnf` (empty CNF ≠ production encoding of
`tru`, which is `[[]]`) and `perturbStep`/`hostile_lrat` (a deletion of id `0`
is refused under the one-based initial numbering).

## 6. Execution transcript (`#eval`, verbatim)

Re-proved theorem signatures (`#check`):
```
@Ale04.checkStr_sound : ∀ {s : G2.Str} {P : Term}, Ale04.checkStr s = some P → Valid P
@Ale04.checkStr_bound : ∀ {s : G2.Str} {P : Term},
  Ale04.checkStr s = some P →
      G2More.parseCert s = some cert ∧
        Ale04.buildSteps cert.val cert.val.steps = some ss ∧
          Ale04.theoremStep ss cert.val.thm = some ts ∧ P = Ale04.conclOf ts
```

Fixture transcript (`#eval fixtureReport …`, reading the committed certificates
at runtime):
```
../../tests/fixtures/native/add_comm_8.cert: checkStr = SOME Term.eq 8 (Term.add 8 (Term.var 8 121) (Term.var 8 122)) (Term.add 8 (Term.var 8 122) (Term.var 8 121)) (steps 1, blobs 2)
../../tests/fixtures/native/sub_add_64.cert: checkStr = SOME Term.eq 64 (Term.sub 64 (Term.add 64 (Term.var 64 121) (Term.var 64 122)) (Term.var 64 122)) (Term.var 64 121) (steps 1, blobs 2)
```

Both committed fixtures are **accepted** by the computable string-level checker,
and each returns exactly its proposition:

* `add_comm_8.cert` → `eq 8 (add 8 x y) (add 8 y x)` (commutativity, width 8);
* `sub_add_64.cert` → `eq 64 (sub 64 (add 64 x y) y) x` (width 64).

The variable indices `121`/`122` are the injective `nameNat` encodings of the
certificate's names `x`/`y`; the emitted clause bytes are unchanged (RV.40 byte
equality), only the *name key* differs, which the interning treats as an opaque
injective label.

## 7. Axiom audit (verbatim)

```
'ProdBridge.cnfToTnps_sat'  depends on axioms: [propext, Quot.sound]
'ProdBridge.enc_bounds_pos' depends on axioms: [propext, Quot.sound]
'ProdBridge.prod_accept'    depends on axioms: [propext, Quot.sound]
'Ale04.checkStr_sound'      depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkStr_bound'      depends on axioms: [propext, Classical.choice, Quot.sound]
```

`Classical.choice` enters `checkStr_*` only through the pre-existing
`checkedB_iff`/`mchecked_sound` relational layer (Layer A), not through the
production-encoder bridge; the bridge itself (`prod_accept`,
`enc_bounds_pos`, `cnfToTnps_sat`) is choice-free.

## 8. What this does NOT establish

* **The Rust binary does not implement this model.** `src/native/bitblast.rs` is
  not proved to emit these clauses — that is ALE.09. Byte agreement with the two
  fixtures is empirical evidence, not a refinement proof.
* **The upper bound `v ≤ numVars` is not proved** (Section 3). Only
  `1 ≤ v` (`enc_bounds_pos`) is. Soundness is unaffected.
* **DIMACS parsing/`numVars` semantics are not re-proved here**: the `fuel`
  equals blob `numVars` by construction in `buildStep`; the check ties it to
  `(enc …).numVars`, but the parser's `numVars` bound semantics are RV.43's
  territory.
* **SHA-256 / digests remain uninterpreted at the proof level** (RV.21 gave a
  real executable `sha256`; the proofs never depend on its properties). Blob
  contents are tied to clause lists by *structural equality after decoding*, not
  by digest identity.
* **`checkStr` is the model, not the executable.** It is a computable Lean
  function; the claim is "this Lean function, given the certificate text,
  returns the proposition ⇒ that proposition is `Valid`". It is not a statement
  that the Rust `native` binary accepts the file.

---

## 9. XC.1 correction — where `Classical.choice` actually enters (measured)

**This supersedes the attribution in §7** (do not rewrite §7; it stands as what
was believed then). §7 said: "`Classical.choice` enters `checkStr_*` only
through the pre-existing `checkedB_iff`/`mchecked_sound` relational layer". The
measurement below shows that is wrong in two ways, and that the `rv43`
parser attribution was the correct one for the parser route.

Method: build the chain into a temp dir; `#print axioms` every named lemma on
the path. Verbatim (Lean 4.29.1):

```
'Ale04.checkStr_sound'         depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkStr'               depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkStr_bound'         depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.modelCheck_sound'       depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.mchecked_sound'         depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkedB_iff'           depends on axioms: [propext, Quot.sound]            <-- choice-FREE
'Ale04.checkedFrom_sound'      depends on axioms: [propext, Quot.sound]
'Ale04.shapeOKB_iff'           depends on axioms: [propext, Quot.sound]
'Ale04.bitblastB_iff'          depends on axioms: [propext, Quot.sound]
'Ale04.reflB_iff'              depends on axioms: [propext, Quot.sound]
'Ale04.symB_iff'               depends on axioms: [propext, Quot.sound]
'Ale04.transB_iff'             depends on axioms: [propext, Quot.sound]
'Ale04.congrB_iff'             depends on axioms: [propext, Quot.sound]
'Ale04.runHA_some_iff'         depends on axioms: [propext, Quot.sound]
'Ale04.decode_conform'         depends on axioms: [propext, Quot.sound]
'Ale04.decLratBlobFor'         depends on axioms: [propext, Quot.sound]
'Ale04.buildStep'              depends on axioms: [propext, Quot.sound]
'Ale04.buildSteps'             depends on axioms: [propext, Quot.sound]
'Ale04.toG1Cnf_csat'           depends on axioms: [propext, Quot.sound]
'Ale04.toG1Cnf_sat'            depends on axioms: [propext, Quot.sound]
'ProdBridge.prod_accept'       depends on axioms: [propext, Quot.sound]
'ProdEnc.enc_valid'            depends on axioms: [propext, Quot.sound]
'ProdEnc.enc_complete'         depends on axioms: [propext, Quot.sound]
'Bridge.eval_bool_bridge'      depends on axioms: [propext]
'valid_eq_iff'                 depends on axioms: [propext]
'Ale02.hint_checker_sound'     depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.haccepted_models'       depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.checkHints_semantic'    depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.hints_forces'           depends on axioms: [propext, Quot.sound]
'Ale02.hints_sound'            depends on axioms: [propext, Quot.sound]
'Ale02.checkHints'             depends on axioms: [propext]
'G2More.parseCert'             depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.cnfTok'                depends on axioms: [propext, Classical.choice, Quot.sound]
'String.toList'                depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCnf'              depends on axioms: [propext, Quot.sound]
'G2More.parseTerm'             depends on axioms: [propext, Quot.sound]
'G2More.parseDigest'           depends on axioms: [propext, Quot.sound]
'G2More.WellFormedCert'        depends on axioms: [propext]
'G2.parseFile'                 depends on axioms: [propext]
'G2.parseHex'                  depends on axioms: [propext, Quot.sound]
'G2.renderNat'                 depends on axioms: [propext, Quot.sound]
```

**Two independent sources**, each alone enough to make `checkStr_sound`
classical:

1. **Parser route — `String.toList` (Lean core).** The token literals are
   defined as `def cnfTok : Str := "cnf".toList` / `lratTok := "lrat".toList`
   (`G2More.lean:1450–1451`), and the magic line likewise. `cnfTok` is
   `[propext, Classical.choice, Quot.sound]`, and `String.toList` itself is
   `[propext, Classical.choice, Quot.sound]`. This propagates to
   `kindName` → `renderCert`/`renderBlobBody` → `parseBlobs`/`parseSteps`/
   `parseCert`. `checkStr`'s **definition** calls `parseCert`, so the definition
   itself is classical, and `checkStr_bound`'s proof reasons about `parseCert`
   directly. **Deepest introducer: `String.toList` (a core library definition).**

2. **Logical route — `Ale02.checkHints_semantic`.** It uses
   `by_cases hC : CSat α C`, where
   `CSat α C := ∃ l, l ∈ C ∧ litTrue α l = true` is an **unbounded existential
   over `Int`**, not constructively decidable, so the instance is
   `Classical.propDecidable` → `Classical.choice`. Every other lemma it uses
   (`hints_forces`, `checkHints_ok`, `agrees_falsify`, `litTrue_false_iff`) is
   choice-free, so `checkHints_semantic` is the deepest named lemma here. It
   reaches `checkStr_sound` via
   `mchecked_sound` (bitblast branch) → `Ale02.hint_checker_sound` →
   `Ale02.haccepted_models` → `checkHints_semantic`.

**What §7 got wrong.**

- `checkedB_iff` is **choice-free** (`[propext, Quot.sound]`); it is not a
  source. The relational source is `hint_checker_sound → haccepted_models →
  checkHints_semantic`, not `checkedB_iff`.
- §7 omitted the **parser** source (`String.toList` through `parseCert`),
  which makes `checkStr`'s own definition classical.  `rv43`'s statement that
  choice "enters … through `G2More.parseCert`'s own definition" was correct.

**Can it be removed cheaply? No — and not within the permitted write set.**
The parser source is `String.toList` in Lean core, reached from string-literal
`def`s in `G2More.lean`/`G2.lean`; the logical source is `by_cases CSat` in
`Ale02.lean`. Replacing either means editing files outside
`{ProdBridge.lean, Tnps.lean}` and reworking string-token literals or giving a
constructive `Decidable (CSat α C)` over the finite literal set. Left as-is.
**`checkStr_sound`'s axiom list is unchanged:**
`[propext, Classical.choice, Quot.sound]`.

---

## 10. XC.3 — one-based and zero-based literals are now type-separated

The silent-shift hazard: `ProdBridge.litToTnps` (one-based) and
`Tnps.Bridge.tLit` (zero-based) both took a `G1.Lit` (`Nat` carrier) and
differed only by name; mixing them shifts every variable. Now each convention
has its own wrapper type and each conversion takes the wrapped type.

New, in `Tnps.lean` (root):
```lean
structure ZeroBased where val : Nat deriving DecidableEq, Repr
structure OneBased  where val : Nat deriving DecidableEq, Repr
```
In `Tnps.Bridge`:
```lean
structure ZLit where neg : Bool; var : ZeroBased deriving DecidableEq, Repr
def ZLit.ofG1 : G1.Lit → ZLit
  | .pos v => ⟨false, ⟨v⟩⟩ | .neg v => ⟨true, ⟨v⟩⟩
def tLitZ : ZLit → Lit                    -- the wrapped (authoritative) conversion
  | ⟨false, ⟨v⟩⟩ => Int.ofNat (v + 1) | ⟨true, ⟨v⟩⟩ => Int.negSucc v
def tLit (l : G1.Lit) : Lit := tLitZ (ZLit.ofG1 l)   -- legacy shim
```
(`tLit` is kept as a shim so the existing statements `tClause`, `mem_tClause`,
`litTrue_lift`, `litTrue_drop`, `csat_tClause_*` are **unchanged**.)
In `ProdBridge`:
```lean
structure OLit where neg : Bool; var : OneBased deriving DecidableEq, Repr
def OLit.ofG1 : G1.Lit → OLit
  | .pos v => ⟨false, ⟨v⟩⟩ | .neg v => ⟨true, ⟨v⟩⟩
def litToTnps : OLit → Lit                -- the wrapped one-based conversion
  | ⟨false, ⟨v⟩⟩ => Int.ofNat v | ⟨true, ⟨v⟩⟩ => Int.negSucc (v - 1)
def clauseToTnps (C : G1.Clause) : Clause := C.map (fun l => litToTnps (OLit.ofG1 l))
```

**Statement that changed (with reason):** `ProdBridge.litToTnps_eval` is now
```lean
litToTnps_eval : ∀ α l, 1 ≤ l.var →
  litTrue α (litToTnps (OLit.ofG1 l)) = G1.Lit.eval α l
```
(previously `litTrue α (litToTnps l) = …`) — because `litToTnps` no longer takes
a raw `G1.Lit` but a wrapped `OLit`. All *dependent* statements
(`clauseToTnps_csat`, `cnfToTnps_fsat`, `cnfToTnps_sat`, `enc_bounds*`,
`prod_accept`, `Ale04.encCnf`) are **unchanged**, since `clauseToTnps`/`cnfToTnps`
keep their `G1.Clause`/`G1.Cnf` signatures and behaviour.

`#check` of the wrapped conversions (verbatim):
```
litToTnps : OLit → Lit
OLit : Type
OLit.ofG1 : G1.Lit → OLit
Bridge.tLitZ : Bridge.ZLit → Lit
Bridge.ZLit : Type
Bridge.tLit : G1.Lit → Lit
```

**Guard (scratch file, discarded).** `/tmp/guard.lean`:
```lean
import ProdBridge
def oneLit : ProdBridge.OLit := ⟨false, ⟨1⟩⟩
def bad : Lit := Bridge.tLitZ oneLit   -- one-based literal into zero-based conversion
```
Compile error (verbatim):
```
/tmp/guard.lean:5:30: error: Application type mismatch: The argument
  oneLit
has type
  ProdBridge.OLit
but is expected to have type
  Bridge.ZLit
in the application
  Bridge.tLitZ oneLit
```
The `OLit` (one-based) is not a `ZLit` (zero-based): the mix-up is now a type
error.  The scratch file was discarded (it is not part of the tree).

**Axioms of the conversions:** `litToTnps`, `Bridge.tLitZ`, `Bridge.tLit` all
"depend on no axioms".

**Fixtures still accepted** after the refactor (verbatim):
```
add_comm_8.cert: checkStr = SOME Term.eq 8 (Term.add 8 (Term.var 8 121) (Term.var 8 122)) (Term.add 8 (Term.var 8 122) (Term.var 8 121)) (steps 1, blobs 2)
sub_add_64.cert: checkStr = SOME Term.eq 64 (Term.sub 64 (Term.add 64 (Term.var 64 121) (Term.var 64 122)) (Term.var 64 122)) (Term.var 64 121) (steps 1, blobs 2)
```
