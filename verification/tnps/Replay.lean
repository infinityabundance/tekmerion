/-
  Replay.lean — run the committed LRAT refutations through the Lean logical
  checker (RV.39).

  This establishes **CNF-refutation checking only**: the CNF blob is checked to be
  refuted by the LRAT (via `Ale02`'s hint-directed `HAccepted`, executed by
  `runHA`).  It makes **no claim** that the CNF encodes the source proposition —
  that is the encoder milestone (RV.24/RV.20).

  The blob payloads are read from the certificate's `blob …` lines and hex-decoded
  with the tail-recursive `Sha256.bytesOfHex`.  (RV.43 made `G2More.parseHex`
  tail-recursive too, so this direct decode is no longer an overflow workaround;
  it is retained only so the RV.39 replay can build blobs by kind.)  SHA digests
  are *not* re-verified here (RV.21).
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

/-! ## RV.43 / RV.43b — scalable parser: parse the committed certificates at run time

  The specification `G2.parseHex`/`G2.renderHex`/`G2.fieldsOn` are replaced at
  run time by their proved-equal tail-recursive versions (RV.43, in `G2.lean`),
  and `G2More.parseCert`'s final canonicality test now uses the tail-recursive,
  all-input-equivalent `G2More.strEqFast` (RV.43b, in `G2More.lean`).  With those
  in place the **real** `G2More.parseCert` and `Ale04.checkStr` run on both
  fixtures with no bypass and no stack overflow.

  This changes no acceptance condition: the `bitblast` side condition still
  requires the decoded CNF to equal `Cert.blast (concl)` (RV.40, exact encoder —
  still open), so the fixtures are expected to refuse at that stage, not at
  parsing and not by crashing. -/

namespace Replay

/-- Report parsing + stage outcome using the **real** certificate parser. -/
def rv43 (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  let s : G2.Str := content.toList
  let t0 ← IO.monoMsNow
  match G2More.parseCert s with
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
  IO.println s!"{path}: checkStr_isSome={(Ale04.checkStr s).isSome} total_ms={t2 - t0}"

end Replay

#eval Replay.rv43 "../../tests/fixtures/native/add_comm_8.cert"
#eval Replay.rv43 "../../tests/fixtures/native/sub_add_64.cert"

/-! ### RV.43 / RV.43b equivalence theorems -/

#check @G2.parseHexFast_eq
#check @G2.renderHexFast_eq
#check @G2.fieldsFast_eq
#check @G2More.strEqFast_eq
#print axioms G2.parseHexFast_eq
#print axioms G2.renderHexFast_eq
#print axioms G2.fieldsFast_eq
#print axioms G2More.strEqFast_eq
