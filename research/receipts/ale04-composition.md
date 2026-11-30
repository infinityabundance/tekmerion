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

---

# Part II — RV.1 / RV.2 corrections (P0 fixes)

This part **supersedes** two claims above and repairs them. In particular the
last bullet of §5 ("`toTnps`'s `nameNat = length` is non-injective") is now
**false** of the current tree: `nameNat` is injective and that is proved. The
two defects were real; both are fixed below and every previously stated theorem
still compiles.

## 6. The two defects

1. **RV.1 — non-injective name encoding.**  The old
   `def nameNat (s : G2.Str) : Nat := s.length` collapsed names of equal
   length: `"x"` and `"y"` both mapped to `1`, so the correct-vs-wrong
   distinction `x = y` became the tautology `v₁ = v₁`.  Any theorem that only
   held because names collapsed is suspect; the fix makes the translation a
   genuine injection.
2. **RV.2 — zero-based LRAT numbering.**  The old
   `def initLive (F : CNF) := initLiveFrom F 0` numbered the initial clauses
   `0 … n−1`, but `src/native/lrat.rs:146` inserts `(i + 1) as u64`, i.e.
   `1 … n`.  A model that accepts a record naming clause `0` is not the
   production checker; in the Rust reader `0` terminates a hint list and is
   never a clause id.

## 7. RV.1 — the new injective encoding

`nameNat` is now a little-endian base-`encBase` positional encoding with digits
`c.toNat + 1 ∈ 1 … encBase−1` (the `+1` and `encBase > 2^32` make the empty
list the only name encoded as `0`):

```
def encBase : Nat := 4294967297

def nameNat : G2.Str → Nat
  | [] => 0
  | c :: cs => (c.toNat + 1) + nameNat cs * encBase
```

Injectivity is proved structurally by reading back the low digit (`% encBase`)
and the high part (`/ encBase`), using `Nat.add_mul_mod_self_right`,
`Nat.add_mul_div_right`, `Nat.mod_eq_of_lt`, `Nat.div_eq_of_lt`, and
`Char.ofNat_toNat` (which makes `Char.toNat` injective, since
`Char.val : UInt32`):

```
Ale04.char_toNat_lt : ∀ (c : Char), c.toNat < 2 ^ 32
Ale04.char_toNat_succ_lt : ∀ (c : Char), c.toNat + 1 < encBase
Ale04.char_toNat_inj : ∀ {a b : Char}, a.toNat = b.toNat → a = b
Ale04.nameNat_injective : Function.Injective Ale04.nameNat
```

There is **no silent weakening**: `toTnps` is unchanged structurally; only
`nameNat`'s body changed, and the injectivity obligation it created was
discharged.

### Adversarial controls (all previously false, now proved)

```
Ale04.nameNat_x_ne_y : Ale04.nameNat ['x'] ≠ Ale04.nameNat ['y']
Ale04.nameNat_abcde_ne_abcdf :
  Ale04.nameNat ['a','b','c','d','e'] ≠ Ale04.nameNat ['a','b','c','d','f']
Ale04.trans_eq_xy_not_refl :
  ¬∃ t, Ale04.toTnps (G2More.RawTerm.eq 8
          (G2More.RawTerm.var 8 ['x']) (G2More.RawTerm.var 8 ['y']))
        = Term.eq 8 t t
```

`trans_eq_xy_not_refl` is the sharp control: the translation of
`(eq bv8 (var bv8 "x") (var bv8 "y"))` is `eq 8 (var 8 (nameNat "x"))
(var 8 (nameNat "y"))`, and it is provably **not** of the form `eq 8 t t`;
if it were, injecting twice would force `nameNat "x" = nameNat "y"` against
`nameNat_x_ne_y`.

`eqXX_hty`/`reflXX_shape` (the non-vacuity witness) were updated from the literal
variable index `1` to `nameNat ['x']`, since the old `1` only matched because
`nameNat ['x'] = 1` under the length encoding.  The rest of `mchecked_sound`
et al. treat `toTnps` abstractly and recompiled unchanged.

## 8. RV.2 — one-based initial live set

```
def initLive (F : CNF) : Lrat.Live := initLiveFrom F 1
```

The id-bound lemma and the zero-refusals:

```
Ale04.initLive_id_bounds :
  ∀ {F : CNF} {i : Nat} {C : Clause}, (i, C) ∈ Ale04.initLive F → 1 ≤ i ∧ i ≤ List.length F
  -- via  initLive_id_ge : 1 ≤ i   and   initLive_id_le : i ≤ F.length
Ale04.initLive_no_zero : ∀ (F : CNF) (C : Clause), ¬ (0, C) ∈ Ale04.initLive F
Ale04.initLive_lookup_zero : ∀ (F : CNF), Ale02.lookup (Ale04.initLive F) 0 = none
```

**Negative control (a record naming clause `0`).**  Two forms, both proved:

```
-- a deletion of id 0 in an accepted step is impossible:
Ale04.hostile_lrat : ∀ {P : Term}, ¬ Ale04.ModelAccepts [Ale04.perturbStep] 1 P
   -- perturbStep = bitblast (Cert.blast tru) [HStep.del 0] 0
   -- from  Ale02.haccepted_del_live : ∃ C, (0, C) ∈ initLive …  vs  initLive_id_ge : 1 ≤ 0

-- a hint list beginning with 0 cannot be accepted from the initial live set:
Ale04.haccepted_hint_zero_refused :
  ∀ {n F ss L' i C rest},
    ¬ Ale02.HAccepted n (Ale02.HStep.add i C (0 :: rest) :: ss) (Ale04.initLive F) L'
   -- via  haccepted_add_checkHints  +  Ale02.hint_mem_cnf  +  initLive_no_zero
```

This matches `src/native/lrat.rs`: `0` terminates the hint list and is never a
clause id, so any record that *names* `0` (as a deletion or as a hint) is
refused by the live-id discipline.

**Reconciliation with `Ale02`.**  `Ale02` was **not modified** (it is identical
at HEAD; `git status` shows only `Ale04.lean`).  Inspected: `Ale02.checkHints`
looks hints up in the live set and returns `false` for a non-live id, and
`Ale02.Fresh`/`Legal`/`InRange`/`NonTaut` are about *literals*, never about
clause ids being `0`- or `1`-based.  There is no zero-based assumption to
reconcile: `0` is simply "not a live id", which is exactly the Rust
terminator's effect.  The refused record is modelled with `Ale02` unchanged.

**Removed lemma.**  The old `initLive_id_lt : (i,C) ∈ initLive F → i < F.length`
was a zero-based helper whose statement is **false** under the one-based set
(id `|F|` is now valid).  It was therefore replaced by `initLive_id_ge` /
`initLive_id_le` / `initLive_id_bounds`; the only former user (`hostile_lrat`)
now uses `initLive_id_ge`.  No stated headline theorem (`modelCheck_sound`,
`modelCheck_bound`, `mchecked_sound`) was weakened; only this internal helper
whose old statement was wrong changed.

## 9. Verbatim outputs (post-fix)

### `lean --version`

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

### Build chain (exit codes)

```
lean -o G1.olean G1.lean -> rc=0
LEAN_PATH=. lean -o Tnps.olean Tnps.lean -> rc=0
lean -o G2.olean G2.lean -> rc=0
LEAN_PATH=. lean -o G2More.olean G2More.lean -> rc=0
LEAN_PATH=. lean -o Ale02.olean Ale02.lean -> rc=0
LEAN_PATH=. lean Ale04.lean -> rc=0
```

### `LEAN_PATH=. lean Ale04.lean` — `#check` / `#print axioms` (verbatim)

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
Ale04.nameNat_injective : Function.Injective Ale04.nameNat
Ale04.nameNat_x_ne_y : Ale04.nameNat ['x'] ≠ Ale04.nameNat ['y']
Ale04.nameNat_abcde_ne_abcdf : Ale04.nameNat ['a', 'b', 'c', 'd', 'e'] ≠ Ale04.nameNat ['a', 'b', 'c', 'd', 'f']
Ale04.trans_eq_xy_not_refl : ¬∃ t,
    Ale04.toTnps (G2More.RawTerm.eq 8 (G2More.RawTerm.var 8 ['x']) (G2More.RawTerm.var 8 ['y'])) = Term.eq 8 t t
@Ale04.initLive_id_bounds : ∀ {F : CNF} {i : Nat} {C : Clause}, (i, C) ∈ Ale04.initLive F → 1 ≤ i ∧ i ≤ List.length F
Ale04.initLive_no_zero : ∀ (F : CNF) (C : Clause), ¬(0, C) ∈ Ale04.initLive F
Ale04.initLive_lookup_zero : ∀ (F : CNF), Ale02.lookup (Ale04.initLive F) 0 = none
@Ale04.haccepted_hint_zero_refused : ∀ {n : Nat} {F : CNF} {ss : List Ale02.HStep} {L' : Lrat.Live} {i : Nat}
  {C : Clause} {rest : List Nat}, ¬Ale02.HAccepted n (Ale02.HStep.add i C (0 :: rest) :: ss) (Ale04.initLive F) L'
'Ale04.modelCheck_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.modelCheck_bound' depends on axioms: [propext]
'Ale04.bitblast_rule_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.hostile_dangling' depends on axioms: [propext, Quot.sound]
'Ale04.hostile_cnf' depends on axioms: [propext, Quot.sound]
'Ale04.hostile_lrat' depends on axioms: [propext, Quot.sound]
'Ale04.accepts_reflXX' depends on axioms: [propext, Quot.sound]
'Ale04.nonvacuous' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.nameNat_injective' depends on axioms: [propext, Quot.sound]
'Ale04.nameNat_x_ne_y' depends on axioms: [propext, Quot.sound]
'Ale04.nameNat_abcde_ne_abcdf' depends on axioms: [propext, Quot.sound]
'Ale04.trans_eq_xy_not_refl' depends on axioms: [propext, Quot.sound]
'Ale04.initLive_id_bounds' depends on axioms: [propext, Quot.sound]
'Ale04.initLive_no_zero' depends on axioms: [propext, Quot.sound]
'Ale04.initLive_lookup_zero' depends on axioms: [propext, Quot.sound]
'Ale04.haccepted_hint_zero_refused' depends on axioms: [propext, Quot.sound]
LEAN_PATH=. lean Ale04.lean -> rc=0
```

Every axiom list is a subset of `{propext, Classical.choice, Quot.sound}` — the
Lean core axioms only.  No `sorryAx`.

### `sorry` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale04.lean
69:  Lean 4 core only: no Mathlib, no lake, no `sorry`, no `admit`, no `axiom`,
70:  no `unsafe`, no `native_decide`.
```

Only the header disclaimer (lines 69–70); no proof-level match.  `Ale02.lean`
was not touched, so no scan is needed there.

### `git status --short` (after deleting all `.olean`/`.ilean`)

```
 M verification/tnps/Ale04.lean
```

(plus this receipt once committed by the orchestrator).  `Ale02.lean`,
`Tnps.lean`, `G1.lean`, `G2.lean`, `G2More.lean` are unchanged.  No oleans
remain.  No commits.

## 10. What Part II still does NOT establish

- The fixes are still **not** a refinement to `src/native/*.rs`; the Rust
  implementation is not proved to implement `modelCheck` (ALE.09).
- The name translation is now **injective**, but the full typing bridge
  `WellTyped → HasType ∘ toTnps` remains unproved for all constructors; only the
  `eq` used for non-vacuity is instantiated.  Layer B remains a named gap for
  the byte-decoding / digest reasons of §1(b).
- One-based numbering is modelled (matching `lrat.rs:146`), but the *reader's*
  treatment of `0` as a terminator is modelled as "`0` is not a live id", not as
  a byte-level parser refinement — the parser refinement is ALE.03/G3 and the
  Rust refinement is ALE.09.
- SHA-256 / `digestBytes` remains uninterpreted, and the structural equality
  used in the `bitblast` rule is over parsed/computed values, not bytes.

---

# Part III — Layer B (RV.3): the string-level checker

Layer B composes the verified pieces into a checker over **certificate text**
`G2.Str`, not over an already-parsed certificate.  The pipeline is:

1. `G2More.parseCert : G2.Str → Option TyCert` (the proved certificate parser; a
   `TyCert` carries `WellFormedCert = true`);
2. for each `bitblast` step, look up the referenced blobs by `(kind, digest)`
   (`findBlob`), turn the payload **bytes** into text (`bytesToStr`), then
   decode:
   - the CNF blob via `decodeCnf` (DIMACS `parseCnf` → `toG1Cnf : CnfRaw → G1.Cnf`
     → `Bridge.tCnf : G1.Cnf → CNF`), keeping the declared variable count as the
     `HAccepted` range bound;
   - the LRAT blob via `decLratBlob` (`G2.parseFile` → `fileToHSteps :
     G2.File → List Ale02.HStep`, flattening a multi-id `d … 0` deletion into
     single-id `HStep.del`s);
3. build the modelled steps (`buildStep`/`buildSteps`) and run the Layer A
   relation `MChecked`;
4. return the conclusion of the certificate's theorem step (found **by id** via
   `theoremStep`) iff `MChecked` holds.

```
Ale04.modelCheckStr : G2.Str → Option Term
@Ale04.modelCheckStr_sound :
  ∀ {s : G2.Str} {P : Term}, Ale04.modelCheckStr s = some P → Valid P
@Ale04.modelCheckStr_bound :
  ∀ {s : G2.Str} {P : Term}, Ale04.modelCheckStr s = some P →
    ∃ cert ss ts,
      G2More.parseCert s = some cert ∧
      Ale04.buildSteps cert.val cert.val.steps = some ss ∧
      Ale04.theoremStep ss cert.val.thm = some ts ∧ P = Ale04.conclOf ts
```

Both have **no `blast_sound` parameter** and no new axioms (`#print axioms`:
`propext, Classical.choice, Quot.sound`).

## Bridge lemmas (Part III)

```
Ale04.wellTyped_hasType :
  ∀ (t : G2More.RawTerm), G2More.WellTyped t = true → HasType (toTnps t) (sortOf t)
Ale04.tyProp_hasType :
  ∀ (q : G2More.TyProp), HasType (toTnps q.val.val) .bool
Ale04.litToG1_eval :
  ∀ (α : Nat → Bool) (l : G2.Lit), G1.Lit.eval α (litToG1 l) = g2LitEval α l
Ale04.toG1Cnf_sat :
  ∀ (α : Nat → Bool) (c : G2More.CnfRaw),
    G1.Sat (toG1Cnf c) α ↔ ∀ C ∈ c.clauses, ∃ l ∈ C, g2LitEval α l = true
Ale04.decodeCnf_render :
  ∀ (a : G2More.TyCnf), decodeCnf (G2More.renderCnf a.val) = some (toG1Cnf a.val)
```

- **Typing bridge** (`wellTyped_hasType`): proved by induction over `RawTerm`
  (`sortOf` maps `tru/fls/not/eq ↦ bool`, `add/sub/var/const w ↦ bitvec w`); this
  replaces the earlier `eq`-only instantiation.  `tyProp_hasType` extracts the
  Boolean typing from `widthOf = none`.
- **CNF bridge** (`toG1Cnf_sat`, `litToG1_eval`): clause membership and
  satisfaction are preserved in both directions; `litToG1` maps DIMACS `±m` to
  `G1.Lit.pos/neg (m−1)` (the `−1` recalls `Lit.mag.val > 0`).
- **Decode/render** (`decodeCnf_render`): `decodeCnf` inverts the canonical
  DIMACS renderer on typed CNFs (from `G2More.parseCnf_render`).  Soundness does
  **not** need the converse (re-render) direction: the `bitblast` rule checks the
  decoded value against `Cert.blast …` *structurally*, so equality — not a
  textual round-trip — is what closes the proof.

## What Layer B does NOT establish (Part III)

- `MChecked` (and hence acceptance) is a **classical** relation
  (`Classical.propDecidable`), not an extracted algorithm: `modelCheckStr`
  decides the relational spec on the decoded data.  A computable, proof-producing
  checker (turning Boolean `checkHints`/shape runs into `HAccepted`/`ShapeOK`) is
  not built.  This is the honest algorithmic gap.
- `digestBytes` / SHA-256 is uninterpreted: blob↔digest identity is never used,
  and the checker does not relate the declared digest to the decoded content
  beyond the parse-time structural checks.
- The Rust implementation is not proved to implement `modelCheckStr` (ALE.09).

---

# Part IV — id-based premise lookup + final report (RV.3)

## IV.1 The defect

`atConcl ss p := (ss[p]?).map conclOf` looked a premise up **by position**, but
`src/native/cert.rs` resolves premises **by step id**.  The grammar only
guarantees strictly ascending, unique ids, so ids `5, 7` are legal and position
`5` need not exist.  The model thus had the wrong premise semantics and was
internally inconsistent with `theoremStep` (which already searched by id).

## IV.2 The fix — id lookup

```
def atConcl : List MStep → Nat → Option Term
  | [], _ => none
  | s :: ss, p => if s.id = p then some (conclOf s) else atConcl ss p

theorem atConcl_mem : ∀ (ss : List MStep) (p : Nat) (T : Term),
    atConcl ss p = some T → ∃ s ∈ ss, s.id = p ∧ conclOf s = T
```

`atConcl_mem` is the needed fact: a successful lookup returns the conclusion of a
step **that is a member of the prefix**, carrying the requested id (so with
unique ids the lookup is single-valued).  `mpremise_facts` now goes through it,
`ShapeOK` is unchanged in shape (it already called `atConcl ss p`), and
`MChecked.snoc`'s premise hypothesis changed from the positional bound
`∀ p ∈ s.premises, p < ss.length` to the id-existence form

```
(∀ p ∈ s.premises, ∃ t ∈ ss, t.id = p)
```

which mirrors "each premise id resolves to an earlier step".  `mchecked_inv`,
`mchecked_single_inv`, `hostile_dangling`, and the non-vacuity witness
`mchecked_reflXX` were updated accordingly.  The Layer B builder `buildStep` maps
`G2More.Rule.sym/trans/congr (p : Nat)` straight to `MRule.sym/trans/congr p`
(p is the premise **id** in the certificate), so it is consistent with the new
id lookup; no positional handling survives.

## IV.3 Two adversarial controls (both compile)

Prefix `advPrefix = [advStep5, advStep7]` (ids `5, 7`; positions `0, 1`):

```
Ale04.atConcl_id_5 : atConcl advPrefix 5 = some (conclOf advStep5)
Ale04.atConcl_id_7 : atConcl advPrefix 7 = some (conclOf advStep7)
Ale04.atConcl_position_1_refused : atConcl advPrefix 1 = none
Ale04.atConcl_position_0_refused : atConcl advPrefix 0 = none

-- (a) a premise naming an existing id is checked against *that* step:
Ale04.sym_by_id_checked :
  ShapeOK advPrefix { id := 9, rule := MRule.sym 5, concl := eqXXProp, hty := eqXX_hty }

-- (b) a premise naming a *position* that exists but is not an id is refused:
Ale04.sym_by_position_refused :
  ¬ ShapeOK advPrefix { id := 9, rule := MRule.sym 1, concl := eqXXProp, hty := eqXX_hty }
```

Under the old positional lookup, `atConcl advPrefix 1` would have returned step
`7`'s conclusion and `atConcl advPrefix 5` would have been `none`; both controls
would have been false.  They now hold, and they pin the id semantics.

## IV.4 Verbatim outputs (Part IV)

Toolchain:

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain (exit codes):

```
lean -o G1.olean G1.lean -> rc=0
LEAN_PATH=. lean -o Tnps.olean Tnps.lean -> rc=0
lean -o G2.olean G2.lean -> rc=0
LEAN_PATH=. lean -o G2More.olean G2More.lean -> rc=0
LEAN_PATH=. lean -o Ale02.olean Ale02.lean -> rc=0
LEAN_PATH=. lean Ale04.lean -> rc=0
```

`#check` / `#print axioms` for the Layer B and lookup targets (from the `Ale04`
compile):

```
@Ale04.modelCheckStr_sound : ∀ {s : G2.Str} {P : Term}, Ale04.modelCheckStr s = some P → Valid P
@Ale04.modelCheckStr_bound : ∀ {s : G2.Str} {P : Term},
  Ale04.modelCheckStr s = some P →
    ∃ cert ss ts,
      G2More.parseCert s = some cert ∧
        Ale04.buildSteps cert.val cert.val.steps = some ss ∧
          Ale04.theoremStep ss cert.val.thm = some ts ∧ P = Ale04.conclOf ts
'Ale04.modelCheckStr_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.modelCheckStr_bound' depends on axioms: [propext, Classical.choice, Quot.sound]

Ale04.atConcl : List Ale04.MStep → Nat → Option Term
Ale04.atConcl_mem : ∀ (ss : List Ale04.MStep) (p : Nat) (T : Term),
  Ale04.atConcl ss p = some T → ∃ s, s ∈ ss ∧ s.id = p ∧ Ale04.conclOf s = T
Ale04.atConcl_id_5 : Ale04.atConcl Ale04.advPrefix 5 = some (Ale04.conclOf Ale04.advStep5)
Ale04.atConcl_id_7 : Ale04.atConcl Ale04.advPrefix 7 = some (Ale04.conclOf Ale04.advStep7)
Ale04.atConcl_position_1_refused : Ale04.atConcl Ale04.advPrefix 1 = none
Ale04.atConcl_position_0_refused : Ale04.atConcl Ale04.advPrefix 0 = none
Ale04.sym_by_id_checked : Ale04.ShapeOK Ale04.advPrefix
  { id := 9, rule := Ale04.MRule.sym 5, concl := Ale04.eqXXProp, hty := Ale04.eqXX_hty }
Ale04.sym_by_position_refused : ¬Ale04.ShapeOK Ale04.advPrefix
    { id := 9, rule := Ale04.MRule.sym 1, concl := Ale04.eqXXProp, hty := Ale04.eqXX_hty }
'Ale04.atConcl_mem' depends on axioms: [propext]
'Ale04.atConcl_id_5' depends on axioms: [propext, Quot.sound]
'Ale04.atConcl_position_1_refused' depends on axioms: [propext, Quot.sound]
'Ale04.sym_by_id_checked' depends on axioms: [propext, Quot.sound]
'Ale04.sym_by_position_refused' depends on axioms: [propext, Quot.sound]
```

Every axiom list is a subset of `{propext, Classical.choice, Quot.sound}` — the
Lean core axioms only.  No `sorryAx`.

`sorry` scan:

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale04.lean
69:  Lean 4 core only: no Mathlib, no lake, no `sorry`, no `admit`, no `axiom`,
70:  no `unsafe`, no `native_decide`.
```

Only the header disclaimer (lines 69–70); no proof-level match.  All
`.olean`/`.ilean`/`.err` artefacts were deleted.

```
$ git status --short
 M verification/tnps/Ale04.lean
```
(plus this receipt, once committed by the orchestrator).

## IV.5 What Part IV establishes, and what it does not

**Established.**  This is the **first string-level accepted ⇒ valid theorem in
the model**: `modelCheckStr s = some P → Tnps.Valid P`, together with the exact
bound (`P` is the conclusion of the certificate's theorem step).  The checker is
over `G2.Str`, decodes blob **bytes** to CNF/LRAT, and premises are resolved by
**id** exactly as `cert.rs` does — confirmed by the two adversarial controls.

**Not established.**

- `MChecked` (hence acceptance) is a **classical relation**, not an extracted
  algorithm: `modelCheckStr` decides `MChecked ss` classically over the decoded
  data.  Building a computable Boolean checker that produces `HAccepted`/`ShapeOK`
  proofs is still open (the honest algorithmic gap).
- **SHA-256 / digests are uninterpreted.**  `digestBytes` has no axioms; the
  checker does not relate a declared digest to the decoded content via hashing.
  Structural equality (`decoded = Cert.blast …`) is what closes soundness, not a
  digest comparison.
- **No Rust refinement (ALE.09).**  `src/native/*.rs` is not proved to implement
  `bytesToStr`, the blob decoders, `buildSteps`, `atConcl`, or `modelCheckStr`.
- The `HAccepted` range bound is taken from the DIMACS header's `numVars`; this
  is a modelling choice, not tied to the Rust reader's bound variable.

# Part V — RV.12: computable acceptance

## V.1 The defect and the fix

`modelCheckStr` (Part III/IV) is `noncomputable`: acceptance was
`if _h : MChecked ss then … else none`, and `MChecked` is a `Prop` built from
`∃` and equalities, so the decision was classical.  RV.12 replaces the decision
by an executable Boolean `checkedB` and proves the two agree.

- **Boolean shape checks** (`§15.3–15.5`): `reflB`, `symB`, `transB`,
  `congrShapeB`/`congrB`, `hasEmptyB`, `bitblastB`, and `shapeOKB`, each with a
  proved `…_iff` against the corresponding `ShapeOK` alternative.  `congrShapeB`
  OR-s the two `congr` orientations (one per operand slot); `bitblastB` runs the
  deterministic `runHA` state machine and asks `hasEmptyB` of the result, bridged
  to `HAccepted` by `runHA_some_iff`.
- **Boolean sequential checker** (`§15.6`): `premiseMemB`, `checkedFrom`
  (prefix accumulator, premises resolved **by id** via `atConcl`-style membership)
  and `checkedB ss := checkedFrom [] ss`.
- **Equivalence** (`checkedB_iff`, both directions, proved): the forward
  direction is `checkedFrom_sound` (built with `MChecked.snoc`); the backward
  direction uses the singleton-append characterisation
  `checkedFrom_append_singleton` (proved by induction on the suffix, applying it
  at the shifted accumulator `acc ++ [a]`).
- **Computable checker** (`§15.7`): `def checkStr` — no `noncomputable`, its body
  is `parseCert` → `buildSteps` → `theoremStep` → `match checkedB ss with …`.  The
  `#eval` below demonstrates it executes.  Soundness `checkStr_sound` and bound
  `checkStr_bound` are re-proved for it, reusing `modelCheck_sound` through
  `checkedB_iff`.

`modelCheckStr` and `checkStr` have the **same acceptance semantics**: both
return a conclusion exactly when the decoded steps satisfy `MChecked ss`, by
`checkedB_iff`.  The only difference is *how* acceptance is decided (classical
`if _h: MChecked` versus executable `checkedB`).

## V.2 Execution evidence

A concrete one-step `refl` certificate for `(eq bv1 (var bv1 x) (var bv1 x))`
(`§15.8`) is accepted and its conclusion returned.  Because the real renderer
`G2.renderNat`/`renderCert` is well-founded recursion (kernel `decide` on
`renderNat 1` is stuck; verified separately), the positive results are proved
*structurally* via `parseCert_render` (P2 of `G2More`) together with the
generic lemmas `checkStr_of` / `modelCheckStr_of`, and the runtime result is
shown with `#eval` (the compiler evaluates the well-founded renderer):

```
Ale04.execCheck : Ale04.checkStr Ale04.execCertText = some (Ale04.toTnps Ale04.execTerm)
Ale04.execCheck_model : Ale04.modelCheckStr Ale04.execCertText = some (Ale04.toTnps Ale04.execTerm)

$ #eval Ale04.checkStr Ale04.execCertText
some (Term.eq 1 (Term.var 1 121) (Term.var 1 121))
```

(`121 = nameNat ['x'] = 'x'.toNat + 1`, so the returned proposition is exactly the
translated certificate conclusion.)

## V.3 Negative controls (each `checkStr = none`, proved)

```
Ale04.badMagic_refused : Ale04.checkStr
    ['B', 'A', 'D', '\n', 't', 'h', 'e', 'o', 'r', 'e', 'm', ' ', '1', '\n', 'e', 'n', 'd', '\n'] =
  none
Ale04.badOrder_refused : Ale04.checkStr (G2More.renderCert Ale04.badOrderCert) = none
Ale04.badBits_refused : Ale04.checkStr (G2More.renderCert Ale04.badBitsCert) = none
```

- `badMagic` is a literal string whose first line is `BAD` (wrong magic); it is
  refused at `parseCertLoose`, so `checkStr = none` by pure kernel evaluation.
- `badOrder` has steps with ids `2, 1` (descending), so `ascending` fails and
  `WellFormedCert badOrderCert = false` (proved by `decide`);
  `parseCert_render_not_wellFormed` then gives `parseCert = none`.
- `badBits` is a `bitblast` step whose referenced CNF digest has **no blob**
  (`blobs = []`), so `refHasBlob` fails, `WellFormedCert = false` (by `decide`),
  and `parseCert = none`.  (See the boundary note below: a *present-but-malformed*
  payload cannot be built in the kernel because `digestBytes` is opaque.)

## V.4 Verbatim outputs

```
$ ~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)

$ rm -f *.olean *.ilean
$ LEAN_PATH=. lean -o G1.olean G1.lean      ; echo $?   -> 0
$ LEAN_PATH=. lean -o Tnps.olean Tnps.lean  ; echo $?   -> 0
$ LEAN_PATH=. lean -o G2.olean G2.lean      ; echo $?   -> 0
$ LEAN_PATH=. lean -o G2More.olean G2More.lean ; echo $? -> 0
$ LEAN_PATH=. lean -o Ale02.olean Ale02.lean   ; echo $? -> 0
$ LEAN_PATH=. lean Ale04.lean                  ; echo $? -> 0
```

`#check` / `#print axioms` for the RV.12 theorems (verbatim):

```
Ale04.checkedB_iff : ∀ (ss : List Ale04.MStep), Ale04.checkedB ss = true ↔ Ale04.MChecked ss
Ale04.checkStr : G2.Str → Option Term
@Ale04.checkStr_sound : ∀ {s : G2.Str} {P : Term}, Ale04.checkStr s = some P → Valid P
@Ale04.checkStr_bound : ∀ {s : G2.Str} {P : Term},
  Ale04.checkStr s = some P →
    ∃ cert ss ts,
      G2More.parseCert s = some cert ∧
        Ale04.buildSteps cert.val cert.val.steps = some ss ∧
          Ale04.theoremStep ss cert.val.thm = some ts ∧ P = Ale04.conclOf ts
'Ale04.checkedB_iff' depends on axioms: [propext, Quot.sound]
'Ale04.checkStr_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.checkStr_bound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.execCheck' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.execCheck_model' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.badMagic_refused' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.badOrder_refused' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.badBits_refused' depends on axioms: [propext, Classical.choice, Quot.sound]
```

(All listed axioms — `propext`, `Classical.choice`, `Quot.sound` — are core
Lean axioms; no `sorryAx`, no `native_decide`.)

`sorry` scan on `Ale04.lean` (only comment matches, lines 69–70 of the header):

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale04.lean
69:  Lean 4 core only: no Mathlib, no lake, no `sorry`, no `admit`, no `axiom`,
70:  no `unsafe`, no `native_decide`.
```

```
$ git status --short
 M verification/tnps/Ale04.lean
```

(plus this receipt; all `.olean`/`.ilean` deleted — `.gitignore` does **not**
cover them, so they are removed rather than committed.)

## V.5 What Part V establishes, and what it does not

**Established.**  Acceptance is now **computable** (`checkStr`, `checkedB`) and
provably the same relation as the classical `MChecked` (`checkedB_iff`, both
directions).  Soundness (`checkStr_sound`) and the bound property
(`checkStr_bound`) are re-proved for the executable checker with no new axioms,
and the checker is exercised by `#eval` on a real rendered certificate.

**Not established / boundary.**

- **`digestBytes` / SHA-256 is uninterpreted.**  No hash property is used.  A
  *well-formed* certificate whose CNF blob is present but whose payload fails
  `decodeCnf` cannot be constructed in the kernel, because deciding
  `(b.digest = digestBytes b.bytes)` would require unfolding the `opaque`
  `digestBytes`.  The provable third control therefore uses an **absent** blob
  (dangling digest), which is refused at well-formedness (`refHasBlob`).
- **`MChecked` remains a classical relation.**  `checkedB_iff` shows that the
  executable Boolean accepts exactly the classical relation, but `checkedB` was
  *designed to mirror* `MChecked`; it is not extracted from it.  Every side
  condition is a decidable check (`Bool`), and the equivalence is proved, not
  assumed.
- **Which `Decidable` instances are used.**  All are *derived* from the
  `DecidableEq` instances already present on `Tnps.Term` (and on `Nat`/`Bool`),
  plus `Option`/`List` instance lifting; none is assumed as an axiom.  The
  `decide`-based controls (wrong magic, descending ids, dangling blob) reduce
  because `WellFormedCert` and the char comparisons are structural; the
  well-founded renderer is deliberately *not* reduced in the kernel.
- **No Rust refinement (ALE.09).**  `src/native/*.rs` is still not proved to
  implement `checkedB`, `checkStr`, the blob decoders, or the parser.  There is
  no byte-level identity with `src/native/bitblast.rs`/`cert.rs`.
- **No executable/binary statement.**  RV.12 is about the model; it does not
  assert that the compiled Rust binary computes `checkStr`.
