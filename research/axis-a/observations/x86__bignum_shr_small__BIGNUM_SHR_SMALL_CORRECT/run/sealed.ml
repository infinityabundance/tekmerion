open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_shr_small_mc = define_from_elf "bignum_shr_small_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_shr_small.o";;
let bignum_shr_small_tmc = define_trimmed "bignum_shr_small_tmc" bignum_shr_small_mc;;
let BIGNUM_SHR_SMALL_EXEC = X86_MK_CORE_EXEC_RULE bignum_shr_small_tmc;;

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
        nonoverlapping (word pc,0x4e) (z,8 * val p) /\
        (x = z \/ nonoverlapping(x,8 * val n) (z,8 * val p))
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_shr_small_tmc) /\
                  read RIP s = word pc /\
                  C_ARGUMENTS [p;z;n;x;c] s /\
                  bignum_from_memory (x,val n) s = a)
             (\s. read RIP s = word(pc + 0x4d) /\
                  bignum_from_memory (z,val p) s =
                  lowdigits (a DIV 2 EXP (val c MOD 64)) (val p) /\
                  C_RETURN s = word(a MOD 2 EXP (val c MOD 64)))
             (MAYCHANGE [RIP; RDI; RAX; RCX; R8; R9; R10] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
              MAYCHANGE [memory :> bignum(z,val p)])`;;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
(fun g ->
  try
    (let HIGHDIGITS_STEP =
  prove(`!n i. highdigits n i = 2 EXP 64 * highdigits n (i + 1) + bigdigit n i`,
        REWRITE_TAC[highdigits; bigdigit; LEFT_ADD_DISTRIB; MULT_CLAUSES] THEN
        REWRITE_TAC[EXP_ADD; GSYM DIV_DIV] THEN ARITH_TAC) in
W64_GEN_TAC `p:num` THEN X_GEN_TAC `z:int64` THEN
  W64_GEN_TAC `n:num` THEN X_GEN_TAC `x:int64` THEN
  X_GEN_TAC `a:num` THEN W64_GEN_TAC `c:num` THEN X_GEN_TAC `pc:num` THEN
  REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  BIGNUM_TERMRANGE_TAC `n:num` `a:num` THEN

  FIRST_ASSUM(MP_TAC o MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ]
    NONOVERLAPPING_IMP_SMALL_RIGHT_ALT)) THEN
  ANTS_TAC THENL [CONV_TAC NUM_REDUCE_CONV; DISCH_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x1a`
   `\s. read RSI s = z /\
        read R9 s = x /\
        read RCX s = word c /\
        bignum_from_memory (x,n) s = a /\
        read RDI s = word(MIN n p) /\
        read RAX s = word 0 /\
        bignum_from_memory(word_add z (word(8 * n)),p - n) s = 0 /\
        (read ZF s <=> n <= p)` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `p:num <= n` THENL
     [X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--5) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; VAL_EQ_0] THEN
      ASM_SIMP_TAC[WORD_SUB_EQ_0; ARITH_RULE `p <= n ==> p - n = 0`] THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; GSYM VAL_EQ] THEN
      UNDISCH_TAC `p:num <= n` THEN
      ASM_SIMP_TAC[ARITH_RULE `p <= n ==> MIN n p = p`] THEN ARITH_TAC;
      RULE_ASSUM_TAC(REWRITE_RULE[NOT_LE])] THEN

    ENSURES_WHILE_ADOWN_TAC `p:num` `n:num` `pc + 0xe` `pc + 0x15`
     `\i s. read RSI s = z /\
            read RDX s = word n /\
            read R9 s = x /\
            read RCX s = word c /\
            bignum_from_memory (x,n) s = a /\
            read RAX s = word 0 /\
            read RDI s = word i /\
            bignum_from_memory(word_add z (word(8 * i)),p - i) s = 0` THEN
    ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
     [X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--5) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL];

      X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
      ASSUME_TAC(WORD_RULE
       `word_sub (word(i + 1)) (word 1):int64 = word i`) THEN
      X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--2) THEN
      ONCE_REWRITE_TAC[REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]
       BIGNUM_FROM_MEMORY_EXPAND] THEN
      ASM_REWRITE_TAC[ARITH_RULE `p - i = 0 <=> ~(i < p)`] THEN
      REWRITE_TAC[WORD_RULE
       `word_add (word_add z (word (8 * i))) (word 8) =
        word_add z (word(8 * (i + 1)))`] THEN
      ASM_REWRITE_TAC[ARITH_RULE `p - i - 1 = p - (i + 1)`] THEN
      REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES];

      X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
      X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--2);

      X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--2) THEN
      ASM_SIMP_TAC[ARITH_RULE `n < p ==> MIN n p = n`] THEN
      ASM_REWRITE_TAC[WORD_SUB_REFL; VAL_WORD_0; LE_LT]];

    ALL_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x20`
   `\s. read RSI s = z /\
        read RDI s = word(MIN n p) /\
        read R9 s = x /\
        read RCX s = word c /\
        read RAX s = word(bigdigit a (MIN n p)) /\
        bignum_from_memory (x,MIN n p) s = lowdigits a (MIN n p) /\
        bignum_from_memory(word_add z (word(8 * MIN n p)),
                           p - MIN n p) s = 0` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `n:num <= p` THENL
     [ASM_SIMP_TAC[ARITH_RULE `n <= p ==> MIN n p = n`] THEN
      X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC [1] THEN
      ASM_SIMP_TAC[LOWDIGITS_SELF] THEN
      AP_TERM_TAC THEN CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[BIGDIGIT_ZERO];
      ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[NOT_LE]) THEN
      ASM_SIMP_TAC[ARITH_RULE `p < n ==> MIN n p = p`] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
      MP_TAC(ISPECL [`n:num`; `x:int64`; `s0:x86state`; `p:num`]
        BIGDIGIT_BIGNUM_FROM_MEMORY) THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
      GEN_REWRITE_TAC LAND_CONV [EQ_SYM_EQ] THEN
      REWRITE_TAC[VAL_WORD_GALOIS; DIMINDEX_64] THEN STRIP_TAC THEN
      X86_STEPS_TAC BIGNUM_SHR_SMALL_EXEC (1--2) THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
      EXPAND_TAC "a" THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL] THEN
      REWRITE_TAC[LOWDIGITS_BIGNUM_FROM_MEMORY] THEN
      ASM_SIMP_TAC[ARITH_RULE `p < n ==> MIN n p = p`]];
    ALL_TAC] THEN

  MP_TAC(ARITH_RULE `MIN n p <= n /\ MIN n p <= p`) THEN
  ABBREV_TAC `q = MIN n p` THEN STRIP_TAC THEN

  ENSURES_SEQUENCE_TAC `pc + 0x3e`
   `\s. bignum_from_memory (z,p) s =
          lowdigits (a DIV 2 EXP (c MOD 64)) p /\
        read RCX s = word c /\
        read RAX s = word(bigdigit a 0)` THEN
  CONJ_TAC THENL
   [ALL_TAC;
    X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--4) THEN
    REWRITE_TAC[word_shl; VAL_WORD_1; MULT_CLAUSES] THEN
    REWRITE_TAC[VAL_WORD; ARITH_RULE `64 = 2 EXP 6 /\ 256 = 2 EXP 8`] THEN
    REWRITE_TAC[DIMINDEX_8; MOD_MOD_EXP_MIN] THEN
    CONV_TAC(DEPTH_CONV NUM_MIN_CONV) THEN
    REWRITE_TAC[MASK_WORD_SUB; WORD_AND_MASK_WORD; VAL_WORD] THEN
    REWRITE_TAC[GSYM LOWDIGITS_1; lowdigits; DIMINDEX_64; MOD_MOD_EXP_MIN] THEN
    CONV_TAC NUM_REDUCE_CONV THEN
    REWRITE_TAC[ARITH_RULE `MIN 64 (c MOD 64) = c MOD 64`]] THEN

  ASM_CASES_TAC `q = 0` THENL
   [ASM_REWRITE_TAC[SUB_0; MULT_CLAUSES; WORD_ADD_0] THEN
    X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--2) THEN
    UNDISCH_TAC `MIN n p = q` THEN
    ASM_REWRITE_TAC[ARITH_RULE `MIN n p = 0 <=> n = 0 \/ p = 0`] THEN
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    REWRITE_TAC[lowdigits; MULT_CLAUSES; MOD_1; EXP] THEN
    FIRST_X_ASSUM(SUBST1_TAC o MATCH_MP (ARITH_RULE
     `a < 2 EXP (64 * 0) ==> a = 0`)) THEN
    REWRITE_TAC[DIV_0; MOD_0];
    ALL_TAC] THEN

  VAL_INT64_TAC `q:num` THEN

  ENSURES_WHILE_PDOWN_TAC `q:num` `pc + 0x25` `pc + 0x3c`
   `\i s. (read RSI s = z /\
           read RDI s = word i /\
           read R9 s = x /\
           read RCX s = word c /\
           read RAX s = word(bigdigit a i) /\
           bignum_from_memory(x,i) s = lowdigits a i /\
           bignum_from_memory (word_add z (word (8 * i)),p - i) s =
           highdigits (lowdigits (a DIV 2 EXP (c MOD 64)) p) i) /\
          (read ZF s <=> i = 0)` THEN
  ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
   [X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--2) THEN
    CONV_TAC SYM_CONV THEN MATCH_MP_TAC HIGHDIGITS_ZERO THEN
    SUBST1_TAC(SYM(ASSUME `MIN n p = q`)) THEN REWRITE_TAC[MIN] THEN
    COND_CASES_TAC THEN REWRITE_TAC[LOWDIGITS_BOUND] THEN
    W(MP_TAC o PART_MATCH lhand LOWDIGITS_LE o lhand o snd) THEN
    MATCH_MP_TAC(REWRITE_RULE[IMP_CONJ_ALT] LET_TRANS) THEN
    TRANS_TAC LET_TRANS `a:num` THEN ASM_REWRITE_TAC[DIV_LE];
    ALL_TAC; (*** The main loop invariant ***)
    X_GEN_TAC `i:num` THEN STRIP_TAC THEN
    X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC [1];
    REWRITE_TAC[SUB_0; MULT_CLAUSES; WORD_ADD_0] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    X86_STEPS_TAC BIGNUM_SHR_SMALL_EXEC [1] THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[HIGHDIGITS_0]] THEN

  X_GEN_TAC `i:num` THEN STRIP_TAC THEN
  MAP_EVERY VAL_INT64_TAC [`i:num`; `i + 1`] THEN
  SUBGOAL_THEN `i:num < p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(SPEC `i:num` WORD_INDEX_WRAP) THEN DISCH_TAC THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY_EQ_LOWDIGITS] THEN
  X86_SIM_TAC BIGNUM_SHR_SMALL_EXEC (1--6) THEN
  REWRITE_TAC[VAL_WORD_1; EQ_ADD_RCANCEL_0] THEN
  ASM_REWRITE_TAC[WORD_RULE `word_sub (word (i + 1)) (word 1):int64 = word i`] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  ONCE_REWRITE_TAC[BIGNUM_FROM_MEMORY_EXPAND] THEN
  ASM_REWRITE_TAC[ARITH_RULE `p - i = 0 <=> ~(i < p)`] THEN
  ASM_REWRITE_TAC[ARITH_RULE `p - i - 1 = p - (i + 1)`] THEN
  REWRITE_TAC[WORD_RULE
   `word_add (word_add z (word (8 * i))) (word 8) =
    word_add z (word (8 * (i + 1)))`] THEN
  ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; DIMINDEX_64] THEN
  REWRITE_TAC[VAL_WORD; ARITH_RULE `64 = 2 EXP 6 /\ 256 = 2 EXP 8`] THEN
  REWRITE_TAC[DIMINDEX_8; MOD_MOD_EXP_MIN] THEN
  CONV_TAC(DEPTH_CONV NUM_MIN_CONV) THEN
  REWRITE_TAC[ARITH_RULE `2 EXP 6 = 64`] THEN
  SIMP_TAC[VAL_WORD_SUBWORD_JOIN; DIMINDEX_64; LE_REFL] THEN
  SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN
  GEN_REWRITE_TAC RAND_CONV [HIGHDIGITS_STEP] THEN
  REWRITE_TAC[ARITH_RULE `a + n:num = n + b <=> a = b`] THEN
  ASM_REWRITE_TAC[BIGDIGIT_LOWDIGITS] THEN
  GEN_REWRITE_TAC RAND_CONV [bigdigit] THEN
  REWRITE_TAC[ONCE_REWRITE_RULE[MULT_SYM] DIV_DIV] THEN
  REWRITE_TAC[GSYM DIV_DIV] THEN
  ONCE_REWRITE_TAC[DIV_MOD] THEN AP_THM_TAC THEN AP_TERM_TAC THEN
  REWRITE_TAC[GSYM highdigits] THEN
  REPLICATE_TAC 2
   (GEN_REWRITE_TAC (RAND_CONV o ONCE_DEPTH_CONV) [HIGHDIGITS_STEP]) THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; GSYM ADD_ASSOC; GSYM CONG] THEN
  MATCH_MP_TAC(NUMBER_RULE
   `n divides a * b ==> (y + z:num == a * b * x + y + z) (mod n)`) THEN
  REWRITE_TAC[GSYM EXP_ADD] THEN MATCH_MP_TAC DIVIDES_EXP_LE_IMP THEN
  ARITH_TAC) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_SHR_SMALL_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
