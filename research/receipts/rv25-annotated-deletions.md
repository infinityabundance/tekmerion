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

## 9. RV.38 + RV.39 addendum — conformance before erasure, and the replay transcript

This section is the requested append. It is numbered **9** because **§8 above
already held this file's "what this does NOT establish" list**; §8 stands for the
RV.25 grammar work, and §9 revises it only where RV.38/RV.39 change the boundary
(in particular the "`maxId` starts at 0" bullet in §8 is now superseded by the
CNF-relative boundary below).

### 9.1 The defect

Before this change `Ale04`'s `decLratBlob` was

```lean
def decLratBlob (b : G2More.RBlob) : Option (List Ale02.HStep) :=
  (G2.parseFile (bytesToStr b.bytes)).map fileToHSteps
```

i.e. it **erased annotations immediately** (`fileToHSteps` drops the annotation
of every `annDel`) and never consulted the history predicate. An LRAT payload
whose annotated-deletion annotation named the wrong clause therefore still
reached the logical checker as a legal deletion sequence — the RV.25 annotation
rule (§2 above) was proved but **not enforced** on the decode path. This is the
RV.38 defect.

### 9.2 The enforcement change (`Ale04.lean`)

```lean
def decLratFile (b : G2More.RBlob) : Option G2.File :=
  G2.parseFile (bytesToStr b.bytes)

def decLratBlobFor (initial : Nat) (b : G2More.RBlob) : Option (List Ale02.HStep) :=
  match decLratFile b with
  | none   => none
  | some f => if G2.conformForB initial f.records then some (fileToHSteps f) else none

/-- Kept for compatibility; equivalent to `decLratBlobFor 0`. -/
def decLratBlob (b : G2More.RBlob) : Option (List Ale02.HStep) := decLratBlobFor 0 b
```

`buildStep`'s `.bitblast` branch now threads the CNF's clause count and only
accepts an LRAT that is conforming **for that CNF**:

```lean
| .bitblast dc dl =>
    match findBlob cert.blobs .cnf dc, findBlob cert.blobs .lrat dl with
    | some cb, some lb =>
        match decCnfBlob cb with
        | some (cnf, nv) =>
            match decLratBlobFor cnf.length lb with
            | some lrat => some { id := s.id, rule := .bitblast (Bridge.tCnf cnf) lrat nv,
                                  concl := s.concl, hty := tyProp_hasType s.concl }
            | none => none
        | none => none
    | _, _ => none
```

So a non-conforming LRAT (annotation mismatch, id reuse after deletion,
duplicate addition id, record after the empty clause) now yields
`decLratBlobFor … = none` and `buildStep … = none`; it is invisible only after
the conformance gate has passed.

### 9.3 The initial boundary (`G2.lean`)

`lrat.rs:145` seeds `max_id` with `cnf.clauses().len()`. The zero-based
`Conform`/`conformB` were kept (they are used in the RV.25 grammar tests) and a
CNF-relative family was added:

```lean
def ConformFor (initial : Nat) (rs : List Record) : Prop :=
  conformFrom { maxId := initial, lastAdded := none, deleted := [] } rs
def conformForB (initial : Nat) (rs : List Record) : Bool :=
  conformFromB { maxId := initial, lastAdded := none, deleted := [] } rs
theorem conformForB_iff (initial) (rs) :
    conformForB initial rs = true ↔ ConformFor initial rs
theorem conformForB_zero (rs) : conformForB 0 rs = conformB rs   -- rfl
theorem ConformFor_zero (rs) : ConformFor 0 rs = Conform rs     -- rfl
```

The boundary is therefore the **decoded CNF's clause count** (`cnf.length`),
not `0`. `initial_ids_below` proves every id added by a conforming sequence is
strictly above the initial boundary, so an id allocated after the CNF can never
collide with an initial clause id:

```lean
theorem initial_ids_below (initial : Nat) (rs : List Record) (h : ConformFor initial rs) :
    ∀ r ∈ rs, ∀ id, addId? r = some id → initial < id
```

`ConformFor 0` coincides with the old `Conform` (`rfl`), so nothing in §1–§7
changes meaning.

### 9.4 The theorems

```lean
theorem decode_conform {initial : Nat} {b : G2More.RBlob} {steps : List Ale02.HStep}
    (h : decLratBlobFor initial b = some steps) :
    ∃ f, decLratFile b = some f ∧ G2.conformForB initial f.records = true ∧ steps = fileToHSteps f

theorem buildStep_bitblast_none_of_lrat_none
    (cert : G2More.RCert) (s : G2More.RStep) (dc dl : G2More.Digest)
    (hrule : s.rule = G2More.Rule.bitblast dc dl)
    {cb lb : G2More.RBlob}
    (hcb : findBlob cert.blobs .cnf dc = some cb) (hlb : findBlob cert.blobs .lrat dl = some lb)
    {cnf : G1.Cnf} {nv : Nat}
    (hcnf : decCnfBlob cb = some (cnf, nv))
    (hlrat : decLratBlobFor cnf.length lb = none) : buildStep cert s = none

theorem annMismatch_conformForB_false (initial : Nat) :
    G2.conformForB initial annMismatchRecords = false

theorem annMismatch_refused (initial : Nat) (b : G2More.RBlob)
    (hb : bytesToStr b.bytes = G2.renderFile annMismatchFile) :
    decLratBlobFor initial b = none

theorem annMismatch_step_refused
    (cert : G2More.RCert) (s : G2More.RStep) (dc dl : G2More.Digest)
    (hrule : s.rule = G2More.Rule.bitblast dc dl)
    {cb lb : G2More.RBlob}
    (hcb : findBlob cert.blobs .cnf dc = some cb) (hlb : findBlob cert.blobs .lrat dl = some lb)
    {cnf : G1.Cnf} {nv : Nat}
    (hcnf : decCnfBlob cb = some (cnf, nv))
    (hbytes : bytesToStr lb.bytes = G2.renderFile annMismatchFile) : buildStep cert s = none
```

`annMismatchRecords` is the smallest witness: an addition with id `5`, then an
annotated deletion whose annotation is `6` instead of the most recent add id
`5` — grammatical, but non-conforming.

### 9.5 RV.39 — replay of the committed refutations

New file `verification/tnps/Replay.lean` (imports `Ale04`). It reads each
fixture, extracts the `blob cnf`/`blob lrat` payloads, decodes the CNF
(`decCnfBlob`), decodes the LRAT **with conformance for that CNF**
(`decLratBlobFor cnf.length`), then runs the logical checker directly:

```lean
def runAccepts (nv : Nat) (steps : List Ale02.HStep) (F : CNF) : Bool :=
  match Ale04.runHA nv steps (Ale04.initLive F) with
  | some L => Ale04.hasEmptyB L
  | none   => false
```

Verbatim `#eval` output:

```
../../tests/fixtures/native/add_comm_8.cert: clauses=370 additions=183 annDel=25 conformance=true lrat_replay_accepts=true
../../tests/fixtures/native/add_comm_8.cert: PERTURBED(first hint -> 1) lrat_replay_accepts=false
../../tests/fixtures/native/sub_add_64.cert: clauses=3117 additions=1055 annDel=196 conformance=true lrat_replay_accepts=true
../../tests/fixtures/native/sub_add_64.cert: PERTURBED(first hint -> 1) lrat_replay_accepts=false
```

This establishes **CNF-refutation checking only**. It makes **no** claim that the
CNF encodes the source proposition — that is the encoder milestone (RV.24 exact
encoder / RV.20 whole-certificate acceptance). The annotation counts (25 and 196)
match §4 above.

Implementation note: `Replay` does **not** use `G2More.parseCertLoose` for blob
extraction, because its `G2.parseHex` is structurally recursive and overflows the
interpreter stack on the 43 kB / 73 kB hex payloads. It splits the file on
newlines and decodes hex with the tail-recursive `Sha256.bytesOfHex` (RV.21). It
also does not re-verify SHA-256 digests (that is RV.21's subject); blobs are
matched by line kind, not digest.

### 9.6 Verbatim outputs

Toolchain:
```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain (`LEAN_PATH=.` on all and `-o <F>.olean`), all exit 0:
```
Sha256=0  G1=0  Tnps=0  G2=0  G2More=0  Ale02=0  Ale04=0  Replay=0
```
(Build order matters: `G2More` imports `Sha256`; `Ale04`/`Replay` build last.
The `G2` build emits two `unused variable 'hints'` linter warnings from the
pre-existing annotated-deletion parser and `G2More` emits pre-existing
`unusedSimpArgs` warnings; none are new and none are errors.)

`#print axioms` (from the `Replay` build):
```
'Ale04.decode_conform' depends on axioms: [propext, Quot.sound]
'Ale04.annMismatch_refused' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale04.annMismatch_step_refused' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2.initial_ids_below' depends on axioms: [propext, Quot.sound]
```

`sorry` scan (`grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide'`):
- `Replay.lean`: no matches.
- `Ale04.lean`: lines 69–70 only (header comment "no `sorry` … no `native_decide`").
- `G2.lean`: lines 70–71 only (same header comment).

No `sorry`/`admit`/`axiom`/`unsafe`/`native_decide` occurs in any proof.

`git status --short` (after deleting `*.olean`/`*.ilean`):
```
 M verification/tnps/Ale04.lean
 M verification/tnps/G2.lean
?? verification/tnps/Replay.lean
```

### 9.7 Boundary (supersedes the corresponding bullets of §8)

- **Conformance is now enforced on the decode path** (RV.38 closed): a
  non-conforming LRAT is refused by `decLratBlobFor`, hence by `buildStep`,
  before annotation erasure. `decode_conform` is the general guarantee;
  `annMismatch_step_refused` is the concrete annotation-mismatch instance.
- **The initial boundary is the CNF clause count** (`cnf.length`), matching
  `lrat.rs:145`; this supersedes §8's "`maxId` starts at 0" note. The zero-based
  predicate survives only as the `initial = 0` special case.
- **RV.39 proves CNF-refutation acceptance, not proposition validity.** The
  fixture CNFs are the Rust emitter's output; whether they equal `Cert.blast` of
  the source term is **not** shown. RV.24 (exact encoder) and RV.20
  (whole-certificate `checkStr` acceptance) remain open.
- **The perturbation is targeted.** Changing the first addition's first hint to
  clause `1` is a canonical, in-range, non-unit antecedent that is correctly
  refused; this is not a proof that *every* perturbed antecedent is refused (the
  general soundness is `Ale02.hints_sound`, already proved).
- **SHA-256 is not re-verified in `Replay`.** Blobs are located by line kind;
  digest identity is RV.21's separate result. Hashing remains uninterpreted in
  the soundness proofs.
- **Rust refinement (ALE.09)** is still not established: `src/native/lrat.rs`
  and `src/native/bitblast.rs` are not proved to implement these parsers or
  encoders.
