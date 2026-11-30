# RV.25 — CaDiCaL annotated deletions in the LRAT grammar

Status: **done** (with one scope note below). Extends `G2.Record` with the
CaDiCaL `--lrat` annotated deletion `<id> d <id>* 0`, adds a **separate**
production-conformance predicate, wires the erasure into the logical checker's
`NoAfterEmpty` precondition, and confirms the committed fixtures parse and
conform. Logical soundness (`Ale02`'s `checkHints`/`HAccepted`/`hint_checker_sound`)
is untouched; conformance is kept apart from it as the review required.

## 1. Grammar extension (`G2.lean`)

New constructor:

```lean
inductive Record where
  | add (id : Pos) (lits : List Lit) (hints : List Pos)
  | del (first : Pos) (rest : List Pos)
  | annDel (ann : Pos) (first : Pos) (rest : List Pos)   -- <ann> d <id>+ 0
  deriving DecidableEq
```

Canonical rendering (`recordTokens`): `annDel ann first rest` →
`renderPos ann :: ['d'] :: ((first :: rest).map renderPos ++ [['0']])`, i.e.
`<ann> d <id>… 0` with single `SP` separators. Dispatch in `parseRecord`: if the
first field is `d` it is a plain deletion; otherwise if the second field is `d`
it is an annotated deletion (`parseAfterId` → `parseAnnDel`); otherwise an
addition. `parseAnnDel` reuses `parseDel`, so the id list is non-empty and each
id is a canonical positive decimal (leading zeros, sign, etc. are refused by
`parseDec`/`parsePos` as before).

Proved (P1–P4 remain intact; the new constructor is covered):

```
G2.parseAnnDel_render : ∀ (ann first : G2.Pos) (rest : List G2.Pos), parseAnnDel (renderPos ann) (['d'] :: ((first::rest).map renderPos ++ [['0']])) = some (annDel ann first rest)
G2.parseAnnDel_sound  : ∀ {annF fs r}, parseAnnDel annF fs = some r → joinOn SP (annF :: fs) = renderRecord r
G2.parseRecord_render : ∀ (r : G2.Record), G2.parseRecord (G2.renderRecord r) = some r
G2.parseRecord_sound  : ∀ {s r}, G2.parseRecord s = some r → G2.renderRecord r = s
G2.parseRecord_total  : ∀ (s : G2.Str), G2.parseRecord s = none ↔ ¬∃ r, G2.renderRecord r = s
G2.parseRecord_det, G2.renderRecord_inj   (unchanged, still hold)
```

`deriving DecidableEq` was added to `Pos`, `Lit` and `Record` (needed for the
executable conformance check; the proof fields are handled by proof irrelevance).

## 2. Production conformance (`G2.lean`)

Kept **separate** from `Ale02`. State and relation:

```lean
structure CSt where
  maxId : Nat
  lastAdded : Option Nat
  deleted : List Nat

def conformFrom : CSt → List Record → Prop
  | _, [] => True
  | st, r :: rs =>
      match r with
      | .add id lits hints =>
          st.maxId < id.val ∧ id.val ∉ st.deleted ∧
          (lits = [] → rs = []) ∧
          conformFrom { maxId := id.val, lastAdded := some id.val, deleted := st.deleted } rs
      | .del first rest =>
          (first :: rest).Nodup ∧
          conformFrom { st with deleted := (first :: rest).map Pos.val ++ st.deleted } rs
      | .annDel ann first rest =>
          st.lastAdded = some ann.val ∧          -- the annotation rule
          (first :: rest).Nodup ∧
          conformFrom { st with deleted := (first :: rest).map Pos.val ++ st.deleted } rs

def Conform (rs : List Record) : Prop :=
  conformFrom { maxId := 0, lastAdded := none, deleted := [] } rs
```

This enforces exactly the review's four rules: additions strictly increasing and
unique (`maxId < id.val`); annotation equals the most recent **addition** id
(`lastAdded`); a deleted id is never added again (`id.val ∉ st.deleted`); and
nothing after an empty-clause addition (`lits = [] → rs = []`). Deletion lists
must be duplicate-free (`Nodup`), which is the "duplicate id in the list" refusal.

Decidability is **proved**, not assumed:

```lean
def conformFromB (st : CSt) : List Record → Bool := ...  -- decide-based mirror
def conformB (rs : List Record) : Bool := conformFromB { maxId := 0, lastAdded := none, deleted := [] } rs

theorem conformFromB_iff : ∀ (rs : List Record) (st : CSt),
    conformFromB st rs = true ↔ conformFrom st rs
theorem conformB_iff (rs : List Record) : conformB rs = true ↔ Conform rs
```
(the only proof work is `Bool.and_eq_true`/`decide_eq_true_eq` and `∧`-associativity; `[propext, Quot.sound]`).

## 3. Bridge to the logical checker (`Ale04.lean`)

`recordToHSteps`/`fileToHSteps` (in `Ale04`, the module that has both `G2` and
`Ale02`) now erase annotations and split multi-id deletions:

```lean
| .annDel _ first rest => (first :: rest).map (fun p => Ale02.HStep.del p.val)
```

and the history-dependent `HAccepted` precondition is derived from conformance:

```lean
theorem noAfterEmpty_del_map (ps : List G2.Pos) (rest : List Ale02.HStep) :
    Ale02.NoAfterEmpty (ps.map (fun p => Ale02.HStep.del p.val) ++ rest) ↔ Ale02.NoAfterEmpty rest

theorem conformFrom_erase_noAfterEmpty :
    ∀ (rs : List G2.Record) (st : G2.CSt),
      G2.conformFrom st rs → Ale02.NoAfterEmpty (rs.flatMap recordToHSteps)

theorem conform_erase_noAfterEmpty (rs : List G2.Record) (h : G2.Conform rs) :
    Ale02.NoAfterEmpty (rs.flatMap recordToHSteps)
```

So erasing annotations cannot hide a violation of the empty-clause discipline:
it must be checked on the annotated form (via `Conform`), which is exactly why
the annotation rule cannot be dropped. The *other* `HAccepted` side conditions
(`checkHints`, `Legal`, `NonTaut`, `InRange`, `Fresh`) are content/live-set
checks and are **not** implied by grammar conformance — they remain `Ale02`'s job.

## 4. Execution evidence on the committed payloads (`G2More.lean`)

The driver reads each `.cert`, extracts the `blob lrat …` hex, decodes it, runs
`G2.parseFile` then `G2.conformB`. Verbatim output:

```
../../tests/fixtures/native/add_comm_8.cert: records=208 adds=183 annDel=25 del=0 conform=true
../../tests/fixtures/native/sub_add_64.cert: records=1251 adds=1055 annDel=196 del=0 conform=true
```

This is the **expected 25 and 196 annotated deletions**, and both payloads are
accepted by the extended grammar and pass conformance. (The fixture is not
modified.)

## 5. Negative controls (all fully proved)

Grammar refusals (`by decide` on `parseRecord` of concrete strings):

```
G2.parse_annDel_empty_refused        : parseRecord ['5',' ','d',' ','0'] = none
G2.parse_annDel_leading_zero_refused : parseRecord ['0','5',' ','d',' ','1',' ','0'] = none
G2.parse_annDel_trailing_space_refused : parseRecord ['5',' ','d',' ','1',' ','0',' '] = none
G2.parse_annDel_leading_space_refused  : parseRecord [' ','5',' ','d',' ','1',' ','0'] = none
```

Conformance controls (one per rule), each `¬ G2.Conform` proved via
`conformB_iff` and `by decide` on the concrete list:

```
G2.annMismatch_not_conform   -- add 5; annDel 6 …   (annotation ≠ last addition)
G2.reuseDeleted_not_conform  -- del 3; add 3 …      (deleted id re-added)
G2.dupAdditionId_not_conform -- add 5; add 5 …      (addition id not increasing)
G2.afterEmpty_not_conform    -- add 5 []  …; add 6 … (record after empty clause)
G2.dupInAnnList_not_conform  -- annDel 5 7 7 0       (duplicate id in the list)
```

## 6. Verbatim outputs

```
$ ~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain (real dependency order; `Sha256` precedes `G2More` because `G2More`
imports it — RV.21), all exit code 0:

```
Sha256=0  G1=0  Tnps=0  G2=0  G2More=0  Ale02=0  Ale04=0
```

`#check` / `#print axioms` (G2):

```
G2.parseRecord_render : ∀ (r : G2.Record), G2.parseRecord (G2.renderRecord r) = some r
G2.parseRecord_total : ∀ (s : G2.Str), G2.parseRecord s = none ↔ ¬∃ r, G2.renderRecord r = s
G2.conformFromB_iff : ∀ (rs : List G2.Record) (st : G2.CSt), G2.conformFromB st rs = true ↔ G2.conformFrom st rs
G2.conformB_iff : ∀ (rs : List G2.Record), G2.conformB rs = true ↔ G2.Conform rs
'G2.parseRecord_total' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2.conformB_iff' depends on axioms: [propext, Quot.sound]
'G2.annMismatch_not_conform' depends on axioms: [propext, Quot.sound]
'G2.reuseDeleted_not_conform' depends on axioms: [propext, Quot.sound]
'G2.dupAdditionId_not_conform' depends on axioms: [propext, Quot.sound]
'G2.afterEmpty_not_conform' depends on axioms: [propext, Quot.sound]
'G2.dupInAnnList_not_conform' depends on axioms: [propext, Quot.sound]
```

`Ale04` erasure bridge:

```
Ale04.recordToHSteps : G2.Record → List Ale02.HStep
Ale04.noAfterEmpty_del_map : ∀ (ps : List G2.Pos) (rest : List Ale02.HStep),
  Ale02.NoAfterEmpty (List.map (fun p => Ale02.HStep.del p.val) ps ++ rest) ↔ Ale02.NoAfterEmpty rest
Ale04.conform_erase_noAfterEmpty : ∀ (rs : List G2.Record),
  G2.Conform rs → Ale02.NoAfterEmpty (List.flatMap Ale04.recordToHSteps rs)
'Ale04.conform_erase_noAfterEmpty' depends on axioms: [propext]
```

`sorry` scan (`G2.lean`, `G2More.lean`, `Ale04.lean`): only comment matches in
the file headers (no proof uses `sorry`/`admit`/`axiom`/`unsafe`/`native_decide`).

`git status --short` (after deleting all `.olean`/`.ilean`):

```
 M verification/tnps/Ale04.lean
 M verification/tnps/G2.lean
 M verification/tnps/G2More.lean
```

(plus this receipt).

## 7. Scope note / write-set deviation

Deliverable 3 names `G2More.recordToHSteps`/`fileToHSteps`, but those functions
live in **`Ale04.lean`** (G2More cannot import `Ale02`: `G2More` has
`open G2`, so the root `Lit`/`Clause` from `Tnps` would make `Lit` ambiguous, and
it would couple the parser to the checker). Extending `G2.Record` with a third
constructor also makes `Ale04`'s `recordToHSteps` non-exhaustive, so a green
build requires touching `Ale04`. The minimal necessary edits were therefore made
to `Ale04.lean` (the `annDel` case and the erasure theorems), in addition to the
stated write set. No change was made to `Ale02`, `Tnps`, `G1`, or any Rust file.

## 8. What this does NOT establish

- **RV.24 (exact encoder) is still open.** This task proves the *grammar* accepts
  the annotated form and a *history* predicate over it; it does not prove the
  Rust emitter's byte-level output or that `Cert.blast` matches the fixture CNF.
  `parseFile` accepting the payload is not the same as `checkStr` accepting the
  whole certificate.
- **RV.20 (whole-certificate acceptance) is still open.** `checkStr` additionally
  requires the CNF blob to decode to the canonical blast of the negated
  conclusion and the LRAT to be `HAccepted`; neither is established here.
- **Content checks are out of `Conform`.** Literal ranges (`|lit| ≤ numVars`),
  hint validity/order, tautology, and "deletion targets a live clause" are not
  modelled; they are `Ale02`/`checkCnf` concerns. `Conform` tracks only the
  identifier history the review asked for.
- **`maxId` starts at 0**, not at the CNF clause count. Rust seeds `max_id` with
  `cnf.clauses().len()`; the Lean predicate abstracts the CNF away, so the first
  addition only needs `> 0`. The fixtures' additions start above the clause count
  (`> 370`) and are strictly increasing, so this choice accepts them; a
  CNF-relative lower bound is not modelled.
- **Empty deletion `d 0` is refused** by the Lean fragment (`parseDel` requires a
  non-empty id list), which is stricter than the Rust `parse_ids` (which would
  accept an empty deletion as a no-op). This matches the task's "empty annotation
  list" refusal and the pre-existing plain-deletion grammar; no fixture contains
  `d 0`.
- **Rust refinement (ALE.09).** `src/native/lrat.rs` is not proved to implement
  this parser/conformance predicate.
