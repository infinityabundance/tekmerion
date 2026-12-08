open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_gt_mc = define_from_elf "bignum_gt_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_gt.o";;
let bignum_gt_tmc = define_trimmed "bignum_gt_tmc" bignum_gt_mc;;
let BIGNUM_GT_EXEC = X86_MK_EXEC_RULE bignum_gt_tmc;;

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
`!m a x n b y pc.
        ensures x86
          (\s. bytes_loaded s (word pc) bignum_gt_tmc /\
               read RIP s = word pc /\
               C_ARGUMENTS [m;a;n;b] s /\
               bignum_from_memory(a,val m) s = x /\
               bignum_from_memory(b,val n) s = y)
          (\s'. (read RIP s' = word(pc + 0x38) \/
                 read RIP s' = word(pc + 0x6b)) /\
                C_RETURN s' = if x > y then word 1 else word 0)
          (MAYCHANGE [RIP; RDI; RDX; RAX; R8] ,,
           MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`;;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
(fun g ->
  try
    ((W64_GEN_TAC `m:num` THEN X_GEN_TAC `a:int64` THEN X_GEN_TAC `x:num` THEN W64_GEN_TAC `n:num` THEN X_GEN_TAC `b:int64` THEN X_GEN_TAC `y:num` THEN X_GEN_TAC `pc:num` THEN
REWRITE_TAC[GT; GE; C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_GT_EXEC] THEN
BIGNUM_RANGE_TAC "n" "y" THEN BIGNUM_RANGE_TAC "m" "x" THEN
ASM_CASES_TAC `m <= n` THENL
 [ SUBGOAL_THEN `~(n < m)` ASSUME_TAC THENL [ASM_REWRITE_TAC[NOT_LT]; ALL_TAC] THEN
   ENSURES_SEQUENCE_TAC `pc + 0x2d` `\t. read RDX t = word(n - m + 1) /\ read RCX t = b /\ read RSI t = a /\ read R8 t = word m /\ bignum_from_memory (b,n) t = y /\ bignum_from_memory (a,m) t = x /\ (read CF t <=> lowdigits y m < lowdigits x m)` THEN
   CONJ_TAC THENL
    [ ASM_CASES_TAC `m = 0` THENL
       [ UNDISCH_THEN `m = 0` SUBST_ALL_TAC THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; SUB_0] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--6) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[LOWDIGITS_0; LT_REFL] THEN CONV_TAC WORD_RULE;
         ALL_TAC ] THEN
      ENSURES_WHILE_PUP_TAC `m:num` `pc + 0x10` `pc + 0x1e` `\r t. (read RDX t = word(n - m + 1) /\ read RCX t = b /\ read RSI t = a /\ read RDI t = word(m - r) /\ read R8 t = word r /\ bignum_from_memory (b,n) t = y /\ bignum_from_memory (a,m) t = x /\ (read CF t <=> lowdigits y r < lowdigits x r)) /\ (read ZF t <=> r = m)` THEN
      ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
       [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; SUB_0] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--6) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[LOWDIGITS_0; LT_REFL] THEN ASM_SIMP_TAC[WORD_IWORD; GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_SUB] THEN CONV_TAC WORD_RULE;
         ALL_TAC;
         X_GEN_TAC `r:num` THEN STRIP_TAC THEN VAL_INT64_TAC `r:num` THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC [1] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[] THEN VAL_INT64_TAC `m - r:num` THEN ASM_REWRITE_TAC[SUB_EQ_0; NOT_LE];
         REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--2) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[] ] THEN
      X_GEN_TAC `r:num` THEN STRIP_TAC THEN
SUBGOAL_THEN `r:num < n` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
VAL_INT64_TAC `r:num` THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
ENSURES_INIT_TAC "s0" THEN
SUBGOAL_THEN `read(memory :> bytes64(word_add b (word(8 * r)))) s0 = word(bigdigit y r) /\ read(memory :> bytes64(word_add a (word(8 * r)))) s0 = word(bigdigit x r)` ASSUME_TAC THENL
 [ MAP_EVERY EXPAND_TAC ["y"; "x"] THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[WORD_VAL]; ALL_TAC ] THEN
X86_STEPS_TAC BIGNUM_GT_EXEC (1--4) THEN ENSURES_FINAL_STATE_TAC THEN
ASM_REWRITE_TAC[] THEN
ASM_SIMP_TAC[WORD_IWORD; GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_SUB; ARITH_RULE `r < m ==> r <= m /\ r + 1 <= m`] THEN
REPLICATE_TAC 2 (CONJ_TAC THENL [CONV_TAC WORD_RULE; ALL_TAC]) THEN
CONJ_TAC THENL
 [ REWRITE_TAC[GSYM WORD_IWORD; LOWDIGITS_CLAUSES] THEN SIMP_TAC[LEXICOGRAPHIC_LT; LOWDIGITS_BOUND] THEN SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN ARITH_TAC;
   REWRITE_TAC[WORD_RULE `word_sub (iword(m - r)) (iword j) = word_sub (iword m) (iword(r + j))`] THEN REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0] THEN REWRITE_TAC[GSYM WORD_IWORD; INT_OF_NUM_ADD] THEN GEN_REWRITE_TAC RAND_CONV [EQ_SYM_EQ] THEN MATCH_MP_TAC WORD_EQ_IMP THEN REWRITE_TAC[DIMINDEX_64] THEN SIMPLE_ARITH_TAC ];
      ASM_CASES_TAC `n:num = m` THENL
       [ UNDISCH_THEN `n:num = m` SUBST_ALL_TAC THEN REWRITE_TAC[SUB_REFL; ADD_CLAUSES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--4) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_SIMP_TAC[LOWDIGITS_SELF] THEN COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC WORD_RULE;
         ALL_TAC ] THEN
      SUBGOAL_THEN `m:num < n /\ 0 < n - m /\ n - m < 2 EXP 64` STRIP_ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
      ENSURES_WHILE_PUP_TAC `n - m:num` `pc + 0x22` `pc + 0x30` `\r t. (read RDX t = word(n - m - r) /\ read RCX t = b /\ read R8 t = word(m + r) /\ bignum_from_memory (b,n) t = y /\ (read CF t <=> lowdigits y (m + r) < lowdigits x (m + r))) /\ (read ZF t <=> r = n - m)` THEN
      ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
       [ SIMPLE_ARITH_TAC;
         ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--2) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[ADD_CLAUSES; SUB_0] THEN CONJ_TAC THENL [ALL_TAC; CONV_TAC WORD_RULE] THEN REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0; WORD_RULE `word(m + 1):int64 = word 1 <=> word m:int64 = word 0`] THEN ASM_SIMP_TAC[WORD_EQ_0; DIMINDEX_64; SUB_EQ_0; NOT_LE];
         ALL_TAC;
         X_GEN_TAC `r:num` THEN STRIP_TAC THEN VAL_INT64_TAC `r:num` THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC [1] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[] THEN VAL_INT64_TAC `n - m - r:num` THEN ASM_REWRITE_TAC[SUB_EQ_0; NOT_LE];
         REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[WORD_NEG_NEG] THEN GEN_REWRITE_TAC RAND_CONV [GSYM COND_RAND] THEN AP_TERM_TAC THEN REWRITE_TAC[GSYM bitval] THEN AP_TERM_TAC THEN ASM_SIMP_TAC[ARITH_RULE `m <= n ==> m + n - m = n`] THEN BINOP_TAC THEN MATCH_MP_TAC LOWDIGITS_SELF THEN ASM_REWRITE_TAC[] THEN TRANS_TAC LTE_TRANS `2 EXP (64 * m)` THEN ASM_REWRITE_TAC[LE_EXP; ARITH_EQ; LE_MULT_LCANCEL] ] THEN
      X_GEN_TAC `r:num` THEN STRIP_TAC THEN
SUBGOAL_THEN `r:num < n /\ m + r < n` STRIP_ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
VAL_INT64_TAC `m + r:num` THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
ENSURES_INIT_TAC "s0" THEN
SUBGOAL_THEN `read(memory :> bytes64(word_add b (word(8 * (m + r))))) s0 = word(bigdigit y (m + r))` ASSUME_TAC THENL
 [ EXPAND_TAC "y" THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[WORD_VAL]; ALL_TAC ] THEN
X86_STEPS_TAC BIGNUM_GT_EXEC (1--4) THEN ENSURES_FINAL_STATE_TAC THEN
ASM_REWRITE_TAC[] THEN
REPEAT CONJ_TAC THENL
 [ REWRITE_TAC[WORD_RULE `word_sub x (word 1) = word y <=> x = word(y + 1)`] THEN AP_TERM_TAC THEN UNDISCH_TAC `m + r:num < n` THEN ARITH_TAC;
   CONV_TAC WORD_RULE;
   SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN REWRITE_TAC[ADD_ASSOC; LOWDIGITS_CLAUSES] THEN SIMP_TAC[LEXICOGRAPHIC_LT; LOWDIGITS_BOUND] THEN SUBGOAL_THEN `bigdigit x (m + r) = 0` SUBST1_TAC THENL [ MATCH_MP_TAC BIGDIGIT_ZERO THEN TRANS_TAC LTE_TRANS `2 EXP (64 * m)` THEN ASM_REWRITE_TAC[LE_EXP; ARITH_EQ] THEN ARITH_TAC; REWRITE_TAC[bitval] THEN ARITH_TAC ]; REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0] THEN ASM_SIMP_TAC[ARITH_RULE `m + r < n ==> (r + 1 = n - m <=> n - m - r = 1)`] THEN MATCH_MP_TAC WORD_EQ_IMP THEN REWRITE_TAC[DIMINDEX_64] THEN UNDISCH_TAC `n < 2 EXP 64` THEN ARITH_TAC ] ];
    RULE_ASSUM_TAC(REWRITE_RULE[NOT_LE]) THEN
    SUBGOAL_THEN `n:num <= m` ASSUME_TAC THENL [ASM_SIMP_TAC[LT_IMP_LE]; ALL_TAC] THEN
    ENSURES_SEQUENCE_TAC `pc + 0x54` `\t. read RDI t = word(m - n) /\ read RCX t = b /\ read RSI t = a /\ read R8 t = word n /\ bignum_from_memory (b,n) t = y /\ bignum_from_memory (a,m) t = x /\ (read CF t <=> lowdigits y n < lowdigits x n)` THEN
    CONJ_TAC THENL
     [ ASM_CASES_TAC `n = 0` THENL
        [ UNDISCH_THEN `n = 0` SUBST_ALL_TAC THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; SUB_0] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--7) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[LOWDIGITS_0; LT_REFL; WORD_RULE `word_add (word_sub (word 0) y) y = word 0`] THEN CONV_TAC WORD_RULE;
          ALL_TAC ] THEN
       ENSURES_WHILE_PUP_TAC `n:num` `pc + 0x44` `pc + 0x52` `\r t. (read RDI t = word(m - n) /\ read RCX t = b /\ read RSI t = a /\ read RDX t = word(n - r) /\ read R8 t = word r /\ bignum_from_memory (b,n) t = y /\ bignum_from_memory (a,m) t = x /\ (read CF t <=> lowdigits y r < lowdigits x r)) /\ (read ZF t <=> r = n)` THEN
       ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
        [ ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; SUB_0] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--7) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[LOWDIGITS_0; LT_REFL] THEN ASM_REWRITE_TAC[WORD_RULE `word_add (word_sub x y) y = x`] THEN ASM_REWRITE_TAC[WORD_SUB];
          ALL_TAC;
          X_GEN_TAC `r:num` THEN STRIP_TAC THEN VAL_INT64_TAC `r:num` THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC [1] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[] THEN VAL_INT64_TAC `n - r:num` THEN ASM_REWRITE_TAC[SUB_EQ_0; NOT_LE];
          REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC [1] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[] ] THEN
       X_GEN_TAC `r:num` THEN STRIP_TAC THEN
SUBGOAL_THEN `r:num < m` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
VAL_INT64_TAC `r:num` THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
ENSURES_INIT_TAC "s0" THEN
SUBGOAL_THEN `read(memory :> bytes64(word_add b (word(8 * r)))) s0 = word(bigdigit y r) /\ read(memory :> bytes64(word_add a (word(8 * r)))) s0 = word(bigdigit x r)` ASSUME_TAC THENL
 [ MAP_EVERY EXPAND_TAC ["y"; "x"] THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[WORD_VAL]; ALL_TAC ] THEN
X86_STEPS_TAC BIGNUM_GT_EXEC (1--4) THEN ENSURES_FINAL_STATE_TAC THEN
ASM_REWRITE_TAC[] THEN
ASM_SIMP_TAC[WORD_IWORD; GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_SUB; ARITH_RULE `r < n ==> r <= n /\ r + 1 <= n`] THEN
REPLICATE_TAC 2 (CONJ_TAC THENL [CONV_TAC WORD_RULE; ALL_TAC]) THEN
CONJ_TAC THENL
 [ REWRITE_TAC[GSYM WORD_IWORD; LOWDIGITS_CLAUSES] THEN SIMP_TAC[LEXICOGRAPHIC_LT; LOWDIGITS_BOUND] THEN SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN ARITH_TAC;
   REWRITE_TAC[WORD_RULE `word_sub (iword(m - r)) (iword j) = word_sub (iword m) (iword(r + j))`] THEN REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0] THEN REWRITE_TAC[GSYM WORD_IWORD; INT_OF_NUM_ADD] THEN GEN_REWRITE_TAC RAND_CONV [EQ_SYM_EQ] THEN MATCH_MP_TAC WORD_EQ_IMP THEN REWRITE_TAC[DIMINDEX_64] THEN SIMPLE_ARITH_TAC ];
       SUBGOAL_THEN `~(m = n) /\ n:num < m /\ 0 < m - n /\ m - n < 2 EXP 64` STRIP_ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
       ENSURES_WHILE_PUP_TAC `m - n:num` `pc + 0x54` `pc + 0x63` `\r t. (read RDI t = word(m - n - r) /\ read RSI t = a /\ read R8 t = word(n + r) /\ bignum_from_memory (a,m) t = x /\ (read CF t <=> lowdigits y (n + r) < lowdigits x (n + r))) /\ (read ZF t <=> r = m - n)` THEN
       ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
        [ SIMPLE_ARITH_TAC;
          ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[SUB_0; ADD_CLAUSES];
          ALL_TAC;
          X_GEN_TAC `r:num` THEN STRIP_TAC THEN VAL_INT64_TAC `r:num` THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC [1] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[] THEN VAL_INT64_TAC `m - n - r:num` THEN ASM_REWRITE_TAC[SUB_EQ_0; NOT_LE];
          REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_GT_EXEC (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[WORD_NEG_NEG] THEN GEN_REWRITE_TAC RAND_CONV [GSYM COND_RAND] THEN AP_TERM_TAC THEN REWRITE_TAC[GSYM bitval] THEN AP_TERM_TAC THEN ASM_SIMP_TAC[ARITH_RULE `m <= n ==> m + n - m = n`] THEN BINOP_TAC THEN MATCH_MP_TAC LOWDIGITS_SELF THEN ASM_REWRITE_TAC[] THEN TRANS_TAC LTE_TRANS `2 EXP (64 * n)` THEN ASM_REWRITE_TAC[LE_EXP; ARITH_EQ; LE_MULT_LCANCEL] ] THEN
       X_GEN_TAC `r:num` THEN STRIP_TAC THEN
SUBGOAL_THEN `r:num < m /\ n + r < m` STRIP_ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
VAL_INT64_TAC `n + r:num` THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
ENSURES_INIT_TAC "s0" THEN
SUBGOAL_THEN `read(memory :> bytes64(word_add a (word(8 * (n + r))))) s0 = word(bigdigit x (n + r))` ASSUME_TAC THENL
 [ EXPAND_TAC "x" THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[WORD_VAL]; ALL_TAC ] THEN
X86_STEPS_TAC BIGNUM_GT_EXEC (1--4) THEN ENSURES_FINAL_STATE_TAC THEN
ASM_REWRITE_TAC[] THEN
REPEAT CONJ_TAC THENL
 [ REWRITE_TAC[WORD_RULE `word_sub x (word 1) = word y <=> x = word(y + 1)`] THEN AP_TERM_TAC THEN UNDISCH_TAC `n + r:num < m` THEN ARITH_TAC;
   CONV_TAC WORD_RULE;
   SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN REWRITE_TAC[ADD_ASSOC; LOWDIGITS_CLAUSES] THEN SIMP_TAC[LEXICOGRAPHIC_LT; LOWDIGITS_BOUND] THEN SUBGOAL_THEN `bigdigit y (n + r) = 0` SUBST1_TAC THENL [ MATCH_MP_TAC BIGDIGIT_ZERO THEN TRANS_TAC LTE_TRANS `2 EXP (64 * n)` THEN ASM_REWRITE_TAC[LE_EXP; ARITH_EQ] THEN ARITH_TAC; REWRITE_TAC[bitval] THEN ARITH_TAC ]; REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0] THEN ASM_SIMP_TAC[ARITH_RULE `n + r < m ==> (r + 1 = m - n <=> m - n - r = 1)`] THEN MATCH_MP_TAC WORD_EQ_IMP THEN REWRITE_TAC[DIMINDEX_64] THEN UNDISCH_TAC `m < 2 EXP 64` THEN ARITH_TAC ] ] ])) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_GT_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
