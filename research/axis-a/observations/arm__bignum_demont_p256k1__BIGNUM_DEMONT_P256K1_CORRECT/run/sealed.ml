open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_demont_p256k1_mc = define_from_elf "bignum_demont_p256k1_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o";;
let BIGNUM_DEMONT_P256K1_EXEC = ARM_MK_EXEC_RULE bignum_demont_p256k1_mc;;

let out = stdout;;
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

let md5 s = Digest.to_hex (Digest.string s);;

(* ------------------------------------------------------------------------- *)
(* SHA-256 (FIPS 180-4), lowercase hex.                                      *)
(*                                                                           *)
(* HOL Light's stdlib only offers `Digest` (MD5).  The Rust adjudicator      *)
(* checks SHA-256, so the structured line must carry the same digest.  This  *)
(* is self-contained: no external process, no non-stdlib library.            *)
(* ------------------------------------------------------------------------- *)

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

(* Read a file's bytes (binary).  Used to hash the ELF the setup asserted the  *)
(* machine code from, inside this process.                                    *)
let read_binary_file path =
  let ic = open_in_bin path in
  let n = in_channel_length ic in
  let s = really_input_string ic n in
  close_in ic;
  s;;

let is_space_char c = c = ' ' || c = '\n' || c = '\t' || c = '\r';;

(* Read the double-quoted string at or after index [i]; returns                *)
(* [Some (contents, next_index)] or [None].                                    *)
let quoted_string_at s i =
  let n = String.length s in
  let rec skip j = if j < n && is_space_char s.[j] then skip (j + 1) else j in
  let j = skip i in
  if j >= n || s.[j] <> '"' then None
  else
    let b = Buffer.create 32 in
    let rec go k =
      if k >= n then None
      else if s.[k] = '"' then Some (Buffer.contents b, k + 1)
      else (Buffer.add_char b s.[k]; go (k + 1))
    in
    go (j + 1);;

(* All (constant, elf path) pairs from `define_assert_from_elf "c" "path"`.    *)
let asserted_object_pairs text =
  let needle = "define_assert_from_elf" in
  let nl = String.length needle in
  let n = String.length text in
  let rec scan i acc =
    if i + nl > n then List.rev acc
    else if String.sub text i nl = needle then
      match quoted_string_at text (i + nl) with
      | Some (name, j) ->
          (match quoted_string_at text j with
           | Some (path, _) -> scan (i + nl) ((name, path) :: acc)
           | None -> scan (i + nl) acc)
      | None -> scan (i + nl) acc
    else scan (i + 1) acc
  in
  scan 0 [];;

let occurs_substring needle haystack =
  let nl = String.length needle in
  let nh = String.length haystack in
  let rec go i =
    if i + nl > nh then false
    else if String.sub haystack i nl = needle then true
    else go (i + 1)
  in
  nl > 0 && go 0;;

(* The ELF path the kernel asserted the machine code from.  The path comes     *)
(* from the benchmark setup text (the same `define_assert_from_elf` call the   *)
(* kernel executed), selected by the machine-code constant the goal names.    *)
(* [None] means the choice is unavailable or ambiguous; the verdict is then   *)
(* `unbound`, never `checked`.                                                *)
let asserted_object_path goal_text =
  match Sys.getenv_opt "TEKMERION_CAPTURE_SETUP" with
  | None -> None
  | Some setup ->
      (try
         let pairs = asserted_object_pairs (read_binary_file setup) in
         let named =
           List.filter (fun (name, _) -> occurs_substring name goal_text) pairs
         in
         (match named with
          | [ (_, path) ] -> Some path
          | _ ->
              (match pairs with
               | [ (_, path) ] -> Some path
               | _ -> None))
       with _ -> None);;

(* SHA-256 of the ELF bytes on disk, computed in this process. *)
let object_sha256 goal =
  match asserted_object_path (canon (string_of_term goal)) with
  | None -> None
  | Some path ->
      (try Some (sha256_hex (read_binary_file path)) with _ -> None);;

let dump_goals tag gl =
  Printf.fprintf out "BEGIN %s COUNT %d\n" tag (List.length gl);
  List.iteri
    (fun i (asl,w) ->
      Printf.fprintf out "GOAL %d ASMS %d\n" i (List.length asl);
      List.iter
        (fun (_,th) -> Printf.fprintf out "ASM %s\n" (canon (string_of_term (concl th))))
        asl;
      let ts = canon (string_of_term w) in
      Printf.fprintf out "CONCL %s\n" ts;
      let asmtext =
        List.fold_left (fun a (_,th) -> a ^ "\n" ^ canon (string_of_term (concl th)))
          "" asl in
      Printf.fprintf out "DIGEST %s\n" (md5 (asmtext ^ "\n==>\n" ^ ts)))
    gl;
  Printf.fprintf out "END %s\n" tag;
  flush out;;

let run_capture tag tm tac =
  set_goal([],tm);
  e tac;
  let (_,gs,_) = hd(!current_goalstack) in
  dump_goals tag gs;;

(* The foundational axiom mask the project accepts: ETA_AX, SELECT_AX and   *)
(* INFINITY_AX are the three basic axioms, numbered 1..3.  Any other axiom    *)
(* used by the derivation is given an id from 4 upward, so the mask is not    *)
(* silently truncated to the foundational three.                              *)
(* The mask is the theorem's own per-axiom stamp from the stamp3 kernel         *)
(* (`stamp_of th`), not the session-wide registry.  The three basic axioms are  *)
(* allocated ids 1..3 by construction; any other axiom the derivation touches  *)
(* gets an id >= 4, so the mask cannot silently truncate to the foundational    *)
(* set.                                                                        *)
let axiom_mask th = stamp_of th;;

(* Emit the structured verdict for a proved theorem.  The counts, the mask and  *)
(* the conclusion hash are read from `th`.  A HOL Light `thm` is anonymous    *)
(* (`Sequent(hyps, concl)`), so the name is the proof-site binding; it is      *)
(* accepted only when the object's conclusion is the goal registered for that   *)
(* binding, and the authority is the hash computed from the object, not the    *)
(* string.                                                                    *)
let report_structured name goal th =
  if concl th <> goal then
    Printf.fprintf out
      "===VERDICT=== status=unbound theorem=%s reason=conclusion-does-not-match-goal\n"
      name
  else begin
    let conclusion = canon (string_of_term (concl th)) in
    let mask = axiom_mask th in
    match object_sha256 goal with
    | None ->
        Printf.fprintf out
          "===VERDICT=== status=unbound theorem=%s reason=object-unknown\n"
          name
    | Some obj ->
        Printf.fprintf out
          "===VERDICT=== status=checked theorem=%s conclusion_sha256=%s hyp=%d frees=%d axiom_mask=%s object_sha256=%s\n"
          name (sha256_hex conclusion) (List.length (hyp th))
          (List.length (frees (concl th)))
          (String.concat "," (List.map string_of_int mask)) obj
  end;
  flush out;;


let capture_goal : term =
`!z x a pc.
        nonoverlapping (word pc,0x68) (z,8 * 4)
        ==> ensures arm
             (\s. aligned_bytes_loaded s (word pc) bignum_demont_p256k1_mc /\
                  read PC s = word pc /\
                  C_ARGUMENTS [z; x] s /\
                  bignum_from_memory (x,4) s = a)
             (\s. read PC s = word (pc + 0x64) /\
                  (a < p_256k1
                   ==> bignum_from_memory (z,4) s =
                       (inverse_mod p_256k1 (2 EXP 256) * a) MOD p_256k1))
             (MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8] ,,
              MAYCHANGE [memory :> bytes(z,8 * 4)] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`;;
Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
(fun g ->
  try
    (MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `a:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0` THEN
ARM_ACCSTEPS_TAC BIGNUM_DEMONT_P256K1_EXEC (1--25) (1--25) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
MATCH_MP_TAC(TAUT `((2 EXP 256 * t <= (2 EXP 256 - 1) * p_256k1 + a /\
(2 EXP 256 * t == a) (mod p_256k1) ==> t = (inverse_mod p_256k1 (2 EXP 256) * a) MOD p_256k1) /\
2 EXP 256 * t <= (2 EXP 256 - 1) * p_256k1 + a /\
(2 EXP 256 * t == a) (mod p_256k1) ==> t = (inverse_mod p_256k1 (2 EXP 256) * a) MOD p_256k1)`) THEN
CONJ_TAC THENL
[STRIP_TAC THEN CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
CONJ_TAC THENL
[FIRST_X_ASSUM(MP_TAC o GEN_REWRITE_RULE I [GSYM NOT_LT]) THEN
UNDISCH_TAC `a < p_256k1` THEN REWRITE_TAC[p_256k1] THEN ARITH_TAC;
FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
`(e * t == a) (mod p)
==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
REWRITE_TAC[p_256k1] THEN CONV_TAC NUM_REDUCE_CONV];
ALL_TAC] THEN
MATCH_MP_TAC(prove(`! (t:num) (a:num).
(?q. q < 2 EXP 256 /\ 2 EXP 256 * t = a + p_256k1 * q)
==> 2 EXP 256 * t <= (2 EXP 256 - 1) * p_256k1 + a /\
(2 EXP 256 * t == a) (mod p_256k1)`,
REPEAT GEN_TAC THEN DISCH_THEN(X_CHOOSE_THEN `q:num` STRIP_ASSUME_TAC) THEN
CONJ_TAC THENL
[UNDISCH_TAC `2 EXP 256 * t = a + p_256k1 * q` THEN
DISCH_THEN(SUBST1_TAC) THEN
UNDISCH_TAC `q < 2 EXP 256` THEN
REWRITE_TAC[p_256k1] THEN CONV_TAC NUM_REDUCE_CONV THEN
ARITH_TAC;
UNDISCH_TAC `2 EXP 256 * t = a + p_256k1 * q` THEN
DISCH_THEN(SUBST1_TAC) THEN
REWRITE_TAC[CONG_ADD_LCANCEL_EQ_0; CONG_0_DIVIDES; divides] THEN
EXISTS_TAC `q:num` THEN REWRITE_TAC[]])) THEN
EXISTS_TAC `bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]` THEN
CONJ_TAC THENL
[MATCH_MP_TAC BIGNUM_FROM_WORDLIST_BOUND_GEN THEN REWRITE_TAC[LENGTH] THEN ARITH_TAC;
((fun g ->
let mmpin = prove(`! (K:num) (C:num) (t:int64) (l:int64) (q:int64).
word (K * val t) = l /\
word (0 + val l * C) = q /\
(K * C) MOD 2 EXP 64 = 1
==> val q = val t`,
REPEAT GEN_TAC THEN STRIP_TAC THEN
SUBGOAL_THEN `val(l:int64) = (K * val(t:int64)) MOD 2 EXP 64 /\
val(q:int64) = (val(l:int64) * C) MOD 2 EXP 64`
STRIP_ASSUME_TAC THENL
[CONJ_TAC THENL
[MP_TAC(AP_TERM `val:int64->num` (ASSUME `word (K * val(t:int64)) = l:int64`)) THEN
REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN REWRITE_TAC[ADD_CLAUSES] THEN DISCH_TAC THEN ASM_REWRITE_TAC[];
MP_TAC(AP_TERM `val:int64->num` (ASSUME `word (0 + val(l:int64) * C) = q:int64`)) THEN
REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN REWRITE_TAC[ADD_CLAUSES] THEN DISCH_TAC THEN ASM_REWRITE_TAC[]];
SUBGOAL_THEN `(val(l:int64) == K * val(t:int64)) (mod (2 EXP 64))` ASSUME_TAC THENL
[REWRITE_TAC[CONG] THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_MOD_REFL]; ALL_TAC] THEN
SUBGOAL_THEN `(val(q:int64) == val(l:int64) * C) (mod (2 EXP 64))` ASSUME_TAC THENL
[REWRITE_TAC[CONG] THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_MOD_REFL]; ALL_TAC] THEN
SUBGOAL_THEN `(K * C == 1) (mod (2 EXP 64))` ASSUME_TAC THENL
[REWRITE_TAC[CONG] THEN ASM_REWRITE_TAC[] THEN CONV_TAC NUM_REDUCE_CONV; ALL_TAC] THEN
MATCH_MP_TAC CONG_IMP_EQ THEN EXISTS_TAC `2 EXP 64` THEN
REPEAT CONJ_TAC THENL
[REWRITE_TAC[VAL_BOUND_64];
REWRITE_TAC[VAL_BOUND_64];
MATCH_MP_TAC CONG_TRANS THEN
EXISTS_TAC `(K * C) * val(t:int64)` THEN
CONJ_TAC THENL
[MATCH_MP_TAC CONG_TRANS THEN
EXISTS_TAC `(K * val(t:int64)) * C` THEN
CONJ_TAC THENL
[MATCH_MP_TAC CONG_TRANS THEN
EXISTS_TAC `val(l:int64) * C` THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
MATCH_MP_TAC CONG_MULT THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC; REWRITE_TAC[CONG_REFL]]];
REWRITE_TAC[MULT_AC] THEN REWRITE_TAC[CONG_REFL]];
MATCH_MP_TAC (NUMBER_RULE `(a * b == 1) (mod p) ==> (((a * b) * x) == x) (mod p)`) THEN
FIRST_X_ASSUM ACCEPT_TAC]]]) in
(SUBGOAL_THEN `&(val(mullo_s10:int64)):real = &(val(x_0:int64)) /\
&(val(mullo_s13:int64)):real = &(val(sum_s11:int64)) /\
&(val(mullo_s16:int64)):real = &(val(sum_s14:int64)) /\
&(val(mullo_s19:int64)):real = &(val(sum_s17:int64))`
(fun th -> RULE_ASSUM_TAC(REWRITE_RULE (CONJUNCTS th))) THENL
[CONJ_TAC THENL
 [REWRITE_TAC[REAL_OF_NUM_EQ] THEN
MATCH_MP_TAC(ISPECL [`15580212934572586289`;`4294968273`;`x_0:int64`;`mullo_s9:int64`;`mullo_s10:int64`] mmpin) THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONV_TAC NUM_REDUCE_CONV]]
 ;
 CONJ_TAC THENL
 [REWRITE_TAC[REAL_OF_NUM_EQ] THEN
MATCH_MP_TAC(ISPECL [`15580212934572586289`;`4294968273`;`sum_s11:int64`;`mullo_s12:int64`;`mullo_s13:int64`] mmpin) THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONV_TAC NUM_REDUCE_CONV]]
 ;
 CONJ_TAC THENL
 [REWRITE_TAC[REAL_OF_NUM_EQ] THEN
MATCH_MP_TAC(ISPECL [`15580212934572586289`;`4294968273`;`sum_s14:int64`;`mullo_s15:int64`;`mullo_s16:int64`] mmpin) THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONV_TAC NUM_REDUCE_CONV]]
 ;
 REWRITE_TAC[REAL_OF_NUM_EQ] THEN
MATCH_MP_TAC(ISPECL [`15580212934572586289`;`4294968273`;`sum_s17:int64`;`mullo_s18:int64`;`mullo_s19:int64`] mmpin) THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
CONV_TAC NUM_REDUCE_CONV]]
 ]
 ]
 ];
SUBGOAL_THEN `2 EXP 256 * (val(sum_s20:int64) + 2 EXP 64 * val(sum_s21:int64) + 2 EXP 128 * val(sum_s22:int64) + 2 EXP 192 * val(sum_s23:int64)) = (a + p_256k1 * bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]) + 2 EXP 512 * bitval (carry_s23:bool)` ASSUME_TAC THENL
         [REWRITE_TAC[GSYM REAL_OF_NUM_EQ] THEN
          EXPAND_TAC "a" THEN
          REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_256k1] THEN
          ACCUMULATOR_POP_ASSUM_LIST(fun ths ->
            let rs = List.filter (fun th -> is_eq (concl th) &&
              (type_of (lhand (concl th)) = `:real`)) ths in
            MP_TAC (end_itlist CONJ rs)) THEN
          REAL_ARITH_TAC;
          SUBGOAL_THEN `bitval (carry_s23:bool) = 0` ASSUME_TAC THENL
           [SUBGOAL_THEN `val(sum_s20:int64) + 2 EXP 64 * val(sum_s21:int64) + 2 EXP 128 * val(sum_s22:int64) + 2 EXP 192 * val(sum_s23:int64) < 2 EXP 256` ASSUME_TAC THENL
[SUBGOAL_THEN `val(sum_s20:int64) + 2 EXP 64 * val(sum_s21:int64) + 2 EXP 128 * val(sum_s22:int64) + 2 EXP 192 * val(sum_s23:int64) = bignum_of_wordlist[sum_s20;sum_s21;sum_s22;sum_s23]` SUBST1_TAC THENL
[REWRITE_TAC[bignum_of_wordlist] THEN ARITH_TAC; ALL_TAC] THEN
MATCH_MP_TAC BIGNUM_FROM_WORDLIST_BOUND_GEN THEN REWRITE_TAC[LENGTH] THEN ARITH_TAC;
ALL_TAC] THEN
            MATCH_MP_TAC(ISPECL [`val(sum_s20:int64) + 2 EXP 64 * val(sum_s21:int64) + 2 EXP 128 * val(sum_s22:int64) + 2 EXP 192 * val(sum_s23:int64)`;`a:num`;`bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]`;`p_256k1:num`;`carry_s23:bool`]
              (prove(`! (t:num) (aa:num) (qq:num) (pp:num) (b:bool).
                 t < 2 EXP 256 /\ 2 EXP 256 * t = (aa + pp * qq) + 2 EXP 512 * bitval b
                 ==> bitval b = 0`,
               REPEAT GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
REPEAT STRIP_TAC THEN
SUBGOAL_THEN `2 EXP 512 <= 2 EXP 256 * t` MP_TAC THENL
[ASM_REWRITE_TAC[] THEN ARITH_TAC; ALL_TAC] THEN
REWRITE_TAC[ARITH_RULE `2 EXP 512 <= 2 EXP 256 * t <=> 2 EXP 256 <= t`] THEN
ASM_ARITH_TAC))) THEN
            CONJ_TAC THENL [FIRST_X_ASSUM ACCEPT_TAC; FIRST_X_ASSUM ACCEPT_TAC];
            MATCH_MP_TAC(ISPECL [`2 EXP 256 * (val(sum_s20:int64) + 2 EXP 64 * val(sum_s21:int64) + 2 EXP 128 * val(sum_s22:int64) + 2 EXP 192 * val(sum_s23:int64))`;`a + p_256k1 * bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]`;`carry_s23:bool`]
              (prove(`! (A:num) (B:num) (b:bool).
                 A = B + 2 EXP 512 * bitval b /\ bitval b = 0 ==> A = B`,
               REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]))) THEN
            CONJ_TAC THENL [FIRST_X_ASSUM ACCEPT_TAC; FIRST_X_ASSUM ACCEPT_TAC]]]]) g) ORELSE ALL_TAC)]) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_DEMONT_P256K1_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
