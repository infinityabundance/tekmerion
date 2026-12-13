open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_demont_p521_mc = define_from_elf "bignum_demont_p521_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p521/bignum_demont_p521.o";;
let BIGNUM_DEMONT_P521_EXEC = ARM_MK_EXEC_RULE bignum_demont_p521_mc;;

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
`!z x n pc.
        nonoverlapping (word pc,0x58) (z,8 * 9) /\
        (x = z \/ nonoverlapping(x,8 * 9) (z,8 * 9))
        ==> ensures arm
             (\s. aligned_bytes_loaded s (word pc) bignum_demont_p521_mc /\
                  read PC s = word pc /\
                  C_ARGUMENTS [z; x] s /\
                  bignum_from_memory (x,9) s = n)
             (\s. read PC s = word (pc + 0x54) /\
                  (n < p_521
                   ==> bignum_from_memory (z,9) s =
                       (inverse_mod p_521 (2 EXP 576) * n) MOD p_521))
          (MAYCHANGE [PC; X2; X3; X4; X5; X6] ,,
           MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum(z,9)])`;;
Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;
g capture_goal;;
(try e (
MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `n:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,9) s0` THEN
ARM_ACCSTEPS_TAC BIGNUM_DEMONT_P521_EXEC (1--21) (1--21) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
MATCH_MP_TAC(prove(`! (u:num) (n:num).
n < p_521 /\
(?q. q < 2 EXP 55 /\ 2 EXP 55 * u = n + p_521 * q)
==> u = (inverse_mod p_521 (2 EXP 576) * n) MOD p_521`,
REPEAT GEN_TAC THEN STRIP_TAC THEN
SUBGOAL_THEN `p_521 = 2 EXP 521 - 1` SUBST_ALL_TAC THENL
[REWRITE_TAC[p_521] THEN CONV_TAC NUM_REDUCE_CONV; ALL_TAC] THEN
SUBGOAL_THEN `u < 2 EXP 521 - 1` ASSUME_TAC THENL
[SUBGOAL_THEN `2 EXP 55 * u < 2 EXP 55 * (2 EXP 521 - 1)` ASSUME_TAC THENL
[ASM_REWRITE_TAC[] THEN
UNDISCH_TAC `q < 2 EXP 55` THEN
UNDISCH_TAC `n < 2 EXP 521 - 1` THEN
CONV_TAC NUM_REDUCE_CONV THEN ARITH_TAC;
UNDISCH_TAC `2 EXP 55 * u < 2 EXP 55 * (2 EXP 521 - 1)` THEN
REWRITE_TAC[LT_MULT_LCANCEL; EXP_EQ_0; ARITH_EQ] THEN SIMP_TAC[]];
ALL_TAC] THEN
SUBGOAL_THEN `(2 EXP 576 * u == n) (mod (2 EXP 521 - 1))` ASSUME_TAC THENL
[SUBGOAL_THEN `2 EXP 576 * u = 2 EXP 521 * (2 EXP 55 * u)` SUBST1_TAC THENL
[REWRITE_TAC[ARITH_RULE `2 EXP 576 = 2 EXP 521 * 2 EXP 55`] THEN
REWRITE_TAC[MULT_ASSOC] THEN REFL_TAC;
ASM_REWRITE_TAC[] THEN
REWRITE_TAC[CONG;
ARITH_RULE `2 EXP 521 * (n + (2 EXP 521 - 1) * q) =
n + (2 EXP 521 - 1) * (n + 2 EXP 521 * q)`;
MOD_MULT_ADD] THEN REFL_TAC];
ALL_TAC] THEN
CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
CONJ_TAC THENL
[SIMP_TAC[ARITH_RULE `~(2 EXP 521 - 1 = 0)`] THEN
FIRST_X_ASSUM ACCEPT_TAC;
FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
`(e * t == a) (mod p) ==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
REWRITE_TAC[p_521] THEN CONV_TAC NUM_REDUCE_CONV])) THEN
CONJ_TAC THENL
[FIRST_X_ASSUM ACCEPT_TAC;
EXISTS_TAC `val(x_0:int64) MOD 2 EXP 55` THEN
CONJ_TAC THENL
[REWRITE_TAC[MOD_LT_EQ] THEN CONV_TAC NUM_REDUCE_CONV;
(fun g -> try (((fun g -> let j64 = prove(`! (h:int64) (l:int64). val(word_subword (word_join h l : int128) (55,64) : int64) = 2 EXP (64 - 55) * (val h MOD 2 EXP 55) + val l DIV 2 EXP 55`, REPEAT GEN_TAC THEN MATCH_ACCEPT_TAC (MATCH_MP (ISPECL [`h:int64`;`l:int64`;`55`] VAL_WORD_SUBWORD_JOIN_64) (ARITH_RULE `55 <= 64`))) in let hd_lemma = prove(`! (x8:int64) (x0:int64). val x8 < 2 EXP 9 ==> val(word_or x8 (word_shl x0 9)) = val x8 + 2 EXP 9 * (val x0 MOD 2 EXP 55)`, REPEAT GEN_TAC THEN DISCH_TAC THEN SUBGOAL_THEN `val(word_shl (x0:int64) 9) = 2 EXP 9 * (val x0 MOD 2 EXP 55)` ASSUME_TAC THENL [REWRITE_TAC[VAL_WORD_SHL; DIMINDEX_64] THEN REWRITE_TAC[ARITH_RULE `2 EXP 64 = 2 EXP 9 * 2 EXP 55`] THEN REWRITE_TAC[MOD_MULT2]; ALL_TAC] THEN SUBGOAL_THEN `word_and (x8:int64) (word_shl (x0:int64) 9) = word 0` ASSUME_TAC THENL [REWRITE_TAC[WORD_EQ_BITS_ALT] THEN X_GEN_TAC `i:num` THEN DISCH_TAC THEN REWRITE_TAC[BIT_WORD_AND; BIT_WORD_SHL; BIT_WORD_0] THEN ASM_CASES_TAC `9 <= i` THENL [REWRITE_TAC[BIT_VAL] THEN SUBGOAL_THEN `val(x8:int64) DIV 2 EXP i = 0` (fun th -> REWRITE_TAC[th]) THENL [MATCH_MP_TAC DIV_LT THEN TRANS_TAC LTE_TRANS `2 EXP 9` THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[LE_EXP] THEN CONV_TAC NUM_REDUCE_CONV THEN UNDISCH_TAC `9 <= i` THEN ARITH_TAC; REWRITE_TAC[ODD]]; ASM_REWRITE_TAC[]]; ALL_TAC] THEN SUBGOAL_THEN `val(word_or (x8:int64) (word_shl (x0:int64) 9)) = val x8 + val(word_shl (x0:int64) 9)` ASSUME_TAC THENL [MATCH_MP_TAC VAL_WORD_OR_DISJOINT THEN FIRST_X_ASSUM ACCEPT_TAC; ASM_REWRITE_TAC[]]) in let mod2 = prove(`! (z:num). (2 EXP 9 * z) MOD 2 EXP 64 = 2 EXP 9 * (z MOD 2 EXP 55)`, GEN_TAC THEN REWRITE_TAC[ARITH_RULE `2 EXP 64 = 2 EXP 9 * 2 EXP 55`] THEN REWRITE_TAC[MOD_MULT2]) in let div2 = prove(`! (z:num). (2 EXP 9 * z) DIV 2 EXP 64 = z DIV 2 EXP 55`, GEN_TAC THEN MP_TAC(ISPECL [`2 EXP 9`;`z:num`;`2 EXP 55`] DIV_MULT2) THEN REWRITE_TAC[ARITH_RULE `2 EXP 9 * 2 EXP 55 = 2 EXP 64`] THEN SIMP_TAC[EXP_EQ_0; ARITH_EQ]) in let df = List.map (fun mt -> CONV_RULE (REWRITE_CONV[MULT_SYM]) (ISPECL [mt; `2 EXP 55`] (CONJUNCT1 DIVISION_SIMP))) [`val(x_0:int64)`;`val(x_1:int64)`;`val(x_2:int64)`;`val(x_3:int64)`;`val(x_4:int64)`;`val(x_5:int64)`;`val(x_6:int64)`;`val(x_7:int64)`;`val(x_8:int64)`;`val(word_or (x_8:int64) (word_shl (x_0:int64) 9))`] in (SUBGOAL_THEN `p_521 = 2 EXP 521 - 1` SUBST_ALL_TAC THENL [REWRITE_TAC[p_521] THEN CONV_TAC NUM_REDUCE_CONV; ALL_TAC] THEN SUBGOAL_THEN `val(x_8:int64) < 2 EXP 9` ASSUME_TAC THENL [UNDISCH_TAC `n < 2 EXP 521 - 1` THEN CONV_TAC NUM_REDUCE_CONV THEN DISCH_TAC THEN ASM_ARITH_TAC; ALL_TAC] THEN SUBGOAL_THEN `val(word_or (x_8:int64) (word_shl (x_0:int64) 9)) = val(x_8:int64) + 2 EXP 9 * (val(x_0:int64) MOD 2 EXP 55)` ASSUME_TAC THENL [MATCH_MP_TAC hd_lemma THEN FIRST_X_ASSUM ACCEPT_TAC; ALL_TAC] THEN SUBGOAL_THEN `val(mulhi_s20:int64) = val(word_or (x_8:int64) (word_shl (x_0:int64) 9)) DIV 2 EXP 55` (fun th -> REWRITE_TAC[th]) THENL [SUBGOAL_THEN `val(mullo_s20:int64) = (2 EXP 9 * val(word_or (x_8:int64) (word_shl (x_0:int64) 9))) MOD 2 EXP 64` ASSUME_TAC THENL [MATCH_ACCEPT_TAC (SYM (CONV_RULE (LAND_CONV (REWRITE_CONV[VAL_WORD_SHL; DIMINDEX_64])) (AP_TERM `val:int64->num` (ASSUME `word_shl (word_or (x_8:int64) (word_shl (x_0:int64) 9)) 9 = mullo_s20:int64`)))); ALL_TAC] THEN SUBGOAL_THEN `2 EXP 64 * val(mulhi_s20:int64) + val(mullo_s20:int64) = 2 EXP 9 * val(word_or (x_8:int64) (word_shl (x_0:int64) 9))` ASSUME_TAC THENL [MATCH_ACCEPT_TAC (CONV_RULE (REWRITE_CONV[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ]) (ASSUME `&2 pow 64 * &(val(mulhi_s20:int64)) + &(val(mullo_s20:int64)) = &2 pow 9 * &(val(word_or (x_8:int64) (word_shl (x_0:int64) 9)))`)); ALL_TAC] THEN SUBGOAL_THEN `(2 EXP 9 * val(word_or (x_8:int64) (word_shl (x_0:int64) 9))) MOD 2 EXP 64 = 2 EXP 9 * (val(word_or (x_8:int64) (word_shl (x_0:int64) 9)) MOD 2 EXP 55)` ASSUME_TAC THENL [MATCH_ACCEPT_TAC (ISPEC `val(word_or (x_8:int64) (word_shl (x_0:int64) 9))` mod2); ALL_TAC] THEN SUBGOAL_THEN `(2 EXP 9 * val(word_or (x_8:int64) (word_shl (x_0:int64) 9))) DIV 2 EXP 64 = val(word_or (x_8:int64) (word_shl (x_0:int64) 9)) DIV 2 EXP 55` ASSUME_TAC THENL [MATCH_ACCEPT_TAC (ISPEC `val(word_or (x_8:int64) (word_shl (x_0:int64) 9))` div2); ALL_TAC] THEN ASM_ARITH_TAC; ALL_TAC] THEN REWRITE_TAC[j64] THEN EVERY (List.map ASSUME_TAC df) THEN ASM_ARITH_TAC) g)) g) with e -> (Printf.printf "TELFAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g))]]) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_DEMONT_P521_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
