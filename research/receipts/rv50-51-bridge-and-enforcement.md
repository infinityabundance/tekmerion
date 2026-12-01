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
