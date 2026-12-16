open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_deamont_p256_alt_mc = define_from_elf "bignum_deamont_p256_alt_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p256/bignum_deamont_p256_alt.o";;
let bignum_deamont_p256_alt_tmc = define_trimmed "bignum_deamont_p256_alt_tmc" bignum_deamont_p256_alt_mc;;
let BIGNUM_DEAMONT_P256_ALT_EXEC = X86_MK_CORE_EXEC_RULE bignum_deamont_p256_alt_tmc;;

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
        nonoverlapping (word pc,0xeb) (z,8 * 4)
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_deamont_p256_alt_tmc) /\
                  read RIP s = word pc /\
                  C_ARGUMENTS [z; x] s /\
                  bignum_from_memory (x,4) s = a)
             (\s. read RIP s = word (pc + 0xea) /\
                  bignum_from_memory (z,4) s =
                  (inverse_mod p_256 (2 EXP 256) * a) MOD p_256)
             (MAYCHANGE [RIP; RSI; RAX; RCX; RDX; R8; R9; R10; R11] ,,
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
MAP_EVERY (fun n ->
X86_STEPS_TAC BIGNUM_DEAMONT_P256_ALT_EXEC [n] THEN
RULE_ASSUM_TAC(REWRITE_RULE[WORD_RULE
`word_sub x (word_neg y):int64 = word_add x y`]) THEN
TRY(ACCUMULATE_ARITH_TAC("s"^string_of_int n)))
(1--72) THEN
RULE_ASSUM_TAC(REWRITE_RULE[WORD_NEG_NEG]) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
(let mask_val = prove
 (`(!p x:int64. &(val(word_and x (word_neg (word(bitval p))))):real = &(val x) * &(bitval p)) /\
   (!p x:int64. &(val(word_and (word_neg (word(bitval p))) x)):real = &(val x) * &(bitval p))`,
  REPEAT STRIP_TAC THEN BOOL_CASES_TAC `p:bool` THEN
  ASM_REWRITE_TAC[WORD_AND_MASK; COND_CLAUSES; VAL_WORD_0;
                  BITVAL_CLAUSES; REAL_MUL_RZERO; REAL_MUL_RID]) in
let vub_gen = prove
 (`&(val(a:N word)):real <= &2 pow dimindex(:N) - &1`,
  REWRITE_TAC[REAL_LE_SUB_LADD; REAL_OF_NUM_CLAUSES] THEN
  REWRITE_TAC[ARITH_RULE `a + 1 <= b <=> a < b`; VAL_BOUND]) in
let bub = prove(`!b. &(bitval b):real <= &1`,
  REWRITE_TAC[REAL_OF_NUM_LE; BITVAL_BOUND]) in
let mk_vub a =
  let th = ISPEC a (GEN_ALL vub_gen) in
  CONV_RULE (RAND_CONV
    (LAND_CONV (RAND_CONV (!word_SIZE_CONV) THENC REAL_RAT_POW_CONV) THENC
     REAL_RAT_SUB_CONV)) th in
let low_rule = prove
 (`!x y z:real. x + y = z ==> y = z - x`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC) in
let is_named n t = is_comb t && is_const (rator t) &&
  fst(dest_const (rator t)) = n in
let is_val_app t = is_named "val" t in
let is_bitval_app t = is_named "bitval" t in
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
let rec cond_atoms t =
  if is_cond t then
    let (c,(x,y)) = dest_cond t in
    c :: (cond_atoms x @ cond_atoms y)
  else if is_comb t then cond_atoms (rator t) @ cond_atoms (rand t)
  else [] in
let rec bitval_apps t =
  if is_bitval_app t then [t]
  else if is_comb t then bitval_apps (rator t) @ bitval_apps (rand t)
  else [] in
let uniq l = rev_itlist (fun t acc ->
  if exists (aconv t) acc then acc else t::acc) l [] in
let flatmap f l = List.concat (List.map f l) in
let is_real_eq_th th =
  try is_eq (concl th) && type_of (lhand (concl th)) = `:real`
  with _ -> false in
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
let bounds_for w sel =
  let thms = flatmap (fun (_,th) -> [concl th]) sel in
  let vterms = uniq (val_atoms w @ flatmap val_atoms thms) in
  let bterms = uniq (bitval_apps w @ flatmap bitval_apps thms) in
  List.map (fun t -> CONJ (SPEC t REAL_POS) (mk_vub (rand t))) vterms @
  List.map (fun t -> CONJ (SPEC t REAL_POS) (SPEC (rand t) bub)) bterms in
let lt_tac g =
  let (asl,w) = g in
  let s_vals = uniq (val_atoms w) in
  let sel = select_for s_vals asl in
  let bounds = bounds_for w sel in
  let all_ths = List.map snd sel @ bounds in
  let conds = uniq (cond_atoms w) in
  let finish g =
    let (asl2,_) = g in
    let case_eqs = case_eqs_for conds asl2 in
    let mps = List.map (fun th -> MP_TAC th) all_ths in
    EVERY (mps @ [
      REWRITE_TAC (case_eqs @ [COND_CLAUSES; BITVAL_CLAUSES]);
      REWRITE_TAC [mask_val; VAL_WORD_BITVAL];
      REWRITE_TAC [VAL_WORD; DIMINDEX_64; REAL_OF_NUM_POW];
      CONV_TAC NUM_REDUCE_CONV;
      REAL_ARITH_TAC ]) g in
  let rec split_all cs =
    match cs with
    | [] -> finish
    | c::rest -> ASM_CASES_TAC c THEN split_all rest in
  (split_all conds) g in
let cong_tac g =
  let all_conds = uniq (cond_atoms (snd g)) in
  let after_rw gg =
    let (asl2,w) = gg in
    let ceqs = case_eqs_for all_conds asl2 in
    let s_vals = uniq (val_atoms w) in
    let sel = select_for s_vals asl2 in
    let low_rws =
      List.fold_right (fun (_,th) acc ->
        let th' = REWRITE_RULE (ceqs @ [BITVAL_CLAUSES; mask_val;
                   VAL_WORD_BITVAL; VAL_WORD; DIMINDEX_64]) th in
        let rw = MATCH_MP low_rule th' in
        rw :: acc) sel [] in
    (EXPAND_TAC "a" THEN
     REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; p_256] THEN
     CONV_TAC(ONCE_DEPTH_CONV REAL_RAT_EQ_CONV) THEN REWRITE_TAC[] THEN
     ONCE_REWRITE_TAC[REAL_ARITH `a:real <= b + c <=> a - c <= b`] THEN
     CONV_TAC NUM_REDUCE_CONV THEN
     REWRITE_TAC low_rws THEN
     REWRITE_TAC[mask_val; VAL_WORD_BITVAL] THEN
     REWRITE_TAC[VAL_WORD; DIMINDEX_64; REAL_OF_NUM_POW] THEN
     CONV_TAC NUM_REDUCE_CONV THEN
     ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
     DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
     REAL_INTEGER_TAC) gg in
  let rec split cs =
    match cs with
    | [] -> (fun gg ->
        let (asl2,_) = gg in
        let ceqs = case_eqs_for all_conds asl2 in
        (REWRITE_TAC (ceqs @ [COND_CLAUSES; BITVAL_CLAUSES;
           mask_val; VAL_WORD_BITVAL; VAL_WORD; DIMINDEX_64]) THEN after_rw) gg)
    | c::rest -> ASM_CASES_TAC c THEN split rest in
  split all_conds g in
MATCH_MP_TAC(TAUT `(((t < p_256 /\ (2 EXP 256 * t == a) (mod p_256)) ==> (t = (inverse_mod p_256 (2 EXP 256) * a) MOD p_256)) /\ (t < p_256 /\ (2 EXP 256 * t == a) (mod p_256))) ==> (t = (inverse_mod p_256 (2 EXP 256) * a) MOD p_256)`) THEN
CONJ_TAC THENL
[ STRIP_TAC THEN CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
  CONJ_TAC THENL
   [ASM_REWRITE_TAC[];
    FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
     `(e * t == a) (mod p)
      ==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
    REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
    REWRITE_TAC[p_256] THEN CONV_TAC NUM_REDUCE_CONV];
  ALL_TAC ] THEN
CONJ_TAC THENL
[ REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; p_256] THEN
  lt_tac;
  cong_tac ])) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_DEAMONT_P256_ALT_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
