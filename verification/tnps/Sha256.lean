/-
  Sha256.lean — a self-contained SHA-256 (FIPS 180-4) and the Tekmerion
  production blob digest (`src/lib.rs`, `Canon` / `src/native/logic.rs`,
  `digest_bytes`).

  ## Bit-width handling

  SHA-256 is defined over 32-bit words.  To stay in *core* Lean (no reliance on
  `UInt32` type-class instances) every 32-bit value here is a `Nat` in
  `[0, 2^32)` and every operation is reduced with `% 2^32` (`m32`).  Addition,
  XOR, AND, OR and shifts are `Nat` operations; `rotr x n` is
  `m32 ((x >>> n) ||| (x <<< (32 - n)))` (all inputs are `< 2^32`, so this is
  exactly 32-bit rotate-right).  The message length is a `Nat`; the 64-bit
  big-endian length field is emitted as eight bytes.

  ## The blob digest

  `blobDigest payload = sha256 (domain ++ [0u8] ++ u64_le(payload.length) ++ payload)`
  with `domain = "tekmerion/native/blob/v1"` (ASCII), matching
  `src/lib.rs:286-321` (`Canon::new` writes `domain`, then `[0u8]`) and
  `src/native/logic.rs:573` (`c.bytes(bytes)` writes `(len as u64).to_le_bytes()`
  then the payload).

  No soundness claim: in the proofs `digestBytes` was uninterpreted; this file
  only makes it *executable*.
-/

namespace Sha256

/-! ### 32-bit word arithmetic in `Nat` -/

/-- `2^32`. -/
def mask : Nat := 0x100000000

/-- Reduce a natural to 32 bits. -/
def m32 (x : Nat) : Nat := x % mask

/-- 32-bit rotate right. -/
def rotr (x n : Nat) : Nat := m32 (Nat.lor (Nat.shiftRight x n) (Nat.shiftLeft x (32 - n)))

/-- 32-bit complement (`x` is assumed `< 2^32`). -/
def bnot (x : Nat) : Nat := 0xFFFFFFFF - x

def ch (x y z : Nat) : Nat := Nat.xor (Nat.land x y) (Nat.land (bnot x) z)

def maj (x y z : Nat) : Nat :=
  Nat.xor (Nat.xor (Nat.land x y) (Nat.land x z)) (Nat.land y z)

def bigSig0 (x : Nat) : Nat := Nat.xor (Nat.xor (rotr x 2) (rotr x 13)) (rotr x 22)

def bigSig1 (x : Nat) : Nat := Nat.xor (Nat.xor (rotr x 6) (rotr x 11)) (rotr x 25)

def smallSig0 (x : Nat) : Nat := Nat.xor (Nat.xor (rotr x 7) (rotr x 18)) (Nat.shiftRight x 3)

def smallSig1 (x : Nat) : Nat := Nat.xor (Nat.xor (rotr x 17) (rotr x 19)) (Nat.shiftRight x 10)

/-- The 64 round constants (first 32 bits of the fractional parts of the cube
    roots of the first 64 primes). -/
def K : Array Nat := #[
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5,
  0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
  0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
  0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
  0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
  0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
  0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5,
  0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
  0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2]

/-- Initial hash value (first 32 bits of the fractional parts of the square
    roots of the first 8 primes). -/
def H0 : Array Nat := #[
  0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
  0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19]

/-! ### Message schedule and compression -/

/-- Read a big-endian 32-bit word from four message bytes. -/
def beWord (blk : Array Nat) (j : Nat) : Nat :=
  Nat.lor (Nat.lor (Nat.shiftLeft (blk.getD j 0) 24) (Nat.shiftLeft (blk.getD (j+1) 0) 16))
    (Nat.lor (Nat.shiftLeft (blk.getD (j+2) 0) 8) (blk.getD (j+3) 0))

/-- The 64-word expanded message schedule of one 64-byte block. -/
def makeW (blk : Array Nat) : Array Nat :=
  let first : Array Nat := (List.range 16).map (fun i => beWord blk (4 * i)) |>.toArray
  (List.range 48).foldl (fun (w : Array Nat) j =>
    let i := j + 16
    let v := m32 (smallSig1 (w.getD (i - 2) 0) + w.getD (i - 7) 0 +
                  smallSig0 (w.getD (i - 15) 0) + w.getD (i - 16) 0)
    w.push v) first

/-- One 64-round compression step; returns the eight updated working words. -/
def rounds (st : Array Nat) (w : Array Nat) : Array Nat :=
  let init : Nat × Nat × Nat × Nat × Nat × Nat × Nat × Nat :=
    (st.getD 0 0, st.getD 1 0, st.getD 2 0, st.getD 3 0,
     st.getD 4 0, st.getD 5 0, st.getD 6 0, st.getD 7 0)
  let r := (List.range 64).foldl (fun (s : Nat × Nat × Nat × Nat × Nat × Nat × Nat × Nat) i =>
    let ⟨a, b, c, d, e, f, g, h⟩ := s
    let t1 := m32 (h + bigSig1 e + ch e f g + K.getD i 0 + w.getD i 0)
    let t2 := m32 (bigSig0 a + maj a b c)
    (m32 (t1 + t2), a, b, c, m32 (d + t1), e, f, g)) init
  let ⟨a, b, c, d, e, f, g, h⟩ := r
  #[m32 (st.getD 0 0 + a), m32 (st.getD 1 0 + b), m32 (st.getD 2 0 + c),
    m32 (st.getD 3 0 + d), m32 (st.getD 4 0 + e), m32 (st.getD 5 0 + f),
    m32 (st.getD 6 0 + g), m32 (st.getD 7 0 + h)]

/-! ### Padding and block iteration -/

/-- Pad with `0x80`, zeros, and the 64-bit big-endian bit length. -/
def pad (msg : Array Nat) : Array Nat :=
  let n := msg.size
  let bitLen := n * 8
  let zeros := (56 + 64 - (n + 1) % 64) % 64
  let lenBytes : List Nat := (List.range 8).map (fun k => Nat.shiftRight bitLen (8 * (7 - k)) % 256)
  (msg.push 0x80) ++ (List.replicate zeros 0).toArray ++ lenBytes.toArray

/-- Split a padded array (a multiple of 64 long) into 64-byte blocks. -/
def blocks (a : Array Nat) : List (Array Nat) :=
  (List.range (a.size / 64)).map
    (fun bi => ((List.range 64).map (fun k => a.getD (bi * 64 + k) 0)).toArray)

/-- Big-endian four-byte encoding of a 32-bit word. -/
def beBytes (w : Nat) : List Nat :=
  [Nat.shiftRight w 24 % 256, Nat.shiftRight w 16 % 256,
   Nat.shiftRight w 8 % 256, w % 256]

/-- The SHA-256 digest of a byte list, as 32 bytes. -/
def sha256Nat (ns : List Nat) : List Nat :=
  let padded := pad ns.toArray
  let st := (blocks padded).foldl (fun s blk => rounds s (makeW blk)) H0
  beBytes (st.getD 0 0) ++ beBytes (st.getD 1 0) ++ beBytes (st.getD 2 0) ++
  beBytes (st.getD 3 0) ++ beBytes (st.getD 4 0) ++ beBytes (st.getD 5 0) ++
  beBytes (st.getD 6 0) ++ beBytes (st.getD 7 0)

/-- SHA-256 over a byte list. -/
def sha256 (bs : List UInt8) : List UInt8 :=
  (sha256Nat (bs.map UInt8.toNat)).map UInt8.ofNat

/-! ### Length of the output (32 bytes) -/

theorem be_length (w : Nat) : (beBytes w).length = 4 := rfl

theorem sha256Nat_length (ns : List Nat) : (sha256Nat ns).length = 32 := by
  unfold sha256Nat
  simp only [be_length, List.length_append]

theorem sha256_length (bs : List UInt8) : (sha256 bs).length = 32 := by
  unfold sha256
  rw [List.length_map]
  exact sha256Nat_length _

/-! ### The production, domain-separated blob digest -/

/-- The ASCII bytes of `"tekmerion/native/blob/v1"`. -/
def domain : List UInt8 :=
  [116, 101, 107, 109, 101, 114, 105, 111, 110, 47, 110, 97, 116, 105, 118, 101,
   47, 98, 108, 111, 98, 47, 118, 49]

/-- Little-endian 8-byte encoding of a length. -/
def u64le (n : Nat) : List UInt8 :=
  (List.range 8).map (fun k => UInt8.ofNat (Nat.shiftRight n (8 * k) % 256))

/-- `blobDigest payload = sha256 (domain ++ [0] ++ u64_le(len) ++ payload)`. -/
def blobDigest (payload : List UInt8) : List UInt8 :=
  sha256 (domain ++ [0] ++ u64le payload.length ++ payload)

theorem blobDigest_length (payload : List UInt8) : (blobDigest payload).length = 32 :=
  sha256_length _

/-! ### Hex rendering (for the `#eval` evidence) -/

def hexDigit (n : Nat) : Char :=
  ("0123456789abcdef".toList).getD n '0'

/-- Lowercase hex of a byte list. -/
def hexOfBytes (bs : List UInt8) : String :=
  String.ofList (bs.flatMap (fun b => [hexDigit (b.toNat / 16), hexDigit (b.toNat % 16)]))

/-- Decode a lowercase hex string to bytes (partial: ignores bad pairs). -/
def hexVal (c : Char) : Nat :=
  if c ≥ '0' ∧ c ≤ '9' then c.toNat - 48
  else if c ≥ 'a' ∧ c ≤ 'f' then c.toNat - 87
  else 0

def bytesOfHexAux (s : List Char) (acc : Array UInt8) : List UInt8 :=
  match s with
  | c₁ :: c₂ :: rest => bytesOfHexAux rest (acc.push (UInt8.ofNat (hexVal c₁ * 16 + hexVal c₂)))
  | _ => acc.toList

/-- Decode a lowercase hex string to bytes (partial: ignores bad pairs).
    Tail-recursive (an `Array` accumulator), so long fixture payloads do not
    overflow the interpreter stack. -/
def bytesOfHex (s : List Char) : List UInt8 := bytesOfHexAux s #[]

/-! ### `#eval` evidence (NIST vectors and the committed fixture digests) -/

/-- Print `declared`/`computed` for every `blob` line in a certificate file. -/
def checkBlobs (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  let lines := content.splitOn "\n"
  for line in lines do
    match line.splitOn " " with
    | ["blob", kind, digest, _len, hex] =>
        let payload := bytesOfHex hex.toList
        let computed := hexOfBytes (blobDigest payload)
        IO.println s!"  {kind}: len={payload.length} match={computed == digest}\n    declared={digest}\n    computed={computed}"
    | _ => pure ()

/-- Try a list of candidate paths, running `checkBlobs` on the first that opens. -/
def reportFixture (name : String) : IO Unit := do
  let candidates := ["../../tests/fixtures/native/" ++ name,
                     "tests/fixtures/native/" ++ name, name]
  let rec go : List String → IO Bool
    | [] => pure false
    | p :: ps =>
        try
          checkBlobs p
          pure true
        catch _ => go ps
  match ← go candidates with
  | true => pure ()
  | false => IO.println s!"  (fixture {name} not found; skipped)"

#eval IO.println s!"NIST \"\"   = {hexOfBytes (sha256 "".toUTF8.toList)}"
#eval IO.println s!"NIST \"abc\" = {hexOfBytes (sha256 "abc".toUTF8.toList)}"
#eval IO.println s!"NIST 56B  = {hexOfBytes (sha256 "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".toUTF8.toList)}"
#eval IO.println "fixture add_comm_8.cert"
#eval reportFixture "add_comm_8.cert"
#eval IO.println "fixture sub_add_64.cert"
#eval reportFixture "sub_add_64.cert"

end Sha256
