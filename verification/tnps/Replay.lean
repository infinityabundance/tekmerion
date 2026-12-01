/-
  Replay.lean — run the committed LRAT refutations through the Lean logical
  checker (RV.39).

  This establishes **CNF-refutation checking only**: the CNF blob is checked to be
  refuted by the LRAT (via `Ale02`'s hint-directed `HAccepted`, executed by
  `runHA`).  It makes **no claim** that the CNF encodes the source proposition —
  that is the encoder milestone (RV.24/RV.20).

  The blob payloads are read from the certificate's `blob …` lines and hex-decoded
  with the tail-recursive `Sha256.bytesOfHex`.  (This avoids `G2More.parseHex`,
  which is structurally recursive over the hex and overflows the interpreter's
  stack on the 43 kB / 73 kB payloads; the certificate structure itself is still
  parsed by `G2.parseFile`.)  SHA digests are *not* re-verified here (RV.21).
-/

import Ale04

namespace Replay

def dummyDigest : G2More.Digest := ⟨List.replicate 32 0, by simp⟩

def u8ToFin (u : UInt8) : Fin 256 := ⟨u.toNat, u.toNat_lt⟩

/-- `(kind, hex)` pairs of the certificate's `blob` lines. -/
def blobLines (content : String) : List (String × String) :=
  (content.splitOn "\n").filterMap (fun line =>
    match line.splitOn " " with
    | ["blob", kind, _d, _n, hex] => some (kind, hex)
    | _ => none)

/-- Extract a blob's decoded payload bytes by kind. -/
def blobBytes (content : String) (kind : String) : Option G2More.Bytes :=
  match (blobLines content).find? (fun p => p.1 == kind) with
  | none => none
  | some (_, hex) => some ((Sha256.bytesOfHex hex.toList).map u8ToFin)

def mkBlob (k : G2More.BlobKind) (bytes : G2More.Bytes) : G2More.RBlob :=
  ⟨k, dummyDigest, bytes⟩

def countP (rs : List G2.Record) (p : G2.Record → Bool) : Nat := (rs.filter p).length

/-- Change the first addition's first hint to the (existing) clause id `1`,
    keeping the record sequence otherwise canonical. -/
def perturbFirstHint : List Ale02.HStep → List Ale02.HStep
  | [] => []
  | Ale02.HStep.add id C (_ :: hs) :: rest => Ale02.HStep.add id C (1 :: hs) :: rest
  | Ale02.HStep.add id C [] :: rest => Ale02.HStep.add id C [1] :: rest
  | s :: rest => s :: perturbFirstHint rest

def runAccepts (nv : Nat) (steps : List Ale02.HStep) (F : CNF) : Bool :=
  match Ale04.runHA nv steps (Ale04.initLive F) with
  | some L => Ale04.hasEmptyB L
  | none => false

def replay (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  match blobBytes content "cnf", blobBytes content "lrat" with
  | some cnfBytes, some lratBytes =>
      match Ale04.decCnfBlob (mkBlob .cnf cnfBytes) with
      | none => IO.println s!"{path}: CNF decode FAILED"
      | some (cnf, nv) =>
          match G2.parseFile (Ale04.bytesToStr lratBytes) with
          | none => IO.println s!"{path}: LRAT grammar parse FAILED"
          | some f =>
              let rs := f.records
              let conf := G2.conformForB cnf.length rs
              let adds := countP rs (fun r => match r with | .add .. => true | _ => false)
              let anns := countP rs (fun r => match r with | .annDel .. => true | _ => false)
              match Ale04.decLratBlobFor cnf.length (mkBlob .lrat lratBytes) with
              | none =>
                  IO.println s!"{path}: clauses={cnf.length} additions={adds} annDel={anns} conformance={conf} lrat_replay_accepts=false (LRAT refused)"
              | some steps =>
                  let F := Bridge.tCnf cnf
                  let acc := runAccepts nv steps F
                  IO.println s!"{path}: clauses={cnf.length} additions={adds} annDel={anns} conformance={conf} lrat_replay_accepts={acc}"
                  let acc' := runAccepts nv (perturbFirstHint steps) F
                  IO.println s!"{path}: PERTURBED(first hint -> 1) lrat_replay_accepts={acc'}"
  | _, _ => IO.println s!"{path}: missing cnf/lrat blob"

end Replay

#eval Replay.replay "../../tests/fixtures/native/add_comm_8.cert"
#eval Replay.replay "../../tests/fixtures/native/sub_add_64.cert"

/-! ## RV.38 sanity checks: enforcement and boundary -/

#check @Ale04.decode_conform
#check @Ale04.buildStep_bitblast_none_of_lrat_none
#check @Ale04.annMismatch_refused
#check @Ale04.annMismatch_step_refused
#check @G2.conformForB_iff
#check @G2.initial_ids_below

#print axioms Ale04.decode_conform
#print axioms Ale04.annMismatch_refused
#print axioms Ale04.annMismatch_step_refused
#print axioms G2.initial_ids_below

/-! ## RV.43 — scalable parser: parse the committed certificates at run time

  The specification `G2.parseHex`/`G2.renderHex`/`G2.fieldsOn` are replaced at
  run time by their proved-equal tail-recursive versions (see the RV.43 section
  of `G2.lean`).  This removes the stack overflow in hex parsing and rendering
  and the quadratic field accumulation.

  There is a **second**, independent non-tail operation on the certified path:
  `G2More.parseCert` finishes with the canonicality test `renderCert c = s`, and
  `decide` on two `List Char` values recurses once per character (231,932 deep
  for `sub_add_64.cert`), overflowing the interpreter.  That definition lives in
  `G2More.lean`, outside this task's write set, so we provide here
  `parseCertShallow` — the *same* parser with a tail-recursive `strEqFast` — and
  **prove it equal to `G2More.parseCert` on every input** (`parseCertShallow_eq`).
  Likewise `checkStrShallow` is proved equal to `Ale04.checkStr`
  (`checkStrShallow_eq`).  The evidence below therefore reports the verified
  parser's behaviour on both fixtures without a crash; the residual `List Char`
  equality is a scalability bug of the same class, to be folded back into
  `G2More` under its own change (reported in the RV.43 receipt).

  The task does not change acceptance: the `bitblast` side condition still
  requires the decoded CNF to equal `Cert.blast (concl)` (RV.40, exact encoder —
  still open), so the fixtures are expected to refuse at that stage, not at
  parsing and not by crashing. -/

namespace Replay

/-- Tail-recursive string equality (the recursive call is in tail position of
    `&&`).  Structurally recursive on the first argument. -/
def strEqFast : G2.Str → G2.Str → Bool
  | [], [] => true
  | a :: as, b :: bs => decide (a = b) && strEqFast as bs
  | [], _ :: _ => false
  | _ :: _, [] => false

/-- **RV.43.**  The tail-recursive equality agrees with `=` on every input. -/
theorem strEqFast_eq : ∀ (a b : G2.Str), strEqFast a b = true ↔ a = b
  | [], [] => by simp [strEqFast]
  | [], _ :: _ => by simp [strEqFast]
  | _ :: _, [] => by simp [strEqFast]
  | x :: xs, y :: ys => by
      simp only [strEqFast, Bool.and_eq_true, decide_eq_true_eq, List.cons.injEq]
      constructor
      · rintro ⟨h1, h2⟩; exact ⟨h1, (strEqFast_eq xs ys).mp h2⟩
      · rintro ⟨h1, h2⟩; exact ⟨h1, (strEqFast_eq xs ys).mpr h2⟩

/-- `G2More.parseCert` with the canonicality equality replaced by `strEqFast`. -/
def parseCertShallow (s : G2.Str) : Option G2More.TyCert :=
  match G2More.parseCertLoose s with
  | none => none
  | some c =>
      if h : G2More.WellFormedCert c = true then
        if strEqFast (G2More.renderCert c) s then some ⟨c, h⟩ else none
      else none

/-- **RV.43.**  The shallow certificate parser equals `G2More.parseCert`. -/
theorem parseCertShallow_eq (s : G2.Str) : parseCertShallow s = G2More.parseCert s := by
  unfold parseCertShallow G2More.parseCert
  cases hp : G2More.parseCertLoose s with
  | none => rfl
  | some c =>
      dsimp only
      by_cases hw : G2More.WellFormedCert c = true
      · rw [dif_pos hw, dif_pos hw]
        by_cases he : G2More.renderCert c = s
        · rw [if_pos he, if_pos ((strEqFast_eq _ _).mpr he)]
        · rw [if_neg he, if_neg (fun hf => he ((strEqFast_eq _ _).mp hf))]
      · rw [dif_neg hw, dif_neg hw]

/-- The computable checker with `parseCert` replaced by `parseCertShallow`. -/
def checkStrShallow (s : G2.Str) : Option Term :=
  (parseCertShallow s).bind fun cert =>
    (Ale04.buildSteps cert.val cert.val.steps).bind fun ss =>
      (Ale04.theoremStep ss cert.val.thm).bind fun ts =>
        match Ale04.checkedB ss with
        | true => some (Ale04.conclOf ts)
        | false => none

/-- **RV.43.**  The shallow checker equals the verified `Ale04.checkStr`. -/
theorem checkStrShallow_eq (s : G2.Str) : checkStrShallow s = Ale04.checkStr s := by
  unfold checkStrShallow Ale04.checkStr
  rw [parseCertShallow_eq]
  rfl

/-- Report parsing + stage outcome using the shallow (proved-equal) parser. -/
def rv43 (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  let s : G2.Str := content.toList
  let t0 ← IO.monoMsNow
  match parseCertShallow s with
  | none => IO.println s!"{path}: parseCert REFUSED (parse/wellformedness)"
  | some cert =>
      let t1 ← IO.monoMsNow
      let c := cert.val
      IO.println s!"{path}: parseCert ok steps={c.steps.length} blobs={c.blobs.length} theorem={c.thm} parse_ms={t1 - t0}"
      match Ale04.buildSteps c c.steps with
      | none => IO.println s!"{path}: stage=buildSteps REFUSED (cnf/lrat blob decode)"
      | some ss =>
          match Ale04.theoremStep ss c.thm with
          | none => IO.println s!"{path}: stage=theoremStep REFUSED (id {c.thm} not a step)"
          | some _ts =>
              if Ale04.checkedB ss then
                IO.println s!"{path}: stage=checkedB ACCEPT theorem={c.thm}"
              else
                let bb := ss.filterMap (fun m => match m.rule with
                  | .bitblast cnf _ _ => some (decide (cnf = Cert.blast (Ale04.conclOf m)))
                  | _ => none)
                IO.println s!"{path}: stage=checkedB REFUSED; bitblast steps={bb.length} (cnf = Cert.blast concl) per step={bb} -> encoding stage (RV.40)"
  let t2 ← IO.monoMsNow
  IO.println s!"{path}: checkStrShallow_isSome={(checkStrShallow s).isSome} total_ms={t2 - t0}"

/-- Exercise the **actual** `G2More.parseCert` / `Ale04.checkStr` (only used on
    the fixture small enough that the residual `List Char` equality fits). -/
def rv43Real (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  let s : G2.Str := content.toList
  match G2More.parseCert s with
  | none => IO.println s!"{path}: (real) parseCert none"
  | some cert =>
      IO.println s!"{path}: (real) parseCert ok steps={cert.val.steps.length} blobs={cert.val.blobs.length} checkStr_isSome={(Ale04.checkStr s).isSome}"

end Replay

#eval Replay.rv43Real "../../tests/fixtures/native/add_comm_8.cert"
#eval Replay.rv43 "../../tests/fixtures/native/add_comm_8.cert"
#eval Replay.rv43 "../../tests/fixtures/native/sub_add_64.cert"

/-! ### RV.43 equivalence theorems -/

#check @G2.parseHexFast_eq
#check @G2.renderHexFast_eq
#check @G2.fieldsFast_eq
#check @Replay.strEqFast_eq
#check @Replay.parseCertShallow_eq
#check @Replay.checkStrShallow_eq
#print axioms G2.parseHexFast_eq
#print axioms G2.renderHexFast_eq
#print axioms G2.fieldsFast_eq
#print axioms Replay.parseCertShallow_eq
#print axioms Replay.checkStrShallow_eq
