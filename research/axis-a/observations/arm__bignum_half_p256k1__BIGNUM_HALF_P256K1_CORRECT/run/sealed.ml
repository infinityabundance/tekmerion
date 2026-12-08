open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_half_p256k1_mc = define_from_elf "bignum_half_p256k1_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/secp256k1/bignum_half_p256k1.o";;
let BIGNUM_HALF_P256K1_EXEC = ARM_MK_EXEC_RULE bignum_half_p256k1_mc;;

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
        nonoverlapping (word pc,0x48) (z,8 * 4)
        ==> ensures arm
             (\s. aligned_bytes_loaded s (word pc) bignum_half_p256k1_mc /\
                  read PC s = word pc /\
                  C_ARGUMENTS [z; x] s /\
                  bignum_from_memory (x,4) s = n)
             (\s. read PC s = word (pc + 0x44) /\
                  (n < p_256k1
                   ==> bignum_from_memory (z,4) s =
                       (inverse_mod p_256k1 2 * n) MOD p_256k1))
            (MAYCHANGE [PC; X2; X3; X4; X5; X6] ,,
             MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
             MAYCHANGE [memory :> bignum(z,4)])`;;
g capture_goal;;
(try e (
(
(* ========================================================================= *)
(* Reading and writing DIMACS ".cnf" files and converting to and from HOL.   *)
(*                                                                           *)
(* This does not rigorously enforce many of the syntactic restrictions and   *)
(* in particular it completely ignores the "p" line (or many "p" lines)      *)
(* specifying the number of variables and clauses. It also doesn't do any    *)
(* analysis of the clauses to rule out tautologies etc.                      *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* Equivalents of "conjuncts" and "length o conjuncts" but tail recursive.   *)
(* ------------------------------------------------------------------------- *)

let list_conjuncts =
  let rec aux acc tm =
    match tm with
      Comb(Comb(Const("/\\",_),l),t) -> aux (l::acc) t
    | _ -> tm::acc in
  fun tm -> rev(aux [] tm)
in
let rec count_conjuncts n tm =
  match tm with
    Comb(Comb(Const("/\\",_),_),t) -> count_conjuncts (n+1) t
  | _ -> n
in
(* ------------------------------------------------------------------------- *)
(* Parsing and processing.                                                   *)
(* ------------------------------------------------------------------------- *)

let stripcomments s =
  match String.index_opt s 'c' with
    Some i -> String.sub s 0 i
  | None -> s
in
let process_lines f p fname =
  let fd =
    try open_in fname
    with Sys_error _ -> failwith("read_dimacs: can't open "^fname) in
  let rec suck_lines acc =
    let l = try [input_line fd] with End_of_file -> [] in
    if l = [] then rev_itlist (@) acc [] else
    let y = f(hd l) in
    suck_lines (if p y then y::acc else acc) in
  let data = suck_lines [] in
  (close_in fd; data)
in
let rec parse_clauses acc cur l =
  match l with
    ""::t -> parse_clauses  acc cur t
  | "0"::t -> parse_clauses (rev cur::acc) [] t
  | n::t -> parse_clauses acc (int_of_string n::cur) t
  | [] -> rev acc
in
(* ------------------------------------------------------------------------- *)
(* Reading and writing betweeen DIMACS file and int list list in OCaml       *)
(* ------------------------------------------------------------------------- *)

let read_dimacs fname =
  let l = process_lines
           (String.split_on_char ' ' o
            String.map (function '\t' -> ' ' | c -> c) o stripcomments)
           (function "p"::_ -> false | _ -> true) fname in
  parse_clauses [] [] l
in
let write_dimacs =
  let string_of_clause cl =
    itlist (fun t s -> string_of_int t ^ " " ^ s) cl "0\n" in
  fun fname cls ->
    let fd =
      try open_out fname
      with Sys_error _ -> failwith("write_dimacs: can't open "^fname) in
    let n = rev_itlist (rev_itlist (max o abs)) cls 0
    and m = rev_itlist (fun _ n -> n + 1) cls 0 in
    (output_string fd ("p cnf "^string_of_int n^" "^string_of_int m^"\n");
     do_list (output_string fd o string_of_clause) cls;
     close_out fd)
in
(* ------------------------------------------------------------------------- *)
(* Translation between HOL terms and int list list, with variable mappings.  *)
(* ------------------------------------------------------------------------- *)

let clauses_of_term vmap tm =
  let cnf_of_literal t =
    match t with
      Comb(Const("~",_),s) -> -(vmap s)
    | _ -> vmap t in
  map (map cnf_of_literal o disjuncts) (list_conjuncts tm)
in
let term_of_literal amap n =
   if n < 0 then mk_neg(amap (-n)) else amap n
in
let term_of_clause =
  let false_tm = `F` in
  fun amap ->
    let rec aux tm l =
      match l with
        h::t -> aux (mk_disj(term_of_literal amap h,tm)) t
      | [] -> tm in
    fun l ->
      match rev l with
        [] -> false_tm
      | h::t -> aux (term_of_literal amap h) t
in
let term_of_clauses =
  let true_tm = `T` in
  fun amap ->
    let rec aux tm l =
      match l with
        h::t -> aux (mk_conj(term_of_clause amap h,tm)) t
      | [] -> tm in
    fun l ->
      match rev l with
        [] -> true_tm
      | h::t -> aux (term_of_clause amap h) t
in
(* ------------------------------------------------------------------------- *)
(* Composite function not directly creating the int list list and picking a  *)
(* default numbering of the atoms from the call to "atoms".                  *)
(* ------------------------------------------------------------------------- *)

let dimacs_of_hol fname tm =
  let m = count_conjuncts 1 tm in
  let ats = atoms tm in
  let n = length ats in
  let _,vmap =
    rev_itlist (fun a (n,f) -> (n+1,(a |-> n) f)) ats (1,undefined) in
  let cnf_of_literal t =
    match t with
      Comb(Const("~",_),s) -> -(apply vmap s)
    | _ -> apply vmap t in
  let string_of_clause cl =
   itlist (fun t s -> string_of_int(cnf_of_literal t) ^ " " ^ s)
          (disjuncts cl) "0\n" in
  let fd =
    try open_out fname
    with Sys_error _ -> failwith("dimacs_of_hol: can't open "^fname) in
  (output_string fd ("p cnf "^string_of_int n^" "^string_of_int m^"\n");
   do_list (output_string fd o string_of_clause) (list_conjuncts tm);
   close_out fd)
in
(* ========================================================================= *)
(* Tools to put formulas in definitional (Tseitin) CNF form for SAT solvers. *)
(* The temporary variables are implicit for actual proof reconstruction; all *)
(* steps simply use the corresponding expansion directly.                    *)
(* ========================================================================= *)

let exploit_conjunctive_structure = ref true
in
(* ------------------------------------------------------------------------- *)
(* Split up a theorem according to conjuncts, in a general sense.            *)
(* ------------------------------------------------------------------------- *)

let GCONJUNCTS =
  let [pth_ni1; pth_ni2; pth_no1; pth_no2; pth_an1; pth_an2; pth_nn] =
    (map UNDISCH_ALL o CONJUNCTS o TAUT)
    `(~(p ==> q) ==> p) /\
     (~(p ==> q) ==> ~q) /\
     (~(p \/ q) ==> ~p) /\
     (~(p \/ q) ==> ~q) /\
     (p /\ q ==> p) /\
     (p /\ q ==> q) /\
     (~ ~p ==> p)` in
  let p_tm = concl pth_an1 and q_tm = concl pth_an2 in
  let rec GCONJUNCTS th acc =
    match (concl th) with
      Comb(Const("~",_),Comb(Comb(Const("==>",_),p),q)) ->
       GCONJUNCTS (PROVE_HYP th (INST [p,p_tm; q,q_tm] pth_ni1))
                  (GCONJUNCTS (PROVE_HYP th (INST [p,p_tm; q,q_tm] pth_ni2))
                              acc)
    | Comb(Const("~",_),Comb(Comb(Const("\\/",_),p),q)) ->
       GCONJUNCTS (PROVE_HYP th (INST [p,p_tm; q,q_tm] pth_no1))
                  (GCONJUNCTS (PROVE_HYP th (INST [p,p_tm; q,q_tm] pth_no2))
                              acc)
    | Comb(Comb(Const("/\\",_),p),q) ->
       GCONJUNCTS (PROVE_HYP th (INST [p,p_tm; q,q_tm] pth_an1))
                  (GCONJUNCTS (PROVE_HYP th (INST [p,p_tm; q,q_tm] pth_an2))
                              acc)
    | Comb(Const("~",_),Comb(Const("~",_),p)) ->
          GCONJUNCTS (PROVE_HYP th (INST [p,p_tm] pth_nn)) acc
    | _ -> th::acc in
  fun th -> GCONJUNCTS th []
in
(* ------------------------------------------------------------------------- *)
(* Generate fresh variable names (could just use genvars).                   *)
(* ------------------------------------------------------------------------- *)

let propvar i = mk_var("x"^string_of_int i,bool_ty)
in
(* ------------------------------------------------------------------------- *)
(* Set up the basic definitional arrangement.                                *)
(* ------------------------------------------------------------------------- *)

let rec localdefs tm (n,defs,lfn) =
  if is_neg tm then
    let n1,v1,defs1,lfn1 = localdefs (rand tm) (n,defs,lfn) in
    let tm' = mk_neg v1 in
    try (n1,apply defs1 tm',defs1,lfn1) with Failure _ ->
    let n2 = n1 + 1 in
    let v2 = propvar n2 in
    n2,v2,(tm' |-> v2) defs1,(v2 |-> tm) lfn1
  else if is_conj tm || is_disj tm || is_imp tm || is_iff tm then
    let n1,v1,defs1,lfn1 = localdefs (lhand tm) (n,defs,lfn) in
    let n2,v2,defs2,lfn2 = localdefs (rand tm) (n1,defs1,lfn1) in
    let tm' = mk_comb(mk_comb(rator(rator tm),v1),v2) in
    try (n2,apply defs2 tm',defs2,lfn2) with Failure _ ->
    let n3 = n2 + 1 in
    let v3 = propvar n3 in
    n3,v3,(tm' |-> v3) defs2,(v3 |-> tm) lfn2
  else try (n,apply defs tm,defs,lfn) with Failure _ ->
       let n1 = n + 1 in
       let v1 = propvar n1 in
       n1,v1,(tm |-> v1) defs,(v1 |-> tm) lfn
in
(* ------------------------------------------------------------------------- *)
(* Just translate to fresh variables, but otherwise leave unchanged.         *)
(* ------------------------------------------------------------------------- *)

let rec transvar (n,tm,vdefs,lfn) =
  if is_neg tm then
    let n1,tm1,vdefs1,lfn1 = transvar (n,rand tm,vdefs,lfn) in
    n1,mk_comb(rator tm,tm1),vdefs1,lfn1
  else if is_conj tm || is_disj tm || is_imp tm || is_iff tm then
    let n1,tm1,vdefs1,lfn1 = transvar (n,lhand tm,vdefs,lfn) in
    let n2,tm2,vdefs2,lfn2 = transvar (n1,rand tm,vdefs1,lfn1) in
    n2,mk_comb(mk_comb(rator(rator tm),tm1),tm2),vdefs2,lfn2
  else try n,apply vdefs tm,vdefs,lfn with Failure _ ->
       let n1 = n + 1 in
       let v1 = propvar n1 in
       n1,v1,(tm |-> v1) vdefs,(v1 |-> tm) lfn
in
(* ------------------------------------------------------------------------- *)
(* Determine if a term is (strictly) clausal, i.e. is a conjunction of       *)
(* disjunctions of literals, all of which are right-associated.              *)
(* ------------------------------------------------------------------------- *)

let is_atom tm =
  match tm with
    Comb(Comb(Const("/\\",_),l),r)
  | Comb(Comb(Const("\\/",_),l),r)
  | Comb(Comb(Const("==>",_),l),r)
  | Comb(Comb(Const("=",Tyapp("fun",[Tyapp("bool",[]);_])),l),r)
        -> false
  | Comb(Const("~",_),l) -> false
  | _ -> true
in
let is_literal tm =
  match tm with
    Comb(Const("~",_),t) -> is_atom t
  | _ -> is_atom tm
in
let rec is_clausal tm =
  match tm with
    Comb(Comb(Const("\\/",_),l),r) -> is_literal l && is_clausal r
  | _ -> is_literal tm
in
let rec is_strictcnf tm =
  match tm with
    Comb(Comb(Const("/\\",_),l),r) -> is_clausal l && is_strictcnf r
  | _ -> is_clausal tm
in
(* ------------------------------------------------------------------------- *)
(* Now do the definitional arrangement but not wastefully at the top.        *)
(* ------------------------------------------------------------------------- *)

let definitionalize =
  let transform_imp =
    let pth = TAUT `(p ==> q) <=> ~p \/ q` in
    let ptm = rand(concl pth) in
    let p_tm = rand(lhand ptm) and q_tm = rand ptm in
    fun th -> let ip,q = dest_comb(concl th) in
              let p = rand ip in
              EQ_MP (INST [p,p_tm; q,q_tm] pth) th
  and transform_iff_1 =
    let pth = UNDISCH(TAUT `(p <=> q) ==> (p \/ ~q)`) in
    let ptm = concl pth in
    let p_tm = lhand ptm and q_tm = rand(rand ptm) in
    fun th -> let ip,q = dest_comb(concl th) in
              let p = rand ip in
              PROVE_HYP th (INST [p,p_tm; q,q_tm] pth)
  and transform_iff_2 =
    let pth = UNDISCH(TAUT `(p <=> q) ==> (~p \/ q)`) in
    let ptm = concl pth in
    let p_tm = rand(lhand ptm) and q_tm = rand ptm in
    fun th -> let ip,q = dest_comb(concl th) in
              let p = rand ip in
              PROVE_HYP th (INST [p,p_tm; q,q_tm] pth) in
  let definitionalize th (n,tops,defs,lfn) =
    let t = concl th in
    if is_clausal t then
      let n',v,defs',lfn' = transvar (n,t,defs,lfn) in
      (n',(v,th)::tops,defs',lfn')
    else if is_neg t then
       let n1,v1,defs1,lfn1 = localdefs (rand t) (n,defs,lfn) in
       (n1,(mk_neg v1,th)::tops,defs1,lfn1)
    else if is_disj t then
      let n1,v1,defs1,lfn1 = localdefs (lhand t) (n,defs,lfn) in
      let n2,v2,defs2,lfn2 = localdefs (rand t) (n1,defs1,lfn1) in
      (n2,(mk_disj(v1,v2),th)::tops,defs2,lfn2)
    else if is_imp t then
      let n1,v1,defs1,lfn1 = localdefs (lhand t) (n,defs,lfn) in
      let n2,v2,defs2,lfn2 = localdefs (rand t) (n1,defs1,lfn1) in
      (n2,(mk_disj(mk_neg v1,v2),transform_imp th)::tops,defs2,lfn2)
    else if is_iff t then
      let n1,v1,defs1,lfn1 = localdefs (lhand t) (n,defs,lfn) in
      let n2,v2,defs2,lfn2 = localdefs (rand t) (n1,defs1,lfn1) in
      (n2,(mk_disj(v1,mk_neg v2),transform_iff_1 th)::
          (mk_disj(mk_neg v1,v2),transform_iff_2 th)::tops,defs2,lfn2)
    else
      let n',v,defs',lfn' = localdefs t (n,defs,lfn) in
      (n',(v,th)::tops,defs',lfn') in
  definitionalize
in
(* ========================================================================= *)
(* Translate .lrat proof file into HOL inferences and prove a .cnf formula.  *)
(*                                                                           *)
(* This is designed for the .lrat proofs produced by Cadical; those do not   *)
(* use proper RAT lemmas, and have a particularly clean and simple syntax.   *)
(* This might not work for the .lrat files produced by other provers.        *)
(*                                                                           *)
(* The first argument "amap" is the mapping from .cnf variable numbers to    *)
(* HOL propositions, e.g. 123 |-> `p123:bool`.                               *)
(*                                                                           *)
(* For the _GEN functions there are two filename arguments, one for the CNF  *)
(* problem file and the other for the corresponding LRAT proof file. For the *)
(* non-GEN forms there is a single argument that is the root "filename"      *)
(* for the corresponding CNF file "filename.cnf" and LRAT "filename.lrat".   *)
(*                                                                           *)
(* In all cases, non-absolute filenames are interpreted relative to the      *)
(* directory pointed at by the reference "problem_dir".                      *)
(* ========================================================================= *)

let problem_dir = ref "/tmp"
in
let LRAT_PROVE_GEN =
  let ptm = `p:bool` and qtm = `q:bool` in
  let orth = REFL(rator(rator(mk_disj(ptm,ptm)))) in
  let number_clauses =
    let rec aux f n (cl,th) =
      match cl with
        [c] -> (n |-> (c,th)) f
      | c::cs ->
          let th1,th2 = CONJ_PAIR th in
          aux ((n |-> (c,th1)) f) (n + 1) (cs,th2)
      | _ -> failwith "number_clauses: there are no clauses" in
    aux undefined 1 in
  let DEDRUP_RULE =
    let pth = SPEC ptm (TAUT `!p. (~p ==> F) <=> p`) in
    fun th -> EQ_MP (INST [rand(lhand(concl th)),ptm] pth) th in
  let ORIFY (c,th) uths = (-c |-> (th,MK_COMB(orth,th))) uths in
  let EQUIFY =
    let nth = SPEC ptm (TAUT `!p. ~p <=> (p <=> F)`)
    and pth = SPEC ptm (TAUT `!p. p <=> (~p <=> F)`) in
    fun (c,th) uths ->
      let tm = concl th in
      let th' =
        if c < 0 then EQ_MP (INST [rand tm,ptm] nth) th
        else EQ_MP (INST [tm,ptm] pth) th in
      let th'' = MK_COMB(orth,th') in
      (-c |-> (th',th'')) uths in
    let upth_l = SPEC ptm (TAUT `!p. F \/ p <=> p`)
    and upth_r = SPEC ptm (TAUT `!p. p \/ F <=> p`)
    and upth_b = TAUT `F \/ F <=> F` in
  fun amap cnfname lratname ->
    let adjust s =
      if Filename.is_relative s
      then Filename.concat (!problem_dir) s else s in
    let probfile = adjust cnfname and lratfile = adjust lratname in
    let prb = read_dimacs probfile in
    let ctm = term_of_clauses amap prb in
    let nvars = rev_itlist (rev_itlist (max o abs)) prb 0 in
    let upth_l_pos = Array.init (nvars+1)
      (fun v -> if v = 0 then upth_b else INST [amap v,ptm] upth_l)
    and upth_l_neg = Array.init (nvars+1)
      (fun v -> if v = 0 then upth_b else INST [mk_neg(amap v),ptm] upth_l)
    and upth_r_pos = Array.init (nvars+1)
      (fun v -> if v = 0 then upth_b else INST [amap v,ptm] upth_r)
    and upth_r_neg = Array.init (nvars+1)
      (fun v -> if v = 0 then upth_b else INST [mk_neg(amap v),ptm] upth_r) in
    let upth_t_pos = Array.init (nvars+1)
        (fun v -> REFL(rator(lhand(concl(Array.get upth_r_pos v)))))
    and upth_t_neg = Array.init (nvars+1)
        (fun v -> REFL(rator(lhand(concl(Array.get upth_r_neg v))))) in
    let UNITPROP =
      fun uths ->
        let rec conv (cl,tm) =
            match (cl,tm) with
              [c],_ -> (try 0,fst(apply uths c) with Failure _ -> c,REFL tm)
            | (c::cs,Comb(Comb(_,l),r)) ->
                (let rl,rth = conv(cs,r) in
                 try let lth,lth' = apply uths c in
                     let th = MK_COMB(lth',rth) in
                     rl,TRANS th (if rl < 0 then Array.get upth_l_neg (-rl)
                                  else Array.get upth_l_pos rl)
                 with Failure _ ->
                   c,
                (if c < 0 then
                   TRANS (MK_COMB(Array.get upth_t_neg (-c),rth))
                         (Array.get upth_r_neg (-c))
                 else
                   TRANS (MK_COMB(Array.get upth_t_pos c,rth))
                         (Array.get upth_r_pos c)))
            | _ -> failwith "UNITPROP: Sanity check" in
      fun (cl,th) -> let d,th' = conv(cl,concl th) in d,EQ_MP th' th in
    let UNITPROPS cls =
      let rec rule uths pf =
        match pf with
          c::ops -> let p,th = UNITPROP uths (apply cls c) in
                    if p = 0 then th else rule (EQUIFY (p,th) uths) ops
        | [] -> failwith "UNITPROPS: did not reach a contradiction" in
      fun dths -> rule (rev_itlist ORIFY dths undefined) in
    let NEGATE_CLAUSE =
      let pth_lor = UNDISCH(SPECL[ptm;qtm]
       (TAUT `!p q. ~(p \/ q) ==> (p <=> F)`))
      and pth_ror = UNDISCH(SPECL[ptm;qtm] (TAUT `!p q. ~(p \/ q) ==> ~q`))
      and pth_ide = SPEC ptm (TAUT `!p. ~p <=> (p <=> F)`) in
      let nrule (c,th) =
        let Comb(_,t) = concl th in
        -c,EQ_MP (INST [t,ptm] pth_ide) th in
      let rec rule (cl,th) =
        match (cl,concl th) with
          [c],_ -> [nrule(c,th)]
        | (c::cs,Comb(_,Comb(Comb(_,l),r))) ->
            let iptho = INST [l,ptm; r,qtm] in
            let th1 = EQ_MP (DEDUCT_ANTISYM_RULE th (iptho pth_lor)) th
            and th2 = EQ_MP (DEDUCT_ANTISYM_RULE th (iptho pth_ror)) th in
            (-c,th1)::rule (cs,th2)
        | [],_ -> []
        | _ -> failwith "NEGATE_CLAUSE: sanity check" in
      rule in
      let LRAT_ADD (n,cl,pf) cls =
        let ctm = term_of_clause amap cl in
        let ctm' = mk_neg ctm in
        let dths = NEGATE_CLAUSE (cl,ASSUME ctm') in
        let fth = UNITPROPS cls dths pf in
        let th = DEDRUP_RULE(DISCH ctm' fth) in
        (n |-> (cl,th)) cls in
      let rec PROCESS_LRAT fd m cls =
        match (try Some(input_line fd) with End_of_file -> None) with
         Some s ->
           (match String.split_on_char ' ' s with
             ns::"d"::dnums ->
                  let n = int_of_string ns
                  and cls' = rev_itlist (undefine o int_of_string) dnums cls in
                  PROCESS_LRAT fd n cls'
            | ns::clap ->
                  let n = int_of_string ns
                  and clans = map int_of_string clap in
                  let i = index 0 clans in
                  let c,u = chop_list i clans in
                  let cls' = LRAT_ADD (n,c,butlast(tl u)) cls in
                  PROCESS_LRAT fd n cls'
            | _ -> failwith "PROCESS_LRAT: Can't parse input line")
        | None -> apply cls m in
    let cls = number_clauses(prb,ASSUME ctm) in
    let fd =
      try open_in lratfile
      with Sys_error _ -> failwith("LRAT_PROVE: can't open "^lratfile) in
    let _,fth = PROCESS_LRAT fd 0 cls in
    let _ = close_in fd in
    NOT_INTRO(DISCH ctm fth)
in
let LRAT_PROVE amap basename =
  LRAT_PROVE_GEN amap (basename^".cnf") (basename^".lrat")
in
let LRAT_REFUTE_GEN amap cnfname lratname =
    UNDISCH(NOT_ELIM(LRAT_PROVE_GEN amap cnfname lratname))
in
let LRAT_REFUTE amap basename =
   LRAT_REFUTE_GEN amap (basename^".cnf") (basename^".lrat")
in
(* ========================================================================= *)
(* csat_lib.ml -- certified-SAT close for HOL Light word goals.               *)
(*                                                                           *)
(* Connects the missing BITBLAST_THEN -> CADICAL_PROVE edge.  The pinned     *)
(* Examples/bitblast.ml defines BITBLAST_CADICAL only inside a (**** ...     *)
(* ****) block, so it is never loaded.  This file supplies it.               *)
(*                                                                           *)
(* Kernel trust: every SAT refutation is replayed by LRAT_REFUTE_GEN inside  *)
(* the HOL Light kernel (Cadical/ldrup.ml).  No solver certificate is trusted *)
(* and no compiler enters the trusted base.                                  *)
(*                                                                           *)
(* CaDiCaL 2.1.2 emits LRAT text directly with --no-binary --lrat; the       *)
(* lrat-trim post-pass used by Cadical/cadical.ml is therefore optional.     *)
(* CSAT_PROVE is CADICAL_PROVE with that native-LRAT refuter substituted.    *)
(* ========================================================================= *)

(* Unix (wall-clock) is loaded by the driver before this file is loadt-ed. *)
let csat_now () = Unix.gettimeofday ()
in
let csat_debug = ref false
in
(* --- backward-closure LRAT trim (IX.63) ---------------------------------- *)
(*
   Between the solver writing its LRAT and the kernel replaying it, keep only
   the additions the empty clause depends on through positive RUP hints, in
   the original file order, and drop every deletion line.  A kept clause may
   still be hinted by a kept clause, so the replay is the same kernel code on
   a smaller file.

   Conservative by construction.  If any hint in the file is negative (RAT),
   or the last addition does not assert the empty clause, or the file is not
   understood (blank/duplicate ids/malformed line/IO error), the file is left
   untouched and `CSAT_TRIM skipped=<reason>` is printed.  There is no
   fallback on replay failure: a wrong closure makes LRAT_REFUTE_GEN fail,
   which is the intended behaviour.

   This block is delimited by BEGIN/END CSAT_TRIM_STANDALONE so that
   tests/csat_trim_selftest.sh can exercise exactly the shipped text outside
   HOL Light.  Keep it free of HOL Light names and of structure items other
   than `let` (the emitted answer inlines each phrase as a nested binding). *)
(* BEGIN CSAT_TRIM_STANDALONE *)
let csat_lrat_tokens s =
  let n = String.length s and out = ref [] and buf = Buffer.create 24 in
  let flush () =
    if Buffer.length buf > 0 then
      (out := Buffer.contents buf :: !out; Buffer.clear buf) in
  for i = 0 to n - 1 do
    match s.[i] with
    | ' ' | '\t' | '\r' -> flush ()
    | c -> Buffer.add_char buf c
  done;
  flush ();
  List.rev !out
in
let csat_lrat_parse raw toks =
  let all_nonneg ts =
    List.for_all
      (fun t -> try int_of_string t >= 0 with _ -> false) ts in
  match toks with
  | id_s :: "d" :: rest ->
      (try
         if int_of_string id_s = 0 || not (all_nonneg rest) then None
         else Some (int_of_string id_s, None, raw)
       with _ -> None)
  | id_s :: rest ->
      (try
         let id = int_of_string id_s in
         if id = 0 then None else
         let rec first_zero acc = function
           | [] -> None
           | "0" :: tl -> Some (List.rev acc, tl)
           | t :: tl -> first_zero (t :: acc) tl in
         match first_zero [] rest with
         | None -> None
         | Some (lits, tail) ->
             List.iter (fun t -> ignore (int_of_string t)) lits;
             let hs = List.fold_left
               (fun acc t ->
                  let v = int_of_string t in
                  if v = 0 then acc else v :: acc)
               [] tail in
             Some (id, Some (Array.of_list (List.rev hs)), raw)
       with _ -> None)
  | [] -> None
in
(* (id, hints option, raw) for every non-blank line, plus the file size. *)
let csat_lrat_read path =
  try
    let ic = open_in_bin path in
    let n = in_channel_length ic in
    let text = really_input_string ic n in
    close_in ic;
    let parsed = ref [] and start = ref 0 and bad = ref None in
    let add_line stop =
      let raw = String.sub text !start (stop - !start) in
      let toks = csat_lrat_tokens raw in
      if toks <> [] then
        (match csat_lrat_parse raw toks with
         | None -> bad := Some "malformed"
         | Some p -> parsed := p :: !parsed) in
    for i = 0 to n - 1 do
      if text.[i] = '\n' then (add_line i; start := i + 1)
    done;
    if !start < n then add_line n;
    match !bad with
    | Some r -> Error r
    | None -> Ok (Array.of_list (List.rev !parsed), n)
  with _ -> Error "io_error"
in
let csat_trim_lrat path =
  let skipped reason =
    Printf.printf "CSAT_TRIM skipped=%s\n%!" reason in
  match csat_lrat_read path with
  | Error reason -> skipped reason
  | Ok (parsed, before_bytes) ->
      let m = Array.length parsed in
      if m = 0 then skipped "empty_lrat" else
      let ids = Array.init m (fun i -> let (x,_,_) = parsed.(i) in x)
      and hints = Array.init m (fun i -> let (_,x,_) = parsed.(i) in x)
      and raws = Array.init m (fun i -> let (_,_,x) = parsed.(i) in x) in
      let additions = ref 0 and last = ref (-1) in
      for i = 0 to m - 1 do
        if hints.(i) <> None then (incr additions; last := i)
      done;
      if !additions = 0 then skipped "no_additions" else
      let root = !last in
      let root_lits =
        match csat_lrat_tokens raws.(root) with
        | _ :: rest ->
            let rec count = function
              | "0" :: _ -> 0
              | _ :: tl -> 1 + count tl
              | [] -> 0 in
            count rest
        | [] -> 0 in
      if root_lits <> 0 then skipped "no_empty_clause" else
      let has_negative =
        let found = ref false in
        Array.iter
          (function
            | None -> ()
            | Some hs -> Array.iter (fun v -> if v < 0 then found := true) hs)
          hints;
        !found in
      if has_negative then skipped "negative_hint" else
      let index = Hashtbl.create (2 * !additions + 1) in
      let dup = ref false in
      for i = 0 to m - 1 do
        if hints.(i) <> None then
          (if Hashtbl.mem index ids.(i) then dup := true;
           Hashtbl.replace index ids.(i) i)
      done;
      if !dup then skipped "duplicate_id" else
      let keep = Array.make m false in
      let steps_after = ref 0 in
      let stack = ref [root] in
      while !stack <> [] do
        match !stack with
        | [] -> ()
        | pos :: rest ->
            stack := rest;
            if not keep.(pos) then
              (keep.(pos) <- true;
               incr steps_after;
               match hints.(pos) with
               | None -> ()
               | Some hs ->
                   Array.iter
                     (fun h ->
                        if h > 0 then
                          try
                            let j = Hashtbl.find index h in
                            if not keep.(j) then stack := j :: !stack
                          with Not_found -> ())
                     hs)
      done;
      let buf = Buffer.create (before_bytes / 2 + 1) in
      for i = 0 to m - 1 do
        if keep.(i) then
          (Buffer.add_string buf raws.(i); Buffer.add_char buf '\n')
      done;
      let out = Buffer.contents buf in
      (try
         let tmp = path ^ ".trim" in
         let oc = open_out_bin tmp in
         output_string oc out;
         close_out oc;
         Sys.rename tmp path;
         Printf.printf
           "CSAT_TRIM before=%d after=%d steps_before=%d steps_after=%d\n%!"
           before_bytes (String.length out) !additions !steps_after
       with _ ->
         (try Sys.remove (path ^ ".trim") with _ -> ());
         skipped "write_error")
in
(* END CSAT_TRIM_STANDALONE *)

(* Disabled only by a controlled comparison run (T4), never by the emitter. *)
let csat_trim_enabled = ref true
in
(* --- phase markers (IX.65; measurement mode only) -------------------------
   `csat_mark label` is the identity on the goal.  A measurement answer is
   emitted with
     `csat_mark_reader := <the kernel's inference counter>; csat_mark_enabled := true;`
   in front of the tactic; each marker then prints
     `PHASE_MARK <label> <primitive inferences at this point>`
   A normal answer never enables them, so nothing is printed and no inference
   is added anywhere.  `csat_mark_reader` defaults to a function that raises,
   so enabling a marker without a reader fails loudly instead of reporting a
   fabricated count.

   `CSAT_REFUTE_GEN` also brackets `LRAT_REFUTE_GEN` with two markers when
   measurement mode is on, so the bridge block can be split into the certified
   replay and the bridge's own rewriting.  The bracket is inert in every normal
   answer.  This block adds phrases to every inlined answer, exactly as the
   IX.63 trimmer did; see that receipt for why byte identity with the Python-era
   answers is already retired. *)

let csat_mark_enabled = ref false
in
let csat_mark_reader : (unit -> int) ref =
  ref (fun () -> failwith "csat_mark: no inference reader set")
in
let csat_mark (label : string) : tactic =
  fun g ->
    if !csat_mark_enabled then
      Printf.printf "PHASE_MARK %s %d\n%!" label (!csat_mark_reader ());
    ALL_TAC g
in
(* --- native-LRAT refuter ------------------------------------------------- *)

let CSAT_REFUTE_GEN amap tm =
  let cnfname = Filename.temp_file "csathol" ".cnf"
  and lratname = Filename.temp_file "csathol" ".lrat"
  and logname = Filename.temp_file "csathol" ".log" in
  let _ = dimacs_of_hol cnfname tm in
  let command =
    "(cadical --no-binary --lrat "^cnfname^" "^lratname^") >"^logname in
  let rc = Sys.command command in
  if rc <> 20 then
    (ignore (Sys.command ("rm -f "^cnfname^" "^lratname^" "^logname));
     failwith ("CSAT: cadical did not report UNSAT, exit "^string_of_int rc));
  let _ = if !csat_trim_enabled then csat_trim_lrat lratname in
  let _ = if !csat_mark_enabled then
            Printf.printf "PHASE_MARK bridge:pre-replay %d\n%!"
              (!csat_mark_reader ()) in
  let res = LRAT_REFUTE_GEN amap cnfname lratname in
  let _ = if !csat_mark_enabled then
            Printf.printf "PHASE_MARK bridge:post-replay %d\n%!"
              (!csat_mark_reader ()) in
  let _ = if !csat_debug then ()
          else ignore (Sys.command
                 ("rm -f "^cnfname^" "^lratname^" "^logname)) in
  res
in
let CSAT_REFUTE =
  let false_tm = `F` in
  fun tm ->
    let aar = Array.of_list (false_tm::atoms tm) in
    let th = CSAT_REFUTE_GEN (Array.get aar) tm in
    if hyp th = [tm] && concl th = false_tm then th
    else failwith "CSAT_REFUTE: Sanity check failure"
in
(* --- definitional-CNF prover (mirrors CADICAL_PROVE) --------------------- *)

let CSAT_PROVE =
  let false_tm = `F`
  and p_tm = `p:bool` and q_tm = `q:bool`
  and pth_triv = TAUT `(~p <=> F) <=> p`
  and pth_main = UNDISCH_ALL(TAUT `(~p <=> q) ==> (q ==> F) ==> p`) in
  let presimp_conv = GEN_REWRITE_CONV DEPTH_CONV
    [NOT_CLAUSES; AND_CLAUSES; OR_CLAUSES; IMP_CLAUSES; EQ_CLAUSES]
  and triv_rule p th = EQ_MP(INST [p,p_tm] pth_triv) th
  and main_rule p q sth th =
    itlist PROVE_HYP [sth; DISCH_ALL th] (INST [p,p_tm; q,q_tm] pth_main) in
  fun tm ->
    if is_neg tm && is_strictcnf (rand tm) then
      NOT_INTRO(DISCH_ALL(CSAT_REFUTE(rand tm)))
    else if is_imp tm && rand tm = false_tm && is_strictcnf (lhand tm) then
      DISCH_ALL(CSAT_REFUTE(lhand tm))
    else
      let sth = presimp_conv(mk_neg tm) in
      let stm = rand(concl sth) in
      if stm = false_tm then triv_rule tm sth else
      let th = ASSUME stm in
      let ths = if !exploit_conjunctive_structure then GCONJUNCTS th
                else [th] in
      let n,tops,defs,lfn =
        itlist definitionalize ths (-1,[],undefined,undefined) in
      let defg = foldl (fun a t nv -> (t,nv)::a) [] defs in
      let mdefs = filter (fun (r,_) -> not (is_atom r)) defg in
      let eqs = map (fun (r,l) -> mk_iff(l,r)) mdefs in
      let clausify eq cls =
        let fvs = frees eq and eth = (NNFC_CONV THENC CNF_CONV) eq in
        let tth = INST (map (fun v -> apply lfn v,v) fvs) eth in
        let xth = ADD_ASSUM stm (EQ_MP tth (REFL(apply lfn (lhand eq)))) in
        zip (conjuncts(rand(concl eth))) (CONJUNCTS xth) @ cls in
      let all_clauses = itlist clausify eqs tops in
      let ntdcnf = list_mk_conj (map fst all_clauses) in
      let expat = map (apply lfn) (atoms ntdcnf) in
      let rar = Array.of_list(false_tm::expat) in
      let cth = CSAT_REFUTE_GEN (Array.get rar) ntdcnf in
      let dth = PROVE_HYP (end_itlist CONJ (map snd all_clauses)) cth in
      let fth = main_rule tm stm sth dth in
      if concl fth = tm && hyp fth = [] then fth
      else failwith "CSAT_PROVE: Sanity check"
in
let CSAT_TAC = BITBLAST_THEN (CONV_TAC o K CSAT_PROVE)
in
(* --- attempt a goal and report ------------------------------------------- *)

(* A goal (asl,w) becomes the theorem |- asl ==> w, closed with the
   certified-SAT tactic.  Returns (closed, seconds, message, theorem-term). *)
let csat_list_mk_imp (l,t) = itlist (fun a b -> mk_imp(a,b)) l t
in
let csat_attempt_goal (asl,w) =
  let tm = if asl = [] then w else
    csat_list_mk_imp (map (fun (_,th) -> concl th) asl, w) in
  let t0 = csat_now () in
  let closed,msg =
    try
      let th = prove(tm, REPEAT STRIP_TAC THEN CSAT_TAC) in
      (hyp th = [] && concl th = tm, "")
    with Failure s -> (false, s)
       | _ -> (false, "unknown exception") in
  (closed, csat_now () -. t0, msg, tm)
in
let report_attempt tag (closed,dt,msg,_) =
  if closed then
    Printf.printf "CSAT_RESULT %s closed=1 seconds=%.3f\n" tag dt
  else
    let s = String.concat " " (String.split_on_char '\n' msg) in
    Printf.printf "CSAT_RESULT %s closed=0 seconds=%.3f reason=%s\n" tag dt s
in
(* ========================================================================= *)
(* bridge.ml -- generic bridge lemmas from a num/MOD (or int/rem, real/&)    *)
(* specification to a word-level circuit statement that certified SAT can    *)
(* discharge.                                                                *)
(*                                                                           *)
(* Parameterisation: the modulus `p` is an argument of every lemma, the limb *)
(* width (64) enters only through the numerals that appear in the shifts,    *)
(* and the number of limbs enters only through the nesting depth of the      *)
(* joins.  There is no P-256 constant, no P-256 limb list and no transposed  *)
(* human tactic fragment in this file: the arithmetic below is the general   *)
(* statement that `(m + n) MOD p`, `(&m - &n) rem &p` and `(p - n) MOD p`    *)
(* are what the machine's written residue is, for any `p`.                   *)
(*                                                                           *)
(* Provenance of the mathematics used:                                       *)
(*   MOD_ADD_CASES / MOD_LT / MOD_REFL / EXP_ADD / LT_MULT_LCANCEL  (arith)  *)
(*   INT_REM_UNIQ / INT_OF_NUM_* / INT_POW_ADD / INT_*_DISTRIB      (int)    *)
(*   VAL_WORD_JOIN_SIMPLE / VAL_WORD_0 / VAL_BOUND / VAL_WORD_BITVAL (words) *)
(*   MOD_UNIQ / SUB_ADD / VAL_WORD_ADD / VAL_WORD_SUB               (arith)  *)
(*                                                                           *)
(* The reference route: `ref_add' is the modular specification in one word    *)
(* operation, and ADD_REF_VAL is the only lemma that carries MOD.  SAT       *)
(* instances built on it are pure word statements.                          *)
(*                                                                           *)
(* Conversion note: INT_SHIFT_TO_JOIN_CONV accepts a *numeral* operand, not   *)
(* only `&(val x)' and `&(bitval b)'.  The case split substitutes a carry    *)
(* by the literal 0 or 1, so `&2 pow 64 * &0' must still become a join; if   *)
(* it does not, the accumulator equation is left as an opaque int atom and   *)
(* the flag it constrains is free.                                          *)
(*                                                                           *)
(* Kernel trust: every SAT refutation is replayed by the LCF kernel inside   *)
(* CSAT_REFUTE (csat_lib.ml); no solver certificate is trusted and no         *)
(* compiler enters the trusted base.                                         *)
(*                                                                           *)
(* DEVELOPMENT_ONLY (not lemmas; recorded so they cannot hide):             *)
(*   BRIDGE_ADD_TAC / BRIDGE_SUB_TAC / BRIDGE_NEG_TAC are *shape dispatch*.  *)
(*   They inspect the postcondition shape (sum MOD p, difference rem p,      *)
(*   complement MOD p), split at the single conditional that shape admits,   *)
(*   and call the generic lemmas above.  The old human tail (DECARRY_RULE,   *)
(*   DESUM_RULE, BOUNDER_TAC, EQUAL_FROM_CONGRUENT_MOD_MOD,                 *)
(*   REAL_INTEGER_TAC) is not used anywhere in this file.                    *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* 1. The modular specification, split at its single conditional correction. *)
(*                                                                           *)
(* Each lemma states the spec side in terms of the value the machine writes, *)
(* so the machine-side obligation that reaches SAT is a pure *sum* identity: *)
(* no MOD, no rem, no subtraction.                                           *)
(* ------------------------------------------------------------------------- *)

(* add: (m + n) MOD p, at most one correction because m < p and n < p. *)
let ADD_MOD_LT = prove
 (`!p m n. m < p /\ n < p /\ m + n < p ==> (m + n) MOD p = m + n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(m + n) MOD p = (if m + n < p then m + n else (m + n) - p)`
    (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_ADD_CASES THEN ASM_REWRITE_TAC[];
    ASM_REWRITE_TAC[]])
in
let ADD_MOD_GE = prove
 (`!p m n. m < p /\ n < p /\ p <= m + n ==> (m + n) MOD p = (m + n) - p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(m + n) MOD p = (if m + n < p then m + n else (m + n) - p)`
    (fun th -> REWRITE_TAC[th]) THENL
   [MATCH_MP_TAC MOD_ADD_CASES THEN ASM_REWRITE_TAC[];
    SUBGOAL_THEN `~(m + n < p)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
    ASM_REWRITE_TAC[]])
in
(* `t = (m + n) - p' in sum form, so that the residue has no subtraction *)
let ADD_GE_SUM = prove
 (`!p m n t. p <= m + n ==> ((t = (m + n) - p) <=> (t + p = m + n))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC(ISPECL [`m + n:num`; `p:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `((m + n) - p) + p = m + n` THEN
    ASM_ARITH_TAC])
in
(* the same bridge, stated once in the shape a caller applies *)
let ADD_MOD_SPLIT = prove
 (`!p m n s t.
       0 < p /\ m < p /\ n < p /\
       (m + n < p ==> s = m + n) /\
       (p <= m + n ==> t + p = m + n)
       ==> (m + n) MOD p = (if m + n < p then s else t)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `m + n < p` THENL
   [ASM_SIMP_TAC[ADD_MOD_LT] THEN ASM_ARITH_TAC;
    SUBGOAL_THEN `p <= m + n` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
    ASM_SIMP_TAC[ADD_MOD_GE] THEN CONV_TAC SYM_CONV THEN
    ASM_SIMP_TAC[ADD_GE_SUM] THEN ASM_ARITH_TAC])
in
(* sub: (&m - &n) rem &p, split at the borrow. *)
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
let SUB_LT_SUM = prove
 (`!p m n t. n < p /\ m < n ==> ((t = (m + p) - n) <=> (t + n = m + p))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n <= m + p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(ISPECL [`m + p:num`; `n:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `((m + p) - n) + n = m + p` THEN
    ASM_ARITH_TAC])
in
let SUB_GE_SUM = prove
 (`!m n t. ~(m < n) ==> ((t = m - n) <=> (t + n = m))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `n <= m` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(ISPECL [`m:num`; `n:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `(m - n) + n = m` THEN ASM_ARITH_TAC])
in
let SUB_REM_SPLIT = prove
 (`!p m n s.
       0 < p /\ m < p /\ n < p /\
       (m < n ==> s + n = m + p) /\
       (~(m < n) ==> s + n = m)
       ==> ((&m:int) - &n) rem (&p) = &s`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `m < n` THENL
   [ASM_SIMP_TAC[SUB_REM_LT] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
    CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[SUB_LT_SUM];
    ASM_SIMP_TAC[SUB_REM_GE] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
    CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[SUB_GE_SUM]])
in
(* neg: (p - n) MOD p, split at n = 0. *)
let NEG_MOD_ZERO = prove
 (`!p n. 0 < p /\ n = 0 ==> (p - n) MOD p = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[SUB_0; MOD_REFL])
in
let NEG_MOD_NZ = prove
 (`!p n. 0 < p /\ n <= p /\ ~(n = 0) ==> (p - n) MOD p = (p - n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC)
in
let NEG_NZ_SUM = prove
 (`!p n t. n <= p ==> ((t = p - n) <=> (t + n = p))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC(ISPECL [`p:num`; `n:num`] SUB_ADD) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_TAC] THEN
  EQ_TAC THENL
   [DISCH_THEN SUBST1_TAC THEN ASM_REWRITE_TAC[];
    DISCH_TAC THEN UNDISCH_TAC `(p - n) + n = p` THEN ASM_ARITH_TAC])
in
let NEG_MOD_SPLIT = prove
 (`!p n s.
       0 < p /\ n <= p /\
       (n = 0 ==> s = 0) /\
       (~(n = 0) ==> s + n = p)
       ==> (p - n) MOD p = s`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `n = 0` THENL
   [ASM_SIMP_TAC[NEG_MOD_ZERO] THEN ASM_ARITH_TAC;
    ASM_SIMP_TAC[NEG_MOD_NZ] THEN CONV_TAC SYM_CONV THEN
    ASM_SIMP_TAC[NEG_NZ_SUM] THEN ASM_ARITH_TAC])
in
let BRIDGE_SPEC_LEMMAS =
  [ADD_MOD_LT; ADD_MOD_GE; ADD_GE_SUM; ADD_MOD_SPLIT;
   SUB_REM_LT; SUB_REM_GE; SUB_LT_SUM; SUB_GE_SUM; SUB_REM_SPLIT;
   NEG_MOD_ZERO; NEG_MOD_NZ; NEG_NZ_SUM; NEG_MOD_SPLIT]
in
(* ------------------------------------------------------------------------- *)
(* 1b. The reference function.                                               *)
(*                                                                           *)
(* `ref_add pw x y' is the whole modular specification of addition in one     *)
(* word operation: add, and subtract pw once if the sum overflowed or        *)
(* reached pw.  There is no curve constant here and no MOD: the single       *)
(* generic lemma ADD_REF_VAL carries the MOD, so every per-curve SAT         *)
(* instance is a pure word statement (`output = ref_add (word p) x y`) with  *)
(* `x < p' and `y < p' as bit-level hypotheses.                              *)
(* ------------------------------------------------------------------------- *)

let ref_add = new_definition
 `ref_add (pw:W word) (x:W word) (y:W word) =
    let s = word_add x y in
    if word_ult s x \/ word_ule pw s then word_sub s pw else s`
in
let MOD_SUB_ONE = prove
 (`!s q:num. q <= s /\ s < 2 * q ==> s MOD q = (s - q)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
  REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL
   [ASM_ARITH_TAC; ASM_ARITH_TAC])
in
let SUB_MOD = prove
 (`!s q m:num. q <= s /\ s < m ==> ((s + (m - q)) MOD m) = (s - q)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
  REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL
   [ASM_ARITH_TAC; ASM_ARITH_TAC])
in
(* Case: the sum overflowed or reached pw, so the machine subtracts. *)
let MOD_SUB_REF_A1 = prove
 (`!p a b m:num.
      0 < p /\ p < m /\ a < p /\ b < p /\ ((a + b) MOD m) < a
      ==> ((((a + b) MOD m) + (m - p)) MOD m) = (a + b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + b) < (2 * p)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `(a + b) < m` THENL
   [ SUBGOAL_THEN `(a + b) MOD m = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) < a` ASSUME_TAC THENL
      [MP_TAC (ASSUME `((a + b) MOD m) < a`) THEN
       ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_ARITH_TAC;
     SUBGOAL_THEN `(a + b) MOD m = ((a + b) - m)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `((((a + b) - m) + (m - p)) = ((a + b) - p))`
       ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(((a + b) - p) MOD m) = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] ])
in
let MOD_SUB_REF_A2 = prove
 (`!p a b m:num.
      0 < p /\ p < m /\ a < p /\ b < p /\ p <= ((a + b) MOD m)
      ==> ((((a + b) MOD m) + (m - p)) MOD m) = (a + b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + b) < (2 * p)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `(a + b) < m` THENL
   [ SUBGOAL_THEN `(a + b) MOD m = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
     SUBGOAL_THEN `p <= (a + b)` ASSUME_TAC THENL
      [MP_TAC (ASSUME `p <= ((a + b) MOD m)`) THEN
       ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `(((a + b) + (m - p)) MOD m) = ((a + b) - p)`
       ASSUME_TAC THENL
      [MATCH_MP_TAC SUB_MOD THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[];
     SUBGOAL_THEN `(a + b) MOD m = ((a + b) - m)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `((((a + b) - m) + (m - p)) = ((a + b) - p))`
       ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(((a + b) - p) MOD m) = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = ((a + b) - p)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] ])
in
(* Case: neither, so the machine keeps the sum. *)
let MOD_KEEP_REF = prove
 (`!p a b m:num.
      0 < p /\ p < m /\ a < p /\ b < p /\
      ~(((a + b) MOD m) < a) /\ ~(p <= ((a + b) MOD m))
      ==> (a + b) MOD m = (a + b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `(a + b) < m` THENL
   [ SUBGOAL_THEN `(a + b) MOD m = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) < p` ASSUME_TAC THENL
      [MP_TAC (ASSUME `~(p <= ((a + b) MOD m))`) THEN
       ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `(a + b) MOD p = (a + b)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[];
     SUBGOAL_THEN `(a + b) MOD m = ((a + b) - m)` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `((a + b) MOD m) < a` ASSUME_TAC THENL
      [ASM_ARITH_TAC; ALL_TAC] THEN
     UNDISCH_TAC `~(((a + b) MOD m) < a)` THEN ASM_REWRITE_TAC[] ])
in
(* The one lemma that carries MOD; proved for every width and every pw. *)
let ADD_REF_VAL = prove
 (`!(pw:W word) (x:W word) (y:W word).
       0 < val pw /\ val x < val pw /\ val y < val pw
       ==> val(ref_add pw x y) = (val x + val y) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [REWRITE_TAC[EXP_LT_0; ARITH]; ALL_TAC] THEN
  SUBGOAL_THEN
   `val(pw:W word) < 2 EXP dimindex(:W) /\
    val(x:W word) < 2 EXP dimindex(:W) /\
    val(y:W word) < 2 EXP dimindex(:W)`
    STRIP_ASSUME_TAC THENL
   [REWRITE_TAC[VAL_BOUND]; ALL_TAC] THEN
  REWRITE_TAC[ref_add; LET_DEF; LET_END_DEF] THEN BETA_TAC THEN
  REWRITE_TAC[WORD_ULT; WORD_ULE; VAL_WORD_ADD] THEN
  ASM_CASES_TAC
   `((val(x:W word) + val(y:W word)) MOD (2 EXP dimindex(:W))) < val(x:W word)`
   THENL
   [ ASM_REWRITE_TAC[] THEN
     REWRITE_TAC[VAL_WORD_SUB; VAL_WORD_ADD] THEN
     MATCH_MP_TAC MOD_SUB_REF_A1 THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[];
     ASM_CASES_TAC
      `val(pw:W word) <=
       ((val(x:W word) + val(y:W word)) MOD (2 EXP dimindex(:W)))`
      THENL
      [ ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[VAL_WORD_SUB; VAL_WORD_ADD] THEN
        MATCH_MP_TAC MOD_SUB_REF_A2 THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[];
        ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[VAL_WORD_ADD] THEN
        MATCH_MP_TAC MOD_KEEP_REF THEN REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[] ] ])
in
(* the same statement for a modulus supplied as a numeral *)
let ADD_REF_VAL_WORD = prove
 (`!p (x:W word) (y:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x < p /\ val y < p
       ==> val(ref_add (word p : W word) x y) = (val x + val y) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  (* instantiate ADD_REF_VAL at pw = word p, then rewrite val(word p) = p in
     the theorem so its conclusion is syntactically the goal. *)
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`; `(y:W word)`] ADD_REF_VAL))) THEN
  ASM_REWRITE_TAC[])
in
let BRIDGE_REF_LEMMAS = [ADD_REF_VAL; ADD_REF_VAL_WORD]
in
let BRIDGE_SPEC_LEMMAS = BRIDGE_SPEC_LEMMAS @ BRIDGE_REF_LEMMAS
in
(* ------------------------------------------------------------------------- *)
(* 2. Power-of-two scaling as a word join.                                   *)
(*                                                                           *)
(* `word_join' is free under bit-blasting (BIT_WORD_JOIN); a product by a    *)
(* power of two is instead expanded by WORDIFY_CONV into a full multiplier,  *)
(* which dominates the SAT cost.  Rewriting the shifts to joins is what      *)
(* makes the residue cheap, and it is also what removes the unconstrained-   *)
(* width problem: `word_join' has a free result type, so the width must be   *)
(* supplied here (`mk_word_ty').                                            *)
(* ------------------------------------------------------------------------- *)

let EXP2_NZ = prove
 (`!j:num. ~(2 EXP j = 0)`,
  GEN_TAC THEN REWRITE_TAC[EXP_EQ_0] THEN ARITH_TAC)
in
let LT_EXP_MULT = prove
 (`!x j k:num. x < 2 EXP k ==> 2 EXP j * x < 2 EXP (j + k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[EXP_ADD] THEN
  REWRITE_TAC[LT_MULT_LCANCEL] THEN
  REWRITE_TAC[EXP_EQ_0; ARITH] THEN ASM_REWRITE_TAC[])
in
(* val(join x 0) = 2^w * val x, i.e. shifting left by a zero word. *)
let VAL_JOIN_ZERO = prove
 (`!x:M word. dimindex(:M) + dimindex(:N) = dimindex(:P)
              ==> val((word_join:M word->N word->P word) x (word 0)) =
                  2 EXP dimindex(:N) * val x`,
  REPEAT STRIP_TAC THEN
  ASM_SIMP_TAC[VAL_WORD_JOIN_SIMPLE; VAL_WORD_0; ADD_0])
in
(* the same statement one type level up, in the shape the residue has *)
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
(* ------------------------------------------------------------------------- *)
(* 3. Conversions.                                                           *)
(* ------------------------------------------------------------------------- *)

(* real equation over integer-valued atoms -> integer equation *)
let REAL_TO_INT_CONV =
  GEN_REWRITE_CONV DEPTH_CONV
   [GSYM int_of_num_th; GSYM int_neg_th; GSYM int_add_th; GSYM int_sub_th;
    GSYM int_mul_th; GSYM int_pow_th; GSYM int_eq]
in
(* num equation -> int equation, with `&' pushed inside sum/product/power.    *)
(* INT_OF_NUM_ADD/MUL/POW are stated with `&' *outside* (`&m + &n = &(m + n)`), *)
(* so they must be used in the GSYM direction here; using them forwards folds  *)
(* the whole bignum back into a single `&(...)', which the shift-to-join       *)
(* conversion cannot see (measured: every post-simulation stage stayed SAT).   *)
let NUM_TO_INT_CONV =
  GEN_REWRITE_CONV TOP_DEPTH_CONV
   [GSYM INT_OF_NUM_EQ; GSYM INT_OF_NUM_LT; GSYM INT_OF_NUM_LE;
    GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL; GSYM INT_OF_NUM_POW]
in
(* (a + b) * c = a * c + b * c, needed because bignum_of_wordlist nests     *)
(* its shifts around a sum, not around a single digit.                       *)
let INT_DISTRIB_CONV =
  GEN_REWRITE_CONV TOP_DEPTH_CONV [INT_ADD_LDISTRIB; INT_ADD_RDISTRIB]
in
(* (&2) pow k * &(val x) -> &(val(join x 0)) at the width this x forces.     *)
(* Bottom-up application gives 2^(64*(j+1)) for j nested shifts for free.     *)
let INT_JOIN_ZERO_TH x k =
  (* `dest_word_ty' is shadowed by Library/bitmatch.ml once the ARM base is
     loaded, so the width is read off the type constructor directly. *)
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
  (* reduce dimindex(:N) on the left so the rule is syntactically applicable.  *)
  (* The left side of the equation is `&2 pow dimindex(:N) * &(val x)'; the     *)
  (* exponent is the *left* operand of that product, so the path is            *)
  (* LAND (LAND (RAND DIMINDEX)).  The old single LAND reached `&(val x)' and  *)
  (* raised DIMINDEX_CONV, which DEPTH_CONV silently swallowed, leaving every  *)
  (* shift unconverted and every SAT call SATISFIABLE.                        *)
  CONV_RULE (LAND_CONV(LAND_CONV(RAND_CONV DIMINDEX_CONV))) (MP th1 side)
in
(* smallest b with n < 2^b, at least 1; used to place a literal operand in a
   word narrow enough that `val(word n)' is exact. *)
let bits_of_num n =
  let two = Num.num_of_int 2 and one = Num.num_of_int 1 in
  let rec go b m = if Num.le_num m n then go (b + 1) (Num.mult_num two m) else b in
  let b = go 0 one in
  Num.num_of_int (if b < 1 then 1 else b)
in
let INT_SHIFT_TO_JOIN_CONV : conv =
  (* the second operand is `&(val x)', `&(bitval b)', or a *numeral*.  The
     numeral case matters: BRIDGE_SPLIT_CONDITIONS_TAC substitutes a carry by
     the literal 0 or 1, turning `&2 pow 64 * &(bitval c)' into
     `&2 pow 64 * &0'.  Without this case that equation could not be wordified
     at all, BITBLAST left it opaque, and the selected limb was free. *)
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
             (* accumulator equations carry the shifted flag negatively       *)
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
(* ------------------------------------------------------------------------- *)
(* 2b. A bignum digit sum as one word.                                       *)
(*                                                                           *)
(* `bignum_of_wordlist' and BIGNUM_DIGITIZE both hand back a flat sum        *)
(*                                                                           *)
(*   val w0 + 2^k * val w1 + 2^(2k) * val w2 + ... + 2^(k*(n-1)) * val w{n-1} *)
(*                                                                           *)
(* over words w0..w{n-1} of one limb width k.  The reference lemmas are      *)
(* stated about ONE word, so the sum has to become a word.  Folding the      *)
(* digits from the most significant end through `word_join' does that:       *)
(*                                                                           *)
(*   val(w1)                  = val w1                                        *)
(*   val(join(acc) w0)        = 2^k * val acc + val w0                       *)
(*                                                                           *)
(* by VAL_WORD_JOIN_SIMPLE, whose only side condition is the dimindex one.   *)
(* The limb width k is read off the words and the limb count from the sum,   *)
(* so nothing here assumes 64 bits or four limbs.                            *)
(* ------------------------------------------------------------------------- *)

let bridge_word_width ty =
  match ty with
  | Tyapp("word",[n]) -> Num.int_of_num (dest_finty n)
  | _ -> failwith "bridge_word_width: not a word type"
in
let bridge_finty k = mk_finty (Num.num_of_int k)
in
(* word_join with the result width made explicit: it is a type argument, not  *)
(* something HOL infers, so it must be supplied (the same reason             *)
(* INT_JOIN_ZERO_TH supplies `:P').                                          *)
let BRIDGE_WJOIN (x:term) (y:term) =
  let mx = bridge_word_width (type_of x)
  and my = bridge_word_width (type_of y) in
  mk_comb(mk_comb(mk_const("word_join",
      [bridge_finty mx, `:M`; bridge_finty my, `:N`;
       bridge_finty (mx + my), `:P`]), x), y)
in
(* |- val(join x y) = 2 EXP k * val x + val y, with k = width of y reduced  *)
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
(* the little-endian word list of a flat digit sum, in either associativity  *)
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
(* |- val(join of ws) = flat                                                      *)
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
(* (the word, |- val word = flat sum)                                            *)
let BRIDGE_WORD_OF_DIGITS tm =
  let ws = BRIDGE_DIGIT_TERMS tm in
  (bridge_join_of_words ws, BRIDGE_VAL_JOIN_FOLD ws tm)
in
(* whole-term conversion from any of the three spec types to a word residue *)
let BRIDGE_TO_WORD_CONV =
  REAL_TO_INT_CONV THENC NUM_TO_INT_CONV THENC INT_DISTRIB_CONV THENC
  BRIDGE_SHIFTS_TO_JOINS_CONV
in
(* ------------------------------------------------------------------------- *)
(* 4. Case splitting on the conditionals the simulator leaves behind.        *)
(*                                                                           *)
(* The conditions may sit in the goal (the selected limb of the written      *)
(* value) or in an accumulator equation (a selected mask word).  Both are    *)
(* reduced by the same recursive split, and the condition itself stays as a *)
(* bit-blastable hypothesis, so SAT can see that the branch is consistent.   *)
(* ------------------------------------------------------------------------- *)

let bridge_conditions tm =
  map (fun t -> rand(rator(rator t))) (find_terms is_cond tm)
in
let rec BRIDGE_SPLIT_CONDITIONS_TAC (asl,w) =
  let conds = bridge_conditions w @
              List.concat (map (fun (_,th) -> bridge_conditions(concl th)) asl) in
  match conds with
  | [] -> ALL_TAC (asl,w)
  | c::_ ->
      let truerule = ASSUME c
      and falserule = EQF_INTRO (ASSUME (mk_neg c)) in
      let close rule =
        RULE_ASSUM_TAC(REWRITE_RULE[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        CONV_TAC(REWRITE_CONV[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
        BRIDGE_SPLIT_CONDITIONS_TAC in
      (ASM_CASES_TAC c THENL [close truerule; close falserule]) (asl,w)
in
(* The same split, but the branch condition is *retained* as a hypothesis.
   REWRITE_RULE reads a non-equational theorem `|- c' as the rule `c -> T', so
   the version above rewrites the case hypothesis itself to `true' and the
   branch information is lost from the assumptions (it survives only where a
   lemma restates it arithmetically, as ADD_MOD_LT / SUB_LT_SUM do).  A route
   that carries the condition in the word goal -- the reference route's
   `ref_add' conditional -- needs the fact itself in the SAT instance. *)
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
(* ------------------------------------------------------------------------- *)
(* 5. Eliminate the specification variables from their digit expansions.     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_HAS_VAL tm =
  mem "val" (map (fst o dest_const)
    (find_terms (fun t -> can (fst o dest_const) t) tm))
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
(* ------------------------------------------------------------------------- *)
(* 6. Certified-SAT close of the word residue.                               *)
(*                                                                           *)
(* BITBLAST_THEN consumes only word-level content; any atom it cannot expand *)
(* becomes a free proposition and the residue comes back SAT, so everything  *)
(* that is not word-level must be gone before the call.  The residue is      *)
(* presented as one closed implication so that no hypothesis is lost.        *)
(* ------------------------------------------------------------------------- *)

(* ------------------------------------------------------------------------- *)
(* 6a. Hypothesis-cone slicing before the blast (XV.B).                      *)
(*                                                                           *)
(* The certified close pays ~28 primitive inferences per bit-blasted         *)
(* subterm, and the blasted term is built from the *hypotheses*, not from    *)
(* the goal (IX.66: the word goal has 51 subterms at the bridge entry, the   *)
(* bit-blasted term ~1.99M).  So the cost is governed by the hypothesis set. *)
(*                                                                           *)
(* Slicing keeps the connected component of the goal under "shares a free    *)
(* variable with", transitively, seeded by the goal's free variables.  A     *)
(* hypothesis outside that component shares no variable, transitively, with  *)
(* the conclusion; proving `(conj S) ==> w` for S subset of the hypotheses   *)
(* and applying MP only to S still yields `|- w` with the same conclusion.   *)
(* A smaller hypothesis set makes the obligation *stronger*, never weaker,   *)
(* so dropping hypotheses cannot produce a false theorem -- it can only fail  *)
(* to close.  That is why the fallback below is mandatory for a              *)
(* *mathematical* failure and why an incompleteness result is a legitimate    *)
(* outcome, not a bug.  XVI.D classifies the failure first: a resource-      *)
(* exhausted attempt (out of memory, stack overflow, timeout, signal) is      *)
(* reported and re-raised, never retried against the larger full set.        *)
(*                                                                           *)
(* The criterion is syntactic (free-variable sharing), not semantic.  It is  *)
(* sound and deterministic; it is not complete, and it may keep hypotheses   *)
(* that are mathematically irrelevant.  It never drops one it cannot         *)
(* justify structurally, which is why a failure is a fallback.               *)
(*                                                                           *)
(* `TEKMERION_SLICE_CONTROL' exists only for the S3/XV.B3 refutation and for   *)
(* the class diagnostics: `keep-none' removes every hypothesis, `drop-largest' *)
(* removes the largest kept one, `drop-non-eq' keeps only equations, `drop-one' *)
(* removes the last kept one, and `only-true'/`drop-true'/`drop-nonoverlap'    *)
(* isolate one syntactic class on the full set.  Every one of them makes the  *)
(* obligation stronger and can only turn a success into a fallback; none can  *)
(* weaken what is proved.  Unset, the criterion is the one above.             *)
(* ------------------------------------------------------------------------- *)

let rec bridge_term_size tm =
  (match tm with
   | Comb(s,t) -> 1 + bridge_term_size s + bridge_term_size t
   | Abs(_,b) -> 1 + bridge_term_size b
   | _ -> 1)
in
let bridge_slice_control =
  try Sys.getenv "TEKMERION_SLICE_CONTROL" with Not_found -> ""
in
let bridge_slice_debug =
  try Sys.getenv "TEKMERION_SLICE_DEBUG" = "1" with Not_found -> false
in
(* `--mode phase' sets this, so a SLICE line names its task.  It is inert and  *)
(* unread in a normal answer, which prints no measurement lines at all.       *)
let bridge_slice_task = ref "unknown"
in
let bridge_slice_note fmt =
  Printf.ksprintf
    (fun s ->
       if !csat_mark_enabled then (print_string s; print_newline (); flush stdout))
    fmt
in
(* The connected component of the goal under "shares a free variable with",
   transitively, in the original order of `asl'.  Terms are compared
   structurally; `frees' returns the free `Var' nodes of a conclusion. *)
let bridge_slice_hyps hths w =
  let hs = Array.of_list hths in
  let n = Array.length hs in
  let fv = Array.map (fun th -> frees (concl th)) hs in
  let reach = ref (frees w) in
  let in_reach v = List.exists (fun x -> x = v) !reach in
  let kept = Array.make n false in
  let changed = ref true in
  while !changed do
    changed := false;
    for i = 0 to n - 1 do
      if not kept.(i) && List.exists in_reach fv.(i) then begin
        kept.(i) <- true;
        List.iter (fun v -> if not (in_reach v) then reach := v :: !reach) fv.(i);
        changed := true
      end
    done
  done;
  let out = ref [] in
  Array.iteri (fun i th -> if kept.(i) then out := th :: !out) hs;
  List.rev !out
in
(* The S3 control: one deliberate over-slice.  A no-op unless the environment
   asked for it.  `only-true', `drop-true', `drop-nonoverlap' and
   `drop-largest' are diagnostics: they apply to the full set (or, for
   `drop-largest', to one kept hypothesis), so the effect of one syntactic class
   can be isolated.  `full' disables the slice entirely; it exists only to
   re-measure the pre-slice (IX.63) baseline, which is the full obligation the
   SAT close had before IX.69, not a weakened one. *)
let bridge_has_nonoverlap th =
  List.exists
    (fun t -> try fst (dest_const t) = "nonoverlapping_modulo" with _ -> false)
    (find_terms (fun _ -> true) (concl th))
in
let bridge_slice_forced hths kept =
  match bridge_slice_control with
  | "full" -> hths
  | "keep-none" -> []
  | "drop-one" ->
      (match List.rev kept with [] -> [] | _ :: rest -> List.rev rest)
  | "drop-non-eq" -> List.filter (fun th -> is_eq (concl th)) kept
  | "drop-largest" ->
      (match kept with
       | [] -> []
       | h :: tl ->
           let sz th = bridge_term_size (concl th) in
           let big = List.fold_left (fun a b -> if sz b > sz a then b else a) h tl in
           List.filter (fun th -> not (th == big)) kept)
  | "only-true" -> List.filter (fun th -> concl th = `T`) hths
  | "drop-true" -> List.filter (fun th -> not (concl th = `T`)) hths
  | "drop-nonoverlap" -> List.filter (fun th -> not (bridge_has_nonoverlap th)) hths
  | _ -> kept
in
(* ------------------------------------------------------------------------- *)
(* 6a'. Failure taxonomy for the sliced attempt (XVI.D).                     *)
(*                                                                           *)
(* A failed slice has one of five outcomes.  Only one of them may retry the   *)
(* full hypothesis set:                                                       *)
(*                                                                           *)
(*   closed        the attempt returned a theorem; nothing to report.         *)
(*   mathematical  the slice was too small, and the failure carries a shape *)
(*                 on the explicit allow-list below (a SAT report or the     *)
(*                 named slice-too-strong marker); retry the full set.       *)
(*   unsupported   the input is outside the close's shape; report and stop.  *)
(*   resource      out of memory, stack overflow, timeout, or a signal       *)
(*                 death (exit >= 128, or 124 from a timeout wrapper);       *)
(*                 report and stop.  Retrying at a larger budget is a       *)
(*                 decision recorded elsewhere, never an automatic retry.     *)
(*   internal      a kernel/procedure sanity failure, a Failure whose text    *)
(*                 is not on the allow-list (a broken rewrite, a missing     *)
(*                 lemma, a violated invariant all look like this), or an    *)
(*                 unknown exception; report and re-raise.                    *)
(*                                                                           *)
(* A generic `Failure' is *not* evidence of a mathematical failure.  Only a   *)
(* message matching a recognised mathematical shape retries; everything else *)
(* is internal and propagates.                                               *)
(*                                                                           *)
(* Classification is a separate, pure function so it can be tested outside   *)
(* HOL Light: `tests/bridge_failure_selftest.sh` extracts the block between  *)
(* the markers below and runs it with plain OCaml.                           *)
(* ------------------------------------------------------------------------- *)

(* BEGIN BRIDGE_FAILURE_STANDALONE *)
let bridge_failure_has_prefix p s =
  let lp = String.length p in
  String.length s >= lp && String.sub s 0 lp = p
in
let bridge_failure_contains needle s =
  let ln = String.length needle and n = String.length s in
  let rec go i =
    if i + ln > n then false
    else if String.sub s i ln = needle then true
    else go (i + 1) in
  ln = 0 || go 0
in
(* The *allow-list* of recognised mathematical failure shapes.  A failure    *)
(* retries the full hypothesis set only when its message matches one of      *)
(* these; `None' means "not a recognised mathematical failure".              *)
(*                                                                           *)
(*   solver-sat        cadical reported SATISFIABLE (exit 10): the slice was *)
(*                     too strong to prove, which is a mathematical outcome. *)
(*   slice-too-strong  an explicit marker that a slice obligation was a     *)
(*                     strictly stronger instance of the goal.              *)
let bridge_math_failure_shape s =
  if bridge_failure_has_prefix "CSAT: cadical did not report UNSAT, exit 10" s
  then Some "solver-sat"
  else if bridge_failure_contains "SATISFIABLE" s then Some "solver-sat"
  else if bridge_failure_has_prefix "SLICE_TOO_STRONG" s then
    Some "slice-too-strong"
  else None
in
(* [IX.78] The classifier returns a portable triple `(kind, detail, limit)'
   with `kind' one of "mathematical", "unsupported", "resource", "internal".
   It used polymorphic variants, which cannot live in this file: the emitted
   answer is preprocessed by HOL Light's camlp5r (revised syntax), where a
   backtick starts a term quotation, so a variant constructor is a parse error
   rather than a value.  The same block is also compiled by plain OCaml in
   `tests/bridge_failure_selftest.sh'.  A string-tagged tuple is the only
   representation that both readers accept.  (Taken from
   `wip/xvi-f2-carry-range' and verified by building an answer, not assumed.) *)
let bridge_failure_class ?(timeout=false) (e:exn) =
  let has_prefix = bridge_failure_has_prefix in
  let exit_code s =
    let needle = "exit " and n = String.length s in
    let ln = String.length needle in
    let rec find i =
      if i + ln > n then None
      else if String.sub s i ln = needle then Some (i + ln)
      else find (i + 1) in
    match find 0 with
    | None -> None
    | Some j ->
        let rec digits k =
          if k < n && s.[k] >= '0' && s.[k] <= '9' then digits (k + 1) else k in
        let k = digits j in
        if k = j then None
        else (try Some (int_of_string (String.sub s j (k - j))) with _ -> None) in
  let classify e =
    match e with
    | Out_of_memory -> ("resource", "memory", "address space (RLIMIT_AS)")
    | Stack_overflow -> ("resource", "stack", "OCaml stack limit")
    | Sys.Break -> ("resource", "interrupt", "Sys.Break")
    | Invalid_argument s -> ("unsupported", s, "")
    | Failure s ->
        let unsupported = "unsupported:" in
        if has_prefix unsupported s then
          ("unsupported",
           String.sub s (String.length unsupported)
             (String.length s - String.length unsupported), "")
        else if has_prefix "CSAT_PROVE: Sanity check" s ||
                has_prefix "CSAT_REFUTE: Sanity check failure" s then
          ("internal", s, "")
        else
          (match exit_code s with
           | Some 124 -> ("resource", "timeout", "exit 124")
           | Some rc when rc >= 128 ->
               ("resource", "signal", "exit " ^ string_of_int rc)
           | _ ->
               (match bridge_math_failure_shape s with
                | Some _ -> ("mathematical", s, "")
                | None -> ("internal", "unrecognised Failure: " ^ s, "")))
    | e -> ("internal", Printexc.to_string e, "") in
  if timeout then ("resource", "timeout", "wall-clock budget")
  else classify e
in
(* The fallback counter is part of the tested surface: a resource exhaustion
   must leave it at zero. *)
let bridge_fallback_count = ref 0
in
let bridge_slice_retry ~task ~kept ~total ~attempt ~fallback ~note =
  try attempt ()
  with e ->
    (match bridge_failure_class e with
     | ("mathematical", _, _) ->
         note (Printf.sprintf "SLICE fallback=%s reason=mathematical kept=%d/%d"
                 task kept total);
         incr bridge_fallback_count;
         fallback ()
     | ("unsupported", what, _) ->
         note (Printf.sprintf "CSAT unsupported=%s kept=%d/%d" what kept total);
         raise e
     | ("resource", which, limit) ->
         note (Printf.sprintf "CSAT capped=%s limit=%s kept=%d/%d"
                 which limit kept total);
         raise e
     | ("internal", why, _) ->
         note (Printf.sprintf "CSAT internal=%s" why);
         raise e
     | (_, _, _) -> raise e)
in
(* END BRIDGE_FAILURE_STANDALONE *)

let BRIDGE_CSAT_TAC : tactic =
  fun (asl,w) ->
    let hths = map snd asl in
    let total = List.length hths in
    let component = bridge_slice_hyps hths w in
    if bridge_slice_debug then
      List.iteri
        (fun i th ->
           let tm = concl th in
           let s = string_of_term tm in
           let s = if String.length s > 240 then String.sub s 0 240 ^ "..." else s in
           bridge_slice_note "SLICE_HYP %d/%d kept=%d size=%d frees=%d %s"
             (i + 1) total (if List.memq th component then 1 else 0)
             (bridge_term_size tm) (List.length (frees tm)) s)
        hths;
    let kept = bridge_slice_forced hths component in
    let keptn = List.length kept in
    bridge_slice_note "SLICE kept=%d/%d task=%s" keptn total !bridge_slice_task;
    (* The old tail was `MP_TAC th THEN ASM_REWRITE_TAC[]'.  That rewrites the
       antecedents away but leaves `w` itself as the goal, so the tactic
       reported success while never closing anything (measured: the four SAT
       refutations all succeeded and four goals remained).  Chaining MP with
       the produced assumption theorems yields `|- w` directly. *)
    let close hs =
      let imp = itlist (fun a b -> mk_imp(a,b)) (map concl hs) w in
      let th = prove(imp, CSAT_TAC) in
      List.fold_left (fun acc hth -> MP acc hth) th hs in
    let th' =
      if keptn = total then close hths
      else
        bridge_slice_retry
          ~task:(!bridge_slice_task) ~kept:keptn ~total
          ~attempt:(fun () -> close kept)
          ~fallback:(fun () -> close hths)
          ~note:(fun s -> bridge_slice_note "%s" s) in
    ACCEPT_TAC th' (asl,w)
in
(* everything that precedes the SAT call, on the goal *)
let BRIDGE_PREPARE_TAC (expand:tactic) : tactic =
  fun g ->
    (BRIDGE_SPLIT_CONDITIONS_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV) g
in
let BRIDGE_FINISH_TAC expand : tactic =
  fun g -> (BRIDGE_PREPARE_TAC expand THEN BRIDGE_CSAT_TAC) g
in
(* the same, keeping every branch condition as a hypothesis *)
let BRIDGE_FINISH_KEEP_TAC expand : tactic =
  fun g ->
    (BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV THEN
     BRIDGE_CSAT_TAC) g
in
(* ------------------------------------------------------------------------- *)
(* 6b. The algebraic close (IX.70, recovering the IX.67 WIP of 0336cb2).     *)
(*                                                                           *)
(* STATUS (IX.70): EXPERIMENTAL, OPT-IN, DOES NOT CLOSE.  Recovered and      *)
(* repaired, this route still fails on `arm/add_p25519' (Stack_overflow in   *)
(* `ASM_INT_ARITH_TAC' on the first residual; the verbatim goal and          *)
(* hypotheses are in `research/receipts/ix70-algebraic-close.md').  The      *)
(* mathematics below is sound (rewrites and a proof-producing decision       *)
(* procedure only; no new axioms, no CHEAT_TAC), and the same linear system  *)
(* *is* closed by `INT_ARITH' when the top carry's integrality is supplied   *)
(* as a disjunction (receipt, probe `close1_full_c8', 0.48 s).  The blocker   *)
(* is the procedure/encoding at this size, not a missing identity.  The      *)
(* emitter therefore selects this entry point only when                 *)
(* `TEKMERION_ALG_CLOSE=<task id>' is set; default answers are unchanged.    *)
(* The generic fix is the carry-conservation lemma of XV.E1, not a bigger    *)
(* call to `INT_ARITH' (XV.D1).                                             *)
(*                                                                           *)
(* The residue `BRIDGE_CSAT_TAC' decides is a *value-level* identity: every   *)
(* fact it needs is a library lemma about `val', plus linear arithmetic over  *)
(* the limb values.  Bit-blasting is not required.  The obligation is         *)
(*                                                                           *)
(*   &(val (word_add M N)) = &(val W)                  (no correction),      *)
(*   &(val (word_sub (word_add M N) (word p))) = &(val W)  (correction),     *)
(*                                                                           *)
(* where `M', `N' and `W' are word_join nestings of the limb words, together  *)
(* with the accumulator's per-limb equations and the input range conditions.  *)
(* The route is: expand the joins into weighted `val' sums, expand the        *)
(* machine add/sub through `INT_VAL_WORD_ADD_CASES'/                        *)
(* `INT_VAL_WORD_SUB_CASES' (which state the wrap as a conditional), split    *)
(* the conditionals, read the branch's boolean carry flags into their         *)
(* `bitval' values, add the word-domain bounds `0 <= val w < 2^dimindex', and  *)
(* hand the result to integer arithmetic -- which is where it stops.          *)
(* Nothing depends on the limb width or the number of limbs: the recursion is *)
(* the join nesting and the coefficients come out of the goal.  Only the      *)
(* modulus numeral is supplied by the caller, exactly as in the SAT path.     *)
(*                                                                           *)
(* Differences from the unverified IX.67 WIP are marked [IX.70]; each was     *)
(* needed to make the route *reach* the arithmetic and each is a generic      *)
(* step, not a p25519 special case.                                          *)
(* ------------------------------------------------------------------------- *)

(* |- val(join x y) = 2 EXP k * val x + val y, unconditionally, at the width
   the join actually has.  BRIDGE_VAL_JOIN_STEP already discharges the
   dimindex side condition.  TOP_DEPTH: the rewrite produces new `val ...'
   subterms on its right-hand side, so a nested join only unfolds completely
   if the result is visited again. *)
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
(* |- val(word n) = n for a numeral n that fits the word, at that word's
   width.  VAL_WORD_EQ is the library lemma; only its side condition is
   discharged here, numerically. *)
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
(* `bit (w-1) x' (the x86 correction tests the top bit) as a bound on `val x'.
   `MSB_VAL' states the index as `dimindex(:N) - 1', which does not match the
   reduced numeral in the goal, so the instance is built at the word's own type
   and reduced; the reduction is on the *num* form (`MSB_VAL'), because
   `DEPTH_CONV' over `MSB_INT_VAL''s `&2 pow k' recurses without bound
   (measured: stack overflow). *)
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
(* [IX.70] The WIP normalised the assumptions only through the shifts and
   never rewrote the machine add/sub or the unsigned comparisons.  Two
   consequences, both measured on arm/add_p25519:
     - `word_ult s x \/ word_ule pw s' (the correction condition) stayed a
       word-level disjunction and the arithmetic could not use it;
     - the goal kept `&(val (word_add ...))' opaque, so the wrap-around case of
       `INT_VAL_WORD_ADD_CASES' was never available to the procedure.
   The normalisation below is generic: it is a confluence-free rewrite to the
   integer fragment, run on the goal and every assumption. *)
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
(* [IX.70] A branch condition kept as a boolean fact (for example
   `carry_s13') also fixes the value of `bitval carry_s13'.  The WIP left the
   two unrelated, so an impossible branch such as "the select took the
   corrected word but ref_add did not correct" was not refutable.  The rewrite
   uses the branch fact *as an assumption* (not via `prove', which would have
   to discharge it), so it is contextual and always available here. *)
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
(* [IX.70] INT_ARITH/ARITH_RULE reason over the *reals* (the error text is
   `linear_ineqs: no contradiction'): `0 <= c <= 1' does not make a carry
   integral, so the procedure cannot conclude `c = 0' even though the chain
   forces it.  The fix is to case-split the one carry whose integrality is
   load-bearing -- the carry *out of the most significant limb's addition*,
   i.e. the carry with the limb weight 2^k on the side of the hypothesis that
   also contains the highest-weighted input atom.  In every branch here the
   corrected carry (the selection flag) is already decided by a branch fact, so
   only the raw add's top carry remains.  The rule is structural: no limb
   width and no numeral is named.  Splitting every undecided bitval instead is
   exponential in the number of carries and was measured to exhaust memory on
   this obligation. *)
let BRIDGE_NUM_OF_COEF t =
  try Some(dest_numeral t) with _ -> None
in
(* weight of `atom' in `tm', counting numerals as multipliers: the nested form
   2^k*(2^k*(2^k*a+b)+c)+d gives a the weight 2^(3k). *)
let rec BRIDGE_TERM_WEIGHT atom tm =
  if aconv tm atom then Num.num_of_int 1
  else match tm with
    | Comb(Comb(Const("int_add",_), a), b) ->
        Num.add_num (BRIDGE_TERM_WEIGHT atom a) (BRIDGE_TERM_WEIGHT atom b)
    | Comb(Comb(Const("int_mul",_), a), b) ->
        (match BRIDGE_NUM_OF_COEF (rand a) with
         | Some k -> Num.mult_num k (BRIDGE_TERM_WEIGHT atom b)
         | None -> BRIDGE_TERM_WEIGHT atom b)
    | Comb(_, x) -> BRIDGE_TERM_WEIGHT atom x
    | Abs(_, x) -> BRIDGE_TERM_WEIGHT atom x
    | _ -> Num.num_of_int 0
in
let BRIDGE_VAL_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("val",_),_) -> true
    | _ -> false) tm
in
let BRIDGE_BITVAL_COEF_PAIRS tm =
  let prods = find_terms (fun t -> match t with
    | Comb(Comb(Const("int_mul",_), Comb(Const("int_of_num",_), n)),
           Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)))
        when is_numeral n -> true
    | _ -> false) tm in
  let bare = find_terms (fun t -> match t with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
    | _ -> false) tm in
  List.fold_right (fun t acc ->
    match BRIDGE_NUM_OF_COEF (rand(rand(rator t))) with
    | Some k -> (rand(rand(rand t)), k) :: acc
    | None -> acc) prods
   (List.map (fun t -> (rand(rand t), Num.num_of_int 1)) bare)
in
let BRIDGE_MAX_COEF pairs =
  let better ((_,k) as a) ((_,k') as b) = if Num.le_num k k' then b else a in
  match pairs with [] -> None | h :: tl -> Some(List.fold_left better h tl)
in
let BRIDGE_DECIDED_BITVAL asl b =
  List.exists (fun (_,th) -> concl th = b || concl th = mk_neg b) asl
in
(* [IX.70] `ASM_INT_ARITH_TAC' quantifies over *every* assumption.  The
   non-arithmetic ones (`nonoverlapping_modulo ...', which mentions `val z',
   and the bare branch booleans already consumed by the bitval step) are not
   needed and were measured to push the procedure into a stack overflow.
   Dropping an assumption can only strengthen the goal. *)
let BRIDGE_HAS_INT tm =
  List.exists (fun s -> match s with
    | Comb(Const("int_of_num",_),_) -> true
    | _ -> false) (find_terms (fun _ -> true) tm)
in
let BRIDGE_DISCARD_IRRELEVANT_TAC : tactic =
  let irrelevant th =
    let t = concl th in
    t = `T` || not (BRIDGE_HAS_INT t) in
  fun (asl,w) ->
    ALL_TAC (List.filter (fun (_,th) -> not (irrelevant th)) asl, w)
in
let BRIDGE_INT_REDUCE_TAC : tactic =
  fun g ->
    (RULE_ASSUM_TAC (CONV_RULE INT_REDUCE_CONV) THEN
     CONV_TAC INT_REDUCE_CONV) g
in
let BRIDGE_SPLIT_TOP_CARRY_TAC : tactic =
  fun (asl,w) ->
    let hyps = List.map (fun (_,th) -> concl th) asl in
    let atoms = setify (List.concat (List.map BRIDGE_VAL_ATOMS hyps)) in
    let maxabs x =
      List.fold_left (fun a t ->
        let k = BRIDGE_TERM_WEIGHT x t in if Num.le_num a k then k else a)
        (Num.num_of_int 0) hyps in
    let scored = List.map (fun x -> (x, maxabs x)) atoms in
    (match BRIDGE_MAX_COEF scored with
     | None -> ALL_TAC (asl,w)
     | Some(msatom, _) ->
        let carriers = List.concat (List.map (fun t ->
          if List.exists (fun s -> aconv s msatom) (BRIDGE_VAL_ATOMS t)
          then BRIDGE_BITVAL_COEF_PAIRS t else []) hyps) in
        let carriers = List.filter
          (fun (b,_) -> not (BRIDGE_DECIDED_BITVAL asl b)) carriers in
        (match BRIDGE_MAX_COEF carriers with
         | None -> ALL_TAC (asl,w)
         | Some(b, _) ->
             (ASM_CASES_TAC b THENL
               [BRIDGE_DECIDE_BITVALS_TAC THEN BRIDGE_INT_REDUCE_TAC THEN ALL_TAC;
                BRIDGE_DECIDE_BITVALS_TAC THEN BRIDGE_INT_REDUCE_TAC THEN ALL_TAC]) (asl,w)))
in
(* The linear decision procedure sees `&(val w)' and `&(bitval b)' as atoms of
   unknown sign.  They are not: a `val' is in [0, 2^dimindex) and a `bitval' is
   0 or 1.  The WIP supplied only the lower bound of `val' and the two bitval
   bounds; without `val w < 2^dimindex' the carries of the accumulator chain
   are not pinned, and the overflow branches of the add cannot be refuted
   (measured: `linear_ineqs: no contradiction'). *)
let BRIDGE_INT_ATOMS tm =
  find_terms (fun t -> match t with
    | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> true
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
    | _ -> false) tm
in
let BRIDGE_INT_LE a b = mk_comb(mk_comb(`(<=):int->int->bool`, a), b)
in
let BRIDGE_INT_LT a b = mk_comb(mk_comb(`(<):int->int->bool`, a), b)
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
(* &(val w) < &2 pow dimindex at the width `w' actually has: the library's
   INT_VAL_BOUND, instantiated and reduced to a numeral (dimindex(:64) left
   unreduced makes the atom opaque to the integer procedure). *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.2b The top-bit mask (IX.83).                                           *)
(*                                                                           *)
(* `sub_p25519' and `neg_p25519' end with `AND x (2 EXP 255 - 1)' at the word *)
(* level, which is `val(word_and x (word(2^(w-1)-1)))'.  As an integer atom  *)
(* that is `val x MOD 2^(w-1)', and the linear prover has no MOD: the       *)
(* aggregate close cannot relate it to `val x'.  It does not have to: for a  *)
(* `w'-bit word `val x < 2^w = 2 * 2^(w-1)', so the top bit is either clear *)
(* (the truncated value is `val x') or set (it is `val x - 2^(w-1)').  Both  *)
(* directions are proved from `VAL_WORD_AND_MASK_WORD' and `MOD_CASES'; the  *)
(* tactic below case-splits on `val x < 2^(w-1)' and assumes the matching    *)
(* *equation*, not a disjunction: an added disjunction would be re-found by  *)
(* `BRIDGE_SPLIT_INT_DISJ_TAC' (which leaves the hypothesis in place) and    *)
(* split forever.  Nothing here names a curve or an instruction.             *)
(* ------------------------------------------------------------------------- *)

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
(* the `val(word_and x (word m))' atom and its argument, when the numeral    *)
(* mask is the low `w-1' bits of a `w'-bit word.  Any other mask is left     *)
(* alone (it is not a top-bit truncation).                                   *)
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
let bridge_has_top_mask tm =
  bridge_mask_atoms tm <> []
in
(* case-split the top bit of every masked limb and assume the equation it    *)
(* determines, so the linear close sees `val(mask)' as an affine function of *)
(* `val x' in each branch.                                                    *)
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
      (* the boolean case becomes an *integer* bound as well, so the close can
         bound the written word by `2^(w-1)' in the low case and `2^(w-1)'
         from below in the high case. *)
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
(* ------------------------------------------------------------------------- *)
(* 6c. The oracle close (IX.78).                                             *)
(*                                                                           *)
(* IX.70 handed the whole residue to `ASM_INT_ARITH_TAC' and it exhausted the   *)
(* stack.  The receipt isolated the reason: the procedure is a *rational*     *)
(* linear prover, the accumulator carries are integers bounded by 0 and 1,    *)
(* and nothing in the 60-hypothesis encoding lets it use that.  The human     *)
(* s2n-bignum proof does three things instead (see                            *)
(* `.bench/human-baseline/arm/proofs/bignum_add_p25519.ml'): it identifies    *)
(* the top carry as a *flag* over the specification's own comparison         *)
(* (`FLAG_FROM_CARRY_LE'), it collapses the limb equations with a            *)
(* carry-conservation rule (`GEN_DECARRY_RULE'), and only then calls a        *)
(* linear prover.                                                            *)
(*                                                                           *)
(* This section does the same, without naming a curve, a width or a limb      *)
(* count:                                                                    *)
(*                                                                           *)
(*   1. Linearise every integer hypothesis into an exact rational form        *)
(*      `sum (k_i * atom_i) + c = 0' (or `<=`/`<`), atoms being the opaque     *)
(*      terms `&(val w)' and `&(bitval b)'.  Anything non-linear is dropped.  *)
(*   2. Eliminate the atoms that do *not* occur in the goal, by exact          *)
(*      Gauss-Jordan.  What is left are the *aggregate* identities -- the      *)
(*      carry-conservation lemmas of `XV.E1' for this instance -- and the      *)
(*      definitions of the eliminated atoms in terms of the goal's atoms.      *)
(*      The elimination multiplies rows by each other's pivot coefficient, so  *)
(*      every coefficient stays an integer: no division is introduced.         *)
(*   3. The oracle: for each carry atom that survives, ask the *linear          *)
(*      relaxation* (the same rational procedure `INT_ARITH' runs, but on the   *)
(*      reduced system and only the hypotheses whose atoms it mentions) for a   *)
(*      pinning value `c = 0' or `c = 1'.  A success is the solver's decision    *)
(*      and yields the *proof* of the fact, so nothing is asserted.  A failure  *)
(*      is reported as `undetermined' and the close simply proceeds without it. *)
(*      The decision is per theorem: it is read from this goal's terms, its     *)
(*      bounds and this system's elimination, never from a per-class template.  *)
(*   4. Hand the residual -- the aggregate rows, the emitted facts and the      *)
(*      integer hypotheses -- to the linear prover.  The system it now sees has *)
(*      two or three equations, not sixty.                                     *)
(*                                                                           *)
(* The old route (`BRIDGE_SPLIT_TOP_CARRY_TAC' + `ASM_INT_ARITH_TAC') is kept   *)
(* below and is no longer called; it is the IX.70 attempt, recorded in          *)
(* `research/receipts/ix70-algebraic-close.md'.                                *)
(* ------------------------------------------------------------------------- *)

let bridge_int_add_tm = `(+):int->int->int`
and bridge_int_mul_tm = `(*):int->int->int`
and bridge_int_neg_tm = `(--):int->int`
and bridge_int_of_num_tm = `int_of_num:num->int`
in
(* an integer literal, negative ones as `-- &|k|' *)
let bridge_int_lit k =
  let m = mk_comb(bridge_int_of_num_tm, mk_numeral (Num.abs_num k)) in
  if Num.lt_num k num_0 then mk_comb(bridge_int_neg_tm, m) else m
in
(* ------------------------------------------------------------------------- *)
(* 6c.1 Sparse exact rational linear forms.                                   *)
(* ------------------------------------------------------------------------- *)

let bridge_lf_coeff t xs =
  try snd (List.find (fun (u,_) -> aconv u t) xs) with Not_found -> num_0
in
(* the coefficient of an atom in a form (a form is `(sparse, constant)') *)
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
(* a numeral coefficient: `&k' is `int_of_num (&k)', and `-- &k' (the form  *)
(* `bridge_lf_term' emits for a negative coefficient) is its negation.  The   *)
(* negated-literal case is needed for the aggregate to be re-linearisable: the *)
(* canonical flat form spells `-3 * x' as `-- &3 * x', and a parser that only *)
(* knows `&k' would report the aggregate as non-linear.                    *)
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
(* the row of an integer equation, `lhs - rhs = 0' *)
let bridge_lf_row_of_thm th =
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:int` then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None
in
(* the integer hypotheses, as (theorem, linear form >= 0 / > 0, strict) *)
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
(* build `sum k_i * x_i' as one int term *)
let bridge_lf_term (xs,c) =
  let prods = List.map (fun (t,k) ->
      if Num.eq_num k num_1 then t
      else mk_binop bridge_int_mul_tm (bridge_int_lit k) t) xs in
  let all = if Num.eq_num c num_0 then prods else prods @ [bridge_int_lit c] in
  match all with
  | [] -> bridge_int_lit num_0
  | t::ts -> List.fold_left (fun a b -> mk_binop bridge_int_add_tm a b) t ts
in
(* the equation `sum k_i * x_i + c = 0' in the shape `lhs = rhs' *)
let bridge_lf_eq (xs,c) =
  mk_eq(bridge_lf_term (xs, num_0), bridge_int_lit (Num.minus_num c))
in
(* ------------------------------------------------------------------------- *)
(* 6c.2 Exact Gauss-Jordan over the integer hypotheses.                       *)
(*                                                                           *)
(* Rows are `(id, support, form)' with `form = 0'.  A variable is *internal*  *)
(* when it does not occur in the goal.  Internal variables are eliminated     *)
(* one at a time, from every row *and every definition already found*, so a   *)
(* definition is always expressed in the final free atoms.  The elimination   *)
(* is `k2 * row2 - k1 * row1', which keeps integer coefficients.              *)
(* ------------------------------------------------------------------------- *)

let bridge_lf_in_goal keep t = List.exists (aconv t) keep
in
(* the carry atoms, first in the elimination order, so that each carry of a
   chain is a pivot in its own definition *)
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
  (* replace each row by `kv * row - k * pivot', carrying the pivot's support *)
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
  (* eliminate the new pivot `v' from an older definition, keeping integers *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.3a The interval relaxation.                                            *)
(*                                                                           *)
(* `INT_ARITH' on a *false* bound is expensive (it searches for a            *)
(* contradiction that is not there: measured Stack_overflow after ~18 s on   *)
(* `carry_s3 < 1', and one 12 G cap firing in the third bridge of           *)
(* arm/add_p25519).  So the oracle does not ask the procedure whether a       *)
(* value holds; it *computes* the rational interval first, with exact        *)
(* arithmetic, and asks only for the bounds it already knows are true.       *)
(*                                                                           *)
(* The engine is interval arithmetic over the linear forms, with one          *)
(* relational hypothesis used per bound.  That is what is needed: the top    *)
(* carry of an add is bounded by `M + N < B^n', a fact about a *sum* of      *)
(* atoms, not by any single atom's bound.                                    *)
(* ------------------------------------------------------------------------- *)

(* Bounds are (value, strict), meaning `x > value' when strict and
   `x >= value' otherwise.  `None' has *two* meanings and they must not be
   confused (XIX.A):

   - in a *join* of constraints on the same quantity it means "no constraint"
     (=-inf for a lower bound, =+inf for an upper bound), which is the identity
     of max/min;
   - for a *sum* it means "unknown", and it must propagate.  `0 <= x <= 3' and
     an unbounded y must give an unbounded x+y, never a coincidental 0.

   No variant type: this file is also read by camlp5r.  The block below is
   extracted verbatim by tests/interval_engine_selftest.sh and checked against
   brute-force enumeration. *)
(* BEGIN BRIDGE_INTERVAL_STANDALONE *)
(* Join of two constraints on the *same* quantity: max of lower bounds, min of
   upper bounds.  Used only by bridge_direct_bounds (two hypotheses about one
   atom) and bridge_hi (two derivations of an upper bound for one form). *)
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
(* Addition of bounds for a *sum*: x in A and y in B give x+y in A+B, so the
   endpoints add and the strictness is inherited (x > a and y > b give
   x+y > a+b).  A missing endpoint is *unknown* and stays unknown: dropping it
   would treat an unbounded summand as 0. *)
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
(* contribution of one atom with coefficient k to (lo,hi): k*x is increasing
   for k > 0, decreasing for k < 0 (the two endpoints swap), and the zero
   contribution for k = 0 is the exact point 0, whatever the atom's bounds. *)
let bridge_bound_contrib k (l,h) =
  let scale b = match b with
    | None -> None
    | Some(v,s) -> Some(Num.mult_num k v, s) in
  if Num.eq_num k num_0 then (Some(num_0,false), Some(num_0,false))
  else if Num.lt_num num_0 k then (scale l, scale h)
  else (scale h, scale l)
in
(* bounds of a sum of scaled atoms plus a constant.  This is *addition* at
   every step, not a join; `lookup' supplies the one-atom table. *)
let bridge_bounds_of_terms lookup c terms =
  List.fold_left (fun (lo,hi) (t,k) ->
      let (cl,ch) = bridge_bound_contrib k (lookup t) in
      (bridge_bound_add_lo lo cl, bridge_bound_add_hi hi ch))
    ((Some (c,false)), (Some (c,false))) terms
in
(* END BRIDGE_INTERVAL_STANDALONE *)

(* direct one-atom bounds from the hypotheses: a form with one variable and a
   constant is a lower bound when its coefficient is positive, an upper bound
   when it is negative.  Two hypotheses about the *same* atom are two
   constraints on one quantity, so this is a join (max lower, min upper), and
   `None' here means "this hypothesis gives no bound", the join identity. *)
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
(* bounds of a linear form from the one-atom table.  The form is a *sum*, so
   the scaled contributions are added (bridge_bounds_of_terms); the join is
   only used for the relational bound in bridge_hi. *)
let bridge_form_bounds tbl (xs,c) =
  bridge_bounds_of_terms (bridge_lookup_bound tbl) c xs
in
(* upper bound of a form, using one relational hypothesis; `None' if none
   applies.  `t = alpha * f + rest' where `f' shares a proportional part. *)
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
             (* alpha < 0 and f > 0 (or >= 0): alpha*f < 0 (strict if f strict) *)
             if strict then Some (v,true) else Some (v,s)
         | None -> None) in
  List.fold_left (fun acc ineq ->
      match acc with
      | Some _ -> acc
      | None -> try_one ineq) None ineqs
in
(* two independent derivations of an *upper* bound for the same form; the
   tighter one wins, so this is a join (min), and `None' is +inf. *)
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
(*                                                                           *)
(* The *linear relaxation* of the system is the equations plus the interval   *)
(* bounds read as rationals; the procedure that decides its consequences is   *)
(* the same one `INT_ARITH' uses.  It is consulted only on a *reduced*        *)
(* system (the definition of the atom, and the hypotheses all of whose atoms  *)
(* occur in that definition), so a negative answer is cheap and cannot        *)
(* wander into the 60-hypothesis search that exhausted the stack under       *)
(* IX.70.                                                                     *)
(* ------------------------------------------------------------------------- *)

let bridge_lf_atoms form = List.map fst (fst form)
in
let bridge_atom_in atoms u = List.exists (aconv u) atoms
in
(* the hypotheses whose atoms are all among `atoms' *)
let bridge_cone atoms ineqs =
  List.filter (fun (_,f,_) -> List.for_all (bridge_atom_in atoms) (bridge_lf_vars f))
    ineqs
in
let bridge_mk_imps sups goal =
  itlist (fun a b -> mk_imp(a,b)) (List.map concl sups) goal
in
(* remove the `+ &0' and `-- &1 *' artefacts the normalisation leaves behind;
   they are semantically inert but multiply the linear forms the prover
   builds. *)
let bridge_int_clean_rules =
  [INT_ADD_LID; INT_ADD_RID; INT_MUL_LID; INT_MUL_RID;
   INT_MUL_LZERO; INT_MUL_RZERO; INT_NEG_LMUL; INT_MUL_LNEG; INT_NEG_NEG;
   INT_NEG_0]
in
let bridge_clean_th th = REWRITE_RULE bridge_int_clean_rules th
in
(* A *deep* flattening conversion: every integer subterm is replaced by the
   canonical `sum k_i * atom_i + c' built from its linear form.  The IX.70
   residue is full of nested `B * (B * (B * a + b) + c) + d' coefficients, and
   the rational prover's monomial expansion of those is what exhausted the
   stack; the flat form `B^3 * a + B^2 * b + B * c + d' is decided in 0.2 s
   (probe `A_zero', `research/receipts/ix78-oracle-arithmetic-close.md').
   Each rewrite is proved by `INT_RING', so nothing is asserted. *)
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
let bridge_clean_tm tm =
  try snd (dest_eq (concl (REWRITE_CONV bridge_int_clean_rules tm)))
  with _ -> tm
in
let bridge_bitval_bool t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None
in
(* The fallback close: case-split every *still undetermined* carry (the oracle
   has already decided the pinned ones), reduce `&(bitval b)' with
   BITVAL_CLAUSES, and let linear arithmetic see only the val atoms.  This is
   the IX.70 route done on the *reduced* system -- the oracle has already
   removed the carry whose integrality is load-bearing, and the residual is
   flat -- so the split is small and each branch is a pure value equation. *)
let bridge_split_close ants goal =
  let bools = List.fold_left (fun acc th ->
      List.fold_left (fun acc t ->
          match bridge_bitval_bool t with
          | Some b when not (List.exists (aconv b) acc) -> b :: acc
          | _ -> acc)
        acc (find_terms (fun _ -> true) (concl th))) [] ants in
  let bools = List.rev bools in
  let tac =
    EVERY (List.map (fun b ->
        ASM_CASES_TAC b THEN ASM_REWRITE_TAC[BITVAL_CLAUSES]) bools)
    THEN INT_ARITH_TAC in
  prove(bridge_mk_imps ants goal, tac)
in
let bridge_prove_from sups goal =
  let th = prove(bridge_mk_imps sups goal, INT_ARITH_TAC) in
  List.fold_left (fun acc h -> MP acc h) th sups
in
(* try `v = k' from the definition and the cone; returns the proof or None *)
let bridge_try_value def_th cone v k =
  let ants = def_th :: List.map (fun (th,_,_) -> th) cone in
  try
    let goal = mk_eq(v, bridge_int_lit k) in
    let th = prove(bridge_mk_imps ants goal, INT_ARITH_TAC) in
    Some(List.fold_left (fun acc h -> MP acc h) th ants)
  with _ -> None
in
(* facts for every carry that is the pivot of a definition.  The *decision*
   comes from the exact interval relaxation above; the procedure is asked only
   to *prove* a value the relaxation already pinned. *)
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
(* `0', `1' or `None', from `k * v + rest = 0' and the interval relaxation *)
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
    (* v = -rest/k : v < 1 <=> rest > -k ; v > 0 <=> rest < 0 *)
    (if bridge_val_gt rest_lo (Num.minus_num k) && bridge_val_ge lo_v num_0
     then Some num_0
     else if bridge_val_lt rest_hi num_0 && bridge_val_le hi_v one
     then Some one else None)
  else
    (* v = rest/(-k) : v < 1 <=> rest < -k ; v > 0 <=> rest > 0 *)
    (if bridge_val_lt rest_hi (Num.minus_num k) && bridge_val_ge lo_v num_0
     then Some num_0
     else if bridge_val_gt rest_lo num_0 && bridge_val_le hi_v one
     then Some one else None)
in
let bridge_oracle_facts defs ineqs all_hyps =
  let tbl = bridge_direct_bounds ineqs in
  let out = ref [] in
  (* XXX.C: a fact the pre-split hoist already assumed (`aconv` on `v = &0' /
     `v = &1') is inherited by this branch; re-proving it by relaxation is pure
     repetition.  The match is only against a hypothesis already in scope, so no
     kernel step and no new assumption is introduced; no match is the old
     behaviour. *)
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
                 (* the relaxation's interval said so, but the procedure could
                    not prove it from the local cone; the *tactic* is the
                    arbiter, so the fact is not emitted. *)
                 bridge_slice_note
                   "ORACLE undetermined %s why=not-proved-from-cone"
                   (string_of_term v)))
      end) defs;
  List.rev !out
in
(* ========================================================================= *)
(* 6c.2c The zero test: `word_join' and `word_or' agree on being zero.        *)
(*                                                                           *)
(* A complement routine tests its input for zero with an OR of its limbs,    *)
(* while the reference function's guard is an equality on the whole word     *)
(* built by `word_join'.  BITBLAST does not connect those two encodings       *)
(* (measured: `word_join a b = word 0 ==> word_or a b = word 0' comes back    *)
(* SATISFIABLE), so the link is made here, as a word identity valid for every *)
(* width and every pair of limbs.  The algebraic close needs the same link:  *)
(* the chain equations say `sum + n = p`, and the reference's guard says      *)
(* `n = 0'; without the fold the machine's `val(or n) != 0' branch is not     *)
(* refutable.  No curve constant occurs below.                               *)
(* ========================================================================= *)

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
(* the same statement instantiated at the actual limb/result widths, so the
   width side condition is discharged here and the rewrite needs no subgoal *)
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
(* fold both zero tests to a conjunction of limb-wise `= word 0', in the goal
   and in the hypotheses *)
let BRIDGE_ZERO_TEST_TAC : tactic = fun (asl,w) ->
  (RULE_ASSUM_TAC(REWRITE_RULE[WORD_OR_EQ_0]) THEN
   REWRITE_TAC[WORD_OR_EQ_0] THEN
   RULE_ASSUM_TAC(CONV_RULE (TOP_DEPTH_CONV BRIDGE_JOIN_ZERO_CONV)) THEN
   CONV_TAC(TOP_DEPTH_CONV BRIDGE_JOIN_ZERO_CONV) THEN
   RULE_ASSUM_TAC(REWRITE_RULE[CONJ_ACI]) THEN
   REWRITE_TAC[CONJ_ACI]) (asl,w)
in
(* The algebraic close needs the same fold *plus* the val-level OR form (the
   accumulator hands the select condition as `val(or ...) <> 0') and the
   reduction of zero tests over already-substituted `word 0' limbs, so the
   impossible select branch becomes `F'.  Separate from the SAT fold above so
   the shipped x86 neg route is byte-for-byte the tactic it had. *)
(* The algebraic close meets the machine's zero test in *integer* form
   (`&(val(word_or ...)) = &0') only after the normalisation, so the OR fold is
   done there, by a rewrite that is exact on the actual type.  Applied to the
   goal and every hypothesis; a term with no OR is untouched. *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.2c2 Canonicalise the machine's zero selector before the first split.     *)
(*                                                                           *)
(* XXVIII.D / XXIX.D.  The ARM `CMP X6, XZR' zero flag reaches the bridge as   *)
(*                                                                           *)
(*   val (word_sub V (word 0)) = 0                                           *)
(*                                                                           *)
(* (`arm_SUBS' on a zero subtrahend, `arm_CSEL ... Condition_NE'), and nothing *)
(* eliminates the subtraction before `BRIDGE_ALG_NORM_ASSUM' expands it with   *)
(* `INT_VAL_WORD_SUB_CASES'.  The splitter then keeps the impossible wrap      *)
(* branch `&(val V) + &2^64 = &0' (neg branches 8/10; receipt XXVII §4).  The  *)
(* human proof eliminates the subtraction first                               *)
(* (`REWRITE_TAC[VAL_EQ_0; WORD_SUB_EQ_0; WORD_OR_EQ_0]',                    *)
(* bignum_neg_p25519.ml:82) and never sees the wrap.                          *)
(*                                                                           *)
(* This is the same reduction, applied to the goal and every hypothesis       *)
(* *before* the first conditional split and before arithmetic normalisation:   *)
(*                                                                           *)
(*   val (word_sub x (word 0)) = 0  <=>  x = word 0   (VAL_EQ_0, WORD_SUB_EQ_0) *)
(*   word_or a b = word 0        <=>  a = word 0 /\ b = word 0  (WORD_OR_EQ_0) *)
(*   word_join a b = word 0      <=>  a = word 0 /\ b = word 0  (WORD_JOIN_EQ_0,*)
(*                                                   BRIDGE_JOIN_ZERO_CONV)   *)
(*   bignum_of_wordlist l = 0    <=>  ALL (\x. x = word 0) l                  *)
(*                                            (BIGNUM_OF_WORDLIST_EQ_0, ALL)  *)
(*                                                                           *)
(* and the resulting conjunction is put in `CONJ_ACI' normal form, so the      *)
(* machine's OR zero test and the reference's own `if x = word 0' are the      *)
(* *same* term and the splitter makes one case split, not two (the human's two *)
(* branches), with no `word_sub' inside a zero test left for the normaliser    *)
(* to expand.  Both int shapes (`&(val (word_sub x (word 0))) = &0', the      *)
(* normalised form a hypothesis has by then) and num shapes are handled.       *)
(*                                                                           *)
(* Every step is an equation of the term, produced by the kernel's rewrite     *)
(* engine from library theorems: nothing is nominated in OCaml and then        *)
(* dropped, and `CONV_TAC' keeps the original goal as the proved statement.    *)
(* A term without one of these shapes is returned unchanged (REFL), so the     *)
(* old route is the fallback and no other task sees a different goal.          *)
(* ------------------------------------------------------------------------- *)

let bridge_is_word_zero tm =
  try match tm with
    | Comb(Const("word",_),n) -> dest_numeral n = num_0
    | _ -> false
  with _ -> false
in
(* `BRIDGE_JOIN_ZERO_CONV' closes one join; a 256-bit value is a nest of      *)
(* joins, so the fold has to be iterated over the terms it produces.  The      *)
(* explicit recursion is used because `TOP_DEPTH_CONV' here rewrote only the   *)
(* outermost equation (measured: the two-limb fact was left in the split      *)
(* condition).                                                                *)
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
(* `val (word_sub x (word 0))' -- the CMP/CSEL zero test *)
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
(* Which zero-test shape is this equation?  Pure, so it only nominates; the     *)
(* rewrite below is the kernel check.  A string tag: the answer is one `let'.   *)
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
(* The conversion is run only where the pure test nominates a shape: traversing  *)
(* a large term with `DEPTH_CONV' rebuilds it with `MK_COMB'/`ABS' even when     *)
(* nothing matches, which costs inferences (measured: add +221) without touching *)
(* the goal.  So a term with no zero selector is left exactly as it was.        *)
let bridge_canon_zero_rule th =
  if bridge_nominates_zero_selector (concl th) then
    CONV_RULE (DEPTH_CONV BRIDGE_ZERO_SELECT_CONV) th
  else th
in
(* `RULE_ASSUM_TAC' is not free: this HOL Light rebuilds the assumption list     *)
(* with `LABEL_TAC' (kernel steps per hypothesis), so it is only run when an     *)
(* assumption actually nominates a shape (measured: an unconditional call cost  *)
(* add +24 inferences for no change).                                          *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.3c Aggregate, don't eliminate (XIX.C1).                                 *)
(*                                                                           *)
(* IX.78 measured the exact defect: eliminating every internal carry by      *)
(* Gauss-Jordan destroys the chain aggregate because the top carry becomes a *)
(* pivot with a `B^n' coefficient (`c8'-type definitions carrying            *)
(* `2^256 * &(bitval carry_s8)'), and `INT_ARITH' then either omits the raw  *)
(* relation `M + N = W + B^n * c_n' or blows up.  The human proof never       *)
(* eliminates: `GEN_DECARRY_RULE'/`DECARRY_RULE' sum the per-limb equations  *)
(* with the digit weights, and the internal carries cancel by construction.   *)
(*                                                                           *)
(* That is done here, exactly, with integer weights.  Nothing is solved for:  *)
(* the weights ARE the digit positions, and they are recovered from the       *)
(* theorem's own equations, not from a per-curve template:                    *)
(*                                                                           *)
(*   - a *limb equation* is an integer equation carrying at least one         *)
(*     `&(bitval c)' atom and at least one atom that is not a carry;          *)
(*   - two limb equations are *linked* when they share a carry atom; the link  *)
(*     points from the equation where that atom has coefficient magnitude     *)
(*     `B > 1' (the outgoing carry of a limb) to the equation where it has    *)
(*     magnitude `1' (the incoming carry of the next limb);                   *)
(*   - a chain is a connected component that is a directed path, rooted at    *)
(*     its in-degree-zero equation; its weight list is `1, B, B^2, ...';      *)
(*   - the aggregate is the weighted sum of the equations, so the internal     *)
(*     carries cancel and only the raw sum, the written sum and the top carry *)
(*     survive.                                                               *)
(*                                                                           *)
(* `B', the number of limbs and the weights therefore come from the term      *)
(* structure of this theorem's hypotheses.  If the structure is not a set of  *)
(* disjoint `(outgoing B, incoming 1)' paths, no aggregate is emitted and the *)
(* close behaves exactly as it did in IX.78 -- no regression.                 *)
(*                                                                           *)
(* The combination is built as a *proof*: each premise is flattened, scaled    *)
(* by `AP_TERM (( * ) w)', and the equations are added by `MK_COMB'.  The sum  *)
(* is then normalised to the canonical flat form by `INT_RING', which is a    *)
(* ring identity, not a search.  The integer weights are the certificate      *)
(* XIX.D1 asks for, and are printed in phase mode.                            *)
(* ------------------------------------------------------------------------- *)

let bridge_eq_scale th k =
  if Num.eq_num k num_1 then th
  else AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th
in
let bridge_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2)
in
(* carry atoms with a non-zero coefficient *)
let bridge_carry_coeffs form =
  List.filter (fun (t,k) -> bridge_is_bitval_atom t && not (Num.eq_num k num_0))
    (fst form)
in
let bridge_limb_equation form =
  let (xs,_) = form in
  bridge_carry_coeffs form <> [] &&
  List.exists (fun (t,_) -> not (bridge_is_bitval_atom t)) xs
in
(* one edge per carry atom shared by exactly two limb equations, from the
   larger coefficient magnitude to the smaller; any ambiguous sharing makes
   the whole structure unusable (`false') rather than guessed at. *)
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
      | [_] -> ()   (* an end-of-chain carry (top outgoing, or carry-in): no link *)
      | [(_,i); (_,j)] when i <> j ->
          (let ki = bridge_lf_coeff_in t forms.(i)
           and kj = bridge_lf_coeff_in t forms.(j) in
           let ai = Num.abs_num ki and aj = Num.abs_num kj in
           (* the signs must be opposite: that is what cancels *)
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
(* the ordered path through one component, or `None' *)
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
(* the shared carry atom of two linked equations and the limb base, or None *)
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
(* weights `1, B, B^2, ...' for a path, or `None' if the base is not a single
   value shared by every link *)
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
(* proof of the weighted sum, normalised to the flat canonical form *)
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
         (* folded is `l = r'.  The canonical form is obtained by *difference*:
            `INT_RING' proves `l - r = l' - r'' (a polynomial identity), and
            `l - r = 0', `l' - r' = 0' is the same equation.  No search. *)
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
(* every aggregate this theorem's equations support.  Each result is the
   proved equation; the weights and premise count are printed with it. *)

(* XXXII.2: the chain aggregate is a theorem about the *selected chain alone*,
   so every branch that inherits those limb equations rebuilds an identical
   theorem.  Measured on `neg` (XXX.F 5.3): five constructions of the same term,
   59,190 inferences, design ceiling 46,977.  The cache is keyed on the chain's
   own limb theorems -- not on every limb in scope, because a branch adds
   conditions and those must not defeat a legitimate reuse -- and it reuses a
   theorem only when *every hypothesis it carries is present in the current proof
   context* (the branch's assumptions and the limb equations).  A cached theorem
   is an ordinary kernel theorem and the kernel re-checks every use.  A miss
   rebuilds exactly as before, so a context whose equations differ loses nothing
   but the reuse. *)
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
  (* the selected chain's own premises, in path order, as the cache key *)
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
(* An integer equation that carries no `&(bitval c)' atom is not a limb of a
   carry chain: it is a *branch fact* such as a folded zero test
   (`val(join n) = 0') or the top-bit mask relation.  Such facts are not
   premises of any aggregate, so the aggregate sum does not state them and the
   close must keep them.  The chain rows themselves stay out (that is what the
   aggregate replaces; keeping both multiplies the prover's elimination). *)
let bridge_int_eq_has_carry th =
  match concl th with
  | Comb(Comb(Const("=",_),a),_) when type_of a = `:int` ->
      (match bridge_lf_row_of_thm th with
       | Some f -> List.exists bridge_is_bitval_atom (bridge_lf_vars f)
       | None -> true)
  | _ -> false
in
(* the top carry of a chain is decided by its aggregate, not by eliminating   *)
(* the chain: the aggregate is `M + N = W + B^n * c', `INT_ARITH' encodes     *)
(* integer discreteness through `INT_NOT_EQ', so `c = 0' follows from         *)
(* `M + N < B^n', `W >= 0' and `0 <= c <= 1'.  The fact is *proved*, and the  *)
(* premises are the aggregate and the same integer hypotheses as before.     *)
(* The carriers are the `&(bitval c)' atoms the aggregates mention; when an   *)
(* aggregate mentions more than one, only some of them are decided by the    *)
(* global context (the rest are branch facts).                               *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.3b The carry-bound certificate (XXIX.B).                                *)
(*                                                                            *)
(* The aggregate is `A + K*c = 0' with `c' the top carry and `K' its          *)
(* coefficient.  The fact the close needs is `c = 0', and it follows from the *)
(* *bounds already in scope*, not from another arithmetic search:             *)
(*                                                                            *)
(*   K*c = -A.  Every atom of `A' is bounded (`&(val w) < 2^dimindex',        *)
(*   `&0 <= &(val w)', `&0 <= &(bitval b) <= &1'), and a weighted modulus     *)
(*   bound `N <= p' bounds one whole group.  If the interval bound on `K*c'   *)
(*   lies strictly on the side that rules out `c >= 1', then `c = 0':         *)
(*                                                                            *)
(*       c >= 1 ==> (K < 0  =>  K*c <= K)  and  (K > 0  =>  K*c >= K),        *)
(*                                                                            *)
(*   so an upper bound `K*c < K' (K > 0) or a lower bound `K*c > K' (K < 0)  *)
(*   closes it.  The bound is computed with exact `Num' arithmetic, so a      *)
(*   shape or value mismatch costs no inference.                              *)
(*                                                                            *)
(* Nothing here is width- or limb-specific: `B' and `n' are derived from the  *)
(* coefficient multiset of the aggregate itself (the smallest magnitude > 1   *)
(* is the limb base `B', every magnitude is a power of it, and `|K| = B^n').  *)
(* A second aggregate that shares atoms with the carrier row is used when the *)
(* bound needs it (`add'/`sub' carry a raw and a corrected aggregate); the    *)
(* elimination is an exact integer combination, so the certificate remains a  *)
(* certificate and not a solver trace.  The final proof is a kernel-checked   *)
(* `INT_ARITH' over only the equations that combination used, the bound       *)
(* hypotheses it read, and `&0 <= c'; the caller keeps the band/fact fallback *)
(* unchanged when the shape does not match or the certificate fails.          *)
(* ------------------------------------------------------------------------- *)

(* a one-atom integer hypothesis, as `k*x + c REL 0' with `REL' `>=' or `>' *)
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
(* `(atom, lower bound, upper bound)' where each bound is `(value, strict, thm)'
   and means `x > value' / `x >= value' (lower) or `x < value' / `x <= value'
   (upper).  The numeric core emits integer endpoints only (XXX.A2): a rational
   candidate `q' is rounded with the exact rules `x<q ==> x<=ceil(q)-1',
   `x<=q ==> x<=floor(q)', `x>q ==> x>=floor(q)+1', `x>=q ==> x>=ceil(q)'.
   Every emitted bound is non-strict because its value is an integer endpoint. *)
(* BEGIN BRIDGE_CERT_STANDALONE *)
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
(* join of two constraints on one atom: the tighter lower bound is the larger
   value (max); on a tie the strict `>' is the tighter. *)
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
(* the contribution of `k*x' to (lo,hi): increasing for k>0, decreasing for
   k<0, so the two endpoint bounds swap. *)
let bridge_cert_scaled k (l,h) =
  let scale bnd = match bnd with
    | None -> None
    | Some(v,s,th) -> Some(Num.mult_num k v, s, th) in
  if Num.lt_num num_0 k then (scale l, scale h) else (scale h, scale l)
in
(* bounds of `sum k_i*x_i + c', with the hypotheses that establish each
   endpoint kept apart so only the queried direction travels to the proof. *)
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
(* whether every coefficient and the constant of a form is an integer, i.e.
   whether the form takes integer values.  Only such a form may be rounded to
   the adjacent integer endpoint. *)
let bridge_cert_form_is_integer (xs,c) =
  Num.is_integer_num c &&
  List.for_all (fun (_,k) -> Num.is_integer_num k) xs
in
(* tighten a bound `v' on a form to an exact integer endpoint (XXX.A3).  For an
   integer-valued form, `x < q' gives `x <= ceil(q)-1' and `x <= q' gives
   `x <= floor(q)'.  A rational-valued form (a `rest' after a fractional
   multiplier) is not rounded: `v' is already a sound non-strict bound. *)
let bridge_cert_tighten_hi intform strict v =
  if not intform then v
  else if strict then Num.sub_num (Num.ceiling_num v) num_1
  else Num.floor_num v
in
(* one relational hypothesis, rewritten as an upper bound of a *rest* form:
   `target = alpha*f + rest' with `alpha < 0' and `f >= 0' (or `> 0'), so
   `target <= rest'.  Mirrors `bridge_rel_hi'. *)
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
(* the tightest upper bound over the per-atom table and every *combination*
   of relational hypotheses: each application bounds one weighted group
   (`N < p' then `M < p'), and the recursion is what lets `add' retire the
   top carry before the split, where the two modulus bounds are separate
   hypotheses and no single one suffices.  `(value, premises)'. *)
(* `rels' is `(key, label, form, strict)'; `eq' compares keys so the relation
   just used (and every relation with the same key) is not reused, and
   `label' is the opaque payload a caller collects as a premise.  Keeping key
   and label separate lets this numeric core run outside HOL Light. *)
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
(* END BRIDGE_CERT_STANDALONE *)

(* the HOL-facing reader: parse one integer hypothesis into an atom key and
   the exact integer bounds on that atom, then attach the hypothesis as the
   premise of each bound. *)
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
(* `row' = kjx * row - kx * rowj' cancels atom `x'; every weight is an
   integer, so the combination is an exact equation and not a relaxation. *)
let bridge_cert_elim (combo,row) (thj,rowj) x =
  let kx = bridge_lf_coeff_in x row and kjx = bridge_lf_coeff_in x rowj in
  if Num.eq_num kjx num_0 then None else
  let row' = bridge_lf_add (bridge_lf_scale kjx row)
                           (bridge_lf_scale (Num.minus_num kx) rowj) in
  let combo' = List.map (fun (th,w) -> (th, Num.mult_num kjx w)) combo
               @ [(thj, Num.minus_num kx)] in
  Some (combo', row')
in
(* `(B, n)' from the coefficient multiset of the carrier row, or `None' when
   the magnitudes are not the geometric limb weights (the shape does not
   match, and the caller keeps the old route). *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.3c Canonical-row replay of the carry certificate (XXX.D).               *)
(*                                                                           *)
(* The IX.99 certificate decides the carrier numerically and then closes with *)
(* one `INT_ARITH' over the aggregate and the bounds.  The aggregate is a     *)
(* wide sparse equation with 256-bit limb coefficients, and normalising it on *)
(* every fire costs ~30K inferences.  Here the numeric search first picks the *)
(* aggregate combination (one row, or a weighted combination of rows); a       *)
(* canonical *kit* for that combination -- `hL', the split of the conclusion,  *)
(* and for a positive carrier `hid', the sign flip -- is derived once and      *)
(* cached by the conclusion (`aconv'), so a repeated fire only rebuilds the    *)
(* cheap derived-rule steps.  Each fire then bounds the carrier equation's     *)
(* target by scaling the per-atom literal bounds and the relational hypotheses *)
(* along the same integer combination the numeric search found, and adds them. *)
(* Every step is a derived rule (`INT_LE_LMUL', `INT_LE_NEG2', `INT_LE_ADD2',  *)
(* `AP_TERM', `MK_COMB', `TRANS', `EQ_MP'); no axiom is added.  A shape or    *)
(* value mismatch returns `None' and the caller keeps the IX.99 `INT_ARITH'    *)
(* path, unchanged.                                                           *)
(* ------------------------------------------------------------------------- *)

let bridge_cert_sub_tm = `(-):int->int->int`
and bridge_cert_lt_tm = `(<):int->int->bool`
in
(* `&0 <= &k' for a positive numeral `k' *)
let bridge_cert_pos_le k = ISPEC (mk_numeral k) INT_POS
in
(* a term that is `&(val ..)' or `&(bitval ..)': an integer-valued atom whose
   bounds are the ones the range hypotheses state. *)
let bridge_cert_lit_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> true
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
  | _ -> false
in
(* one-sided literal bounds stated by an ordinary hypothesis, in non-strict
   form `atom <= lit' or `lit <= atom':
   `(atom, is_upper, value, lit, build)' where `build ()' is the theorem.  The
   theorem is built only if the replay actually uses this bound; a strict bound
   is moved to the exact integer endpoint when it is built. *)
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
(* per atom `(lower, upper)', each bound `(value, literal term, theorem)' and
   the theorem in non-strict literal form; the tighter of two wins. *)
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
(* the numeric upper bound of `form' from the literal table, if every atom has
   the bound its sign needs. *)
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
(* build `target <= U' by scaling each atom's literal bound by its signed
   coefficient and adding the theorems in the canonical order.  The tracked lhs
   is exactly `bridge_lf_term form' in the leaf case. *)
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
(* the canonical carrier equation `|k| * v = target' (a theorem), cached by
   the aggregate's conclusion and carrier so repeated fires reuse it. *)
(* the canonical carrier *kit*: the two ring identities that normalise an
   aggregate's conclusion, `hL' (the split of the conclusion's lhs) and `hid'
   (the sign flip, positive carriers only).  Both are closed theorems that
   depend only on the conclusion, so the cache is keyed on `(conclusion, v)'
   with `aconv'; a repeated fire rebuilds only the cheap derived-rule steps. *)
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
(* assemble `|k| * v = target' for this fire from the cached kit and this
   fire's equation theorem; every step is a derived rule. *)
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
(* a strict relation `a < b' as the non-strict `a + &1 <= b' with the linear
   form `b - (a + &1)' (the integer endpoint, exactly). *)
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
(* the multiplier that turns `f' into part of `target': `alpha < 0' integer
   with `target = alpha * f + rest'. *)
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
(* add the scaled relation `alpha * f <= 0' to the inner bound; the accumulated
   lhs is kept as a term and matched to the canonical target once at the top. *)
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
(* the numeric search of `bridge_cert_hi' over the canonical target, returning
   the value and a closure that replays only the chosen path. *)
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
(* the whole constructive certificate: `c = 0' from the canonical carrier
   equation and a scaled bound, or `None' (the caller keeps IX.99). *)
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
(* the equation theorem of a weighted aggregate combination: each row is
   scaled by its integer weight and the results added.  `AP_TERM'/`MK_COMB'
   are derived rules, so the combination is a certificate and not a solver
   trace. *)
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
             (* XXX.D: the numeric search first picks the aggregate combination
                (one row, or a weighted combination of rows); the constructive
                replay then proves `c = 0' along it.  The IX.99 `INT_ARITH'
                route below is the unchanged fallback. *)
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
  (* a top-level disjunction cannot be an antecedent of a linear-arithmetic
     goal (the prover would have to case-split); the branch splitter has
     already produced the conjunctive branches, so one is dropped here.  The
     per-limb equations are dropped too: the aggregate already states their
     sum, and keeping both multiplies the prover's elimination steps. *)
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
  (* `&(bitval b)' is a natural number, so `< &1' is `= &0'.  The `bitval'
     case split is what supplies the two possible values; the strict bound
     itself is proved by linear arithmetic from the aggregate. *)
  let lt_tm = `int_lt` in
  let carriers = bridge_aggregate_carriers aggregates in
  bridge_slice_note "ORACLE aggregate-carriers=%d [%s]"
    (List.length carriers)
    (String.concat "," (List.map (fun (v,_) -> string_of_term v) carriers));
  (* XXIII.B1: a carrier's fact is implied by the aggregate(s) that mention it;
     the rest are logically inert.  IX.86 measured 477,376 inferences on `add'
     (93.2% of the 512,129 regression) from handing one inert aggregate to this
     proof.  `sub''s correction borrow is decided by both the raw and the
     corrected aggregate, so a failed fast path retries the full list and the
     result is unchanged whenever the fast path is wrong. *)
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
  (* XXVIII.C5: a fact with the same conclusion may already be an antecedent.
     The pre-split hoist (`BRIDGE_HOIST_AGG_FACTS_TAC`) assumes the branch-
     independent facts, so every branch inherits them; re-proving one is pure
     repetition (measured: 1,511,696 inferences on `neg', XXVIII.C4).  The
     match is `aconv' on the equation `v = &0' / `v = &1' and only against a
     hypothesis already in scope, so reusing it assumes nothing new.  No match
     is the old behaviour: the per-branch proof below still runs. *)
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
          (* `band_only': the pre-split hoist uses this.  A carrier the
             aggregate-band route cannot decide is left to the per-branch
             proof; the `v = 0' / `v = 1' searches are kept for the oracle
             fallback, where they are measured to be the cheap route in the
             branches that need them. *)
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
(* ------------------------------------------------------------------------- *)
(* 6c.4 The close.                                                            *)
(* ------------------------------------------------------------------------- *)

let bridge_int_hyps asl =
  List.filter (fun (_,th) ->
      let t = concl th in
      List.exists (fun u -> match u with
          | Comb(Const("int_of_num",_),_) -> true | _ -> false)
        (find_terms (fun _ -> true) t)) asl
in
(* XXVIII.C5: hoist the branch-independent part of the aggregate fact phase.

   `BRIDGE_ORACLE_TAC' builds the chain aggregate and decides each carry from
   the aggregate and the integer hypotheses in scope.  A conditional split only
   *adds* hypotheses, and the chain equations are present before the split, so a
   fact proved there from the global context holds in every branch; the
   measured cost of proving it per branch was 1,511,696 inferences on
   `arm.bignum_neg_p25519' (XXVIII.C4), the same `&(bitval carry_s12) = &0'
   ten times.

   The tactic runs at each `BRIDGE_ALGEBRA_TAC' entry, after the first
   normalisation and before `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC', so it is a
   per-branch fallback for any goal that did not inherit the fact (XXX.C).  The
   entry route `BRIDGE_FINISH_KEEP_ALG_TAC' also applies it once, above its own
   written-value split: the chain equations only exist after the assumptions are
   converted to the integer fragment, so the entry route runs that conversion
   first, then the hoist, then the split.  On `neg' the branch-independent
   aggregate is single-carrier and the fact is therefore proved once per theorem
   and inherited by every branch.  On `add'/`sub' the pre-split aggregate set
   mentions two structural carriers (the add chain and the sub borrow chain of
   the untaken conditional branch), so the single-carrier gate skips the entry
   hoist and the per-branch fallback is unchanged.  The range bounds
   that `BRIDGE_ATOM_BOUNDS_TAC' would supply run after the split, so they are
   *constructed* here as closed theorems: proving a bound on `&(val w)' or
   `&(bitval b)' needs no hypothesis.

   Each fact it proves is *assumed*, so every branch inherits it and
   `BRIDGE_ORACLE_TAC' reuses it (see `assumed' in `bridge_aggregate_facts')
   instead of proving it again.  The hoist is limited to the single-carrier case
   and to the aggregate-band route: attempting a carrier the global context
   leaves undecided costs more than the per-branch proofs it replaces (measured
   on `add' and `sub').  If no aggregate is found, nothing is decided, or
   anything raises, the goal is returned unchanged: the per-branch proof remains
   the fallback and current behaviour is preserved.  A hoisted fact is proved
   before any branch assumption exists, so reusing it assumes nothing a branch
   does not already carry, and the kernel checks every step. *)
let BRIDGE_HOIST_AGG_FACTS_TAC : tactic =
  fun (asl,w) ->
    try
      let eqs = List.filter_map (fun (_,th) ->
          match bridge_lf_row_of_thm th with
          | Some f -> Some (th,f) | None -> None) asl in
      bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);
      let aggs = bridge_aggregates eqs in
      let carriers = bridge_aggregate_carriers aggs in
      (* Only the single-carrier (final-carry) case is hoisted.  With two
         carriers the second one is left undecided by the global context and
         the failed band/`v = k' attempts cost more than the per-branch proofs
         they replace (measured on `arm.bignum_add_p25519': +488528
         inferences).  A skip is exactly the old route. *)
      if List.length carriers <> 1 then begin
        bridge_slice_note "HOIST skip eqs=%d aggregates=%d carriers=%d"
          (List.length eqs) (List.length aggs) (List.length carriers);
        bridge_slice_note "LEVER hoist result=skipped reason=multi-carrier";
        ALL_TAC (asl,w)
      end else
      let hyps =
        List.map (fun (_,th) -> bridge_flat_th th) (bridge_int_hyps asl) in
      (* XXVIII.C5 probe: the non-branch bounds.  `BRIDGE_ATOM_BOUNDS_TAC' runs
         after the split, so they are not hypotheses yet; they are closed
         theorems of the word types and are proved here, not assumed. *)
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
(* A hypothesis that is only a one-sided bound on one atom (`&0 <= x',   *)
(* `x < &B', `x <= &1', or the same with the atom on the right) is not     *)
(* needed once the oracle has decided that atom; the *relational* ones     *)
(* (`p <= M + N', `M + N < &2 EXP 256', `m < p', a negated comparison) are *)
(* what distinguish the branches.  Keeping the 50-odd bounds in the final  *)
(* call is what exhausted the stack in IX.70, so they are dropped here.   *)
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
let bridge_close_hyps asl =
  List.filter (fun (_,th) -> not (bridge_is_direct_bound th))
    (bridge_int_hyps asl)
in
(* ------------------------------------------------------------------------- *)
(* 6c.9 XXVII.B11: sparse Farkas refutation of the relational slice.          *)
(*                                                                           *)
(* The arithmetic branches left after the order/identity routes are still    *)
(* *refutations*: the implicit non-negativity of every `&(val ...)' /          *)
(* `&(bitval ...)' atom (a type fact, `INT_POS', which `INT_ARITH' also uses) *)
(* is enough to make a handful of the relational hypotheses jointly          *)
(* inconsistent.  `INT_ARITH' finds this but pays a rational elimination     *)
(* over the two enormous chain aggregates; the certificate itself is a        *)
(* non-negative integer combination of at most three relational facts that    *)
(* reduces to a negative constant.  This block detects such a certificate on  *)
(* the sparse linear forms alone (`Num' arithmetic), so a no-match spends no  *)
(* kernel inference; the kernel rules run only for the support finally        *)
(* chosen.  Everything is a derived rule and the final identity is an         *)
(* `INT_RING' normalisation, so a wrong guess is a `None' that falls through   *)
(* to the existing slim/full close -- never an unsound theorem.               *)
(*                                                                           *)
(* Strict comparisons are tightened to `x + &1 <= y' (`INT_LT_DISCRETE'), so  *)
(* every premise becomes `&0 <= P' for a linear term `P'.  The `&(val ...)'   *)
(* atoms are then cancelled with `&0 <= &(val ...)' (`INT_POS') scaled by the  *)
(* negated residual coefficient.  A support is accepted only when the summed  *)
(* constant `c' is negative, which refutes the branch.                        *)
(* ------------------------------------------------------------------------- *)

let bridge_int_sub_tm = `(-):int->int->int`
and bridge_int_lt_tm = `(<):int->int->bool`
and bridge_int_zero_tm = `&0:int`
in
let bridge_is_val_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), _)) -> true
  | _ -> false
in
(* a relation is `(tag, a, b)' with tag 0=`a <= b', 1=`a < b',
   2=`~(a <= b)', 3=`~(a < b)'; the positive term `P' with `&0 <= P' is
   `b - a', `b - (a + &1)', `a - (b + &1)', `a - b' respectively *)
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
(* the positive term `P' with `&0 <= P', built without spending an inference *)
let bridge_farkas_pos_of_shape (tag, a, b) =
  if tag = 0 then mk_binop bridge_int_sub_tm b a
  else if tag = 1 then mk_binop bridge_int_sub_tm b (bridge_int_succ a)
  else if tag = 2 then mk_binop bridge_int_sub_tm a (bridge_int_succ b)
  else mk_binop bridge_int_sub_tm a b
in
(* and the matching kernel theorem `|- &0 <= P' (built only for a chosen fact) *)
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
(* scale `&0 <= P' by a positive integer `k' *)
let bridge_farkas_scale_le th k pos =
  if Num.eq_num k num_1 then (th, pos)
  else
    let ktm = bridge_int_lit k in
    let prod = mk_binop bridge_int_mul_tm ktm pos in
    (MP (ISPECL [ktm;pos] INT_LE_MUL) (CONJ (bridge_pos_of_num k) th), prod)
in
(* `&0 <= &k * atom' for a `&(val ..)' / `&(bitval ..)' atom *)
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
let bridge_close_hyps asl =
  List.filter (fun (_,th) -> not (bridge_is_direct_bound th))
    (bridge_int_hyps asl)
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
      (* the aggregate decides the top carry; the fact is proved from these *)
      let all_hyps = List.map (fun (_,th) -> bridge_flat_th th) (bridge_int_hyps asl) in
      let facts = bridge_oracle_facts defs ineqs all_hyps in
      (* XIX.C1: build the chain aggregates from the per-limb equations, by the
         same weighted sum the human proof performs.  This is *not* a larger
         `INT_ARITH' call; it is a constructed theorem, and its weights are the
         certificate. *)
      bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);
      let aggregates = bridge_aggregates eqs in
      let agg_facts = bridge_aggregate_facts aggregates all_hyps in
      let facts = facts @ agg_facts in
      bridge_slice_note "ORACLE system defs=%d residual=%d facts=%d aggregates=%d"
        (List.length defs) (List.length resids) (List.length facts)
        (List.length aggregates);
      let facts' = facts in
      (* The close set (XIX.C1/C2): the two *constructed chain aggregates* — the
         raw one is `M + N = W + B^n * c_n', the corrected one is
         `W_cor = W + (B^n - p)' — the emitted fact, and the *bounds* (each
         `&(val w)' in [0, 2^dimindex), each `&(bitval b)' in [0,1]) together
         with the relational hypotheses.  The bounds are not decoration: the
         corrected aggregate plus `W_cor < B^n' is what turns `p <= M+N' into a
         contradiction.  The Gauss-Jordan carry definitions and the residual
         are still excluded — they carry accumulated `B^n' coefficients and are
         what drove IX.78's equality elimination into coefficient blow-up.
         Every antecedent is already in flat canonical form (the IX.78 probe:
         59 flat hypotheses close in 0.205 s, the nested form exhausted 12 GB). *)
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
      (* non-chain integer equalities (folded zero tests, the top-bit mask
         relation) are branch facts; see `bridge_int_eq_has_carry'. *)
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
      (* XXIII.G: propositional-refutation fast path (IX.93).
         A branch splitter can leave both a conjunction `P' and its
         AC-equivalent negation `~Q' among the antecedents, so the branch is
         propositionally inconsistent and the whole arithmetic close is
         unnecessary.  `EQ_MP (CONJ_ACI_RULE (mk_eq(P,Q))) pth' transports `P'
         to `Q', `MP (NOT_ELIM nth)' yields `F', and `CONTR w'' closes the
         flattened goal; the final `EQ_MP (SYM w_eq)' applies it to `w'.  On
         `neg' branches this is ~500x cheaper than the full close (108
         inferences vs ~50,000; IX.93).  Try it first on every branch; a
         failed match falls through to the slim and full closes unchanged.
         Only a `Failure' from CONJ_ACI_RULE (P, Q not AC-equivalent) is an
         expected no-match; a Failure from the later steps is an implementation
         error and is re-raised (XXVI.A3). *)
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
      (* XXIII.G: range-refutation fast path.  A branch can carry both a
         non-negativity bound `&0 <= &(val x)' and an equation that pins the
         same atom below zero, `&(val x) + &k = &0' (or `&(val x) = -- &k')
         with numeral `k > 0'.  The pair is unsatisfiable over the integers and
         the whole arithmetic close is unnecessary.  The proof is a hand chain
         of order rules, not a fresh `INT_ARITH' call: the equation is oriented
         to `v = -- &k' (`INT_EQ_SUB_LADD' plus `INT_SUB_LZERO'), rewriting the
         bound gives `&0 <= -- &k', `INT_REDUCE_CONV' proves the literal
         `-- &k < &0' (the numeral `k' is positive, so its negation is strictly
         negative), and `INT_LET_ANTISYM' closes that pair to `F'.  A failed structural match is a `None', not an
         error; anything that raises inside the proof is an implementation
         error and is re-raised (XXVI.A3). *)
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
      (* Detection must not build proofs: it runs on every branch, and a
         derived theorem constructed here would be paid for even when no
         `&0 <= &(val x)' pairs with the equation.  The normalisation to
         `v = -- &k' is therefore deferred to `refute'. *)
      (* A detected equation is `(atom, k, is_add, add_atom, thm, swap)'.
         `raw = if swap then SYM thm else thm' is `u + &k = &0' when `is_add'
         and `v = -- &k' otherwise; nothing is constructed until a
         non-negativity bound on the same atom is found. *)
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
          (* `INT_LET_ANTISYM' is `~(x <= y /\ y < x)', a negated
             conjunction; `MP' needs an implication, so `NOT_ELIM' turns it
             into `(x <= y /\ y < x) ==> F' before the pair is applied. *)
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
      (* XXVII.B9, Task 2a: order-antisymmetry refutation.

         A branch splitter can leave both `a <= b' and `b < a' (or both
         `a < b' and `b < a') among the antecedents.  Over the integers that
         pair is unsatisfiable, and the refutation is the two-premise Farkas
         combination with multipliers `(1,1)': `INT_LET_ANTISYM' is
         `~(x <= y /\ y < x)' and `INT_LT_ANTISYM' is `~(x < y /\ y < x)', so
         `NOT_ELIM' turns the chosen instance into an implication, `CONJ'
         pairs the two hypotheses, `MP' yields `F', and `CONTR w'' closes any
         goal.

         A branch condition may also arrive *negated*: `~(a <= b)' is `b < a'
         (`INT_NOT_LE') and `~(a < b)' is `b <= a' (`INT_NOT_LT').  Those are
         normalised first, so the `~(n <= m)' / `~(m < n)' pair of the `sub'
         branches 19/20 and 23/24 is the same contradiction.  Detection is pure
         `aconv' on the two sides and builds the (single) conversion only on a
         match, so a no-match costs no inferences.  On `sub' this handles
         twelve of the twenty-four branches; the arithmetic close there costs
         ~100,000 inferences for a fact this pair proves in under fifty. *)
      let order_closed () =
        (* the normalised comparison is built lazily, so a no-match spends no
           inference on the `INT_NOT_LE'/`INT_NOT_LT' conversion *)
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
      (* XXVII.B5, Task 1: literal and polynomial-AC complements.

         The `CONJ_ACI_RULE' matcher above only sees a contradiction whose two
         sides are conjunction terms.  Two further shapes are left over from a
         branch split, and both are still purely propositional:

           (a) a *literal* complement, an antecedent `P' together with another
               `~P'.  The same `MP (NOT_ELIM nth)' chain closes it with no
               conversion at all; that is the `&0 <= &(val V)' against
               `~(&0 <= &(val V))' pair of the `neg' profile.

           (b) a *polynomial-AC* complement, `P' and `~Q' where `P' and `Q'
               differ only in the association and order of `+' and `*' inside
               their integer subterms.  The decision is `INT_POLY_CONV', the
               ring module's canonical polynomial normaliser: it is a
               *conversion*, not a search, every rewrite is a theorem, and its
               normal form is a fixed function of the polynomial (`int.ml'
               instantiates it with the total order on terms as the variable
               order).  It is applied only after the cheap structural
               prefilter below agrees, so a no-match costs no inferences.

         Both results fold into `slim_closed' below and so return through the
         slim close's `ACCEPT_TAC' line, which is the text the phase
         instrumentation brackets with `bridge:close-exit'; the bracket stays
         exactly one enter/exit pair per branch and the close cost stays its
         difference.  The `ORACLE close prop-kind=...' line names the route. *)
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
      (* XXVII.B5, Task 2: the linear-identity certificate.  A branch whose
         relational facts are all satisfiable can still have a goal that is an
         exact integer combination of antecedent *equations* (the `neg'
         profile's branch 3: the chain aggregate plus the decided top carry is
         the goal, word for word, once the carry is substituted).  The weights
         are found by exact rational solving over the sparse linear forms --
         one premise, then two, then a greedy elimination -- and are then
         *verified* as integers before any proof is built.  The proof is
         `bridge_eq_scale'/`bridge_eq_add' over the flattened premises, and the
         final identity `(l - r) = (lw - rw)' is a normalisation by
         `INT_POLY_CONV', so the only arithmetic inference spent is that
         normalisation.  Nothing is asserted; a certificate that does not
         verify is a `None' and falls through to the slim and full closes.  The
         search works on string-keyed linear forms (an atom is keyed by its
         printed form, so no `aconv' walks are spent per lookup) and is forced
         only after the two propositional routes miss. *)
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
        (* the position in `ants', so the certificate can name its premises *)
        let index_in_ants th =
          let rec go i = function
            | [] -> -1
            | u :: rest -> if u == th then i else go (i + 1) rest in
          go 0 ants in
        (* necessary condition for `k1 * f1 + k2 * f2 = goal' with both
           weights nonzero: an atom of one premise that the goal does not have
           must be cancelled by the other premise, and the goal's atoms must be
           covered.  A string-membership test, so the quadratic search below
           only ever runs on plausible pairs. *)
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
        (* With the one-premise case already excluded, `k1' and `k2' are
           uniquely determined as soon as one coordinate where `(f1,f2)' is
           nonzero is combined with one where the 2x2 determinant is nonzero;
           the anchor is fixed, so this is linear in the coordinates. *)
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
        (* XXVII.B9, Task 2b: mask-substitution identity search.

           The greedy above only continues while the residual's support
           *shrinks*.  A mask equation `mask + k = val' moves support from
           `mask' to `val' without shrinking it, so a certificate of the shape
           `agg0 + agg1 + B^4 * fact + B^3 * mask_eq' (the `sub' wrap branches)
           is invisible to it: `first_one' and `first_two' cannot reach four
           premises and the greedy rejects the non-shrinking step.  This
           bounded depth-first search accepts any step that cancels the
           residual's leading atom, tries every unused premise (so it
           backtracks, unlike the greedy), and keeps each premise at most once;
           depth 6 with at most five equation premises is a few dozen nodes.
           It runs only after one/two/greedy all miss, so `add' and `neg' keep
           their routes, and the candidate is still *verified* by the
           `INT_POLY_CONV' identity below before any proof is built. *)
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
      (* XXIII.B3 probe: the close still pays to normalise every direct bound
         (`&0 <= &(val w)', `&(bitval b) < &1', ...).  Those are the antecedents
         `bridge_close_hyps' was written to drop, but the oracle path never used
         it.  Try the set without them first; the anchor line below is the exact
         full-set close and the fallback, so a wrong guess costs one failed
         attempt and cannot change the result. *)
      let slim =
        aggregates @ facts' @
        List.filter (fun th -> not (bridge_is_direct_bound th)) side_hyps @
        extra_eqs in
      (* XXVII.B11: sparse Farkas refutation of the relational slice.  The
         support search below is pure `Num' arithmetic over the sparse linear
         forms; no kernel inference is spent on a no-match. *)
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
          (* cancel every residual atom with a `&(val ..) >= &0' fact; its
             coefficient must be a non-positive integer *)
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
          (* pass A: supports of size <= 3 with unit multipliers *)
          List.iter (fun idxs ->
              if !result = None then
                try_support idxs (List.map (fun _ -> 1) idxs)) all_subsets;
          (* pass B: small multipliers 1..3, bounded to 300 trials *)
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
(* A kept branch condition is a *disjunction* (`word_ult s x \/ word_ule p s')
   after normalisation.  Handing that to `INT_ARITH' makes it case-split
   internally, which multiplies the constraint set and exhausted the stack.
   Split it explicitly instead: one branch per disjunct, each conjunctive. *)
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
(* report the residual goal and hypotheses when a stage does not finish.  It
   prints only under `--mode phase' (csat_mark_enabled), so a normal answer is
   silent; a failure is still a failure. *)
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
(* the same route, with the residue closed algebraically and no SAT call.

   XXX.C: the aggregate/fact hoist runs *above* the written-value split, once per
   theorem where the branch-independent aggregate is single-carrier (`neg').  The
   hoist needs the integer chain equations, which only exist after the
   assumptions have been taken through `BRIDGE_TO_WORD_CONV' and
   `BRIDGE_ALG_NORM_ASSUM'; those two conversions are therefore run on the
   assumptions once, before the split.  They touch assumptions only -- the goal
   (and so the conditions the split reads) is unchanged -- and the later
   per-assumption conversion after `expand' is kept: the split *adds* word-level
   branch conditions that still need it.  Every hoisted fact is `ASSUME_TAC'ed,
   so it is a kernel proof inherited by all branches; a failed or gated hoist is a
   no-op and the per-branch proof stays the fallback.

   XXVIII.D / XXIX.D: `BRIDGE_CANON_ZERO_SELECT_TAC' runs *first*, before the
   assumptions are normalised and before the first conditional split, so the
   machine's `val (word_sub V (word 0)) = 0' select condition is reduced to the
   per-limb zero test while it is still a subtraction (see 6c.2c2).  It touches
   the goal and the assumptions by kernel-checked rewrites only, and the goal's
   statement is unchanged (`CONV_TAC' proves the original from the rewritten
   form).  A goal with no zero selector is left alone. *)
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
(* ------------------------------------------------------------------------- *)
(* 7. Entry points.  `pth' is the definition theorem of the modulus, so the  *)
(* numeral replaces the constant before anything is decided.                 *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_ZERO_LT_TAC p : tactic =
  SUBGOAL_THEN (mk_comb(mk_comb(`(<):num->num->bool`, `0`), p))
   (fun th -> ASSUME_TAC th) THENL [ARITH_TAC; ALL_TAC]
in
(* the modulus constant has to be replaced in the assumptions as well as in   *)
(* the goal: the range hypotheses are stated about the constant.            *)
let BRIDGE_REWRITE_MODULUS pth : tactic =
  RULE_ASSUM_TAC(REWRITE_RULE[pth]) THEN REWRITE_TAC[pth]
in
(* add: the spec is `(m + n) MOD p = <written value>' *)
let BRIDGE_ADD_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN
  (fun (asl,w) ->
    let (lhs,_) = dest_eq w in
    let (sum,p) = dest_binop `(MOD):num->num->num` lhs in
    let cond = mk_comb(mk_comb(`(<):num->num->bool`, sum), p) in
    (BRIDGE_ZERO_LT_TAC p THEN
     ASM_CASES_TAC cond THENL
      [ASM_SIMP_TAC[ADD_MOD_LT] THEN BRIDGE_FINISH_TAC expand;
       SUBGOAL_THEN (mk_comb(mk_comb(`(<=):num->num->bool`, p), sum))
         ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
       ASM_SIMP_TAC[ADD_MOD_GE] THEN CONV_TAC SYM_CONV THEN
       ASM_SIMP_TAC[ADD_GE_SUM] THEN BRIDGE_FINISH_TAC expand]) (asl,w))
in
(* add, through the reference function.  The split above decides `(m+n) MOD p'
   by cases on the modulus; this route carries the MOD inside ADD_REF_VAL_WORD
   instead, so the only per-curve obligation is a pure word equation

     val(ref_add (word p) x y) = val w

   with `x < p' and `y < p' among the bit-level hypotheses.  `expand' is the
   caller's bignum expansion (BIGNUM_OF_WORDLIST_CONV), applied first so the
   written value is a flat digit sum we can fold into one word. *)
let BRIDGE_ADD_REF_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (sum,p) = dest_binop `(MOD):num->num->num` lhs in
    let (bx,by) = dest_binop `(+):num->num->num` sum in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS bx in
    let (yw,thy) = BRIDGE_WORD_OF_DIGITS by in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    (* the bounds are ambient hypotheses, stated about the digit sums *)
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_ADD_REF_TAC: missing `x < p' hypothesis" in
    let hltx = REWRITE_RULE[GSYM thx] (bound bx)
    and hlty = REWRITE_RULE[GSYM thy] (bound by) in
    (* ADD_REF_VAL_WORD at the operand width, with the two bounds discharged *)
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw; yw] (INST_TYPE [wt,`:W`] ADD_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 4 then
      failwith "BRIDGE_ADD_REF_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    (* the two bounds stay as hypotheses of the rewrite: they are exactly the
       ambient `val x < p' / `val y < p' assumptions, and ASM_REWRITE_TAC
       below discharges the subgoals they create *)
    let rth = MP lem (end_itlist CONJ [s1; s2; hltx; hlty]) in
    let rth = SYM (REWRITE_RULE[thx; thy] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_add; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_TAC expand) (asl,w))
in
(* the same route with the word residue closed by BRIDGE_ALGEBRA_TAC instead of
   by certified SAT (IX.70).  A separate entry point, so the SAT-free close is
   opt-in per theorem: every other task keeps the emitted tactic it had, and
   its inference count is unchanged.  The gate is in the emitter
   (`src/tools/emit.rs', `ALGEBRAIC_CLOSE_TASKS'), so the choice is visible in
   the emitted answer and recorded per theorem.

   The body is kept separate from the entry point so the folded residue close
   of section 11 can run the same close as a fallback on a goal it does not
   recognise, without repeating the ELIM/rewrite/expand prefix. *)
let bridge_add_ref_alg_close expand : tactic =
  fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (sum,p) = dest_binop `(MOD):num->num->num` lhs in
    let (bx,by) = dest_binop `(+):num->num->num` sum in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS bx in
    let (yw,thy) = BRIDGE_WORD_OF_DIGITS by in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_ADD_REF_ALG_TAC: missing `x < p' hypothesis" in
    let hltx = REWRITE_RULE[GSYM thx] (bound bx)
    and hlty = REWRITE_RULE[GSYM thy] (bound by) in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw; yw] (INST_TYPE [wt,`:W`] ADD_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 4 then
      failwith "BRIDGE_ADD_REF_ALG_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let rth = MP lem (end_itlist CONJ [s1; s2; hltx; hlty]) in
    let rth = SYM (REWRITE_RULE[thx; thy] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_add; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_ALG_TAC expand) (asl,w)
in
(* sub: the spec is `&<written value> = (&m - &n) rem &p' *)
let BRIDGE_SUB_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN
  (fun (asl,w) ->
    let (lhs,rhs) = dest_eq w in
    let (diff,p) = dest_binop `(rem):int->int->int` rhs in
    let (m,n) = dest_binop `(-):int->int->int` diff in
    let cond = mk_comb(mk_comb(`(<):num->num->bool`, rand m), rand n) in
    (BRIDGE_ZERO_LT_TAC (rand p) THEN
     ASM_CASES_TAC cond THENL
      [ASM_SIMP_TAC[SUB_REM_LT] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
       ASM_SIMP_TAC[SUB_LT_SUM] THEN BRIDGE_FINISH_TAC expand;
       ASM_SIMP_TAC[SUB_REM_GE] THEN REWRITE_TAC[INT_OF_NUM_EQ] THEN
       ASM_SIMP_TAC[SUB_GE_SUM] THEN BRIDGE_FINISH_TAC expand])
    (asl,w))
in
(* neg: the spec is `&<written value> = &((p - n) MOD p)' *)
let BRIDGE_NEG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN
  CONV_TAC REAL_TO_INT_CONV THEN
  (fun (asl,w) ->
    let (_,rhs) = dest_eq w in
    let modtm = rand rhs in
    let (diff,p) = dest_binop `(MOD):num->num->num` modtm in
    let n = rand diff in
    let cond = mk_comb(mk_comb(`(=):num->num->bool`, n), `0`) in
    (BRIDGE_ZERO_LT_TAC p THEN
     ASM_CASES_TAC cond THENL
      [ASM_SIMP_TAC[NEG_MOD_ZERO] THEN BRIDGE_FINISH_KEEP_TAC expand;
       ASM_SIMP_TAC[NEG_MOD_NZ] THEN
       (* NEG_MOD_NZ leaves `&(p - n)' with `&' applied to a *num*
          subtraction.  That atom cannot be wordified (BITBLAST leaves it
          opaque and the equation comes back SAT, measured 24.728 s), and
          INT_OF_NUM_SUB rewrites the wrong way -- its statement is
          `&n - &m = &(n - m)'.  GSYM is the direction that exposes the
          subtraction to the conversion, with `n <= p' the ambient bound. *)
       ASM_SIMP_TAC[GSYM INT_OF_NUM_SUB] THEN
       BRIDGE_FINISH_KEEP_TAC expand])
    (asl,w))
in
(* ========================================================================= *)
(* 8. Reference route for `sub` and `neg`.                                   *)
(*                                                                           *)
(* Same shape as `ref_add': the whole modular specification of the operation *)
(* is one word function, and a single generic lemma carries the MOD (or the  *)
(* int `rem'), so every per-task SAT instance is a pure word equation        *)
(*                                                                           *)
(*   val(<written words>) = val(ref_sub (word p) x y)                        *)
(*   val(<written words>) = val(ref_neg (word p) x)                          *)
(*                                                                           *)
(* with `val x < p', `val y < p' (`val x <= p' for neg) among the hypotheses *)
(* and the machine's own accumulator equations (including the flag word's    *)
(* defining equation) among the assumptions.  No flag *meaning* is derived,  *)
(* so no curve-specific comparison has to be proved in real arithmetic: the  *)
(* hardware carry and the reference's word comparison are related inside the *)
(* bit-level instance.                                                       *)
(*                                                                           *)
(* Note on HOL Light parsing: `-` binds tighter than `+', so `a + p - b' is  *)
(* `a + (p - b)'.  Every statement below is written in that form on purpose; *)
(* SUB_REARRANGE is the bridge between it and the `(a + p) - b' form the     *)
(* subtraction lemmas produce.                                               *)
(* ========================================================================= *)

(* sub: subtract, and add pw back exactly when the subtraction borrowed.    *)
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
(* without borrow the machine keeps x - y, which is already the residue *)
let REF_SUB_KEEP = prove
 (`!a b p:num. b <= a /\ a < p ==> a - b = (a + p - b) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a + p - b) = (a - b) + p` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  REWRITE_TAC[MOD_ADD_SELF] THEN
  CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC)
in
(* with borrow the machine writes (x - y mod 2^k) + p, which wraps to x+p-y *)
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
(* The one lemma that carries MOD for subtraction; every width, every pw. *)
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
(* neg: zero if the input is zero, pw - x otherwise. *)
let ref_neg = new_definition
 `ref_neg (pw:W word) (x:W word) =
    if x = word(0:num) then word(0:num) else word_sub pw x`
in
let NEG_REF_VAL = prove
 (`!(pw:W word) (x:W word).
       0 < val pw /\ val x <= val pw
       ==> val(ref_neg pw x) = (val pw - val x) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `val(pw:W word) < 2 EXP dimindex(:W) /\
    val(x:W word) < 2 EXP dimindex(:W)`
    STRIP_ASSUME_TAC THENL [REWRITE_TAC[VAL_BOUND]; ALL_TAC] THEN
  REWRITE_TAC[ref_neg; GSYM VAL_EQ_0] THEN
  ASM_CASES_TAC `val(x:W word) = 0` THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0; SUB_0] THEN REWRITE_TAC[MOD_REFL];
     ASM_SIMP_TAC[VAL_WORD_SUB_CASES] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC])
in
let NEG_REF_VAL_WORD = prove
 (`!p (x:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x <= p
       ==> val(ref_neg (word p : W word) x) = (p - val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`] NEG_REF_VAL))) THEN
  ASM_REWRITE_TAC[])
in
(* the int `rem' specification of sub, brought to the ref_sub residue *)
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
let BRIDGE_REF2_LEMMAS =
  [MOD_ADD_SELF; SUB_REARRANGE; REF_SUB_KEEP; REF_SUB_BORROW; SUB_REF_VAL;
   SUB_REF_VAL_WORD; NEG_REF_VAL; NEG_REF_VAL_WORD; SUB_INT_REM_MOD]
in
let BRIDGE_SPEC_LEMMAS = BRIDGE_SPEC_LEMMAS @ BRIDGE_REF2_LEMMAS
in
(* A numeral can reach the goal in two shapes: the tagged form the parser and
   `mk_numeral` build, `NUMERAL(BIT1(BIT0(...)))`, and the same bit chain with
   the tag stripped.  Both print as the decimal literal, so the mismatch is
   invisible in a log and `aconv` alone misses the range hypothesis (measured:
   `neg_p25519`, hypothesis present, `aconv` false, `p` not `is_numeral`).
   Compare modulo the tag. *)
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
(* Find `tm < p` (or `tm <= p`) in the context.  Returns the hypothesis, the
   modulus term actually written there (a tagged numeral) and, when the goal's
   copy of the modulus is the untagged shape, the equation that puts the tagged
   one into the goal.  The word-level lemma's side conditions are arithmetic on
   the numeral, so the tagged form is the one to work with. *)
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
let BRIDGE_LE_HYP tag p tm asl =
  BRIDGE_FIND_BOUND tag `(<=):num->num->bool` p tm asl
in
(* zero and width side conditions of the word-level ref lemmas *)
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
(* sub: the spec is `&<written value> = (&m - &n) rem &p'.  The body is the
   same for the SAT close and the algebraic close (IX.83); only `finish' --
   `BRIDGE_FINISH_KEEP_TAC' or `BRIDGE_FINISH_KEEP_ALG_TAC' -- differs, so a
   measurement of one route cannot drift from the other's statement. *)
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
let BRIDGE_SUB_REF_TAC expand pth : tactic =
  bridge_sub_ref_core "BRIDGE_SUB_REF_TAC" BRIDGE_FINISH_KEEP_TAC expand pth
in
let BRIDGE_SUB_REF_ALG_TAC expand pth : tactic =
  bridge_sub_ref_core "BRIDGE_SUB_REF_ALG_TAC" BRIDGE_FINISH_KEEP_ALG_TAC expand pth
in
(* neg: the spec is `bignum_from_memory (...) s = (p - n) MOD p'.  As for
   `sub', the SAT and algebraic routes share the reduction and differ only in
   the finish. *)
let bridge_neg_ref_core tag finish expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,rhs) = dest_eq w in
    let (dif,pt) = dest_binop `(MOD):num->num->num` rhs in
    let n = rand dif and p0 = rand pt in
    let (hn,p,eqn) = BRIDGE_LE_HYP tag p0 n asl in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS n in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS lhs in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw] (INST_TYPE [wt,`:W`] NEG_REF_VAL_WORD) in
    let (a0,a1) = BRIDGE_REF_SIDES tag p lem in
    let hx = REWRITE_RULE[GSYM thx] hn in
    let rth = MP lem (end_itlist CONJ [a0; a1; hx]) in
    let rth = SYM (REWRITE_RULE[thx] rth) in
    (REWRITE_TAC eqn THEN
     REWRITE_TAC[rth; SYM thw; ref_neg; LET_DEF; LET_END_DEF] THEN
     finish expand) (asl,w))
in
let BRIDGE_NEG_REF_TAC expand pth : tactic =
  bridge_neg_ref_core "BRIDGE_NEG_REF_TAC" BRIDGE_FINISH_KEEP_TAC expand pth
in
let BRIDGE_NEG_REF_ALG_TAC expand pth : tactic =
  bridge_neg_ref_core "BRIDGE_NEG_REF_ALG_TAC" BRIDGE_FINISH_KEEP_ALG_TAC expand pth
in
(* ========================================================================= *)
(* 9. Deriving the simulator's carry and flag facts.                        *)
(*                                                                           *)
(* The routines that compare-and-mask (P-384, and the same shape elsewhere)  *)
(* leave the proof with three obligations that used to be transcribed from   *)
(* the human proof: a per-limb carry telescope, the meaning of the compare   *)
(* flag, and the value of the CSETM mask.  The lemmas below are the general  *)
(* telescope; the tactics read the accumulator equations the simulator emits *)
(* and instantiate the lemmas at the limb words and carries actually present. *)
(* No curve constant occurs in any lemma: the modulus is an argument of the  *)
(* flag tactic and enters only as an *evaluated* instance.                   *)
(*                                                                           *)
(* The telescope is stated over `bignum_of_wordlist' because that is how the *)
(* simulator hands the limb sums back.  `LENGTH (CONS x xs)' is kept in the  *)
(* conclusion on purpose: the step lemma must compose with the previous      *)
(* step, whose exponent is `LENGTH' of the list it already built.            *)
(* ========================================================================= *)

let EXP64_SUC = prove
 (`!n:num. 2 EXP (64 * SUC n) = 2 EXP 64 * 2 EXP (64 * n)`,
  GEN_TAC THEN SUBGOAL_THEN `64 * SUC n = 64 * n + 64` SUBST1_TAC THENL
   [ARITH_TAC; ALL_TAC] THEN REWRITE_TAC[EXP_ADD] THEN ARITH_TAC)
in
(* addition: one limb, carrying `b' in and `c' out *)
let CARRY_CHAIN_ADD_STEP = prove
 (`!(b:bool) (c:bool) (cf:bool) (x:int64) (y:int64) (s:int64)
    (xs:int64 list) (ys:int64 list) (ss:int64 list).
      val x + val y + bitval b = val s + 2 EXP 64 * bitval c /\
      bignum_of_wordlist xs + bignum_of_wordlist ys + bitval c =
        bignum_of_wordlist ss + 2 EXP (64 * LENGTH xs) * bitval cf
      ==> bignum_of_wordlist (CONS x xs) + bignum_of_wordlist (CONS y ys) +
            bitval b =
          bignum_of_wordlist (CONS s ss) +
            2 EXP (64 * LENGTH (CONS x xs)) * bitval cf`,
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP64_SUC] THEN
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC)
in
let CARRY_CHAIN_ADD_BASE = prove
 (`!(c:bool) (cf:bool).
      c = cf
      ==> bignum_of_wordlist ([]:int64 list) +
            bignum_of_wordlist ([]:int64 list) + bitval c =
          bignum_of_wordlist ([]:int64 list) +
            2 EXP (64 * LENGTH ([]:int64 list)) * bitval cf`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_REWRITE_TAC[])
in
(* subtraction: one limb, borrowing `b' in and `c' out *)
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
(* the borrow produced by a subtract chain is the comparison *)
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
(* the final borrow is a negation of the carry the simulator names *)
let FLAG_LE = prove
 (`!b:bool A B:num. (~b <=> A < B) ==> (b <=> B <= A)`,
  MESON_TAC[NOT_LT])
in
(* numeral normalisation of the simulator's real accumulator equations *)
let ADD_ACC_NUM_0 = prove
 (`!(x:int64) (y:int64) (z:int64) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real = &(val x) + &(val y)
      ==> val x + val y + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  REWRITE_TAC[REAL_ADD_LID] THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in
let ADD_ACC_NUM = prove
 (`!(x:int64) (y:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(val y) + &(bitval b)
      ==> val x + val y + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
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
let ADC_NUM = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val z + 2 EXP 64 * bitval c = val x + bitval b`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in
let BRIDGE_REAL_BITVAL_NOT = prove
 (`!b:bool. &(bitval(~b)):real = &1 - &(bitval b)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; REAL_SUB_RZERO; REAL_SUB_REFL])
in
let REAL_EXP64_SUB1 = prove
 (`&(2 EXP 64 - 1):real = &2 pow 64 - &1`,
  CONV_TAC SYM_CONV THEN
  MP_TAC (MATCH_MP REAL_OF_NUM_SUB (ARITH_RULE `1 <= 2 EXP 64`)) THEN
  REWRITE_TAC[REAL_OF_NUM_POW] THEN DISCH_TAC THEN ASM_REWRITE_TAC[])
in
let VAL_WORD_ALLONES = prove
 (`val(word (2 EXP 64 - 1):int64) = 2 EXP 64 - 1`,
  REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN
  SUBGOAL_THEN `2 EXP 64 - 1 < 2 EXP 64` ASSUME_TAC THENL
   [ARITH_TAC; ASM_SIMP_TAC[MOD_LT]])
in
(* an all-ones limb written by ADCS x XZR is a subtract-with-borrow limb *)
let ADC_ALLONES_NUM = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val x + 2 EXP 64 * bitval(~c) =
          val(word (2 EXP 64 - 1):int64) + bitval(~b) + val z`,
  REPEAT GEN_TAC THEN REWRITE_TAC[VAL_WORD_ALLONES] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  REWRITE_TAC[BRIDGE_REAL_BITVAL_NOT; REAL_EXP64_SUB1] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in
(* a two-bit CSETM condition and its mask word *)
let VAL_WORD_ADD_BITVAL = prove
 (`!a b:bool.
      val(word_add (word (0 + bitval a):int64) (word (bitval b):int64)) =
      bitval a + bitval b`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `bitval a + bitval b < 2 EXP 64` ASSUME_TAC THENL
   [MP_TAC (SPEC `a:bool` BITVAL_BOUND) THEN
    MP_TAC (SPEC `b:bool` BITVAL_BOUND) THEN ARITH_TAC;
    ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; DIMINDEX_64; MOD_LT;
                 ADD_CLAUSES]])
in
let BITVAL_ADD_ZERO = prove
 (`!a b:bool. bitval a + bitval b = 0 <=> ~a /\ ~b`,
  REPEAT GEN_TAC THEN ASM_CASES_TAC `a:bool` THEN
  ASM_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; ADD_CLAUSES; NOT_CLAUSES; EQ_CLAUSES] THEN
  ARITH_TAC)
in
let CSETM_EQ = prove
 (`!p:bool. (if p then (word 0:int64) else word (2 EXP 64 - 1)) =
            word_neg(word (bitval(~p)))`,
  GEN_TAC THEN BOOL_CASES_TAC `p:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; word_neg] THEN
  REWRITE_TAC[ARITH_RULE `2 EXP 64 - 1 = 18446744073709551615`] THEN
  CONV_TAC WORD_REDUCE_CONV)
in
(* ========================================================================= *)
(* 9b. Parsing the accumulator state.                                        *)
(* ========================================================================= *)

let PAT_ADD0 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) + &(val (y:int64))`
in
let PAT_ADD1 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) + &(val (y:int64)) + &(bitval (b:bool))`
in
let PAT_SBC0 = `--(&2 pow 64) * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) - &(n:num)`
in
let PAT_SBC1 = `--(&2 pow 64) * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) - &(n:num) - &(bitval (b:bool))`
in
let PAT_ADC = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
               &(val (x:int64)) + &(bitval (b:bool))`
in
let PAT_NSUB = `val (x:int64) + 2 EXP 64 * bitval (c:bool) =
                val (y:int64) + bitval (b:bool) + val (z:int64)`
in
let BRIDGE_MATCH_BIND pat tm names =
  let (_,tmin,_) = term_match [] pat tm in
  map (fun v -> rev_assoc v tmin) names
in
(* the limb words the routine actually keeps in registers *)
let BRIDGE_OUTPUT_REGS asl =
  let regset = ref [] in
  List.iter (fun (_,th) ->
    match concl th with
    | Comb(Comb(Const("=",_),
                Comb(Comb(Const("read",_), Const(nm,_)), _)), rhs)
        when String.length nm > 0 && nm.[0] = 'X' ->
        if not (List.exists (aconv rhs) !regset) then regset := rhs :: !regset
    | _ -> ()) asl;
  !regset
in
(* ========================================================================= *)
(* 9c. The three tactics.                                                    *)
(* ========================================================================= *)

(* Fold the per-limb addition equations into the one telescope. *)
let BRIDGE_CARRY_CONSERVE_TAC : tactic = fun (asl,w) ->
  let recs = ref [] in
  List.iter (fun (_,th) ->
    let t = concl th in
    try
      let [c;z;x;y;b] =
        BRIDGE_MATCH_BIND PAT_ADD1 t
          [`c:bool`; `z:int64`; `x:int64`; `y:int64`; `b:bool`] in
      recs := ("A1",th,c,z,x,y,Some b) :: !recs
    with _ ->
    try
      let [c;z;x;y] =
        BRIDGE_MATCH_BIND PAT_ADD0 t
          [`c:bool`; `z:int64`; `x:int64`; `y:int64`] in
      recs := ("A0",th,c,z,x,y,None) :: !recs
    with _ -> ()) asl;
  let regset = BRIDGE_OUTPUT_REGS asl in
  let isreg z = List.exists (aconv z) regset in
  let rec chain_build remaining prev acc =
    let cands = List.filter (fun (_,_,_,z,_,_,_) -> isreg z) remaining in
    let cands = List.filter (fun (_,_,_,_,_,_,b) ->
        match b with Some bb -> aconv bb prev | None -> false) cands in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith "BRIDGE_CARRY_CONSERVE_TAC: ambiguous chain" in
  let start = List.filter (fun (_,_,_,_,_,_,b) -> b = None) !recs in
  let limbs = match start with
    | [r] -> let (_,_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) !recs) c [r]
    | _ -> failwith "BRIDGE_CARRY_CONSERVE_TAC: no unique first limb" in
  if limbs = [] then failwith "BRIDGE_CARRY_CONSERVE_TAC: empty chain";
  let numeq (_,th,_,z,x,y,b) =
    match b with None -> MATCH_MP ADD_ACC_NUM_0 th
    | Some _ -> MATCH_MP ADD_ACC_NUM th in
  let arr = Array.of_list limbs in
  let k = Array.length arr in
  let lastc = let (_,_,c,_,_,_,_) = arr.(k-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_ADD_BASE) (REFL lastc) in
  let rec fold i =
    if i >= k then base
    else MATCH_MP CARRY_CHAIN_ADD_STEP (CONJ (numeq arr.(i)) (fold (i+1))) in
  let th = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES; LENGTH] (fold 0) in
  ASSUME_TAC th (asl,w)
in
(* Fold the compare equations and read off what the final flag means. *)
let BRIDGE_CMP_FLAG_TAC (pth:thm) : tactic = fun (asl,w) ->
  let recs = ref [] in
  let numeral_word n =
    let valth = WORD_VAL_CONV
        (mk_comb(`val:int64->num`, mk_comb(`word:num->int64`, n))) in
    (mk_comb(`word:num->int64`, n),
     AP_TERM `real_of_num:num->real` (SYM valth)) in
  let subtrahend th n =
    match n with
    | Comb(Const("val",_),w) -> (w,th)
    | _ when is_numeral n ->
        let (y,rw) = numeral_word n in (y, REWRITE_RULE[rw] th)
    | _ -> failwith "BRIDGE_CMP_FLAG_TAC: unexpected subtrahend" in
  List.iter (fun (_,th) ->
    let t = concl th in
    let addrec kind th c z x y b =
      recs := (kind,th,c,z,x,y,b) :: !recs in
    try
      let [c;z;x;n;b] =
        BRIDGE_MATCH_BIND PAT_SBC1 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`; `b:bool`] in
      let (y,th') = subtrahend th n in
      addrec "S" th' c z x y (Some b)
    with _ ->
    try
      let [c;z;x;n] =
        BRIDGE_MATCH_BIND PAT_SBC0 t
          [`c:bool`; `z:int64`; `x:int64`; `n:num`] in
      let (y,th') = subtrahend th n in
      addrec "S" th' c z x y None
    with _ ->
    try
      let [c;z;x;b] =
        BRIDGE_MATCH_BIND PAT_ADC t
          [`c:bool`; `z:int64`; `x:int64`; `b:bool`] in
      addrec "C" th c z x `word 0` (Some b)
    with _ -> ()) asl;
  let nrecs = List.map (fun (kind,th,c,z,x,y,b) ->
      match kind with
      | "S" -> (match b with
                | None -> MATCH_MP SBC_ACC_NUM_0 th
                | Some _ -> MATCH_MP SBC_ACC_NUM th)
      | _ -> REWRITE_RULE[NOT_CLAUSES] (MATCH_MP ADC_ALLONES_NUM th)) !recs in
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
    | _ -> failwith "BRIDGE_CMP_FLAG_TAC: ambiguous chain" in
  let start = List.filter (fun (_,_,_,_,_,b) -> aconv b `F`) nrecs in
  let limbs = match start with
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) nrecs) c [r]
    | _ -> failwith "BRIDGE_CMP_FLAG_TAC: no unique first limb" in
  if limbs = [] then failwith "BRIDGE_CMP_FLAG_TAC: empty chain";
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
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, tys) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, tys) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, tys) in
  let cf = let (_,c,_,_,_,_) = arr.(k-1) in c in
  let pconst = lhand (concl pth) in
  let big_conv = BIGNUM_OF_WORDLIST_CONV THENC
                 DEPTH_CONV WORD_VAL_CONV THENC
                 REWRITE_CONV[VAL_WORD_ALLONES] THENC
                 NUM_REDUCE_CONV in
  let pval = prove(mk_eq(mk_comb(`bignum_of_wordlist`,ys), pconst),
    REWRITE_TAC[pth] THEN CONV_TAC (LAND_CONV big_conv) THEN
    CONV_TAC NUM_EQ_CONV) in
  let lenf = prove(
    subst [ss, `ll:int64 list`; xs, `mm:int64 list`]
      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
    REWRITE_TAC[LENGTH]) in
  let ktm = subst [xs, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let boundf = MP (ISPECL [ss; ktm] BIGNUM_BOUND) lenf in
  let lem = ISPECL [xs; ys; ss; cf] SUB_CHAIN_FLAG in
  let th = MP lem (end_itlist CONJ [cons; lenf; boundf]) in
  let th = REWRITE_RULE[pval] th in
  let th = MATCH_MP FLAG_LE th in
  ASSUME_TAC th (asl,w)
in
(* ========================================================================= *)
(* 9d. Two-sided borrow certificate for the early subtract chain.            *)
(*                                                                           *)
(* The first chain's limbs are subtract-with-borrow equations               *)
(*                                                                           *)
(*   --(&2 pow 64) * &(bitval c) + &(val z) = &(val x) - &(n) [- &(bitval b)] *)
(*                                                                           *)
(* Converting each to the natural-number form with `SBC_ACC_NUM[_0]' and     *)
(* folding with `CARRY_CHAIN_SUB_STEP' gives the single aggregate           *)
(*                                                                           *)
(*   M + R * bitval cf = N + S,   R = 2 EXP (64 * LENGTH xs),                *)
(*                                                                           *)
(* where `M = bignum_of_wordlist xs', `N = bignum_of_wordlist ys',           *)
(* `S = bignum_of_wordlist ss'.  `BIGNUM_BOUND' supplies `S < R', and        *)
(* `SUB_FLAG_ARITH' decides both sides at once:                              *)
(*                                                                           *)
(*   cf = 0  ==>  M = N + S,  S >= 0  ==>  N <= M,  so ~(M < N);             *)
(*   cf = 1  ==>  M + R = N + S,  S < R  ==>  M < N.                         *)
(*                                                                           *)
(* No `DECARRY_RULE' rewrite and no `BOUNDER_TAC' search: the only bound is  *)
(* `S < R', which `BIGNUM_BOUND' states from the limb count alone.  Nothing  *)
(* here names a width, a curve constant or an index; the chain, the words,   *)
(* the weight, the bound and the two digit-sum variables are all read from   *)
(* the accumulator equations and the context.  Any shape that does not yield *)
(* those values raises `Failure', so the caller can keep the old route.      *)
(* ========================================================================= *)

(* Every word of a flat digit sum `c0 * val w0 + c1 * val w1 + ...', in order. *)
(* The coefficients are not inspected: the word sequence is what identifies   *)
(* the digit-sum hypothesis, and a wrong match simply fails the final check. *)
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
(* Find the context equation that turns `bignum_of_wordlist ws' into the      *)
(* variable the goal names.  The digit-sum hypothesis introduced by          *)
(* `BIGNUM_DIGITIZE_TAC' is `v = flat'; it is selected by matching the flat   *)
(* sum's `val' words against the words the accumulator equations produced,    *)
(* so no variable name or limb index is fixed here.                          *)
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
  (* 1. collect the subtract-with-borrow limbs, in context order *)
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
  (* 2. each limb as a natural-number equation, then order by borrow-in *)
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
  (* 3. fold the telescope *)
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
  (* 4. the one required bound: S < R, from the discovered limb count *)
  let lenf = prove(
    subst [ss, `ll:int64 list`; xs, `mm:int64 list`]
      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
    REWRITE_TAC[LENGTH]) in
  let ktm = subst [xs, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let boundf = MP (ISPECL [ss; ktm] BIGNUM_BOUND) lenf in
  (* 5. cf <=> bignum xs < bignum ys *)
  let lem = ISPECL [xs; ys; ss; cf] SUB_CHAIN_FLAG in
  let th = MP lem (end_itlist CONJ [cons; lenf; boundf]) in
  (* 6. reconcile `bignum_of_wordlist xs' and `bignum_of_wordlist ys' with  *)
  (*    the two digit-sum variables of the goal, by word list, not by name  *)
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
(* Read the CSETM result back as a mask over the two bits it tested. *)
let PAT_MASKCOND =
 `val (word_add (word (0 + bitval (a:bool)):int64) (word (bitval (b:bool)):int64)) = 0`
in
let BRIDGE_MASK_SELECT_TAC : tactic = fun (asl,w) ->
  let pick = ref None in
  List.iter (fun (_,th) ->
    if !pick = None then
      match concl th with
      | Comb(Comb(Const("=",_), Comb(Comb(Const("read",_), _), _)), rhs) ->
          (try
             let (cnd,_) = dest_cond rhs in
             if can (BRIDGE_MATCH_BIND PAT_MASKCOND cnd)
                    [`a:bool`; `b:bool`]
             then pick := Some (th, cnd)
           with _ -> ())
      | _ -> ()) asl;
  match !pick with
  | None -> failwith "BRIDGE_MASK_SELECT_TAC: no two-bit CSETM assumption"
  | Some (th0, cnd) ->
      let [a;b] = BRIDGE_MATCH_BIND PAT_MASKCOND cnd [`a:bool`; `b:bool`] in
      let cond_eq = prove(mk_eq(cnd, mk_neg(mk_disj(a,b))),
        REWRITE_TAC[VAL_WORD_ADD_BITVAL; BITVAL_ADD_ZERO] THEN MESON_TAC[]) in
      let cth = REWRITE_RULE[NOT_CLAUSES]
                  (ISPEC (mk_neg(mk_disj(a,b))) CSETM_EQ) in
      let th = REWRITE_RULE[cond_eq] th0 in
      ASSUME_TAC (TRANS th cth) (asl,w)
in
(* `BRIDGE_FINISH_KEEP_TAC` with the zero-test fold applied first, so that the
   branch condition the reference's `if x = word 0` leaves behind is the same
   limb-wise conjunction the machine's OR zero test has been folded to.
   `BRIDGE_ZERO_TEST_TAC' is section 6c.2c. *)
let BRIDGE_FINISH_KEEP_ZERO_TAC expand : tactic =
  fun g ->
    (BRIDGE_ZERO_TEST_TAC THEN
     BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
     expand THEN
     RULE_ASSUM_TAC (CONV_RULE BRIDGE_TO_WORD_CONV) THEN
     CONV_TAC BRIDGE_TO_WORD_CONV THEN
     BRIDGE_CSAT_TAC) g
in
(* neg through the reference function, with the zero test folded.  Same body as
   BRIDGE_NEG_REF_TAC; only the finish differs. *)
let BRIDGE_NEG_REF_ZERO_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,rhs) = dest_eq w in
    let (dif,pt) = dest_binop `(MOD):num->num->num` rhs in
    let n = rand dif and p0 = rand pt in
    let (hn,p,eqn) = BRIDGE_LE_HYP "BRIDGE_NEG_REF_ZERO_TAC" p0 n asl in
    let (xw,thx) = BRIDGE_WORD_OF_DIGITS n in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS lhs in
    let wt = bridge_finty (bridge_word_width (type_of xw)) in
    let lem = SPECL [p; xw] (INST_TYPE [wt,`:W`] NEG_REF_VAL_WORD) in
    let (a0,a1) = BRIDGE_REF_SIDES "BRIDGE_NEG_REF_ZERO_TAC" p lem in
    let hx = REWRITE_RULE[GSYM thx] hn in
    let rth = MP lem (end_itlist CONJ [a0; a1; hx]) in
    let rth = SYM (REWRITE_RULE[thx] rth) in
    (REWRITE_TAC eqn THEN
     REWRITE_TAC[rth; SYM thw; ref_neg; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_ZERO_TAC expand) (asl,w))
in
(* ========================================================================= *)
(* 10. Direct residue close for a subtract-with-borrow shape (XXXVII).       *)
(*                                                                           *)
(* The reference/aggregate/24-leaf path is not needed once the borrow is      *)
(* known.  For `arm.bignum_sub_p25519' the machine leaves                      *)
(*                                                                           *)
(*   &(val sum_s11 + 2 EXP 64 * val sum_s12 + 2 EXP 128 * val sum_s13 +       *)
(*     2 EXP 192 * val (word_and sum_s14 (word (2 EXP 63 - 1))))              *)
(*     = (&m - &n) rem &p_25519                                              *)
(*                                                                           *)
(* with the early-borrow fact `carry_s8 <=> m < n' already substituted.  The  *)
(* written value is congruent to `m - n + p * b' modulo `2 EXP 255' (the top  *)
(* limb keeps 63 bits above the three full limbs), the machine's conditional  *)
(* correction `C' satisfies `C = 2 EXP 255 - p', and the residue             *)
(*                                                                           *)
(*   r = if b then &m - &n + &p else &m - &n                                 *)
(*                                                                           *)
(* has `0 <= r < p < 2 EXP 255'.  EQUAL_FROM_CONGRUENT_REAL then turns the   *)
(* congruence into equality, and INT_REM_UNIQ turns `r' into the `rem'.       *)
(*                                                                           *)
(* Every quantity is read from the goal, the modulus definition theorem and  *)
(* the accumulator equations.  In particular the limb base is the exponent  *)
(* of the second digit, the congruence modulus is the top weight plus the    *)
(* mask width, the correction is the word under the substituted borrow       *)
(* condition, and the modulus value comes from `pth'.  Nothing here names a  *)
(* curve constant.  Any shape that does not yield those values falls through  *)
(* to the unchanged reference close.                                         *)
(* ========================================================================= *)

let bridge_sub_num_add_tm = `(+):num->num->num`
and bridge_sub_num_mul_tm = `(*):num->num->num`
and bridge_sub_num_exp_tm = `(EXP):num->num->num`
and bridge_sub_num_sub_tm = `(-):num->num->num`
and bridge_sub_num_lt_tm = `(<):num->num->bool`
and bridge_sub_int_sub_tm = `(-):int->int->int`
and bridge_sub_int_rem_tm = `(rem):int->int->int`
in
(* `2^k' as a Num value, for the small exponents a residue close needs. *)
let bridge_sub_pow2 k =
  let rec go n = if n <= 0 then num_1
    else Num.mult_num (Num.num_of_int 2) (go (n - 1)) in
  go k
in
(* Flatten the right/left-associated digit sum into its terms in order. *)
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
(* One digit: `2 EXP e * val x', where the top digit may be `word_and' masked.
   Returns the weight exponent, the word and the (mask value, mask term). *)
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
(* The early-borrow fact leaves `bitval c' with `c' not a boolean variable. *)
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
(* The conditional word the machine applies: `if cond then word C else word 0'
   in either orientation.  Its value is compared with `2^k - p' by the caller;
   the kernel proof below derives the congruence itself. *)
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
(* A boolean abbreviation name that occurs nowhere in the goal or context. *)
let bridge_sub_fresh_bool (asl) w =
  let rec pick i =
    let name = if i = 0 then "bb" else "bb_" ^ string_of_int i in
    let v = mk_var(name,`:bool`) in
    if vfree_in v w || List.exists (fun (_,th) -> vfree_in v (concl th)) asl
    then pick (i + 1) else v in
  pick 0
in
(* Build the close for the recognised goal, or return None.  Recognition is
   purely structural and reads no curve name; the arithmetic is Harrison's
   direct-residue argument with the discovered constants. *)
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
    (* limb base: the exponent step between digit 0 and digit 1 *)
    let base = match List.nth parsed 1 with (e,_,_) -> e in
    let weights_ok =
      List.for_all
        (fun (i,(e,_,_)) ->
           Num.eq_num e (Num.mult_num base (Num.num_of_int i)))
        (List.mapi (fun i p -> (i,p)) parsed) in
    if not weights_ok then
      failwith "BRIDGE_SUB_RESIDUE: digit weights are not limb-base powers";
    (* only the top digit may be masked, and the mask must be a top truncation *)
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
    (* congruence modulus: top weight plus the bit kept in the top limb *)
    let k_num = Num.add_num top_e (Num.num_of_int wbits) in
    let k = Num.int_of_num k_num in
    (* the modulus value comes from its definition theorem *)
    let (pl, pr) = dest_eq (concl pth) in
    if not (aconv pl p0) then
      failwith "BRIDGE_SUB_RESIDUE: modulus theorem is not the goal modulus";
    let p_num = dest_numeral pr in
    let h_num = bridge_sub_pow2 k in
    if not (Num.lt_num num_0 p_num) || not (Num.lt_num p_num h_num) then
      failwith "BRIDGE_SUB_RESIDUE: modulus is not in (0, 2^k)";
    let delta = Num.sub_num h_num p_num in
    (* the borrow condition and the conditional correction *)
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
    (* the range hypotheses the final arithmetic consumes *)
    let (hm,_,_) = BRIDGE_BOUND_HYP "BRIDGE_SUB_RESIDUE" p0 m asl in
    let (hn,_,_) = BRIDGE_BOUND_HYP "BRIDGE_SUB_RESIDUE" p0 n asl in
    let (mname,_) = dest_var m and (nname,_) = dest_var n in
    (* the residue `r = if b then &m - &n + &p else &m - &n' *)
    let im = mk_comb(bridge_int_of_num_tm, m)
    and inn = mk_comb(bridge_int_of_num_tm, n) in
    let d = mk_binop bridge_sub_int_sub_tm im inn in
    let mid = mk_cond(cond, mk_binop bridge_int_add_tm d pt, d) in
    let dterm =
      mk_cond(cond, bridge_int_lit (Num.minus_num num_1), bridge_int_lit num_0) in
    let kterm = mk_numeral k_num in
    (* `word (2 EXP w - 1)' spelling of the top mask, proved from the goal's
       own numeral so the rewrite cannot depend on its tag *)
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
(* The entry point.  The residue close fires only on the shape it can justify;
   every other goal takes the unchanged reference close.  `expanded' is the
   caller's bignum expansion, used only by the fallback (the residue goal has
   already been expanded by the emitted finalisation step). *)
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
(* ========================================================================= *)
(* 11. Folded additive residue close (LV).                                   *)
(*                                                                           *)
(* Unlike `sub` (section 10), the written value of an add is not a single    *)
(* flat digit sum: the machine folds the sum limb by limb and then folds a   *)
(* constant correction vector, and the written value is a selector over the  *)
(* two routes.  This close reconstructs both telescopes from the accumulator *)
(* equations in the context, reads the limb base out of each telescope's own *)
(* exponent, and applies one generic lemma:                                *)
(*                                                                           *)
(*   M < p, N < p, 2*p <= E,                                                *)
(*   M + N = S + E*bitval c8,  S + K = Z + E*bitval c13,                    *)
(*   S < E, Z < E, p + K = E                                                *)
(*     ==> (M + N) MOD p = (if c13 then Z else S).                          *)
(*                                                                           *)
(* No radix is spelled here.  `E` is the limb base of the discovered chain:  *)
(* it is the exponent `2 EXP (64 * LENGTH xs)` of the fold itself, evaluated *)
(* only after the chain has been found; the correction telescope is required *)
(* to have the same base, which is a check, not an assumption.  `S < E` and *)
(* `Z < E` are `BIGNUM_BOUND` at the discovered limb count; no limb bound is *)
(* collected by hand.                                                        *)
(*                                                                           *)
(* Recorded limitation: one base is shared by both telescopes, so a machine  *)
(* whose correction chain is wider than its sum chain is rejected here (the  *)
(* base-equality proof fails) and takes the fallback.  The shape is          *)
(* recognised structurally; an unrecognised shape raises `Failure' and the   *)
(* caller keeps its previous route.  Nothing is guessed.                     *)
(* ========================================================================= *)

let VAL_WORD_EQ_64 = prove
 (`!k:num. k < 2 EXP 64 ==> val(word k:int64) = k`,
  GEN_TAC THEN REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN
  DISCH_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[])
in
(* a constant limb of the correction chain as a natural-number equation *)
let ADD_ACC_NUM_CONST_W = prove
 (`!(x:int64) (z:int64) (k:num) (b:bool) (c:bool).
      k < 2 EXP 64 /\
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k + &(bitval b)
      ==> val x + val(word k:int64) + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  ASM_REAL_ARITH_TAC)
in
let ADD_ACC_NUM_CONST_W0 = prove
 (`!(x:int64) (z:int64) (k:num) (c:bool).
      k < 2 EXP 64 /\
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k
      ==> val x + val(word k:int64) + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  ASM_REAL_ARITH_TAC)
in
(* a zero constant limb is the same equation at `word 0' *)
let ADD_ACC_BIT_WORD = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val x + val(word 0:int64) + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN REWRITE_TAC[VAL_WORD_0; ADD_CLAUSES] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in
(* a sum below its own limb base cannot have produced the top carry *)
let ADD_TOP_FLAG_NONE = prove
 (`!A S E:num (c:bool).
      A = S + E * bitval c /\ S < E /\ A < E ==> ~c`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC)
in
(* the whole close, with the limb base as a parameter *)
let ADD_RESIDUE_FOLD = prove
 (`!p K M N S Z E:num (c8:bool) (c13:bool).
      0 < p /\ p + K = E /\ 2 * p <= E /\
      M < p /\ N < p /\
      M + N = S + E * bitval c8 /\
      S + K = Z + E * bitval c13 /\
      S < E /\ Z < E
      ==> (M + N) MOD p = (if c13 then Z else S)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `M + N < E` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `~c8` ASSUME_TAC THENL
   [ MATCH_MP_TAC ADD_TOP_FLAG_NONE THEN
     MAP_EVERY EXISTS_TAC [`M + N:num`; `S:num`; `E:num`] THEN
     ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `M + N = S` ASSUME_TAC THENL
   [ MP_TAC (ASSUME `M + N = S + E * bitval c8`) THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]; ALL_TAC ] THEN
  SUBGOAL_THEN `c13 <=> p <= S` ASSUME_TAC THENL
   [ ASM_CASES_TAC `c13:bool` THENL
      [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c13:bool`));
        SUBST_ALL_TAC (EQF_INTRO (ASSUME `~c13`)) ] THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     REWRITE_TAC[EQ_CLAUSES] THEN ASM_ARITH_TAC;
     ALL_TAC ] THEN
  ASM_CASES_TAC `c13:bool` THENL
   [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c13:bool`)) THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN
     SUBGOAL_THEN `Z = S - p` ASSUME_TAC THENL
      [ MP_TAC (ASSUME `S + K = Z + E`) THEN ASM_ARITH_TAC; ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN
     MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC;
     SUBST_ALL_TAC (EQF_INTRO (ASSUME `~c13`)) THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN
     SUBGOAL_THEN `S < p` ASSUME_TAC THENL
      [ MP_TAC (ASSUME `S + K = Z`) THEN ASM_ARITH_TAC; ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN
     MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ])
in
(* ------------------------------------------------------------------------- *)
(* Recognition of the two additive chains.                                   *)
(* ------------------------------------------------------------------------- *)

(* constant correction limbs, distinguished from the sum chain by a numeral
   right-hand operand *)
let PAT_ADD_CONST0 =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(k:num)`
in
let PAT_ADD_CONST1 =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(k:num) + &(bitval (b:bool))`
in
let PAT_ADD_CONSTB =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(bitval (b:bool))`
in
(* a limb record is (natural-number equation, carry out, output word, left
   operand word, right operand word, carry in option). *)
let bridge_add_match_sum tag t th =
  let _ = tag in
  try
    let [c;z;x;y;b] =
      BRIDGE_MATCH_BIND PAT_ADD1 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`; `b:bool`] in
    Some (MATCH_MP ADD_ACC_NUM th, c, z, x, y, Some b)
  with Failure _ ->
  try
    let [c;z;x;y] =
      BRIDGE_MATCH_BIND PAT_ADD0 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`] in
    Some (MATCH_MP ADD_ACC_NUM_0 th, c, z, x, y, None)
  with Failure _ -> None
in
let bridge_add_word_of_numeral tag k =
  if not (is_numeral k) then
    failwith (tag ^ ": constant limb is not a numeral");
  mk_comb(`word:num->int64`, k)
in
let bridge_add_match_const tag t th =
  try
    let [c;z;x;k;b] =
      BRIDGE_MATCH_BIND PAT_ADD_CONST1 t
        [`c:bool`; `z:int64`; `x:int64`; `k:num`; `b:bool`] in
    let y = bridge_add_word_of_numeral tag k in
    let kbound = prove(mk_binop `(<):num->num->bool` k `2 EXP 64`, ARITH_TAC) in
    Some (MATCH_MP ADD_ACC_NUM_CONST_W (CONJ kbound th), c, z, x, y, Some b)
  with Failure _ ->
  try
    let [c;z;x;k] =
      BRIDGE_MATCH_BIND PAT_ADD_CONST0 t
        [`c:bool`; `z:int64`; `x:int64`; `k:num`] in
    let y = bridge_add_word_of_numeral tag k in
    let kbound = prove(mk_binop `(<):num->num->bool` k `2 EXP 64`, ARITH_TAC) in
    Some (MATCH_MP ADD_ACC_NUM_CONST_W0 (CONJ kbound th), c, z, x, y, None)
  with Failure _ ->
  try
    let [c;z;x;b] =
      BRIDGE_MATCH_BIND PAT_ADD_CONSTB t
        [`c:bool`; `z:int64`; `x:int64`; `b:bool`] in
    Some (MATCH_MP ADD_ACC_BIT_WORD th, c, z, x, `word 0:int64`, Some b)
  with Failure _ -> None
in
(* order the limbs least-significant first by following the carry in/out chain *)
let bridge_add_order_fold tag recs =
  let rec chain_build remaining prev acc =
    let cands = List.filter
        (fun (_,_,_,_,_,b) -> match b with Some bb -> aconv bb prev | None -> false)
        remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith (tag ^ ": ambiguous chain") in
  let start = List.filter (fun (_,_,_,_,_,b) -> b = None) recs in
  match start with
  | [r] -> let (_,c,_,_,_,_) = r in
           chain_build (List.filter (fun r' -> r' <> r) recs) c [r]
  | _ -> failwith (tag ^ ": no unique first limb")
in
let bridge_add_fold_recs tag limbs =
  if limbs = [] then failwith (tag ^ ": empty chain");
  let arr = Array.of_list limbs in
  let n = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(n-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_ADD_BASE) (REFL lastc) in
  let rec fold i =
    if i >= n then base
    else let (numeq,_,_,_,_,_) = arr.(i) in
         MATCH_MP CARRY_CHAIN_ADD_STEP (CONJ numeq (fold (i+1))) in
  let th = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, `:int64`) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, `:int64`) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, `:int64`) in
  (xs, ys, ss, lastc, th)
in
let bridge_add_fold_chain tag asl matcher =
  let recs = ref [] in
  List.iter
    (fun (_,th) ->
       match matcher tag (concl th) th with
       | Some r -> recs := r :: !recs
       | None -> ())
    asl;
  let limbs = bridge_add_order_fold tag !recs in
  bridge_add_fold_recs tag limbs
in
(* the factor `2 EXP (64 * LENGTH xs)' of a folded telescope *)
let bridge_add_fold_base th =
  let (_, r) = dest_eq (concl th) in
  let (_, prod) = dest_binop `(+):num->num->num` r in
  let (e, _) = dest_binop `(*):num->num->num` prod in e
in
(* evaluate a `2 EXP (64 * LENGTH xs)' term and return `term = numeral' *)
let bridge_add_fold_base_value tag tm =
  let l = REWRITE_CONV[LENGTH] tm in
  let r =
    try NUM_REDUCE_CONV (rand (concl l))
    with Failure _ -> failwith (tag ^ ": cannot evaluate the limb base") in
  TRANS l r
in
let bridge_add_flat bm l =
  let th = BIGNUM_OF_WORDLIST_CONV (bm l) in
  (rand (concl th), th)
in
(* ------------------------------------------------------------------------- *)
(* The plan.  Recognition is structural; any shape it cannot justify raises  *)
(* `Failure', and the caller keeps its previous route.                       *)
(* ------------------------------------------------------------------------- *)

let bridge_add_residue_plan (asl) w (pth:thm) : tactic option =
  try
    let tag = "BRIDGE_ADD_RESIDUE" in
    let (lhs, rhs) = dest_eq w in
    let (sum, pt) = dest_binop `(MOD):num->num->num` lhs in
    let (mt, nt) = dest_binop `(+):num->num->num` sum in
    let p0 = pt in
    (* the goal's modulus is the numeral its definition theorem names *)
    let (_, pr) = dest_eq (concl pth) in
    if not (aconv pr p0) then
      failwith (tag ^ ": modulus theorem is not the goal modulus");
    let p_num = dest_numeral p0 in
    (* the two telescopes *)
    let (xs_a, ys_a, ss_a, c8, h_add) =
      bridge_add_fold_chain (tag ^ "(sum)") asl bridge_add_match_sum in
    let (xs_c, ys_c, ss_c, c13, h_cor) =
      bridge_add_fold_chain (tag ^ "(const)") asl bridge_add_match_const in
    (* limb base, read from the sum telescope's own exponent *)
    let etm = bridge_add_fold_base h_add in
    let ebase = bridge_add_fold_base_value tag etm in
    let enum = rand (concl ebase) in
    let e_num = dest_numeral enum in
    let etcm = bridge_add_fold_base h_cor in
    let etcm_base = bridge_add_fold_base_value tag etcm in
    if not (aconv (rand (concl etcm_base)) enum) then
      failwith (tag ^ ": correction chain has a different limb base");
    (* recognition-side arithmetic guards *)
    if not (Num.lt_num p_num e_num) then
      failwith (tag ^ ": modulus is not below the limb base");
    if not (Num.le_num (Num.mult_num (Num.num_of_int 2) p_num) e_num) then
      failwith (tag ^ ": 2*p exceeds the limb base");
    (* flat digit sums and their connection to the goal's own summands *)
    let bm l = mk_comb(`bignum_of_wordlist:int64 list->num`, l) in
    let (mflat, wm0) = bridge_add_flat bm xs_a in
    let (nflat, wn0) = bridge_add_flat bm ys_a in
    let (sflat, ws) = bridge_add_flat bm ss_a in
    let (sflat_c, ws_c) = bridge_add_flat bm xs_c in
    let (tflat, wt) = bridge_add_flat bm ss_c in
    let wm = TRANS wm0 (prove(mk_eq(mflat, mt), ARITH_TAC)) in
    let wn = TRANS wn0 (prove(mk_eq(nflat, nt), ARITH_TAC)) in
    let ws_x = TRANS ws_c (prove(mk_eq(sflat_c, sflat), ARITH_TAC)) in
    let h_add' = REWRITE_RULE[wm; wn; ws; ebase] h_add in
    (* the correction constants sum to the limb base minus the modulus *)
    let wc = prove(mk_eq(bm ys_c, mk_binop `(-):num->num->num` enum p0),
        CONV_TAC (LAND_CONV BIGNUM_OF_WORDLIST_CONV) THEN
        CONV_TAC (DEPTH_CONV WORD_VAL_CONV) THEN
        CONV_TAC (BINOP_CONV NUM_REDUCE_CONV THENC NUM_EQ_CONV)) in
    let h_cor' = REWRITE_RULE[ws_x; wt; wc; etcm_base] h_cor in
    (* both digit sums are below the limb base, by BIGNUM_BOUND *)
    let len_a = prove(
        subst [ss_a, `ll:int64 list`; xs_a, `mm:int64 list`]
          `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
        REWRITE_TAC[LENGTH]) in
    let ka = subst [xs_a, `mm:int64 list`] `LENGTH (mm:int64 list)` in
    let ba = MP (ISPECL [ss_a; ka] BIGNUM_BOUND) len_a in
    let sbound = REWRITE_RULE[ws; ebase] ba in
    let len_c = prove(
        subst [ss_c, `ll:int64 list`; xs_c, `mm:int64 list`]
          `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
        REWRITE_TAC[LENGTH]) in
    let kc = subst [xs_c, `mm:int64 list`] `LENGTH (mm:int64 list)` in
    let bc = MP (ISPECL [ss_c; kc] BIGNUM_BOUND) len_c in
    let tbound = REWRITE_RULE[wt; etcm_base] bc in
    (* the written value is the selector over the two routes *)
    let conds = find_terms is_cond rhs in
    let cond = match conds with
      | c0::_ -> fst (dest_cond c0)
      | [] -> failwith (tag ^ ": no selector in the written value") in
    if not (is_neg cond && aconv (rand cond) c13) then
      failwith (tag ^ ": selector is not the negation of the correction carry");
    let hrhs = prove(mk_eq(rhs, mk_cond(c13, tflat, sflat)),
        ASM_CASES_TAC `c13:bool` THEN
        ASM_REWRITE_TAC[NOT_CLAUSES; COND_CLAUSES] THEN
        ARITH_TAC) in
    let ktm = mk_binop `(-):num->num->num` enum p0 in
    let hk = prove(mk_eq(mk_binop `(+):num->num->num` p0 ktm, enum), ARITH_TAC) in
    (* the ambient range hypotheses *)
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p0) in
    let bound tm =
      try snd (List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith (tag ^ ": missing `x < p' hypothesis") in
    let hm = bound mt and hn = bound nt in
    let limbs = List.length (dest_list ss_a) in
    let note () =
      bridge_slice_note
        "TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=%d radix_bits=%d"
        limbs (64 * limbs);
      bridge_slice_note
        "LEVER modular-projection limbs=%d k=%d result=checked"
        limbs (64 * limbs);
      bridge_slice_note
        "LEVER aggregate-cache result=replaced-by-residue reason=additive-fold";
      bridge_slice_note
        "LEVER carry-certificate result=replaced-by-residue reason=additive-fold";
      bridge_slice_note
        "LEVER hoist result=replaced-by-residue reason=additive-fold" in
    Some (fun g ->
      let r =
        (REWRITE_TAC[hrhs] THEN
         MATCH_MP_TAC
           (ISPECL [p0; ktm; mt; nt; sflat; tflat; enum; c8; c13]
              ADD_RESIDUE_FOLD) THEN
         REPEAT CONJ_TAC THENL
          [ ARITH_TAC;
            ACCEPT_TAC hk;
            ARITH_TAC;
            ACCEPT_TAC hm;
            ACCEPT_TAC hn;
            ACCEPT_TAC h_add';
            ACCEPT_TAC h_cor';
            ACCEPT_TAC sbound;
            ACCEPT_TAC tbound ]) g in
      note ();
      r)
  with Failure msg ->
    bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s" msg;
    bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
      (String.concat "_" (String.split_on_char ' ' msg));
    None
in
(* ------------------------------------------------------------------------- *)
(* Entry points.  `BRIDGE_ADD_REF_ALG_TAC` keeps its name (the emitter's gate
   and the phase marker anchor on it) and now runs the folded residue close;
   the aggregate algebra close is the fallback for an unrecognised shape. *)
(* ------------------------------------------------------------------------- *)

let bridge_add_residue_dispatch tag expand pth (asl,w) =
  let fallback () = bridge_add_ref_alg_close expand (asl,w) in
  match bridge_add_residue_plan asl w pth with
  | Some tac ->
      (try tac (asl,w)
       with Failure msg ->
         bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s"
           (String.concat "_" (String.split_on_char ' ' msg));
         bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
           (String.concat "_" (String.split_on_char ' ' msg));
         fallback ())
  | None -> fallback ()
in
let BRIDGE_ADD_RESIDUE_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  bridge_add_residue_dispatch "BRIDGE_ADD_RESIDUE_ALG_TAC" expand pth
in
let BRIDGE_ADD_REF_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  bridge_add_residue_dispatch "BRIDGE_ADD_REF_ALG_TAC" expand pth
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
(* ========================================================================= *)
(* bridge_half_compat.ml -- restore the standard `ODD_DOUBLE' before the      *)
(* halving residue certificate is inlined.                                    *)
(*                                                                           *)
(* `tools/bridge_half.ml' was proved in the pure `hol_lib' harness, where     *)
(* HOL's own                                                                 *)
(*                                                                           *)
(*   ODD_DOUBLE : !n. ODD (SUC (2 * n))                                       *)
(*                                                                           *)
(* is in scope.  `arm/proofs/base.ml' does `loadt "common/for_hollight.ml"',  *)
(* which *replaces* that binding with                                            *)
(*                                                                           *)
(*   ODD_DOUBLE : !n. ~ODD (2 * n)                                            *)
(*                                                                           *)
(* (`.bench/s2n-bignum/common/for_hollight.ml', line 125).  Both are true and *)
(* zero-hypothesis, but `EVEN_NOT_SUC2' (and hence `MOD_CANCEL_2' and         *)
(* `HALF_RESIDUE') rewrites with the standard statement, so in the full word *)
(* environment its `REWRITE_TAC[ODD_DOUBLE]' matches nothing and the proof    *)
(* stops.  Re-binding `ODD_DOUBLE' to the standard statement here, inlined    *)
(* immediately before `bridge_half.ml', restores the environment the file was *)
(* proved in.  Nothing after this point in a halving answer uses `ODD_DOUBLE',*)
(* so the re-binding is inert for the reference close itself.                *)
(*                                                                           *)
(* `bridge_half.ml' is not edited; this file only re-establishes a standard   *)
(* library lemma, with the same proof `arith.ml' uses.                       *)
(* ========================================================================= *)

let ODD_DOUBLE = prove
 (`!n:num. ODD (SUC (2 * n))`,
  REWRITE_TAC[ODD] THEN REWRITE_TAC[NOT_ODD; EVEN_DOUBLE])
in
(* tools/bridge_half.ml — halving residue certificate for odd primes.
 * The `bignum_half` spec is  bignum(z) = (inverse_mod p 2 * n) MOD p  with n < p.
 * Since p is odd, inverse_mod p 2 = (p+1) DIV 2, and the machine computes
 *   h = (n + (if ODD n then p else 0)) DIV 2 .
 * HALF_RESIDUE proves  h = (n * ((p+1) DIV 2)) MOD p  for EVERY odd prime p
 * (p256, p384, p256k1, sm2, p521 are all odd), with no curve-specific constants.
 * Supporting lemmas: parity (EVEN_NOT_SUC2), the doubled-residue split
 * (MOD_TWICE), and modular cancellation by 2 (MOD_CANCEL_2) — the last is the
 * general "2 is invertible mod an odd modulus" fact, reused for any halving /
 * odd-modulus selection. All four are proven with 0 hypotheses; only core num
 * lemmas are used (MOD_UNIQ, MOD_MULT_LMOD, DIVISION_0, MOD_LT_EQ, LEF... etc).
 * Kept in its own file (LXXIII / bridge_seeded.ml precedent) so tools/bridge.ml
 * stays byte-identical and no inlined-answer digest moves.
 * See research/receipts/xcii2-half-residue-certificate.md.
 *)

let EVEN_NOT_SUC2 = prove
 (`!x y. ~(2 * x = 2 * y + 1)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `EVEN (2 * x)` ASSUME_TAC THENL
   [ REWRITE_TAC[EVEN_DOUBLE] ; ALL_TAC ] THEN
  SUBGOAL_THEN `ODD (2 * x)` ASSUME_TAC THENL
   [ SUBGOAL_THEN `2 * y + 1 = SUC (2 * y)` ASSUME_TAC THENL
      [ ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REWRITE_TAC[ODD_DOUBLE] ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(EVEN (2 * x) /\ ODD (2 * x))` MP_TAC THENL
   [ REWRITE_TAC[EVEN_AND_ODD] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let MOD_TWICE = prove
 (`!p x. 0 < p /\ x < p
    ==> (2 * x) MOD p = (if 2 * x < p then 2 * x else 2 * x - p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN COND_CASES_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ;
     SUBGOAL_THEN `2 * x = (2 * x - p) + 1 * p` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(2 * x) MOD p = (2 * x - p) MOD p` SUBST1_TAC THENL
      [ ACCEPT_TAC (MP (ISPECL [`2 * x:num`; `2 * x - p`; `p:num`; `1`] MOD_EQ)
                     (ASSUME `2 * x = (2 * x - p) + 1 * p`)) ;
        MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ] ])
in
let MOD_CANCEL_2 = prove
 (`!p a b. ODD p /\ a < p /\ b < p /\ (2 * a) MOD p = (2 * b) MOD p ==> a = b`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `?k. p = 2 * k + 1` STRIP_ASSUME_TAC THENL
   [ MP_TAC (ISPEC `p:num` ODD_EXISTS) THEN ASM_REWRITE_TAC[] THEN
     REPEAT STRIP_TAC THEN EXISTS_TAC `m:num` THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBST_ALL_TAC (ASSUME `p = 2 * k + 1`) THEN
  SUBGOAL_THEN `0 < 2 * k + 1` ASSUME_TAC THENL [ ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * a) MOD (2 * k + 1) =
                (if 2 * a < 2 * k + 1 then 2 * a else 2 * a - (2 * k + 1))`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_TWICE THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * b) MOD (2 * k + 1) =
                (if 2 * b < 2 * k + 1 then 2 * b else 2 * b - (2 * k + 1))`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_TWICE THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_CASES_TAC `2 * a < 2 * k + 1` THENL
   [ ASM_CASES_TAC `2 * b < 2 * k + 1` THENL
      [ UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN ASM_ARITH_TAC ;
        UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
        SUBGOAL_THEN `2 * b = 2 * (a + k) + 1` ASSUME_TAC THENL
         [ ASM_ARITH_TAC ; ALL_TAC ] THEN
        MP_TAC (ISPECL [`b:num`; `a + k:num`] EVEN_NOT_SUC2) THEN
        ASM_REWRITE_TAC[] ] ;
     ASM_CASES_TAC `2 * b < 2 * k + 1` THENL
      [ UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
        SUBGOAL_THEN `2 * a = 2 * (b + k) + 1` ASSUME_TAC THENL
         [ ASM_ARITH_TAC ; ALL_TAC ] THEN
        MP_TAC (ISPECL [`a:num`; `b + k:num`] EVEN_NOT_SUC2) THEN
        ASM_REWRITE_TAC[] ;
        UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN ASM_ARITH_TAC ] ])
in
let HALF_SUM_EVEN = prove
 (`!p n. ODD p ==> EVEN (n + (if ODD n then p else 0))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN COND_CASES_TAC THENL
   [ REWRITE_TAC[EVEN_ADD] THEN ASM_REWRITE_TAC[GSYM NOT_ODD] ;
     REWRITE_TAC[ADD_CLAUSES] THEN ASM_REWRITE_TAC[GSYM NOT_ODD] ])
in
let HALF_RESIDUE = prove
 (`!p n. 0 < p /\ ODD p /\ n < p
    ==> (n + (if ODD n then p else 0)) DIV 2
        = (n * ((p + 1) DIV 2)) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `EVEN (n + (if ODD n then p else 0))` ASSUME_TAC THENL
   [ MATCH_MP_TAC HALF_SUM_EVEN THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(n + (if ODD n then p else 0)) MOD 2 = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[GSYM EVEN_MOD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 * ((n + (if ODD n then p else 0)) DIV 2) = n + (if ODD n then p else 0)` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`n + (if ODD n then p else 0)`; `2`] DIVISION_0) THEN
     REWRITE_TAC[ASSUME `(n + (if ODD n then p else 0)) MOD 2 = 0`] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(if ODD n then p else 0) <= p` ASSUME_TAC THENL
   [ COND_CASES_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(n + (if ODD n then p else 0)) DIV 2 < p` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p = n` ASSUME_TAC THENL
   [ REWRITE_TAC[ASSUME `2 * ((n + (if ODD n then p else 0)) DIV 2) = n + (if ODD n then p else 0)`] THEN
     COND_CASES_TAC THENL
      [ ASM_REWRITE_TAC[] THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN CONJ_TAC THENL
         [ ARITH_TAC ; ASM_ARITH_TAC ] ;
        ASM_REWRITE_TAC[ADD_CLAUSES] THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `EVEN (p + 1)` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `p:num` ODD_EXISTS) THEN ASM_REWRITE_TAC[] THEN
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `p + 1 = 2 * (m + 1)` ASSUME_TAC THENL [ASM_ARITH_TAC;ALL_TAC] THEN
     ASM_REWRITE_TAC[EVEN_DOUBLE] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(p + 1) MOD 2 = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[GSYM EVEN_MOD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 * ((p + 1) DIV 2) = p + 1` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`p + 1`;`2`] DIVISION_0) THEN
     REWRITE_TAC[ASSUME `(p + 1) MOD 2 = 0`] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p = n` ASSUME_TAC THENL
   [ SUBGOAL_THEN `2 * ((n * ((p + 1) DIV 2)) MOD p) = ((n * ((p + 1) DIV 2)) MOD p) * 2` ASSUME_TAC THENL [ARITH_TAC;ALL_TAC] THEN
     REWRITE_TAC[ASSUME `2 * ((n * ((p + 1) DIV 2)) MOD p) = ((n * ((p + 1) DIV 2)) MOD p) * 2`] THEN
     REWRITE_TAC[MOD_MULT_LMOD] THEN
     SUBGOAL_THEN `(n * ((p + 1) DIV 2)) * 2 = n * (p + 1)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `(n * ((p + 1) DIV 2)) * 2 = n * (2 * ((p + 1) DIV 2))` ASSUME_TAC THENL
         [ REWRITE_TAC[MULT_AC] ; ALL_TAC ] THEN
        SUBGOAL_THEN `n * (2 * ((p + 1) DIV 2)) = n * (p + 1)` ASSUME_TAC THENL
         [ REWRITE_TAC[ASSUME `2 * ((p + 1) DIV 2) = p + 1`] ; ALL_TAC ] THEN
        MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `n * (2 * ((p + 1) DIV 2))` THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     REWRITE_TAC[ASSUME `(n * ((p + 1) DIV 2)) * 2 = n * (p + 1)`] THEN
     MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `n:num` THEN CONJ_TAC THENL
      [ REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_CLAUSES] ; ASM_ARITH_TAC ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(n * ((p + 1) DIV 2)) MOD p < p` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p =
                (2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p` ASSUME_TAC THENL
   [ ACCEPT_TAC (TRANS (ASSUME `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p = n`)
                       (GSYM (ASSUME `(2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p = n`))) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`p:num`; `(n + (if ODD n then p else 0)) DIV 2`; `(n * ((p + 1) DIV 2)) MOD p`] MOD_CANCEL_2) THEN REPEAT CONJ_TAC THENL
   [ ACCEPT_TAC (ASSUME `ODD p`) ;
     ACCEPT_TAC (ASSUME `(n + (if ODD n then p else 0)) DIV 2 < p`) ;
     ACCEPT_TAC (ASSUME `(n * ((p + 1) DIV 2)) MOD p < p`) ;
     ACCEPT_TAC (ASSUME `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p = (2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p`) ])
in
(* ========================================================================= *)
(* bridge_half_ref.ml -- the reusable reference-function route for halving.  *)
(*                                                                           *)
(* The `bignum_half' spec is  bignum(z) = (inverse_mod p 2 * n) MOD p  with  *)
(* `n < p'.  The machine computes                                              *)
(*                                                                           *)
(*   h = (n + (if ODD n then p else 0)) DIV 2                                 *)
(*                                                                           *)
(* exactly (a masked add of the full modulus, then a one-word shift).  The    *)
(* already-proven HALF_RESIDUE (tools/bridge_half.ml) shows                  *)
(*                                                                           *)
(*   h = (n * ((p+1) DIV 2)) MOD p                                            *)
(*                                                                           *)
(* and, for odd p, INVERSE_MOD_2 below shows (p+1) DIV 2 = inverse_mod p 2.   *)
(*                                                                           *)
(* The reference function models the machine *bit for bit*.  A naive         *)
(* `word_ushr (word_add x p) 1' is NOT faithful when p is close to 2^W        *)
(* (p256, p384): the sum `n + p' can exceed 2^W, the carry word the machine   *)
(* keeps is dropped by a W-bit `word_add', and the shifted result is off by   *)
(* 2^(W-1).  The faithful single-word model shifts first and adds half the    *)
(* modulus under the low-bit mask:                                            *)
(*                                                                           *)
(*   ref_half pw x =                                                          *)
(*     word_add (word_ushr x 1)                                               *)
(*       (word_and (word_neg (word_and x (word 1)))                           *)
(*                 (word_add (word_ushr pw 1) (word 1)))                      *)
(*                                                                           *)
(* For odd p this equals (x + m*p) DIV 2 as a W-bit word for EVERY x (the     *)
(* machine's discarded carry cancels), so the SAT finish is a straight         *)
(* word-equation with no `2^(W-1) <= p' assumption and no special case for    *)
(* the sparse p521 (whose p sits far below 2^W).  The `val x < p' guard is     *)
(* what HALF_REF_VAL_WORD needs to place the result back below p.             *)
(*                                                                           *)
(* Every lemma below is a pure consequence of the word/MOD library and        *)
(* HALF_RESIDUE.  `tools/bridge.ml' and `tools/bridge_half.ml' are not edited;*)
(* this file is inlined after both, so `ref_add'/`ADD_REF_VAL'/`HALF_RESIDUE' *)
(* are already in scope.                                                      *)
(*                                                                           *)
(* Type annotations: `SPECL' does no type instantiation, so every term given  *)
(* to it carries its `:W word' type.                                          *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* Halving the modulus: 2 * (m DIV 2) + 1 = m for odd m, and 2 * (m DIV 2)   *)
(* = m for even m.  These are the only division facts the value lemma needs.  *)
(* ------------------------------------------------------------------------- *)

let DIV2_EVEN = prove
 (`!m:num. EVEN m ==> 2 * (m DIV 2) = m`,
  GEN_TAC THEN REWRITE_TAC[EVEN_EXISTS] THEN
  DISCH_THEN(CHOOSE_THEN SUBST1_TAC) THEN
  SUBGOAL_THEN `(2 * m') DIV 2 = m'` SUBST1_TAC THENL
   [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `0` THEN
     REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL [ARITH_TAC; ARITH_TAC] ;
     REFL_TAC ])
in
let DIV2_ODD_ADD = prove
 (`!m:num. ODD m ==> 2 * (m DIV 2) + 1 = m`,
  GEN_TAC THEN REWRITE_TAC[ODD_EXISTS] THEN
  DISCH_THEN(CHOOSE_THEN SUBST1_TAC) THEN
  SUBGOAL_THEN `(SUC (2 * m')) DIV 2 = m'` SUBST1_TAC THENL
   [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `1` THEN
     CONJ_TAC THENL [ARITH_TAC; ARITH_TAC] ;
     ARITH_TAC ])
in
let ODD_POS = prove
 (`!n:num. ODD n ==> 0 < n`,
  GEN_TAC THEN REWRITE_TAC[LT_NZ] THEN DISCH_TAC THEN
  DISCH_TAC THEN UNDISCH_TAC `ODD (n:num)` THEN ASM_REWRITE_TAC[ODD])
in
(* ------------------------------------------------------------------------- *)
(* The inverse of 2 modulo an odd prime is (p+1) DIV 2.                       *)
(* ------------------------------------------------------------------------- *)

let INVERSE_MOD_2 = prove
 (`!p:num. ODD p /\ 1 < p ==> inverse_mod p 2 = (p + 1) DIV 2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `EVEN (p + 1)` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `p:num` ODD_EXISTS) THEN ASM_REWRITE_TAC[] THEN
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `p + 1 = 2 * (m + 1)` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[EVEN_DOUBLE] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `(p + 1) MOD 2 = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[GSYM EVEN_MOD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 * ((p + 1) DIV 2) = p + 1` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`p + 1`; `2`] DIVISION_0) THEN
     REWRITE_TAC[ASSUME `(p + 1) MOD 2 = 0`] THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  MATCH_MP_TAC INVERSE_MOD_UNIQUE THEN
  ASM_REWRITE_TAC[] THEN
  CONJ_TAC THENL
   [ REWRITE_TAC[CONG] THEN
     SUBGOAL_THEN `(p + 1) MOD p = 1` SUBST1_TAC THENL
      [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
        CONJ_TAC THENL [ARITH_TAC; ASM_ARITH_TAC] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `1 MOD p = 1` SUBST1_TAC THENL
      [ MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ; REFL_TAC ] ;
     CONJ_TAC THENL
      [ MATCH_MP_TAC(ARITH_RULE `2 * x <= p + 1 ==> x <= p`) THEN
        REWRITE_TAC[DIV_MUL_LE] ;
        DISCH_TAC THEN FIRST_X_ASSUM(MP_TAC o CONJUNCT1) THEN ASM_ARITH_TAC ] ])
in
(* ------------------------------------------------------------------------- *)
(* Value of the masked half-modulus.  `word_and x (word 1)' is the low bit,  *)
(* `word_neg' turns it into an all-ones mask, and the mask AND preserves or  *)
(* zeroes the operand.                                                       *)
(* ------------------------------------------------------------------------- *)

(* word_neg(word 1) is the all-ones mask: it is word_not(word 0). *)
let AND_NEG_ONE = prove
 (`!q:W word. word_and (word_neg (word 1:W word)) q = q`,
  GEN_TAC THEN
  SUBGOAL_THEN `word_neg (word 1:W word) = word_not (word 0:W word)`
    SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NEG_1; VAL_WORD_NOT; VAL_WORD_0; SUB_0] ;
     REWRITE_TAC[WORD_AND_NOT0] ])
in
let VAL_AND_NEG_LSB = prove
 (`!x (q:W word).
      val(word_and (word_neg (word_and x (word 1))) q) =
      (if bit 0 x then val q else 0)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[WORD_AND_1] THEN
  ASM_CASES_TAC `bit 0 (x:W word)` THENL
   [ ASM_REWRITE_TAC[COND_CLAUSES; AND_NEG_ONE] ;
     ASM_REWRITE_TAC[COND_CLAUSES; WORD_NEG_0; WORD_AND_0; VAL_WORD_0] ])
in
(* val(word_add (word_ushr (word p) 1) (word 1)) = p DIV 2 + 1, for odd p. *)
let VAL_HALF_PW = prove
 (`!p:num. ODD p /\ p < 2 EXP dimindex(:W)
     ==> val(word_add (word_ushr (word p : W word) 1) (word 1)) = p DIV 2 + 1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `0 < p` ASSUME_TAC THENL
   [ MATCH_MP_TAC ODD_POS THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[VAL_WORD_ADD; VAL_WORD_USHR; VAL_WORD_1; EXP_1] THEN
  SUBGOAL_THEN `p DIV 2 + 1 < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [ SUBGOAL_THEN `p DIV 2 + 1 <= p` ASSUME_TAC THENL
      [ MATCH_MP_TAC(ARITH_RULE `2 * x <= p /\ 1 <= p ==> x + 1 <= p`) THEN
        CONJ_TAC THENL [ REWRITE_TAC[DIV_MUL_LE] ; ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     ASM_ARITH_TAC ;
     MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ])
in
(* ------------------------------------------------------------------------- *)
(* The reference half, and the lemma that carries the MOD.                    *)
(* ------------------------------------------------------------------------- *)

let ref_half = new_definition
 `ref_half (pw:W word) (x:W word) =
    word_add (word_ushr x 1)
      (word_and (word_neg (word_and x (word 1)))
                (word_add (word_ushr pw 1) (word 1)))`
in
let HALF_REF_VAL_WORD = prove
 (`!p (x:W word).
       0 < p /\ ODD p /\ 1 < p /\ p < 2 EXP dimindex(:W) /\ val x < p
       ==> val(ref_half (word p : W word) x)
           = (inverse_mod p 2 * val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `val(word_add (word_ushr (word p : W word) 1) (word 1))
                = p DIV 2 + 1` ASSUME_TAC THENL
   [ MATCH_MP_TAC VAL_HALF_PW THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(word_and (word_neg (word_and (x:W word) (word 1)))
        (word_add (word_ushr (word p : W word) 1) (word 1)))
    = (if ODD(val (x:W word)) then p DIV 2 + 1 else 0)` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_AND_NEG_LSB] THEN ASM_REWRITE_TAC[BIT_LSB] ;
     ALL_TAC ] THEN
  REWRITE_TAC[ref_half; VAL_WORD_ADD; VAL_WORD_USHR; EXP_1] THEN
  ASM_REWRITE_TAC[] THEN
  (* The `(x:W word)' annotations are load-bearing: without them each
     quotation invents a fresh `val' type variable and the case splits and
     subgoals stop sharing the goal's `val (x:W word)'. *)
  SUBGOAL_THEN
   `2 * (val (x:W word) DIV 2 +
         (if ODD(val (x:W word)) then p DIV 2 + 1 else 0))
    = val (x:W word) + (if ODD(val (x:W word)) then p else 0)`
    ASSUME_TAC THENL
   [ ASM_CASES_TAC `ODD(val (x:W word))` THEN ASM_REWRITE_TAC[] THENL
      [ SUBGOAL_THEN `2 * (val (x:W word) DIV 2) + 1 = val (x:W word)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC DIV2_ODD_ADD THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        SUBGOAL_THEN `2 * (p DIV 2) + 1 = p` ASSUME_TAC THENL
         [ MATCH_MP_TAC DIV2_ODD_ADD THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        SUBGOAL_THEN
         `2 * (val (x:W word) DIV 2 + (p DIV 2 + 1))
          = (2 * (val (x:W word) DIV 2) + 1) + (2 * (p DIV 2) + 1)`
          SUBST1_TAC THENL
         [ ARITH_TAC ; ALL_TAC ] THEN
        ASM_REWRITE_TAC[] ;
        ASM_SIMP_TAC[ADD_CLAUSES] THEN MATCH_MP_TAC DIV2_EVEN THEN
        REWRITE_TAC[GSYM NOT_ODD] THEN ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `val (x:W word) DIV 2 +
    (if ODD(val (x:W word)) then p DIV 2 + 1 else 0)
    < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [ SUBGOAL_THEN
      `val (x:W word) + (if ODD(val (x:W word)) then p else 0)
       < 2 * 2 EXP dimindex(:W)`
      ASSUME_TAC THENL
      [ ASM_CASES_TAC `ODD(val (x:W word))` THEN ASM_REWRITE_TAC[] THEN
        ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_LT] THEN
  SUBGOAL_THEN
   `val (x:W word) DIV 2 +
    (if ODD(val (x:W word)) then p DIV 2 + 1 else 0)
    = (val (x:W word) + (if ODD(val (x:W word)) then p else 0)) DIV 2`
    ASSUME_TAC THENL
   [ SUBGOAL_THEN
      `2 * ((val (x:W word) +
             (if ODD(val (x:W word)) then p else 0)) DIV 2)
       = val (x:W word) + (if ODD(val (x:W word)) then p else 0)`
        ASSUME_TAC THENL
      [ MATCH_MP_TAC DIV2_EVEN THEN MATCH_MP_TAC HALF_SUM_EVEN THEN
        ASM_REWRITE_TAC[] ;
        ALL_TAC ] THEN
     ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN
   `(val (x:W word) + (if ODD(val (x:W word)) then p else 0)) DIV 2
    = (val (x:W word) * ((p + 1) DIV 2)) MOD p` ASSUME_TAC THENL
   [ MATCH_MP_TAC HALF_RESIDUE THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `(p + 1) DIV 2 = inverse_mod p 2` ASSUME_TAC THENL
   [ CONV_TAC SYM_CONV THEN MATCH_MP_TAC INVERSE_MOD_2 THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN
   `val (x:W word) * inverse_mod p 2 = inverse_mod p 2 * val (x:W word)`
   SUBST1_TAC THENL
   [ REWRITE_TAC[MULT_SYM] ; REFL_TAC ])
in
(* ------------------------------------------------------------------------- *)
(* Entry point: postcondition `(inverse_mod p 2 * B) MOD p = written'.        *)
(*                                                                           *)
(* Mirror of BRIDGE_ADD_REF_TAC.  The spec side is a product by the modular   *)
(* inverse of 2, so the operand is one digit sum B and HALF_REF_VAL_WORD      *)
(* carries the MOD.  The four numeric antecedents (0 < p, ODD p, p < 2^W and  *)
(* the ambient `B < p') are discharged: the first three by computation, the   *)
(* last from the guard hypothesis exactly as the add tactic does.             *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_HALF_REF_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (prod,p) = dest_binop `(MOD):num->num->num` lhs in
    let (_,b) = dest_binop `(*):num->num->num` prod in
    let (bw,thb) = BRIDGE_WORD_OF_DIGITS b in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of bw)) in
    let lem = SPECL [p; bw] (INST_TYPE [wt,`:W`] HALF_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 5 then
      failwith "BRIDGE_HALF_REF_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1, CONV_TAC NUM_REDUCE_CONV) in
    let s3 = prove(List.nth ants 2, CONV_TAC NUM_LT_CONV) in
    let s4 = prove(List.nth ants 3,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_HALF_REF_TAC: missing `B < p' hypothesis" in
    let hlt = REWRITE_RULE[GSYM thb] (bound b) in
    let rth = MP lem (end_itlist CONJ [s1; s2; s3; s4; hlt]) in
    let rth = SYM (REWRITE_RULE[thb] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_half; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_TAC expand) (asl,w))
in
(fun g ->
  try
    (MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `n:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "n_" `read (memory :> bytes (x,8 * 4)) s0` THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_HALF_P256K1_EXEC [7;8;10;12;14] (1--17) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
RULE_ASSUM_TAC(REWRITE_RULE [REAL_BITVAL_NOT; ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
CONV_TAC SYM_CONV THEN CONV_TAC(RAND_CONV BIGNUM_LEXPAND_CONV) THEN
ASM_REWRITE_TAC[] THEN DISCARD_STATE_TAC "s17" THEN
BRIDGE_HALF_REF_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_256k1) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_HALF_P256K1_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
