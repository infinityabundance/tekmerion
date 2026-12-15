open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_cmadd_mc = define_from_elf "bignum_cmadd_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd.o";;
let bignum_cmadd_tmc = define_trimmed "bignum_cmadd_tmc" bignum_cmadd_mc;;
let BIGNUM_CMADD_EXEC = X86_MK_CORE_EXEC_RULE bignum_cmadd_tmc;;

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
`!p z d c n x a pc.
        nonoverlapping (word pc,0x80) (z,8 * val p) /\
        (x = z \/ nonoverlapping(x,8 * val n) (z,8 * val p))
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
                  read RIP s = word(pc + 0x1) /\
                  C_ARGUMENTS [p;z;c;n;x] s /\
                  bignum_from_memory(z,val p) s = d /\
                  bignum_from_memory(x,val n) s = a)
             (\s. read RIP s = word(pc + 0x7e) /\
                  bignum_from_memory (z,val p) s =
                  lowdigits (d + val c * a) (val p) /\
                  (val n <= val p
                   ==> C_RETURN s = word(highdigits (d + val c * a) (val p))))
             (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
              MAYCHANGE [memory :> bignum(z,val p)])
`
;;
Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;
g capture_goal;;
(try e (
(
let () = Printexc.record_backtrace true in
let CMADD_BYTES64_BRIDGE = prove
 (`!base:int64 p (s:x86state).
     read (memory :> bytes (base,8 * p)) s =
     nsum {j | j < p}
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add base (word (8 * j)))) s))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY]) in
let CMADD_BIGNUM_NSUM = prove
 (`!base:int64 p (s:x86state).
     bignum_from_memory (base,p) s =
     nsum {j | j < p}
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add base (word (8 * j)))) s))`,
  REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; CMADD_BYTES64_BRIDGE]) in
let () = Printf.printf "H_CMADD_BIGNUM_NSUM_OK\n%!" in
let CMADD_BIGDIGIT_BYTES64 = prove
 (`!base:int64 len i (v:num) (s:x86state).
     read (memory :> bytes (base,8 * len)) s = v /\ i < len
     ==> bigdigit v i =
         val (read (memory :> bytes64 (word_add base (word (8 * i)))) s)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (SUBST1_TAC o SYM) ASSUME_TAC) THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  ASM_SIMP_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY]) in
let WITHIN_ARRAY_NONOVERLAPPING = prove
 (`!base:int64 p i j:num.
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(i = j)
     ==> nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `i < j` THENL
   [SUBGOAL_THEN
     `nonoverlapping ((word (val (base:int64) + 8 * i)):int64,8)
                    ((word (val base + 8 * j)):int64,8)`
      ASSUME_TAC THENL
     [REWRITE_TAC[GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
      MATCH_MP_TAC NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH THEN
      DISJ1_TAC THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC];
      ALL_TAC] THEN
    POP_ASSUM MP_TAC THEN REWRITE_TAC[WORD_ADD; WORD_VAL];
    SUBGOAL_THEN
     `nonoverlapping ((word (val (base:int64) + 8 * j)):int64,8)
                    ((word (val base + 8 * i)):int64,8)`
      ASSUME_TAC THENL
     [REWRITE_TAC[GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
      MATCH_MP_TAC NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH THEN
      DISJ1_TAC THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC];
      ALL_TAC] THEN
    POP_ASSUM MP_TAC THEN
    REWRITE_TAC[WORD_ADD; WORD_VAL] THEN
    REWRITE_TAC[NONOVERLAPPING_SYM]]) in
let CMADD_ORTHOGONAL_BYTES64 = prove
 (`!a:int64 b:int64.
     nonoverlapping (a,8) (b,8)
     ==> orthogonal_components (bytes64 a) (bytes64 b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bytes64] THEN
  MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_LEFT THEN
  MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_RIGHT THEN
  REWRITE_TAC[ORTHOGONAL_COMPONENTS_BYTES; DIMINDEX_64] THEN
  UNDISCH_TAC `nonoverlapping (a:int64,8) (b:int64,8)` THEN
  REWRITE_TAC[nonoverlapping; DIMINDEX_64] THEN DISCH_TAC THEN
  ASM_REWRITE_TAC[]) in
let CMADD_MEMORY_BYTES64_ORTHOGONAL = prove
 (`!a:int64 b:int64.
     nonoverlapping (a,8) (b,8)
     ==> orthogonal_components (memory :> bytes64 a) (memory :> bytes64 b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT THEN
  CONJ_TAC THENL
   [ CONV_TAC VALID_COMPONENT_CONV ;
     MATCH_MP_TAC CMADD_ORTHOGONAL_BYTES64 THEN FIRST_ASSUM ACCEPT_TAC ]) in
let CMADD_STORE_STABILITY = prove
 (`!base:int64 p i j v (s:x86state).
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(j = i)
     ==> read (memory :> bytes64 (word_add base (word (8 * j))))
           (write (memory :> bytes64 (word_add base (word (8 * i)))) v s) =
         read (memory :> bytes64 (word_add base (word (8 * j)))) s`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `orthogonal_components
      (memory :> bytes64 (word_add base (word (8 * i))))
      (memory :> bytes64 (word_add base (word (8 * j))))` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_MEMORY_BYTES64_ORTHOGONAL THEN
     MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
     ASM_REWRITE_TAC[] THEN ASM_MESON_TAC[] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
  ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[]) in
let CMADD_POINTWISE_FRAME = prove
 (`!base:int64 p i znew:num (s:x86state) (s':x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      read (memory :> bytes64 (word_add base (word (8 * i)))) s' = word znew /\
      (!j:num. j < p /\ ~(j = i)
               ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                   read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p)) s' =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM MP_TAC THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY] THEN
  DISCH_TAC THEN
  ABBREV_TAC `f = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)` THEN
  ABBREV_TAC `f' = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s')` THEN
  SUBGOAL_THEN `f i = 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)`
    ASSUME_TAC THENL
   [EXPAND_TAC "f" THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `nsum {j:num | j < p} f = f i + R`
    (LABEL_TAC "H1") THENL
   [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f = f i + nsum ({j:num | j < p} DELETE i) f`
    (LABEL_TAC "D1") THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `nsum ({j:num | j < p} DELETE i) f = R` ASSUME_TAC THENL
   [SUBGOAL_THEN `f i + nsum ({j:num | j < p} DELETE i) f = f i + R` MP_TAC
      THENL
     [MATCH_MP_TAC EQ_TRANS THEN
      EXISTS_TAC `nsum {j:num | j < p} f` THEN CONJ_TAC THENL
       [ONCE_REWRITE_TAC[EQ_SYM_EQ] THEN REMOVE_THEN "D1" MATCH_ACCEPT_TAC;
        REMOVE_THEN "H1" MATCH_ACCEPT_TAC];
      REWRITE_TAC[EQ_ADD_LCANCEL] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f' = f' i + nsum ({j:num | j < p} DELETE i) f'`
    ASSUME_TAC THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `f' i = 2 EXP (64 * i) * znew` ASSUME_TAC THENL
   [EXPAND_TAC "f'" THEN REWRITE_TAC[] THEN
    ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum ({j:num | j < p} DELETE i) f' = nsum ({j:num | j < p} DELETE i) f`
    ASSUME_TAC THENL
   [MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN
    REWRITE_TAC[IN_DELETE; IN_ELIM_THM] THEN STRIP_TAC THEN
    EXPAND_TAC "f'" THEN EXPAND_TAC "f" THEN REWRITE_TAC[] THEN
    AP_TERM_TAC THEN AP_TERM_TAC THEN
    FIRST_X_ASSUM(MP_TAC o SPEC `j:num`) THEN
    DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  ASM_REWRITE_TAC[]) in
let () = Printf.printf "LEM_OLD_OK\n%!" in
let CMADD_WORD_SUB_WORD = prove
 (`!a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word (a - b):int64 = word_sub (word a) (word b)` ASSUME_TAC THENL
   [ASM_SIMP_TAC[WORD_SUB]; ASM_REWRITE_TAC[]]) in
let () = Printf.printf "LEM_WORD_OK\n%!" in
let WITHIN_ARRAY_NONOVERLAPPING_0 = prove
 (`!base:int64 p j:num.
     8 * p < 2 EXP 64 /\ j < p /\ ~(j = 0)
     ==> nonoverlapping (word_add base (word 0),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `nonoverlapping (word_add (base:int64) (word (8 * 0)),8)
                             (word_add (base:int64) (word (8 * j)),8)` MP_TAC THENL
   [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
     EXISTS_TAC `p:num` THEN
     REPEAT CONJ_TAC THENL
      [ ASM_ARITH_TAC ; ASM_ARITH_TAC ; ASM_ARITH_TAC ; ASM_MESON_TAC[] ] ;
     REWRITE_TAC[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]]) in
let () = Printf.printf "LEM_WITHIN_OK\n%!" in
let CMADD_POINTWISE_FRAME_0 = prove
 (`!base:int64 p znew:num (s:x86state) (s':x86state) R.
     0 < p /\
     znew < 2 EXP 64 /\
     read (memory :> bytes64 base) s' = word znew /\
     (!j:num. j < p /\ ~(j = 0)
              ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                  read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
     read (memory :> bytes (base,8 * p)) s =
       val (read (memory :> bytes64 base) s) + R
     ==> read (memory :> bytes (base,8 * p)) s' = znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `znew:num = 2 EXP (64 * 0) * znew` SUBST1_TAC THENL
   [ REWRITE_TAC[ARITH_RULE `64 * 0 = 0`; EXP; MULT_CLAUSES] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`base:int64`; `p:num`; `0:num`; `znew:num`;
             `s:x86state`; `s':x86state`; `R:num`] CMADD_POINTWISE_FRAME) THEN
  REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     ASM_REWRITE_TAC[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0] ;
     FIRST_ASSUM ACCEPT_TAC ;
     ASM_REWRITE_TAC[ARITH_RULE `8 * 0 = 0`; ARITH_RULE `64 * 0 = 0`;
                     WORD_ADD_0; EXP; MULT_CLAUSES]] ) in
let () = Printf.printf "LEM_FRAME0_OK\n%!" in
let CMADD_CARRY_ALGEBRA = prove
 (`!B z l h znew d R X c bb:num.
     B = 2 EXP 64 /\ z + l = B * bb + znew /\
     l + B * h = X * c /\ d = z + R
     ==> znew + R + B * (h + bb) = d + c * X`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ z + l = B * bb + znew /\
    l + B * h = X * c /\ d = z + R
    ==> znew + R + B * (h + bb) = d + c * X`)) in
let CMADD_NO_BOUND = prove
 (`!pc z p:num.
     nonoverlapping_modulo (2 EXP 64) (pc,128) (z,8 * p) /\ 0 < p
     ==> 8 * p < 2 EXP 64`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `128 + 8 * p <= 2 EXP 64` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`2 EXP 64`; `pc:num`; `128`; `z:num`; `8 * p`] NONOVERLAPPING_IMP_SMALL_2) THEN
     REPEAT CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        CONV_TAC NUM_REDUCE_CONV ;
        CONV_TAC NUM_REDUCE_CONV ;
        ASM_ARITH_TAC ] ;
     ASM_ARITH_TAC ]) in
let () = Printf.printf "LEM_ALG_OK\n%!" in
let CMADD_AC_CLOSE = fun g ->
  let (_,w) = g in
  try
    let (l,r) = dest_eq w in
    ACCEPT_TAC (AC ADD_AC (mk_eq (l,r))) g
  with _ -> Printf.printf "ACCLOSE_FAIL: %s\n%!" (string_of_term w); ALL_TAC g in
let CMADD_WORD_ADD_WORD = prove
 (`!a b:num. word_add (word a:int64) (word b) = word (a + b)`,
  REWRITE_TAC[WORD_ADD]) in
let () = Printf.printf "H_CMADD_WORD_ADD_WORD_OK\n%!" in
let CMADD_SUB_NEG_BITVAL = prove
 (`!h:int64 (b:bool).
     val h + bitval b < 2 EXP 64
     ==> val (word_sub h (word_neg (word (bitval b):int64))) = val h + bitval b`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_sub (h:int64) (word_neg (word (bitval b):int64)) =
                word_add h (word (bitval b))` SUBST1_TAC THENL
   [ CONV_TAC WORD_RULE ;
     ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; DIMINDEX_64; MOD_LT] ]) in
let () = Printf.printf "H_CMADD_SUB_NEG_BITVAL_OK\n%!" in
let CMADD_HIGH_BOUND = prove
 (`!B h L c xj:num.
     B = 2 EXP 64 /\ c < B /\ xj < B /\ L + B * h = c * xj
     ==> h + 1 < B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `1 < B` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBGOAL_THEN `c <= B - 1 /\ xj <= B - 1` STRIP_ASSUME_TAC THENL
   [ ASM_MESON_TAC[ARITH_RULE `!x y:num. x < y ==> x <= y - 1`] ; ALL_TAC ] THEN
  SUBGOAL_THEN `c * xj <= (B - 1) * (B - 1)` ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(B - 1) * (B - 1) < B * (B - 1)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[LT_MULT_RCANCEL;
       ARITH_RULE `!B:num. 1 < B ==> B - 1 < B /\ ~(B - 1 = 0)`] ; ALL_TAC ] THEN
  ASM_CASES_TAC `h + 1 < B` THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     SUBGOAL_THEN `B <= h + 1` ASSUME_TAC THENL
      [ ASM_MESON_TAC[NOT_LT] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B - 1 <= h` ASSUME_TAC THENL
      [ ASM_MESON_TAC[ARITH_RULE `!B h:num. B <= h + 1 ==> B - 1 <= h`] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B * (B - 1) <= B * h` ASSUME_TAC THENL
      [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[LE_REFL] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B * h <= c * xj` ASSUME_TAC THENL
      [ ASM_MESON_TAC[ARITH_RULE `!L t u:num. L + t = u ==> t <= u`] ; ALL_TAC ] THEN
     SUBGOAL_THEN `B * (B - 1) <= (B - 1) * (B - 1)` ASSUME_TAC THENL
      [ ASM_MESON_TAC[LE_TRANS] ; ALL_TAC ] THEN
     ASM_MESON_TAC[NOT_LT] ]) in
let () = Printf.printf "H_CMADD_HIGH_BOUND_OK\n%!" in
let CMADD_PRES_ALGEBRA = prove
 (`!B P Q r m b0 b1 A L h c xj b2 N r11new d Pj Pj1 B0 R B1:num.
     B = 2 EXP 64 /\ Q = P * B /\
     r + m + b0 = B * b1 + A /\
     L + B * h = c * xj /\
     L + A = B * b2 + N /\
     r11new = h + b1 /\
     Pj1 = Pj + P * xj /\
     B0 = P * m + R /\
     B1 = P * N + R /\
     B0 + P * (r + b0) = d + c * Pj
     ==> B1 + Q * (r11new + b2) = d + c * Pj1`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ Q = P * B /\
    r + m + b0 = B * b1 + A /\
    L + B * h = c * xj /\
    L + A = B * b2 + N /\
    r11new = h + b1 /\
    Pj1 = Pj + P * xj /\
    B0 = P * m + R /\
    B1 = P * N + R /\
    B0 + P * (r + b0) = d + c * Pj
    ==> B1 + Q * (r11new + b2) = d + c * Pj1`)) in
let () = Printf.printf "H_CMADD_PRES_ALGEBRA_OK\n%!" in
let CMADD_TAIL_ALGEBRA = prove
 (`!B P Q zold znew b0 b1 R MB0 MB3 d ca:num.
     B = 2 EXP 64 /\ Q = P * B /\
     zold + b0 = B * b1 + znew /\
     MB0 = P * zold + R /\ MB3 = P * znew + R /\
     MB0 + P * b0 = d + ca
     ==> MB3 + Q * b1 = d + ca`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ Q = P * B /\
    zold + b0 = B * b1 + znew /\
    MB0 = P * zold + R /\ MB3 = P * znew + R /\
    MB0 + P * b0 = d + ca
    ==> MB3 + Q * b1 = d + ca`)) in
let () = Printf.printf "H_CMADD_TAIL_ALGEBRA_OK\n%!" in
let CMADD_BOOL_RWS =
  CONJUNCTS BITVAL_CLAUSES @ CONJUNCTS COND_CLAUSES @
  CONJUNCTS (ARITH_RULE
   `!x:num. x * 1 = x /\ x * 0 = 0 /\ x + 0 = x /\
            (x + 1) + 1 = x + 2 /\ (x + 1) + 0 = x + 1 /\
            (x + 0) + 1 = x + 1 /\ (x + 0) + 0 = x`) @
  [TAUT `(T <=> p) <=> p`; TAUT `(F <=> p) <=> ~p`] in
let CMADD_BOOL_CASE_TAC = fun v ->
  ASM_CASES_TAC v THENL
   [ UNDISCH_THEN v (fun th ->
       SUBST_ALL_TAC (EQT_INTRO th) THEN
       RULE_ASSUM_TAC(REWRITE_RULE CMADD_BOOL_RWS) THEN
       REWRITE_TAC CMADD_BOOL_RWS) ;
     UNDISCH_THEN (mk_neg v) (fun th ->
       SUBST_ALL_TAC (EQF_INTRO th) THEN
       RULE_ASSUM_TAC(REWRITE_RULE CMADD_BOOL_RWS) THEN
       REWRITE_TAC CMADD_BOOL_RWS) ] in
let CMADD_TRY_ACCEPT = fun g ->
  try FIRST_ASSUM ACCEPT_TAC g
  with e -> (Printf.printf "HYPMISS: %s\n%!" (string_of_term (snd g)); ALL_TAC g) in
let CMADD_SNEXT_BOUND_HARD = prove
 (`!B r c0 z h l c x r1:num.
     B = 2 EXP 64 /\ r + c0 < B /\ z < B /\ c < B /\ x < B /\
     h + 1 < B /\ l + B * h = c * x /\
     r1 + B = r + z + c0 /\ r1 < B /\ B <= l + r1
     ==> h + 2 < B`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_CASES_TAC `h + 2 < B` THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     SUBGOAL_THEN `h + 2 = B` (LABEL_TAC "HEQ") THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `c * x <= (B - 1) * (B - 1)` ASSUME_TAC THENL
      [ MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THENL [ASM_ARITH_TAC; ASM_ARITH_TAC] ; ALL_TAC ] THEN
     SUBGOAL_THEN `l + B * h <= (B - 1) * (B - 1)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `l + B * h = c * x` (fun th -> REWRITE_TAC[th]) THENL
         [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `B - 1 = h + 1 /\ (B:num) = h + 2` (LABEL_TAC "BEQ") THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(h + 1) * (h + 1) = (h + 2) * h + 1` (LABEL_TAC "POLY") THENL
      [ MATCH_ACCEPT_TAC (NUM_RING `(h + 1) * (h + 1) = (h + 2) * h + 1`) ; ALL_TAC ] THEN
     SUBGOAL_THEN `(B - 1) * (B - 1) = B * h + 1` (LABEL_TAC "IDENT") THENL
      [ USE_THEN "BEQ" (fun beq -> REWRITE_TAC(CONJUNCTS beq)) THEN
        USE_THEN "POLY" ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `l + B * h <= B * h + 1` ASSUME_TAC THENL
      [ USE_THEN "IDENT" (fun ident -> REWRITE_TAC[SYM ident]) THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `l <= 1` ASSUME_TAC THENL
      [ MATCH_MP_TAC (SPECL [`l:num`; `B * h:num`]
          (ARITH_RULE `!l t:num. l + t <= t + 1 ==> l <= 1`)) THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `r1 + 2 <= B` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_ARITH_TAC ]) in
let () = Printf.printf "H_CMADD_SNEXT_BOUND_HARD_OK\n%!" in
let CMADD_SNEXT_BOUND = prove
 (`!B r c0 z h l c x r1 (b1:bool) (cf:bool).
     B = 2 EXP 64 /\
     r + c0 < B /\ z < B /\ c < B /\ x < B /\
     h + 1 < B /\ l + B * h = c * x /\
     (b1 <=> B <= r + z + c0) /\
     r1 + B * bitval b1 = r + z + c0 /\ r1 < B /\
     (cf <=> B <= l + r1)
     ==> (h + bitval b1) + bitval cf < B`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  CMADD_BOOL_CASE_TAC `b1:bool` THENL
   [ CMADD_BOOL_CASE_TAC `cf:bool` THENL
      [ REWRITE_TAC[ARITH_RULE `!x:num. (x + 1) + 1 = x + 2`] THEN
        MATCH_MP_TAC (ISPECL [`B:num`; `r:num`; `c0:num`; `z:num`; `h:num`; `l:num`; `c:num`; `x:num`; `r1:num`] CMADD_SNEXT_BOUND_HARD) THEN
        REPEAT CONJ_TAC THENL
         [ CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ;
           CMADD_TRY_ACCEPT ] ;
        SUBGOAL_THEN `bitval cf <= 1` ASSUME_TAC THENL
         [ MATCH_ACCEPT_TAC (ISPEC `cf:bool` BITVAL_BOUND) ; ASM_ARITH_TAC ] ] ;
     SUBGOAL_THEN `bitval cf <= 1` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (ISPEC `cf:bool` BITVAL_BOUND) ; ASM_ARITH_TAC ] ]) in
let () = Printf.printf "H_CMADD_SNEXT_BOUND_OK\n%!" in
let CMADD_STORE_STABILITY_CROSS = prove
 (`!a:int64 b:int64 v (s:x86state).
     nonoverlapping (a,8) (b,8)
     ==> read (memory :> bytes64 b) (write (memory :> bytes64 a) v s) =
         read (memory :> bytes64 b) s`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `orthogonal_components (memory :> bytes64 a) (memory :> bytes64 b)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_MEMORY_BYTES64_ORTHOGONAL THEN FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
  ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[]) in
let () = Printf.printf "H_CMADD_STORE_STABILITY_CROSS_OK\n%!" in
let CMADD_LIMBS_NONOVERLAPPING_CROSS = prove
 (`!x z n p l k:num.
     nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p) /\
     l < n /\ k < p
     ==> nonoverlapping ((word_add (word x) (word (8 * l))):int64,8)
                       ((word_add (word z) (word (8 * k))):int64,8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[GSYM WORD_ADD; GSYM NONOVERLAPPING_MODULO; DIMINDEX_64] THEN
  MATCH_MP_TAC (ISPECL [`2 EXP 64`; `x:num`; `8 * n`; `z:num`; `8 * p`;
       `x + 8 * l`; `8`; `z + 8 * k`; `8`] NONOVERLAPPING_MODULO_SUBREGIONS) THEN
  REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     MATCH_MP_TAC CONTAINED_MODULO_SIMPLE THEN SIMPLE_ARITH_TAC ;
     MATCH_MP_TAC CONTAINED_MODULO_SIMPLE THEN SIMPLE_ARITH_TAC ]) in
let () = Printf.printf "H_CROSS_OK\n%!" in
let CMADD_BIGNUM_SPLIT_LIMB = prove
 (`!base:int64 p j (s:x86state).
     j < p ==>
     bignum_from_memory (base,p) s =
       2 EXP (64 * j) *
       val(read (memory :> bytes64 (word_add base (word (8 * j)))) s) +
       (bignum_from_memory (base,j) s +
        2 EXP (64 * (j + 1)) *
        bignum_from_memory (word_add base (word (8 * (j + 1))), p - (j + 1)) s)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPECL [`base:int64`; `j:num`; `p - j:num`; `s:x86state`]
    BIGNUM_FROM_MEMORY_SPLIT) THEN
  SUBGOAL_THEN `j + (p - j) = p` (fun th -> REWRITE_TAC[th]) THENL
   [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  MP_TAC (ISPECL [`word_add base (word (8 * j)):int64`; `1`; `p - j - 1`;
                  `s:x86state`] BIGNUM_FROM_MEMORY_SPLIT) THEN
  SUBGOAL_THEN `1 + (p - j - 1) = p - j` (fun th -> REWRITE_TAC[th]) THENL
   [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `word_add (word_add base (word (8 * j))) ((word (8 * 1)):int64) =
                word_add base ((word (8 * (j + 1))):int64)` (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[ARITH_RULE `8 * 1 = 8`] THEN
     REWRITE_TAC[GSYM WORD_ADD_ASSOC] THEN
     REWRITE_TAC[GSYM WORD_ADD] THEN
     AP_TERM_TAC THEN AP_TERM_TAC THEN
     REWRITE_TAC[ARITH_RULE `!j:num. 8 * j + 8 = 8 * (j + 1)`] ;
     ALL_TAC ] THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY_SING] THEN
  DISCH_THEN (LABEL_TAC "S2") THEN
  DISCH_THEN (LABEL_TAC "S1") THEN
  SUBGOAL_THEN `2 EXP (64 * (j + 1)) = 2 EXP (64 * j) * 2 EXP 64`
    (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (j + 1) = 64 * j + 64`; EXP_ADD] ;
     ALL_TAC ] THEN
  USE_THEN "S1" (fun s1 ->
  USE_THEN "S2" (fun s2 ->
    REWRITE_TAC[s1; s2; ARITH_RULE `64 * 1 = 64`;
      ARITH_RULE `!p j:num. p - j - 1 = p - (j + 1)`] THEN
    REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_ASSOC] THEN
    CMADD_AC_CLOSE))) in
let () = Printf.printf "H_CMADD_BIGNUM_SPLIT_LIMB_OK\n%!" in
let CMADD_FLIP_WRITES_TAC = fun g ->
  Printf.printf "FLIP_START\n%!";
  ((RULE_ASSUM_TAC (fun th -> try
     let l,r = dest_eq(concl th) in
     if is_var r && is_const(fst(strip_comb l)) &&
        fst(dest_const(fst(strip_comb l))) = "write"
     then SYM th else th with _ -> th))
  THEN ASM_REWRITE_TAC[] THEN (fun g -> Printf.printf "FLIP_ASM\n%!"; ALL_TAC g) THEN
  READ_OVER_WRITE_ORTHOGONAL_TAC) g in
let CMADD_LABEL_SUFFIX_TAC = fun lbl g ->
  let (asl,_) = g in
  let has_const s t =
    try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = s with _ -> false) t); true
    with _ -> false in
  let is_suff th =
    try
      let (_,bod) = dest_forall (concl th) in
      let (_,con) = dest_imp bod in
      has_const "bigdigit" con && has_const "read" con
    with _ -> false in
  let th = snd (find (fun p -> is_suff (snd p)) asl) in
  Printf.printf "SUFF_FOUND: %s\n%!" (string_of_term (concl th));
  LABEL_TAC lbl th g in
let () = Printf.printf "HELPERS_NEW_OK\n%!" in


let X86_STEP_KEEP_TAC = fun th sname regs ->
  X86_STEP_TAC th [] sname None
    (fun st ->
       ASSUME_TAC st THEN
       MAP_EVERY (fun r ->
           let th' = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
           let th'' = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th' in
           ASSUME_TAC th'') regs THEN
       STRIP_TAC) in
let X86_VSTEPS_KEEP_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums in
let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `CF`; `ZF`] in
let CMADD_MARK = fun s -> (fun g -> Printf.printf "MARK %s\n%!" s; ALL_TAC g) in
let CMADD_CHK = fun nm tac -> fun g ->
  let gs = tac g in
  let (_,gl,_) = gs in
  if gl <> [] then Printf.printf "CHK_EXTRA %s n=%d first=%s\n%!" nm (List.length gl) (string_of_term (snd (List.hd gl)));
  gs in
let CMADD_PRINT_GOAL = fun s -> fun g -> let (_,w) = g in Printf.printf "GOAL %s: %s\n%!" s (string_of_term w); ALL_TAC g in
let CMADD_ASM_EXACT = fun g -> let (asl,w) = g in
  let th = try snd (find (fun p -> try aconv (concl (snd p)) w with _ -> false) asl)
    with Failure _ -> Printf.printf "ASM_EXACT_MISS: %s\n%!" (string_of_term w); raise (Failure "ASM_EXACT_MISS") in
  ACCEPT_TAC th g in
let CMADD_PRINT_ASM_CONST = fun c -> fun g ->
  let (asl,_) = g in
  List.iter (fun (nm,th) ->
    let tm = concl th in
    let has = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true
      with _ -> false in
    if has then Printf.printf "ASM[%s]: %s\n%!" nm (string_of_term tm)) asl;
  ALL_TAC g in
let CMADD_CONTR_EQ_TAC = fun pat -> fun g ->
  let (asl,w) = g in
  let pos = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
  let neg = snd (find (fun p -> try concl (snd p) = mk_neg pat with _ -> false) asl) in
  ACCEPT_TAC (CONTR w (MP (NOT_ELIM neg) pos)) g in
let CMADD_DISCARD_OLD_STATES_TAC = fun g ->
  let states = List.map (fun n -> mk_var("s" ^ string_of_int n, `:x86state`))
                        [0;1;2;3;4;5;6;7;8;9] in
  DISCARD_ASSUMPTIONS_TAC (fun th ->
    let tm = concl th in
    List.exists (fun v -> vfree_in v tm) states) g in
(

let CMADD_ROUTE0_LOW = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * (a MOD 2 EXP (64 * p)))
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `a = a MOD 2 EXP (64 * p) + 2 EXP (64 * p) * (a DIV 2 EXP (64 * p))`
    (LABEL_TAC "HDIV") THENL
   [ MP_TAC (SPECL [`a:num`; `2 EXP (64 * p)`] (CONJUNCT1 DIVISION_SIMP)) THEN
     MESON_TAC[MULT_SYM; ADD_SYM] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * a =
      (d + c * (a MOD 2 EXP (64 * p))) +
      2 EXP (64 * p) * (c * (a DIV 2 EXP (64 * p)))` (LABEL_TAC "HSTEP") THENL
   [ USE_THEN "HDIV" (fun hdiv -> REWRITE_TAC[hdiv] THEN CONV_TAC NUM_RING) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * (a MOD 2 EXP (64 * p)) = b + 2 EXP (64 * p) * carry`
    (LABEL_TAC "HSTEP2") THENL
   [ USE_THEN "HINV" (fun hinv -> ACCEPT_TAC (SYM hinv)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * a =
      b + 2 EXP (64 * p) * (carry + c * (a DIV 2 EXP (64 * p)))`
    SUBST1_TAC THENL
   [ USE_THEN "HSTEP" (fun h1 -> USE_THEN "HSTEP2" (fun h2 ->
       REWRITE_TAC[h1; h2] THEN CONV_TAC NUM_RING)) ;
     ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_MULT_ADD; MOD_LT]) in
let () = Printf.printf "H_CMADD_ROUTE0_LOW_OK\n%!" in
let CMADD_FINAL_LOW = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `d + c * a = b + 2 EXP (64 * p) * carry` SUBST1_TAC THENL
   [ USE_THEN "HINV" (fun h -> ACCEPT_TAC (SYM h)) ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_MULT_ADD; MOD_LT]) in
let () = Printf.printf "H_CMADD_FINAL_LOW_OK\n%!" in
let CMADD_FINAL_HIGH = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) DIV (2 EXP (64 * p)) = carry`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `d + c * a = carry * 2 EXP (64 * p) + b` (LABEL_TAC "H2") THENL
   [ USE_THEN "HINV" (fun h -> REWRITE_TAC[SYM h] THEN CONV_TAC NUM_RING) ; ALL_TAC ] THEN
  MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `b:num` THEN CONJ_TAC THENL
   [ USE_THEN "H2" ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ]) in
let () = Printf.printf "H_CMADD_FINAL_HIGH_OK\n%!" in
let CMADD_WORD_ADD_BITVAL = prove
 (`!x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> word_add x (word (bitval b)) = word (val x + bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ] THEN
  ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_EQ; DIMINDEX_64; MOD_LT]) in
let () = Printf.printf "H_CMADD_WORD_ADD_BITVAL_OK\n%!" in
let CMADD_VAL_WORD_ADD_BITVAL = prove
 (`!x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> val (word_add x (word (bitval b))) = val x + bitval b`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_add x (word (bitval b):int64) = word (val x + bitval b)` (LABEL_TAC "HW") THENL
   [ MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN FIRST_ASSUM ACCEPT_TAC ;
     USE_THEN "HW" (fun hw -> REWRITE_TAC[hw]) THEN
     ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ]) in
let () = Printf.printf "H_CMADD_VAL_WORD_ADD_BITVAL_OK\n%!" in
let CMADD_NE0_OF_GE2 = prove
 (`!x:num. 2 <= x ==> ~(x = 0)`, ARITH_TAC) in
let CMADD_NE0_OF_GE1 = prove
 (`!x:num. 1 <= x ==> ~(x = 0)`, ARITH_TAC) in
let CMADD_TAIL_INIT_ALGEBRA = prove
 (`!Q Q1 B topv R low rest topnew bc d ca:num.
     B = 2 EXP 64 /\ Q1 = Q * B /\
     B * bc + topnew = topv + R /\
     (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
     ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ (Q1:num) = Q * B /\
    B * bc + topnew = topv + R /\
    (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
    ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca`)) in
let () = Printf.printf "H_CMADD_TAIL_INIT_ALGEBRA_OK\n%!" in

let CMADD_HAS_CONST_TAC = fun c tm ->
  try ignore (find_term (fun u ->
    try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true
  with _ -> false in
let CMADD_LABEL_FIND_TAC = fun lbl pred g ->
  let (asl,_) = g in
  let th = snd (find (fun p -> pred (concl (snd p))) asl) in
  Printf.printf "LABELED %s: %s\n%!" lbl (string_of_term (concl th));
  LABEL_TAC lbl th g in
let CMADD_LABEL_EQ_LHS_TAC = fun lbl lhs g ->
  let (asl,_) = g in
  let th = snd (find (fun p ->
    try is_eq (concl (snd p)) &&
        aconv (lhand (concl (snd p))) lhs
    with _ -> false) asl) in
  Printf.printf "LABELED %s: %s\n%!" lbl (string_of_term (concl th));
  LABEL_TAC lbl th g in
let CMADD_PRINT_STATE_ASM = fun sname -> fun g ->
  let (asl,_) = g in
  let v = mk_var(sname,`:x86state`) in
  List.iter (fun (nm,th) ->
    if vfree_in v (concl th) then
      Printf.printf "ST[%s]: %s\n%!" nm (string_of_term (concl th))) asl;
  ALL_TAC g in
let CMADD_QSTEPS_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("q" ^ string_of_int n) regs) snums in
let CMADD_QDEBUG = fun n -> (fun g -> Printf.printf "QSTEP q%d\n%!" n; ALL_TAC g) in
let CMADD_M1_ONE : thm ref = ref (REFL `T`) in
let CMADD_DBG_GOALS nm tac = fun g ->
  let gs = tac g in
  let (_,gl,_) = gs in
  List.iter (fun (_,w) -> Printf.printf "LEFT %s: %s\n%!" nm (string_of_term w)) gl;
  gs in
let CMADD_M1_CAPTURE_TAC (tm:term) = fun g ->
  let (asl,_) = g in
  let th = snd (find (fun (_,t) -> aconv (concl t) tm) asl) in
  CMADD_M1_ONE := th;
  Printf.printf "M1ONE: %s\n%!" (string_of_term (concl th));
  DISCARD_ASSUMPTIONS_TAC (fun t -> aconv (concl t) tm) g in
let CMADD_R0_REGS = CMADD_REGS @ [`(memory :> bytes (word z,8 * p))`] in
let CMADD_R1_REGS = CMADD_REGS @
  [`(memory :> bytes (word z,8 * (n + 1)))`;
   `(memory :> bytes64 (word_add (word z) (word (8 * n))))`] in
let CMADD_R2_REGS = CMADD_REGS @
  [`(memory :> bytes (word z,8 * p))`;
   `(memory :> bytes64 (word_add (word z) (word (8 * n))))`] in
let bridge_notes_enabled = ref false
in
(fun g ->
  try
    (W64_GEN_TAC `p:num` THEN W64_GEN_TAC `z:num` THEN X_GEN_TAC `d:num` THEN W64_GEN_TAC `c:num` THEN W64_GEN_TAC `n:num` THEN W64_GEN_TAC `x:num` THEN X_GEN_TAC `a:num` THEN X_GEN_TAC `pc:num` THEN REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_CMADD_EXEC] THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN ASM_CASES_TAC `MIN p n = 0` THENL [ ASM_CASES_TAC `n = 0` THENL [ UNDISCH_THEN `n = 0` SUBST_ALL_TAC THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `a = 0` ASSUME_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[READ_COMPONENT_COMPOSE; READ_BYTES_TRIVIAL; ARITH_RULE `8 * 0 = 0`]) THEN ASM_REWRITE_TAC[] ; SUBGOAL_THEN `d < 2 EXP (64 * p)` ASSUME_TAC THENL [ SUBGOAL_THEN `bignum_from_memory (word z,p) s0 = d` (fun th -> REWRITE_TAC[GSYM th]) THENL [ RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--6) THEN SUBGOAL_THEN `read RIP s6 = word (pc + 0x7b)` ASSUME_TAC THENL [ ASM_SIMP_TAC[VAL_WORD_0; ARITH_RULE `(p:num < 0) <=> F`] ; ALL_TAC ] THEN X86_STEPS_TAC BIGNUM_CMADD_EXEC [7] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; LOWDIGITS_SELF; HIGHDIGITS_ZERO] ] ] ; ASM_CASES_TAC `p = 0` THENL [ UNDISCH_THEN `p = 0` SUBST_ALL_TAC THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `d = 0` ASSUME_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[READ_COMPONENT_COMPOSE; READ_BYTES_TRIVIAL; ARITH_RULE `8 * 0 = 0`]) THEN ASM_REWRITE_TAC[] ; X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--6) THEN SUBGOAL_THEN `read RIP s6 = word (pc + 0x7b)` ASSUME_TAC THENL [ ASM_SIMP_TAC[VAL_WORD_0; ARITH_RULE `0 < n <=> ~(n = 0)`] ; ALL_TAC ] THEN X86_STEPS_TAC BIGNUM_CMADD_EXEC [7] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN ASM_SIMP_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; LOWDIGITS_0; READ_COMPONENT_COMPOSE; READ_BYTES_TRIVIAL; ARITH_RULE `8 * 0 = 0`; ARITH_RULE `n:num <= 0 <=> n = 0`] ] ; ASM_ARITH_TAC ] ]; ASM_CASES_TAC `MIN p n = 1` THENL [ (fun g -> try (
  ASM_CASES_TAC `p - MIN p n = 0` THENL
   [ (fun g -> try (
  SUBGOAL_THEN `MIN p n <= p` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= n` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n = p` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[SUB_0; SUB_REFL] THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
CMADD_MARK "R0_M1_INIT" THEN
ENSURES_INIT_TAC "q0" THEN
CMADD_MARK "R0_M1_Q0" THEN
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
CMADD_MARK "R0_M1_BRIDGE" THEN
CMADD_M1_CAPTURE_TAC `p = 1` THEN

CMADD_MARK "R0_M1_PREP" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q1" CMADD_REGS THEN
CMADD_MARK "R0_M1_S1" THEN
(fun g ->
   let (asl,_) = g in
   let eq_lhs lhs = snd (find (fun (_,th) ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false) asl) in
   let cfiff = eq_lhs `read CF q1` in
   let rdi_eq = eq_lhs `read RDI q0` in
   let rcx_eq = eq_lhs `read RCX q0` in
   let is_val_word th = try
       let l,_ = dest_eq (concl th) in
       let v,w = dest_comb l in
       fst (dest_const v) = "val" &&
       (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
     with _ -> false in
   let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
   let num1_eqs = [!CMADD_M1_ONE] in
   let th1 = REWRITE_RULE num1_eqs (REWRITE_RULE (rdi_eq :: rcx_eq :: val_eqs) cfiff) in
   let p = snd (dest_eq (concl th1)) in
   let simpl_val = map (fun th -> REWRITE_RULE num1_eqs th) val_eqs in
   let bth_opt = try Some (snd (find (fun p -> fst p = "BRANCH_EQ") asl)) with _ -> None in
   match bth_opt with
   | Some bth0 ->
       let bth = REWRITE_RULE num1_eqs bth0 in
       Printf.printf "CFTRACE: p=%s bth=%s\n%!" (string_of_term p) (string_of_term (concl bth));
       let th2 = REWRITE_RULE[bth] th1 in
       (MAP_EVERY ASSUME_TAC (th2 :: bth :: simpl_val)) g
   | None ->
       Printf.printf "CFTRACE(nobr): p=%s\n%!" (string_of_term p);
       (MAP_EVERY ASSUME_TAC (th1 :: simpl_val)) g) THEN
CMADD_MARK "R0_M1_CF" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q2" CMADD_REGS THEN
CMADD_MARK "R0_M1_S2" THEN
CMADD_MARK "R0_M1_PREASSERT" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q2` in
      let want = `read RCX q2 = word 1` in
      let compute gs =
        let (asl2,_) = gs in
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl2) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl2) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl2) in
        let num1 = [!CMADD_M1_ONE] in
        REWRITE_RULE (read_eqs @ val_eqs) eq, num1, want in
      let has_branch = try ignore (find (fun p -> fst p = "BRANCH_EQ") asl); true with _ -> false in
      if has_branch then
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl) in
        let num1 = [!CMADD_M1_ONE] in
        let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
        let bth = REWRITE_RULE num1 bth0 in
        let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
        let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
        Printf.printf "ASSERTDBG R0 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
        if aconv (concl th') want then ASSUME_TAC th' g
        else (Printf.printf "RCXASSERT MISM R0 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))
      else
        ((SUBGOAL_THEN want ASSUME_TAC THENL
         [ (fun gs -> (ASM_CASES_TAC `p < n` THENL
              [ (fun g1 ->
                  let th1, num1, want = compute g1 in
                  let (asl1,_) = g1 in
                  let b1 = snd (find (fun (_,th) -> aconv (concl th) `p < n`) asl1) in
                  let bth = REWRITE_RULE num1 (EQT_INTRO b1) in
                  let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
                  Printf.printf "ASSERTLOCAL1 R0 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                  if aconv (concl th') want then ACCEPT_TAC th' g1
                  else (Printf.printf "LOCAL1 MISM\n%!"; raise (Failure "RCXASSERT1"))) ;
                (fun g2 ->
                  (SUBGOAL_THEN `n = 1` ASSUME_TAC THENL
                    [ (fun gh ->
                         let (aslh,_) = gh in
                         let findc tm = snd (find (fun (_,th) -> aconv (concl th) tm) aslh) in
                         let p1 = !CMADD_M1_ONE in
                         let ple = findc `p <= n` in
                         let b2n = findc `~(p < n)` in
                         let lemma = ARITH_RULE `!p:num n:num. p = 1 /\ p <= n /\ ~(p < n) ==> n = 1` in
                         ACCEPT_TAC (MATCH_MP (SPECL [`p:num`; `n:num`] lemma) (CONJ p1 (CONJ ple b2n))) gh) ;
                      (fun g3 ->
                         let th1, num1, want = compute g3 in
                         let (asl3,_) = g3 in
                         let n1 = snd (find (fun (_,th) -> aconv (concl th) `n = 1`) asl3) in
                         let b2 = snd (find (fun (_,th) -> aconv (concl th) `~(p < n)`) asl3) in
                         let bth = REWRITE_RULE (num1 @ [n1]) (EQF_INTRO b2) in
                         let th' = REWRITE_RULE (num1 @ [n1; bth; WORD_ZX_1]) th1 in
                         Printf.printf "ASSERTLOCAL2 R0 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                         if aconv (concl th') want then ACCEPT_TAC th' g3
                         else (Printf.printf "LOCAL2 MISM\n%!"; raise (Failure "RCXASSERT2"))) ]) g2) ]) gs) ;
           ALL_TAC ]) g)) THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  try let l,_ = dest_eq (concl th) in
      aconv l `read RCX q2` && not (aconv (concl th) `read RCX q2 = word 1`)
  with _ -> false) THEN
CMADD_MARK "R0_M1_RCX2" THEN
CMADD_QDEBUG 3 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q3" CMADD_REGS THEN
CMADD_QDEBUG 4 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q4" CMADD_REGS THEN
CMADD_QDEBUG 5 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q5" CMADD_REGS THEN
CMADD_QDEBUG 6 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q6" CMADD_REGS THEN
CMADD_QDEBUG 7 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q7" CMADD_REGS THEN
CMADD_QDEBUG 8 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q8" CMADD_REGS THEN
CMADD_QDEBUG 9 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q9" CMADD_REGS THEN
CMADD_MARK "R0_M1_S9" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q10"
  (CMADD_REGS @ [`(memory :> bytes64 (word z))`]) THEN
CMADD_QSTEPS_TAC BIGNUM_CMADD_EXEC CMADD_REGS (11--12) THEN
CMADD_MARK "R0_M1_S12" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q12` in
      let eq = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
      let is_val_word th = try
          let l,_ = dest_eq (concl th) in
          let v,w = dest_comb l in
          fst (dest_const v) = "val" &&
          (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
        with _ -> false in
      let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
      let read_eqs = map snd (filter (fun (_,th) ->
          try
            let l,_ = dest_eq (concl th) in
            if aconv l lhs0 then false else
            match strip_comb l with
            | (h, [a; b]) ->
                fst (dest_const h) = "read" &&
                (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
            | _ -> false
          with _ -> false) asl) in
      let num1 = [!CMADD_M1_ONE] in
      let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
      let th' = try
          let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
          let bth = REWRITE_RULE num1 bth0 in
          REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1
        with Failure _ ->
          REWRITE_RULE (num1 @ [WORD_ZX_1]) th1 in
      let want = `read RCX q12 = word 1` in
      Printf.printf "ASSERTDBG R0 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
      if aconv (concl th') want then ASSUME_TAC th' g
      else (Printf.printf "RCXASSERT MISM R0 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))) THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q13" CMADD_REGS THEN
SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1_M1") THENL [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
(fun g ->
      let (asl,_) = g in
      let zfiff = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) `read ZF q13` with _ -> false) asl) in
      let wsub = snd (find (fun p -> fst p = "WSUB_1_M1") asl) in
      let rcx12 = snd (find (fun (_,th) ->
          aconv (concl th) `read RCX q12 = word 1`) asl) in
      let th = REWRITE_RULE [rcx12; wsub; VAL_WORD_0; WORD_ZX_1] zfiff in
      Printf.printf "ZFTRACE: %s\n%!" (string_of_term (concl th));
      if aconv (concl th) `read ZF q13` then ASSUME_TAC th g
      else ASSUME_TAC (EQT_ELIM th) g) THEN
CMADD_MARK "R0_M1_S13" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s0" CMADD_REGS THEN
CMADD_MARK "R0_M1_S0" THEN
SUBGOAL_THEN `0 < n` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < p` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word x,8 * n)) q7 = a` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `a < 2 EXP (64 * n)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word x,n) q7 = a` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit a 0 = val (read (memory :> bytes64 (word x)) q7)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word x:int64`; `n:num`; `0:num`; `a:num`; `q7:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) q9 = d`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word z) (word 8), p - 1) q9` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) q9 =
   val (read (memory :> bytes64 (word z)) q9) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `d = val (read (memory :> bytes64 (word z)) q9) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
   val (word_add (read (memory :> bytes64 (word z)) q9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`;
      `val (word_add (read (memory :> bytes64 (word z)) q9)
           (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`;
      `q9:x86state`; `s0:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word z)) q9)
         (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                     ((word_add (word z) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `p:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "q9" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word z)) q9) +
      val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) =
   bitval (read CF s0)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s0 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word z)) q9) +
         val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word z)) q9) +
   val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64) =
   2 EXP 64 * bitval (read CF s0) +
   val (word_add (read (memory :> bytes64 (word z)) q9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word z)) q9`;
                 `word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) =
   val (read (memory :> bytes64 (word x)) q7) * c`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word c:int64) = c` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word x)) q7`; `word c:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read R11 s0) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read R11 s0 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j) = bigdigit a 0` (LABEL_TAC "NSUM1") THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word z)) q9)
       (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) +
               bitval (read CF s0)) =
   d + c * val (read (memory :> bytes64 (word x)) q7)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word z)) q9)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word z)) q9)
              (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`;
       `d:num`; `R:num`; `val (read (memory :> bytes64 (word x)) q7)`; `c:num`;
       `bitval (read CF s0)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)`;
       `c:num`; `val (read (memory :> bytes64 (word x)) q7)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word x)) q7` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s0` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP 64 * (val (read R11 s0) + bitval (read CF s0)) = d + c * nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j)` (LABEL_TAC "BASE_M1") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let alg = get "ALGCONCL" and postdec = get "POSTDEC"
      and r11v = get "R11VAL" and srcdig = get "SRCDIG" and nsum1 = get "NSUM1" in
      let alg = REWRITE_RULE[ARITH_RULE `!a b c:num. a + (b + c) = (a + b) + c`] alg in
      let th0 = REWRITE_RULE[SYM postdec] alg in
      let th = REWRITE_RULE[SYM r11v] th0 in
      let th = REWRITE_RULE[SYM srcdig] th in
      let th = REWRITE_RULE[SYM nsum1] th in
      let (_,w) = g in
      let rec dd t1 t2 =
        if aconv t1 t2 then "EQ"
        else if is_comb t1 && is_comb t2 then
          let l1,r1 = dest_comb t1 and l2,r2 = dest_comb t2 in
          if not (aconv l1 l2) then "HF: " ^ string_of_term l1 ^ "  VS  " ^ string_of_term l2
          else dd r1 r2
        else if is_abs t1 && is_abs t2 then
          let v1,b1 = dest_abs t1 and v2,b2 = dest_abs t2 in
          dd b1 (subst [v1,v2] b2)
        else "AT: [" ^ string_of_term t1 ^ "] ty=" ^ string_of_type (type_of t1)
             ^ "  VS  [" ^ string_of_term t2 ^ "] ty=" ^ string_of_type (type_of t2) in
      Printf.printf "BASEDBG R0\nTH=%s\nWANT=%s\nDIFF=%s\n%!" (string_of_term (concl th)) (string_of_term w) (dd (concl th) w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * p) * (val (read R11 s0) + bitval (read CF s0)) = d + c * nsum {j:num | j < p} (\j. 2 EXP (64 * j) * bigdigit a j)` (LABEL_TAC "INV0") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let base = get "BASE_M1" in
      let meq = !CMADD_M1_ONE in
      let w64 = REWRITE_RULE[SYM meq] (ARITH_RULE `64 * 1 = 64`) in
      let weq = BETA_RULE (AP_TERM `\k:num. 2 EXP k` (SYM w64)) in
      let seteq = SYM (REWRITE_CONV[meq] `{j:num | j < p}`) in
      let th = REWRITE_RULE[weq; seteq] base in
      let (_,w) = g in
      Printf.printf "INV0DBG R0 match=%b\nTH=%s\nWANT=%s\n%!" (aconv (concl th) w) (string_of_term (concl th)) (string_of_term w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R0_M1_INV0" THEN
SUBGOAL_THEN `read RDI s0 = word 0` ASSUME_TAC THENL
 [ (fun g ->
     let (asl,_) = g in
     List.iter (fun (_,th) -> let s = string_of_term (concl th) in
       if String.length s <= 90 && (try ignore (find_term (fun u -> try fst(dest_const(fst(strip_comb u))) = "RDI" with _ -> false) (concl th)); true with _ -> false)
       then Printf.printf "RDIFACT: %s\n%!" s) asl;
     CMADD_DBG_GOALS "R0RDI" (ASM_REWRITE_TAC[!CMADD_M1_ONE; WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) g) ; ALL_TAC ] THEN
CMADD_MARK "R0_M1_RDI" THEN
SUBGOAL_THEN `read RCX s0 = word 0` ASSUME_TAC THENL [ CMADD_DBG_GOALS "RCXS0_R0" (ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) ; ALL_TAC ] THEN
CMADD_MARK "R0_M1_RCXS0" THEN
SUBGOAL_THEN `read RSI s0 = word z` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "RSI_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R8 s0 = word x` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R8_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R9 s0 = word c` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R9_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R10 s0 = word p` ASSUME_TAC THENL
 [ (fun g ->
     let w = SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE)) in
     Printf.printf "R10ONE R0: %s\n%!" (string_of_term (concl w));
     CMADD_DBG_GOALS "R10_R0" (ASM_REWRITE_TAC[w; WORD_ZX_1]) g) ; ALL_TAC ] THEN
SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "ZF_R0" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
CMADD_MARK "R0_M1_DISCARD" THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  let tm = concl th in
  let qv i = mk_var("q" ^ string_of_int i, `:x86state`) in
  let qmem = List.exists (fun i -> vfree_in (qv i) tm) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  let hasname c = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true with _ -> false in
  let is_rip = try let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && fst(dest_const a) = "RIP"
      | _ -> false with _ -> false in
  let keep = is_rip || hasname "bytes_loaded" || hasname "events" in
  let var_eq_one v = try let l,r = dest_eq tm in
      fst (dest_var l) = v && dest_small_numeral r = 1 with _ -> false in
  let canon = [ `read RDI s0 = word 0`; `read RCX s0 = word 0`;
                `read RSI s0 = word z`; `read R8 s0 = word x`;
                `read R9 s0 = word c`; `read R10 s0 = word p`; `read ZF s0` ] in
  let is_canon = List.exists (fun ct -> aconv tm ct) canon in
  let is_s0_reg = try
      let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && (try fst(dest_var b) = "s0" with _ -> false) &&
          (let cn = fst(dest_const a) in cn = "RDI" || cn = "RCX" || cn = "RSI" || cn = "R8" || cn = "R9" || cn = "R10" || cn = "ZF")
      | _ -> false
    with _ -> false in
  (qmem && not keep) || var_eq_one "n" || var_eq_one "p" || (is_s0_reg && not is_canon)) THEN
(fun g -> let (asl,_) = g in
  List.iter (fun (_,th) -> let s = string_of_term (concl th) in
    if String.length s <= 35 then Printf.printf "SMALLASM R0: %s\n%!" s) asl;
  ALL_TAC g) THEN

  CMADD_MARK "R0_INIT" THEN
  SUBGOAL_THEN `a < 2 EXP (64 * n)` (LABEL_TAC "BND_A") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 < 2 EXP (64 * p)` (LABEL_TAC "BND_MEM") THENL
   [ MP_TAC (ISPECL [`p:num`; `word z:int64`; `s0:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < p} (\j. 2 EXP (64 * j) * bigdigit a j) = a MOD (2 EXP (64 * p))` (LABEL_TAC "NSUM") THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`a:num`; `p:num`] BIGDIGITSUM_WORKS_GEN) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * p) * (val (read R11 s0) + bitval (read CF s0)) = d + c * (a MOD 2 EXP (64 * p))` (LABEL_TAC "INV0M") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R0_PRE" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s2" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S2" THEN
  SUBGOAL_THEN `val (read R11 s2) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ (fun g ->
       let (asl,_) = g in
       let bnd = snd (find (fun (_,th) -> aconv (concl th) `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64`) asl) in
       let readeqs = map snd (filter (fun (_,th) -> try let l,_ = dest_eq (concl th) in
         match strip_comb l with (h,[a;b]) -> fst (dest_const h) = "read" | _ -> false with _ -> false) asl) in
       let bndp = REWRITE_RULE (WORD_ADD_0 :: readeqs) bnd in
       Printf.printf "BNDP=%s\n%!" (string_of_term (concl bndp));
       (SUBGOAL_THEN (concl bndp) ASSUME_TAC THENL [ ACCEPT_TAC bndp ; ALL_TAC ] THEN
        CMADD_CHK "R11V2" (ASM_SIMP_TAC[CMADD_VAL_WORD_ADD_BITVAL; VAL_WORD_BITVAL; VAL_WORD_0; WORD_ADD_0; DIMINDEX_64; VAL_WORD_1])) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read R11 s2 = word (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read R11 s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s3" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S3" THEN
  SUBGOAL_THEN `read ZF s3` ASSUME_TAC THENL
   [ ASM_SIMP_TAC[WORD_AND_REFL; VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s4" CMADD_R0_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s5" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S5" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[] THEN
  CMADD_MARK "R0_FINAL" THEN
  CMADD_PRINT_GOAL "R0_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R0_LOW_START" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`p:num`; `d:num`; `c:num`; `a:num`;
       `read (memory :> bytes (word z,8 * p)) s0`;
       `val (read R11 s0) + bitval (read CF s0)`] CMADD_ROUTE0_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0M" ACCEPT_TAC ] THEN
     CMADD_MARK "R0_LOW_DONE" ;
     DISCH_TAC THEN
     CMADD_MARK "R0_HIGH_START" THEN
     SUBGOAL_THEN `p = n:num` (LABEL_TAC "PEQ") THENL
      [ MATCH_MP_TAC (ARITH_RULE `!m n:num. m <= n /\ n <= m ==> m = n`) THEN
        CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     CMADD_MARK "R0_H2" THEN
     SUBGOAL_THEN `a < 2 EXP (64 * p)` (LABEL_TAC "BND_AP") THENL
      [ USE_THEN "PEQ" (fun peq -> USE_THEN "BND_A" (fun ba ->
          ACCEPT_TAC (REWRITE_RULE[SYM peq] ba))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H3" THEN
     SUBGOAL_THEN `nsum {j:num | j < p} (\j. 2 EXP (64*j) * bigdigit a j) = a` (LABEL_TAC "NSUM_A") THENL
      [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN USE_THEN "BND_AP" ACCEPT_TAC ; ALL_TAC ] THEN
     CMADD_MARK "R0_H4" THEN
     SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * p) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "INV0A") THENL
      [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H5" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * p)) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`p:num`; `d:num`; `c:num`; `a:num`;
          `read (memory :> bytes (word z,8 * p)) s0`;
          `val (read R11 s0) + bitval (read CF s0)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0A" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     USE_THEN "HIGHDIV" (fun hd -> REWRITE_TAC[hd]) THEN
     CMADD_MARK "R0_H1" THEN
     MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN
     USE_THEN "BND_CARRY" ACCEPT_TAC THEN
     CMADD_MARK "R0_HIGH_DONE" ]
) g with e -> (Printf.printf "CMADD_M1_R0_FAIL: %s\n%!" (Printexc.to_string e ^ " TRACE: " ^ Printexc.get_backtrace ()); ALL_TAC g)) ;
     ASM_CASES_TAC `p - MIN p n = 1` THENL
      [ (fun g -> try (
  CMADD_MARK "R1_START" THEN
  SUBGOAL_THEN `MIN p n <= p` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= n` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P2" THEN
  SUBGOAL_THEN `MIN p n = n` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN p n = p` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_P3" THEN
  SUBGOAL_THEN `p = n + 1` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P4" THEN
  REWRITE_TAC[SUB_0; SUB_REFL; ARITH_RULE `!n:num. (n + 1) - n = 1`;
              ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_P5" THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
CMADD_MARK "R1_M1_INIT" THEN
ENSURES_INIT_TAC "q0" THEN
CMADD_MARK "R1_M1_Q0" THEN
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
CMADD_MARK "R1_M1_BRIDGE" THEN
CMADD_MARK "R1_M1_P1" THEN
CMADD_M1_CAPTURE_TAC `n = 1` THEN
CMADD_MARK "R1_M1_P2" THEN
SUBGOAL_THEN `~((n + 1) < n)` (fun th -> LABEL_TAC "BRANCH_EQ" (EQF_INTRO th)) THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_P3" THEN

CMADD_MARK "R1_M1_PREP" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q1" CMADD_REGS THEN
CMADD_MARK "R1_M1_S1" THEN
(fun g ->
   let (asl,_) = g in
   let eq_lhs lhs = snd (find (fun (_,th) ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false) asl) in
   let cfiff = eq_lhs `read CF q1` in
   let rdi_eq = eq_lhs `read RDI q0` in
   let rcx_eq = eq_lhs `read RCX q0` in
   let is_val_word th = try
       let l,_ = dest_eq (concl th) in
       let v,w = dest_comb l in
       fst (dest_const v) = "val" &&
       (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
     with _ -> false in
   let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
   let num1_eqs = [!CMADD_M1_ONE] in
   let th1 = REWRITE_RULE num1_eqs (REWRITE_RULE (rdi_eq :: rcx_eq :: val_eqs) cfiff) in
   let p = snd (dest_eq (concl th1)) in
   let simpl_val = map (fun th -> REWRITE_RULE num1_eqs th) val_eqs in
   let bth_opt = try Some (snd (find (fun p -> fst p = "BRANCH_EQ") asl)) with _ -> None in
   match bth_opt with
   | Some bth0 ->
       let bth = REWRITE_RULE num1_eqs bth0 in
       Printf.printf "CFTRACE: p=%s bth=%s\n%!" (string_of_term p) (string_of_term (concl bth));
       let th2 = REWRITE_RULE[bth] th1 in
       (MAP_EVERY ASSUME_TAC (th2 :: bth :: simpl_val)) g
   | None ->
       Printf.printf "CFTRACE(nobr): p=%s\n%!" (string_of_term p);
       (MAP_EVERY ASSUME_TAC (th1 :: simpl_val)) g) THEN
CMADD_MARK "R1_M1_CF" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q2" CMADD_REGS THEN
CMADD_MARK "R1_M1_S2" THEN
CMADD_MARK "R1_M1_PREASSERT" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q2` in
      let want = `read RCX q2 = word 1` in
      let compute gs =
        let (asl2,_) = gs in
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl2) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl2) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl2) in
        let num1 = [!CMADD_M1_ONE] in
        REWRITE_RULE (read_eqs @ val_eqs) eq, num1, want in
      let has_branch = try ignore (find (fun p -> fst p = "BRANCH_EQ") asl); true with _ -> false in
      if has_branch then
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl) in
        let num1 = [!CMADD_M1_ONE] in
        let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
        let bth = REWRITE_RULE num1 bth0 in
        let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
        let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
        Printf.printf "ASSERTDBG R1 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
        if aconv (concl th') want then ASSUME_TAC th' g
        else (Printf.printf "RCXASSERT MISM R1 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))
      else
        ((SUBGOAL_THEN want ASSUME_TAC THENL
         [ (fun gs -> (ASM_CASES_TAC `p < n` THENL
              [ (fun g1 ->
                  let th1, num1, want = compute g1 in
                  let (asl1,_) = g1 in
                  let b1 = snd (find (fun (_,th) -> aconv (concl th) `p < n`) asl1) in
                  let bth = REWRITE_RULE num1 (EQT_INTRO b1) in
                  let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
                  Printf.printf "ASSERTLOCAL1 R1 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                  if aconv (concl th') want then ACCEPT_TAC th' g1
                  else (Printf.printf "LOCAL1 MISM\n%!"; raise (Failure "RCXASSERT1"))) ;
                (fun g2 ->
                  (SUBGOAL_THEN `n = 1` ASSUME_TAC THENL
                    [ (fun gh ->
                         let (aslh,_) = gh in
                         let findc tm = snd (find (fun (_,th) -> aconv (concl th) tm) aslh) in
                         let p1 = !CMADD_M1_ONE in
                         let ple = findc `p <= n` in
                         let b2n = findc `~(p < n)` in
                         let lemma = ARITH_RULE `!p:num n:num. p = 1 /\ p <= n /\ ~(p < n) ==> n = 1` in
                         ACCEPT_TAC (MATCH_MP (SPECL [`p:num`; `n:num`] lemma) (CONJ p1 (CONJ ple b2n))) gh) ;
                      (fun g3 ->
                         let th1, num1, want = compute g3 in
                         let (asl3,_) = g3 in
                         let n1 = snd (find (fun (_,th) -> aconv (concl th) `n = 1`) asl3) in
                         let b2 = snd (find (fun (_,th) -> aconv (concl th) `~(p < n)`) asl3) in
                         let bth = REWRITE_RULE (num1 @ [n1]) (EQF_INTRO b2) in
                         let th' = REWRITE_RULE (num1 @ [n1; bth; WORD_ZX_1]) th1 in
                         Printf.printf "ASSERTLOCAL2 R1 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                         if aconv (concl th') want then ACCEPT_TAC th' g3
                         else (Printf.printf "LOCAL2 MISM\n%!"; raise (Failure "RCXASSERT2"))) ]) g2) ]) gs) ;
           ALL_TAC ]) g)) THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  try let l,_ = dest_eq (concl th) in
      aconv l `read RCX q2` && not (aconv (concl th) `read RCX q2 = word 1`)
  with _ -> false) THEN
CMADD_MARK "R1_M1_RCX2" THEN
CMADD_QDEBUG 3 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q3" CMADD_REGS THEN
CMADD_QDEBUG 4 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q4" CMADD_REGS THEN
CMADD_QDEBUG 5 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q5" CMADD_REGS THEN
CMADD_QDEBUG 6 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q6" CMADD_REGS THEN
CMADD_QDEBUG 7 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q7" CMADD_REGS THEN
CMADD_QDEBUG 8 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q8" CMADD_REGS THEN
CMADD_QDEBUG 9 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q9" CMADD_REGS THEN
CMADD_MARK "R1_M1_S9" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q10"
  (CMADD_REGS @ [`(memory :> bytes64 (word z))`]) THEN
CMADD_QSTEPS_TAC BIGNUM_CMADD_EXEC CMADD_REGS (11--12) THEN
CMADD_MARK "R1_M1_S12" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q12` in
      let eq = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
      let is_val_word th = try
          let l,_ = dest_eq (concl th) in
          let v,w = dest_comb l in
          fst (dest_const v) = "val" &&
          (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
        with _ -> false in
      let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
      let read_eqs = map snd (filter (fun (_,th) ->
          try
            let l,_ = dest_eq (concl th) in
            if aconv l lhs0 then false else
            match strip_comb l with
            | (h, [a; b]) ->
                fst (dest_const h) = "read" &&
                (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
            | _ -> false
          with _ -> false) asl) in
      let num1 = [!CMADD_M1_ONE] in
      let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
      let th' = try
          let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
          let bth = REWRITE_RULE num1 bth0 in
          REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1
        with Failure _ ->
          REWRITE_RULE (num1 @ [WORD_ZX_1]) th1 in
      let want = `read RCX q12 = word 1` in
      Printf.printf "ASSERTDBG R1 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
      if aconv (concl th') want then ASSUME_TAC th' g
      else (Printf.printf "RCXASSERT MISM R1 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))) THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q13" CMADD_REGS THEN
SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1_M1") THENL [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
(fun g ->
      let (asl,_) = g in
      let zfiff = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) `read ZF q13` with _ -> false) asl) in
      let wsub = snd (find (fun p -> fst p = "WSUB_1_M1") asl) in
      let rcx12 = snd (find (fun (_,th) ->
          aconv (concl th) `read RCX q12 = word 1`) asl) in
      let th = REWRITE_RULE [rcx12; wsub; VAL_WORD_0; WORD_ZX_1] zfiff in
      Printf.printf "ZFTRACE: %s\n%!" (string_of_term (concl th));
      if aconv (concl th) `read ZF q13` then ASSUME_TAC th g
      else ASSUME_TAC (EQT_ELIM th) g) THEN
CMADD_MARK "R1_M1_S13" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s0" CMADD_REGS THEN
CMADD_MARK "R1_M1_S0" THEN
SUBGOAL_THEN `0 < n` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < (n + 1)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * (n + 1) < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `(n + 1):num`] CMADD_NO_BOUND) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word x,8 * n)) q7 = a` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `a < 2 EXP (64 * n)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word x,n) q7 = a` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit a 0 = val (read (memory :> bytes64 (word x)) q7)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word x:int64`; `n:num`; `0:num`; `a:num`; `q7:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) q9 = d`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word z) (word 8), (n + 1) - 1) q9` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) q9 =
   val (read (memory :> bytes64 (word z)) q9) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~((n + 1) = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `d = val (read (memory :> bytes64 (word z)) q9) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 =
   val (word_add (read (memory :> bytes64 (word z)) q9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `(n + 1):num`;
      `val (word_add (read (memory :> bytes64 (word z)) q9)
           (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`;
      `q9:x86state`; `s0:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word z)) q9)
         (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                     ((word_add (word z) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `(n + 1):num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "q9" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word z)) q9) +
      val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) =
   bitval (read CF s0)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s0 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word z)) q9) +
         val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word z)) q9) +
   val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64) =
   2 EXP 64 * bitval (read CF s0) +
   val (word_add (read (memory :> bytes64 (word z)) q9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word z)) q9`;
                 `word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) =
   val (read (memory :> bytes64 (word x)) q7) * c`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word c:int64) = c` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word x)) q7`; `word c:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read R11 s0) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read R11 s0 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j) = bigdigit a 0` (LABEL_TAC "NSUM1") THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word z)) q9)
       (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) +
               bitval (read CF s0)) =
   d + c * val (read (memory :> bytes64 (word x)) q7)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word z)) q9)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word z)) q9)
              (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`;
       `d:num`; `R:num`; `val (read (memory :> bytes64 (word x)) q7)`; `c:num`;
       `bitval (read CF s0)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)`;
       `c:num`; `val (read (memory :> bytes64 (word x)) q7)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word x)) q7` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s0` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 
SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 + 2 EXP 64 * (val (read R11 s0) + bitval (read CF s0)) = d + c * nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j)` (LABEL_TAC "BASE_M1") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let alg = get "ALGCONCL" and postdec = get "POSTDEC"
      and r11v = get "R11VAL" and srcdig = get "SRCDIG" and nsum1 = get "NSUM1" in
      let alg = REWRITE_RULE[ARITH_RULE `!a b c:num. a + (b + c) = (a + b) + c`] alg in
      let th0 = REWRITE_RULE[SYM postdec] alg in
      let th = REWRITE_RULE[SYM r11v] th0 in
      let th = REWRITE_RULE[SYM srcdig] th in
      let th = REWRITE_RULE[SYM nsum1] th in
      let (_,w) = g in
      let rec dd t1 t2 =
        if aconv t1 t2 then "EQ"
        else if is_comb t1 && is_comb t2 then
          let l1,r1 = dest_comb t1 and l2,r2 = dest_comb t2 in
          if not (aconv l1 l2) then "HF: " ^ string_of_term l1 ^ "  VS  " ^ string_of_term l2
          else dd r1 r2
        else if is_abs t1 && is_abs t2 then
          let v1,b1 = dest_abs t1 and v2,b2 = dest_abs t2 in
          dd b1 (subst [v1,v2] b2)
        else "AT: [" ^ string_of_term t1 ^ "] ty=" ^ string_of_type (type_of t1)
             ^ "  VS  [" ^ string_of_term t2 ^ "] ty=" ^ string_of_type (type_of t2) in
      Printf.printf "BASEDBG R1\nTH=%s\nWANT=%s\nDIFF=%s\n%!" (string_of_term (concl th)) (string_of_term w) (dd (concl th) w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 + 2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * nsum {j:num | j < n} (\j. 2 EXP (64 * j) * bigdigit a j)` (LABEL_TAC "INV0") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let base = get "BASE_M1" in
      let meq = !CMADD_M1_ONE in
      let w64 = REWRITE_RULE[SYM meq] (ARITH_RULE `64 * 1 = 64`) in
      let weq = BETA_RULE (AP_TERM `\k:num. 2 EXP k` (SYM w64)) in
      let seteq = SYM (REWRITE_CONV[meq] `{j:num | j < n}`) in
      let th = REWRITE_RULE[weq; seteq] base in
      let (_,w) = g in
      Printf.printf "INV0DBG R1 match=%b\nTH=%s\nWANT=%s\n%!" (aconv (concl th) w) (string_of_term (concl th)) (string_of_term w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R1_M1_INV0" THEN
SUBGOAL_THEN `read RDI s0 = word 1` ASSUME_TAC THENL
 [ (fun g ->
     let n1 = !CMADD_M1_ONE in
     let wsub = MATCH_MP (ISPECL [`1 + 1`; `1`] CMADD_WORD_SUB_WORD)
                   (ARITH_RULE `1 <= 1 + 1`) in
     let wsub = REWRITE_RULE[ARITH_RULE `(1 + 1) - 1 = 1`] wsub in
     CMADD_DBG_GOALS "R1RDI" (ASM_REWRITE_TAC[n1; wsub; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) g) ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_RDI" THEN
SUBGOAL_THEN `read RCX s0 = word 0` ASSUME_TAC THENL [ CMADD_DBG_GOALS "RCXS0_R1" (ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_RCXS0" THEN
SUBGOAL_THEN `read RSI s0 = word z` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "RSI_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R8 s0 = word x` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R8_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R9 s0 = word c` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R9_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R10 s0 = word n` ASSUME_TAC THENL
 [ (fun g ->
     let w = SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE)) in
     Printf.printf "R10ONE R1: %s\n%!" (string_of_term (concl w));
     CMADD_DBG_GOALS "R10_R1" (ASM_REWRITE_TAC[w; WORD_ZX_1]) g) ; ALL_TAC ] THEN
SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "ZF_R1" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
CMADD_MARK "R1_M1_DISCARD" THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  let tm = concl th in
  let qv i = mk_var("q" ^ string_of_int i, `:x86state`) in
  let qmem = List.exists (fun i -> vfree_in (qv i) tm) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  let hasname c = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true with _ -> false in
  let is_rip = try let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && fst(dest_const a) = "RIP"
      | _ -> false with _ -> false in
  let keep = is_rip || hasname "bytes_loaded" || hasname "events" in
  let var_eq_one v = try let l,r = dest_eq tm in
      fst (dest_var l) = v && dest_small_numeral r = 1 with _ -> false in
  let canon = [ `read RDI s0 = word 1`; `read RCX s0 = word 0`;
                `read RSI s0 = word z`; `read R8 s0 = word x`;
                `read R9 s0 = word c`; `read R10 s0 = word n`; `read ZF s0` ] in
  let is_canon = List.exists (fun ct -> aconv tm ct) canon in
  let is_s0_reg = try
      let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && (try fst(dest_var b) = "s0" with _ -> false) &&
          (let cn = fst(dest_const a) in cn = "RDI" || cn = "RCX" || cn = "RSI" || cn = "R8" || cn = "R9" || cn = "R10" || cn = "ZF")
      | _ -> false
    with _ -> false in
  (qmem && not keep) || var_eq_one "n" || var_eq_one "p" || (is_s0_reg && not is_canon)) THEN
(fun g -> let (asl,_) = g in
  List.iter (fun (_,th) -> let s = string_of_term (concl th) in
    if String.length s <= 35 then Printf.printf "SMALLASM R1: %s\n%!" s) asl;
  ALL_TAC g) THEN

  CMADD_MARK "R1_INIT" THEN
  SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < n} (\j. 2 EXP (64 * j) * bigdigit a j) = a` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 + 2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * (n + 1) < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `(n + 1):num`] CMADD_NO_BOUND) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R1_PRE" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s2" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S2" THEN
  SUBGOAL_THEN `val (read R11 s2) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ (fun g ->
       let (asl,_) = g in
       let bnd = snd (find (fun (_,th) -> aconv (concl th) `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64`) asl) in
       let readeqs = map snd (filter (fun (_,th) -> try let l,_ = dest_eq (concl th) in
         match strip_comb l with (h,[a;b]) -> fst (dest_const h) = "read" | _ -> false with _ -> false) asl) in
       let bndp = REWRITE_RULE (WORD_ADD_0 :: readeqs) bnd in
       Printf.printf "BNDP=%s\n%!" (string_of_term (concl bndp));
       (SUBGOAL_THEN (concl bndp) ASSUME_TAC THENL [ ACCEPT_TAC bndp ; ALL_TAC ] THEN
        CMADD_CHK "R11V2" (ASM_SIMP_TAC[CMADD_VAL_WORD_ADD_BITVAL; VAL_WORD_BITVAL; VAL_WORD_0; WORD_ADD_0; DIMINDEX_64; VAL_WORD_1])) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read R11 s2 = word (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read R11 s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s3" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_1; VAL_WORD_0; ARITH_RULE `~(1 = 0)`] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s4" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S4" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s5" CMADD_REGS THEN
  CMADD_MARK "R1_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read R11 s0) (word (bitval (read CF s0)))) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5) = val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0` in
      let y = `(word_add (read R11 s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_ADDREL" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s6" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s7" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s8" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S8" THEN
  SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1") THENL
   [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s9" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S9" THEN
  SUBGOAL_THEN `read R11 s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s10" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s11" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S11" THEN
  SUBGOAL_THEN `n < n + 1` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word z:int64`; `(n + 1):num`; `n:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < n + 1 /\ ~(j = n) ==>
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * n))):int64,8)
                                  ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `(n + 1):num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word z:int64`; `(n + 1):num`; `n:num`;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word z,n) s0 + 2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (n + 1)) = 2 EXP (64 * n) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (n + 1) = 64 * n + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R1_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) =
    val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R1_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)) +
    2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 + 2 EXP (64 * (n + 1)) * bitval (read CF s9) = d + c * a` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R1_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * n)`; `2 EXP (64 * (n + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0)`; `val (read R11 s0) + bitval (read CF s0)`;
       `bignum_from_memory (word z,n) s0`;
       `bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `bitval (read CF s9)`; `d:num`; `c * a:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 < 2 EXP (64 * (n + 1))` (LABEL_TAC "BND_MEM9") THENL
   [ MP_TAC (ISPECL [`(n + 1):num`; `word z:int64`; `s9:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 = read (memory :> bytes (word z,8 * (n + 1))) s5` (LABEL_TAC "MEM95") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s5 < 2 EXP (64 * (n + 1))` (LABEL_TAC "BND_MEM5") THENL
   [ USE_THEN "BND_MEM9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s5 + 2 EXP (64 * (n + 1)) * bitval (read CF s9) = d + c * a` (LABEL_TAC "INV5") THENL
   [ USE_THEN "INV9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_FINAL" THEN
  CMADD_PRINT_GOAL "R1_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R1_LOW" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`(n + 1):num`; `d:num`; `c:num`; `a:num`;
       `read (memory :> bytes (word z,8 * (n + 1))) s5`;
       `bitval (read CF s9)`] CMADD_FINAL_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
     CMADD_MARK "R1_HIGH" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * (n + 1))) = bitval (read CF s9)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`(n + 1):num`; `d:num`; `c:num`; `a:num`;
          `read (memory :> bytes (word z,8 * (n + 1))) s5`;
          `bitval (read CF s9)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     CMADD_MARK "R1_HIGHDIV" THEN
     ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0; ARITH_RULE `2 EXP 64 = 18446744073709551616`] ]
) g with e -> (Printf.printf "CMADD_M1_R1_FAIL: %s\n%!" (Printexc.to_string e ^ " TRACE: " ^ Printexc.get_backtrace ()); ALL_TAC g)) ;
        SUBGOAL_THEN `2 <= p - MIN p n` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
 ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75` `\i s. (read RDI s = word i /\ read R10 s = word (p - i) /\ read RSI s = word z /\ read R8 s = word x /\ read R9 s = word c /\ bignum_from_memory (word z,p) s + 2 EXP (64 * (p - i)) * bitval (read CF s) = d + c * a /\ read R11 s = word 0) /\ (read ZF s <=> (read RDI s = word 0))` THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; (fun g -> try (
  CMADD_MARK "R2_START" THEN
  SUBGOAL_THEN `2 <= p - MIN p n` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= p` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= n` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P1" THEN
  SUBGOAL_THEN `MIN p n = n` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN p n = p` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_P2" THEN
  SUBGOAL_THEN `p - (p - n - 1) = n + 1` (LABEL_TAC "ARITH_P") THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 <= p - n` (LABEL_TAC "LE2") THENL [ FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= p - n` (LABEL_TAC "LE1") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= p - n - 1` (LABEL_TAC "LE1_SUB") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P3" THEN
  REWRITE_TAC[SUB_0] THEN
  CMADD_MARK "R2_P4" THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
CMADD_MARK "R2_M1_INIT" THEN
ENSURES_INIT_TAC "q0" THEN
CMADD_MARK "R2_M1_Q0" THEN
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
CMADD_MARK "R2_M1_BRIDGE" THEN
CMADD_MARK "R2_M1_P1" THEN
CMADD_M1_CAPTURE_TAC `n = 1` THEN
CMADD_MARK "R2_M1_P2" THEN
SUBGOAL_THEN `~(p < n)` (fun th -> LABEL_TAC "BRANCH_EQ" (EQF_INTRO th)) THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_P3" THEN

CMADD_MARK "R2_M1_PREP" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q1" CMADD_REGS THEN
CMADD_MARK "R2_M1_S1" THEN
(fun g ->
   let (asl,_) = g in
   let eq_lhs lhs = snd (find (fun (_,th) ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false) asl) in
   let cfiff = eq_lhs `read CF q1` in
   let rdi_eq = eq_lhs `read RDI q0` in
   let rcx_eq = eq_lhs `read RCX q0` in
   let is_val_word th = try
       let l,_ = dest_eq (concl th) in
       let v,w = dest_comb l in
       fst (dest_const v) = "val" &&
       (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
     with _ -> false in
   let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
   let num1_eqs = [!CMADD_M1_ONE] in
   let th1 = REWRITE_RULE num1_eqs (REWRITE_RULE (rdi_eq :: rcx_eq :: val_eqs) cfiff) in
   let p = snd (dest_eq (concl th1)) in
   let simpl_val = map (fun th -> REWRITE_RULE num1_eqs th) val_eqs in
   let bth_opt = try Some (snd (find (fun p -> fst p = "BRANCH_EQ") asl)) with _ -> None in
   match bth_opt with
   | Some bth0 ->
       let bth = REWRITE_RULE num1_eqs bth0 in
       Printf.printf "CFTRACE: p=%s bth=%s\n%!" (string_of_term p) (string_of_term (concl bth));
       let th2 = REWRITE_RULE[bth] th1 in
       (MAP_EVERY ASSUME_TAC (th2 :: bth :: simpl_val)) g
   | None ->
       Printf.printf "CFTRACE(nobr): p=%s\n%!" (string_of_term p);
       (MAP_EVERY ASSUME_TAC (th1 :: simpl_val)) g) THEN
CMADD_MARK "R2_M1_CF" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q2" CMADD_REGS THEN
CMADD_MARK "R2_M1_S2" THEN
CMADD_MARK "R2_M1_PREASSERT" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q2` in
      let want = `read RCX q2 = word 1` in
      let compute gs =
        let (asl2,_) = gs in
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl2) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl2) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl2) in
        let num1 = [!CMADD_M1_ONE] in
        REWRITE_RULE (read_eqs @ val_eqs) eq, num1, want in
      let has_branch = try ignore (find (fun p -> fst p = "BRANCH_EQ") asl); true with _ -> false in
      if has_branch then
        let eq = snd (find (fun (_,th) ->
            try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
        let is_val_word th = try
            let l,_ = dest_eq (concl th) in
            let v,w = dest_comb l in
            fst (dest_const v) = "val" &&
            (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
          with _ -> false in
        let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
        let read_eqs = map snd (filter (fun (_,th) ->
            try
              let l,_ = dest_eq (concl th) in
              if aconv l lhs0 then false else
              match strip_comb l with
              | (h, [a; b]) ->
                  fst (dest_const h) = "read" &&
                  (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
              | _ -> false
            with _ -> false) asl) in
        let num1 = [!CMADD_M1_ONE] in
        let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
        let bth = REWRITE_RULE num1 bth0 in
        let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
        let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
        Printf.printf "ASSERTDBG R2 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
        if aconv (concl th') want then ASSUME_TAC th' g
        else (Printf.printf "RCXASSERT MISM R2 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))
      else
        ((SUBGOAL_THEN want ASSUME_TAC THENL
         [ (fun gs -> (ASM_CASES_TAC `p < n` THENL
              [ (fun g1 ->
                  let th1, num1, want = compute g1 in
                  let (asl1,_) = g1 in
                  let b1 = snd (find (fun (_,th) -> aconv (concl th) `p < n`) asl1) in
                  let bth = REWRITE_RULE num1 (EQT_INTRO b1) in
                  let th' = REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1 in
                  Printf.printf "ASSERTLOCAL1 R2 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                  if aconv (concl th') want then ACCEPT_TAC th' g1
                  else (Printf.printf "LOCAL1 MISM\n%!"; raise (Failure "RCXASSERT1"))) ;
                (fun g2 ->
                  (SUBGOAL_THEN `n = 1` ASSUME_TAC THENL
                    [ (fun gh ->
                         let (aslh,_) = gh in
                         let findc tm = snd (find (fun (_,th) -> aconv (concl th) tm) aslh) in
                         let p1 = !CMADD_M1_ONE in
                         let ple = findc `p <= n` in
                         let b2n = findc `~(p < n)` in
                         let lemma = ARITH_RULE `!p:num n:num. p = 1 /\ p <= n /\ ~(p < n) ==> n = 1` in
                         ACCEPT_TAC (MATCH_MP (SPECL [`p:num`; `n:num`] lemma) (CONJ p1 (CONJ ple b2n))) gh) ;
                      (fun g3 ->
                         let th1, num1, want = compute g3 in
                         let (asl3,_) = g3 in
                         let n1 = snd (find (fun (_,th) -> aconv (concl th) `n = 1`) asl3) in
                         let b2 = snd (find (fun (_,th) -> aconv (concl th) `~(p < n)`) asl3) in
                         let bth = REWRITE_RULE (num1 @ [n1]) (EQF_INTRO b2) in
                         let th' = REWRITE_RULE (num1 @ [n1; bth; WORD_ZX_1]) th1 in
                         Printf.printf "ASSERTLOCAL2 R2 th1=%s th'=%s\n%!" (string_of_term (concl th1)) (string_of_term (concl th'));
                         if aconv (concl th') want then ACCEPT_TAC th' g3
                         else (Printf.printf "LOCAL2 MISM\n%!"; raise (Failure "RCXASSERT2"))) ]) g2) ]) gs) ;
           ALL_TAC ]) g)) THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  try let l,_ = dest_eq (concl th) in
      aconv l `read RCX q2` && not (aconv (concl th) `read RCX q2 = word 1`)
  with _ -> false) THEN
CMADD_MARK "R2_M1_RCX2" THEN
CMADD_QDEBUG 3 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q3" CMADD_REGS THEN
CMADD_QDEBUG 4 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q4" CMADD_REGS THEN
CMADD_QDEBUG 5 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q5" CMADD_REGS THEN
CMADD_QDEBUG 6 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q6" CMADD_REGS THEN
CMADD_QDEBUG 7 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q7" CMADD_REGS THEN
CMADD_QDEBUG 8 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q8" CMADD_REGS THEN
CMADD_QDEBUG 9 THEN X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q9" CMADD_REGS THEN
CMADD_MARK "R2_M1_S9" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q10"
  (CMADD_REGS @ [`(memory :> bytes64 (word z))`]) THEN
CMADD_QSTEPS_TAC BIGNUM_CMADD_EXEC CMADD_REGS (11--12) THEN
CMADD_MARK "R2_M1_S12" THEN
(fun g ->
      let (asl,_) = g in
      let lhs0 = `read RCX q12` in
      let eq = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) lhs0 with _ -> false) asl) in
      let is_val_word th = try
          let l,_ = dest_eq (concl th) in
          let v,w = dest_comb l in
          fst (dest_const v) = "val" &&
          (try fst (dest_const (fst (strip_comb w))) = "word" with _ -> false)
        with _ -> false in
      let val_eqs = map snd (filter (fun (_,th) -> is_val_word th) asl) in
      let read_eqs = map snd (filter (fun (_,th) ->
          try
            let l,_ = dest_eq (concl th) in
            if aconv l lhs0 then false else
            match strip_comb l with
            | (h, [a; b]) ->
                fst (dest_const h) = "read" &&
                (let cn = fst (dest_const a) in cn = "RCX" || cn = "RDI" || cn = "CF")
            | _ -> false
          with _ -> false) asl) in
      let num1 = [!CMADD_M1_ONE] in
      let th1 = REWRITE_RULE (read_eqs @ val_eqs) eq in
      let th' = try
          let bth0 = snd (find (fun p -> fst p = "BRANCH_EQ") asl) in
          let bth = REWRITE_RULE num1 bth0 in
          REWRITE_RULE (num1 @ [bth; WORD_ZX_1]) th1
        with Failure _ ->
          REWRITE_RULE (num1 @ [WORD_ZX_1]) th1 in
      let want = `read RCX q12 = word 1` in
      Printf.printf "ASSERTDBG R2 eq=%s\nTHPRIME=%s\n%!" (string_of_term (concl eq)) (string_of_term (concl th'));
      if aconv (concl th') want then ASSUME_TAC th' g
      else (Printf.printf "RCXASSERT MISM R2 want=%s\n%!" (string_of_term want); raise (Failure "RCXASSERT"))) THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "q13" CMADD_REGS THEN
SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1_M1") THENL [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
(fun g ->
      let (asl,_) = g in
      let zfiff = snd (find (fun (_,th) ->
          try aconv (fst (dest_eq (concl th))) `read ZF q13` with _ -> false) asl) in
      let wsub = snd (find (fun p -> fst p = "WSUB_1_M1") asl) in
      let rcx12 = snd (find (fun (_,th) ->
          aconv (concl th) `read RCX q12 = word 1`) asl) in
      let th = REWRITE_RULE [rcx12; wsub; VAL_WORD_0; WORD_ZX_1] zfiff in
      Printf.printf "ZFTRACE: %s\n%!" (string_of_term (concl th));
      if aconv (concl th) `read ZF q13` then ASSUME_TAC th g
      else ASSUME_TAC (EQT_ELIM th) g) THEN
CMADD_MARK "R2_M1_S13" THEN
X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s0" CMADD_REGS THEN
CMADD_MARK "R2_M1_S0" THEN
SUBGOAL_THEN `0 < n` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < p` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 CMADD_MARK "R2_B7" THEN SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word x,8 * n)) q7 = a` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `a < 2 EXP (64 * n)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word x,n) q7 = a` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit a 0 = val (read (memory :> bytes64 (word x)) q7)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word x:int64`; `n:num`; `0:num`; `a:num`; `q7:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) q9 = d`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word z) (word 8), p - 1) q9` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) q9 =
   val (read (memory :> bytes64 (word z)) q9) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `d = val (read (memory :> bytes64 (word z)) q9) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
   val (word_add (read (memory :> bytes64 (word z)) q9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`;
      `val (word_add (read (memory :> bytes64 (word z)) q9)
           (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`;
      `q9:x86state`; `s0:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word z)) q9)
         (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                     ((word_add (word z) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `p:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "q9" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word z)) q9) +
      val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) =
   bitval (read CF s0)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s0 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word z)) q9) +
         val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word z)) q9) +
   val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64) =
   2 EXP 64 * bitval (read CF s0) +
   val (word_add (read (memory :> bytes64 (word z)) q9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word z)) q9`;
                 `word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) =
   val (read (memory :> bytes64 (word x)) q7) * c`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word c:int64) = c` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word x)) q7`; `word c:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read R11 s0) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read R11 s0 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j) = bigdigit a 0` (LABEL_TAC "NSUM1") THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word z)) q9)
       (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) +
               bitval (read CF s0)) =
   d + c * val (read (memory :> bytes64 (word x)) q7)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word z)) q9)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word z)) q9)
              (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64))`;
       `d:num`; `R:num`; `val (read (memory :> bytes64 (word x)) q7)`; `c:num`;
       `bitval (read CF s0)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) q7) * c):int128)):int64)`;
       `c:num`; `val (read (memory :> bytes64 (word x)) q7)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word x)) q7` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s0` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP 64 * (val (read R11 s0) + bitval (read CF s0)) = d + c * nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j)` (LABEL_TAC "BASE_M1") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let alg = get "ALGCONCL" and postdec = get "POSTDEC"
      and r11v = get "R11VAL" and srcdig = get "SRCDIG" and nsum1 = get "NSUM1" in
      let alg = REWRITE_RULE[ARITH_RULE `!a b c:num. a + (b + c) = (a + b) + c`] alg in
      let th0 = REWRITE_RULE[SYM postdec] alg in
      let th = REWRITE_RULE[SYM r11v] th0 in
      let th = REWRITE_RULE[SYM srcdig] th in
      let th = REWRITE_RULE[SYM nsum1] th in
      let (_,w) = g in
      let rec dd t1 t2 =
        if aconv t1 t2 then "EQ"
        else if is_comb t1 && is_comb t2 then
          let l1,r1 = dest_comb t1 and l2,r2 = dest_comb t2 in
          if not (aconv l1 l2) then "HF: " ^ string_of_term l1 ^ "  VS  " ^ string_of_term l2
          else dd r1 r2
        else if is_abs t1 && is_abs t2 then
          let v1,b1 = dest_abs t1 and v2,b2 = dest_abs t2 in
          dd b1 (subst [v1,v2] b2)
        else "AT: [" ^ string_of_term t1 ^ "] ty=" ^ string_of_type (type_of t1)
             ^ "  VS  [" ^ string_of_term t2 ^ "] ty=" ^ string_of_type (type_of t2) in
      Printf.printf "BASEDBG R2\nTH=%s\nWANT=%s\nDIFF=%s\n%!" (string_of_term (concl th)) (string_of_term w) (dd (concl th) w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R2_B4" THEN SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * nsum {j:num | j < n} (\j. 2 EXP (64 * j) * bigdigit a j)` (LABEL_TAC "INV0") THENL
 [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let base = get "BASE_M1" in
      let meq = !CMADD_M1_ONE in
      let w64 = REWRITE_RULE[SYM meq] (ARITH_RULE `64 * 1 = 64`) in
      let weq = BETA_RULE (AP_TERM `\k:num. 2 EXP k` (SYM w64)) in
      let seteq = SYM (REWRITE_CONV[meq] `{j:num | j < n}`) in
      let th = REWRITE_RULE[weq; seteq] base in
      let (_,w) = g in
      Printf.printf "INV0DBG R2 match=%b\nTH=%s\nWANT=%s\n%!" (aconv (concl th) w) (string_of_term (concl th)) (string_of_term w);
      ACCEPT_TAC th g) ;
   ALL_TAC ] THEN
CMADD_MARK "R2_M1_INV0" THEN
SUBGOAL_THEN `read RDI s0 = word (p - n)` ASSUME_TAC THENL
 [ (fun g ->
     let (asl,_) = g in
     let n1 = !CMADD_M1_ONE in
     let le = snd (find (fun (_,th) ->
         try aconv (concl th) `2 <= p - n` with _ -> false) asl) in
     let le1p = MATCH_MP (ARITH_RULE `!a b:num. 2 <= a - b ==> 1 <= a`) le in
     let wsub = MATCH_MP (ISPECL [`p:num`; `1`] CMADD_WORD_SUB_WORD) le1p in
     CMADD_DBG_GOALS "R2RDI" (ASM_REWRITE_TAC[n1; wsub; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) g) ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_RDI" THEN
SUBGOAL_THEN `read RCX s0 = word 0` ASSUME_TAC THENL [ CMADD_DBG_GOALS "RCXS0_R2" (ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_0; VAL_WORD_1]) ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_RCXS0" THEN
SUBGOAL_THEN `read RSI s0 = word z` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "RSI_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R8 s0 = word x` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R8_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R9 s0 = word c` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "R9_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
SUBGOAL_THEN `read R10 s0 = word n` ASSUME_TAC THENL
 [ (fun g ->
     let w = SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE)) in
     Printf.printf "R10ONE R2: %s\n%!" (string_of_term (concl w));
     CMADD_DBG_GOALS "R10_R2" (ASM_REWRITE_TAC[w; WORD_ZX_1]) g) ; ALL_TAC ] THEN
SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL
 [ CMADD_DBG_GOALS "ZF_R2" (ASM_REWRITE_TAC[]) ; ALL_TAC ] THEN
CMADD_MARK "R2_M1_DISCARD" THEN
DISCARD_ASSUMPTIONS_TAC (fun th ->
  let tm = concl th in
  let qv i = mk_var("q" ^ string_of_int i, `:x86state`) in
  let qmem = List.exists (fun i -> vfree_in (qv i) tm) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
  let hasname c = try ignore (find_term (fun u ->
      try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true with _ -> false in
  let is_rip = try let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && fst(dest_const a) = "RIP"
      | _ -> false with _ -> false in
  let keep = is_rip || hasname "bytes_loaded" || hasname "events" in
  let var_eq_one v = try let l,r = dest_eq tm in
      fst (dest_var l) = v && dest_small_numeral r = 1 with _ -> false in
  let canon = [ `read RDI s0 = word (p - n)`; `read RCX s0 = word 0`;
                `read RSI s0 = word z`; `read R8 s0 = word x`;
                `read R9 s0 = word c`; `read R10 s0 = word n`; `read ZF s0` ] in
  let is_canon = List.exists (fun ct -> aconv tm ct) canon in
  let is_s0_reg = try
      let l,_ = dest_eq tm in
      match strip_comb l with
      | (h,[a;b]) -> fst(dest_const h) = "read" && (try fst(dest_var b) = "s0" with _ -> false) &&
          (let cn = fst(dest_const a) in cn = "RDI" || cn = "RCX" || cn = "RSI" || cn = "R8" || cn = "R9" || cn = "R10" || cn = "ZF")
      | _ -> false
    with _ -> false in
  (qmem && not keep) || var_eq_one "n" || var_eq_one "p" || (is_s0_reg && not is_canon)) THEN
(fun g -> let (asl,_) = g in
  List.iter (fun (_,th) -> let s = string_of_term (concl th) in
    if String.length s <= 35 then Printf.printf "SMALLASM R2: %s\n%!" s) asl;
  ALL_TAC g) THEN

  CMADD_MARK "R2_INIT" THEN
  CMADD_MARK "R2_B1" THEN SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  CMADD_MARK "R2_B2" THEN SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R2_B3" THEN SUBGOAL_THEN `nsum {j:num | j < n} (\j. 2 EXP (64 * j) * bigdigit a j) = a` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R2_B5" THEN SUBGOAL_THEN `p - n < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_B6" THEN SUBGOAL_THEN `val (word (p - n):int64) = p - n` (LABEL_TAC "VAL_PN") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * p < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R2_PRE" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s2" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S2" THEN
  SUBGOAL_THEN `val (read R11 s2) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ (fun g ->
       let (asl,_) = g in
       let bnd = snd (find (fun (_,th) -> aconv (concl th) `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64`) asl) in
       let readeqs = map snd (filter (fun (_,th) -> try let l,_ = dest_eq (concl th) in
         match strip_comb l with (h,[a;b]) -> fst (dest_const h) = "read" | _ -> false with _ -> false) asl) in
       let bndp = REWRITE_RULE (WORD_ADD_0 :: readeqs) bnd in
       Printf.printf "BNDP=%s\n%!" (string_of_term (concl bndp));
       (SUBGOAL_THEN (concl bndp) ASSUME_TAC THENL [ ACCEPT_TAC bndp ; ALL_TAC ] THEN
        CMADD_CHK "R11V2" (ASM_SIMP_TAC[CMADD_VAL_WORD_ADD_BITVAL; VAL_WORD_BITVAL; VAL_WORD_0; WORD_ADD_0; DIMINDEX_64; VAL_WORD_1])) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read R11 s2 = word (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read R11 s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s3" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_0] THEN
     MATCH_MP_TAC CMADD_NE0_OF_GE2 THEN USE_THEN "LE2" ACCEPT_TAC ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s4" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S4" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s5" CMADD_REGS THEN
  CMADD_MARK "R2_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read R11 s0) (word (bitval (read CF s0)))) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5) = val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0` in
      let y = `(word_add (read R11 s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_ADDREL" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s6" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s7" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s8" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S8" THEN
  SUBGOAL_THEN `word_sub (word (p - n):int64) (word 1) = word (p - n - 1)` (LABEL_TAC "WSUB_R") THENL
   [ (fun g -> let (_,w) = g in Printf.printf "WSUBR_PREM: %s\n%!" (string_of_term w); (MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN USE_THEN "LE1" (fun th -> Printf.printf "LE1: %s\n%!" (string_of_term (concl th)); ACCEPT_TAC th)) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `p - n - 1 < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (word (p - n - 1):int64) = p - n - 1` (LABEL_TAC "VAL_SUB_R") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `~read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN
     (fun g -> let (_,w) = g in Printf.printf "NE0_PREM: %s\n%!" (string_of_term w); (MATCH_MP_TAC CMADD_NE0_OF_GE1 THEN USE_THEN "LE1_SUB" (fun th -> Printf.printf "LE1SUB: %s\n%!" (string_of_term (concl th)); ACCEPT_TAC th)) g) ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(p - n <= 1)` (fun th -> ASSUME_TAC (EQF_INTRO th)) THENL
   [ (fun g -> let (_,w) = g in Printf.printf "LE2_PREM: %s\n%!" (string_of_term w); (MATCH_MP_TAC (ARITH_RULE `!x:num. 2 <= x ==> ~(x <= 1)`) THEN USE_THEN "LE2" (fun th -> Printf.printf "LE2: %s\n%!" (string_of_term (concl th)); ACCEPT_TAC th)) g) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s9" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S9" THEN
  SUBGOAL_THEN `read R11 s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  CMADD_MARK "R2_R11" THEN
  SUBGOAL_THEN `word_add (word n:int64) (word 1) = word (n + 1)` (LABEL_TAC "WADD_R") THENL
   [ REWRITE_TAC[CMADD_WORD_ADD_WORD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_WADD" THEN
  SUBGOAL_THEN `n < p` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_JLT" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word z:int64`; `p:num`; `n:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < p /\ ~(j = n) ==>
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * n))):int64,8)
                                  ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `p:num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           USE_THEN "JLT" ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `n:num`;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word z,n) s0 + 2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (n + 1)) = 2 EXP (64 * n) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (n + 1) = 64 * n + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) =
    val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R2_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)) +
    2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R2_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 + 2 EXP (64 * (n + 1)) * bitval (read CF s9) = d + c * a` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R2_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * n)`; `2 EXP (64 * (n + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0)`; `val (read R11 s0) + bitval (read CF s0)`;
       `bignum_from_memory (word z,n) s0`;
       `bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `bitval (read CF s9)`; `d:num`; `c * a:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  CMADD_MARK "R2_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0] THEN
  CMADD_MARK "R2_FINAL" THEN
  CMADD_PRINT_GOAL "R2_GOAL" THEN
  ASM_REWRITE_TAC[CMADD_WORD_ADD_WORD]
) g with e -> (Printf.printf "CMADD_M1_R2_FAIL: %s\n%!" (Printexc.to_string e ^ " TRACE: " ^ Printexc.get_backtrace ()); ALL_TAC g)) ; (fun g -> try
  (X_GEN_TAC `i:num` THEN STRIP_TAC THEN
   SUBGOAL_THEN `MIN p n <= p` (LABEL_TAC "K_LE_P") THENL
    [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `8 * p < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
    [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
      REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `p - (i + 1) < p` (LABEL_TAC "J_LT_P") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `p - (i + 1) < 2 EXP 64` (LABEL_TAC "J_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `i < 2 EXP 64` (LABEL_TAC "I_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `1 <= i + 1` (LABEL_TAC "ISUB1") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(i + 1) - 1 = i` (LABEL_TAC "ISUB2") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(p - (i + 1)) + 1 = p - i` (LABEL_TAC "J_SUC") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (1--3) THEN
   CMADD_MARK "TAIL_STEPS" THEN
   SUBGOAL_THEN `val (word (p - (i + 1)):int64) = p - (i + 1)` (LABEL_TAC "VALJ") THENL
    [ CMADD_CHK "VALJ" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   USE_THEN "VALJ" (fun vj -> RULE_ASSUM_TAC(REWRITE_RULE[vj]) THEN REWRITE_TAC[vj]) THEN
   SUBGOAL_THEN `val (word i:int64) = i` (LABEL_TAC "VALI") THENL
    [ CMADD_CHK "VALI" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_sub (word (i + 1):int64) (word 1) = word i` (LABEL_TAC "WSUB1") THENL
    [ CMADD_CHK "WSUB1" (ASM_SIMP_TAC[CMADD_WORD_SUB_WORD]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_add (word (p - (i + 1)):int64) (word 1) = word (p - i)` (LABEL_TAC "WADD1") THENL
    [ CMADD_CHK "WADD1" (REWRITE_TAC[CMADD_WORD_ADD_WORD] THEN
      USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (BETA_RULE (AP_TERM `\n:num. (word n):int64` e)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> val (word_sub (word (i + 1):int64) (word 1)) = 0` (LABEL_TAC "ZF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word_sub (word (i + 1):int64) (word 1)` (LABEL_TAC "RDI3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R10 s3 = word_add (word (p - (i + 1)):int64) (word 1)` (LABEL_TAC "R10_3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `(word i:int64 = word 0) <=> (i = 0)` (LABEL_TAC "WL0") THENL
    [ USE_THEN "VALI" (fun vi ->
        ACCEPT_TAC (SYM (REWRITE_RULE[vi] (ISPEC `word i:int64` VAL_EQ_0)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word i` (LABEL_TAC "RDI3") THENL
    [ USE_THEN "RDI3RAW" (fun r -> USE_THEN "WSUB1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R10 s3 = word (p - i)` (LABEL_TAC "R10_3") THENL
    [ USE_THEN "R10_3RAW" (fun r -> USE_THEN "WADD1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> read RDI s3 = word 0` (LABEL_TAC "ZFEQ") THENL
    [ USE_THEN "ZF3RAW" (fun zf -> USE_THEN "RDI3RAW" (fun rc -> USE_THEN "WSUB1" (fun ws -> USE_THEN "VALI" (fun vi -> USE_THEN "WL0" (fun wl ->
        let zf' = REWRITE_RULE[ws; vi] zf in
        let rc' = REWRITE_RULE[ws] rc in
        let re = REWRITE_RULE[wl] (BETA_RULE (AP_TERM `\w:int64. w = word 0` rc')) in
        ACCEPT_TAC (TRANS zf' (SYM re))))))) ;
      ALL_TAC ] THEN
   USE_THEN "WSUB1" (fun w1 -> USE_THEN "WADD1" (fun w2 ->
     RULE_ASSUM_TAC(REWRITE_RULE[w1; w2]) THEN
     ASSUME_TAC w1 THEN ASSUME_TAC w2 THEN
     REWRITE_TAC[w1; w2])) THEN
   CMADD_MARK "TAIL_NORM" THEN
   SUBGOAL_THEN `read RIP s3 = word (pc + 117)` (LABEL_TAC "RIP3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RSI s3 = word z` (LABEL_TAC "RSI3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R8 s3 = word x` (LABEL_TAC "R8_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R9 s3 = word c` (LABEL_TAC "R9_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R11 s3 = word 0` (LABEL_TAC "R11_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   CMADD_MARK "TAIL_REGS" THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * (p - (i + 1))) * bitval (read CF s0) = d + c * a` (LABEL_TAC "INV0") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3 =
     word_add (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0)
              (word (bitval (read CF s0)))` (LABEL_TAC "UPD") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + 0 + bitval (read CF s0)` (LABEL_TAC "CF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + bitval (read CF s0)` (LABEL_TAC "CF3") THENL
    [ USE_THEN "CF3RAW" (fun raw -> ACCEPT_TAC (REWRITE_RULE[ARITH_RULE `!a b:num. a + 0 + b = a + b`] raw)) ; ALL_TAC ] THEN
   SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + bitval (read CF s0) =
     2 EXP 64 * bitval (read CF s3) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3)` (LABEL_TAC "ADCREL") THENL
    [ USE_THEN "UPD" (fun upd -> USE_THEN "CF3" (fun cf3 ->
        let th = ISPECL [`read CF s0`; `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0`] ACCUMULATE_ADC_0 in
        let th = REWRITE_RULE[VAL_WORD_BITVAL] th in
        let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf3) in
        let upd' = AP_TERM `val:int64->num` upd in
        ACCEPT_TAC (REWRITE_RULE[SYM cfbit; SYM upd'] th))) ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_ARITH" THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
     2 EXP (64 * (p - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + (bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)` (LABEL_TAC "PREDEC") THENL
    [ USE_THEN "J_LT_P" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word z:int64`; `p:num`; `(p - (i + 1)):num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `!j:num. j < p /\ ~(j = p - (i + 1)) ==>
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s3 =
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
    [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
      SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * (p - (i + 1))))):int64,8)
                                   ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
       [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
         EXISTS_TAC `p:num` THEN
         REPEAT CONJ_TAC THENL
          [ USE_THEN "BND_8P" ACCEPT_TAC ;
            USE_THEN "J_LT_P" ACCEPT_TAC ;
            FIRST_ASSUM ACCEPT_TAC ;
            SIMPLE_ARITH_TAC ] ;
         ALL_TAC ] THEN
      CMADD_FLIP_WRITES_TAC ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_OTHER" THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s3 =
     2 EXP (64 * (p - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3) + (bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)` (LABEL_TAC "FRAME") THENL
    [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `(p - (i + 1)):num`;
         `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3)`;
         `s0:x86state`; `s3:x86state`;
         `(bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
      REPEAT CONJ_TAC THENL
       [ USE_THEN "J_LT_P" ACCEPT_TAC ;
         MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3` VAL_BOUND_64) ;
         MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3` WORD_VAL)) ;
         USE_THEN "OTHER" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_FRAME" THEN
   SUBGOAL_THEN `2 EXP (64 * (p - i)) = 2 EXP (64 * (p - (i + 1))) * 2 EXP 64` (LABEL_TAC "QBP") THENL
    [ USE_THEN "J_SUC" (fun e ->
        REWRITE_TAC[SYM e; ARITH_RULE `!j:num. 64 * (j + 1) = 64 * j + 64`; EXP_ADD] THEN
        REFL_TAC) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s3 + 2 EXP (64 * (p - i)) * bitval (read CF s3) = d + c * a` (LABEL_TAC "POSTINV") THENL
    [ MATCH_MP_TAC (ISPECL [
         `2 EXP 64`; `2 EXP (64 * (p - (i + 1)))`; `2 EXP (64 * (p - i))`;
         `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0)`;
         `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3)`;
         `bitval (read CF s0)`; `bitval (read CF s3)`;
         `(bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)`;
         `read (memory :> bytes (word z,8 * p)) s0`;
         `read (memory :> bytes (word z,8 * p)) s3`;
         `d:num`; `c * a:num`] CMADD_TAIL_ALGEBRA) THEN
      REPEAT CONJ_TAC THENL
       [ REFL_TAC ;
         USE_THEN "QBP" ACCEPT_TAC ;
         USE_THEN "ADCREL" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ;
         USE_THEN "FRAME" ACCEPT_TAC ;
         USE_THEN "INV0" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_POSTINV" THEN
   CMADD_PRINT_GOAL "TAIL_BEFORE_FINAL" THEN
   ENSURES_FINAL_STATE_TAC THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_FINALSTATE" THEN
   ASM_REWRITE_TAC[] THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_ASM" THEN
   CMADD_MARK "TAIL_PRES_FINAL"
  ) g with e -> (print_string ("CMADD_TPRES_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC BIGNUM_CMADD_EXEC (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g with e -> (print_string ("CMADD_TBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (GHOST_INTRO_TAC `carry:bool` `read CF` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN REWRITE_TAC[NOT_CLAUSES] THEN REFL_TAC; ALL_TAC] THEN SUBGOAL_THEN `read R11 s0 = word 0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * p)) = bitval carry /\ (d + c * a) MOD (2 EXP (64 * p)) = bignum_from_memory (word z,p) s0` STRIP_ASSUME_TAC THENL [ MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[SUB_0]) THEN REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_MP_TAC (NUM_RING `bb + nn * cc = dd ==> dd = cc * nn + bb`) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; ALL_TAC ] THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]) THEN X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]) g with e -> (print_string ("CMADD_TERMINAL_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))  ] ] ]
) g with e -> (print_string ("CMADD_MIN1_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)); SUBGOAL_THEN `0 < MIN p n - 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN ENSURES_WHILE_PADOWN_TAC `MIN p n - 1` `0` `pc + 0x2d` `pc + 0x4e` `\i s. (read RCX s = word i /\ read RDI s = word (p - MIN p n) /\ read RSI s = word z /\ read R8 s = word x /\ read R9 s = word c /\ read R10 s = word (MIN p n - i) /\ bignum_from_memory (word z,p) s + 2 EXP (64 * (MIN p n - i)) * (val (read R11 s) + bitval (read CF s)) = d + c * nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j) /\ (!l. (MIN p n - i) <= l /\ l < MIN p n ==> val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s) = bigdigit a l) /\ a < 2 EXP (64 * n) /\ val (read R11 s) + bitval (read CF s) < 2 EXP 64) /\ ((read R10 s = word (MIN p n - i)) /\ (read ZF s <=> read RCX s = word 0))` THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; (fun g -> try
  (ASM_CASES_TAC `p < n` THENL [
     ((SUBGOAL_THEN `MIN p n = p` SUBST_ALL_TAC THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (1--9) THEN
 X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s10"
   (CMADD_REGS @ [`(memory :> bytes64 (word z))`]) THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (11--14) THEN CMADD_MARK "STEPS" THEN
 SUBGOAL_THEN `0 < n` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < p` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word x,8 * n)) s7 = a` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `a < 2 EXP (64 * n)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word x,n) s7 = a` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit a 0 = val (read (memory :> bytes64 (word x)) s7)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word x:int64`; `n:num`; `0:num`; `a:num`; `s7:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 = d`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word z) (word 8), p - 1) s9` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 =
   val (read (memory :> bytes64 (word z)) s9) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `d = val (read (memory :> bytes64 (word z)) s9) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s14 =
   val (word_add (read (memory :> bytes64 (word z)) s9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`;
      `val (word_add (read (memory :> bytes64 (word z)) s9)
           (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64))`;
      `s9:x86state`; `s14:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word z)) s9)
         (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                     ((word_add (word z) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `p:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "s9" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word z)) s9) +
      val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)) =
   bitval (read CF s14)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s14 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word z)) s9) +
         val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word z)) s9) +
   val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64) =
   2 EXP 64 * bitval (read CF s14) +
   val (word_add (read (memory :> bytes64 (word z)) s9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word z)) s9`;
                 `word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64) =
   val (read (memory :> bytes64 (word x)) s7) * c`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word c:int64) = c` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word x)) s7`; `word c:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read R11 s14) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read R11 s14 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `word_sub (word p:int64) (word 1) = word (p - 1)`
   (LABEL_TAC "WSUBM1") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 SUBGOAL_THEN `word_sub (word p:int64) (word p) = word (p - p)`
   (LABEL_TAC "WSUBPM") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 VAL_INT64_TAC `p - 1` THEN
 CMADD_MARK "S_SUBWORDS" THEN
 SUBGOAL_THEN `~(p - 1 = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `p - (p - 1) = 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j) = bigdigit a 0` ASSUME_TAC THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `p - p = 0` (fun th -> REWRITE_TAC[th]) THENL [ARITH_TAC; ALL_TAC] THEN
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word z)) s9)
       (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64) +
               bitval (read CF s14)) =
   d + c * val (read (memory :> bytes64 (word x)) s7)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word z)) s9)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word z)) s9)
              (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64))`;
       `d:num`; `R:num`; `val (read (memory :> bytes64 (word x)) s7)`; `c:num`;
       `bitval (read CF s14)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)`;
       `c:num`; `val (read (memory :> bytes64 (word x)) s7)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word x)) s7` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read R11 s14) + bitval (read CF s14) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s14` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 ENSURES_FINAL_STATE_TAC THEN
 ASM_REWRITE_TAC[] THEN
 CONJ_TAC THENL [
   (USE_THEN "ALGCONCL" (fun alg ->
 USE_THEN "DREL" (fun drel ->
 USE_THEN "CFBITPOS" (fun cfb ->
   REWRITE_TAC[ARITH_RULE `64 * 1 = 64`;
               ARITH_RULE `18446744073709551616 = 2 EXP 64`;
               WORD_ADD_0; cfb; SYM drel] THEN
   (fun g ->
      let (_,w) = g in
      let (l,r) = dest_eq w in
      let (al,ar) = dest_eq (concl alg) in
      Printf.printf "CLOSE_CHK: LHS_EQ=%b RHS_EQ=%b\nL: %s\nA: %s\n%!"
        (aconv l al) (aconv r ar) (string_of_term l) (string_of_term al);
      if aconv l al && aconv r ar then ACCEPT_TAC alg g
      else if aconv r ar then
        (try ACCEPT_TAC (TRANS (ARITH_RULE (mk_eq (l,al))) alg) g
         with e -> Printf.printf "CLOSE_FAIL_ARITH: %s\n%!" (Printexc.to_string e); ALL_TAC g)
      else ALL_TAC g)))));
   (X_GEN_TAC `l:num` THEN STRIP_TAC THEN
CMADD_MARK "P_L" THEN
SUBGOAL_THEN `l < p` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTP" THEN
SUBGOAL_THEN `l < n` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTN" THEN
SUBGOAL_THEN `(word x:int64) = word z \/ nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p)`
  (LABEL_TAC "NOXZ") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
CMADD_MARK "P_NOXZ" THEN
SUBGOAL_THEN `read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s14 =
              read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s7`
  (LABEL_TAC "MEMR") THENL
 [ (ASM_CASES_TAC `(word x:int64) = word z` THENL
     [ SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                  ((word_add (word z) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
          EXISTS_TAC `p:num` THEN
          REPEAT CONJ_TAC THENL [ SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                    ((word_add (word x) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] ;
       SUBGOAL_THEN `nonoverlapping_modulo (2 EXP 64) (z,8 * p) (x,8 * n)`
         (LABEL_TAC "NOMOD") THENL
        [ USE_THEN "NOXZ" DISJ_CASES_TAC THENL
           [ CMADD_CONTR_EQ_TAC `(word x:int64) = word z` ;
             REWRITE_TAC[NONOVERLAPPING_MODULO_SYM] THEN FIRST_ASSUM ACCEPT_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                    ((word_add (word x) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`]
            (ISPECL [`z:num`; `x:num`; `p:num`; `n:num`; `0:num`; `l:num`]
              CMADD_LIMBS_NONOVERLAPPING_CROSS)) THEN
          REPEAT CONJ_TAC THENL
           [ USE_THEN "NOMOD" ACCEPT_TAC ;
             SIMPLE_ARITH_TAC ;
             SIMPLE_ARITH_TAC ] ;
          ALL_TAC ]
     ]) THEN CMADD_FLIP_WRITES_TAC ;
   ALL_TAC ] THEN
CMADD_MARK "P_MEMR" THEN
SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s14) =
              val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s7)`
  (LABEL_TAC "MEMEQ") THENL
 [ USE_THEN "MEMR" (fun me -> ACCEPT_TAC (AP_TERM `val:int64->num` me)) ; ALL_TAC ] THEN
CMADD_MARK "P_MEMEQ" THEN
SUBGOAL_THEN `bigdigit a l =
  val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s7)`
  (LABEL_TAC "SRCL7") THENL
 [ MATCH_MP_TAC (ISPECL [`word x:int64`; `n:num`; `l:num`; `a:num`; `s7:x86state`]
     CMADD_BIGDIGIT_BYTES64) THEN
   CONJ_TAC THENL [ USE_THEN "SRCB" ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
   ALL_TAC ] THEN
CMADD_MARK "P_SRCL7" THEN
USE_THEN "MEMEQ" (fun me -> USE_THEN "SRCL7" (fun sl ->
  ACCEPT_TAC (TRANS me (SYM sl)))))
 ]
)
) ;
     ((SUBGOAL_THEN `MIN p n = n` SUBST_ALL_TAC THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (1--9) THEN
 X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s10"
   (CMADD_REGS @ [`(memory :> bytes64 (word z))`]) THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (11--14) THEN CMADD_MARK "STEPS" THEN
 SUBGOAL_THEN `0 < n` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `0 < p` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_BOUND" THEN
 SUBGOAL_THEN `read (memory :> bytes (word x,8 * n)) s7 = a` (LABEL_TAC "SRCB") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 CMADD_MARK "S_SRC" THEN
 SUBGOAL_THEN `a < 2 EXP (64 * n)` ASSUME_TAC THENL
  [ SUBGOAL_THEN `bignum_from_memory (word x,n) s7 = a` (fun th -> REWRITE_TAC[GSYM th]) THENL
     [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN USE_THEN "SRCB" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `bigdigit a 0 = val (read (memory :> bytes64 (word x)) s7)`
   (LABEL_TAC "SRCDIG") THENL
  [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`; WORD_ADD_0]
      (ISPECL [`word x:int64`; `n:num`; `0:num`; `a:num`; `s7:x86state`] CMADD_BIGDIGIT_BYTES64)) THEN
    ASM_REWRITE_TAC[] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_SRCDIG" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 = d`
   (LABEL_TAC "PRED") THENL
  [ REWRITE_TAC[CMADD_BYTES64_BRIDGE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
 ABBREV_TAC `R = 2 EXP 64 * bignum_from_memory (word_add (word z) (word 8), p - 1) s9` THEN
 CMADD_MARK "S_PRED" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 =
   val (read (memory :> bytes64 (word z)) s9) + R`
   (LABEL_TAC "PREDEC") THENL
  [ EXPAND_TAC "R" THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
    GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [BIGNUM_FROM_MEMORY_EXPAND] THEN
    SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
    POP_ASSUM (fun th -> REWRITE_TAC[th]) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_PREDEC" THEN
 SUBGOAL_THEN `d = val (read (memory :> bytes64 (word z)) s9) + R`
   (LABEL_TAC "DREL") THENL
  [ USE_THEN "PRED" (fun a -> USE_THEN "PREDEC" (fun b -> ACCEPT_TAC (TRANS (SYM a) b))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_DREL" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s14 =
   val (word_add (read (memory :> bytes64 (word z)) s9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)) + R`
   (LABEL_TAC "POSTDEC") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`;
      `val (word_add (read (memory :> bytes64 (word z)) s9)
           (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64))`;
      `s9:x86state`; `s14:x86state`; `R:num`] CMADD_POINTWISE_FRAME_0) THEN
    REPEAT CONJ_TAC THENL
     [ ASM_REWRITE_TAC[] THEN CMADD_MARK "LEFT_H1" ;
       MATCH_ACCEPT_TAC (ISPEC `word_add (read (memory :> bytes64 (word z)) s9)
         (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64):int64` VAL_BOUND_64) THEN CMADD_MARK "LEFT_H2" ;
       REWRITE_TAC[WORD_VAL] THEN CMADD_PRINT_GOAL "H3" THEN CMADD_ASM_EXACT THEN CMADD_MARK "LEFT_H3" ;
       (X_GEN_TAC `j:num` THEN STRIP_TAC THEN
        SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                     ((word_add (word z) (word (8 * j))):int64,8)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
           EXISTS_TAC `p:num` THEN ASM_REWRITE_TAC[] ;
           ALL_TAC ] THEN
        RULE_ASSUM_TAC (fun th -> try
          let l,r = dest_eq(concl th) in
          if is_var r && fst(dest_var r) <> "s9" &&
             is_const(fst(strip_comb l)) &&
             fst(dest_const(fst(strip_comb l))) = "write"
          then SYM th else th with _ -> th) THEN
        ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) THEN CMADD_MARK "LEFT_H4" ;
       USE_THEN "PREDEC" ACCEPT_TAC THEN CMADD_MARK "LEFT_H5" ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_POSTDEC" THEN
 SUBGOAL_THEN `bitval (2 EXP 64 <=
      val (read (memory :> bytes64 (word z)) s9) +
      val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)) =
   bitval (read CF s14)`
   (LABEL_TAC "CFBITPOS") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read CF s14 <=>
         2 EXP 64 <=
         val (read (memory :> bytes64 (word z)) s9) +
         val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)` in
       let cf = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (SYM (BETA_RULE (AP_TERM `\b:bool. bitval b` cf))) g) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word z)) s9) +
   val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64) =
   2 EXP 64 * bitval (read CF s14) +
   val (word_add (read (memory :> bytes64 (word z)) s9)
        (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64))`
   (LABEL_TAC "CARRYADD") THENL
  [ USE_THEN "CFBITPOS" (fun cfb ->
      ACCEPT_TAC (REWRITE_RULE[cfb]
        (ISPECL [`read (memory :> bytes64 (word z)) s9`;
                 `word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64`]
            ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_CARRYADD" THEN
 SUBGOAL_THEN `val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64) +
   2 EXP 64 * val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64) =
   val (read (memory :> bytes64 (word x)) s7) * c`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `val (word c:int64) = c` in
       let vc = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       let th = REWRITE_RULE[vc]
         (ISPECL [`read (memory :> bytes64 (word x)) s7`; `word c:int64`] ACCUMULATE_MUL) in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_MULREL" THEN
 SUBGOAL_THEN `val (read R11 s14) =
   val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64)`
   (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
       let (asl,_) = g in
       let pat = `read R11 s14 =
         word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64` in
       let th = snd (find (fun p -> try concl (snd p) = pat with _ -> false) asl) in
       ACCEPT_TAC (AP_TERM `val:int64->num` th) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "S_R11VAL" THEN
 SUBGOAL_THEN `word_sub (word n:int64) (word 1) = word (n - 1)`
   (LABEL_TAC "WSUBM1") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 SUBGOAL_THEN `word_sub (word p:int64) (word n) = word (p - n)`
   (LABEL_TAC "WSUBPM") THENL
  [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 VAL_INT64_TAC `n - 1` THEN
 CMADD_MARK "S_SUBWORDS" THEN
 SUBGOAL_THEN `~(n - 1 = 0)` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `n - (n - 1) = 1` ASSUME_TAC THENL [SIMPLE_ARITH_TAC; ALL_TAC] THEN
 SUBGOAL_THEN `nsum {j:num | j < 1} (\j. 2 EXP (64 * j) * bigdigit a j) = bigdigit a 0` ASSUME_TAC THENL
  [ SUBGOAL_THEN `{j:num | j < 1} = {0}` SUBST1_TAC THENL
     [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_SING] THEN ARITH_TAC ;
       REWRITE_TAC[NSUM_SING; EXP; MULT_CLAUSES] ] ;
    ALL_TAC ] THEN
 
 CMADD_MARK "S_ARITHREW" THEN
 SUBGOAL_THEN `val (word_add (read (memory :> bytes64 (word z)) s9)
       (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)) + R +
   2 EXP 64 * (val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64) +
               bitval (read CF s14)) =
   d + c * val (read (memory :> bytes64 (word x)) s7)`
   (LABEL_TAC "ALGCONCL") THENL
  [ MATCH_MP_TAC (ISPECL
      [`2 EXP 64`;
       `val (read (memory :> bytes64 (word z)) s9)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64)`;
       `val (word_add (read (memory :> bytes64 (word z)) s9)
              (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64))`;
       `d:num`; `R:num`; `val (read (memory :> bytes64 (word x)) s7)`; `c:num`;
       `bitval (read CF s14)`] CMADD_CARRY_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "CARRYADD" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "DREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "S_ALG" THEN
 SUBGOAL_THEN `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64) + 1 < 2 EXP 64` (LABEL_TAC "HPLUS") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`;
       `val (word_zx (word_ushr ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)) 64):int64)`;
       `val (word_zx ((word (val (read (memory :> bytes64 (word x)) s7) * c):int128)):int64)`;
       `c:num`; `val (read (memory :> bytes64 (word x)) s7)`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word x)) s7` VAL_BOUND_64) ;
       USE_THEN "MULREL" (fun mr -> ACCEPT_TAC (CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) mr)) ] ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read R11 s14) + bitval (read CF s14) < 2 EXP 64` ASSUME_TAC THENL
  [ USE_THEN "R11VAL" (fun rv -> REWRITE_TAC[rv]) THEN
    MATCH_MP_TAC (ARITH_RULE `!h b:num. h + 1 < 2 EXP 64 /\ b <= 1 ==> h + b < 2 EXP 64`) THEN
    CONJ_TAC THENL
     [ USE_THEN "HPLUS" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read CF s14` BITVAL_BOUND) ] ;
    ALL_TAC ] THEN
 ENSURES_FINAL_STATE_TAC THEN
 ASM_REWRITE_TAC[] THEN
 CONJ_TAC THENL [
   (USE_THEN "ALGCONCL" (fun alg ->
 USE_THEN "DREL" (fun drel ->
 USE_THEN "CFBITPOS" (fun cfb ->
   REWRITE_TAC[ARITH_RULE `64 * 1 = 64`;
               ARITH_RULE `18446744073709551616 = 2 EXP 64`;
               WORD_ADD_0; cfb; SYM drel] THEN
   (fun g ->
      let (_,w) = g in
      let (l,r) = dest_eq w in
      let (al,ar) = dest_eq (concl alg) in
      Printf.printf "CLOSE_CHK: LHS_EQ=%b RHS_EQ=%b\nL: %s\nA: %s\n%!"
        (aconv l al) (aconv r ar) (string_of_term l) (string_of_term al);
      if aconv l al && aconv r ar then ACCEPT_TAC alg g
      else if aconv r ar then
        (try ACCEPT_TAC (TRANS (ARITH_RULE (mk_eq (l,al))) alg) g
         with e -> Printf.printf "CLOSE_FAIL_ARITH: %s\n%!" (Printexc.to_string e); ALL_TAC g)
      else ALL_TAC g)))));
   (X_GEN_TAC `l:num` THEN STRIP_TAC THEN
CMADD_MARK "P_L" THEN
SUBGOAL_THEN `l < p` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTP" THEN
SUBGOAL_THEN `l < n` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
CMADD_MARK "P_LTN" THEN
SUBGOAL_THEN `(word x:int64) = word z \/ nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p)`
  (LABEL_TAC "NOXZ") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
CMADD_MARK "P_NOXZ" THEN
SUBGOAL_THEN `read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s14 =
              read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s7`
  (LABEL_TAC "MEMR") THENL
 [ (ASM_CASES_TAC `(word x:int64) = word z` THENL
     [ SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                  ((word_add (word z) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING_0 THEN
          EXISTS_TAC `p:num` THEN
          REPEAT CONJ_TAC THENL [ SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                    ((word_add (word x) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] ;
       SUBGOAL_THEN `nonoverlapping_modulo (2 EXP 64) (z,8 * p) (x,8 * n)`
         (LABEL_TAC "NOMOD") THENL
        [ USE_THEN "NOXZ" DISJ_CASES_TAC THENL
           [ CMADD_CONTR_EQ_TAC `(word x:int64) = word z` ;
             REWRITE_TAC[NONOVERLAPPING_MODULO_SYM] THEN FIRST_ASSUM ACCEPT_TAC ] ;
          ALL_TAC ] THEN
       SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word 0)):int64,8)
                                    ((word_add (word x) (word (8 * l))):int64,8)`
         ASSUME_TAC THENL
        [ MATCH_MP_TAC (REWRITE_RULE[ARITH_RULE `8 * 0 = 0`]
            (ISPECL [`z:num`; `x:num`; `p:num`; `n:num`; `0:num`; `l:num`]
              CMADD_LIMBS_NONOVERLAPPING_CROSS)) THEN
          REPEAT CONJ_TAC THENL
           [ USE_THEN "NOMOD" ACCEPT_TAC ;
             SIMPLE_ARITH_TAC ;
             SIMPLE_ARITH_TAC ] ;
          ALL_TAC ]
     ]) THEN CMADD_FLIP_WRITES_TAC ;
   ALL_TAC ] THEN
CMADD_MARK "P_MEMR" THEN
SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s14) =
              val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s7)`
  (LABEL_TAC "MEMEQ") THENL
 [ USE_THEN "MEMR" (fun me -> ACCEPT_TAC (AP_TERM `val:int64->num` me)) ; ALL_TAC ] THEN
CMADD_MARK "P_MEMEQ" THEN
SUBGOAL_THEN `bigdigit a l =
  val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s7)`
  (LABEL_TAC "SRCL7") THENL
 [ MATCH_MP_TAC (ISPECL [`word x:int64`; `n:num`; `l:num`; `a:num`; `s7:x86state`]
     CMADD_BIGDIGIT_BYTES64) THEN
   CONJ_TAC THENL [ USE_THEN "SRCB" ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
   ALL_TAC ] THEN
CMADD_MARK "P_SRCL7" THEN
USE_THEN "MEMEQ" (fun me -> USE_THEN "SRCL7" (fun sl ->
  ACCEPT_TAC (TRANS me (SYM sl)))))
 ]
)
)
  ]) g
 with e -> (print_string ("CMADD_PINIT_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try
  (X_GEN_TAC `i:num` THEN STRIP_TAC THEN
 CMADD_MARK "SB_1" THEN
 SUBGOAL_THEN `MIN p n <= p` (LABEL_TAC "BND_KP") THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_4" THEN
 SUBGOAL_THEN `MIN p n <= n` (LABEL_TAC "BND_KN") THENL
  [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_7" THEN
 SUBGOAL_THEN `8 * p < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
  [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
    REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_12" THEN
 SUBGOAL_THEN `0 < p` (LABEL_TAC "BND_0P") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_14" THEN
 SUBGOAL_THEN `0 < MIN p n` (LABEL_TAC "BND_0K") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_16" THEN
 SUBGOAL_THEN `MIN p n - (i + 1) < 2 EXP 64` (LABEL_TAC "BND_J64") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_18" THEN
 SUBGOAL_THEN `MIN p n - (i + 1) < MIN p n` (LABEL_TAC "J_LT_K") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_20" THEN
 SUBGOAL_THEN `MIN p n - (i + 1) < p` (LABEL_TAC "J_LT_P") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_22" THEN
 SUBGOAL_THEN `MIN p n - (i + 1) < n` (LABEL_TAC "J_LT_N") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_24" THEN
 SUBGOAL_THEN `MIN p n - (i + 1) + 1 = MIN p n - i` (LABEL_TAC "J_SUC") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
 RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE]) THEN
 X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (1--10) THEN
 CMADD_MARK "STEPS" THEN
 CMADD_MARK "SB_30" THEN
 SUBGOAL_THEN `val (word (MIN p n - (i + 1)):int64) = MIN p n - (i + 1)` (LABEL_TAC "VALJ") THENL
  [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
 USE_THEN "VALJ" (fun vj -> RULE_ASSUM_TAC(REWRITE_RULE[vj]) THEN REWRITE_TAC[vj]) THEN
 CMADD_LABEL_SUFFIX_TAC "SUFF" THEN
 CMADD_MARK "NORMALIZED" THEN
 CMADD_MARK "SB_36" THEN
 SUBGOAL_THEN `read RIP s10 = word (pc + 78)` (LABEL_TAC "RIP10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_38" THEN
 SUBGOAL_THEN `read RCX s10 = word_sub (word (i + 1)) (word 1)` (LABEL_TAC "RCX10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_40" THEN
 SUBGOAL_THEN `read RDI s10 = word (p - MIN p n)` (LABEL_TAC "RDI10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_42" THEN
 SUBGOAL_THEN `read RSI s10 = word z` (LABEL_TAC "RSI10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_44" THEN
 SUBGOAL_THEN `read R8 s10 = word x` (LABEL_TAC "R8_10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_46" THEN
 SUBGOAL_THEN `read R9 s10 = word c` (LABEL_TAC "R9_10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_48" THEN
 SUBGOAL_THEN `read R10 s10 = word_add (word (MIN p n - (i + 1))) (word 1)` (LABEL_TAC "R10W") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_50" THEN
 SUBGOAL_THEN `read ZF s10 <=> val (word_sub (word (i + 1):int64) (word 1)) = 0` (LABEL_TAC "ZF10") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_52" THEN
 SUBGOAL_THEN `i < 2 EXP 64` (LABEL_TAC "BND_I64") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_54" THEN
 SUBGOAL_THEN `val (word i:int64) = i` (LABEL_TAC "VALI") THENL
  [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
 CMADD_MARK "SB_57" THEN
 SUBGOAL_THEN `1 <= i + 1` (LABEL_TAC "ISUB1") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_59" THEN
 SUBGOAL_THEN `(i + 1) - 1 = i` (LABEL_TAC "ISUB2") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_61" THEN
 SUBGOAL_THEN `word_sub (word (i + 1):int64) (word 1) = word i` (LABEL_TAC "WSUB1") THENL
  [ ASM_SIMP_TAC[CMADD_WORD_SUB_WORD] ; ALL_TAC ] THEN
 CMADD_MARK "SB_64" THEN
 SUBGOAL_THEN `word_add (word (MIN p n - (i + 1)):int64) (word 1) = word (MIN p n - i)` (LABEL_TAC "WADD1") THENL
  [ REWRITE_TAC[CMADD_WORD_ADD_WORD] THEN
    USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (BETA_RULE (AP_TERM `\n:num. (word n):int64` e))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_69" THEN
 SUBGOAL_THEN `(word i:int64 = word 0) <=> (i = 0)` (LABEL_TAC "WL0") THENL
  [ USE_THEN "VALI" (fun vi ->
      ACCEPT_TAC (SYM (REWRITE_RULE[vi] (ISPEC `word i:int64` VAL_EQ_0)))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_74" THEN
 SUBGOAL_THEN `read ZF s10 <=> read RCX s10 = word 0` (LABEL_TAC "ZFEQ") THENL
  [ USE_THEN "ZF10" (fun zf ->
    USE_THEN "RCX10" (fun rc ->
    USE_THEN "WSUB1" (fun ws ->
    USE_THEN "VALI" (fun vi ->
    USE_THEN "WL0" (fun wl ->
      let zf' = REWRITE_RULE[ws; vi] zf in
      let rc' = REWRITE_RULE[ws] rc in
      let re = REWRITE_RULE[wl] (BETA_RULE (AP_TERM `\w:int64. w = word 0` rc')) in
      ACCEPT_TAC (TRANS zf' (SYM re))))))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_86" THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s6) = bigdigit a (MIN p n - (i + 1))` (LABEL_TAC "SRC0") THENL
  [ USE_THEN "SUFF" (fun suff ->
      MATCH_MP_TAC (SPEC `(MIN p n - (i + 1)):num` suff) THEN
      CONJ_TAC THENL
       [ MATCH_ACCEPT_TAC (ISPEC `(MIN p n - (i + 1)):num` LE_REFL) ;
         USE_THEN "J_LT_K" ACCEPT_TAC ]) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_94" THEN
 SUBGOAL_THEN `read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s6 = read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2` (LABEL_TAC "AX20") THENL
  [ CMADD_FLIP_WRITES_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_97" THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2) = bigdigit a (MIN p n - (i + 1))` (LABEL_TAC "SRCJ") THENL
  [ USE_THEN "AX20" (fun e -> USE_THEN "SRC0" (fun s0e ->
      ACCEPT_TAC (TRANS (AP_TERM `val:int64->num` (SYM e)) s0e))) ; ALL_TAC ] THEN
 CMADD_MARK "SB_101" THEN
 SUBGOAL_THEN `bignum_from_memory (word z,p) s0 +
   2 EXP (64 * (MIN p n - (i + 1))) * (val (read R11 s0) + bitval (read CF s0)) =
   d + c * nsum {l | l < (MIN p n - (i + 1))} (\l. 2 EXP (64 * l) * bigdigit a l)`
   (LABEL_TAC "INV0") THENL [ REWRITE_TAC[CMADD_BIGNUM_NSUM] THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
 CMADD_MARK "SB_106" THEN
 SUBGOAL_THEN `val (read RAX s5) + 2 EXP 64 * val (read RDX s4) = c * bigdigit a (MIN p n - (i + 1))`
   (LABEL_TAC "MULREL") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let rd = eq `read RDX s4 = word_zx (word_ushr (word (val (read RAX s3) * val (read R9 s3)):int128) 64):int64` in
      let ra = eq `read RAX s5 = word_zx (word (val (read RAX s3) * val (read R9 s3)):int128):int64` in
      let r9 = eq `read R9 s3 = word c` in
      let rax3 = eq `read RAX s3 = read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2` in
      let vc = eq `val (word c:int64) = c` in
      let src = eq `val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2) = bigdigit a (MIN p n - (i + 1))` in
      let th = ISPECL [`read RAX s3`; `read R9 s3`] ACCUMULATE_MUL in
      let th = CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th in
      let th = CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) th in
      let th = REWRITE_RULE[SYM rd; SYM ra; r9; rax3; vc; src] th in
      ACCEPT_TAC th g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_124" THEN
 SUBGOAL_THEN `val (read RDX s4) + 1 < 2 EXP 64` (LABEL_TAC "HBOUND") THENL
  [ MATCH_MP_TAC (ISPECL [`2 EXP 64`; `val (read RDX s4)`; `val (read RAX s5)`;
       `c:num`; `bigdigit a (MIN p n - (i + 1))`] CMADD_HIGH_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       (USE_THEN "SRCJ" (fun src ->
          ACCEPT_TAC (REWRITE_RULE[src] (ISPEC `read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2` VAL_BOUND_64)))) ;
       USE_THEN "MULREL" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_135" THEN
 SUBGOAL_THEN `(bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0))) <= 1` (LABEL_TAC "B1LE1") THENL
  [ REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_138" THEN
 SUBGOAL_THEN `val (read RDX s4) + (bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0))) < 2 EXP 64` (LABEL_TAC "HSUM") THENL
  [ MATCH_MP_TAC (ARITH_RULE `!h b B:num. h + 1 < B /\ b <= 1 ==> h + b < B`) THEN
    CONJ_TAC THENL [ USE_THEN "HBOUND" ACCEPT_TAC ; USE_THEN "B1LE1" ACCEPT_TAC ] ; ALL_TAC ] THEN
 CMADD_MARK "SB_142" THEN
 SUBGOAL_THEN `val (read R11 s10) = val (read RDX s4) + (bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0)))` (LABEL_TAC "R11VAL") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let e1 = eq `read R11 s10 = read RDX s7` in
      let e2 = eq `read RDX s7 = word_sub (read RDX s4) (read RBX s4)` in
      let e3 = eq `read RBX s4 = word_neg ((word (bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0)))):int64)` in
      let ew = TRANS e1 (REWRITE_RULE[e3] e2) in
      let hb = eq `val (read RDX s4) + (bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0))) < 2 EXP 64` in
      let sv = MATCH_MP (ISPECL [`read RDX s4:int64`; `(2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0)):bool`] CMADD_SUB_NEG_BITVAL) hb in
      ACCEPT_TAC (TRANS (AP_TERM `val:int64->num` ew) sv) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_155" THEN
 SUBGOAL_THEN `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s7 = word_add (read RAX s5) (read R11 s5)`
   (LABEL_TAC "STORE7") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let mem7 = eq `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s7 =
        word_add
         (word_zx (word (val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2) * c):int128):int64)
         (word_add (word_add (read R11 s0) (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0))
                   (word (bitval (read CF s0))))` in
      let rax5 = eq `read RAX s5 = word_zx (word (val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2) * c):int128):int64` in
      let r115 = eq `read R11 s5 = word_add (word_add (read R11 s0) (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0)) (word (bitval (read CF s0)))` in
      ACCEPT_TAC (REWRITE_RULE[SYM rax5; SYM r115] mem7) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_170" THEN
 SUBGOAL_THEN `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10 = read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s7` (LABEL_TAC "MEM710") THENL
  [ CMADD_FLIP_WRITES_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_173" THEN
 SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10) = val (word_add (read RAX s5) (read R11 s5))`
   (LABEL_TAC "NDEF") THENL
  [ USE_THEN "MEM710" (fun m -> USE_THEN "STORE7" (fun st ->
      ACCEPT_TAC (AP_TERM `val:int64->num` (TRANS m st)))) ; ALL_TAC ] THEN
 CMADD_MARK "SB_178" THEN
 SUBGOAL_THEN `val (read RAX s5) + val (read R11 s5) =
   2 EXP 64 * (bitval (2 EXP 64 <= val (read RAX s5) + val (read R11 s5))) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10)` (LABEL_TAC "ADDACC") THENL
  [ USE_THEN "NDEF" (fun nd ->
      ACCEPT_TAC (REWRITE_RULE[SYM nd] (ISPECL [`read RAX s5`; `read R11 s5`] ACCUMULATE_ADD))) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_184" THEN
 SUBGOAL_THEN `val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) +
   bitval (read CF s0) = 2 EXP 64 * (bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0))) + val (read R11 s5)` (LABEL_TAC "ADC") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let r115 = eq `read R11 s5 = word_add (word_add (read R11 s0) (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0)) (word (bitval (read CF s0)))` in
      let th = REWRITE_RULE[VAL_WORD_BITVAL; SYM r115]
          (ISPECL [`read CF s0`; `read R11 s0`; `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0`] ACCUMULATE_ADC) in
      ACCEPT_TAC th g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_195" THEN
 SUBGOAL_THEN `bitval (read CF s10) = (bitval (2 EXP 64 <= val (read RAX s5) + val (read R11 s5)))` (LABEL_TAC "CF10BIT") THENL
  [ (fun g ->
      let (asl,_) = g in
      let eq pat = (try snd (find (fun p -> try aconv (concl (snd p)) pat with _ -> false) asl) with Failure _ -> Printf.printf "EQ_MISS: %s\n%!" (string_of_term pat); raise (Failure "EQ_MISS")) in
      let cf = eq `read CF s10 <=> 18446744073709551616 <= val (read RAX s5) + val (read R11 s5)` in
      let cf' = REWRITE_RULE[ARITH_RULE `18446744073709551616 = 2 EXP 64`] cf in
      ACCEPT_TAC (BETA_RULE (AP_TERM `\b:bool. bitval b` cf')) g) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_204" THEN
 SUBGOAL_THEN `bignum_from_memory (word z,p) s0 =
   2 EXP (64 * (MIN p n - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + (bignum_from_memory (word z,(MIN p n - (i + 1))) s0 + 2 EXP (64 * ((MIN p n - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((MIN p n - (i + 1)) + 1))), p - ((MIN p n - (i + 1)) + 1)) s0)`
   (LABEL_TAC "B0SPLIT") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `(MIN p n - (i + 1)):num`; `s0:x86state`]
      CMADD_BIGNUM_SPLIT_LIMB) THEN
    USE_THEN "J_LT_P" ACCEPT_TAC ; ALL_TAC ] THEN
 CMADD_MARK "SB_211" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
   2 EXP (64 * (MIN p n - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + (bignum_from_memory (word z,(MIN p n - (i + 1))) s0 + 2 EXP (64 * ((MIN p n - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((MIN p n - (i + 1)) + 1))), p - ((MIN p n - (i + 1)) + 1)) s0)`
   (LABEL_TAC "PREDEC") THENL
  [ USE_THEN "B0SPLIT" (fun b0 ->
      ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ; ALL_TAC ] THEN
 CMADD_MARK "SB_217" THEN
 SUBGOAL_THEN `!j:num. j < p /\ ~(j = (MIN p n - (i + 1))) ==>
   read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s10 =
   read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0`
   (LABEL_TAC "OTHER") THENL
  [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
    CMADD_MARK "SB_223" THEN
    SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * (MIN p n - (i + 1))))):int64,8)
                                 ((word_add (word z) (word (8 * j))):int64,8)`
      ASSUME_TAC THENL
     [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
       EXISTS_TAC `p:num` THEN
       REPEAT CONJ_TAC THENL
        [ USE_THEN "BND_8P" ACCEPT_TAC ;
          USE_THEN "J_LT_P" ACCEPT_TAC ;
          FIRST_ASSUM ACCEPT_TAC ;
          SIMPLE_ARITH_TAC ] ;
       ALL_TAC ] THEN
    CMADD_FLIP_WRITES_TAC ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_237" THEN
 SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s10 =
   2 EXP (64 * (MIN p n - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10) + (bignum_from_memory (word z,(MIN p n - (i + 1))) s0 + 2 EXP (64 * ((MIN p n - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((MIN p n - (i + 1)) + 1))), p - ((MIN p n - (i + 1)) + 1)) s0)`
   (LABEL_TAC "FRAME") THENL
  [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `(MIN p n - (i + 1)):num`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10)`;
       `s0:x86state`; `s10:x86state`; `(bignum_from_memory (word z,(MIN p n - (i + 1))) s0 + 2 EXP (64 * ((MIN p n - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((MIN p n - (i + 1)) + 1))), p - ((MIN p n - (i + 1)) + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
    REPEAT CONJ_TAC THENL
     [ USE_THEN "J_LT_P" ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10` VAL_BOUND_64) ;
       MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10` WORD_VAL)) ;
       USE_THEN "OTHER" ACCEPT_TAC ;
       USE_THEN "PREDEC" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_251" THEN
 SUBGOAL_THEN `bignum_from_memory (word z,p) s10 =
   2 EXP (64 * (MIN p n - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10) + (bignum_from_memory (word z,(MIN p n - (i + 1))) s0 + 2 EXP (64 * ((MIN p n - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((MIN p n - (i + 1)) + 1))), p - ((MIN p n - (i + 1)) + 1)) s0)`
   (LABEL_TAC "POSTMEM") THENL
  [ USE_THEN "FRAME" (fun fr ->
      ACCEPT_TAC (REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES] fr)) ; ALL_TAC ] THEN
 CMADD_MARK "SB_257" THEN
 SUBGOAL_THEN `MIN p n - i = SUC (MIN p n - (i + 1))` (LABEL_TAC "KI_SUC") THENL
  [ REWRITE_TAC[ADD1] THEN USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (SYM e)) ; ALL_TAC ] THEN
 CMADD_MARK "SB_260" THEN
 SUBGOAL_THEN `nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j) =
   nsum {l | l < (MIN p n - (i + 1))} (\l. 2 EXP (64 * l) * bigdigit a l) +
   2 EXP (64 * (MIN p n - (i + 1))) * bigdigit a (MIN p n - (i + 1))` (LABEL_TAC "PJ1") THENL
  [ USE_THEN "KI_SUC" (fun e ->
      REWRITE_TAC[e; NSUM_CLAUSES_NUMSEG_LT] THEN REFL_TAC) ; ALL_TAC ] THEN
 CMADD_MARK "SB_266" THEN
 SUBGOAL_THEN `2 EXP (64 * (MIN p n - i)) = 2 EXP (64 * (MIN p n - (i + 1))) * 2 EXP 64` (LABEL_TAC "QBP") THENL
  [ USE_THEN "J_SUC" (fun e ->
      REWRITE_TAC[SYM e; ARITH_RULE `!j:num. 64 * (j + 1) = 64 * j + 64`; EXP_ADD] THEN
      REFL_TAC) ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_272" THEN
 SUBGOAL_THEN `bignum_from_memory (word z,p) s10 +
   2 EXP (64 * (MIN p n - i)) * (val (read R11 s10) + (bitval (2 EXP 64 <= val (read RAX s5) + val (read R11 s5)))) =
   d + c * nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j)`
   (LABEL_TAC "ALG") THENL
  [ MATCH_MP_TAC (ISPECL [
       `2 EXP 64`;
       `2 EXP (64 * (MIN p n - (i + 1)))`;
       `2 EXP (64 * (MIN p n - i))`;
       `val (read R11 s0)`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0)`;
       `bitval (read CF s0)`;
       `(bitval (2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0)))`;
       `val (read R11 s5)`;
       `val (read RAX s5)`;
       `val (read RDX s4)`;
       `c:num`;
       `bigdigit a (MIN p n - (i + 1))`;
       `(bitval (2 EXP 64 <= val (read RAX s5) + val (read R11 s5)))`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s10)`;
       `val (read R11 s10)`;
       `d:num`;
       `nsum {l | l < (MIN p n - (i + 1))} (\l. 2 EXP (64 * l) * bigdigit a l)`;
       `nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j)`;
       `bignum_from_memory (word z,p) s0`;
       `(bignum_from_memory (word z,(MIN p n - (i + 1))) s0 + 2 EXP (64 * ((MIN p n - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((MIN p n - (i + 1)) + 1))), p - ((MIN p n - (i + 1)) + 1)) s0)`;
       `bignum_from_memory (word z,p) s10`] CMADD_PRES_ALGEBRA) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       USE_THEN "QBP" ACCEPT_TAC ;
       USE_THEN "ADC" ACCEPT_TAC ;
       USE_THEN "MULREL" ACCEPT_TAC ;
       USE_THEN "ADDACC" ACCEPT_TAC ;
       USE_THEN "R11VAL" ACCEPT_TAC ;
       USE_THEN "PJ1" ACCEPT_TAC ;
       USE_THEN "B0SPLIT" ACCEPT_TAC ;
       USE_THEN "POSTMEM" ACCEPT_TAC ;
       USE_THEN "INV0" ACCEPT_TAC ] ;
    ALL_TAC ] THEN
 CMADD_MARK "SB_311" THEN
 SUBGOAL_THEN `bignum_from_memory (word z,p) s10 +
   2 EXP (64 * (MIN p n - i)) * (val (read R11 s10) + bitval (read CF s10)) =
   d + c * nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j)`
   (LABEL_TAC "POSTINV") THENL
  [ USE_THEN "ALG" (fun alg -> USE_THEN "CF10BIT" (fun cf ->
      ACCEPT_TAC (REWRITE_RULE[SYM cf] alg))) ; ALL_TAC ] THEN
 CMADD_MARK "SB_318" THEN
 SUBGOAL_THEN `!l:num. (MIN p n - i) <= l /\ l < MIN p n ==>
   val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s10) = bigdigit a l`
   (LABEL_TAC "OUTSUFF") THENL
  [ X_GEN_TAC `l:num` THEN STRIP_TAC THEN
    CMADD_MARK "SB_323" THEN
    SUBGOAL_THEN `l < p` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
    CMADD_MARK "SB_325" THEN
    SUBGOAL_THEN `l < n` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
    CMADD_MARK "SB_327" THEN
    SUBGOAL_THEN `(MIN p n - (i + 1)) <= l` (LABEL_TAC "JLEL") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
    CMADD_MARK "SB_329" THEN
    SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s6) = bigdigit a l`
      (LABEL_TAC "SRCL0") THENL
     [ USE_THEN "SUFF" (fun suff ->
         MATCH_MP_TAC (SPEC `l:num` suff) THEN
         CONJ_TAC THENL [ SIMPLE_ARITH_TAC ; SIMPLE_ARITH_TAC ]) ; ALL_TAC ] THEN
    CMADD_MARK "SB_335" THEN
    SUBGOAL_THEN `read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s10 =
                  read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s6`
      (LABEL_TAC "MEML") THENL
     [ SUBGOAL_THEN `(word x:int64) = word z \/ nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p)`
         (LABEL_TAC "NOXZ2") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
       (ASM_CASES_TAC `(word x:int64) = word z` THENL
         [ SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * (MIN p n - (i + 1))))):int64,8)
                                      ((word_add (word z) (word (8 * l))):int64,8)`
             ASSUME_TAC THENL
            [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
              EXISTS_TAC `p:num` THEN
              REPEAT CONJ_TAC THENL
               [ USE_THEN "BND_8P" ACCEPT_TAC ;
                 USE_THEN "J_LT_P" ACCEPT_TAC ;
                 FIRST_ASSUM ACCEPT_TAC ;
                 SIMPLE_ARITH_TAC ] ;
              ALL_TAC ] THEN
            CMADD_MARK "SB_353" THEN
            SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * (MIN p n - (i + 1))))):int64,8)
                                         ((word_add (word x) (word (8 * l))):int64,8)`
              ASSUME_TAC THENL
             [ ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] ;
           CMADD_MARK "SB_358" THEN
           SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * (MIN p n - (i + 1))))):int64,8)
                                        ((word_add (word x) (word (8 * l))):int64,8)`
             ASSUME_TAC THENL
            [ REWRITE_TAC[NONOVERLAPPING_SYM] THEN
              MATCH_MP_TAC (ISPECL [`x:num`; `z:num`; `n:num`; `p:num`; `l:num`; `(MIN p n - (i + 1)):num`]
                CMADD_LIMBS_NONOVERLAPPING_CROSS) THEN
              REPEAT CONJ_TAC THENL
               [ USE_THEN "NOXZ2" DISJ_CASES_TAC THENL
                   [ CMADD_CONTR_EQ_TAC `(word x:int64) = word z` ; FIRST_ASSUM ACCEPT_TAC ] ;
                 SIMPLE_ARITH_TAC ;
                 USE_THEN "J_LT_P" ACCEPT_TAC ] ;
              ALL_TAC ]
         ]) THEN CMADD_FLIP_WRITES_TAC ;
       ALL_TAC ] THEN
    CMADD_MARK "SB_373" THEN
    SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s10) =
                  val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s6)`
      (LABEL_TAC "MEMLV") THENL
     [ USE_THEN "MEML" (fun me -> ACCEPT_TAC (AP_TERM `val:int64->num` me)) ; ALL_TAC ] THEN
    USE_THEN "MEMLV" (fun me -> USE_THEN "SRCL0" (fun sl ->
      ACCEPT_TAC (TRANS me sl))) ;
    ALL_TAC ] THEN
 SUBGOAL_THEN `val (read R11 s10) + bitval (read CF s10) < 2 EXP 64` (LABEL_TAC "RNEWBND") THENL
  [ USE_THEN "R11VAL" (fun rv -> USE_THEN "CF10BIT" (fun cf -> REWRITE_TAC[rv; cf])) THEN
    MATCH_MP_TAC (ISPECL [
      `2 EXP 64`;
      `val (read R11 s0)`;
      `bitval (read CF s0)`;
      `val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0)`;
      `val (read RDX s4)`;
      `val (read RAX s5)`;
      `c:num`;
      `val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2)`;
      `val (read R11 s5)`;
      `(2 EXP 64 <= val (read R11 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0) + bitval (read CF s0))`;
      `(2 EXP 64 <= val (read RAX s5) + val (read R11 s5))`] CMADD_SNEXT_BOUND) THEN
    REPEAT CONJ_TAC THENL
     [ REFL_TAC ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1)))))) s0` VAL_BOUND_64) ;
       FIRST_ASSUM ACCEPT_TAC ;
       MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1)))))) s2` VAL_BOUND_64) ;
       USE_THEN "HBOUND" ACCEPT_TAC ;
       USE_THEN "MULREL" (fun mr -> USE_THEN "SRCJ" (fun src ->
         ACCEPT_TAC (REWRITE_RULE[SYM src] mr))) ;
       REFL_TAC ;
       USE_THEN "ADC" (fun adc -> ACCEPT_TAC (CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) (SYM adc))) ;
       MATCH_ACCEPT_TAC (ISPEC `read R11 s5` VAL_BOUND_64) ;
       REFL_TAC ] ;
    ALL_TAC ] THEN
 ENSURES_FINAL_STATE_TAC THEN
 CMADD_DISCARD_OLD_STATES_TAC THEN
 REMOVE_THEN "QBP" (K ALL_TAC) THEN
 REMOVE_THEN "PJ1" (K ALL_TAC) THEN
 REMOVE_THEN "KI_SUC" (K ALL_TAC) THEN
 REMOVE_THEN "POSTINV" (fun pth ->
   ASSUME_TAC (REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES] pth)) THEN
 ASM_REWRITE_TAC[] THEN
 CMADD_MARK "PRES_FINAL"
)

 g with e -> (print_string ("CMADD_PRES_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC BIGNUM_CMADD_EXEC (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g with e -> (print_string ("CMADD_PBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (
  ASM_CASES_TAC `p - MIN p n = 0` THENL
   [ (fun g -> try (
  SUBGOAL_THEN `MIN p n <= p` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= n` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n = p` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[SUB_0; SUB_REFL] THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  ENSURES_INIT_TAC "s0" THEN
  CMADD_MARK "R0_INIT" THEN
  CMADD_LABEL_FIND_TAC "INV0" (CMADD_HAS_CONST_TAC "nsum") THEN
  SUBGOAL_THEN `a < 2 EXP (64 * n)` (LABEL_TAC "BND_A") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 < 2 EXP (64 * p)` (LABEL_TAC "BND_MEM") THENL
   [ MP_TAC (ISPECL [`p:num`; `word z:int64`; `s0:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < p} (\j. 2 EXP (64 * j) * bigdigit a j) = a MOD (2 EXP (64 * p))` (LABEL_TAC "NSUM") THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`a:num`; `p:num`] BIGDIGITSUM_WORKS_GEN) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * p) * (val (read R11 s0) + bitval (read CF s0)) = d + c * (a MOD 2 EXP (64 * p))` (LABEL_TAC "INV0M") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R0_PRE" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s1" CMADD_R0_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s2" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S2" THEN
  SUBGOAL_THEN `val (read R11 s2) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_0; DIMINDEX_64; WORD_ADD_0; MOD_LT] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read R11 s2 = word (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read R11 s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s3" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S3" THEN
  SUBGOAL_THEN `read ZF s3` ASSUME_TAC THENL
   [ ASM_SIMP_TAC[WORD_AND_REFL; VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s4" CMADD_R0_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s5" CMADD_R0_REGS THEN
  CMADD_MARK "R0_S5" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[] THEN
  CMADD_MARK "R0_FINAL" THEN
  CMADD_PRINT_GOAL "R0_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R0_LOW_START" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`p:num`; `d:num`; `c:num`; `a:num`;
       `read (memory :> bytes (word z,8 * p)) s0`;
       `val (read R11 s0) + bitval (read CF s0)`] CMADD_ROUTE0_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0M" ACCEPT_TAC ] THEN
     CMADD_MARK "R0_LOW_DONE" ;
     DISCH_TAC THEN
     CMADD_MARK "R0_HIGH_START" THEN
     SUBGOAL_THEN `p = n:num` (LABEL_TAC "PEQ") THENL
      [ MATCH_MP_TAC (ARITH_RULE `!m n:num. m <= n /\ n <= m ==> m = n`) THEN
        CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     CMADD_MARK "R0_H2" THEN
     SUBGOAL_THEN `a < 2 EXP (64 * p)` (LABEL_TAC "BND_AP") THENL
      [ USE_THEN "PEQ" (fun peq -> USE_THEN "BND_A" (fun ba ->
          ACCEPT_TAC (REWRITE_RULE[SYM peq] ba))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H3" THEN
     SUBGOAL_THEN `nsum {j:num | j < p} (\j. 2 EXP (64*j) * bigdigit a j) = a` (LABEL_TAC "NSUM_A") THENL
      [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN USE_THEN "BND_AP" ACCEPT_TAC ; ALL_TAC ] THEN
     CMADD_MARK "R0_H4" THEN
     SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * p) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "INV0A") THENL
      [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
     CMADD_MARK "R0_H5" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * p)) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`p:num`; `d:num`; `c:num`; `a:num`;
          `read (memory :> bytes (word z,8 * p)) s0`;
          `val (read R11 s0) + bitval (read CF s0)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM" ACCEPT_TAC ; USE_THEN "INV0A" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     USE_THEN "HIGHDIV" (fun hd -> REWRITE_TAC[hd]) THEN
     CMADD_MARK "R0_H1" THEN
     MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN
     USE_THEN "BND_CARRY" ACCEPT_TAC THEN
     CMADD_MARK "R0_HIGH_DONE" ]
) g with e -> (Printf.printf "CMADD_R0_FAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g)) ;
     ASM_CASES_TAC `p - MIN p n = 1` THENL
      [ (fun g -> try (
  CMADD_MARK "R1_START" THEN
  SUBGOAL_THEN `MIN p n <= p` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= n` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P2" THEN
  SUBGOAL_THEN `MIN p n = n` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN p n = p` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_P3" THEN
  SUBGOAL_THEN `p = n + 1` SUBST_ALL_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R1_P4" THEN
  REWRITE_TAC[SUB_0; SUB_REFL; ARITH_RULE `!n:num. (n + 1) - n = 1`;
              ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_P5" THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  CMADD_MARK "R1_P6" THEN
  ENSURES_INIT_TAC "s0" THEN
  CMADD_MARK "R1_INIT" THEN
  CMADD_LABEL_FIND_TAC "INV0" (CMADD_HAS_CONST_TAC "nsum") THEN
  SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < n} (\j. 2 EXP (64 * j) * bigdigit a j) = a` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 + 2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * (n + 1) < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `(n + 1):num`] CMADD_NO_BOUND) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R1_PRE" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s1" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s2" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S2" THEN
  SUBGOAL_THEN `val (read R11 s2) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_0; DIMINDEX_64; WORD_ADD_0; MOD_LT] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read R11 s2 = word (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read R11 s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s3" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_1; VAL_WORD_0; ARITH_RULE `~(1 = 0)`] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s4" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S4" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s5" CMADD_REGS THEN
  CMADD_MARK "R1_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read R11 s0) (word (bitval (read CF s0)))) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5) = val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0` in
      let y = `(word_add (read R11 s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_ADDREL" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s6" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s7" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s8" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S8" THEN
  SUBGOAL_THEN `word_sub (word 1:int64) (word 1) = word 0` (LABEL_TAC "WSUB_1") THENL
   [ REWRITE_TAC[WORD_SUB_REFL] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s9" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S9" THEN
  SUBGOAL_THEN `read R11 s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s10" CMADD_R1_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s11" CMADD_R1_REGS THEN
  CMADD_MARK "R1_S11" THEN
  SUBGOAL_THEN `n < n + 1` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s0 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word z:int64`; `(n + 1):num`; `n:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < n + 1 /\ ~(j = n) ==>
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * n))):int64,8)
                                  ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `(n + 1):num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word z:int64`; `(n + 1):num`; `n:num`;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word z,n) s0 + 2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R1_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (n + 1)) = 2 EXP (64 * n) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (n + 1) = 64 * n + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R1_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) =
    val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R1_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0)) +
    2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 + 2 EXP (64 * (n + 1)) * bitval (read CF s9) = d + c * a` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R1_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * n)`; `2 EXP (64 * (n + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0)`; `val (read R11 s0) + bitval (read CF s0)`;
       `bignum_from_memory (word z,n) s0`;
       `bignum_from_memory (word_add (word z) (word (8 * (n + 1))), (n + 1) - (n + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `bitval (read CF s9)`; `d:num`; `c * a:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 < 2 EXP (64 * (n + 1))` (LABEL_TAC "BND_MEM9") THENL
   [ MP_TAC (ISPECL [`(n + 1):num`; `word z:int64`; `s9:x86state`] BIGNUM_FROM_MEMORY_BOUND) THEN
     REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s9 = read (memory :> bytes (word z,8 * (n + 1))) s5` (LABEL_TAC "MEM95") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s5 < 2 EXP (64 * (n + 1))` (LABEL_TAC "BND_MEM5") THENL
   [ USE_THEN "BND_MEM9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * (n + 1))) s5 + 2 EXP (64 * (n + 1)) * bitval (read CF s9) = d + c * a` (LABEL_TAC "INV5") THENL
   [ USE_THEN "INV9" (fun th -> USE_THEN "MEM95" (fun m -> ACCEPT_TAC (REWRITE_RULE[m] th))) ; ALL_TAC ] THEN
  CMADD_MARK "R1_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[ARITH_RULE `!n:num. n <= n + 1`] THEN
  CMADD_MARK "R1_FINAL" THEN
  CMADD_PRINT_GOAL "R1_GOAL" THEN
  CONJ_TAC THENL
   [ CMADD_MARK "R1_LOW" THEN
     REWRITE_TAC[lowdigits] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC (ISPECL [`(n + 1):num`; `d:num`; `c:num`; `a:num`;
       `read (memory :> bytes (word z,8 * (n + 1))) s5`;
       `bitval (read CF s9)`] CMADD_FINAL_LOW) THEN
     CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
     CMADD_MARK "R1_HIGH" THEN
     REWRITE_TAC[highdigits] THEN
     SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * (n + 1))) = bitval (read CF s9)` (LABEL_TAC "HIGHDIV") THENL
      [ MATCH_MP_TAC (ISPECL [`(n + 1):num`; `d:num`; `c:num`; `a:num`;
          `read (memory :> bytes (word z,8 * (n + 1))) s5`;
          `bitval (read CF s9)`] CMADD_FINAL_HIGH) THEN
        CONJ_TAC THENL [ USE_THEN "BND_MEM5" ACCEPT_TAC ; USE_THEN "INV5" ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     CMADD_MARK "R1_HIGHDIV" THEN
     ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0; ARITH_RULE `2 EXP 64 = 18446744073709551616`] ]
) g with e -> (Printf.printf "CMADD_R1_FAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g)) ;
        SUBGOAL_THEN `2 <= p - MIN p n` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
 ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75` `\i s. (read RDI s = word i /\ read R10 s = word (p - i) /\ read RSI s = word z /\ read R8 s = word x /\ read R9 s = word c /\ bignum_from_memory (word z,p) s + 2 EXP (64 * (p - i)) * bitval (read CF s) = d + c * a /\ read R11 s = word 0) /\ (read ZF s <=> (read RDI s = word 0))` THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; (fun g -> try (
  CMADD_MARK "R2_START" THEN
  SUBGOAL_THEN `2 <= p - MIN p n` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= p` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `MIN p n <= n` ASSUME_TAC THENL
   [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P1" THEN
  SUBGOAL_THEN `MIN p n = n` SUBST_ALL_TAC THENL
   [ REWRITE_TAC[MIN] THEN
     COND_CASES_TAC THENL
      [ SUBGOAL_THEN `MIN p n = p` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
         [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        RULE_ASSUM_TAC(REWRITE_RULE[SUB_REFL]) THEN ASM_ARITH_TAC ;
        REFL_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_P2" THEN
  SUBGOAL_THEN `p - (p - n - 1) = n + 1` (LABEL_TAC "ARITH_P") THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 <= p - n` (LABEL_TAC "LE2") THENL [ FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= p - n` (LABEL_TAC "LE1") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 <= p - n - 1` (LABEL_TAC "LE1_SUB") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_P3" THEN
  REWRITE_TAC[SUB_0] THEN
  CMADD_MARK "R2_P4" THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  CMADD_MARK "R2_P5" THEN
  ENSURES_INIT_TAC "s0" THEN
  CMADD_MARK "R2_INIT" THEN
  CMADD_LABEL_FIND_TAC "INV0" (CMADD_HAS_CONST_TAC "nsum") THEN
  SUBGOAL_THEN `val (read R11 s0) + bitval (read CF s0) < 2 EXP 64` (LABEL_TAC "BND_CARRY") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {j:num | j < n} (\j. 2 EXP (64 * j) * bigdigit a j) = a` (LABEL_TAC "NSUM_A") THENL
   [ MATCH_MP_TAC BIGDIGITSUM_WORKS THEN CMADD_ASM_EXACT ; ALL_TAC ] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "INV0A") THENL
   [ USE_THEN "INV0" (fun inv -> USE_THEN "NSUM_A" (fun ns -> ACCEPT_TAC (REWRITE_RULE[ns] inv))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `p - n < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (word (p - n):int64) = p - n` (LABEL_TAC "VAL_PN") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `8 * p < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
   [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
     REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ; ALL_TAC ] THEN
  CMADD_MARK "R2_PRE" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s1" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s2" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S2" THEN
  SUBGOAL_THEN `val (read R11 s2) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "R11V") THENL
   [ ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_0; DIMINDEX_64; WORD_ADD_0; MOD_LT] ; ALL_TAC ] THEN
  SUBGOAL_THEN `read R11 s2 = word (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "R11W") THENL
   [ USE_THEN "R11V" (fun v -> ACCEPT_TAC (SYM (REWRITE_RULE[v] (ISPEC `read R11 s2:int64` WORD_VAL)))) ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s3" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S3" THEN
  SUBGOAL_THEN `~read ZF s3` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[WORD_AND_REFL; VAL_WORD_0] THEN
     MATCH_MP_TAC CMADD_NE0_OF_GE2 THEN USE_THEN "LE2" ACCEPT_TAC ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s4" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S4" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s5" CMADD_REGS THEN
  CMADD_MARK "R2_S5" THEN
  CMADD_LABEL_EQ_LHS_TAC "UPD5" `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5` THEN
  CMADD_LABEL_EQ_LHS_TAC "CF5" `read CF s5` THEN
  SUBGOAL_THEN `val (word_add (read R11 s0) (word (bitval (read CF s0)))) = val (read R11 s0) + bitval (read CF s0)` (LABEL_TAC "VALY") THENL
   [ MATCH_MP_TAC CMADD_VAL_WORD_ADD_BITVAL THEN USE_THEN "BND_CARRY" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s5) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s5) = val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "ADDREL") THENL
   [ (fun g ->
      let (asl,_) = g in
      let get lbl = snd (find (fun p -> fst p = lbl) asl) in
      let upd = get "UPD5" and cf5 = get "CF5" and vy = get "VALY" in
      let x = `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0` in
      let y = `(word_add (read R11 s0) (word (bitval (read CF s0))):int64)` in
      let th = ISPECL [x; y] ACCUMULATE_ADD in
      let th = REWRITE_RULE[vy] th in
      let assoc = ARITH_RULE `!a b c:num. a + b + c = a + (b + c)` in
      let cf5n = REWRITE_RULE[assoc] cf5 in
      let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf5n) in
      let upd' = AP_TERM `val:int64->num` upd in
      ACCEPT_TAC (SYM (REWRITE_RULE[SYM cfbit; SYM upd'] th)) g) ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_ADDREL" THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s6" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s7" CMADD_R2_REGS THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s8" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S8" THEN
  SUBGOAL_THEN `word_sub (word (p - n):int64) (word 1) = word (p - n - 1)` (LABEL_TAC "WSUB_R") THENL
   [ MATCH_MP_TAC CMADD_WORD_SUB_WORD THEN USE_THEN "LE1" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `p - n - 1 < 2 EXP 64` ASSUME_TAC THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `val (word (p - n - 1):int64) = p - n - 1` (LABEL_TAC "VAL_SUB_R") THENL
   [ ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ; ALL_TAC ] THEN
  SUBGOAL_THEN `~read ZF s8` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN
     MATCH_MP_TAC CMADD_NE0_OF_GE1 THEN USE_THEN "LE1_SUB" ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(p - n <= 1)` (fun th -> ASSUME_TAC (EQF_INTRO th)) THENL
   [ MATCH_MP_TAC (ARITH_RULE `!x:num. 2 <= x ==> ~(x <= 1)`) THEN
     USE_THEN "LE2" ACCEPT_TAC ; ALL_TAC ] THEN
  X86_STEP_KEEP_TAC BIGNUM_CMADD_EXEC "s9" CMADD_R2_REGS THEN
  CMADD_MARK "R2_S9" THEN
  SUBGOAL_THEN `read R11 s9 = word 0` (LABEL_TAC "R11_9") THENL
   [ ASM_REWRITE_TAC[WORD_ZX_0] ; ALL_TAC ] THEN
  CMADD_MARK "R2_R11" THEN
  SUBGOAL_THEN `word_add (word n:int64) (word 1) = word (n + 1)` (LABEL_TAC "WADD_R") THENL
   [ REWRITE_TAC[CMADD_WORD_ADD_WORD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_WADD" THEN
  SUBGOAL_THEN `n < p` (LABEL_TAC "JLT") THENL [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
  CMADD_MARK "R2_JLT" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)` (LABEL_TAC "PREDEC") THENL
   [ USE_THEN "JLT" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word z:int64`; `p:num`; `n:num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `!j:num. j < p /\ ~(j = n) ==>
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s9 =
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
   [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
     SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * n))):int64,8)
                                  ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
      [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
        EXISTS_TAC `p:num` THEN
        REPEAT CONJ_TAC THENL
         [ USE_THEN "BND_8P" ACCEPT_TAC ;
           USE_THEN "JLT" ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           SIMPLE_ARITH_TAC ] ;
        ALL_TAC ] THEN
     CMADD_FLIP_WRITES_TAC ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_OTHER" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 =
    2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)` (LABEL_TAC "FRAME") THENL
   [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `n:num`;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `s0:x86state`; `s9:x86state`;
        `(bignum_from_memory (word z,n) s0 + 2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
     REPEAT CONJ_TAC THENL
      [ USE_THEN "JLT" ACCEPT_TAC ;
        MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` VAL_BOUND_64) ;
        MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9` WORD_VAL)) ;
        USE_THEN "OTHER" ACCEPT_TAC ;
        USE_THEN "PREDEC" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  CMADD_MARK "R2_FRAME" THEN
  SUBGOAL_THEN `2 EXP (64 * (n + 1)) = 2 EXP (64 * n) * 2 EXP 64` (LABEL_TAC "Q1REL") THENL
   [ REWRITE_TAC[ARITH_RULE `64 * (n + 1) = 64 * n + 64`; EXP_ADD] ; ALL_TAC ] THEN
  CMADD_MARK "R2_Q1REL" THEN
  SUBGOAL_THEN `2 EXP 64 * bitval (read CF s9) + val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9) =
    val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) + (val (read R11 s0) + bitval (read CF s0))` (LABEL_TAC "HSTEP2") THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  CMADD_MARK "R2_HSTEP2" THEN
  SUBGOAL_THEN `(2 EXP (64 * n) * val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0) +
    (bignum_from_memory (word z,n) s0 +
     2 EXP (64 * (n + 1)) * bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0)) +
    2 EXP (64 * n) * (val (read R11 s0) + bitval (read CF s0)) = d + c * a` (LABEL_TAC "HINV3") THENL
   [ USE_THEN "INV0A" (fun inv -> USE_THEN "PREDEC" (fun pd -> ACCEPT_TAC (REWRITE_RULE[pd] inv))) ; ALL_TAC ] THEN
  CMADD_MARK "R2_HINV3" THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s9 + 2 EXP (64 * (n + 1)) * bitval (read CF s9) = d + c * a` (LABEL_TAC "INV9") THENL
   [ USE_THEN "FRAME" (fun fr -> REWRITE_TAC[fr]) THEN
     CMADD_PRINT_GOAL "R2_INV9_PRE" THEN
     MATCH_MP_TAC (ISPECL [
       `2 EXP (64 * n)`; `2 EXP (64 * (n + 1))`; `2 EXP 64`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s0)`; `val (read R11 s0) + bitval (read CF s0)`;
       `bignum_from_memory (word z,n) s0`;
       `bignum_from_memory (word_add (word z) (word (8 * (n + 1))), p - (n + 1)) s0`;
       `val (read (memory :> bytes64 (word_add (word z) (word (8 * n)))) s9)`; `bitval (read CF s9)`; `d:num`; `c * a:num`] CMADD_TAIL_INIT_ALGEBRA) THEN
     REPEAT CONJ_TAC THENL
      [ REFL_TAC ;
        USE_THEN "Q1REL" ACCEPT_TAC ;
        USE_THEN "HSTEP2" ACCEPT_TAC ;
        USE_THEN "HINV3" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  REMOVE_THEN "FRAME" (K ALL_TAC) THEN
  CMADD_MARK "R2_INV9" THEN
  ENSURES_FINAL_STATE_TAC THEN
  ASM_REWRITE_TAC[WORD_ADD_0; WORD_ZX_0] THEN
  CMADD_MARK "R2_FINAL" THEN
  CMADD_PRINT_GOAL "R2_GOAL" THEN
  ASM_REWRITE_TAC[CMADD_WORD_ADD_WORD]
) g with e -> (Printf.printf "CMADD_R2_FAIL: %s\n%!" (Printexc.to_string e); ALL_TAC g)) ; (fun g -> try
  (X_GEN_TAC `i:num` THEN STRIP_TAC THEN
   SUBGOAL_THEN `MIN p n <= p` (LABEL_TAC "K_LE_P") THENL
    [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `8 * p < 2 EXP 64` (LABEL_TAC "BND_8P") THENL
    [ MATCH_MP_TAC (ISPECL [`pc:num`; `z:num`; `p:num`] CMADD_NO_BOUND) THEN
      REPEAT CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; SIMPLE_ARITH_TAC ] ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `p - (i + 1) < p` (LABEL_TAC "J_LT_P") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `p - (i + 1) < 2 EXP 64` (LABEL_TAC "J_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `i < 2 EXP 64` (LABEL_TAC "I_LT_64") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `1 <= i + 1` (LABEL_TAC "ISUB1") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(i + 1) - 1 = i` (LABEL_TAC "ISUB2") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `(p - (i + 1)) + 1 = p - i` (LABEL_TAC "J_SUC") THENL
    [ SIMPLE_ARITH_TAC ; ALL_TAC ] THEN
   REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (1--3) THEN
   CMADD_MARK "TAIL_STEPS" THEN
   SUBGOAL_THEN `val (word (p - (i + 1)):int64) = p - (i + 1)` (LABEL_TAC "VALJ") THENL
    [ CMADD_CHK "VALJ" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   USE_THEN "VALJ" (fun vj -> RULE_ASSUM_TAC(REWRITE_RULE[vj]) THEN REWRITE_TAC[vj]) THEN
   SUBGOAL_THEN `val (word i:int64) = i` (LABEL_TAC "VALI") THENL
    [ CMADD_CHK "VALI" (ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_sub (word (i + 1):int64) (word 1) = word i` (LABEL_TAC "WSUB1") THENL
    [ CMADD_CHK "WSUB1" (ASM_SIMP_TAC[CMADD_WORD_SUB_WORD]) ; ALL_TAC ] THEN
   SUBGOAL_THEN `word_add (word (p - (i + 1)):int64) (word 1) = word (p - i)` (LABEL_TAC "WADD1") THENL
    [ CMADD_CHK "WADD1" (REWRITE_TAC[CMADD_WORD_ADD_WORD] THEN
      USE_THEN "J_SUC" (fun e -> ACCEPT_TAC (BETA_RULE (AP_TERM `\n:num. (word n):int64` e)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> val (word_sub (word (i + 1):int64) (word 1)) = 0` (LABEL_TAC "ZF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word_sub (word (i + 1):int64) (word 1)` (LABEL_TAC "RDI3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R10 s3 = word_add (word (p - (i + 1)):int64) (word 1)` (LABEL_TAC "R10_3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `(word i:int64 = word 0) <=> (i = 0)` (LABEL_TAC "WL0") THENL
    [ USE_THEN "VALI" (fun vi ->
        ACCEPT_TAC (SYM (REWRITE_RULE[vi] (ISPEC `word i:int64` VAL_EQ_0)))) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read RDI s3 = word i` (LABEL_TAC "RDI3") THENL
    [ USE_THEN "RDI3RAW" (fun r -> USE_THEN "WSUB1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R10 s3 = word (p - i)` (LABEL_TAC "R10_3") THENL
    [ USE_THEN "R10_3RAW" (fun r -> USE_THEN "WADD1" (fun ws -> ACCEPT_TAC (REWRITE_RULE[ws] r))) ; ALL_TAC ] THEN
   SUBGOAL_THEN `read ZF s3 <=> read RDI s3 = word 0` (LABEL_TAC "ZFEQ") THENL
    [ USE_THEN "ZF3RAW" (fun zf -> USE_THEN "RDI3RAW" (fun rc -> USE_THEN "WSUB1" (fun ws -> USE_THEN "VALI" (fun vi -> USE_THEN "WL0" (fun wl ->
        let zf' = REWRITE_RULE[ws; vi] zf in
        let rc' = REWRITE_RULE[ws] rc in
        let re = REWRITE_RULE[wl] (BETA_RULE (AP_TERM `\w:int64. w = word 0` rc')) in
        ACCEPT_TAC (TRANS zf' (SYM re))))))) ;
      ALL_TAC ] THEN
   USE_THEN "WSUB1" (fun w1 -> USE_THEN "WADD1" (fun w2 ->
     RULE_ASSUM_TAC(REWRITE_RULE[w1; w2]) THEN
     ASSUME_TAC w1 THEN ASSUME_TAC w2 THEN
     REWRITE_TAC[w1; w2])) THEN
   CMADD_MARK "TAIL_NORM" THEN
   SUBGOAL_THEN `read RIP s3 = word (pc + 117)` (LABEL_TAC "RIP3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read RSI s3 = word z` (LABEL_TAC "RSI3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R8 s3 = word x` (LABEL_TAC "R8_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R9 s3 = word c` (LABEL_TAC "R9_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read R11 s3 = word 0` (LABEL_TAC "R11_3") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   CMADD_MARK "TAIL_REGS" THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 + 2 EXP (64 * (p - (i + 1))) * bitval (read CF s0) = d + c * a` (LABEL_TAC "INV0") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3 =
     word_add (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0)
              (word (bitval (read CF s0)))` (LABEL_TAC "UPD") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + 0 + bitval (read CF s0)` (LABEL_TAC "CF3RAW") THENL [ CMADD_ASM_EXACT ; ALL_TAC ] THEN
   SUBGOAL_THEN `read CF s3 <=> 2 EXP 64 <= val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + bitval (read CF s0)` (LABEL_TAC "CF3") THENL
    [ USE_THEN "CF3RAW" (fun raw -> ACCEPT_TAC (REWRITE_RULE[ARITH_RULE `!a b:num. a + 0 + b = a + b`] raw)) ; ALL_TAC ] THEN
   SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + bitval (read CF s0) =
     2 EXP 64 * bitval (read CF s3) + val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3)` (LABEL_TAC "ADCREL") THENL
    [ USE_THEN "UPD" (fun upd -> USE_THEN "CF3" (fun cf3 ->
        let th = ISPECL [`read CF s0`; `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0`] ACCUMULATE_ADC_0 in
        let th = REWRITE_RULE[VAL_WORD_BITVAL] th in
        let cfbit = BETA_RULE (AP_TERM `\b:bool. bitval b` cf3) in
        let upd' = AP_TERM `val:int64->num` upd in
        ACCEPT_TAC (REWRITE_RULE[SYM cfbit; SYM upd'] th))) ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_ARITH" THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s0 =
     2 EXP (64 * (p - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0) + (bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)` (LABEL_TAC "PREDEC") THENL
    [ USE_THEN "J_LT_P" (fun jlt ->
       let b0 = MATCH_MP (ISPECL [`word z:int64`; `p:num`; `(p - (i + 1)):num`; `s0:x86state`] CMADD_BIGNUM_SPLIT_LIMB) jlt in
       ACCEPT_TAC (CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES])) b0)) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `!j:num. j < p /\ ~(j = p - (i + 1)) ==>
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s3 =
     read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s0` (LABEL_TAC "OTHER") THENL
    [ X_GEN_TAC `j:num` THEN STRIP_TAC THEN
      SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * (p - (i + 1))))):int64,8)
                                   ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL
       [ MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
         EXISTS_TAC `p:num` THEN
         REPEAT CONJ_TAC THENL
          [ USE_THEN "BND_8P" ACCEPT_TAC ;
            USE_THEN "J_LT_P" ACCEPT_TAC ;
            FIRST_ASSUM ACCEPT_TAC ;
            SIMPLE_ARITH_TAC ] ;
         ALL_TAC ] THEN
      CMADD_FLIP_WRITES_TAC ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_OTHER" THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s3 =
     2 EXP (64 * (p - (i + 1))) * val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3) + (bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)` (LABEL_TAC "FRAME") THENL
    [ MATCH_MP_TAC (ISPECL [`word z:int64`; `p:num`; `(p - (i + 1)):num`;
         `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3)`;
         `s0:x86state`; `s3:x86state`;
         `(bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)`] CMADD_POINTWISE_FRAME) THEN
      REPEAT CONJ_TAC THENL
       [ USE_THEN "J_LT_P" ACCEPT_TAC ;
         MATCH_ACCEPT_TAC (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3` VAL_BOUND_64) ;
         MATCH_ACCEPT_TAC (SYM (ISPEC `read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3` WORD_VAL)) ;
         USE_THEN "OTHER" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_FRAME" THEN
   SUBGOAL_THEN `2 EXP (64 * (p - i)) = 2 EXP (64 * (p - (i + 1))) * 2 EXP 64` (LABEL_TAC "QBP") THENL
    [ USE_THEN "J_SUC" (fun e ->
        REWRITE_TAC[SYM e; ARITH_RULE `!j:num. 64 * (j + 1) = 64 * j + 64`; EXP_ADD] THEN
        REFL_TAC) ;
      ALL_TAC ] THEN
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s3 + 2 EXP (64 * (p - i)) * bitval (read CF s3) = d + c * a` (LABEL_TAC "POSTINV") THENL
    [ MATCH_MP_TAC (ISPECL [
         `2 EXP 64`; `2 EXP (64 * (p - (i + 1)))`; `2 EXP (64 * (p - i))`;
         `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s0)`;
         `val (read (memory :> bytes64 (word_add (word z) (word (8 * (p - (i + 1)))))) s3)`;
         `bitval (read CF s0)`; `bitval (read CF s3)`;
         `(bignum_from_memory (word z,(p - (i + 1))) s0 + 2 EXP (64 * ((p - (i + 1)) + 1)) * bignum_from_memory (word_add (word z) (word (8 * ((p - (i + 1)) + 1))), p - ((p - (i + 1)) + 1)) s0)`;
         `read (memory :> bytes (word z,8 * p)) s0`;
         `read (memory :> bytes (word z,8 * p)) s3`;
         `d:num`; `c * a:num`] CMADD_TAIL_ALGEBRA) THEN
      REPEAT CONJ_TAC THENL
       [ REFL_TAC ;
         USE_THEN "QBP" ACCEPT_TAC ;
         USE_THEN "ADCREL" ACCEPT_TAC ;
         USE_THEN "PREDEC" ACCEPT_TAC ;
         USE_THEN "FRAME" ACCEPT_TAC ;
         USE_THEN "INV0" ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   CMADD_MARK "TAIL_POSTINV" THEN
   CMADD_PRINT_GOAL "TAIL_BEFORE_FINAL" THEN
   ENSURES_FINAL_STATE_TAC THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_FINALSTATE" THEN
   ASM_REWRITE_TAC[] THEN
   CMADD_PRINT_GOAL "TAIL_AFTER_ASM" THEN
   CMADD_MARK "TAIL_PRES_FINAL"
  ) g with e -> (print_string ("CMADD_TPRES_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN X86_SIM_TAC BIGNUM_CMADD_EXEC (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g with e -> (print_string ("CMADD_TBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ; (fun g -> try (GHOST_INTRO_TAC `carry:bool` `read CF` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN REWRITE_TAC[NOT_CLAUSES] THEN REFL_TAC; ALL_TAC] THEN SUBGOAL_THEN `read R11 s0 = word 0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * p)) = bitval carry /\ (d + c * a) MOD (2 EXP (64 * p)) = bignum_from_memory (word z,p) s0` STRIP_ASSUME_TAC THENL [ MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[SUB_0]) THEN REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_MP_TAC (NUM_RING `bb + nn * cc = dd ==> dd = cc * nn + bb`) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; ALL_TAC ] THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]) THEN X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]) g with e -> (print_string ("CMADD_TERMINAL_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))  ] ] ]
) g with e -> (print_string ("CMADD_EXIT_ROUTE_REFUSED: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g)) ] ] ]) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)

)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_CMADD_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
