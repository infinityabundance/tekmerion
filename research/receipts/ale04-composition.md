# ALE.04 — composing native word-checker soundness in the model (Lean 4.29.1, core only)

**Task.** Compose the verified pieces (`G1` bit-blaster, `Ale02` hint-directed
LRAT checker, `Tnps` abstract logic, `G2More` certificate parser) into a model of
the native checker, and prove:

1. **`modelCheck_sound`** — an accepted proposition is `Tnps.Valid` (never
   weakened to "satisfiable" or "not unsat");
2. **`modelCheck_bound`** — the accepted `P` is *exactly* the theorem step's
   conclusion (an equality on the returned value, not merely "some valid
   proposition");
3. at least three hostile inputs are refused (perturbed LRAT, CNF blob that is
   not `blast`, dangling premise), plus a non-vacuity witness that the checker
   *does* accept a genuine step.

**Files.**
- `verification/tnps/Ale04.lean` (new)
- `research/receipts/ale04-composition.md` (this file)

No other file was modified. No commits were made.

**Toolchain.** `~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean`,
Lean 4 core only. No Mathlib, no `lake`, no network, no Python.
No `sorry`, `admit`, `axiom`, `unsafe`, or `native_decide` in any proof.
`grep` for those tokens matches only the header comment lines 49–50 (a
disclaimer sentence), never a proof.

---

## 1. Architecture (two layers)

### Layer A — the core, proved here

A *relational* checker over a list of modelled certificate steps `MStep`
(`import Ale04`).

* `MStep` = `{ id : Nat, rule : MRule, concl : G2More.TyProp,
  hty : HasType (toTnps concl.val.val) .bool }`.  Each step therefore carries
  its *typed* conclusion (`G2More.TyProp`, the parsed certificate term) already
  translated into `Tnps.Term` by `toTnps`, together with a typing witness for
  the translated Boolean conclusion.
* `MRule` mirrors `Cert.Checked`'s rules:
  - `refl` — conclusion `eq n t t`;
  - `sym p` — premise `eq n a b`, conclusion `eq n b a`;
  - `trans p q` — premises `eq n a b`, `eq n b c`, conclusion `eq n a c`;
  - `congr p` — premise `eq n a b`, conclusion replaces one `add`/`sub`
    operand by an equal term (both slots, `op : Bool` selecting `add`/`sub`);
  - `bitblast cnf lrat fuel` — `cnf = Cert.blast (conclOf s)` (which
    bit-blasts the **negation** of the conclusion) **and** the attached LRAT
    hint list is `Ale02.HAccepted fuel lrat (initLive cnf) L` for some live set
    `L` ending with the empty clause.
* `MChecked` checks steps in order; premise indices point to earlier steps
  (`p < ss.length`), so the checked DAG is acyclic by construction, exactly as
  in `Cert.Checked`.
* `initLive : CNF → Lrat.Live` numbers the clauses `0, 1, …` (the canonical
  initial LRAT live set), with `initLive_cnf : (initLive F).cnf = F` and
  `initLive_id_lt : (i,C) ∈ initLive F → i < F.length`.
* `ModelAccepts ss i P := MChecked ss ∧ ∃ s, theoremStep ss i = some s ∧
  P = conclOf s`.  The `∃ s` conjunct is what makes `modelCheck_bound`
  meaningful: a checker that returned *some* valid theorem would satisfy
  soundness but not this bound.

`mchecked_sound` proves, for every step of a checked list, `HasType (conclOf s)
.bool ∧ Valid (conclOf s)`; `modelCheck_sound` and `modelCheck_bound` are the
headline corollaries.  The `bitblast` rule is discharged by the reusable
`bitblast_rule_sound` (`Ale02.hint_checker_sound` gives `Unsat cnf`, then
`Tnps.Cert.blast_sound_derived` gives `Valid`).

### Layer B — declared gap (not implemented)

Composing with `G2More.parseCert` on a certificate **string** is deliberately
not attempted.  The exact obstructions (also recorded in the file header):

* **(a) Typing bridge.**  `G2More` terms are `RawTerm` with `Str` names; the
  abstract logic uses `Term` with `Nat` names.  The translation `toTnps` is
  present, but `WellTyped t = true → HasType (toTnps t) (tyOf t)` is **not**
  proved for all constructors (only the concrete `eq` used for non-vacuity), and
  `toTnps` on `.var` uses `nameNat s = s.length`, which is **not injective** —
  distinct certificate names can collide.  This is a modelling choice, not a
  proved refinement.
* **(b) Blob decoding + digest correspondence.**  The `bitblast` rule needs
  `cnf = Cert.blast (negated conclusion)`, a structural equality with the
  *computed* `Tnps.CNF`.  The certificate stores CNF/LRAT as a byte payload plus
  an *uninterpreted* `digestBytes` field.  There is (i) no byte→`Tnps.CNF`
  decoder here, (ii) no proof that such a decoder inverts the canonical DIMACS
  renderer, and (iii) no connection between the declared digest and the
  payload, because `digestBytes`/SHA-256 is modelled as an uninterpreted
  function with no axioms.

No string-level `modelCheck : Str → Option _` is claimed.  The proved object is
the relational `ModelAccepts`/`MChecked` of Layer A.

---

## 2. Theorem signatures (verbatim from `#check`)

```
@Ale04.modelCheck_sound : ∀ {ss : List Ale04.MStep} {i : Nat} {P : Term}, Ale04.ModelAccepts ss i P → Valid P
@Ale04.modelCheck_bound : ∀ {ss : List Ale04.MStep} {i : Nat} {P : Term},
  Ale04.ModelAccepts ss i P → ∃ s, Ale04.theoremStep ss i = some s ∧ P = Ale04.conclOf s
Ale04.bitblast_rule_sound : ∀ (P : Term),
  HasType P Ty.bool →
    ∀ (cnf : CNF) (lrat : List Ale02.HStep) (fuel : Nat) (L : Lrat.Live),
      cnf = Cert.blast P → Ale02.HAccepted fuel lrat (Ale04.initLive cnf) L → [] ∈ L.cnf → Valid P
Ale04.hostile_dangling : ¬Ale04.MChecked [Ale04.truStep 1 (Ale04.MRule.sym 5)]
@Ale04.hostile_cnf : ∀ {P : Term}, ¬Ale04.ModelAccepts [Ale04.truStep 1 (Ale04.MRule.bitblast [] [] 0)] 1 P
@Ale04.hostile_lrat : ∀ {P : Term}, ¬Ale04.ModelAccepts [Ale04.perturbStep] 1 P
Ale04.accepts_reflXX : Ale04.ModelAccepts [Ale04.reflXX] 1 (Ale04.conclOf Ale04.reflXX)
Ale04.nonvacuous : Valid (Ale04.conclOf Ale04.reflXX)
```

Supporting lemmas (also fully proved): `initLiveFrom_cnf`, `initLive_cnf`,
`initLiveFrom_id_lt`, `initLive_id_lt`, `blast_ne_nil` (the encoder always
appends a final unit clause, so `Cert.blast P ≠ []`), `mpremise_facts`,
`mchecked_sound`, `theoremStep_mem`, `mchecked_inv`, `mchecked_single_inv`.

### Hostile inputs (what each exercises)

| name | shape | refusal mechanism |
|---|---|---|
| `hostile_dangling` | one `sym` step whose premise index `5` exceeds the empty prefix | premise-index bound `p < ss.length` fails (`mchecked_single_inv`) |
| `hostile_cnf` | one `bitblast` step with the **empty** CNF blob | `cnf = Cert.blast P` impossible by `blast_ne_nil` |
| `hostile_lrat` | `bitblast` with CNF `Cert.blast tru` but an LRAT that **deletes** id = `(Cert.blast tru).length` | `Ale02.haccepted_del_live` forces the deleted id into `initLive`, contradicting `initLive_id_lt` (`i < i`) |

### Non-vacuity

`accepts_reflXX` exhibits a genuine accepted step: the `refl` step concluding
`eq bv1 (var bv1 x) (var bv1 x)` (`reflXX`), whose `concl` is a real
`G2More.TyProp` (`eqXXProp`, with `WellTyped = true` by `decide`) and whose
`hty` is built from `HasType.var`.  `nonvacuous` then yields `Valid` of its
conclusion through `modelCheck_sound`, so the acceptance relation is inhabited.

---

## 3. What each layer relies on (proved vs assumed)

| component | used for | status |
|---|---|---|
| `G1.blast_equiv` / `G1.blast` | via `Tnps.Cert.blast` and `blast_sound_derived` | **proved** (no hypotheses) |
| `Tnps.Cert.blast_sound_derived : ∀ P, HasType P .bool → Unsat (blast P) → Valid P` | `bitblast` rule | **proved** (no hypotheses) |
| `Ale02.hint_checker_sound` | `bitblast` rule: accepted hints ⇒ `Unsat` of the initial CNF | **proved** |
| `Ale02.haccepted_del_live` | `hostile_lrat` | **proved** |
| `G2More.parseCert` (P1–P4) | Layer B only | **proved**, but **not used** in Layer A |
| `G2More.conclTru`, `TyProp`, `RawTerm`, `WellTyped`, `widthOf` | typed conclusions | **definitions** from the proved parser; `WellTyped` reduced by `decide` on the concrete `eqXX` |
| `Tnps.eval`, `Valid`, `HasType`, `valid_eq_iff`, `Unsat` | semantics | **definitions** / proved lemmas |

Everything Layer A touches is either a definition or a theorem with no
hypotheses; the only remaining assumption class is the Lean core axioms
(`propext`, `Classical.choice`, `Quot.sound`), listed per theorem below.

---

## 4. Verbatim outputs

### `lean --version`

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

### Build chain (real import graph)

```
lean -o G1.olean G1.lean  -> rc=0
LEAN_PATH=. lean -o Tnps.olean Tnps.lean  -> rc=0
lean -o G2.olean G2.lean  -> rc=0
LEAN_PATH=. lean -o G2More.olean G2More.lean  -> rc=0
LEAN_PATH=. lean -o Ale02.olean Ale02.lean  -> rc=0
LEAN_PATH=. lean Ale04.lean  -> rc=0
```

(`Tnps` imports `G1`; `G2More` imports `G2`; `Ale02` imports `Tnps`; `Ale04`
imports `Tnps`, `G2More`, `Ale02`.)

### `LEAN_PATH=. lean Ale04.lean` — output (verbatim)

```
@Ale04.modelCheck_sound : ∀ {ss : List Ale04.MStep} {i : Nat} {P : Term}, Ale04.ModelAccepts ss i P → Valid P
@Ale04.modelCheck_bound : ∀ {ss : List Ale04.MStep} {i : Nat} {P : Term},
  Ale04.ModelAccepts ss i P → ∃ s, Ale04.theoremStep ss i = some s ∧ P = Ale04.conclOf s
Ale04.bitblast_rule_sound : ∀ (P : Term),
  HasType P Ty.bool →
    ∀ (cnf : CNF) (lrat : List Ale02.HStep) (fuel : Nat) (L : Lrat.Live),
      cnf = Cert.blast P → Ale02.HAccepted fuel lrat (Ale04.initLive cnf) L → [] ∈ L.cnf → Valid P
Ale04.hostile_dangling : ¬Ale04.MChecked [Ale04.truStep 1 (Ale04.MRule.sym 5)]
@Ale04.hostile_cnf : ∀ {P : Term}, ¬Ale04.ModelAccepts [Ale04.truStep 1 (Ale04.MRule.bitblast [] [] 0)] 1 P
@Ale04.hostile_lrat : ∀ {P : Term}, ¬Ale04.ModelAccepts [Ale04.perturbStep] 1 P
Ale04.accepts_reflXX : Ale04.ModelAccepts [Ale04.reflXX] 1 (Ale04.conclOf Ale04.reflXX)
Ale04.nonvacuous : Valid (Ale04.conclOf Ale04.reflXX)
'Ale04.modelCheck_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.modelCheck_bound' depends on axioms: [propext]
'Ale04.bitblast_rule_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.hostile_dangling' depends on axioms: [propext, Quot.sound]
'Ale04.hostile_cnf' depends on axioms: [propext, Quot.sound]
'Ale04.hostile_lrat' depends on axioms: [propext, Quot.sound]
'Ale04.accepts_reflXX' depends on axioms: [propext, Quot.sound]
'Ale04.nonvacuous' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Every axiom list is a subset of `{propext, Classical.choice, Quot.sound}` — the
Lean core axioms only.  No `sorryAx`.

### `sorry` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale04.lean
49:  Lean 4 core only: no Mathlib, no lake, no `sorry`, no `admit`, no `axiom`,
50:  no `unsafe`, no `native_decide`.
```

The two matches are the header disclaimer sentence (lines 49–50); there is no
match inside any proof.

### `Tnps.lean` recompiled unchanged (tail)

```
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.blast_sound_derived' depends on axioms: [propext, Classical.choice, Quot.sound]
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
```

### `git status --short` (after deleting all `.olean`/`.ilean`)

```
?? verification/tnps/Ale04.lean
```

(The receipt file is the second new file; see the accompanying directory.)  No
tracked file changed; no commits.

---

## 5. What this does NOT establish

- **The Rust implementation does not implement `modelCheck`.**  `src/native/check.rs`
  is not proved to realise the rules `MRule` enumerates, nor the order they are
  applied in.  That refinement is **ALE.09**, and it is not attempted here.
- **SHA-256 is uninterpreted.**  `digestBytes` has no axioms; no collision
  resistance or digest-identity claim is made.  The structural equality used in
  the `bitblast` rule (`cnf = Cert.blast …`) is over parsed/computed values,
  not over bytes, so the real checker's *digest* comparison is not modelled.
- **No byte-level identity with `src/native/bitblast.rs`.**  `Cert.blast` is the
  verified `G1` encoder wrapped by `Tnps.Bridge`; that it emits the same clause
  list, in the same order, with the same variable numbering as the Rust
  bit-blaster is not proved (ALE.01 modelled only the invariance lemmas an
  emission proof would need).
- **Layer B is a gap, not a result.**  There is no `Str → Option _` `modelCheck`;
  the typing bridge `WellTyped → HasType ∘ toTnps` and the byte→`Tnps.CNF`
  decoder with digest correspondence (section 1) are the precise missing pieces.
  In particular `toTnps`'s `nameNat = length` is non-injective, so even the
  translation is a modelling choice, not a refinement.
- **No statement about the parser or the executable.**  The certificate-parser
  lemmas (ALE.03) are available but, by the gap above, are not wired into a
  string-level theorem; and nothing here is a statement about any compiled
  binary.
