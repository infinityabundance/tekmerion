(* tools/telescope_check.ml -- the general telescoping identity (T11.22.9, *)
 * T11.25.5).                                                                 *)
 *
 * The Rust summation in `src/tools/arith_derive.rs` constructs
 *
 *   A_N = A_0 + SUM_{j<N} P_j
 *
 * by adding two consecutive concrete instances and observing that the
 * interior SSA state cancels.  That is a two-instance algebraic replay, not a
 * universal induction over N.  This script proves the identities once, for all
 * N, in the HOL Light kernel.
 *
 * Carrier `num` (natural numbers), on the benchmark's own carrier:
 *
 *   NSUM_0              nsum {k | k < 0} f = 0
 *   NSUM_SUC            nsum {k | k < SUC n} f = nsum {k | k < n} f + f n
 *   TELESCOPE_STEP      (!n. A (SUC n) = A n + p n)
 *                         ==> !N. A N = A 0 + nsum {k | k < N} p
 *   TELESCOPE_WEIGHTED  (!n. A (SUC n) = A n + w n * p n)
 *                         ==> !N. A N = A 0 + nsum {k | k < N} (\k. w k * p k)
 *
 * These use core `nsum` (`iterate.ml`) with the prefix set `{k | k < N}`.
 * The benchmark's HOL Light has no project `seq_sum`; the prefix recursion is
 * exactly core `NSUM_CLAUSES_NUMSEG_LT`, so the emitted answer parses and the
 * lemma it names is the one the benchmark can check.
 *
 * Carrier `int` (the IR's Z[B] coefficients; T11.25.5):
 *
 *   INT_NSUM_0              iseq_sum f 0 = &0
 *   INT_NSUM_SUC            iseq_sum f (SUC n) = iseq_sum f n + f n
 *   INT_TELESCOPE_STEP      (!n. A (SUC n) = A n + p n)
 *                             ==> !N. A N = A 0 + iseq_sum p N
 *   INT_TELESCOPE_WEIGHTED  (!n. A (SUC n) = A n + w n * p n)
 *                             ==> !N. A N = A 0 + iseq_sum (\k. w k * p k) N
 *
 * The natural-number theorems apply only when the weights and contributions
 * are nonnegative.  The IR's coefficients are exact integers in Z[B], so a
 * sum with a negative contribution coefficient must use the integer identity;
 * `SummationCertificate::check` enforces that binding (T11.25.5).
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/telescope_check.ml | .bench/hol-light-stamp3/hol.sh
 *
 * The stamped kernel exposes `stamp_of : thm -> int list`, the per-theorem
 * axiom mask.  Axiom ids are allocated by `new_axiom`, so the three permitted
 * axioms are 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

(* ------------------------------------------------------------------------- *)
(* Prefix sums on the benchmark's carrier: core `nsum {k | k < N}`.           *)
(* ------------------------------------------------------------------------- *)

let NSUM_0 = prove
  (`!f:num->num. nsum {k | k < 0} f = 0`,
   REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]);;

let NSUM_SUC = prove
  (`!f:num->num n. nsum {k | k < SUC n} f = nsum {k | k < n} f + f n`,
   REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]);;

(* ------------------------------------------------------------------------- *)
(* The telescoping identity, by induction on N.                              *)
(* The induction uses only the recurrence hypothesis; it does not assume any  *)
(* concrete iteration index or that the recurrence holds only for the bound.  *)
(* ------------------------------------------------------------------------- *)

let TELESCOPE_STEP = prove
  (`!(A:num->num) (p:num->num).
      (!n. A (SUC n) = A n + p n) ==>
      (!N. A N = A 0 + nsum {k | k < N} p)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN INDUCT_TAC THEN
   ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; ADD_CLAUSES; ADD_ASSOC]);;

(* The weighted form is the same identity with the summand `w k * p k`.       *)

let TELESCOPE_WEIGHTED = prove
  (`!(A:num->num) (w:num->num) (p:num->num).
      (!n. A (SUC n) = A n + w n * p n) ==>
      (!N. A N = A 0 + nsum {k | k < N} (\k. w k * p k))`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN INDUCT_TAC THEN
   ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; ADD_CLAUSES; ADD_ASSOC; BETA_THM]);;

(* ------------------------------------------------------------------------- *)
(* The integer-valued identity (T11.25.5).                                    *)
(*                                                                           *)
(* The IR's coefficients live in Z[B], so an accumulator and its per-step    *)
(* contribution can be negative; the natural-number identity above does not   *)
(* apply to such a sum.  The same iteration index (num) carries integer       *)
(* values here: `A`, `w` and `p` are `num->int`, and both the recurrence and  *)
(* the telescoped result are equalities in `int`.  The proof is the same       *)
(* induction, with the integer ring's associativity and right identity.       *)
(* ------------------------------------------------------------------------- *)

let iseq_sum = define
  `(iseq_sum (f:num->int) 0 = &0) /\
   (!f n. iseq_sum f (SUC n) = iseq_sum f n + f n)`;;

let INT_NSUM_0 = prove
  (`!f:num->int. iseq_sum f 0 = &0`,
   REWRITE_TAC[iseq_sum]);;

let INT_NSUM_SUC = prove
  (`!f:num->int n. iseq_sum f (SUC n) = iseq_sum f n + f n`,
   REWRITE_TAC[iseq_sum]);;

let INT_TELESCOPE_STEP = prove
  (`!(A:num->int) (p:num->int).
      (!n. A (SUC n) = A n + p n) ==>
      (!N. A N = A 0 + iseq_sum p N)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN INDUCT_TAC THEN
   ASM_REWRITE_TAC[iseq_sum; INT_ADD_RID; INT_ADD_ASSOC]);;

let INT_TELESCOPE_WEIGHTED = prove
  (`!(A:num->int) (w:num->int) (p:num->int).
      (!n. A (SUC n) = A n + w n * p n) ==>
      (!N. A N = A 0 + iseq_sum (\k. w k * p k) N)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN INDUCT_TAC THEN
   ASM_REWRITE_TAC[iseq_sum; INT_ADD_RID; INT_ADD_ASSOC; BETA_THM]);;

(* ------------------------------------------------------------------------- *)
(* Statement digest: the project convention.                                 *)
(*                                                                           *)
(* `canon` and `sha256_hex` are the same self-contained implementations as    *)
(* `tools/w1_hol_capture.ml`: the printed term has formatting whitespace      *)
(* collapsed (so the digest is independent of line breaking) and is hashed    *)
(* with SHA-256 (FIPS 180-4).  No external process, no non-stdlib library.    *)
(* ------------------------------------------------------------------------- *)

let canon s =
  let b = Buffer.create (String.length s) in
  let sp = ref true in
  String.iter
    (fun c ->
      if c = ' ' || c = '\n' || c = '\t' || c = '\r' then
        (if not !sp then Buffer.add_char b ' '; sp := true)
      else (Buffer.add_char b c; sp := false))
    s;
  Buffer.contents b;;

let sha256_hex (message : string) =
  let k = [|
    0x428a2f98l; 0x71374491l; 0xb5c0fbcfl; 0xe9b5dba5l;
    0x3956c25bl; 0x59f111f1l; 0x923f82a4l; 0xab1c5ed5l;
    0xd807aa98l; 0x12835b01l; 0x243185bel; 0x550c7dc3l;
    0x72be5d74l; 0x80deb1fel; 0x9bdc06a7l; 0xc19bf174l;
    0xe49b69c1l; 0xefbe4786l; 0x0fc19dc6l; 0x240ca1ccl;
    0x2de92c6fl; 0x4a7484aal; 0x5cb0a9dcl; 0x76f988dal;
    0x983e5152l; 0xa831c66dl; 0xb00327c8l; 0xbf597fc7l;
    0xc6e00bf3l; 0xd5a79147l; 0x06ca6351l; 0x14292967l;
    0x27b70a85l; 0x2e1b2138l; 0x4d2c6dfcl; 0x53380d13l;
    0x650a7354l; 0x766a0abbl; 0x81c2c92el; 0x92722c85l;
    0xa2bfe8a1l; 0xa81a664bl; 0xc24b8b70l; 0xc76c51a3l;
    0xd192e819l; 0xd6990624l; 0xf40e3585l; 0x106aa070l;
    0x19a4c116l; 0x1e376c08l; 0x2748774cl; 0x34b0bcb5l;
    0x391c0cb3l; 0x4ed8aa4al; 0x5b9cca4fl; 0x682e6ff3l;
    0x748f82eel; 0x78a5636fl; 0x84c87814l; 0x8cc70208l;
    0x90befffal; 0xa4506cebl; 0xbef9a3f7l; 0xc67178f2l |] in
  let rotr x n =
    Int32.logor (Int32.shift_right_logical x n) (Int32.shift_left x (32 - n)) in
  let get32 s i =
    let b j = Int32.of_int (Char.code s.[i + j]) in
    Int32.logor (Int32.shift_left (b 0) 24)
      (Int32.logor (Int32.shift_left (b 1) 16)
        (Int32.logor (Int32.shift_left (b 2) 8) (b 3))) in
  let len = String.length message in
  let padded = Buffer.create (len + 72) in
  Buffer.add_string padded message;
  Buffer.add_char padded '\x80';
  let pad = if len mod 64 < 56 then 56 - len mod 64 else 120 - len mod 64 in
  for _ = 1 to pad - 1 do Buffer.add_char padded '\x00' done;
  let bitlen = Int64.mul (Int64.of_int len) 8L in
  for i = 7 downto 0 do
    Buffer.add_char padded
      (Char.chr
         (Int64.to_int
            (Int64.logand (Int64.shift_right_logical bitlen (8 * i)) 0xffL)))
  done;
  let data = Buffer.contents padded in
  let h0 = ref 0x6a09e667l and h1 = ref 0xbb67ae85l
  and h2 = ref 0x3c6ef372l and h3 = ref 0xa54ff53al
  and h4 = ref 0x510e527fl and h5 = ref 0x9b05688cl
  and h6 = ref 0x1f83d9abl and h7 = ref 0x5be0cd19l in
  let w = Array.make 64 0l in
  let blocks = String.length data / 64 in
  for block = 0 to blocks - 1 do
    let base = block * 64 in
    for i = 0 to 15 do w.(i) <- get32 data (base + (i * 4)) done;
    for i = 16 to 63 do
      let s0 = Int32.logxor (rotr w.(i - 15) 7)
                 (Int32.logxor (rotr w.(i - 15) 18)
                    (Int32.shift_right_logical w.(i - 15) 3)) in
      let s1 = Int32.logxor (rotr w.(i - 2) 17)
                 (Int32.logxor (rotr w.(i - 2) 19)
                    (Int32.shift_right_logical w.(i - 2) 10)) in
      w.(i) <- Int32.add (Int32.add w.(i - 16) s0) (Int32.add w.(i - 7) s1)
    done;
    let a = ref !h0 and b = ref !h1 and c = ref !h2 and d = ref !h3
    and e = ref !h4 and f = ref !h5 and g = ref !h6 and h = ref !h7 in
    for i = 0 to 63 do
      let s1 = Int32.logxor (rotr !e 6)
                 (Int32.logxor (rotr !e 11) (rotr !e 25)) in
      let ch = Int32.logxor (Int32.logand !e !f)
                 (Int32.logand (Int32.lognot !e) !g) in
      let t1 = Int32.add (Int32.add (Int32.add !h s1)
                            (Int32.add ch k.(i))) w.(i) in
      let s0 = Int32.logxor (rotr !a 2)
                 (Int32.logxor (rotr !a 13) (rotr !a 22)) in
      let maj = Int32.logxor (Int32.logand !a !b)
                  (Int32.logxor (Int32.logand !a !c) (Int32.logand !b !c)) in
      let t2 = Int32.add s0 maj in
      h := !g; g := !f; f := !e;
      e := Int32.add !d t1;
      d := !c; c := !b; b := !a;
      a := Int32.add t1 t2
    done;
    h0 := Int32.add !h0 !a; h1 := Int32.add !h1 !b;
    h2 := Int32.add !h2 !c; h3 := Int32.add !h3 !d;
    h4 := Int32.add !h4 !e; h5 := Int32.add !h5 !f;
    h6 := Int32.add !h6 !g; h7 := Int32.add !h7 !h
  done;
  String.concat ""
    (List.map (fun x -> Printf.sprintf "%08lx" x)
       [!h0; !h1; !h2; !h3; !h4; !h5; !h6; !h7]);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let telescope_theorems = [
  ("NSUM_0", NSUM_0);
  ("NSUM_SUC", NSUM_SUC);
  ("TELESCOPE_STEP", TELESCOPE_STEP);
  ("TELESCOPE_WEIGHTED", TELESCOPE_WEIGHTED);
  ("INT_NSUM_0", INT_NSUM_0);
  ("INT_NSUM_SUC", INT_NSUM_SUC);
  ("INT_TELESCOPE_STEP", INT_TELESCOPE_STEP);
  ("INT_TELESCOPE_WEIGHTED", INT_TELESCOPE_WEIGHTED);
];;

List.iter (fun (name, th) ->
  let statement = canon (string_of_term (concl th)) in
  Printf.printf "%s hyps=%d mask=[%s] sha256=%s statement=%s\n%!"
    name (List.length (hyp th))
    (String.concat "," (List.map string_of_int (stamp_of th)))
    (sha256_hex statement) statement)
  telescope_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) telescope_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) telescope_theorems
      then Printf.printf "===TELESCOPE_OK===\n%!"
      else failwith "TELESCOPE: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "TELESCOPE: a theorem retained hypotheses";;
