# ALE.02 — hint-directed LRAT acceptance (Lean 4.29.1, core only)

**Task.** Prove that the hint-directed RUP check modelled on `src/native/lrat.rs`
is sound, and that its acceptance predicate implies `Tnps.Rup` for the live CNF.

**Files.**
- `verification/tnps/Ale02.lean` (new)
- `research/receipts/ale02-hint-directed-lrat.md` (this file)

No other file was modified. No commits were made.

**Toolchain.** `~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean`,
Lean 4 core only. No Mathlib, no `lake`, no network, no Python.
No `sorry`, `admit`, `axiom`, `unsafe`, or `native_decide` in any proof.
`grep` for those tokens matches only the header comment lines 50–51.

---

## 1. What is modelled

`src/native/lrat.rs` checks an addition `id C 0 hints 0` as follows:
initialise the partial assignment to falsify `C`, then for each hint id look up
the **live** clause and require it to be unit (exactly one unassigned literal),
assign that literal true, and accept only when the final hinted clause is a
conflict. The file is a refutation iff the final live set contains `[]`.
Deletions remove clauses from the live set.

`Ale02.lean` mirrors this at the token-free level:

| Rust construct | Lean model |
|---|---|
| live clause store keyed by id | `Lrat.Live = List (Nat × Clause)`, lookup by `Ale02.lookup` |
| initial falsifying assignment (later literal wins) | `Ale02.falsify : Clause → PartialAssign` |
| `check_rup` hint loop | `Ale02.checkHints : Live → PartialAssign → List Nat → Bool` |
| "unit clause, assign its literal" | `Tnps.scan`/`Tnps.assign` |
| deletion | `Lrat.Live.delete`, threaded by `HAccepted.del` / `HStep.del` |
| record loop, final empty clause | `HAccepted n ss L₀ L`, `[] ∈ L.cnf` |
| nothing after the empty clause | `Ale02.NoAfterEmpty`, a constructor hypothesis of `HAccepted` |

`checkHints` processes a single addition against a fixed live snapshot; the
whole-file loop is the inductive relation `HAccepted` (whose `.del` case moves to
`Live.delete i L`). Deletions therefore take effect exactly as in `lrat.rs`.

---

## 2. Theorem signatures (verbatim `#check` output)

Definitions:

```
falsify : Clause → PartialAssign
lookup : Lrat.Live → Nat → Option Clause
checkHints : Lrat.Live → PartialAssign → List Nat → Bool
HintsOK : Lrat.Live → PartialAssign → List Nat → Prop
HStep : Type
InRange : Nat → Clause → Prop
NoAfterEmpty : List HStep → Prop
HAccepted : Nat → List HStep → Lrat.Live → Lrat.Live → Prop
HintChain : CNF → PartialAssign → List Clause → Prop
Dom : PartialAssign → PartialAssign → Prop
NodupCnf : CNF → Prop
```

Item 1 (checker / relational specification):

```
@checkHints_ok : ∀ {L : Lrat.Live} (hs : List Nat) (σ : PartialAssign), checkHints L σ hs = true → HintsOK L σ hs
```

Item 2 (semantic soundness and the syntactic `Rup` bridge):

```
@hints_forces : ∀ {L : Lrat.Live} {σ : PartialAssign} {hs : List Nat} {α : TotalAssign},
  HintsOK L σ hs → Agrees σ α → FSat α L.cnf → False
@checkHints_semantic : ∀ {L : Lrat.Live} {C : Clause} {hs : List Nat},
  checkHints L (falsify C) hs = true → Lrat.Legal C → ∀ (α : TotalAssign), FSat α L.cnf → CSat α C
@HintChain.mono : ∀ {F F' : CNF} {σ : PartialAssign} {Ds : List Clause},
  (∀ (D : Clause), D ∈ F → D ∈ F') → HintChain F σ Ds → HintChain F' σ Ds
@hints_sound : ∀ {L : Lrat.Live} {C : Clause} {hs : List Nat},
  NodupCnf L.cnf → checkHints L (falsify C) hs = true → Lrat.Legal C → Lrat.NonTaut C → Rup L.cnf C
```

Item 3 (whole-file soundness):

```
haccepted_models : ∀ (α : TotalAssign) {n : Nat} {ss : List HStep} {L L' : Lrat.Live},
  HAccepted n ss L L' → FSat α L.cnf → FSat α L'.cnf
@hint_checker_sound : ∀ {n : Nat} {F : CNF} {L₀ : Lrat.Live} {ss : List HStep} {L : Lrat.Live},
  L₀.cnf = F → HAccepted n ss L₀ L → [] ∈ L.cnf → Unsat F
```

Item 4 (deletion soundness):

```
@delete_models : ∀ {α : TotalAssign} {L : Lrat.Live} {i : Nat}, FSat α L.cnf → FSat α (Lrat.Live.delete i L).cnf
@delete_sat : ∀ {L : Lrat.Live} {i : Nat}, Sat L.cnf → Sat (Lrat.Live.delete i L).cnf
@delete_unsat : ∀ {L : Lrat.Live} {i : Nat}, Unsat (Lrat.Live.delete i L).cnf → Unsat L.cnf
```

Item 5 (refusal lemmas):

```
@hint_live : ∀ {L : Lrat.Live} {σ : PartialAssign} {id : Nat} {rest : List Nat},
  checkHints L σ (id :: rest) = true → ∃ D, lookup L id = some D
@hint_mem_cnf : ∀ {L : Lrat.Live} {σ : PartialAssign} {id : Nat} {rest : List Nat},
  checkHints L σ (id :: rest) = true → ∃ D, (id, D) ∈ L ∧ D ∈ L.cnf
@haccepted_add_inrange : ∀ {n : Nat} {ss : List HStep} {L L' : Lrat.Live} {i : Nat} {C : Clause} {hints : List Nat},
  HAccepted n (HStep.add i C hints :: ss) L L' → InRange n C
@haccepted_add_fresh : ∀ {n : Nat} {ss : List HStep} {L L' : Lrat.Live} {i : Nat} {C : Clause} {hints : List Nat},
  HAccepted n (HStep.add i C hints :: ss) L L' → Lrat.Fresh i L
@haccepted_del_live : ∀ {n : Nat} {ss : List HStep} {L L' : Lrat.Live} {i : Nat},
  HAccepted n (HStep.del i :: ss) L L' → ∃ C, (i, C) ∈ L
@haccepted_noAfterEmpty : ∀ {n : Nat} {ss : List HStep} {L L' : Lrat.Live}, HAccepted n ss L L' → NoAfterEmpty ss
```

Also proved (support): `lookup_sound`, `lookup_live`, `litTrue_false_iff`,
`lit_eq_or_neg_of_var_eq`, `falsify_var_of_mem`, `agrees_falsify`,
`haccepted_add_legal`, `haccepted_add_nontaut`, `noAfterEmpty_tail`,
`noAfterEmpty_empty`, and the fuel-counting lemmas `varsOfCnf_length`,
`assignedCount_none`, `assignedCount_le_length`, `assignedCount_mono`,
`assignedCount_assign_ge`, `litVar_mem_varsOfCnf`, `litTrueP_none_var`,
`propagate_fix_steps`, `propagate_genuine`, `litCount_append`,
`litCount_map_singleton`.

### The key bridge

`Tnps.Rup F C` is defined by the *greedy* propagator `Tnps.propagate`, which
always takes the first unit clause. The hint loop may use a different order.
`hints_sound` closes the gap in two steps:

1. **Domination** (`fix_dom_chain`): if `σ_g` is a partial assignment that
   agrees with the hint run's assignment `σ` wherever `σ` is defined, and `σ_g`
   has no conflict and no unit clause in `F`, then no `HintChain F σ Ds` can
   exist. Every clause of the hint chain is satisfied or unit under `σ_g`, and
   the chain's final conflict clause is then a conflict under `σ_g`
   (`scan_dom_confl`, `scan_dom_unit_cases`, `Dom.assign`).
2. **Fuel is enough** (`propagate_fix_steps`, `propagate_genuine`): starting
   from the all-`none` assignment, each propagation step assigns a variable that
   was unassigned, so after `n` steps either at least `n` variables of the CNF
   are assigned or the run stops at a genuine fixpoint. With
   `fuel = litCount F + C.length + 1 > |varsOfCnf F|`, a `.fix` outcome must be
   genuine. The initial assignment for the bridge is `falsify C`, which under
   `Legal C` and `NonTaut C` assigns exactly the variables of `C`
   (`falsify_var_of_mem`); this is where the `Legal`/`NonTaut` hypotheses are
   used.

The chain uses only clauses of the live CNF, while `propagate` runs on
`L.cnf ++ C.map (fun l => [negLit l])`; `HintChain.mono` lifts the chain to the
larger CNF.

### Correspondence: Rust refusal ⇒ Lean theorem

| Rust refusal | Meaning | Lean witness |
|---|---|---|
| R-L01 / R-L04 | line/grammar, canonical integer | out of scope (parser, ALE.03) |
| R-L02 | truncated file / missing final newline | out of scope (parser, ALE.03) |
| R-L03 | record follows the empty clause | `NoAfterEmpty` + `haccepted_noAfterEmpty` (side condition of `HAccepted`) |
| R-L05 | literal zero or out of range | `InRange` + `haccepted_add_inrange`; `Legal` (non-zero) in `haccepted_add_legal` |
| R-L06 | clause id reused | `Lrat.Fresh` + `haccepted_add_fresh` |
| R-L07 | hint names no clause | `hint_live` / `lookup` = `none` makes `checkHints` false |
| R-L08 | hint names a deleted clause | `hint_live` against the current `Live`; `haccepted_del_live` for deletions |
| R-L09 | hinted clause satisfied / not unit / after conflict | `checkHints` returns `false`; `HintsOK` only admits `.unit`/final `.confl` |
| R-L10 | negative (RAT) hint | not representable: hints are `List Nat`; RAT is outside the fragment |
| R-L11 | propagation does not reach a conflict | `checkHints … = true` is the acceptance hypothesis; `hints_sound` proves it implies `Rup` |
| R-L12 | repeated literal / tautology | `NodupCnf` (hypothesis of `hints_sound`) and `NonTaut` |
| R-L13 | no empty clause derived | `[] ∈ L.cnf` is a hypothesis of `hint_checker_sound` |

---

## 3. Verbatim outputs

### Version and build chain

```
$ ~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)

$ lean -o G1.olean G1.lean
exit=0
… (G1.lean's own #print axioms audit; last lines)
'G1.encB_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encB_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blast_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]

$ LEAN_PATH=. lean -o Tnps.olean Tnps.lean
exit=0
… (Tnps.lean's own audit; last lines)
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion

$ LEAN_PATH=. lean Ale02.lean
exit=0
```

### `#print axioms` (full `Ale02.lean` output)

```
'Ale02.checkHints_ok' depends on axioms: [propext]
'Ale02.lookup_sound' depends on axioms: [propext]
'Ale02.lookup_live' depends on axioms: [propext, Quot.sound]
'Ale02.hints_forces' depends on axioms: [propext, Quot.sound]
'Ale02.litTrue_false_iff' depends on axioms: [propext]
'Ale02.lit_eq_or_neg_of_var_eq' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.falsify_var_of_mem' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.agrees_falsify' depends on axioms: [propext]
'Ale02.checkHints_semantic' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.haccepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.hint_checker_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale02.delete_models' depends on axioms: [propext, Quot.sound]
'Ale02.delete_sat' depends on axioms: [propext, Quot.sound]
'Ale02.delete_unsat' depends on axioms: [propext, Quot.sound]
'Ale02.hint_live' depends on axioms: [propext]
'Ale02.hint_mem_cnf' depends on axioms: [propext, Quot.sound]
'Ale02.haccepted_add_legal' depends on axioms: [propext]
'Ale02.haccepted_add_nontaut' depends on axioms: [propext]
'Ale02.haccepted_add_inrange' depends on axioms: [propext]
'Ale02.haccepted_add_fresh' depends on axioms: [propext]
'Ale02.haccepted_del_live' depends on axioms: [propext]
'Ale02.noAfterEmpty_tail' does not depend on any axioms
'Ale02.noAfterEmpty_empty' does not depend on any axioms
'Ale02.HintChain.mono' depends on axioms: [propext]
'Ale02.haccepted_noAfterEmpty' depends on axioms: [propext]
'Ale02.hints_sound' depends on axioms: [propext, Quot.sound]
```

Every line lists only the Lean core axioms `propext`, `Classical.choice`,
`Quot.sound`, or nothing.

### `sorry` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale02.lean
50:  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
51:  no `unsafe`, no `native_decide`.
grep_exit=0
```

Both matches are the header comment; no proof contains any of these tokens.

### `git status --short`

See the final report (only `verification/tnps/Ale02.lean` and this receipt are
new; no `.olean`/`.ilean` is left behind).

---

## 4. What this does NOT establish

1. **The Rust code is not proved to implement this algorithm.** This is a model
   of `check_rup`/the line loop of `src/native/lrat.rs`, not a refinement proof.
   That is ALE.09. Nothing here says the compiled binary emits these steps or
   makes these decisions.
2. **No parser statement.** Tokens, canonical integers, line grammar and the
   final-newline rule are out of scope (ALE.03; see the G2 work for the abstract
   grammar). The model starts from already-typed records.
3. **Live-clause lookup is a `List`,** scanned from the front, not the Rust
   `BTreeMap`. `Fresh` rules out id reuse, so lookup is single-valued on
   accepted states; the representation difference is not itself proved
   equivalent to `BTreeMap` semantics.
4. **Negative (RAT) hints are unrepresentable** in the model (`List Nat`), so
   R-L10 is excluded by typing rather than checked.
5. **`hints_sound` assumes `NodupCnf L.cnf`.** This is the grammatical
   R-L12 precondition (no clause repeats a literal) and is stated explicitly in
   the theorem, not silently. A live set that repeats a literal is outside the
   proved fragment.
6. **Nothing about `top`/CNF emission**, no byte-level identity with any Rust
   output, and no statement about the executable's exit codes or file I/O.
