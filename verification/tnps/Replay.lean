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
