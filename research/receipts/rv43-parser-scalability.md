# RV.43 — scalable verified parsers (hex, renderer, field splitter)

Branch `staging`, HEAD `e208cf4`. Lean 4 core only, pinned
`leanprover--lean4---v4.29.1`. No `sorry`/`axiom`/`admit`/`native_decide` in any
proof, no Python, no commits.

## 1. The defect

The verified certificate parser could not process the committed evidence:

- **`G2.parseHex`** is structurally recursive through `Option.map (List.cons b)
  (parseHex rest)` with recursion depth = number of byte-pairs. The LRAT blob of
  `sub_add_64.cert` is a 145,644-character hex payload (72,822 pairs), which
  overflows the interpreter's stack. RV.39's `Replay.lean` bypassed it with the
  tail-recursive `Sha256.bytesOfHex`.
- **`G2.renderHex`** is `renderByte b ++ renderHex bs` (non-tail, depth = byte
  count); the canonicality re-render used the same deep recursion.
- **`G2.fieldsGo`** accumulates the current token with `tok ++ [c]`, which is
  quadratic in the field length. The blob line's hex token is a single
  145,644-character field, so splitting the certificate's lines is ~O(n²).

## 2. The fast implementations (`G2.lean`, new §"RV.43")

All three are tail-recursive (accumulator in tail position), matching the pattern
already used by `Sha256.bytesOfHexAux`.

```lean
def parseHexGo : Str → List (Fin 256) → Option (List (Fin 256))
  | [], acc => some acc.reverse
  | [_], _ => none
  | c :: d :: rest, acc =>
      match parseByteFix c d with
      | none => none
      | some b => parseHexGo rest (b :: acc)
def parseHexFast (s : Str) : Option (List (Fin 256)) := parseHexGo s []

def renderHexGo : List (Fin 256) → Str → Str
  | [], acc => acc.reverse
  | b :: bs, acc => renderHexGo bs ((renderByte b).reverse ++ acc)
def renderHexFast (bs : List (Fin 256)) : Str := renderHexGo bs []

def fieldsGoFast (sep : Char) : Str → Str → Option (List Str)
  | [], tokRev => if tokRev = [] then none else some [tokRev.reverse]
  | c :: rest, tokRev =>
      if c = sep then
        if tokRev = [] then none
        else match fieldsGoFast sep rest [] with
             | none => none
             | some ts => some (tokRev.reverse :: ts)
      else fieldsGoFast sep rest (c :: tokRev)
def fieldsFast (sep : Char) (s : Str) : Option (List Str) :=
  match s with | [] => none | _ => fieldsGoFast sep s []
```

The *specification* definitions (`parseHex`, `renderHex`, `fieldsOn`) are
unchanged; every existing grammar theorem still refers to them.

## 3. Equivalence theorems (verbatim signatures)

```lean
theorem parseHexGo_eq : ∀ (s : Str) (acc : List (Fin 256)),
    parseHexGo s acc = (parseHex s).map (fun bs => acc.reverse ++ bs)

theorem parseHexFast_eq (s : Str) : parseHexFast s = parseHex s

theorem renderHexGo_eq : ∀ (bs : List (Fin 256)) (acc : Str),
    renderHexGo bs acc = acc.reverse ++ renderHex bs

theorem renderHexFast_eq (bs : List (Fin 256)) : renderHexFast bs = renderHex bs

theorem fieldsGoFast_eq (sep : Char) : ∀ (s tokRev : Str),
    fieldsGoFast sep s tokRev = fieldsGo sep s tokRev.reverse

theorem fieldsFast_eq (sep : Char) (s : Str) : fieldsFast sep s = fieldsOn sep s
```

All are the exact statement asked for (`parseHexFast s = parseHex s`,
`renderHexFast a = renderHex a`, `fieldsFast sep s = fieldsOn sep s`). Each is
proved for **every** input — no fragment restriction. `parseHexFast` and
`parseHex` are therefore pointwise equal, so there is no counterexample (item 6
of the brief): no divergence exists.

## 4. Runtime wiring

The logical definitions stay the specification; the `implemented_by` attribute
makes the interpreter/compiler emit the fast version at run time:

```lean
attribute [implemented_by parseHexFast] parseHex
attribute [implemented_by renderHexFast] renderHex
attribute [implemented_by fieldsFast] fieldsOn
```

`implemented_by` introduces **no axiom**, no `unsafe`, and no `native_decide`; it
is a code-generation substitution whose soundness is exactly the three `…_eq`
theorems above (which hold for all inputs). Because the attribute is stored on
the `G2` constants, every downstream module (`G2More`, …) automatically runs the
fast version while its proofs still reason about the specification.

## 5. A second, independent non-tail operation (found during execution)

Running the certified path on `sub_add_64.cert` still overflowed, at a location
outside RV.43's three functions: `G2More.parseCert` ends with the canonicality
test

```lean
if renderCert c = s then some ⟨c, h⟩ else none
```

(`G2More.lean:2415`). `decide` on two `List Char` values recurses once per
character (231,932 deep for this file), so it overflows the interpreter. This is
a scalability bug of the *same class* as `parseHex`, but it lives in
`G2More.lean`, which is **outside this task's write set**. Rather than edit it,
`Replay.lean` provides the same parser with a tail-recursive equality and proves
it equal:

```lean
def strEqFast : G2.Str → G2.Str → Bool
  | [], [] => true
  | a :: as, b :: bs => decide (a = b) && strEqFast as bs
  | [], _ :: _ => false
  | _ :: _, [] => false

theorem strEqFast_eq : ∀ (a b : G2.Str), strEqFast a b = true ↔ a = b

def parseCertShallow (s : G2.Str) : Option G2More.TyCert :=
  match G2More.parseCertLoose s with
  | none => none
  | some c =>
      if h : G2More.WellFormedCert c = true then
        if strEqFast (G2More.renderCert c) s then some ⟨c, h⟩ else none
      else none

theorem parseCertShallow_eq (s : G2.Str) :
    parseCertShallow s = G2More.parseCert s

def checkStrShallow (s : G2.Str) : Option Term :=
  (parseCertShallow s).bind fun cert =>
    (Ale04.buildSteps cert.val cert.val.steps).bind fun ss =>
      (Ale04.theoremStep ss cert.val.thm).bind fun ts =>
        match Ale04.checkedB ss with
        | true => some (Ale04.conclOf ts)
        | false => none

theorem checkStrShallow_eq (s : G2.Str) : checkStrShallow s = Ale04.checkStr s
```

The equivalence is by unfolding `G2More.parseCert` and replacing the sole
difference (the Prop equality `renderCert c = s`) with the Boolean
`strEqFast (renderCert c) s`, bridged by `strEqFast_eq`. `strEqFast`'s recursive
call sits in the tail position of `&&`, so it runs in constant stack.

Evidence that the residual is real (a scratch driver, not committed):

```
$ LEAN_PATH=. lean /tmp/realoverflow.lean     # calls G2More.parseCert on sub_add_64
Stack overflow detected. Aborting.
real-parseCert-on-sub rc=134
```

while `parseCertShallow` completes in ~0.6 s (§6). The residual is reported, not
hidden; folding `strEqFast` into `G2More.parseCert` would remove the shallow
wrapper and is a one-line change under its own task.

## 6. Fixture transcript (verbatim `#eval`, from the `Replay` build)

Real `G2More.parseCert` / `Ale04.checkStr` on the small fixture (fits the stack):

```
add_comm_8.cert: (real) parseCert ok steps=1 blobs=2 checkStr_isSome=false
```

Shallow (proved-equal) parser on both fixtures; both refuse at the **encoding**
stage (CNF ≠ `Cert.blast concl`, RV.40 not done), not at parsing and not by
crashing:

```
add_comm_8.cert: parseCert ok steps=1 blobs=2 theorem=0 parse_ms=75
add_comm_8.cert: stage=checkedB REFUSED; bitblast steps=1 (cnf = Cert.blast concl) per step=[false] -> encoding stage (RV.40)
add_comm_8.cert: checkStrShallow_isSome=false total_ms=85
sub_add_64.cert: parseCert ok steps=1 blobs=2 theorem=0 parse_ms=650
sub_add_64.cert: stage=checkedB REFUSED; bitblast steps=1 (cnf = Cert.blast concl) per step=[false] -> encoding stage (RV.40)
sub_add_64.cert: checkStrShallow_isSome=false total_ms=741
```

(The RV.39 replay lines earlier in the same build are unchanged:
`lrat_replay_accepts=true` for both fixtures, `false` when perturbed.)

Timings are interpreter `IO.monoMsNow` deltas on this host; `sub_add_64.cert` is
231,932 characters and parses (hex + fields + re-render) in ~0.65 s, versus a
stack overflow / quadratic blow-up before RV.43.

## 7. Verbatim verification outputs

Toolchain:

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

Build chain (`LEAN_PATH=.`, `-o <M>.olean`, dependency order):

```
Sha256 rc=0
G1 rc=0
Tnps rc=0
G2 rc=0
G2More rc=0
Ale02 rc=0
Ale04 rc=0
Replay rc=0
```

`#check` / `#print axioms`:

```
G2.parseHexFast_eq : ∀ (s : G2.Str), G2.parseHexFast s = G2.parseHex s
G2.renderHexFast_eq : ∀ (bs : List (Fin 256)), G2.renderHexFast bs = G2.renderHex bs
G2.fieldsFast_eq : ∀ (sep : Char) (s : G2.Str), G2.fieldsFast sep s = G2.fieldsOn sep s
Replay.strEqFast_eq : ∀ (a b : G2.Str), Replay.strEqFast a b = true ↔ a = b
Replay.parseCertShallow_eq : ∀ (s : G2.Str), Replay.parseCertShallow s = G2More.parseCert s
Replay.checkStrShallow_eq : ∀ (s : G2.Str), Replay.checkStrShallow s = Ale04.checkStr s
'G2.parseHexFast_eq' depends on axioms: [propext, Quot.sound]
'G2.renderHexFast_eq' depends on axioms: [propext]
'G2.fieldsFast_eq' depends on axioms: [propext]
'Replay.parseCertShallow_eq' depends on axioms: [propext, Classical.choice, Quot.sound]
'Replay.checkStrShallow_eq' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Only Lean core axioms; no `sorryAx`. (`Classical.choice` enters the two shallow
equivalences only through `G2More.parseCert`'s own definition on the right-hand
side; the equalities themselves are fully proved.)

`sorry` scan (`grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide'`):

- `Replay.lean`: no matches.
- `G2.lean`: lines 70–71 (file header) and line 2955 (a doc comment reading
  "no `unsafe` and no `native_decide`") — comments only.

No `sorry`/`admit`/`axiom`/`unsafe`/`native_decide` occurs in any proof.

## 8. Coverage

| Item | Fast version | Equivalence proved | Runtime-wired |
|------|--------------|--------------------|---------------|
| `parseHex` | `parseHexFast` | `parseHexFast_eq` (all inputs) | yes (`implemented_by`) |
| `renderHex` | `renderHexFast` | `renderHexFast_eq` (all inputs) | yes (`implemented_by`) |
| `fieldsGo`/`fieldsOn` | `fieldsGoFast`/`fieldsFast` | `fieldsFast_eq` (all inputs) | yes (`implemented_by`) |
| `parseCert` canonicality equality | `strEqFast` | `strEqFast_eq` (all inputs) | `parseCertShallow` (proved equal) |

## 9. What this does NOT establish

- **RV.40 (exact encoder) is still open.** The fixtures still refuse at the
  `bitblast` acceptance test because the decoded CNF is not `Cert.blast` of the
  conclusion. No acceptance is claimed; the transcript shows the *refusal stage*.
- **RV.41 (`checkStr` whole-certificate acceptance) is still open** for the same
  reason.
- **`parseCertShallow` is a proved-equal re-implementation, not the committed
  `G2More.parseCert` running on the big file.** The residual `List Char`
  equality in `G2More.parseCert` (`G2More.lean:2415`) overflows on
  `sub_add_64.cert`; that file is outside this task's write set. The equivalence
  `parseCertShallow_eq` makes the evidence faithful, but the defect itself is
  only reported here, not fixed in `G2More`.
- **`implemented_by` is a runtime substitution, not a proof.** Soundness of the
  substitution rests entirely on the three `…_eq` theorems (which hold for all
  inputs); it adds no axiom and no `unsafe`.
- **Rust refinement (ALE.09)** is still not established: `src/native/*.rs` is not
  proved to implement these parsers.
