open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_shl_small_mc = define_from_elf "bignum_shl_small_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_shl_small.o";;
let bignum_shl_small_tmc = define_trimmed "bignum_shl_small_tmc" bignum_shl_small_mc;;
let BIGNUM_SHL_SMALL_EXEC = X86_MK_CORE_EXEC_RULE bignum_shl_small_tmc;;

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
`!p z n x a c pc.
        nonoverlapping (word pc,0x5d) (z,8 * val p) /\
        (x = z \/ nonoverlapping(x,8 * val n) (z,8 * val p))
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_shl_small_tmc) /\
                  read RIP s = word pc /\
                  C_ARGUMENTS [p;z;n;x;c] s /\
                  bignum_from_memory (x,val n) s = a)
             (\s. read RIP s = word(pc + 0x5c) /\
                  bignum_from_memory (z,val p) s =
                  lowdigits (2 EXP (val c MOD 64) * a) (val p) /\
                  (p = n
                   ==> C_RETURN s =
                       word(highdigits (2 EXP (val c MOD 64) * a) (val p))))
             (MAYCHANGE [RIP; RAX; RCX; RDX; R8; R9; R10; R11] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
              MAYCHANGE [memory :> bignum(z,val p)])`;;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
(fun g ->
  try
    (W64_GEN_TAC `p:num` THEN X_GEN_TAC `z:int64` THEN
  W64_GEN_TAC `n:num` THEN X_GEN_TAC `x:int64` THEN
  X_GEN_TAC `a:num` THEN W64_GEN_TAC `c:num` THEN X_GEN_TAC `pc:num` THEN
  REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN DISCH_TAC THEN
  BIGNUM_TERMRANGE_TAC `n:num` `a:num` THEN
  ENSURES_SEQUENCE_TAC `pc + 0x5c`
   `\s. 2 EXP (64 * p) * val(read RAX s) + bignum_from_memory(z,p) s =
        2 EXP (c MOD 64) * lowdigits a p` THEN
  REWRITE_TAC[] THEN CONJ_TAC THENL
   [ALL_TAC;
    ENSURES_INIT_TAC "s0" THEN ENSURES_FINAL_STATE_TAC THEN
    ASM_REWRITE_TAC[] THEN
    UNDISCH_THEN
     `2 EXP (64 * p) * val(read RAX s0) + bignum_from_memory(z,p) s0 =
      2 EXP (c MOD 64) * lowdigits a p`
     (fun th -> MP_TAC(AP_TERM `\x. x DIV 2 EXP (64 * p)` th) THEN
                MP_TAC(AP_TERM `\x. x MOD 2 EXP (64 * p)` th)) THEN
    ASM_SIMP_TAC[MOD_MULT_ADD; DIV_MULT_ADD; EXP_EQ_0; ARITH_EQ; ADD_CLAUSES;
                 DIV_LT; MOD_LT_EQ; MOD_LT; BIGNUM_FROM_MEMORY_BOUND;
                 lowdigits; highdigits] THEN
    CONV_TAC MOD_DOWN_CONV THEN SIMP_TAC[VAL_WORD_GALOIS] THEN
    REPLICATE_TAC 2 (DISCH_THEN(K ALL_TAC)) THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM VAL_EQ] THEN ASM_SIMP_TAC[MOD_LT]] THEN

  ENSURES_SEQUENCE_TAC `pc + 0xd`
   `\s. read RDI s = word p /\
        read RSI s = z /\
        read RDX s = word(MIN n p) /\
        read RCX s = x /\
        read R8 s = word c /\
        read RAX s = word 0 /\
        read R11 s = word 0 /\
        bignum_from_memory(x,MIN n p) s = lowdigits a p` THEN
  CONJ_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
    ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC BIGNUM_SHL_SMALL_EXEC (1--4) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
    ASM_REWRITE_TAC[lowdigits; REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]
        (GSYM BIGNUM_FROM_MEMORY_MOD)] THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM COND_RAND] THEN
    AP_TERM_TAC THEN ARITH_TAC;
    FIRST_X_ASSUM(CONJUNCTS_THEN MP_TAC)] THEN
  SUBGOAL_THEN
   `!w n. w = z \/
          nonoverlapping_modulo (2 EXP 64) (val w,8 * n) (val z,8 * p)
          ==> w:int64 = z \/
              nonoverlapping_modulo (2 EXP 64)
                 (val w,8 * MIN n p) (val z,8 * p)`
   (fun th -> DISCH_THEN(MP_TAC o MATCH_MP th))
  THENL
   [POP_ASSUM_LIST(K ALL_TAC) THEN REPEAT GEN_TAC THEN
    MATCH_MP_TAC MONO_OR THEN REWRITE_TAC[] THEN
    DISCH_TAC THEN NONOVERLAPPING_TAC;
    ALL_TAC] THEN
  MAP_EVERY UNDISCH_TAC
   [`c < 2 EXP 64`; `p < 2 EXP 64`;
    `val(word c:int64) = c`; `val(word p:int64) = p`] THEN
  SUBGOAL_THEN `MIN n p < 2 EXP 64` MP_TAC THENL
   [ASM_ARITH_TAC; POP_ASSUM_LIST(K ALL_TAC)] THEN
  MP_TAC(ARITH_RULE `MIN n p <= p`) THEN
  MAP_EVERY SPEC_TAC
   [`lowdigits a p`,`a:num`; `MIN n p`,`n:num`] THEN
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN REPEAT DISCH_TAC THEN
  VAL_INT64_TAC `n:num` THEN BIGNUM_RANGE_TAC "n" "a" THEN
  SUBGOAL_THEN `a < 2 EXP (64 * p)` ASSUME_TAC THENL
   [TRANS_TAC LTE_TRANS `2 EXP (64 * n)` THEN ASM_REWRITE_TAC[LE_EXP] THEN
    ASM_REWRITE_TAC[ARITH_EQ; LE_MULT_LCANCEL];
    ALL_TAC] THEN

  FIRST_ASSUM(MP_TAC o MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ]
    NONOVERLAPPING_IMP_SMALL_RIGHT_ALT)) THEN
  ANTS_TAC THENL [CONV_TAC NUM_REDUCE_CONV; DISCH_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x3c`
   `\s. read RDI s = word p /\
        read RSI s = z /\
        read R11 s = word n /\
        2 EXP (64 * n) * val (read RAX s) + bignum_from_memory(z,n) s =
        2 EXP (c MOD 64) * a` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `n = 0` THENL
     [UNDISCH_THEN `n = 0` SUBST_ALL_TAC THEN
      FIRST_X_ASSUM(SUBST_ALL_TAC o MATCH_MP (ARITH_RULE
       `a < 2 EXP (64 * 0) ==> a = 0`)) THEN
      ENSURES_INIT_TAC "s0" THEN
      X86_STEPS_TAC BIGNUM_SHL_SMALL_EXEC (1--2) THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; MULT_CLAUSES; ADD_CLAUSES];
      ALL_TAC] THEN

    ENSURES_WHILE_UP_TAC `n:num` `pc + 0x18` `pc + 0x2d`
     `\j s. read RDI s = word p /\
            read RSI s = z /\
            read RDX s = word n /\
            read R9 s = x /\
            read RCX s = word c /\
            read R11 s = word j /\
            bignum_from_memory(word_add x (word (8 * j)),n - j) s =
            highdigits a j /\
            2 EXP (64 * j) * val(read RAX s) DIV 2 EXP (64 - c MOD 64) +
            bignum_from_memory(z,j) s =
            2 EXP (c MOD 64) * lowdigits a j` THEN
    ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
     [X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--4) THEN
      SIMP_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY_TRIVIAL] THEN
      REWRITE_TAC[LOWDIGITS_0; DIV_0; VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES;
                  WORD_ADD_0; HIGHDIGITS_0; SUB_0] THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES];

      X_GEN_TAC `j:num` THEN STRIP_TAC THEN VAL_INT64_TAC `j:num` THEN
      SUBGOAL_THEN `j:num < p` ASSUME_TAC THENL
       [SIMPLE_ARITH_TAC; ALL_TAC] THEN
      GHOST_INTRO_TAC `b:int64` `read RAX` THEN
      GEN_REWRITE_TAC (RATOR_CONV o LAND_CONV o ONCE_DEPTH_CONV)
       [BIGNUM_FROM_MEMORY_OFFSET_EQ_HIGHDIGITS] THEN
      ASM_REWRITE_TAC[ARITH_RULE `n - j = 0 <=> ~(j < n)`] THEN
      REWRITE_TAC[ARITH_RULE `k - j - 1 = k - (j + 1)`] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
      X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--6) THEN
      SIMP_TAC[VAL_WORD_SUBWORD_JOIN_64; DIMINDEX_64; GSYM WORD_ADD;
               ARITH_RULE `64 - n <= 64`] THEN
      SIMP_TAC[VAL_WORD_EQ; BIGDIGIT_BOUND; DIMINDEX_64] THEN
      REWRITE_TAC[MOD_64_CLAUSES; LOWDIGITS_CLAUSES] THEN
      REWRITE_TAC[EXP_ADD; ARITH_RULE `64 * (j + 1) = 64 * j + 64`] THEN
      FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP (NUM_RING
       `ee * b + m:num = c * l
        ==> e * d + y = c * z + b
            ==> (ee * e) * d + m + ee * y = c * (ee * z + l)`)) THEN
      REWRITE_TAC[ADD_ASSOC; EQ_ADD_RCANCEL] THEN
      REWRITE_TAC[ARITH_RULE `64 - (64 - x MOD 64) = x MOD 64`] THEN
      SUBGOAL_THEN `2 EXP 64 = 2 EXP (c MOD 64) * 2 EXP (64 - c MOD 64)`
      SUBST1_TAC THENL
       [REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ARITH_TAC;
        REWRITE_TAC[GSYM LEFT_ADD_DISTRIB; GSYM MULT_ASSOC]] THEN
      REWRITE_TAC[DIVISION_SIMP];

      X_GEN_TAC `j:num` THEN STRIP_TAC THEN VAL_INT64_TAC `j:num` THEN
      X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--2);

      GHOST_INTRO_TAC `b:int64` `read RAX` THEN
      X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--5) THEN

      ASM_SIMP_TAC[VAL_WORD_SUBWORD_JOIN; DIMINDEX_64; LE_REFL;
        MOD_64_CLAUSES; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES;
        MESON[VAL_BOUND_64; DIV_LE; LET_TRANS; MOD_LT]
          `(val(b:int64) DIV n) MOD 2 EXP 64 = val b DIV n`] THEN
      ASM_SIMP_TAC[LOWDIGITS_SELF]];

    ALL_TAC] THEN

  ASM_CASES_TAC `p:num = n` THENL
   [UNDISCH_THEN `p:num = n` (SUBST_ALL_TAC o SYM) THEN
    X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--2);
    ALL_TAC] THEN

  ASM_CASES_TAC `p = n + 1` THENL
   [UNDISCH_THEN `p = n + 1` SUBST_ALL_TAC THEN
    GHOST_INTRO_TAC `b:int64` `read RAX` THEN VAL_INT64_TAC `n + 1` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    MP_TAC(ARITH_RULE `~(n + 1 <= n)`) THEN DISCH_TAC THEN
    X86_STEPS_TAC BIGNUM_SHL_SMALL_EXEC (1--7) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD; LE_REFL] THEN
    REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN

  ENSURES_WHILE_AUP_TAC `n + 1` `p:num` `pc + 0x50` `pc + 0x57`
   `\j s. read RDI s = word p /\
          read RSI s = z /\
          read R11 s = word j /\
          read RAX s = word 0 /\
          bignum_from_memory (z,j) s = 2 EXP (c MOD 64) * a` THEN
  REPEAT CONJ_TAC THENL
   [SIMPLE_ARITH_TAC;

    GHOST_INTRO_TAC `b:int64` `read RAX` THEN VAL_INT64_TAC `n + 1` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    MP_TAC(ARITH_RULE `n:num <= p ==> (p <= n <=> p = n)`) THEN
    ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
    X86_STEPS_TAC BIGNUM_SHL_SMALL_EXEC (1--7) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD] THEN
    ASM_REWRITE_TAC[ARITH_RULE `p <= n + 1 <=> p <= n \/ p = n + 1`] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];

    X_GEN_TAC `j:num` THEN STRIP_TAC THEN VAL_INT64_TAC `j:num` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--2) THEN
    REWRITE_TAC[GSYM WORD_ADD; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES];

    X_GEN_TAC `j:num` THEN STRIP_TAC THEN VAL_INT64_TAC `j:num` THEN
    X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--2);

    X86_SIM_TAC BIGNUM_SHL_SMALL_EXEC (1--2) THEN
    REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES]]) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_SHL_SMALL_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
