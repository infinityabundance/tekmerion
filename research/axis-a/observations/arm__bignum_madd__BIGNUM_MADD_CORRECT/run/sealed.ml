open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_madd_mc = define_from_elf "bignum_madd_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/generic/bignum_madd.o";;
let BIGNUM_MADD_EXEC = ARM_MK_EXEC_RULE bignum_madd_mc;;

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
`!p m n z x y a b c pc.
     ALL (nonoverlapping (z,8 * val p))
         [(word pc,0x94); (x,8 * val m); (y,8 * val n)]
     ==> ensures arm
          (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
               read PC s = word pc /\
               C_ARGUMENTS [p; z; m; x; n; y] s /\
               bignum_from_memory(x,val m) s = a /\
               bignum_from_memory(y,val n) s = b /\
               bignum_from_memory(z,val p) s = c)
          (\s. read PC s = word (pc + 0x90) /\
               bignum_from_memory(z,val p) s = lowdigits (a * b + c) (val p) /\
               (val m + val n <= val p
                ==> 2 EXP (64 * val p) * val(C_RETURN s) +
                    bignum_from_memory(z,val p) s = a * b + c))
          (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,,
           MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum(z,val p)])`;;
g capture_goal;;
(try e (
(
let bridge_notes_enabled = ref false
in
let LEVELF = prove
 (`!m n s (X:num->num) (Y:num->num).
     nsum {k1 | k1 < (MIN (s + 1) m) - ((s + 1) - n)}
          (\k1. 2 EXP (64 * s) * (X ((s + 1) - n + k1) *
                                  Y (s - ((s + 1) - n + k1))))
     = nsum {i,j | i < m /\ j < n /\ i + j = s}
            (\(i,j). 2 EXP (64 * (i + j)) * (X i * Y j))`,
  REPEAT GEN_TAC THEN
  MATCH_MP_TAC NSUM_EQ_GENERAL_INVERSES THEN
  MAP_EVERY EXISTS_TAC
   [`\k1:num. ((s + 1) - n + k1, s - ((s + 1) - n + k1)):num#num`;
    `\(i:num,j:num). i - ((s + 1) - n)`] THEN
  REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM; PAIR_EQ] THEN
  CONJ_TAC THENL
   [REPEAT STRIP_TAC THEN ASM_ARITH_TAC;
    X_GEN_TAC `x:num` THEN STRIP_TAC THEN
    REPEAT CONJ_TAC THENL
     [MAP_EVERY EXISTS_TAC [`(s + 1) - n + x`; `s - ((s + 1) - n + x)`] THEN
      ASM_ARITH_TAC;
      ASM_ARITH_TAC;
      SUBGOAL_THEN `((s + 1) - n + x) + s - ((s + 1) - n + x) = s`
       (fun th -> REWRITE_TAC[th]) THEN ASM_ARITH_TAC]])
in
let LEVEL2G = prove
 (`!m n p g.
     nsum {s | s < p}
       (\s. nsum {i,j | i < m /\ j < n /\ i + j = s} (g:num#num->num))
     = nsum {i,j | i < m /\ j < n /\ i + j < p} g`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {s | s < p}
      (\s. nsum {x | x IN {i,j | i < m /\ j < n /\ i + j < p} /\
                      FST x + SND x = s} g)
    = nsum {i,j | i < m /\ j < n /\ i + j < p} g`
   (fun th -> REWRITE_TAC[GSYM th]) THENL
   [MATCH_MP_TAC NSUM_GROUP THEN CONJ_TAC THENL
     [MATCH_MP_TAC FINITE_SUBSET THEN
      EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
      REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
      REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                  IN_CROSS] THEN
      ARITH_TAC;
      REWRITE_TAC[SUBSET; FORALL_IN_IMAGE; FORALL_PAIR_THM;
                  IN_ELIM_PAIR_THM; IN_ELIM_THM] THEN
      REPEAT STRIP_TAC THEN EXISTS_TAC `i + j:num` THEN ASM_ARITH_TAC];
    MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `s:num` THEN
    REWRITE_TAC[IN_ELIM_THM] THEN STRIP_TAC THEN
    SUBGOAL_THEN
     `{i,j | i < m /\ j < n /\ i + j = s} =
      {x | x IN {i,j | i < m /\ j < n /\ i + j < p} /\ FST x + SND x = s}`
     (fun th -> REWRITE_TAC[th]) THENL
     [REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM]
      THEN ASM_ARITH_TAC;
      REWRITE_TAC[IN_ELIM_THM]]])
in
let REINDEX = prove
 (`!m n p (X:num->num) (Y:num->num).
     nsum {x9 | x9 < p}
       (\x9. 2 EXP (64 * x9) *
             nsum {k1 | k1 < (MIN (x9 + 1) m) - ((x9 + 1) - n)}
                  (\k1. X ((x9 + 1) - n + k1) * Y (x9 - ((x9 + 1) - n + k1))))
     = nsum {i,j | i < m /\ j < n /\ i + j < p}
            (\(i,j). 2 EXP (64 * (i + j)) * (X i * Y j))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM NSUM_LMUL] THEN
  REWRITE_TAC[LEVELF] THEN
  REWRITE_TAC[LEVEL2G])
in
let PROD2 = prove
 (`!m n (g:num->num->num).
     nsum {i | i < m} (\i. nsum {j | j < n} (\j. g i j)) =
     nsum {i,j | i < m /\ j < n} (\p. g (FST p) (SND p))`,
  REPEAT GEN_TAC THEN
  MP_TAC (ISPECL [`{i:num | i < m}`; `\i:num. {j:num | j < n}`;
                  `g:num->num->num`] NSUM_NSUM_PRODUCT) THEN
  REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN DISCH_TAC THEN
  ASM_SIMP_TAC[ETA_AX] THEN
  MATCH_MP_TAC NSUM_EQ THEN SIMP_TAC[FORALL_PAIR_THM; FST; SND])
in
let BIGPROD = prove
 (`!m n a b (dA:num->num) (dB:num->num).
     a = nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) /\
     b = nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)
     ==> a * b =
         nsum {i,j | i < m /\ j < n}
              (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[GSYM NSUM_RMUL] THEN REWRITE_TAC[GSYM NSUM_LMUL] THEN
  ABBREV_TAC `g = \i:num j:num.
     (2 EXP (64 * i) * dA i) * (2 EXP (64 * j) * dB j)` THEN
  REWRITE_TAC[PROD2] THEN EXPAND_TAC "g" THEN
  MATCH_MP_TAC NSUM_EQ THEN
  REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; FST; SND] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN REPEAT STRIP_TAC THEN
  REWRITE_TAC[ARITH_RULE `64 * (i + j) = 64 * i + 64 * j`; EXP_ADD] THEN
  ARITH_TAC)
in
let TRUNCEQ = prove
 (`!m n p (dA:num->num) (dB:num->num). m + n <= p ==>
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j)) =
    nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `{i,j | i < m /\ j < n /\ i + j < p} = {i,j | i < m /\ j < n}`
   (fun th -> REWRITE_TAC[th]) THEN
  REWRITE_TAC[EXTENSION; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ASM_ARITH_TAC)
in
let MOD_NSUM_MOD_PAIR = prove
 (`!s (ff:num#num->num) n.
     FINITE s ==>
     (nsum s ff) MOD n = nsum s (\x. ff x MOD n) MOD n`,
  REPEAT GEN_TAC THEN MATCH_ACCEPT_TAC (SPEC_ALL MOD_NSUM_MOD))
in
let TRUNC_TERM_ZERO = prove
 (`!i j p v. p <= i + j ==>
    (2 EXP (64 * (i + j)) * v) MOD (2 EXP (64 * p)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  FIRST_X_ASSUM (MP_TAC o REWRITE_RULE[LE_EXISTS]) THEN
  DISCH_THEN (X_CHOOSE_TAC `q:num`) THEN
  POP_ASSUM SUBST1_TAC THEN
  SUBGOAL_THEN `64 * (p + q) = 64 * p + 64 * q`
   (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[LEFT_ADD_DISTRIB];
    REWRITE_TAC[EXP_ADD; GSYM MULT_ASSOC; MOD_MULT]])
in
let TRUNC_SPLIT = prove
 (`!m n p (ff:num#num->num).
     (!i j. i < m /\ j < n /\ ~(i + j < p) ==>
            ff (i,j) MOD (2 EXP (64 * p)) = 0)
     ==> (nsum {i,j | i < m /\ j < n} ff) MOD (2 EXP (64 * p)) =
         (nsum {i,j | i < m /\ j < n /\ i + j < p} ff) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `(nsum {i,j | i < m /\ j < n} ff) MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p)))
    MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD_PAIR THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `(nsum {i,j | i < m /\ j < n /\ i + j < p} ff) MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p))) MOD (2 EXP (64 * p))`
   (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_NSUM_MOD_PAIR THEN
    MATCH_MP_TAC FINITE_SUBSET THEN
    EXISTS_TAC `{i:num | i < m} CROSS {j:num | j < n}` THEN
    REWRITE_TAC[FINITE_CROSS_EQ; FINITE_NUMSEG_LT] THEN
    REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM; IN_ELIM_THM;
                IN_CROSS] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n} (\x. ff x MOD (2 EXP (64 * p))) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\x. ff x MOD (2 EXP (64 * p)))`
   (fun th -> REWRITE_TAC[th]) THEN
  MATCH_MP_TAC NSUM_SUPERSET THEN
  REWRITE_TAC[SUBSET; FORALL_PAIR_THM; IN_ELIM_PAIR_THM] THEN
  ONCE_REWRITE_TAC[IMP_CONJ] THEN SIMP_TAC[] THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  FIRST_X_ASSUM (fun th -> MATCH_MP_TAC (SPECL [`i:num`; `j:num`] th)) THEN
  ASM_REWRITE_TAC[NOT_LT])
in
let TRUNCCONG = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {i,j | i < m /\ j < n}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
     MOD (2 EXP (64 * p)) =
     nsum {i,j | i < m /\ j < n /\ i + j < p}
          (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  MATCH_MP_TAC (SPEC_ALL TRUNC_SPLIT) THEN
  MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
  REWRITE_TAC[NOT_LT] THEN REPEAT STRIP_TAC THEN
  MATCH_MP_TAC (SPECL [`i:num`; `j:num`; `p:num`; `(dA i) * (dB j)`]
                 TRUNC_TERM_ZERO) THEN
  ASM_REWRITE_TAC[])
in
let CARRY = prove
 (`!N a b c mem H.
     0 < N /\ a * b < N /\ c < N /\
     N * H + mem = c + a * b /\ mem = (a * b + c) MOD N
     ==> H = (a * b + c) DIV N /\ H < 2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `mem < N` ASSUME_TAC THENL
   [UNDISCH_TAC `mem = (a * b + c) MOD N` THEN DISCH_THEN SUBST1_TAC THEN
    REWRITE_TAC[MOD_LT_EQ_LT] THEN ASM_ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `a * b + c = H * N + mem` ASSUME_TAC THENL
   [UNDISCH_TAC `N * H + mem = c + a * b` THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(a * b + c) DIV N = H` ASSUME_TAC THENL
   [MP_TAC (ISPECL [`a * b + c`; `N:num`; `H:num`; `mem:num`] DIV_UNIQ) THEN
    ANTS_TAC THENL
     [CONJ_TAC THENL [ASM_METIS_TAC[]; ASM_METIS_TAC[]];
      DISCH_THEN ACCEPT_TAC];
    ALL_TAC] THEN
  CONJ_TAC THENL
   [ASM_METIS_TAC[];
    SUBGOAL_THEN `H * N < 2 * N` ASSUME_TAC THENL
     [UNDISCH_TAC `a * b + c = H * N + mem` THEN
      UNDISCH_TAC `a * b < N` THEN UNDISCH_TAC `c < N` THEN
      UNDISCH_TAC `mem < N` THEN ARITH_TAC;
      ASM_METIS_TAC[LT_MULT_RCANCEL]]])
in
let CARRY_LAST = prove
 (`!N a b c mem h l:num.
     h = 0 /\ N * (2 EXP 64 * h + l) + mem = c + a * b
     ==> N * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `N * (2 EXP 64 * h + l) + mem = c + a * b` THEN
  UNDISCH_TAC `h = 0` THEN DISCH_THEN SUBST1_TAC THEN
  SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; ARITH_RULE `c + a * b:num = a * b + c`])
in
let EXIT_CARRY = prove
 (`!p a b c mem h l:num.
     0 < p /\ a * b < 2 EXP (64 * p) /\ c < 2 EXP (64 * p) /\
     mem = (a * b + c) MOD (2 EXP (64 * p)) /\
     2 EXP (64 * p) * (2 EXP 64 * h + l) + mem = c + a * b
     ==> h = 0 /\
         l = (a * b + c) DIV (2 EXP (64 * p)) /\
         2 EXP (64 * p) * l + mem = a * b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < 2 EXP (64 * p)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_LT_0] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p)) /\
                2 EXP 64 * h + l < 2` ASSUME_TAC THENL
   [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `a:num`; `b:num`; `c:num`;
                          `mem:num`; `2 EXP 64 * h + l:num`] CARRY) THEN
    ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l < 2` ASSUME_TAC THENL
   [FIRST_ASSUM (ACCEPT_TAC o CONJUNCT2); ALL_TAC] THEN
  SUBGOAL_THEN `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p))`
    ASSUME_TAC THENL
   [FIRST_ASSUM (ACCEPT_TAC o CONJUNCT1); ALL_TAC] THEN
  SUBGOAL_THEN `h = 0` ASSUME_TAC THENL
   [MP_TAC (ARITH_RULE `2 EXP 64 * h + l < 2 ==> h = 0`) THEN
    DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `l = (a * b + c) DIV (2 EXP (64 * p))` ASSUME_TAC THENL
   [UNDISCH_TAC `2 EXP 64 * h + l = (a * b + c) DIV (2 EXP (64 * p))` THEN
    UNDISCH_TAC `h = 0` THEN ARITH_TAC;
    ALL_TAC] THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
  MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `a:num`; `b:num`; `c:num`;
                        `mem:num`; `h:num`; `l:num`] CARRY_LAST) THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]])
in
let ACC_BOUND_3WORD = prove
 (`!C z N.
     C <= 2 EXP 128 - 1 /\
     z <= 2 EXP 64 - 1 /\
     N <= 2 EXP 64 - 1
     ==> C + z + N * (2 EXP 64 - 1) EXP 2
           <= 2 EXP 192 - 2 * 2 EXP 128 + 4 * 2 EXP 64 - 3 /\
         C + z + N * (2 EXP 64 - 1) EXP 2 < 2 EXP 192`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `N * (2 EXP 64 - 1) EXP 2 <= (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2`
   ASSUME_TAC THENL
   [REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `C + z + N * (2 EXP 64 - 1) EXP 2
    <= (2 EXP 128 - 1) + (2 EXP 64 - 1) +
       (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2`
   ASSUME_TAC THENL
   [MATCH_MP_TAC LE_ADD2 THEN CONJ_TAC THENL
     [ASM_REWRITE_TAC[];
      MATCH_MP_TAC LE_ADD2 THEN CONJ_TAC THENL
       [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]];
    ALL_TAC] THEN
  CONJ_TAC THENL
   [MATCH_MP_TAC LE_TRANS THEN
    EXISTS_TAC `(2 EXP 128 - 1) + (2 EXP 64 - 1) +
                (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV];
    MATCH_MP_TAC LET_TRANS THEN
    EXISTS_TAC `(2 EXP 128 - 1) + (2 EXP 64 - 1) +
                (2 EXP 64 - 1) * (2 EXP 64 - 1) EXP 2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV]])
in
let DIAG_TRUNC = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
     = nsum {i,j | i < m /\ j < n /\ i + j < p}
            (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `!k. 2 EXP (64 * k) *
        nsum {i,j | i < m /\ j < n /\ i + j = k}
             (\(i,j). dA i * dB j)
        = nsum {i,j | i < m /\ j < n /\ i + j = k}
               (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   (fun th -> REWRITE_TAC[th]) THENL
   [GEN_TAC THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM NSUM_LMUL] THEN
    MATCH_MP_TAC NSUM_EQ THEN
    REWRITE_TAC[FORALL_PAIR_THM; IN_ELIM_PAIR_THM; BETA_THM] THEN
    MAP_EVERY X_GEN_TAC [`i:num`; `j:num`] THEN
    REWRITE_TAC[IN_ELIM_THM] THEN STRIP_TAC THEN
    SUBGOAL_THEN `64 * k = 64 * (i + j)` (fun th -> REWRITE_TAC[th]) THEN
    ASM_ARITH_TAC;
    MATCH_ACCEPT_TAC (SPEC_ALL LEVEL2G)])
in
let CONV_TRUNC = prove
 (`!m n p (dA:num->num) (dB:num->num).
     nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
     MOD (2 EXP (64 * p)) =
     (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
      nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < p}
          (\k. 2 EXP (64 * k) *
               nsum {i,j | i < m /\ j < n /\ i + j = k}
                    (\(i,j). dA i * dB j))
    = nsum {i,j | i < m /\ j < n /\ i + j < p}
           (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   SUBST1_TAC THENL
   [MATCH_ACCEPT_TAC (SPEC_ALL DIAG_TRUNC); ALL_TAC] THEN
  SUBGOAL_THEN
   `(nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i)) *
    (nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
    = nsum {i,j | i < m /\ j < n}
           (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))`
   ASSUME_TAC THENL
   [MATCH_MP_TAC (SPEC_ALL BIGPROD) THEN REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p)) =
    nsum {i,j | i < m /\ j < n /\ i + j < p}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p))`
   ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (SPEC_ALL TRUNCCONG); ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC
   `nsum {i,j | i < m /\ j < n}
         (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))
    MOD (2 EXP (64 * p))` THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]])
in
let CONV_TRUNC_ADD = prove
 (`!m n p Z (dA:num->num) (dB:num->num).
     (nsum {k | k < p}
           (\k. 2 EXP (64 * k) *
                nsum {i,j | i < m /\ j < n /\ i + j = k}
                     (\(i,j). dA i * dB j)) + Z)
     MOD (2 EXP (64 * p)) =
     ((nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
       nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)) + Z)
     MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN
  ONCE_REWRITE_TAC[GSYM MOD_ADD_MOD] THEN
  REWRITE_TAC[CONV_TRUNC])
in
let CARRY_TERM = prove
 (`!S a b Z p.
     S = a * b /\
     Z + S < 2 * 2 EXP (64 * p)
     ==>
     (Z + S) DIV (2 EXP (64 * p)) < 2 /\
     ((Z + S) DIV (2 EXP (64 * p))) DIV (2 EXP 64) = 0 /\
     ((Z + S) DIV (2 EXP (64 * p))) MOD (2 EXP 64) =
       (Z + S) DIV (2 EXP (64 * p)) /\
     Z + S =
       ((Z + S) DIV (2 EXP (64 * p))) * (2 EXP (64 * p)) +
       ((Z + S) MOD (2 EXP (64 * p))) /\
     lowdigits (Z + S) p = (Z + S) MOD (2 EXP (64 * p))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(2 EXP (64 * p) = 0)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_EQ_0] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(Z + S) DIV (2 EXP (64 * p)) < 2` ASSUME_TAC THENL
   [MP_TAC (ISPECL [`2 EXP (64 * p)`; `Z + S`; `2`] RDIV_LT_EQ) THEN
    ANTS_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
    DISCH_THEN (fun th -> REWRITE_TAC[th]) THEN
    ONCE_REWRITE_TAC[MULT_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `(Z + S) DIV (2 EXP (64 * p)) < 2 EXP 64` ASSUME_TAC THENL
   [MATCH_MP_TAC LTE_TRANS THEN EXISTS_TAC `2` THEN
    CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV];
    ALL_TAC] THEN
  REPEAT CONJ_TAC THENL
   [ASM_REWRITE_TAC[];
    MATCH_MP_TAC DIV_LT THEN ASM_REWRITE_TAC[];
    MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    MP_TAC (ISPECL [`Z + S`; `2 EXP (64 * p)`] DIVISION) THEN
    ASM_REWRITE_TAC[] THEN DISCH_THEN (ACCEPT_TAC o CONJUNCT1);
    REWRITE_TAC[lowdigits] THEN REFL_TAC])
in
let BRIDGE_POS = prove
 (`!m n p c (dA:num->num) (dB:num->num).
     (nsum {k | k < p}
           (\k. 2 EXP (64 * k) *
                nsum {i,j | i < m /\ j < n /\ i + j = k}
                     (\(i,j). dA i * dB j)) + c)
     MOD (2 EXP (64 * p)) =
     lowdigits
       ((nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
         nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)) + c) p`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[lowdigits] THEN
  MATCH_ACCEPT_TAC (SPEC_ALL CONV_TRUNC_ADD))
in
let EXP2_LE = prove
 (`!A B:num. A <= B ==> 2 EXP A <= 2 EXP B`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[LE_EXP] THEN
  COND_CASES_TAC THENL
   [POP_ASSUM MP_TAC THEN ARITH_TAC;
    DISJ2_TAC THEN ASM_REWRITE_TAC[]])
in
let PROD_BOUND = prove
 (`!a b m n p:num.
     a < 2 EXP (64*m) /\ b < 2 EXP (64*n) /\ m + n <= p
     ==> a * b < 2 EXP (64*p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC LTE_TRANS THEN
  EXISTS_TAC `2 EXP (64*m) * 2 EXP (64*n)` THEN CONJ_TAC THENL
   [MATCH_MP_TAC LT_MULT2 THEN ASM_REWRITE_TAC[];
    REWRITE_TAC[GSYM EXP_ADD] THEN
    MATCH_MP_TAC EXP2_LE THEN
    UNDISCH_TAC `m + n <= p` THEN ARITH_TAC])
in
let EXIT_CARRY_S = prove
 (`!p a b c S mem h l:num.
     0 < p /\ a*b < 2 EXP(64*p) /\ c < 2 EXP(64*p) /\ S = a*b /\
     mem = (a*b+c) MOD 2 EXP(64*p) /\
     2 EXP(64*p)*(2 EXP 64*h + l) + mem = c + S
     ==> 2 EXP(64*p) * l + mem = a*b + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (ASSUME `S = a*b:num`) THEN
  MP_TAC (ISPECL [`p:num`;`a:num`;`b:num`;`c:num`;`mem:num`;`h:num`;`l:num`] EXIT_CARRY) THEN
  ASM_REWRITE_TAC[] THEN
  DISCH_THEN (REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_REWRITE_TAC[])
in
let CONJ1 = prove
 (`!N c S V mem:num.
     mem < N /\ N * V + mem = c + S
     ==> mem = (S + c) MOD N`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(S + c) MOD N = (N * V + mem) MOD N` SUBST1_TAC THENL
   [ASM_REWRITE_TAC[ADD_SYM]; ALL_TAC] THEN
  ONCE_REWRITE_TAC[MULT_SYM] THEN
  REWRITE_TAC[MOD_MULT_ADD] THEN
  CONV_TAC SYM_CONV THEN
  MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[])
in
let COND_SUB_BRANCH = prove
 (`!U L:num.
     ((U - L = 0) <=> U <= L) /\
     (U <= L ==> U - L = 0) /\
     (L < U ==> 0 < U - L)`,
  REPEAT GEN_TAC THEN ARITH_TAC)
in
let COND_SUB_MINMAX = prove
 (`!k m n:num.
     (((MIN (k + 1) m) - ((k + 1) - n) = 0) <=>
      (MIN (k + 1) m) <= ((k + 1) - n)) /\
     ((MIN (k + 1) m) <= ((k + 1) - n) ==>
      (MIN (k + 1) m) - ((k + 1) - n) = 0) /\
     (((k + 1) - n) < (MIN (k + 1) m) ==>
      0 < (MIN (k + 1) m) - ((k + 1) - n))`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (ISPECL [`MIN (k + 1) m:num`; `(k + 1) - n:num`] COND_SUB_BRANCH))
in
let NSUM_APPEND_ONE = prove
 (`!f:num->num n. nsum {k | k < SUC n} f = nsum {k | k < n} f + f n`,
  REPEAT GEN_TAC THEN REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT])
in
let CONSERV_STORE_FACTOR = prove
 (`!B C C' Zi znew rest D i:num.
     B*C' + znew = C + Zi + D
     ==> B EXP i * (B*C') + (B EXP i*znew + rest) = B EXP i*(C+Zi+D)+rest`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    REWRITE_TAC[ADD_ASSOC] THEN REWRITE_TAC[GSYM LEFT_ADD_DISTRIB] THEN
    REWRITE_TAC[h] THEN REWRITE_TAC[ADD_ASSOC]))
in
let CONSERV_CARRY_EXPAND = prove
 (`!B C Zi rest D c S i:num.
     B EXP i*C + (B EXP i*Zi + rest) = c + S
     ==> B EXP i*(C+Zi+D)+rest = c+(S+B EXP i*D)`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    REWRITE_TAC[ADD_ASSOC] THEN SUBST1_TAC (GSYM h) THEN
    REWRITE_TAC[LEFT_ADD_DISTRIB; ADD_ASSOC] THEN
    ABBREV_TAC `x = B EXP i * C` THEN ABBREV_TAC `y = B EXP i * Zi` THEN
    ABBREV_TAC `z = B EXP i * D` THEN ARITH_TAC))
in
let NESTED_CONSERVATION = prove
 (`!A B C C' c S D Zi znew rest i:num.
     A = C + Zi + D /\ A = B * C' + znew /\
     B EXP i * C + (B EXP i * Zi + rest) = c + S
     ==> B EXP (i + 1) * C' + (B EXP i * znew + rest) =
         c + (S + B EXP i * D)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `B * C' + znew = C + Zi + D` ASSUME_TAC THENL
   [ASM_MESON_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `B EXP (i + 1) = B EXP i * B` SUBST1_TAC THENL
   [REWRITE_TAC[EXP_ADD; EXP_1]; ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `B EXP i * (C + Zi + D) + rest` THEN CONJ_TAC THENL
   [REWRITE_TAC[GSYM MULT_ASSOC] THEN
    MATCH_MP_TAC CONSERV_STORE_FACTOR THEN ASM_MESON_TAC[];
    MATCH_MP_TAC CONSERV_CARRY_EXPAND THEN ASM_MESON_TAC[]])
in
let CONSERV_ZERO = prove
 (`!A B C C' c S Zi znew rest i:num.
     A = C + Zi /\ A = B * C' + znew /\
     B EXP i * C + (B EXP i * Zi + rest) = c + S
     ==> B EXP (i + 1) * C' + (B EXP i * znew + rest) = c + S`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `c + (S + B EXP i * (0:num))` THEN CONJ_TAC THENL
   [MATCH_MP_TAC (ISPECL
      [`A:num`; `B:num`; `C:num`; `C':num`; `c:num`; `S:num`; `0:num`;
       `Zi:num`; `znew:num`; `rest:num`; `i:num`] NESTED_CONSERVATION) THEN
    ASM_MESON_TAC[ADD_CLAUSES; MULT_CLAUSES];
    REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]])
in
let SUM_RECOVER = prove
 (`!ptr (d:num->num) k v (s:armstate).
     (\u:num. val (read (memory :> bytes64 (word_add ptr (word (8 * u)))) s)) = d /\
     read (memory :> bytes (ptr,8 * k)) s = v
     ==> nsum {i | i < k} (\i. 2 EXP (64 * i) * d i) = v`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (SUBST1_TAC o SYM) (SUBST1_TAC o SYM)) THEN
  REWRITE_TAC[BETA_THM] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY; BETA_THM])
in
let SUBBLOCK_CONTAINED = prove
 (`!z:num p i:num.
     i < p
     ==> contained (word_add (word z) (word (8 * i)),8) (word z,8 * p)`,
  REWRITE_TAC[CONTAINED] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
  X_GEN_TAC `q:num` THEN DISCH_TAC THEN
  EXISTS_TAC `8 * i + q` THEN CONJ_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC] THEN AP_TERM_TAC THEN ARITH_TAC)
in
let REGION_SUBBLOCK_CONTAINED = prove
 (`!base:num p k:num.
     k < p
     ==> contained (word_add (word base) (word (8 * k)),8) (word base,8 * p)`,
  REWRITE_TAC[CONTAINED] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
  X_GEN_TAC `q:num` THEN DISCH_TAC THEN
  EXISTS_TAC `8 * k + q` THEN CONJ_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC] THEN AP_TERM_TAC THEN ARITH_TAC)
in
let CONTAINED_SELF = prove
 (`!r:int64#num. contained r r`,
  REWRITE_TAC[CONTAINED; FORALL_PAIR_THM] THEN MESON_TAC[])
in
let SUBBLOCK_NONOVERLAPPING = prove
 (`!regions (a:int64) l (a':int64) l'.
     contained (a',l') (a,l) /\ ALL (nonoverlapping (a,l)) regions
     ==> ALL (nonoverlapping (a',l')) regions`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC ALL_IMP THEN
  EXISTS_TAC `nonoverlapping (a:int64,l)` THEN ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[FORALL_PAIR_THM] THEN
  MAP_EVERY X_GEN_TAC [`b1:int64`; `b2:num`] THEN STRIP_TAC THEN
  MATCH_MP_TAC NONOVERLAPPING_SUBREGIONS THEN
  MAP_EVERY EXISTS_TAC [`a:int64`; `l:num`; `b1:int64`; `b2:num`] THEN
  ASM_REWRITE_TAC[CONTAINED_SELF])
in
let WORD_SUB_WORD = prove
 (`!a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word (a - b):int64 = word_sub (word a) (word b)` ASSUME_TAC THENL
   [ASM_SIMP_TAC[WORD_SUB]; ASM_REWRITE_TAC[]])
in
let SUBS_LS_BRIDGE = prove
 (`!u l:int64.
     val u <= val l <=> (~(val l <= val u) \/ word_sub u l = word 0)`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `((word_sub (u:int64) l = word 0) <=> (val u = val l))`
    (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[WORD_SUB_EQ_0] THEN MESON_TAC[VAL_EQ]; ALL_TAC] THEN
  ARITH_TAC)
in
let SUBS_LS_STATE = prove
 (`!u l:int64 (s:armstate).
     (read CF s <=> val l <= val u) /\
     (read ZF s <=> word_sub u l = word 0)
     ==> ((~read CF s \/ read ZF s) <=> val u <= val l)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  MATCH_ACCEPT_TAC (GSYM SUBS_LS_BRIDGE))
in
let SUBS_WRAP_NOT_NATURAL = prove
 (`~(word_sub (word 3:int64) (word 5) = word 0)`,
  REWRITE_TAC[WORD_SUB_EQ_0; GSYM VAL_EQ; VAL_WORD; DIMINDEX_64] THEN
  SUBGOAL_THEN `3 MOD 2 EXP 64 = 3` SUBST1_TAC THENL
   [MATCH_MP_TAC MOD_LT THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `5 MOD 2 EXP 64 = 5` SUBST1_TAC THENL
   [MATCH_MP_TAC MOD_LT THEN ARITH_TAC; ALL_TAC] THEN
  ARITH_TAC)
in
let BIGNUM_FROM_MEMORY_UPDATE_64 = prove
 (`!base:int64 p i znew:num (s:armstate) R.
      i < p /\
      znew < 2 EXP 64 /\
      (!j:num. j < p /\ ~(j = i)
               ==> nonoverlapping (word_add base (word (8 * i)),8)
                                  (word_add base (word (8 * j)),8)) /\
      bignum_from_memory(base,p) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> bignum_from_memory(base,p)
            (write (memory :> bytes64 (word_add base (word (8 * i))))
                   (word znew) s) =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM MP_TAC THEN
  ABBREV_TAC `st = write (memory :> bytes64 (word_add base (word (8 * i))))
                         (word znew) s` THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN DISCH_TAC THEN
  ABBREV_TAC `f = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s)` THEN
  ABBREV_TAC `f' = \i:num. 2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) st)` THEN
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
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum {j:num | j < p} f' = f' i + nsum ({j:num | j < p} DELETE i) f'`
    ASSUME_TAC THENL
   [CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE THEN
    REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  SUBGOAL_THEN `f' i = 2 EXP (64 * i) * znew` ASSUME_TAC THENL
   [EXPAND_TAC "f'" THEN EXPAND_TAC "st" THEN REWRITE_TAC[] THEN
    SUBGOAL_THEN `read (memory :> bytes64 (word_add base (word (8 * i))))
        (write (memory :> bytes64 (word_add base (word (8 * i))))
               (word znew) s) = word znew` SUBST1_TAC THENL
     [MATCH_MP_TAC READ_WRITE_VALID_COMPONENT THEN
      CONV_TAC VALID_COMPONENT_CONV;
      ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]];
    ALL_TAC] THEN
  SUBGOAL_THEN
   `nsum ({j:num | j < p} DELETE i) f' = nsum ({j:num | j < p} DELETE i) f`
    ASSUME_TAC THENL
   [MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN
    REWRITE_TAC[IN_DELETE; IN_ELIM_THM] THEN STRIP_TAC THEN
    EXPAND_TAC "f'" THEN EXPAND_TAC "f" THEN EXPAND_TAC "st" THEN
    REWRITE_TAC[] THEN
    AP_TERM_TAC THEN AP_TERM_TAC THEN
    SUBGOAL_THEN `orthogonal_components
        (memory :> bytes64 (word_add base (word (8 * i))))
        (memory :> bytes64 (word_add base (word (8 * j))))`
      ASSUME_TAC THENL
     [MATCH_MP_TAC ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT THEN
      CONJ_TAC THENL [CONV_TAC VALID_COMPONENT_CONV; ALL_TAC] THEN
      REWRITE_TAC[bytes64] THEN
      MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_LEFT THEN
      MATCH_MP_TAC ORTHOGONAL_COMPONENTS_SUB_RIGHT THEN
      REWRITE_TAC[ORTHOGONAL_COMPONENTS_BYTES] THEN
      SUBGOAL_THEN `nonoverlapping ((word_add base (word (8 * i))):int64,8)
                                   ((word_add base (word (8 * j))):int64,8)`
        (MP_TAC o REWRITE_RULE[nonoverlapping]) THENL
       [FIRST_X_ASSUM(MP_TAC o SPEC `j:num`) THEN
        DISCH_THEN MATCH_MP_TAC THEN ASM_REWRITE_TAC[];
        DISCH_TAC THEN ASM_REWRITE_TAC[]];
       ALL_TAC] THEN
    MATCH_MP_TAC READ_WRITE_ORTHOGONAL_COMPONENTS THEN
    ONCE_REWRITE_TAC[ORTHOGONAL_COMPONENTS_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `f i + nsum ({j:num | j < p} DELETE i) f = f i + R`
    MP_TAC THENL
   [MATCH_MP_TAC EQ_TRANS THEN
    EXISTS_TAC `nsum {j:num | j < p} f` THEN CONJ_TAC THENL
     [REMOVE_THEN "D1" (fun th -> REWRITE_TAC[GSYM th]);
      REMOVE_THEN "H1" ACCEPT_TAC];
    REWRITE_TAC[EQ_ADD_LCANCEL] THEN DISCH_TAC THEN ASM_REWRITE_TAC[]])
in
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
    REWRITE_TAC[NONOVERLAPPING_SYM]])
in
let WITHIN_ARRAY_POINTWISE = prove
 (`!base:int64 p i:num.
     8 * p < 2 EXP 64 /\ i < p
     ==> !j:num. j < p /\ ~(j = i) ==>
         nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING THEN
  ASM_REWRITE_TAC[] THEN ASM_MESON_TAC[])
in
let BIGNUM_FROM_MEMORY_UPDATE_BYTES_64 = prove
 (`!base:int64 p i znew:num (s:armstate) R.
      i < p /\
      znew < 2 EXP 64 /\
      (!j:num. j < p /\ ~(j = i)
               ==> nonoverlapping (word_add base (word (8 * i)),8)
                                  (word_add base (word (8 * j)),8)) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p))
            (write (memory :> bytes64 (word_add base (word (8 * i))))
                   (word znew) s) =
          2 EXP (64 * i) * znew + R`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `bignum_from_memory(base,p) s =
      2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R`
    ASSUME_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  MATCH_MP_TAC BIGNUM_FROM_MEMORY_UPDATE_64 THEN
  REPEAT CONJ_TAC THENL
   [FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC;
    FIRST_ASSUM MATCH_ACCEPT_TAC])
in
let BIGNUM_FROM_MEMORY_POINTWISE_FRAME = prove
 (`!base:int64 p i znew:num (s:armstate) (s':armstate) R.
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
  ASM_REWRITE_TAC[])
in
(fun g ->
  try
    (W64_GEN_TAC `p:num` THEN W64_GEN_TAC `m:num` THEN W64_GEN_TAC `n:num` THEN W64_GEN_TAC `z:num` THEN W64_GEN_TAC `x:num` THEN W64_GEN_TAC `y:num` THEN X_GEN_TAC `a:num` THEN X_GEN_TAC `b:num` THEN X_GEN_TAC `c:num` THEN X_GEN_TAC `pc:num` THEN REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_MADD_EXEC] THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN ASM_CASES_TAC `p:num = 0` THENL [ ARM_SIM_TAC BIGNUM_MADD_EXEC [1] THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_SIMP_TAC[LE; ADD_EQ_0; BIGNUM_FROM_MEMORY_TRIVIAL; LOWDIGITS_0; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES] THEN REPEAT STRIP_TAC THEN SUBST_ALL_TAC (ASSUME `p = 0`) THEN SUBST_ALL_TAC (ASSUME `m = 0`) THEN SUBST_ALL_TAC (ASSUME `n = 0`) THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_TRIVIAL]) THEN ASM_METIS_TAC[MULT_CLAUSES; ADD_CLAUSES]; ENSURES_WHILE_UP_TAC `p:num` `pc + 0x10` `pc + 0x84` `\k s. read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word k /\ bignum_from_memory(word x,m) s = a /\ bignum_from_memory(word y,n) s = b /\ 2 EXP (64 * k) * (2 EXP 64*val (read X7 s) + val (read X6 s)) + bignum_from_memory(word z,p) s = c + nsum {x9 | x9 < k} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < (MIN (x9 + 1) m) - ((x9 + 1) - n)} (\k1. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((x9 + 1) - n) + k1)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((x9 - (((x9 + 1) - n) + k1))))))) s)))) /\ c < 2 EXP (64 * p)` THEN ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL [ (* (0) outer initial obligation: the decoded loop head satisfies the frame and carries *) 
(*   the addend bound.  The bound is derived from the specification's entry equation *) 
(*     bignum_from_memory(z,val p) s0 = <addend>       (precondition) *)
(*   by BIGNUM_FROM_MEMORY_BOUND: an n-word bignum is < 2 EXP (64*n), so the addend *) 
(*     c < 2 EXP (64 * p)       (derived, now an invariant conjunct) *)
ARM_SIM_TAC BIGNUM_MADD_EXEC (1--4) THEN REWRITE_TAC[VAL_WORD_0; CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES; MULT_CLAUSES; EXP; ADD_CLAUSES] THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]
THEN SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s4:armstate) < 2 EXP (64 * p)` ASSUME_TAC THENL
  [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`p:num`; `word z:int64`; `s4:armstate`] BIGNUM_FROM_MEMORY_BOUND); ALL_TAC] THEN
SUBGOAL_THEN `c = read (memory :> bytes (word z,8 * p)) (s4:armstate)` (fun th -> REWRITE_TAC[th]) THENL
  [ASM_REWRITE_TAC[]; ALL_TAC] THEN
ASM_REWRITE_TAC[]; X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN GHOST_INTRO_TAC `c0:num` `\s. val (read X8 s)` THEN GHOST_INTRO_TAC `h0:num` `\s. val (read X7 s)` THEN GHOST_INTRO_TAC `l0:num` `\s. val (read X6 s)` THEN (let ARM_STEP_KEEP_TAC = fun th sname regs ->
  ARM_STEP_TAC th [] sname None
    (fun st ->
       ASSUME_TAC st THEN
       MAP_EVERY (fun r ->
           let th' = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
           let th'' = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th' in
           ASSUME_TAC th'') regs THEN
       STRIP_TAC) in
let ARM_VSTEPS_KEEP_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> ARM_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums in
let ARM_VACCSTEP_KEEP_TAC = fun th aflag s regs ->
  ARM_STEP_KEEP_TAC th s regs THEN
  (if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC) in
(* XCII.185 premises: [region=inner-initial rule=Initialisation component=accumulator transition=prologue]; [region=inner-body rule=Preservation component=accumulator transition=body]; [region=inner-back rule=Preservation component=counter transition=back-edge]; [region=inner-exit rule=Exit component=store-frame transition=store]; [region=inner-exit rule=Exit component=simulation transition=store]; [region=inner-exit rule=Exit component=carriers transition=store]; [region=inner-zero rule=ZeroTrip component=conservation transition=skip] *) (* XCII.161/XCII.167: split the zero-trip pass (N_i = 0) from the inner PADOWN rule *) ASM_CASES_TAC `(MIN (i + 1) m) - ((i + 1) - n):num = 0` THENL [ (* zero-trip: the decoded b.ls skips the inner loop; the epilogue stores; the same conservation with a zero pass contribution (`CONSERV_ZERO`) applies rather than a separate argument *) TRY ((* premise identity: region=inner-zero rule=ZeroTrip component=conservation transition=skip *) (* XCII.185 zero-trip: the decoded b.ls is taken at extent 0; run the prologue to the guard, land on the inner end, store the limb, then close with CONSERV_ZERO (P_k = 0).  XCII.224 (T11.34.3): split the prologue at the decoded b.ls, decide the taken branch from the extent, and establish the store sub-block non-overlap before the simulation.  XCII.238: the prologue/branch runs are non-discarding so the pre-store facts survive the store.  XCII.245: the goal-1 conservation is closed from CONSERV_ZERO through the store frame (the ghosted complement sum survives the store). *) let MADD_VAL_CSEL_MIN = prove
 (`!a:int64 m:num. m < 2 EXP 64 ==> val (if val a < m then a else word m) = MIN (val a) m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (word m:int64) = m` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[MIN] THEN
  COND_CASES_TAC THENL
   [SUBGOAL_THEN `val (a:int64) <= m` ASSUME_TAC THENL [POP_ASSUM MP_TAC THEN ARITH_TAC; ALL_TAC] THEN ASM_REWRITE_TAC[];
    SUBGOAL_THEN `m <= val (a:int64)` ASSUME_TAC THENL [POP_ASSUM MP_TAC THEN ARITH_TAC; ALL_TAC] THEN
    ASM_REWRITE_TAC[] THEN COND_CASES_TAC THEN ASM_ARITH_TAC]) in
let MADD_VAL_CSEL_SUB = prove
 (`!a:int64 n:num. n < 2 EXP 64 ==> val (if n <= val a then word_sub a (word n) else word 0) = (val a) - n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (word n:int64) = n` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  COND_CASES_TAC THENL
   [ASM_REWRITE_TAC[VAL_WORD_SUB_CASES];
    REWRITE_TAC[VAL_WORD_0] THEN POP_ASSUM MP_TAC THEN ARITH_TAC]) in
let MADD_LS_PURE = prove
 (`!u l:int64. (~(val l <= val u) \/ val (word_sub u l) = 0) <=> val u <= val l`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `(val (word_sub (u:int64) l) = 0 <=> val u = val l)` (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0; GSYM VAL_EQ]; ALL_TAC] THEN
  ARITH_TAC) in
let MADD_ACC_FOLD = prove
 (`!h0 l0 Z b2 b3 s2 s3:num.
      h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\
      b2 = bitval (2 EXP 64 <= l0 + Z) /\
      b3 = bitval (2 EXP 64 <= h0 + b2) /\
      s2 = (l0 + Z) MOD 2 EXP 64 /\
      s3 = (h0 + b2) MOD 2 EXP 64
      ==> s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 =
          2 EXP 64 * h0 + l0 + Z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `l0 + Z < 2 * 2 EXP 64` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `b2 <= 1` ASSUME_TAC THENL
   [UNDISCH_TAC `b2 = bitval (2 EXP 64 <= l0 + Z)` THEN
    REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN REWRITE_TAC[] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `h0 + b2 < 2 * 2 EXP 64` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(l0 + Z) MOD 2 EXP 64 =
     (if l0 + Z < 2 EXP 64 then l0 + Z else (l0 + Z) - 2 EXP 64)` SUBST_ALL_TAC THENL
   [MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `(h0 + b2) MOD 2 EXP 64 =
     (if h0 + b2 < 2 EXP 64 then h0 + b2 else (h0 + b2) - 2 EXP 64)` SUBST_ALL_TAC THENL
   [MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN REWRITE_TAC[bitval] THEN
  REPEAT COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN
  REPEAT (POP_ASSUM MP_TAC) THEN ARITH_TAC) in
let ZT_FOLD = prove
 (`!h0 l0 Z b2 b3 s2 s3:num.
      h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\
      b2 = bitval (2 EXP 64 <= l0 + Z) /\
      b3 = bitval (2 EXP 64 <= h0 + b2) /\
      s2 = (l0 + Z) MOD 2 EXP 64 /\
      s3 = (h0 + b2) MOD 2 EXP 64
      ==> 2 EXP 64 * h0 + l0 + Z =
          2 EXP 64 * (2 EXP 64 * b3 + s3) + s2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 = 2 EXP 64 * h0 + l0 + Z` ASSUME_TAC THENL
   [MATCH_MP_TAC (ISPECL [`h0:num`;`l0:num`;`Z:num`;`b2:num`;`b3:num`;`s2:num`;`s3:num`] MADD_ACC_FOLD) THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3` THEN CONJ_TAC THENL
   [ ASM_REWRITE_TAC[];
     SUBGOAL_THEN `2 EXP (2 * 64) = 2 EXP 64 * 2 EXP 64` (fun th -> REWRITE_TAC[th]) THENL
      [REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ARITH_TAC; ALL_TAC] THEN
     REWRITE_TAC[LEFT_ADD_DISTRIB] THEN REWRITE_TAC[MULT_AC; ADD_AC] ]) in
let NSUM_APPEND_I = prove
 (`!f:num->num n. nsum {k | k < n + 1} f = nsum {k | k < n} f + f n`,
  REPEAT GEN_TAC THEN SUBGOAL_THEN `n + 1 = SUC n` SUBST1_TAC THENL [ARITH_TAC; REWRITE_TAC[NSUM_APPEND_ONE]]) in
SUBGOAL_THEN `contained ((word_add (word z) (word (8 * i))):int64,8) ((word z):int64,8 * p)` ASSUME_TAC THENL [ MATCH_MP_TAC REGION_SUBBLOCK_CONTAINED THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `ALL (nonoverlapping ((word_add (word z) (word (8 * i))):int64,8)) [(word pc):int64,148; (word x):int64,8 * m; (word y):int64,8 * n]` (STRIP_ASSUME_TAC o REWRITE_RULE[ALL]) THENL [ MATCH_MP_TAC SUBBLOCK_NONOVERLAPPING THEN MAP_EVERY EXISTS_TAC [`(word z):int64`; `8 * p:num`] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "z0" THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`; `X6`; `X7`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s2" [`memory`; `X7`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s3" [`memory`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s4" [`memory`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s5" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s6" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s7" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s8" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s9" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s10" [`memory`; `X6`; `X7`; `X8`] THEN SUBGOAL_THEN `~(val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) <= val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) /\ ~(val (word_sub (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64)) = 0))` ASSUME_TAC THENL [ SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_ADD] THEN SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[VAL_WORD_1] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = MIN (val ((word_add (word i) (word 1)):int64)) m` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `m:num`] MADD_VAL_CSEL_MIN) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = (val ((word_add (word i) (word 1)):int64)) - n` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `n:num`] MADD_VAL_CSEL_SUB) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN MATCH_MP_TAC(TAUT `(~a \/ b) ==> ~(a /\ ~b)`) THEN REWRITE_TAC[MADD_LS_PURE] THEN ASM_REWRITE_TAC[] THEN MATCH_MP_TAC(ARITH_RULE `x:num - y = 0 ==> x <= y`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s11" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s12" [`X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s13" [`X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s14" [`X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s15" [`X6`; `X7`; `X8`] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[ADD_CLAUSES; SUB_REFL] THEN (* zero-trip conservation: certificate ledger (correction 1, z 1, sum 1, weight 2 EXP (64 * i)) *) ((CONJ_TAC THENL [ SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_ADD] THEN SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[VAL_WORD_1] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val ((word (i + 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN REWRITE_TAC[GSYM VAL_EQ] THEN ASM_REWRITE_TAC[] ; TRY (REWRITE_TAC[GSYM EXP_MULT] THEN MATCH_MP_TAC CONSERV_ZERO) ]) ORELSE ALL_TAC) THEN ASM_REWRITE_TAC[] THEN TRY ((* zero-trip: define the complement ghost at the pre-store state *)
ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s11))` THEN
(* pre-store decomposition: Z(s11) = B^i * z_i(s11) + Rghost *)
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s11 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11) + Rghost` ASSUME_TAC THENL
 [ MATCH_MP_TAC EQ_TRANS THEN
   EXISTS_TAC `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s11))` THEN
   CONJ_TAC THENL
   [ REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY] THEN
     MATCH_MP_TAC EQ_TRANS THEN
     EXISTS_TAC `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s11)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s11))` THEN
     CONJ_TAC THENL
     [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[];
       BETA_TAC THEN REWRITE_TAC[] ];
     EXPAND_TAC "Rghost" THEN REWRITE_TAC[] ] ;
   ALL_TAC ] THEN
(* store frame: Z(s15) = B^i * znew + Rghost *)
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s15 = 2 EXP (64 * i) * val (sum_s2:int64) + Rghost` ASSUME_TAC THENL
 [ MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME THEN
   EXISTS_TAC `(s11:armstate)` THEN REPEAT CONJ_TAC THENL
   [ ASM_REWRITE_TAC[] ;
     REWRITE_TAC[VAL_BOUND_64] ;
     REWRITE_TAC[WORD_VAL] THEN ASM_REWRITE_TAC[] ;
     TRY (X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL [ EVERY_ASSUM (fun th -> try let th1 = REWRITE_RULE[ALL; NONOVERLAPPING_CLAUSES] th in MAP_EVERY (fun q -> try MP_TAC (MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ] NONOVERLAPPING_IMP_SMALL_2) q) with _ -> ALL_TAC) (CONJUNCTS th1) with _ -> ALL_TAC) THEN UNDISCH_TAC `i < p` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `!jj:num. jj < p /\ ~(jj = i) ==> nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * jj))):int64,8)` ASSUME_TAC THENL [ MATCH_MP_TAC WITHIN_ARRAY_POINTWISE THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL [ FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN RULE_ASSUM_TAC (fun th -> try let l,r = dest_eq (concl th) in if is_var r && fst (dest_var r) <> "s11" && is_const (fst (strip_comb l)) && fst (dest_const (fst (strip_comb l))) = "write" then SYM th else th with _ -> th) THEN ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC) ;
     ASM_REWRITE_TAC[] ] ;
   ALL_TAC ] THEN
REWRITE_TAC[WORD_OR_0; VAL_WORD_BITVAL] THEN
SUBGOAL_THEN `h0 = val (read X7 z0)` (fun t -> SUBST_ALL_TAC t) THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN
SUBGOAL_THEN `l0 = val (read X6 z0)` (fun t -> SUBST_ALL_TAC t) THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN
SUBGOAL_THEN `2 EXP 64 * bitval carry_s2 + val (sum_s2:int64) = val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)` ASSUME_TAC THENL [ REWRITE_TAC[GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; GSYM REAL_OF_NUM_EQ] THEN FIRST_X_ASSUM MATCH_ACCEPT_TAC; ALL_TAC ] THEN
SUBGOAL_THEN `2 EXP 64 * bitval carry_s3 + val (sum_s3:int64) = val (read X7 z0) + bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))` ASSUME_TAC THENL [ REWRITE_TAC[GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; GSYM REAL_OF_NUM_EQ] THEN FIRST_X_ASSUM MATCH_ACCEPT_TAC; ALL_TAC ] THEN
SUBGOAL_THEN `val (sum_s2:int64) = (val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)) MOD 2 EXP 64` ASSUME_TAC THENL [ CONV_TAC SYM_CONV THEN SUBGOAL_THEN `val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0) = 2 EXP 64 * bitval carry_s2 + val (sum_s2:int64)` SUBST1_TAC THENL [ FIRST_X_ASSUM(fun t -> ACCEPT_TAC (SYM t)); ALL_TAC ] THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `bitval carry_s2` THEN CONJ_TAC THENL [REWRITE_TAC[MULT_SYM]; REWRITE_TAC[VAL_BOUND_64]]; ALL_TAC ] THEN
SUBGOAL_THEN `val (sum_s3:int64) = (val (read X7 z0) + bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))) MOD 2 EXP 64` ASSUME_TAC THENL [ CONV_TAC SYM_CONV THEN SUBGOAL_THEN `val (read X7 z0) + bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)) = 2 EXP 64 * bitval carry_s3 + val (sum_s3:int64)` SUBST1_TAC THENL [ FIRST_X_ASSUM(fun t -> ACCEPT_TAC (SYM t)); ALL_TAC ] THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `bitval carry_s3` THEN CONJ_TAC THENL [REWRITE_TAC[MULT_SYM]; REWRITE_TAC[VAL_BOUND_64]]; ALL_TAC ] THEN
SUBGOAL_THEN `2 EXP 64 * val (read X7 z0) + val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0) = 2 EXP 64 * (2 EXP 64 * bitval (2 EXP 64 <= val (read X7 z0) + bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))) + val (sum_s3:int64)) + val (sum_s2:int64)` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`val (read X7 z0)`; `val (read X6 z0)`; `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)`; `bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))`; `bitval (2 EXP 64 <= val (read X7 z0) + bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)))`; `val (sum_s2:int64)`; `val (sum_s3:int64)`] ZT_FOLD) THEN ASM_REWRITE_TAC[VAL_BOUND_64]; ALL_TAC ] THEN
SUBGOAL_THEN `nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15))) = nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11)))` ASSUME_TAC THENL [ REWRITE_TAC[NSUM_APPEND_I] THEN SUBGOAL_THEN `2 EXP (64 * i) * nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s15)) = 0` (fun th -> REWRITE_TAC[th]) THENL [ ASM_REWRITE_TAC[CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES; MULT_CLAUSES]; ALL_TAC ] THEN SUBGOAL_THEN `nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15))) = nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11)))` ASSUME_TAC THENL [ MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `x9:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN AP_TERM_TAC THEN MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `k1:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN SUBGOAL_THEN `(x9 + 1) - n + k1 < m` ASSUME_TAC THENL [ SUBGOAL_THEN `MIN (x9 + 1) m <= m` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `(x9 + 1) - n + k1 < MIN (x9 + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `k1 < MIN (x9 + 1) m - ((x9 + 1) - n)` THEN ARITH_TAC; ALL_TAC ] THEN UNDISCH_TAC `(x9 + 1) - n + k1 < MIN (x9 + 1) m` THEN UNDISCH_TAC `MIN (x9 + 1) m <= m` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `x9 - ((x9 + 1) - n + k1) < n` ASSUME_TAC THENL [ SUBGOAL_THEN `MIN (x9 + 1) m <= (x9 + 1)` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `(x9 + 1) - n + k1 < MIN (x9 + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `k1 < MIN (x9 + 1) m - ((x9 + 1) - n)` THEN ARITH_TAC; ALL_TAC ] THEN UNDISCH_TAC `(x9 + 1) - n + k1 < MIN (x9 + 1) m` THEN UNDISCH_TAC `MIN (x9 + 1) m <= (x9 + 1)` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) = val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11)` ASSUME_TAC THENL [ SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) = bigdigit (bignum_from_memory (word x,m) s15) ((x9 + 1) - n + k1)` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11) = bigdigit (bignum_from_memory (word x,m) s11) ((x9 + 1) - n + k1)` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `bignum_from_memory (word x,m) s15 = bignum_from_memory (word x,m) s11` ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15) = val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11)` ASSUME_TAC THENL [ SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15) = bigdigit (bignum_from_memory (word y,n) s15) (x9 - ((x9 + 1) - n + k1))` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11) = bigdigit (bignum_from_memory (word y,n) s11) (x9 - ((x9 + 1) - n + k1))` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `bignum_from_memory (word y,n) s15 = bignum_from_memory (word y,n) s11` ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[ADD_CLAUSES] ; ALL_TAC ] THEN
SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11) = val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)` ASSUME_TAC THENL [ REWRITE_TAC[READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s15 = 2 EXP (64 * i) * val (sum_s2:int64) + Rghost` (fun th -> ONCE_REWRITE_TAC[th]) THENL [ FIRST_X_ASSUM MATCH_ACCEPT_TAC; ALL_TAC ] THEN
SUBGOAL_THEN `nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15))) = nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11)))` (fun th -> ONCE_REWRITE_TAC[th]) THENL [ FIRST_X_ASSUM MATCH_ACCEPT_TAC; ALL_TAC ] THEN
SUBGOAL_THEN `2 EXP (64 * (i + 1)) = (2 EXP 64) EXP (i + 1)` (fun th -> ONCE_REWRITE_TAC[th]) THENL [ REWRITE_TAC[EXP_MULT]; ALL_TAC ] THEN
SUBGOAL_THEN `2 EXP (64 * i) = (2 EXP 64) EXP i` (fun th -> ONCE_REWRITE_TAC[th]) THENL [ REWRITE_TAC[EXP_MULT]; ALL_TAC ] THEN
MATCH_MP_TAC (ISPECL [`2 EXP 64 * val (read X7 z0) + val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11)`; `2 EXP 64`; `2 EXP 64 * val (read X7 z0) + val (read X6 z0)`; `2 EXP 64 * bitval (2 EXP 64 <= val (read X7 z0) + bitval (2 EXP 64 <= val (read X6 z0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))) + val (sum_s3:int64)`; `c:num`; `nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11)))`; `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11)`; `val (sum_s2:int64)`; `Rghost:num`; `i:num`] CONSERV_ZERO) THEN
REPEAT CONJ_TAC THENL [ REWRITE_TAC[ADD_AC] ; REWRITE_TAC[ASSUME `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11) = val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0)`] THEN ASM_REWRITE_TAC[ADD_AC] ; SUBGOAL_THEN `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s11) + Rghost = read (memory :> bytes (word z,8 * p)) s11` (fun th -> REWRITE_TAC[GSYM EXP_MULT] THEN REWRITE_TAC[th]) THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] ] THEN ASM_REWRITE_TAC[]
)); (* non-empty diagonal: the rule's a < b premise holds.  The loop-side properties are attempted best-effort so a residual is reported, not swallowed; the exit's store containment, simulation and arithmetic are isolated so each outcome is observable. *) (* inner accumulator recursion over the decoded diagonal b - a = (MIN (i + 1) m) - ((i + 1) - n); operands x[a+j], y[i-a-j] with a = (i + 1) - n summed below; the invariant is the pair `P /\ Q` the P* rule requires, with the counter carried in P; operand pointers X14, X15 (the counter-indexed load adds `X10`) derived from the decoded address modes *)
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x50` `pc + 0x70`
  `\p1:num s. ((read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory(word x,m) s = a /\ bignum_from_memory(word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64*h0 + l0) + bignum_from_memory(word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < (MIN (x9 + 1) m) - ((x9 + 1) - n)} (\k. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((x9 + 1) - n) + k)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((x9 - (((x9 + 1) - n) + k))))))) s)))) /\ c < 2 EXP (64 * p)) /\ (val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1)} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s)))) /\ ((p1 <= (MIN (i + 1) m) - ((i + 1) - n))) /\ ((h0 < 2 EXP 64) /\ (l0 < 2 EXP 64)) /\ (read X14 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - (p1)))) /\ read X15 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))) /\ (read X10 s = word p1)) /\ ((read ZF s <=> p1 = 0))` THEN REPEAT CONJ_TAC THENL [ TRY (ASM_ARITH_TAC); TRY ((* premise identity: region=inner-initial rule=Initialisation component=accumulator transition=prologue *) (* (3.1) inner initial: prologue pc + 0x10 -> pc + 0x50; XCII.224 (T11.34.3) split at the decoded b.ls and decide the branch from the extent before stepping it.  XCII.238: both runs use the non-discarding accumulate stepper so the entry-ghost bindings and the carry chain survive. *) let MADD_VAL_CSEL_MIN = prove
 (`!a:int64 m:num. m < 2 EXP 64 ==> val (if val a < m then a else word m) = MIN (val a) m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (word m:int64) = m` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[MIN] THEN
  COND_CASES_TAC THENL
   [SUBGOAL_THEN `val (a:int64) <= m` ASSUME_TAC THENL [POP_ASSUM MP_TAC THEN ARITH_TAC; ALL_TAC] THEN ASM_REWRITE_TAC[];
    SUBGOAL_THEN `m <= val (a:int64)` ASSUME_TAC THENL [POP_ASSUM MP_TAC THEN ARITH_TAC; ALL_TAC] THEN
    ASM_REWRITE_TAC[] THEN COND_CASES_TAC THEN ASM_ARITH_TAC]) in
let MADD_VAL_CSEL_SUB = prove
 (`!a:int64 n:num. n < 2 EXP 64 ==> val (if n <= val a then word_sub a (word n) else word 0) = (val a) - n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (word n:int64) = n` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  COND_CASES_TAC THENL
   [ASM_REWRITE_TAC[VAL_WORD_SUB_CASES];
    REWRITE_TAC[VAL_WORD_0] THEN POP_ASSUM MP_TAC THEN ARITH_TAC]) in
let MADD_LS_PURE = prove
 (`!u l:int64. (~(val l <= val u) \/ val (word_sub u l) = 0) <=> val u <= val l`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `(val (word_sub (u:int64) l) = 0 <=> val u = val l)` (fun th -> REWRITE_TAC[th]) THENL
   [REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0; GSYM VAL_EQ]; ALL_TAC] THEN
  ARITH_TAC) in
let MADD_ADC_CARRY = prove
 (`!k:bool s n:num.
      s < 2 EXP 64 /\ 2 EXP 64 * bitval k + s = n
      ==> (k <=> 2 EXP 64 <= n)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `k:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC) in
let MADD_ACC_FOLD = prove
 (`!h0 l0 Z b2 b3 s2 s3:num.
      h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\
      b2 = bitval (2 EXP 64 <= l0 + Z) /\
      b3 = bitval (2 EXP 64 <= h0 + b2) /\
      s2 = (l0 + Z) MOD 2 EXP 64 /\
      s3 = (h0 + b2) MOD 2 EXP 64
      ==> s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 =
          2 EXP 64 * h0 + l0 + Z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `l0 + Z < 2 * 2 EXP 64` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `b2 <= 1` ASSUME_TAC THENL
   [UNDISCH_TAC `b2 = bitval (2 EXP 64 <= l0 + Z)` THEN
    REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN REWRITE_TAC[] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `h0 + b2 < 2 * 2 EXP 64` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(l0 + Z) MOD 2 EXP 64 =
     (if l0 + Z < 2 EXP 64 then l0 + Z else (l0 + Z) - 2 EXP 64)` SUBST_ALL_TAC THENL
   [MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `(h0 + b2) MOD 2 EXP 64 =
     (if h0 + b2 < 2 EXP 64 then h0 + b2 else (h0 + b2) - 2 EXP 64)` SUBST_ALL_TAC THENL
   [MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN REWRITE_TAC[bitval] THEN
  REPEAT COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN
  REPEAT (POP_ASSUM MP_TAC) THEN ARITH_TAC) in
(REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`; `X6`; `X7`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s2" [`memory`; `X7`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s3" [`memory`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s4" [`memory`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s5" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s6" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s7" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s8" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s9" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s10" [`memory`; `X6`; `X7`; `X8`] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) <= val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) /\ ~(val (word_sub (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64)) = 0)` ASSUME_TAC THENL [ SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_ADD] THEN SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[VAL_WORD_1] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = MIN (val ((word_add (word i) (word 1)):int64)) m` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `m:num`] MADD_VAL_CSEL_MIN) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = (val ((word_add (word i) (word 1)):int64)) - n` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `n:num`] MADD_VAL_CSEL_SUB) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN MATCH_MP_TAC(TAUT `~(~a \/ b) ==> a /\ ~b`) THEN REWRITE_TAC[MADD_LS_PURE] THEN ASM_REWRITE_TAC[] THEN MATCH_MP_TAC(ARITH_RULE `~(x:num - y = 0) ==> ~(x <= y)`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s11" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s12" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s13" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s14" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s15" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s16" [`memory`; `X6`; `X7`; `X8`] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES] THEN TRY ( CONJ_TAC THENL [ ((* XCII.239 prologue accumulator: recover the carry link and fold *) SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) = val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)` (fun th -> REWRITE_TAC[th]) THENL [ ASM_REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC]; ALL_TAC ] THEN SUBGOAL_THEN `h0 = val (read X7 s0)` (fun t -> SUBST_ALL_TAC t) THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `l0 = val (read X6 s0)` (fun t -> SUBST_ALL_TAC t) THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `2 EXP 64 * bitval carry_s2 + val (sum_s2:int64) = val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)` ASSUME_TAC THENL [ REWRITE_TAC[GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; GSYM REAL_OF_NUM_EQ] THEN FIRST_X_ASSUM MATCH_ACCEPT_TAC; ALL_TAC ] THEN SUBGOAL_THEN `2 EXP 64 * bitval carry_s3 + val (sum_s3:int64) = val (read X7 s0) + bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))` ASSUME_TAC THENL [ REWRITE_TAC[GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; GSYM REAL_OF_NUM_EQ] THEN FIRST_X_ASSUM MATCH_ACCEPT_TAC; ALL_TAC ] THEN SUBGOAL_THEN `val (sum_s2:int64) = (val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)) MOD 2 EXP 64` ASSUME_TAC THENL [ CONV_TAC SYM_CONV THEN SUBGOAL_THEN `val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0) = 2 EXP 64 * bitval carry_s2 + val (sum_s2:int64)` SUBST1_TAC THENL [ FIRST_X_ASSUM(fun t -> ACCEPT_TAC (SYM t)); ALL_TAC ] THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `bitval carry_s2` THEN CONJ_TAC THENL [REWRITE_TAC[MULT_SYM]; REWRITE_TAC[VAL_BOUND_64]]; ALL_TAC ] THEN SUBGOAL_THEN `val (sum_s3:int64) = (val (read X7 s0) + bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))) MOD 2 EXP 64` ASSUME_TAC THENL [ CONV_TAC SYM_CONV THEN SUBGOAL_THEN `val (read X7 s0) + bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)) = 2 EXP 64 * bitval carry_s3 + val (sum_s3:int64)` SUBST1_TAC THENL [ FIRST_X_ASSUM(fun t -> ACCEPT_TAC (SYM t)); ALL_TAC ] THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `bitval carry_s3` THEN CONJ_TAC THENL [REWRITE_TAC[MULT_SYM]; REWRITE_TAC[VAL_BOUND_64]]; ALL_TAC ] THEN SUBGOAL_THEN `val (word (bitval (2 EXP 64 <= val (read X7 s0) + bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))))) = bitval (2 EXP 64 <= val (read X7 s0) + bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)))` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_BITVAL]; ALL_TAC ] THEN MATCH_MP_TAC (ISPECL [`val (read X7 s0)`; `val (read X6 s0)`; `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)`; `bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))`; `val (word (bitval (2 EXP 64 <= val (read X7 s0) + bitval (2 EXP 64 <= val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)))))`; `val (sum_s2:int64)`; `val (sum_s3:int64)`] MADD_ACC_FOLD) THEN ASM_REWRITE_TAC[VAL_BOUND_64; VAL_WORD_BITVAL]) THEN NO_TAC ; ALL_TAC ] THEN CONJ_TAC THENL [ (SUBGOAL_THEN `h0 = val (read X7 s0)` SUBST1_TAC THENL [ ASM_REWRITE_TAC[]; REWRITE_TAC[VAL_BOUND_64] ]) THEN NO_TAC ; ALL_TAC ] THEN CONJ_TAC THENL [ (SUBGOAL_THEN `l0 = val (read X6 s0)` SUBST1_TAC THENL [ ASM_REWRITE_TAC[]; REWRITE_TAC[VAL_BOUND_64] ]) THEN NO_TAC ; ALL_TAC ] ) THEN CONJ_TAC THENL [ SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_ADD] THEN SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[VAL_WORD_1] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = (val ((word_add (word i) (word 1)):int64)) - n` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `n:num`] MADD_VAL_CSEL_SUB) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = ((i + 1) - n)` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `((i + 1) - n) <= MIN (i + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `~(MIN (i + 1) m - ((i + 1) - n) = 0)` THEN REWRITE_TAC[SUB_EQ_0; NOT_LE] THEN DISCH_TAC THEN MATCH_MP_TAC LT_IMP_LE THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `MIN (i + 1) m < 2 EXP 64` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THENL [ UNDISCH_TAC `i < p` THEN UNDISCH_TAC `p < 2 EXP 64` THEN ARITH_TAC; UNDISCH_TAC `m < 2 EXP 64` THEN ARITH_TAC ]; ALL_TAC ] THEN SUBGOAL_THEN `((i + 1) - n) < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `((i + 1) - n) <= MIN (i + 1) m /\ MIN (i + 1) m < 2 EXP 64 ==> ((i + 1) - n) < 2 EXP 64`) THEN CONJ_TAC THENL [ ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `(if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = word (((i + 1) - n))` (fun th -> REWRITE_TAC[th]) THENL [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD] THEN ASM_SIMP_TAC[MOD_LT; DIMINDEX_64]; ALL_TAC ] THEN SUBGOAL_THEN `MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n)) = ((i + 1) - n)` (fun th -> REWRITE_TAC[th]) THENL [ MATCH_MP_TAC(ARITH_RULE `((i + 1) - n) <= MIN (i + 1) m ==> MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n)) = ((i + 1) - n)`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN REWRITE_TAC[WORD_SHL_WORD] THEN SUBGOAL_THEN `2 EXP 3 = 8` (fun th -> REWRITE_TAC[th]) THENL [ ARITH_TAC; ALL_TAC ] THEN CONV_TAC WORD_RULE ; ALL_TAC ] THEN CONJ_TAC THENL [ SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_ADD] THEN SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[VAL_WORD_1] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = MIN (val ((word_add (word i) (word 1)):int64)) m` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `m:num`] MADD_VAL_CSEL_MIN) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = MIN (i + 1) m` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `((i + 1) - n) <= MIN (i + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `~(MIN (i + 1) m - ((i + 1) - n) = 0)` THEN REWRITE_TAC[SUB_EQ_0; NOT_LE] THEN DISCH_TAC THEN MATCH_MP_TAC LT_IMP_LE THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `i < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `MIN (i + 1) m < 2 EXP 64` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THENL [ UNDISCH_TAC `i < p` THEN UNDISCH_TAC `p < 2 EXP 64` THEN ARITH_TAC; UNDISCH_TAC `m < 2 EXP 64` THEN ARITH_TAC ]; ALL_TAC ] THEN SUBGOAL_THEN `MIN (i + 1) m <= i + 1` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THENL [ ARITH_TAC; UNDISCH_TAC `~(i + 1 <= m)` THEN ARITH_TAC ]; ALL_TAC ] THEN SUBGOAL_THEN `(if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = word (MIN (i + 1) m)` (fun th -> REWRITE_TAC[th]) THENL [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD] THEN ASM_SIMP_TAC[MOD_LT; DIMINDEX_64]; ALL_TAC ] THEN SUBGOAL_THEN `(word_sub ((word i):int64) ((word (MIN (i + 1) m)):int64)):int64 = (word (i + (2 EXP 64 - (MIN (i + 1) m)))):int64` (fun th -> REWRITE_TAC[th]) THENL [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_SUB] THEN ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] THEN REWRITE_TAC[VAL_WORD; DIMINDEX_64]; ALL_TAC ] THEN REWRITE_TAC[WORD_SHL_WORD] THEN SUBGOAL_THEN `((word (2 EXP 3 * (i + (2 EXP 64 - MIN (i + 1) m)))):int64) = ((word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)):int64)` (fun th -> REWRITE_TAC[th]) THENL [ REWRITE_TAC[WORD_EQ; CONG; DIMINDEX_64] THEN SUBGOAL_THEN `2 EXP 3 * (i + (2 EXP 64 - MIN (i + 1) m)) = 8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8 + 7 * 2 EXP 64` (fun th -> REWRITE_TAC[th]) THENL [ UNDISCH_TAC `MIN (i + 1) m <= i + 1` THEN UNDISCH_TAC `MIN (i + 1) m < 2 EXP 64` THEN ARITH_TAC; ALL_TAC ] THEN MATCH_MP_TAC (ISPECL [`8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8 + 7 * 2 EXP 64`; `8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8`; `2 EXP 64`; `7:num`] MOD_EQ) THEN REWRITE_TAC[]; ALL_TAC ] THEN CONV_TAC WORD_RULE ; ALL_TAC ] THEN SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD_ADD] THEN SUBGOAL_THEN `val (word i:int64) = i` ASSUME_TAC THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[VAL_WORD_1] THEN SUBGOAL_THEN `i + 1 < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `i < p /\ p < 2 EXP 64 ==> i + 1 < 2 EXP 64`) THEN ASM_REWRITE_TAC[]; MATCH_MP_TAC MOD_LT THEN REWRITE_TAC[DIMINDEX_64] THEN ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = MIN (val ((word_add (word i) (word 1)):int64)) m` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `m:num`] MADD_VAL_CSEL_MIN) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = MIN (i + 1) m` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = (val ((word_add (word i) (word 1)):int64)) - n` ASSUME_TAC THENL [ MATCH_MP_TAC (ISPECL [`((word_add (word i) (word 1)):int64)`; `n:num`] MADD_VAL_CSEL_SUB) THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = ((i + 1) - n)` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `((i + 1) - n) <= MIN (i + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `~(MIN (i + 1) m - ((i + 1) - n) = 0)` THEN REWRITE_TAC[SUB_EQ_0; NOT_LE] THEN DISCH_TAC THEN MATCH_MP_TAC LT_IMP_LE THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `MIN (i + 1) m < 2 EXP 64` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN COND_CASES_TAC THENL [ UNDISCH_TAC `i < p` THEN UNDISCH_TAC `p < 2 EXP 64` THEN ARITH_TAC; UNDISCH_TAC `m < 2 EXP 64` THEN ARITH_TAC ]; ALL_TAC ] THEN SUBGOAL_THEN `((i + 1) - n) < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `((i + 1) - n) <= MIN (i + 1) m /\ MIN (i + 1) m < 2 EXP 64 ==> ((i + 1) - n) < 2 EXP 64`) THEN CONJ_TAC THENL [ ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN SUBGOAL_THEN `(if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = word (MIN (i + 1) m)` (fun th -> REWRITE_TAC[th]) THENL [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD] THEN ASM_SIMP_TAC[MOD_LT; DIMINDEX_64]; ALL_TAC ] THEN SUBGOAL_THEN `(if n <= val ((word_add (word i) (word 1)):int64) then word_sub ((word_add (word i) (word 1)):int64) ((word n):int64) else (word 0):int64) = word (((i + 1) - n))` (fun th -> REWRITE_TAC[th]) THENL [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD] THEN ASM_SIMP_TAC[MOD_LT; DIMINDEX_64]; ALL_TAC ] THEN GEN_REWRITE_TAC RAND_CONV [WORD_SUB] THEN ASM_REWRITE_TAC[]) ORELSE (ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [2;3;4] (1--16) THEN ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES])); TRY ((* premise identity: region=inner-body rule=Preservation component=accumulator transition=body *) (* (3.2) inner body: decoded load/mul/umulh/adds/adcs/adc/subs, accumulate [3;5;6;7]; the source product is the setup's ACCUMULATE_MUL/ACCUMULATE_ADC, not restated. XCII.214: the verbose accumulate stepper keeps the pre-state (s0..s7) and the load-provenance component facts, so the accumulator tail can connect the loaded product to the new summand; the discarding simulator (ARM_ACCSIM) dropped both via `DISCARD_OLDSTATE_TAC`.  XCII.221: `ARM_VACCSTEP_KEEP_TAC` additionally retains the step equation so the `s8` memory reads transport to `s1`; the memory facts are proved immediately after the stepper and before the final-state simplification, which is what reindexes the accumulator. *) X_GEN_TAC `i':num` THEN STRIP_TAC THEN VAL_INT64_TAC `i':num` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s2" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s3" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s4" [`memory`; `X6`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s5" [`memory`; `X7`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s6" [`memory`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s7" [`memory`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s8" [`memory`] THEN TRY(SUBGOAL_THEN `read memory s8 = read memory s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `!addr:int64. read (memory :> bytes64 addr) s8 = read (memory :> bytes64 addr) s1` ASSUME_TAC THENL [ GEN_TAC THEN REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC] THEN ASM_REWRITE_TAC[]; ALL_TAC ]) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL; NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES] THEN ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH] THEN REPEAT CONJ_TAC THENL [ TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
EXISTS_TAC `192` THEN
EXISTS_TAC `&0` THEN
CONJ_TAC THENL [
  CONJ_TAC THENL [
    SIMP_TAC[REAL_LE_ADD; REAL_LE_MUL; REAL_POS];
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    MATCH_MP_TAC(ARITH_RULE `a < 2 EXP 64 /\ b < 2 EXP 64 /\ c < 2 EXP 64 ==> a + 18446744073709551616 * b + 340282366920938463463374607431768211456 * c < 2 EXP 192`) THEN
    REPEAT CONJ_TAC THEN SIMP_TAC[VAL_BOUND_64]
  ];
  CONJ_TAC THENL [
    CONJ_TAC THENL [
      SIMP_TAC[REAL_LE_ADD; REAL_LE_MUL; REAL_POS];
      REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
      MATCH_MP_TAC LET_TRANS THEN
      EXISTS_TAC `18446744073709551616 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + CARD {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} * (2 EXP 64 - 1) EXP 2` THEN
      CONJ_TAC THENL [
        MATCH_MP_TAC(ARITH_RULE `s <= d ==> a + b + c + s <= a + b + c + d`) THEN
        MATCH_MP_TAC NSUM_BOUND THEN REWRITE_TAC[FINITE_NUMSEG_LT; EXP_2] THEN
        REPEAT STRIP_TAC THEN MATCH_MP_TAC LE_MULT2 THEN
        REWRITE_TAC[ARITH_RULE `x <= 2 EXP 64 - 1 <=> x < 2 EXP 64`; VAL_BOUND_64];
        REWRITE_TAC[CARD_NUMSEG_LT] THEN
        SUBGOAL_THEN `(18446744073709551616 * h0 + l0) + (val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + (MIN (i + 1) m - ((i + 1) - n) - i') * (2 EXP 64 - 1) EXP 2) < 2 EXP 192` MP_TAC THENL [
          SUBGOAL_THEN `MIN (i + 1) m <= m` ASSUME_TAC THENL [REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC; ALL_TAC] THEN
          MATCH_MP_TAC (GEN_ALL (MATCH_MP (TAUT `(p ==> q /\ r) ==> (p ==> r)`) (SPEC_ALL ACC_BOUND_3WORD))) THEN
          REPEAT CONJ_TAC THENL [
            MATCH_MP_TAC(ARITH_RULE `a < 2 EXP 64 /\ b < 2 EXP 64 ==> 18446744073709551616 * a + b <= 2 EXP 128 - 1`) THEN CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC;
            MATCH_MP_TAC(ARITH_RULE `x < 2 EXP 64 ==> x <= 2 EXP 64 - 1`) THEN SIMP_TAC[VAL_BOUND_64];
            MATCH_MP_TAC(ARITH_RULE `MIN (i + 1) m <= m /\ m < 2 EXP 64 /\ i' < MIN (i + 1) m - ((i + 1) - n) ==> MIN (i + 1) m - ((i + 1) - n) - i' <= 2 EXP 64 - 1`) THEN REPEAT CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC
          ];
          ARITH_TAC ]
      ]
    ];
    CONJ_TAC THENL [
      REWRITE_TAC[INTEGER_CLOSED];
      (let int_from_diff = prove(`!x y:real. x - y = --(&2 pow 192 * &(bitval (carry_s7:bool))) ==> integer((x - y) / &2 pow 192 + &0)`, REPEAT GEN_TAC THEN DISCH_TAC THEN SUBGOAL_THEN `(x - y) / &2 pow 192 + &0 = --(&(bitval (carry_s7:bool)))` SUBST1_TAC THENL [ASM_REWRITE_TAC[] THEN CONV_TAC REAL_FIELD; REWRITE_TAC[INTEGER_NEG; INTEGER_CLOSED]]) in
let final_arith = REAL_ARITH `!s5 s6 s7 x6 x7 x8 b6 b7 b8 mu mh c5 c6 c7 h0 l0 ZI SH. (&2 pow 64 * &c5 + &s5 = &x6 + &mu:real) /\ (&2 pow 64 * &c6 + &s6 = &x7 + &mh + &c5) /\ (&2 pow 64 * &c7 + &s7 = &x8 + &c6) /\ (&x6 = &b6) /\ (&x7 = &b7) /\ (&x8 = &b8) /\ (&b6 + &2 pow 64 * &b7 + &2 pow 128 * &b8 = &2 pow 64 * &h0 + &l0 + &ZI + &SH) ==> (&s5 + &18446744073709551616 * &s6 + &340282366920938463463374607431768211456 * &s7) - (&18446744073709551616 * &h0 + &l0 + &ZI + &SH + &mu + &2 pow 64 * &mh) = --(&2 pow 192 * &c7)` in
let min_le_left = prove(`!a b:num. MIN a b <= a`, REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THENL [ARITH_TAC; MATCH_MP_TAC(ARITH_RULE `~(a <= b) ==> b <= a`) THEN ASM_REWRITE_TAC[]]) in
let min_le_right = prove(`!a b:num. MIN a b <= b`, REWRITE_TAC[MIN] THEN REPEAT GEN_TAC THEN COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN ARITH_TAC) in
let val_word_suc = prove(`!i':num. i' + 1 < 2 EXP 64 ==> val ((word (i' + 1)):int64) = i' + 1`, REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]) in
let word_mod_2p64 = prove(`!n:num. word (n + 18446744073709551616):int64 = word n`, GEN_TAC THEN REWRITE_TAC[WORD_EQ; CONG; DIMINDEX_64] THEN SUBGOAL_THEN `18446744073709551616 = 2 EXP 64` SUBST1_TAC THENL [CONV_TAC NUM_REDUCE_CONV; ALL_TAC] THEN ONCE_REWRITE_TAC[GSYM MOD_ADD_MOD] THEN SUBGOAL_THEN `(2 EXP 64) MOD (2 EXP 64) = 0` SUBST1_TAC THENL [MATCH_ACCEPT_TAC (ISPEC `2 EXP 64` MOD_REFL); ALL_TAC] THEN REWRITE_TAC[ADD_CLAUSES; MOD_MOD_REFL]) in
let word_addr_2p64 = prove(`!y off1 off2:num. off2 = off1 + 18446744073709551616 ==> (word_add (word y) (word off1)):int64 = word_add (word y) (word off2)`, REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[GSYM WORD_ADD] THEN SUBGOAL_THEN `y + off2 = (y + off1) + 18446744073709551616` SUBST1_TAC THENL [ASM_REWRITE_TAC[ADD_ASSOC]; ALL_TAC] THEN REWRITE_TAC[ISPEC `y + off1:num` word_mod_2p64]) in
REWRITE_TAC[REAL_OF_NUM_LT] THEN
      SUBGOAL_THEN `MIN (i + 1) m - ((i + 1) - n) - i' = SUC (MIN (i + 1) m - ((i + 1) - n) - (i' + 1))` (fun th -> REWRITE_TAC[th]) THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= (MIN (i + 1) m - ((i + 1) - n)) ==> (MIN (i + 1) m - ((i + 1) - n)) - i' = SUC ((MIN (i + 1) m - ((i + 1) - n)) - (i' + 1))`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      REWRITE_TAC[NSUM_APPEND_ONE; GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL] THEN
      SUBGOAL_THEN `(i + 1) - n + (MIN (i + 1) m - ((i + 1) - n) - (i' + 1)) = MIN (i + 1) m - (i' + 1)` (fun th -> REWRITE_TAC[th]) THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= M - A ==> A + (M - A - (i' + 1)) = M - (i' + 1)`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      SUBGOAL_THEN `i' + 1 <= MIN (i + 1) m` ASSUME_TAC THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= MIN (i + 1) m - ((i + 1) - n) ==> i' + 1 <= MIN (i + 1) m`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      SUBGOAL_THEN `i' + 1 < 2 EXP 64` ASSUME_TAC THENL
       [ MATCH_MP_TAC(ARITH_RULE `i' + 1 <= MIN (i + 1) m /\ MIN (i + 1) m <= m /\ m < 2 EXP 64 ==> i' + 1 < 2 EXP 64`) THEN REPEAT CONJ_TAC THENL [ASM_REWRITE_TAC[]; MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_right); ASM_REWRITE_TAC[]];
         ALL_TAC ] THEN
      SUBGOAL_THEN `val ((word (i' + 1)):int64) = i' + 1` ASSUME_TAC THENL
       [ MATCH_MP_TAC val_word_suc THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      SUBGOAL_THEN `read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) s1 = read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) s0` (fun th -> REWRITE_TAC[th]) THENL
       [ ASM_REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC];
         ALL_TAC ] THEN
      SUBGOAL_THEN `(word_add (word y) (word (8 * (i - (MIN (i + 1) m - (i' + 1)))))):int64 = (word_add (word y) (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) + 8 * val ((word (i' + 1)):int64))))` (fun th -> REWRITE_TAC[th]) THENL
       [ (fun g -> print_string "YMARK1\n"; print_newline(); ALL_TAC g) THEN MATCH_MP_TAC word_addr_2p64 THEN
         (fun g -> let (_,w) = g in print_string ("YMARK2: " ^ String.concat " " (String.split_on_char '\n' (string_of_term w)) ^ "\n"); print_newline(); ALL_TAC g) THEN
         MATCH_MP_TAC(ARITH_RULE `A <= i + 1 /\ i' + 1 <= A /\ val ((word (i' + 1)):int64) = i' + 1 ==> (8 * ((i + 1) - A) + 18446744073709551608) + 8 * val ((word (i' + 1)):int64) = 8 * (i - (A - (i' + 1))) + 18446744073709551616`) THEN
         (fun g -> print_string "YMARK3\n"; print_newline(); ALL_TAC g) THEN REPEAT CONJ_TAC THENL
          [ MATCH_ACCEPT_TAC (ISPECL [`i + 1:num`; `m:num`] min_le_left);
            ASM_REWRITE_TAC[];
            ASM_REWRITE_TAC[] ];
         ALL_TAC ] THEN
      SUBGOAL_THEN `&(val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) s0)) * &(val (read (memory :> bytes64 (word_add (word y) (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) + 8 * val ((word (i' + 1)):int64))))) s1)) = &(val (mullo_s3:int64)) + &2 pow 64 * &(val (mulhi_s3:int64))` (fun th -> REWRITE_TAC[th]) THENL
       [ MATCH_MP_TAC(REAL_ARITH `&2 pow 64 * &(val (mulhi_s3:int64)) + &(val (mullo_s3:int64)) = &xr * &yr ==> &xr * &yr = &(val (mullo_s3:int64)) + &2 pow 64 * &(val (mulhi_s3:int64))`) THEN ASM_REWRITE_TAC[];
         ALL_TAC ] THEN
      MATCH_MP_TAC int_from_diff THEN SUBGOAL_THEN `&(val (read X6 s1)) + &2 pow 64 * &(val (read X7 s1)) + &2 pow 128 * &(val (read X8 s1)) = &2 pow 64 * &h0 + &l0 + &(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + &(nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s1)))` ASSUME_TAC THENL
       [ REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
         SUBGOAL_THEN `2 EXP (2 * 64) = 2 EXP 128` (fun th -> REWRITE_TAC[SYM th]) THENL [CONV_TAC NUM_REDUCE_CONV; ASM_REWRITE_TAC[]];
         ALL_TAC ] THEN
      SUBGOAL_THEN `&(val (read X6 s4)) = &(val (read X6 s1))` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
      SUBGOAL_THEN `&(val (read X7 s5)) = &(val (read X7 s1))` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
      SUBGOAL_THEN `&(val (read X8 s6)) = &(val (read X8 s1))` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
      MATCH_MP_TAC final_arith THEN MAP_EVERY EXISTS_TAC [`val (read X6 s4)`; `val (read X7 s5)`; `val (read X8 s6)`; `val (read X6 s1)`; `val (read X7 s1)`; `val (read X8 s1)`; `bitval (read CF s5)`; `bitval (read CF s6)`] THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[])
    ]
  ]
]); MATCH_MP_TAC(ARITH_RULE `(b:num) + 1 <= c ==> b <= c`) THEN ASM_REWRITE_TAC[]; (SUBGOAL_THEN `i' + 1 <= MIN (i + 1) m` ASSUME_TAC THENL
           [ MATCH_MP_TAC(ARITH_RULE `(b:num) < MIN (i + 1) m - ((i + 1) - n) ==> b + 1 <= MIN (i + 1) m`) THEN ASM_REWRITE_TAC[]; ALL_TAC ]) THEN
         (SUBGOAL_THEN `8 * (MIN (i + 1) m - i') = 8 * (MIN (i + 1) m - (i' + 1)) + 8` (fun th -> REWRITE_TAC[th]) THENL
           [ MATCH_MP_TAC(ARITH_RULE `(b:num) + 1 <= c ==> 8 * (c - b) = 8 * (c - (b + 1)) + 8`) THEN ASM_REWRITE_TAC[]; ALL_TAC ]) THEN
         REWRITE_TAC[WORD_ADD_ASSOC; GSYM WORD_ADD] THEN CONV_TAC WORD_RULE; CONV_TAC WORD_RULE; (SUBGOAL_THEN `i' + 1 < 2 EXP 64` ASSUME_TAC THENL
           [ MATCH_MP_TAC(ARITH_RULE `(b:num) + 1 <= MIN (i + 1) m - ((i + 1) - n) /\ (MIN (i + 1) m - ((i + 1) - n)) <= m /\ m < 2 EXP 64 ==> b + 1 < 2 EXP 64`) THEN CONJ_TAC THENL [ASM_REWRITE_TAC[]; CONJ_TAC THENL [ARITH_TAC; ASM_REWRITE_TAC[]]]; ALL_TAC ]) THEN
         SUBGOAL_THEN `(i' + 1) MOD 2 EXP dimindex (:64) = i' + 1` SUBST1_TAC THENL
           [ REWRITE_TAC[DIMINDEX_64] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ARITH_TAC ]); TRY ((* premise identity: region=inner-back rule=Preservation component=counter transition=back-edge *) (* (3.3) inner back edge: the decoded b.ne is taken while the counter is positive *) X_GEN_TAC `i':num` THEN STRIP_TAC THEN VAL_INT64_TAC `i':num` THEN ARM_SIM_TAC BIGNUM_MADD_EXEC (1--1) THEN ASM_REWRITE_TAC[]); TRY ((* premise identity: region=inner-exit rule=Exit component=store-frame transition=store *) (* (3.4a) inner exit store isolation (T11.32.6): the stored sub-block is contained in the destination array, so the array's non-overlap transfers to it.  These facts are established unconditionally before the simulation attempt, so an unchanged residual still records that the containment itself succeeded; it is not hidden behind a single `TRY` around the whole exit. *) SUBGOAL_THEN `contained ((word_add (word z) (word (8 * i))):int64,8) ((word z):int64,8 * p)` ASSUME_TAC THENL [ MATCH_MP_TAC REGION_SUBBLOCK_CONTAINED THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `ALL (nonoverlapping ((word_add (word z) (word (8 * i))):int64,8)) [(word pc):int64,148; (word x):int64,8 * m; (word y):int64,8 * n]` (STRIP_ASSUME_TAC o REWRITE_RULE[ALL]) THENL [ MATCH_MP_TAC SUBBLOCK_NONOVERLAPPING THEN MAP_EVERY EXISTS_TAC [`(word z):int64`; `8 * p:num`] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN  ALL_TAC) THEN TRY ((* premise identity: region=inner-exit rule=Exit component=simulation transition=store *) (* (3.4b) inner exit simulation (non-discarding): the decoded b.ne is not taken and the low limb is stored; the carried relation must become the outer invariant at i+1.  `ARM_VSTEPS_TAC` keeps the pre-store arithmetic in scope so the conservation step can use it (T11.34.1).  The store is step 2, so the stepper is split after step 1 and the pre-store remainder `R` is ghosted there.  The pre-canon rewrite is the same one `ARM_SIM_TAC` performs, so the `bignum` register reads and byte regions are in the shape the lemmas match. *) REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X7`; `X8`] (1--1) THEN TRY (ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) (s1:armstate)))`) THEN  ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X7`; `X8`] (2--5) THEN (* premise identity: region=inner-exit rule=Exit component=stability transition=store *) SUBGOAL_THEN `read X7 s2 = read X7 s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `read X8 s3 = read X8 s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[]) THEN TRY ((* premise identity: region=inner-exit rule=Exit component=carriers transition=store *) (* XCII.178: the exit is generated from the derived decomposition (T11.34.1). Derived relations: (1)*[pre-store partition: Z_k = B^k*z_k + R] ((1), definitional) + (1)*[pre-store decode: Z_k = Σ B^j*z_j] ((1), definitional) + (1)*[A = C_k + z_k + P_k] ((2), decoded) + (-1)*[decoded per-pass step] ((3), decoded) + (1)*[store-frame partition: Z_{k+1} = B^k*z'_k + R] ((4), kernel-lemma) + (1)*[post-store decode: Z_{k+1} = Σ B^j*z'_j] ((4), definitional) + (1)*[partial-sum extension: S_{k+1} = S_k + B^k*P_k] ((5), kernel-lemma). NESTED_CONSERVATION uses the derived coefficients B = 2 EXP 64 and B^i = 2 EXP (64 * i). *) CONJ_TAC THENL [ REWRITE_TAC[WORD_ADD]; SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s5 = 2 EXP (64 * i) * val (read X6 s1) + Rghost` (fun th -> ONCE_REWRITE_TAC[th]) THENL [ (* relation (4) coefficient 1 [kernel-lemma] store-frame partition: Z_{k+1} = B^k*z'_k + R *) MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME THEN (* relation (1) coefficient 1 [definitional] pre-store partition: Z_k = B^k*z_k + R expansion: Σ_{j<P} B^j·x1[j] = B^x9·x1[x9] + Σ_{j<P, j≠x9} B^j·x1[j]  (unfold WeightedPartialSum: nsum over {j | j < P} of 2 EXP (64*j)·x1[j], split at j = x9) *) REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE] THEN ASM_REWRITE_TAC[] THEN TRY ((fun gl -> let v = fst (dest_exists (snd gl)) in EXISTS_TAC (mk_var ("s1", type_of v)) gl) THEN REPEAT CONJ_TAC THENL [ TRY (MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s1):int64` VAL_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (ISPEC `(read X6 s1):int64` WORD_VAL))); TRY (X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL [ EVERY_ASSUM (fun th -> try let th1 = REWRITE_RULE[ALL; NONOVERLAPPING_CLAUSES] th in MAP_EVERY (fun q -> try MP_TAC (MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ] NONOVERLAPPING_IMP_SMALL_2) q) with _ -> ALL_TAC) (CONJUNCTS th1) with _ -> ALL_TAC) THEN UNDISCH_TAC `i < p` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `!jj:num. jj < p /\ ~(jj = i) ==> nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * jj))):int64,8)` ASSUME_TAC THENL [ MATCH_MP_TAC WITHIN_ARRAY_POINTWISE THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `nonoverlapping ((word_add (word z) (word (8 * i))):int64,8) ((word_add (word z) (word (8 * j))):int64,8)` ASSUME_TAC THENL [ FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN RULE_ASSUM_TAC (fun th -> try let l,r = dest_eq (concl th) in if is_var r && fst (dest_var r) <> "s1" && is_const (fst (strip_comb l)) && fst (dest_const (fst (strip_comb l))) = "write" then SYM th else th with _ -> th) THEN ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC); TRY ((fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let tb = `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let sv = find (fun v -> fst (dest_var v) = "s1") (frees w) in let ty = type_of sv in let fix t = match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t in let tm' = fix tm in let tb' = fix tb in (MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm' THEN CONJ_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tb' THEN CONJ_TAC THENL [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[]; BETA_TAC THEN REWRITE_TAC[] ]; ASM_REWRITE_TAC[] ]) (asl,w))) ]); (* relation (2) coefficient 1 [decoded] A = C_k + z_k + P_k *) ASM_REWRITE_TAC[] THEN (* relation (3) coefficient -1 [decoded] decoded per-pass step *) ASM_REWRITE_TAC[] THEN (* relation (5) coefficient 1 [kernel-lemma] partial-sum extension: S_{k+1} = S_k + B^k*P_k *) REWRITE_TAC[GSYM ADD1; NSUM_APPEND_ONE] THEN REWRITE_TAC[EXP_MULT; SUB_0; GSYM ADD_ASSOC] THEN (* carrier construction: discovered via D_T I = W*(pass) *) (* carrier construction: P1=template (pointwise premise; not covered by the conservation certificate) *) TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION) THEN MAP_EVERY EXISTS_TAC [`2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1)`; `2 EXP 64 * h0 + l0`; `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)`] THEN REPEAT CONJ_TAC THENL [ TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES] THEN ASM_REWRITE_TAC[ADD_ASSOC] THEN SUBGOAL_THEN `read X7 s0 = read X7 s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `read X8 s0 = read X8 s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `2 EXP 64 * (2 EXP 64 * val (read X8 s0) + val (read X7 s0)) + val (read X6 s1) = val (read X6 s1) + 2 EXP 64 * val (read X7 s1) + 2 EXP (2 * 64) * val (read X8 s1)` ASSUME_TAC THENL [ REWRITE_TAC[ASSUME `read X7 s0 = read X7 s1`; ASSUME `read X8 s0 = read X8 s1`; GSYM EXP_ADD; ARITH_RULE `2 * 64 = 64 + 64`; LEFT_ADD_DISTRIB; GSYM MULT_ASSOC] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s5)) = nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s1))` ASSUME_TAC THENL [ MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `k1:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN SUBGOAL_THEN `(i + 1) - n + k1 < m` ASSUME_TAC THENL [ SUBGOAL_THEN `MIN (i + 1) m <= m` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `(i + 1) - n + k1 < MIN (i + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `k1 < MIN (i + 1) m - ((i + 1) - n)` THEN ARITH_TAC; ALL_TAC ] THEN UNDISCH_TAC `(i + 1) - n + k1 < MIN (i + 1) m` THEN UNDISCH_TAC `MIN (i + 1) m <= m` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `i - ((i + 1) - n + k1) < n` ASSUME_TAC THENL [ SUBGOAL_THEN `MIN (i + 1) m <= (i + 1)` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `(i + 1) - n + k1 < MIN (i + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `k1 < MIN (i + 1) m - ((i + 1) - n)` THEN ARITH_TAC; ALL_TAC ] THEN UNDISCH_TAC `(i + 1) - n + k1 < MIN (i + 1) m` THEN UNDISCH_TAC `MIN (i + 1) m <= (i + 1)` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s5) = val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s1)` ASSUME_TAC THENL [ SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s5) = bigdigit (bignum_from_memory (word x,m) s5) ((i + 1) - n + k1)` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s1) = bigdigit (bignum_from_memory (word x,m) s1) ((i + 1) - n + k1)` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `bignum_from_memory (word x,m) s5 = bignum_from_memory (word x,m) s1` ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s5) = val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s1)` ASSUME_TAC THENL [ SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s5) = bigdigit (bignum_from_memory (word y,n) s5) (i - ((i + 1) - n + k1))` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s1) = bigdigit (bignum_from_memory (word y,n) s1) (i - ((i + 1) - n + k1))` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `bignum_from_memory (word y,n) s5 = bignum_from_memory (word y,n) s1` ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN ASM_REWRITE_TAC[ADD_ASSOC]); ASM_REWRITE_TAC[ADD_ASSOC]; TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES] THEN ASM_REWRITE_TAC[ADD_ASSOC] THEN SUBGOAL_THEN `bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost` ASSUME_TAC THENL [ (fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let tb = `(\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1)) i + nsum ({j:num | j < p} DELETE i) (\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))` in let sv = find (fun v -> fst (dest_var v) = "s1") (frees w) in let ty = type_of sv in let fix t = match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t in let tm' = fix tm in let tb' = fix tb in (MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm' THEN CONJ_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tb' THEN CONJ_TAC THENL [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[]; BETA_TAC THEN REWRITE_TAC[] ]; ASM_REWRITE_TAC[] ]) (asl,w)) ; ALL_TAC ] THEN SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost` ASSUME_TAC THENL [ REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN REWRITE_TAC[GSYM EXP_MULT] THEN SUBGOAL_THEN `nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s5))) = nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s1)))` ASSUME_TAC THENL [ MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `x9:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN AP_TERM_TAC THEN MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `k1:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN SUBGOAL_THEN `(x9 + 1) - n + k1 < m` ASSUME_TAC THENL [ SUBGOAL_THEN `MIN (x9 + 1) m <= m` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `(x9 + 1) - n + k1 < MIN (x9 + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `k1 < MIN (x9 + 1) m - ((x9 + 1) - n)` THEN ARITH_TAC; ALL_TAC ] THEN UNDISCH_TAC `(x9 + 1) - n + k1 < MIN (x9 + 1) m` THEN UNDISCH_TAC `MIN (x9 + 1) m <= m` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `x9 - ((x9 + 1) - n + k1) < n` ASSUME_TAC THENL [ SUBGOAL_THEN `MIN (x9 + 1) m <= (x9 + 1)` ASSUME_TAC THENL [ REWRITE_TAC[MIN] THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `(x9 + 1) - n + k1 < MIN (x9 + 1) m` ASSUME_TAC THENL [ UNDISCH_TAC `k1 < MIN (x9 + 1) m - ((x9 + 1) - n)` THEN ARITH_TAC; ALL_TAC ] THEN UNDISCH_TAC `(x9 + 1) - n + k1 < MIN (x9 + 1) m` THEN UNDISCH_TAC `MIN (x9 + 1) m <= (x9 + 1)` THEN ARITH_TAC; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s5) = val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s1)` ASSUME_TAC THENL [ SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s5) = bigdigit (bignum_from_memory (word x,m) s5) ((x9 + 1) - n + k1)` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s1) = bigdigit (bignum_from_memory (word x,m) s1) ((x9 + 1) - n + k1)` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `bignum_from_memory (word x,m) s5 = bignum_from_memory (word x,m) s1` ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s5) = val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s1)` ASSUME_TAC THENL [ SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s5) = bigdigit (bignum_from_memory (word y,n) s5) (x9 - ((x9 + 1) - n + k1))` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s1) = bigdigit (bignum_from_memory (word y,n) s1) (x9 - ((x9 + 1) - n + k1))` ASSUME_TAC THENL [ REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `bignum_from_memory (word y,n) s5 = bignum_from_memory (word y,n) s1` ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN SUBGOAL_THEN `(2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s1)))` ASSUME_TAC THENL [ SUBGOAL_THEN `2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + (2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost) = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s1)))` ASSUME_TAC THENL [ MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + read (memory :> bytes (word z,8 * p)) s1` THEN CONJ_TAC THENL [ REWRITE_TAC[ADD_ASSOC; ASSUME `read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost`]; FIRST_X_ASSUM MATCH_ACCEPT_TAC ]; ALL_TAC ] THEN UNDISCH_TAC `2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + (2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost) = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s1)))` THEN REWRITE_TAC[ADD_ASSOC] THEN DISCH_TAC THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN ASM_REWRITE_TAC[]) ]) ] ] THEN ALL_TAC) ] ]); X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN ARM_SIM_TAC BIGNUM_MADD_EXEC (1--2) THEN ASM_REWRITE_TAC[]; (* TEKMERION_MADD_STITCH *)
GHOST_INTRO_TAC `cout:int64` `read X6` THEN ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN (* XCII.180: the exit consumes the discovered invariant I = Z + W*C - S, W = 2 EXP (64 * val X9), C = val X6 + B*val X7; the ghost steps W' = B*W, so D_T I = W*(per-pass) = 0.  T11.39.7 obligations follow: init, back edge, exactness, exit. *)
SUBGOAL_THEN `2 EXP (64 * 0) = 1` ASSUME_TAC THENL
[ (TRY (REWRITE_TAC[EXP; MULT_CLAUSES]) THEN ALL_TAC) ;
SUBGOAL_THEN `!v:num. 2 EXP (64 * (v + 1)) = 2 EXP 64 * 2 EXP (64 * v)` ASSUME_TAC THENL
[ (TRY (GEN_TAC THEN SUBGOAL_THEN `64 * (v + 1) = 64 * v + 64` SUBST1_TAC THENL [ARITH_TAC; REWRITE_TAC[EXP_ADD; MULT_AC]]) THEN ALL_TAC) ;
SUBGOAL_THEN `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128` ASSUME_TAC THENL
[ (TRY (SUBGOAL_THEN `!a:num b:num. a < 2 EXP 64 /\ b < 2 EXP 64 ==> a + 2 EXP 64 * b < 2 EXP 128` ASSUME_TAC THENL [ ARITH_TAC ; SUBGOAL_THEN `val (read X6 s3) < 2 EXP 64` ASSUME_TAC THENL [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s3):int64` VAL_BOUND)); ALL_TAC ] THEN SUBGOAL_THEN `val (read X7 s3) < 2 EXP 64` ASSUME_TAC THENL [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X7 s3):int64` VAL_BOUND)); ALL_TAC ] THEN FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[] ]) THEN ALL_TAC) ;
SUBGOAL_THEN `2 EXP (64 * val (read X9 s3)) * (2 EXP 64*val (read X7 s3) + val (read X6 s3)) + bignum_from_memory(word z,p) s3 = c + nsum {x9 | x9 < val (read X9 s3)} (\x9. 2 EXP (64 * x9) * nsum {k | k < (MIN (x9 + 1) m) - ((x9 + 1) - n)} (\k. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((x9 + 1) - n) + k)))))) s3) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((x9 - (((x9 + 1) - n) + k))))))) s3))))` ASSUME_TAC THENL
[ (TRY (REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]) THEN ALL_TAC) ;
(let dA_def : term = `dA = \u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * u)))) (s3:armstate))` in
let dB_def : term = `dB = \u:num. val (read (memory :> bytes64 (word_add (word y) (word (8 * u)))) (s3:armstate))` in
let s_named : term = `nsum {x9 | x9 < p} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. dA ((x9 + 1) - n + k1) * dB (x9 - ((x9 + 1) - n + k1))))` in
let t_rhs : term = `nsum {i,j | i < m /\ j < n /\ i + j < p} (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))` in
let d_rhs : term = `nsum {k | k < p} (\k. 2 EXP (64 * k) * nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))` in
let s_inline : term = `nsum {x9 | x9 < p} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s3) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s3)))` in
let eqA : term = `(\u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * u)))) (s3:armstate))) = dA` in
let eqB : term = `(\u:num. val (read (memory :> bytes64 (word_add (word y) (word (8 * u)))) (s3:armstate))) = dB` in
let sA : term = `nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i)` in
let sB : term = `nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j)` in
let bridge_lhs : term = vsubst [d_rhs, `dr:num`] `(dr + c) MOD (2 EXP (64 * p))` in
let bridge_tm : term = mk_eq (bridge_lhs, `lowdigits (a * b + c) p`) in
ABBREV_TAC dA_def THEN ABBREV_TAC dB_def THEN
SUBGOAL_THEN (mk_eq (s_inline, s_named)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [REWRITE_TAC[GSYM (ASSUME eqA); GSYM (ASSUME eqB); BETA_THM]; ALL_TAC] THEN
SUBGOAL_THEN (mk_eq (s_named, t_rhs)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [REWRITE_TAC[REINDEX]; ALL_TAC] THEN
SUBGOAL_THEN (mk_eq (t_rhs, d_rhs)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
 [REWRITE_TAC[GSYM DIAG_TRUNC]; ALL_TAC] THEN
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s3:armstate) < 2 EXP (64 * p)` ASSUME_TAC THENL
 [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`p:num`; `word z:int64`; `s3:armstate`] BIGNUM_FROM_MEMORY_BOUND); ALL_TAC] THEN
SUBGOAL_THEN (mk_eq (sA, `a:num`)) ASSUME_TAC THENL
 [MATCH_MP_TAC (ISPECL [`word x:int64`; `dA:num->num`; `m:num`; `a:num`; `s3:armstate`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
SUBGOAL_THEN (mk_eq (sB, `b:num`)) ASSUME_TAC THENL
 [MATCH_MP_TAC (ISPECL [`word y:int64`; `dB:num->num`; `n:num`; `b:num`; `s3:armstate`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
SUBGOAL_THEN bridge_tm ASSUME_TAC THENL
 [REWRITE_TAC[BRIDGE_POS] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
CONJ_TAC THENL
 [MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC bridge_lhs THEN CONJ_TAC THENL
   [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `c:num`; d_rhs; `2 EXP 64 * val (read X7 s3) + val (cout:int64):num`; `read (memory :> bytes (word z,8 * p)) (s3:armstate):num`] CONJ1) THEN ASM_REWRITE_TAC[];
    ASM_REWRITE_TAC[]];
  DISCH_TAC THEN
  SUBGOAL_THEN `a < 2 EXP (64 * m)` ASSUME_TAC THENL
   [SUBGOAL_THEN `a = read (memory :> bytes (word x,8 * m)) (s3:armstate)` (fun th -> REWRITE_TAC[th]) THENL
     [ASM_REWRITE_TAC[]; REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`m:num`; `word x:int64`; `s3:armstate`] BIGNUM_FROM_MEMORY_BOUND)];
    ALL_TAC] THEN
  SUBGOAL_THEN `b < 2 EXP (64 * n)` ASSUME_TAC THENL
   [SUBGOAL_THEN `b = read (memory :> bytes (word y,8 * n)) (s3:armstate)` (fun th -> REWRITE_TAC[th]) THENL
     [ASM_REWRITE_TAC[]; REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`n:num`; `word y:int64`; `s3:armstate`] BIGNUM_FROM_MEMORY_BOUND)];
    ALL_TAC] THEN
  SUBGOAL_THEN `a * b < 2 EXP (64 * p)` ASSUME_TAC THENL
   [MATCH_MP_TAC (ISPECL [`a:num`; `b:num`; `m:num`; `n:num`; `p:num`] PROD_BOUND) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN (mk_eq (d_rhs, `a * b:num`)) ASSUME_TAC THENL
   [MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC t_rhs THEN CONJ_TAC THENL
     [REWRITE_TAC[DIAG_TRUNC];
      MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `nsum {i,j | i < m /\ j < n} (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))` THEN CONJ_TAC THENL
       [MATCH_MP_TAC TRUNCEQ THEN ASM_REWRITE_TAC[];
        SUBGOAL_THEN `a * b = nsum {i,j | i < m /\ j < n} (\(i,j). 2 EXP (64 * (i + j)) * (dA i * dB j))` ASSUME_TAC THENL
         [MATCH_MP_TAC BIGPROD THEN ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]]];
    ALL_TAC] THEN
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s3:armstate) = (a * b + c) MOD (2 EXP (64 * p))` ASSUME_TAC THENL
   [MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC bridge_lhs THEN CONJ_TAC THENL
     [MATCH_MP_TAC (ISPECL [`2 EXP (64 * p):num`; `c:num`; d_rhs; `2 EXP 64 * val (read X7 s3) + val (cout:int64):num`; `read (memory :> bytes (word z,8 * p)) (s3:armstate):num`] CONJ1) THEN ASM_REWRITE_TAC[];
      ASM_REWRITE_TAC[lowdigits]];
    ALL_TAC] THEN
  SUBGOAL_THEN `0 < p` ASSUME_TAC THENL
   [SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; UNDISCH_TAC `~(p = 0)` THEN ARITH_TAC]; ALL_TAC] THEN
  MATCH_MP_TAC (ISPECL [`p:num`; `a:num`; `b:num`; `c:num`; d_rhs; `read (memory :> bytes (word z,8 * p)) (s3:armstate):num`; `val (read X7 s3):num`; `val (cout:int64):num`] EXIT_CARRY_S) THEN ASM_REWRITE_TAC[]]) ] ] ] ] ] ]) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_MADD_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
