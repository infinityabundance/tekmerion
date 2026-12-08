open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_sub_p25519_mc = define_from_elf "bignum_sub_p25519_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/curve25519/bignum_sub_p25519.o";;
let BIGNUM_SUB_P25519_EXEC = ARM_MK_EXEC_RULE bignum_sub_p25519_mc;;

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
`!z x y m n pc.
        nonoverlapping (word pc,0x48) (z,8 * 4)
        ==> ensures arm
             (\s. aligned_bytes_loaded s (word pc) bignum_sub_p25519_mc /\
                  read PC s = word pc /\
                  C_ARGUMENTS [z; x; y] s /\
                  bignum_from_memory (x,4) s = m /\
                  bignum_from_memory (y,4) s = n)
             (\s. read PC s = word (pc + 0x44) /\
                  (m < p_25519 /\ n < p_25519
                   ==> &(bignum_from_memory (z,4) s) = (&m - &n) rem &p_25519))
          (MAYCHANGE [PC; X3; X4; X5; X6; X7; X8] ,,
           MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum(z,4)])`;;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
let SUB_REM_LT = prove
 (`!p m n. 0 < p /\ m < p /\ n < p /\ m < n
           ==> ((&m:int) - &n) rem (&p) = &((m + p) - n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= m + p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&((m + p) - n):int = (&m + &p) - &n` ASSUME_TAC THENL
   [ASM_SIMP_TAC[INT_OF_NUM_SUB; INT_OF_NUM_ADD]; ALL_TAC] THEN
  MATCH_MP_TAC INT_REM_UNIQ THEN EXISTS_TAC `--(&1):int` THEN
  REWRITE_TAC[INT_ABS_NUM] THEN REPEAT CONJ_TAC THENL
   [UNDISCH_TAC `&((m + p) - n):int = (&m + &p) - &n` THEN CONV_TAC INT_ARITH;
    REWRITE_TAC[INT_OF_NUM_LE] THEN ARITH_TAC;
    REWRITE_TAC[INT_OF_NUM_LT] THEN ASM_ARITH_TAC])
in
let SUB_REM_GE = prove
 (`!p m n. 0 < p /\ m < p /\ n < p /\ ~(m < n)
           ==> ((&m:int) - &n) rem (&p) = &(m - n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= m` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&(m - n):int = &m - &n` ASSUME_TAC THENL
   [ASM_SIMP_TAC[INT_OF_NUM_SUB]; ALL_TAC] THEN
  MATCH_MP_TAC INT_REM_UNIQ THEN EXISTS_TAC `(&0):int` THEN
  REWRITE_TAC[INT_ABS_NUM] THEN REPEAT CONJ_TAC THENL
   [UNDISCH_TAC `&(m - n):int = &m - &n` THEN CONV_TAC INT_ARITH;
    REWRITE_TAC[INT_OF_NUM_LE] THEN ARITH_TAC;
    REWRITE_TAC[INT_OF_NUM_LT] THEN ASM_ARITH_TAC])
in
let VAL_JOIN_ZERO = prove
 (`!x:M word. dimindex(:M) + dimindex(:N) = dimindex(:P)
              ==> val((word_join:M word->N word->P word) x (word 0)) =
                  2 EXP dimindex(:N) * val x`,
  REPEAT STRIP_TAC THEN
  ASM_SIMP_TAC[VAL_WORD_JOIN_SIMPLE; VAL_WORD_0; ADD_0])
in
let INT_JOIN_ZERO = prove
 (`!x:M word. dimindex(:M) + dimindex(:N) = dimindex(:P)
              ==> (&2:int) pow dimindex(:N) * &(val x) =
                  &(val((word_join:M word->N word->P word) x (word 0)))`,
  REPEAT STRIP_TAC THEN
  ASM_SIMP_TAC[VAL_JOIN_ZERO; GSYM INT_OF_NUM_MUL; INT_OF_NUM_POW])
in
let BITVAL_AS_VAL = prove
 (`!b. bitval b = val(word(bitval b):1 word)`,
  GEN_TAC THEN CONV_TAC SYM_CONV THEN
  MATCH_ACCEPT_TAC (INST_TYPE [`:1`, `:N`] VAL_WORD_BITVAL))
in
let REAL_TO_INT_CONV =
  GEN_REWRITE_CONV DEPTH_CONV
   [GSYM int_of_num_th; GSYM int_neg_th; GSYM int_add_th; GSYM int_sub_th;
    GSYM int_mul_th; GSYM int_pow_th; GSYM int_eq]
in
let NUM_TO_INT_CONV =
  GEN_REWRITE_CONV TOP_DEPTH_CONV
   [GSYM INT_OF_NUM_EQ; GSYM INT_OF_NUM_LT; GSYM INT_OF_NUM_LE;
    GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL; GSYM INT_OF_NUM_POW]
in
let INT_DISTRIB_CONV =
  GEN_REWRITE_CONV TOP_DEPTH_CONV [INT_ADD_LDISTRIB; INT_ADD_RDISTRIB]
in
let INT_JOIN_ZERO_TH x k =
  

  let m = Num.int_of_num
    (dest_finty(match type_of x with
                | Tyapp("word",[n]) -> n
                | _ -> failwith "INT_JOIN_ZERO_TH: not a word")) in
  let inst = INST_TYPE
    [mk_finty(Num.num_of_int m), `:M`;
     mk_finty(Num.num_of_int k), `:N`;
     mk_finty(Num.num_of_int(m + k)), `:P`] INT_JOIN_ZERO in
  let th1 = SPEC x inst in
  let cond = lhand(concl th1) in
  let side =
    prove(cond,
      CONV_TAC(LAND_CONV(BINOP_CONV DIMINDEX_CONV THENC NUM_ADD_CONV) THENC
               RAND_CONV DIMINDEX_CONV THENC NUM_EQ_CONV)) in
  
  
  
  
  
  
  CONV_RULE (LAND_CONV(LAND_CONV(RAND_CONV DIMINDEX_CONV))) (MP th1 side)
in
let bits_of_num n =
  let two = Num.num_of_int 2 and one = Num.num_of_int 1 in
  let rec go b m = if Num.le_num m n then go (b + 1) (Num.mult_num two m) else b in
  let b = go 0 one in
  Num.num_of_int (if b < 1 then 1 else b)
in
let INT_SHIFT_TO_JOIN_CONV : conv =
  




  let operand q =
    match q with
      Comb(Const("int_of_num",_),Comb(Const("val",_),x)) -> (x, REFL q)
    | Comb(Const("int_of_num",_),Comb(Const("bitval",_),_)) ->
        let bth = RAND_CONV (GEN_REWRITE_CONV I [BITVAL_AS_VAL]) q in
        (rand(rand(rand(concl bth))), bth)
    | Comb(Const("int_of_num",_),n) when is_numeral n ->
        let bits = bits_of_num (dest_numeral n) in
        let w = mk_comb(mk_const("word",[mk_finty bits, `:N`]), n)
        and v = mk_comb(mk_const("val",[mk_finty bits, `:N`]),
                        mk_comb(mk_const("word",[mk_finty bits, `:N`]), n)) in
        let val_th = prove(mk_eq(v,n),
          REWRITE_TAC[VAL_WORD] THEN
          CONV_TAC(LAND_CONV(RAND_CONV(RAND_CONV DIMINDEX_CONV))) THEN
          MATCH_MP_TAC MOD_LT THEN
          CONV_TAC(RAND_CONV NUM_EXP_CONV THENC NUM_LT_CONV)) in
        (w, AP_TERM `int_of_num:num->int` (SYM val_th))
    | _ -> failwith "INT_SHIFT_TO_JOIN_CONV: operand" in
  let pow2 tm =
    match tm with
      Comb(Comb(Const("int_pow",_),two),n)
        when aconv two `(&2):int` && is_numeral n -> dest_small_numeral n
    | _ -> failwith "INT_SHIFT_TO_JOIN_CONV: multiplier" in
  let mul_left p th =
    AP_TERM (mk_comb(`int_mul:int->int->int`, p)) th in
  let conv tm =
    match tm with
      Comb(Comb(Const("int_mul",_),p),q) when type_of tm = `:int` ->
        (match p with
           Comb(Comb(Const("int_pow",_),_),_) ->
             let k = pow2 p in
             let (x,bth) = operand q in
             TRANS (mul_left p bth) (INT_JOIN_ZERO_TH x k)
         | Comb(Const("int_neg",_),pt) ->
             
             let k = pow2 pt in
             let (x,bth) = operand q in
             let q' = rand(concl bth) in
             let bth2 = mul_left p bth in
             let negth = AP_TERM `(int_neg):int->int` (INT_JOIN_ZERO_TH x k) in
             TRANS bth2 (TRANS (SPECL [pt; q'] INT_MUL_LNEG) negth)
         | _ -> failwith "INT_SHIFT_TO_JOIN_CONV: multiplier") 
    | _ -> failwith "INT_SHIFT_TO_JOIN_CONV" in
  conv
in
let BRIDGE_SHIFTS_TO_JOINS_CONV = DEPTH_CONV INT_SHIFT_TO_JOIN_CONV
in
let bridge_word_width ty =
  match ty with
  | Tyapp("word",[n]) -> Num.int_of_num (dest_finty n)
  | _ -> failwith "bridge_word_width: not a word type"
in
let bridge_finty k = mk_finty (Num.num_of_int k)
in
let BRIDGE_WJOIN (x:term) (y:term) =
  let mx = bridge_word_width (type_of x)
  and my = bridge_word_width (type_of y) in
  mk_comb(mk_comb(mk_const("word_join",
      [bridge_finty mx, `:M`; bridge_finty my, `:N`;
       bridge_finty (mx + my), `:P`]), x), y)
in
let BRIDGE_VAL_JOIN_STEP (x:term) (y:term) =
  let mx = bridge_word_width (type_of x)
  and my = bridge_word_width (type_of y) in
  let inst = INST_TYPE [bridge_finty mx, `:M`; bridge_finty my, `:N`;
                        bridge_finty (mx + my), `:P`] VAL_WORD_JOIN_SIMPLE in
  let th = SPECL [x; y] inst in
  let side = prove(lhand (concl th),
      CONV_TAC(LAND_CONV(BINOP_CONV DIMINDEX_CONV THENC NUM_ADD_CONV) THENC
               RAND_CONV DIMINDEX_CONV THENC NUM_EQ_CONV)) in
  CONV_RULE (RAND_CONV(LAND_CONV(LAND_CONV(RAND_CONV DIMINDEX_CONV))))
            (MP th side)
in
let BRIDGE_DIGIT_TERMS tm =
  let rec addends t =
    match t with
    | Comb(Comb(Const("+",_),_),_) -> addends (lhand t) @ addends (rand t)
    | _ -> [t] in
  let dest_val t =
    match t with
    | Comb(Const("val",_),w) -> w
    | _ -> failwith "BRIDGE_DIGIT_TERMS: not `val w'" in
  let dest_pow t =
    match t with
    | Comb(Comb(Const("EXP",_),two),n) when aconv two `2` ->
        (ignore (dest_small_numeral n); ())
    | _ -> failwith "BRIDGE_DIGIT_TERMS: not `2 EXP k'" in
  match addends tm with
  | [] -> failwith "BRIDGE_DIGIT_TERMS: empty"
  | first :: rest ->
      let w0 = dest_val first in
      let ws = map (fun t ->
          match t with
          | Comb(Comb(Const("*",_),p),v) -> (dest_pow p; dest_val v)
          | _ -> failwith "BRIDGE_DIGIT_TERMS: not `2^k * val w'") rest in
      w0 :: ws
in
let bridge_join_of_words ws =
  match List.rev ws with
  | [] -> failwith "bridge_join_of_words: empty"
  | last :: rest ->
      List.fold_left (fun acc w -> BRIDGE_WJOIN acc w) last rest
in
let BRIDGE_VAL_JOIN_FOLD (ws:term list) (flat:term) =
  let j = bridge_join_of_words ws in
  let rec steps = function
    | [] | [_] -> []
    | w :: (_ :: _ as rest) ->
        BRIDGE_VAL_JOIN_STEP (bridge_join_of_words rest) w :: steps rest in
  let sts = steps ws in
  prove(mk_eq(mk_comb(mk_const("val",
      [bridge_finty (bridge_word_width (type_of j)), `:N`]), j), flat),
    REWRITE_TAC sts THEN CONV_TAC NUM_REDUCE_CONV THEN ARITH_TAC)
in
let BRIDGE_WORD_OF_DIGITS tm =
  let ws = BRIDGE_DIGIT_TERMS tm in
  (bridge_join_of_words ws, BRIDGE_VAL_JOIN_FOLD ws tm)
in
let BRIDGE_TO_WORD_CONV =
  REAL_TO_INT_CONV THENC NUM_TO_INT_CONV THENC INT_DISTRIB_CONV THENC
  BRIDGE_SHIFTS_TO_JOINS_CONV
in
let bridge_conditions tm =
  map (fun t -> rand(rator(rator t))) (find_terms is_cond tm)
in
let rec BRIDGE_SPLIT_CONDITIONS_KEEP_TAC (asl,w) =
  let conds = bridge_conditions w @
              List.concat (map (fun (_,th) -> bridge_conditions(concl th)) asl) in
  match conds with
  | [] -> ALL_TAC (asl,w)
  | c::_ ->
      let close rule fact =
        RULE_ASSUM_TAC(REWRITE_RULE[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        CONV_TAC(REWRITE_CONV[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        ASSUME_TAC fact THEN
        BRIDGE_SPLIT_CONDITIONS_KEEP_TAC in
      (ASM_CASES_TAC c THENL
        [close (ASSUME c) (ASSUME c);
         close (EQF_INTRO (ASSUME (mk_neg c))) (ASSUME (mk_neg c))])
      (asl,w)
in
let rec ELIM_DIGIT_EQS_TAC (asl,w) =
  let pick = ref None in
  do_list (fun (_,th) ->
    let tm = concl th in
    if is_eq tm && type_of (lhand tm) = `:num` && not (is_var tm) then
      let (l,r) = dest_eq tm in
      if is_var l && free_in l w && not (free_in l r) then pick := Some th
      else if is_var r && free_in r w && not (free_in r l) then
        pick := Some (SYM th)) asl;
  match !pick with
  | None -> ALL_TAC (asl,w)
  | Some th -> (SUBST_ALL_TAC th THEN ELIM_DIGIT_EQS_TAC) (asl,w)
in
let rec bridge_term_size tm =
  (match tm with
   | Comb(s,t) -> 1 + bridge_term_size s + bridge_term_size t
   | Abs(_,b) -> 1 + bridge_term_size b
   | _ -> 1)
in
let bridge_slice_note fmt =
  Printf.ksprintf
    (fun s ->
       if !bridge_notes_enabled then (print_string s; print_newline (); flush stdout))
    fmt
in
let rec BRIDGE_VAL_JOIN_CONV (tm:term) : thm =
  match tm with
  | Comb(Const("val",_), Comb(Comb(Const("word_join",_),a),b)) ->
      CONV_RULE (RAND_CONV (TRY_CONV BRIDGE_VAL_JOIN_CONV) THENC
                 LAND_CONV (RAND_CONV (TRY_CONV BRIDGE_VAL_JOIN_CONV)))
                (BRIDGE_VAL_JOIN_STEP a b)
  | _ -> failwith "BRIDGE_VAL_JOIN_CONV"
in
let BRIDGE_VAL_JOIN_DEPTH_CONV : conv = DEPTH_CONV BRIDGE_VAL_JOIN_CONV
in
let BRIDGE_VAL_WORD_CONV : conv =
  let one tm =
    match tm with
    | Comb(Const("val",_), (Comb(Const("word",_), n) as w)) when is_numeral n ->
        let bits = bridge_word_width (type_of w) in
        let th0 = ISPEC n (INST_TYPE [bridge_finty bits, `:N`] VAL_WORD_EQ) in
        let side = prove(lhand (concl th0),
          CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC NUM_REDUCE_CONV)) in
        MP th0 side
    | _ -> failwith "BRIDGE_VAL_WORD_CONV" in
  DEPTH_CONV one
in
let BRIDGE_BIT_MSB_CONV : conv =
  let one tm =
    match tm with
    | Comb(Comb(Const("bit",_), k), w) when is_numeral k ->
        let bits = bridge_word_width (type_of w) in
        if not (bits >= 1 && Num.eq_num (dest_numeral k) (Num.num_of_int (bits - 1)))
        then failwith "BRIDGE_BIT_MSB_CONV: not the top bit" else
        let th = CONV_RULE (DEPTH_CONV DIMINDEX_CONV)
                   (SPEC w (INST_TYPE [bridge_finty bits, `:N`] MSB_VAL)) in
        let e1 = NUM_REDUCE_CONV
                   (mk_binop `(-):num->num->num`
                      (mk_numeral (Num.num_of_int bits))
                      (mk_numeral (Num.num_of_int 1))) in
        let th = REWRITE_RULE[e1] th in
        let e2 = NUM_REDUCE_CONV
                   (mk_binop `(EXP):num->num->num` `2`
                      (mk_numeral (Num.num_of_int (bits - 1)))) in
        REWRITE_RULE[e2] th
    | _ -> failwith "BRIDGE_BIT_MSB_CONV" in
  DEPTH_CONV one
in
let BRIDGE_ALG_NORM_ASSUM (th:thm) : thm =
  let th = REWRITE_RULE[WORD_ULT; WORD_ULE; VAL_WORD_0; VAL_WORD_BITVAL;
                        GSYM VAL_EQ_0] th in
  let th = CONV_RULE BRIDGE_BIT_MSB_CONV th in
  let th = CONV_RULE NUM_TO_INT_CONV th in
  let th = CONV_RULE BRIDGE_VAL_JOIN_DEPTH_CONV th in
  let th = CONV_RULE BRIDGE_VAL_WORD_CONV th in
  let th = REWRITE_RULE[INT_VAL_WORD_ADD_CASES; INT_VAL_WORD_SUB_CASES] th in
  let th = CONV_RULE BRIDGE_VAL_JOIN_DEPTH_CONV th in
  let th = REWRITE_RULE[VAL_WORD_0; VAL_WORD_BITVAL] th in
  let th = CONV_RULE BRIDGE_VAL_WORD_CONV th in
  let th = CONV_RULE (DEPTH_CONV DIMINDEX_CONV) th in
  let th = CONV_RULE NUM_TO_INT_CONV th in
  CONV_RULE INT_REDUCE_CONV th
in
let BRIDGE_ALG_NORM_TAC : tactic =
  fun g ->
    (RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
     REWRITE_TAC[WORD_ULT; WORD_ULE; VAL_WORD_0; VAL_WORD_BITVAL;
                 GSYM VAL_EQ_0] THEN
     CONV_TAC NUM_TO_INT_CONV THEN
     CONV_TAC BRIDGE_VAL_JOIN_DEPTH_CONV THEN
     CONV_TAC BRIDGE_VAL_WORD_CONV THEN
     REWRITE_TAC[INT_VAL_WORD_ADD_CASES; INT_VAL_WORD_SUB_CASES] THEN
     CONV_TAC BRIDGE_VAL_JOIN_DEPTH_CONV THEN
     REWRITE_TAC[VAL_WORD_0; VAL_WORD_BITVAL] THEN
     CONV_TAC BRIDGE_VAL_WORD_CONV THEN
     CONV_TAC (DEPTH_CONV DIMINDEX_CONV) THEN
     CONV_TAC NUM_TO_INT_CONV THEN
     CONV_TAC INT_REDUCE_CONV) g
in
let BRIDGE_BITVAL_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("bitval",_),_) -> true
    | _ -> false) tm
in
let BRIDGE_DECIDE_BITVALS_TAC : tactic =
  fun (asl,w) ->
    let atoms = setify
      (BRIDGE_BITVAL_ATOMS w @
       List.concat (map (fun (_,th) -> BRIDGE_BITVAL_ATOMS (concl th)) asl)) in
    let rules = List.fold_right (fun t acc ->
      match t with
      | Comb(_,b) ->
          (match List.find_opt (fun (_,th) -> concl th = b) asl with
           | Some(_,th) -> th :: acc
           | None ->
               (match List.find_opt (fun (_,th) -> concl th = mk_neg b) asl with
                | Some(_,th) -> EQF_INTRO th :: acc
                | None -> acc))
      | _ -> acc) atoms [] in
    if rules = [] then ALL_TAC (asl,w)
    else
      let rs = rules @ [BITVAL_CLAUSES] in
      (RULE_ASSUM_TAC (REWRITE_RULE rs) THEN REWRITE_TAC rs) (asl,w)
in
let BRIDGE_INT_REDUCE_TAC : tactic =
  fun g ->
    (RULE_ASSUM_TAC (CONV_RULE INT_REDUCE_CONV) THEN
     CONV_TAC INT_REDUCE_CONV) g
in
let BRIDGE_INT_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> true
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
    | _ -> false) tm
in
let BRIDGE_INT_LE a b = mk_comb(mk_comb(`(<=):int->int->bool`, a), b)
in
let BRIDGE_BOUND_NONNEG t =
  prove(BRIDGE_INT_LE `(&0):int` t,
        REWRITE_TAC[INT_OF_NUM_LE] THEN ARITH_TAC)
in
let BRIDGE_BOUND_BITVAL_HI t =
  prove(BRIDGE_INT_LE t `(&1):int`,
        REWRITE_TAC[INT_OF_NUM_LE] THEN REWRITE_TAC[bitval] THEN
        TRY COND_CASES_TAC THEN ARITH_TAC)
in
let BRIDGE_BOUND_VAL_HI w =
  let bits = bridge_word_width (type_of w) in
  CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC INT_REDUCE_CONV)
    (ISPEC w (INST_TYPE [bridge_finty bits, `:N`] INT_VAL_BOUND))
in
let BRIDGE_ATOM_BOUNDS_TAC : tactic =
  fun (asl,w) ->
    let atoms = setify
      (BRIDGE_INT_ATOMS w @
       List.concat (map (fun (_,th) -> BRIDGE_INT_ATOMS (concl th)) asl)) in
    let facts = List.fold_right (fun t acc ->
      match t with
      | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
          BRIDGE_BOUND_BITVAL_HI t :: BRIDGE_BOUND_NONNEG t :: acc
      | Comb(Const("int_of_num",_), Comb(Const("val",_),w0)) ->
          BRIDGE_BOUND_VAL_HI w0 :: BRIDGE_BOUND_NONNEG t :: acc
      | _ -> acc) atoms [] in
    if facts = [] then ALL_TAC (asl,w)
    else (MP_TAC (end_itlist CONJ facts) THEN STRIP_TAC) (asl,w)
in
let BRIDGE_EXP_STEP = prove
 (`!k:num. 2 EXP (k + 1) = 2 * 2 EXP k`,
  GEN_TAC THEN REWRITE_TAC[EXP_ADD; EXP_1; MULT_AC])
in
let BRIDGE_VAL_TOP_MASK_BOUND = prove
 (`!(x:N word). val x < 2 * 2 EXP (dimindex(:N) - 1)`,
  GEN_TAC THEN REWRITE_TAC[GSYM BRIDGE_EXP_STEP] THEN
  SUBGOAL_THEN `1 <= dimindex(:N)` ASSUME_TAC THENL
   [REWRITE_TAC[DIMINDEX_GE_1]; ALL_TAC] THEN
  SUBGOAL_THEN `dimindex(:N) - 1 + 1 = dimindex(:N)` SUBST1_TAC THENL
   [ASM_ARITH_TAC; REWRITE_TAC[VAL_BOUND]])
in
let BRIDGE_AND_TOP_MASK_LOW = prove
 (`!(x:N word).
     val x < 2 EXP (dimindex(:N) - 1)
     ==> int_of_num(val(word_and x (word(2 EXP (dimindex(:N) - 1) - 1)))) =
         int_of_num(val x)`,
  REPEAT STRIP_TAC THEN
  MP_TAC(ISPECL [`x:N word`; `dimindex(:N) - 1`] VAL_WORD_AND_MASK_WORD) THEN
  DISCH_THEN SUBST1_TAC THEN
  AP_TERM_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[])
in
let BRIDGE_AND_TOP_MASK_HIGH = prove
 (`!(x:N word).
     ~(val x < 2 EXP (dimindex(:N) - 1))
     ==> int_of_num(val(word_and x (word(2 EXP (dimindex(:N) - 1) - 1)))) +
         int_of_num(2 EXP (dimindex(:N) - 1)) = int_of_num(val x)`,
  REPEAT STRIP_TAC THEN
  MP_TAC(ISPECL [`x:N word`; `dimindex(:N) - 1`] VAL_WORD_AND_MASK_WORD) THEN
  DISCH_THEN SUBST1_TAC THEN
  REWRITE_TAC[INT_OF_NUM_ADD] THEN AP_TERM_TAC THEN
  MP_TAC(ISPECL [`val(x:N word)`; `2 EXP (dimindex(:N) - 1)`] MOD_CASES) THEN
  REWRITE_TAC[BRIDGE_VAL_TOP_MASK_BOUND] THEN
  DISCH_THEN SUBST1_TAC THEN
  ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC)
in
let bridge_top_mask_atom t =
  match t with
  | Comb((Const("val",_) as v), Comb(Comb(Const("word_and",_), x),
                                      Comb(Const("word",_), n)))
    when is_numeral n ->
      (try
         let bits = bridge_word_width (type_of x) in
         let rec pow2 k = if k <= 0 then num_1
           else Num.mult_num (Num.num_of_int 2) (pow2 (k - 1)) in
         let mask = Num.sub_num (pow2 (bits - 1)) num_1 in
         if bits >= 1 && Num.eq_num (dest_numeral n) mask
         then Some (t, v, x) else None
       with _ -> None)
  | _ -> None
in
let bridge_mask_atoms tm =
  List.fold_left (fun acc u ->
      match bridge_top_mask_atom u with
      | Some (t,v,x) when not (List.exists (fun (_,_,y) -> aconv x y) acc) ->
          acc @ [(t,v,x)]
      | _ -> acc) [] (find_terms (fun _ -> true) tm)
in
let BRIDGE_AND_MASK_FACTS_TAC : tactic =
  fun (asl,w) ->
    let atoms =
      List.fold_left (fun acc tm ->
          List.fold_left (fun a (t,v,x) ->
              if List.exists (fun (_,_,y) -> aconv x y) a then a
              else a @ [(t,v,x)])
            acc (bridge_mask_atoms tm))
        [] (w :: List.map (fun (_,th) -> concl th) asl) in
    bridge_slice_note "MASK atoms=%d [%s]" (List.length atoms)
      (String.concat "," (List.map (fun (_,_,x) -> string_of_term x) atoms));
    let one (mt,v,x) : tactic =
      let bits = bridge_word_width (type_of x) in
      let rec pow2 k = if k <= 0 then num_1
        else Num.mult_num (Num.num_of_int 2) (pow2 (k - 1)) in
      let top = pow2 (bits - 1) in
      let topn = mk_numeral top in
      let y = mk_comb(v, x) in
      let iy = mk_comb(`int_of_num:num->int`, y)
      and im = mk_comb(`int_of_num:num->int`, mt)
      and ie = mk_comb(`int_of_num:num->int`, topn) in
      let cond = mk_comb(mk_comb(`(<):num->num->bool`, y), topn) in
      let cond_int = mk_comb(mk_comb(`(<):int->int->bool`, iy), ie) in
      let cond_int_ge = mk_comb(mk_comb(`(<=):int->int->bool`, ie), iy) in
      let low = CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV)
                  (ISPEC x (INST_TYPE [bridge_finty bits, `:N`] BRIDGE_AND_TOP_MASK_LOW))
      and high = CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV)
                  (ISPEC x (INST_TYPE [bridge_finty bits, `:N`] BRIDGE_AND_TOP_MASK_HIGH)) in
      


      ASM_CASES_TAC cond THENL
       [SUBGOAL_THEN cond_int ASSUME_TAC THENL
         [REWRITE_TAC[INT_OF_NUM_LT] THEN FIRST_ASSUM ACCEPT_TAC; ALL_TAC] THEN
        SUBGOAL_THEN (mk_eq(im, iy)) ASSUME_TAC THENL
         [MATCH_MP_TAC low THEN FIRST_ASSUM ACCEPT_TAC; ALL_TAC];
        SUBGOAL_THEN cond_int_ge ASSUME_TAC THENL
         [REWRITE_TAC[INT_OF_NUM_LE] THEN
          MATCH_MP_TAC(ARITH_RULE `~(a:num < b) ==> b <= a`) THEN
          FIRST_ASSUM ACCEPT_TAC; ALL_TAC] THEN
        SUBGOAL_THEN (mk_eq(mk_binop `(+):int->int->int` im ie, iy)) ASSUME_TAC THENL
         [MATCH_MP_TAC high THEN FIRST_ASSUM ACCEPT_TAC; ALL_TAC]] in
    EVERY (List.map one atoms) (asl,w)
in
let bridge_int_add_tm = `(+):int->int->int`
and bridge_int_mul_tm = `(*):int->int->int`
and bridge_int_neg_tm = `(--):int->int`
and bridge_int_of_num_tm = `int_of_num:num->int`
in
let bridge_int_lit k =
  let m = mk_comb(bridge_int_of_num_tm, mk_numeral (Num.abs_num k)) in
  if Num.lt_num k num_0 then mk_comb(bridge_int_neg_tm, m) else m
in
let bridge_lf_coeff t xs =
  try snd (List.find (fun (u,_) -> aconv u t) xs) with Not_found -> num_0
in
let bridge_lf_coeff_in t (xs,_) = bridge_lf_coeff t xs
in
let rec bridge_lf_addc xs t k =
  match xs with
  | [] -> if Num.eq_num k num_0 then [] else [(t,k)]
  | (u,k0)::rest ->
      if aconv u t then
        (let k' = Num.add_num k0 k in
         if Num.eq_num k' num_0 then rest else (u,k')::rest)
      else (u,k0) :: bridge_lf_addc rest t k
in
let bridge_lf_add (xs,c) (ys,d) =
  let xs' = List.fold_left (fun a (t,k) -> bridge_lf_addc a t k) xs ys in
  (xs', Num.add_num c d)
in
let bridge_lf_scale k (xs,c) =
  if Num.eq_num k num_0 then ([], num_0)
  else (List.map (fun (t,j) -> (t, Num.mult_num k j)) xs, Num.mult_num k c)
in
let bridge_lf_neg f = bridge_lf_scale (Num.minus_num num_1) f
in
let bridge_lf_vars (xs,_) = List.map fst xs
in
let rec bridge_lf_num t =
  match t with
  | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
  | Comb(Const("int_neg",_), u) ->
      (match bridge_lf_num u with
       | Some k -> Some(Num.minus_num k)
       | None -> None)
  | _ -> None
in
let rec bridge_lf_of_term tm =
  match tm with
  | Comb(Comb(Const("int_add",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(bridge_lf_add x y)
       | _ -> None)
  | Comb(Comb(Const("int_sub",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | Comb(Const("int_neg",_),a) ->
      (match bridge_lf_of_term a with Some x -> Some(bridge_lf_neg x) | None -> None)
  | Comb(Comb(Const("int_mul",_),a),b) ->
      (match bridge_lf_num a with
       | Some k -> (match bridge_lf_of_term b with
                    | Some y -> Some(bridge_lf_scale k y) | None -> None)
       | None ->
           (match bridge_lf_num b with
            | Some k -> (match bridge_lf_of_term a with
                         | Some x -> Some(bridge_lf_scale k x) | None -> None)
            | None -> None))
  | Comb(Const("int_of_num",_),n) when is_numeral n -> Some([], dest_numeral n)
  | _ -> Some(([(tm, num_1)], num_0))
in
let bridge_lf_row_of_thm th =
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:int` then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None
in
let bridge_lf_ineqs asl =
  List.filter_map
    (fun (_,th) ->
      let t = concl th in
      if type_of t <> `:bool` then None else
      match t with
      | Comb(Comb(Const("int_le",_),a),b) ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some x, Some y -> Some(th, bridge_lf_add y (bridge_lf_neg x), false)
           | _ -> None)
      | Comb(Comb(Const("int_lt",_),a),b) ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some x, Some y -> Some(th, bridge_lf_add y (bridge_lf_neg x), true)
           | _ -> None)
      | _ -> None)
    asl
in
let bridge_lf_term (xs,c) =
  let prods = List.map (fun (t,k) ->
      if Num.eq_num k num_1 then t
      else mk_binop bridge_int_mul_tm (bridge_int_lit k) t) xs in
  let all = if Num.eq_num c num_0 then prods else prods @ [bridge_int_lit c] in
  match all with
  | [] -> bridge_int_lit num_0
  | t::ts -> List.fold_left (fun a b -> mk_binop bridge_int_add_tm a b) t ts
in
let bridge_lf_eq (xs,c) =
  mk_eq(bridge_lf_term (xs, num_0), bridge_int_lit (Num.minus_num c))
in
let bridge_lf_in_goal keep t = List.exists (aconv t) keep
in
let bridge_is_bitval_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
  | _ -> false
in
let bridge_prioritise_carries vars =
  let carries, others = List.partition bridge_is_bitval_atom vars in
  carries @ others
in
let bridge_internal_vars keep forms =
  let rec go acc = function
    | [] -> List.rev acc
    | (xs,_)::rest ->
        let acc' = List.fold_left (fun a (t,_) ->
            if List.exists (aconv t) a || bridge_lf_in_goal keep t then a
            else if bridge_is_bitval_atom t then a @ [t]
            else a) acc xs in
        go acc' rest in
  go [] forms
in
let rec bridge_eliminate_from v pivot psup rows =
  
  match rows with
  | [] -> []
  | (j,sup,f)::rest ->
      let k = bridge_lf_coeff_in v f in
      let f' = if Num.eq_num k num_0 then f
               else bridge_lf_add (bridge_lf_scale (bridge_lf_coeff_in v pivot) f)
                      (bridge_lf_neg (bridge_lf_scale k pivot)) in
      let sup' = if Num.eq_num k num_0 then sup else sup @ psup in
      (j,sup',f') :: bridge_eliminate_from v pivot psup rest
in
let bridge_gauss_jordan keep rows =
  let vars = bridge_prioritise_carries
               (bridge_internal_vars keep (List.map (fun (_,_,f) -> f) rows)) in
  
  let elim_def v psup pivot (w,dsup,f) =
    let kv = bridge_lf_coeff_in v pivot
    and k = bridge_lf_coeff_in v f in
    if Num.eq_num k num_0 then (w,dsup,f)
    else (w, dsup @ psup,
          bridge_lf_add (bridge_lf_scale kv f)
            (bridge_lf_neg (bridge_lf_scale k pivot))) in
  let rec loop vars rows defs =
    match vars with
    | [] -> (List.rev defs, rows)
    | v::vs ->
        (match List.find_opt
                 (fun (_,_,f) -> not (Num.eq_num (bridge_lf_coeff_in v f) num_0))
                 rows with
         | None -> loop vs rows defs
         | Some (i,sup,f) ->
             let others = List.filter (fun (j,_,_) -> j <> i) rows in
             let others = bridge_eliminate_from v f sup others in
             let defs' = List.map (elim_def v sup f) defs in
             loop vs others ((v, sup, f) :: defs'))
  in loop vars rows []
in
let bridge_bound_join_lo a b =
  match a,b with
  | None, x | x, None -> x
  | Some(v1,s1), Some(v2,s2) ->
      if Num.lt_num v1 v2 then Some(v1,s1)
      else if Num.lt_num v2 v1 then Some(v2,s2)
      else Some(v1, s1 || s2)
in
let bridge_bound_join_hi a b =
  match a,b with
  | None, x | x, None -> x
  | Some(v1,s1), Some(v2,s2) ->
      if Num.lt_num v2 v1 then Some(v1,s1)
      else if Num.lt_num v1 v2 then Some(v2,s2)
      else Some(v1, s1 || s2)
in
let bridge_bound_add_lo a b =
  match a,b with
  | None, _ | _, None -> None
  | Some(v1,s1), Some(v2,s2) -> Some(Num.add_num v1 v2, s1 || s2)
in
let bridge_bound_add_hi a b =
  match a,b with
  | None, _ | _, None -> None
  | Some(v1,s1), Some(v2,s2) -> Some(Num.add_num v1 v2, s1 || s2)
in
let bridge_bound_contrib k (l,h) =
  let scale b = match b with
    | None -> None
    | Some(v,s) -> Some(Num.mult_num k v, s) in
  if Num.eq_num k num_0 then (Some(num_0,false), Some(num_0,false))
  else if Num.lt_num num_0 k then (scale l, scale h)
  else (scale h, scale l)
in
let bridge_bounds_of_terms lookup c terms =
  List.fold_left (fun (lo,hi) (t,k) ->
      let (cl,ch) = bridge_bound_contrib k (lookup t) in
      (bridge_bound_add_lo lo cl, bridge_bound_add_hi hi ch))
    ((Some (c,false)), (Some (c,false))) terms
in
let bridge_direct_bounds ineqs =
  let add tbl t lo hi =
    let (lo0,hi0) = try List.assoc t tbl with Not_found -> (None,None) in
    (t,(bridge_bound_join_lo lo0 lo, bridge_bound_join_hi hi0 hi))
    :: List.remove_assoc t tbl in
  List.fold_left (fun tbl (_,(xs,c),strict) ->
      match xs with
      | [(x,k)] ->
          let v = (Num.div_num (Num.minus_num c) k, strict) in
          if Num.lt_num num_0 k then add tbl x (Some v) None
          else add tbl x None (Some v)
      | _ -> tbl) [] ineqs
in
let bridge_lookup_bound tbl t =
  try List.assoc t tbl with Not_found -> (None,None)
in
let bridge_form_bounds tbl (xs,c) =
  bridge_bounds_of_terms (bridge_lookup_bound tbl) c xs
in
let bridge_rel_hi tbl ineqs t =
  let (txs,_) = t in
  let try_one (_,(fxs,fc),strict) =
    let shared = List.filter (fun (x,_) ->
        List.exists (fun (y,_) -> aconv x y) txs) fxs in
    match shared with
    | [] -> None
    | (x0,_)::_ ->
        let k0 = bridge_lf_coeff x0 txs and kf = bridge_lf_coeff x0 fxs in
        if Num.eq_num kf num_0 then None else
        let alpha = Num.div_num k0 kf in
        let prop = List.for_all (fun (x,_) ->
            Num.eq_num (bridge_lf_coeff x txs)
                       (Num.mult_num alpha (bridge_lf_coeff x fxs))) shared in
        if not prop || not (Num.lt_num alpha num_0) then None else
        let f = (fxs,fc) in
        let rest = bridge_lf_add t (bridge_lf_neg (bridge_lf_scale alpha f)) in
        let (_,hi) = bridge_form_bounds tbl rest in
        (match hi with
         | Some(v,s) ->
             
             if strict then Some (v,true) else Some (v,s)
         | None -> None) in
  List.fold_left (fun acc ineq ->
      match acc with
      | Some _ -> acc
      | None -> try_one ineq) None ineqs
in
let bridge_hi tbl ineqs t =
  let (_,hi) = bridge_form_bounds tbl t in
  match bridge_rel_hi tbl ineqs t with
  | None -> hi
  | Some h -> bridge_bound_join_hi hi (Some h)
in
let bridge_lo_of_neg tbl ineqs t = 
  match bridge_hi tbl ineqs (bridge_lf_neg t) with
  | Some(v,s) -> Some(Num.minus_num v, s)
  | None -> None
in
let bridge_lf_atoms form = List.map fst (fst form)
in
let bridge_atom_in atoms u = List.exists (aconv u) atoms
in
let bridge_cone atoms ineqs =
  List.filter (fun (_,f,_) -> List.for_all (bridge_atom_in atoms) (bridge_lf_vars f))
    ineqs
in
let bridge_mk_imps sups goal =
  itlist (fun a b -> mk_imp(a,b)) (List.map concl sups) goal
in
let rec bridge_flat_conv tm =
  if type_of tm = `:int` then
    (match bridge_lf_of_term tm with
     | Some lf ->
         let flat = bridge_lf_term lf in
         if aconv flat tm then REFL tm
         else (try prove(mk_eq(tm, flat), CONV_TAC INT_RING)
               with _ -> REFL tm)
     | None -> REFL tm)
  else if is_comb tm then
    MK_COMB(bridge_flat_conv (rator tm), bridge_flat_conv (rand tm))
  else if is_abs tm then
    ABS (fst (dest_abs tm)) (bridge_flat_conv (snd (dest_abs tm)))
  else REFL tm
in
let bridge_flat_th th = CONV_RULE bridge_flat_conv th
in
let bridge_prove_from sups goal =
  let th = prove(bridge_mk_imps sups goal, INT_ARITH_TAC) in
  List.fold_left (fun acc h -> MP acc h) th sups
in
let bridge_try_value def_th cone v k =
  let ants = def_th :: List.map (fun (th,_,_) -> th) cone in
  try
    let goal = mk_eq(v, bridge_int_lit k) in
    let th = prove(bridge_mk_imps ants goal, INT_ARITH_TAC) in
    Some(List.fold_left (fun acc h -> MP acc h) th ants)
  with _ -> None
in
let bridge_val_gt b thr =
  match b with
  | Some(v,s) -> Num.lt_num thr v || (Num.eq_num v thr && s)
  | None -> false
in
let bridge_val_lt b thr =
  match b with
  | Some(v,s) -> Num.lt_num v thr || (Num.eq_num v thr && s)
  | None -> false
in
let bridge_val_le b thr =
  match b with Some(v,_) -> Num.le_num v thr | None -> false
in
let bridge_val_ge b thr =
  match b with Some(v,_) -> Num.le_num thr v | None -> false
in
let bridge_carry_value tbl ineqs v form =
  let k = bridge_lf_coeff_in v form in
  if Num.eq_num k num_0 then None else
  let rest = bridge_lf_add form
               (bridge_lf_neg (bridge_lf_scale k ([ (v, num_1) ], num_0))) in
  let (lo_v, hi_v) = bridge_lookup_bound tbl v in
  let rest_lo = bridge_lo_of_neg tbl ineqs rest
  and rest_hi = bridge_hi tbl ineqs rest in
  let one = num_1 in
  if Num.lt_num num_0 k then
    
    (if bridge_val_gt rest_lo (Num.minus_num k) && bridge_val_ge lo_v num_0
     then Some num_0
     else if bridge_val_lt rest_hi num_0 && bridge_val_le hi_v one
     then Some one else None)
  else
    
    (if bridge_val_lt rest_hi (Num.minus_num k) && bridge_val_ge lo_v num_0
     then Some num_0
     else if bridge_val_gt rest_lo num_0 && bridge_val_le hi_v one
     then Some one else None)
in
let bridge_oracle_facts defs ineqs all_hyps =
  let tbl = bridge_direct_bounds ineqs in
  let out = ref [] in
  




  let assumed v =
    List.find_opt (fun th ->
        match concl th with
        | Comb(Comb(Const("=",_),a),b) when type_of a = `:int` ->
            aconv a v &&
            (aconv b (bridge_int_lit num_0) ||
             aconv b (bridge_int_lit num_1))
        | _ -> false) all_hyps in
  List.iter (fun (v, sup, form) ->
      if bridge_is_bitval_atom v then begin
        let atoms = bridge_lf_atoms form in
        let cone = bridge_cone atoms ineqs in
        let decided = bridge_carry_value tbl ineqs v form in
        match decided with
        | None ->
            bridge_slice_note "ORACLE undetermined %s why=relaxation"
              (string_of_term v)
        | Some k ->
          (match assumed v with
           | Some th ->
               bridge_slice_note "ORACLE fact %s = %s reused why=antecedent-hoist"
                 (string_of_term v) (Num.string_of_num k);
               out := th :: !out
           | None ->
            let def_th = bridge_prove_from sup (bridge_lf_eq form) in
            (match bridge_try_value def_th cone v k with
             | Some th ->
                 bridge_slice_note "ORACLE fact %s = %s why=relaxation"
                   (string_of_term v) (Num.string_of_num k);
                 out := th :: !out
             | None ->
                 


                 bridge_slice_note
                   "ORACLE undetermined %s why=not-proved-from-cone"
                   (string_of_term v)))
      end) defs;
  List.rev !out
in
let WORD_JOIN_EQ_0 = prove
 (`!x:M word y:N word.
     dimindex(:M) + dimindex(:N) = dimindex(:P)
     ==> (((word_join:M word->N word->P word) x y = word 0) <=>
          (x = word 0 /\ y = word 0))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `val((word_join:M word->N word->P word) x y) =
    2 EXP dimindex(:N) * val(x:M word) + val(y:N word)`
  ASSUME_TAC THENL
   [MATCH_MP_TAC VAL_WORD_JOIN_SIMPLE THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[GSYM VAL_EQ_0] THEN
  ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[ADD_EQ_0; MULT_EQ_0; EXP_EQ_0; ARITH_EQ] THEN
  SUBGOAL_THEN `~(2 EXP dimindex(:N) = 0)` (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[EXP_EQ_0; ARITH_EQ]; ALL_TAC] THEN
  CONV_TAC TAUT)
in
let BRIDGE_JOIN_ZERO_CONV : conv =
  let conv tm =
    let (l,r) = dest_eq tm in
    let (j,args) = strip_comb l in
    if name_of j <> "word_join" || List.length args <> 2 then
      failwith "BRIDGE_JOIN_ZERO_CONV: not a join equation" else
    let x = List.nth args 0 and y = List.nth args 1 in
    (match r with
       Comb(Const("word",_),n) when n = `0` -> ()
     | _ -> failwith "BRIDGE_JOIN_ZERO_CONV: right side is not `word 0'");
    let mx = bridge_word_width (type_of x)
    and my = bridge_word_width (type_of y)
    and mp = bridge_word_width (type_of l) in
    let inst = INST_TYPE
      [bridge_finty mx, `:M`; bridge_finty my, `:N`; bridge_finty mp, `:P`]
      WORD_JOIN_EQ_0 in
    let th = SPECL [x;y] inst in
    let side = lhand(concl th) in
    let side_th = prove(side,
      CONV_TAC(LAND_CONV(BINOP_CONV DIMINDEX_CONV THENC NUM_ADD_CONV) THENC
               RAND_CONV DIMINDEX_CONV THENC NUM_EQ_CONV)) in
    MP th side_th in
  conv
in
let BRIDGE_ZERO_TEST_TAC : tactic = fun (asl,w) ->
  (RULE_ASSUM_TAC(REWRITE_RULE[WORD_OR_EQ_0]) THEN
   REWRITE_TAC[WORD_OR_EQ_0] THEN
   RULE_ASSUM_TAC(CONV_RULE (TOP_DEPTH_CONV BRIDGE_JOIN_ZERO_CONV)) THEN
   CONV_TAC(TOP_DEPTH_CONV BRIDGE_JOIN_ZERO_CONV) THEN
   RULE_ASSUM_TAC(REWRITE_RULE[CONJ_ACI]) THEN
   REWRITE_TAC[CONJ_ACI]) (asl,w)
in
let INT_VAL_WORD_OR_EQ_0 = prove
 (`!x:N word y:N word.
     (int_of_num(val(word_or x y)) = &0) <=>
     (int_of_num(val x) = &0 /\ int_of_num(val y) = &0)`,
  REWRITE_TAC[INT_OF_NUM_EQ; VAL_WORD_OR_EQ_0])
in
let BRIDGE_INT_OR_ZERO_CONV : conv =
  GEN_REWRITE_CONV TOP_DEPTH_CONV [INT_VAL_WORD_OR_EQ_0]
in
let BRIDGE_ZERO_FOLD_TAC : tactic = fun (asl,w) ->
  (RULE_ASSUM_TAC(REWRITE_RULE[INT_SUB_RZERO]) THEN
   REWRITE_TAC[INT_SUB_RZERO] THEN
   RULE_ASSUM_TAC(CONV_RULE BRIDGE_INT_OR_ZERO_CONV) THEN
   CONV_TAC BRIDGE_INT_OR_ZERO_CONV) (asl,w)
in
let bridge_is_word_zero tm =
  try match tm with
    | Comb(Const("word",_),n) -> dest_numeral n = num_0
    | _ -> false
  with _ -> false
in
let rec BRIDGE_JOIN_ZERO_DEEP_CONV tm =
  let th =
    try BRIDGE_JOIN_ZERO_CONV tm
    with Failure _ ->
      if is_comb tm then
        MK_COMB (BRIDGE_JOIN_ZERO_DEEP_CONV (rator tm),
                 BRIDGE_JOIN_ZERO_DEEP_CONV (rand tm))
      else if is_abs tm then
        let (v,b) = dest_abs tm in
        ABS v (BRIDGE_JOIN_ZERO_DEEP_CONV b)
      else REFL tm in
  if aconv (rand (concl th)) tm then th
  else TRANS th (BRIDGE_JOIN_ZERO_DEEP_CONV (rand (concl th)))
in
let bridge_is_zero_sub_selector tm =
  try
    let (f,arg) = dest_comb tm in
    if name_of f <> "val" then false else
    let (op,args) = strip_comb arg in
    name_of op = "word_sub" && List.length args = 2 &&
    bridge_is_word_zero (List.nth args 1)
  with _ -> false
in
let bridge_is_num_zero r =
  try is_numeral r && dest_numeral r = num_0 with _ -> false
in
let BRIDGE_ZERO_SELECT_TEST tm =
  try
    let (l,r) = dest_eq tm in
    let head t = name_of (fst (strip_comb t)) in
    if bridge_is_word_zero r && head l = "word_join" then "join"
    else if bridge_is_num_zero r && head l = "bignum_of_wordlist" then "bignum"
    else if bridge_is_num_zero r && bridge_is_zero_sub_selector l then "num"
    else if (match r with
             | Comb(Const("int_of_num",_),n) -> dest_numeral n = num_0
             | _ -> false) &&
            (let (f,a) = dest_comb l in
             name_of f = "int_of_num" && bridge_is_zero_sub_selector a)
    then "int"
    else "none"
  with _ -> "none"
in
let bridge_nominates_zero_selector tm =
  List.exists (fun t -> BRIDGE_ZERO_SELECT_TEST t <> "none")
    (find_terms (fun t -> is_comb t && can dest_eq t) tm)
in
let BRIDGE_ZERO_SELECT_CONV : conv = fun tm ->
  match BRIDGE_ZERO_SELECT_TEST tm with
  | "bignum" -> REWRITE_CONV[BIGNUM_OF_WORDLIST_EQ_0; ALL; CONJ_ACI] tm
  | "join" -> (BRIDGE_JOIN_ZERO_DEEP_CONV THENC REWRITE_CONV[CONJ_ACI]) tm
  | "num" ->
      REWRITE_CONV[VAL_EQ_0; WORD_SUB_EQ_0; WORD_OR_EQ_0; CONJ_ACI] tm
  | "int" ->
      REWRITE_CONV[INT_OF_NUM_EQ; VAL_EQ_0; WORD_SUB_EQ_0; WORD_OR_EQ_0;
                  CONJ_ACI] tm
  | _ -> failwith "BRIDGE_ZERO_SELECT_CONV: no zero-selector shape"
in
let bridge_canon_zero_rule th =
  if bridge_nominates_zero_selector (concl th) then
    CONV_RULE (DEPTH_CONV BRIDGE_ZERO_SELECT_CONV) th
  else th
in
let BRIDGE_CANON_ZERO_SELECT_TAC : tactic = fun (asl,w) ->
  let in_asl = List.exists (fun (_,th) -> bridge_nominates_zero_selector (concl th)) asl
  and in_goal = bridge_nominates_zero_selector w in
  (if in_asl || in_goal then
     bridge_slice_note "LEVER selector-fold result=checked"
   else
     bridge_slice_note "LEVER selector-fold result=not-used reason=no-zero-selector");
  ((if in_asl then RULE_ASSUM_TAC bridge_canon_zero_rule
    else ALL_TAC) THEN
   (if in_goal then
      CONV_TAC (DEPTH_CONV BRIDGE_ZERO_SELECT_CONV)
    else ALL_TAC)) (asl,w)
in
let bridge_eq_scale th k =
  if Num.eq_num k num_1 then th
  else AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th
in
let bridge_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2)
in
let bridge_carry_coeffs form =
  List.filter (fun (t,k) -> bridge_is_bitval_atom t && not (Num.eq_num k num_0))
    (fst form)
in
let bridge_limb_equation form =
  let (xs,_) = form in
  bridge_carry_coeffs form <> [] &&
  List.exists (fun (t,_) -> not (bridge_is_bitval_atom t)) xs
in
let bridge_chain_edges forms =
  let n = Array.length forms in
  let occs = ref [] in
  for i = 0 to n - 1 do
    List.iter (fun (t,_) -> occs := (t,i) :: !occs) (bridge_carry_coeffs forms.(i))
  done;
  let edges = ref [] and clean = ref true in
  List.iter (fun (t,_) ->
      let occ = List.filter (fun (u,_) -> aconv u t) !occs in
      match occ with
      | [_] -> ()   
      | [(_,i); (_,j)] when i <> j ->
          (let ki = bridge_lf_coeff_in t forms.(i)
           and kj = bridge_lf_coeff_in t forms.(j) in
           let ai = Num.abs_num ki and aj = Num.abs_num kj in
           
           if Num.lt_num num_0 (Num.mult_num ki kj) then clean := false
           else if Num.eq_num ai aj then clean := false
           else if Num.lt_num ai aj then
             edges := (j,i) :: !edges
           else edges := (i,j) :: !edges)
      | _ ->
          bridge_slice_note "AGGREGATE link %s occ=%d"
            (string_of_term t) (List.length occ);
          clean := false) !occs;
  let uniq = List.fold_left (fun a e -> if List.mem e a then a else e :: a) [] !edges in
  (List.rev uniq, !clean)
in
let bridge_chain_path comp edges =
  let out_deg i = List.length (List.filter (fun (a,_) -> a = i) edges)
  and in_deg i = List.length (List.filter (fun (_,b) -> b = i) edges) in
  let roots = List.filter (fun i -> in_deg i = 0) comp in
  match roots with
  | [r] ->
      if List.exists (fun i -> out_deg i > 1 || in_deg i > 1) comp then None
      else if List.length edges <> List.length comp - 1 then None
      else
        (let rec go acc i =
           if out_deg i = 0 then List.rev (i :: acc)
           else
             (match List.find_opt (fun (a,_) -> a = i) edges with
              | Some (_,j) -> go (i :: acc) j
              | None -> List.rev (i :: acc)) in
         Some (go [] r))
  | _ -> None
in
let bridge_chain_link form1 form2 =
  let shared = List.find_opt (fun (t,_) ->
      bridge_is_bitval_atom t &&
      not (Num.eq_num (bridge_lf_coeff_in t form2) num_0))
    (bridge_carry_coeffs form1) in
  match shared with
  | None -> None
  | Some (t,_) ->
      let k1 = bridge_lf_coeff_in t form1 and k2 = bridge_lf_coeff_in t form2 in
      let a1 = Num.abs_num k1 and a2 = Num.abs_num k2 in
      if Num.le_num a1 num_1 || not (Num.eq_num a2 num_1) then None
      else Some (a1)
in
let bridge_chain_weights forms path =
  let rec go acc prev = function
    | [] -> Some (List.rev acc)
    | i::rest ->
        (match prev with
         | None -> go ((i, num_1) :: acc) (Some i) rest
         | Some p ->
             (match bridge_chain_link forms.(p) forms.(i) with
              | None -> None
              | Some b ->
                  let w = Num.mult_num b (List.assoc p acc) in
                  go ((i, w) :: acc) (Some i) rest)) in
  go [] None path
in
let bridge_chain_aggregate chain =
  let scaled = List.map (fun (n,w) -> (w, bridge_flat_th n)) chain in
  match scaled with
  | [] -> None
  | (w0,th0)::rest ->
      (try
         let folded =
           List.fold_left (fun acc (w,th) ->
               bridge_eq_add acc (bridge_eq_scale th w))
             (bridge_eq_scale th0 w0) rest in
         let comb = List.fold_left (fun acc (w,th) ->
             match bridge_lf_row_of_thm th with
             | Some f -> bridge_lf_add acc (bridge_lf_scale w f)
             | None -> failwith "premise is not linear") ([], num_0) scaled in
         let target = bridge_lf_eq comb in
         let l' = lhand target and r' = rand target in
         let l = lhand (concl folded) and r = rand (concl folded) in
         


         let sub = `(-):int->int->int` in
         let th_ring =
           prove(mk_eq(mk_binop sub l r, mk_binop sub l' r'),
                 CONV_TAC INT_RING) in
         let sub_refl =
           prove(mk_eq(mk_binop sub r r, bridge_int_lit num_0),
                 REWRITE_TAC[INT_SUB_REFL]) in
         let th_lr =
           TRANS (AP_THM (AP_TERM sub folded) r) sub_refl in
         let th_ld = TRANS (SYM th_ring) th_lr in
         let th_res =
           EQ_MP (ISPECL [l'; r'; bridge_int_lit num_0] INT_EQ_SUB_RADD) th_ld in
         Some (REWRITE_RULE[INT_ADD_LID] th_res)
       with e ->
         bridge_slice_note "AGGREGATE dropped: %s" (Printexc.to_string e);
         None)
in
let bridge_aggregate_cache : (string * thm) list ref = ref []
in
let bridge_aggregate_context : term list ref = ref []
in
let bridge_aggregates eqs =
  let limbs = List.filter (fun (_,f) -> bridge_limb_equation f) eqs in
  let arr = Array.of_list limbs in
  let forms = Array.map snd arr in
  let n = Array.length arr in
  if n < 2 then begin
    bridge_slice_note "LEVER aggregate-cache result=none reason=fewer-than-two-limbs";
    []
  end else
  let context = !bridge_aggregate_context in
  let in_context t = List.exists (aconv t) context in
  let reusable th =
    List.for_all in_context (hyp th) &&
    List.for_all (fun (limb,_) -> List.for_all in_context (hyp limb)) limbs in
  
  let chain_key wpath =
    String.concat "\n"
      (List.map (fun (i,w) ->
           Num.string_of_num w ^ ":" ^
           string_of_term (concl (fst arr.(i)))) wpath) in
  let (edges, clean) = bridge_chain_edges forms in
  if not clean then begin
    bridge_slice_note "AGGREGATE none: carry links are not disjoint paths";
    bridge_slice_note "LEVER aggregate-cache result=none reason=not-disjoint-paths";
    []
  end else
  let parent = Array.init n (fun i -> i) in
  let rec root i =
    if parent.(i) = i then i
    else (let r = root parent.(i) in parent.(i) <- r; r) in
  List.iter (fun (i,j) ->
      let ri = root i and rj = root j in
      if ri <> rj then parent.(ri) <- rj) edges;
  let nodes = List.init n (fun i -> i) in
  let rec group acc = function
    | [] -> List.rev acc
    | x::xs ->
        let r = root x in
        let same, rest = List.partition (fun y -> root y = r) xs in
        group ((x :: same) :: acc) rest in
  let comps = group [] nodes in
  List.filter_map (fun comp ->
      let cedges = List.filter (fun (i,j) -> List.mem i comp && List.mem j comp) edges in
      match bridge_chain_path comp cedges with
      | None ->
          bridge_slice_note
            "LEVER aggregate-cache result=none reason=no-chain-path";
          None
      | Some path ->
          (match bridge_chain_weights forms path with
           | None ->
               bridge_slice_note
                 "LEVER aggregate-cache result=none reason=no-chain-weights";
               None
           | Some wpath ->
               let key = chain_key wpath in
               let build () =
                 match bridge_chain_aggregate
                         (List.map (fun (i,w) -> (fst arr.(i), w)) wpath) with
                 | None -> None
                 | Some th ->
                     let b = if List.length wpath > 1
                             then List.assoc (List.nth path 1) wpath else num_0 in
                     bridge_slice_note
                       "AGGREGATE limbs=%d base=%s weights=[%s] premises=%d conclusion=%s"
                       (List.length path) (Num.string_of_num b)
                       (String.concat ","
                          (List.map (fun (_,w) -> Num.string_of_num w) wpath))
                       (List.length wpath) (string_of_term (concl th));
                     bridge_aggregate_cache :=
                       (key,th) :: !bridge_aggregate_cache;
                     Some th in
               (match List.assoc_opt key !bridge_aggregate_cache with
                | Some th when reusable th ->
                    bridge_slice_note "AGGREGATE cache-hit limbs=%d"
                      (List.length wpath);
                    bridge_slice_note
                      "LEVER aggregate-cache result=hit limbs=%d"
                      (List.length wpath);
                    Some th
                | Some _ ->
                    bridge_slice_note
                      "AGGREGATE cache-stale limbs=%d (rebuilding)"
                      (List.length wpath);
                    bridge_slice_note
                      "LEVER aggregate-cache result=stale limbs=%d"
                      (List.length wpath);
                    build ()
                | None ->
                    bridge_slice_note "AGGREGATE cache-miss limbs=%d"
                      (List.length wpath);
                    bridge_slice_note
                      "LEVER aggregate-cache result=miss limbs=%d"
                      (List.length wpath);
                    build ()))) comps
in
let bridge_int_eq_has_carry th =
  match concl th with
  | Comb(Comb(Const("=",_),a),_) when type_of a = `:int` ->
      (match bridge_lf_row_of_thm th with
       | Some f -> List.exists bridge_is_bitval_atom (bridge_lf_vars f)
       | None -> true)
  | _ -> false
in
let bridge_aggregate_carriers aggregates =
  List.fold_left (fun acc th ->
      match bridge_lf_row_of_thm th with
      | Some f ->
          List.fold_left (fun a t ->
              if bridge_is_bitval_atom t &&
                 not (List.exists (fun (u,_) -> aconv u t) a)
              then a @ [(t, th)] else a) acc (bridge_lf_vars f)
      | None -> acc) [] aggregates
in
let bridge_cert_atom_ineq th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y ->
           let f = bridge_lf_add y (bridge_lf_neg x) in
           (match fst f with
            | [(u,k)] when not (Num.eq_num k num_0) -> Some (u,k,snd f,false)
            | _ -> None)
       | _ -> None)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y ->
           let f = bridge_lf_add y (bridge_lf_neg x) in
           (match fst f with
            | [(u,k)] when not (Num.eq_num k num_0) -> Some (u,k,snd f,true)
            | _ -> None)
       | _ -> None)
  | _ -> None
in
let bridge_cert_bound_core k c strict =
  if Num.eq_num k num_0 then (None, None)
  else if Num.lt_num num_0 k then
    let q = Num.div_num (Num.minus_num c) k in
    let v = if strict then Num.add_num (Num.floor_num q) num_1
            else Num.ceiling_num q in
    (Some (v, false), None)
  else
    let ak = Num.abs_num k in
    let q = Num.div_num c ak in
    let v = if strict then Num.sub_num (Num.ceiling_num q) num_1
            else Num.floor_num q in
    (None, Some (v, false))
in
let bridge_cert_join_lo a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,s1,_),Some(v2,s2,_) ->
      if Num.lt_num v1 v2 then b
      else if Num.lt_num v2 v1 then a
      else if s1 then a else if s2 then b else a
in
let bridge_cert_join_hi a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,s1,_),Some(v2,s2,_) ->
      if Num.lt_num v1 v2 then a
      else if Num.lt_num v2 v1 then b
      else if s1 then a else b
in
let bridge_cert_add tbl u lo hi =
  let (lo0,hi0) = try List.assoc u tbl with Not_found -> (None,None) in
  (u, (bridge_cert_join_lo lo0 lo, bridge_cert_join_hi hi0 hi))
  :: List.remove_assoc u tbl
in
let bridge_cert_scaled k (l,h) =
  let scale bnd = match bnd with
    | None -> None
    | Some(v,s,th) -> Some(Num.mult_num k v, s, th) in
  if Num.lt_num num_0 k then (scale l, scale h) else (scale h, scale l)
in
let bridge_cert_form_bounds tbl form =
  let (xs,c) = form in
  let (lo,lps,hi,hps) =
    List.fold_left (fun (lo,lps,hi,hps) (t,k) ->
        let (l,h) = try List.assoc t tbl with Not_found -> (None,None) in
        let (cl,ch) = bridge_cert_scaled k (l,h) in
        let addl acc bnd = match acc,bnd with
          | None,_ | _,None -> None
          | Some(v0,s0),Some(v,s,_) -> Some(Num.add_num v0 v, s0 || s) in
        let plo = match cl with Some(_,_,th) -> [th] | None -> [] in
        let phi = match ch with Some(_,_,th) -> [th] | None -> [] in
        (addl lo cl, plo @ lps, addl hi ch, phi @ hps))
      (Some(c,false), [], Some(c,false), []) xs in
  (lo,lps,hi,hps)
in
let bridge_cert_form_is_integer (xs,c) =
  Num.is_integer_num c &&
  List.for_all (fun (_,k) -> Num.is_integer_num k) xs
in
let bridge_cert_tighten_hi intform strict v =
  if not intform then v
  else if strict then Num.sub_num (Num.ceiling_num v) num_1
  else Num.floor_num v
in
let bridge_cert_rel_hi tbl target (th,f,strict) =
  ignore th; ignore strict;
  let (txs,_) = target and (fxs,_) = f in
  let shared = List.filter (fun (x,_) ->
      List.exists (fun (y,_) -> aconv x y) txs) fxs in
  match shared with
  | [] -> None
  | (x0,_)::_ ->
      let k0 = bridge_lf_coeff x0 txs and kf = bridge_lf_coeff x0 fxs in
      if Num.eq_num kf num_0 then None else
      let alpha = Num.div_num k0 kf in
      let prop = List.for_all (fun (x,_) ->
          Num.eq_num (bridge_lf_coeff x txs)
                     (Num.mult_num alpha (bridge_lf_coeff x fxs))) shared in
      if not prop || not (Num.lt_num alpha num_0) then None else
      Some (bridge_lf_add target (bridge_lf_neg (bridge_lf_scale alpha f)))
in
let rec bridge_cert_hi eq depth tbl rels target =
  let intform = bridge_cert_form_is_integer target in
  let (_,_,hi0,pr0) = bridge_cert_form_bounds tbl target in
  let best0 = match hi0 with
    | Some(v,_) -> Some(bridge_cert_tighten_hi intform false v, pr0)
    | None -> None in
  if depth <= 0 then best0 else
  List.fold_left (fun acc (key,label,f,strict) ->
      match bridge_cert_rel_hi tbl target (label,f,strict) with
      | None -> acc
      | Some rest ->
          let inner = bridge_cert_hi eq (depth - 1) tbl
              (List.filter (fun (key',_,_,_) -> not (eq key' key)) rels) rest in
          (match inner with
           | None -> acc
           | Some(v,pr) ->
               let v = bridge_cert_tighten_hi intform strict v in
               (match acc with
                | None -> Some(v, label :: pr)
                | Some(v0,_) ->
                    if Num.lt_num v v0 then Some(v, label :: pr) else acc)))
    best0 rels
in
let bridge_cert_lo eq depth tbl rels target =
  match bridge_cert_hi eq depth tbl rels (bridge_lf_neg target) with
  | None -> None
  | Some(v,pr) -> Some(Num.minus_num v, pr)
in
let bridge_cert_bound th =
  match bridge_cert_atom_ineq th with
  | None -> None
  | Some (u,k,c,strict) ->
      let tag = function
        | None -> None
        | Some (v,s) -> Some (v,s,th) in
      (match bridge_cert_bound_core k c strict with
       | None, None -> None
       | lo, hi -> Some (u, tag lo, tag hi))
in
let bridge_cert_uniq ths =
  List.rev (List.fold_left (fun acc th ->
      if List.exists (fun u -> aconv (concl u) (concl th)) acc then acc
      else th :: acc) [] ths)
in
let bridge_cert_elim (combo,row) (thj,rowj) x =
  let kx = bridge_lf_coeff_in x row and kjx = bridge_lf_coeff_in x rowj in
  if Num.eq_num kjx num_0 then None else
  let row' = bridge_lf_add (bridge_lf_scale kjx row)
                           (bridge_lf_scale (Num.minus_num kx) rowj) in
  let combo' = List.map (fun (th,w) -> (th, Num.mult_num kjx w)) combo
               @ [(thj, Num.minus_num kx)] in
  Some (combo', row')
in
let bridge_cert_shape v row =
  let k = bridge_lf_coeff_in v row in
  let mags = List.map (fun (_,c) -> Num.abs_num c) (fst row) in
  let big = List.filter (fun x -> Num.lt_num num_1 x) mags in
  match big with
  | [] -> None
  | b0::rest ->
      let b = List.fold_left (fun a x -> if Num.lt_num x a then x else a) b0 rest in
      let km = Num.abs_num k in
      let rec pow p n =
        if Num.lt_num km p then None
        else if Num.eq_num km p then Some n
        else pow (Num.mult_num p b) (n + 1) in
      (match pow b 1 with
       | None -> None
       | Some n ->
           let rec ispow x =
             if Num.eq_num x num_1 then true
             else if Num.lt_num num_1 x && Num.eq_num (Num.mod_num x b) num_0
             then ispow (Num.div_num x b)
             else false in
           if n > 1 && List.for_all ispow mags then Some (b,n) else None)
in
let bridge_cert_sub_tm = `(-):int->int->int`
and bridge_cert_lt_tm = `(<):int->int->bool`
in
let bridge_cert_pos_le k = ISPEC (mk_numeral k) INT_POS
in
let bridge_cert_lit_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> true
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
  | _ -> false
in
let bridge_cert_lit_bounds th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) ->
      if bridge_cert_lit_atom a then
        (match bridge_lf_num b with
         | Some k -> [(a, true, k, b, (fun () -> th))]
         | None -> [])
      else if bridge_cert_lit_atom b then
        (match bridge_lf_num a with
         | Some k -> [(b, false, k, a, (fun () -> th))]
         | None -> [])
      else []
  | Comb(Comb(Const("int_lt",_),a),b) ->
      let one = bridge_int_lit num_1 in
      if bridge_cert_lit_atom a then
        (match bridge_lf_num b with
         | Some k ->
             let k' = Num.sub_num k num_1 in
             [(a, true, k', bridge_int_lit k',
               (fun () ->
                  let h1 = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
                  let h2 = EQ_MP (SYM (ISPECL [a;b;one] INT_LE_SUB_LADD)) h1 in
                  CONV_RULE (RAND_CONV INT_REDUCE_CONV) h2))]
         | None -> [])
      else if bridge_cert_lit_atom b then
        (match bridge_lf_num a with
         | Some k ->
             let k' = Num.add_num k num_1 in
             [(b, false, k', bridge_int_lit k',
               (fun () ->
                  let h1 = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
                  CONV_RULE (LAND_CONV INT_REDUCE_CONV) h1))]
         | None -> [])
      else []
  | _ -> []
in
let bridge_cert_lookup a tbl =
  match List.find_opt (fun (u,_) -> aconv u a) tbl with
  | Some (_,e) -> Some e
  | None -> None
in
let bridge_cert_update a e tbl =
  (a,e) :: List.filter (fun (u,_) -> not (aconv u a)) tbl
in
let bridge_cert_lit_join_lo a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,_,_),Some(v2,_,_) -> if Num.lt_num v1 v2 then b else a
in
let bridge_cert_lit_join_hi a b =
  match a,b with
  | None,x | x,None -> x
  | Some(v1,_,_),Some(v2,_,_) -> if Num.lt_num v1 v2 then a else b
in
let bridge_cert_lit_table all_hyps =
  List.fold_left (fun tbl th ->
      List.fold_left (fun tbl (a,is_upper,v,lit,build) ->
          let (lo,hi) = match bridge_cert_lookup a tbl with
            | Some p -> p | None -> (None,None) in
          let e = if is_upper
                  then (lo, bridge_cert_lit_join_hi hi (Some (v,lit,build)))
                  else (bridge_cert_lit_join_lo lo (Some (v,lit,build)), hi) in
          bridge_cert_update a e tbl)
        tbl (bridge_cert_lit_bounds th)) [] all_hyps
in
let bridge_cert_leaf_value tbl (xs,c) =
  try
    let out = List.fold_left (fun acc (x,k) ->
        if Num.eq_num k num_0 then acc else
        let bnd = match bridge_cert_lookup x tbl with
          | Some (lo,hi) -> if Num.lt_num num_0 k then hi else lo
          | None -> None in
        match bnd with
        | Some (v,_,_) -> Num.add_num acc (Num.mult_num k v)
        | None -> raise Exit) c xs in
    Some out
  with Exit -> None
in
let bridge_cert_leaf_upper tbl form =
  let (xs,c) = form in
  try
    let build (x,k) =
      if Num.eq_num k num_0 then None
      else if Num.lt_num num_0 k then
        (match bridge_cert_lookup x tbl with
         | Some (_, Some (v,lit,build)) ->
             let h = build () in
             if Num.eq_num k num_1 then Some (0, h, x, lit)
             else
               let litk = bridge_int_lit k in
               let h' = MP (ISPECL [litk;x;lit] INT_LE_LMUL)
                   (CONJ (bridge_cert_pos_le k) h) in
               let h' = CONV_RULE (RAND_CONV INT_REDUCE_CONV) h' in
               Some (0, h', mk_binop bridge_int_mul_tm litk x, rand (concl h'))
         | _ -> raise Exit)
      else
        (match bridge_cert_lookup x tbl with
         | Some (Some (v,lit,build), _) ->
             let h = build () in
             let ak = Num.abs_num k in
             let litak = bridge_int_lit ak in
             let hs = MP (ISPECL [litak;lit;x] INT_LE_LMUL)
                 (CONJ (bridge_cert_pos_le ak) h) in
             let hn = EQ_MP (SYM (ISPECL [mk_binop bridge_int_mul_tm litak x;
                                     mk_binop bridge_int_mul_tm litak lit]
                             INT_LE_NEG2)) hs in
             let hn = REWRITE_RULE[INT_NEG_LMUL] hn in
             let hn = CONV_RULE (RAND_CONV INT_REDUCE_CONV) hn in
             Some (0, hn, mk_binop bridge_int_mul_tm (bridge_int_lit k) x,
                   rand (concl hn))
         | _ -> raise Exit) in
    let rec collect acc = function
      | [] -> List.rev acc
      | None :: rest -> collect acc rest
      | Some i :: rest -> collect (i :: acc) rest in
    let items = collect [] (List.map build xs) in
    let items = if Num.eq_num c num_0 then items
      else items @ [(0, ISPEC (bridge_int_lit c) INT_LE_REFL,
                     bridge_int_lit c, bridge_int_lit c)] in
    match items with
    | [] ->
        let lit = bridge_int_lit num_0 in
        if aconv (bridge_lf_term form) lit
        then Some (num_0, 0, ISPEC lit INT_LE_REFL, lit, lit, [])
        else None
    | (_,h0,t0,r0)::rest ->
        let (h,t,r,value,steps) =
          List.fold_left (fun (h,t,r,v,st) (_,h2,t2,r2) ->
              let h' = MP (ISPECL [t;r;t2;r2] INT_LE_ADD2) (CONJ h h2) in
              (h', mk_binop bridge_int_add_tm t t2,
                   mk_binop bridge_int_add_tm r r2, Num.add_num v
                     (match bridge_lf_num r2 with
                      | Some w -> w
                      | None -> raise Exit), st + 1))
            (h0,t0,r0, (match bridge_lf_num r0 with
                        | Some w -> w
                        | None -> raise Exit), 0) rest in
        let h = CONV_RULE (RAND_CONV INT_REDUCE_CONV) h in
        Some (value, steps, h, t, rand (concl h), [])
  with Exit -> None
in
let bridge_cert_carrier_cache = ref []
in
let bridge_cert_carrier_kit th0 v k =
  let c0 = concl th0 in
  match List.find_opt (fun (c,u,_) -> aconv c c0 && aconv u v)
          !bridge_cert_carrier_cache with
  | Some (_,_,kit) ->
      bridge_slice_note "CARRIER-CANON cache-hit carrier=%s" (string_of_term v);
      Some kit
  | None ->
      (let stage = ref "row" in
       try
         (match bridge_lf_row_of_thm th0 with
         | None -> None
         | Some row0 ->
             let k0 = bridge_lf_coeff_in v row0 in
             if not (Num.eq_num k0 k) then None else
             let a = (List.filter (fun (t,_) -> not (aconv t v)) (fst row0),
                      snd row0) in
             let tform = if Num.lt_num k num_0 then a else bridge_lf_neg a in
             let ke = Num.abs_num k in
             let tform_term = bridge_lf_term tform in
             let afull = lhand c0 and rhs = rand c0 in
             let kv_act = bridge_lf_term ([(v,k)], num_0) in
             let a_term = bridge_lf_term a in
             stage := "hL";
             let hL = prove
                 (mk_eq (mk_binop bridge_cert_sub_tm afull rhs,
                         mk_binop bridge_int_add_tm kv_act a_term),
                  CONV_TAC INT_RING) in
             stage := "hid";
             let hid =
               if Num.lt_num k num_0 then None
               else Some (prove
                   (mk_eq (mk_comb (bridge_int_neg_tm, a_term), tform_term),
                    CONV_TAC INT_RING)) in
             bridge_slice_note "CARRIER-CANON build carrier=%s k=%s"
               (string_of_term v) (Num.string_of_num k);
             bridge_cert_carrier_cache :=
               (c0, v, (ke, tform, hL, hid)) :: !bridge_cert_carrier_cache;
             Some (ke, tform, hL, hid))
       with e ->
         bridge_slice_note "CARRIER-CANON fail carrier=%s at %s: %s"
           (string_of_term v) !stage (Printexc.to_string e);
         None)
in
let bridge_cert_carrier_eq th0 v k row0 (ke,tform,hL,hid) =
  try
    let c0 = concl th0 in
    let a = (List.filter (fun (t,_) -> not (aconv t v)) (fst row0),
             snd row0) in
    let afull = lhand c0 and rhs = rand c0 in
    let kv_act = bridge_lf_term ([(v,k)], num_0) in
    let a_term = bridge_lf_term a in
    let zero = bridge_int_lit num_0 in
    let hzero = EQ_MP (SYM (ISPECL [afull;rhs] INT_SUB_0)) th0 in
    let hsum = TRANS (SYM hL) hzero in
    if Num.lt_num k num_0 then
      let hr = CONV_RULE
          (LAND_CONV (REWR_CONV (GSYM INT_ADD_SYM))) hsum in
      let ha = EQ_MP (SYM (ISPECL [a_term;zero;kv_act]
                        INT_EQ_SUB_LADD)) hr in
      let ha = REWRITE_RULE[INT_SUB_LZERO; INT_NEG_LMUL;
                           INT_NEG_NEG] ha in
      Some (ke, tform, SYM ha)
    else
      let hkv = EQ_MP (SYM (ISPECL [kv_act;zero;a_term]
                         INT_EQ_SUB_LADD)) hsum in
      let hkv = REWRITE_RULE[INT_SUB_LZERO] hkv in
      (match hid with
       | Some hid -> Some (ke, tform, TRANS hkv hid)
       | None -> None)
  with e ->
    bridge_slice_note "CARRIER-CANON assemble fail carrier=%s: %s"
      (string_of_term v) (Printexc.to_string e);
    None
in
let bridge_cert_rel_ns (_,th,f,_) =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) -> Some (th, a, b, f)
  | Comb(Comb(Const("int_lt",_),a),b) ->
      let one = bridge_int_lit num_1 in
      let a1 = mk_binop bridge_int_add_tm a one in
      let th1 = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
      let f1 = bridge_lf_add f ([], Num.minus_num num_1) in
      Some (th1, a1, b, f1)
  | _ -> None
in
let bridge_cert_rel_alpha target f =
  let (txs,_) = target and (fxs,_) = f in
  let shared = List.filter (fun (x,_) ->
      List.exists (fun (y,_) -> aconv x y) fxs) txs in
  match shared with
  | [] -> None
  | (x0,_)::_ ->
      let k0 = bridge_lf_coeff x0 txs and kf = bridge_lf_coeff x0 fxs in
      if Num.eq_num kf num_0 then None else
      let alpha = Num.div_num k0 kf in
      let prop = List.for_all (fun (x,_) ->
          Num.eq_num (bridge_lf_coeff x txs)
                     (Num.mult_num alpha (bridge_lf_coeff x fxs))) shared in
      if not prop || not (Num.lt_num alpha num_0)
         || not (Num.is_integer_num alpha) then None else
      Some (alpha, bridge_lf_add target
                      (bridge_lf_neg (bridge_lf_scale alpha f)))
in
let bridge_cert_step th a b alpha inner =
  match inner with
  | None -> None
  | Some (v, steps, hinner, tinner, rinner, ws) ->
      let ba = mk_binop bridge_cert_sub_tm b a in
      let h0 = EQ_MP (SYM (ISPECL [b;a] INT_SUB_LE)) th in
      let zero = bridge_int_lit num_0 in
      let m = Num.minus_num alpha in
      let litm = bridge_int_lit m in
      let hsc = MP (ISPECL [litm;zero;ba] INT_LE_LMUL)
                  (CONJ (bridge_cert_pos_le m) h0) in
      let hsc = REWRITE_RULE[INT_MUL_RZERO] hsc in
      let hneg = EQ_MP (SYM (ISPECL [mk_binop bridge_int_mul_tm litm ba; zero]
                          INT_LE_NEG2)) hsc in
      let hneg = REWRITE_RULE[INT_NEG_0; INT_NEG_LMUL] hneg in
      let lhs = mk_binop bridge_int_add_tm
                  (mk_binop bridge_int_mul_tm (bridge_int_lit alpha) ba)
                  tinner in
      let hs = MP (ISPECL [lhand (concl hneg); rand (concl hneg);
                           tinner; rinner] INT_LE_ADD2)
                 (CONJ hneg hinner) in
      let hs = CONV_RULE (RAND_CONV INT_REDUCE_CONV) hs in
      Some (v, steps + 1, hs, lhs, rand (concl hs),
            Num.string_of_num alpha :: ws)
in
let rec bridge_cert_canon_search tbl depth rels target =
  let best =
    match bridge_cert_leaf_value tbl target with
    | Some v -> Some (v, (fun () -> bridge_cert_leaf_upper tbl target))
    | None -> None in
  if depth <= 0 then best else
  List.fold_left (fun acc (th,a,b,f) ->
      match bridge_cert_rel_alpha target f with
      | None -> acc
      | Some (alpha, rest) ->
          let inner = bridge_cert_canon_search tbl (depth - 1)
              (List.filter (fun (u,_,_,_) ->
                   not (aconv (concl u) (concl th))) rels) rest in
          (match inner with
           | None -> acc
           | Some (v, replay) ->
               let replay' () = bridge_cert_step th a b alpha (replay ()) in
               (match acc with
                | None -> Some (v, replay')
                | Some (v0,_) ->
                    if Num.lt_num v v0 then Some (v, replay') else acc)))
    best rels
in
let bridge_cert_replay th0 v base limbs rels all_hyps =
  let stage = ref "row" in
  let fail why =
    bridge_slice_note "REPLAY nomatch %s at %s" why !stage; None in
  try (match bridge_lf_row_of_thm th0 with
    | None -> fail "not-linear"
    | Some row0 ->
        let k = bridge_lf_coeff_in v row0 in
        if Num.eq_num k num_0 then fail "no-carrier" else
        let bn = Num.abs_num k in
        if Num.le_num bn num_1 then fail "small-carrier" else
        (match bridge_cert_carrier_kit th0 v k with
         | None -> fail "carrier"
         | Some kit ->
         (match bridge_cert_carrier_eq th0 v k row0 kit with
         | None -> fail "carrier-eq"
         | Some (ke, tform, ceq) ->
             let ltbl = bridge_cert_lit_table all_hyps in
             let rels_ns = List.filter_map bridge_cert_rel_ns rels in
             stage := "search";
             (match bridge_cert_canon_search ltbl 3 rels_ns tform with
              | None -> fail "no-bound"
              | Some (u, replay) ->
                  if not (Num.lt_num u ke) then fail "weak-bound" else begin
                  stage := "replay";
                  (match replay () with
                   | None -> fail "replay"
                   | Some (vval, steps, hb, lhs, rhs, ws) ->
                       if not (Num.lt_num vval ke) then fail "replay-weak" else
                       let target_term = bridge_lf_term tform in
                       stage := "bridge";
                       let hb =
                         if aconv lhs target_term then hb
                         else
                           let heq = prove (mk_eq (lhs, target_term),
                                            CONV_TAC INT_RING) in
                           CONV_RULE (LAND_CONV (REWR_CONV heq)) hb in
                       stage := "carrier";
                       let hb = CONV_RULE
                           (LAND_CONV (REWR_CONV (SYM ceq))) hb in
                       let kelit = bridge_int_lit ke in
                       let carrier = mk_binop bridge_int_mul_tm kelit v in
                       let zero = bridge_int_lit num_0 in
                       let one = bridge_int_lit num_1 in
                       stage := "ground";
                       let hground = prove
                           (mk_binop bridge_cert_lt_tm rhs kelit,
                            CONV_TAC INT_REDUCE_CONV) in
                       let hlt = MP (ISPECL [carrier;rhs;kelit]
                                       INT_LET_TRANS)
                                   (CONJ hb hground) in
                       let hlt = CONV_RULE
                           (RAND_CONV (REWR_CONV (GSYM INT_MUL_RID))) hlt in
                       stage := "divide";
                       let hpos = prove
                           (mk_binop bridge_cert_lt_tm zero kelit,
                            CONV_TAC INT_REDUCE_CONV) in
                       let hlt1 = EQ_MP
                           (MP (ISPECL [v;one;kelit] INT_LT_LMUL_EQ) hpos)
                           hlt in
                       let hdisc = EQ_MP (ISPECL [v;one] INT_LT_DISCRETE) hlt1 in
                       let hle0 = EQ_MP
                           (SYM (ISPECL [v;one;one] INT_LE_SUB_LADD)) hdisc in
                       let hle0 = CONV_RULE (RAND_CONV INT_REDUCE_CONV) hle0 in
                       stage := "nonneg";
                       let hnonneg =
                         match bridge_cert_lookup v ltbl with
                         | Some (Some (vv,lit,build),_) when
                             Num.eq_num vv num_0 && aconv lit zero -> build ()
                         | _ -> BRIDGE_BOUND_NONNEG v in
                       stage := "antisym";
                       let heq = EQ_MP (ISPECL [v;zero] INT_LE_ANTISYM)
                                   (CONJ hle0 hnonneg) in
                       bridge_slice_note
                         "REPLAY ok base=%s limbs=%d carrier=%s steps=%d bound=%s weights=%s"
                         (Num.string_of_num base) limbs
                         (Num.string_of_num ke) steps (Num.string_of_num vval)
                         (String.concat "," ws);
                       Some heq)
                  end))))
  with e ->
    bridge_slice_note "REPLAY fail stage=%s: %s" !stage
      (Printexc.to_string e);
    None
in
let bridge_cert_combo_eq combo =
  let scale th w =
    if Num.eq_num w num_1 then th
    else AP_TERM (mk_comb (bridge_int_mul_tm, bridge_int_lit w)) th in
  match combo with
  | [] -> None
  | (th,w)::rest ->
      (try
         Some (List.fold_left (fun acc (thj,wj) ->
             let ej = scale thj wj in
             MK_COMB (AP_TERM bridge_int_add_tm acc, ej))
           (scale th w) rest)
       with e ->
         bridge_slice_note "REPLAY combo fail: %s" (Printexc.to_string e);
         None)
in
let bridge_carry_certificate aggregates all_hyps v =
  try
    let rows = List.filter_map (fun th ->
        match bridge_lf_row_of_thm th with
        | Some f -> Some (th,f) | None -> None) aggregates in
    let carriers = List.filter (fun (_,f) ->
        not (Num.eq_num (bridge_lf_coeff_in v f) num_0)) rows in
    match carriers with
    | [(th0,row0)] ->
        (match bridge_cert_shape v row0 with
         | None -> None
         | Some (base,limbs) ->
             let tbl = List.fold_left (fun tbl th ->
                 match bridge_cert_bound th with
                 | Some (u,lo,hi) -> bridge_cert_add tbl u lo hi
                 | None -> tbl) [] all_hyps in
             let rels = List.filter_map (fun th ->
                 match concl th with
                 | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
                     (match bridge_lf_of_term a, bridge_lf_of_term b with
                      | Some x, Some y ->
                          let f = bridge_lf_add y (bridge_lf_neg x) in
                          if List.length (fst f) > 1
                          then Some (concl th, th, f, false) else None
                      | _ -> None)
                 | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
                     (match bridge_lf_of_term a, bridge_lf_of_term b with
                      | Some x, Some y ->
                          let f = bridge_lf_add y (bridge_lf_neg x) in
                          if List.length (fst f) > 1
                          then Some (concl th, th, f, true) else None
                      | _ -> None)
                 | _ -> None) all_hyps in
             let nonneg =
               try match List.assoc v tbl with
                 | (Some (_,_,th), _) -> th
                 | _ -> BRIDGE_BOUND_NONNEG v
               with Not_found -> BRIDGE_BOUND_NONNEG v in
             



             let trial (combo,row) =
               let k = bridge_lf_coeff_in v row in
               let bn = Num.abs_num k in
               if Num.le_num bn num_1 then None else
               let a = (List.filter (fun (t,_) -> not (aconv t v)) (fst row),
                        snd row) in
               let s = bridge_lf_neg a in
               let ok =
                 if Num.lt_num k num_0 then
                   (match bridge_cert_lo (fun a b -> aconv a b) 3 tbl rels s with
                    | Some(u,pr) ->
                        if Num.lt_num (Num.minus_num bn) u then Some pr else None
                    | None -> None)
                 else
                   (match bridge_cert_hi (fun a b -> aconv a b) 3 tbl rels s with
                    | Some(u,pr) ->
                        if Num.lt_num u bn then Some pr else None
                    | None -> None) in
               match ok with
               | None -> None
               | Some pr -> Some (combo, pr) in
             let rec search depth st =
               match trial st with
               | Some r -> Some r
               | None when depth = 0 -> None
               | None ->
                   let (combo,row) = st in
                   let atoms = List.filter_map (fun (t,_) ->
                       if aconv t v then None else Some t) (fst row) in
                   let others = List.filter (fun (th,_) ->
                       not (List.exists (fun u ->
                           aconv (concl u) (concl th)) (List.map fst combo))) rows in
                   let rec try_atoms = function
                     | [] -> None
                     | x::xs ->
                         let rec try_rows = function
                           | [] -> try_atoms xs
                           | (thj,rowj)::rest ->
                               (match bridge_cert_elim (combo,row) (thj,rowj) x with
                                | None -> try_rows rest
                                | Some st' ->
                                    (match search (depth - 1) st' with
                                     | Some r -> Some r
                                     | None -> try_rows rest)) in
                         try_rows others in
                   try_atoms atoms in
             (match search 2 ([th0, num_1], row0) with
              | None -> None
              | Some (combo,pr) ->
                  let eqs = List.map fst combo in
                  let prems = bridge_cert_uniq (eqs @ pr @ [nonneg]) in
                  let goal = mk_eq(v, bridge_int_lit num_0) in
                  let replay_try =
                    match bridge_cert_combo_eq combo with
                    | Some e -> bridge_cert_replay e v base limbs rels all_hyps
                    | None -> None in
                  (match replay_try with
                   | Some th ->
                       bridge_slice_note
                         "ORACLE carry-cert %s = 0 base=%s limbs=%d why=canon-row"
                         (string_of_term v) (Num.string_of_num base) limbs;
                       Some th
                   | None ->
                  let th = prove(bridge_mk_imps prems goal, INT_ARITH_TAC) in
                  let th = List.fold_left (fun acc h -> MP acc h) th prems in
                  bridge_slice_note
                    "ORACLE carry-cert %s = 0 base=%s limbs=%d premises=%d"
                    (string_of_term v) (Num.string_of_num base) limbs
                    (List.length prems);
                  Some th)))
    | _ -> None
  with e ->
    bridge_slice_note "ORACLE carry-cert %s failed: %s"
      (string_of_term v) (Printexc.to_string e);
    None
in
let bridge_aggregate_facts ?(band_only=false) aggregates all_hyps =
  




  let is_int_eq th =
    match concl th with
    | Comb(Comb(Const("=",_),a),b) -> type_of a = `:int`
    | _ -> false in
  let conjunctive th =
    match concl th with
    | Comb(Comb(Const("\\/",_),_),_) -> false
    | _ -> true in
  let side_hyps =
    List.filter
      (fun th -> conjunctive th &&
                 (not (is_int_eq th) || not (bridge_int_eq_has_carry th)))
      all_hyps in
  


  let lt_tm = `int_lt` in
  let carriers = bridge_aggregate_carriers aggregates in
  bridge_slice_note "ORACLE aggregate-carriers=%d [%s]"
    (List.length carriers)
    (String.concat "," (List.map (fun (v,_) -> string_of_term v) carriers));
  





  let aggs_mentioning v =
    List.filter (fun th ->
        match bridge_lf_row_of_thm th with
        | Some f -> List.exists (fun t -> aconv t v) (bridge_lf_vars f)
        | None -> false) aggregates in
  let premise_sets v =
    let local = aggs_mentioning v in
    if local = [] || List.length local >= List.length aggregates then
      [aggregates @ side_hyps]
    else [local @ side_hyps; aggregates @ side_hyps] in
  






  let assumed v =
    List.find_opt (fun th ->
        match concl th with
        | Comb(Comb(Const("=",_),a),b) when type_of a = `:int` ->
            aconv a v &&
            (aconv b (bridge_int_lit num_0) ||
             aconv b (bridge_int_lit num_1))
        | _ -> false) all_hyps in
  let prove_zero_lt v =
    let attempt premises =
      let th = prove(bridge_mk_imps premises
                       (mk_binop lt_tm v (bridge_int_lit num_1)),
                     INT_ARITH_TAC) in
      let th = List.fold_left (fun acc h -> MP acc h) th premises in
      let b = rand (rand v) in
      let th2 = prove(mk_imp (concl th, mk_eq(v, bridge_int_lit num_0)),
                      ASM_CASES_TAC b THEN
                      ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
                      CONV_TAC INT_REDUCE_CONV) in
      MP th2 th in
    let rec go = function
      | [] -> None
      | p :: rest ->
          (try Some (attempt p)
           with e ->
             bridge_slice_note "ORACLE agg-band %s failed (%d premises): %s"
               (string_of_term v) (List.length p) (Printexc.to_string e);
             go rest) in
    go (premise_sets v) in
  let prove_fact v k =
    let attempt premises =
      let th = prove(bridge_mk_imps premises (mk_eq(v, bridge_int_lit k)),
                     INT_ARITH_TAC) in
      List.fold_left (fun acc h -> MP acc h) th premises in
    let rec go = function
      | [] -> None
      | p :: rest -> (try Some (attempt p) with _ -> go rest) in
    go (premise_sets v) in
  List.filter_map (fun carrier ->
      let v = fst carrier in
      match assumed v with
      | Some th ->
          bridge_slice_note "ORACLE fact %s reused why=antecedent"
            (string_of_term v);
          bridge_slice_note "LEVER carry-certificate result=antecedent";
          Some th
      | None ->
      (match bridge_carry_certificate aggregates all_hyps v with
       | Some th ->
           bridge_slice_note "ORACLE fact %s = 0 why=carry-cert"
             (string_of_term v);
           bridge_slice_note "LEVER carry-certificate result=checked";
           Some th
       | None ->
      match prove_zero_lt v with
      | Some th ->
          bridge_slice_note "ORACLE fact %s = 0 why=aggregate-band"
            (string_of_term v);
          bridge_slice_note "LEVER carry-certificate result=aggregate-band";
          Some th
      | None ->
          




          if band_only then begin
            bridge_slice_note
              "LEVER carry-certificate result=undetermined reason=band-only";
            None
          end else
          (match prove_fact v num_0 with
           | Some th ->
               bridge_slice_note "ORACLE fact %s = 0 why=aggregate"
                 (string_of_term v);
               bridge_slice_note "LEVER carry-certificate result=aggregate";
               Some th
           | None ->
               (match prove_fact v num_1 with
                | Some th ->
                    bridge_slice_note "ORACLE fact %s = 1 why=aggregate"
                      (string_of_term v);
                    bridge_slice_note "LEVER carry-certificate result=aggregate";
                    Some th
                | None ->
                    bridge_slice_note "ORACLE undetermined %s why=aggregate"
                      (string_of_term v);
                    bridge_slice_note
                      "LEVER carry-certificate result=undetermined reason=relaxation";
                    None)))) carriers
in
let bridge_int_hyps asl =
  List.filter (fun (_,th) ->
      let t = concl th in
      List.exists (fun u -> match u with
          | Comb(Const("int_of_num",_),_) -> true | _ -> false)
        (find_terms (fun _ -> true) t)) asl
in
let BRIDGE_HOIST_AGG_FACTS_TAC : tactic =
  fun (asl,w) ->
    try
      let eqs = List.filter_map (fun (_,th) ->
          match bridge_lf_row_of_thm th with
          | Some f -> Some (th,f) | None -> None) asl in
      bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);
      let aggs = bridge_aggregates eqs in
      let carriers = bridge_aggregate_carriers aggs in
      




      if List.length carriers <> 1 then begin
        bridge_slice_note "HOIST skip eqs=%d aggregates=%d carriers=%d"
          (List.length eqs) (List.length aggs) (List.length carriers);
        bridge_slice_note "LEVER hoist result=skipped reason=multi-carrier";
        ALL_TAC (asl,w)
      end else
      let hyps =
        List.map (fun (_,th) -> bridge_flat_th th) (bridge_int_hyps asl) in
      


      let atoms =
        setify (List.concat
          (map (fun th -> BRIDGE_INT_ATOMS (concl th)) (aggs @ hyps))) in
      let bounds =
        List.concat (map (fun t ->
            match t with
            | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
                [BRIDGE_BOUND_BITVAL_HI t; BRIDGE_BOUND_NONNEG t]
            | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) ->
                [BRIDGE_BOUND_VAL_HI (rand (rand t)); BRIDGE_BOUND_NONNEG t]
            | _ -> []) atoms) in
      let facts = bridge_aggregate_facts ~band_only:true aggs (bounds @ hyps) in
      if facts = [] then begin
        bridge_slice_note "HOIST none eqs=%d aggregates=%d hyps=%d bounds=%d"
          (List.length eqs) (List.length aggs) (List.length hyps)
          (List.length bounds);
        bridge_slice_note "LEVER hoist result=skipped reason=no-facts";
        ALL_TAC (asl,w)
      end else begin
        bridge_slice_note "HOIST aggregates=%d hyps=%d bounds=%d facts=%d"
          (List.length aggs) (List.length hyps) (List.length bounds)
          (List.length facts);
        bridge_slice_note "LEVER hoist result=checked facts=%d"
          (List.length facts);
        EVERY (map ASSUME_TAC facts) (asl,w)
      end
    with e ->
      bridge_slice_note "HOIST failed: %s" (Printexc.to_string e);
      bridge_slice_note "LEVER hoist result=skipped reason=failed";
      ALL_TAC (asl,w)
in
let bridge_lf_is_literal (xs,_) = xs = []
in
let bridge_lf_is_atomic (xs,_) =
  List.length xs = 1 &&
  (Num.eq_num (snd (List.hd xs)) num_1 ||
   Num.eq_num (snd (List.hd xs)) (Num.minus_num num_1))
in
let bridge_lf_of_concl t =
  match t with
  | Comb(Comb(Const("int_le",_),a),b)
  | Comb(Comb(Const("int_lt",_),a),b) ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some x, Some y -> Some(x, y)
       | _ -> None)
  | _ -> None
in
let bridge_is_direct_bound th =
  match bridge_lf_of_concl (concl th) with
  | Some (x, y) ->
      (bridge_lf_is_atomic x && bridge_lf_is_literal y) ||
      (bridge_lf_is_atomic y && bridge_lf_is_literal x)
  | None -> false
in
let bridge_int_sub_tm = `(-):int->int->int`
and bridge_int_lt_tm = `(<):int->int->bool`
and bridge_int_zero_tm = `&0:int`
in
let bridge_is_val_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), _)) -> true
  | _ -> false
in
let bridge_farkas_shape_of_thm th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) -> Some (0, a, b)
  | Comb(Comb(Const("int_lt",_),a),b) -> Some (1, a, b)
  | Comb(Const("~",_), p) ->
      (match p with
       | Comb(Comb(Const("int_le",_),a),b) -> Some (2, a, b)
       | Comb(Comb(Const("int_lt",_),a),b) -> Some (3, a, b)
       | _ -> None)
  | _ -> None
in
let bridge_int_succ a = mk_binop bridge_int_add_tm a (bridge_int_lit num_1)
in
let bridge_farkas_pos_of_shape (tag, a, b) =
  if tag = 0 then mk_binop bridge_int_sub_tm b a
  else if tag = 1 then mk_binop bridge_int_sub_tm b (bridge_int_succ a)
  else if tag = 2 then mk_binop bridge_int_sub_tm a (bridge_int_succ b)
  else mk_binop bridge_int_sub_tm a b
in
let bridge_farkas_pos_thm th (tag, a, b) =
  if tag = 0 then EQ_MP (SYM (ISPECL [b;a] INT_SUB_LE)) th
  else if tag = 1 then
    let th' = EQ_MP (ISPECL [a;b] INT_LT_DISCRETE) th in
    EQ_MP (SYM (ISPECL [b; bridge_int_succ a] INT_SUB_LE)) th'
  else if tag = 2 then
    let th' = EQ_MP (ISPECL [a;b] INT_NOT_LE) th in
    let th'' = EQ_MP (ISPECL [b;a] INT_LT_DISCRETE) th' in
    EQ_MP (SYM (ISPECL [a; bridge_int_succ b] INT_SUB_LE)) th''
  else
    let th' = EQ_MP (ISPECL [a;b] INT_NOT_LT) th in
    EQ_MP (SYM (ISPECL [a;b] INT_SUB_LE)) th'
in
let bridge_pos_of_num k =
  ISPEC (mk_numeral (Num.abs_num k)) INT_POS
in
let bridge_farkas_scale_le th k pos =
  if Num.eq_num k num_1 then (th, pos)
  else
    let ktm = bridge_int_lit k in
    let prod = mk_binop bridge_int_mul_tm ktm pos in
    (MP (ISPECL [ktm;pos] INT_LE_MUL) (CONJ (bridge_pos_of_num k) th), prod)
in
let bridge_nonneg_atom_thm k atom =
  let ktm = bridge_int_lit k in
  let posatom =
    match atom with
    | Comb(Const("int_of_num",_), nm) -> ISPEC nm INT_POS
    | _ -> failwith "farkas: atom is not int_of_num" in
  let prod = mk_binop bridge_int_mul_tm ktm atom in
  (MP (ISPECL [ktm;atom] INT_LE_MUL) (CONJ (bridge_pos_of_num k) posatom), prod)
in
let bridge_add_le th1 t1 th2 t2 =
  (MP (ISPECL [t1;t2] INT_LE_ADD) (CONJ th1 th2),
   mk_binop bridge_int_add_tm t1 t2)
in
let BRIDGE_ORACLE_TAC : tactic =
  fun (asl,w) ->
    try
      let keep =
        match bridge_lf_of_term (lhand w), bridge_lf_of_term (rand w) with
        | Some l, Some r -> bridge_lf_atoms (bridge_lf_add l (bridge_lf_neg r))
        | _ -> failwith "BRIDGE_ORACLE_TAC: goal is not linear" in
      let eqs = List.filter_map (fun (th) ->
          match bridge_lf_row_of_thm th with
          | Some f -> Some(th, f) | None -> None) (map snd asl) in
      let rows = List.mapi (fun i (th,f) -> (i, [th], f)) eqs in
      let (defs, resids) = bridge_gauss_jordan keep rows in
      List.iter (fun (v,_,form) ->
          bridge_slice_note "ORACLE def %s : %s"
            (string_of_term v) (string_of_term (bridge_lf_eq form))) defs;
      let ineqs = bridge_lf_ineqs asl in
      
      let all_hyps = List.map (fun (_,th) -> bridge_flat_th th) (bridge_int_hyps asl) in
      let facts = bridge_oracle_facts defs ineqs all_hyps in
      



      bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);
      let aggregates = bridge_aggregates eqs in
      let agg_facts = bridge_aggregate_facts aggregates all_hyps in
      let facts = facts @ agg_facts in
      bridge_slice_note "ORACLE system defs=%d residual=%d facts=%d aggregates=%d"
        (List.length defs) (List.length resids) (List.length facts)
        (List.length aggregates);
      let facts' = facts in
      










      let is_int_eq th =
        match concl th with
        | Comb(Comb(Const("=",_),a),b) -> type_of a = `:int`
        | _ -> false in
      let is_disj th =
        match concl th with
        | Comb(Comb(Const("\\/",_),_),_) -> true
        | _ -> false in
      let side_hyps =
        List.filter (fun th -> not (is_int_eq th) && not (is_disj th)) all_hyps in
      

      let extra_eqs =
        List.filter (fun th -> is_int_eq th && not (bridge_int_eq_has_carry th))
          all_hyps in
      bridge_slice_note "ORACLE extra-eqs=%d [%s]" (List.length extra_eqs)
        (String.concat " | " (List.map (fun th ->
             let s = string_of_term (concl th) in
             if String.length s > 100 then String.sub s 0 100 ^ "..." else s)
           extra_eqs));
      let ants = aggregates @ facts' @ side_hyps @ extra_eqs in
      let w_eq = bridge_flat_conv w in
      let w' = rand (concl w_eq) in
      bridge_slice_note "ORACLE close ants=%d size=%d"
        (List.length ants)
        (List.fold_left (fun a th -> a + bridge_term_size (concl th)) 0 ants);
      












      let bridge_is_conj t =
        match t with Comb(Comb(Const("/\\",_),_),_) -> true | _ -> false in
      let conj_ants =
        List.filter_map (fun th ->
            let t = concl th in
            if bridge_is_conj t then Some (th, t) else None) ants in
      let neg_ants =
        List.filter_map (fun th ->
            match concl th with
            | Comb(Const("~",_),q) when bridge_is_conj q -> Some (th, q)
            | _ -> None) ants in
      let prop_closed =
        let rec first_neg pth p ns =
          match ns with
          | [] -> None
          | (nth, q) :: rest ->
              let ac =
                (try Some (CONJ_ACI_RULE (mk_eq (p, q)))
                 with Failure _ -> None) in
              (match ac with
               | None -> first_neg pth p rest
               | Some ac ->
                   let pq = EQ_MP ac pth in
                   let fth = MP (NOT_ELIM nth) pq in
                   let gth = CONTR w' fth in
                   Some (EQ_MP (SYM w_eq) gth)) in
        let rec first_pos ps =
          match ps with
          | [] -> None
          | (pth, p) :: rest ->
              (match first_neg pth p neg_ants with
               | Some closed -> Some closed
               | None -> first_pos rest) in
        first_pos conj_ants in
      match prop_closed with
      | Some closed ->
          bridge_slice_note "ORACLE close prop-refutation ants=%d"
            (List.length ants);
          ACCEPT_TAC closed (asl,w)
      | None ->
      bridge_slice_note "ORACLE close prop-nomatch ants=%d" (List.length ants);
      











      let is_zero_int t =
        match bridge_lf_num t with
        | Some k -> Num.eq_num k num_0
        | None -> false in
      let val_atom t =
        match t with
        | Comb(Const("int_of_num",_), Comb(Const("val",_), x)) -> Some x
        | _ -> None in
      let range_bounds =
        List.filter_map (fun th ->
            match concl th with
            | Comb(Comb(Const("int_le",_), a), b) when is_zero_int a ->
                (match val_atom b with Some x -> Some (x, th) | None -> None)
            | _ -> None) ants in
      



      



      let range_eqs =
        List.filter_map (fun th ->
            let t = concl th in
            if not (is_eq t) || type_of (lhand t) <> `:int` then None else
            let add_of a b swap =
              match a with
              | Comb(Comb(Const("int_add",_), u), kt) ->
                  (match val_atom u, bridge_lf_num kt with
                   | Some x, Some k when Num.lt_num num_0 k && is_zero_int b ->
                       Some (x, k, true, Some u, th, swap)
                   | _ -> None)
              | _ -> None in
            let neg_of a b swap =
              match a with
              | Comb(Const("int_neg",_), kt) ->
                  (match bridge_lf_num kt, val_atom b with
                   | Some k, Some x when Num.lt_num num_0 k ->
                       Some (x, k, false, None, th, swap)
                   | _ -> None)
              | _ -> None in
            let cands =
              [add_of (lhand t) (rand t) false;
               add_of (rand t) (lhand t) true;
               neg_of (lhand t) (rand t) true;
               neg_of (rand t) (lhand t) false] in
            List.fold_left
              (fun acc c -> match acc with Some _ -> acc | None -> c)
              None cands) ants in
      let range_closed =
        let refute bth k is_add uopt th swap =
          let k_tm = bridge_int_lit k and z = bridge_int_lit num_0 in
          let raw = if swap then SYM th else th in
          let eth =
            if is_add then
              (match uopt with
               | Some u ->
                   let h1 =
                     EQ_MP (SYM (ISPECL [u; z; k_tm] INT_EQ_SUB_LADD)) raw in
                   REWRITE_RULE [INT_SUB_LZERO] h1
               | None -> failwith "BRIDGE_ORACLE_TAC: add shape without atom")
            else raw in
          let negk = mk_comb (bridge_int_neg_tm, k_tm) in
          let hb = REWRITE_RULE [eth] bth in
          let hneg =
            EQT_ELIM (INT_REDUCE_CONV
              (mk_binop `(<):int->int->bool` negk z)) in
          


          let fth =
            MP (NOT_ELIM (ISPECL [z; negk] INT_LET_ANTISYM))
               (CONJ hb hneg) in
          EQ_MP (SYM w_eq) (CONTR w' fth) in
        let rec go bs =
          match bs with
          | [] -> None
          | (x, bth) :: rest ->
              (match List.find_opt
                       (fun (x',_,_,_,_,_) -> aconv x x') range_eqs with
               | Some (_, k, is_add, uopt, th, swap) ->
                   Some (refute bth k is_add uopt th swap)
               | None -> go rest) in
        go range_bounds in
      match range_closed with
      | Some closed ->
          bridge_slice_note "ORACLE close range-refutation ants=%d"
            (List.length ants);
          ACCEPT_TAC closed (asl,w)
      | None ->
      bridge_slice_note "ORACLE close range-nomatch ants=%d" (List.length ants);
      


















      let order_closed () =
        

        let normalise th =
          match concl th with
          | Comb(Comb(Const("int_le",_),a),b) ->
              Some (a, b, true, (fun () -> th))
          | Comb(Comb(Const("int_lt",_),a),b) ->
              Some (a, b, false, (fun () -> th))
          | Comb(Const("~",_), p) ->
              (match p with
               | Comb(Comb(Const("int_le",_),a),b) ->
                   Some (b, a, false,
                         (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LE) th))
               | Comb(Comb(Const("int_lt",_),a),b) ->
                   Some (b, a, true,
                         (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LT) th))
               | _ -> None)
          | _ -> None in
        let ords = List.filter_map normalise ants in
        let le_ants = List.filter (fun (_,_,l,_) -> l) ords
        and lt_ants = List.filter (fun (_,_,l,_) -> not l) ords in
        let close mk mg x y lemma =
          let lth = mk () and gth = mg () in
          let fth =
            MP (NOT_ELIM (ISPECL [x;y] lemma)) (CONJ lth gth) in
          EQ_MP (SYM w_eq) (CONTR w' fth) in
        let swapped_in hay (x, y) =
          List.find_opt (fun (a, b, _, _) -> aconv a y && aconv b x) hay in
        let rec le_first = function
          | [] -> None
          | (x, y, _, mk) :: rest ->
              (match swapped_in lt_ants (x, y) with
               | Some (_, _, _, mg) ->
                   Some (close mk mg x y INT_LET_ANTISYM)
               | None -> le_first rest) in
        match le_first le_ants with
        | Some closed -> Some closed
        | None ->
            let rec lt_first = function
              | [] -> None
              | (x, y, _, mk) :: rest ->
                  (match swapped_in lt_ants (x, y) with
                   | Some (_, _, _, mg) ->
                       Some (close mk mg x y INT_LT_ANTISYM)
                   | None -> lt_first rest) in
            lt_first lt_ants in
      

























      let bridge_lf_sorted (xs,c) =
        let tagged = List.map (fun (t,k) -> (string_of_term t, t, k)) xs in
        let tagged = List.sort (fun (a,_,_) (b,_,_) -> compare a b) tagged in
        (List.map (fun (_,t,k) -> (t,k)) tagged, c) in
      let rec bridge_ac_norm tm =
        if type_of tm = `:int` then
          (match bridge_lf_of_term tm with
           | Some lf -> bridge_lf_term (bridge_lf_sorted lf)
           | None -> tm)
        else if is_comb tm then
          mk_comb(bridge_ac_norm (rator tm), bridge_ac_norm (rand tm))
        else if is_abs tm then
          mk_abs(fst (dest_abs tm), bridge_ac_norm (snd (dest_abs tm)))
        else tm in
      let rec bridge_ac_norm_conv tm =
        if type_of tm = `:int` then INT_POLY_CONV tm
        else if is_comb tm then
          MK_COMB(bridge_ac_norm_conv (rator tm), bridge_ac_norm_conv (rand tm))
        else if is_abs tm then
          ABS (fst (dest_abs tm)) (bridge_ac_norm_conv (snd (dest_abs tm)))
        else REFL tm in
      let rec bridge_top_head t = if is_comb t then bridge_top_head (rator t) else t in
      let prop_neg_ants =
        List.filter_map (fun th ->
            match concl th with
            | Comb(Const("~",_), q) -> Some (th, q)
            | _ -> None) ants in
      let prop_pos_ants = List.map (fun th -> (th, concl th)) ants in
      let literal_closed () =
        let rec go = function
          | [] -> None
          | (nth, q) :: rest ->
              (match List.find_opt (fun (_, p) -> aconv p q) prop_pos_ants with
               | None -> go rest
               | Some (pth, _) ->
                   bridge_slice_note "ORACLE close prop-kind=literal ants=%d"
                     (List.length ants);
                   Some (EQ_MP (SYM w_eq) (CONTR w' (MP (NOT_ELIM nth) pth)))) in
        go prop_neg_ants in
      let ac_closed () =
        if prop_neg_ants = [] then None else
        let neg_heads = List.map (fun (_, q) -> bridge_top_head q) prop_neg_ants in
        let positives =
          List.filter_map (fun (th, p) ->
              if List.exists (aconv (bridge_top_head p)) neg_heads
              then Some (th, p, bridge_ac_norm p) else None) prop_pos_ants in
        let rec go = function
          | [] -> None
          | (nth, q) :: rest ->
              let qn = bridge_ac_norm q in
              let rec pick = function
                | [] -> go rest
                | (pth, p, pn) :: ps ->
                    if aconv pn qn && aconv (bridge_top_head p) (bridge_top_head q)
                    then
                      (try
                         let pq = CONV_RULE bridge_ac_norm_conv pth
                         and nq = NOT_ELIM (CONV_RULE bridge_ac_norm_conv nth) in
                         (match concl nq with
                          | Comb(Comb(Const("==>",_), qc), _)
                            when aconv qc (concl pq) ->
                              bridge_slice_note
                                "ORACLE close prop-kind=ac ants=%d"
                                (List.length ants);
                              Some (EQ_MP (SYM w_eq) (CONTR w' (MP nq pq)))
                          | _ -> go rest)
                       with e ->
                         bridge_slice_note "ORACLE close ac-conv failed: %s"
                           (Printexc.to_string e);
                         go rest)
                    else pick ps in
              pick positives in
        go prop_neg_ants in
      















      let linear_certificate () =
        let int_goal =
          try is_eq w && type_of (lhand w) = `:int` with _ -> false in
        if not int_goal then None else
        let key_lf (xs,c) =
          let tagged = List.map (fun (t,k) -> (string_of_term t, k)) xs in
          (List.sort (fun (a,_) (b,_) -> compare a b) tagged, c) in
        let rec k_same xs ys =
          match xs, ys with
          | [], [] -> true
          | (a,k) :: xs', (b,j) :: ys' ->
              a = b && Num.eq_num k j && k_same xs' ys'
          | _ -> false in
        let k_equal (fs,fc) (gs,gc) = Num.eq_num fc gc && k_same fs gs in
        let rec k_merge xs ys =
          match xs, ys with
          | [], z -> z
          | z, [] -> z
          | (a,k) :: xs', (b,j) :: ys' ->
              if a = b then
                (let k' = Num.add_num k j in
                 if Num.eq_num k' num_0 then k_merge xs' ys'
                 else (a,k') :: k_merge xs' ys')
              else if compare a b < 0 then (a,k) :: k_merge xs' ys
              else (b,j) :: k_merge xs ys' in
        let k_add (fs,fc) (gs,gc) = (k_merge fs gs, Num.add_num fc gc) in
        let k_scale k (fs,fc) =
          if Num.eq_num k num_0 then ([], num_0)
          else (List.map (fun (a,j) -> (a, Num.mult_num k j)) fs,
                Num.mult_num k fc) in
        let k_at (fs,c) = function
          | None -> c
          | Some a -> (try List.assoc a fs with Not_found -> num_0) in
        let k_zero (fs,c) = fs = [] && Num.eq_num c num_0 in
        let k_int k = Num.eq_num k (Num.floor_num k) in
        let k_keys f = List.map fst (fst f) in
        let goal_key =
          match bridge_lf_of_term (lhand w), bridge_lf_of_term (rand w) with
          | Some a, Some b -> key_lf (bridge_lf_add a (bridge_lf_neg b))
          | _ -> failwith "BRIDGE_ORACLE_TAC: goal is not linear" in
        let gkeys = k_keys goal_key in
        let rows =
          List.filter_map (fun th ->
              match bridge_lf_row_of_thm th with
              | Some f -> let f' = key_lf f in
                          if k_zero f' then None else Some (th, f')
              | None -> None) ants in
        
        let index_in_ants th =
          let rec go i = function
            | [] -> -1
            | u :: rest -> if u == th then i else go (i + 1) rest in
          go 0 ants in
        




        let pair_viable f1 f2 =
          let k1s = k_keys f1 and k2s = k_keys f2 in
          List.for_all (fun a -> List.mem a gkeys || List.mem a k2s) k1s &&
          List.for_all (fun a -> List.mem a gkeys || List.mem a k1s) k2s &&
          List.for_all (fun a -> List.mem a k1s || List.mem a k2s) gkeys in
        let solve_one f h =
          match fst f with
          | [] -> None
          | (a, k0) :: _ ->
              let k = Num.div_num (k_at h (Some a)) k0 in
              if Num.eq_num k num_0 || not (k_int k) then None
              else if k_equal (k_scale k f) h then Some k else None in
        



        let solve_two f1 f2 h =
          if not (pair_viable f1 f2) then None else
          let coords =
            List.map (fun (a,_) -> Some a) (fst f1) @
            List.map (fun (a,_) -> Some a) (fst f2) @ [None] in
          let rec anchor = function
            | [] -> None
            | c :: rest ->
                let a1 = k_at f1 c and b1 = k_at f2 c in
                if Num.eq_num a1 num_0 && Num.eq_num b1 num_0 then anchor rest
                else Some (c, a1, b1) in
          match anchor coords with
          | None -> None
          | Some (c, a1, b1) ->
              let h1 = k_at h c in
              let rec try_second = function
                | [] -> None
                | d :: ds ->
                    let a2 = k_at f1 d and b2 = k_at f2 d and h2 = k_at h d in
                    let det = Num.sub_num (Num.mult_num a1 b2)
                                            (Num.mult_num a2 b1) in
                    if Num.eq_num det num_0 then try_second ds else
                    let k1 = Num.div_num
                               (Num.sub_num (Num.mult_num h1 b2)
                                            (Num.mult_num h2 b1)) det
                    and k2 = Num.div_num
                               (Num.sub_num (Num.mult_num a1 h2)
                                            (Num.mult_num a2 h1)) det in
                    if not (k_int k1) || not (k_int k2) then None
                    else if k_equal
                              (k_add (k_scale k1 f1) (k_scale k2 f2)) h
                    then Some (k1, k2) else None in
              try_second coords in
        let rec first_one = function
          | [] -> None
          | (th, f) :: rest ->
              (match solve_one f goal_key with
               | Some k -> Some [(th, k)]
               | None -> first_one rest) in
        let rec first_two = function
          | [] -> None
          | (th, f) :: rest ->
              let rec inner = function
                | [] -> first_two rest
                | (u, fu) :: us ->
                    (match solve_two f fu goal_key with
                     | Some (k1, k2) -> Some [(th, k1); (u, k2)]
                     | None -> inner us) in
              (match inner rest with
               | Some ws -> Some ws
               | None -> first_two rest) in
        let greedy () =
          let rec step acc res avail depth =
            if k_zero res then Some (List.rev acc)
            else if depth <= 0 then None
            else
              let rec exact = function
                | [] -> None
                | (th, f) :: rest ->
                    (match solve_one f res with
                     | Some k -> Some [(th, k)]
                     | None -> exact rest) in
              (match exact avail with
               | Some ws -> Some (List.rev_append acc ws)
               | None ->
                   (match fst res with
                    | [] -> None
                    | (a, ka) :: _ ->
                        let rec pick = function
                          | [] -> None
                          | (th, f) :: rest ->
                              let k0 = k_at f (Some a) in
                              if Num.eq_num k0 num_0 then pick rest else
                              let k = Num.div_num ka k0 in
                              if not (k_int k) || Num.eq_num k num_0
                              then pick rest else
                              let res' = k_add res (k_scale (Num.minus_num k) f) in
                              if List.length (fst res') < List.length (fst res)
                              then Some (th, k, res') else pick rest in
                        (match pick avail with
                         | None -> None
                         | Some (th, k, res') ->
                             step ((th, k) :: acc) res'
                               (List.filter
                                  (fun (u,_) -> not (aconv (concl u) (concl th)))
                                  avail)
                               (depth - 1)))) in
          step [] goal_key rows 6 in
        














        let search () =
          let rec step acc res avail depth =
            if k_zero res then Some (List.rev acc)
            else if depth <= 0 then None
            else
              (match fst res with
               | [] -> None
               | (a, ka) :: _ ->
                   let rec try_rows = function
                     | [] -> None
                     | (th, f) :: rest ->
                         let k0 = k_at f (Some a) in
                         if Num.eq_num k0 num_0 then try_rows rest else
                         let k = Num.div_num ka k0 in
                         if not (k_int k) || Num.eq_num k num_0
                         then try_rows rest else
                         let res' = k_add res (k_scale (Num.minus_num k) f) in
                         let avail' =
                           List.filter
                             (fun (u,_) -> not (aconv (concl u) (concl th)))
                             avail in
                         (match step ((th, k) :: acc) res' avail' (depth - 1) with
                          | Some ws -> Some ws
                          | None -> try_rows rest) in
                   try_rows avail) in
          step [] goal_key rows 6 in
        let cert =
          match first_one rows with
          | Some ws -> Some ws
          | None ->
              (match first_two rows with
               | Some ws -> Some ws
               | None ->
                   (match greedy () with
                    | Some ws -> Some ws
                    | None -> search ())) in
        match cert with
        | None -> None
        | Some weights ->
            let weights =
              List.filter (fun (_, k) -> not (Num.eq_num k num_0)) weights in
            let scaled =
              List.map (fun (th, k) -> (k, bridge_flat_th th)) weights in
            (try
               (match scaled with
                | [] -> None
                | (w0, fth0) :: frest ->
                    let folded =
                      List.fold_left (fun acc (w, th) ->
                          bridge_eq_add acc (bridge_eq_scale th w))
                        (bridge_eq_scale fth0 w0) frest in
                    let sub = `(-):int->int->int` in
                    let l = lhand (concl folded) and r = rand (concl folded) in
                    let lw = lhand w and rw = rand w in
                    let p_fold = INT_POLY_CONV (mk_binop sub l r)
                    and p_goal = INT_POLY_CONV (mk_binop sub lw rw) in
                    if not (aconv (rand (concl p_fold)) (rand (concl p_goal)))
                    then None else
                    let same_diff = TRANS p_goal (SYM p_fold) in
                    let lr_zero =
                      TRANS (AP_THM (AP_TERM sub folded) r)
                        (ISPEC r INT_SUB_REFL) in
                    let zero_th = TRANS same_diff lr_zero in
                    let eq_rule =
                      REWRITE_RULE [INT_ADD_LID]
                        (ISPECL [lw; rw; bridge_int_lit num_0]
                           INT_EQ_SUB_RADD) in
                    bridge_slice_note
                      "ORACLE close linear-cert premises=%d weights=[%s] ants=%d"
                      (List.length weights)
                      (String.concat ","
                         (List.map (fun (th, k) ->
                              Printf.sprintf "#%d:%s" (index_in_ants th)
                                (Num.string_of_num k)) weights))
                      (List.length ants);
                    Some (EQ_MP eq_rule zero_th))
             with e ->
               bridge_slice_note "ORACLE close linear-cert failed: %s"
                 (Printexc.to_string e);
               None) in
      





      let slim =
        aggregates @ facts' @
        List.filter (fun th -> not (bridge_is_direct_bound th)) side_hyps @
        extra_eqs in
      


      let farkas_closed () =
        try
          let facts =
            List.filter_map (fun (th) ->
                match bridge_farkas_shape_of_thm th with
                | None -> None
                | Some shape ->
                    let pos = bridge_farkas_pos_of_shape shape in
                    (match bridge_lf_of_term pos with
                     | Some lf -> Some (th, shape, pos, lf)
                     | None -> None))
              ants in
          let nf = List.length facts in
          if nf = 0 then None else
          let arr = Array.of_list facts in
          

          let cancel r =
            let rec go acc = function
              | [] -> Some (List.rev acc)
              | (a,k) :: rest ->
                  if (bridge_is_val_atom a || bridge_is_bitval_atom a) &&
                     Num.le_num k num_0 &&
                     Num.eq_num k (Num.floor_num k)
                  then go ((a, Num.minus_num k) :: acc) rest
                  else None in
            (match go [] (fst r) with
             | Some ms -> Some (snd r, ms)
             | None -> None) in
          let combine idxs ks =
            let r = List.fold_left2 (fun acc i k ->
                let (_,_,_,lf) = arr.(i) in
                bridge_lf_add acc (bridge_lf_scale (Num.num_of_int k) lf))
                ([], num_0) idxs ks in
            cancel r in
          let rec idx_subsets k = function
            | _ when k = 0 -> [[]]
            | [] -> []
            | i :: rest ->
                List.map (fun c -> i :: c) (idx_subsets (k-1) rest) @
                idx_subsets k rest in
          let rec bridge_iota n =
            if n <= 0 then [] else bridge_iota (n-1) @ [n-1] in
          let all_subsets =
            List.concat
              (List.map (fun k -> idx_subsets k (bridge_iota nf)) [1;2;3]) in
          let result = ref None in
          let try_support idxs ks =
            match combine idxs ks with
            | Some (c, ms) when Num.lt_num c num_0 ->
                result := Some (idxs, ks, c, ms)
            | _ -> () in
          
          List.iter (fun idxs ->
              if !result = None then
                try_support idxs (List.map (fun _ -> 1) idxs)) all_subsets;
          
          (if !result = None then begin
             let budget = ref 0 in
             let rec products s =
               if s = 0 then [[]]
               else List.concat (List.map (fun k ->
                     List.map (fun c -> k :: c) (products (s-1))) [1;2;3]) in
             List.iter (fun idxs ->
                 let s = List.length idxs in
                 List.iter (fun ks ->
                     if !result = None && !budget < 300 then begin
                       incr budget; try_support idxs ks end)
                   (products s)) all_subsets
           end);
          match !result with
          | None -> None
          | Some (idxs, ks, c, ms) ->
              let stage = ref "start" in
              (try
                 let parts = ref [] in
                 List.iter2 (fun i k ->
                     stage := Printf.sprintf "pos%d" i;
                     let (th, shape, pos, _) = arr.(i) in
                     let h0 = bridge_farkas_pos_thm th shape in
                     stage := Printf.sprintf "scale%d" i;
                     parts := bridge_farkas_scale_le h0 (Num.num_of_int k) pos
                              :: !parts)
                   idxs ks;
                 List.iter (fun (a,m) ->
                     stage := "nonneg";
                     parts := bridge_nonneg_atom_thm m a :: !parts) ms;
                 (match !parts with
                  | [] -> None
                  | (h0,t0) :: rest ->
                      stage := "add";
                      let (hsum, sum) =
                        List.fold_left (fun (h,t) (h',t') ->
                            bridge_add_le h t h' t') (h0,t0) rest in
                      stage := "ring";
                      let lit = bridge_int_lit c in
                      let hid = prove(mk_eq(sum, lit), CONV_TAC INT_RING) in
                      stage := "ground";
                      let hlt =
                        prove(mk_binop bridge_int_lt_tm lit bridge_int_zero_tm,
                              INT_ARITH_TAC) in
                      stage := "rewrite";
                      let hneg = REWRITE_RULE [SYM hid] hlt in
                      stage := "close";
                      let fth =
                        MP (NOT_ELIM
                              (ISPECL [bridge_int_zero_tm; sum] INT_LET_ANTISYM))
                           (CONJ hsum hneg) in
                      bridge_slice_note
                        "ORACLE close farkas support=%d const=%s"
                        (List.length idxs) (Num.string_of_num c);
                      Some (EQ_MP (SYM w_eq) (CONTR w' fth)))
               with e ->
                 bridge_slice_note
                   "ORACLE close farkas-build failed stage=%s support=[%s]: %s"
                   !stage (String.concat "," (List.map string_of_int idxs))
                   (Printexc.to_string e);
                 None)
        with e ->
          bridge_slice_note "ORACLE close farkas-error: %s"
            (Printexc.to_string e);
          None in
      let slim_closed =
        match literal_closed () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close literal-nomatch ants=%d"
          (List.length ants);
        match ac_closed () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close ac-nomatch ants=%d" (List.length ants);
        match order_closed () with
        | Some closed ->
            bridge_slice_note "ORACLE close order-refutation ants=%d"
              (List.length ants);
            Some closed
        | None ->
        bridge_slice_note "ORACLE close order-nomatch ants=%d"
          (List.length ants);
        match linear_certificate () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close linear-nomatch ants=%d" (List.length ants);
        match farkas_closed () with
        | Some closed -> Some closed
        | None ->
        bridge_slice_note "ORACLE close farkas-nomatch ants=%d" (List.length ants);
        if List.length slim < List.length ants then
          (try
             let th = prove(bridge_mk_imps slim w', INT_ARITH_TAC) in
             bridge_slice_note "ORACLE close slim ok ants=%d (full %d)"
               (List.length slim) (List.length ants);
             Some (EQ_MP (SYM w_eq)
                     (List.fold_left (fun acc h -> MP acc h) th slim))
           with _ ->
             bridge_slice_note "ORACLE close slim failed ants=%d (full %d)"
               (List.length slim) (List.length ants);
             None)
        else None in
      match slim_closed with
      | Some closed -> ACCEPT_TAC closed (asl,w)
      | None ->
      let th = prove(bridge_mk_imps ants w', INT_ARITH_TAC) in
      let closed = List.fold_left (fun acc h -> MP acc h) th ants in
      let closed = EQ_MP (SYM w_eq) closed in
      bridge_slice_note "ORACLE close ok";
      ACCEPT_TAC closed (asl,w)
    with e ->
      bridge_slice_note "ORACLE close failed: %s" (Printexc.to_string e);
      raise e
in
let bridge_is_int_disj th =
  match concl th with
  | Comb(Comb(Const("\\/",_),a),b) ->
      let has_int t = List.exists (fun u -> match u with
          | Comb(Const("int_of_num",_),_) -> true | _ -> false)
          (find_terms (fun _ -> true) t) in
      has_int a && has_int b
  | _ -> false
in
let rec BRIDGE_SPLIT_INT_DISJ_TAC (asl,w) =
  match List.find_opt (fun (_,th) -> bridge_is_int_disj th) asl with
  | None -> ALL_TAC (asl,w)
  | Some (_,th) -> (DISJ_CASES_TAC th THEN BRIDGE_SPLIT_INT_DISJ_TAC) (asl,w)
in
let BRIDGE_ALGEBRA_TAC : tactic =
  let str t =
    let s = string_of_term t in
    if String.length s > 4000 then String.sub s 0 4000 ^ "..." else s in
  let at stage (t:tactic) : tactic =
    fun g ->
      try t g
      with e ->
        let (asl,w) = g in
        bridge_slice_note "ALG_FAIL stage=%s goal=%s" stage (str w);
        List.iteri (fun i (_,th) ->
          bridge_slice_note "ALG_HYP %d %s" (i + 1) (str (concl th))) asl;
        raise e in
  fun g ->
    (at "canon-zero" BRIDGE_CANON_ZERO_SELECT_TAC THEN
     at "normalise" BRIDGE_ALG_NORM_TAC THEN
     at "hoist-facts" BRIDGE_HOIST_AGG_FACTS_TAC THEN
     at "split-conditions" BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     at "renormalise" BRIDGE_ALG_NORM_TAC THEN
     at "zero-fold" BRIDGE_ZERO_FOLD_TAC THEN
     at "decide-bitvals" BRIDGE_DECIDE_BITVALS_TAC THEN
     at "bounds" BRIDGE_ATOM_BOUNDS_TAC THEN
     at "reduce" BRIDGE_INT_REDUCE_TAC THEN
     at "mask-split" BRIDGE_AND_MASK_FACTS_TAC THEN
     at "split-disj" BRIDGE_SPLIT_INT_DISJ_TAC THEN
     at "oracle" BRIDGE_ORACLE_TAC) g
in
let BRIDGE_FINISH_KEEP_ALG_TAC expand : tactic =
  fun g ->
    (BRIDGE_CANON_ZERO_SELECT_TAC THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
     BRIDGE_HOIST_AGG_FACTS_TAC THEN
     BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     BRIDGE_ZERO_TEST_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV THEN
     BRIDGE_ALGEBRA_TAC) g
in
let BRIDGE_REWRITE_MODULUS pth : tactic =
  RULE_ASSUM_TAC(REWRITE_RULE[pth]) THEN REWRITE_TAC[pth]
in
let ref_sub = new_definition
 `ref_sub (pw:W word) (x:W word) (y:W word) =
    let d = word_sub x y in
    if word_ult x y then word_add d pw else d`
in
let MOD_ADD_SELF = prove
 (`!a p:num. (a + p) MOD p = a MOD p`,
  REPEAT GEN_TAC THEN MATCH_MP_TAC MOD_EQ THEN
  EXISTS_TAC `1` THEN REWRITE_TAC[MULT_CLAUSES])
in
let SUB_REARRANGE = prove
 (`!m n p:num. n <= p ==> (m + p) - n = m + (p - n)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_ARITH_TAC)
in
let REF_SUB_KEEP = prove
 (`!a b p:num. b <= a /\ a < p ==> a - b = (a + p - b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + p - b) = (a - b) + p` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[MOD_ADD_SELF] THEN
  CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC)
in
let REF_SUB_BORROW = prove
 (`!a b p t s:num.
     a < b /\ b < p /\ p < t /\ s = a + (t - b)
     ==> (s + p) MOD t = (a + p - b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(s + p) = (a + p - b) + t` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[MOD_ADD_SELF] THEN
  SUBGOAL_THEN `(a + p - b) < p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(a + p - b) < t` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_SIMP_TAC[MOD_LT])
in
let SUB_REF_VAL = prove
 (`!(pw:W word) (x:W word) (y:W word).
       0 < val pw /\ val x < val pw /\ val y < val pw
       ==> val(ref_sub pw x y) = (val x + val pw - val y) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `val(pw:W word) < 2 EXP dimindex(:W) /\
    val(x:W word) < 2 EXP dimindex(:W) /\
    val(y:W word) < 2 EXP dimindex(:W)`
    STRIP_ASSUME_TAC THENL [REWRITE_TAC[VAL_BOUND]; ALL_TAC] THEN
  REWRITE_TAC[ref_sub; LET_DEF; LET_END_DEF] THEN BETA_TAC THEN
  REWRITE_TAC[WORD_ULT] THEN
  ASM_CASES_TAC `val(x:W word) < val(y:W word)` THENL
   [ SUBGOAL_THEN `~(val(y:W word) <= val(x:W word))` ASSUME_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[VAL_WORD_ADD] THEN
     MATCH_MP_TAC REF_SUB_BORROW THEN REPEAT CONJ_TAC THENL
      [ ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[];
        ASM_SIMP_TAC[VAL_WORD_SUB_CASES] ];
     SUBGOAL_THEN `val(y:W word) <= val(x:W word)` ASSUME_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_SIMP_TAC[VAL_WORD_SUB_CASES] THEN
     MATCH_MP_TAC REF_SUB_KEEP THEN ASM_REWRITE_TAC[]])
in
let SUB_REF_VAL_WORD = prove
 (`!p (x:W word) (y:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x < p /\ val y < p
       ==> val(ref_sub (word p : W word) x y) = (val x + p - val y) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`; `(y:W word)`] SUB_REF_VAL))) THEN
  ASM_REWRITE_TAC[])
in
let SUB_INT_REM_MOD = prove
 (`!p m n:num. 0 < p /\ m < p /\ n < p
    ==> ((&m:int) - &n) rem &p = &((m + p - n) MOD p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `m < n` THENL
   [ ASM_SIMP_TAC[SUB_REM_LT] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
     ASM_SIMP_TAC[SUB_REARRANGE] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC;
     ASM_SIMP_TAC[SUB_REM_GE] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
     SUBGOAL_THEN `m + p - n = (m - n) + p` SUBST1_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     REWRITE_TAC[MOD_ADD_SELF] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC])
in
let rec BRIDGE_STRIP_NUMERAL tm =
  match tm with
  | Comb(Const("NUMERAL",_),x) -> BRIDGE_STRIP_NUMERAL x
  | _ -> tm
in
let rec BRIDGE_TERM_EQ (s:term) (t:term) =
  let s = BRIDGE_STRIP_NUMERAL s and t = BRIDGE_STRIP_NUMERAL t in
  aconv s t ||
  (try dest_numeral s = dest_numeral t with Failure _ -> false) ||
  (is_comb s && is_comb t &&
   BRIDGE_TERM_EQ (rator s) (rator t) && BRIDGE_TERM_EQ (rand s) (rand t))
in
let BRIDGE_FIND_BOUND tag rel p tm asl =
  let pat = mk_comb(mk_comb(rel, tm), p) in
  let th =
    try snd(List.find (fun (_,th) -> BRIDGE_TERM_EQ (concl th) pat) asl)
    with Not_found ->
      failwith (tag^": missing hypothesis "^(string_of_term pat)) in
  let ph = rand (concl th) in
  let eqs =
    if aconv ph p then [] else [prove(mk_eq(p, ph), REWRITE_TAC[NUMERAL])] in
  (th, ph, eqs)
in
let BRIDGE_BOUND_HYP tag p tm asl =
  BRIDGE_FIND_BOUND tag `(<):num->num->bool` p tm asl
in
let BRIDGE_REF_SIDES tag p (lem:thm) : thm * thm =
  let ants = conjuncts (lhand (concl lem)) in
  if List.length ants < 2 then
    failwith (tag^": unexpected ref-lemma shape");
  let pos = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
  let width = prove(List.nth ants 1,
    CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
             RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
  (pos,width)
in
let bridge_sub_ref_core tag finish expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (_,rhs) = dest_eq w in
    let (diff,pt) = dest_binop `(rem):int->int->int` rhs in
    let (mt,nt) = dest_binop `(-):int->int->int` diff in
    let m = rand mt and n = rand nt and p0 = rand pt in
    let (hm,pm,eqm) = BRIDGE_BOUND_HYP tag p0 m asl
    and (hn,pn,eqn) = BRIDGE_BOUND_HYP tag p0 n asl in
    if not (aconv pm pn) then
      failwith (tag^": bounds use different moduli");
    let p = pm in
    let lem = SPECL [p; m; n] SUB_INT_REM_MOD in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 3 then
      failwith (tag^": unexpected spec-lemma shape");
    let zpos = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let sth = MP lem (end_itlist CONJ [zpos; hm; hn]) in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS m in
    let (yw,thy) = BRIDGE_WORD_OF_DIGITS n in
    let (lhs,_) = dest_eq w in
    let wv = rand lhs in
    let (_,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem2 = SPECL [p; xw; yw] (INST_TYPE [wt,`:W`] SUB_REF_VAL_WORD) in
    let (a0,a1) = BRIDGE_REF_SIDES tag p lem2 in
    let hx = REWRITE_RULE[GSYM thx] hm and hy = REWRITE_RULE[GSYM thy] hn in
    let rth = MP lem2 (end_itlist CONJ [a0; a1; hx; hy]) in
    let rth = SYM (REWRITE_RULE[thx; thy] rth) in
    (REWRITE_TAC(eqm @ eqn) THEN
     ASM_REWRITE_TAC[sth; INT_OF_NUM_EQ; rth; SYM thw; ref_sub;
                     LET_DEF; LET_END_DEF] THEN
     finish expand) (asl,w))
in
let EXP64_SUC = prove
 (`!n:num. 2 EXP (64 * SUC n) = 2 EXP 64 * 2 EXP (64 * n)`,
  GEN_TAC THEN SUBGOAL_THEN `64 * SUC n = 64 * n + 64` SUBST1_TAC THENL
   [ARITH_TAC; ALL_TAC] THEN REWRITE_TAC[EXP_ADD] THEN ARITH_TAC)
in
let CARRY_CHAIN_SUB_STEP = prove
 (`!(b:bool) (c:bool) (cf:bool) (x:int64) (y:int64) (s:int64)
    (xs:int64 list) (ys:int64 list) (ss:int64 list).
      val x + 2 EXP 64 * bitval c = val y + bitval b + val s /\
      bignum_of_wordlist xs + 2 EXP (64 * LENGTH xs) * bitval cf =
        bignum_of_wordlist ys + bignum_of_wordlist ss + bitval c
      ==> bignum_of_wordlist (CONS x xs) +
            2 EXP (64 * LENGTH (CONS x xs)) * bitval cf =
          bignum_of_wordlist (CONS y ys) +
            bignum_of_wordlist (CONS s ss) + bitval b`,
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP64_SUC] THEN
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC)
in
let CARRY_CHAIN_SUB_BASE = prove
 (`!(c:bool) (cf:bool).
      c = cf
      ==> bignum_of_wordlist ([]:int64 list) +
            2 EXP (64 * LENGTH ([]:int64 list)) * bitval cf =
          bignum_of_wordlist ([]:int64 list) +
            bignum_of_wordlist ([]:int64 list) + bitval c`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_REWRITE_TAC[])
in
let SUB_FLAG_ARITH = prove
 (`!A B S E:num (cf:bool).
      A + E * bitval cf = B + S /\ S < E ==> (cf <=> A < B)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `cf:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC)
in
let SUB_CHAIN_FLAG = prove
 (`!(xs:int64 list) (ys:int64 list) (ss:int64 list) (cf:bool).
      bignum_of_wordlist xs + 2 EXP (64 * LENGTH xs) * bitval cf =
        bignum_of_wordlist ys + bignum_of_wordlist ss /\
      LENGTH ss = LENGTH xs /\
      bignum_of_wordlist ss < 2 EXP (64 * LENGTH xs)
      ==> (cf <=> bignum_of_wordlist xs < bignum_of_wordlist ys)`,
  REPEAT STRIP_TAC THEN
  MATCH_MP_TAC (ISPECL [`bignum_of_wordlist (xs:int64 list)`;
                        `bignum_of_wordlist (ys:int64 list)`;
                        `bignum_of_wordlist (ss:int64 list)`;
                        `2 EXP (64 * LENGTH (xs:int64 list))`] SUB_FLAG_ARITH) THEN
  ASM_REWRITE_TAC[])
in
let BIGNUM_BOUND = prove
 (`!l:int64 list k. LENGTH l = k ==> bignum_of_wordlist l < 2 EXP (64 * k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPEC `l:int64 list` BIGNUM_OF_WORDLIST_BOUND_LENGTH) THEN
  ASM_REWRITE_TAC[])
in
let SBC_ACC_NUM_0 = prove
 (`!(x:int64) (y:int64) (z:int64) (c:bool).
      --(&2 pow 64) * &(bitval c) + &(val z):real =
        &(val x) - &(val y)
      ==> val x + 2 EXP 64 * bitval c = val y + bitval F + val z`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  REWRITE_TAC[REAL_ADD_RID] THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in
let SBC_ACC_NUM = prove
 (`!(x:int64) (y:int64) (z:int64) (b:bool) (c:bool).
      --(&2 pow 64) * &(bitval c) + &(val z):real =
        &(val x) - &(val y) - &(bitval b)
      ==> val x + 2 EXP 64 * bitval c = val y + bitval b + val z`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in
let PAT_SBC0 = `--(&2 pow 64) * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) - &(n:num)`
in
let PAT_SBC1 = `--(&2 pow 64) * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) - &(n:num) - &(bitval (b:bool))`
in
let PAT_NSUB = `val (x:int64) + 2 EXP 64 * bitval (c:bool) =
                val (y:int64) + bitval (b:bool) + val (z:int64)`
in
let BRIDGE_MATCH_BIND pat tm names =
  let (_,tmin,_) = term_match [] pat tm in
  map (fun v -> rev_assoc v tmin) names
in
let bridge_borrow_flat_words tm =
  let rec strip t =
    if is_binop `(+):num->num->num` t then
      let (a,b) = dest_binop `(+):num->num->num` t in strip a @ strip b
    else [t] in
  let word_of t =
    let fail () = failwith "BRIDGE_BORROW_FLAG_TAC: not a digit term" in
    match t with
    | Comb(Const("val",_), w) -> w
    | Comb(Comb(Const("*",_),_), v) ->
        (match v with Comb(Const("val",_), w) -> w | _ -> fail ())
    | Comb(Comb(Const("*",_),v), _) ->
        (match v with Comb(Const("val",_), w) -> w | _ -> fail ())
    | _ -> fail () in
  map word_of (strip tm)
in
let rec bridge_borrow_same_words xs ys =
  match xs, ys with
  | [], [] -> true
  | x::xs, y::ys -> aconv x y && bridge_borrow_same_words xs ys
  | _ -> false
in
let bridge_borrow_connect asl bt ws =
  let matches side =
    try bridge_borrow_same_words ws (bridge_borrow_flat_words side)
    with Failure _ -> false in
  let identity side =
    prove(mk_eq(bt, side),
          CONV_TAC (LAND_CONV BIGNUM_OF_WORDLIST_CONV) THEN ARITH_TAC) in
  let rec go l =
    match l with
    | [] -> None
    | (_,h)::r ->
        (match concl h with
         | Comb(Comb(Const("=",_),a),b)
             when type_of a = `:num` && type_of b = `:num` ->
             if matches a then Some(b, TRANS (identity a) h)
             else if matches b then Some(a, TRANS (identity b) (SYM h))
             else go r
         | _ -> go r) in
  match go asl with
  | Some p -> p
  | None -> failwith "BRIDGE_BORROW_FLAG_TAC: no digit-sum equation"
in
let BRIDGE_BORROW_FLAG_TAC : tactic =
  let core (asl,w) =
  let (gcf, glt) = dest_eq w in
  let (gm, gn) = dest_binop `(<):num->num->bool` glt in
  
  let recs = ref [] in
  let subtrahend th n =
    match n with
    | Comb(Const("val",_),wd) -> (wd,th)
    | _ -> failwith "BRIDGE_BORROW_FLAG_TAC: unexpected subtrahend" in
  List.iter (fun (_,th) ->
    let t = concl th in
    try
      let [c;z;x;n;b] =
        BRIDGE_MATCH_BIND PAT_SBC1 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`; `b:bool`] in
      let (y,th') = subtrahend th n in
      recs := (th',c,z,x,y,Some b) :: !recs
    with _ ->
    try
      let [c;z;x;n] =
        BRIDGE_MATCH_BIND PAT_SBC0 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`] in
      let (y,th') = subtrahend th n in
      recs := (th',c,z,x,y,None) :: !recs
    with _ -> ()) asl;
  
  let nrecs = List.map (fun (th,c,z,x,y,b) ->
      match b with
      | None -> MATCH_MP SBC_ACC_NUM_0 th
      | Some _ -> MATCH_MP SBC_ACC_NUM th) !recs in
  let nrecs = List.map (fun th ->
      let [x;c;y;b;z] =
        BRIDGE_MATCH_BIND PAT_NSUB (concl th)
          [`x:int64`; `c:bool`; `y:int64`; `b:bool`; `z:int64`] in
      (th,c,z,x,y,b)) nrecs in
  let rec chain_build remaining prev acc =
    let cands = List.filter (fun (_,_,_,_,_,b) -> aconv b prev) remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith "BRIDGE_BORROW_FLAG_TAC: ambiguous chain" in
  let start = List.filter (fun (_,_,_,_,_,b) -> aconv b `F`) nrecs in
  let limbs = match start with
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) nrecs) c [r]
    | _ -> failwith "BRIDGE_BORROW_FLAG_TAC: no unique first limb" in
  if limbs = [] then failwith "BRIDGE_BORROW_FLAG_TAC: empty chain";
  
  let arr = Array.of_list limbs in
  let k = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(k-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_SUB_BASE) (REFL lastc) in
  let rec fold i =
    if i >= k then base
    else MATCH_MP CARRY_CHAIN_SUB_STEP
           (CONJ (let (th,_,_,_,_,_) = arr.(i) in th) (fold (i+1))) in
  let cons = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let tys = `:int64` in
  let xwords = List.map (fun (_,_,_,x,_,_) -> x) limbs in
  let ywords = List.map (fun (_,_,_,_,y,_) -> y) limbs in
  let swords = List.map (fun (_,_,z,_,_,_) -> z) limbs in
  let xs = mk_list (xwords, tys) in
  let ys = mk_list (ywords, tys) in
  let ss = mk_list (swords, tys) in
  let cf = let (_,c,_,_,_,_) = arr.(k-1) in c in
  if not (aconv cf gcf) then
    failwith "BRIDGE_BORROW_FLAG_TAC: top carry is not the goal flag";
  
  let lenf = prove(
    subst [ss, `ll:int64 list`; xs, `mm:int64 list`]
      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
    REWRITE_TAC[LENGTH]) in
  let ktm = subst [xs, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let boundf = MP (ISPECL [ss; ktm] BIGNUM_BOUND) lenf in
  
  let lem = ISPECL [xs; ys; ss; cf] SUB_CHAIN_FLAG in
  let th = MP lem (end_itlist CONJ [cons; lenf; boundf]) in
  
  
  let (mt, nt) = dest_binop `(<):num->num->bool` (rand (concl th)) in
  let (vx,hx) = bridge_borrow_connect asl mt xwords in
  let (vy,hy) = bridge_borrow_connect asl nt ywords in
  let th = REWRITE_RULE[hx; hy] th in
  if not (aconv vx gm && aconv vy gn) then
    failwith "BRIDGE_BORROW_FLAG_TAC: certificate is not the goal comparison";
  if not (aconv (concl th) w) then
    failwith "BRIDGE_BORROW_FLAG_TAC: certificate does not match the goal";
  bridge_slice_note "BORROW certificate fired=1 limbs=%d" k;
  bridge_slice_note "LEVER borrow chain=%d limbs=%d result=checked" k k;
  ACCEPT_TAC th (asl,w) in
  fun (asl,w) ->
    try core (asl,w)
    with Failure msg ->
      bridge_slice_note "LEVER borrow result=skipped reason=%s"
        (String.concat "_" (String.split_on_char ' ' msg));
      failwith msg
in
let bridge_sub_num_add_tm = `(+):num->num->num`
and bridge_sub_num_mul_tm = `(*):num->num->num`
and bridge_sub_num_exp_tm = `(EXP):num->num->num`
and bridge_sub_num_sub_tm = `(-):num->num->num`
and bridge_sub_num_lt_tm = `(<):num->num->bool`
and bridge_sub_int_sub_tm = `(-):int->int->int`
and bridge_sub_int_rem_tm = `(rem):int->int->int`
in
let bridge_sub_pow2 k =
  let rec go n = if n <= 0 then num_1
    else Num.mult_num (Num.num_of_int 2) (go (n - 1)) in
  go k
in
let rec bridge_sub_sum_terms tm =
  if is_binop bridge_sub_num_add_tm tm then
    let (a,b) = dest_binop bridge_sub_num_add_tm tm in
    bridge_sub_sum_terms a @ bridge_sub_sum_terms b
  else [tm]
in
let bridge_sub_word_numeral tm =
  match tm with
  | Comb(Const("word",_), n) when is_numeral n -> Some(dest_numeral n)
  | _ -> None
in
let bridge_sub_digit_part tm =
  let (e, v) =
    if is_binop bridge_sub_num_mul_tm tm then
      let (w, v) = dest_binop bridge_sub_num_mul_tm tm in
      let (b, e) = dest_binop bridge_sub_num_exp_tm w in
      if not (aconv b (mk_small_numeral 2)) then
        failwith "BRIDGE_SUB_RESIDUE: digit weight is not a power of two";
      (dest_numeral e, v)
    else (num_0, tm) in
  match v with
  | Comb(Const("val",_), x) ->
      let mask =
        match x with
        | Comb(Comb(Const("word_and",_), _), Comb(Const("word",_), n))
          when is_numeral n ->
            Some(dest_numeral n, n)
        | _ -> None in
      (e, x, mask)
  | _ -> failwith "BRIDGE_SUB_RESIDUE: digit is not a `val'"
in
let bridge_sub_borrow_condition (asl) =
  let rec scan tm =
    match tm with
    | Comb(Const("bitval",_), c) when not (is_var c) -> Some c
    | Comb(a,b) ->
        (match scan a with Some c -> Some c | None -> scan b)
    | Abs(_,b) -> scan b
    | _ -> None in
  let rec go l =
    match l with
    | [] -> None
    | (_,th)::r ->
        (match scan (concl th) with Some c -> Some c | None -> go r) in
  go asl
in
let bridge_sub_correction (asl) cond =
  let rec scan tm =
    let direct =
      if is_cond tm then
        let (c,(a,b)) = dest_cond tm in
        if aconv c cond then
          match bridge_sub_word_numeral a, bridge_sub_word_numeral b with
          | Some ca, Some cb ->
              if Num.eq_num cb num_0 then Some ca
              else if Num.eq_num ca num_0 then Some cb
              else None
          | _ -> None
        else None
      else None in
    match direct with
    | Some c -> Some c
    | None ->
        (match tm with
         | Comb(a,b) -> (match scan a with Some c -> Some c | None -> scan b)
         | Abs(_,b) -> scan b
         | _ -> None) in
  let rec go l =
    match l with
    | [] -> None
    | (_,th)::r ->
        (match scan (concl th) with Some c -> Some c | None -> go r) in
  go asl
in
let bridge_sub_fresh_bool (asl) w =
  let rec pick i =
    let name = if i = 0 then "bb" else "bb_" ^ string_of_int i in
    let v = mk_var(name,`:bool`) in
    if vfree_in v w || List.exists (fun (_,th) -> vfree_in v (concl th)) asl
    then pick (i + 1) else v in
  pick 0
in
let bridge_sub_residue_plan (asl) w (pth:thm) : tactic option =
  try
    let (lhs, rhs) = dest_eq w in
    let (diff, pt) = dest_binop bridge_sub_int_rem_tm rhs in
    let (mt, nt) = dest_binop bridge_sub_int_sub_tm diff in
    let m = rand mt and n = rand nt and p0 = rand pt in
    let (ihd, numsum) = dest_comb lhs in
    if not (aconv ihd bridge_int_of_num_tm) then
      failwith "BRIDGE_SUB_RESIDUE: written value is not an integer";
    let parsed = List.map bridge_sub_digit_part (bridge_sub_sum_terms numsum) in
    let limbs = List.length parsed in
    if limbs < 2 then
      failwith "BRIDGE_SUB_RESIDUE: written value is not multi-limb";
    
    let base = match List.nth parsed 1 with (e,_,_) -> e in
    let weights_ok =
      List.for_all
        (fun (i,(e,_,_)) ->
           Num.eq_num e (Num.mult_num base (Num.num_of_int i)))
        (List.mapi (fun i p -> (i,p)) parsed) in
    if not weights_ok then
      failwith "BRIDGE_SUB_RESIDUE: digit weights are not limb-base powers";
    
    let lower_masked =
      List.exists
        (fun (i,(_,_,m)) -> i < limbs - 1 &&
           (match m with Some _ -> true | None -> false))
        (List.mapi (fun i p -> (i,p)) parsed) in
    if lower_masked then
      failwith "BRIDGE_SUB_RESIDUE: a non-top digit is masked";
    let (top_e, top_x, top_mask) = List.nth parsed (limbs - 1) in
    let (mask_num, mask_term) =
      match top_mask with
      | Some p -> p
      | None -> failwith "BRIDGE_SUB_RESIDUE: top digit is not masked" in
    let wbits = bridge_word_width (type_of top_x) - 1 in
    if not (Num.eq_num mask_num (Num.sub_num (bridge_sub_pow2 wbits) num_1)) then
      failwith "BRIDGE_SUB_RESIDUE: mask is not a top-bit truncation";
    
    let k_num = Num.add_num top_e (Num.num_of_int wbits) in
    let k = Num.int_of_num k_num in
    
    let (pl, pr) = dest_eq (concl pth) in
    if not (aconv pl p0) then
      failwith "BRIDGE_SUB_RESIDUE: modulus theorem is not the goal modulus";
    let p_num = dest_numeral pr in
    let h_num = bridge_sub_pow2 k in
    if not (Num.lt_num num_0 p_num) || not (Num.lt_num p_num h_num) then
      failwith "BRIDGE_SUB_RESIDUE: modulus is not in (0, 2^k)";
    let delta = Num.sub_num h_num p_num in
    
    let cond =
      match bridge_sub_borrow_condition asl with
      | Some c -> c
      | None -> failwith "BRIDGE_SUB_RESIDUE: no substituted borrow fact" in
    let expect = mk_binop bridge_sub_num_lt_tm m n in
    if not (aconv cond expect) then
      failwith "BRIDGE_SUB_RESIDUE: borrow condition is not `m < n'";
    let corr =
      match bridge_sub_correction asl cond with
      | Some c -> c
      | None -> failwith "BRIDGE_SUB_RESIDUE: no conditional correction word" in
    if not (Num.eq_num corr delta) then
      failwith "BRIDGE_SUB_RESIDUE: correction is not 2^k - p";
    
    let (hm,_,_) = BRIDGE_BOUND_HYP "BRIDGE_SUB_RESIDUE" p0 m asl in
    let (hn,_,_) = BRIDGE_BOUND_HYP "BRIDGE_SUB_RESIDUE" p0 n asl in
    let (mname,_) = dest_var m and (nname,_) = dest_var n in
    
    let im = mk_comb(bridge_int_of_num_tm, m)
    and inn = mk_comb(bridge_int_of_num_tm, n) in
    let d = mk_binop bridge_sub_int_sub_tm im inn in
    let mid = mk_cond(cond, mk_binop bridge_int_add_tm d pt, d) in
    let dterm =
      mk_cond(cond, bridge_int_lit (Num.minus_num num_1), bridge_int_lit num_0) in
    let kterm = mk_numeral k_num in
    

    let mask_redex =
      mk_binop bridge_sub_num_sub_tm
        (mk_binop bridge_sub_num_exp_tm (mk_small_numeral 2)
           (mk_small_numeral wbits))
        (mk_small_numeral 1) in
    let maskth =
      try EQT_ELIM (NUM_REDUCE_CONV (mk_eq(mask_redex, mask_term)))
      with _ -> failwith "mask-equality" in
    let bb = bridge_sub_fresh_bool asl w in
    let bbref = try mk_eq(bb, cond) with _ -> failwith "bb-equality" in
    let note () =
      bridge_slice_note
        "TEKMERION_RESIDUE_CLOSE fired=1 limbs=%d k=%d mask_bits=%d delta=%s"
        limbs k wbits (Num.string_of_num delta);
      bridge_slice_note
        "LEVER modular-projection limbs=%d k=%d mask_bits=%d result=checked"
        limbs k wbits;
      bridge_slice_note
        "LEVER aggregate-cache result=replaced-by-residue reason=modular-projection";
      bridge_slice_note
        "LEVER carry-certificate result=replaced-by-residue reason=modular-projection";
      bridge_slice_note
        "LEVER hoist result=replaced-by-residue reason=modular-projection" in
    Some(fun g ->
      let res =
        (TRANS_TAC EQ_TRANS mid THEN
         CONJ_TAC THENL
          [ ONCE_REWRITE_TAC[int_eq] THEN ONCE_REWRITE_TAC[COND_RAND] THEN
            REWRITE_TAC[int_of_num_th; int_sub_th; int_add_th];
            CONV_TAC SYM_CONV THEN MATCH_MP_TAC INT_REM_UNIQ THEN
            EXISTS_TAC dterm THEN
            MAP_EVERY UNDISCH_TAC [concl hm; concl hn] THEN
            REWRITE_TAC[GSYM INT_OF_NUM_CLAUSES; pth] THEN INT_ARITH_TAC ] THEN
         MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
         MAP_EVERY EXISTS_TAC [kterm; `&0:real`] THEN
         CONJ_TAC THENL [ BOUNDER_TAC[]; ALL_TAC ] THEN
         CONJ_TAC THENL
          [ MAP_EVERY UNDISCH_TAC [concl hm; concl hn] THEN
            REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES; pth] THEN
            CONV_TAC NUM_REDUCE_CONV THEN REAL_ARITH_TAC;
            REWRITE_TAC[INTEGER_CLOSED] ] THEN
         ABBREV_TAC bbref THEN
         MAP_EVERY EXPAND_TAC [mname; nname] THEN
         REWRITE_TAC[GSYM maskth; pth] THEN
         REWRITE_TAC[VAL_WORD_AND_MASK_WORD] THEN
         CONV_TAC NUM_REDUCE_CONV THEN
         REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES; REAL_OF_NUM_MOD] THEN
         ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DESUM_RULE) THEN
         COND_CASES_TAC THEN ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
         CONV_TAC(DEPTH_CONV WORD_NUM_RED_CONV) THEN
         DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
         REAL_INTEGER_TAC) g in
      note ();
      res)
  with Failure msg ->
    bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s" msg;
    bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
      (String.concat "_" (String.split_on_char ' ' msg));
    None
in
let BRIDGE_SUB_RESIDUE_ALG_TAC expand pth : tactic =
  fun (asl,w) ->
    let fallback () =
      bridge_sub_ref_core "BRIDGE_SUB_RESIDUE_ALG_TAC"
        BRIDGE_FINISH_KEEP_ALG_TAC expand pth (asl,w) in
    match bridge_sub_residue_plan asl w pth with
    | Some tac ->
        (fun g ->
           let note_fail () =
             bridge_slice_note
               "TEKMERION_RESIDUE_CLOSE fallback=1 reason=proof-failed";
             bridge_slice_note
               "LEVER modular-projection result=skipped reason=proof-failed" in
           try tac g with Failure _ -> (note_fail (); fallback ())) (asl,w)
    | None -> fallback ()
in
let TEKMERION_MEASURE = ref false
in
let TEKMERION_INF : (unit -> int) ref = ref (fun () -> 0)
in
(* ========================================================================= *)
(* TEKMERION-OWNED ARM simulation tactic (XXX.G3).                           *)
(*                                                                           *)
(* NOT part of the shared s2n-bignum framework.  Inlined only into generated *)
(* Tekmerion answers; the upstream `ARM_ACCSTEPS_TAC`, `ARM_STEP_TAC` and    *)
(* `ASSUMPTION_STATE_UPDATE_TAC` are untouched.  The step body is a copy of  *)
(* `arm/proofs/arm.ml:ARM_STEP_TAC` with two substitutions: the assumption   *)
(* update skips a hypothesis about a component this step overwrites, and it   *)
(* drops a hypothesis once every state component it reads is past its last    *)
(* use in the decoded instruction sequence (XXXI.A/E).  The liveness analysis *)
(* is computed once per proof from the exec rule's `decode_ths` array and is  *)
(* conservative: it records a superset of the true reads, so it never drops a *)
(* fact whose component is read later.  Intermediate assumption sets differ   *)
(* from the upstream backend; the final theorem and bridge hypotheses are     *)
(* aconv-identical.  See research/receipts/xxx-state-propagation-feasibility. *)
(* ========================================================================= *)

(* `TRY` under another name.  The offline OCaml parse gate lower-cases HOL   *)
(* value names but must keep `TRY` (its lower-case spelling is a keyword); an *)
(* upper-case value then cannot be an operand of `o` in stock OCaml syntax.  *)
(* This alias has the same value and a name the gate can lower, so the        *)
(* framework expression below is copied verbatim from arm.ml.                *)
let TEKMERION_TRY = TRY
in
(* The write spine of the step: `write c1 y1 (... (write cn yn s))`. *)
let TEKMERION_WRITTEN_COMPONENTS uth =
  let rec go acc tm =
    match tm with
      Comb(Comb(Comb(Const("write",_),c),_),t) -> go (c::acc) t
    | _ -> acc in
  go [] (lhand(concl uth))
in
(* The components `c` with a subterm `read c s` in `tm`. *)
let TEKMERION_READS_OF_STATE s tm =
  let rec go acc tm =
    match tm with
      Comb(a,b) ->
        let acc' =
          (match tm with
             Comb(Comb(Const("read",_),c),st) when aconv st s -> c::acc
           | _ -> acc) in
        go (go acc' a) b
    | Abs(_,b) -> go acc b
    | _ -> acc in
  go [] tm
in
(* ------------------------------------------------------------------------- *)
(* XXXI.A: one static read/write/last-use analysis per proof.                *)
(*                                                                           *)
(* The decoded instruction sequence is available, once per proof, as the      *)
(* exec rule's `decode_ths` array: entry i is the `arm_decode` theorem for    *)
(* byte offset i, whose conclusion names the concrete instruction term.       *)
(* From those terms this computes, once (cached on the array's identity),     *)
(* a component key -> last simulated step at which some instruction can read  *)
(* it, and the first store step.  It is a *conservative* analysis: a key is    *)
(* recorded as read by every instruction whose decoded term mentions the       *)
(* component (source or destination), every instruction is treated as reading *)
(* all four flags and PC (the fetch), and a load is treated as reading the     *)
(* 8-byte words at its immediate offset (or all memory if its offset is not   *)
(* an immediate).  A superset of the true reads can only keep an assumption   *)
(* longer; it can never drop a live one.                                      *)
(*                                                                           *)
(* Memory is keyed by the immediate byte offset (`mem:<off>`), extracted from *)
(* the assumptions' `word_add base (word off)` address and from the load's    *)
(* immediate.  Input-array facts therefore die after the load that consumes   *)
(* them rather than after the last load of any address.  From the first store *)
(* step onward memory liveness is disabled: store-produced facts must survive *)
(* to the final proof and are only ever removed by the supersede rule.        *)
(* ------------------------------------------------------------------------- *)

let TEKMERION_NUMERAL_VALUE tm =
  let rec go t =
    match t with
      Comb(Const("word",_),n) -> go n
    | Comb(Const("iword",_),n) -> go n
    | Comb(Const("int_of_num",_),n) -> go n
    | Comb(Const("NUMERAL",_),n) -> go n
    | Comb(Const("BIT0",_),n) -> 2 * go n
    | Comb(Const("BIT1",_),n) -> 2 * go n + 1
    | Const("_0",_) -> 0
    | _ -> dest_small_numeral t in
  try Some(go tm) with _ -> None
in
let TEKMERION_REG_INDEX name =
  let n = String.length name in
  if n >= 2 && (name.[0] = 'X' || name.[0] = 'W') then
    (try Some(int_of_string(String.sub name 1 (n - 1))) with _ -> None)
  else None
in
let TEKMERION_HAS_CONST name tm =
  let rec go t =
    match t with
      Const(n,_) -> (n = name)
    | Comb(a,b) -> go a || go b
    | Abs(_,b) -> go b
    | _ -> false in
  go tm
in
let TEKMERION_HEAD_NAME tm =
  let rec h t = match t with Comb(a,_) -> h a | Const(n,_) -> n | _ -> "" in
  let n = h tm in
  if String.length n > 4 && String.sub n 0 4 = "arm_"
  then String.sub n 4 (String.length n - 4) else n
in
let TEKMERION_IS_LOAD h =
  (String.length h >= 2 && String.sub h 0 2 = "LD") ||
  List.mem h ["SWP";"SWPA";"SWPAL";"SWPL";
              "CAS";"CASA";"CASAL";"CASL"]
in
let TEKMERION_IS_STORE h =
  (String.length h >= 2 && String.sub h 0 2 = "ST") ||
  List.mem h ["SWP";"SWPA";"SWPAL";"SWPL";
              "CAS";"CASA";"CASAL";"CASL"]
in
(* Branches and returns.  The liveness filter is only valid on straight-line
   code; a branch anywhere disables it (the old, correct behaviour).  A
   single-entry straight-line body may end in `ret`, so a *trailing* return is
   allowed: `CFI_RET` expands to `ret` in every s2n-bignum routine. *)
let TEKMERION_IS_CONTROL_FLOW h =
  List.mem h ["B";"BL";"BR";"BLR";"RET";"CBZ";"CBNZ";"TBZ";"TBNZ";"BC";
              "BRAA";"BRAAZ";"BRAB";"BRABZ";"BLRAA";"BLRAAZ";"BLRAB";"BLRABZ";
              "ERET";"RETAA";"RETAB"] ||
  (String.length h >= 2 && String.sub h 0 2 = "B.")
in
let TEKMERION_IS_RETURN h =
  List.mem h ["RET";"RETAA";"RETAB";"ERET"]
in
(* Distinct numerals that appear as `word n` / `iword (&n)`.  A word literal is
   consumed whole: its internal numeral representation must not be rescanned. *)
let TEKMERION_DISTINCT_NUMERALS tm =
  let rec go acc t =
    match t with
      Comb(Const("word",_),_) | Comb(Const("iword",_),_) ->
        (match TEKMERION_NUMERAL_VALUE t with
           Some v -> if List.mem v acc then acc else v::acc
         | None -> acc)
    | Const("_0",_) -> if List.mem 0 acc then acc else 0::acc
    | Comb(a,b) -> go (go acc a) b
    | Abs(_,b) -> go acc b
    | _ -> acc in
  List.sort compare (go [] tm)
in
(* Component key: `reg:<i>`, `flag:<name>`, `mem:<off>`, `PC`, `zero`. *)
let TEKMERION_COMPONENT_KEY tm =
  let h = TEKMERION_HEAD_NAME tm in
  let ctor_reg () =
    if List.mem h ["XREG";"XREG'";"XREG_SP";"WREG";"WREG'";"WREG_SP"] then
      match tm with
        Comb(_,arg) -> (match TEKMERION_NUMERAL_VALUE arg with
                         Some k -> Some("reg:" ^ string_of_int k)
                       | None -> None)
      | _ -> None
    else None in
  let rec find_element t =
    match t with
      Comb(Comb(Const("element",_),_),n) -> TEKMERION_NUMERAL_VALUE n
    | Comb(a,b) -> (match find_element a with
                      Some _ as r -> r
                    | None -> find_element b)
    | Abs(_,b) -> find_element b
    | _ -> None in
  match tm with
    Const(name,_) when name = "PC" -> Some "PC"
  | Const(name,_) when List.mem name ["CF";"ZF";"NF";"VF"] ->
      Some("flag:" ^ name)
  | Const(name,_) when name = "events" -> Some "events"
  | Const(name,_) when name = "SP" -> Some "reg:31"
  | Const(name,_) when name = "XZR" || name = "ZR" || name = "WZR" ->
      Some "zero"
  | Const(name,_) ->
      (match TEKMERION_REG_INDEX name with
         Some k -> Some("reg:" ^ string_of_int k)
       | None -> None)
  | _ ->
      (match ctor_reg() with
         Some _ as r -> r
       | None ->
           if TEKMERION_HAS_CONST "memory" tm then
             (match TEKMERION_DISTINCT_NUMERALS tm with
                [v] -> Some("mem:" ^ string_of_int v)
              | [] -> Some "mem:0"
              | _ -> None)
           else if TEKMERION_HAS_CONST "simdregisters" tm then Some "simd"
           else if TEKMERION_HAS_CONST "flags" tm then Some "flag:any"
           else if TEKMERION_HAS_CONST "registers" tm then
             (match find_element tm with
                Some k -> Some("reg:" ^ string_of_int k)
              | None -> None)
           else None)
in
(* The 8-byte offsets a load reads at immediate offset `off`; None = unknown. *)
let TEKMERION_LOAD_OFFSETS h = function
    None -> None
  | Some off ->
      if h = "LDP" || h = "LDPSW" then Some [off; off + 8]
      else if List.mem h ["LDR";"LDUR";"LDAR";"LDAXR";"LDXR";"LDRSW";
                          "LDRSB";"LDRSH";"LDRB";"LDRH"] then Some [off]
      else None
in
let TEKMERION_FIRST_NUMERAL tm =
  let rec go t =
    match t with
      Comb(Const("iword",_),_) | Comb(Const("word",_),_) ->
        TEKMERION_NUMERAL_VALUE t
    | Comb(a,b) -> (match go a with Some _ as r -> r | None -> go b)
    | Abs(_,b) -> go b
    | _ -> None in
  go tm
in
(* Flags read by a condition code.  AL/NV read none; an unrecognised condition
   is treated as reading all four (conservative). *)
let TEKMERION_CONDITION_FLAGS name =
  match name with
    "Condition_EQ" | "Condition_NE" -> ["flag:ZF"]
  | "Condition_CS" | "Condition_HS" | "Condition_CC" | "Condition_LO" ->
      ["flag:CF"]
  | "Condition_MI" | "Condition_PL" -> ["flag:NF"]
  | "Condition_VS" | "Condition_VC" -> ["flag:VF"]
  | "Condition_HI" | "Condition_LS" -> ["flag:CF";"flag:ZF"]
  | "Condition_GE" | "Condition_LT" -> ["flag:NF";"flag:VF"]
  | "Condition_GT" | "Condition_LE" ->
      ["flag:ZF";"flag:NF";"flag:VF"]
  | "Condition_AL" | "Condition_NV" -> []
  | _ -> ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"]
in
(* Flags an instruction reads: the carry-in of ADC/SBC/ADCK/SBCK/NGC, and the
   flags its condition code consults.  No other ARM instruction reads a flag;
   a condition-consuming mnemonic whose condition is not a recognisable alias
   is treated as reading all four (conservative). *)
let TEKMERION_INSTRUCTION_FLAG_KEYS inst =
  let h = TEKMERION_HEAD_NAME inst in
  let acc = ref [] in
  let add k = if not (List.mem k !acc) then acc := k :: !acc in
  if List.mem h ["ADC";"ADCS";"SBC";"SBCS";"NGC";"NGCS";
                 "ADCK";"ADCSK";"SBCK";"SBCSK"] then add "flag:CF";
  let saw_cond = ref false in
  let rec scan t =
    (match t with
       Const(n,_) when String.length n > 10 &&
                       String.sub n 0 10 = "Condition_" ->
         saw_cond := true;
         List.iter add (TEKMERION_CONDITION_FLAGS n)
     | Const(n,_) when n = "Condition" -> saw_cond := true
     | _ -> ());
    match t with
      Comb(a,b) -> scan a; scan b
    | Abs(_,b) -> scan b
    | _ -> () in
  scan inst;
  if !acc = [] &&
     (!saw_cond ||
      List.mem h ["CSEL";"CSINC";"CSINV";"CSNEG";"CCMP";"CCMN";"B"]) then
    List.iter add ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"];
  !acc
in
(* Flags an instruction definitely writes.  Deliberately an under-approximation:
   a missed write only keeps a fact longer, never drops a live one. *)
let TEKMERION_INSTRUCTION_FLAG_WRITES inst =
  let h = TEKMERION_HEAD_NAME inst in
  if List.mem h ["ADDS";"SUBS";"ADCS";"SBCS";"NEGS";"NEGCS";
                 "ANDS";"BICS";"EORS";"ORRS";"MOVS";"MOVKS";
                 "CMP";"CMN";"TST";"CCMP";"CCMN"] then
    ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"]
  else []
in
(* Conservative read keys of one decoded instruction. *)
let TEKMERION_INSTRUCTION_READ_KEYS inst =
  let rec collect acc t =
    let acc =
      (match TEKMERION_COMPONENT_KEY t with
         Some k when not (String.length k >= 4 && String.sub k 0 4 = "mem:")
                    -> if List.mem k acc then acc else k::acc
       | _ -> acc) in
    match t with
      Comb(a,b) -> collect (collect acc a) b
    | Abs(_,b) -> collect acc b
    | _ -> acc in
  let h = TEKMERION_HEAD_NAME inst in
  let keys = collect [] inst in
  let keys =
    if TEKMERION_IS_LOAD h then
      (match TEKMERION_LOAD_OFFSETS h (TEKMERION_FIRST_NUMERAL inst) with
         Some offs ->
           List.fold_left
             (fun a off -> ("mem:" ^ string_of_int off)::a) keys offs
       | None -> "mem:coarse"::keys)
    else keys in
  List.fold_left (fun a k -> if List.mem k a then a else k::a)
    ("PC"::keys) (TEKMERION_INSTRUCTION_FLAG_KEYS inst)
in
(* Cached (array identity, last_use, flag epoch-dead, first_store, n_instr). *)
let tekmerion_liveness =
  ref (None : (thm option array * (string * int) list *
               (string * int) list * int * int) option)
in
let tekmerion_liveness_disabled_reported = ref false
in
let TEKMERION_LIVENESS decode_ths =
  match !tekmerion_liveness with
    Some(arr,lu,fd,fs,n) when arr == decode_ths -> Some(lu,fd,fs,n)
  | _ ->
      (try
         let instrs =
           Array.fold_right
             (fun d acc ->
                match d with
                  Some th ->
                    let body = snd(strip_forall(concl th)) in
                    rand(snd(dest_imp body)) :: acc
                | None -> acc)
             decode_ths [] in
         let n = List.length instrs in
         if n = 0 then begin
           if !TEKMERION_MEASURE then begin
             Printf.printf "TEKMERION_LIVENESS_UNAVAILABLE empty-decode\n%!";
             Printf.printf "LEVER liveness on=0 reason=empty-decode\n%!"
           end;
           None
         end else begin
           let straight = ref true in
           let lu = ref [] in
           let first_store = ref (n + 1) in
           let freads = ref [] and fwrites = ref [] in
           List.iteri
             (fun i inst ->
                let step = i + 1 in
                let h = TEKMERION_HEAD_NAME inst in
                (* A trailing `ret` is the body's exit, not a control-flow
                   join; anything else that transfers control disables the
                   filter. *)
                if TEKMERION_IS_CONTROL_FLOW h &&
                   not (i = n - 1 && TEKMERION_IS_RETURN h) then
                  straight := false;
                if TEKMERION_IS_STORE h &&
                   !first_store > step then first_store := step;
                List.iter
                  (fun k -> lu := (k,step) :: List.remove_assoc k !lu)
                  (TEKMERION_INSTRUCTION_READ_KEYS inst);
                List.iter
                  (fun k -> freads := (k,step) :: !freads)
                  (TEKMERION_INSTRUCTION_FLAG_KEYS inst);
                List.iter
                  (fun k -> fwrites := (k,step) :: !fwrites)
                  (TEKMERION_INSTRUCTION_FLAG_WRITES inst))
             instrs;
           if not !straight then begin
             if !TEKMERION_MEASURE then begin
               Printf.printf
                 "TEKMERION_LIVENESS_UNAVAILABLE non-straight-line\n%!";
               Printf.printf "LEVER liveness on=0 reason=non-straight-line\n%!"
             end;
             None
           end else begin
           let lu = !lu in
           let fs = !first_store in
           (* Epoch liveness for flags: a fact about flag f, created at the last
              write of f, is dead once no read of f remains before the next write
              of f (the write supersedes it).  Sharper than the global last-read
              and conservative: the write table is an under-approximation. *)
           let flags = ["flag:CF";"flag:ZF";"flag:NF";"flag:VF"] in
           let fdead =
             List.fold_left
               (fun acc f ->
                  let ws = List.sort compare
                    (List.filter_map
                       (fun (k,s) -> if k = f then Some s else None) !fwrites)
                  and rs = List.sort compare
                    (List.filter_map
                       (fun (k,s) -> if k = f then Some s else None) !freads) in
                  let acc = ref acc in
                  for step = 1 to n do
                    let w =
                      try List.find (fun s -> s >= step) ws
                      with Not_found -> n + 1 in
                    let live = List.exists (fun r -> step <= r && r <= w) rs in
                    if not live then acc := (f,step) :: !acc
                  done;
                  !acc)
               [] flags in
           if !TEKMERION_MEASURE then begin
             Printf.printf
               "TEKMERION_LIVENESS instructions=%d first_store=%d last_use=%s flag_dead=%s\n%!"
               n fs
               (String.concat ";"
                  (List.map (fun (k,s) -> k ^ "@" ^ string_of_int s)
                     (List.sort compare lu)))
               (String.concat ";"
                  (List.map (fun (k,s) -> k ^ "@" ^ string_of_int s)
                     (List.sort compare fdead)));
             Printf.printf "LEVER liveness on=1 instructions=%d first_store=%d\n%!"
               n fs
           end;
           tekmerion_liveness := Some(decode_ths,lu,fdead,fs,n);
           Some(lu,fdead,fs,n)
           end
         end
       with e ->
         let msg = Printexc.to_string e in
         if !TEKMERION_MEASURE then begin
           Printf.printf "TEKMERION_LIVENESS_UNAVAILABLE %s\n%!" msg;
           Printf.printf "LEVER liveness on=0 reason=%s\n%!" msg
         end;
         None)
in
(* A fact is dead when every component it reads is dead: a flag by its epoch,
   anything else once it has passed its last use in the decoded sequence.  A
   memory fact is never dropped from the first store step onward, so a
   store-produced fact survives to the final proof (the supersede rule still
   removes the one it overwrites).  An unclassified component, or a fact with
   no state read, is never dropped. *)
let TEKMERION_DEAD_READS step lu fdead first_store rs =
  let is_mem k = String.length k >= 4 && String.sub k 0 4 = "mem:" in
  let is_flag k = String.length k >= 5 && String.sub k 0 5 = "flag:" in
  let key_dead k =
    if is_flag k then List.mem (k,step) fdead
    else if is_mem k && step > first_store then false
    else
      let last = try List.assoc k lu with Not_found -> 0 in
      let last =
        if is_mem k then
          max last (try List.assoc "mem:coarse" lu with Not_found -> 0)
        else last in
      last < step in
  let keys = List.filter_map TEKMERION_COMPONENT_KEY rs in
  (List.length keys = List.length rs) && keys <> [] &&
  List.for_all key_dead keys
in
(* components.ml:ASSUMPTION_STATE_UPDATE_TAC plus the supersede and liveness
   filters (XXXI.A/E). *)
let tekmerion_supersede_fired = ref 0
in
let TEKMERION_ASSUMPTION_STATE_UPDATE_TAC live step =
  let rec memorable tm =
    match tm with
      Var(_,_) -> false
    | Abs(_,b) -> memorable b
    | Const(n,_) -> n = "memory"
    | Comb(s,t) -> memorable s || memorable t in
  fun gl ->
   let inf_before = !TEKMERION_INF () in
   (DISCH_THEN(fun uth ->
   let utm = lhand(concl uth)
   and thl = map snd (fst gl) in
   let s = repeat rand utm in
   let ws = TEKMERION_WRITTEN_COMPONENTS uth in
   let dropped = ref [] in
   let keep thi =
     let rs = TEKMERION_READS_OF_STATE s (concl thi) in
     let sup = exists (fun r -> exists (aconv r) ws) rs in
     let dead =
       match live with
         Some(lu,fd,fs,_) -> not sup && TEKMERION_DEAD_READS step lu fd fs rs
       | None -> false in
     if dead then
       dropped := List.map (fun r -> match TEKMERION_COMPONENT_KEY r with
                                      Some k -> k | None -> "?") rs @ !dropped;
     not sup && not dead in
   let newthms =
     if memorable utm then
       let thy,thn = partition (vfree_in s o concl) thl in
       let cxt = (NONOVERLAPPING_DRIVERS thn,FILTER_CANONIZE_ASSUMPTIONS thn) in
       mapfilter (fun thi -> STATE_UPDATE_RULE cxt uth thi) (filter keep thy)
     else
       let thy = filter (fun thi -> vfree_in s (concl thi) && keep thi) thl in
       mapfilter (fun thi -> STATE_UPDATE_RULE ([],[]) uth thi) thy in
   (if step > 0 && !TEKMERION_MEASURE then begin
      let nd = List.length !dropped in
      Printf.printf "TEKMERION_LIVE step=%d dropped=%d keys=%s\n%!" step nd
        (String.concat "," (List.sort compare !dropped));
      if nd > 0 then begin
        incr tekmerion_supersede_fired;
        Printf.printf "LEVER supersede step=%d dropped=%d delta=%d\n%!" step nd
          (!TEKMERION_INF () - inf_before)
      end
    end);
   MP_TAC uth THEN MAP_EVERY ASSUME_TAC newthms)) gl
in
(* ------------------------------------------------------------------------- *)
(* One-shot MAYCHANGE frame update (XXX.G6).                                  *)
(*                                                                           *)
(* The shipped MAYCHANGE_STATE_UPDATE_TAC extends the frame one write at a   *)
(* time and, for every write, canonicalises the whole accumulated prefix and  *)
(* then commutes the new component back into it.  Measured on the IX.103     *)
(* `neg` answer that is 196,493 inferences for 61 writes, of which ~76,000    *)
(* are spent commuting a component that is not in the frame at all: the       *)
(* commutation is thrown away and the component appended.                    *)
(*                                                                           *)
(* This rule instead reads the step's write spine as a list first (out of     *)
(* band), keeps the frame in canonical ASSIGNS form for the whole step (one   *)
(* canonicalisation of the incoming frame, one of each new entry), decides    *)
(* membership by comparing components instead of by commuting, and converts   *)
(* back to the shipped MAYCHANGE form once at the end of the step.  A         *)
(* component already in the frame costs one move-back (which the shipped      *)
(* rule also pays); a component that is not in it costs only the append.      *)
(* Every step is a kernel proof built from the framework's own rules; the     *)
(* frame term after every step is the term the shipped rule produces.  See   *)
(* research/receipts/xxx-state-propagation-feasibility.md section 3.2.        *)
(* ------------------------------------------------------------------------- *)

(* Components of a frame term, in chain order.  A node is `MAYCHANGE [c]`,   *)
(* `ASSIGNS c`, or the identity `(=)` (the canonical form of MAYCHANGE []).   *)
let TEKMERION_NODE_COMPONENT tm =
  match tm with
    Comb(Const("ASSIGNS",_),c) -> Some c
  | Comb(Const("MAYCHANGE",_),lst) ->
      (match lst with
         Comb(Comb(Const("CONS",_),c),_) -> Some c
       | _ -> None)
  | Const("=",_) -> None
  | _ -> failwith "TEKMERION_NODE_COMPONENT"
in
(* The chain as a list of nodes, for either association. *)
let rec TEKMERION_FRAME_NODES tm =
  match tm with
    Comb(Comb(Const(",,",_),l),r) ->
      TEKMERION_FRAME_NODES l @ TEKMERION_FRAME_NODES r
  | _ -> [tm]
in
let TEKMERION_FRAME_COMPONENTS tm =
  let rec go acc = function
    | [] -> rev acc
    | n::rest ->
        (match TEKMERION_NODE_COMPONENT n with
           Some c -> go (c::acc) rest
         | None -> go acc rest) in
  go [] (TEKMERION_FRAME_NODES tm)
in
(* Component-indexed resolution of the swap lemmas: the framework's own cache *)
(* is keyed on constant components only, so every swap of e.g.                *)
(* `memory :> bignum(z,4)` with a register is re-proved from scratch.  A       *)
(* swap theorem is a function of the pair alone and is proved by the kernel    *)
(* once; here it is also remembered once.                                     *)
let tekmerion_swap_cache = ref ([]: (term * thm) list)
in
let TEKMERION_SWAP_CONV tm =
  try assoc tm !tekmerion_swap_cache
  with Failure _ ->
    let th = ASSIGNS_SWAP_CONV tm in
    tekmerion_swap_cache := (tm,th) :: !tekmerion_swap_cache;
    th
in
(* relational.ml:ASSIGNS_MOVE_BACK_CONV with the swap conversion passed in. *)
let rec TEKMERION_MOVE_BACK swcv acv tm =
  try let th0 = GEN_REWRITE_CONV I [GSYM SEQ_ASSOC] tm in
      let ltm,rtm = dest_comb(rand(concl th0)) in
      let (p,th1) = TEKMERION_MOVE_BACK swcv acv rtm in
      let th2 = TRANS th0 (AP_TERM ltm th1) in
      if p <> 0 then (p,th2) else
      let th3 = GEN_REWRITE_RULE RAND_CONV [SEQ_ASSOC] th2 in
      (try 1,CONV_RULE (RAND_CONV (LAND_CONV acv)) th3
       with Failure _ -> try
         let th4 = CONV_RULE (RAND_CONV (LAND_CONV swcv)) th3 in
         0,GEN_REWRITE_RULE RAND_CONV [GSYM SEQ_ASSOC] th4
       with Failure _ -> -1,th2)
  with Failure _ -> try 1,acv tm
  with Failure _ -> try 0,swcv tm
  with Failure _ -> -1,REFL tm
in
(* `(=) ,, r = r`, the rewrite MAYCHANGE_LID performs for the empty starter. *)
let TEKMERION_SEQ_ID_CONV tm =
  try PURE_REWRITE_CONV [SEQ_ID] tm with Failure _ -> REFL tm
in
(* Rebuild the MAYCHANGE-form frame from its node list. *)
let rec TEKMERION_FRAME_CHAIN sq = function
  | [n] -> n
  | n::rest -> mk_comb(mk_comb(sq,n),TEKMERION_FRAME_CHAIN sq rest)
  | [] -> failwith "TEKMERION_FRAME_CHAIN"
in
let tekmerion_frame_step = ref 0
in
let TEKMERION_MAYCHANGE_UPDATE_RULE uth th =
  let spine = lhand(concl uth) in
  let rec is_write tm =
    match tm with
      Comb(Comb(Comb(Const("write",_),_),_),_) -> true
    | _ -> false in
  if not (is_write spine) then begin
    (* no write in this step: the frame is carried unchanged *)
    if !TEKMERION_MEASURE then
      Printf.printf "LEVER frame step=%d components=%d\n%!"
        !tekmerion_frame_step
        (List.length (TEKMERION_FRAME_COMPONENTS (rator(rator(concl th)))));
    EQ_MP (AP_TERM (rator(concl th)) uth) th
  end else
  let frame = rator(rator(concl th)) in
  let nodes0 = List.filter
    (fun n -> TEKMERION_NODE_COMPONENT n <> None)
    (TEKMERION_FRAME_NODES frame) in
  (* canonicalise the incoming frame once, for the whole write list *)
  let lth = MAYCHANGE_CANON_CONV frame in
  let acur0 = rand(concl lth) in
  let comps0 = TEKMERION_FRAME_COMPONENTS frame in
  if not (TEKMERION_FRAME_COMPONENTS acur0 = comps0) then
    failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: frame is not canonicalisable";
  let anodes0 = List.filter
    (fun n -> TEKMERION_NODE_COMPONENT n <> None)
    (TEKMERION_FRAME_NODES acur0) in
  (* thread (theorem, canonical frame, its nodes, the shipped-form nodes, the
     component list, the sequencing relation, the step certificate) *)
  let rec step st tm =
    match tm with
      Comb(Comb(Comb(Const("write",_),c),y),s) ->
        let (th_cur,acur,anodes,nodes,comps,sqo) = step st s in
        let th1 = ISPECL [c;y] (MATCH_MP MAYCHANGE_WRITE th_cur) in
        let pred = rator(rator(concl th1)) in
        let sq = match sqo with Some q -> q | None -> rator(rator pred) in
        let item = rand pred in
        let ithm = MAYCHANGE_CANON_CONV item in
        let ac = rand(concl ithm) in
        let cmp = match ac with
                    Comb(Const("ASSIGNS",_),cc) -> cc
                  | _ -> failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: item" in
        (* (acur ,, MAYCHANGE [c]) = (acur ,, ASSIGNS c) *)
        let pth = MK_COMB(AP_TERM sq (REFL acur),ithm) in
        let pair = mk_comb(mk_comb(sq,acur),ac) in
        (* the same element sequence in canonical (right-associative) form *)
        let appended () =
          let rea =
            GEN_REWRITE_CONV TOP_DEPTH_CONV [GSYM SEQ_ASSOC] pair in
          (TRANS pth rea, rand(concl rea), anodes @ [ac], nodes @ [item],
           comps @ [cmp]) in
        let res =
          if anodes = [] then
            (* first component: the identity is dropped, as MAYCHANGE_LID does *)
            (TRANS pth (TEKMERION_SEQ_ID_CONV pair),
             ac, [ac], [item], [cmp])
          else if exists (fun e -> aconv e cmp) comps then
            (* already allowed: absorb it; the frame term does not change *)
            let n,eth = TEKMERION_MOVE_BACK TEKMERION_SWAP_CONV
                          ASSIGNS_IDEMPOT_CONV pair in
            if n = 1 && aconv (rand(concl eth)) acur then
              (TRANS pth eth, acur, anodes, nodes, comps)
            else appended ()
          else appended () in
        let (eq,acur',anodes',nodes',comps') = res in
        (CONV_RULE(RATOR_CONV(RATOR_CONV (K eq))) th1,
         acur',anodes',nodes',comps',Some sq)
    | _ -> st in
  let inf = (CONV_RULE(RATOR_CONV(RATOR_CONV (K lth))) th,
             acur0,anodes0,nodes0,comps0,None) in
  let (th_cur,acur,_,nodes,_,sqo) = step inf spine in
  let sq = match sqo with
             Some q -> q
           | None -> failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: no write" in
  if !TEKMERION_MEASURE then
    Printf.printf "LEVER frame step=%d components=%d\n%!"
      !tekmerion_frame_step
      (List.length (TEKMERION_FRAME_COMPONENTS acur));
  (* back to the shipped MAYCHANGE form, one conversion for the whole step *)
  let mth = MAYCHANGE_CANON_CONV (TEKMERION_FRAME_CHAIN sq nodes) in
  if not (rand(concl mth) = acur) then
    failwith "TEKMERION_MAYCHANGE_UPDATE_RULE: frame bookkeeping";
  let th' = CONV_RULE(RATOR_CONV(RATOR_CONV (K (SYM mth)))) th_cur in
  EQ_MP (AP_TERM (rator(concl th')) uth) th'
in
let TEKMERION_MAYCHANGE_STATE_UPDATE_TAC =
  DISCH_THEN(fun uth ->
    MP_TAC uth THEN
    FIRST_X_ASSUM(ASSUME_TAC o TEKMERION_MAYCHANGE_UPDATE_RULE uth o
           check(maychange_term o concl)))
in
(* arm.ml:ARM_STEP_TAC with the substitutions above. *)
let TEKMERION_ARM_STEP_TAC (mc_length_th,decode_ths) (subths:thm list) sname
      (store_inst_term_to: term ref option)
      (strip_component_tac: thm_tactic) =
  let live =
    match Sys.getenv_opt "TEKMERION_LIVENESS" with
      Some "0" ->
        if !TEKMERION_MEASURE && not !tekmerion_liveness_disabled_reported then begin
          tekmerion_liveness_disabled_reported := true;
          Printf.printf "LEVER liveness on=0 reason=disabled\n%!"
        end;
        None
    | _ -> TEKMERION_LIVENESS decode_ths in
  let step =
    try int_of_string(String.sub sname 1 (String.length sname - 1))
    with _ -> 0 in
  let inf0 = !TEKMERION_INF () in
  let inf1 = ref inf0 in
  ARM_BASIC_STEP_TAC decode_ths sname store_inst_term_to THEN
  NONSELFMODIFYING_STATE_UPDATE_TAC
    (MATCH_MP aligned_bytes_loaded_update mc_length_th) THEN
  MAP_EVERY (TEKMERION_TRY o NONSELFMODIFYING_STATE_UPDATE_TAC o
    MATCH_MP aligned_bytes_loaded_update o CONJUNCT1) subths THEN
  (fun g -> inf1 := !TEKMERION_INF (); ALL_TAC g) THEN
  TEKMERION_ASSUMPTION_STATE_UPDATE_TAC live step THEN
  (fun g ->
     if !TEKMERION_MEASURE then
       Printf.printf "TEKMERION_LIVE step=%d assume_cost=%d\n%!" step
         (!TEKMERION_INF () - !inf1);
     ALL_TAC g) THEN
  (fun g -> tekmerion_frame_step := step; ALL_TAC g) THEN
  TEKMERION_MAYCHANGE_STATE_UPDATE_TAC THEN
  DISCH_THEN(fun th ->
    let thl = STATE_UPDATE_NEW_RULE th in
    if thl = [] then ALL_TAC else
    MP_TAC(end_itlist CONJ thl) THEN
    ASSEMBLER_SIMPLIFY_TAC THEN
    strip_component_tac th)
in
let TEKMERION_ARM_VERBOSE_STEP_TAC (exth1,exth2) sname g =
  TEKMERION_ARM_STEP_TAC (exth1,exth2) [] sname None (K STRIP_TAC) g
in
let TEKMERION_ARM_SINGLE_STEP_TAC th s =
  time (TEKMERION_ARM_VERBOSE_STEP_TAC th s) THEN
  DISCARD_OLDSTATE_TAC s THEN
  CLARIFY_TAC
in
let TEKMERION_ARM_XACCSTEP_TAC th excs aflag s =
  TEKMERION_ARM_SINGLE_STEP_TAC th s THEN
  (if aflag then TRY(ACCUMULATEX_ARITH_TAC excs s THEN CLARIFY_TAC)
   else ALL_TAC)
in
let TEKMERION_ARM_XACCSTEPS_TAC th excs anums snums =
  MAP_EVERY
   (fun n -> TEKMERION_ARM_XACCSTEP_TAC th excs (mem n anums) ("s"^string_of_int n))
   snums
in
let TEKMERION_ARM_ACCSTEPS_TAC th anums snums =
  TEKMERION_ARM_XACCSTEPS_TAC th [`SP`] anums snums THEN
  (fun g ->
     if !TEKMERION_MEASURE then
       Printf.printf "LEVER supersede fired=%d\n%!" !tekmerion_supersede_fired;
     ALL_TAC g)
in
(fun g ->
  try
    (MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `y:int64`; `m:num`; `n:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "m_" `read (memory :> bytes (x,8 * 4)) s0` THEN
BIGNUM_DIGITIZE_TAC "n_" `read (memory :> bytes (y,8 * 4)) s0` THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [3;4;7;8] (1--8) THEN
SUBGOAL_THEN `carry_s8 <=> m < n` SUBST_ALL_TAC THENL [BRIDGE_BORROW_FLAG_TAC ORELSE (MATCH_MP_TAC FLAG_FROM_CARRY_LT THEN EXISTS_TAC `256` THEN MAP_EVERY EXPAND_TAC ["m"; "n"] THEN REWRITE_TAC[GSYM REAL_OF_NUM_ADD] THEN REWRITE_TAC[GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN ACCUMULATOR_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN BOUNDER_TAC[]); ALL_TAC] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [11;12;13;14] (9--17) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
CONV_TAC(LAND_CONV(RAND_CONV BIGNUM_EXPAND_CONV)) THEN
ASM_REWRITE_TAC[] THEN DISCARD_STATE_TAC "s17" THEN
BRIDGE_SUB_RESIDUE_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_SUB_P25519_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
