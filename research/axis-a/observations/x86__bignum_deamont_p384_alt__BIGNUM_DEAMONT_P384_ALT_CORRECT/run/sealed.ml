open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_deamont_p384_alt_mc = define_from_elf "bignum_deamont_p384_alt_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_deamont_p384_alt.o";;
let bignum_deamont_p384_alt_tmc = define_trimmed "bignum_deamont_p384_alt_tmc" bignum_deamont_p384_alt_mc;;
let BIGNUM_DEAMONT_P384_ALT_EXEC = X86_MK_CORE_EXEC_RULE bignum_deamont_p384_alt_tmc;;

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
        nonoverlapping (word pc,0x258) (z,8 * 6)
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_deamont_p384_alt_tmc) /\
                  read RIP s = word(pc + 0x04) /\
                  C_ARGUMENTS [z; x] s /\
                  bignum_from_memory (x,6) s = a)
             (\s. read RIP s = word (pc + 0x253) /\
                  bignum_from_memory (z,6) s =
                  (inverse_mod p_384 (2 EXP 384) * a) MOD p_384)
             (MAYCHANGE [RIP; RSI; RAX; RCX; RDX;
                         R8; R9; R10; R11; R12; R13] ,,
              MAYCHANGE [memory :> bytes(z,8 * 6)] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`;;
Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
(fun g ->
  try
    (let swlemma = WORD_RULE
  `word_add (word_shl x 32) x:int64 = word(4294967297 * val x)` in
let trivsublemma = prove
 (`word_sub (word 0) (word (0 + bitval c)) = word_neg(word(bitval c))`,
  REWRITE_TAC[ADD_CLAUSES] THEN CONV_TAC WORD_RULE) in
let mmlemma = prove
 (`!h (l:int64) (x:int64).
        &2 pow 64 * &h + &(val(l:int64)):real =
        &(val(word(4294967297 * val x):int64)) * &18446744069414584321
        ==> &2 pow 64 * &h + &(val(x:int64)):real =
            &(val(word(4294967297 * val x):int64)) * &18446744069414584321`,
  REPEAT GEN_TAC THEN REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
  REPEAT STRIP_TAC THEN FIRST_ASSUM(SUBST1_TAC o SYM) THEN
  AP_TERM_TAC THEN AP_TERM_TAC THEN
  REWRITE_TAC[GSYM VAL_CONG; DIMINDEX_64] THEN FIRST_X_ASSUM(MATCH_MP_TAC o
   MATCH_MP (NUMBER_RULE
    `p * h + l:num = y ==> (y == x) (mod p) ==> (x == l) (mod p)`)) THEN
  REWRITE_TAC[CONG; VAL_WORD; DIMINDEX_64] THEN CONV_TAC MOD_DOWN_CONV THEN
  REWRITE_TAC[GSYM CONG] THEN MATCH_MP_TAC(NUMBER_RULE
   `(a * b == 1) (mod p) ==> ((a * x) * b == x) (mod p)`) THEN
  REWRITE_TAC[CONG] THEN CONV_TAC NUM_REDUCE_CONV) in
let mmlemma_comm = prove
 (`!h (l:int64) (x:int64).
        &2 pow 64 * &h + &(val(l:int64)):real =
        &18446744069414584321 * &(val(word(4294967297 * val x):int64))
        ==> &2 pow 64 * &h + &(val(x:int64)):real =
            &18446744069414584321 * &(val(word(4294967297 * val x):int64))`,
  REPEAT GEN_TAC THEN REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
  REPEAT STRIP_TAC THEN FIRST_ASSUM(SUBST1_TAC o SYM) THEN
  AP_TERM_TAC THEN AP_TERM_TAC THEN
  REWRITE_TAC[GSYM VAL_CONG; DIMINDEX_64] THEN FIRST_X_ASSUM(MATCH_MP_TAC o
   MATCH_MP (NUMBER_RULE
    `p * h + l:num = y ==> (y == x) (mod p) ==> (x == l) (mod p)`)) THEN
  REWRITE_TAC[CONG; VAL_WORD; DIMINDEX_64] THEN CONV_TAC MOD_DOWN_CONV THEN
  REWRITE_TAC[GSYM CONG] THEN MATCH_MP_TAC(NUMBER_RULE
   `(a * b == 1) (mod p) ==> (a * (b * x) == x) (mod p)`) THEN
  REWRITE_TAC[CONG] THEN CONV_TAC NUM_REDUCE_CONV) in
MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `a:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,6) s0` THEN
MAP_EVERY (fun n ->
X86_STEPS_TAC BIGNUM_DEAMONT_P384_ALT_EXEC [n] THEN
RULE_ASSUM_TAC(REWRITE_RULE[swlemma]) THEN
RULE_ASSUM_TAC(REWRITE_RULE[trivsublemma]) THEN
RULE_ASSUM_TAC(REWRITE_RULE[WORD_RULE
`word_sub x (word_neg y):int64 = word_add x y`]) THEN
TRY(ACCUMULATE_ARITH_TAC("s"^string_of_int n)))
(1--150) THEN
RULE_ASSUM_TAC(REWRITE_RULE[WORD_NEG_NEG]) THEN
RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th) THEN
RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma_comm th with Failure _ -> th) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
(let mask_val = prove
 (`(!p x:int64. &(val(word_and x (word_neg (word(bitval p))))):real = &(val x) * &(bitval p)) /\
   (!p x:int64. &(val(word_and (word_neg (word(bitval p))) x)):real = &(val x) * &(bitval p))`,
  REPEAT STRIP_TAC THEN BOOL_CASES_TAC `p:bool` THEN
  ASM_REWRITE_TAC[WORD_AND_MASK; COND_CLAUSES; VAL_WORD_0;
                  BITVAL_CLAUSES; REAL_MUL_RZERO; REAL_MUL_RID]) in
let one_real = `&1:real` in
let zero_real = `&0:real` in
let valc = `val:int64->num` in
let bitvalc = `bitval:bool->num` in
let ron = `real_of_num:num->real` in
let rop_add = `(+):real->real->real` in
let rop_mul = `(*):real->real->real` in
let rop_sub = `(-):real->real->real` in
let rop_div = `(/):real->real->real` in
let rop_lt = `(<):real->real->bool` in
let rop_le = `(<=):real->real->bool` in
let is_named n t = is_comb t && is_const (rator t) &&
  fst(dest_const (rator t)) = n in
let is_val_app t = is_named "val" t in
let is_bitval_app t = is_named "bitval" t in
let valword_conv tm =
  if is_named "val" tm && frees (rand tm) = [] then
    let th = REWRITE_CONV[VAL_WORD; DIMINDEX_64] tm in
    CONV_RULE (RAND_CONV NUM_REDUCE_CONV) th
  else REFL tm in
let ground_conv tm =
  if frees tm <> [] then REFL tm
  else if type_of tm = `:real` then
    (try REAL_RAT_REDUCE_CONV tm with _ -> REFL tm)
  else if type_of tm = `:num` then
    (try NUM_REDUCE_CONV tm with _ -> REFL tm)
  else REFL tm in
let base_conv tm =
  let th = (try valword_conv tm with _ -> REFL tm) in
  let tm' = rhs (concl th) in
  let th2 = (try ground_conv tm' with _ -> REFL tm') in
  TRANS th th2 in
let norm_conv = DEPTH_CONV (CHANGED_CONV base_conv) in
let reduce_ground t = rand (concl (norm_conv t)) in
let gadd a b = reduce_ground (mk_binop rop_add a b) in
let gmul a b = reduce_ground (mk_binop rop_mul a b) in
let norm_eq th =
  let th1 = REWRITE_RULE[mask_val] th in
  let th2 = CONV_RULE norm_conv th1 in
  REWRITE_RULE[REAL_MUL_LID; REAL_MUL_RID; REAL_ADD_LID; REAL_ADD_RID;
               REAL_MUL_LZERO; REAL_MUL_RZERO] th2 in
let rec split_add t =
  if is_binop rop_add t then
    let (x,y) = dest_binop rop_add t in split_add x @ split_add y
  else [t] in
let mk_rsum ts =
  match ts with
  | [] -> zero_real
  | t::rest -> List.fold_left (fun acc x -> mk_binop rop_add acc x) t rest in
let rec contains_tm tm target =
  if aconv tm target then true
  else if is_comb tm then
    contains_tm (rator tm) target || contains_tm (rand tm) target
  else false in
let contains_val_word th w =
  contains_tm (concl th) (mk_comb(valc, w)) in
let is_real_eq_th th =
  (try is_eq (concl th) && type_of (lhand (concl th)) = `:real`
   with _ -> false) in
let bitval_var_of_real t =
  if is_comb t && is_named "real_of_num" t then
    let a = rand t in
    if is_bitval_app a then Some (rand a) else None
  else None in
let val_word_exact t =
  if is_comb t && is_named "real_of_num" t then
    let a = rand t in
    if is_val_app a then Some (rand a) else None
  else None in
let parse_bitval_term t =
  match bitval_var_of_real t with
  | Some b -> (one_real, b, t)
  | None ->
      if is_binop rop_mul t then
        let (x,y) = dest_binop rop_mul t in
        (match bitval_var_of_real x with
         | Some b when frees y = [] -> (y, b, t)
         | _ ->
             (match bitval_var_of_real y with
              | Some b when frees x = [] -> (x, b, t)
              | _ -> failwith "not_bitval_term"))
      else failwith "not_bitval_term" in
let rec val_atoms t =
  if is_val_app t then
    let arg = rand t in
    if is_cond arg then
      let (_,(x,y)) = dest_cond arg in
      mk_comb(rator t, x) :: mk_comb(rator t, y) ::
        (val_atoms x @ val_atoms y)
    else t :: val_atoms arg
  else if is_comb t then val_atoms (rator t) @ val_atoms (rand t)
  else [] in
let uniq l = rev_itlist (fun t acc ->
  if exists (aconv t) acc then acc else t::acc) l [] in
let lterm_val_word t =
  match uniq (val_atoms t) with
  | [va] -> Some (rand va)
  | _ -> None in
let rec repl_val t oldw neww =
  if is_comb t && is_named "val" t && aconv (rand t) oldw then
    mk_comb(rator t, neww)
  else if is_comb t then
    mk_comb(repl_val (rator t) oldw neww, repl_val (rand t) oldw neww)
  else t in
let lterm_weight t =
  if val_word_exact t <> None then one_real
  else if is_binop rop_mul t then
    let (x,y) = dest_binop rop_mul t in
    if lterm_val_word x = None then x
    else if lterm_val_word y = None then y
    else failwith "lterm_weight"
  else failwith "lterm_weight" in
let bitval_real bv = mk_comb(ron, mk_comb(bitvalc, bv)) in
let parse_out_raw th target_out =
  let c = concl th in
  let (lhs0,rhs0) = dest_eq c in
  let lts = split_add lhs0 and rts = split_add rhs0 in
  let lhs_has_out = exists (fun t -> match val_word_exact t with
      Some w -> aconv w target_out | None -> false) lts in
  let (lts,rts,th) =
    if lhs_has_out then (lts,rts,th) else (rts,lts,SYM th) in
  let vl = List.filter (fun t -> match val_word_exact t with
      Some w -> aconv w target_out | None -> false) lts in
  if List.length vl <> 1 then failwith "out_lhs_val";
  let lhs_others = List.filter (fun t -> not (aconv t (hd vl))) lts in
  if List.length lhs_others <> 1 then failwith "out_lhs_carry";
  let (coeff_out, cvar_out, _) = parse_bitval_term (hd lhs_others) in
  let vus = List.filter (fun t -> val_word_exact t <> None) rts in
  if List.length vus <> 1 then failwith "out_rhs_val";
  let u_word = match val_word_exact (hd vus) with Some w -> w | None -> failwith "" in
  let rhs_others = List.filter (fun t -> not (aconv t (hd vus))) rts in
  let bits = ref [] and consts = ref [] in
  List.iter (fun t ->
    (try let (co,var,tm) = parse_bitval_term t in bits := (co,var,tm) :: !bits
     with _ ->
       if frees t = [] then consts := t :: !consts
       else failwith "out_rhs_term")) rhs_others;
  (u_word, coeff_out, cvar_out, List.rev !bits, List.rev !consts, th) in
let parse_add_raw th u_word =
  let c = concl th in
  let (lhs0,rhs0) = dest_eq c in
  let side_has_u ts u =
    List.length (List.filter (fun t ->
      match val_word_exact t with Some w -> aconv w u | None -> false) ts) = 1 in
  let (side_u, side_res, th) =
    if side_has_u (split_add rhs0) u_word then
      (split_add rhs0, split_add lhs0, th)
    else if side_has_u (split_add lhs0) u_word then
      (split_add lhs0, split_add rhs0, SYM th)
    else failwith "add_no_u" in
  let vus = List.filter (fun t -> match val_word_exact t with
      Some w -> aconv w u_word | None -> false) side_u in
  if List.length vus <> 1 then failwith "add_u_count";
  let u_terms = List.filter (fun t -> not (aconv t (hd vus))) side_u in
  let consts = ref [] and prev = ref None in
  List.iter (fun t ->
    (try
      let (co,var,tm) = parse_bitval_term t in
      if not (aconv (reduce_ground co) one_real) then failwith "add_prev_coeff";
      if !prev <> None then failwith "add_two_prev";
      prev := Some (var, tm)
    with Failure s when s = "not_bitval_term" ->
      if frees t = [] then consts := t :: !consts
      else failwith "add_u_term")
    ) u_terms;
  if List.length side_res <> 2 then failwith "add_res_arity";
  let vs = List.filter (fun t -> val_word_exact t <> None) side_res in
  if List.length vs <> 1 then failwith "add_res_val";
  let result_w = match val_word_exact (hd vs) with Some w -> w | None -> failwith "" in
  let resid = List.filter (fun t -> not (aconv t (hd vs))) side_res in
  if List.length resid <> 1 then failwith "add_res_carry";
  let (coeff_out, cvar_out, _) = parse_bitval_term (hd resid) in
  (u_word, result_w, coeff_out, cvar_out, !prev, List.rev !consts, th) in
let low_rule = prove
 (`!x y z:real. x + y = z ==> y = z - x`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC) in
let rec bitval_apps t =
  if is_bitval_app t then [t]
  else if is_comb t then bitval_apps (rator t) @ bitval_apps (rand t)
  else [] in
let rec cond_atoms t =
  if is_cond t then
    let (c,(x,y)) = dest_cond t in
    c :: (cond_atoms x @ cond_atoms y)
  else if is_comb t then cond_atoms (rator t) @ cond_atoms (rand t)
  else [] in
let flatmap f l = List.concat (List.map f l) in
let case_eqs_for conds asl2 =
  List.fold_right (fun c acc ->
    let negc = mk_neg c in
    let found =
      try Some (hd (List.filter (fun (_,th) -> concl th = c) asl2))
      with Failure _ ->
        (try Some (hd (List.filter (fun (_,th) -> concl th = negc) asl2))
         with Failure _ -> None) in
    match found with
    | None -> acc
    | Some (_,th) ->
        if concl th = c then EQT_INTRO th :: acc else EQF_INTRO th :: acc)
    conds [] in
let select_for s asl =
  let in_s t = exists (aconv t) s in
  let sel0 = List.filter (fun (_,th) ->
      is_real_eq_th th &&
      exists in_s (val_atoms (lhand (concl th)))) asl in
  let rec close_sel sel =
    let labels = List.map fst sel in
    let bts = uniq (flatmap (fun (_,th) -> bitval_apps (concl th)) sel) in
    let extra = List.filter (fun (lab,th) ->
        not (List.mem lab labels) && is_real_eq_th th &&
        let lbts = bitval_apps (lhand (concl th)) in
        exists (fun bt -> exists (aconv bt) bts) lbts) asl in
    if extra = [] then sel else close_sel (sel @ extra) in
  close_sel sel0 in
let find_norm_real_eqs asl pred =
  List.filter (fun (_,th) -> is_real_eq_th th && pred th) asl in
let chain_state = ref None in
let lt_tac g =
  let (asl,w) = g in
  let (goal_lhs, p_real) = dest_binop rop_lt w in
  let lterms = split_add goal_lhs in
  let info_list = List.mapi (fun i t ->
    match lterm_val_word t with
    | Some ow -> (ow, reduce_ground (lterm_weight t), t)
    | None -> failwith "goal_limb") lterms in
  let nlimb = List.length info_list in
  if nlimb = 0 then failwith "goal_limbs_zero";
  let out_words = List.map (fun (ow,wt,t) -> ow) info_list in
  let weights = List.map (fun (ow,wt,t) -> wt) info_list in
  let parse_out_word ow =
    let cands = find_norm_real_eqs asl (fun th -> contains_val_word th ow) in
    let parsed = List.map (fun (_,th) ->
      (try let thn = norm_eq th in Some (parse_out_raw thn ow)
       with _ -> None)) cands in
    List.filter_map (fun x -> x) parsed in
  let out_raw0 = parse_out_word (List.nth out_words 0) in
  let limb0_cands = List.filter (fun (_,_,_,bits,consts,_) ->
      List.length bits = 1 && consts = []) out_raw0 in
  if List.length limb0_cands <> 1 then failwith "out_limb0_ambig";
  let (_,_,_,bits0,_,th0) = hd limb0_cands in
  let (c0, bvar, _) = hd bits0 in
  let bval = bitval_real bvar in
  let out_infos = List.mapi (fun i ow ->
      if i = 0 then
        let (uword, co, cvar, bits, consts, th) = hd limb0_cands in
        (ow, List.nth weights i, uword, co, cvar, Some c0, None, th)
      else
        let cands = parse_out_word ow in
        let good = List.filter (fun (uword,co,cvar,bits,consts,th) ->
          consts = [] &&
          let bbits = List.filter (fun (_,v,_) -> aconv v bvar) bits in
          let obits = List.filter (fun (_,v,_) -> not (aconv v bvar)) bits in
          List.length bbits <= 1 && List.length obits <= 1 &&
          (match obits with
           | [] -> true
           | [(c,v,_)] -> aconv (reduce_ground c) one_real
           | _ -> false)) cands in
        if List.length good <> 1 then failwith "out_limb_ambig";
        let (uword, co, cvar, bits, _, th) = hd good in
        let bbits = List.filter (fun (_,v,_) -> aconv v bvar) bits in
        let obits = List.filter (fun (_,v,_) -> not (aconv v bvar)) bits in
        let mask = match bbits with
          | [] -> None
          | [(coef,_,_)] -> Some coef
          | _ -> failwith "mask_count" in
        let prev = match obits with
          | [] -> None
          | [(c,v,tm)] -> Some (v, tm)
          | _ -> failwith "prev_count" in
        (ow, List.nth weights i, uword, co, cvar, mask, prev, th)
    ) out_words in
  let parse_add_word uword =
    let cands = find_norm_real_eqs asl (fun th -> contains_val_word th uword) in
    let parsed = List.map (fun (_,th) ->
      (try let thn = norm_eq th in Some (parse_add_raw thn uword)
       with _ -> None)) cands in
    List.filter_map (fun x -> x) parsed in
  let add_chain = ref [] in
  let expected = ref bvar in
  let ok = ref true in
  for i = nlimb - 1 downto 0 do
    let ow = List.nth out_words i in
    let uword = let (_,_,uw,_,_,_,_,_) = List.nth out_infos i in uw in
    let cands = parse_add_word uword in
    let good = List.filter (fun (u_word,result_w,co,cvar,prev,consts,th) ->
      aconv u_word uword && aconv cvar !expected) cands in
    if List.length good <> 1 then begin
      ok := false
    end else begin
      let (_,result_w,co,cvar,prev,consts,th) = hd good in
      add_chain := (i, result_w, co, cvar, prev, consts, th) :: !add_chain;
      (match prev with Some (pv,_) -> expected := pv | None -> ())
    end
  done;
  if not !ok then failwith "add_chain";
  let add_list = !add_chain in
  if List.length add_list <> nlimb then failwith "add_len";
  (* Build E1/E2 terms *)
  let lterm_arr = Array.of_list lterms in
  let out_arr = Array.of_list out_infos in
  let add_arr = Array.of_list add_list in
  let u_exprs = Array.init nlimb (fun i ->
    let (ow,wt,uw,_,_,_,_,_) = out_arr.(i) in
    repl_val lterm_arr.(i) ow uw) in
  let u_expr = mk_rsum (Array.to_list u_exprs) in
  let c_coeffs = Array.init nlimb (fun i ->
    let (_,wt,_,_,_,mask,_,_) = out_arr.(i) in
    match mask with None -> zero_real | Some co -> gmul wt co) in
  let c_term = Array.fold_left gadd zero_real c_coeffs in
  let (_,wt_last,_,co_last,cvar_last,_,_,_) = out_arr.(nlimb-1) in
  let pow2_out = gmul wt_last co_last in
  let c_last_val = bitval_real cvar_last in
  let e1_lhs = mk_binop rop_add goal_lhs (mk_binop rop_mul pow2_out c_last_val) in
  let e1_rhs = mk_binop rop_add u_expr (mk_binop rop_mul c_term bval) in
  let e1_tm = mk_eq(e1_lhs, e1_rhs) in
  let e1_eq_ths = List.map (fun i ->
    let (_,_,_,_,_,_,_,th) = out_arr.(i) in th) (List.init nlimb (fun i -> i)) in
  let derive_eq eq_ths target =
    let conjs = end_itlist (fun a b -> CONJ a b) eq_ths in
    let imp_tm = mk_imp(concl conjs, target) in
    let imp_th = prove(imp_tm, fun gg ->
      DISCH_THEN(fun th ->
        EVERY (List.map MP_TAC (CONJUNCTS th)) THEN
        REAL_ARITH_TAC) gg) in
    MP imp_th conjs in
  let e1_th = derive_eq e1_eq_ths e1_tm in
  let w_expr = mk_rsum (Array.to_list (Array.init nlimb (fun i ->
    let (ow,_,_,_,_,_,_,_) = out_arr.(i) in
    let (_,result_w,_,_,_,_,_) = add_arr.(i) in
    repl_val lterm_arr.(i) ow result_w))) in
  let madd = Array.fold_left gadd zero_real (Array.init nlimb (fun i ->
    let (_,wt,_,_,_,_,_,_) = out_arr.(i) in
    let (_,_,_,_,_,consts,_) = add_arr.(i) in
    gmul wt (mk_rsum consts))) in
  let (_,wt_last_a,_,_,_,_,_,_) = out_arr.(nlimb-1) in
  let (_,_,co_last_a,_,_,_,_) = add_arr.(nlimb-1) in
  let pow2_add = gmul wt_last_a co_last_a in
  let e2_lhs = mk_binop rop_add w_expr (mk_binop rop_mul pow2_add bval) in
  let e2_rhs = mk_binop rop_add u_expr madd in
  let e2_tm = mk_eq(e2_lhs, e2_rhs) in
  let e2_eq_ths = List.map (fun i ->
    let (_,_,_,_,_,_,th) = add_arr.(i) in th) (List.init nlimb (fun i -> i)) in
  if not (aconv madd c_term) then
    failwith ("Madd_ne_C: " ^ string_of_term madd ^ " vs " ^ string_of_term c_term);
  if not (aconv pow2_out pow2_add) then failwith "pow2_mismatch";
  let pow2_expected = reduce_ground (mk_comb(mk_comb(`(pow):real->num->real`, `&2:real`), mk_small_numeral 384)) in
  if not (aconv pow2_out pow2_expected) then
    failwith ("pow2_bad: " ^ string_of_term pow2_out ^ " vs " ^ string_of_term pow2_expected);
  let e2_th = derive_eq e2_eq_ths e2_tm in
  (* ground relations *)
  let p_num = rand p_real in
  if not (is_comb p_real && is_named "real_of_num" p_real) then failwith "p_real_not_num";
  if not (is_comb c_term && is_named "real_of_num" c_term) then failwith "C_not_num";
  let c_plus_p = prove(mk_eq(mk_binop rop_add c_term p_real, pow2_out),
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    REWRITE_TAC[p_384] THEN CONV_TAC NUM_REDUCE_CONV) in
  let c_lt_p = prove(mk_binop rop_lt c_term p_real,
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    REWRITE_TAC[p_384] THEN CONV_TAC NUM_REDUCE_CONV) in
  let c_nonneg = prove(mk_binop rop_le zero_real c_term,
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN CONV_TAC NUM_REDUCE_CONV) in
  let mk_bound_lt expr =
    prove(mk_binop rop_lt expr pow2_out, BOUNDER_TAC[]) in
  let mk_bound_nonneg expr =
    prove(mk_binop rop_le zero_real expr, BOUNDER_TAC[]) in
  let t_lt = mk_bound_lt goal_lhs in
  let u_lt = mk_bound_lt u_expr in
  let w_lt = mk_bound_lt w_expr in
  let w_nonneg = mk_bound_nonneg w_expr in
  let arith_lemma = prove(
    `!T U W C P2 P:real. !(bb:bool) (cc:bool).
       T + P2 * &(bitval cc) = U + C * &(bitval bb)
       ==> W + P2 * &(bitval bb) = U + C
       ==> C + P = P2 ==> C < P ==> &0 <= C
       ==> T < P2 ==> U < P2 ==> W < P2 ==> &0 <= W
       ==> T < P`,
    REPEAT GEN_TAC THEN BOOL_CASES_TAC `bb:bool` THEN
    BOOL_CASES_TAC `cc:bool` THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN REPEAT STRIP_TAC THEN
    ASM_REAL_ARITH_TAC) in
  let inst = ISPECL [goal_lhs; u_expr; w_expr; c_term; pow2_out; p_real;
                     bvar; cvar_last] arith_lemma in
  let th = MP inst e1_th in
  let th = MP th e2_th in
  let th = MP th c_plus_p in
  let th = MP th c_lt_p in
  let th = MP th c_nonneg in
  let th = MP th t_lt in
  let th = MP th u_lt in
  let th = MP th w_lt in
  let th = MP th w_nonneg in
  let t_nonneg = prove(mk_binop rop_le zero_real goal_lhs, BOUNDER_TAC[]) in
  let bit_eq_lemma = prove(
    `!T U W C P2 P:real. !(bb:bool) (cc:bool).
       T + P2 * &(bitval cc) = U + C * &(bitval bb)
       ==> W + P2 * &(bitval bb) = U + C
       ==> C + P = P2 ==> C < P ==> &0 <= C
       ==> T < P2 ==> U < P2 ==> W < P2 ==> &0 <= W ==> &0 <= T
       ==> &(bitval cc) = &(bitval bb)`,
    REPEAT GEN_TAC THEN BOOL_CASES_TAC `bb:bool` THEN
    BOOL_CASES_TAC `cc:bool` THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN REPEAT STRIP_TAC THEN
    ASM_REAL_ARITH_TAC) in
  let binst = ISPECL [goal_lhs; u_expr; w_expr; c_term; pow2_out; p_real;
                      bvar; cvar_last] bit_eq_lemma in
  let bth = MP binst e1_th in
  let bth = MP bth e2_th in
  let bth = MP bth c_plus_p in
  let bth = MP bth c_lt_p in
  let bth = MP bth c_nonneg in
  let bth = MP bth t_lt in
  let bth = MP bth u_lt in
  let bth = MP bth w_lt in
  let bth = MP bth w_nonneg in
  let bth = MP bth t_nonneg in
  let tadd_lemma = prove(
    `!(tt:real) (uu:real) (pp:real) (p22:real) (cc:real). !(bb:bool).
       tt + p22 * &(bitval bb) = uu + cc * &(bitval bb)
       ==> cc + pp = p22
       ==> tt + pp * &(bitval bb) = uu`,
    REPEAT GEN_TAC THEN BOOL_CASES_TAC `bb:bool` THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN STRIP_TAC THEN
    ASM_REAL_ARITH_TAC) in
  let e1_bc = REWRITE_RULE[bth] e1_th in
  let tadd_inst = ISPECL [goal_lhs; u_expr; p_real; pow2_out; c_term; bvar]
    tadd_lemma in
  let tadd = MP tadd_inst e1_bc in
  let tadd = MP tadd c_plus_p in
  let p_num_real = reduce_ground (mk_binop rop_sub pow2_out c_term) in
  let p_eq_pnum = prove(mk_eq(p_real, p_num_real),
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    REWRITE_TAC[p_384] THEN CONV_TAC NUM_REDUCE_CONV) in
  let tadd_th = REWRITE_RULE[p_eq_pnum] tadd in
  let p_nonzero = prove(mk_neg(mk_eq(p_num_real, zero_real)),
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN CONV_TAC NUM_REDUCE_CONV) in
  chain_state := Some (goal_lhs, u_expr, bvar, p_num_real, p_nonzero, tadd_th);
  ACCEPT_TAC th g in
let cong_tac g =
  let (t_goal, u_expr, bvar, p_num_real, p_nonzero, tadd_th) =
    match !chain_state with
    | Some x -> x
    | None -> failwith "no_chain_state" in
  let drop_cong_lemma = prove(
    `!(tv:real) (uv:real) (av:real) (pv:real) (p2v:real). !(bb:bool).
       integer(p2v) ==> ~(pv = &0)
       ==> tv + pv * &(bitval bb) = uv
       ==> (integer((p2v * tv - av) / pv) <=> integer((p2v * uv - av) / pv))`,
    REPEAT GEN_TAC THEN REPEAT STRIP_TAC THEN
    SUBGOAL_THEN `(p2v * uv - av) / pv =
                  (p2v * tv - av) / pv + p2v * &(bitval bb)`
      (fun th -> REWRITE_TAC[th]) THENL
    [ UNDISCH_TAC `~(pv:real = &0)` THEN
      UNDISCH_TAC `tv + pv * &(bitval bb) = uv` THEN
      CONV_TAC REAL_FIELD;
      SUBGOAL_THEN `integer(p2v * &(bitval bb))` ASSUME_TAC THENL
      [ MATCH_MP_TAC INTEGER_MUL THEN CONJ_TAC THENL
        [ FIRST_ASSUM ACCEPT_TAC;
          MATCH_ACCEPT_TAC (SPEC `bitval(bb:bool)` (CONJUNCT1 INTEGER_CLOSED)) ];
        ASM_SIMP_TAC[INTEGER_ADD_EQ] ] ]) in
  let all_conds = uniq (cond_atoms (snd g)) in
  let swap_to_u gg2 =
    let (asl2,w2) = gg2 in
    match w2 with
    | Comb(Const("integer",_), arg) ->
        let (numer, denom) = dest_binop rop_div arg in
        let (p2t, a_term) = dest_binop rop_sub numer in
        let (p2_term, t_term) = dest_binop rop_mul p2t in
        if not (aconv t_term t_goal) then failwith "cong_t_mismatch";
        if not (aconv denom p_num_real) then failwith "cong_p_mismatch";
        let p2_int = prove(mk_comb(`integer:real->bool`, p2_term),
          REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
          REWRITE_TAC[INTEGER_CLOSED]) in
        let inst = ISPECL [t_term; u_expr; a_term; denom; p2_term; bvar]
          drop_cong_lemma in
        let iff = MP inst p2_int in
        let iff = MP iff p_nonzero in
        let iff = MP iff tadd_th in
        (REWRITE_TAC[iff] THEN
         ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
         DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
         REAL_INTEGER_TAC) gg2
    | _ -> failwith "cong_goal_shape" in
  let after_rw gg =
    (EXPAND_TAC "a" THEN
     REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; p_384] THEN
     CONV_TAC(ONCE_DEPTH_CONV REAL_RAT_EQ_CONV) THEN REWRITE_TAC[] THEN
     CONV_TAC NUM_REDUCE_CONV THEN ASM_REWRITE_TAC[] THEN
     swap_to_u) gg in
  let rec split cs =
    match cs with
    | [] -> after_rw
    | c::rest -> ASM_CASES_TAC c THEN split rest in
  split all_conds g in
let body =
  MATCH_MP_TAC(TAUT `((((t < p_384 /\ (2 EXP 384 * t == a) (mod p_384))) ==> ((t = (inverse_mod p_384 (2 EXP 384) * a) MOD p_384))) /\ ((t < p_384 /\ (2 EXP 384 * t == a) (mod p_384)))) ==> ((t = (inverse_mod p_384 (2 EXP 384) * a) MOD p_384))`) THEN
  CONJ_TAC THENL
  [ STRIP_TAC THEN CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
    CONJ_TAC THENL
    [ ASM_REWRITE_TAC[];
      FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
       `(e * t == a) (mod p)
        ==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
      REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
      REWRITE_TAC[p_384] THEN CONV_TAC NUM_REDUCE_CONV];
    ALL_TAC ] THEN
  CONJ_TAC THENL
  [ REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES] THEN lt_tac;
    cong_tac ] in
body)) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_DEAMONT_P384_ALT_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
