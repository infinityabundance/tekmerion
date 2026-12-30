open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_tomont_p384_mc = define_from_elf "bignum_tomont_p384_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_tomont_p384.o";;
let bignum_tomont_p384_tmc = define_trimmed "bignum_tomont_p384_tmc" bignum_tomont_p384_mc;;
let BIGNUM_TOMONT_P384_EXEC = X86_MK_CORE_EXEC_RULE bignum_tomont_p384_tmc;;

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
        nonoverlapping (word pc,0x44f) (z,8 * 6)
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_tomont_p384_tmc) /\
                  read RIP s = word(pc + 0x09) /\
                  C_ARGUMENTS [z; x] s /\
                  bignum_from_memory (x,6) s = a)
             (\s. read RIP s = word (pc + 0x445) /\
                  bignum_from_memory (z,6) s = (2 EXP 384 * a) MOD p_384)
             (MAYCHANGE [RIP; RSI; RAX; RBP; RCX; RDX;
                         R8; R9; R10; R11; R12; R13; R14; R15] ,,
              MAYCHANGE [memory :> bytes(z,8 * 6)] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`;;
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
(* ------------------------------------------------------------------------- *)
(* 6c.1b Exact rational Farkas + Chvatal-Gomory linear certificate.          *)
(*                                                                           *)
(* The oracle close and the aggregate-fact phase used to hand a variable     *)
(* bundle of integer hypotheses (up to ~60 at a branch close and ~50 in the  *)
(* fact phase) to `INT_ARITH_TAC'.  Measured per-callsite costs in the       *)
(* published captures were ~56K-180K inferences per slim close and ~51K-    *)
(* 629K per aggregate fact.  The replacement below is the                 *)
(* same generic bounded certificate calculus already used by the CMUL and    *)
(* forward-Montgomery bridges (`cmr_linear_cert_prove`/`fwd_linear_cert_    *)
(* prove`): exact rational Phase-I simplex (Bland's rule, iteration budget), *)
(* bounded Chvatal-Gomory rounding cuts for integer infeasibility, exact    *)
(* denominator clearing, and replay with derived kernel rules only.  The     *)
(* parser normalises negated comparisons and conjunctions through derived    *)
(* rules (`INT_NOT_LE`, `INT_NOT_LT`, `NOT_CLAUSES`, NOT_OR introduction),   *)
(* ignores non-linear hypotheses (sound weakening), and fails closed above  *)
(* the assumption guard with no fallback to general search.  No task,        *)
(* register, modulus or atom literal occurs below.                          *)
(* ------------------------------------------------------------------------- *)
(* BEGIN BRIDGE_LC_STANDALONE *)

let blc_eq_scale th k =
  if Num.eq_num k num_1 then th
  else if Num.eq_num k (Num.minus_num num_1) then SYM th
  else if Num.lt_num k num_0 then
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit (Num.minus_num k))) (SYM th)
  else
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th
in
let blc_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2)
in
let blc_int_arith_guard_limit = 8
in
let blc_pos_le k = ISPEC (mk_numeral k) INT_POS
in
(* ------------------------------------------------------------------------- *)
(* Failed-proof transient heap reclaim (T11.124.2).                          *)
(*                                                                           *)
(* A failed general INT_ARITH_TAC on a large closure leaves the transient   *)
(* search state unreachable in the major heap but uncollected: quick_stat    *)
(* still counts it as live and the next major GC cycle can be scheduled far *)
(* away, so a subsequent attempt stacks gigabytes (measured 21.5 GB at the   *)
(* old 46-assumption failure; a synthetic failed closure left 1.35 GB quick  *)
(* live that Gc.stat reclaimed to 0.039 GB, while the exception message was  *)
(* only 1,735 bytes).  The exception value, bridge memo tables, try_val      *)
(* arguments and probe instrumentation are not the holder.  On any failed    *)
(* certificate attempt, reclaim meaningful growth with a full major GC and   *)
(* bound the failure message.  Success paths do no GC work.                  *)
(* ------------------------------------------------------------------------- *)

let blc_failure_message_limit = 512
in
let blc_truncate_failure_message s =
  if String.length s <= blc_failure_message_limit then s
  else
    String.sub s 0 blc_failure_message_limit ^
      Printf.sprintf "...(truncated %d bytes)"
        (String.length s - blc_failure_message_limit)
in
let blc_reclaim_growth_bytes = 32 * 1024 * 1024
in
let blc_reclaim_count = ref 0
in
let blc_reclaim_after_failure
    ?(threshold_bytes = blc_reclaim_growth_bytes) before_live_words =
  let after_live_words = (Gc.quick_stat ()).Gc.live_words in
  let word_bytes = Sys.word_size / 8 in
  if after_live_words > before_live_words &&
     (after_live_words - before_live_words) * word_bytes >= threshold_bytes
  then begin
    incr blc_reclaim_count;
    Gc.full_major ()
  end
in
let blc_guarded_int_arith label ths goal =
  let n = List.length ths in
  if n > blc_int_arith_guard_limit then
    failwith (Printf.sprintf
      "BLC_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d)"
      label n blc_int_arith_guard_limit)
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try prove(bridge_mk_imps ths goal, INT_ARITH_TAC)
    with Failure s ->
      blc_reclaim_after_failure before;
      failwith (blc_truncate_failure_message s)
  end
in
let BLC_NOT_NEG_GE = prove
 (`!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`,
  GEN_TAC THEN INT_ARITH_TAC)
in
(* The single discrete integer step used by Chvatal-Gomory rounding:
   for integer `x` and `y`, `x < y + 1` already gives `x <= y`.  Derived
   from `INT_LT_DISCRETE` and addition cancellation; no new axiom. *)
let BLC_INT_LT_SUC_LE = prove
 (`!x y:int. x < y + &1 ==> x <= y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_LT_DISCRETE; INT_LE_RADD])
in
(* Content-addressed memo for closed polynomial identities.  Every entry is
   re-checked to have no hypotheses and exactly the requested conclusion. *)
let blc_intring_cache_max = 1024
in
let blc_intring_cache : (int, (term * thm) list) Hashtbl.t = Hashtbl.create 64
in
let blc_intring_cache_size = ref 0
in
let blc_intring_cache_reset () =
  Hashtbl.clear blc_intring_cache;
  blc_intring_cache_size := 0
in
let blc_prove_int_ring tm =
  let h = Hashtbl.hash_param 12 128 tm in
  let hit =
    match Hashtbl.find_opt blc_intring_cache h with
    | None -> None
    | Some entries ->
        List.find_opt (fun (t0, th) ->
            (t0 == tm || aconv t0 tm) && hyp th = [] &&
            (concl th == tm || aconv (concl th) tm)) entries in
  match hit with
  | Some (_, th) -> th
  | None ->
      let th = prove(tm, CONV_TAC INT_RING) in
      if hyp th = [] && aconv (concl th) tm then begin
        if !blc_intring_cache_size >= blc_intring_cache_max then
          blc_intring_cache_reset ();
        let entries =
          match Hashtbl.find_opt blc_intring_cache h with
          | Some e -> e | None -> [] in
        Hashtbl.replace blc_intring_cache h ((tm, th) :: entries);
        incr blc_intring_cache_size
      end;
      th
in
let blc_cert_lcm a b =
  if Num.eq_num a num_0 || Num.eq_num b num_0 then num_0
  else Num.div_num (Num.mult_num a b) (gcd_num a b)
in
(* Exact rational Phase-I simplex for `A z = b, z >= 0', with Bland's rule.   *)
(* Returns the feasible nonnegative solution or `None' (infeasible).        *)
let blc_cert_lp_feasible matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith "BLC_CERT: simplex matrix/rhs row mismatch";
  if m = 0 then Some (Array.make ncols num_0) else begin
    let total = ncols + m in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) num_0 in
      let neg = Num.lt_num rhs.(i) num_0 in
      for j = 0 to ncols - 1 do
        let v = matrix.(i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + i) <- num_1;
      row.(total) <- if neg then Num.minus_num rhs.(i) else rhs.(i);
      row) in
    let basis = Array.init m (fun i -> ncols + i) in
    let obj = Array.make total num_0 in
    for j = 0 to ncols - 1 do
      let s = ref num_0 in
      for i = 0 to m - 1 do s := Num.add_num !s tab.(i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let max_iterations = 20000 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        (* Most negative reduced cost, ties to the lowest column index. *)
        let best = ref num_0 in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        (* Bland's rule guarantees termination on degenerate tails. *)
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) num_0 then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith "BLC_CERT: simplex iteration budget exceeded";
        let e = !enter in
        let leave = ref (-1) and best = ref num_0 in
        for i = 0 to m - 1 do
          let c = tab.(i).(e) in
          if Num.lt_num num_0 c then begin
            let theta = Num.div_num tab.(i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(i) < basis.(!leave)) then begin
              best := theta; leave := i
            end
          end
        done;
        if !leave < 0 then
          failwith "BLC_CERT: simplex ratio-test failure";
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          if not (Num.eq_num tab.(l).(q) num_0) then
            tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        let nz_all = ref [] and nz_obj = ref [] in
        for q = total downto 0 do
          if not (Num.eq_num tab.(l).(q) num_0) then begin
            nz_all := q :: !nz_all;
            if q < total then nz_obj := q :: !nz_obj
          end
        done;
        let nz_all = !nz_all and nz_obj = !nz_obj in
        for i = 0 to m - 1 do
          if i <> l then begin
            let fac = tab.(i).(e) in
            if not (Num.eq_num fac num_0) then
              List.iter (fun q ->
                  tab.(i).(q) <-
                    Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q)))
                nz_all
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac num_0) then
          List.iter (fun q ->
              obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
            nz_obj;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    let value = ref num_0 in
    for i = 0 to m - 1 do
      if basis.(i) >= ncols then value := Num.add_num !value tab.(i).(total)
    done;
    if not (Num.eq_num !value num_0) then (
      None) else begin
      let z = Array.make ncols num_0 in
      for i = 0 to m - 1 do
        if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) num_0 then
          failwith "BLC_CERT: negative solution entry"
      done;
      for i = 0 to m - 1 do
        let s = ref num_0 in
        for j = 0 to ncols - 1 do
          let a = matrix.(i).(j) in
          if not (Num.eq_num a num_0) && not (Num.eq_num z.(j) num_0) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(i)) then
          failwith "BLC_CERT: simplex primal replay mismatch"
      done;
      Some z
    end
  end
in
(* Decompose one integer hypothesis into primitive linear constraints.  Each
   constraint carries a thunk that derives its primitive theorem from the
   assumed original hypothesis, so negation and conjunction normalisation is
   proved with derived rules and the final `DISCH' still removes the original
   hypothesis term.  Non-linear or non-arithmetic hypotheses are ignored
   (sound weakening); a positive disjunction cannot be split linearly. *)
let blc_not_or_left th a b =
  let f = MP (NOT_ELIM th) (DISJ1 (ASSUME a) b) in
  NOT_INTRO (DISCH a f)
in
let blc_not_or_right th a b =
  let f = MP (NOT_ELIM th) (DISJ2 a (ASSUME b)) in
  NOT_INTRO (DISCH b f)
in
let blc_cert_lf_le_of a b =
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some fa, Some fb -> Some (bridge_lf_add fb (bridge_lf_neg fa))
  | _ -> None
in
let blc_cert_lf_lt_of a b =
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some fa, Some fb ->
      Some (bridge_lf_add (bridge_lf_add fb (bridge_lf_neg fa))
                          ([], Num.minus_num num_1))
  | _ -> None
in
let blc_cert_lf_eq_of a b =
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some fa, Some fb -> Some (bridge_lf_add fa (bridge_lf_neg fb))
  | _ -> None
in
let blc_cert_hyps hyps_terms =
  let eqs = ref [] and ineqs = ref [] in
  let add_ineq kind a b f mk =
    ineqs := (kind, a, b, f, mk) :: !ineqs in
  let add_eq l r f mk =
    eqs := (l, r, f, mk) :: !eqs in
  let rec parse tm mk =
    match tm with
    | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
        (match blc_cert_lf_le_of a b with
         | Some f -> add_ineq 0 a b f mk
         | None -> ())
    | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
        (match blc_cert_lf_lt_of a b with
         | Some f -> add_ineq 1 a b f mk
         | None -> ())
    | Comb(Comb(Const("=",_),a),b) when type_of a = `:int` ->
        (match blc_cert_lf_eq_of a b with
         | Some f -> add_eq a b f mk
         | None -> ())
    | Comb(Const("~",_), q) ->
        (match q with
         | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
             (match blc_cert_lf_lt_of b a with
              | Some f ->
                  add_ineq 1 b a f
                    (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LE) (mk ()))
              | None -> ())
         | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
             (match blc_cert_lf_le_of b a with
              | Some f ->
                  add_ineq 0 b a f
                    (fun () -> EQ_MP (ISPECL [a;b] INT_NOT_LT) (mk ()))
              | None -> ())
         | Comb(Comb(Const("\\/",_),x),y) ->
             parse (mk_neg x) (fun () -> blc_not_or_left (mk ()) x y);
             parse (mk_neg y) (fun () -> blc_not_or_right (mk ()) x y)
         | Comb(Const("~",_), u) ->
             parse u (fun () ->
                 EQ_MP (SPEC u (CONJUNCT1 NOT_CLAUSES)) (mk ()))
         | _ -> ())
    | Comb(Comb(Const("/\\",_),a),b) ->
        let h = mk () in
        parse a (fun () -> CONJUNCT1 h);
        parse b (fun () -> CONJUNCT2 h)
    | _ -> () in
  List.iter (fun tm -> parse tm (fun () -> ASSUME tm)) hyps_terms;
  (List.rev !eqs, List.rev !ineqs)
in
let blc_cg_node_form (f,_,_,_) = f
in
let blc_cg_node_thunk (_,t,_,_) = t
in
let blc_cg_node_parents (_,_,p,_) = p
in
let blc_cg_node_div (_,_,_,d) = d
in
let blc_cert_form_eq (xs,c) (ys,d) =
  Num.eq_num c d &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t ys)) xs &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t xs)) ys
in
let blc_cert_nonneg hyps_terms g_tm =
  let zero_tm = bridge_int_lit num_0 in
  let one_tm = bridge_int_lit num_1 in
  let sub_tm = `(-):int->int->int` in
  let le_zero_tm = mk_comb(`(<=):int->int->bool`, zero_tm) in
  let (eqs, ineqs) = blc_cert_hyps hyps_terms in
  let g_form = match bridge_lf_of_term g_tm with
    | Some f -> f
    | None -> failwith "BLC_CERT: goal is not linear" in
  let n_form =
    bridge_lf_add (bridge_lf_scale (Num.minus_num num_1) g_form)
                  ([], Num.minus_num num_1) in
  let n_tm =
    mk_binop sub_tm (mk_comb(bridge_int_neg_tm, g_tm)) one_tm in
  let atoms =
    setify (List.concat (List.map bridge_lf_atoms
      (g_form :: List.map (fun (_,_,f,_) -> f) eqs
              @ List.map (fun (_,_,_,f,_) -> f) ineqs))) in
  let n_eq = List.length eqs and n_ineq = List.length ineqs in
  let eq_arr = Array.of_list eqs and ineq_arr = Array.of_list ineqs in
  let atoms_arr = Array.of_list atoms in
  let m_atoms = Array.length atoms_arr in
  let base_forms = Array.map (fun (_,_,_,f,_) -> f) ineq_arr in
  let nonneg_ineq_th kind a b th =
    if kind = 0 then
      EQ_MP (SYM (ISPECL [b; a] INT_SUB_LE)) th
    else
      let a1 = mk_binop bridge_int_add_tm a one_tm in
      let th1 = EQ_MP (ISPECL [a; b] INT_LT_DISCRETE) th in
      EQ_MP (SYM (ISPECL [b; a1] INT_SUB_LE)) th1 in
  let solve_lp ineq_forms_arr =
    try
    let n_all_ineq = Array.length ineq_forms_arr in
    let total_col = 2 * n_eq + n_all_ineq in
    let ncols = total_col + 1 in
    let m = m_atoms + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols num_0) in
    for r = 0 to m - 1 do
      let row = matrix.(r) in
      let coeff f =
        if r < m_atoms then bridge_lf_coeff atoms_arr.(r) (fst f)
        else snd f in
      for i = 0 to n_eq - 1 do
        let (_,_,f,_) = eq_arr.(i) in
        let c = coeff f in
        row.(i) <- c;
        row.(n_eq + i) <- Num.minus_num c
      done;
      for j = 0 to n_all_ineq - 1 do
        row.(2 * n_eq + j) <- coeff ineq_forms_arr.(j)
      done;
      row.(total_col) <- coeff n_form
    done;
    let rhs = Array.init m (fun r ->
      if r < m_atoms then num_0 else Num.minus_num num_1) in
    let z = match blc_cert_lp_feasible matrix rhs ncols with
      | Some z -> z
      | None -> failwith "BLC_CERT_NOMATCH" in
    let res = (z, total_col) in
    res
    with Failure s ->
      raise (Failure s) in
  let cut_forms = ref [] in
  let proof_of_node_opt = ref (None : (int -> thm) option) in
  let base_count_ref = ref 0 in
  let z_and_col =
    try Some (solve_lp base_forms)
    with Failure s when s = "BLC_CERT_NOMATCH" -> None in
  let (z, total_col) =
    match z_and_col with
    | Some res -> res
    | None ->
        let dummy_node = (([], num_0), None, [], num_1) in
        let sources = ref [] in
        let add_source form thunk =
          sources := (form, thunk) :: !sources in
        Array.iter (fun (kind,a,b,f,mk) ->
            let th = mk () in
            add_source f (fun () -> nonneg_ineq_th kind a b th)) ineq_arr;
        Array.iter (fun (l,r,f,mk) ->
            add_source f (fun () ->
                let hle = MP (ISPECL [r; l] INT_EQ_IMP_LE)
                             (SYM (mk ())) in
                EQ_MP (SYM (ISPECL [l; r] INT_SUB_LE)) hle);
            add_source (bridge_lf_neg f) (fun () ->
                let hle = MP (ISPECL [l; r] INT_EQ_IMP_LE)
                             (mk ()) in
                EQ_MP (SYM (ISPECL [r; l] INT_SUB_LE)) hle)) eq_arr;
        add_source n_form (fun () -> ASSUME (BRIDGE_INT_LE zero_tm n_tm));
        let source_list = List.rev !sources in
        let base_count = List.length source_list in
        base_count_ref := base_count;
        let max_cuts = 64 and max_pairs = 512 and max_rounds = 3 in
        let cap = base_count + max_cuts + 1 in
        let nodes = Array.make cap dummy_node in
        List.iteri (fun i (form, thunk) ->
            nodes.(i) <- (form, Some thunk, [], num_1)) source_list;
        let node_count = ref base_count in
        let form_tbl : (int, ((term * Num.num) list * Num.num) list) Hashtbl.t =
          Hashtbl.create 256 in
        let form_hash f = Hashtbl.hash_param 8 64 f in
        let form_exists f =
          match Hashtbl.find_opt form_tbl (form_hash f) with
          | None -> false
          | Some entries ->
              List.exists (fun f0 -> blc_cert_form_eq f0 f) entries in
        let memo_form f =
          let h = form_hash f in
          let entries =
            match Hashtbl.find_opt form_tbl h with Some e -> e | None -> [] in
          Hashtbl.replace form_tbl h (f :: entries) in
        List.iter (fun (form, _) -> memo_form form) source_list;
        let add_cut_node f parents g =
          if !node_count >= base_count + max_cuts then false
          else if form_exists f then false
          else begin
            nodes.(!node_count) <- (f, None, parents, g);
            incr node_count;
            memo_form f;
            true
          end in
        let try_add_cut ids weights =
          if !node_count >= base_count + max_cuts then ()
          else begin
            let forms = List.map (fun i -> blc_cg_node_form nodes.(i)) ids in
            let comb = ref ([], num_0) in
            List.iter2 (fun form w ->
                comb := bridge_lf_add !comb (bridge_lf_scale w form))
              forms weights;
            let (xs,c) = !comb in
            if List.for_all (fun (_,k) -> Num.is_integer_num k) xs &&
               Num.is_integer_num c then begin
              let g = List.fold_left (fun acc (_,k) ->
                  let ak = Num.abs_num k in
                  if Num.eq_num ak num_0 then acc
                  else if Num.eq_num acc num_0 then ak
                  else gcd_num acc ak) num_0 xs in
              if Num.gt_num g num_1 then begin
                let q = Num.floor_num (Num.div_num c g) in
                let rem = Num.sub_num c (Num.mult_num g q) in
                if not (Num.eq_num rem num_0) &&
                   Num.le_num num_0 rem && Num.lt_num rem g then begin
                  let xs' = List.map (fun (a,k) ->
                      let kq = Num.div_num k g in
                      if not (Num.is_integer_num kq) then
                        failwith "BLC_CERT: non-integral CG coefficient";
                      (a, kq)) xs in
                  let parents = List.filter (fun (_,w) ->
                      not (Num.eq_num w num_0))
                      (List.combine ids weights) in
                  ignore (add_cut_node (xs', q) parents g)
                end
              end
            end
          end in
        for i = 0 to base_count - 1 do
          try_add_cut [i] [num_1]
        done;
        let pairs_checked = ref 0 in
        for _ = 1 to max_rounds do
          let before = !node_count in
          let i = ref 0 in
          while !i < before && !node_count < base_count + max_cuts &&
                !pairs_checked < max_pairs do
            let j = ref (!i + 1) in
            while !j < before && !node_count < base_count + max_cuts &&
                  !pairs_checked < max_pairs do
              let fi = blc_cg_node_form nodes.(!i)
              and fj = blc_cg_node_form nodes.(!j) in
              let share = List.exists (fun (a,_) ->
                  List.exists (fun (b,_) -> aconv a b) (fst fj)) (fst fi) in
              if share then begin
                incr pairs_checked;
                try_add_cut [!i; !j] [num_1; num_1]
              end;
              incr j
            done;
            incr i
          done
        done;
        let cuts_rev = ref [] in
        for i = base_count to !node_count - 1 do
          cuts_rev := blc_cg_node_form nodes.(i) :: !cuts_rev
        done;
        let cuts = List.rev !cuts_rev in
        cut_forms := cuts;
        let cut_arr = Array.of_list cuts in
        let all_forms = Array.append base_forms cut_arr in
        let res = solve_lp all_forms in
        let proof_cache = ref [] in
        let rec proof_of_node idx =
          try List.assoc idx !proof_cache with Not_found ->
            let node = nodes.(idx) in
            let th =
              match blc_cg_node_thunk node with
              | Some f -> f ()
              | None ->
                  let parents = blc_cg_node_parents node in
                  let pieces = List.map (fun (pi,w) ->
                      let hp = proof_of_node pi in
                      let p = rand (concl hp) in
                      if Num.eq_num w num_1 then (hp, p)
                      else
                        let hs = MP (ISPECL [bridge_int_lit w; p] INT_LE_MUL)
                                   (CONJ (blc_pos_le w) hp) in
                        (hs, rand (concl hs))) parents in
                  let (h_sum,s_tm) = match pieces with
                    | [] -> failwith "BLC_CERT: empty CG proof step"
                    | (h0,p0)::rest ->
                        List.fold_left (fun (h,p) (h2,p2) ->
                            let h' = MP (ISPECL [p; p2] INT_LE_ADD)
                                       (CONJ h h2) in
                            (h', rand (concl h'))) (h0,p0) rest in
                  let f_raw = List.fold_left (fun acc (pi,w) ->
                      bridge_lf_add acc
                        (bridge_lf_scale w (blc_cg_node_form nodes.(pi))))
                      ([], num_0) parents in
                  let f_raw_tm = bridge_lf_term f_raw in
                  let h_norm =
                    if aconv s_tm f_raw_tm then h_sum
                    else
                      let heq = prove(mk_eq(s_tm, f_raw_tm),
                                      CONV_TAC INT_RING) in
                      EQ_MP (AP_TERM le_zero_tm heq) h_sum in
                  let g = blc_cg_node_div node in
                  if Num.eq_num g num_1 then h_norm
                  else begin
                    let q_cut = snd (blc_cg_node_form node) in
                    let r = Num.sub_num (snd f_raw)
                        (Num.mult_num g q_cut) in
                    let target_tm = bridge_lf_term (blc_cg_node_form node) in
                    let gtm = bridge_int_lit g in
                    let prod_tm = mk_binop bridge_int_mul_tm gtm target_tm in
                    let rhs_term = mk_binop bridge_int_add_tm prod_tm
                        (bridge_int_lit r) in
                    let heq2 = prove(mk_eq(f_raw_tm, rhs_term),
                                     CONV_TAC INT_RING) in
                    let h_rw = EQ_MP (AP_TERM le_zero_tm heq2) h_norm in
                    let h_rpos = prove
                        (mk_binop `(<):int->int->bool` zero_tm gtm,
                         CONV_TAC INT_REDUCE_CONV) in

                    let h_rlt = prove
                        (mk_binop `(<):int->int->bool`
                           (bridge_int_lit r) gtm,
                         CONV_TAC INT_REDUCE_CONV) in
                    let h_lt0 = EQ_MP
                        (SYM (ISPECL [bridge_int_lit r; gtm; prod_tm]
                               INT_LT_RADD))
                        h_rlt in
                    let h_lt1 = CONV_RULE
                        (LAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt0 in
                    let h_lt2 = CONV_RULE
                        (RAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt1 in
                    let tp1 = mk_binop bridge_int_add_tm target_tm one_tm in
                    let b_tm = mk_binop bridge_int_mul_tm gtm tp1 in
                    let rhs_eq = prove
                        (mk_eq(mk_binop bridge_int_add_tm prod_tm gtm, b_tm),
                         CONV_TAC INT_RING) in
                    let h_lt_step = CONV_RULE
                        (RAND_CONV (REWR_CONV rhs_eq)) h_lt2 in
                    let h_posprod = MP
                        (ISPECL [zero_tm; rhs_term; b_tm] INT_LET_TRANS)
                        (CONJ h_rw h_lt_step) in
                    let iff = MP
                        (ISPECL [zero_tm; tp1; gtm] INT_LT_LMUL_EQ)
                        h_rpos in
                    let iff' = REWRITE_RULE[INT_MUL_RZERO] iff in
                    let h_lt_mul = EQ_MP iff' h_posprod in
                    MP (ISPECL [zero_tm; target_tm] BLC_INT_LT_SUC_LE)
                       h_lt_mul
                  end in
            proof_cache := (idx, th) :: !proof_cache;
            th in
        proof_of_node_opt := Some proof_of_node;
        res in
  let n_cut = List.length !cut_forms in
  let lam i = Num.sub_num z.(i) z.(n_eq + i) in
  let mu j = z.(2 * n_eq + j) in
  let mu_cut k = z.(2 * n_eq + n_ineq + k) in
  let nu = z.(total_col) in
  (* Exact rational replay of the certificate before any proof is built. *)
  let comb = ref ([], num_0) in
  for i = 0 to n_eq - 1 do
    let (_,_,f,_) = eq_arr.(i) in
    comb := bridge_lf_add !comb (bridge_lf_scale (lam i) f)
  done;
  for j = 0 to n_ineq - 1 do
    let (_,_,_,f,_) = ineq_arr.(j) in
    comb := bridge_lf_add !comb (bridge_lf_scale (mu j) f)
  done;
  List.iteri (fun k f ->
      comb := bridge_lf_add !comb (bridge_lf_scale (mu_cut k) f))
    !cut_forms;
  comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
  if fst !comb <> [] ||
     not (Num.eq_num (snd !comb) (Num.minus_num num_1)) then
    failwith "BLC_CERT: rational certificate replay mismatch";
  let den_acc = ref num_1 in
  let add_den q =
    den_acc := blc_cert_lcm !den_acc
      (Num.abs_num (snd (numdom q))) in
  for i = 0 to n_eq - 1 do add_den (lam i) done;
  for j = 0 to n_ineq - 1 do add_den (mu j) done;
  for k = 0 to n_cut - 1 do add_den (mu_cut k) done;
  add_den nu;
  let D = !den_acc in
  if not (Num.is_integer_num D) || Num.le_num D num_0 then
    failwith "BLC_CERT: invalid cleared denominator";
  let int_w q =
    let w = Num.mult_num q D in
    if not (Num.is_integer_num w) then
      failwith "BLC_CERT: non-integral cleared weight";
    w in
  (* Equality combination `EL = ER'. *)
  let eq_pieces = List.filter_map (fun i ->
      let (_,_,_,mk) = eq_arr.(i) in
      let w = int_w (lam i) in
      if Num.eq_num w num_0 then None
      else Some(blc_eq_scale (mk ()) w)) (List.init n_eq (fun i -> i)) in
  let eq_combo_opt =
    match eq_pieces with
    | [] -> None
    | p0 :: ps -> Some(List.fold_left blc_eq_add p0 ps) in
  (* Inequality combination `0 <= I_sum'. *)
  let le_pieces = ref [] in
  for j = 0 to n_ineq - 1 do
    let (kind,a,b,_,mk) = ineq_arr.(j) in
    let m = int_w (mu j) in
    if Num.lt_num m num_0 then
      failwith "BLC_CERT: negative inequality multiplier";
    if not (Num.eq_num m num_0) then begin
      let h0 = nonneg_ineq_th kind a b (mk ()) in
      let p = rand (concl h0) in
      if Num.eq_num m num_1 then le_pieces := (h0, p) :: !le_pieces
      else begin
        let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                   (CONJ (blc_pos_le m) h0) in
        le_pieces := (hs, rand (concl hs)) :: !le_pieces
      end
    end
  done;
  (match !proof_of_node_opt with
   | None -> ()
   | Some proof_of_node ->
       for k = 0 to n_cut - 1 do
         let m = int_w (mu_cut k) in
         if Num.lt_num m num_0 then
           failwith "BLC_CERT: negative cut multiplier";
         if not (Num.eq_num m num_0) then begin
           let th_cut = proof_of_node (!base_count_ref + k) in
           let p = rand (concl th_cut) in
           if Num.eq_num m num_1 then
             le_pieces := (th_cut, p) :: !le_pieces
           else begin
             let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                        (CONJ (blc_pos_le m) th_cut) in
             le_pieces := (hs, rand (concl hs)) :: !le_pieces
           end
         end
       done);
  let nu_w = int_w nu in
  if Num.lt_num nu_w num_0 then
    failwith "BLC_CERT: negative goal-negation multiplier";
  if not (Num.eq_num nu_w num_0) then begin
    let ptm = BRIDGE_INT_LE zero_tm n_tm in
    let h0 = ASSUME ptm in
    if Num.eq_num nu_w num_1 then le_pieces := (h0, n_tm) :: !le_pieces
    else begin
      let hs = MP (ISPECL [bridge_int_lit nu_w; n_tm] INT_LE_MUL)
                 (CONJ (blc_pos_le nu_w) h0) in
      le_pieces := (hs, rand (concl hs)) :: !le_pieces
    end
  end;
  let le_pieces = List.rev !le_pieces in
  let (h_le_sum, i_sum_tm) =
    match le_pieces with
    | [] -> (ISPEC zero_tm INT_LE_REFL, zero_tm)
    | (h0, p0) :: rest ->
        List.fold_left (fun (h, p) (h2, p2) ->
            let h' = MP (ISPECL [p; p2] INT_LE_ADD) (CONJ h h2) in
            (h', rand (concl h'))) (h0, p0) rest in
  let minus_D_tm = bridge_int_lit (Num.minus_num D) in
  let h_isum_eq =
    match eq_combo_opt with
    | None ->
        blc_prove_int_ring (mk_eq(i_sum_tm, minus_D_tm))
    | Some eq_combo ->
        let el = lhand (concl eq_combo)
        and er = rand (concl eq_combo) in
        let eq_delta = mk_binop sub_tm el er in
        let h_eq0 = EQ_MP (SYM (ISPECL [el; er] INT_SUB_0)) eq_combo in
        let h_add_zero =
          TRANS (MK_COMB(AP_TERM bridge_int_add_tm h_eq0, REFL i_sum_tm))
                (ISPEC i_sum_tm INT_ADD_LID) in
        let h_id =
          blc_prove_int_ring (mk_eq(mk_binop bridge_int_add_tm eq_delta i_sum_tm,
                      minus_D_tm)) in
        TRANS (SYM h_add_zero) h_id in
  let h_le_false = EQ_MP (AP_TERM le_zero_tm h_isum_eq) h_le_sum in
  let p_ground = BRIDGE_INT_LE zero_tm minus_D_tm in
  let h_not_ground =
    let hP = ASSUME p_ground in
    NOT_INTRO (DISCH p_ground (EQ_MP (INT_LE_CONV p_ground) hP)) in
  let fth = MP (NOT_ELIM h_not_ground) h_le_false in
  let p_neg = BRIDGE_INT_LE zero_tm n_tm in
  let h_not_neg = NOT_INTRO (DISCH p_neg fth) in
  let h_goal = EQ_MP (SPEC g_tm BLC_NOT_NEG_GE) h_not_neg in
  h_goal
in
let blc_linear_cert_prove ths goal =
  let hyps_terms = List.map concl ths in
  let goff = `(-):int->int->int` in
  let finish h_goal =
    let th = itlist (fun tm t -> DISCH tm t) hyps_terms h_goal in
    let expected = bridge_mk_imps ths goal in
    if not (aconv (concl th) expected) then
      failwith "BLC_CERT: conclusion mismatch";
    if hyp th <> [] then
      failwith "BLC_CERT: certificate left hypotheses";
    th in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      let g_tm = mk_binop goff b a in
      let h_raw = blc_cert_nonneg hyps_terms g_tm in
      finish (EQ_MP (ISPECL [b; a] INT_SUB_LE) h_raw)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      let a1 = mk_binop bridge_int_add_tm a (bridge_int_lit num_1) in
      let g_tm = mk_binop goff b a1 in
      let h_raw = blc_cert_nonneg hyps_terms g_tm in
      let h_le = EQ_MP (ISPECL [b; a1] INT_SUB_LE) h_raw in
      finish (EQ_MP (SYM (ISPECL [a; b] INT_LT_DISCRETE)) h_le)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      let l = lhand goal and r = rand goal in
      let h_lr = EQ_MP (ISPECL [r; l] INT_SUB_LE)
                   (blc_cert_nonneg hyps_terms (mk_binop goff r l)) in
      let h_rl = EQ_MP (ISPECL [l; r] INT_SUB_LE)
                   (blc_cert_nonneg hyps_terms (mk_binop goff l r)) in
      let h_eq = EQ_MP (ISPECL [l; r] INT_LE_ANTISYM) (CONJ h_lr h_rl) in
      finish h_eq
  | _ when aconv goal `F` ->
      let h = blc_cert_nonneg hyps_terms
          (bridge_int_lit (Num.minus_num num_1)) in
      let p_ground = concl h in
      finish (EQ_MP (INT_LE_CONV p_ground) h)
  | _ -> failwith "BLC_CERT: unsupported goal shape"
in
(* The guarded implication close used by the CMUL closure searches.  Above the
   threshold only the bounded explicit linear certificate is attempted; there
   is no fallback to general `INT_ARITH_TAC' over a large hypothesis bundle. *)
let blc_prove_imps label ths goal =
  let n = List.length ths in
  let before = (Gc.quick_stat ()).Gc.live_words in
  try blc_linear_cert_prove ths goal
  with Failure s ->
    blc_reclaim_after_failure before;
    if n <= blc_int_arith_guard_limit then begin
      try blc_guarded_int_arith label ths goal
      with Failure s2 ->
        blc_reclaim_after_failure before;
        failwith (blc_truncate_failure_message s2)
    end else
      let msg =
        if s = "BLC_CERT_NOMATCH" then
          Printf.sprintf
            "BLC_CERT_NOMATCH: no explicit linear certificate for %s (%d assumptions)"
            label n
        else
          Printf.sprintf
            "BLC_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d): %s"
            label n blc_int_arith_guard_limit s in
      failwith (blc_truncate_failure_message msg)
in
(* END BRIDGE_LC_STANDALONE *)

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
  let n = List.length ants in
  if n > blc_int_arith_guard_limit then
    failwith (Printf.sprintf
      "BLC_ARITH_GUARD: refusing general INT_ARITH_TAC for bridge_split_close on %d assumptions (limit %d)"
      n blc_int_arith_guard_limit)
  else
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
  let th = blc_prove_imps "bridge_prove_from" sups goal in
  List.fold_left (fun acc h -> MP acc h) th sups
in
(* try `v = k' from the definition and the cone; returns the proof or None *)
let bridge_try_value def_th cone v k =
  let ants = def_th :: List.map (fun (th,_,_) -> th) cone in
  try
    let goal = mk_eq(v, bridge_int_lit k) in
    let th = blc_prove_imps "bridge_try_value" ants goal in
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
(* T11.126.14: the memo tables below are attempt-scoped and bounded.  A
   proof's close may reuse a constructed aggregate or carrier kit across its
   branches, but no entry may survive the attempt.  The public algebraic
   entry points (and the shared close) wrap their tactic in
   `bridge_attempt_tac', which clears every cache on entry and on every exit
   path (return or exception).  The cap bounds growth even inside one attempt
   with many branches.  Clearing is explicit source-level lifetime management,
   not a forced GC. *)
let bridge_cache_limit = 64
in
let bridge_cache_bounded_cons entry entries =
  let rec keep n = function
    | [] -> []
    | _ when n <= 0 -> []
    | x :: xs -> x :: keep (n - 1) xs in
  entry :: keep (bridge_cache_limit - 1) entries
in
let bridge_aggregate_cache : (string * thm) list ref = ref []
in
let bridge_aggregate_context : term list ref = ref []
in
let bridge_aggregates eqs =
  let context = !bridge_aggregate_context in
  bridge_aggregate_context := [];
  let limbs = List.filter (fun (_,f) -> bridge_limb_equation f) eqs in
  let arr = Array.of_list limbs in
  let forms = Array.map snd arr in
  let n = Array.length arr in
  if n < 2 then begin
    bridge_slice_note "LEVER aggregate-cache result=none reason=fewer-than-two-limbs";
    []
  end else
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
                       bridge_cache_bounded_cons (key,th)
                         !bridge_aggregate_cache;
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
let bridge_clear_attempt_caches () =
  bridge_aggregate_cache := [];
  bridge_aggregate_context := [];
  bridge_cert_carrier_cache := [];
  blc_intring_cache_reset ()
in
let bridge_attempt_depth = ref 0
in
let bridge_attempt_tac (t : tactic) : tactic =
  fun g ->
    incr bridge_attempt_depth;
    (if !bridge_attempt_depth = 1 then bridge_clear_attempt_caches ());
    match t g with
    | result ->
        decr bridge_attempt_depth;
        (if !bridge_attempt_depth = 0 then bridge_clear_attempt_caches ());
        result
    | exception exn ->
        decr bridge_attempt_depth;
        (if !bridge_attempt_depth = 0 then bridge_clear_attempt_caches ());
        raise exn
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
               bridge_cache_bounded_cons (c0, v, (ke, tform, hL, hid))
                 !bridge_cert_carrier_cache;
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
                  let th = blc_prove_imps "bridge_carry_certificate" prems goal in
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
      let th = blc_prove_imps "bridge_aggregate_band" premises
                 (mk_binop lt_tm v (bridge_int_lit num_1)) in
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
      let th = blc_prove_imps "bridge_aggregate_fact" premises
                 (mk_eq(v, bridge_int_lit k)) in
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
             let th = blc_prove_imps "bridge_oracle_slim" slim w' in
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
      let th = blc_prove_imps "bridge_oracle_full" ants w' in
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
    bridge_attempt_tac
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
  bridge_attempt_tac
    (bridge_sub_ref_core "BRIDGE_SUB_REF_ALG_TAC"
       BRIDGE_FINISH_KEEP_ALG_TAC expand pth)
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
  bridge_attempt_tac
    (bridge_neg_ref_core "BRIDGE_NEG_REF_ALG_TAC"
       BRIDGE_FINISH_KEEP_ALG_TAC expand pth)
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
  bridge_attempt_tac (fun (asl,w) ->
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
    | None -> fallback ())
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
  bridge_attempt_tac
    (bridge_add_residue_dispatch "BRIDGE_ADD_RESIDUE_ALG_TAC" expand pth)
in
let BRIDGE_ADD_REF_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  bridge_attempt_tac
    (bridge_add_residue_dispatch "BRIDGE_ADD_REF_ALG_TAC" expand pth)
in
(* ========================================================================= *)
(* bridge_fwd_mont.ml -- reference route for forward Montgomery conversion.   *)
(*                                                                           *)
(* The reference function normalises an input word below a high modulus and  *)
(* composes the existing `ref_add' (tools/bridge.ml) a fixed number of times: *)
(*                                                                           *)
(*   ref_fwd_norm pw x = if word_ule pw x then word_sub x pw else x           *)
(*   ref_fwd_iter 0 pw x = ref_fwd_norm pw x                                 *)
(*   ref_fwd_iter (SUC c) pw x =                                              *)
(*       ref_add pw (ref_fwd_iter c pw x) (ref_fwd_norm pw x)                 *)
(*                                                                           *)
(* On a high modulus (2^(W-1) <= p),                                        *)
(*                                                                           *)
(*   val(ref_fwd_iter c pw x) = (SUC c * val x) MOD val pw.                   *)
(*                                                                           *)
(* A forward Montgomery conversion `(2 EXP W * x) MOD p' for a modulus with  *)
(* `2 EXP W = p + C' uses the generic identity                              *)
(*                                                                           *)
(*   ((p + C) * b) MOD p = (C * b) MOD p                                     *)
(*                                                                           *)
(* and instantiates the iteration lemma at `c = C - 1' (so `SUC c = C').  The *)
(* tactic computes C from the modulus definition itself (by kernel numeric   *)
(* reduction), constructs the unary numeral for the reference unfolding, and *)
(* lets the certified word close prove that the decoded routine implements   *)
(* the nested `ref_add'/`ref_fwd_norm' word expression.  No task id, modulus *)
(* literal, register name or object spelling appears in the route.           *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* The generic normalisation and iteration reference.                        *)
(* ------------------------------------------------------------------------- *)

let ref_fwd_norm = new_definition
 `ref_fwd_norm (pw:W word) (x:W word) =
    if word_ule pw x then word_sub x pw else x`
in
let ref_fwd_iter = define
 `(ref_fwd_iter 0 (pw:W word) (x:W word) = ref_fwd_norm pw x) /\
  (ref_fwd_iter (SUC c) pw x =
     ref_add pw (ref_fwd_iter c pw x) (ref_fwd_norm pw x))`
in
let FWD_EXP_HALF = prove
 (`!n. 1 <= n ==> 2 EXP n = 2 * 2 EXP (n - 1)`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `2 EXP n = 2 EXP ((n - 1) + 1)`
    (fun th -> REWRITE_TAC[th]) THENL
   [ AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[EXP_ADD; EXP_1] THEN ARITH_TAC)
in
let REF_FWD_NORM_VAL = prove
 (`!(pw:W word) (x:W word).
       0 < val pw /\ 2 EXP (dimindex(:W) - 1) <= val pw
       ==> val(ref_fwd_norm pw x) = val x MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `2 EXP dimindex(:W) = 2 * 2 EXP (dimindex(:W) - 1)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC FWD_EXP_HALF THEN
     ACCEPT_TAC (ISPEC `(:W)` DIMINDEX_GE_1) ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(x:W word) < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_BOUND] ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(x:W word) < 2 * val(pw:W word)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[ref_fwd_norm; WORD_ULE] THEN
  ASM_CASES_TAC `val(pw:W word) <= val(x:W word)` THENL
   [ ASM_REWRITE_TAC[] THEN
     REWRITE_TAC[VAL_WORD_SUB_CASES] THEN ASM_REWRITE_TAC[] THEN
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
     REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL
      [ ASM_ARITH_TAC ; ASM_ARITH_TAC ] ;
     ASM_REWRITE_TAC[] THEN CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ])
in
let FWD_SUC_SUC_MUL = prove
 (`!c x:num. SUC (SUC c) * x = (SUC c * x) + x`,
  REWRITE_TAC[ADD1; RIGHT_ADD_DISTRIB; MULT_CLAUSES])
in
let REF_FWD_ITER_VAL = prove
 (`!(pw:W word) (x:W word) (c:num).
     0 < val pw /\ 2 EXP (dimindex(:W) - 1) <= val pw
     ==> val(ref_fwd_iter c pw x) = (SUC c * val x) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(ref_fwd_norm (pw:W word) (x:W word)) = val x MOD val pw`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC REF_FWD_NORM_VAL THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(ref_fwd_norm (pw:W word) (x:W word)) < val pw`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  SPEC_TAC (`c:num`, `c:num`) THEN INDUCT_TAC THENL
   [ REWRITE_TAC[ref_fwd_iter; GSYM ONE; MULT_CLAUSES; ADD_CLAUSES] THEN
     ASM_REWRITE_TAC[] ;
     REWRITE_TAC[ref_fwd_iter] THEN
     SUBGOAL_THEN `val(ref_fwd_iter c (pw:W word) (x:W word)) < val pw`
       ASSUME_TAC THENL
      [ ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
      `val(ref_add (pw:W word) (ref_fwd_iter c pw x) (ref_fwd_norm pw x))
       = (val(ref_fwd_iter c (pw:W word) (x:W word)) + val(ref_fwd_norm pw x))
         MOD val pw`
       ASSUME_TAC THENL
      [ MATCH_MP_TAC ADD_REF_VAL THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN
     REWRITE_TAC[MOD_ADD_MOD; FWD_SUC_SUC_MUL] THEN REFL_TAC ])
in
let REF_FWD_ITER_VAL_WORD = prove
 (`!p (x:W word) (c:num).
     0 < p /\ p < 2 EXP dimindex(:W) /\ 2 EXP (dimindex(:W) - 1) <= p
     ==> val(ref_fwd_iter c (word p : W word) x) = (SUC c * val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`; `c:num`] REF_FWD_ITER_VAL))) THEN
  ASM_REWRITE_TAC[])
in
(* The generic ground identity used to move the forward factor to the
   reduction constant.  It holds for every p because MOD_MULT_ADD carries the
   multiple of p through. *)
let FWD_MOD_EQ = prove
 (`!p c b:num. ((p + c) * b) MOD p = (c * b) MOD p`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_SYM; MOD_MULT_ADD])
in
(* Unary numerals let the recursive reference definition unfold by ordinary
   rewriting without a numeral-conversion loop. *)
let BRIDGE_FWD_UNARY n =
  let suc = `SUC` in
  let rec go k = if k <= 0 then `0` else mk_comb(suc, go (k - 1)) in
  go n
in
(* ------------------------------------------------------------------------- *)
(* Entry point: postcondition `(2 EXP W * B) MOD p = written', unguarded.     *)
(*                                                                           *)
(* The modulus is the definition theorem `pth' (already rewritten into the    *)
(* goal by BRIDGE_REWRITE_MODULUS); its rhs is reduced to a numeral.  From    *)
(* the word width we compute C = 2^W - p, instantiate the iteration value     *)
(* lemma at C - 1, rewrite the factor by the ground identity, expand the      *)
(* unary iteration definition and leave the pure word equality to            *)
(* BRIDGE_FINISH_KEEP_TAC.                                                    *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_FWD_MONT_REF_OLD_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  let rec go (asl,w) =
    let (lhs,wv) = dest_eq w in
    let (prod,p) = dest_binop `(MOD):num->num->num` lhs in
    let p_norm =
      try NUM_REDUCE_CONV p with _ ->
        failwith "BRIDGE_FWD_MONT_REF_TAC: modulus is not a closed numeral" in
    let p' = rhs (concl p_norm) in
    if not (aconv p p') then
      ((RULE_ASSUM_TAC(REWRITE_RULE[p_norm]) THEN REWRITE_TAC[p_norm]) THEN go)
        (asl,w)
    else
      let (factor,b) = dest_binop `(*):num->num->num` prod in
      let (base,_) = dest_binop `(EXP):num->num->num` factor in
      if not (aconv base `2`) then
        failwith "BRIDGE_FWD_MONT_REF_TAC: forward factor is not 2 EXP N";
      let (bw,thb) = BRIDGE_WORD_OF_DIGITS b in
      let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
      let width = bridge_word_width (type_of bw) in
      let p_val = dest_numeral p in
      let exp_num = Num.power_num (Num.num_of_int 2) (Num.num_of_int width) in
      let c_num = Num.sub_num exp_num p_val in
      let c_int =
        try Num.int_of_num c_num with _ ->
          failwith "BRIDGE_FWD_MONT_REF_TAC: reduction constant does not fit an int" in
      if c_int < 1 then
        failwith "BRIDGE_FWD_MONT_REF_TAC: forward factor is not above the modulus";
      if c_int > 4096 then
        failwith "BRIDGE_FWD_MONT_REF_TAC: reduction constant exceeds the reference route limit";
      let c_tm = BRIDGE_FWD_UNARY c_int in
      let idx_tm = BRIDGE_FWD_UNARY (c_int - 1) in
      let rel_tm = mk_eq(factor, mk_binop `(+):num->num->num` p c_tm) in
      let rel_th =
        try prove(rel_tm, CONV_TAC NUM_REDUCE_CONV) with _ ->
          failwith "BRIDGE_FWD_MONT_REF_TAC: exponent and modulus are not 2^W = p + C" in
      let eq_tm =
        mk_eq
          (mk_binop `(MOD):num->num->num`
             (mk_binop `(*):num->num->num` factor b) p,
           mk_binop `(MOD):num->num->num`
             (mk_binop `(*):num->num->num` c_tm b) p) in
      let eqth =
        try prove(eq_tm, REWRITE_TAC[rel_th; FWD_MOD_EQ] THEN REFL_TAC) with _ ->
          failwith "BRIDGE_FWD_MONT_REF_TAC: cannot rewrite forward factor" in
      let wt = bridge_finty (bridge_word_width (type_of bw)) in
      let lem =
        SPECL [p; bw; idx_tm]
          (INST_TYPE [wt,`:W`] REF_FWD_ITER_VAL_WORD) in
      let ants = conjuncts (lhand (concl lem)) in
      if List.length ants <> 3 then
        failwith "BRIDGE_FWD_MONT_REF_TAC: unexpected antecedent shape";
      let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
      let s2 =
        prove(List.nth ants 1,
          CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
                   RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
      let s3 =
        prove(List.nth ants 2,
          CONV_TAC(LAND_CONV(ONCE_DEPTH_CONV DIMINDEX_CONV THENC
                             NUM_REDUCE_CONV) THENC NUM_LE_CONV)) in
      let rth = MP lem (end_itlist CONJ [s1; s2; s3]) in
      let rth = SYM (REWRITE_RULE[thb] rth) in
      (REWRITE_TAC[eqth] THEN
       ASM_REWRITE_TAC[rth; SYM thw; ref_fwd_iter; ref_fwd_norm; ref_add;
                       LET_DEF; LET_END_DEF] THEN
       BRIDGE_FINISH_KEEP_TAC expand) (asl,w)
  in
  go
in
(* Proof-producing linear-certificate engine prototype for private real
   forward Montgomery witnesses. *)

let fwd_zero = Num.num_of_int 0
in
let fwd_one = Num.num_of_int 1
in
let fwd_two = Num.num_of_int 2
in
let fwd_pow2 k = Num.power_num fwd_two (Num.num_of_int k)
in
(* Normalise closed num constants inside int_of_num, e.g. &(2 EXP 64). *)
let rec fwd_num_const_conv tm =
  if is_comb tm then begin
    let th1 = fwd_num_const_conv (rator tm) in
    let th2 = fwd_num_const_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let th = match rand (concl th) with
      | Comb(Const("int_of_num",_), n)
          when type_of n = `:num` && frees n = [] && not (is_numeral n) ->
          (try
             let nth = NUM_REDUCE_CONV n in
             if aconv (rand (concl nth)) n then th else
               let res = AP_TERM `int_of_num:num->int` nth in
               TRANS th res
           with _ -> th)
      | _ -> th in
    let t = rand (concl th) in
    if type_of t = `:int` && frees t = [] then
      (try
         let nth = INT_REDUCE_CONV t in
         if aconv (rand (concl nth)) t then th else TRANS th nth
       with _ -> th)
    else th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in
    ABS v (fwd_num_const_conv b)
  else REFL tm
in
let fwd_norm_th th =
  CONV_RULE fwd_num_const_conv th
in
let FWD_VAL_HI_64 = prove
 (`!w:int64. (&(val w):int) <= &18446744073709551615`,
  GEN_TAC THEN
  SUBGOAL_THEN `(&(val (w:int64)):int) < &18446744073709551616` MP_TAC THENL
   [ REWRITE_TAC[INT_OF_NUM_LT] THEN
     MP_TAC (ISPEC `w:int64` VAL_BOUND_64) THEN
     CONV_TAC NUM_REDUCE_CONV THEN
     DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
     DISCH_TAC THEN ASM_INT_ARITH_TAC ])
in
(* x86 accumulator rows can spell a carry condition as a comparison of
   the 64-bit word value against 2^64.  That comparison is decided by the
   word bound, exactly as in the constant-multiply-module route. *)
let FWD_TWO64_NUM = prove
 (`2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV)
in
let FWD_NUM_LE_64 = prove
 (`!w:int64. ~(18446744073709551616 <= val w)`,
  GEN_TAC THEN MP_TAC (ISPEC `w:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[FWD_TWO64_NUM] THEN ARITH_TAC)
in
let FWD_NUM_LT_64 = prove
 (`!w:int64. val w < 18446744073709551616`,
  GEN_TAC THEN REWRITE_TAC[SYM FWD_TWO64_NUM; VAL_BOUND_64])
in
let FWD_INT_LE_64 = prove
 (`!w:int64. ~((&18446744073709551616):int <= &(val w))`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LE] THEN
  ACCEPT_TAC (ISPEC `w:int64` FWD_NUM_LE_64))
in
let FWD_INT_LT_64 = prove
 (`!w:int64. ((&(val w)):int < &18446744073709551616)`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (ISPEC `w:int64` FWD_NUM_LT_64))
in
let FWD_BITVAL_NE0 = prove
 (`!b:bool. ~((&(bitval b)):int = &0) <=> ((&(bitval b)):int = &1)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let FWD_BITVAL_NE1 = prove
 (`!b:bool. ~((&(bitval b)):int = &1) <=> ((&(bitval b)):int = &0)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let FWD_WORD_CMP_RULES =
  [FWD_INT_LE_64; FWD_INT_LT_64; FWD_NUM_LE_64; FWD_NUM_LT_64;
   FWD_BITVAL_NE0; FWD_BITVAL_NE1;
   BITVAL_CLAUSES; EQ_CLAUSES; NOT_CLAUSES]
in
let fwd_int_atom_parts tm =
  match tm with
  | Comb(Const("int_of_num",_), n) -> Some n
  | _ -> None
in
let fwd_val_word tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None
in
(* BEGIN FWD_CERT_STANDALONE *)
let fwd_lf_zero (xs,c) =
  xs = [] && Num.eq_num c fwd_zero
in
let fwd_lf_atoms (xs,_) = List.map fst xs
in
(* ------------------------------------------------------------------------- *)
(* Generic bounded memoisation and cheap engine counters.  Memo entries are  *)
(* reused only after exact term/Num equality checks.  Cached implications   *)
(* carry no hypotheses and are applied to the current premise theorems, so   *)
(* premise dependencies are preserved and no context fact leaks.             *)
(* ------------------------------------------------------------------------- *)

let fwd_stat_enabled =
  try Sys.getenv "TEKMERION_FWD_STATS" = "1" with Not_found -> false
in
let fwd_stat_table : (string, int ref * int ref * float ref) Hashtbl.t =
  Hashtbl.create 64
in
let fwd_stat_entry name =
  match Hashtbl.find_opt fwd_stat_table name with
  | Some e -> e
  | None ->
      let e = (ref 0, ref 0, ref 0.0) in
      Hashtbl.add fwd_stat_table name e;
      e
in
let fwd_stat_call name dt derived =
  if fwd_stat_enabled then begin
    let (c, d, t) = fwd_stat_entry name in
    incr c;
    d := !d + derived;
    t := !t +. dt
  end
in
let fwd_stat_add name n =
  if fwd_stat_enabled then begin
    let (c, _, _) = fwd_stat_entry name in
    c := !c + n
  end
in
let fwd_stat_branches = ref 0
in
let fwd_branch_seq = ref 0
in
let fwd_stat_branch_dups = ref 0
in
let fwd_stat_branch_keys = ref ([] : (term * term list) list)
in
let fwd_stat_state_hashes : (int, int) Hashtbl.t = Hashtbl.create 128
in
let fwd_stat_state_total = ref 0
in
let fwd_stat_branch_begin asl w =
  incr fwd_branch_seq;
  if fwd_stat_enabled then begin
    incr fwd_stat_branches;
    let cs = List.map (fun (_, th) -> concl th) asl in
    let dup =
      List.exists (fun (w0, cs0) ->
          aconv w w0 && List.length cs0 = List.length cs &&
          List.for_all2 aconv cs0 cs) !fwd_stat_branch_keys in
    if dup then incr fwd_stat_branch_dups
    else fwd_stat_branch_keys := (w, cs) :: !fwd_stat_branch_keys
  end
in
let fwd_stat_state key =
  if fwd_stat_enabled then begin
    let h = Hashtbl.hash_param 12 256 key in
    incr fwd_stat_state_total;
    let n = match Hashtbl.find_opt fwd_stat_state_hashes h with
      | Some n -> n | None -> 0 in
    Hashtbl.replace fwd_stat_state_hashes h (n + 1)
  end
in
let fwd_stat_emit event =
  if fwd_stat_enabled then begin
    let pairs =
      Hashtbl.fold (fun k (c, d, t) acc ->
          Printf.sprintf "%s=%d:%d:%.3f" k !c !d !t :: acc)
        fwd_stat_table [] in
    let pairs = List.sort compare pairs in
    Printf.eprintf
      "FWD_STATS event=%s branches=%d duplicate_goal_branches=%d solver_states=%d distinct_state_hashes=%d %s\n%!"
      event !fwd_stat_branches !fwd_stat_branch_dups !fwd_stat_state_total
      (Hashtbl.length fwd_stat_state_hashes) (String.concat " " pairs)
  end
in
(* ------------------------------------------------------------------------- *)
(* 6a. Guarded arithmetic close and bounded explicit linear certificate.     *)
(*                                                                           *)
(* The historical close handed a depth-limited closure of equalities and     *)
(* interval bounds to the general `INT_ARITH_TAC'.  On the private p384      *)
(* witness and the development `tomont_p384' row that closure reaches 46     *)
(* assumptions and the rational decision procedure allocates without bound   *)
(* (T11.123.1 receipt, T11.123.9).  The replacement is structural and        *)
(* generic:                                                                   *)
(*   * `fwd_int_arith_guard_limit' is a small assumption-count threshold;     *)
(*     `fwd_guarded_int_arith' refuses general `INT_ARITH_TAC' above it      *)
(*     with a diagnostic and never silently falls back;                     *)
(*   * for a larger closure the explicit certificate `fwd_linear_cert_prove' *)
(*     solves the rational Farkas feasibility system over the hypotheses'    *)
(*     linear forms with exact `Num' arithmetic (bounded Phase-I simplex,    *)
(*     Bland's rule), clears denominators, and replays the certificate with  *)
(*     derived kernel rules only (`INT_SUB_LE', `INT_LE_MUL', `INT_LE_ADD',  *)
(*     `INT_LE_ANTISYM', `INT_RING' for the final closed identity).  No      *)
(*     axiom, oracle or unchecked native computation is used.               *)
(* ------------------------------------------------------------------------- *)

let fwd_int_arith_guard_limit = 8
in
let fwd_pos_le k = ISPEC (mk_numeral k) INT_POS
in
let fwd_eq_scale th k =
  if Num.eq_num k fwd_one then th
  else if Num.eq_num k (Num.minus_num fwd_one) then SYM th
  else if Num.lt_num k fwd_zero then
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit (Num.minus_num k))) (SYM th)
  else
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th
in
let fwd_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2)
in
let fwd_has_prefix p s =
  let n = String.length p in
  String.length s >= n && String.sub s 0 n = p
in
(* ------------------------------------------------------------------------- *)
(* Failed-proof transient heap reclaim (T11.124.2).                          *)
(*                                                                           *)
(* A failed general INT_ARITH_TAC on a large closure leaves the transient   *)
(* search state unreachable in the major heap but uncollected: quick_stat    *)
(* still counts it as live and the next major GC cycle can be scheduled far *)
(* away, so a subsequent attempt stacks gigabytes (measured 21.5 GB at the   *)
(* old 46-assumption failure; a synthetic failed closure left 1.35 GB quick  *)
(* live that Gc.stat reclaimed to 0.039 GB, while the exception message was  *)
(* only 1,735 bytes).  The exception value, bridge memo tables, try_val      *)
(* arguments and probe instrumentation are not the holder.  On any failed    *)
(* certificate attempt, reclaim meaningful growth with a full major GC and   *)
(* bound the failure message.  Success paths do no GC work.                  *)
(* ------------------------------------------------------------------------- *)

let fwd_failure_message_limit = 512
in
let fwd_truncate_failure_message s =
  if String.length s <= fwd_failure_message_limit then s
  else
    String.sub s 0 fwd_failure_message_limit ^
      Printf.sprintf "...(truncated %d bytes)"
        (String.length s - fwd_failure_message_limit)
in
let fwd_reclaim_growth_bytes = 32 * 1024 * 1024
in
let fwd_reclaim_count = ref 0
in
let fwd_reclaim_after_failure
    ?(threshold_bytes = fwd_reclaim_growth_bytes) before_live_words =
  let after_live_words = (Gc.quick_stat ()).Gc.live_words in
  let word_bytes = Sys.word_size / 8 in
  if after_live_words > before_live_words &&
     (after_live_words - before_live_words) * word_bytes >= threshold_bytes
  then begin
    incr fwd_reclaim_count;
    Gc.full_major ()
  end
in
let fwd_guarded_int_arith label ths goal =
  let n = List.length ths in
  if n > fwd_int_arith_guard_limit then
    failwith (Printf.sprintf
      "FWD_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d)"
      label n fwd_int_arith_guard_limit)
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try prove(bridge_mk_imps ths goal, INT_ARITH_TAC)
    with Failure s ->
      fwd_reclaim_after_failure before;
      failwith (fwd_truncate_failure_message s)
  end
in
let FWD_NOT_NEG_GE = prove
 (`!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`,
  GEN_TAC THEN INT_ARITH_TAC)
in
(* Content-addressed memo for closed polynomial identities.  Every entry is
   re-checked to have no hypotheses and exactly the requested conclusion. *)
let fwd_intring_cache_max = 1024
in
let fwd_intring_cache : (int, (term * thm) list) Hashtbl.t = Hashtbl.create 64
in
let fwd_intring_cache_size = ref 0
in
let fwd_intring_cache_reset () =
  Hashtbl.clear fwd_intring_cache;
  fwd_intring_cache_size := 0
in
let fwd_prove_int_ring tm =
  let h = Hashtbl.hash_param 12 128 tm in
  let hit =
    match Hashtbl.find_opt fwd_intring_cache h with
    | None -> None
    | Some entries ->
        List.find_opt (fun (t0, th) ->
            (t0 == tm || aconv t0 tm) && hyp th = [] &&
            (concl th == tm || aconv (concl th) tm)) entries in
  match hit with
  | Some (_, th) -> fwd_stat_add "intring_cache_hit" 1; th
  | None ->
      fwd_stat_add "intring_cache_miss" 1;
      let th = prove(tm, CONV_TAC INT_RING) in
      if hyp th = [] && aconv (concl th) tm then begin
        if !fwd_intring_cache_size >= fwd_intring_cache_max then
          fwd_intring_cache_reset ();
        let entries =
          match Hashtbl.find_opt fwd_intring_cache h with
          | Some e -> e | None -> [] in
        Hashtbl.replace fwd_intring_cache h ((tm, th) :: entries);
        incr fwd_intring_cache_size
      end;
      th
in
(* The single discrete integer step used by Chvatal-Gomory rounding:
   for integer `x` and `y`, `x < y + 1` already gives `x <= y`.  Derived
   from `INT_LT_DISCRETE` and addition cancellation; no new axiom. *)
let FWD_INT_LT_SUC_LE = prove
 (`!x y:int. x < y + &1 ==> x <= y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_LT_DISCRETE; INT_LE_RADD])
in
(* BEGIN FWD_LP_STANDALONE *)
let fwd_cert_lcm a b =
  if Num.eq_num a fwd_zero || Num.eq_num b fwd_zero then fwd_zero
  else Num.div_num (Num.mult_num a b) (gcd_num a b)
in
(* Exact rational Phase-I simplex for `A z = b, z >= 0', with Bland's rule.   *)
(* Returns the feasible nonnegative solution or `None' (infeasible).        *)
let fwd_cert_lp_feasible matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith "FWD_CERT: simplex matrix/rhs row mismatch";
  if m = 0 then Some (Array.make ncols fwd_zero) else begin
    let total = ncols + m in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) fwd_zero in
      let neg = Num.lt_num rhs.(i) fwd_zero in
      for j = 0 to ncols - 1 do
        let v = matrix.(i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + i) <- fwd_one;
      row.(total) <- if neg then Num.minus_num rhs.(i) else rhs.(i);
      row) in
    let basis = Array.init m (fun i -> ncols + i) in
    let obj = Array.make total fwd_zero in
    for j = 0 to ncols - 1 do
      let s = ref fwd_zero in
      for i = 0 to m - 1 do s := Num.add_num !s tab.(i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let max_iterations = 20000 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        (* Most negative reduced cost, ties to the lowest column index. *)
        let best = ref fwd_zero in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        (* Bland's rule guarantees termination on degenerate tails. *)
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) fwd_zero then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith "FWD_CERT: simplex iteration budget exceeded";
        let e = !enter in
        let leave = ref (-1) and best = ref fwd_zero in
        for i = 0 to m - 1 do
          let c = tab.(i).(e) in
          if Num.lt_num fwd_zero c then begin
            let theta = Num.div_num tab.(i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(i) < basis.(!leave)) then begin
              best := theta; leave := i
            end
          end
        done;
        if !leave < 0 then
          failwith "FWD_CERT: simplex ratio-test failure";
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          if not (Num.eq_num tab.(l).(q) fwd_zero) then
            tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        let nz_all = ref [] and nz_obj = ref [] in
        for q = total downto 0 do
          if not (Num.eq_num tab.(l).(q) fwd_zero) then begin
            nz_all := q :: !nz_all;
            if q < total then nz_obj := q :: !nz_obj
          end
        done;
        let nz_all = !nz_all and nz_obj = !nz_obj in
        for i = 0 to m - 1 do
          if i <> l then begin
            let fac = tab.(i).(e) in
            if not (Num.eq_num fac fwd_zero) then
              List.iter (fun q ->
                  tab.(i).(q) <-
                    Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q)))
                nz_all
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac fwd_zero) then
          List.iter (fun q ->
              obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
            nz_obj;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    fwd_stat_call "lp_calls" 0.0 1;
    fwd_stat_call "lp_iterations" 0.0 !iterations;
    fwd_stat_call "lp_rows" 0.0 m;
    fwd_stat_call "lp_cols" 0.0 ncols;
    let value = ref fwd_zero in
    for i = 0 to m - 1 do
      if basis.(i) >= ncols then value := Num.add_num !value tab.(i).(total)
    done;
    if not (Num.eq_num !value fwd_zero) then (
      fwd_stat_call "lp_infeasible" 0.0 1;
      None) else begin
      let z = Array.make ncols fwd_zero in
      for i = 0 to m - 1 do
        if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) fwd_zero then
          failwith "FWD_CERT: negative solution entry"
      done;
      for i = 0 to m - 1 do
        let s = ref fwd_zero in
        for j = 0 to ncols - 1 do
          let a = matrix.(i).(j) in
          if not (Num.eq_num a fwd_zero) && not (Num.eq_num z.(j) fwd_zero) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(i)) then
          failwith "FWD_CERT: simplex primal replay mismatch"
      done;
      Some z
    end
  end
in
(* END FWD_LP_STANDALONE *)

let fwd_cert_lf_le tm =
  match tm with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb -> Some(bridge_lf_add fb (bridge_lf_neg fa))
       | _ -> None)
  | _ -> None
in
let fwd_cert_lf_lt tm =
  match tm with
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb ->
           Some(bridge_lf_add (bridge_lf_add fb (bridge_lf_neg fa))
                              ([], Num.minus_num fwd_one))
       | _ -> None)
  | _ -> None
in
let fwd_cert_lf_eq tm =
  if is_eq tm && type_of (lhand tm) = `:int` then
    match bridge_lf_of_term (lhand tm), bridge_lf_of_term (rand tm) with
    | Some fl, Some fr -> Some(bridge_lf_add fl (bridge_lf_neg fr))
    | _ -> None
  else None
in
(* ------------------------------------------------------------------------- *)
(* 6a.1 Exact integer interval reasoning outside the kernel.                 *)
(*                                                                           *)
(* Residual quotient atoms are decided from decoded box bounds and linear   *)
(* equality rows using exact Num arithmetic with integer ceil/floor at each  *)
(* division (a bounded interval propagation).  The result is classified so   *)
(* the caller can emit one certificate for a decided 0/1 value or refuse an  *)
(* uncertifiable atom explicitly; it never probes both branches with a       *)
(* failing kernel proof.                                                     *)
(* ------------------------------------------------------------------------- *)

(* Decision outcome is a tagged tuple:
   ("infeasible", None, None)
   | ("decided", Some v, Some v)
   | ("binary", Some lo, Some hi)
   | ("uncertifiable", lo, hi). *)
let fwd_cert_bound_find bounds a =
  try snd (List.find (fun (b,_) -> aconv a b) bounds)
  with Not_found -> (None, None)
in
let fwd_cert_bound_has bounds a =
  List.exists (fun (b,_) -> aconv a b) bounds
in
let fwd_cert_bound_set bounds a lo hi =
  (a, (lo, hi)) :: List.filter (fun (b,_) -> not (aconv a b)) bounds
in
(* rows are linear equations `sum k_i x_i + c = 0'; bounds are exact integer
   intervals.  Propagate each row by exact ceil/floor division of the known
   interval of the remaining terms, bounded by an explicit round cap. *)
let fwd_cert_interval_round_limit = 100
in
let fwd_cert_interval_narrow rows bounds target =
  let atom_tbl : (int, (int * term) list) Hashtbl.t = Hashtbl.create 256 in
  let atoms = ref [] and natoms = ref 0 in
  let hash_atom a = Hashtbl.hash_param 8 48 a in
  let idx_of a =
    match Hashtbl.find_opt atom_tbl (hash_atom a) with
    | None -> None
    | Some entries ->
        let rec find = function
          | [] -> None
          | (i, b) :: rest -> if aconv a b then Some i else find rest in
        find entries in
  let intern a =
    match idx_of a with
    | Some i -> i
    | None ->
        let i = !natoms in
        incr natoms;
        let h = hash_atom a in
        let entries =
          match Hashtbl.find_opt atom_tbl h with
          | Some e -> e | None -> [] in
        Hashtbl.replace atom_tbl h ((i, a) :: entries);
        atoms := (a, i) :: !atoms;
        i in
  let initial = List.map (fun (a, (lo, hi)) -> (intern a, lo, hi)) bounds in
  let row_idx =
    List.map (fun (xs, c) ->
        ((List.map (fun (a, k) -> (intern a, k)) xs), c)) rows in
  ignore (intern target);
  let n = !natoms in
  let lo_arr = Array.make n None and hi_arr = Array.make n None in
  List.iter (fun (i, lo, hi) -> lo_arr.(i) <- lo; hi_arr.(i) <- hi) initial;
  let row_arr = Array.of_list row_idx in
  let nrows = Array.length row_arr in
  let adj = Array.make n [] in
  Array.iteri (fun ri (xs, _) ->
      List.iter (fun (i, k) ->
          if not (Num.eq_num k fwd_zero) && not (List.mem ri adj.(i)) then
            adj.(i) <- ri :: adj.(i)) xs) row_arr;
  let infeasible = ref false in
  let queue = Queue.create () in
  let in_q = Array.make (max 1 nrows) false in
  for i = 0 to nrows - 1 do
    Queue.add i queue; in_q.(i) <- true
  done;
  let enqueue ri =
    if ri >= 0 && ri < nrows && not in_q.(ri) then begin
      Queue.add ri queue; in_q.(ri) <- true
    end in
  let budget = ref (fwd_cert_interval_round_limit * max 1 nrows) in
  let set_lo i v =
    match lo_arr.(i) with
    | Some u when Num.le_num v u -> false
    | _ -> lo_arr.(i) <- Some v; true in
  let set_hi i v =
    match hi_arr.(i) with
    | Some u when Num.le_num u v -> false
    | _ -> hi_arr.(i) <- Some v; true in
  while not (Queue.is_empty queue) && not !infeasible && !budget > 0 do
    let ri = Queue.pop queue in
    in_q.(ri) <- false;
    decr budget;
    let (xs, c) = row_arr.(ri) in
    List.iter (fun (x, kx) ->
        if not !infeasible && not (Num.eq_num kx fwd_zero) then begin
          let lsum = ref c and usum = ref c in
          let okl = ref true and oku = ref true in
          List.iter (fun (a, ka) ->
              if a <> x && not (Num.eq_num ka fwd_zero) then begin
                let la = lo_arr.(a) and ha = hi_arr.(a) in
                if Num.lt_num fwd_zero ka then begin
                  (match la with
                   | Some v -> lsum := Num.add_num !lsum (Num.mult_num ka v)
                   | None -> okl := false);
                  (match ha with
                   | Some v -> usum := Num.add_num !usum (Num.mult_num ka v)
                   | None -> oku := false)
                end else begin
                  (match ha with
                   | Some v -> lsum := Num.add_num !lsum (Num.mult_num ka v)
                   | None -> okl := false);
                  (match la with
                   | Some v -> usum := Num.add_num !usum (Num.mult_num ka v)
                   | None -> oku := false)
                end
              end) xs;
          let changed_x = ref false in
          if !oku then begin
            let bound = Num.minus_num !usum in
            if Num.lt_num fwd_zero kx then begin
              let v = Num.ceiling_num (Num.div_num bound kx) in
              if set_lo x v then changed_x := true
            end else begin
              let v = Num.floor_num (Num.div_num bound kx) in
              if set_hi x v then changed_x := true
            end
          end;
          if !okl then begin
            let bound = Num.minus_num !lsum in
            if Num.lt_num fwd_zero kx then begin
              let v = Num.floor_num (Num.div_num bound kx) in
              if set_hi x v then changed_x := true
            end else begin
              let v = Num.ceiling_num (Num.div_num bound kx) in
              if set_lo x v then changed_x := true
            end
          end;
          if !changed_x then begin
            match lo_arr.(x), hi_arr.(x) with
            | Some l, Some h when Num.lt_num h l -> infeasible := true
            | _ -> List.iter enqueue adj.(x)
          end
        end) xs
  done;
  let out =
    List.map (fun (a, i) -> (a, (lo_arr.(i), hi_arr.(i)))) (List.rev !atoms) in
  (out, !infeasible)
in
let fwd_cert_decide_atom rows bounds target =
  let (bounds', infeasible) = fwd_cert_interval_narrow rows bounds target in
  if infeasible then ("infeasible", None, None) else
  let (lo,hi) = fwd_cert_bound_find bounds' target in
  match lo, hi with
  | Some l, Some h when Num.eq_num l h -> ("decided", Some l, Some h)
  | Some l, Some h when Num.le_num fwd_zero l && Num.le_num h fwd_one ->
      ("binary", Some l, Some h)
  | _ -> ("uncertifiable", lo, hi)
in
(* Width-one integer interval [lo, hi] = [a, a+1] admits an offset-binary
   representation x = a + z with z in {0, 1}.  This is purely numeric: no
   atom name, target or constant is inspected, and wider, singleton or
   reversed intervals are refused. *)
let fwd_cert_adjacent_base lo hi =
  if Num.eq_num (Num.add_num lo fwd_one) hi then Some lo else None
in
let fwd_cert_offset_binary lo hi =
  match fwd_cert_adjacent_base lo hi with
  | Some a -> Some (a, fwd_zero, fwd_one)
  | None -> None
in
let fwd_cert_offset_binary_valid lo hi base =
  match fwd_cert_offset_binary lo hi with
  | Some (a, zlo, zhi) ->
      Num.eq_num a base &&
      Num.eq_num zlo fwd_zero && Num.eq_num zhi fwd_one
  | None -> false
in
(* Substituting x = a + z into a residual row k*x + c gives k*z + (c+k*a). *)
let fwd_cert_offset_residual (k, c) a =
  (k, Num.add_num c (Num.mult_num k a))
in
(* Report the offset base when bounded exact integer interval propagation
   certifies the target lies in [a, a+1]; None otherwise. *)
let fwd_cert_interval_adjacent rows bounds target =
  let (bounds', infeasible) = fwd_cert_interval_narrow rows bounds target in
  if infeasible then None
  else match fwd_cert_bound_find bounds' target with
  | Some l, Some h -> fwd_cert_adjacent_base l h
  | _ -> None
in
(* Parse an integer literal built by bridge_int_lit from a bound theorem
   conclusion (`int_of_num n` or `int_neg (int_of_num n)`). *)
let rec fwd_cert_int_lit_value tm =
  match tm with
  | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
  | Comb(Const("int_neg",_), u) ->
      (match fwd_cert_int_lit_value u with
       | Some k -> Some(Num.minus_num k)
       | None -> None)
  | _ -> None
in
let fwd_cert_bound_lit side th =
  match concl th with
  | Comb(Comb(Const("int_le",_), lhs), rhs) ->
      fwd_cert_int_lit_value (if side = 0 then lhs else rhs)
  | _ -> None
in
(* Bounded binary force probe: if target is certified in integer 0..1 by the
   supplied bounds and pinning one of 0/1 makes the exact integer interval
   closure infeasible, the other value is the only candidate.  The value is
   only a hint: the caller still has to prove the resulting equality in the
   kernel through the existing linear/integrality certificate engine. *)
let fwd_cert_probe_binary rows bounds target =
  match fwd_cert_bound_find bounds target with
  | (Some l, Some h) when Num.eq_num l fwd_zero && Num.eq_num h fwd_one ->
      let pin_bad v =
        let bounds' = fwd_cert_bound_set bounds target (Some v) (Some v) in
        let (_, infeasible) = fwd_cert_interval_narrow rows bounds' target in
        infeasible in
      let z_bad = pin_bad fwd_zero and o_bad = pin_bad fwd_one in
      if z_bad && not o_bad then Some fwd_one
      else if o_bad && not z_bad then Some fwd_zero
      else None
  | _ -> None
in
(* ------------------------------------------------------------------------- *)
(* 6a.2 Chvatal-Gomory rounding cuts for large closures.                     *)
(*                                                                           *)
(* A source inequality is a nonnegative linear form `0 <= sum k_i x_i + c'  *)
(* with integer coefficients and constant.  A nonnegative integer-weighted   *)
(* combination with coefficient gcd `g > 1' whose constant is not divisible  *)
(* by `g' is rounded to `0 <= sum (k_i/g) x_i + floor(c/g)' by the kernel    *)
(* step `x < y + 1 ==> x <= y'.  The numeric closure is bounded and runs     *)
(* outside the kernel; only used cuts are replayed, each with a linear-size  *)
(* derived-rule proof.  No new axiom or oracle is introduced.                *)
(* ------------------------------------------------------------------------- *)

(* CG closure node: (form, source_thunk option, parents, divisor). *)
let fwd_cg_node_form (f,_,_,_) = f
in
let fwd_cg_node_thunk (_,t,_,_) = t
in
let fwd_cg_node_parents (_,_,p,_) = p
in
let fwd_cg_node_div (_,_,_,d) = d
in
let fwd_cert_form_eq (xs,c) (ys,d) =
  Num.eq_num c d &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t ys)) xs &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t xs)) ys
in
(* Build a kernel-checked proof of `0 <= g_tm' from the antecedent terms,    *)
(* returning a theorem whose hypotheses are a subset of `hyps_terms'.        *)
let fwd_cert_nonneg hyps_terms g_tm =
  let zero_tm = bridge_int_lit fwd_zero in
  let one_tm = bridge_int_lit fwd_one in
  let sub_tm = `(-):int->int->int` in
  let le_zero_tm = mk_comb(`(<=):int->int->bool`, zero_tm) in
  let eqs = ref [] and ineqs = ref [] in
  List.iteri (fun idx tm ->
      match tm with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
          (match fwd_cert_lf_le tm with
           | Some f -> ineqs := (idx, tm, 0, a, b, f) :: !ineqs
           | None -> ())
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
          (match fwd_cert_lf_lt tm with
           | Some f -> ineqs := (idx, tm, 1, a, b, f) :: !ineqs
           | None -> ())
      | _ when is_eq tm && type_of (lhand tm) = `:int` ->
          (match fwd_cert_lf_eq tm with
           | Some f -> eqs := (idx, tm, f) :: !eqs
           | None -> ())
      | _ -> ()) hyps_terms;
  let eqs = List.rev !eqs and ineqs = List.rev !ineqs in
  let g_form = match bridge_lf_of_term g_tm with
    | Some f -> f
    | None -> failwith "FWD_CERT: goal is not linear" in
  let n_form =
    bridge_lf_add (bridge_lf_scale (Num.minus_num fwd_one) g_form)
                  ([], Num.minus_num fwd_one) in
  let n_tm =
    mk_binop sub_tm (mk_comb(bridge_int_neg_tm, g_tm)) one_tm in
  let atoms =
    setify (List.concat (List.map fwd_lf_atoms
      (g_form :: List.map (fun (_,_,f) -> f) eqs
              @ List.map (fun (_,_,_,_,_,f) -> f) ineqs))) in
  let n_eq = List.length eqs and n_ineq = List.length ineqs in
  let eq_arr = Array.of_list eqs and ineq_arr = Array.of_list ineqs in
  let atoms_arr = Array.of_list atoms in
  let m_atoms = Array.length atoms_arr in
  fwd_stat_call "cert_calls" 0.0 1;
  fwd_stat_call "cert_eq" 0.0 n_eq;
  fwd_stat_call "cert_ineq" 0.0 n_ineq;
  fwd_stat_call "cert_atoms" 0.0 m_atoms;
  let base_forms = Array.map (fun (_,_,_,_,_,f) -> f) ineq_arr in
  let nonneg_ineq_th kind tm a b =
    if kind = 0 then
      EQ_MP (SYM (ISPECL [b; a] INT_SUB_LE)) (ASSUME tm)
    else
      let a1 = mk_binop bridge_int_add_tm a one_tm in
      let th1 = EQ_MP (ISPECL [a; b] INT_LT_DISCRETE) (ASSUME tm) in
      EQ_MP (SYM (ISPECL [b; a1] INT_SUB_LE)) th1 in
  let solve_lp ineq_forms_arr =
    let lp_t0 = Sys.time () in
    try
    let n_all_ineq = Array.length ineq_forms_arr in
    let total_col = 2 * n_eq + n_all_ineq in
    let ncols = total_col + 1 in
    let m = m_atoms + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols fwd_zero) in
    for r = 0 to m - 1 do
      let row = matrix.(r) in
      let coeff f =
        if r < m_atoms then bridge_lf_coeff atoms_arr.(r) (fst f)
        else snd f in
      for i = 0 to n_eq - 1 do
        let (_,_,f) = eq_arr.(i) in
        let c = coeff f in
        row.(i) <- c;
        row.(n_eq + i) <- Num.minus_num c
      done;
      for j = 0 to n_all_ineq - 1 do
        row.(2 * n_eq + j) <- coeff ineq_forms_arr.(j)
      done;
      row.(total_col) <- coeff n_form
    done;
    let rhs = Array.init m (fun r ->
      if r < m_atoms then fwd_zero else Num.minus_num fwd_one) in
    let z = match fwd_cert_lp_feasible matrix rhs ncols with
      | Some z -> z
      | None -> failwith "FWD_CERT_NOMATCH" in
    let res = (z, total_col) in
    fwd_stat_call "cert_lp_ok" (Sys.time () -. lp_t0) 0;
    res
    with Failure s ->
      fwd_stat_call "cert_lp_fail" (Sys.time () -. lp_t0) 0;
      raise (Failure s) in
  let cut_forms = ref [] in
  let proof_of_node_opt = ref (None : (int -> thm) option) in
  let base_count_ref = ref 0 in
  let z_and_col =
    try Some (solve_lp base_forms)
    with Failure s when s = "FWD_CERT_NOMATCH" -> None in
  let (z, total_col) =
    match z_and_col with
    | Some res -> res
    | None ->
        let cg_t0 = Sys.time () in
        let dummy_node = (([], fwd_zero), None, [], fwd_one) in
        let sources = ref [] in
        let add_source form thunk =
          sources := (form, thunk) :: !sources in
        Array.iteri (fun _ (_,tm,kind,a,b,f) ->
            add_source f (fun () -> nonneg_ineq_th kind tm a b)) ineq_arr;
        Array.iteri (fun _ (_,tm,f) ->
            let l = lhand tm and r = rand tm in
            add_source f (fun () ->
                let hle = MP (ISPECL [r; l] INT_EQ_IMP_LE)
                             (SYM (ASSUME tm)) in
                EQ_MP (SYM (ISPECL [l; r] INT_SUB_LE)) hle);
            add_source (bridge_lf_neg f) (fun () ->
                let hle = MP (ISPECL [l; r] INT_EQ_IMP_LE)
                             (ASSUME tm) in
                EQ_MP (SYM (ISPECL [r; l] INT_SUB_LE)) hle)) eq_arr;
        add_source n_form (fun () -> ASSUME (BRIDGE_INT_LE zero_tm n_tm));
        let source_list = List.rev !sources in
        let base_count = List.length source_list in
        base_count_ref := base_count;
        let max_cuts = 64 and max_pairs = 512 and max_rounds = 3 in
        let cap = base_count + max_cuts + 1 in
        let nodes = Array.make cap dummy_node in
        List.iteri (fun i (form, thunk) ->
            nodes.(i) <- (form, Some thunk, [], fwd_one)) source_list;
        let node_count = ref base_count in
        let form_tbl : (int, ((term * Num.num) list * Num.num) list) Hashtbl.t =
          Hashtbl.create 256 in
        let form_hash f = Hashtbl.hash_param 8 64 f in
        let form_exists f =
          match Hashtbl.find_opt form_tbl (form_hash f) with
          | None -> false
          | Some entries ->
              List.exists (fun f0 -> fwd_cert_form_eq f0 f) entries in
        let memo_form f =
          let h = form_hash f in
          let entries =
            match Hashtbl.find_opt form_tbl h with Some e -> e | None -> [] in
          Hashtbl.replace form_tbl h (f :: entries) in
        List.iter (fun (form, _) -> memo_form form) source_list;
        let add_cut_node f parents g =
          if !node_count >= base_count + max_cuts then false
          else if form_exists f then false
          else begin
            nodes.(!node_count) <- (f, None, parents, g);
            incr node_count;
            memo_form f;
            true
          end in
        let try_add_cut ids weights =
          if !node_count >= base_count + max_cuts then ()
          else begin
            let forms = List.map (fun i -> fwd_cg_node_form nodes.(i)) ids in
            let comb = ref ([], fwd_zero) in
            List.iter2 (fun form w ->
                comb := bridge_lf_add !comb (bridge_lf_scale w form))
              forms weights;
            let (xs,c) = !comb in
            if List.for_all (fun (_,k) -> Num.is_integer_num k) xs &&
               Num.is_integer_num c then begin
              let g = List.fold_left (fun acc (_,k) ->
                  let ak = Num.abs_num k in
                  if Num.eq_num ak fwd_zero then acc
                  else if Num.eq_num acc fwd_zero then ak
                  else gcd_num acc ak) fwd_zero xs in
              if Num.gt_num g fwd_one then begin
                let q = Num.floor_num (Num.div_num c g) in
                let rem = Num.sub_num c (Num.mult_num g q) in
                if not (Num.eq_num rem fwd_zero) &&
                   Num.le_num fwd_zero rem && Num.lt_num rem g then begin
                  let xs' = List.map (fun (a,k) ->
                      let kq = Num.div_num k g in
                      if not (Num.is_integer_num kq) then
                        failwith "FWD_CERT: non-integral CG coefficient";
                      (a, kq)) xs in
                  let parents = List.filter (fun (_,w) ->
                      not (Num.eq_num w fwd_zero))
                      (List.combine ids weights) in
                  ignore (add_cut_node (xs', q) parents g)
                end
              end
            end
          end in
        for i = 0 to base_count - 1 do
          try_add_cut [i] [fwd_one]
        done;
        let pairs_checked = ref 0 in
        for _ = 1 to max_rounds do
          let before = !node_count in
          let i = ref 0 in
          while !i < before && !node_count < base_count + max_cuts &&
                !pairs_checked < max_pairs do
            let j = ref (!i + 1) in
            while !j < before && !node_count < base_count + max_cuts &&
                  !pairs_checked < max_pairs do
              let fi = fwd_cg_node_form nodes.(!i)
              and fj = fwd_cg_node_form nodes.(!j) in
              let share = List.exists (fun (a,_) ->
                  List.exists (fun (b,_) -> aconv a b) (fst fj)) (fst fi) in
              if share then begin
                incr pairs_checked;
                try_add_cut [!i; !j] [fwd_one; fwd_one]
              end;
              incr j
            done;
            incr i
          done
        done;
        let cuts_rev = ref [] in
        for i = base_count to !node_count - 1 do
          cuts_rev := fwd_cg_node_form nodes.(i) :: !cuts_rev
        done;
        let cuts = List.rev !cuts_rev in
        cut_forms := cuts;
        let cut_arr = Array.of_list cuts in
        let all_forms = Array.append base_forms cut_arr in
        let res = solve_lp all_forms in
        let proof_cache = ref [] in
        let rec proof_of_node idx =
          try List.assoc idx !proof_cache with Not_found ->
            let node = nodes.(idx) in
            let th =
              match fwd_cg_node_thunk node with
              | Some f -> f ()
              | None ->
                  let parents = fwd_cg_node_parents node in
                  let pieces = List.map (fun (pi,w) ->
                      let hp = proof_of_node pi in
                      let p = rand (concl hp) in
                      if Num.eq_num w fwd_one then (hp, p)
                      else
                        let hs = MP (ISPECL [bridge_int_lit w; p] INT_LE_MUL)
                                   (CONJ (fwd_pos_le w) hp) in
                        (hs, rand (concl hs))) parents in
                  let (h_sum,s_tm) = match pieces with
                    | [] -> failwith "FWD_CERT: empty CG proof step"
                    | (h0,p0)::rest ->
                        List.fold_left (fun (h,p) (h2,p2) ->
                            let h' = MP (ISPECL [p; p2] INT_LE_ADD)
                                       (CONJ h h2) in
                            (h', rand (concl h'))) (h0,p0) rest in
                  let f_raw = List.fold_left (fun acc (pi,w) ->
                      bridge_lf_add acc
                        (bridge_lf_scale w (fwd_cg_node_form nodes.(pi))))
                      ([], fwd_zero) parents in
                  let f_raw_tm = bridge_lf_term f_raw in
                  let h_norm =
                    if aconv s_tm f_raw_tm then h_sum
                    else
                      let heq = prove(mk_eq(s_tm, f_raw_tm),
                                      CONV_TAC INT_RING) in
                      EQ_MP (AP_TERM le_zero_tm heq) h_sum in
                  let g = fwd_cg_node_div node in
                  if Num.eq_num g fwd_one then h_norm
                  else begin
                    let q_cut = snd (fwd_cg_node_form node) in
                    let r = Num.sub_num (snd f_raw)
                        (Num.mult_num g q_cut) in
                    let target_tm = bridge_lf_term (fwd_cg_node_form node) in
                    let gtm = bridge_int_lit g in
                    let prod_tm = mk_binop bridge_int_mul_tm gtm target_tm in
                    let rhs_term = mk_binop bridge_int_add_tm prod_tm
                        (bridge_int_lit r) in
                    let heq2 = prove(mk_eq(f_raw_tm, rhs_term),
                                     CONV_TAC INT_RING) in
                    let h_rw = EQ_MP (AP_TERM le_zero_tm heq2) h_norm in
                    let h_rpos = prove
                        (mk_binop `(<):int->int->bool` zero_tm gtm,
                         CONV_TAC INT_REDUCE_CONV) in

                    let h_rlt = prove
                        (mk_binop `(<):int->int->bool`
                           (bridge_int_lit r) gtm,
                         CONV_TAC INT_REDUCE_CONV) in
                    let h_lt0 = EQ_MP
                        (SYM (ISPECL [bridge_int_lit r; gtm; prod_tm]
                               INT_LT_RADD))
                        h_rlt in
                    let h_lt1 = CONV_RULE
                        (LAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt0 in
                    let h_lt2 = CONV_RULE
                        (RAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt1 in
                    let tp1 = mk_binop bridge_int_add_tm target_tm one_tm in
                    let b_tm = mk_binop bridge_int_mul_tm gtm tp1 in
                    let rhs_eq = prove
                        (mk_eq(mk_binop bridge_int_add_tm prod_tm gtm, b_tm),
                         CONV_TAC INT_RING) in
                    let h_lt_step = CONV_RULE
                        (RAND_CONV (REWR_CONV rhs_eq)) h_lt2 in
                    let h_posprod = MP
                        (ISPECL [zero_tm; rhs_term; b_tm] INT_LET_TRANS)
                        (CONJ h_rw h_lt_step) in
                    let iff = MP
                        (ISPECL [zero_tm; tp1; gtm] INT_LT_LMUL_EQ)
                        h_rpos in
                    let iff' = REWRITE_RULE[INT_MUL_RZERO] iff in
                    let h_lt_mul = EQ_MP iff' h_posprod in
                    MP (ISPECL [zero_tm; target_tm] FWD_INT_LT_SUC_LE)
                       h_lt_mul
                  end in
            proof_cache := (idx, th) :: !proof_cache;
            th in
        proof_of_node_opt := Some proof_of_node;
        fwd_stat_call "cert_cg" (Sys.time () -. cg_t0) 0;
        res in
  let n_cut = List.length !cut_forms in
  let lam i = Num.sub_num z.(i) z.(n_eq + i) in
  let mu j = z.(2 * n_eq + j) in
  let mu_cut k = z.(2 * n_eq + n_ineq + k) in
  let nu = z.(total_col) in
  (* Exact rational replay of the certificate before any proof is built. *)
  let comb = ref ([], fwd_zero) in
  for i = 0 to n_eq - 1 do
    let (_,_,f) = eq_arr.(i) in
    comb := bridge_lf_add !comb (bridge_lf_scale (lam i) f)
  done;
  for j = 0 to n_ineq - 1 do
    let (_,_,_,_,_,f) = ineq_arr.(j) in
    comb := bridge_lf_add !comb (bridge_lf_scale (mu j) f)
  done;
  List.iteri (fun k f ->
      comb := bridge_lf_add !comb (bridge_lf_scale (mu_cut k) f))
    !cut_forms;
  comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
  if fst !comb <> [] ||
     not (Num.eq_num (snd !comb) (Num.minus_num fwd_one)) then
    failwith "FWD_CERT: rational certificate replay mismatch";
  let den_acc = ref fwd_one in
  let add_den q =
    den_acc := fwd_cert_lcm !den_acc
      (Num.abs_num (snd (numdom q))) in
  for i = 0 to n_eq - 1 do add_den (lam i) done;
  for j = 0 to n_ineq - 1 do add_den (mu j) done;
  for k = 0 to n_cut - 1 do add_den (mu_cut k) done;
  add_den nu;
  let D = !den_acc in
  if not (Num.is_integer_num D) || Num.le_num D fwd_zero then
    failwith "FWD_CERT: invalid cleared denominator";
  let int_w q =
    let w = Num.mult_num q D in
    if not (Num.is_integer_num w) then
      failwith "FWD_CERT: non-integral cleared weight";
    w in
  (* Equality combination `EL = ER'. *)
  let eq_pieces = List.filter_map (fun i ->
      let (_,tm,_) = eq_arr.(i) in
      let w = int_w (lam i) in
      if Num.eq_num w fwd_zero then None
      else Some(fwd_eq_scale (ASSUME tm) w)) (List.init n_eq (fun i -> i)) in
  let eq_combo_opt =
    match eq_pieces with
    | [] -> None
    | p0 :: ps -> Some(List.fold_left fwd_eq_add p0 ps) in
  (* Inequality combination `0 <= I_sum'. *)
  let le_pieces = ref [] in
  for j = 0 to n_ineq - 1 do
    let (_,tm,kind,a,b,_) = ineq_arr.(j) in
    let m = int_w (mu j) in
    if Num.lt_num m fwd_zero then
      failwith "FWD_CERT: negative inequality multiplier";
    if not (Num.eq_num m fwd_zero) then begin
      let h0 = nonneg_ineq_th kind tm a b in
      let p = rand (concl h0) in
      if Num.eq_num m fwd_one then le_pieces := (h0, p) :: !le_pieces
      else begin
        let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                   (CONJ (fwd_pos_le m) h0) in
        le_pieces := (hs, rand (concl hs)) :: !le_pieces
      end
    end
  done;
  (match !proof_of_node_opt with
   | None -> ()
   | Some proof_of_node ->
       for k = 0 to n_cut - 1 do
         let m = int_w (mu_cut k) in
         if Num.lt_num m fwd_zero then
           failwith "FWD_CERT: negative cut multiplier";
         if not (Num.eq_num m fwd_zero) then begin
           let th_cut = proof_of_node (!base_count_ref + k) in
           let p = rand (concl th_cut) in
           if Num.eq_num m fwd_one then
             le_pieces := (th_cut, p) :: !le_pieces
           else begin
             let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                        (CONJ (fwd_pos_le m) th_cut) in
             le_pieces := (hs, rand (concl hs)) :: !le_pieces
           end
         end
       done);
  let nu_w = int_w nu in
  if Num.lt_num nu_w fwd_zero then
    failwith "FWD_CERT: negative goal-negation multiplier";
  if not (Num.eq_num nu_w fwd_zero) then begin
    let ptm = BRIDGE_INT_LE zero_tm n_tm in
    let h0 = ASSUME ptm in
    if Num.eq_num nu_w fwd_one then le_pieces := (h0, n_tm) :: !le_pieces
    else begin
      let hs = MP (ISPECL [bridge_int_lit nu_w; n_tm] INT_LE_MUL)
                 (CONJ (fwd_pos_le nu_w) h0) in
      le_pieces := (hs, rand (concl hs)) :: !le_pieces
    end
  end;
  let le_pieces = List.rev !le_pieces in
  let (h_le_sum, i_sum_tm) =
    match le_pieces with
    | [] -> (ISPEC zero_tm INT_LE_REFL, zero_tm)
    | (h0, p0) :: rest ->
        List.fold_left (fun (h, p) (h2, p2) ->
            let h' = MP (ISPECL [p; p2] INT_LE_ADD) (CONJ h h2) in
            (h', rand (concl h'))) (h0, p0) rest in
  let minus_D_tm = bridge_int_lit (Num.minus_num D) in
  let h_isum_eq =
    match eq_combo_opt with
    | None ->
        fwd_prove_int_ring (mk_eq(i_sum_tm, minus_D_tm))
    | Some eq_combo ->
        let el = lhand (concl eq_combo)
        and er = rand (concl eq_combo) in
        let eq_delta = mk_binop sub_tm el er in
        let h_eq0 = EQ_MP (SYM (ISPECL [el; er] INT_SUB_0)) eq_combo in
        let h_add_zero =
          TRANS (MK_COMB(AP_TERM bridge_int_add_tm h_eq0, REFL i_sum_tm))
                (ISPEC i_sum_tm INT_ADD_LID) in
        let h_id =
          fwd_prove_int_ring (mk_eq(mk_binop bridge_int_add_tm eq_delta i_sum_tm,
                      minus_D_tm)) in
        TRANS (SYM h_add_zero) h_id in
  let h_le_false = EQ_MP (AP_TERM le_zero_tm h_isum_eq) h_le_sum in
  let p_ground = BRIDGE_INT_LE zero_tm minus_D_tm in
  let h_not_ground =
    let hP = ASSUME p_ground in
    NOT_INTRO (DISCH p_ground (EQ_MP (INT_LE_CONV p_ground) hP)) in
  let fth = MP (NOT_ELIM h_not_ground) h_le_false in
  let p_neg = BRIDGE_INT_LE zero_tm n_tm in
  let h_not_neg = NOT_INTRO (DISCH p_neg fth) in
  let h_goal = EQ_MP (SPEC g_tm FWD_NOT_NEG_GE) h_not_neg in
  h_goal
in
let fwd_linear_cert_prove ths goal =
  let hyps_terms = List.map concl ths in
  let goff = `(-):int->int->int` in
  let finish h_goal =
    let th = itlist (fun tm t -> DISCH tm t) hyps_terms h_goal in
    let expected = bridge_mk_imps ths goal in
    if not (aconv (concl th) expected) then
      failwith "FWD_CERT: conclusion mismatch";
    if hyp th <> [] then
      failwith "FWD_CERT: certificate left hypotheses";
    th in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      let g_tm = mk_binop goff b a in
      let h_raw = fwd_cert_nonneg hyps_terms g_tm in
      finish (EQ_MP (ISPECL [b; a] INT_SUB_LE) h_raw)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      let a1 = mk_binop bridge_int_add_tm a (bridge_int_lit fwd_one) in
      let g_tm = mk_binop goff b a1 in
      let h_raw = fwd_cert_nonneg hyps_terms g_tm in
      let h_le = EQ_MP (ISPECL [b; a1] INT_SUB_LE) h_raw in
      finish (EQ_MP (SYM (ISPECL [a; b] INT_LT_DISCRETE)) h_le)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      let l = lhand goal and r = rand goal in
      let h_lr = EQ_MP (ISPECL [r; l] INT_SUB_LE)
                   (fwd_cert_nonneg hyps_terms (mk_binop goff r l)) in
      let h_rl = EQ_MP (ISPECL [l; r] INT_SUB_LE)
                   (fwd_cert_nonneg hyps_terms (mk_binop goff l r)) in
      let h_eq = EQ_MP (ISPECL [l; r] INT_LE_ANTISYM) (CONJ h_lr h_rl) in
      finish h_eq
  | _ -> failwith "FWD_CERT: unsupported goal shape"
in
(* ------------------------------------------------------------------------- *)
(* 6a.3 Bounded linear contradiction certificate.                            *)
(*                                                                           *)
(* A branch whose linear rows and interval bounds are inconsistent over Q    *)
(* can be closed without a split by a Farkas certificate.  The certificate   *)
(* is found generically: sparse rational row reduction expresses each pivot   *)
(* atom in terms of free atoms, the bounds become inequalities in the free   *)
(* variables, and one bounded rational Phase-I solve produces a nonnegative  *)
(* Farkas multiplicator.  Only the equality rows and bound theorems used by   *)
(* that certificate are replayed in the kernel through the existing linear    *)
(* certificate engine.  All dimensions are capped and failure falls back to  *)
(* the caller's fail-closed refusal.                                         *)
(* ------------------------------------------------------------------------- *)

let fwd_lc_row_limit = 512
in
let fwd_lc_atom_limit = 512
in
let fwd_lc_free_limit = 128
in
let fwd_lc_constraint_limit = 2048
in
let fwd_lc_cell_limit = 50000
in
let fwd_lc_vaddc xs key k =
  if Num.eq_num k fwd_zero then xs else
  let rec go acc = function
    | [] -> List.rev ((key,k)::acc)
    | (key0,v0)::rest when key0 = key ->
        let v = Num.add_num v0 k in
        if Num.eq_num v fwd_zero then List.rev_append acc rest
        else List.rev_append acc ((key,v)::rest)
    | p::rest -> go (p::acc) rest in
  go [] xs
in
let fwd_lc_vadd xs ys =
  List.fold_left (fun acc (k,v) -> fwd_lc_vaddc acc k v) xs ys
in
let fwd_lc_vscale s xs =
  if Num.eq_num s fwd_zero then []
  else List.map (fun (k,v) -> (k, Num.mult_num s v)) xs
in
let fwd_lc_vclean xs =
  List.filter (fun (_,v) -> not (Num.eq_num v fwd_zero)) xs
in
let fwd_lc_rref n_atoms rows =
  let m = Array.length rows in
  if m > fwd_lc_row_limit || n_atoms > fwd_lc_atom_limit then None else begin
    let basis = Array.make n_atoms None in
    let inconsistent = ref false in
    Array.iteri (fun ri (terms,c) ->
      if not !inconsistent then begin
        let d = ref (fwd_lc_vclean terms) in
        let cc = ref c in
        let w = ref [(ri, fwd_one)] in
        let changed = ref true in
        while !changed do
          let best = ref None in
          List.iter (fun (i,_) ->
              match basis.(i) with
              | Some _ ->
                  (match !best with
                   | None -> best := Some i
                   | Some b when i < b -> best := Some i
                   | _ -> ())
              | None -> ()) !d;
          match !best with
          | None -> changed := false
          | Some p ->
              let (bd,bc,bw) =
                match basis.(p) with Some x -> x | None -> assert false in
              let coef = List.assoc p !d in
              let neg = Num.minus_num coef in
              d := fwd_lc_vadd !d (fwd_lc_vscale neg bd);
              cc := Num.sub_num !cc (Num.mult_num coef bc);
              w := fwd_lc_vadd !w (fwd_lc_vscale neg bw)
        done;
        match !d with
        | [] ->
            if not (Num.eq_num !cc fwd_zero) then inconsistent := true
        | _ ->
            let p = List.fold_left (fun acc (i,_) ->
                if i < acc then i else acc) max_int !d in
            let coef = List.assoc p !d in
            let inv = Num.div_num fwd_one coef in
            let dn = fwd_lc_vscale inv !d in
            let cn = Num.mult_num inv !cc in
            let wn = fwd_lc_vscale inv !w in
            basis.(p) <- Some (dn,cn,wn)
      end) rows;
    if !inconsistent then None else begin
      let free = ref [] in
      for i = n_atoms - 1 downto 0 do
        match basis.(i) with
        | None -> free := i :: !free
        | Some _ -> ()
      done;
      let expr = Array.make n_atoms None in
      let ok = ref true in
      for p = n_atoms - 1 downto 0 do
        if !ok then
          match basis.(p) with
          | None -> ()
          | Some (d,c,w) ->
              let fc = ref [] and cc = ref c and ww = ref w in
              List.iter (fun (q,dq) ->
                  if !ok && q <> p && not (Num.eq_num dq fwd_zero) then
                    match basis.(q) with
                    | None -> fc := fwd_lc_vaddc !fc q dq
                    | Some _ ->
                        (match expr.(q) with
                         | None -> ok := false
                         | Some (fq,cq,wq) ->
                             cc := Num.sub_num !cc (Num.mult_num dq cq);
                             fc := fwd_lc_vadd !fc
                                 (fwd_lc_vscale (Num.minus_num dq) fq);
                             ww := fwd_lc_vadd !ww
                                 (fwd_lc_vscale (Num.minus_num dq) wq))) d;
              if !ok then expr.(p) <- Some (!fc, !cc, !ww)
      done;
      if !ok then Some (!free, expr) else None
    end
  end
in
(* rows: ((atom_index, coefficient) list * constant) array, equations       *)
(*   sum k_i x_i + c = 0.  bounds: (atom_index, side, value) array with      *)
(*   side 0 = lower bound, side 1 = upper bound.  Returns the equality row   *)
(*   indices and bound indices whose kernel replay suffices.                 *)
let fwd_lc_contradiction n_atoms rows bounds =
  let nc = Array.length bounds in
  if nc > fwd_lc_constraint_limit then None else
  match fwd_lc_rref n_atoms rows with
  | None -> None
  | Some (free, expr) ->
      let nf = List.length free in
      if nf > fwd_lc_free_limit then None else
      let free_index = Array.make n_atoms (-1) in
      List.iteri (fun k a -> free_index.(a) <- k) free;
      let build_constraint (ai,side,v) =
        match expr.(ai) with
        | Some (fc, const, _) ->
            let coeffs = List.map (fun (a,k) ->
                let fi = free_index.(a) in
                if fi < 0 then raise (Failure "FWD_LC_FREE") else (fi,k)) fc in
            if side = 0 then
              Some (coeffs, Num.sub_num (Num.minus_num v) const)
            else
              Some (List.map (fun (fi,k) -> (fi, Num.minus_num k)) coeffs,
                    Num.add_num v const)
        | None ->
            let fi = free_index.(ai) in
            if fi < 0 then None else
            if side = 0 then
              Some ([(fi, Num.minus_num fwd_one)], Num.minus_num v)
            else Some ([(fi, fwd_one)], v)
      in
      let cells = (nf + 1) * nc in
      if cells > fwd_lc_cell_limit then None else begin
        let matrix = Array.init (nf + 1) (fun _ -> Array.make nc fwd_zero) in
        let ok = ref true in
        Array.iteri (fun j b ->
          if !ok then
            try
              match build_constraint b with
              | None -> ok := false
              | Some (cs,d) ->
                  List.iter (fun (fi,k) ->
                      matrix.(fi).(j) <-
                        Num.add_num matrix.(fi).(j) k) cs;
                  matrix.(nf).(j) <- d
            with Failure _ -> ok := false) bounds;
        if not !ok then None else
        let rhs = Array.init (nf + 1) (fun i ->
            if i = nf then Num.minus_num fwd_one else fwd_zero) in
        let z_opt =
          try fwd_cert_lp_feasible matrix rhs nc with Failure _ -> None in
        match z_opt with
        | None -> None
        | Some z ->
            let row_supp = ref [] and bound_supp = ref [] in
            Array.iteri (fun j b ->
                if not (Num.eq_num z.(j) fwd_zero) then begin
                  bound_supp := j :: !bound_supp;
                  let (ai,_,_) = b in
                  match expr.(ai) with
                  | None -> ()
                  | Some (_,_,w) ->
                      List.iter (fun (ri,k) ->
                          if not (Num.eq_num k fwd_zero) &&
                             not (List.mem ri !row_supp) then
                            row_supp := ri :: !row_supp) w
                end) bounds;
            Some (List.rev !row_supp, List.rev !bound_supp)
      end
in
(* Content-addressed memo for implication certificates.  A cached theorem is
   reused only when it has no hypotheses and its conclusion is exactly the
   requested stacked implication; the caller then applies it to the current
   premises, so every hypothesis still comes from the current context. *)
let fwd_pi_cache_max = 4096
in
let fwd_pi_cache : (int, ((term * term list) * thm) list) Hashtbl.t =
  Hashtbl.create 128
in
let fwd_pi_cache_size = ref 0
in
let fwd_pi_cache_reset () =
  Hashtbl.clear fwd_pi_cache;
  fwd_pi_cache_size := 0
in
let fwd_pi_lookup goal key =
  let h = Hashtbl.hash_param 12 128 (goal, key) in
  match Hashtbl.find_opt fwd_pi_cache h with
  | None -> None
  | Some entries ->
      let rec find = function
        | [] -> None
        | (((g0, k0), th) :: rest) ->
            if (g0 == goal || aconv g0 goal) &&
               List.length k0 = List.length key &&
               List.for_all2 (fun a b -> a == b || aconv a b) k0 key &&
               hyp th = [] then Some th
            else find rest in
      find entries
in
let fwd_pi_store goal key th =
  if hyp th = [] then begin
    if !fwd_pi_cache_size >= fwd_pi_cache_max then fwd_pi_cache_reset ();
    let h = Hashtbl.hash_param 12 128 (goal, key) in
    let entries =
      match Hashtbl.find_opt fwd_pi_cache h with
      | Some e -> e | None -> [] in
    Hashtbl.replace fwd_pi_cache h (((goal, key), th) :: entries);
    incr fwd_pi_cache_size
  end
in
(* Memo of deterministic bounded-certificate refusals: the search depends only
   on the exact conclusion list and goal, never on hypotheses or context. *)
let fwd_pi_fail_max = 4096
in
let fwd_pi_fail_cache : (int, (term * term list) list) Hashtbl.t =
  Hashtbl.create 128
in
let fwd_pi_fail_size = ref 0
in
let fwd_pi_fail_reset () =
  Hashtbl.clear fwd_pi_fail_cache;
  fwd_pi_fail_size := 0
in
let fwd_pi_fail_lookup goal key =
  let h = Hashtbl.hash_param 12 128 (goal, key) in
  match Hashtbl.find_opt fwd_pi_fail_cache h with
  | None -> false
  | Some entries ->
      List.exists (fun (g0, k0) ->
          (g0 == goal || aconv g0 goal) &&
          List.length k0 = List.length key &&
          List.for_all2 (fun a b -> a == b || aconv a b) k0 key) entries
in
let fwd_pi_fail_store goal key =
  if !fwd_pi_fail_size >= fwd_pi_fail_max then fwd_pi_fail_reset ();
  let h = Hashtbl.hash_param 12 128 (goal, key) in
  let entries =
    match Hashtbl.find_opt fwd_pi_fail_cache h with
    | Some e -> e | None -> [] in
  Hashtbl.replace fwd_pi_fail_cache h ((goal, key) :: entries);
  incr fwd_pi_fail_size
in
let fwd_prove_imps label ths goal =
  let key = List.map concl ths in
  let cached =
    match fwd_pi_lookup goal key with
    | Some th when hyp th = [] ->
        (* Exact key equality fixes the hyp-free implication conclusion; the
           caller applies it with modus ponens to the current premises, so no
           premise dependency is dropped or imported. *)
        fwd_stat_add "prove_imps_cache_hit" 1;
        Some th
    | _ -> None in
  match cached with
  | Some th -> th
  | None ->
      fwd_stat_add "prove_imps_cache_miss" 1;
      let n = List.length ths in
      if n > fwd_int_arith_guard_limit && fwd_pi_fail_lookup goal key then begin
        fwd_stat_add "prove_imps_fail_hit" 1;
        failwith (Printf.sprintf
          "FWD_CERT_NOMATCH: no explicit linear certificate for %s (%d assumptions)"
          label n)
      end else begin
        let t0 = Sys.time () in
        let th =
          if n <= fwd_int_arith_guard_limit then
            fwd_guarded_int_arith label ths goal
          else begin
            let before = (Gc.quick_stat ()).Gc.live_words in
            try fwd_linear_cert_prove ths goal
            with Failure s ->
              fwd_reclaim_after_failure before;
              if s = "FWD_CERT_NOMATCH" then begin
                fwd_pi_fail_store goal key;
                fwd_stat_add "prove_imps_fail_miss" 1;
                fwd_stat_call "prove_imps_fail" (Sys.time () -. t0) 0
              end;
              let msg =
                if s = "FWD_CERT_NOMATCH" then
                  Printf.sprintf
                    "FWD_CERT_NOMATCH: no explicit linear certificate for %s (%d assumptions)"
                    label n
                else
                  Printf.sprintf
                    "FWD_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d): %s"
                    label n fwd_int_arith_guard_limit s in
              failwith (fwd_truncate_failure_message msg)
          end in
        fwd_stat_call "prove_imps" (Sys.time () -. t0) 1;
        fwd_pi_store goal key th;
        th
      end
in
(* ------------------------------------------------------------------------- *)
(* 6a.4 Bounded proof-producing integer interval contradiction.              *)
(*                                                                           *)
(* Residual binary atoms are often forced over the integers by carry-chain  *)
(* interval propagation, while the rational Farkas engine only rounds       *)
(* single-row or pair Chvatal-Gomory cuts.  The bounded plan below replays  *)
(* the same exact integer interval narrowing with provenance: each derived  *)
(* bound records the equality row and the earlier bound facts it used.  A    *)
(* compact dependency DAG up to the contradictory pair is then replayed     *)
(* through the existing guarded linear certificate engine, giving derived   *)
(* kernel rules only.  Every dimension is capped and any over-limit or       *)
(* failed step returns None (caller keeps its fail-closed refusal).          *)
(* ------------------------------------------------------------------------- *)

(* fact tuple: (atom_index, side, value, row_index option, dep ids) *)
let fwd_cert_int_row_limit = 1024
in
let fwd_cert_int_atom_limit = 1024
in
let fwd_cert_int_fact_limit = 4096
in
let fwd_cert_int_round_limit = 100
in
let fwd_cert_int_plan rows bounds target pin =
  let nrows = List.length rows in
  if nrows > fwd_cert_int_row_limit ||
     List.length bounds > fwd_cert_int_atom_limit then None
  else begin
    let atoms_rev = ref [] in
    let add_atom a =
      if not (List.exists (aconv a) !atoms_rev) then atoms_rev := a :: !atoms_rev in
    List.iter (fun (a,_) -> add_atom a) bounds;
    List.iter (fun ((xs,_)) ->
        List.iter (fun (a,k) ->
            if not (Num.eq_num k fwd_zero) then add_atom a) xs) rows;
    add_atom target;
    let atoms = Array.of_list (List.rev !atoms_rev) in
    let natoms = Array.length atoms in
    if natoms > fwd_cert_int_atom_limit || natoms = 0 then None else
    let idx_of a =
      let rec go i =
        if i >= natoms then -1
        else if aconv atoms.(i) a then i else go (i + 1) in
      go 0 in
    let ti = idx_of target in
    if ti < 0 then None else
    try
      let lo_val = Array.make natoms None
      and hi_val = Array.make natoms None
      and lo_fact = Array.make natoms (-1)
      and hi_fact = Array.make natoms (-1) in
      let facts = Array.make fwd_cert_int_fact_limit
          (0, 0, fwd_zero, None, []) in
      let nfacts = ref 0 in
      let new_fact ai side v row deps =
        if !nfacts >= fwd_cert_int_fact_limit then
          raise (Failure "FWD_INT_PLAN_LIMIT");
        let id = !nfacts in
        facts.(id) <- (ai, side, v, row, deps);
        nfacts := id + 1;
        id in
      List.iter (fun (a,(lo,hi)) ->
          let ai = idx_of a in
          if ai >= 0 then begin
            (match lo with
             | Some v ->
                 let id = new_fact ai 0 v None [] in
                 lo_val.(ai) <- Some v; lo_fact.(ai) <- id
             | None -> ());
            (match hi with
             | Some v ->
                 let id = new_fact ai 1 v None [] in
                 hi_val.(ai) <- Some v; hi_fact.(ai) <- id
             | None -> ())
          end) bounds;
      (* PIN target = pin: tighten both sides and keep the tighter base fact. *)
      let pin_lo_id = new_fact ti 0 pin None [] in
      let pin_hi_id = new_fact ti 1 pin None [] in
      (match lo_val.(ti) with
       | Some u when Num.le_num pin u -> ()
       | _ -> lo_val.(ti) <- Some pin; lo_fact.(ti) <- pin_lo_id);
      (match hi_val.(ti) with
       | Some u when Num.le_num u pin -> ()
       | _ -> hi_val.(ti) <- Some pin; hi_fact.(ti) <- pin_hi_id);
      let contra =
        match lo_val.(ti), hi_val.(ti) with
        | Some l, Some h when Num.lt_num h l -> Some (lo_fact.(ti), hi_fact.(ti))
        | _ -> None in
      let contra = ref contra in
      let rows_arr = Array.of_list (List.map (fun (xs,c) ->
          let terms = List.filter_map (fun (a,k) ->
              if Num.eq_num k fwd_zero then None else
              let ai = idx_of a in
              if ai < 0 then raise (Failure "FWD_INT_PLAN_ATOM")
              else Some (ai,k)) xs in
          (terms,c)) rows) in
      let changed = ref true in
      let rnd = ref 0 in
      while !contra = None && !changed && !rnd < fwd_cert_int_round_limit do
        incr rnd; changed := false;
        let ri = ref 0 in
        while !contra = None && !ri < nrows do
          let (xs,c) = rows_arr.(!ri) in
          List.iter (fun (x,kx) ->
              if !contra = None && not (Num.eq_num kx fwd_zero) then begin
                let lsum = ref c and usum = ref c in
                let okl = ref true and oku = ref true in
                let depsl = ref [] and depsu = ref [] in
                let adddep deps id =
                  if id >= 0 && not (List.mem id deps) then id :: deps
                  else deps in
                List.iter (fun (a,ka) ->
                    if a <> x && not (Num.eq_num ka fwd_zero) then begin
                      if Num.lt_num fwd_zero ka then begin
                        (match lo_val.(a) with
                         | Some v ->
                             lsum := Num.add_num !lsum (Num.mult_num ka v);
                             depsl := adddep !depsl lo_fact.(a)
                         | None -> okl := false);
                        (match hi_val.(a) with
                         | Some v ->
                             usum := Num.add_num !usum (Num.mult_num ka v);
                             depsu := adddep !depsu hi_fact.(a)
                         | None -> oku := false)
                      end else begin
                        (match hi_val.(a) with
                         | Some v ->
                             lsum := Num.add_num !lsum (Num.mult_num ka v);
                             depsl := adddep !depsl hi_fact.(a)
                         | None -> okl := false);
                        (match lo_val.(a) with
                         | Some v ->
                             usum := Num.add_num !usum (Num.mult_num ka v);
                             depsu := adddep !depsu lo_fact.(a)
                         | None -> oku := false)
                      end
                    end) xs;
                let update_lo v deps =
                  match lo_val.(x) with
                  | Some u when Num.le_num v u -> ()
                  | _ ->
                      let id = new_fact x 0 v (Some !ri) deps in
                      lo_val.(x) <- Some v; lo_fact.(x) <- id;
                      changed := true;
                      (match hi_val.(x) with
                       | Some h when Num.lt_num h v ->
                           contra := Some (id, hi_fact.(x))
                       | _ -> ()) in
                let update_hi v deps =
                  match hi_val.(x) with
                  | Some u when Num.le_num u v -> ()
                  | _ ->
                      let id = new_fact x 1 v (Some !ri) deps in
                      hi_val.(x) <- Some v; hi_fact.(x) <- id;
                      changed := true;
                      (match lo_val.(x) with
                       | Some l when Num.lt_num v l ->
                           contra := Some (lo_fact.(x), id)
                       | _ -> ()) in
                if !oku then begin
                  let bound = Num.minus_num !usum in
                  if Num.lt_num fwd_zero kx then
                    update_lo (Num.ceiling_num (Num.div_num bound kx)) !depsu
                  else
                    update_hi (Num.floor_num (Num.div_num bound kx)) !depsu
                end;
                if !okl && !contra = None then begin
                  let bound = Num.minus_num !lsum in
                  if Num.lt_num fwd_zero kx then
                    update_hi (Num.floor_num (Num.div_num bound kx)) !depsl
                  else
                    update_lo (Num.ceiling_num (Num.div_num bound kx)) !depsl
                end
              end) xs;
          incr ri
        done
      done;
      match !contra with
      | Some (loid, hiid) -> Some (atoms, facts, !nfacts, loid, hiid)
      | None -> None
    with Failure _ -> None
  end
in
(* Replay a bounded interval contradiction plan in the kernel and return  *)
(* `~(target = pin)'.  Base facts come from the supplied bounds table or  *)
(* from the pin equality; derived facts use only the guarded linear       *)
(* certificate engine on a row equality and earlier bound theorems.       *)
let fwd_cert_interval_contradiction rows tbl target pin =
  if List.length rows > fwd_cert_int_row_limit ||
     List.length tbl > fwd_cert_int_atom_limit then None
  else
  try
    let pin_eq_tm = mk_eq(target, bridge_int_lit pin) in
    let pin_eq_th = ASSUME pin_eq_tm in
    let pin_lo_goal = BRIDGE_INT_LE (bridge_int_lit pin) target in
    let pin_hi_goal = BRIDGE_INT_LE target (bridge_int_lit pin) in
    let pin_lo_th =
      MP (fwd_prove_imps "fwd_int_pin_lo" [pin_eq_th] pin_lo_goal) pin_eq_th in
    let pin_hi_th =
      MP (fwd_prove_imps "fwd_int_pin_hi" [pin_eq_th] pin_hi_goal) pin_eq_th in
    let bounds_vals = List.map (fun (a,(lo,hi)) ->
        let lv = match lo with Some(v,_) -> Some v | None -> None in
        let hv = match hi with Some(v,_) -> Some v | None -> None in
        (a,(lv,hv))) tbl in
    let forms = List.map snd rows in
    match fwd_cert_int_plan forms bounds_vals target pin with
    | None -> None
    | Some (atoms, facts, nfacts, loid, hiid) ->
        let cache = Array.make nfacts None in
        let rec prove_fact id =
          if id < 0 || id >= nfacts then
            raise (Failure "FWD_INT_PROOF_ID");
          match cache.(id) with
          | Some th -> th
          | None ->
              let (f_atom, f_side, f_val, f_row, f_deps) = facts.(id) in
              let atom = atoms.(f_atom) in
              let th =
                match f_row with
                | None ->
                    if aconv atom target && Num.eq_num f_val pin then
                      if f_side = 0 then pin_lo_th else pin_hi_th
                    else begin
                      let (lo,hi) = List.find (fun (a,_) -> aconv a atom) tbl |> snd in
                      match f_side, lo, hi with
                      | 0, Some(v,th), _ when Num.eq_num v f_val -> th
                      | 1, _, Some(v,th) when Num.eq_num v f_val -> th
                      | _ -> raise (Failure "FWD_INT_BASE_BOUND")
                    end
                | Some ri ->
                    let row_th = fst (List.nth rows ri) in
                    let dep_ths = List.map prove_fact f_deps in
                    let goal =
                      if f_side = 0 then
                        BRIDGE_INT_LE (bridge_int_lit f_val) atom
                      else
                        BRIDGE_INT_LE atom (bridge_int_lit f_val) in
                    let ths = row_th :: dep_ths in
                    let imp = fwd_prove_imps "fwd_int_bound" ths goal in
                    List.fold_left (fun acc h -> MP acc h) imp ths
              in
              cache.(id) <- Some th;
              th in
        let lo_th = prove_fact loid in
        let hi_th = prove_fact hiid in
        let imp = fwd_guarded_int_arith "fwd_int_contradiction"
            [lo_th; hi_th] `F` in
        let fth = List.fold_left (fun acc h -> MP acc h) imp [lo_th; hi_th] in
        Some (NOT_INTRO (DISCH pin_eq_tm fth))
  with Failure _ -> None
in
(* Explanation-producing conflict generalisation for the bounded integer
   interval plan: collect the base premises (rows and bound sides) actually
   reached from the contradictory fact pair, then minimise the set by
   single-deletion replay through the same exact plan. Every premise keeps
   its identity so the kernel contradiction's hypotheses can be checked
   against the explanation. *)
(* Premises are plain tuples (kind, atom option, index/side, pin value) so
   the HOL Light top-level parser needs no local type declaration. *)
let fwd_cert_zero = Num.num_of_int 0
in
let fcp_row i = ("row", None, i, fwd_cert_zero)
in
let fcp_bound a s = ("bound", Some a, s, fwd_cert_zero)
in
let fcp_pin a v = ("pin", Some a, 0, v)
in
let fwd_cert_prem_eq p q =
  let (pk, pa, pi, pv) = p and (qk, qa, qi, qv) = q in
  pk = qk && pi = qi &&
  (match pa, qa with
   | None, None -> true
   | Some a, Some b -> aconv a b
   | _ -> false) &&
  (pk <> "pin" || Num.eq_num pv qv)
in
let fwd_cert_prem_mem p l = List.exists (fwd_cert_prem_eq p) l
in
let fwd_cert_prem_add p l =
  if fwd_cert_prem_mem p l then l else p :: l
in
let fwd_cert_explain forms bounds target pin =
  let filter_rows trial forms =
    let i = ref (-1) in
    List.filter_map (fun f ->
        incr i;
        if fwd_cert_prem_mem (fcp_row !i) trial then Some f else None) forms in
  let filter_bounds trial bounds =
    List.map (fun (a,(lo,hi)) ->
        let lo' =
          if fwd_cert_prem_mem (fcp_bound a 0) trial then lo else None in
        let hi' =
          if fwd_cert_prem_mem (fcp_bound a 1) trial then hi else None in
        (a,(lo',hi'))) bounds in
  let run trial =
    fwd_cert_int_plan (filter_rows trial forms)
      (filter_bounds trial bounds) target pin in
  match fwd_cert_int_plan forms bounds target pin with
  | None -> None
  | Some (atoms, facts, nfacts, loid, hiid) ->
      let visited = Array.make (max nfacts 1) false in
      let premises = ref [fcp_pin target pin] in
      let rec walk id =
        if id >= 0 && id < nfacts && not visited.(id) then begin
          visited.(id) <- true;
          let (ai, side, v, row, deps) = facts.(id) in
          (match row with
           | Some ri -> premises := fwd_cert_prem_add (fcp_row ri) !premises
           | None ->
               if not (aconv atoms.(ai) target && Num.eq_num v pin) then
                 premises := fwd_cert_prem_add (fcp_bound atoms.(ai) side) !premises);
          List.iter walk deps
        end in
      walk loid; walk hiid;
      let current = ref !premises in
      List.iter (fun p ->
          if fwd_cert_prem_mem p !current then
            let (pk, _, _, _) = p in
            if pk = "pin" then ()
            else begin
              let trial =
                List.filter (fun q -> not (fwd_cert_prem_eq q p)) !current in
              if run trial <> None then current := trial
            end)
        !premises;
      let verified = run !current <> None in
      Some (List.rev !current, verified)
in
(* END FWD_CERT_STANDALONE *)

(* BEGIN FWD_WORD_STANDALONE *)
let INT_SUB = prove
 (`!(m:num) (n:num). m <= n ==> &(n - m):int = &n - &m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPECL [`m:num`; `n:num`] INT_OF_NUM_SUB) THEN
  ASM_REWRITE_TAC[] THEN DISCH_THEN (fun th -> REWRITE_TAC[SYM th]))
in
let FWD_LE_TWO_MUL = prove (`!(y:num). 1 <= y ==> 1 <= 2 * y`, ARITH_TAC)
in
let FWD_ONE_LE_EXP2 = prove
 (`!(k:num). 1 <= 2 EXP k`,
  INDUCT_TAC THEN REWRITE_TAC[EXP; LE_REFL] THEN
  MP_TAC (ISPEC `2 EXP k` FWD_LE_TWO_MUL) THEN ASM_REWRITE_TAC[])
in
let FWD_INT_EXP_PRED = prove
 (`!(k:num). &(2 EXP k - 1):int = &(2 EXP k) - &1`,
  GEN_TAC THEN MATCH_ACCEPT_TAC
    (MATCH_MP (SPECL [`1`; `2 EXP k:num`] INT_SUB) (SPEC `k:num` FWD_ONE_LE_EXP2)))
in
let FWD_INT_EXP_PRED_POW = prove
 (`!(k:num). &(2 EXP k - 1):int = &2 pow k - &1`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_POW; FWD_INT_EXP_PRED])
in
let FWD_BITVAL_NOT = prove
 (`!(b:bool). &(bitval(~b)):int = &1 - &(bitval b)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let FWD_BITVAL_TRUE = prove
 (`!(b:bool). b ==> bitval b = 1`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES])
in
let FWD_BITVAL_FALSE = prove
 (`!(b:bool). ~b ==> bitval b = 0`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES])
in
let FWD_VAL_WORD_NOT_ZERO = prove
 (`&(val(word_not (word 0:N word))):int = &(2 EXP dimindex(:N) - 1)`,
  REWRITE_TAC[VAL_WORD_NOT; VAL_WORD_0; SUB_0])
in
let FWD_VAL_WORD_NOT = prove
 (`!(x:N word). &(val(word_not x)):int =
     &(2 EXP dimindex(:N) - 1) - &(val x)`,
  GEN_TAC THEN REWRITE_TAC[INT_VAL_WORD_NOT; FWD_INT_EXP_PRED_POW])
in
let FWD_VAL_WORD_NOT_CONST = prove
 (`!(m:num). m < 2 EXP dimindex(:N) ==>
     &(val(word_not (word m:N word))):int =
       &(2 EXP dimindex(:N) - 1 - m)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[FWD_VAL_WORD_NOT] THEN
  SUBGOAL_THEN `val(word m:N word) = m` (fun h -> REWRITE_TAC[h]) THENL
   [ MATCH_ACCEPT_TAC (MP (SPEC `m:num` VAL_WORD_EQ)
       (ASSUME `m < 2 EXP dimindex(:N)`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `m <= 2 EXP dimindex(:N) - 1` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  MATCH_ACCEPT_TAC (SYM (MATCH_MP
    (ISPECL [`m:num`; `2 EXP dimindex(:N) - 1`] INT_SUB)
    (ASSUME `m <= 2 EXP dimindex(:N) - 1`))))
in
let FWD_DIVMOD_EQ = prove
 (`!(m:num) (n:num). n * (m DIV n) + m MOD n = m`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `m DIV n * n + m MOD n = m` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`m:num`; `n:num`] (CONJUNCT1 DIVISION_SIMP)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `n * (m DIV n) = m DIV n * n` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`n:num`; `m DIV n:num`] MULT_SYM) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let FWD_DIVMOD_MOD = prove
 (`!(m:num) (n:num). 0 < m ==> (m * n) MOD (m * m) = m * (n MOD m)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `m * n = n DIV m * (m * m) + m * (n MOD m)` SUBST1_TAC THENL
   [ SUBGOAL_THEN `m * n = m * (n DIV m * m + n MOD m)` SUBST1_TAC THENL
      [ AP_TERM_TAC THEN
        SUBGOAL_THEN `n = n DIV m * m + n MOD m` ASSUME_TAC THENL
         [ MATCH_ACCEPT_TAC (SYM (ISPECL [`n:num`; `m:num`] (CONJUNCT1 DIVISION_SIMP))) ; ALL_TAC ] THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     CONV_TAC NUM_RING ;
     ALL_TAC ] THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `n DIV m` THEN CONJ_TAC THENL
   [ REFL_TAC ;
     SUBGOAL_THEN `n MOD m < m` ASSUME_TAC THENL
      [ ACCEPT_TAC (EQ_MP (SYM (SPECL [`n:num`; `m:num`] MOD_LT_EQ_LT))
          (ASSUME `0 < m`)) ; ALL_TAC ] THEN
     REWRITE_TAC[LT_MULT_LCANCEL] THEN CONJ_TAC THENL
      [ REWRITE_TAC[GSYM LT_NZ] THEN FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ])
in
let FWD_VAL_DIVMOD_SUBWORD = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val x):int = &(2 EXP k) * &(val(word_ushr x k)) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_USHR; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[INT_OF_NUM_MUL; INT_OF_NUM_ADD] THEN
  REWRITE_TAC[GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL; INT_OF_NUM_EQ] THEN
  MATCH_ACCEPT_TAC (SYM (ISPECL [`val (x:N word)`; `2 EXP k`] FWD_DIVMOD_EQ)))
in
let FWD_WORD_AND_MASK_SUBWORD = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     word_and (word (2 EXP k - 1)) x = word_subword x (0,k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[WORD_EQ_BITS_ALT] THEN X_GEN_TAC `i:num` THEN DISCH_TAC THEN
  ASM_SIMP_TAC[MIN; BIT_WORD_AND; BIT_MASK_WORD; BIT_WORD_SUBWORD;
               ADD_CLAUSES])
in
let FWD_VAL_MASK_LOW_HALF = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_and (word (2 EXP k - 1)) x)):int =
     &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_and (word (2 EXP (k:num) - 1)) (x:N word) =
                word_subword (x:N word) (0,k)` SUBST1_TAC THENL
   [ MATCH_MP_TAC FWD_WORD_AND_MASK_SUBWORD THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  REFL_TAC)
in
let FWD_VAL_MASK_LOW_HALF_SYM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_and x (word (2 EXP k - 1)))):int =
     &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_and (x:N word) (word (2 EXP (k:num) - 1):N word) =
                word_and (word (2 EXP (k:num) - 1)) (x:N word)`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC
       (ISPECL [`x:N word`; `word (2 EXP (k:num) - 1):N word`] WORD_AND_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC FWD_VAL_MASK_LOW_HALF THEN ASM_REWRITE_TAC[])
in
let FWD_VAL_SUBWORD_LT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==> val(word_subword x (0,k):N word) < 2 EXP k`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ACCEPT_TAC (EQ_MP (SYM (SPECL [`val (x:N word)`; `2 EXP k`] MOD_LT_EQ_LT))
    (MP (SPEC `2 EXP k` (ARITH_RULE `!n:num. 1 <= n ==> 0 < n`))
        (SPEC `k:num` FWD_ONE_LE_EXP2))))
in
let FWD_INT_VAL_LT_BOUND = prove
 (`!(x:N word). &(val x):int < &(2 EXP dimindex(:N))`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (ISPEC `x:N word` VAL_BOUND))
in
let FWD_INT_LT_LE_PRED = INT_ARITH
 `!(x:int) (y:int). x < y ==> x <= y - &1`
in
let FWD_VAL_SUBWORD_HI = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_subword x (0,k):N word)):int <= &(2 EXP k) - &1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC FWD_INT_LT_LE_PRED THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] FWD_VAL_SUBWORD_LT)
                 (ASSUME `k <= dimindex(:N)`)))
in
let FWD_VAL_USHR_HI = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     val(word_ushr x k) < 2 EXP (dimindex(:N) - k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_USHR] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) = 2 EXP k * 2 EXP (dimindex(:N) - k)`
    ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(2 EXP k = 0)` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` FWD_ONE_LE_EXP2) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[RDIV_LT_EQ] THEN
  SUBGOAL_THEN `val (x:N word) < 2 EXP k * 2 EXP (dimindex(:N) - k)`
    ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:N word` VAL_BOUND) THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  FIRST_ASSUM ACCEPT_TAC)
in
let FWD_VAL_SHL_LOW = prove
 (`!(x:N word) k. dimindex(:N) = 2 * k ==>
     &(val(word_shl x k)):int =
       &(2 EXP k) * &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `k <= dimindex(:N)` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_SHL; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) = 2 EXP k * 2 EXP k` SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `0 < 2 EXP k` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` FWD_ONE_LE_EXP2) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[FWD_DIVMOD_MOD] THEN
  REWRITE_TAC[INT_OF_NUM_MUL] THEN REFL_TAC)
in
let FWD_VAL_SUBWORD_JOIN_SPLIT = prove
 (`!(h:N word) (l:N word) k. dimindex(:N) = 2 * k ==>
     &(val(word_subword (word_join h l:(N tybit0)word) (k,dimindex(:N)):N word)):int =
       &(2 EXP k) * &(val(word_subword h (0,k):N word)) +
       &(val(word_ushr l k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `k <= dimindex(:N)` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `dimindex(:N) - k = k` SUBST1_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[VAL_WORD_SUBWORD_JOIN_FULL] THEN
  SUBGOAL_THEN `2 * k - k = k` SUBST1_TAC THENL [ ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_USHR; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` (fun h -> REWRITE_TAC[h]) THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[INT_OF_NUM_MUL; INT_OF_NUM_ADD] THEN REFL_TAC)
in
let FWD_VAL_WORD_SUB_ZERO = prove
 (`!(v:N word). ~(v = word 0) ==>
     &(val(word_sub (word 0) v)):int = &(2 EXP dimindex(:N)) - &(val v)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `0 < val (v:N word)` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_NZ; VAL_EQ_0] THEN FIRST_ASSUM MATCH_ACCEPT_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_SUB_CASES; VAL_WORD_0] THEN
  SUBGOAL_THEN `~(val (v:N word) <= 0)` (fun h -> REWRITE_TAC[h]) THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[ADD_CLAUSES] THEN
  SUBGOAL_THEN `val (v:N word) <= 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ MP_TAC (SPEC `(v:N word)` VAL_BOUND) THEN ARITH_TAC ; ALL_TAC ] THEN
  MATCH_ACCEPT_TAC (MATCH_MP (SPECL [`val (v:N word)`; `2 EXP dimindex(:N)`] INT_SUB)
    (ASSUME `val (v:N word) <= 2 EXP dimindex(:N)`)))
in
let FWD_VAL_WORD_NE_ZERO = prove
 (`!(v:N word). (&1 <= &(val v):int) ==> ~(v = word 0)`,
  GEN_TAC THEN DISCH_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (v:N word) = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[VAL_WORD_0] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(&(val (v:N word)):int) = &0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_ARITH_TAC)
in
let FWD_INT_ZERO_SUB_ONE = prove
 (`(&0:int) - (&1:int) = -- (&1:int)`, CONV_TAC INT_REDUCE_CONV)
in
let FWD_INT_LT_NEG1 = prove
 (`!q:int. q < (&0:int) ==> q <= -- (&1:int)`,
  GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `(q:int) <= (&0:int) - (&1:int)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`q:int`; `&0:int`] FWD_INT_LT_LE_PRED) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `-- (&1:int) = (&0:int) - (&1:int)` SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (SYM FWD_INT_ZERO_SUB_ONE) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let FWD_INT_ADD_LT_ZERO = INT_ARITH
 (`!(a:int) (p:int) (w:int). a <= --p /\ w < p ==> a + w < (&0:int)`)
in
let FWD_INT_NONNEG_CONTR = prove
 (`!(x:int) (a:int) (q:int).
     (&0:int) <= x /\ x = a /\ a < (&0:int) ==> (&0:int) <= q`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(x:int) < (&0:int)` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_MESON_TAC[INT_LET_ANTISYM])
in
let FWD_INT_QUOTIENT_NONNEG = prove
 (`!(x:int) (q:int) (p:int) (w:int).
     (&0:int) <= x /\ (&0:int) < p /\ w < p /\ x = q * p + w ==>
     (&0:int) <= q`,
  REPEAT GEN_TAC THEN REPEAT STRIP_TAC THEN
  ASM_CASES_TAC `(&0:int) <= (q:int)` THENL
   [ ASM_REWRITE_TAC[] ;
     SUBGOAL_THEN `(q:int) < (&0:int)` ASSUME_TAC THENL
      [ REWRITE_TAC[GSYM INT_NOT_LE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) <= -- (&1:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC FWD_INT_LT_NEG1 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) * (p:int) <= (-- (&1:int)) * (p:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC INT_LE_RMUL THEN
        CONJ_TAC THENL
         [ ASM_REWRITE_TAC[] ;
           MATCH_MP_TAC INT_LT_IMP_LE THEN ASM_REWRITE_TAC[] ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) * (p:int) <= -- (p:int)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `-- (p:int) = (-- (&1:int)) * (p:int)` SUBST1_TAC THENL
         [ MATCH_ACCEPT_TAC (ISPEC `p:int` INT_NEG_MINUS1) ; ALL_TAC ] THEN
        ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) * (p:int) + (w:int) < (&0:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ISPECL [`(q:int) * (p:int)`; `(p:int)`; `(w:int)`]
          FWD_INT_ADD_LT_ZERO) THEN
        CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]] ; ALL_TAC ] THEN
     MATCH_MP_TAC (ISPECL [`(x:int)`; `(q:int) * (p:int) + (w:int)`; `(q:int)`]
       FWD_INT_NONNEG_CONTR) THEN
     REPEAT CONJ_TAC THEN REPEAT (ASM_REWRITE_TAC[])])
in
let FWD_MASK_REWRITE = prove
 (`!(b:bool) (B:int) (x:int).
     x = B - B * &(bitval b) ==> x = B * &(bitval (~b))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[FWD_BITVAL_NOT] THEN
  FIRST_ASSUM (fun h -> REWRITE_TAC[h]) THEN
  CONV_TAC INT_RING)
in
let FWD_MASK_AND_WORD = prove
 (`!(p:bool) (x:N word) (m:num).
     m < 2 EXP dimindex(:N) /\ x = word_neg(word(bitval p))
     ==> &(val(word_and (word m:N word) x)):int = &m * &(bitval p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST1_TAC (ASSUME `(x:N word) = word_neg(word(bitval p))`) THEN
  BOOL_CASES_TAC `p:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_NEG_0; WORD_NEG_1; WORD_AND_0; WORD_AND_NOT0;
                  VAL_WORD_0; INT_MUL_RZERO; INT_MUL_RID] THEN
  ASM_SIMP_TAC[VAL_WORD_EQ])
in
let NAT_TO_SUB = prove
 (`!(a:num) (b:num) (c:num). a + b = 2 * b + c ==> &c:int = &a - &b`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  CONV_TAC SYM_CONV THEN REWRITE_TAC[INT_EQ_SUB_RADD] THEN
  FIND_ASSUM (fun h ->
    let h2 = MATCH_MP (ARITH_RULE `!(a:num) (b:num) (c:num). a + b = 2 * b + c ==> a = c + b`) h in
    let h3 = AP_TERM `int_of_num:num->int` h2 in
    let h4 = CONV_RULE (RAND_CONV (REWR_CONV (GSYM INT_OF_NUM_ADD))) h3 in
    ACCEPT_TAC h4) `a + b = 2 * b + c`)
in
let WORD_AND_ABSORB = prove
 (`!(m:N word) (x:N word). word_and x (word_and m x) = word_and m x`,
  REPEAT GEN_TAC THEN CONV_TAC WORD_BITWISE_RULE)
in
let WORD_XOR_SWAP_AND = prove
 (`!(m:N word) (x:N word).
     word_xor x (word_and m x) = word_xor (word_and m x) x`,
  REPEAT GEN_TAC THEN CONV_TAC WORD_BITWISE_RULE)
in
let VAL_XOR_AND_XOR = prove
 (`!(m:N word) (x:N word).
     &(val(word_xor (word_and m x) x)):int =
       &(val x) - &(val(word_and m x))`,
  REPEAT GEN_TAC THEN
  MP_TAC (ISPECL [`x:N word`; `word_and (m:N word) x`] VAL_WORD_ADD_AND_XOR) THEN
  REWRITE_TAC[WORD_AND_ABSORB; WORD_XOR_SWAP_AND] THEN
  DISCH_THEN (fun h -> ACCEPT_TAC (MATCH_MP NAT_TO_SUB h)))
in
let FWD_MASK_AND_EQ = prove
 (`!(b:bool) (x:N word) (m:num).
     m < 2 EXP dimindex(:N) /\
     &(val x):int = &(2 EXP dimindex(:N) - 1) -
                     &(2 EXP dimindex(:N) - 1) * &(bitval b)
     ==> &(val(word_and (word m:N word) x)):int = &m - &m * &(bitval b)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `&(val (x:N word)):int =
                &(2 EXP dimindex(:N) - 1) * &(bitval (~b))`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`b:bool`; `&(2 EXP dimindex(:N) - 1):int`; `&(val (x:N word)):int`] FWD_MASK_REWRITE) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `&(val(word_neg(word(bitval (~b))):N word)):int =
                &(2 EXP dimindex(:N) - 1) * &(bitval (~b))`
    ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM FWD_INT_EXP_PRED_POW; INT_VAL_WORD_MASK] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(x:N word) = word_neg(word(bitval (~b)))` ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM VAL_EQ] THEN
     ACCEPT_TAC (EQ_MP (SPECL [`val (x:N word)`; `val(word_neg(word(bitval (~b))):N word)`] INT_OF_NUM_EQ)
       (TRANS (ASSUME `&(val (x:N word)):int = &(2 EXP dimindex(:N) - 1) * &(bitval (~b))`)
              (SYM (ASSUME `&(val(word_neg(word(bitval (~b))):N word)):int = &(2 EXP dimindex(:N) - 1) * &(bitval (~b))`)))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `&(val(word_and (word m:N word) (x:N word))):int =
                &m * &(bitval (~b))` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`~b:bool`; `x:N word`; `m:num`] FWD_MASK_AND_WORD) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `&m * &(bitval (~b)):int = &m - &m * &(bitval b)` ASSUME_TAC THENL
   [ REWRITE_TAC[FWD_BITVAL_NOT] THEN CONV_TAC INT_RING ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let FWD_VAL_AND_WORD_LE = prove
 (`!(x:N word) n. &(val(word_and (word n:N word) x)):int <= &n`,
  REPEAT GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LE] THEN
  ACCEPT_TAC (SPECL [`x:N word`; `n:num`] (CONJUNCT2 VAL_WORD_AND_WORD_LE)))
in
let FWD_VAL_USHR_HI_INT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_ushr x k)):int <= &(2 EXP (dimindex(:N) - k)) - &1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC FWD_INT_LT_LE_PRED THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] FWD_VAL_USHR_HI)
                 (ASSUME `k <= dimindex(:N)`)))
in
let FWD_MASK_AND_WORD_SYM = prove
 (`!(p:bool) (x:N word) (m:num).
     m < 2 EXP dimindex(:N) /\ x = word_neg(word(bitval p))
     ==> &(val(word_and x (word m:N word))):int = &m * &(bitval p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  (SUBGOAL_THEN `&(val(word_and x (word m:N word))):int =
                  &(val(word_and (word m:N word) x))` ASSUME_TAC THENL
   [ AP_TERM_TAC THEN AP_TERM_TAC THEN
     ACCEPT_TAC (ISPECL [`x:N word`; `word m:N word`] WORD_AND_SYM) ;
     ALL_TAC ]) THEN
  (SUBGOAL_THEN `&(val(word_and (word m:N word) x)):int = &m * &(bitval p)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC FWD_MASK_AND_WORD THEN ASM_MESON_TAC[] ; ALL_TAC ]) THEN
  ASM_REWRITE_TAC[])
in
let FWD_VAL_WORD_AND_BINARY = prove
 (`!(x:N word) (b:bool) (m:num).
     &(val x):int = &(bitval b)
     ==> &(val(word_and (word m:N word) x)):int =
         &(m MOD 2) * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val (x:N word) = bitval b` ASSUME_TAC THENL
   [ ACCEPT_TAC (EQ_MP (ISPECL [`val (x:N word)`; `bitval b`] INT_OF_NUM_EQ)
       (ASSUME `&(val (x:N word)):int = &(bitval b)`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(x:N word) = word(bitval b)` SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_BITVAL] THEN
     FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  BOOL_CASES_TAC `b:bool` THENL
   [ ASM_REWRITE_TAC[BITVAL_CLAUSES; INT_MUL_RID] THEN
     SUBGOAL_THEN `word_and (word m:N word) (word 1:N word) =
                    word(bitval(bit 0 (word m:N word)))` SUBST1_TAC THENL
      [ MATCH_ACCEPT_TAC (SPEC `word m:N word` (CONJUNCT2 WORD_AND_1_BITVAL)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `bitval(bit 0 (word m:N word)) = m MOD 2` SUBST1_TAC THENL
      [ SUBGOAL_THEN `bit 0 (word m:N word) <=> ODD m` SUBST1_TAC THENL
         [ MATCH_ACCEPT_TAC (SPEC `m:num` BIT_LSB_WORD) ; ALL_TAC ] THEN
        REWRITE_TAC[bitval; MOD_2_CASES; GSYM NOT_EVEN] THEN
        ASM_CASES_TAC `EVEN m` THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `m MOD 2 < 2 EXP dimindex(:N)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `2 EXP 1 <= 2 EXP dimindex(:N)` ASSUME_TAC THENL
         [ REWRITE_TAC[LE_EXP; DIMINDEX_GE_1] THEN ARITH_TAC ; ALL_TAC ] THEN
        SUBGOAL_THEN `m MOD 2 < 2` ASSUME_TAC THENL
         [ REWRITE_TAC[MOD_LT_EQ_LT] THEN ARITH_TAC ; ALL_TAC ] THEN
        ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_SIMP_TAC[VAL_WORD_EQ; INT_MUL_RID] ;
     ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_AND_0; VAL_WORD_0;
                     INT_MUL_RZERO]])
in
let FWD_INT_BINARY_CASES = INT_ARITH
 (`!(x:int). &0 <= x /\ x <= &1 ==> x = &0 \/ x = &1`)
in
(* Generic adjacent-value case rule: an integer in the width-one interval
   [a, b] with b = a + 1 is either a or b.  Proved directly by INT_ARITH; no
   new axiom or trusted rule is introduced. *)
let FWD_INT_ADJACENT_CASES = INT_ARITH
 (`!(a:int) (b:int) (x:int). b = a + &1 ==> a <= x /\ x <= b ==> x = a \/ x = b`)
in
(* T11.127.7: generic limb-wise select and binary-product linearisation. *)
let FWD_BITVAL_INT_EQ_ONE = prove
 (`!b:bool. (&(bitval b):int = &1) <=> b`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let FWD_BITVAL_INT_EQ_ZERO = prove
 (`!b:bool. (&(bitval b):int = &0) <=> ~b`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let FWD_WORD_NE_01 = prove
 (`~((word 0:N word) = word 1)`,
  MESON_TAC[WORD_NE_10])
in
(* Select by boolean [b] over a mask [word_neg(word(bitval b))]. *)
let FWD_SELECT_WORD_BOOL = prove
 (`!(x:N word) (y:N word) (b:bool).
     val(word_or (word_and x (word_neg(word(bitval b))))
                 (word_and y (word_not(word_neg(word(bitval b)))))) =
     if b then val x else val y`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `b:bool` THENL
   [ ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_NEG_1; WORD_NEG_0;
                     WORD_AND_NOT0; WORD_AND_0; WORD_NOT_NOT; WORD_OR_0] ;
     ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_NEG_1; WORD_NEG_0;
                     WORD_AND_NOT0; WORD_AND_0; WORD_NOT_NOT; WORD_OR_0] ])
in
(* Mask [word_sub (word 0) (word(bitval b))] form, with the bit value known. *)
let FWD_SELECT_WORD_GEN = prove
 (`!(x:N word) (y:N word) (b:N word).
     (b = word 0 \/ b = word 1) ==>
     val(word_or (word_and x (word_sub (word 0) b))
                 (word_and y (word_not (word_sub (word 0) b)))) =
     if b = word 1 then val x else val y`,
  REPEAT GEN_TAC THEN DISCH_THEN DISJ_CASES_TAC THENL
   [ ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_OR_0; WORD_AND_0; WORD_AND_NOT0;
                     FWD_WORD_NE_01; WORD_NOT_NOT] ;
     ASM_REWRITE_TAC[WORD_SUB_LZERO; WORD_NEG_1; WORD_NEG_0; WORD_AND_NOT0;
                     WORD_AND_0; WORD_NOT_NOT; WORD_OR_0] ])
in
(* Same select with the word_neg mask spelling; derived from the word_sub
   form by the defining equation word_neg b = word_sub (word 0) b. *)
let FWD_SELECT_WORD_NEG_GEN = prove
 (`!(x:N word) (y:N word) (b:N word).
     (b = word 0 \/ b = word 1) ==>
     val(word_or (word_and x (word_neg b))
                 (word_and y (word_not (word_neg b)))) =
     if b = word 1 then val x else val y`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[GSYM WORD_SUB_LZERO] THEN
  MATCH_MP_TAC FWD_SELECT_WORD_GEN THEN ASM_REWRITE_TAC[])
in
(* Word-level select identity, obtained from the proved val-level select
   lemma by injectivity of val on words. *)
let FWD_SELECT_WORD_EQ = prove
 (`!b (x:N word) (y:N word).
     (b = word 0 \/ b = word 1) ==>
     word_or (word_and x (word_sub (word 0) b))
             (word_and y (word_not (word_sub (word 0) b))) =
     if b = word 1 then x else y`,
  REPEAT GEN_TAC THEN DISCH_THEN DISJ_CASES_TAC THENL
   [ ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_OR_0; WORD_AND_0; WORD_AND_NOT0;
                     FWD_WORD_NE_01; WORD_NOT_NOT] ;
     ASM_REWRITE_TAC[WORD_SUB_LZERO; WORD_NEG_1; WORD_NEG_0; WORD_AND_NOT0;
                     WORD_AND_0; WORD_NOT_NOT; WORD_OR_0] ])
in
(* Limb-wise select lemma, proved once by induction on the limb list:
   selecting every limb by the same binary flag selects the same whole list.
   The statement is word-list level and generic over the limb width. *)
let FWD_LIMB_SELECT_LEMMA = prove
 (`!b:int64. (b = word 0 \/ b = word 1) ==>
   !xs ds:int64 list. LENGTH xs = LENGTH ds ==>
     MAP2 (\x d. word_or (word_and x (word_sub (word 0) b))
                       (word_and d (word_not (word_sub (word 0) b)))) xs ds =
     if b = word 1 then xs else ds`,
  GEN_TAC THEN DISCH_TAC THEN
  LIST_INDUCT_TAC THENL
   [ LIST_INDUCT_TAC THENL
      [ ASM_REWRITE_TAC[MAP2; LENGTH; COND_ID] ;
        ASM_SIMP_TAC[MAP2; LENGTH; SUC_INJ; NOT_SUC; EQ_SYM_EQ] ] ;
     LIST_INDUCT_TAC THENL
      [ ASM_SIMP_TAC[MAP2; LENGTH; SUC_INJ; NOT_SUC; EQ_SYM_EQ] ;
        ASM_SIMP_TAC[MAP2; LENGTH; SUC_INJ; FWD_SELECT_WORD_EQ] THEN
        ASM_CASES_TAC `b:int64 = word 1` THEN ASM_REWRITE_TAC[] ] ])
in
(* Exact binary-product linearisation: z = b*v with binary b and 0<=v<=m. *)
let FWD_BINARY_PRODUCT_ZERO = prove
 (`!v z m:int. &0 <= m /\ &0 <= v /\ v <= m /\ z = &0 * v ==>
     &0 <= z /\ z <= v /\ z <= m * &0 /\ v - m * (&1 - &0) <= z`,
  REPEAT GEN_TAC THEN DISCH_THEN (CONJUNCTS_THEN ASSUME_TAC) THEN
  SUBGOAL_THEN `z:int = &0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[INT_MUL_LZERO] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[INT_MUL_RZERO; INT_SUB_RZERO; INT_MUL_LID] THEN
  ASM_INT_ARITH_TAC)
in
let FWD_BINARY_PRODUCT_ONE = prove
 (`!v z m:int. &0 <= m /\ &0 <= v /\ v <= m /\ z = &1 * v ==>
     &0 <= z /\ z <= v /\ z <= m * &1 /\ v - m * (&1 - &1) <= z`,
  REPEAT GEN_TAC THEN DISCH_THEN (CONJUNCTS_THEN ASSUME_TAC) THEN
  SUBGOAL_THEN `z:int = v` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[INT_MUL_LID] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[INT_MUL_RID; INT_SUB_REFL; INT_SUB_RZERO;
                  INT_MUL_LID] THEN ASM_INT_ARITH_TAC)
in
let FWD_BINARY_PRODUCT_LEMMA = prove
 (`!b v z m:int.
     (b = &0 \/ b = &1) /\ &0 <= m /\ &0 <= v /\ v <= m /\ z = b * v ==>
     &0 <= z /\ z <= v /\ z <= m * b /\ v - m * (&1 - b) <= z`,
  REPEAT GEN_TAC THEN DISCH_THEN (CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_CASES_TAC `b:int = &0` THENL
   [ ASM_REWRITE_TAC[] THEN MATCH_MP_TAC FWD_BINARY_PRODUCT_ZERO THEN
     ASM_REWRITE_TAC[] ;
     SUBGOAL_THEN `b:int = &1` ASSUME_TAC THENL
      [ ASM_MESON_TAC[] ;
        ASM_REWRITE_TAC[] THEN MATCH_MP_TAC FWD_BINARY_PRODUCT_ONE THEN
        ASM_REWRITE_TAC[] ] ])
in
(* T11.138 split conditions as atoms: generic conditional-select and signed
   binary-product lemmas.  The conditional identity keeps `bitval c` as an
   integer 0/1 atom; the signed product lemma bounds `z = b * v` for either
   sign of a bounded difference `v`.  All are pure INT proofs, no new rules. *)
let FWD_BITVAL_INT_CASES = prove
 (`!(b:bool). (&(bitval b):int = &0) \/ (&(bitval b):int = &1)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN
  CONV_TAC INT_REDUCE_CONV)
in
let FWD_INT_VAL_COND = prove
 (`!(c:bool) (x:N word) (y:N word).
     &(val(if c then x else y)):int = if c then &(val x) else &(val y)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  ASM_REWRITE_TAC[COND_CLAUSES; BITVAL_CLAUSES])
in
let FWD_INT_COND_LINEAR = prove
 (`!(c:bool) (a:int) (d:int).
     (if c then a else d):int = d + &(bitval c) * (a - d)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  ASM_REWRITE_TAC[COND_CLAUSES; BITVAL_CLAUSES] THEN
  CONV_TAC INT_RING)
in
let FWD_INT_VAL_COND_SELECT = prove
 (`!(c:bool) (x:N word) (y:N word).
     &(val(if c then x else y)):int =
       &(val y) + &(bitval c) * (&(val x) - &(val y))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[FWD_INT_VAL_COND; FWD_INT_COND_LINEAR])
in
let FWD_INT_DIFF_BOUNDS = prove
 (`!(m:int) (x:int) (y:int).
     &0 <= x /\ x <= m /\ &0 <= y /\ y <= m ==>
     --m <= x - y /\ x - y <= m`,
  REPEAT GEN_TAC THEN DISCH_THEN (CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_INT_ARITH_TAC)
in
let FWD_BINARY_PRODUCT_SIGNED = prove
 (`!(b:int) (v:int) (z:int) (m:int).
     (b = &0 \/ b = &1) /\ --m <= v /\ v <= m /\ z = b * v ==>
     --(m * b) <= z /\ z <= m * b /\
     v - m * (&1 - b) <= z /\ z <= v + m * (&1 - b)`,
  REPEAT GEN_TAC THEN DISCH_THEN (CONJUNCTS_THEN ASSUME_TAC) THEN
  DISJ_CASES_TAC (ASSUME `(b:int) = &0 \/ b = &1`) THENL
   [ SUBST_ALL_TAC (ASSUME `(b:int) = &0`) THEN
     SUBGOAL_THEN `z:int = &0` SUBST_ALL_TAC THENL
      [ ASM_REWRITE_TAC[INT_MUL_LZERO] ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[INT_MUL_LZERO; INT_NEG_0; INT_SUB_REFL;
                     INT_SUB_RZERO; INT_ADD_RID; INT_ADD_LID; INT_MUL_RID] THEN
     ASM_INT_ARITH_TAC ;
     SUBST_ALL_TAC (ASSUME `(b:int) = &1`) THEN
     SUBGOAL_THEN `z:int = v` SUBST_ALL_TAC THENL
      [ ASM_REWRITE_TAC[INT_MUL_LID] ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[INT_MUL_LID; INT_SUB_REFL; INT_SUB_RZERO;
                     INT_ADD_RID] THEN
     ASM_INT_ARITH_TAC ])
in
(* T11.138 implication (big-M) rows for condition bit-valued atoms.  The
   hypotheses are generic: `b` is any 0/1 integer atom, `lo <= x <= hi` are
   certified bounds, `lo <= v <= hi`, and assuming `b = 1` (respectively
   `b = 0`) derives `x = v`.  The two linear inequalities are the convex
   big-M relaxation of that implication: they are tight at the implied
   branch and reduce to the certified bounds at the other branch.  They use
   no target, modulus, literal or atom name; every premise is a hypothesis
   of the returned rule, so premise dependencies are preserved exactly. *)
let FWD_BIG_M_IMPL_ONE = prove
 (`!(b:int) (x:int) (v:int) (lo:int) (hi:int).
     ((b = &0 \/ b = &1) /\
      ((lo <= x /\ x <= hi /\ lo <= v /\ v <= hi) /\
       (b = &1 ==> x = v))) ==>
     (x - v <= (hi - v) * (&1 - b) /\
      v - x <= (v - lo) * (&1 - b))`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (fun th ->
    let hdisj = CONJUNCT1 th in
    let hrest = CONJUNCT2 th in
    let hbounds = CONJUNCT1 hrest in
    let himp = CONJUNCT2 hrest in
    DISJ_CASES_TAC hdisj THENL
     [ ASSUME_TAC hbounds THEN
       ASM_REWRITE_TAC[INT_SUB_RZERO; INT_MUL_RID] THEN
       ASM_INT_ARITH_TAC ;
       let hb = ASSUME `(b:int) = &1` in
       let hxv = MP himp hb in
       ASSUME_TAC hbounds THEN ASSUME_TAC hxv THEN
       ASM_REWRITE_TAC[INT_SUB_REFL; INT_MUL_RZERO] THEN
       CONV_TAC INT_REDUCE_CONV ]))
in
let FWD_BIG_M_IMPL_ZERO = prove
 (`!(b:int) (x:int) (v:int) (lo:int) (hi:int).
     ((b = &0 \/ b = &1) /\
      ((lo <= x /\ x <= hi /\ lo <= v /\ v <= hi) /\
       (b = &0 ==> x = v))) ==>
     (x - v <= (hi - v) * b /\
      v - x <= (v - lo) * b)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (fun th ->
    let hdisj = CONJUNCT1 th in
    let hrest = CONJUNCT2 th in
    let hbounds = CONJUNCT1 hrest in
    let himp = CONJUNCT2 hrest in
    DISJ_CASES_TAC hdisj THENL
     [ ASSUME_TAC (MP himp (ASSUME `(b:int) = &0`)) THEN
       SUBST_ALL_TAC (ASSUME `(b:int) = &0`) THEN
       SUBST_ALL_TAC (ASSUME `(x:int) = v`) THEN
       REWRITE_TAC[INT_SUB_REFL; INT_MUL_RZERO; INT_LE_REFL] ;
       STRIP_ASSUME_TAC hbounds THEN
       SUBST_ALL_TAC (ASSUME `(b:int) = &1`) THEN
       REWRITE_TAC[INT_MUL_RID] THEN
       ASM_INT_ARITH_TAC ]))
in
(* Generic per-goal relevance classification for condition bit-valued atoms.
   A condition atom is classified relative to a goal/residual linear form:
     - `irrelevant`: not in the row-connected component of the goal/residual;
     - `eliminable`: connected, but either fixed by the certified bounds or
       absent (modulo the supplied modulus, when given) from the residual;
     - `dependent`: connected and residual, coupled in some row to another
       connected condition atom;
     - `necessary`: connected and residual and not coupled; the only class the
       range closer may still need to split after implication rows are added.
   Pure syntactic/numeric function over shared atoms; no target or modulus
   literal is inspected and no proof state is modified. *)
let fwd_condition_classify ~modulus ~goal_atoms ~residual ~fixed ~rows cond_atoms =
  let atom_in a ats = List.exists (aconv a) ats in
  let row_atoms (xs,_) =
    List.filter_map (fun (a,k) ->
        if Num.eq_num k fwd_zero then None else Some a) xs in
  let in_residual a =
    let k = bridge_lf_coeff a (fst residual) in
    match modulus with
    | Some p -> not (Num.eq_num (Num.mod_num k p) fwd_zero)
    | None -> not (Num.eq_num k fwd_zero) in
  let seed =
    List.fold_left (fun acc (a,k) ->
        if Num.eq_num k fwd_zero then acc else
          if atom_in a acc then acc else a :: acc)
      (List.fold_left (fun acc a -> if atom_in a acc then acc else a :: acc)
         [] goal_atoms) (fst residual) in
  let closed = ref seed in
  let changed = ref true in
  while !changed do
    changed := false;
    List.iter (fun row ->
        let ats = row_atoms row in
        if List.exists (fun a -> atom_in a !closed) ats then
          List.iter (fun a ->
              if not (atom_in a !closed) then begin
                closed := a :: !closed;
                changed := true
              end) ats) rows
  done;
  let classify b =
    if not (atom_in b !closed) then "irrelevant"
    else if atom_in b fixed then "eliminable"
    else if not (in_residual b) then "eliminable"
    else if List.exists (fun row ->
        let ats = row_atoms row in
        atom_in b ats &&
        List.exists (fun c ->
            not (aconv c b) && atom_in c cond_atoms && atom_in c !closed) ats)
        rows then "dependent"
    else "necessary" in
  List.map (fun b -> (b, classify b)) cond_atoms
in
let fwd_condition_class_counts classes =
  List.fold_left (fun acc (_,c) ->
      let n = try List.assoc c acc with Not_found -> 0 in
      (c, n + 1) :: List.remove_assoc c acc) [] classes
in
(* Build the exact two-value disjunction `target = lit a \/ target = lit(a+1)`
   from the width-one bound theorems, using the proved adjacent case rule.
   This is the offset-binary split rule (z = target - a in {0,1}); the
   branches substitute target = a or target = a + 1. *)
let fwd_cert_adjacent_cases_thm target base lo_th hi_th =
  let a_tm = bridge_int_lit base in
  let b_tm = bridge_int_lit (Num.add_num base fwd_one) in
  let step = prove(
    mk_eq(b_tm, mk_binop bridge_int_add_tm a_tm (bridge_int_lit fwd_one)),
    CONV_TAC INT_REDUCE_CONV) in
  let lem = ISPECL [a_tm; b_tm; target] FWD_INT_ADJACENT_CASES in
  MP (MP lem step) (CONJ lo_th hi_th)
in
(* Combine `~(target = pin)' with the binary bounds `0 <= target <= 1'   *)
(* to obtain `target = 1 - pin' using the derived binary case rule above.  *)
(* Returns `None' for a non-binary value request.                          *)
let fwd_cert_force_value_from_contradiction target v lo_th hi_th not_eq_th =
  if not (Num.eq_num v fwd_zero || Num.eq_num v fwd_one) then None else
  let disj = MP (SPEC target FWD_INT_BINARY_CASES) (CONJ lo_th hi_th) in
  let goal = mk_eq(target, bridge_int_lit v) in
  let pin = Num.sub_num fwd_one v in
  let pin_eq_tm = mk_eq(target, bridge_int_lit pin) in
  let h_pin = ASSUME pin_eq_tm in
  let f_pin = MP (NOT_ELIM not_eq_th) h_pin in
  let h_other = CONTR goal f_pin in
  let h_this = ASSUME goal in
  let l_tm = mk_eq(target, bridge_int_lit fwd_zero) in
  let r_tm = mk_eq(target, bridge_int_lit fwd_one) in
  let h_l = if aconv l_tm goal then h_this else h_other in
  let h_r = if aconv r_tm goal then h_this else h_other in
  Some (DISJ_CASES disj h_l h_r)
in
let fwd_split_limit = 4
in
let fwd_quotient_signed pnum (xs,c) =
  let div_chk k =
    let q = Num.quo_num k pnum in
    if not (Num.eq_num (Num.mod_num k pnum) fwd_zero) ||
       not (Num.eq_num (Num.mult_num q pnum) k) then
      failwith (Printf.sprintf
        "FWD_REAL: residual is not a multiple of the modulus (coeff %s mod %s)"
        (Num.string_of_num k) (Num.string_of_num (Num.mod_num k pnum)));
    q in
  let xq = List.filter_map (fun (a,k) ->
      let q = try div_chk k with Failure s ->
        failwith (Printf.sprintf "%s atom %s" s (string_of_term a)) in
      if Num.eq_num q fwd_zero then None else Some(a,q)) xs in
  let cq = try div_chk c with Failure s ->
    let sample = match xs with
      | [] -> "none"
      | (a,k)::_ -> string_of_term a ^ " = " ^ Num.string_of_num k in
    failwith (Printf.sprintf "%s constant; atoms=%d first=%s"
      s (List.length xs) sample) in
  (xq, cq)
in
let fwd_split_plan limit bad_atoms =
  let is_bit tm =
    match tm with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_), _)) -> true
    | _ -> false in
  let bits = List.filter is_bit bad_atoms in
  if List.length bits > limit then ("refuse", [], List.length bits)
  else if bits = [] then ("none", [], 0)
  else ("split", bits, List.length bits)
in
(* A split candidate is any atom whose certified exact bounds have width one:
   binary 0..1 or an adjacent offset-binary range [a, a+1].  The helper is
   purely structural over numeric bounds and their bound theorems; it
   inspects no atom name, target or modulus. *)
let fwd_cert_split_info lo_opt hi_opt =
  match lo_opt, hi_opt with
  | Some(lv,lo_th), Some(hv,hi_th) ->
      (match fwd_cert_adjacent_base lv hv with
       | Some base -> Some(base, lo_th, hi_th)
       | None -> None)
  | _ -> None
in
let fwd_split_candidates limit bad_atoms find_info =
  let cands = List.filter (fun a -> find_info a <> None) bad_atoms in
  (cands, List.length cands > limit)
in
let fwd_is_word_const_tm t =
  match t with
  | Comb(Const("word",_), n) -> (try ignore(dest_numeral n); true with _ -> false)
  | _ -> false
in
let fwd_word_op_shape w =
  match w with
  | Comb(Const("word_not",_), _) -> "not"
  | Comb(Comb(Const("word_and",_), a), b) ->
      if fwd_is_word_const_tm a then "and_const_left"
      else if fwd_is_word_const_tm b then "and_const_right"
      else "and_symbolic"
  | Comb(Comb(Const("word_xor",_), a), b) ->
      (match a with
       | Comb(Comb(Const("word_and",_), m), x) when aconv x b -> "xor_and_self"
       | _ -> if fwd_is_word_const_tm a || fwd_is_word_const_tm b
              then "xor_const" else "xor_symbolic")
  | Comb(Comb(Const("word_shl",_), _), _) -> "shl"
  | Comb(Comb(Const("word_ushr",_), _), _) -> "ushr"
  | Comb(Comb(Const("word_subword",_), _), _) -> "subword"
  | _ -> "other"
in
(* ------------------------------------------------------------------------- *)
(* T11.134.14 stage B: bounded generic binary-atom row elimination.          *)
(*                                                                           *)
(* Offline on the committed branch-53 dump, exact left-nullspace            *)
(* combinations of the current rows that vanish on the residual binary      *)
(* columns, added back to the row system, change the unit-elimination        *)
(* representative and drop the residual binary bitval count to zero.  This   *)
(* step computes those combinations over exact rationals (Num), scales each    *)
(* to a primitive integer row, replays the integer multipliers through       *)
(* kernel equations, and returns the derived rows.  No target, modulus,      *)
(* literal or atom name is inspected; every dimension is capped and any      *)
(* cap or verification failure refuses by returning no rows.                 *)
(* The deterministic basis is scanned in order with proportional/duplicate   *)
(* filtering before admission, so a raw basis larger than the remaining      *)
(* bounded budget yields the genuinely new primitive rows up to that budget  *)
(* (or cap_added with no rows when the budget admits none).                  *)
(* ------------------------------------------------------------------------- *)

let fwd_elim_max_columns = 24
in
let fwd_elim_max_rows = 128
in
let fwd_elim_max_added = 64
in
let fwd_elim_max_total_rows = 4096
in
let fwd_elim_max_rounds = 6
in
let FWD_ELIM_MUL_CANCEL = prove
 (`!k x y:int. ~(k = &0) /\ k * x = k * y ==> x = y`,
  REPEAT GEN_TAC THEN REWRITE_TAC[INT_EQ_MUL_LCANCEL] THEN MESON_TAC[])
in
let fwd_elim_lf_zero (xs,c) = xs = [] && Num.eq_num c fwd_zero
in
let fwd_elim_row_form th =
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:int` then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None
in
let fwd_elim_form_eq f1 f2 =
  let ((xs1,c1),(xs2,c2)) = (f1,f2) in
  Num.eq_num c1 c2 &&
  List.length xs1 = List.length xs2 &&
  List.for_all (fun (a,k) ->
      Num.eq_num (bridge_lf_coeff a xs2) k) xs1 &&
  List.for_all (fun (a,k) ->
      Num.eq_num (bridge_lf_coeff a xs1) k) xs2
in
let fwd_elim_forms_proportional f1 f2 =
  let ((xs1,c1),(xs2,c2)) = (f1,f2) in
  let nz xs = List.filter (fun (_,k) -> not (Num.eq_num k fwd_zero)) xs in
  let xs1 = nz xs1 and xs2 = nz xs2 in
  if xs1 = [] && xs2 = [] then
    (Num.eq_num c1 fwd_zero && Num.eq_num c2 fwd_zero) ||
    (not (Num.eq_num c1 fwd_zero) && not (Num.eq_num c2 fwd_zero))
  else if xs1 = [] || xs2 = [] then false
  else
    let (a,k1) = List.hd xs1 in
    let k2 = bridge_lf_coeff a xs2 in
    if Num.eq_num k2 fwd_zero then false
    else begin
      let ratio = Num.div_num k1 k2 in
      Num.eq_num c1 (Num.mult_num ratio c2) &&
      List.for_all (fun (a,k) ->
          Num.eq_num k (Num.mult_num ratio (bridge_lf_coeff a xs2))) xs1 &&
      List.for_all (fun (a,k) ->
          Num.eq_num (Num.mult_num ratio k) (bridge_lf_coeff a xs1)) xs2
    end
in
let fwd_elim_rref matrix nvars =
  let m = Array.length matrix in
  let a = Array.init m (fun i -> Array.copy matrix.(i)) in
  let pivots = ref [] in
  let pr = ref 0 in
  for col = 0 to nvars - 1 do
    if !pr < m then begin
      let found = ref (-1) in
      for i = !pr to m - 1 do
        if !found < 0 && not (Num.eq_num a.(i).(col) fwd_zero) then
          found := i
      done;
      if !found >= 0 then begin
        let r = !found in
        if r <> !pr then begin
          let tmp = a.(r) in
          a.(r) <- a.(!pr);
          a.(!pr) <- tmp
        end;
        let piv = a.(!pr).(col) in
        if not (Num.eq_num piv fwd_one) then
          for j = 0 to nvars - 1 do
            a.(!pr).(j) <- Num.div_num a.(!pr).(j) piv
          done;
        for i = 0 to m - 1 do
          if i <> !pr then begin
            let fac = a.(i).(col) in
            if not (Num.eq_num fac fwd_zero) then
              for j = 0 to nvars - 1 do
                a.(i).(j) <- Num.sub_num a.(i).(j)
                  (Num.mult_num fac a.(!pr).(j))
              done
          end
        done;
        pivots := (col, !pr) :: !pivots;
        incr pr
      end
    end
  done;
  (a, List.rev !pivots)
in
let fwd_elim_nullspace matrix nvars =
  let (a, pivots) = fwd_elim_rref matrix nvars in
  let pcols = List.map fst pivots in
  let basis = ref [] in
  for f = 0 to nvars - 1 do
    if not (List.mem f pcols) then begin
      let v = Array.make nvars fwd_zero in
      v.(f) <- fwd_one;
      List.iter (fun (col,row) ->
          v.(col) <- Num.minus_num a.(row).(f)) pivots;
      basis := Array.to_list v :: !basis
    end
  done;
  (List.rev !basis, List.length pivots)
in
let fwd_elim_lcm_num a b =
  if Num.eq_num a fwd_zero || Num.eq_num b fwd_zero then fwd_zero
  else Num.div_num (Num.mult_num a b) (gcd_num a b)
in
let fwd_elim_primitive vec =
  let lcm = List.fold_left (fun acc v ->
      let (_,d) = numdom v in
      let d = Num.abs_num d in
      if Num.eq_num d fwd_zero then acc else fwd_elim_lcm_num acc d)
      fwd_one vec in
  let ints = List.map (fun v ->
      let (n,d) = numdom v in
      let d = Num.abs_num d in
      if Num.eq_num n fwd_zero then fwd_zero
      else begin
        let q = Num.div_num lcm d in
        if not (Num.is_integer_num q) then
          failwith "FWD_ELIM: non-integer lcm quotient";
        let k = Num.mult_num n q in
        if not (Num.is_integer_num k) then
          failwith "FWD_ELIM: non-integer scaled entry";
        k
      end) vec in
  let g = List.fold_left (fun acc k ->
      if Num.eq_num k fwd_zero then acc
      else let ak = Num.abs_num k in
        if Num.eq_num acc fwd_zero then ak else gcd_num acc ak)
      fwd_zero ints in
  let g = if Num.eq_num g fwd_zero then fwd_one else g in
  let ints = List.map (fun k -> Num.div_num k g) ints in
  match List.find_opt (fun k -> not (Num.eq_num k fwd_zero)) ints with
  | Some first when Num.lt_num first fwd_zero ->
      List.map (fun k -> Num.minus_num k) ints
  | _ -> ints
in
let fwd_elim_combine_theorems rows weights =
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k fwd_zero then None else
      let th = fst (List.nth rows i) in
      if Num.lt_num k fwd_zero then
        Some (fwd_eq_scale (SYM th) (Num.minus_num k))
      else Some (fwd_eq_scale th k)) weights in
  match pieces with
  | [] -> failwith "FWD_ELIM: empty linear combination"
  | p0 :: ps -> List.fold_left (fun acc p -> fwd_eq_add acc p) p0 ps
in
(* Content-addressed memo for linear-combination implications.  The cached
   object is a hypothesis-free implication over the used equation
   conclusions; every reuse re-applies it by modus ponens to the current
   premise theorems, so premise dependencies are never imported across
   contexts.  Exact term and multiplier equality is required before reuse. *)
let fwd_combine_cache_max = 512
in
let fwd_combine_cache :
    (int, ((term list * Num.num list) * thm) list) Hashtbl.t =
  Hashtbl.create 64
in
let fwd_combine_cache_size = ref 0
in
let fwd_combine_cache_reset () =
  Hashtbl.clear fwd_combine_cache;
  fwd_combine_cache_size := 0
in
let fwd_combine_mp_chain imp terms ths =
  let rec go t ts hs =
    match ts, hs with
    | [], [] -> Some t
    | tm :: ts', th :: hs' ->
        if aconv (concl th) tm then
          (try go (MP t th) ts' hs' with _ -> None)
        else None
    | _ -> None in
  go imp terms ths
in
let fwd_elim_combine_cached rows weights =
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k fwd_zero then None else
      let (th, form) = List.nth rows i in
      Some (th, form, k)) weights in
  match pieces with
  | [] -> failwith "FWD_ELIM: empty linear combination"
  | _ ->
      let keys = List.map (fun (th,_,_) -> concl th) pieces in
      let wts = List.map (fun (_,_,k) -> k) pieces in
      let uniq =
        List.fold_left (fun acc tm ->
            if List.exists (aconv tm) acc then acc else acc @ [tm]) [] keys in
      let h = Hashtbl.hash_param 12 160 (keys, wts) in
      let hit =
        match Hashtbl.find_opt fwd_combine_cache h with
        | None -> None
        | Some entries ->
            List.find_opt (fun ((ks, ws), imp) ->
                hyp imp = [] &&
                List.length ks = List.length keys &&
                List.length ws = List.length wts &&
                List.for_all2 (fun a b -> a == b || aconv a b) ks keys &&
                List.for_all2 Num.eq_num ws wts) entries in
      let build () =
        let assumed_rows =
          List.map (fun (th, form, _) -> (ASSUME (concl th), form)) pieces in
        let assumed_weights = List.mapi (fun j (_,_,k) -> (j, k)) pieces in
        let comb =
          fwd_elim_combine_theorems assumed_rows assumed_weights in
        let imp = List.fold_right (fun tm t -> DISCH tm t) uniq comb in
        if hyp imp <> [] then
          failwith "FWD_ELIM: memo implication is not closed";
        imp in
      let (imp, from_cache) =
        match hit with
        | Some ((_, _), imp) -> (imp, true)
        | None -> (build (), false) in
      let ths = List.map (fun (th,_,_) -> th) pieces in
      let uniq_ths =
        List.map (fun tm ->
            try List.find (fun th -> aconv (concl th) tm) ths
            with Not_found -> failwith "FWD_ELIM: missing premise") uniq in
      match fwd_combine_mp_chain imp uniq uniq_ths with
      | Some th ->
          if from_cache then fwd_stat_add "combine_cache_hit" 1
          else begin
            fwd_stat_add "combine_cache_miss" 1;
            if !fwd_combine_cache_size >= fwd_combine_cache_max then
              fwd_combine_cache_reset ();
            let entries =
              match Hashtbl.find_opt fwd_combine_cache h with
              | Some e -> e | None -> [] in
            Hashtbl.replace fwd_combine_cache h (((keys, wts), imp) :: entries);
            incr fwd_combine_cache_size
          end;
          th
      | None -> fwd_elim_combine_theorems rows weights
in
let fwd_elim_trans label th1 th2 =
  if not (aconv (rand (concl th1)) (lhand (concl th2))) then
    failwith ("FWD_ELIM_TRANS_" ^ label)
  else TRANS th1 th2
in
let fwd_elim_normalize_row th =
  let form = match fwd_elim_row_form th with
    | Some f -> f
    | None -> failwith "FWD_ELIM: combined theorem is not a linear int equation" in
  if fwd_elim_lf_zero form then None else begin
    let (xs,c) = form in
    let lcm = List.fold_left (fun acc k ->
        let (_,d) = numdom k in
        let d = Num.abs_num d in
        if Num.eq_num d fwd_zero then acc else fwd_elim_lcm_num acc d)
        fwd_one (c :: List.map snd xs) in
    let scaled_terms = List.map (fun (a,k) ->
        (a, Num.mult_num lcm k)) xs in
    let scaled_const = Num.mult_num lcm c in
    let g = List.fold_left (fun acc (_,k) ->
        if Num.eq_num k fwd_zero then acc
        else let ak = Num.abs_num k in
          if Num.eq_num acc fwd_zero then ak else gcd_num acc ak)
        fwd_zero scaled_terms in
    let g = if Num.eq_num g fwd_zero then Num.abs_num scaled_const else g in
    if Num.eq_num g fwd_zero then None else begin
      let prim_terms = List.filter (fun (_,k) -> not (Num.eq_num k fwd_zero))
          (List.map (fun (a,k) -> (a, Num.div_num k g)) scaled_terms) in
      let prim_const = Num.div_num scaled_const g in
      if prim_terms = [] then None else begin
        let prim_form = (prim_terms, prim_const) in
        let l = lhand (concl th) and r = rand (concl th) in
        let sub_tm = `(-):int->int->int` in
        let l' = bridge_lf_term (prim_terms, fwd_zero) in
        let r' = bridge_int_lit (Num.minus_num prim_const) in
        let l_int = bridge_int_lit lcm and g_int = bridge_int_lit g in
        let lhs = mk_binop sub_tm l r and rhs = mk_binop sub_tm l' r' in
        let id_tm = mk_eq(mk_binop bridge_int_mul_tm l_int lhs,
                          mk_binop bridge_int_mul_tm g_int rhs) in
        let id_th = fwd_prove_int_ring id_tm in
        let h_diff0 = EQ_MP (SYM (ISPECL [l; r] INT_SUB_0)) th in
        let h_Ldiff = AP_TERM (mk_comb(bridge_int_mul_tm, l_int)) h_diff0 in
        let h_prod0 = fwd_elim_trans "id" (SYM id_th) h_Ldiff in
        let h_Lzero = ISPEC l_int INT_MUL_RZERO in
        let h_prod_zero = fwd_elim_trans "lzero" h_prod0 h_Lzero in
        let h_zero_mul = ISPEC g_int INT_MUL_RZERO in
        let h_prod_eq = fwd_elim_trans "zero" h_prod_zero (SYM h_zero_mul) in
        let g_nonzero =
          prove(mk_neg(mk_eq(g_int, bridge_int_lit fwd_zero)),
                CONV_TAC INT_REDUCE_CONV) in
        let cancel = SPECL [g_int; rhs; bridge_int_lit fwd_zero]
            FWD_ELIM_MUL_CANCEL in
        let h_diff_zero = MP cancel (CONJ g_nonzero h_prod_eq) in
        let h_eq = EQ_MP (ISPECL [l'; r'] INT_SUB_0) h_diff_zero in
        Some (h_eq, prim_form)
      end
    end
  end
in
let fwd_eliminate_binary_rows_raw ?(max_columns = fwd_elim_max_columns)
    ?(max_rows = fwd_elim_max_rows) ?(max_added = fwd_elim_max_added)
    ?(max_total_rows = fwd_elim_max_total_rows) rows target_atoms =
  let nt = List.length target_atoms in
  let nr = List.length rows in
  if nt = 0 then ("none", [])
  else if nt > max_columns then ("cap_columns", [])
  else if nr > max_total_rows then ("cap_total_rows", [])
  else begin
    let relevant =
      List.filter_map (fun (i, ((_, (xs,_)) as row)) ->
          if List.exists (fun a ->
              not (Num.eq_num (bridge_lf_coeff a xs) fwd_zero)) target_atoms
          then Some (i, row) else None)
        (List.mapi (fun i row -> (i,row)) rows) in
    let mrel = List.length relevant in
    if mrel = 0 then ("none", [])
    else if mrel > max_rows then ("cap_rows", [])
    else begin
      let matrix = Array.of_list (List.map (fun a ->
          Array.of_list (List.map (fun (_, (_, (xs,_))) ->
              bridge_lf_coeff a xs) relevant)) target_atoms) in
      let (basis, rank_unused) = fwd_elim_nullspace matrix mrel in
      ignore rank_unused;
      let basis = List.map fwd_elim_primitive basis in
      let basis = List.filter (fun v ->
          List.exists (fun k -> not (Num.eq_num k fwd_zero)) v) basis in
      if basis = [] then ("none", [])
      else begin
        let existing_forms = List.map snd rows in
        let existing_keys = ref [] in
        let added = ref [] in
        let failure = ref None in
        let truncated = ref false in
        List.iter (fun vec ->
            if !failure = None && not !truncated then begin
              if List.length !added >= max_added then truncated := true
              else begin
              try
                let weights = List.filter (fun (_,k) ->
                    not (Num.eq_num k fwd_zero))
                    (List.mapi (fun k mult ->
                         let (i,_) = List.nth relevant k in
                         (i, mult)) vec) in
                let combined_th = fwd_elim_combine_cached rows weights in
                match fwd_elim_row_form combined_th with
                | None -> failure := Some "row_form"
                | Some combined_form ->
                    let cols_zero = List.for_all (fun a ->
                        Num.eq_num (bridge_lf_coeff a (fst combined_form))
                          fwd_zero) target_atoms in
                    if not cols_zero then
                      failure := Some "columns_not_zero"
                    else
                      (match fwd_elim_normalize_row combined_th with
                       | None -> ()
                       | Some (norm_th, norm_form) ->
                           let dup =
                             List.exists (fun f ->
                                 fwd_elim_forms_proportional f norm_form)
                               (existing_forms @ !existing_keys) in
                           if not dup then begin
                             existing_keys := norm_form :: !existing_keys;
                             added := !added @ [(norm_th, norm_form)];
                             if List.length !added >= max_added then
                               truncated := true
                           end)
              with Failure _ -> failure := Some "kernel_replay"
                 | _ -> failure := Some "kernel_replay"
              end
            end) basis;
        match !failure with
        | Some why -> ("refused_" ^ why, [])
        | None ->
            if !added = [] then
              (if !truncated then ("cap_added", []) else ("none", []))
            else ("added", !added)
      end
    end
  end
in
let fwd_eliminate_binary_rows ?(max_columns = fwd_elim_max_columns)
    ?(max_rows = fwd_elim_max_rows) ?(max_added = fwd_elim_max_added)
    ?(max_total_rows = fwd_elim_max_total_rows) rows target_atoms =
  let t0 = Sys.time () in
  let (status, added) =
    fwd_eliminate_binary_rows_raw ~max_columns ~max_rows ~max_added
      ~max_total_rows rows target_atoms in
  fwd_stat_call "eliminate_binary" (Sys.time () -. t0) (List.length added);
  (status, added)
in
(* Structural detection of one-hot binary select pairs and target ordering:
   carries first, select flags last.  No atom names or literals inspected. *)
let fwd_elim_term_is_bitval t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
  | _ -> false
in
let fwd_elim_one_hot_row ((xs,c):(term * Num.num) list * Num.num) =
  match xs with
  | [(a,ka);(b,kb)] when not (aconv a b) &&
                         fwd_elim_term_is_bitval a &&
                         fwd_elim_term_is_bitval b &&
                         Num.eq_num (Num.abs_num ka) fwd_one &&
                         Num.eq_num ka kb &&
                         Num.eq_num c (Num.minus_num ka) -> Some [a;b]
  | _ -> None
in
let fwd_elim_pair_atoms rows =
  List.fold_left (fun acc (_, form) ->
      match fwd_elim_one_hot_row form with
      | Some atoms ->
          List.fold_left (fun acc a ->
              if List.exists (aconv a) acc then acc else acc @ [a]) acc atoms
      | None -> acc) [] rows
in
let fwd_elim_target_order bad_atoms select_atoms =
  let add_unique acc a =
    if List.exists (aconv a) acc then acc else acc @ [a] in
  let carries =
    List.fold_left (fun acc a ->
        if List.exists (aconv a) select_atoms then acc
        else add_unique acc a) [] bad_atoms in
  List.fold_left add_unique carries select_atoms
in
(* Offset-binary target detection from certified bounds: any integer atom
   certified in a width-one interval [a, a+1] is represented as a + b with
   b in {0,1}; it enters the same general binary elimination as a 0..1
   column, and is split only if its coefficient does not cancel.  Purely
   numeric: no atom name, target, modulus or literal is inspected. *)
let fwd_elim_two_value_bounds lo_opt hi_opt =
  match lo_opt, hi_opt with
  | Some(lv,_), Some(hv,_) -> fwd_cert_adjacent_base lv hv <> None
  | _ -> false
in
let fwd_elim_offset_base lo_opt hi_opt =
  match lo_opt, hi_opt with
  | Some(lv,_), Some(hv,_) -> fwd_cert_adjacent_base lv hv
  | _ -> None
in
(* Exact power-of-two test for a non-unit split base (structural, numeric). *)
let fwd_elim_is_pow2_gt1 k =
  let two = Num.num_of_int 2 in
  let k = Num.abs_num k in
  if not (Num.is_integer_num k) || Num.lt_num k two then false else
  let rec go n =
    if Num.eq_num n two then true
    else if not (Num.eq_num (Num.mod_num n two) fwd_zero) then false
    else go (Num.quo_num n two) in
  go k
in
(* Quotient/remainder columns from linear defining rows.  A row with zero
   constant, at least two non-bitval terms and a non-bitval coefficient whose
   magnitude is a power of two greater than one is a structural
   `sum = 2^k * q + r' (or low-half split) defining row; every non-bitval
   column in such a row is eligible for the same row elimination as the
   binary columns.  No names, targets or concrete bases are inspected. *)
let fwd_elim_qr_column_atoms rows =
  let add acc a =
    if fwd_elim_term_is_bitval a || List.exists (aconv a) acc then acc
    else acc @ [a] in
  List.fold_left (fun acc (_, (xs, c)) ->
      if not (Num.eq_num c fwd_zero) then acc else
      let nz = List.filter (fun (_, k) ->
          not (Num.eq_num k fwd_zero)) xs in
      let has_bitval = List.exists (fun (a, _) ->
          fwd_elim_term_is_bitval a) nz in
      let has_scaled = List.exists (fun (a, k) ->
          not (fwd_elim_term_is_bitval a) &&
          fwd_elim_is_pow2_gt1 k) nz in
      if List.length nz < 2 || has_bitval || not has_scaled then acc
      else List.fold_left (fun acc (a, _) -> add acc a) acc nz)
    [] rows
in
let fwd_elim_binary_targets tbl bad_atoms =
  let two_value a =
    let rec find = function
      | [] -> false
      | (b, (lo_opt, hi_opt)) :: rest ->
          if aconv a b then fwd_elim_two_value_bounds lo_opt hi_opt
          else find rest in
    find tbl in
  List.filter (fun a ->
      fwd_elim_term_is_bitval a || two_value a) bad_atoms
in
let fwd_elim_qr_targets rows bad_atoms =
  let cols = fwd_elim_qr_column_atoms rows in
  List.filter (fun a -> List.exists (aconv a) cols) bad_atoms
in
let fwd_elim_mask_exponent n bits =
  let rec go k =
    if k > bits then None
    else
      let two_k =
        Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num n (Num.sub_num two_k fwd_one) then Some k
      else go (k + 1) in
  go 1
in
(* Bounded diagnostic dump formatting helpers (T11.135.1).  These only
   render already-computed terms and exact rationals for the text dump; no
   proof state or rule is affected. *)
let fwd_dump_flat s =
  String.map (fun c -> if c = '\n' || c = '\r' then ' ' else c) s
in
let fwd_dump_num n =
  let (a, b) = numdom n in
  let sa = Num.string_of_num a in
  if Num.eq_num b fwd_one then sa
  else sa ^ "/" ^ Num.string_of_num b
in
(* T11.137.6/.8: bounded branch case assumptions active at the current
   solver depth, recorded as (atom, numeric value) pairs.  Rendered into a
   dump as deterministic `case <id> <value>` lines plus header tokens
   `case=root|branch` and `case_conditions=<n>`.  Diagnostic only. *)
let fwd_dump_max_case_atoms = 64
in
let fwd_dump_case_atoms : (term * string) list ref = ref []
in
let fwd_dump_case_atoms_of_extra extra =
  let rec go acc n = function
    | [] -> List.rev acc
    | (_, th) :: rest ->
        if n >= fwd_dump_max_case_atoms then List.rev acc
        else
          (try
             let (a, rhs) = dest_eq (concl th) in
             match fwd_cert_int_lit_value rhs with
             | Some v -> go ((a, fwd_dump_num v) :: acc) (n + 1) rest
             | None -> go acc n rest
           with _ -> go acc n rest) in
  go [] 0 extra
in
(* ------------------------------------------------------------------------- *)
(* T11.135.1 bounded, env-gated refusal-state dump (diagnostic only).         *)
(*                                                                           *)
(* When TEKMERION_FWD_DUMP names a usable file, a FWD_SPLIT_LIMIT refusal     *)
(* writes the current branch state in the branch-dump text format parsed by   *)
(* receipts_dfs.rs / branch_explain.rs.  The writer is bounded in bytes,      *)
(* atoms and rows, never changes proof state, and swallows every error when   *)
(* the variable is unset or the destination cannot be written.                *)
(* ------------------------------------------------------------------------- *)

let fwd_dump_contains s sub =
  let n = String.length s and m = String.length sub in
  let rec go i =
    if i + m > n then false
    else if String.sub s i m = sub then true
    else go (i + 1) in
  m = 0 || go 0
in
let fwd_dump_ends_with s suf =
  let n = String.length s and m = String.length suf in
  n >= m && String.sub s (n - m) m = suf
in
let fwd_dump_path_ok path =
  path <> "" &&
  not (fwd_dump_ends_with path ".py" || fwd_dump_ends_with path ".ml") &&
  not (fwd_dump_contains path "ml_files" ||
       fwd_dump_contains path "toplevel-thms" ||
       (fwd_dump_contains path "s2n-bignum" && fwd_dump_contains path "proofs") ||
       fwd_dump_contains path "research/axis-a/observations" ||
       fwd_dump_contains path "research/sealed" ||
       fwd_dump_contains path "proof-consultations.jsonl" ||
       fwd_dump_contains path "answer.fed" ||
       fwd_dump_contains path "answer.txt")
in
(* Refusal dumps are written by default to a safe workdir-local ignored
   path; TEKMERION_FWD_DUMP overrides it when nonempty.  The choice is a
   small pure step so the selftest can exercise both branches. *)
let fwd_dump_default_path = ".bench/fwd_refusal_dump.txt"
in
let fwd_dump_resolve env_opt =
  match env_opt with
  | Some p when p <> "" -> p
  | _ -> fwd_dump_default_path
in
let fwd_dump_select_path () =
  try fwd_dump_resolve (Sys.getenv_opt "TEKMERION_FWD_DUMP")
  with _ -> fwd_dump_default_path
in
(* Generic root-state dump selection (T11.137.2).  It is opt-in via     *)
(* TEKMERION_FWD_ROOT_DUMP; an empty or unset variable writes nothing.   *)
(* TEKMERION_FWD_ROOT_DUMP_ONLY=1 stops the proof fail-closed right after *)
(* the pre-first-split root dump, so a root-dump run does not build the  *)
(* whole branch tree.  No target, modulus or atom name is inspected.    *)
let fwd_root_dump_resolve env_opt =
  match env_opt with
  | Some p when p <> "" -> p
  | _ -> ""
in
let fwd_root_dump_select_path () =
  try fwd_root_dump_resolve (Sys.getenv_opt "TEKMERION_FWD_ROOT_DUMP")
  with _ -> ""
in
let fwd_root_dump_only () =
  try Sys.getenv_opt "TEKMERION_FWD_ROOT_DUMP_ONLY" = Some "1"
  with _ -> false
in
let fwd_dump_max_bytes = 6 * 1024 * 1024
in
let fwd_dump_max_atoms = 4096
in
let fwd_dump_max_rows = 4096
in
let fwd_dump_max_terms = 1024
in
let fwd_dump_max_expr = 4096
in
let fwd_dump_atom_text t =
  let s = fwd_dump_flat (string_of_term t) in
  if String.length s <= fwd_dump_max_expr then s
  else String.sub s 0 fwd_dump_max_expr ^ " ..."
in
(* Hook filled in after the fwd_wc_* cap table is defined; dumps print any
   recorded caps as an extra line (parsers ignore unknown lines). *)
let fwd_wc_cap_line : (unit -> string) ref = ref (fun () -> "")
in
let fwd_dump_render ~atoms ~rows ~bounds ~bad ~split ~forced ~residual ~tag =
  let cap = fwd_dump_max_bytes in
  let body_budget = max 1024 (cap - 2048) in
  let lines_rev = ref [] in
  let used = ref 0 in
  let push s =
    let len = String.length s in
    if !used + len + 1 <= body_budget then begin
      lines_rev := s :: !lines_rev;
      used := !used + len + 1;
      true
    end else false in
  let seen = Hashtbl.create 512 in
  let candidates_rev = ref [] in
  let ncand = ref 0 in
  let add_candidate t =
    if !ncand < fwd_dump_max_atoms then begin
      let s = fwd_dump_atom_text t in
      if not (Hashtbl.mem seen s) then begin
        Hashtbl.add seen s ();
        candidates_rev := (s, t) :: !candidates_rev;
        incr ncand
      end
    end in
  List.iter add_candidate atoms;
  List.iter add_candidate bad;
  List.iter add_candidate split;
  List.iter (fun (a, _) -> add_candidate a) forced;
  List.iter (fun (a, _) -> add_candidate a) (fst residual);
  List.iter (fun (xs, _) ->
      if List.length xs <= fwd_dump_max_terms then
        List.iter (fun (a, _) -> add_candidate a) xs) rows;
  List.iter (fun (a, _, _) -> add_candidate a) bounds;
  List.iter (fun (a, _) -> add_candidate a) !fwd_dump_case_atoms;
  let candidates = List.rev !candidates_rev in
  let id_of = Hashtbl.create 512 in
  let emitted_atoms_rev = ref [] in
  let n_atoms = ref 0 in
  let atoms_full = ref false in
  List.iter (fun (s, t) ->
      if not !atoms_full then begin
        let line = Printf.sprintf "atom %d %s" !n_atoms s in
        if push line then begin
          Hashtbl.add id_of s !n_atoms;
          emitted_atoms_rev := (s, t) :: !emitted_atoms_rev;
          incr n_atoms
        end else atoms_full := true
      end) candidates;
  let emitted_atoms = List.rev !emitted_atoms_rev in
  let id_lookup t =
    let s = fwd_dump_atom_text t in
    Hashtbl.find_opt id_of s in
  let render_terms xs =
    let terms = List.filter (fun (_, k) -> not (Num.eq_num k fwd_zero)) xs in
    if List.length terms > fwd_dump_max_terms then None
    else begin
      let rec go acc = function
        | [] -> Some (List.rev acc)
        | (a, k) :: rest ->
            (match id_lookup a with
             | None -> None
             | Some id ->
                 let piece = Printf.sprintf "%d:%s" id (fwd_dump_num k) in
                 go (piece :: acc) rest) in
      go [] terms
    end in
  let n_rows = ref 0 in
  let rows_truncated = ref false in
  List.iter (fun (xs, c) ->
      if !n_rows < fwd_dump_max_rows && not !rows_truncated then begin
        match render_terms xs with
        | None -> ()
        | Some pieces ->
            let line = Printf.sprintf "row %d c=%s%s" !n_rows
                (fwd_dump_num c)
                (if pieces = [] then "" else " " ^ String.concat " " pieces) in
            if push line then incr n_rows else rows_truncated := true
      end) rows;
  let b_tbl = Hashtbl.create 512 in
  List.iter (fun (a, lo, hi) ->
      Hashtbl.replace b_tbl (fwd_dump_atom_text a) (lo, hi)) bounds;
  let n_bounds = ref 0 in
  let bounds_truncated = ref false in
  List.iteri (fun id (s, _) ->
      if not !bounds_truncated then begin
        List.iter (fun side ->
            if not !bounds_truncated then
              let line_opt = match Hashtbl.find_opt b_tbl s with
                | None -> None
                | Some (lo, hi) ->
                    let v = if side = 0 then lo else hi in
                    (match v with
                     | None -> None
                     | Some v ->
                         Some (Printf.sprintf "bound %d %d %s"
                                 (2 * id + side) id (fwd_dump_num v))) in
              match line_opt with
              | None -> ()
              | Some line ->
                  if push line then incr n_bounds
                  else bounds_truncated := true) [0; 1]
      end) emitted_atoms;
  let emit_atom_ids label xs =
    let n = ref 0 in
    let stopped = ref false in
    List.iter (fun a ->
        if not !stopped then
          match id_lookup a with
          | None -> ()
          | Some id ->
              let line = Printf.sprintf "%s %d" label id in
              if push line then incr n else stopped := true) xs;
    !n in
  let n_bad = emit_atom_ids "bad" bad in
  let n_split = emit_atom_ids "split" split in
  let n_case = ref 0 in
  let case_stopped = ref false in
  List.iter (fun (a, v) ->
      if not !case_stopped && !n_case < fwd_dump_max_case_atoms then
        match id_lookup a with
        | None -> ()
        | Some id ->
            let line = Printf.sprintf "case %d %s" id v in
            if push line then incr n_case else case_stopped := true)
    !fwd_dump_case_atoms;
  let n_forced = ref 0 in
  let forced_stopped = ref false in
  List.iter (fun (a, v) ->
      if not !forced_stopped then
        match id_lookup a with
        | None -> ()
        | Some id ->
            let line = Printf.sprintf "forced %d %s" id (fwd_dump_num v) in
            if push line then incr n_forced else forced_stopped := true) forced;
  (match render_terms (fst residual) with
   | None -> ()
   | Some pieces ->
       let line = Printf.sprintf "residual c=%s%s"
           (fwd_dump_num (snd residual))
           (if pieces = [] then "" else " " ^ String.concat " " pieces) in
       ignore (push line));
  let case_mode =
    if !fwd_dump_case_atoms = [] then "root" else "branch" in
  let header = Printf.sprintf
      "n_atoms=%d n_rows=%d n_bounds=%d bad=%d split=%d forced=%d tag=%s case=%s case_conditions=%d"
      !n_atoms !n_rows !n_bounds n_bad n_split !n_forced tag
      case_mode !n_case in
  let body = String.concat "\n" (List.rev !lines_rev) in
  let cap_line = !fwd_wc_cap_line () in
  let tail = if cap_line = "" then "" else cap_line ^ "\n" in
  if body = "" then header ^ "\n" ^ tail
  else header ^ "\n" ^ body ^ "\n" ^ tail
in
let fwd_dump_write_to path ~atoms ~rows_acc ~tbl ~forced ~bad ~split ~residual ~tag =
  if not (fwd_dump_path_ok path) then false
  else begin
    (try
       if path = fwd_dump_default_path && not (Sys.file_exists ".bench") then
         Sys.mkdir ".bench" 0o755
     with _ -> ());
    try
      let rows = List.map snd rows_acc in
      let val_of = function None -> None | Some (v, _) -> Some v in
      let bounds = List.map (fun (a, (lo, hi)) ->
          (a, val_of lo, val_of hi)) tbl in
      let forced_vals = List.map (fun (a, v, _) -> (a, v)) forced in
      let content = fwd_dump_render ~atoms ~rows ~bounds ~bad ~split
          ~forced:forced_vals ~residual ~tag in
      let ch = open_out_bin path in
      (try
         output_string ch content;
         close_out ch
       with exn ->
         (try close_out_noerr ch with _ -> ());
         raise exn);
      true
    with _ -> false
  end
in
let fwd_dump_refusal_to path ~atoms ~rows_acc ~tbl ~forced ~bad ~split ~residual ~tag =
  ignore (fwd_dump_write_to path ~atoms ~rows_acc ~tbl ~forced ~bad ~split
    ~residual ~tag)
in
let fwd_dump_refusal ~atoms ~rows_acc ~tbl ~forced ~bad ~split ~residual ~tag =
  let path = try fwd_dump_select_path () with _ -> "" in
  fwd_dump_refusal_to path ~atoms ~rows_acc ~tbl ~forced ~bad ~split
    ~residual ~tag
in
(* Write the root state before the first split when requested.  Returns  *)
(* true only when a safe destination actually received the bounded dump. *)
let fwd_root_dump ~atoms ~rows_acc ~tbl ~forced ~bad ~split ~residual ~tag =
  let path = try fwd_root_dump_select_path () with _ -> "" in
  fwd_dump_write_to path ~atoms ~rows_acc ~tbl ~forced ~bad ~split
    ~residual ~tag
in
(* T11.138.T4: generic, bounded timeout/interval branch-state dump.        *)
(* Diagnostic only: destination is env-gated and passes the same safe path  *)
(* guard as refusal dumps; the writer is the shared bounded writer.  No    *)
(* target, modulus or atom name is inspected.                               *)
let fwd_timeout_dump_resolve timeout_opt fallback_opt =
  match timeout_opt with
  | Some p when p <> "" -> p
  | _ ->
      (match fallback_opt with
       | Some p when p <> "" -> p
       | _ -> fwd_dump_default_path)
in
let fwd_timeout_dump_select_path () =
  let fallback =
    try fwd_dump_resolve (Sys.getenv_opt "TEKMERION_FWD_DUMP")
    with _ -> fwd_dump_default_path in
  try fwd_timeout_dump_resolve
        (Sys.getenv_opt "TEKMERION_FWD_TIMEOUT_DUMP") (Some fallback)
  with _ -> fallback
in
let fwd_timeout_interval_resolve env_opt =
  match env_opt with
  | Some s when s <> "" ->
      (try
         let v = float_of_string s in
         if v > 0.0 && v < 1.0e9 then Some v else None
       with _ -> None)
  | _ -> None
in
let fwd_timeout_phases_resolve env_opt =
  match env_opt with
  | Some s when s <> "" ->
      (try
         let v = int_of_string s in
         if v > 0 then Some v else None
       with _ -> None)
  | _ -> None
in
let fwd_timeout_interval () =
  try fwd_timeout_interval_resolve
        (Sys.getenv_opt "TEKMERION_FWD_DUMP_INTERVAL")
  with _ -> None
in
let fwd_timeout_phases () =
  try fwd_timeout_phases_resolve
        (Sys.getenv_opt "TEKMERION_FWD_DUMP_PHASES")
  with _ -> None
in
let fwd_timeout_due ~phase ~interval ~every_phases ~elapsed =
  let by_phases = match every_phases with
    | Some n -> n > 0 && phase > 0 && phase mod n = 0
    | None -> false in
  let by_interval = match interval with
    | Some t -> t > 0.0 && elapsed >= t
    | None -> false in
  by_phases || by_interval
in
let fwd_timeout_signal_code signum =
  if signum = Sys.sigint then 130
  else if signum = Sys.sigterm then 143
  else if signum = Sys.sigalrm then 142
  else 1
in
let fwd_timeout_active : (string -> bool) option ref = ref None
in
let fwd_timeout_phase = ref 0
in
let fwd_timeout_last_write = ref 0.0
in
let fwd_timeout_installed = ref false
in
let fwd_timeout_writing = ref false
in
let fwd_timeout_clear () =
  fwd_timeout_active := None
in
let fwd_timeout_do_write tag =
  if not !fwd_timeout_writing then begin
    fwd_timeout_writing := true;
    (try
       (match !fwd_timeout_active with
        | Some dump -> ignore (dump tag)
        | None -> ());
       (try fwd_stat_emit ("timeout_" ^ tag) with _ -> ())
     with _ -> ());
    fwd_timeout_last_write := (try Sys.time () with _ -> 0.0);
    fwd_timeout_writing := false
  end
in
let fwd_timeout_signal_handler signum =
  fwd_timeout_do_write (Printf.sprintf "timeout_signal_%d" signum);
  exit (fwd_timeout_signal_code signum)
in
let fwd_timeout_register dump =
  fwd_timeout_active := Some dump;
  if not !fwd_timeout_installed then begin
    fwd_timeout_installed := true;
    (try Sys.set_signal Sys.sigterm
           (Sys.Signal_handle fwd_timeout_signal_handler) with _ -> ());
    (try Sys.set_signal Sys.sigint
           (Sys.Signal_handle fwd_timeout_signal_handler) with _ -> ());
    (try Sys.set_signal Sys.sigalrm
           (Sys.Signal_handle fwd_timeout_signal_handler) with _ -> ())
  end
in
let fwd_timeout_reset () =
  fwd_timeout_phase := 0;
  fwd_timeout_last_write := (try Sys.time () with _ -> 0.0)
in
let fwd_timeout_tick () =
  incr fwd_timeout_phase;
  let phase = !fwd_timeout_phase in
  let interval = fwd_timeout_interval () in
  let phases = fwd_timeout_phases () in
  let elapsed =
    try Sys.time () -. !fwd_timeout_last_write with _ -> 0.0 in
  if fwd_timeout_due ~phase ~interval ~every_phases:phases ~elapsed then
    fwd_timeout_do_write "phase_state"
in
(* Unit elimination for the quotient residual (port of the offline model). *)
let fwd_unit_elim_raw target rows free =
  let cur = ref target in
  let rs = ref (List.map (fun f -> f) rows) in
  let pivots = ref [] in
  let choose_pivot a =
    List.exists (aconv a) !pivots || List.exists (aconv a) free in
  let changed = ref true in
  while !changed do
    changed := false;
    let found = ref None in
    let ri = ref 0 in
    List.iter (fun (row:(term*Num.num) list * Num.num) ->
      let (d,_) = row in
      if !found = None then begin
        let cands = List.filter_map (fun (a,k) ->
            if Num.eq_num (Num.abs_num k) fwd_one &&
               not (choose_pivot a) then Some a else None) d in
        if cands <> [] then begin
          let in_cur a = not (Num.eq_num (bridge_lf_coeff a (fst !cur)) fwd_zero) in
          let appears_elsewhere a =
            List.exists (fun (d2,_) ->
              (d2 != d) && not (Num.eq_num (bridge_lf_coeff a d2) fwd_zero)) !rs in
          let pick =
            try List.find in_cur cands with Not_found ->
            try List.find appears_elsewhere cands with Not_found ->
              List.hd cands in
          found := Some(!ri,pick)
        end
      end;
      ri := !ri + 1) !rs;
    match !found with
    | None -> changed := false
    | Some (rindex,a) ->
        let row = List.nth !rs rindex in
        let (d,c) = row in
        let sign = bridge_lf_coeff a d in
        let rest = (List.filter (fun (x,_) -> not (aconv x a)) d, c) in
        let expr = bridge_lf_scale (Num.minus_num sign) rest in
        let ka = bridge_lf_coeff a (fst !cur) in
        if not (Num.eq_num ka fwd_zero) then begin
          let cur_wo = (List.filter (fun (x,_) -> not (aconv x a)) (fst !cur), snd !cur) in
          cur := bridge_lf_add cur_wo (bridge_lf_scale ka expr)
        end;
        let newrs = List.mapi (fun rj rowj ->
            if rj = rindex then None else
            let (dj,cj) = rowj in
            let ka = bridge_lf_coeff a dj in
            if Num.eq_num ka fwd_zero then Some rowj else
            let wo = (List.filter (fun (x,_) -> not (aconv x a)) dj, cj) in
            Some (bridge_lf_add wo (bridge_lf_scale ka expr))) !rs in
        rs := List.filter_map (fun x -> x) newrs;
        pivots := a :: !pivots;
        changed := true
  done;
  !cur
in
let fwd_unit_elim target rows free =
  let t0 = Sys.time () in
  let res = fwd_unit_elim_raw target rows free in
  fwd_stat_call "unit_elim" (Sys.time () -. t0) 0;
  res
in
(* ------------------------------------------------------------------------- *)
(* T11.127.1: exact modular closure over the current row system.             *)
(*                                                                           *)
(* Generic sparse Gaussian elimination over Z/modulus on the current rows.  *)
(* On closure the residual minus an integer combination of rows has every   *)
(* coefficient and constant divisible by the modulus; the found multipliers *)
(* are replayed through the kernel equation combiner and the combination is *)
(* independently recomputed before the reduced residual is returned.  Any    *)
(* cap, non-invertible pivot, rational row coefficient or replay mismatch   *)
(* refuses fail-closed by returning the original residual unchanged.         *)
(* ------------------------------------------------------------------------- *)

let fwd_mod_max_rows = 2048
in
let fwd_mod_max_columns = 512
in
let fwd_mod_norm k p =
  let r = Num.mod_num k p in
  if Num.lt_num r fwd_zero then Num.add_num r p else r
in
let fwd_mod_egcd a b =
  let rec go r0 r1 s0 s1 t0 t1 =
    if Num.eq_num r1 fwd_zero then (r0,s0,t0) else
    let q = Num.quo_num r0 r1 in
    let r2 = Num.sub_num r0 (Num.mult_num q r1) in
    go r1 r2 s1 (Num.sub_num s0 (Num.mult_num q s1))
       t1 (Num.sub_num t0 (Num.mult_num q t1)) in
  go a b fwd_one fwd_zero fwd_zero fwd_one
in
let fwd_mod_inv a p =
  let a = fwd_mod_norm a p in
  let (g,x,_) = fwd_mod_egcd a p in
  if Num.eq_num g fwd_one then Some(fwd_mod_norm x p) else None
in
(* Sparse modular vectors: sorted (index, residue) lists, residues in [0,p). *)
let fwd_mod_vec_clean p v =
  List.fold_left (fun acc (i,k) ->
      let k = fwd_mod_norm k p in
      if Num.eq_num k fwd_zero then acc else
      if List.exists (fun (j,_) -> j = i) acc then
        List.map (fun (j,k0) ->
            if j = i then (j, fwd_mod_norm (Num.add_num k0 k) p) else (j,k0)) acc
        |> List.filter (fun (_,x) -> not (Num.eq_num x fwd_zero))
      else acc @ [(i,k)]) [] v
in
let fwd_mod_vec_addc p acc i k =
  let k = fwd_mod_norm k p in
  if Num.eq_num k fwd_zero then acc else
  let rec go done_ = function
    | [] -> List.rev ((i,k) :: done_)
    | (j,k0) :: rest when j < i -> go ((j,k0)::done_) rest
    | (j,k0) :: rest when j = i ->
        let k' = fwd_mod_norm (Num.add_num k0 k) p in
        let acc' = if Num.eq_num k' fwd_zero then done_ else (j,k')::done_ in
        List.rev_append acc' rest
    | (j,k0) :: rest -> List.rev_append done_ ((i,k)::(j,k0)::rest) in
  go [] acc
in
let fwd_mod_vec_add p v w =
  List.fold_left (fun acc (i,k) -> fwd_mod_vec_addc p acc i k) v w
in
let fwd_mod_vec_scale p k v =
  let k = fwd_mod_norm k p in
  if Num.eq_num k fwd_zero then [] else
  List.filter_map (fun (i,x) ->
      let y = fwd_mod_norm (Num.mult_num k x) p in
      if Num.eq_num y fwd_zero then None else Some(i,y)) v
in
let fwd_mod_vec_sub_scaled p v w k =
  let negk = fwd_mod_norm (Num.minus_num k) p in
  fwd_mod_vec_add p v (fwd_mod_vec_scale p negk w)
in
let fwd_mod_vec_coeff v i =
  match List.find_opt (fun (j,_) -> j = i) v with
  | Some(_,k) -> k
  | None -> fwd_zero
in
let fwd_form_all_integer ((xs,c):(term*Num.num) list * Num.num) =
  List.for_all (fun (_,k) -> Num.is_integer_num k) xs && Num.is_integer_num c
in
let fwd_form_scale_integer ((xs,c):(term*Num.num) list * Num.num) =
  let lcm = List.fold_left (fun acc k ->
      let (_,d) = numdom k in
      let d = Num.abs_num d in
      if Num.eq_num d fwd_zero then acc else fwd_elim_lcm_num acc d)
      fwd_one (c :: List.map snd xs) in
  ((List.map (fun (a,k) -> (a, Num.mult_num lcm k)) xs,
    Num.mult_num lcm c), lcm)
in
(* Standalone-local atom collection (the surrounding bridge defines the
   same helper after the word block; the extracted answer must not depend on
   that ordering). *)
let fwd_word_collect_atoms rows =
  List.fold_left (fun acc (_, (xs, _)) ->
      List.fold_left (fun acc (a, _) ->
          if List.exists (aconv a) acc then acc else acc @ [a]) acc xs)
    [] rows
in
let fwd_modular_reduce_raw rows residual modulus tbl =
  let nrows = List.length rows in
  let atoms = fwd_word_collect_atoms rows @ List.map fst (fst residual) in
  let atoms = List.fold_left (fun acc a ->
      if List.exists (aconv a) acc then acc else acc @ [a]) [] atoms in
  (* Pivots should fall on wide atoms so the reduced remainder concentrates
     on narrow (e.g. 0/1) atoms.  Stable-sort by bound width widest first,
     treating unbounded atoms as widest; ties keep their original order. *)
  let bound_width a =
    let (lo,hi) =
      try snd (List.find (fun (b,_) -> aconv a b) tbl)
      with Not_found -> (None, None) in
    match lo, hi with
    | Some(lv,_), Some(hv,_) -> (false, Num.sub_num hv lv)
    | _ -> (true, fwd_zero) in
  let indexed = List.mapi (fun i a -> (i, a, bound_width a)) atoms in
  let cmp (i1,_,(u1,w1)) (i2,_,(u2,w2)) =
    if u1 <> u2 then (if u1 then -1 else 1)
    else if Num.lt_num w1 w2 then 1
    else if Num.lt_num w2 w1 then -1
    else compare i1 i2 in
  let atoms = List.map (fun (_, a, _) -> a) (List.sort cmp indexed) in
  let natoms = List.length atoms in
  let ncols = natoms + 1 in
  if Num.le_num modulus fwd_zero || not (Num.is_integer_num modulus) then
    ("refused_modulus", residual, 0)
  else if nrows = 0 then ("not_in_span", residual, 0)
  else if nrows > fwd_mod_max_rows then ("cap_rows", residual, 0)
  else if natoms > fwd_mod_max_columns then ("cap_columns", residual, 0)
  else if not (List.for_all (fun (_,f) -> fwd_form_all_integer f) rows) ||
          not (fwd_form_all_integer residual) then
    ("refused_non_integer", residual, 0)
  else begin
    let atom_index a =
      let rec go i = function
        | [] -> -1
        | b::rest -> if aconv a b then i else go (i+1) rest in
      go 0 atoms in
    let vec_of_form ((xs,c):(term*Num.num) list * Num.num) =
      let acc = ref [] in
      List.iter (fun (a,k) ->
          let i = atom_index a in
          if i < 0 then failwith "FWD_MOD_ATOM";
          acc := fwd_mod_vec_addc modulus !acc i k) xs;
      acc := fwd_mod_vec_addc modulus !acc natoms c;
      !acc in
    let cleared_rows = Array.of_list (List.map (fun (th,form) ->
        let (scaled, lcm) = fwd_form_scale_integer form in
        (th, form, scaled, lcm, vec_of_form scaled)) rows) in
    let basis = Array.make ncols None in
    let failed = ref None in
    for ri = 0 to nrows - 1 do
      if !failed = None then begin
        let (_,_,_,_,v0) = cleared_rows.(ri) in
        let v = ref v0 and w = ref [(ri, fwd_one)] in
        let changed = ref true in
        while !changed && !failed = None do
          changed := false;
          let rec find_pivot = function
            | [] -> None
            | (i,_)::rest -> (match basis.(i) with
                | Some entry -> Some(i,entry)
                | None -> find_pivot rest) in
          match find_pivot !v with
          | None -> ()
          | Some(i,(bvec,bw)) ->
              let factor = fwd_mod_vec_coeff !v i in
              v := fwd_mod_vec_sub_scaled modulus !v bvec factor;
              w := fwd_mod_vec_sub_scaled modulus !w bw factor;
              changed := true
        done;
        if !failed = None && !v <> [] then begin
          let pivot = fst (List.hd !v) in
          let coeff = fwd_mod_vec_coeff !v pivot in
          match fwd_mod_inv coeff modulus with
          | None -> failed := Some "not_invertible"
          | Some inv ->
              basis.(pivot) <- Some(fwd_mod_vec_scale modulus inv !v,
                                    fwd_mod_vec_scale modulus inv !w)
        end
      end
    done;
    match !failed with
    | Some why -> ("refused_" ^ why, residual, 0)
    | None ->
        let rem = ref (vec_of_form residual) in
        let used = ref [] in
        let changed = ref true in
        while !changed do
          changed := false;
          let rec find_pivot = function
            | [] -> None
            | (i,_)::rest -> (match basis.(i) with
                | Some entry -> Some(i,entry)
                | None -> find_pivot rest) in
          match find_pivot !rem with
          | None -> ()
          | Some(i,(bvec,bw)) ->
              let factor = fwd_mod_vec_coeff !rem i in
              rem := fwd_mod_vec_sub_scaled modulus !rem bvec factor;
              used := fwd_mod_vec_add modulus !used
                  (fwd_mod_vec_scale modulus factor bw);
              changed := true
        done;
        (* Multipliers on the original rows, centered modulo the modulus. *)
        let half = Num.quo_num modulus (Num.num_of_int 2) in
        let center k =
          let k = fwd_mod_norm k modulus in
          if Num.lt_num half k then Num.sub_num k modulus else k in
        let multipliers = List.map (fun (ri,k) ->
            let (_,_,_,lcm,_) = cleared_rows.(ri) in
            (ri, center (Num.mult_num k lcm))) !used in
        let multipliers = List.filter (fun (_,k) ->
            not (Num.eq_num k fwd_zero)) multipliers in
        (* Exact recomputation of residual - sum multiplier * row. *)
        let comb = List.fold_left (fun acc (ri,k) ->
            let form = snd (List.nth rows ri) in
            bridge_lf_add acc (bridge_lf_scale k form)) ([], fwd_zero) multipliers in
        let diff = bridge_lf_add residual (bridge_lf_neg comb) in
        (* Kernel replay of the exact multipliers; when the remainder is
           nonzero the verified difference is returned as the reduced
           residual so later inference sees the same narrow support. *)
        let replay_ok =
          if multipliers = [] then fwd_elim_form_eq ([], fwd_zero) comb
          else
            try
              let replay = fwd_elim_combine_cached rows multipliers in
              match fwd_elim_row_form replay with
              | Some replay_form -> fwd_elim_form_eq replay_form comb
              | None -> false
            with _ -> false in
        if not replay_ok then ("refused_replay", residual, 0)
        else if !rem <> [] then
          ("reduced", diff, List.length multipliers)
        else begin
          let divisible k = Num.eq_num (Num.mod_num k modulus) fwd_zero in
          let ok = List.for_all (fun (_,k) -> divisible k) (fst diff) &&
                   divisible (snd diff) in
          if not ok then ("refused_divisibility", residual, 0)
          else ("closed", diff, List.length multipliers)
        end
  end
in
let fwd_modular_reduce rows residual modulus tbl =
  let t0 = Sys.time () in
  let (st, res, n) = fwd_modular_reduce_raw rows residual modulus tbl in
  fwd_stat_call "modular_reduce" (Sys.time () -. t0) 0;
  fwd_stat_add ("modular_status_" ^ st) 1;
  (st, res, n)
in
(* ------------------------------------------------------------------------- *)
(* T11.138: generic paired binary-atom inference.                            *)
(*                                                                           *)
(* When exact modular reduction over the working rows leaves a residual     *)
(* whose non-modulus-zero coefficients sit on width-one 0/1 atoms, group    *)
(* those atoms by their residual coefficient modulo the modulus and, for a   *)
(* group of at most four atoms, test every 0/1 assignment by exact integer  *)
(* interval propagation with the atom values pinned.  If every assignment    *)
(* that is not refuted by a kernel-checked contradiction has the same sum,  *)
(* the shared sum is derived as an equality row by binary case analysis      *)
(* (one contradiction proof per excluded assignment).  The rule inspects no *)
(* atom name, target, modulus literal or routine; every derived row keeps   *)
(* the hypotheses of the rows and bounds it used.  All dimensions are capped *)
(* and any failure refuses by returning no rows.                             *)
(* ------------------------------------------------------------------------- *)

let fwd_pair_max_group = 4
in
let fwd_pair_max_groups = 64
in
let fwd_pair_max_derived = 64
in
let fwd_infer_max_facts = 64
in
let fwd_pair_tbl_find tbl a =
  try snd (List.find (fun (b,_) -> aconv a b) tbl)
  with Not_found -> (None, None)
in
let fwd_pair_tbl_set tbl a entry =
  (a, entry) :: List.filter (fun (b,_) -> not (aconv a b)) tbl
in
let fwd_pair_bound_width tbl a =
  let (lo,hi) = fwd_pair_tbl_find tbl a in
  match lo,hi with
  | Some(lv,_), Some(hv,_) -> (false, Num.sub_num hv lv)
  | _ -> (true, fwd_zero)
in
let fwd_pair_order_atoms tbl atoms =
  let indexed = List.mapi (fun i a -> (i,a,fwd_pair_bound_width tbl a)) atoms in
  let cmp (i1,_,(u1,w1)) (i2,_,(u2,w2)) =
    if u1 <> u2 then (if u1 then -1 else 1)
    else if Num.lt_num w1 w2 then 1
    else if Num.lt_num w2 w1 then -1
    else compare i1 i2 in
  List.map (fun (_,a,_) -> a) (List.sort cmp indexed)
in
let fwd_pair_pin_bounds a v eq_th =
  let n = bridge_int_lit v in
  let lo_goal = BRIDGE_INT_LE n a in
  let hi_goal = BRIDGE_INT_LE a n in
  let lo_th = MP (fwd_prove_imps "fwd_pair_pin" [eq_th] lo_goal) eq_th in
  let hi_th = MP (fwd_prove_imps "fwd_pair_pin" [eq_th] hi_goal) eq_th in
  (Some(v,lo_th), Some(v,hi_th))
in
(* A refuted 0/1 assignment gives a curried implication to F whose hypotheses
   are only the rows/bounds used by the kernel interval plan. *)
let fwd_pair_refute_assignment rows tbl assignment =
  let k = List.length assignment in
  if k = 0 || k > fwd_pair_max_group then None else
  let eq_tms = List.map (fun (a,v) -> mk_eq(a, bridge_int_lit v)) assignment in
  let hs = List.map ASSUME eq_tms in
  try
    let tbl_aug = ref tbl in
    List.iteri (fun idx (a,v) ->
        if idx < k - 1 then
          let eq_th = List.nth hs idx in
          let entry = fwd_pair_pin_bounds a v eq_th in
          tbl_aug := fwd_pair_tbl_set !tbl_aug a entry) assignment;
    let (a_last,v_last) = List.nth assignment (k - 1) in
    match fwd_cert_interval_contradiction rows !tbl_aug a_last v_last with
    | None -> None
    | Some neq_th ->
        let fth = MP (NOT_ELIM neq_th) (List.nth hs (k - 1)) in
        let curried =
          List.fold_left (fun th eq -> DISCH eq th) fth (List.rev eq_tms) in
        Some curried
  with Failure _ -> None
in
let fwd_pair_assignments ats =
  let rec go = function
    | [] -> [[]]
    | a :: rest ->
        let tails = go rest in
        List.concat (List.map (fun tail ->
            [(a, fwd_zero) :: tail; (a, fwd_one) :: tail]) tails) in
  go ats
in
let fwd_pair_sum_for_values vals =
  List.fold_left (fun acc v -> Num.add_num acc v) fwd_zero vals
in
let fwd_pair_find_refutation refutations vals =
  let same_list a b =
    List.length a = List.length b &&
    List.for_all2 (fun x y -> Num.eq_num x y) a b in
  try Some (snd (List.find (fun (vs,_) -> same_list vs vals) refutations))
  with Not_found -> None
in
(* Derive `sum_{a in ats} a = sum' by binary case analysis over the certified
   0/1 bounds: every assignment either directly implies the goal (when its
   sum is `sum') or has a refutation theorem from the interval plan. *)
let fwd_pair_prove_shared_sum rows tbl ats refutations sum =
  let k = List.length ats in
  if k = 0 || k > fwd_pair_max_group then None else
  let bin_bounds = List.map (fun a ->
      let (lo,hi) = fwd_pair_tbl_find tbl a in
      match lo,hi with
      | Some(lv,lth), Some(hv,hth)
          when Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one ->
          Some (lth,hth)
      | _ -> None) ats in
  if List.exists (fun b -> b = None) bin_bounds then None else
  let bounds = List.map (function
      | Some x -> x
      | None -> failwith "FWD_PAIR_BOUNDS") bin_bounds in
  let sum_tm = bridge_lf_term (List.map (fun a -> (a, fwd_one)) ats, fwd_zero) in
  let goal = mk_eq(sum_tm, bridge_int_lit sum) in
  let rec prove i assumptions =
    if i = k then begin
      let vals = List.map (fun (_,v,_) -> v) assumptions in
      let leaf_sum = fwd_pair_sum_for_values vals in
      if Num.eq_num leaf_sum sum then begin
        let ths = List.map (fun (_,_,h) -> h) assumptions in
        let imp = fwd_prove_imps "fwd_pair_sum_case" ths goal in
        List.fold_left (fun acc h -> MP acc h) imp ths
      end else
        match fwd_pair_find_refutation refutations vals with
        | Some rth ->
            let fth =
              List.fold_left (fun acc (_,_,h) -> MP acc h) rth assumptions in
            CONTR goal fth
        | None -> failwith "FWD_PAIR_REFUTATION_MISSING"
    end else begin
      let a = List.nth ats i in
      let (lth,hth) = List.nth bounds i in
      let disj = MP (SPEC a FWD_INT_BINARY_CASES) (CONJ lth hth) in
      let branch v =
        let eq_tm = mk_eq(a, bridge_int_lit v) in
        let h = ASSUME eq_tm in
        prove (i + 1) (assumptions @ [(a,v,h)]) in
      DISJ_CASES disj (branch fwd_zero) (branch fwd_one)
    end in
  try
    let th = prove 0 [] in
    (match fwd_elim_row_form th with
     | Some form -> Some(th,form)
     | None -> None)
  with Failure _ -> None
in
let fwd_pair_infer_rows_raw ?(max_groups = fwd_pair_max_groups)
    ?(max_derived = fwd_pair_max_derived)
    rows tbl residual modulus bad_atoms =
  if max_derived <= 0 || max_groups <= 0 then []
  else if not (Num.is_integer_num modulus) || Num.le_num modulus fwd_zero then []
  else begin
    try
      let existing_forms = List.map snd rows in
      let is_binary_01 a =
        match fwd_pair_tbl_find tbl a with
        | Some(lv,_), Some(hv,_) ->
            Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
        | _ -> false in
      let residue_of a =
        let k = bridge_lf_coeff a (fst residual) in
        if not (Num.is_integer_num k) then None
        else Some (fwd_mod_norm k modulus) in
      let candidates = List.filter (fun a ->
          is_binary_01 a &&
          (match residue_of a with Some _ -> true | None -> false)) bad_atoms in
      let ordered = fwd_pair_order_atoms tbl candidates in
      let add_group a residue groups =
        let rec go done_ = function
          | [] -> List.rev ((residue,[a]) :: done_)
          | (r,ats) :: rest ->
              if Num.eq_num r residue then
                List.rev_append done_ ((r, ats @ [a]) :: rest)
              else go ((r,ats) :: done_) rest in
        go [] groups in
      let groups = List.fold_left (fun groups a ->
          match residue_of a with
          | Some r -> add_group a r groups
          | None -> groups) [] ordered in
      let derived = ref [] in
      let ngroups = ref 0 in
      List.iter (fun (_, ats) ->
          if List.length !derived < max_derived &&
             !ngroups < max_groups then begin
            incr ngroups;
            if List.length ats >= 1 && List.length ats <= fwd_pair_max_group then begin
              let assignments = fwd_pair_assignments ats in
              let refutations = ref [] in
              let survivors = ref [] in
              List.iter (fun assignment ->
                  match fwd_pair_refute_assignment rows tbl assignment with
                  | Some rth ->
                      let vals = List.map snd assignment in
                      refutations := (vals, rth) :: !refutations
                  | None ->
                      let vals = List.map snd assignment in
                      let s = fwd_pair_sum_for_values vals in
                      survivors := (vals, s) :: !survivors) assignments;
              match !survivors with
              | [] -> ()
              | (_, s0) :: rest_surv ->
                  let same_sum =
                    List.for_all (fun (_,s) -> Num.eq_num s s0) rest_surv in
                  if same_sum then begin
                    match fwd_pair_prove_shared_sum rows tbl ats !refutations s0 with
                    | Some(th,form) ->
                        let dup = List.exists (fun f ->
                            fwd_elim_forms_proportional f form) existing_forms ||
                          List.exists (fun (_,f) ->
                            fwd_elim_forms_proportional f form) !derived in
                        if not dup then derived := (th,form) :: !derived
                    | None -> ()
                  end
            end
          end) groups;
      List.rev !derived
    with Failure _ -> []
  end
in
let fwd_pair_infer_rows ?(max_groups = fwd_pair_max_groups)
    ?(max_derived = fwd_pair_max_derived) rows tbl residual modulus bad_atoms =
  let t0 = Sys.time () in
  let res = fwd_pair_infer_rows_raw ~max_groups ~max_derived
      rows tbl residual modulus bad_atoms in
  fwd_stat_call "pair_infer" (Sys.time () -. t0) (List.length res);
  res
in
(* ------------------------------------------------------------------------- *)
(* T11.138.T3: parity-aware equivalence/complement classes over certified    *)
(* 0/1 atoms.  Rows of the form `a - b = 0` or `a + b - 1 = 0` (with both   *)
(* atoms certified 0/1) generate a union-find with parity; canonical          *)
(* representatives preserve exact premise dependencies by replaying each      *)
(* path relation as a kernel linear combination of the source rows.  The     *)
(* residual is rewritten by subtracting exact verified relation forms, so    *)
(* dependent binary atoms collapse to one independent decision.  All         *)
(* dimensions are capped and any replay failure fails closed.                *)
(* ------------------------------------------------------------------------- *)

let fwd_parity_max_atoms = 256
in
let fwd_parity_max_relations = 256
in
let fwd_parity_wscale k w =
  List.filter (fun (_,c) -> not (Num.eq_num c fwd_zero))
    (List.map (fun (ri,c) -> (ri, Num.mult_num k c)) w)
in
let fwd_parity_wadd w1 w2 =
  List.fold_left (fun acc (ri,c) ->
      let rec upd = function
        | [] -> [(ri,c)]
        | (j,c0) :: rest when j = ri ->
            let c' = Num.add_num c0 c in
            if Num.eq_num c' fwd_zero then rest else (j,c') :: rest
        | (j,c0) :: rest -> (j,c0) :: upd rest in
      upd acc) w1 w2
in
let fwd_parity_reduce rows tbl residual =
  try
    let is_binary_01 a =
      match fwd_pair_tbl_find tbl a with
      | Some(lv,_), Some(hv,_) ->
          Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
      | _ -> false in
    let atoms = ref [] in
    let atom_index a =
      let rec go i = function
        | [] -> -1
        | b :: rest -> if aconv a b then i else go (i+1) rest in
      let i = go 0 !atoms in
      if i >= 0 then Some i
      else if List.length !atoms >= fwd_parity_max_atoms then None
      else begin atoms := !atoms @ [a]; Some (List.length !atoms - 1) end in
    let rels = ref [] in
    let overflow = ref false in
    let neg_one = Num.minus_num fwd_one in
    List.iteri (fun ri (_, (xs,c)) ->
        if not !overflow && List.length !rels < fwd_parity_max_relations then
          match xs with
          | [(a,ka); (b,kb)] when not (aconv a b) ->
              let binary = is_binary_01 a && is_binary_01 b in
              let unit q = Num.eq_num q fwd_one || Num.eq_num q neg_one in
              if binary && unit ka && unit kb && Num.is_integer_num c then begin
                let kb' = if Num.eq_num ka fwd_one then kb else Num.minus_num kb in
                let c' = if Num.eq_num ka fwd_one then c else Num.minus_num c in
                let rel =
                  if Num.eq_num kb' neg_one && Num.eq_num c' fwd_zero then Some 0
                  else if Num.eq_num kb' fwd_one && Num.eq_num c' neg_one then Some 1
                  else None in
                match rel with
                | None -> ()
                | Some rel ->
                    (match atom_index a, atom_index b with
                     | Some i, Some j -> rels := (i, j, rel, ri, ka) :: !rels
                     | _ -> overflow := true)
              end
          | _ -> ()
        else if List.length !rels >= fwd_parity_max_relations then
          overflow := true) rows;
    let m = List.length !atoms in
    if !overflow || m = 0 || !rels = [] then (residual, 0, 0) else begin
      let parent = Array.init m (fun i -> i) in
      let parity = Array.make m 0 in
      let rec find x =
        if parent.(x) = x then (x, 0)
        else begin
          let p = parent.(x) in
          let (r, pr) = find p in
          let px = parity.(x) in
          parent.(x) <- r;
          parity.(x) <- px lxor pr;
          (r, parity.(x))
        end in
      let accepted = ref [] in
      List.iter (fun (i, j, rel, ri, ka) ->
          let (ri', pi) = find i in
          let (rj', pj) = find j in
          if ri' <> rj' then begin
            parent.(rj') <- ri';
            parity.(rj') <- pi lxor pj lxor rel;
            accepted := (i, j, rel, ri, ka) :: !accepted
          end else if (pi lxor pj) = rel then
            accepted := (i, j, rel, ri, ka) :: !accepted) !rels;
      if !accepted = [] then (residual, 0, 0) else begin
        let adj = Array.make m [] in
        List.iter (fun (i, j, rel, ri, ka) ->
            let s = if rel = 0 then fwd_one else neg_one in
            let d = if rel = 0 then fwd_zero else fwd_one in
            let w = [(ri, ka)] in
            let rw = [(ri, Num.mult_num (Num.minus_num s) ka)] in
            adj.(i) <- (j, s, d, w) :: adj.(i);
            adj.(j) <- (i, s, d, rw) :: adj.(j)) (List.rev !accepted);
        let can_s = Array.make m fwd_one in
        let can_d = Array.make m fwd_zero in
        let can_w = Array.make m [] in
        let root_of = Array.make m (-1) in
        let size_of = Array.make m 0 in
        for r = 0 to m - 1 do
          if parent.(r) = r && root_of.(r) < 0 then begin
            root_of.(r) <- r;
            let queue = Queue.create () in
            Queue.add r queue;
            let count = ref 0 in
            while not (Queue.is_empty queue) do
              let u = Queue.pop queue in
              incr count;
              List.iter (fun (v, s_e, d_e, w_e) ->
                  if root_of.(v) < 0 then begin
                    root_of.(v) <- r;
                    can_s.(v) <- Num.mult_num s_e can_s.(u);
                    can_d.(v) <- Num.mult_num s_e
                        (Num.sub_num can_d.(u) d_e);
                    can_w.(v) <- fwd_parity_wadd
                        (fwd_parity_wscale s_e can_w.(u))
                        (fwd_parity_wscale (Num.minus_num s_e) w_e);
                    Queue.add v queue
                  end) adj.(u)
            done;
            size_of.(r) <- !count
          end
        done;
        let nclasses = Array.fold_left (fun acc sz ->
            if sz >= 2 then acc + 1 else acc) 0 size_of in
        let verified = Hashtbl.create 16 in
        let relation_form idx =
          match Hashtbl.find_opt verified idx with
          | Some f -> Some f
          | None ->
              let root_idx = root_of.(idx) in
              if root_idx < 0 || root_idx = idx || size_of.(root_idx) < 2 then None
              else begin
                let a = List.nth !atoms idx in
                let rt = List.nth !atoms root_idx in
                let s = can_s.(idx) and d = can_d.(idx) in
                let rform = ([(a, fwd_one); (rt, Num.minus_num s)],
                             Num.minus_num d) in
                if can_w.(idx) = [] then None
                else begin
                  try
                    let replay =
                      fwd_elim_combine_cached rows can_w.(idx) in
                    match fwd_elim_row_form replay with
                    | Some rf when fwd_elim_form_eq rf rform ->
                        Hashtbl.add verified idx rform;
                        Some rform
                    | _ -> None
                  with _ -> None
                end
              end in
        let (xs0, _) = residual in
        let cur = ref residual in
        let subs = ref 0 in
        let ok = ref true in
        List.iter (fun (a, k) ->
            if !ok && Num.is_integer_num k &&
               not (Num.eq_num k fwd_zero) then begin
              let idx_opt =
                let rec go i = function
                  | [] -> None
                  | b :: rest -> if aconv a b then Some i else go (i+1) rest in
                go 0 !atoms in
              match idx_opt with
              | Some idx ->
                  (match relation_form idx with
                   | Some rform ->
                       cur := bridge_lf_add !cur
                           (bridge_lf_neg (bridge_lf_scale k rform));
                       incr subs
                   | None -> ())
              | None -> ()
            end) xs0;
        if not !ok then (residual, 0, 0)
        else if !subs = 0 then (residual, nclasses, 0)
        else (!cur, nclasses, !subs)
      end
    end
  with Failure _ -> (residual, 0, 0)
in
(* ------------------------------------------------------------------------- *)
(* T11.127.7: carry-dataflow compression and limb-select recognition.        *)
(*                                                                           *)
(* The carry graph is built from the shape of the current linear rows only:  *)
(* a row with one bitval column of coefficient magnitude 2^64 and at most    *)
(* one unit bitval column is a carry transition.  Maximal chains are         *)
(* combined with exact rational weights so intermediate carries cancel,     *)
(* cleared to integer weights, replayed through the kernel combiner and      *)
(* normalized to a primitive telescope row.  Select words of the form        *)
(* word_or (word_and X mask) (word_and D (word_not mask)) with a mask        *)
(* word_neg(word(bitval b)) or word_sub (word 0) (word(bitval b)) are         *)
(* recognised through the proved select lemma.  All dimensions are capped    *)
(* and any failure refuses fail-closed (no rows added).                     *)
(* ------------------------------------------------------------------------- *)

let fwd_chain_base = fwd_pow2 64
in
let fwd_chain_max_chains = 64
in
let fwd_chain_max_length = 64
in
let fwd_chain_max_added = 64
in
let fwd_chain_bitbool a =
  match a with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None
in
let fwd_chain_parse_row idx (th, ((xs,c) as form)) =
  let bit_terms = List.filter_map (fun (a,k) ->
      if Num.eq_num k fwd_zero then None else
      match fwd_chain_bitbool a with Some _ -> Some(a,k) | None -> None) xs in
  let is_base k = Num.eq_num (Num.abs_num k) fwd_chain_base in
  let is_unit k = Num.eq_num (Num.abs_num k) fwd_one in
  let outs = List.filter (fun (_,k) -> is_base k) bit_terms in
  let ins = List.filter (fun (_,k) -> is_unit k) bit_terms in
  if List.length outs = 1 && List.length ins <= 1 &&
     List.length outs + List.length ins = List.length bit_terms then
    Some (idx, th, form,
          (match ins with [(a,_)] -> Some a | _ -> None), fst (List.hd outs))
  else None
in
(* Returns None on any ambiguity/cycle/over-cap; Some chains in row order. *)
let fwd_build_carry_chains rows =
  let edges = List.filter_map (fun (i,r) -> fwd_chain_parse_row i r)
      (List.mapi (fun i r -> (i,r)) rows) in
  if edges = [] then Some []
  else begin
    let count p = List.length (List.filter p edges) in
    let dup_prod = List.exists (fun (_,_,_,_,out) ->
        count (fun (_,_,_,_,o2) -> aconv o2 out) > 1) edges in
    let dup_cons = List.exists (fun (_,_,_,in_o,_) ->
        match in_o with
        | None -> false
        | Some a -> count (fun (_,_,_,i2,_) ->
            match i2 with Some b -> aconv a b | None -> false) > 1) edges in
    if dup_prod || dup_cons then None else
    let is_start (_,_,_,in_o,_) =
      match in_o with
      | None -> true
      | Some a -> not (List.exists (fun (_,_,_,_,o2) -> aconv o2 a) edges) in
    let starts = List.filter is_start edges in
    if List.length starts > fwd_chain_max_chains then None else
    try
      let visited = ref [] in
      let chains = ref [] in
      List.iter (fun start ->
          let rec walk edge acc =
            let (idx,th,form,in_o,out) = edge in
            if List.mem idx !visited then raise Exit;
            if List.length acc >= fwd_chain_max_length then raise Exit;
            visited := idx :: !visited;
            let acc = acc @ [(idx,th,form,in_o,out)] in
            let consumers = List.filter (fun (_,_,_,i2,_) ->
                match i2 with Some a -> aconv a out | None -> false) edges in
            match consumers with
            | [] -> acc
            | [nxt] -> walk nxt acc
            | _ -> raise Exit in
          chains := walk start [] :: !chains) starts;
      if List.length !visited <> List.length edges then None
      else Some (List.rev !chains)
    with Exit -> None
  end
in
let fwd_chain_combine chain =
  if List.length chain < 2 then None else begin
    let rows_chain = List.map (fun (_,th,form,_,_) -> (th,form)) chain in
    try
      let (_,_,form0,_,_) = List.hd chain in
      let acc = ref form0 in
      let weights = ref [(0, fwd_one)] in
      List.iteri (fun j (_,_,form,_,_) ->
          if j > 0 then begin
            let (_,_,_,_,prev_out) = List.nth chain (j-1) in
            let p = bridge_lf_coeff prev_out (fst !acc) in
            let q = bridge_lf_coeff prev_out (fst form) in
            if Num.eq_num q fwd_zero then failwith "FWD_CHAIN_ZERO";
            let w = Num.minus_num (Num.div_num p q) in
            weights := !weights @ [(j,w)];
            acc := bridge_lf_add !acc (bridge_lf_scale w form)
          end) chain;
      let lcm = List.fold_left (fun acc (_,w) ->
          let (_,d) = numdom w in
          fwd_elim_lcm_num acc (Num.abs_num d)) fwd_one !weights in
      let int_weights = List.map (fun (j,w) ->
          (j, Num.mult_num lcm w)) !weights in
      let combined = fwd_elim_combine_cached rows_chain int_weights in
      match fwd_elim_normalize_row combined with
      | Some(nth,nform) -> Some(nth,nform)
      | None -> None
    with _ -> None
  end
in
(* Returns (new_rows, chain_infos), where each info is
   (length, initial_carry option, terminal_carry, internal_carries). *)
let fwd_compress_carry_chains rows =
  match fwd_build_carry_chains rows with
  | None -> ([], [])
  | Some chains ->
      let existing = List.map snd rows in
      let added = ref [] and infos = ref [] and failed = ref false in
      List.iter (fun chain ->
          let len = List.length chain in
          let (_,_,_,first_in,_) = List.hd chain in
          let (_,_,_,_,terminal) = List.nth chain (len - 1) in
          let internals = List.filteri (fun i _ -> i < len - 1)
              (List.map (fun (_,_,_,_,out) -> out) chain) in
          infos := (len, first_in, terminal, internals) :: !infos;
          if len >= 2 && not !failed then begin
            if List.length !added >= fwd_chain_max_added then failed := true
            else match fwd_chain_combine chain with
              | Some (th,form) ->
                  let dup = List.exists (fun f ->
                      fwd_elim_forms_proportional f form ||
                      fwd_elim_form_eq f form) (existing @ List.map snd !added) in
                  if not dup then added := !added @ [(th,form)]
              | None -> failed := true
          end) chains;
      if !failed then ([], []) else (List.rev !added, List.rev !infos)
in
(* Select-word recognition (mask word_neg(word(bitval b)) or
   word_sub (word 0) (word(bitval b))). *)
let fwd_select_mask_parts m =
  let word_bool w =
    match w with
    | Comb(Const("word",_), Comb(Const("bitval",_), b)) -> Some b
    | _ -> None in
  match m with
  | Comb(Const("word_neg",_), w) ->
      (match word_bool w with Some b -> Some(b,w,"neg") | None -> None)
  | Comb(Comb(Const("word_sub",_), a), w) ->
      let zero = match a with
        | Comb(Const("word",_), n) -> (try Num.eq_num (dest_numeral n) fwd_zero with _ -> false)
        | _ -> false in
      if zero then (match word_bool w with Some b -> Some(b,w,"sub") | None -> None)
      else None
  | _ -> None
in
let fwd_select_word_parts w =
  let and_parts tm = match tm with
    | Comb(Comb(Const("word_and",_), a), b) -> Some(a,b)
    | _ -> None in
  let not_inner tm = match tm with
    | Comb(Const("word_not",_), a) -> Some a
    | _ -> None in
  match w with
  | Comb(Comb(Const("word_or",_), u), v) ->
      (match and_parts u, and_parts v with
       | Some(x,m), Some(y,nm) ->
           (match fwd_select_mask_parts m with
            | Some(b,bw,kind) ->
                (match not_inner nm with
                 | Some m2 when aconv m m2 -> Some(x,y,b,bw,kind)
                 | _ -> None)
            | None ->
                (match fwd_select_mask_parts nm with
                 | Some(b,bw,kind) ->
                     (match not_inner m with
                      | Some m2 when aconv nm m2 -> Some(y,x,b,bw,kind)
                      | _ -> None)
                 | None -> None))
       | _ -> None)
  | _ -> None
in
(* Forced 0/1 value of a single-term atom from the current row system. *)
let fwd_row_forced_value rows atom =
  let vals = List.filter_map (fun (th, ((xs,c) as form)) ->
      match xs with
      | [(a,k)] when aconv a atom && Num.is_integer_num k &&
                     not (Num.eq_num k fwd_zero) ->
          let v = Num.div_num (Num.minus_num c) k in
          if Num.eq_num v fwd_zero || Num.eq_num v fwd_one then
            Some(v,th)
          else None
      | _ -> None) rows in
  match vals with
  | [] -> None
  | (v,th) :: rest ->
      if List.for_all (fun (v',_) -> Num.eq_num v v') rest then Some(v,th)
      else None
in
(* Resolve a recognised select word when its flag is already forced to 0/1,
   using the proved select lemma; returns [(th,form)] rows. *)
let fwd_select_resolve_rows rows atoms =
  let out = ref [] and flags = ref [] in
  List.iter (fun a ->
      match a with
      | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) ->
          (match fwd_select_word_parts w with
           | Some(x,d,b,bword,kind) ->
               let flag_atom = mk_comb(bridge_int_of_num_tm,
                   mk_comb(mk_const("bitval",[]), b)) in
               if not (List.exists (aconv flag_atom) !flags) then
                 flags := flag_atom :: !flags;
               (match fwd_row_forced_value rows flag_atom with
                | Some(v,th_row) ->
                    (try
                       let goal = mk_eq(flag_atom, bridge_int_lit v) in
                       let imp = fwd_prove_imps "fwd_select_flag" [th_row] goal in
                       let flag_eq = MP imp th_row in
                       let bits = bridge_word_width (type_of x) in
                       let iff_lem = if Num.eq_num v fwd_one then
                           INST_TYPE [bridge_finty bits,`:N`] FWD_BITVAL_INT_EQ_ONE
                         else INST_TYPE [bridge_finty bits,`:N`] FWD_BITVAL_INT_EQ_ZERO in
                       let h_bool = EQ_MP (SPEC b iff_lem) flag_eq in
                       let bitval_eq =
                         if Num.eq_num v fwd_one then
                           EQ_MP (SYM (SPEC b (INST_TYPE [bridge_finty bits,`:N`] WORD_BITVAL_EQ_1))) h_bool
                         else
                           EQ_MP (SYM (SPEC b (INST_TYPE [bridge_finty bits,`:N`] WORD_BITVAL_EQ_0))) h_bool in
                       let word_rhs = rand (concl bitval_eq) in
                       let other_num = if Num.eq_num v fwd_one then fwd_zero else fwd_one in
                       let other_word = mk_comb(rator word_rhs, mk_numeral other_num) in
                       let side =
                         if Num.eq_num v fwd_one then
                           DISJ2 (mk_eq(bword, other_word)) bitval_eq
                         else
                           DISJ1 bitval_eq (mk_eq(bword, other_word)) in
                       let sel_base = if kind = "neg" then FWD_SELECT_WORD_NEG_GEN
                         else FWD_SELECT_WORD_GEN in
                       let sel_lem = SPECL [x; d; bword]
                           (INST_TYPE [bridge_finty bits,`:N`] sel_base) in
                       let sel_th = MP sel_lem side in
                       let chosen_word = if Num.eq_num v fwd_one then x else d in
                       let rhs = rand (concl sel_th) in
                       let chosen_tm = mk_comb(
                           mk_const("val",[bridge_finty bits,
                               List.hd (tyvars (get_const_type "val"))]), chosen_word) in
                       let branch_goal = mk_imp(concl bitval_eq, mk_eq(rhs, chosen_tm)) in
                       let branch_imp = prove(branch_goal,
                           DISCH_TAC THEN ASM_REWRITE_TAC[FWD_WORD_NE_01]) in
                       let branch_eq = MP branch_imp bitval_eq in
                       let val_eq = TRANS sel_th branch_eq in
                       let row_th = AP_TERM bridge_int_of_num_tm val_eq in
                       (match fwd_elim_row_form row_th with
                        | Some form -> out := (row_th, form) :: !out
                        | None -> ())
                     with _ -> ())
                | None -> ())
           | None -> ())
      | _ -> ()) atoms;
  (List.rev !out, List.rev !flags)
in
(* T11.138.T2: generic cross-residue pair inference, explanation-based
   forced-binary probing and non-binary bound/affine elimination.  Every
   rule is structural over certified bounds, integer rows and the candidate
   modulus; no atom name, literal, target or routine is inspected.  All
   dimensions are capped and any failure returns no rows (fail-closed). *)

let fwd_cross_pair_max_pairs = 64
in
let fwd_cross_pair_max_derived = 64
in
let fwd_forced_binary_max = 64
in
let fwd_nonbinary_max_atoms = 3
in
let fwd_nonbinary_max_rows_each = 4
in
let fwd_nonbinary_max_combos = 64
in
let fwd_pair_tbl_values tbl =
  List.map (fun (a,(lo,hi)) ->
      let lv = match lo with Some(v,_) -> Some v | None -> None in
      let hv = match hi with Some(v,_) -> Some v | None -> None in
      (a,(lv,hv))) tbl
in
let fwd_pair_form_infeasible forms bounds0 assignment =
  match assignment with
  | [] -> false
  | (target,_) :: _ ->
      let bounds = List.fold_left (fun b (a,v) ->
          fwd_cert_bound_set b a (Some v) (Some v)) bounds0 assignment in
      let (_, infeasible) = fwd_cert_interval_narrow forms bounds target in
      infeasible
in
let fwd_cross_pair_infer_rows_raw ?(max_pairs = fwd_cross_pair_max_pairs)
    ?(max_derived = fwd_cross_pair_max_derived)
    rows tbl residual modulus bad_atoms =
  if max_pairs <= 0 || max_derived <= 0 then []
  else if not (Num.is_integer_num modulus) || Num.le_num modulus fwd_zero then []
  else begin
    try
      let existing_forms = List.map snd rows in
      let forms = existing_forms in
      let bounds0 = fwd_pair_tbl_values tbl in
      let is_binary_01 a =
        match fwd_pair_tbl_find tbl a with
        | Some(lv,_), Some(hv,_) ->
            Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
        | _ -> false in
      let residue_of a =
        let k = bridge_lf_coeff a (fst residual) in
        if not (Num.is_integer_num k) || Num.eq_num k fwd_zero then None
        else Some (fwd_mod_norm k modulus) in
      let candidates = List.filter (fun a ->
          is_binary_01 a &&
          (match residue_of a with Some _ -> true | None -> false)) bad_atoms in
      let ordered = fwd_pair_order_atoms tbl candidates in
      let derived = ref [] in
      let pairs_checked = ref 0 in
      let n = List.length ordered in
      let rec i_loop i =
        if i < n && !pairs_checked < max_pairs &&
           List.length !derived < max_derived then begin
          let a = List.nth ordered i in
          let rec j_loop j =
            if j < n && !pairs_checked < max_pairs &&
               List.length !derived < max_derived then begin
              let b = List.nth ordered j in
              let ra = residue_of a and rb = residue_of b in
              let same_residue = match ra, rb with
                | Some x, Some y -> Num.eq_num x y
                | _ -> true in
              if not same_residue then begin
                incr pairs_checked;
                let ats = [a; b] in
                let assignments = fwd_pair_assignments ats in
                let excluded = ref [] in
                let survivors = ref [] in
                List.iter (fun assignment ->
                    if fwd_pair_form_infeasible forms bounds0 assignment then
                      excluded := assignment :: !excluded
                    else begin
                      let vals = List.map snd assignment in
                      let s = fwd_pair_sum_for_values vals in
                      survivors := (vals, s) :: !survivors
                    end) assignments;
                match !survivors with
                | [] -> ()
                | (_, s0) :: rest_surv ->
                    let same_sum =
                      List.for_all (fun (_,s) -> Num.eq_num s s0) rest_surv in
                    if same_sum then begin
                      let fail = ref false in
                      let refutations = ref [] in
                      List.iter (fun assignment ->
                          if not !fail then
                            match fwd_pair_refute_assignment rows tbl assignment with
                            | Some rth ->
                                let vals = List.map snd assignment in
                                refutations := (vals, rth) :: !refutations
                            | None -> fail := true) (List.rev !excluded);
                      if not !fail then begin
                        match fwd_pair_prove_shared_sum rows tbl ats !refutations s0 with
                        | Some(th,form) ->
                            let dup =
                              List.exists (fun f ->
                                  fwd_elim_forms_proportional f form) existing_forms ||
                              List.exists (fun (_,f) ->
                                  fwd_elim_forms_proportional f form) !derived in
                            if not dup then derived := (th,form) :: !derived
                        | None -> ()
                      end
                    end
              end;
              j_loop (j + 1)
            end in
          j_loop (i + 1);
          i_loop (i + 1)
        end in
      i_loop 0;
      List.rev !derived
    with Failure _ -> []
  end
in
let fwd_cross_pair_infer_rows ?(max_pairs = fwd_cross_pair_max_pairs)
    ?(max_derived = fwd_cross_pair_max_derived)
    rows tbl residual modulus bad_atoms =
  let t0 = Sys.time () in
  let res = fwd_cross_pair_infer_rows_raw ~max_pairs ~max_derived
      rows tbl residual modulus bad_atoms in
  fwd_stat_call "cross_pair_infer" (Sys.time () -. t0) (List.length res);
  res
in
let fwd_forced_binary_infer_rows_raw ?(max_facts = fwd_forced_binary_max)
    rows tbl atoms modulus =
  if max_facts <= 0 then []
  else if not (Num.is_integer_num modulus) || Num.le_num modulus fwd_zero then []
  else begin
    try
      let forms = List.map snd rows in
      let bounds0 = fwd_pair_tbl_values tbl in
      let one = fwd_one and zero = fwd_zero in
      let already a v =
        let eq_form = ([(a, one)], Num.minus_num v) in
        List.exists (fun (_,f) ->
            fwd_elim_forms_proportional f eq_form) rows in
      let derived = ref [] in
      let count = ref 0 in
      List.iter (fun a ->
          if !count < max_facts then
            match fwd_pair_tbl_find tbl a with
            | Some(lv,lo_th), Some(hv,hi_th)
              when Num.eq_num lv zero && Num.eq_num hv one ->
                if not (already a zero || already a one) then begin
                  match fwd_cert_probe_binary forms bounds0 a with
                  | Some forced_v ->
                      let excluded = Num.sub_num one forced_v in
                      (match fwd_cert_interval_contradiction rows tbl a excluded with
                       | Some not_eq_th ->
                           (match fwd_cert_force_value_from_contradiction
                                    a forced_v lo_th hi_th not_eq_th with
                            | Some eqth ->
                                (match fwd_elim_row_form eqth with
                                 | Some form ->
                                     let dup =
                                       List.exists (fun (_,f) ->
                                           fwd_elim_forms_proportional f form) rows ||
                                       List.exists (fun (_,f) ->
                                           fwd_elim_forms_proportional f form) !derived in
                                     if not dup then begin
                                       derived := (eqth,form) :: !derived;
                                       incr count
                                     end
                                 | None -> ())
                            | None -> ())
                       | None -> ())
                  | None -> ()
                end
            | _ -> ()) atoms;
      List.rev !derived
    with Failure _ -> []
  end
in
let fwd_forced_binary_infer_rows ?(max_facts = fwd_forced_binary_max)
    rows tbl atoms modulus =
  let t0 = Sys.time () in
  let res = fwd_forced_binary_infer_rows_raw ~max_facts rows tbl atoms modulus in
  fwd_stat_call "forced_binary_infer" (Sys.time () -. t0) (List.length res);
  res
in
let fwd_nonbinary_affine_eliminate_raw rows tbl residual modulus =
  if not (Num.is_integer_num modulus) || Num.le_num modulus fwd_zero then residual
  else begin
    let is_binary_01 a =
      match fwd_pair_tbl_find tbl a with
      | Some(lv,_), Some(hv,_) ->
          Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
      | _ -> false in
    let bad_counts form =
      List.fold_left (fun (tot,nb) (a,k) ->
          if Num.eq_num (Num.mod_num k modulus) fwd_zero then (tot,nb)
          else (tot + 1, nb + (if is_binary_01 a then 0 else 1)))
        (0,0) (fst form) in
    let (base_total, base_nonbin) = bad_counts residual in
    let nonbin = List.filter_map (fun (a,k) ->
        if Num.eq_num (Num.mod_num k modulus) fwd_zero || is_binary_01 a then None
        else Some a) (fst residual) in
    let nonbin = List.fold_left (fun acc a ->
        if List.exists (aconv a) acc then acc else a :: acc) [] nonbin in
    let nonbin = List.rev nonbin in
    let take n l =
      let rec go n l = match n,l with
        | 0,_ | _,[] -> [] | n,x::xs -> x :: go (n-1) xs in go n l in
    let nonbin = take fwd_nonbinary_max_atoms nonbin in
    if nonbin = [] then residual else begin
      let row_forms = List.mapi (fun i (_,f) -> (i,f)) rows in
      let options_for a =
        let cands = List.filter (fun (_,((xs,_))) ->
            let k = bridge_lf_coeff a xs in
            Num.eq_num (Num.abs_num k) fwd_one) row_forms in
        None :: List.map (fun (i,f) -> Some(i,f))
          (take fwd_nonbinary_max_rows_each cands) in
      let opts = List.map options_for nonbin in
      let rec products = function
        | [] -> [[]]
        | grp :: rest ->
            let tails = products rest in
            List.concat (List.map (fun tail ->
                List.map (fun x -> x :: tail) grp) tails) in
      let combos = take fwd_nonbinary_max_combos (products opts) in
      let apply combo =
        try
          let cand = ref residual in
          let ok = ref true in
          List.iter2 (fun a opt ->
              if !ok then begin
                match opt with
                | None -> ()
                | Some(_, row_form) ->
                    let (xs, _) = row_form in
                    let k = bridge_lf_coeff a xs in
                    let rc = bridge_lf_coeff a (fst !cand) in
                    let lam = if Num.lt_num fwd_zero k then rc else Num.minus_num rc in
                    if not (Num.is_integer_num lam) then ok := false
                    else
                      cand := bridge_lf_add !cand
                          (bridge_lf_scale (Num.minus_num lam) row_form)
              end) nonbin combo;
          if !ok then Some !cand else None
        with Failure _ -> None in
      let best = ref None in
      List.iter (fun combo ->
          match apply combo with
          | None -> ()
          | Some cand ->
              let (tot, nb) = bad_counts cand in
              if tot < base_total && nb <= base_nonbin then begin
                let key = (nb, tot) in
                let better = match !best with
                  | None -> true
                  | Some((bn, bt), _, _) -> key < (bn, bt) in
                if better then best := Some(key, cand, combo) end) combos;
      match !best with
      | Some(_, cand, _) -> cand
      | None -> residual
    end
  end
in
let fwd_nonbinary_affine_eliminate rows tbl residual modulus =
  let t0 = Sys.time () in
  let res = fwd_nonbinary_affine_eliminate_raw rows tbl residual modulus in
  let changed = if fwd_elim_form_eq res residual then 0 else 1 in
  fwd_stat_call "nonbinary_affine" (Sys.time () -. t0) changed;
  res
in
(* ------------------------------------------------------------------------- *)
(* T11.138 generic meaning-based mask inference.                             *)
(*                                                                           *)
(* For a word w appearing in a residual atom `&(val (word_and (word K) w))`  *)
(* (or with the operands swapped), find a row defining `&(val w)` whose unit *)
(* coefficient on `&(val w)` pairs with a unique bitval atom                *)
(* `c = &(bitval b)` of coefficient magnitude 2^width.  Using the row and    *)
(* certified bounds (splitting only on the row's other small atoms certified  *)
(* in 0..2 and refuting infeasible assignments through the bounded integer   *)
(* interval plan) prove `w = word_neg(word(bitval p))` for p = b or p = ~b,  *)
(* then add the linear rows `&(val w) = (2^width-1) * &(bitval p)` and, via  *)
(* FWD_MASK_AND_WORD, `&(val (word_and (word K) w)) = &K * &(bitval p)` for  *)
(* each constant K.  No target, modulus, literal or atom name is inspected;  *)
(* every dimension is capped and any failure returns no rows (fail-closed).  *)
(* ------------------------------------------------------------------------- *)

let FWD_VAL_WORD_MASK = prove
 (`!(p:bool). &(val(word_neg(word(bitval p):N word))):int =
     &(2 EXP dimindex(:N) - 1) * &(bitval p)`,
  GEN_TAC THEN
  REWRITE_TAC[INT_VAL_WORD_MASK; GSYM FWD_INT_EXP_PRED_POW])
in
let FWD_INT_SMALL2_CASES = INT_ARITH
 (`!(x:int). &0 <= x /\ x <= &2
     ==> x = &0 \/ (x = &1 \/ x = &2)`)
in
(* T11.138 word-congruence / negation-mask inference support.  Bounded      *)
(* machine-word congruence: two integers in [0, 2^64) differing by a      *)
(* multiple of 2^64 are equal; and a word whose integer value is 0 or 1   *)
(* has the expected negated-mask word_and meaning.  Pure arithmetic/word  *)
(* facts; no atom name, routine or modulus literal is inspected.          *)
let FWD_INT_PEEL_HI = prove
 (`!(x:int) (h:int). x <= h /\ ~(x = h) ==> x <= h - &1`,
  REPEAT GEN_TAC THEN INT_ARITH_TAC)
in
let FWD_INT_PEEL_LO = prove
 (`!(x:int) (l:int). l <= x /\ ~(x = l) ==> l + &1 <= x`,
  REPEAT GEN_TAC THEN INT_ARITH_TAC)
in
let FWD_INT_CONG_EQ_DIFF = prove
 (`!(x:int) (y:int) (n:int) (d:int). x - y = n * d ==> (x == y) (mod n)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[int_congruent] THEN EXISTS_TAC `d:int` THEN
  ASM_REWRITE_TAC[])
in
let FWD_INT_MUL_NZ_ZERO = prove
 (`!(n:int) (k:int). ~(n = &0) /\ n * k = &0 ==> k = &0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MP_TAC (ISPECL [`n:int`; `k:int`; `&0:int`] INT_EQ_MUL_LCANCEL) THEN
  ASM_REWRITE_TAC[INT_MUL_RZERO] THEN MESON_TAC[])
in
let FWD_INT_ZERO_NE_ONE = prove
 (`~((&0:int) = &1)`,
  CONV_TAC INT_REDUCE_CONV)
in
let FWD_INT_ABS_LT_B = prove
 (`!(x:int). --(&18446744073709551616) < x /\ x < &18446744073709551616
     ==> abs x < &18446744073709551616`,
  GEN_TAC THEN INT_ARITH_TAC)
in
let FWD_VAL_WORD_NEG_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_neg(word_neg(word(bitval b):N word)))):int = &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[WORD_NEG_NEG; VAL_WORD_BITVAL])
in
let FWD_VAL_WORD_AND_NEG_BINARY = prove
 (`!(x:N word) (m:num).
     m < 2 EXP dimindex(:N) /\ &(val x):int <= &1
     ==> &(val(word_and (word m:N word) (word_neg x))):int = &m * &(val x)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val (x:N word) <= 1` ASSUME_TAC THENL
   [ MP_TAC (ASSUME `&(val (x:N word)):int <= &1`) THEN
     REWRITE_TAC[INT_OF_NUM_LE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(x:N word) = word 0 \/ (x:N word) = word 1` ASSUME_TAC THENL
   [ ASM_CASES_TAC `val (x:N word) = 0` THENL
      [ DISJ1_TAC THEN ASM_REWRITE_TAC[GSYM VAL_EQ_0] ;
        DISJ2_TAC THEN REWRITE_TAC[GSYM VAL_EQ_1] THEN ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  FIRST_X_ASSUM DISJ_CASES_TAC THEN ASM_REWRITE_TAC[] THENL
   [ ASM_SIMP_TAC[WORD_NEG_0; WORD_AND_0; VAL_WORD_0; INT_MUL_RZERO] ;
     ASM_SIMP_TAC[WORD_NEG_1; WORD_AND_NOT0; VAL_WORD_1; VAL_WORD_EQ; INT_MUL_RID] ])
in
let FWD_VAL_WORD_AND_NEG_BINARY_SYM = prove
 (`!(x:N word) (m:num).
     m < 2 EXP dimindex(:N) /\ &(val x):int <= &1
     ==> &(val(word_and (word_neg x) (word m:N word))):int = &m * &(val x)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_and (word_neg (x:N word)) (word m:N word) =
                word_and (word m:N word) (word_neg x)` SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`word_neg (x:N word)`; `word m:N word`] WORD_AND_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC FWD_VAL_WORD_AND_NEG_BINARY THEN ASM_REWRITE_TAC[])
in
let fwd_mask_max_split_atoms = 3
in
let fwd_mask_max_cases = 27
in
let fwd_mask_max_derived = 32
in
let fwd_mask_debug_enabled () =
  try Sys.getenv_opt "TEKMERION_FWD_MASK_DEBUG" = Some "1"
  with _ -> false
in
let fwd_mask_debug msg =
  if fwd_mask_debug_enabled () then
    (try Printf.eprintf "FWD_MASK_DEBUG: %s\n%!" msg with _ -> ())
in
(* Normalise closed num/int constants without depending on definitions       *) 
(* outside the standalone blocks.                                            *)
let rec fwd_mask_num_const_conv tm =
  if is_comb tm then begin
    let th1 = fwd_mask_num_const_conv (rator tm) in
    let th2 = fwd_mask_num_const_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let th = match rand (concl th) with
      | Comb(Const("int_of_num",_), n)
          when type_of n = `:num` && frees n = [] && not (is_numeral n) ->
          (try
             let nth = NUM_REDUCE_CONV n in
             if aconv (rand (concl nth)) n then th else
               let res = AP_TERM `int_of_num:num->int` nth in
               TRANS th res
           with _ -> th)
      | _ -> th in
    let t = rand (concl th) in
    if type_of t = `:int` && frees t = [] then
      (try
         let nth = INT_REDUCE_CONV t in
         if aconv (rand (concl nth)) t then th else TRANS th nth
       with _ -> th)
    else th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in
    ABS v (fwd_mask_num_const_conv b)
  else REFL tm
in
let fwd_mask_norm_th th =
  CONV_RULE (DEPTH_CONV DIMINDEX_CONV THENC fwd_mask_num_const_conv) th
in
let fwd_mask_val_word t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None
in
let fwd_mask_bitval_bool t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None
in
let fwd_mask_word_const_of_term t =
  match t with
  | Comb(Const("word",_), n) when is_numeral n ->
      (try Some(dest_numeral n) with _ -> None)
  | _ -> None
in
let fwd_mask_word_and_parts t =
  match t with
  | Comb(Comb(Const("word_and",_), a), b) ->
      (match fwd_mask_word_const_of_term a,
             fwd_mask_word_const_of_term b with
       | Some k, None -> Some(k, b, true)
       | None, Some k -> Some(k, a, false)
       | _ -> None)
  | _ -> None
in
let fwd_mask_val_term bits w =
  let tyv = List.hd (tyvars (get_const_type "val")) in
  mk_comb(mk_const("val",[bridge_finty bits, tyv]), w)
in
let fwd_mask_val_atom bits w =
  mk_comb(bridge_int_of_num_tm, fwd_mask_val_term bits w)
in
let fwd_mask_lit n = mk_comb(bridge_int_of_num_tm, mk_numeral n)
in
let fwd_mask_prove_num_side side =
  try prove(side, CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV))
  with _ -> failwith "FWD_MASK_SIDE"
in
let fwd_mask_row_of_th th =
  let thn = fwd_mask_norm_th th in
  match fwd_elim_row_form thn with
  | Some f -> if fwd_lf_zero f then None else Some(thn, f)
  | None -> None
in
let fwd_mask_row_candidates bits va tbl rows =
  List.filter_map (fun (th,((xs,_) as form)) ->
      let kva = bridge_lf_coeff va xs in
      if not (Num.eq_num (Num.abs_num kva) fwd_one) then None else
      let bvals = List.filter_map (fun (a,k) ->
          match fwd_mask_bitval_bool a with
          | Some b when Num.eq_num (Num.abs_num k) (fwd_pow2 bits) ->
              Some(a,b)
          | _ -> None) xs in
      match bvals with
      | [(ca,b)] ->
          let others = List.filter (fun (a,_) ->
              not (aconv a va) && not (aconv a ca)) xs in
          let rec collect acc = function
            | [] -> Some(List.rev acc)
            | (a,k)::rest ->
                if Num.eq_num k fwd_zero then collect acc rest else
                let (lo_opt, hi_opt) = fwd_pair_tbl_find tbl a in
                (match lo_opt, hi_opt with
                 | Some(lv,lth), Some(hv,hth)
                   when Num.is_integer_num lv && Num.is_integer_num hv &&
                        Num.eq_num lv fwd_zero &&
                        (Num.eq_num hv fwd_one || Num.eq_num hv fwd_two) ->
                     collect ((a,lth,hv,hth) :: acc) rest
                 | _ -> None) in
          (match collect [] others with
           | None -> None
           | Some small ->
               let ncases = List.fold_left (fun acc (_,_,hv,_) ->
                   Num.mult_num acc (Num.add_num hv fwd_one)) fwd_one small in
               if List.length small > fwd_mask_max_split_atoms ||
                  Num.lt_num (Num.num_of_int fwd_mask_max_cases) ncases
               then None
               else Some(th,form,ca,b,small))
      | _ -> None) rows
in
let fwd_mask_row_atoms xs =
  List.fold_left (fun acc (a,_) ->
      if List.exists (aconv a) acc then acc else a :: acc) [] xs
in
let fwd_mask_bound_ths tbl atoms pinned =
  List.concat (List.map (fun a ->
      if List.exists (aconv a) pinned then [] else
      let (lo_opt, hi_opt) = fwd_pair_tbl_find tbl a in
      (match lo_opt with Some(_,th) -> [th] | None -> []) @
      (match hi_opt with Some(_,th) -> [th] | None -> [])) atoms)
in
let fwd_mask_leaf rows tbl row_th xs goal assumptions =
  let pinned = List.map (fun (a,_,_) -> a) assumptions in
  let bths = fwd_mask_bound_ths tbl (fwd_mask_row_atoms xs) pinned in
  let ass_ths = List.map (fun (_,_,h) -> h) assumptions in
  let ths = (row_th :: bths) @ ass_ths in
  let proved =
    if List.length ths <= fwd_int_arith_guard_limit then
      (try
         let imp = fwd_prove_imps "fwd_mask_value_case" ths goal in
         Some (List.fold_left (fun acc h -> MP acc h) imp ths)
       with Failure _ -> None)
    else None in
  match proved with
  | Some th -> th
  | None ->
      if assumptions = [] then failwith "FWD_MASK_UNPROVEN" else
      let assignment = List.map (fun (a,v,_) -> (a,v)) assumptions in
      (match fwd_pair_refute_assignment rows tbl assignment with
       | Some rth ->
           let fth =
             List.fold_left (fun acc (_,_,h) -> MP acc h) rth assumptions in
           CONTR goal fth
       | None -> failwith "FWD_MASK_UNPROVEN")
in
let fwd_mask_prove_cases rows tbl row_th xs goal small =
  let rec build idx assumptions =
    if idx = List.length small then
      fwd_mask_leaf rows tbl row_th xs goal assumptions
    else
      let (a, lo_th, hv, hi_th) = List.nth small idx in
      let branch v =
        let eq_tm = mk_eq(a, fwd_mask_lit (Num.num_of_int v)) in
        let h = ASSUME eq_tm in
        build (idx + 1) (assumptions @ [(a, Num.num_of_int v, h)]) in
      if Num.eq_num hv fwd_one then begin
        let disj = MP (SPEC a FWD_INT_BINARY_CASES) (CONJ lo_th hi_th) in
        DISJ_CASES disj (branch 0) (branch 1)
      end else begin
        let disj = MP (SPEC a FWD_INT_SMALL2_CASES) (CONJ lo_th hi_th) in
        let t0 = branch 0 in
        let t1 = branch 1 in
        let t2 = branch 2 in
        let a1 = mk_eq(a, fwd_mask_lit (Num.num_of_int 1)) in
        let a2 = mk_eq(a, fwd_mask_lit (Num.num_of_int 2)) in
        let hd12 = ASSUME (mk_disj(a1, a2)) in
        let t12 = DISJ_CASES hd12 t1 t2 in
        DISJ_CASES disj t0 t12
      end in
  build 0 []
in
let fwd_mask_try_polarity rows tbl row_th form ca b small bits reverse w entries =
  let xs = fst form in
  let B = fwd_pow2 bits in
  let bm1 = Num.sub_num B fwd_one in
  let p = if reverse then mk_neg b else b in
  let mv_base = fwd_mask_norm_th
      (SPEC p (INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_WORD_MASK)) in
  let (mv, mvr) =
    if not reverse then
      let (_, r) = dest_eq (concl mv_base) in (mv_base, r)
    else begin
      let mv1 = CONV_RULE (RAND_CONV (REWRITE_CONV[FWD_BITVAL_NOT])) mv_base in
      let rhs1 = rand (concl mv1) in
      let target = mk_binop `(-):int->int->int` (bridge_int_lit bm1)
          (mk_binop bridge_int_mul_tm (bridge_int_lit bm1) ca) in
      let heq = prove(mk_eq(rhs1, target), CONV_TAC INT_RING) in
      (TRANS mv1 heq, target)
    end in
  let (mvl, _) = dest_eq (concl mv) in
  let mask_word_lem = match fwd_mask_val_word mvl with
    | Some mw -> mw
    | None -> failwith "FWD_MASK_VALUE_SHAPE" in
  fwd_mask_debug "mv ok";
  let va = fwd_mask_val_atom bits w in
  let goal_tm = mk_eq(va, mvr) in
  let goal_th = fwd_mask_prove_cases rows tbl row_th xs goal_tm small in
  fwd_mask_debug "goal_th ok";
  let val_w = fwd_mask_val_term bits w in
  let val_mw = fwd_mask_val_term bits mask_word_lem in
  let val_eq = TRANS goal_th (SYM mv) in
  let num_iff = ISPECL [val_w; val_mw] INT_OF_NUM_EQ in
  let num_eq =
    try EQ_MP num_iff val_eq
    with Failure s ->
      if fwd_mask_debug_enabled () then
        fwd_mask_debug (Printf.sprintf
            "num_eq fail s=%s\n  val_eq=%s\n  iff=%s" s
            (string_of_term (concl val_eq)) (string_of_term (concl num_iff)));
      failwith "FWD_MASK_NUM_EQ" in
  let word_iff = ISPECL [w; mask_word_lem] VAL_EQ in
  let word_eq =
    try EQ_MP word_iff num_eq
    with Failure s ->
      if fwd_mask_debug_enabled () then
        fwd_mask_debug (Printf.sprintf
            "word_eq fail s=%s\n  num_eq=%s\n  iff=%s" s
            (string_of_term (concl num_eq)) (string_of_term (concl word_iff)));
      failwith "FWD_MASK_WORD_EQ" in
  fwd_mask_debug "word_eq ok";
  let value_row = match fwd_mask_row_of_th goal_th with
    | Some r -> r
    | None -> failwith "FWD_MASK_VALUE_ROW" in
  let and_rows = List.map (fun (aK,k,left) ->
      if not (Num.lt_num k B) then failwith "FWD_MASK_CONST_RANGE" else
      let lem0 = INST_TYPE [bridge_finty bits,`:N`]
          (if left then FWD_MASK_AND_WORD else FWD_MASK_AND_WORD_SYM) in
      let lem = fwd_mask_norm_th (SPECL [p; w; mk_numeral k] lem0) in
      let (ant,_) = dest_imp (concl lem) in
      let (side, eqprem) = dest_conj ant in
      let side_th = fwd_mask_prove_num_side side in
      if not (aconv eqprem (concl word_eq)) then
        failwith "FWD_MASK_WORD_EQ" else
      let and_th = MP lem (CONJ side_th word_eq) in
      let (alhs,_) = dest_eq (concl and_th) in
      if not (aconv alhs aK) then failwith "FWD_MASK_AND_ATOM" else
      let and_th = if reverse then begin
          let and1 = CONV_RULE (RAND_CONV (REWRITE_CONV[FWD_BITVAL_NOT])) and_th in
          let rhs1 = rand (concl and1) in
          let target = mk_binop `(-):int->int->int` (bridge_int_lit k)
              (mk_binop bridge_int_mul_tm (bridge_int_lit k) ca) in
          let heq = prove(mk_eq(rhs1, target), CONV_TAC INT_RING) in
          TRANS and1 heq
        end else and_th in
      match fwd_mask_row_of_th and_th with
      | Some r -> r
      | None -> failwith "FWD_MASK_AND_ROW") entries in
  fwd_mask_debug "and_rows ok";
  value_row :: and_rows
in
let fwd_mask_infer_rows_raw ?(max_derived = fwd_mask_max_derived)
    rows tbl bad_atoms =
  if max_derived <= 0 then [] else
  try
    let existing = List.map snd rows in
    let derived = ref [] in
    let is_dup form =
      List.exists (fun f -> fwd_elim_forms_proportional f form) existing ||
      List.exists (fun (_,f) -> fwd_elim_forms_proportional f form) !derived in
    let add_row (th,form) =
      if List.length !derived < max_derived && not (is_dup form) then
        derived := (th,form) :: !derived in
    let groups = ref [] in
    List.iter (fun a ->
        match fwd_mask_val_word a with
        | Some wand ->
            (match fwd_mask_word_and_parts wand with
             | Some(k,w,left) ->
                 let rec upd = function
                   | [] -> [(w,[(a,k,left)])]
                   | (w0,es)::rest when aconv w0 w ->
                       (w0, es @ [(a,k,left)]) :: rest
                   | g::rest -> g :: upd rest in
                 groups := upd !groups
             | None -> ())
        | None -> ()) bad_atoms;
    if fwd_mask_debug_enabled () then
      fwd_mask_debug (Printf.sprintf "bad=%d groups=%d atoms=[%s]"
          (List.length bad_atoms) (List.length !groups)
          (String.concat "; " (List.map string_of_term bad_atoms)));
    List.iter (fun (w, entries) ->
        let bits = bridge_word_width (type_of w) in
        let B = fwd_pow2 bits in
        let entries = List.filter (fun (_,k,_) -> Num.lt_num k B) entries in
        fwd_mask_debug (Printf.sprintf "word bits=%d entries=%d total=%d"
            bits (List.length entries) (List.length !groups));
        if entries <> [] && List.length !derived < max_derived then begin
          let va = fwd_mask_val_atom bits w in
          let cands = fwd_mask_row_candidates bits va tbl rows in
          fwd_mask_debug (Printf.sprintf "row_candidates=%d"
              (List.length cands));
          let added_before = List.length !derived in
          let rec try_cands = function
            | [] -> ()
            | (row_th, form, ca, b, small) :: rest ->
                if List.length !derived > added_before then ()
                else begin
                  let attempt reverse =
                    try
                      let new_rows =
                        fwd_mask_try_polarity rows tbl row_th form ca b small
                          bits reverse w entries in
                      fwd_mask_debug (Printf.sprintf
                          "polarity reverse=%b rows=%d" reverse
                          (List.length new_rows));
                      List.iter add_row new_rows
                    with Failure s ->
                      fwd_mask_debug (Printf.sprintf
                          "polarity reverse=%b failed: %s" reverse s) in
                  attempt false;
                  if List.length !derived = added_before then attempt true;
                  if List.length !derived = added_before then try_cands rest
                end in
          try_cands cands
        end) !groups;
    List.rev !derived
  with Failure s ->
    fwd_mask_debug ("raw failure: " ^ s);
    []
in
let fwd_mask_infer_rows ?(max_derived = fwd_mask_max_derived)
    rows tbl bad_atoms =
  let t0 = Sys.time () in
  let res = fwd_mask_infer_rows_raw ~max_derived rows tbl bad_atoms in
  fwd_stat_call "mask_infer" (Sys.time () -. t0) (List.length res);
  res
in
(* END FWD_WORD_STANDALONE *)

let FWD_OF_NUM_ADD = prove
 (`!m n:num. (&(m + n):int) = &m + &n`,
  REWRITE_TAC[INT_OF_NUM_ADD])
in
let FWD_OF_NUM_MUL = prove
 (`!m n:num. (&(m * n):int) = &m * &n`,
  REWRITE_TAC[INT_OF_NUM_MUL])
in
let rec fwd_push_of_num_conv tm =
  if is_comb tm then begin
    let th1 = fwd_push_of_num_conv (rator tm) in
    let th2 = fwd_push_of_num_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let t = rand (concl th) in
    match t with
    | Comb(Const("int_of_num",_), Comb(Comb(Const("+",_),a),b))
        when type_of a = `:num` ->
        let pth = ISPECL [a;b] FWD_OF_NUM_ADD in
        let pth' = CONV_RULE (RAND_CONV fwd_push_of_num_conv) pth in
        TRANS th pth'
    | Comb(Const("int_of_num",_), Comb(Comb(Const("*",_),a),b))
        when type_of a = `:num` ->
        let pth = ISPECL [a;b] FWD_OF_NUM_MUL in
        let pth' = CONV_RULE (RAND_CONV fwd_push_of_num_conv) pth in
        TRANS th pth'
    | _ -> th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in
    ABS v (fwd_push_of_num_conv b)
  else REFL tm
in
let fwd_val_hi_le atom w =
  if type_of w = `:int64` then ISPEC w FWD_VAL_HI_64
  else begin
    let bits = bridge_word_width (type_of w) in
    let hi = Num.sub_num (fwd_pow2 bits) fwd_one in
    let h = fwd_norm_th (BRIDGE_BOUND_VAL_HI w) in
    let goal = mk_binop `(<=):int->int->bool` atom (bridge_int_lit hi) in
    let th = fwd_prove_imps "fwd_val_hi_le" [h] goal in
    MP th h
  end
in
(* bounds table: atom -> (lower option, upper option), each (value, theorem).
   Lower theorem proves `lit v <= atom`; upper theorem proves `atom <= lit v`. *)

let fwd_tbl_find tbl t =
  try snd (List.find (fun (u,_) -> aconv u t) tbl)
  with Not_found -> (None,None)
in
let fwd_tbl_set tbl t e =
  (t,e) :: List.filter (fun (u,_) -> not (aconv u t)) tbl
in
let fwd_initial_tbl atoms =
  List.fold_left (fun tbl t ->
    match t with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
        let lo = (fwd_zero, BRIDGE_BOUND_NONNEG t) in
        let hi = (fwd_one, BRIDGE_BOUND_BITVAL_HI t) in
        fwd_tbl_set tbl t (Some lo, Some hi)
    | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) ->
        let bits = bridge_word_width (type_of w) in
        let hi_v = Num.sub_num (fwd_pow2 bits) fwd_one in
        let lo = (fwd_zero, BRIDGE_BOUND_NONNEG t) in
        let hi = (hi_v, fwd_val_hi_le t w) in
        fwd_tbl_set tbl t (Some lo, Some hi)
    | Comb(Const("int_of_num",_),_) ->
        let lo = (fwd_zero, BRIDGE_BOUND_NONNEG t) in
        fwd_tbl_set tbl t (Some lo, None)
    | _ -> tbl) [] atoms
in
let fwd_contra_ref = ref (None : thm option)
in
let fwd_bound_tgt atom side v =
  if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) atom
  else BRIDGE_INT_LE atom (bridge_int_lit v)
in
let fwd_prove_bound atom ths side v =
  let goal = fwd_bound_tgt atom side v in
  let th = fwd_prove_imps "fwd_prove_bound" ths goal in
  List.fold_left (fun acc h -> MP acc h) th ths
in
let fwd_contradiction lo_th hi_th lo hi =
  if not (Num.lt_num hi lo) then failwith "fwd_contradiction: not contradictory" else
  let th = fwd_guarded_int_arith "fwd_contradiction" [lo_th; hi_th] `F` in
  let fth = List.fold_left (fun acc h -> MP acc h) th [lo_th; hi_th] in
  fwd_contra_ref := Some fth;
  failwith "FWD_REAL_CONTRADICTION"
in
(* bounds of the rest of a row on one side; side 0 = lower, 1 = upper. *)
let fwd_rest_bounds tbl xs c a side =
  List.fold_left (fun acc (x,k) ->
    if aconv x a || Num.eq_num k fwd_zero then acc else
    match acc with
    | None -> None
    | Some (v,ths) ->
        let (lo,hi) = fwd_tbl_find tbl x in
        let positive = Num.lt_num fwd_zero k in
        let needs_lo = if side = 0 then positive else not positive in
        let bnd = if needs_lo then lo else hi in
        (match bnd with
         | None -> None
         | Some(bv,bth) ->
             Some(Num.add_num v (Num.mult_num k bv), bth :: ths)))
    (Some(c,[])) xs
in
let fwd_try_row tbl th (xs,c) changed =
  List.fold_left (fun tbl (a,k) ->
    if Num.eq_num k fwd_zero then tbl else
    let rest_lo = fwd_rest_bounds tbl xs c a 0 in
    let rest_hi = fwd_rest_bounds tbl xs c a 1 in
    let tbl = ref tbl in
    (* lower bound on a *)
    let tbl = match rest_lo, rest_hi with
      | Some(rlo,rlo_ths), Some(rhi,rhi_ths) ->
          let positive = Num.lt_num fwd_zero k in
          let (qlo,lo_ths) = if positive then
              (Num.div_num (Num.minus_num rhi) k, rhi_ths)
            else
              (Num.div_num (Num.minus_num rlo) k, rlo_ths) in
          let (qhi,hi_ths) = if positive then
              (Num.div_num (Num.minus_num rlo) k, rlo_ths)
            else
              (Num.div_num (Num.minus_num rhi) k, rhi_ths) in
          let alo = Num.ceiling_num qlo and ahi = Num.floor_num qhi in
          let (lo_cur,hi_cur) = fwd_tbl_find !tbl a in
          let tbl1 =
            match lo_cur with
            | Some(lv,_) when Num.le_num alo lv ->
                (match hi_cur with
                 | Some(hv,hth) when Num.lt_num hv alo ->
                     let lo_th = fwd_prove_bound a (th :: lo_ths) 0 alo in
                     fwd_contradiction lo_th hth alo hv
                 | _ -> !tbl)
            | _ ->
                let lo_th = fwd_prove_bound a (th :: lo_ths) 0 alo in
                (match hi_cur with
                 | Some(hv,hth) when Num.lt_num hv alo ->
                     fwd_contradiction lo_th hth alo hv
                 | _ -> ());
                changed := true;
                let (l0,h0) = fwd_tbl_find !tbl a in
                fwd_tbl_set !tbl a (Some(alo,lo_th), h0) in
          let (lo_cur2,hi_cur2) = fwd_tbl_find tbl1 a in
          let tbl2 =
            match hi_cur2 with
            | Some(hv,_) when Num.le_num hv ahi ->
                (match lo_cur2 with
                 | Some(lv,lth) when Num.lt_num ahi lv ->
                     let hi_th = fwd_prove_bound a (th :: hi_ths) 1 ahi in
                     fwd_contradiction lth hi_th lv ahi
                 | _ -> tbl1)
            | _ ->
                let hi_th = fwd_prove_bound a (th :: hi_ths) 1 ahi in
                (match lo_cur2 with
                 | Some(lv,lth) when Num.lt_num ahi lv ->
                     fwd_contradiction lth hi_th lv ahi
                 | _ -> ());
                changed := true;
                let (l1,_) = fwd_tbl_find tbl1 a in
                fwd_tbl_set tbl1 a (l1, Some(ahi,hi_th)) in
          tbl2
      | _ -> !tbl in
    tbl) tbl xs
in
let fwd_propagate_last_tbl :
    (term * ((Num.num * thm) option * (Num.num * thm) option)) list ref = ref []
in
(* T11.138 implication rows: linear inequalities `0 <= form` (derived
   big-M rows for condition bit-valued atoms).  They tighten bounds during
   propagation and are available to the guarded certificate engine without
   entering the equality-row algebra (they are not equations).  The list is
   attempt-scoped and cleared with the other scratch state. *)
let fwd_implication_rows :
    (thm * ((term * Num.num) list * Num.num)) list ref = ref []
in
let fwd_ineq_form_of_thm th =
  match concl th with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb -> Some (bridge_lf_add fb (bridge_lf_neg fa))
       | _ -> None)
  | _ -> None
in
(* Propagate one linear inequality `0 <= sum k_i x_i + c` into the bounds
   table.  For each coefficient of positive sign it derives a lower bound on
   that atom using an upper bound for the rest of the linear form; for a
   negative coefficient it derives an upper bound.  Every derived bound is
   replayed in the kernel from the inequality theorem and the bounds used,
   so its hypotheses are exactly the union of those premises.  Missing
   bounds simply skip that direction (fail-closed). *)
let fwd_try_ineq_row tbl th (xs,c) changed =
  List.fold_left (fun tbl (a,k) ->
      if Num.eq_num k fwd_zero then tbl else
      let rest = ref [] in
      let ok = ref true in
      List.iter (fun (x,kx) ->
          if not !ok || aconv x a || Num.eq_num kx fwd_zero then ()
          else begin
            let (lo,hi) = fwd_tbl_find tbl x in
            let bnd =
              if Num.lt_num fwd_zero kx then
                (match hi with Some(hv,hth) -> Some(hv,hth) | None -> None)
              else
                (match lo with Some(lv,lth) -> Some(lv,lth) | None -> None) in
            match bnd with
            | None -> ok := false
            | Some(bv,bth) -> rest := (kx,bv,bth) :: !rest
          end) xs;
      if not !ok then tbl else begin
        let rmax = List.fold_left (fun acc (kx,bv,_) ->
            Num.add_num acc (Num.mult_num kx bv)) c !rest in
        let used_ths = th :: List.map (fun (_,_,bth) -> bth) !rest in
        let tbl = ref tbl in
        let try_update side bound_v =
          let goal =
            if side = 0 then BRIDGE_INT_LE (bridge_int_lit bound_v) a
            else BRIDGE_INT_LE a (bridge_int_lit bound_v) in
          let (lo_cur,hi_cur) = fwd_tbl_find !tbl a in
          let needs =
            if side = 0 then
              (match lo_cur with
               | Some(lv,_) -> Num.lt_num lv bound_v
               | None -> true)
            else
              (match hi_cur with
               | Some(hv,_) -> Num.lt_num bound_v hv
               | None -> true) in
          if needs then begin
            let thb =
              try Some (List.fold_left (fun acc h -> MP acc h)
                  (fwd_prove_imps "fwd_ineq_prop" used_ths goal) used_ths)
              with Failure _ -> None in
            match thb with
            | None -> ()
            | Some bth ->
                (match side, lo_cur, hi_cur with
                 | 0, _, Some(hv,hth) when Num.lt_num hv bound_v ->
                     fwd_contradiction bth hth bound_v hv
                 | 1, Some(lv,lth), _ when Num.lt_num bound_v lv ->
                     fwd_contradiction lth bth lv bound_v
                 | 0, _, _ ->
                     changed := true;
                     let (_,h_cur) = fwd_tbl_find !tbl a in
                     tbl := fwd_tbl_set !tbl a (Some(bound_v,bth), h_cur)
                 | 1, _, _ ->
                     changed := true;
                     let (l_cur,_) = fwd_tbl_find !tbl a in
                     tbl := fwd_tbl_set !tbl a (l_cur, Some(bound_v,bth))
                 | _ -> ())
          end in
        if Num.lt_num fwd_zero k then begin
          let lo_v = Num.ceiling_num
              (Num.div_num (Num.minus_num rmax) k) in
          try_update 0 lo_v
        end else begin
          let hi_v = Num.floor_num
              (Num.div_num (Num.minus_num rmax) k) in
          try_update 1 hi_v
        end;
        !tbl
      end) tbl xs
in
let fwd_propagate rows tbl0 =
  let rec loop tbl it =
    fwd_propagate_last_tbl := tbl;
    if it > 1000 then failwith "fwd_propagate: iteration limit" else
    let changed = ref false in
    let tbl' = List.fold_left (fun tbl (th,form) ->
        fwd_try_row tbl th form changed) tbl rows in
    let tbl' =
      if !fwd_implication_rows = [] then tbl'
      else List.fold_left (fun tbl (th,form) ->
          fwd_try_ineq_row tbl th form changed) tbl' !fwd_implication_rows in
    if !changed then loop tbl' (it+1) else tbl'
  in loop tbl0 0
in
let fwd_initial_rows asl =
  List.filter_map (fun (_,th) ->
    match bridge_lf_row_of_thm th with
    | Some f when not (fwd_lf_zero f) -> Some(th,f)
    | _ -> None) asl
in
let fwd_bool_ty = type_of `T`
in
let fwd_int_ty = type_of `(&0:int)`
in
let fwd_bool_fact_rows asl =
  let mkrow th h =
    let hi = AP_TERM `int_of_num:num->int` h in
    match bridge_lf_row_of_thm hi with
    | Some f when not (fwd_lf_zero f) -> Some(hi,f)
    | _ -> None in
  List.filter_map (fun (_,th) ->
    let t = concl th in
    if type_of t <> fwd_bool_ty then None else
    match t with
    | Comb(Const("~",_), b) when type_of b = fwd_bool_ty ->
        mkrow th (MP (SPEC b FWD_BITVAL_FALSE) th)
    | Var _ ->
        mkrow th (MP (SPEC t FWD_BITVAL_TRUE) th)
    | _ -> None) asl
in
let fwd_ineq_ths asl =
  List.filter_map (fun (_,th) ->
    match concl th with
    | Comb(Comb(Const("int_le",_),a),b) when type_of a = fwd_int_ty ->
        Some th
    | Comb(Comb(Const("int_lt",_),a),b) when type_of a = fwd_int_ty ->
        Some th
    | _ -> None) asl
in
let fwd_collect_atoms rows =
  setify (List.concat (List.map (fun (_,(xs,_)) -> List.map fst xs) rows))
in
let fwd_forced_eqs tbl atoms =
  List.filter_map (fun a ->
    let (lo,hi) = fwd_tbl_find tbl a in
    match lo,hi with
    | Some(lv,lth), Some(hv,hth) when Num.eq_num lv hv ->
        let goal = mk_eq(a, bridge_int_lit lv) in
        let th = fwd_prove_imps "fwd_forced_eqs" [lth; hth] goal in
        let eqth = List.fold_left (fun acc h -> MP acc h) th [lth; hth] in
        Some(a,lv,eqth)
    | _ -> None) atoms
in
(* Solver: express goal form as a rational linear combination of row forms. *)
let fwd_combo_addc xs key k =
  if Num.eq_num k fwd_zero then xs else
  let rec go acc = function
    | [] -> List.rev ((key,k)::acc)
    | (s,j)::rest when s = key ->
        let j' = Num.add_num j k in
        if Num.eq_num j' fwd_zero then List.rev_append acc rest
        else List.rev_append acc ((s,j')::rest)
    | p::rest -> go (p::acc) rest in
  go [] xs
in
let fwd_combo_add xs ys =
  List.fold_left (fun a (k,j) -> fwd_combo_addc a k j) xs ys
in
let fwd_combo_scale k xs =
  if Num.eq_num k fwd_zero then []
  else List.map (fun (i,j) -> (i, Num.mult_num k j)) xs
in
let fwd_solve_linear_raw goal rows =
  let reduce f cb basis =
    List.fold_left (fun (f,cb) (p,bf,bcb) ->
        let coeff = bridge_lf_coeff p (fst f) in
        if Num.eq_num coeff fwd_zero then (f,cb) else
        let pc = bridge_lf_coeff p (fst bf) in
        if Num.eq_num pc fwd_zero then (f,cb) else
        let alpha = Num.div_num coeff pc in
        let f' = bridge_lf_add f (bridge_lf_scale (Num.minus_num alpha) bf) in
        let cb' = fwd_combo_add cb
                    (fwd_combo_scale (Num.minus_num alpha) bcb) in
        (f',cb')) (f,cb) basis in
  let basis = ref [] in
  List.iteri (fun i f ->
      let (fr,cr) = reduce f [(i, fwd_one)] !basis in
      if not (fwd_lf_zero fr) then begin
        let pivot = fst (List.hd (fst fr)) in
        basis := !basis @ [(pivot,fr,cr)]
      end) rows;
  let (res,cb) = reduce goal [] !basis in
  if not (fwd_lf_zero res) then
    failwith "FWD_REAL: target is not in the linear span of decoded rows";
  let lcm a b =
    if Num.eq_num a fwd_zero || Num.eq_num b fwd_zero then fwd_zero
    else let g = gcd_num a b in Num.div_num (Num.mult_num a b) g in
  let den = List.fold_left (fun acc (_,q) ->
      let (_,d) = numdom q in lcm acc (Num.abs_num d)) fwd_one cb in
  List.filter_map (fun (i,q) ->
      let (n,d) = numdom q in
      let w = Num.mult_num n (Num.div_num den d) in
      if Num.eq_num w fwd_zero then None
      else if not (Num.is_integer_num w) then
        failwith "FWD_REAL: non-integral certificate weight"
      else Some(i,w)) cb
in
(* Content-addressed memo for exact rational linear weights.  The key is the
   exact goal form and ordered row-form list, checked by structural linear-
   form equality; the stored weights are pure integers, so no premises are
   involved and the final combination is still replayed from current rows. *)
let fwd_solve_linear_cache_max = 32
in
let fwd_solve_linear_cache :
    (int, (((term * Num.num) list * Num.num) *
          ((term * Num.num) list * Num.num) list *
          (int * Num.num) list) list) Hashtbl.t = Hashtbl.create 16
in
let fwd_solve_linear_cache_size = ref 0
in
let fwd_solve_linear_cache_reset () =
  Hashtbl.clear fwd_solve_linear_cache;
  fwd_solve_linear_cache_size := 0
in
let fwd_solve_linear goal rows =
  let h = Hashtbl.hash_param 12 192 (goal, rows) in
  let hit =
    match Hashtbl.find_opt fwd_solve_linear_cache h with
    | None -> None
    | Some entries ->
        List.find_opt (fun (g0, rs0, _) ->
            List.length rs0 = List.length rows &&
            (g0 == goal || fwd_elim_form_eq g0 goal) &&
            List.for_all2 (fun a b -> a == b || fwd_elim_form_eq a b)
              rs0 rows) entries in
  match hit with
  | Some (_, _, weights) ->
      fwd_stat_add "solve_linear_cache_hit" 1;
      weights
  | None ->
      fwd_stat_add "solve_linear_cache_miss" 1;
      let t0 = Sys.time () in
      let weights = fwd_solve_linear_raw goal rows in
      fwd_stat_call "solve_linear" (Sys.time () -. t0) (List.length weights);
      if !fwd_solve_linear_cache_size >= fwd_solve_linear_cache_max then
        fwd_solve_linear_cache_reset ();
      let entries =
        match Hashtbl.find_opt fwd_solve_linear_cache h with
        | Some e -> e | None -> [] in
      Hashtbl.replace fwd_solve_linear_cache h
        ((goal, rows, weights) :: entries);
      incr fwd_solve_linear_cache_size;
      weights
in
(* Detect linear inconsistency of a row system by rational elimination.
   A row reducing to a nonzero constant gives an integer combination of
   rows proving `&0 = &1`; the returned theorem is a kernel-checked `F`
   whose hypotheses are the rows used.  Returns None if consistent. *)
let fwd_linear_rows_contradiction rows =
  let reduce f cb basis =
    List.fold_left (fun (f, cb) (p, bf, bcb) ->
        let coeff = bridge_lf_coeff p (fst f) in
        if Num.eq_num coeff fwd_zero then (f, cb) else
        let pc = bridge_lf_coeff p (fst bf) in
        if Num.eq_num pc fwd_zero then (f, cb) else
        let alpha = Num.div_num coeff pc in
        let f' = bridge_lf_add f (bridge_lf_scale (Num.minus_num alpha) bf) in
        let cb' = fwd_combo_add cb
            (fwd_combo_scale (Num.minus_num alpha) bcb) in
        (f', cb')) (f, cb) basis in
  let basis = ref [] in
  let result = ref None in
  List.iteri (fun i r ->
      if !result = None then begin
        let f = snd r in
        let (fr, cr) = reduce f [(i, fwd_one)] !basis in
        if not (fwd_lf_zero fr) then begin
          match fst fr with
          | [] ->
              let lcm a b =
                if Num.eq_num a fwd_zero || Num.eq_num b fwd_zero then
                  fwd_zero
                else Num.div_num (Num.mult_num a b) (gcd_num a b) in
              let den = List.fold_left (fun acc (_, q) ->
                  let (_, d) = numdom q in
                  lcm acc (Num.abs_num d)) fwd_one cr in
              let weights = List.filter_map (fun (i, q) ->
                  let (n, d) = numdom q in
                  let w = Num.mult_num n (Num.div_num den d) in
                  if Num.eq_num w fwd_zero then None
                  else Some (i, w)) cr in
              let pieces = List.filter_map (fun (i, k) ->
                  if Num.eq_num k fwd_zero then None else
                  let th = fst (List.nth rows i) in
                  if Num.lt_num k fwd_zero then
                    Some (fwd_eq_scale (SYM th) (Num.minus_num k))
                  else Some (fwd_eq_scale th k)) weights in
              let combined = match pieces with
                | [] -> failwith "FWD_REAL: empty linear combination"
                | p0 :: ps -> List.fold_left fwd_eq_add p0 ps in
              let g01 = mk_eq(bridge_int_lit fwd_zero,
                              bridge_int_lit fwd_one) in
              let imp = fwd_prove_imps "fwd_linear_inconsistency"
                  [combined] g01 in
              let th01 = MP imp combined in
              let fth = MP (NOT_ELIM FWD_INT_ZERO_NE_ONE) th01 in
              result := Some fth
          | (pivot, _) :: _ ->
              basis := !basis @ [(pivot, fr, cr)]
        end
      end) rows;
  !result
in
let fwd_quotient pnum residual =
  let (xs,c) = residual in
  let div_chk k =
    let q = Num.quo_num k pnum in
    if not (Num.eq_num (Num.mod_num k pnum) fwd_zero) ||
       not (Num.eq_num (Num.mult_num q pnum) k) then
      failwith "FWD_REAL: residual is not a multiple of the modulus";
    if Num.lt_num q fwd_zero then
      failwith "FWD_REAL: quotient residual has a negative coefficient";
    q in
  let xq = List.filter_map (fun (a,k) ->
      let q = div_chk k in
      if Num.eq_num q fwd_zero then None else Some(a,q)) xs in
  let cq = div_chk c in
  (xq, cq)
in
(* Build a num expression from a linear form whose atoms are &(num term). *)
let fwd_num_of_atom atom =
  match atom with
  | Comb(Const("int_of_num",_), n) -> n
  | _ -> failwith "FWD_REAL: non-int_of_num atom in quotient"
in
let fwd_num_lin_term (xs,c) =
  let terms = List.filter_map (fun (a,k) ->
      if Num.eq_num k fwd_zero then None else
      let n = fwd_num_of_atom a in
      let t = if Num.eq_num k fwd_one then n
              else mk_binop `(*):num->num->num` (mk_numeral k) n in
      Some t) xs in
  let terms = if Num.eq_num c fwd_zero then terms else terms @ [mk_numeral c] in
  match terms with
  | [] -> `0`
  | t::ts -> List.fold_left (fun a b -> mk_binop `(+):num->num->num` a b) t ts
in
(* build combined theorem for weights over rows (th, form) *)
let fwd_combine_theorems rows weights =
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k fwd_zero then None else
      let th = fst (List.nth rows i) in
      if Num.lt_num k fwd_zero then
        Some (fwd_eq_scale (SYM th) (Num.minus_num k))
      else
        Some (fwd_eq_scale th k)) weights in
  match pieces with
  | [] -> failwith "FWD_REAL: empty linear combination"
  | p0 :: ps -> List.fold_left (fun acc p -> fwd_eq_add acc p) p0 ps
in
let FWD_FACTOR_SPLIT = prove
 (`!p q r b:num. ((q * p + r) * b) MOD p = (r * b) MOD p`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `(q * p + r) * b = (q * b) * p + r * b`
    (fun th -> REWRITE_TAC[th; CONJUNCT1 MOD_MULT_ADD]) THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_AC])
in
let FWD_MOD_UNIQ_CURRY = prove
 (`!p r a Q W:num. 0 < p ==> r * a = Q * p + W ==> W < p ==> (r * a) MOD p = W`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `Q:num` THEN ASM_REWRITE_TAC[])
in
let FWD_LE_FALSE_LT = prove
 (`!x y:int. (x <= y ==> F) <=> y < x`,
  REPEAT GEN_TAC THEN REWRITE_TAC[INT_NOT_LE])
in
let FWD_LT_LT = prove
 (`!x y:num. ((&x:int) < &y) <=> x < y`,
  REWRITE_TAC[INT_OF_NUM_LT])
in
let FWD_WORD_FLAG_TRUE = prove
 (`!b:bool. ~((if b then (word 1:int64) else word 0) = word 0) <=> b`,
  GEN_TAC THEN ASM_CASES_TAC `b:bool` THEN ASM_REWRITE_TAC[WORD_NE_10])
in
(* Try to prove a single atom is 0 or 1 from a depth-limited closure of
   equalities and interval bounds using INT_ARITH.  This is generic: no atom
   names are inspected; the closure is grown by shared atoms. *)
let fwd_row_atoms (th, (xs, _)) =
  ignore th; List.map fst xs
in
(* Prove a single atom of an arithmetic accumulator row is 0 or 1 from a
   depth-limited closure of equalities and interval bounds.  No atom names or
   constants are inspected: the closure grows only by shared atoms. *)
let fwd_extra_ineq_ths = ref ([] : thm list)
in
let fwd_linear_select_flags = ref ([] : term list)
in
(* Transaction-scoped scratch references (T11.126.4).  These refs belong to
   one close-attempt lifetime, not to the process: a completed or failed
   attempt must not retain proof-context theorems past its scope.  Clearing
   them at source removes the retaining references without relying on a
   forced major GC. *)
let fwd_clear_attempt_refs () =
  fwd_contra_ref := None;
  fwd_extra_ineq_ths := [];
  fwd_linear_select_flags := [];
  fwd_implication_rows := []
in
let fwd_try_force_atom rows tbl target max_rows =
  let fwd_fa_t0 = Sys.time () in
  let max_rows = max max_rows 24 in
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier)
            (fwd_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with
          | 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map fwd_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] 6 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map fwd_row_atoms selected)) in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = fwd_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths @ !fwd_extra_ineq_ths in
  let try_val v =
    let goal = mk_eq(target, bridge_int_lit v) in
    try
      let th = fwd_prove_imps "fwd_try_force_atom" ths goal in
      Some (List.fold_left (fun acc h -> MP acc h) th ths)
    with Failure s ->
      if fwd_has_prefix "FWD_ARITH_GUARD" s then raise (Failure s) else None in
  let rows_forms = List.map snd selected in
  let bounds_list = List.map (fun a ->
      let (lo,hi) = fwd_tbl_find tbl a in
      (a, ((match lo with Some(v,_) -> Some v | None -> None),
           (match hi with Some(v,_) -> Some v | None -> None)))) atoms in
  let res =
    match fwd_cert_decide_atom rows_forms bounds_list target with
    | ("decided", Some v, _) when Num.eq_num v fwd_zero || Num.eq_num v fwd_one ->
        (match try_val v with
         | Some th -> ("forced", Some v, Some th, "")
         | None -> ("refused", None, None, Printf.sprintf
             "FWD_UNCERTIFIABLE_ATOM: decided target %s but kernel certificate failed"
             (Num.string_of_num v)))
    | ("decided", Some v, _) ->
        ("refused", None, None, Printf.sprintf
          "FWD_UNCERTIFIABLE_ATOM: target decided to non-binary value %s"
          (Num.string_of_num v))
    | ("binary", Some lo, Some hi) ->
        ("refused", None, None, Printf.sprintf
          "FWD_UNCERTIFIABLE_ATOM: target range %s..%s is binary but not a singleton 0/1 for %s"
          (Num.string_of_num lo) (Num.string_of_num hi) (string_of_term target))
    | ("uncertifiable", lo, hi) ->
        ("refused", None, None, Printf.sprintf
          "FWD_UNCERTIFIABLE_ATOM: target is not certified binary (range %s..%s)"
          (match lo with None -> "?" | Some v -> Num.string_of_num v)
          (match hi with None -> "?" | Some v -> Num.string_of_num v))
    | _ ->
        ("refused", None, None,
         "FWD_UNCERTIFIABLE_ATOM: integer interval closure is infeasible") in
  let derived = match res with ("forced", _, _, _) -> 1 | _ -> 0 in
  fwd_stat_call "force_atom" (Sys.time () -. fwd_fa_t0) derived;
  res
in
(* Bounded aggregate for residual binary bitval atoms: grow a bounded
   carry-row closure around the target, probe whether the integer interval
   propagation refutes one of the two 0/1 values, and prove the forced
   equality through the guarded linear/integrality certificate engine.  No
   atom names, literals or targets are inspected; every attempt is bounded
   by the caps below and any failure falls back to the caller's refusal. *)
let fwd_binary_probe_cap = 24
in
let fwd_binary_probe_rows = 24
in
let fwd_binary_probe_fuel = 6
in
let fwd_binary_probe_closure rows target max_rows =
  let max_rows = max max_rows 24 in
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier)
            (fwd_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with
          | 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map fwd_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  grow [target] [] fwd_binary_probe_fuel
in
let fwd_try_prove_binary_force rows tbl target max_rows =
  match fwd_tbl_find tbl target with
  | (Some(lv,lo_th), Some(hv,hi_th)) when Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one ->
      (* Fast bounded full-row integer interval contradiction: if pinning one *)
      (* 0/1 value makes exact integer interval propagation inconsistent,    *)
      (* replay the compact provenance DAG through the guarded certificate   *)
      (* engine and derive the forced equality via binary cases.            *)
      let full_interval_attempt =
        let try_pin pin =
          match fwd_cert_interval_contradiction rows tbl target pin with
          | None -> None
          | Some not_eq_th ->
              let v = Num.sub_num fwd_one pin in
              (match fwd_cert_force_value_from_contradiction
                       target v lo_th hi_th not_eq_th with
               | Some eqth -> Some (v, eqth)
               | None -> None) in
        match try_pin fwd_zero with
        | Some r -> Some r
        | None -> try_pin fwd_one in
      match full_interval_attempt with
      | Some r -> Some r
      | None ->
      let selected = fwd_binary_probe_closure rows target max_rows in
      let eq_ths = List.map fst selected in
      let atoms = setify (target :: List.concat (List.map fwd_row_atoms selected)) in
      let bnd_ths = List.concat (List.map (fun a ->
          let (lo,hi) = fwd_tbl_find tbl a in
          (match lo with Some(_,th) -> [th] | None -> []) @
          (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
      let ths = eq_ths @ bnd_ths @ !fwd_extra_ineq_ths in
      let rows_forms = List.map snd selected in
      let bounds_list = List.map (fun a ->
          let (lo,hi) = fwd_tbl_find tbl a in
          (a, ((match lo with Some(v,_) -> Some v | None -> None),
               (match hi with Some(v,_) -> Some v | None -> None)))) atoms in
      let cands = match fwd_cert_probe_binary rows_forms bounds_list target with
        | Some v when Num.eq_num v fwd_zero -> [fwd_zero]
        | Some _ -> [fwd_one]
        | None -> [] in
      let try_val v =
        let goal = mk_eq(target, bridge_int_lit v) in
        try
          let th = fwd_prove_imps "fwd_binary_force" ths goal in
          Some (List.fold_left (fun acc h -> MP acc h) th ths)
        with Failure _ -> None in
      let rec go = function
        | [] -> None
        | v :: rest ->
            (match try_val v with
             | Some th -> Some (v, th)
             | None -> go rest) in
      go cands
  | _ -> None
in
let fwd_try_force_bound rows tbl target side v max_rows =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier) (fwd_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map fwd_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] 4 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map fwd_row_atoms selected)) in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = fwd_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths in
  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target
             else BRIDGE_INT_LE target (bridge_int_lit v) in
  try
    let th = fwd_prove_imps "fwd_try_force_bound" ths goal in
    Some(List.fold_left (fun acc h -> MP acc h) th ths)
  with Failure s ->
    if fwd_has_prefix "FWD_ARITH_GUARD" s then raise (Failure s) else None
in
(* ------------------------------------------------------------------------- *)
(* T11.126: generic word-operation linearisation and carry-defining rows.    *)
(*                                                                           *)
(* Every fact below is derived generically from the decoded integer rows and *)
(* the closed word lemmas proved once in the block above.  No target,        *)
(* modulus, atom name or literal-and-mask constant is special-cased.         *)
(* ------------------------------------------------------------------------- *)

let fwd_norm_word_th th =
  fwd_norm_th (CONV_RULE (DEPTH_CONV DIMINDEX_CONV) th)
in
let fwd_dest_val_word_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None
in
let fwd_dest_bitval_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None
in
let fwd_mk_int_val_atom w =
  let bits = bridge_word_width (type_of w) in
  let tyv = List.hd (tyvars (get_const_type "val")) in
  mk_comb(`int_of_num:num->int`,
    mk_comb(mk_const("val",[bridge_finty bits, tyv]), w))
in
let fwd_dest_word_const t =
  match t with
  | Comb(Const("word",_), n) -> (try Some(dest_numeral n) with _ -> None)
  | _ -> None
in
let fwd_is_word_zero w =
  match fwd_dest_word_const w with
  | Some n -> Num.eq_num n fwd_zero
  | None -> false
in
let fwd_is_word_not_zero w =
  match w with
  | Comb(Const("word_not",_), w0) -> fwd_is_word_zero w0
  | _ -> false
in
let fwd_dest_word_unary name t =
  match t with
  | Comb(Const(nm,_), w) when nm = name -> Some w
  | _ -> None
in
let fwd_dest_word_binary name t =
  match t with
  | Comb(Comb(Const(nm,_),a),b) when nm = name -> Some(a,b)
  | _ -> None
in
let fwd_dest_word_shift name t =
  match t with
  | Comb(Comb(Const(nm,_),x),k) when nm = name -> Some(x,k)
  | _ -> None
in
let fwd_dest_word_subword t =
  match t with
  | Comb(Comb(Const("word_subword",_),w),p) ->
      (try let (i,l) = dest_pair p in Some(w,i,l) with _ -> None)
  | _ -> None
in
let fwd_dest_word_sub t =
  match fwd_dest_word_binary "word_sub" t with
  | Some(a,b) when fwd_is_word_zero a -> Some b
  | _ -> None
in
let fwd_prove_num_side side =
  try prove(side, CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV))
  with _ -> failwith ("FWD_WORD_OP_REFUSED: cannot discharge side condition " ^
                      string_of_term side)
in
let fwd_imp_inst bits lem args =
  let lem = SPECL args (INST_TYPE [bridge_finty bits,`:N`] lem) in
  if is_imp (concl lem) then
    let (ant,_) = dest_imp (concl lem) in
    MP lem (fwd_prove_num_side ant)
  else lem
in
let fwd_prove_imps_mp label ths goal =
  let imp = fwd_prove_imps label ths goal in
  List.fold_left (fun acc h -> MP acc h) imp ths
in
(* Generic optional contradiction check over the current linear rows and    *)
(* bounds table.  Returns a kernel theorem of F when a compact rational     *)
(* Farkas certificate exists, and None otherwise (caller stays fail-closed). *)
let fwd_try_linear_contradiction rows tbl =
  try
    let atom_list = ref [] in
    let add_atom t =
      if not (List.exists (aconv t) !atom_list) then
        atom_list := t :: !atom_list in
    List.iter (fun (_, (xs,_)) ->
        List.iter (fun (t,_) -> add_atom t) xs) rows;
    let atoms = Array.of_list (List.rev !atom_list) in
    let n_atoms = Array.length atoms in
    if n_atoms > fwd_lc_atom_limit || List.length rows > fwd_lc_row_limit then None
    else begin
      let idx_of t =
        let rec go i =
          if i >= n_atoms then -1
          else if aconv atoms.(i) t then i else go (i+1) in
        go 0 in
      let rows_a = Array.of_list rows in
      let rows_arr = Array.mapi (fun _ (_, (xs,c)) ->
          let terms = List.filter_map (fun (t,k) ->
              let i = idx_of t in
              if i < 0 then raise (Failure "FWD_LC_ATOM") else
              if Num.eq_num k fwd_zero then None else Some (i,k)) xs in
          (terms,c)) rows_a in
      let bound_recs = ref [] in
      Array.iteri (fun i a ->
          let (lo,hi) = fwd_tbl_find tbl a in
          (match lo with
           | Some(v,th) -> bound_recs := (i,0,v,th,a) :: !bound_recs
           | None -> ());
          (match hi with
           | Some(v,th) -> bound_recs := (i,1,v,th,a) :: !bound_recs
           | None -> ())) atoms;
      let bound_recs = Array.of_list (List.rev !bound_recs) in
      let bounds_arr = Array.map (fun (i,s,v,_,_) -> (i,s,v)) bound_recs in
      match fwd_lc_contradiction n_atoms rows_arr bounds_arr with
      | None -> None
      | Some (row_supp, bound_supp) ->
          let ths =
            List.map (fun ri -> fst rows_a.(ri)) row_supp @
            List.map (fun j -> let (_,_,_,th,_) = bound_recs.(j) in th)
              bound_supp in
          let zero_tm = bridge_int_lit fwd_zero in
          let minus_one_tm = bridge_int_lit (Num.minus_num fwd_one) in
          let goal = BRIDGE_INT_LE zero_tm minus_one_tm in
          let imp = fwd_prove_imps "fwd_linear_contradiction" ths goal in
          let h_le = List.fold_left (fun acc h -> MP acc h) imp ths in
          let h_not =
            NOT_INTRO (DISCH goal
              (EQ_MP (INT_LE_CONV goal) (ASSUME goal))) in
          Some (MP (NOT_ELIM h_not) h_le)
    end
  with Failure _ -> None
in
(* Generic closure for non-convergent exact integer interval propagation.
   Every entry in the partial bounds table carries a kernel proof, so an
   exact rational linear (Farkas) contradiction over the same rows and bounds
   is a sound kernel contradiction; otherwise the iteration-limit failure is
   re-raised fail-closed.  No target, modulus or atom-name special case. *)
let fwd_propagate_checked rows tbl0 =
  try fwd_propagate rows tbl0 with
  | Failure s when s = "fwd_propagate: iteration limit" ->
      fwd_stat_add "propagate_iteration_limit" 1;
      let tbl = !fwd_propagate_last_tbl in
      (match fwd_try_linear_contradiction rows tbl with
       | Some fth ->
           fwd_stat_add "propagate_limit_linear_close" 1;
           fwd_contra_ref := Some fth;
           failwith "FWD_REAL_CONTRADICTION"
       | None ->
           fwd_stat_add "propagate_limit_linear_miss" 1;
           failwith s)
in
let fwd_propagate_checked_or rows tbl fallback =
  try fwd_propagate_checked rows tbl with
  | Failure s when s = "FWD_REAL_CONTRADICTION" -> failwith s
  | Failure _ -> fallback
in
let fwd_row_add_row rows th =
  let thn = fwd_norm_word_th th in
  match bridge_lf_row_of_thm thn with
  | Some f when not (fwd_lf_zero f) -> (thn,f) :: rows
  | _ -> rows
in
let fwd_push_def_rows atoms =
  List.filter_map (fun a ->
    match a with
    | Comb(Const("int_of_num",_), n) when type_of n = `:num` ->
        if fwd_dest_val_word_atom a <> None ||
           fwd_dest_bitval_atom a <> None then None
        else
          let eq = fwd_push_of_num_conv a in
          let eq = CONV_RULE (RAND_CONV fwd_num_const_conv) eq in
          let (l,r) = dest_eq (concl eq) in
          if aconv a r then None else
            (match bridge_lf_row_of_thm eq with
             | Some f when not (fwd_lf_zero f) -> Some(eq,f)
             | _ -> None)
    | _ -> None) atoms
in
let fwd_find_map_term key l =
  try
    let (_,v,th) = List.find (fun (a,_,_) -> aconv a key) l in
    Some(v,th)
  with Not_found -> None
in
let fwd_bound_ths tbl a =
  let (lo,hi) = fwd_tbl_find tbl a in
  (match lo with Some(_,th) -> [th] | None -> []) @
  (match hi with Some(_,th) -> [th] | None -> [])
in
let fwd_word_not_linearise atoms =
  let added = ref [] and map = ref [] in
  List.iter (fun a ->
    match fwd_dest_val_word_atom a with
    | Some w ->
        (match fwd_dest_word_unary "word_not" w with
         | Some w0 ->
             let bits = bridge_word_width (type_of w0) in
             let bb = fwd_pow2 bits in
             let const_val = match fwd_dest_word_const w0 with
               | Some m when Num.lt_num m bb -> Some m
               | _ -> None in
             let th = match const_val with
               | Some m when Num.eq_num m fwd_zero ->
                   fwd_norm_word_th
                     (INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_WORD_NOT_ZERO)
               | Some m ->
                   fwd_norm_word_th
                     (fwd_imp_inst bits FWD_VAL_WORD_NOT_CONST [mk_numeral m])
               | None ->
                   fwd_norm_word_th
                     (SPEC w0 (INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_WORD_NOT)) in
             let (lhs,_) = dest_eq (concl th) in
             if not (aconv lhs a) then
               failwith ("FWD_WORD_OP_REFUSED: word_not shape mismatch: " ^
                         string_of_term a);
             added := fwd_row_add_row !added th;
             (match const_val with
              | Some m ->
                  let value = Num.sub_num (Num.sub_num bb fwd_one) m in
                  map := (a, value, th) :: !map
              | None -> ())
         | None -> ())
    | None -> ()) atoms;
  (List.rev !added, !map)
in
let fwd_parse_mask_row (th,(xs,c)) word_not_map =
  if not (Num.eq_num c fwd_zero) then None else
  let bits_atoms = List.filter_map (fun (a,k) ->
      match fwd_dest_bitval_atom a with
      | Some b -> Some(a,b,k)
      | None -> None) xs in
  let val_atoms = List.filter_map (fun (a,k) ->
      match fwd_dest_val_word_atom a with
      | Some w when Num.eq_num k fwd_one -> Some(a,w)
      | _ -> None) xs in
  let wn_atoms = List.filter_map (fun (a,k) ->
      if not (Num.eq_num k (Num.minus_num fwd_one)) then None else
      match fwd_dest_val_word_atom a with
      | Some _ ->
          (match fwd_find_map_term a word_not_map with
           | Some entry -> Some(a, entry)
           | None -> None)
      | None -> None) xs in
  match val_atoms, wn_atoms with
  | [(va,w)], [(wnat, (wnval, wnth))] ->
      let bits = bridge_word_width (type_of w) in
      let bb = fwd_pow2 bits in
      let couts = List.filter (fun (_,_,k) -> Num.eq_num k bb) bits_atoms in
      let cins = List.filter (fun (_,_,k) -> Num.eq_num k (Num.minus_num fwd_one)) bits_atoms in
      (match couts, cins with
       | [(ca,cb,_)], [(cia,cb_in,_)] when List.length bits_atoms = 2 ->
           Some(ca,cb,cia,cb_in,va,w,bb,wnat,wnval,wnth)
       | _ -> None)
  | _ -> None
in
let fwd_derive_mask_facts rows atoms tbl_init word_not_map =
  let extra = ref [] and records = ref [] and bin_records = ref [] in
  List.iter (fun ((th,(xs,c)) as row) ->
    match fwd_parse_mask_row row word_not_map with
    | None -> ()
    | Some(ca,cb,cia,cb_in,va,w,bb,wnat,wnval,wnth) ->
        let bound_ths =
          List.concat (List.map (fwd_bound_ths tbl_init) [ca;cia;va;wnat]) in
        let ths = [th; wnth] @ bound_ths in
        let bm1 = Num.sub_num bb fwd_one in
        if Num.eq_num wnval bm1 then begin
          let goal_pair = mk_eq(ca,cia) in
          let pair_th = fwd_prove_imps_mp "fwd_mask_pair" ths goal_pair in
          let goal_val = mk_eq(va,
            mk_binop `(-):int->int->int` (bridge_int_lit bm1)
              (mk_binop bridge_int_mul_tm (bridge_int_lit bm1) ca)) in
          let val_th = fwd_prove_imps_mp "fwd_mask_value" ths goal_val in
          extra := fwd_row_add_row !extra pair_th;
          extra := fwd_row_add_row !extra val_th;
          records := (cb, ca, w, va, val_th, ths) :: !records
        end else if Num.eq_num wnval fwd_zero then begin
          let goal_ca = mk_eq(ca, bridge_int_lit fwd_zero) in
          let ca_th = fwd_prove_imps_mp "fwd_mask_pair" ths goal_ca in
          let goal_va = mk_eq(va, cia) in
          let va_th = fwd_prove_imps_mp "fwd_mask_value" (ca_th :: ths) goal_va in
          extra := fwd_row_add_row !extra ca_th;
          extra := fwd_row_add_row !extra va_th;
          bin_records := (w, va, cia, cb_in, va_th, ths) :: !bin_records
        end) rows;
  (List.rev !extra, List.rev !records, List.rev !bin_records)
in
let fwd_mask_rec_find w records =
  List.find_opt (fun (_,_,wm,_,_,_) -> aconv wm w) records
in
let fwd_try_and_by_mask bits cb xw m_tm mask_val_th a rows refused =
  let lem = INST_TYPE [bridge_finty bits,`:N`] FWD_MASK_AND_EQ in
  let lem = fwd_norm_word_th (SPECL [cb; xw; m_tm] lem) in
  try
    let (ant,_) = dest_imp (concl lem) in
    let (side, eqprem) = dest_conj ant in
    let side_th = fwd_prove_num_side side in
    if not (aconv eqprem (concl mask_val_th)) then begin
      refused := a :: !refused
    end else begin
      let and_th = MP lem (CONJ side_th mask_val_th) in
      let (lhs,_) = dest_eq (concl and_th) in
      if not (aconv lhs a) then refused := a :: !refused
      else rows := fwd_row_add_row !rows and_th
    end
  with _ -> refused := a :: !refused
in
let fwd_try_and_by_neg bits p_bool maskw cw mnum a rows refused =
  let lem = INST_TYPE [bridge_finty bits,`:N`] FWD_MASK_AND_WORD in
  let lem = fwd_norm_word_th (SPECL [p_bool; maskw; mk_numeral mnum] lem) in
  try
    let (ant,_) = dest_imp (concl lem) in
    let (side, eqprem) = dest_conj ant in
    let side_th = fwd_prove_num_side side in
    let eq_th = prove(eqprem, ACCEPT_TAC (REFL maskw)) in
    let and_th = MP lem (CONJ side_th eq_th) in
    let (lhs,_) = dest_eq (concl and_th) in
    if not (aconv lhs a) then refused := a :: !refused
    else rows := fwd_row_add_row !rows and_th
  with _ -> refused := a :: !refused
in
let fwd_try_and_by_neg_sym bits p_bool maskw cw mnum a rows refused =
  let lem = INST_TYPE [bridge_finty bits,`:N`] FWD_MASK_AND_WORD_SYM in
  let lem = fwd_norm_word_th (SPECL [p_bool; maskw; mk_numeral mnum] lem) in
  try
    let (ant,_) = dest_imp (concl lem) in
    let (side, eqprem) = dest_conj ant in
    let side_th = fwd_prove_num_side side in
    let eq_th = prove(eqprem, ACCEPT_TAC (REFL maskw)) in
    let and_th = MP lem (CONJ side_th eq_th) in
    let (lhs,_) = dest_eq (concl and_th) in
    if not (aconv lhs a) then refused := a :: !refused
    else rows := fwd_row_add_row !rows and_th
  with _ -> refused := a :: !refused
in
let fwd_neg_mask_info t =
  match fwd_dest_word_unary "word_neg" t with
  | Some(Comb(Const("word",_), Comb(Const("bitval",_), b))) -> Some b
  | _ -> None
in
let fwd_binary_rec_find w records =
  List.find_opt (fun (wm,_,_,_,_,_) -> aconv wm w) records
in
let fwd_try_and_by_binary bits cb_in xw mnum a eq_th rows refused =
  let lem = INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_WORD_AND_BINARY in
  let lem = fwd_norm_word_th (SPECL [xw; cb_in; mk_numeral mnum] lem) in
  try
    let (ant,_) = dest_imp (concl lem) in
    if not (aconv ant (concl eq_th)) then refused := a :: !refused
    else begin
      let th = MP lem eq_th in
      let (lhs,_) = dest_eq (concl th) in
      if not (aconv lhs a) then refused := a :: !refused
      else rows := fwd_row_add_row !rows th
    end
  with _ -> refused := a :: !refused
in
let fwd_word_and_xor_linearise atoms mask_records binary_records =
  let out_rows = ref [] and refused = ref [] in
  let add_row th = out_rows := fwd_row_add_row !out_rows th in
  let add_generic bits const_is_left maskw xw mnum a =
    match fwd_elim_mask_exponent mnum bits with
    | None -> false
    | Some k ->
        (try
           let ktm = mk_numeral (Num.num_of_int k) in
           let lem = if const_is_left then FWD_VAL_MASK_LOW_HALF
                     else FWD_VAL_MASK_LOW_HALF_SYM in
           let th = fwd_norm_word_th (fwd_imp_inst bits lem [xw;ktm]) in
           let (lhs,_) = dest_eq (concl th) in
           if not (aconv lhs a) then false
           else begin
             add_row th;
             let qr = fwd_norm_word_th
               (fwd_imp_inst bits FWD_VAL_DIVMOD_SUBWORD [xw;ktm]) in
             add_row qr;
             ignore maskw;
             true
           end
         with Failure _ -> false) in
  List.iter (fun a ->
    match fwd_dest_val_word_atom a with
    | Some w ->
        (match fwd_dest_word_binary "word_and" w with
         | Some(w1, w2) ->
             let bits = bridge_word_width (type_of w1) in
             (match fwd_dest_word_const w1, fwd_dest_word_const w2 with
              | Some mnum, _ ->
                  let maskw = w1 and xw = w2 in
                  let generic_ok = add_generic bits true maskw xw mnum a in
                  let local = ref [] in
                  let m_tm = mk_numeral mnum in
                  (match fwd_mask_rec_find xw mask_records with
                   | Some(cb, _, _, _, mask_val_th, _) ->
                       fwd_try_and_by_mask bits cb xw m_tm mask_val_th
                         a out_rows local
                   | None ->
                       (match fwd_binary_rec_find xw binary_records with
                        | Some(_, _, _, cb_in, eq_th, _) ->
                            fwd_try_and_by_binary bits cb_in xw mnum a eq_th
                              out_rows local
                        | None ->
                            (match fwd_neg_mask_info xw with
                             | Some b ->
                                 fwd_try_and_by_neg bits b xw maskw mnum
                                   a out_rows local
                             | None -> ()))) ;
                  if not generic_ok then
                    refused := !local @ !refused
              | None, Some mnum ->
                  let maskw = w2 and xw = w1 in
                  let generic_ok = add_generic bits false maskw xw mnum a in
                  let local = ref [] in
                  (match fwd_neg_mask_info xw with
                   | Some b ->
                       fwd_try_and_by_neg_sym bits b xw maskw mnum
                         a out_rows local
                   | None -> if not generic_ok then local := a :: !local);
                  if not generic_ok then
                    refused := !local @ !refused
              | None, None -> refused := a :: !refused)
         | None ->
             (match fwd_dest_word_binary "word_xor" w with
              | Some(x1,x2) ->
                  (match fwd_dest_word_binary "word_and" x1 with
                   | Some(mw, xw) when aconv xw x2 ->
                       let bits = bridge_word_width (type_of xw) in
                       let lem = INST_TYPE [bridge_finty bits,`:N`] VAL_XOR_AND_XOR in
                       let th = fwd_norm_word_th (SPECL [mw; xw] lem) in
                       let (lhs,_) = dest_eq (concl th) in
                       if aconv lhs a then out_rows := fwd_row_add_row !out_rows th
                       else refused := a :: !refused
                   | _ -> refused := a :: !refused)
              | None -> ()))
    | None -> ()) atoms;
  (List.rev !out_rows, List.rev !refused)
in
let fwd_register_neg_word neg_done mod_done neg_reqs out_rows V xw k =
  let add_row th = out_rows := fwd_row_add_row !out_rows th in
  if not (List.exists (aconv V) !neg_done) then begin
    neg_done := V :: !neg_done;
    neg_reqs := (V,xw,k) :: !neg_reqs
  end;
  if not (List.exists (fun (x,k') -> aconv x xw && aconv k k') !mod_done) then begin
    mod_done := (xw,k) :: !mod_done;
    let bits = bridge_word_width (type_of xw) in
    let lem = fwd_imp_inst bits FWD_VAL_DIVMOD_SUBWORD [xw;k] in
    add_row lem
  end
in
let fwd_word_ops_linearise atoms =
  let out_rows = ref [] and shl_bounds = ref [] and refused = ref [] in
  let neg_done = ref [] and mod_done = ref [] and neg_reqs = ref [] in
  let add_row th = out_rows := fwd_row_add_row !out_rows th in
  List.iter (fun a ->
    match fwd_dest_val_word_atom a with
    | Some w ->
        (match fwd_dest_word_shift "word_shl" w with
         | Some(x,k) ->
             (try
                let kv = dest_numeral k in
                let bits = bridge_word_width (type_of x) in
                if not (Num.eq_num (Num.mult_num (Num.num_of_int 2) kv)
                                    (Num.num_of_int bits)) then begin
                  refused := a :: !refused
                end else begin
                  let th = fwd_norm_word_th
                    (fwd_imp_inst bits FWD_VAL_SHL_LOW [x;k]) in
                  let (lhs,_) = dest_eq (concl th) in
                  if not (aconv lhs a) then refused := a :: !refused
                  else begin
                    add_row th;
                    let low_hi =
                      fwd_norm_word_th
                        (fwd_imp_inst bits FWD_VAL_SUBWORD_HI [x;k]) in
                    let k_int = Num.int_of_num kv in
                    let hi_shl = Num.sub_num (fwd_pow2 bits) (fwd_pow2 k_int) in
                    let goal = BRIDGE_INT_LE a (bridge_int_lit hi_shl) in
                    let bth = fwd_prove_imps_mp "fwd_shl_bound" [th; low_hi] goal in
                    shl_bounds := (a, hi_shl, bth) :: !shl_bounds
                  end;
                  (match fwd_dest_word_sub x with
                   | Some V -> fwd_register_neg_word neg_done mod_done neg_reqs
                                 out_rows V x k
                   | None -> ())
                end
              with Failure _ -> refused := a :: !refused)
         | None ->
             (match fwd_dest_word_shift "word_ushr" w with
              | Some(x,k) ->
                  (try
                     ignore(dest_numeral k);
                     let bits = bridge_word_width (type_of x) in
                     let th = fwd_imp_inst bits FWD_VAL_DIVMOD_SUBWORD [x;k] in
                     add_row th;
                     (match fwd_dest_word_sub x with
                      | Some V -> fwd_register_neg_word neg_done mod_done neg_reqs
                                    out_rows V x k
                      | None -> ())
                   with Failure _ -> refused := a :: !refused)
              | None ->
                  (match fwd_dest_word_subword w with
                   | Some(jw,ki,li) ->
                       (match fwd_dest_word_binary "word_join" jw with
                        | Some(h,l) ->
                            (try
                               let kv = dest_numeral ki in
                               let lv = dest_numeral li in
                               let bits = bridge_word_width (type_of h) in
                               if not (bridge_word_width (type_of l) = bits &&
                                       Num.eq_num lv (Num.num_of_int bits) &&
                                       Num.eq_num (Num.mult_num (Num.num_of_int 2) kv)
                                                  (Num.num_of_int bits)) then
                                 refused := a :: !refused
                               else begin
                                 let th = fwd_norm_word_th
                                   (fwd_imp_inst bits FWD_VAL_SUBWORD_JOIN_SPLIT [h;l;ki]) in
                                 let (lhs,_) = dest_eq (concl th) in
                                 if not (aconv lhs a) then refused := a :: !refused
                                 else begin
                                   add_row th;
                                   (match fwd_dest_word_sub h with
                                    | Some V -> fwd_register_neg_word neg_done
                                                  mod_done neg_reqs out_rows V h ki
                                    | None -> ());
                                   (match fwd_dest_word_sub l with
                                    | Some V -> fwd_register_neg_word neg_done
                                                  mod_done neg_reqs out_rows V l ki
                                    | None -> ())
                                 end
                               end
                             with Failure _ -> refused := a :: !refused)
                        | None -> refused := a :: !refused)
                   | None -> ())))
    | None -> ()) atoms;
  (List.rev !out_rows, List.rev !shl_bounds, List.rev !refused,
   List.rev !neg_reqs)
in
let fwd_tighten_bounds atoms shl_bounds tbl =
  let tbl = ref tbl in
  let set_hi a hi th =
    let (lo,_) = fwd_tbl_find !tbl a in
    tbl := fwd_tbl_set !tbl a (lo, Some(hi,th)) in
  List.iter (fun (a,hi,th) -> set_hi a hi th) shl_bounds;
  List.iter (fun a ->
    match fwd_dest_val_word_atom a with
    | Some w ->
        (match fwd_dest_word_subword w with
         | Some(x,ki,li) ->
             (try
                let kv = dest_numeral ki in
                let lv = dest_numeral li in
                let bits = bridge_word_width (type_of x) in
                if Num.eq_num kv fwd_zero &&
                   Num.le_num lv (Num.num_of_int bits) then begin
                  let th = fwd_norm_word_th
                    (fwd_imp_inst bits FWD_VAL_SUBWORD_HI [x;li]) in
                  let (lhs,rhs) = dest_binop `(<=):int->int->bool` (concl th) in
                  if aconv lhs a then
                    let hi = dest_numeral rhs in
                    set_hi a hi th
                end
              with Failure _ -> ())
         | None ->
             (match fwd_dest_word_shift "word_ushr" w with
              | Some(x,k) ->
                  (try
                     let kv = dest_numeral k in
                     let bits = bridge_word_width (type_of x) in
                     let th = fwd_norm_word_th
                       (fwd_imp_inst bits FWD_VAL_USHR_HI_INT [x;k]) in
                     let (lhs,rhs) = dest_binop `(<=):int->int->bool` (concl th) in
                     if aconv lhs a then
                       let hi = dest_numeral rhs in
                       set_hi a hi th
                   with Failure _ -> ())
              | None ->
                  (match fwd_dest_word_binary "word_and" w with
                   | Some(maskw,x) ->
                       (match fwd_dest_word_const maskw with
                        | Some mnum ->
                            let bits = bridge_word_width (type_of x) in
                            (try
                               let m_tm = mk_numeral mnum in
                               let th = fwd_norm_word_th
                                 (SPECL [x; m_tm]
                                   (INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_AND_WORD_LE)) in
                               let (l,r) = dest_binop `(<=):int->int->bool` (concl th) in
                               if aconv l a then
                                 let hi = dest_numeral (rand r) in
                                 set_hi a hi th
                             with _ -> ())
                        | None -> ())
                   | None -> ())))
    | None -> ()) atoms;
  !tbl
in
(* Resolve deferred `word_sub (word 0) V' requests once all decoded and
   word-operation rows are available.  The lower bound on V is derived by
   the same exact integer interval propagation; refusal stores the offending
   value atom so the final diagnostic can name it. *)
let fwd_resolve_neg_words atoms rows shl_bounds neg_reqs =
  if neg_reqs = [] then (rows, []) else begin
    let refused = ref [] in
    let pending = ref (List.rev neg_reqs) in
    let rows_acc = ref rows in
    let atoms_acc = ref atoms in
    let rounds = ref 0 in
    let changed = ref true in
    while !changed && !rounds < 4 do
      incr rounds;
      changed := false;
      let ats = setify (fwd_collect_atoms !rows_acc @ !atoms_acc) in
      atoms_acc := ats;
      let tb0 = fwd_tighten_bounds ats shl_bounds (fwd_initial_tbl ats) in
      let tb = fwd_propagate_checked !rows_acc tb0 in
      let added = ref [] in
      let still = ref [] in
      List.iter (fun ((V,xw,k) as req) ->
        let vatom = fwd_mk_int_val_atom V in
        let (lo,_) = fwd_tbl_find tb vatom in
        match lo with
        | Some(lv,lth) when Num.le_num fwd_one lv ->
            let bits = bridge_word_width (type_of V) in
            let one_le =
              if Num.eq_num lv fwd_one then lth
              else fwd_prove_imps_mp "fwd_neg_nonzero_bound" [lth]
                     (BRIDGE_INT_LE (bridge_int_lit fwd_one) vatom) in
            let ne_th =
              MP (SPEC V (INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_WORD_NE_ZERO))
                 one_le in
            let sub_th =
              MP (SPEC V (INST_TYPE [bridge_finty bits,`:N`] FWD_VAL_WORD_SUB_ZERO))
                 ne_th in
            added := fwd_row_add_row !added sub_th;
            changed := true
        | _ -> still := req :: !still) !pending;
      pending := List.rev !still;
      if !added <> [] then
        rows_acc := !rows_acc @ List.rev !added
    done;
    List.iter (fun (_,xw,_) ->
      refused := fwd_mk_int_val_atom xw :: !refused) !pending;
    (!rows_acc, List.rev !refused)
  end
in
let fwd_derive_mask_pairs_raw base_rows rows_plus tbl mask_records =
  let out = ref [] in
  let row_arr = Array.of_list rows_plus in
  let nrows = Array.length row_arr in
  let row_atoms = Array.map (fun row -> List.map fst (fst (snd row))) row_arr in
  let row_hash =
    Array.map (fun row -> Hashtbl.hash_param 8 64 (concl (fst row))) row_arr in
  let base_hashes = Hashtbl.create 64 in
  List.iter (fun row ->
      let c = concl (fst row) in
      let h = Hashtbl.hash_param 8 64 c in
      let entries =
        match Hashtbl.find_opt base_hashes h with Some e -> e | None -> [] in
      Hashtbl.replace base_hashes h (c :: entries)) base_rows;
  let derived_cache = Array.make nrows (-1) in
  let is_derived_idx i =
    if derived_cache.(i) < 0 then begin
      let c = concl (fst row_arr.(i)) in
      let found =
        match Hashtbl.find_opt base_hashes row_hash.(i) with
        | None -> false
        | Some cs -> List.exists (aconv c) cs in
      derived_cache.(i) <- (if found then 0 else 1)
    end;
    derived_cache.(i) = 1 in
  List.iter (fun (cb, ca, wm, va, val_th, ths_mask) ->
    ignore cb; ignore val_th; ignore ths_mask;
    let dm_t0 = Sys.time () in
    fwd_stat_call "dm_records" 0.0 1;
    let bb = fwd_pow2 (bridge_word_width (type_of wm)) in
    let cands = ref [] in
    Array.iter (fun (_,(xs,_)) ->
      if Num.lt_num (bridge_lf_coeff va xs) fwd_zero then
        List.iter (fun (a,k) ->
          if Num.eq_num k bb then
            match fwd_dest_bitval_atom a with
            | Some _ when not (aconv a ca) &&
                          not (List.exists (aconv a) !cands) ->
                cands := a :: !cands
            | _ -> ()) xs) row_arr;
    let occ a =
      Array.fold_left (fun n (_,(xs,_)) ->
        if Num.eq_num (bridge_lf_coeff a xs) fwd_zero then n else n+1) 0 row_arr in
    let uniq = List.filter (fun a -> occ a = 1) !cands in
    let target = match uniq with
      | t :: _ -> Some t
      | [] -> (match !cands with t :: _ -> Some t | [] -> None) in
    let dm_t1 = Sys.time () in
    fwd_stat_call "dm_setup" (dm_t1 -. dm_t0) 0;
    match target with
    | None -> ()
    | Some t ->
        let selected = ref [] in
        let seen_tbl = Hashtbl.create 32 in
        let is_seen i =
          match Hashtbl.find_opt seen_tbl row_hash.(i) with
          | None -> false
          | Some ids -> List.exists (fun j ->
              aconv (concl (fst row_arr.(j))) (concl (fst row_arr.(i)))) ids in
        let addrow i =
          if not (is_seen i) then begin
            selected := row_arr.(i) :: !selected;
            let h = row_hash.(i) in
            let ids =
              match Hashtbl.find_opt seen_tbl h with Some e -> e | None -> [] in
            Hashtbl.replace seen_tbl h (i :: ids)
          end in
        let is_carry a =
          match fwd_dest_bitval_atom a with Some _ -> true | None -> false in
        (* Step 1: carry-chain closure from the pair endpoints. *)
        let frontier = ref [ca; t] in
        let changed = ref true in
        while !changed do
          changed := false;
          Array.iteri (fun i row ->
            if not (is_seen i) then begin
              let carries = List.filter is_carry row_atoms.(i) in
              if List.exists (fun a ->
                   List.exists (aconv a) !frontier) carries then begin
                addrow i;
                List.iter (fun a ->
                  if not (List.exists (aconv a) !frontier) then begin
                    frontier := a :: !frontier;
                    changed := true
                  end) carries
              end
            end) row_arr
        done;
        let dm_t2 = Sys.time () in
        fwd_stat_call "dm_step1" (dm_t2 -. dm_t1) 0;
        (* Step 2: include derived defining rows for the touched atoms. *)
        let needed = ref [] in
        List.iter (fun row ->
          List.iter (fun a ->
            if not (List.exists (aconv a) !needed) then
              needed := a :: !needed) (List.map fst (fst (snd row)))) !selected;
        changed := true;
        while !changed do
          changed := false;
          Array.iteri (fun i row ->
            if not (is_seen i) && is_derived_idx i then begin
              let ats = row_atoms.(i) in
              if List.exists (fun a ->
                   List.exists (aconv a) !needed) ats then begin
                addrow i;
                List.iter (fun a ->
                  if not (List.exists (aconv a) !needed) then begin
                    needed := a :: !needed;
                    changed := true
                  end) ats
              end
            end) row_arr
        done;
        let dm_t3 = Sys.time () in
        fwd_stat_call "dm_step2" (dm_t3 -. dm_t2) 0;
        let sel = List.rev !selected in
        let sel_atoms =
          setify (List.concat (List.map (fun row -> List.map fst (fst (snd row))) sel)) in
        let bnd_ths =
          List.concat (List.map (fwd_bound_ths tbl) sel_atoms) in
        let proof_ths = List.map fst sel @ bnd_ths in
        let goal =
          mk_eq(mk_binop bridge_int_add_tm ca t, bridge_int_lit fwd_one) in
        let dm_t4 = Sys.time () in
        fwd_stat_call "dm_proof_prep" (dm_t4 -. dm_t3) 0;
        (try
           let th = fwd_prove_imps_mp "fwd_carry_pair" proof_ths goal in
           let dm_t5 = Sys.time () in
           fwd_stat_call "dm_prove_mp" (dm_t5 -. dm_t4) 0;
           let rows = fwd_row_add_row [] th in
           fwd_stat_call "dm_row_add" (Sys.time () -. dm_t5) 0;
           List.iter (fun r -> out := r :: !out) rows
         with Failure _ ->
           fwd_stat_add "dm_prove_fail" 1);
        fwd_stat_call "dm_proof" (Sys.time () -. dm_t3) 0) mask_records;
  List.rev !out
in
(* T11.138/T11.139: generic mask-pair switch and per-branch timing.  The step
   is observational (a derived-row optimisation); it is disabled by default
   because the pre-existing pair derivation spent ~201 s of a 240 s P384
   window (receipt t11_138_admission_and_p384_regression.md) while the
   remaining generic inference closes without it.  The switch remains:
   TEKMERION_FWD_DISABLE_MASK_PAIRS=0 re-enables the step; any other value,
   including the historical =1, keeps it disabled.  No target, modulus or name
   is inspected. *)
let fwd_disable_mask_pairs =
  try Sys.getenv "TEKMERION_FWD_DISABLE_MASK_PAIRS" <> "0"
  with Not_found -> true
in
let fwd_derive_mask_pairs base_rows rows_plus tbl mask_records =
  let t0 = Sys.time () in
  let res =
    if fwd_disable_mask_pairs then []
    else fwd_derive_mask_pairs_raw base_rows rows_plus tbl mask_records in
  let dt = Sys.time () -. t0 in
  fwd_stat_call "derive_mask_pairs" dt (List.length res);
  if fwd_stat_enabled then
    Printf.eprintf
      "FWD_MASK_PAIRS branch=%d elapsed_s=%.3f records=%d derived=%d disabled=%b\n%!"
      !fwd_branch_seq dt (List.length mask_records) (List.length res)
      fwd_disable_mask_pairs;
  res
in
let fwd_linearise_decoded rows atoms tbl0 =
  ignore tbl0;
  let base_rows = rows in
  let defs = fwd_push_def_rows atoms in
  let rows = rows @ defs in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  let (wn_rows, wn_map) = fwd_word_not_linearise atoms in
  let rows = rows @ wn_rows in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  let tbl_pre0 = fwd_initial_tbl atoms in
  let (mask_rows, mask_records, binary_records) =
    fwd_derive_mask_facts rows atoms tbl_pre0 wn_map in
  let rows = rows @ mask_rows in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  let (wx_rows, refused1) =
    fwd_word_and_xor_linearise atoms mask_records binary_records in
  let rows = rows @ wx_rows in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  let (wo_rows, shl_bounds, refused2, neg_reqs) =
    fwd_word_ops_linearise atoms in
  let rows = rows @ wo_rows in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  let (rows, neg_refused) =
    fwd_resolve_neg_words atoms rows shl_bounds neg_reqs in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  (* T11.127.7: recognise limb selects through the proved select lemma and
     compress maximal carry/borrow chains with telescope rows.  Both passes
     are generic, capped and fail-closed (no rows added on refusal). *)
  let (sel_rows, sel_flags) = fwd_select_resolve_rows rows atoms in
  let rows = rows @ sel_rows in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  let (chain_rows, chain_infos) = fwd_compress_carry_chains rows in
  ignore chain_infos;
  let rows = rows @ chain_rows in
  let atoms = setify (fwd_collect_atoms rows @ atoms) in
  fwd_linear_select_flags := sel_flags;
  let tbl_words = fwd_initial_tbl atoms in
  let tbl_tight = fwd_tighten_bounds atoms shl_bounds tbl_words in
  let tbl_final = fwd_propagate_checked rows tbl_tight in
  (base_rows, rows, atoms, tbl_final, mask_records,
   refused1 @ refused2 @ neg_refused)
in
(* T11.138: generic conditional-select linearisation for the decoded route.
   Every conditional `&(val (if c then x else y))` with constant branches is
   rewritten into the linear form `&(val y) + &(bitval c) * (&(val x) -
   &(val y))` (the `bitval c` 0/1 atom is kept).  A negated condition `~t`
   also gets its bitval-complement link `&(bitval(~t)) = &1 - &(bitval t)` via
   the proved `FWD_BITVAL_NOT` lemma.  Nothing inspects a target, modulus,
   literal or atom name; an unsupported conditional shape refuses fail-closed
   (the decoded tactic then falls back to the lazy word-level condition split,
   where the signed binary-product lemma `FWD_BINARY_PRODUCT_SIGNED` bounds
   any non-constant branch difference). *)

let fwd_cond_word_has_condition w =
  find_terms is_cond w <> []
in
let fwd_cond_int_simp_conv tm =
  let rec go t =
    if is_comb t then begin
      let th = MK_COMB(go (rator t), go (rand t)) in
      let t' = rand (concl th) in
      let th2 =
        try BRIDGE_VAL_WORD_CONV t'
        with Failure _ ->
          (try
             if type_of t' = `:int` && frees t' = [] then begin
               let r = INT_REDUCE_CONV t' in
               if aconv (rand (concl r)) t' then REFL t' else r
             end else REFL t'
           with _ -> REFL t')
      in TRANS th th2
    end else if is_abs t then
      let (v,b) = dest_abs t in ABS v (go b)
    else
      try BRIDGE_VAL_WORD_CONV t
      with Failure _ ->
        (try
           if type_of t = `:int` && frees t = [] then begin
             let r = INT_REDUCE_CONV t in
             if aconv (rand (concl r)) t then REFL t else r
           end else REFL t
         with _ -> REFL t)
  in go tm
in
let fwd_val_word_int_eq w =
  let atom = fwd_mk_int_val_atom w in
  let vth = BRIDGE_VAL_WORD_CONV (rand atom) in
  AP_TERM bridge_int_of_num_tm vth
in
let fwd_cond_bitval_tm c =
  mk_comb(bridge_int_of_num_tm, mk_comb(`bitval:bool->num`, c))
in
(* Condition bit-valued atoms introduced by the conditional linearisation.  A
   lazy split prefers one of these atoms when the solver leaves it residual;
   the list is cleared with the other per-attempt scratch state. *)
let fwd_cond_b_atom c =
  let t = match c with
    | Comb(Const("~",_), t) when type_of t = fwd_bool_ty -> t
    | _ -> c in
  fwd_cond_bitval_tm t
in
let fwd_cond_b_atoms : term list ref = ref []
in
let fwd_cond_b_map : (term * term) list ref = ref []
in
let fwd_branch_condition_atoms : term list ref = ref []
in
let fwd_cond_record_b c =
  let atom = fwd_cond_b_atom c in
  if not (List.exists (aconv atom) !fwd_cond_b_atoms) then
    fwd_cond_b_atoms := !fwd_cond_b_atoms @ [atom];
  if not (List.exists (fun (a,_) -> aconv a atom) !fwd_cond_b_map) then
    fwd_cond_b_map := !fwd_cond_b_map @ [(atom, c)]
in
(* Set when the solver leaves a condition bit-valued atom residual at the top
   level of a close attempt.  The decoded tactic catches the tagged failure
   and performs the lazy condition split at the point where conditionals are
   still visible in the word-level assumptions, so the branch facts also drive
   the existing word-mask rewrites. *)
let fwd_cond_request : term option ref = ref None
in
let fwd_cond_eliminate_term tm =
  let cache = ref [] in
  let cache_find a =
    try Some (snd (List.find (fun (a',_) -> aconv a' a) !cache))
    with Not_found -> None in
  let cache_add a eqth rhs =
    if cache_find a = None then cache := !cache @ [(a,(eqth,rhs))] in
  let rec process_word w =
    if not (fwd_cond_word_has_condition w) then ()
    else if is_cond w then begin
      let (c,(x,y)) = dest_cond w in
      fwd_cond_record_b c;
      let atom = fwd_mk_int_val_atom w in
      if cache_find atom = None then begin
        if type_of x <> type_of y then
          failwith "FWD_COND_REFUSED: conditional branches have distinct word widths";
        let bits = bridge_word_width (type_of x) in
        let lem0 = INST_TYPE [bridge_finty bits, `:N`] FWD_INT_VAL_COND_SELECT in
        let eq0 = ISPECL [c; x; y] lem0 in
        let xc = fwd_dest_word_const x and yc = fwd_dest_word_const y in
        let eq_final =
          match xc, yc with
          | Some nx, Some ny ->
              let hx = fwd_val_word_int_eq x and hy = fwd_val_word_int_eq y in
              let rhs0 = rand (concl eq0) in
              let rw = REWRITE_CONV [hx; hy] rhs0 in
              let rhs1 = rand (concl rw) in
              let xlit = bridge_int_lit nx and ylit = bridge_int_lit ny in
              let dlit = bridge_int_lit (Num.sub_num nx ny) in
              let hlit = prove(mk_eq(mk_binop bridge_int_sub_tm xlit ylit, dlit),
                               CONV_TAC INT_REDUCE_CONV) in
              let rw2 = REWRITE_CONV [hlit] rhs1 in
              let eqc = TRANS eq0 (TRANS rw rw2) in
              (match c with
               | Comb(Const("~",_), t) when type_of t = fwd_bool_ty ->
                   let link = ISPEC t FWD_BITVAL_NOT in
                   let rc = rand (concl eqc) in
                   let rl = REWRITE_CONV [link] rc in
                   TRANS eqc rl
               | _ -> eqc)
          | _ ->
              failwith ("FWD_COND_NONCONSTANT: conditional difference is not constant: " ^
                        string_of_term w)
        in
        let rhs = rand (concl eq_final) in
        cache_add atom eq_final rhs;
        process_word x;
        process_word y
      end
    end else begin
      match w with
      | Comb(Const("word_not",_), w0) ->
          let atom = fwd_mk_int_val_atom w in
          if cache_find atom = None then begin
            let bits = bridge_word_width (type_of w0) in
            let lem0 = fwd_norm_word_th
                (INST_TYPE [bridge_finty bits, `:N`] FWD_VAL_WORD_NOT) in
            let eq0 = ISPEC w0 lem0 in
            let rhs0 = rand (concl eq0) in
            let simp = fwd_cond_int_simp_conv rhs0 in
            let eq_final = TRANS eq0 simp in
            let rhs = rand (concl eq_final) in
            cache_add atom eq_final rhs;
            process_word w0
          end
      | _ ->
          failwith ("FWD_COND_REFUSED: unsupported word operation containing a condition: " ^
                    string_of_term w)
    end
  in
  let keys = find_terms (fun t ->
      match fwd_dest_val_word_atom t with
      | Some w -> fwd_cond_word_has_condition w
      | None -> false) tm in
  List.iter (fun a ->
      match fwd_dest_val_word_atom a with
      | Some w -> if cache_find a = None then process_word w
      | None -> ()) keys;
  (* Resolve a term by substituting every cached conditional atom with its
     linear definition, recursing through the definition's right-hand side so
     nested conditionals (for example `word_not (if ...)`) disappear as well.
     Each cache entry's right-hand side refers only to strictly smaller word
     terms, so the recursion terminates. *)
  let rec resolve t =
    match cache_find t with
    | Some (eq, rhs) ->
        let rw = resolve rhs in
        TRANS eq rw
    | None ->
        if is_comb t then MK_COMB(resolve (rator t), resolve (rand t))
        else if is_abs t then
          let (v,b) = dest_abs t in ABS v (resolve b)
        else REFL t
  in
  let rw = resolve tm in
  let tm' = rand (concl rw) in
  let rec covered t =
    if is_cond t then false
    else if cache_find t <> None then false
    else if is_comb t then covered (rator t) && covered (rand t)
    else if is_abs t then covered (rand t)
    else true
  in
  if not (covered tm') then
    failwith "FWD_COND_REFUSED: unhandled conditional remained after linearisation";
  let facts =
    List.fold_left (fun acc (a,_) ->
        let th = resolve a in
        let c = concl th in
        if List.exists (fun th' -> aconv (concl th') c) acc then acc
        else acc @ [th]) [] !cache in
  (tm', rw, facts)
in
(* Outermost conditional terms only: a conditional nested in a branch need
   only be considered once the enclosing branch is chosen. *)
let rec fwd_cond_outermost tm acc =
  if is_cond tm then tm :: acc
  else if is_comb tm then
    fwd_cond_outermost (rand tm) (fwd_cond_outermost (rator tm) acc)
  else if is_abs tm then fwd_cond_outermost (rand tm) acc
  else acc
in
let fwd_cond_select_is_constant tm =
  let (_,(x,y)) = dest_cond tm in
  match fwd_dest_word_const x, fwd_dest_word_const y with
  | Some _, Some _ -> true
  | _ -> false
in
let fwd_pick_nonconst_condition asl w =
  let terms =
    List.rev (fwd_cond_outermost w []) @
    List.concat (List.map (fun (_,th) ->
        List.rev (fwd_cond_outermost (concl th) [])) asl) in
  match List.find_opt (fun ct -> not (fwd_cond_select_is_constant ct)) terms with
  | Some ct -> let (c,_) = dest_cond ct in Some c
  | None -> None
in
let fwd_keep_split_tac c : tactic =
  let truerule = ASSUME c
  and falserule = EQF_INTRO (ASSUME (mk_neg c)) in
  let close rule fact =
    RULE_ASSUM_TAC(REWRITE_RULE[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
    CONV_TAC(REWRITE_CONV[rule; COND_CLAUSES; BITVAL_CLAUSES]) THEN
    ASSUME_TAC fact in
  ASM_CASES_TAC c THENL
    [close truerule (ASSUME c); close falserule (ASSUME (mk_neg c))]
in
let fwd_expand_bignum_int w_num =
  let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
  let eq = AP_TERM `int_of_num:num->int` w_conv in
  let eq = CONV_RULE (RAND_CONV (fwd_push_of_num_conv THENC fwd_num_const_conv)) eq in
  (rand (concl eq), eq)
in
let fwd_lf_of_eq_tm tm =
  if is_eq tm && type_of (lhand tm) = `:int` then
    match bridge_lf_of_term (lhand tm), bridge_lf_of_term (rand tm) with
    | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
    | _ -> None
  else None
in
let fwd_parse_close_goal w =
  if not (is_eq w) then failwith "FWD_REAL: goal not equality" else
  let (lhs,rhs) = dest_eq w in
  let (prod,pterm) = dest_binop `(MOD):num->num->num` lhs in
  let (rterm,operand) = dest_binop `(*):num->num->num` prod in
  let pnum = try dest_numeral pterm with _ ->
    failwith "FWD_REAL: modulus is not a numeral after rewrite" in
  let rnum = try dest_numeral rterm with _ ->
    failwith "FWD_REAL: residue factor is not a numeral" in
  (rterm, rnum, operand, pterm, pnum, rhs)
in
let fwd_find_atom_by_num atoms n =
  List.find_opt (fun t ->
    match fwd_int_atom_parts t with
    | Some n' -> aconv n' n
    | None -> false) atoms
in
let fwd_find_atom_by_word atoms wd =
  List.find_opt (fun t ->
    match fwd_val_word t with
    | Some w' -> aconv w' wd
    | None -> false) atoms
in
(* T11.138: big-M implication rows for condition bit-valued atoms.  The
   probe pins the condition atom to 1 and to 0 (the two truth values of its
   underlying boolean), propagates the existing linear rows and certified
   bounds without invoking the certificate solver, and for every atom fixed
   to a value on one branch derives the two big-M rows from
   `FWD_BIG_M_IMPL_ONE`/`FWD_BIG_M_IMPL_ZERO` and the atom's certified
   bounds.  The derived inequalities carry only the hypotheses of the rows
   and bounds actually used (the temporary pin is discharged); no target,
   modulus, literal or atom name is inspected. *)
let fwd_impl_max_conds = 32
in
let fwd_impl_max_facts_per_probe = 96
in
let fwd_impl_max_total_rows = 512
in
let fwd_tbl_ensure_atoms tbl atoms =
  List.fold_left (fun tb a ->
      let (lo,hi) = fwd_tbl_find tb a in
      let empty = match lo, hi with None, None -> true | _ -> false in
      if not empty then tb
      else
        let (lo',hi') = fwd_tbl_find (fwd_initial_tbl [a]) a in
        fwd_tbl_set tb a (lo', hi')) tbl atoms
in
let fwd_bounds_for_atom tbl x =
  let (lo,hi) = fwd_tbl_find tbl x in
  let empty = match lo, hi with None, None -> true | _ -> false in
  let (lo,hi) =
    if empty then fwd_tbl_find (fwd_initial_tbl [x]) x else (lo,hi) in
  match lo, hi with
  | Some(lv,lth), Some(hv,hth) -> Some(lv,lth,hv,hth)
  | _ -> None
in
let fwd_pin_tbl_eq tbl b v eq_th =
  let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) b in
  let hi_goal = BRIDGE_INT_LE b (bridge_int_lit v) in
  let lo_th = MP (fwd_prove_imps "fwd_pin_eq" [eq_th] lo_goal) eq_th in
  let hi_th = MP (fwd_prove_imps "fwd_pin_eq" [eq_th] hi_goal) eq_th in
  fwd_tbl_set tbl b (Some(v,lo_th), Some(v,hi_th))
in
let fwd_big_m_rows_of_imp b x v lo hi lo_th hi_th bv imp_th =
  if not (Num.le_num lo v && Num.le_num v hi) then [] else
  let hdisj =
    MP (SPEC b FWD_INT_BINARY_CASES)
      (CONJ (BRIDGE_BOUND_NONNEG b) (BRIDGE_BOUND_BITVAL_HI b)) in
  let h_lo_v = prove(BRIDGE_INT_LE (bridge_int_lit lo) (bridge_int_lit v),
                     CONV_TAC INT_REDUCE_CONV) in
  let h_v_hi = prove(BRIDGE_INT_LE (bridge_int_lit v) (bridge_int_lit hi),
                     CONV_TAC INT_REDUCE_CONV) in
  let lem =
    if Num.eq_num bv fwd_one then FWD_BIG_M_IMPL_ONE
    else FWD_BIG_M_IMPL_ZERO in
  let inst = ISPECL [b; x; bridge_int_lit v; bridge_int_lit lo;
                     bridge_int_lit hi] lem in
  let prem = CONJ hdisj
      (CONJ (end_itlist CONJ [lo_th; hi_th; h_lo_v; h_v_hi]) imp_th) in
  let th = MP inst prem in
  let one = fwd_one in
  let neg k = Num.minus_num k in
  let hi_v = Num.sub_num hi v in
  let v_lo = Num.sub_num v lo in
  let (f1, f2) =
    if Num.eq_num bv one then
      (([(x, neg one); (b, neg hi_v)], hi),
       ([(x, one); (b, neg v_lo)], neg lo))
    else
      (([(x, neg one); (b, hi_v)], v),
       ([(x, one); (b, v_lo)], neg v)) in
  let mk_row raw_th form =
    let goal = BRIDGE_INT_LE (bridge_int_lit fwd_zero)
        (bridge_lf_term form) in
    let th' =
      try
        let imp = fwd_prove_imps "fwd_big_m_norm" [raw_th] goal in
        MP imp raw_th
      with Failure _ -> raw_th in
    (th', form) in
  [mk_row (CONJUNCT1 th) f1; mk_row (CONJUNCT2 th) f2]
in
let fwd_probe_condition_branch rows atoms tbl b bv =
  let eq_tm = mk_eq(b, bridge_int_lit bv) in
  let eq_th = ASSUME eq_tm in
  let tbl_pin =
    try fwd_pin_tbl_eq tbl b bv eq_th
    with Failure s ->
      let m = if String.length s > 60 then String.sub s 0 60 else s in
      failwith ("pin:" ^ m) in
  let (outcome_kind, outcome_thm, outcome_tbl) =
    try ("ok", None, Some (fwd_propagate rows tbl_pin))
    with
    | Failure s when s = "FWD_REAL_CONTRADICTION" ->
        (match !fwd_contra_ref with
         | Some fth -> ("contra", Some fth, None)
         | None -> ("failed", None, None))
    | Failure s when s = "fwd_propagate: iteration limit" ->
        ("partial", None, Some !fwd_propagate_last_tbl)
    | Failure s ->
        let m = if String.length s > 80 then String.sub s 0 80 else s in
        ("failed:" ^ m, None, None) in
  match outcome_kind, outcome_thm, outcome_tbl with
  | "failed", _, _ -> ([], [], "failed", 0)
  | "contra", Some fth, _ ->
      let not_eq_th = NOT_INTRO (DISCH eq_tm fth) in
      let forced_v = Num.sub_num fwd_one bv in
      (match fwd_cert_force_value_from_contradiction b forced_v
               (BRIDGE_BOUND_NONNEG b) (BRIDGE_BOUND_BITVAL_HI b) not_eq_th with
       | Some eqth ->
           (match bridge_lf_row_of_thm eqth with
            | Some form -> ([], [(eqth, form)], "contra", 1)
            | None -> ([], [], "failed", 0))
       | None -> ([], [], "failed", 0))
  | _, _, Some tbl_out ->
      let status = outcome_kind in
      let forced = fwd_forced_eqs tbl_out atoms in
      let new_ineqs = ref [] in
      let count = ref 0 in
      let stopped = ref false in
      List.iter (fun (x,v,eqth_probe) ->
          if !stopped || aconv x b || !count >= fwd_impl_max_facts_per_probe then ()
          else begin
            let orig = fwd_bounds_for_atom tbl x in
            let already_fixed =
              match fwd_tbl_find tbl x with
              | Some(lv,_), Some(hv,_) ->
                  Num.eq_num lv hv && Num.eq_num lv v
              | _ -> false in
            if already_fixed then ()
            else match orig with
            | None -> ()
            | Some(lo,lth,hi,hth) ->
                if Num.le_num lo v && Num.le_num v hi then begin
                  let imp_th = DISCH eq_tm eqth_probe in
                  let rows_m =
                    fwd_big_m_rows_of_imp b x v lo hi lth hth bv imp_th in
                  if rows_m <> [] then begin
                    new_ineqs := !new_ineqs @ rows_m;
                    incr count
                  end
                end
          end) forced;
      (!new_ineqs, [], status, !count)
in
let fwd_derive_implication_rows rows atoms tbl cond_atoms =
  let take_n n l =
    let rec go k acc = function
      | [] -> List.rev acc
      | x :: xs -> if k <= 0 then List.rev acc else go (k-1) (x::acc) xs in
    go n [] l in
  let total = ref (List.length !fwd_implication_rows) in
  let rows = ref rows in
  let atoms = ref atoms in
  let tbl = ref (fwd_tbl_ensure_atoms tbl !atoms) in
  let explored = ref 0 in
  let probe_count = ref 0 in
  let derived = ref 0 in
  List.iter (fun b ->
      if !explored >= fwd_impl_max_conds || !total >= fwd_impl_max_total_rows then ()
      else if fwd_dest_bitval_atom b = None then ()
      else if not (List.exists (aconv b) !atoms) then ()
      else begin
        let (blo,bhi) = fwd_tbl_find !tbl b in
        let fixed = match blo, bhi with
          | Some(lv,_), Some(hv,_) -> Num.eq_num lv hv
          | _ -> false in
        if fixed then ()
        else begin
          incr explored;
          List.iter (fun bv ->
              if !total >= fwd_impl_max_total_rows then ()
              else begin
                incr probe_count;
                let (ineqs, eqs, status, n) =
                  try fwd_probe_condition_branch !rows !atoms !tbl b bv
                  with Failure s when s = "FWD_REAL_CONTRADICTION" -> raise (Failure s)
                     | Failure s ->
                         let m = if String.length s > 80 then String.sub s 0 80 else s in
                         ([], [], "failed:" ^ m, 0) in
                let room = max 0 (fwd_impl_max_total_rows - !total) in
                let ineqs = if List.length ineqs > room then
                    take_n room ineqs else ineqs in
                List.iter (fun row ->
                    fwd_implication_rows := !fwd_implication_rows @ [row];
                    total := !total + 1;
                    incr derived) ineqs;
                List.iter (fun (th,form) ->
                    rows := !rows @ [(th, form)];
                    List.iter (fun a ->
                        if not (List.exists (aconv a) !atoms) then
                          atoms := !atoms @ [a]) (List.map fst (fst form))) eqs;
                if fwd_stat_enabled then
                  Printf.eprintf
                    "FWD_IMPL branch=%d cond=%s pin=%s outcome=%s facts=%d rows=%d\n%!"
                    !fwd_branch_seq (string_of_term b) (Num.string_of_num bv)
                    status n (List.length ineqs);
                fwd_stat_add ("impl_probe_" ^ status) 1;
                fwd_stat_add "impl_probe_total" 1;
                fwd_stat_add "impl_rows_derived" (List.length ineqs + List.length eqs)
              end) [fwd_one; fwd_zero];
          tbl := fwd_tbl_ensure_atoms !tbl !atoms;
          if !fwd_implication_rows <> [] then begin
            let tbl' =
              try fwd_propagate_checked !rows !tbl
              with Failure s when s = "fwd_propagate: iteration limit" ->
                (fwd_stat_add "impl_reprop_limit" 1;
                 !fwd_propagate_last_tbl) in
            tbl := tbl'
          end
        end
      end) cond_atoms;
  fwd_stat_add "impl_conditions_explored" !explored;
  fwd_stat_add "impl_probes" !probe_count;
  fwd_stat_add "impl_rows_total" !derived;
  (!rows, !atoms, !tbl)
in
let fwd_condition_atoms_for_state asl w =
  let collect tm =
    List.fold_left (fun acc ct ->
        let (c,_) = dest_cond ct in
        let a = fwd_cond_b_atom c in
        if List.exists (aconv a) acc then acc else acc @ [a])
      [] (find_terms is_cond tm) in
  let all = collect w @
            List.concat (List.map (fun (_,th) -> collect (concl th)) asl) @
            !fwd_cond_b_atoms in
  List.fold_left (fun acc a ->
      if List.exists (aconv a) acc then acc else acc @ [a]) [] all
in
let fwd_fixed_atoms_of_tbl tbl atoms =
  List.filter (fun a ->
      match fwd_tbl_find tbl a with
      | Some(lv,_), Some(hv,_) -> Num.eq_num lv hv
      | _ -> false) atoms
in
let fwd_log_relevance goal classes =
  if fwd_stat_enabled && classes <> [] then begin
    fwd_stat_add ("rel_" ^ goal ^ "_total") (List.length classes);
    List.iter (fun (_,c) -> fwd_stat_add ("rel_" ^ goal ^ "_" ^ c) 1) classes;
    let counts = fwd_condition_class_counts classes in
    let cs = List.sort compare
        (List.map (fun (c,n) -> Printf.sprintf "%s=%d" c n) counts) in
    Printf.eprintf "FWD_REL branch=%d goal=%s total=%d %s\n%!"
      !fwd_branch_seq goal (List.length classes) (String.concat " " cs);
    if goal = "congruence" then begin
      let exc = List.filter_map (fun (a,c) ->
          if c = "necessary" then Some (fwd_truncate_failure_message
            (string_of_term a)) else None) classes in
      if exc <> [] then begin
        fwd_stat_add "rel_congruence_exception" (List.length exc);
        Printf.eprintf
          "FWD_REL_EXCEPTION branch=%d goal=congruence necessary=%d atoms=%s\n%!"
          !fwd_branch_seq (List.length exc) (String.concat ", " exc)
      end
    end
  end
in
let fwd_prove_w_lt_p rows tbl atoms forbidden w_int_tm pnum =
  let rec pick i =
    let v = mk_var("fwd_w"^string_of_int i, `:int`) in
    if List.exists (fun t -> mem v (frees t)) forbidden then pick (i+1) else v in
  let wv = pick 0 in
  let h_ge_tm = BRIDGE_INT_LE (bridge_int_lit pnum) wv in
  let h_eq_tm = mk_eq(wv, w_int_tm) in
  let h_ge_th = ASSUME h_ge_tm in
  let h_eq_th = ASSUME h_eq_tm in
  let eq_form = match bridge_lf_row_of_thm h_eq_th with
    | Some f when not (fwd_lf_zero f) -> f
    | _ -> failwith "FWD_REAL: cannot linearise bound definition" in
  let rows_aug = (h_eq_th, eq_form) :: rows in
  let tbl_aug = fwd_tbl_set tbl wv (Some(pnum, h_ge_th), None) in
  let lit_of_int i = bridge_int_lit (Num.num_of_int i) in
  let bound_ths_for a v eq_th =
    let n = lit_of_int v in
    let lo = MP (fwd_prove_imps "fwd_split_bound" [eq_th]
        (BRIDGE_INT_LE n a)) eq_th in
    let hi = MP (fwd_prove_imps "fwd_split_bound" [eq_th]
        (BRIDGE_INT_LE a n)) eq_th in
    (lo, hi) in
  let goal_atoms = match bridge_lf_of_term w_int_tm with
    | Some (xs,_) -> List.map fst xs
    | None -> [] in
  let add_cand acc a =
    if fwd_dest_bitval_atom a = None then acc
    else if List.exists (aconv a) acc then acc
    else acc @ [a] in
  let row_cands pred =
    List.fold_left (fun acc row ->
      if pred row then List.fold_left (fun acc a -> add_cand acc a)
          acc (fwd_row_atoms row)
      else acc) [] rows in
  let related = row_cands (fun row ->
      let ats = fwd_row_atoms row in
      List.exists (fun a -> List.exists (aconv a) goal_atoms) ats) in
  let others = List.fold_left add_cand [] atoms in
  (* Lookahead uses every certified bitval atom present in the atom list,
     the bounds table or the augmented rows, not only the relevance-filtered
     split candidates: a contradiction through any 0/1 atom closes the
     augmented system. *)
  let all_bitvals =
    let acc = List.fold_left add_cand [] atoms in
    let acc = List.fold_left (fun acc (a, _) -> add_cand acc a) acc tbl_aug in
    List.fold_left (fun acc row ->
        List.fold_left (fun acc a -> add_cand acc a) acc (fwd_row_atoms row))
      acc rows_aug in
  let lookahead_candidates = related @
    List.filter (fun a -> not (List.exists (aconv a) related)) all_bitvals in
  let cond_atoms = !fwd_branch_condition_atoms in
  let range_classes =
    match bridge_lf_of_term w_int_tm with
    | Some wf ->
        let cs = fwd_condition_classify ~modulus:None
            ~goal_atoms:(List.map fst (fst wf)) ~residual:wf
            ~fixed:(fwd_fixed_atoms_of_tbl tbl atoms)
            ~rows:(List.map snd rows) cond_atoms in
        fwd_log_relevance "range" cs;
        cs
    | None -> [] in
  let keep_candidate a =
    if not (List.exists (aconv a) cond_atoms) then true
    else match List.find_opt (fun (b,_) -> aconv b a) range_classes with
      | Some(_, "irrelevant") | Some(_, "eliminable") -> false
      | _ -> true in
  let related = List.filter keep_candidate related in
  let others = List.filter keep_candidate others in
  let candidates = related @
    List.filter (fun a -> not (List.exists (aconv a) related)) others in
  let split_budget = ref 64 in
  let rec prove_assumed depth tbl_step =
    if !split_budget <= 0 then None
    else begin
      decr split_budget;
      fwd_contra_ref := None;
      let prop =
        try Some (fwd_propagate rows_aug tbl_step)
        with Failure s when s = "FWD_REAL_CONTRADICTION" -> None
           | Failure s when s = "fwd_propagate: iteration limit" ->
               fwd_stat_add "w_lt_propagate_limit" 1;
               None in
      match prop with
      | None ->
          (match !fwd_contra_ref with Some th -> Some th | None -> None)
      | Some tbl_next ->
          if depth <= 0 then None
          else begin
            let is_cand a =
              (match fwd_dest_bitval_atom a with Some _ -> true | None -> false) &&
              (match fwd_tbl_find tbl_next a with
               | Some(lv,_), Some(hv,_) ->
                   Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
               | _ -> false) in
            let solve_branch a v =
              let n = lit_of_int v in
              let eq_tm = mk_eq(a, n) in
              let eq_th = ASSUME eq_tm in
              let (lo_th, hi_th) = bound_ths_for a v eq_th in
              let vnum = Num.num_of_int v in
              let tbl_b = fwd_tbl_set tbl_next a
                  (Some(vnum, lo_th), Some(vnum, hi_th)) in
              let res = prove_assumed (depth - 1) tbl_b in
              (eq_tm, res) in
            let rec try_cands = function
              | [] -> None
              | a :: rest ->
                  if not (is_cand a) then try_cands rest
                  else if !split_budget <= 0 then None
                  else begin
                    let (_, r0) = solve_branch a 0 in
                    match r0 with
                    | None -> try_cands rest
                    | Some fth0 ->
                        let (_, r1) = solve_branch a 1 in
                        (match r1 with
                         | None -> try_cands rest
                         | Some fth1 ->
                             let disj_th =
                               let h0 = BRIDGE_BOUND_NONNEG a in
                               let h1 = BRIDGE_BOUND_BITVAL_HI a in
                               MP (SPEC a FWD_INT_BINARY_CASES) (CONJ h0 h1) in
                             Some (DISJ_CASES disj_th fth0 fth1))
                  end in
            try_cands candidates
          end
    end in
  (* One-step lookahead over the augmented row/bound system.  A certified
     binary atom whose two 0/1 assignments are both refuted by exact integer
     interval propagation has no value left; binary case analysis then yields
     a contradiction.  A single refuted value is itself a bound and is
     applied to the numeric screen before continuing.  The numeric screen
     only selects candidates; every kept refutation is replayed in the kernel
     from the supplied rows and bound theorems (fail-closed on any failure). *)
  let wlt_lookahead_max_rounds = 16 in
  let wlt_lookahead_max_tries = 512 in
  let numeric_bounds tbl =
    List.map (fun (a, (lo, hi)) ->
        (a, ((match lo with Some (v, _) -> Some v | None -> None),
             (match hi with Some (v, _) -> Some v | None -> None)))) tbl in
  let pin_infeasible forms nb a v =
    let b = (a, (Some v, Some v)) ::
      List.filter (fun (x, _) -> not (aconv x a)) nb in
    let (_, infeasible) = fwd_cert_interval_narrow forms b a in
    infeasible in
  let lookahead_close () =
    let forms = List.map snd rows_aug in
    let is_bin nb a =
      match List.find_opt (fun (x, _) -> aconv x a) nb with
      | Some (_, (Some lv, Some hv)) ->
          Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
      | _ -> false in
    let rec screen rounds nb forced tried_total =
      if rounds <= 0 || tried_total >= wlt_lookahead_max_tries then
        (None, List.rev forced)
      else begin
        let contra = ref None in
        let forced_now = ref None in
        let tried = ref 0 in
        let stop = ref false in
        List.iter (fun a ->
            if not !stop && !contra = None && !forced_now = None && is_bin nb a then begin
              incr tried;
              if tried_total + !tried > wlt_lookahead_max_tries then begin
                fwd_stat_add "w_lt_lookahead_cap" (tried_total + !tried);
                stop := true
              end else begin
                let bad0 = pin_infeasible forms nb a fwd_zero in
                let bad1 = pin_infeasible forms nb a fwd_one in
                match bad0, bad1 with
                | true, true -> contra := Some a
                | true, false -> forced_now := Some (a, fwd_one)
                | false, true -> forced_now := Some (a, fwd_zero)
                | false, false -> ()
              end
            end) lookahead_candidates;
        match !contra with
        | Some a -> (Some a, List.rev forced)
        | None ->
            (match !forced_now with
             | Some (a, v) ->
                 let nb' = (a, (Some v, Some v)) ::
                   List.filter (fun (x, _) -> not (aconv x a)) nb in
                 screen (rounds - 1) nb' ((a, v) :: forced)
                   (tried_total + !tried)
             | None -> (None, List.rev forced))
      end in
    let (contra, forced) =
      screen wlt_lookahead_max_rounds (numeric_bounds tbl_aug) [] 0 in
    match contra with
    | None -> None
    | Some contra_atom ->
        let tbl_k = ref tbl_aug in
        let ok = ref true in
        List.iter (fun (a, v) ->
            if !ok then begin
              let pin = Num.sub_num fwd_one v in
              match fwd_pair_refute_assignment rows_aug !tbl_k [(a, pin)] with
              | None -> ok := false
              | Some rth ->
                  let not_eq_th = NOT_INTRO rth in
                  let (lo_opt, hi_opt) = fwd_tbl_find !tbl_k a in
                  (match lo_opt, hi_opt with
                   | Some (_, lo_th), Some (_, hi_th) ->
                       (match fwd_cert_force_value_from_contradiction
                                a v lo_th hi_th not_eq_th with
                        | None -> ok := false
                        | Some eqth ->
                            let vi = if Num.eq_num v fwd_zero then 0 else 1 in
                            let (lth, hth) = bound_ths_for a vi eqth in
                            tbl_k := fwd_tbl_set !tbl_k a
                              (Some (v, lth), Some (v, hth)))
                   | _ -> ok := false)
            end) forced;
        if not !ok then None else
        match fwd_pair_refute_assignment rows_aug !tbl_k [(contra_atom, fwd_zero)],
              fwd_pair_refute_assignment rows_aug !tbl_k [(contra_atom, fwd_one)] with
        | Some r0, Some r1 ->
            let lo_th = BRIDGE_BOUND_NONNEG contra_atom in
            let hi_th = BRIDGE_BOUND_BITVAL_HI contra_atom in
            let disj = MP (SPEC contra_atom FWD_INT_BINARY_CASES)
                (CONJ lo_th hi_th) in
            let h0 = ASSUME (mk_eq(contra_atom, bridge_int_lit fwd_zero)) in
            let h1 = ASSUME (mk_eq(contra_atom, bridge_int_lit fwd_one)) in
            Some (DISJ_CASES disj (MP r0 h0) (MP r1 h1))
        | _ -> None in
  let fth = match lookahead_close () with
    | Some th -> fwd_stat_add "w_lt_lookahead_hit" 1; th
    | None ->
        fwd_stat_add "w_lt_lookahead_miss" 1;
        (match prove_assumed fwd_split_limit tbl_aug with
    | Some th -> th
    | None ->
        (* Before refusing, try the bounded exact rational linear-contradiction
           certificate over the same augmented rows and bounds.  It is
           fail-closed and uses only the supplied premises. *)
        (match fwd_try_linear_contradiction rows_aug tbl_aug with
         | Some fth ->
             fwd_stat_add "w_lt_linear_fallback_hit" 1;
             fth
         | None ->
             fwd_stat_add "w_lt_linear_fallback_miss" 1;
             (try
                let residual =
                  match bridge_lf_of_term w_int_tm with
                  | Some f -> f | None -> ([], fwd_zero) in
                fwd_dump_refusal ~atoms:(w_int_tm :: atoms) ~rows_acc:rows_aug
                  ~tbl:tbl_aug ~forced:[] ~bad:[] ~split:[] ~residual
                  ~tag:"w_lt_p_refuse"
              with _ -> ());
             failwith (Printf.sprintf
               "FWD_SPLIT_LIMIT: could not prove output < modulus within %d split levels%s"
               fwd_split_limit
               (let c = !fwd_wc_cap_line () in
                if c = "" then "" else " [" ^ c ^ "]")))) in
  let imp1 = DISCH h_eq_tm (DISCH h_ge_tm fth) in
  let gen = GEN wv imp1 in
  let spec = SPEC w_int_tm gen in
  let le_false = MP spec (REFL w_int_tm) in
  EQ_MP (ISPECL [bridge_int_lit pnum; w_int_tm] FWD_LE_FALSE_LT) le_false
in
let fwd_factor_rewrite_tac : tactic = fun (asl,w) ->
  if not (is_eq w) then failwith "FWD_REAL: goal is not an equality" else
  let (lhs,rhs) = dest_eq w in
  let (prod,pterm) = dest_binop `(MOD):num->num->num` lhs in
  let (factor,operand) = dest_binop `(*):num->num->num` prod in
  let (base,exp_tm) = dest_binop `(EXP):num->num->num` factor in
  if not (aconv base `2`) then failwith "FWD_REAL: forward factor is not 2 EXP N";
  let pnum = try dest_numeral pterm with _ ->
    failwith "FWD_REAL: modulus is not a numeral after rewrite" in
  let exp_num = try dest_numeral exp_tm with _ ->
    failwith "FWD_REAL: exponent is not a numeral" in
  let exp_val = Num.power_num fwd_two exp_num in
  let q = Num.quo_num exp_val pnum in
  let r = Num.mod_num exp_val pnum in
  let q_tm = mk_numeral q and r_tm = mk_numeral r in
  let rel_tm = mk_eq(factor,
      mk_binop `(+):num->num->num`
        (mk_binop `(*):num->num->num` q_tm pterm) r_tm) in
  let rel_th = try prove(rel_tm, CONV_TAC NUM_REDUCE_CONV) with _ ->
    failwith "FWD_REAL: exponent/modulus do not give 2^W = q*p + r" in
  let rprod = mk_binop `(*):num->num->num` r_tm operand in
  let lhs_mod = mk_binop `(MOD):num->num->num` prod pterm in
  let rhs_mod = mk_binop `(MOD):num->num->num` rprod pterm in
  let eq_tm = mk_eq(lhs_mod, rhs_mod) in
  let eq_th = try prove(eq_tm, REWRITE_TAC[rel_th; FWD_FACTOR_SPLIT] THEN REFL_TAC) with _ ->
    failwith "FWD_REAL: cannot rewrite forward factor" in
  (REWRITE_TAC[eq_th]) (asl,w)
in
(* ------------------------------------------------------------------------- *)
(* T11.138 word-congruence, word-meaning and simulation-proposed inference.  *)
(*                                                                           *)
(* Generic rules over the decoded integer rows and certified bounds:         *)
(*  - machine-word congruence: exact modular elimination modulo 2^64 finds  *)
(*    linear row combinations whose centred residue is bounded strictly     *)
(*    inside (-2^64, 2^64); the kernel proves the residue is zero via        *)
(*    int_congruent and INT_CONG_IMP_EQ (bounded congruence implies           *)
(*    equality).  Both single row-basis relations and equal normal-form      *)
(*    column pairs (the Montgomery-cancellation pattern) are derived;        *)
(*  - word meaning rows: a word_neg(word(bitval b)) value and a double       *)
(*    negation value, plus generic quotient/subword rows for word_ushr of a  *)
(*    word whose subword is present (fresh atom with certified upper bound); *)
(*  - negation masks: word_and (word K) (word_neg r) for r certified 0/1     *)
(*    is proved by FWD_VAL_WORD_AND_NEG_BINARY;                              *)
(*  - simulation-proposed facts: a bounded deterministic sample of concrete *)
(*    inputs is pushed through the linear rows to propose constant bits,     *)
(*    tightened small bounds and equal binary pairs; every proposal is       *)
(*    independently proved in the kernel by bounded interval contradiction   *)
(*    (or discarded).  Sampling only suggests; proof establishes each fact.  *)
(* No target, modulus value, routine, atom name or register is inspected;    *)
(* all passes are bounded and fail closed on any cap or replay failure.      *)
(* ------------------------------------------------------------------------- *)

let fwd_wc_timed label f =
  let t0 = Sys.time () in
  let r = f () in
  fwd_stat_call label (Sys.time () -. t0) 0;
  r
in
let fwd_wc_debug msg =
  (try if Sys.getenv "TEKMERION_FWC_DEBUG" = "1" then
     (try Printf.eprintf "FWC_DEBUG: %s\n%!" msg with _ -> ())
   with Not_found -> ())
in
(* Every cap or early exit in the fwd_wc_* region records its name and the
   observed size; the recorded caps are printed with any refusal message. *)
let fwd_wc_caps : (string * int) list ref = ref []
in
let fwd_wc_cap name size =
  let prev = try List.assoc name !fwd_wc_caps with Not_found -> min_int in
  if size > prev then begin
    fwd_wc_caps := (name, size) :: List.remove_assoc name !fwd_wc_caps;
    fwd_wc_debug (Printf.sprintf "cap %s size=%d" name size);
    fwd_stat_add ("wc_cap_" ^ name) 1
  end
in
let fwd_wc_cap_string () =
  if !fwd_wc_caps = [] then ""
  else " [wc caps: " ^
       String.concat ","
         (List.rev_map (fun (n, s) -> Printf.sprintf "%s=%d" n s)
            !fwd_wc_caps) ^ "]"
in
let fwd_wc_cap_reset () = fwd_wc_caps := []
in
let () =
  fwd_wc_cap_line := (fun () ->
    if !fwd_wc_caps = [] then ""
    else "wc_caps " ^
         String.concat " "
           (List.rev_map (fun (n, s) -> Printf.sprintf "%s=%d" n s)
              !fwd_wc_caps))
in
let fwd_wc_pair_hints : (term * term) list ref = ref []
in
let fwd_wc_const_hints : (term * Num.num) list ref = ref []
in
let fwd_wc_hint_reset () =
  fwd_wc_pair_hints := [];
  fwd_wc_const_hints := [];
  fwd_wc_cap_reset ()
in
let fwd_wc_hint_pair_add x y =
  if List.length !fwd_wc_pair_hints < 512 then begin
    if not (List.exists (fun (a, b) ->
         (aconv a x && aconv b y) || (aconv a y && aconv b x))
         !fwd_wc_pair_hints)
    then fwd_wc_pair_hints := (x, y) :: !fwd_wc_pair_hints
  end else fwd_wc_cap "wc_hint_pair_cap" (List.length !fwd_wc_pair_hints)
in
let fwd_wc_hint_const_add a v =
  if List.length !fwd_wc_const_hints < 512 then begin
    if not (List.exists (fun (a', v') -> aconv a' a && Num.eq_num v' v)
         !fwd_wc_const_hints)
    then fwd_wc_const_hints := (a, v) :: !fwd_wc_const_hints
  end else fwd_wc_cap "wc_hint_const_cap" (List.length !fwd_wc_const_hints)
in
let fwd_wc_max_atoms = 512
in
let fwd_wc_max_rows = 512
in
let fwd_wc_max_cand_terms = 6
in
let fwd_wc_max_derived = 192
in
let fwd_wc_max_peel = 4
in
let fwd_wc_sim_samples = 64
in
let fwd_wc_sim_min_valid = 16
in
let fwd_wc_sim_pair_attempts = 512
in
let fwd_wc_max_stage_facts = 256
in
let fwd_wc_mod_pair_attempts = 256
in
let fwd_wc_lookahead_max_atoms = 4
in
let fwd_wc_lookahead_max_tries = 128
in
let fwd_wc_row_prep_max_ops = 4000000
in
let fwd_wc_cong_bits = 64
in
let fwd_wc_cong_modulus = fwd_pow2 fwd_wc_cong_bits
in
let fwd_wc_two32 = Num.num_of_int 4294967296
in
let fwd_wc_quot_bits = 130
in
let fwd_wc_quot_bound = fwd_pow2 fwd_wc_quot_bits
in
let fwd_wc_i64_to_num v =
  let hi = Int64.shift_right_logical v 32 in
  let lo = Int64.logand v 0xffffffffL in
  Num.add_num
    (Num.mult_num (Num.num_of_int (Int64.to_int hi)) fwd_wc_two32)
    (Num.num_of_int (Int64.to_int lo))
in
let fwd_wc_num_to_i64 z =
  let m = Num.mod_num z fwd_wc_cong_modulus in
  let hi = Num.quo_num m fwd_wc_two32 in
  let lo = Num.mod_num m fwd_wc_two32 in
  let hi_i = Num.int_of_num hi and lo_i = Num.int_of_num lo in
  Int64.logor (Int64.shift_left (Int64.of_int hi_i) 32) (Int64.of_int lo_i)
in
let fwd_wc_signed_i64_to_num v =
  let u = fwd_wc_i64_to_num v in
  if Int64.compare v 0L >= 0 then u
  else Num.sub_num u fwd_wc_cong_modulus
in
let fwd_wc_modB z = Num.mod_num z fwd_wc_cong_modulus
in
let fwd_wc_inv_i64 a =
  let rec go x n =
    if n = 0 then x
    else go (Int64.mul x (Int64.sub 2L (Int64.mul a x))) (n - 1) in
  go a 8
in
let fwd_wc_make_index atoms =
  let arr = Array.of_list atoms in
  let h = Hashtbl.create (max 16 (2 * Array.length arr)) in
  Array.iteri (fun i a ->
      let key = Hashtbl.hash_param 12 160 a in
      let prev = try Hashtbl.find h key with Not_found -> [] in
      Hashtbl.replace h key ((i, a) :: prev)) arr;
  let find t =
    let key = Hashtbl.hash_param 12 160 t in
    match Hashtbl.find_opt h key with
    | None -> None
    | Some es ->
        (try Some (fst (List.find (fun (_, a) -> aconv a t) es))
         with Not_found -> None) in
  (arr, find)
in
let fwd_wc_row_vec_of_form ncols form find_idx =
  let vec = Array.make ncols 0L in
  let (xs, c) = form in
  List.iter (fun (a, k) ->
      if not (Num.eq_num k fwd_zero) then begin
        if not (Num.is_integer_num k) then failwith "FWD_WC_NONINT";
        let i = match find_idx a with
          | Some i -> i | None -> failwith "FWD_WC_ATOM" in
        vec.(i) <- Int64.add vec.(i) (fwd_wc_num_to_i64 k)
      end) xs;
  vec.(ncols - 1) <- fwd_wc_num_to_i64 c;
  vec
in
let fwd_wc_build_basis ncols forms find_idx =
  let nrows = List.length forms in
  let rows_vec = Array.of_list
      (List.map (fun f -> fwd_wc_row_vec_of_form ncols f find_idx) forms) in
  let basis = Array.make ncols None in
  let nops = ref 0 in
  Array.iteri (fun rid row0 ->
      let v = Array.copy row0 in
      let w = Array.make nrows 0L in
      w.(rid) <- 1L;
      let changed = ref true in
      while !changed do
        incr nops;
        if !nops > 32 * ncols * max 1 nrows then failwith "FWD_WC_BASIS_FUEL";
        changed := false;
        let j = ref 0 in
        while !j < ncols && not !changed do
          let c = v.(!j) in
          if c <> 0L then begin
            match basis.(!j) with
            | Some (bm, bw, _) ->
                for k = 0 to ncols - 1 do
                  v.(k) <- Int64.sub v.(k) (Int64.mul c bm.(k))
                done;
                for k = 0 to nrows - 1 do
                  w.(k) <- Int64.sub w.(k) (Int64.mul c bw.(k))
                done;
                changed := true
            | None -> ()
          end;
          incr j
        done
      done;
      let piv = ref (-1) in
      for j = 0 to ncols - 1 do
        if !piv < 0 && Int64.logand v.(j) 1L = 1L then piv := j
      done;
      if !piv >= 0 then begin
        let inv = fwd_wc_inv_i64 v.(!piv) in
        let bm = Array.map (fun x -> Int64.mul x inv) v in
        let bw = Array.map (fun x -> Int64.mul x inv) w in
        basis.(!piv) <- Some (bm, bw, !piv)
      end) rows_vec;
  (rows_vec, basis)
in
let fwd_wc_reduce_zero basis ncols nrows target =
  let v = Array.make ncols 0L in
  List.iter (fun (i, k) -> v.(i) <- Int64.add v.(i) k) target;
  let w = Array.make nrows 0L in
  let changed = ref true in
  let fuel = ref 0 in
  while !changed do
    incr fuel;
    if !fuel > 32 * ncols + 1024 then failwith "FWD_WC_REDUCE_FUEL";
    changed := false;
    let j = ref 0 in
    while !j < ncols && not !changed do
      let c = v.(!j) in
      if c <> 0L then begin
        match basis.(!j) with
        | Some (bm, bw, _) ->
            for k = 0 to ncols - 1 do
              v.(k) <- Int64.sub v.(k) (Int64.mul c bm.(k))
            done;
            for k = 0 to nrows - 1 do
              w.(k) <- Int64.add w.(k) (Int64.mul c bw.(k))
            done;
            changed := true
        | None -> ()
      end;
      incr j
    done
  done;
  let zero = ref true in
  for j = 0 to ncols - 1 do
    if v.(j) <> 0L then zero := false
  done;
  if !zero then Some w else None
in
let fwd_wc_normal_form basis ncols target =
  let v = Array.make ncols 0L in
  List.iter (fun (i, k) -> v.(i) <- Int64.add v.(i) k) target;
  let changed = ref true in
  let fuel = ref 0 in
  while !changed do
    incr fuel;
    if !fuel > 32 * ncols + 1024 then failwith "FWD_WC_NF_FUEL";
    changed := false;
    let j = ref 0 in
    while !j < ncols && not !changed do
      let c = v.(!j) in
      if c <> 0L then begin
        match basis.(!j) with
        | Some (bm, _, _) ->
            for k = 0 to ncols - 1 do
              v.(k) <- Int64.sub v.(k) (Int64.mul c bm.(k))
            done;
            changed := true
        | None -> ()
      end;
      incr j
    done
  done;
  v
in
let fwd_wc_nf_key v =
  let buf = Buffer.create 128 in
  Array.iteri (fun j x ->
      if x <> 0L then
        (Buffer.add_string buf (string_of_int j); Buffer.add_char buf ':';
         Buffer.add_string buf (Printf.sprintf "%Lx" x); Buffer.add_char buf ',')) v;
  Buffer.contents buf
in
let fwd_wc_weights_to_num w =
  let acc = ref [] in
  Array.iteri (fun i k ->
      if k <> 0L then acc := (i, fwd_wc_signed_i64_to_num k) :: !acc) w;
  List.rev !acc
in
let fwd_wc_form_interval tbl rterms rc =
  let rec go lo hi = function
    | [] -> Some (lo, hi)
    | (a, k) :: rest ->
        (match fwd_pair_tbl_find tbl a with
         | Some (lv, _), Some (hv, _)
           when Num.is_integer_num lv && Num.is_integer_num hv ->
             let (l, u) =
               if Num.lt_num k fwd_zero then
                 (Num.mult_num k hv, Num.mult_num k lv)
               else (Num.mult_num k lv, Num.mult_num k hv) in
             go (Num.add_num lo l) (Num.add_num hi u) rest
         | _ -> None) in
  go rc rc rterms
in
let fwd_wc_tbl_bounds_ths tbl ts =
  let rec go acc = function
    | [] -> Some acc
    | (a, _) :: rest ->
        (match fwd_pair_tbl_find tbl a with
         | Some (_, lth), Some (_, hth) -> go (lth :: hth :: acc) rest
         | _ -> None) in
  go [] ts
in
let fwd_wc_prove_cong_zero rows_list tbl weights target =
  let (ts, tc) = target in
  if ts = [] then None else
  try
    let comb_th = fwd_elim_combine_cached rows_list weights in
    let comb_form = match fwd_elim_row_form comb_th with
      | Some f -> f
      | None -> failwith "FWD_WC_COMB_FORM" in
    let diff = bridge_lf_add comb_form (bridge_lf_neg target) in
    let q_parts =
      List.map (fun (a, k) ->
          if not (Num.is_integer_num k) ||
             not (Num.eq_num (fwd_wc_modB k) fwd_zero) then
            failwith "FWD_WC_NOT_DIV"
          else (a, Num.quo_num k fwd_wc_cong_modulus)) (fst diff) in
    let qc = snd diff in
    if not (Num.is_integer_num qc) || not (Num.eq_num (fwd_wc_modB qc) fwd_zero) then
      failwith "FWD_WC_NOT_DIV_C";
    let k_form = bridge_lf_neg (q_parts, Num.quo_num qc fwd_wc_cong_modulus) in
    let k_tm = bridge_lf_term k_form in
    let tterm = bridge_lf_term target in
    let n_tm = bridge_int_lit fwd_wc_cong_modulus in
    let zero_tm = bridge_int_lit fwd_zero in
    let rel_goal =
      mk_eq(tterm, mk_binop bridge_int_mul_tm n_tm k_tm) in
    let rel_th = fwd_prove_imps_mp "fwd_wc_cong_rel" [comb_th] rel_goal in
    let bths = match fwd_wc_tbl_bounds_ths tbl ts with
      | Some ths -> ths | None -> failwith "FWD_WC_NO_BOUNDS" in
    let inner = mk_binop `(-):int->int->int` tterm zero_tm in
    let neg_n = mk_comb(bridge_int_neg_tm, n_tm) in
    let g_lo = BRIDGE_INT_LT neg_n inner in
    let g_hi = BRIDGE_INT_LT inner n_tm in
    let h_lo = fwd_prove_imps_mp "fwd_wc_cong_lo" bths g_lo in
    let h_hi = fwd_prove_imps_mp "fwd_wc_cong_hi" bths g_hi in
    let abs_th = MP (ISPEC inner FWD_INT_ABS_LT_B) (CONJ h_lo h_hi) in
    let hsub = TRANS (ISPEC tterm INT_SUB_RZERO) rel_th in
    let cong_th =
      MP (ISPECL [tterm; zero_tm; n_tm; k_tm] FWD_INT_CONG_EQ_DIFF) hsub in
    let eq0_th =
      MP (ISPECL [tterm; zero_tm; n_tm] INT_CONG_IMP_EQ)
        (CONJ abs_th cong_th) in
    let form = match fwd_elim_row_form eq0_th with
      | Some f -> f
      | None -> failwith "FWD_WC_EQ_FORM" in
    let facts = ref [(eq0_th, form)] in
    let q_small =
      fst k_form <> [] &&
      List.length (fst k_form) <= fwd_wc_max_cand_terms &&
      List.for_all (fun (_, k) ->
          Num.lt_num (Num.abs_num k) fwd_wc_quot_bound) (fst k_form) &&
      Num.lt_num (Num.abs_num (snd k_form)) fwd_wc_quot_bound in
    if not q_small then
      fwd_wc_cap (if fst k_form = [] then "wc_quot_empty"
                  else "fwd_wc_quot_guard") (List.length (fst k_form));
    if q_small then begin
      let nz_goal = mk_neg(mk_eq(n_tm, zero_tm)) in
      let nz_th = fwd_prove_imps "fwd_wc_cong_nz" [] nz_goal in
      let mul0_th = TRANS (SYM rel_th) eq0_th in
      let k_zero_th =
        MP (ISPECL [n_tm; k_tm] FWD_INT_MUL_NZ_ZERO)
           (CONJ nz_th mul0_th) in
      match fwd_elim_row_form k_zero_th with
      | Some qform -> facts := !facts @ [(k_zero_th, qform)]
      | None -> ()
    end;
    Some !facts
  with Failure s ->
    fwd_wc_cap ("wc_cong_zero:" ^ s) (List.length rows_list);
    fwd_wc_debug ("cong_zero: " ^ s); None
in
let fwd_wc_atom_is_binary tbl a =
  match fwd_pair_tbl_find tbl a with
  | Some (lv, _), Some (hv, _) ->
      Num.is_integer_num lv && Num.is_integer_num hv &&
      Num.le_num fwd_zero lv && Num.le_num lv hv &&
      Num.le_num hv fwd_one
  | _ -> false
in
let fwd_wc_atom_in_word_range tbl a =
  match fwd_pair_tbl_find tbl a with
  | Some (lv, _), Some (hv, _) ->
      Num.is_integer_num lv && Num.is_integer_num hv &&
      Num.le_num fwd_zero lv &&
      Num.lt_num hv fwd_wc_cong_modulus
  | _ -> false
in
let fwd_wc_form_is_zero (xs, c) =
  List.for_all (fun (_, k) -> Num.eq_num k fwd_zero) xs &&
  Num.eq_num c fwd_zero
in
let fwd_wc_pivot_of_form (xs, _) =
  List.find_opt (fun (_, k) -> not (Num.eq_num k fwd_zero)) xs
in
(* Sparse exact-rational row helpers for duplicate and dependence filtering.
   A row is a linear form over atom columns plus one constant column; the
   representation is an ascending list of (column, rational coefficient). *)
let fwd_wc_sparse_addc acc i k =
  if Num.eq_num k fwd_zero then acc else
  let rec go done_ = function
    | [] -> List.rev ((i,k) :: done_)
    | (j,k0) :: rest when j < i -> go ((j,k0) :: done_) rest
    | (j,k0) :: rest when j = i ->
        let k' = Num.add_num k0 k in
        let acc' = if Num.eq_num k' fwd_zero then done_ else (j,k') :: done_ in
        List.rev_append acc' rest
    | rest -> List.rev_append done_ ((i,k) :: rest) in
  go [] acc
in
let fwd_wc_sparse_add a b =
  List.fold_left (fun acc (i,k) -> fwd_wc_sparse_addc acc i k) a b
in
let fwd_wc_sparse_scale k a =
  if Num.eq_num k fwd_zero then [] else
  List.filter_map (fun (i,x) ->
      let y = Num.mult_num k x in
      if Num.eq_num y fwd_zero then None else Some (i,y)) a
in
let fwd_wc_form_atoms forms =
  List.fold_left (fun acc (xs, _) ->
      List.fold_left (fun acc (a, k) ->
          if Num.eq_num k fwd_zero || List.exists (aconv a) acc then acc
          else acc @ [a]) acc xs) [] forms
in
let fwd_wc_form_sparse form find_idx natoms =
  let (xs,c) = form in
  let acc = ref [] in
  List.iter (fun (a,k) ->
      if not (Num.eq_num k fwd_zero) then
        match find_idx a with
        | Some i -> acc := fwd_wc_sparse_addc !acc i k
        | None -> raise (Failure "FWD_WC_ROW_PREP_ATOM")) xs;
  if not (Num.eq_num c fwd_zero) then
    acc := fwd_wc_sparse_addc !acc natoms c;
  !acc
in
let fwd_wc_sparse_key v =
  if v = [] then "" else begin
    let lcm = List.fold_left (fun acc (_,k) ->
        let (_,d) = numdom k in
        let d = Num.abs_num d in
        if Num.eq_num d fwd_zero then acc else fwd_elim_lcm_num acc d)
        fwd_one v in
    let ints = List.map (fun (i,k) ->
        let q = Num.mult_num lcm k in
        if not (Num.is_integer_num q) then
          raise (Failure "FWD_WC_ROW_PREP_NONINT");
        (i, q)) v in
    let g = List.fold_left (fun acc (_,k) ->
        if Num.eq_num k fwd_zero then acc
        else let ak = Num.abs_num k in
          if Num.eq_num acc fwd_zero then ak else gcd_num acc ak)
        fwd_zero ints in
    let g = if Num.eq_num g fwd_zero then fwd_one else g in
    let ints = List.map (fun (i,k) -> (i, Num.div_num k g)) ints in
    let ints = match ints with
      | (_,k0) :: _ when Num.lt_num k0 fwd_zero ->
          List.map (fun (i,k) -> (i, Num.minus_num k)) ints
      | _ -> ints in
    let buf = Buffer.create 64 in
    List.iter (fun (i,k) ->
        Buffer.add_string buf (string_of_int i);
        Buffer.add_char buf ':';
        Buffer.add_string buf (Num.string_of_num k);
        Buffer.add_char buf ',') ints;
    Buffer.contents buf
  end
in
let fwd_wc_sparse_reduce basis v ops =
  let rec go v =
    incr ops;
    if !ops > fwd_wc_row_prep_max_ops then
      raise (Failure "FWD_WC_ROW_PREP_FUEL");
    let rec find = function
      | [] -> None
      | (i,k) :: rest ->
          (match basis.(i) with
           | Some bm -> Some (k,bm)
           | None -> find rest) in
    match find v with
    | None -> v
    | Some (k,bm) ->
        go (fwd_wc_sparse_add v (fwd_wc_sparse_scale (Num.minus_num k) bm)) in
  go v
in
let fwd_wc_sparse_add_basis basis v =
  match v with
  | [] -> ()
  | (piv, coeff) :: _ ->
      let inv = Num.div_num fwd_one coeff in
      basis.(piv) <- Some (fwd_wc_sparse_scale inv v)
in
(* Drop exact duplicate rows (proportional up to a nonzero rational scale). *)
let fwd_wc_dedup_indices forms =
  let atoms = fwd_wc_form_atoms forms in
  let natoms = List.length atoms in
  let (_, find_idx) = fwd_wc_make_index atoms in
  let seen = Hashtbl.create (max 16 (2 * List.length forms)) in
  let kept = ref [] and dropped = ref 0 in
  List.iteri (fun i form ->
      let key = fwd_wc_sparse_key (fwd_wc_form_sparse form find_idx natoms) in
      if Hashtbl.mem seen key then incr dropped
      else begin
        Hashtbl.add seen key ();
        kept := i :: !kept
      end) forms;
  (List.rev !kept, !dropped)
in
(* Drop rows linearly dependent on earlier rows, with exact rational row-space
   elimination over the atom columns and the constant column.  Rows that
   reduce to the zero form are dependent.  Returns the kept row indices and the
   number of dropped rows. *)
let fwd_wc_independent_indices forms =
  let atoms = fwd_wc_form_atoms forms in
  let natoms = List.length atoms in
  let ncols = natoms + 1 in
  let (_, find_idx) = fwd_wc_make_index atoms in
  let basis = Array.make ncols None in
  let kept_rev = ref [] in
  let dropped = ref 0 in
  let ops = ref 0 in
  List.iteri (fun i form ->
      let v = fwd_wc_form_sparse form find_idx natoms in
      let v' = fwd_wc_sparse_reduce basis v ops in
      if v' = [] then incr dropped
      else begin
        fwd_wc_sparse_add_basis basis v';
        kept_rev := i :: !kept_rev
      end) forms;
  (List.rev !kept_rev, !dropped)
in
let fwd_wc_connected_rows rows undecided =
  if undecided = [] || rows = [] then rows
  else begin
    let atom_arr = ref [] in
    List.iter (fun a ->
        if not (List.exists (aconv a) !atom_arr) then
          atom_arr := !atom_arr @ [a]) undecided;
    List.iter (fun (_, (xs, _)) ->
        List.iter (fun (a, _) ->
            if not (List.exists (aconv a) !atom_arr) then
              atom_arr := !atom_arr @ [a]) xs) rows;
    let atom_arr = Array.of_list !atom_arr in
    let (_, find_atom) = fwd_wc_make_index (Array.to_list atom_arr) in
    let n_a = Array.length atom_arr in
    let row_arr = Array.of_list rows in
    let n_r = Array.length row_arr in
    let rows_by_atom = Array.make n_a [] in
    let row_atoms = Array.make n_r [] in
    Array.iteri (fun ri (_, (xs, _)) ->
        List.iter (fun (a, _) ->
            match find_atom a with
            | Some ai ->
                row_atoms.(ri) <- ai :: row_atoms.(ri);
                rows_by_atom.(ai) <- ri :: rows_by_atom.(ai)
            | None -> ()) xs) row_arr;
    let seed = Array.make n_a false in
    List.iter (fun a ->
        match find_atom a with Some ai -> seed.(ai) <- true | None -> ())
      undecided;
    let row_chosen = Array.make n_r false in
    let queue = Queue.create () in
    for ai = 0 to n_a - 1 do
      if seed.(ai) then Queue.add ai queue
    done;
    while not (Queue.is_empty queue) do
      let ai = Queue.pop queue in
      List.iter (fun ri ->
          if not row_chosen.(ri) then begin
            row_chosen.(ri) <- true;
            List.iter (fun aj ->
                if not seed.(aj) then begin
                  seed.(aj) <- true;
                  Queue.add aj queue
                end) row_atoms.(ri)
          end) rows_by_atom.(ai)
    done;
    let out = ref [] in
    Array.iteri (fun ri row ->
        if row_chosen.(ri) then out := row :: !out) row_arr;
    List.rev !out
  end
in
(* Step 2: when the row set exceeds the cap, drop duplicate and dependent
   rows first, then keep the connected component(s) containing undecided
   atoms.  Both drops use exact rational row-space elimination. *)
let fwd_wc_prepare_rows rows undecided =
  if List.length rows <= fwd_wc_max_rows then rows
  else begin
    try
      let forms = List.map snd rows in
      let (dedup_kept, dropped_dup) = fwd_wc_dedup_indices forms in
      let dedup_forms = List.map (fun i -> List.nth forms i) dedup_kept in
      let (indep_kept, dropped_dep) =
        fwd_wc_independent_indices dedup_forms in
      let indep_indices =
        List.map (fun j -> List.nth dedup_kept j) indep_kept in
      let arr = Array.of_list rows in
      let indep = List.map (fun i -> arr.(i)) indep_indices in
      let conn = fwd_wc_connected_rows indep undecided in
      fwd_wc_debug (Printf.sprintf
        "rowprep in=%d dedup_drop=%d indep_drop=%d indep=%d connected=%d"
        (List.length rows) dropped_dup dropped_dep
        (List.length indep) (List.length conn));
      if List.length conn > fwd_wc_max_rows then begin
        fwd_wc_cap "fwd_wc_max_rows" (List.length conn); []
      end else if conn = [] then begin
        fwd_wc_cap "wc_rows_disconnected" 0; []
      end else conn
    with Failure s ->
      fwd_wc_cap ("rowprep:" ^ s) (List.length rows); []
  end
in
(* Step 3 helper: build the fixed-value equality rows from the bounds table
   and keep all existing rows.  A fixed equality whose row is already in the
   F_p span of the existing rows cannot change the modular reduction, so only
   fixed equalities that enlarge the span are proved and appended.  This
   keeps reduction over all rows and all fixed values without paying for
   redundant kernel proofs. *)
let fwd_wc_mod_rows rows_acc tbl_acc atoms modulus =
  ignore atoms;
  let fixed_specs = List.filter_map (fun (a, (lo, hi)) ->
      match lo, hi with
      | Some (lv, lth), Some (hv, hth)
        when Num.eq_num lv hv && Num.is_integer_num lv ->
          let form = ([(a, fwd_one)], Num.minus_num lv) in
          Some (a, lv, lth, hth, form)
      | _ -> None) tbl_acc in
  if rows_acc = [] && fixed_specs = [] then ([], [])
  else
    try
      if Num.le_num modulus fwd_zero || not (Num.is_integer_num modulus) then
        failwith "FWD_WC_MOD_MODULUS";
      let all_forms = List.map snd rows_acc @
          List.map (fun (_,_,_,_,f) -> f) fixed_specs in
      let atoms_used = fwd_wc_form_atoms all_forms in
      let natoms = List.length atoms_used in
      let ncols = natoms + 1 in
      let (_, find_idx) = fwd_wc_make_index atoms_used in
      let vec_of_form form =
        let (scaled, lcm) = fwd_form_scale_integer form in
        if Num.eq_num (fwd_mod_norm lcm modulus) fwd_zero then
          failwith "FWD_WC_MOD_LCM";
        let acc = ref [] in
        List.iter (fun (a,k) ->
            match find_idx a with
            | Some i -> acc := fwd_mod_vec_addc modulus !acc i k
            | None -> failwith "FWD_WC_MOD_ATOM") (fst scaled);
        acc := fwd_mod_vec_addc modulus !acc natoms (snd scaled);
        !acc in
      let basis = Array.make ncols None in
      let reduce v =
        let rec go fuel v =
          if fuel <= 0 then failwith "FWD_WC_MOD_FUEL";
          let rec find = function
            | [] -> None
            | (i,_) :: rest ->
                (match basis.(i) with
                 | Some bvec -> Some (i,bvec)
                 | None -> find rest) in
          match find v with
          | None -> v
          | Some (i,bvec) ->
              let factor = fwd_mod_vec_coeff v i in
              go (fuel - 1) (fwd_mod_vec_sub_scaled modulus v bvec factor) in
        go (32 * ncols + 2048) v in
      let add_basis v =
        match v with
        | [] -> ()
        | (pivot, _) :: _ ->
            let coeff = fwd_mod_vec_coeff v pivot in
            (match fwd_mod_inv coeff modulus with
             | None -> failwith "FWD_WC_MOD_INV"
             | Some inv ->
                 basis.(pivot) <- Some (fwd_mod_vec_scale modulus inv v)) in
      List.iter (fun (_, form) ->
          let v = reduce (vec_of_form form) in
          if v <> [] then add_basis v) rows_acc;
      let kept_rev = ref [] in
      List.iter (fun spec ->
          let (_,_,_,_,form) = spec in
          let v = reduce (vec_of_form form) in
          if v <> [] then begin
            kept_rev := spec :: !kept_rev;
            add_basis v
          end) fixed_specs;
      let kept = List.rev !kept_rev in
      let added_rev = ref [] in
      List.iter (fun (a, v, lth, hth, _) ->
          let goal = mk_eq(a, bridge_int_lit v) in
          let imp = fwd_prove_imps "fwd_wc_fixed_row" [lth; hth] goal in
          let eqth =
            List.fold_left (fun acc h -> MP acc h) imp [lth; hth] in
          let form = match bridge_lf_row_of_thm eqth with
            | Some f -> f
            | None -> failwith "FWD_WC_FIXED_ROW_FORM" in
          added_rev := (eqth, form) :: !added_rev) kept;
      let added = List.rev !added_rev in
      let rows_mod = rows_acc @ added in
      let nrows = List.length rows_mod in
      let natoms_mod = List.length (fwd_word_collect_atoms rows_mod) in
      fwd_wc_debug (Printf.sprintf
        "mod_rows in=%d fixed=%d fixed_kept=%d rows=%d atoms=%d"
        (List.length rows_acc) (List.length fixed_specs)
        (List.length kept) nrows natoms_mod);
      if nrows > fwd_mod_max_rows then begin
        fwd_wc_cap "fwd_mod_max_rows" nrows; ([], [])
      end else if natoms_mod > fwd_mod_max_columns then begin
        fwd_wc_cap "fwd_mod_max_columns" natoms_mod; ([], [])
      end else (rows_mod, added)
    with Failure s ->
      fwd_wc_cap ("mod_row_prep:" ^ s) (List.length rows_acc); ([], [])
in
(* Cheap exact-interval feasibility pre-screen for the lookahead witness
   search (same semantics as the offline bound propagation: pin the assumed
   values and propagate integer intervals over the rows).  It only chooses
   candidates; the selected contradiction is still replayed in the kernel. *)
let fwd_wc_feasible rows tbl pins =
  try
    let bounds = List.map (fun (a,(lo,hi)) ->
        let lv = match lo with Some(v,_) -> Some v | None -> None in
        let hv = match hi with Some(v,_) -> Some v | None -> None in
        (a,(lv,hv))) tbl in
    let bounds = List.fold_left (fun bs (a,v) ->
        let rec go done_ = function
          | [] -> List.rev ((a,(Some v, Some v)) :: done_)
          | (b,(lo,hi)) :: rest when aconv a b ->
              let lo' = match lo with
                | Some l ->
                    if Num.lt_num v l then raise (Failure "FWD_WC_PIN_CONFLICT")
                    else Some v
                | None -> Some v in
              let hi' = match hi with
                | Some h ->
                    if Num.lt_num h v then raise (Failure "FWD_WC_PIN_CONFLICT")
                    else Some v
                | None -> Some v in
              List.rev_append done_ ((b,(lo',hi')) :: rest)
          | entry :: rest -> go (entry :: done_) rest in
        go [] bs) bounds pins in
    let forms = List.map snd rows in
    match forms with
    | [] -> true
    | (xs, _) :: _ ->
        let tgt = match pins with
          | (a, _) :: _ -> a
          | [] -> (match xs with (a, _) :: _ -> a | [] -> failwith "FWD_WC_EMPTY") in
        let (_, infeasible) = fwd_cert_interval_narrow forms bounds tgt in
        not infeasible
  with Failure _ -> false
in
(* Step 4: one-step lookahead.  To prove x = v, assume x = (1-v) and look
   for a certified binary atom y for which both y=0 and y=1 are refuted by
   the bounded interval contradiction plan under that assumption.  The
   contradiction is replayed in the kernel and `x = v` is derived. *)
let fwd_wc_prove_value_lookahead rows tbl atoms x v =
  ignore atoms;
  if not (fwd_wc_atom_is_binary tbl x) then None else
  if List.length rows > fwd_cert_int_row_limit then begin
    fwd_wc_cap "fwd_cert_int_row_limit" (List.length rows); None
  end else if List.length tbl > fwd_cert_int_atom_limit then begin
    fwd_wc_cap "fwd_cert_int_atom_limit" (List.length tbl); None
  end else
  try
    (match fwd_pair_tbl_find tbl x with
    | Some (lx, lth), Some (hx, hth)
      when Num.eq_num lx fwd_zero && Num.eq_num hx fwd_one ->
        let other = if Num.eq_num v fwd_zero then fwd_one else fwd_zero in
        let eq_tm = mk_eq(x, bridge_int_lit other) in
        let hx_th = ASSUME eq_tm in
        let bits = ref 0 in
        let cands = List.filter_map (fun (y, (lo, hi)) ->
            match lo, hi with
            | Some (ly, ly_th), Some (hy, hy_th)
              when Num.eq_num ly fwd_zero && Num.eq_num hy fwd_one ->
                Some (y, ly_th, hy_th)
            | _ -> None) tbl in
        let rec find = function
          | [] -> None
          | (y, ly_th, hy_th) :: rest ->
              if aconv y x then find rest
              else begin
                incr bits;
                if !bits > fwd_wc_lookahead_max_tries then begin
                  fwd_wc_cap "fwd_wc_lookahead_max_tries" !bits; None
                end else if not (
                    not (fwd_wc_feasible rows tbl [(x, other); (y, fwd_zero)]) &&
                    not (fwd_wc_feasible rows tbl [(x, other); (y, fwd_one)])) then
                  find rest
                else begin
                  fwd_stat_add "wc_lookahead_plans" 2;
                  (match fwd_pair_refute_assignment rows tbl
                            [(x, other); (y, fwd_zero)],
                         fwd_pair_refute_assignment rows tbl
                            [(x, other); (y, fwd_one)] with
                   | Some r0, Some r1 ->
                       let branch vy rth =
                         let ay = ASSUME
                             (mk_eq(y, bridge_int_lit vy)) in
                         MP (MP rth hx_th) ay in
                       let disj_y =
                         MP (SPEC y FWD_INT_BINARY_CASES)
                           (CONJ ly_th hy_th) in
                       let f_under =
                         DISJ_CASES disj_y
                           (branch fwd_zero r0)
                           (branch fwd_one r1) in
                       Some f_under
                   | _ -> find rest)
                end
              end in
        (match find cands with
         | None -> None
         | Some f_under ->
             begin
             fwd_wc_debug (Printf.sprintf
               "lookahead tried=%d x=%s v=%s"
               !bits (string_of_term x) (Num.string_of_num v));
             let not_eq_th = NOT_INTRO (DISCH eq_tm f_under) in
             (match fwd_cert_force_value_from_contradiction
                      x v lth hth not_eq_th with
              | None ->
                  fwd_wc_cap "wc_lookahead_force" 1; None
              | Some eqth ->
                  (match fwd_elim_row_form eqth with
                   | Some form -> Some (eqth, form)
                   | None ->
                       fwd_wc_cap "wc_lookahead_row_form" 1; None))
             end)
    | _ -> None)
  with Failure s ->
    fwd_wc_cap ("wc_lookahead:" ^ s) (List.length rows); None
in
let fwd_wc_cong_infer rows tbl atoms undecided ~budget =
  if budget <= 0 then begin
    fwd_wc_cap "wc_cong_budget" 0; []
  end else
  try
    let rows =
      if List.length rows > fwd_wc_max_rows then
        fwd_wc_prepare_rows rows undecided
      else rows in
    let rforms = List.map snd rows in
    if List.length rows > fwd_wc_max_rows then begin
      fwd_wc_cap "fwd_wc_max_rows" (List.length rows); []
    end else if rows = [] then begin
      fwd_wc_cap "wc_rows_disconnected" 0; []
    end else begin
      let universe = List.fold_left (fun acc a ->
          if List.exists (aconv a) acc then acc else acc @ [a]) [] atoms in
      let universe = List.fold_left (fun acc (xs, _) ->
          List.fold_left (fun acc (a, k) ->
              if Num.eq_num k fwd_zero || List.exists (aconv a) acc then acc
              else acc @ [a]) acc xs) universe rforms in
      if List.length universe > fwd_wc_max_atoms then begin
        fwd_wc_cap "fwd_wc_max_atoms" (List.length universe); []
      end else begin
        let natoms = List.length universe in
        let ncols = natoms + 1 in
        let (atom_arr, find_idx) = fwd_wc_make_index universe in
        let nrows = List.length rows in
        let (_, basis) = fwd_wc_build_basis ncols rforms find_idx in
        let derived = ref [] in
        let added_count = ref 0 in
        let seen_forms = ref (List.map snd rows) in
        let is_dup form =
          List.exists (fun f -> fwd_elim_forms_proportional f form) !seen_forms ||
          List.exists (fun (_, f) -> fwd_elim_forms_proportional f form) !derived in
        let add_row th form origin =
          if !added_count < budget && !added_count < fwd_wc_max_derived then begin
            if not (is_dup form) then begin
              derived := !derived @ [(th, form)];
              incr added_count;
              fwd_stat_add ("wc_" ^ origin) 1;
              true
            end else false
          end else begin
            if !added_count >= fwd_wc_max_derived then
              fwd_wc_cap "fwd_wc_max_derived" !added_count
            else fwd_wc_cap "wc_cong_budget" budget;
            false
          end in
        (* 1. basis-row centred residue candidates *)
        let cand_cap = !added_count + 96 in
        for p = 0 to ncols - 1 do
          if !added_count < budget && !added_count < cand_cap then
            match basis.(p) with
            | None -> ()
            | Some (bm, bw, _) ->
                let rterms = ref [] in
                for j = 0 to natoms - 1 do
                  let c = bm.(j) in
                  if c <> 0L then
                    rterms := (atom_arr.(j), fwd_wc_signed_i64_to_num c) :: !rterms
                done;
                let rterms = List.rev !rterms in
                let rc = fwd_wc_signed_i64_to_num bm.(natoms) in
                let nterms = List.length rterms in
                if nterms >= 1 && nterms <= fwd_wc_max_cand_terms then begin
                  match fwd_wc_form_interval tbl rterms rc with
                  | Some (rlo, rhi)
                    when Num.gt_num rlo (Num.minus_num fwd_wc_cong_modulus) &&
                         Num.lt_num rhi fwd_wc_cong_modulus ->
                      let target = (rterms, rc) in
                      let weights = fwd_wc_weights_to_num bw in
                      (match fwd_wc_prove_cong_zero rows tbl weights target with
                       | Some facts ->
                           List.iter (fun (th, form) ->
                               ignore (add_row th form "basis")) facts
                       | None -> ())
                  | _ -> ()
                end else if nterms > fwd_wc_max_cand_terms then
                  fwd_wc_cap "fwd_wc_max_cand_terms" nterms
          else if !added_count >= budget then
            fwd_wc_cap "wc_cong_budget" budget
        done;
        if !added_count >= cand_cap && !added_count < budget then
          fwd_wc_cap "wc_cand_cap" 96;
        (* 2. equal normal-form column pairs *)
        if !added_count < budget then begin
          let nf = Array.init natoms (fun x ->
              fwd_wc_normal_form basis ncols [(x, 1L)]) in
          let groups = Hashtbl.create 256 in
          for x = 0 to natoms - 1 do
            let key = fwd_wc_nf_key nf.(x) in
            let prev = try Hashtbl.find groups key with Not_found -> [] in
            Hashtbl.replace groups key (x :: prev)
          done;
          let pair_budget = ref 96 in
          let try_pair_add pairs =
            if !added_count >= budget then
              fwd_wc_cap "wc_cong_budget" budget
            else if !pair_budget <= 0 then
              fwd_wc_cap "wc_pair_budget" 96
            else begin
              decr pair_budget;
              let form_terms = List.map (fun (i, k) ->
                  (atom_arr.(i), Num.num_of_int k)) pairs in
              let target = (form_terms, fwd_zero) in
              match fwd_wc_form_interval tbl form_terms fwd_zero with
              | Some (rlo, rhi)
                when Num.gt_num rlo (Num.minus_num fwd_wc_cong_modulus) &&
                     Num.lt_num rhi fwd_wc_cong_modulus ->
                  let tl = List.map (fun (i, k) ->
                      (i, Int64.of_int k)) pairs in
                  (match fwd_wc_reduce_zero basis ncols nrows tl with
                   | Some bw ->
                       let weights = fwd_wc_weights_to_num bw in
                       (match fwd_wc_prove_cong_zero rows tbl weights target with
                        | Some facts ->
                            List.iter (fun (th, form) ->
                                ignore (add_row th form "pair")) facts
                        | None -> ())
                   | None -> ())
              | _ -> ()
            end in
          List.iter (fun x ->
              let key = fwd_wc_nf_key nf.(x) in
              if key = "" && fwd_wc_atom_in_word_range tbl atom_arr.(x) then
                try_pair_add [(x, 1)]
            ) (List.init natoms (fun x -> x));
          Hashtbl.iter (fun key members ->
              if key <> "" && !added_count < budget then
                match members with
                | rep :: rest when fwd_wc_atom_in_word_range tbl atom_arr.(rep) ->
                    List.iter (fun y ->
                        if y <> rep && !added_count < budget &&
                           fwd_wc_atom_in_word_range tbl atom_arr.(y) then
                          try_pair_add [(y, 1); (rep, -1)]) rest
                | _ -> ()) groups
        end else fwd_wc_cap "wc_cong_budget" budget;
        !derived
      end
    end
  with Failure s ->
    fwd_wc_cap ("cong_fuel:" ^ s) (List.length rows);
    fwd_wc_debug ("cong_infer: " ^ s); []
in
let fwd_wc_prove_const rows tbl a v =
  if not (fwd_wc_atom_is_binary tbl a) then None else
  if List.length rows > fwd_cert_int_row_limit then begin
    fwd_wc_cap "fwd_cert_int_row_limit" (List.length rows); None
  end else if List.length tbl > fwd_cert_int_atom_limit then begin
    fwd_wc_cap "fwd_cert_int_atom_limit" (List.length tbl); None
  end else
  try
    match fwd_pair_tbl_find tbl a with
    | Some (lv, lth), Some (hv, hth)
      when Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one ->
        let pin = Num.sub_num fwd_one v in
        (match fwd_cert_interval_contradiction rows tbl a pin with
         | None -> None
         | Some not_eq_th ->
             (match fwd_cert_force_value_from_contradiction a v lth hth not_eq_th with
              | None ->
                  fwd_wc_cap "wc_const_force" 1; None
              | Some eqth ->
                  (match fwd_elim_row_form eqth with
                   | Some form -> Some (eqth, form)
                   | None ->
                       fwd_wc_cap "wc_const_row_form" 1; None)))
    | _ -> None
  with Failure s ->
    fwd_wc_cap ("wc_prove_const:" ^ s) (List.length rows); None
in
let fwd_wc_prove_pair rows tbl x y =
  if x = y || not (fwd_wc_atom_is_binary tbl x && fwd_wc_atom_is_binary tbl y)
  then None else
  if List.length rows > fwd_cert_int_row_limit then begin
    fwd_wc_cap "fwd_cert_int_row_limit" (List.length rows); None
  end else if List.length tbl > fwd_cert_int_atom_limit then begin
    fwd_wc_cap "fwd_cert_int_atom_limit" (List.length tbl); None
  end else
  try
    let (lx_lo, lx_hi) = fwd_pair_tbl_find tbl x in
    let (ly_lo, ly_hi) = fwd_pair_tbl_find tbl y in
    match lx_lo, lx_hi, ly_lo, ly_hi with
    | Some (lx, lx_th), Some (hx, hx_th),
      Some (ly, ly_th), Some (hy, hy_th) ->
        if not (Num.eq_num lx fwd_zero && Num.eq_num ly fwd_zero &&
                Num.eq_num hx fwd_one && Num.eq_num hy fwd_one) then None else
        (match fwd_pair_refute_assignment rows tbl [(x, fwd_zero); (y, fwd_one)],
               fwd_pair_refute_assignment rows tbl [(x, fwd_one); (y, fwd_zero)] with
         | Some r01, Some r10 ->
             let goal = mk_eq(x, y) in
             let disj_y = MP (SPEC y FWD_INT_BINARY_CASES) (CONJ ly_th hy_th) in
             let branch_x vx =
               let ax = ASSUME (mk_eq(x, bridge_int_lit vx)) in
               let branch_y vy =
                 let ay = ASSUME (mk_eq(y, bridge_int_lit vy)) in
                 if Num.eq_num vx vy then begin
                   let imp = fwd_prove_imps "fwd_wc_pair_eq" [ax; ay] goal in
                   List.fold_left (fun acc h -> MP acc h) imp [ax; ay]
                 end else begin
                   let r = if Num.eq_num vx fwd_zero then r01 else r10 in
                   let fth = MP (MP r ax) ay in
                   CONTR goal fth
                 end in
               DISJ_CASES disj_y
                 (branch_y fwd_zero) (branch_y fwd_one) in
             let disj_x = MP (SPEC x FWD_INT_BINARY_CASES) (CONJ lx_th hx_th) in
             let th = DISJ_CASES disj_x (branch_x fwd_zero) (branch_x fwd_one) in
             (match fwd_elim_row_form th with
              | Some form -> Some (th, form)
              | None ->
                  fwd_wc_cap "wc_pair_row_form" 2; None)
         | _ -> None)
    | _ -> None
  with Failure s ->
    fwd_wc_cap ("wc_prove_pair:" ^ s) (List.length rows); None
in
let fwd_wc_try_tighten_upper rows tbl a target =
  if List.length rows > fwd_cert_int_row_limit then begin
    fwd_wc_cap "fwd_cert_int_row_limit" (List.length rows); None
  end else if List.length tbl > fwd_cert_int_atom_limit then begin
    fwd_wc_cap "fwd_cert_int_atom_limit" (List.length tbl); None
  end else
  try
    match fwd_pair_tbl_find tbl a with
    | _, Some (hv, hth) when Num.is_integer_num hv ->
        if Num.le_num hv target then None else begin
          let cur_v = ref hv and cur_th = ref hth in
          let steps = ref 0 and ok = ref true in
          while !ok && Num.gt_num !cur_v target do
            incr steps;
            if !steps > fwd_wc_max_peel then begin
              fwd_wc_cap "fwd_wc_max_peel" !steps; ok := false
            end
            else begin
              let v = !cur_v in
              match fwd_cert_interval_contradiction rows tbl a v with
              | None -> ok := false
              | Some neq_th ->
                  let lem = ISPECL [a; bridge_int_lit v] FWD_INT_PEEL_HI in
                  let le_th = MP lem (CONJ !cur_th neq_th) in
                  let le_th = CONV_RULE (RAND_CONV INT_REDUCE_CONV) le_th in
                  cur_v := Num.sub_num v fwd_one;
                  cur_th := le_th
            end
          done;
          if !ok && Num.le_num !cur_v target then
            Some (a, 1, !cur_v, !cur_th)
          else None
        end
    | _ -> None
  with Failure s ->
    fwd_wc_cap ("wc_tighten_upper:" ^ s) (List.length rows); None
in
let fwd_wc_try_tighten_lower rows tbl a target =
  if List.length rows > fwd_cert_int_row_limit then begin
    fwd_wc_cap "fwd_cert_int_row_limit" (List.length rows); None
  end else if List.length tbl > fwd_cert_int_atom_limit then begin
    fwd_wc_cap "fwd_cert_int_atom_limit" (List.length tbl); None
  end else
  try
    match fwd_pair_tbl_find tbl a with
    | Some (lv, lth), _ when Num.is_integer_num lv ->
        if Num.le_num target lv then None else begin
          let cur_v = ref lv and cur_th = ref lth in
          let steps = ref 0 and ok = ref true in
          while !ok && Num.lt_num !cur_v target do
            incr steps;
            if !steps > fwd_wc_max_peel then begin
              fwd_wc_cap "fwd_wc_max_peel" !steps; ok := false
            end
            else begin
              let v = !cur_v in
              match fwd_cert_interval_contradiction rows tbl a v with
              | None -> ok := false
              | Some neq_th ->
                  let lem = ISPECL [a; bridge_int_lit v] FWD_INT_PEEL_LO in
                  let le_th = MP lem (CONJ !cur_th neq_th) in
                  let le_th = CONV_RULE (LAND_CONV INT_REDUCE_CONV) le_th in
                  cur_v := Num.add_num v fwd_one;
                  cur_th := le_th
            end
          done;
          if !ok && Num.le_num target !cur_v then
            Some (a, 0, !cur_v, !cur_th)
          else None
        end
    | _ -> None
  with Failure s ->
    fwd_wc_cap ("wc_tighten_lower:" ^ s) (List.length rows); None
in
let fwd_wc_neg_bitval_info w =
  match fwd_dest_word_unary "word_neg" w with
  | Some (Comb(Const("word",_), Comb(Const("bitval",_), b))) -> Some (b, false)
  | Some w1 ->
      (match fwd_dest_word_unary "word_neg" w1 with
       | Some (Comb(Const("word",_), Comb(Const("bitval",_), b))) -> Some (b, true)
       | _ -> None)
  | _ -> None
in
let fwd_wc_word_ushr_const bits = mk_const("word_ushr", [bridge_finty bits, `:N`])
in
let fwd_wc_meaning_rows rows atoms ~budget =
  let rforms = List.map snd rows in
  let universe = List.fold_left (fun acc a ->
      if List.exists (aconv a) acc then acc else acc @ [a]) [] atoms in
  let universe = List.fold_left (fun acc (xs, _) ->
      List.fold_left (fun acc (a, k) ->
          if Num.eq_num k fwd_zero || List.exists (aconv a) acc then acc
          else acc @ [a]) acc xs) universe rforms in
  let derived = ref [] in
  let bounds = ref [] in
  let count = ref 0 in
  let seen = ref (List.map snd rows) in
  let is_dup form =
    List.exists (fun f -> fwd_elim_forms_proportional f form) !seen ||
    List.exists (fun (_, f) -> fwd_elim_forms_proportional f form) !derived in
  let add_row th origin =
    if !count < budget then begin
      let thn = fwd_norm_th th in
      match fwd_elim_row_form thn with
      | Some form when not (fwd_lf_zero form) && not (is_dup form) ->
          derived := !derived @ [(thn, form)];
          incr count;
          fwd_stat_add ("wc_" ^ origin) 1;
          true
      | _ -> false
    end else begin
      fwd_wc_cap "wc_meaning_budget" budget; false
    end in
  let add_bound a side v th =
    if !count < budget + 64 then
      bounds := !bounds @ [(a, side, v, th)]
    else fwd_wc_cap "wc_meaning_bounds" (!count) in
  let has_atom_in_rows a =
    List.exists (fun (xs, _) ->
        List.exists (fun (b, _) -> aconv a b) xs) rforms in
  List.iter (fun a ->
      match fwd_dest_val_word_atom a with
      | None -> ()
      | Some w ->
          (match fwd_wc_neg_bitval_info w with
           | Some (b, false) ->
               (try
                  let bits = bridge_word_width (type_of w) in
                  let th = fwd_mask_norm_th
                      (SPEC b (INST_TYPE [bridge_finty bits, `:N`] FWD_VAL_WORD_MASK)) in
                  let (lhs, _) = dest_eq (concl th) in
                  if aconv lhs a then ignore (add_row th "neg_mask_value")
                with Failure s ->
                  fwd_wc_cap ("wc_meaning:" ^ s) (List.length universe))
           | Some (b, true) ->
               (try
                  let bits = bridge_word_width (type_of w) in
                  let th = fwd_mask_norm_th
                      (SPEC b (INST_TYPE [bridge_finty bits, `:N`] FWD_VAL_WORD_NEG_NEG_BITVAL)) in
                  let (lhs, _) = dest_eq (concl th) in
                  if aconv lhs a then ignore (add_row th "neg_neg_value")
                with Failure s ->
                  fwd_wc_cap ("wc_meaning:" ^ s) (List.length universe))
           | None ->
               (match fwd_dest_word_subword w with
                | Some (x, p, ltm) ->
                    (try
                       let pos = dest_numeral p and kk = dest_numeral ltm in
                       let bits = bridge_word_width (type_of x) in
                       let kint = Num.int_of_num kk in
                       if Num.eq_num pos fwd_zero && kint <= bits &&
                          kint > 0 && Num.is_integer_num kk then begin
                         let kterm = mk_numeral kk in
                         let uw = mk_comb(mk_comb(fwd_wc_word_ushr_const bits, x), kterm) in
                         let ua = fwd_mk_int_val_atom uw in
                         let th = fwd_norm_word_th
                             (fwd_imp_inst bits FWD_VAL_DIVMOD_SUBWORD [x; kterm]) in
                         ignore (add_row th "divmod_subword");
                         let hi_num = Num.sub_num (fwd_pow2 (bits - kint)) fwd_one in
                         let hi_th = fwd_norm_word_th
                             (fwd_imp_inst bits FWD_VAL_USHR_HI_INT [x; kterm]) in
                         let lo_th = BRIDGE_BOUND_NONNEG ua in
                         if not (has_atom_in_rows ua) then begin
                           add_bound ua 0 fwd_zero lo_th;
                           add_bound ua 1 hi_num hi_th
                         end
                       end
                     with Failure s ->
                       fwd_wc_cap ("wc_meaning:" ^ s) (List.length universe))
                | None -> ()))) universe;
  (!derived, !bounds)
in
let fwd_wc_mask_neg_rows rows tbl atoms ~budget =
  let derived = ref [] in
  let count = ref 0 in
  let seen = ref (List.map snd rows) in
  let is_dup form =
    List.exists (fun f -> fwd_elim_forms_proportional f form) !seen ||
    List.exists (fun (_, f) -> fwd_elim_forms_proportional f form) !derived in
  let add_row th =
    if !count < budget then
      match fwd_mask_row_of_th th with
      | Some (thn, form) when not (is_dup form) ->
          derived := !derived @ [(thn, form)];
          incr count;
          fwd_stat_add "wc_mask_neg" 1
      | _ -> ()
    else fwd_wc_cap "wc_mask_budget" budget in
  let universe = List.fold_left (fun acc a ->
      if List.exists (aconv a) acc then acc else acc @ [a]) [] atoms in
  List.iter (fun a ->
      match fwd_dest_val_word_atom a with
      | None -> ()
      | Some w ->
          (match fwd_dest_word_binary "word_and" w with
           | Some (w1, w2) ->
               let try_side const_is_left maskw xw =
                 match fwd_dest_word_const maskw with
                 | Some mnum ->
                     (match fwd_dest_word_unary "word_neg" xw with
                      | Some r ->
                          let ra = fwd_mk_int_val_atom r in
                          if fwd_wc_atom_is_binary tbl ra then begin
                            try
                              let bits = bridge_word_width (type_of r) in
                              let inst = INST_TYPE [bridge_finty bits, `:N`] in
                              let lem = if const_is_left then FWD_VAL_WORD_AND_NEG_BINARY
                                        else FWD_VAL_WORD_AND_NEG_BINARY_SYM in
                              let lem = fwd_mask_norm_th
                                  (SPECL [r; mk_numeral mnum] (inst lem)) in
                              let (ant, _) = dest_imp (concl lem) in
                              let (side, prem) = dest_conj ant in
                              let side_th = fwd_mask_prove_num_side side in
                              let (lo_opt, hi_opt) = fwd_pair_tbl_find tbl ra in
                              let prem_th =
                                match hi_opt with
                                | Some (hv, hth) when Num.le_num hv fwd_one ->
                                    if aconv (concl hth) prem then hth
                                    else fwd_prove_imps_mp "fwd_wc_mask_neg_prem" [hth] prem
                                | _ -> failwith "FWD_WC_MASK_BOUND" in
                              let eq_th = MP lem (CONJ side_th prem_th) in
                              let (lhs, _) = dest_eq (concl eq_th) in
                              if aconv lhs a then add_row eq_th
                            with Failure s ->
                              fwd_wc_cap ("wc_mask:" ^ s) (List.length universe)
                          end
                      | None -> ())
                 | None -> () in
               (match fwd_dest_word_const w1 with
                | Some _ -> try_side true w1 w2
                | None -> (match fwd_dest_word_const w2 with
                    | Some _ -> try_side false w2 w1
                    | None -> ()))
           | None -> ())) universe;
  !derived
in
let fwd_wc_is_word_op w =
  match w with
  | Comb(Const("word",_), _) -> true
  | Comb(Const(nm, _), _) when nm = "word_neg" || nm = "word_not" -> true
  | Comb(Comb(Const(nm, _), _), _) ->
      nm = "word_and" || nm = "word_or" || nm = "word_xor" ||
      nm = "word_add" || nm = "word_sub" || nm = "word_mul" ||
      nm = "word_shl" || nm = "word_ushr" || nm = "word_subword"
  | _ -> false
in
let fwd_wc_exact_div num k =
  if Num.eq_num k fwd_zero then None else
  let q = Num.div_num num k in
  if Num.is_integer_num q then Some q else None
in
let fwd_wc_lookup_num find_idx vals t =
  match find_idx t with
  | Some i -> (match vals.(i) with
      | Some v -> v
      | None -> failwith "FWD_WC_SIM_UNASSIGNED")
  | None -> failwith "FWD_WC_SIM_ATOM"
in
let rec fwd_wc_sim_eval_word find_idx vals w =
  let bits = bridge_word_width (type_of w) in
  if bits <= 0 || bits > fwd_wc_cong_bits then failwith "FWD_WC_SIM_WIDTH";
  let mask =
    if bits = 64 then -1L
    else Int64.sub (Int64.shift_left 1L bits) 1L in
  let wmod = fwd_pow2 bits in
  let to_i64 z = fwd_wc_num_to_i64 (Num.mod_num z wmod) in
  let of_i64 v = fwd_wc_i64_to_num (Int64.logand v mask) in
  let rec eval w =
    match w with
    | Comb(Const("word",_), Comb(Const("bitval",_), b)) ->
        let t = mk_comb(bridge_int_of_num_tm,
            mk_comb(`bitval:bool->num`, b)) in
        let v = fwd_wc_lookup_num find_idx vals t in
        if Num.eq_num v fwd_zero then fwd_zero else fwd_one
    | Comb(Const("word",_), n) ->
        (try dest_numeral n with _ -> failwith "FWD_WC_SIM_WORDCONST")
    | Comb(Const("word_neg",_), x) ->
        let v = to_i64 (eval x) in of_i64 (Int64.neg v)
    | Comb(Const("word_not",_), x) ->
        let v = to_i64 (eval x) in of_i64 (Int64.logxor v mask)
    | Comb(Comb(Const("word_and",_), a), b) ->
        let va = to_i64 (eval a) and vb = to_i64 (eval b) in
        of_i64 (Int64.logand va vb)
    | Comb(Comb(Const("word_or",_), a), b) ->
        let va = to_i64 (eval a) and vb = to_i64 (eval b) in
        of_i64 (Int64.logor va vb)
    | Comb(Comb(Const("word_xor",_), a), b) ->
        let va = to_i64 (eval a) and vb = to_i64 (eval b) in
        of_i64 (Int64.logxor va vb)
    | Comb(Comb(Const("word_add",_), a), b) ->
        let va = to_i64 (eval a) and vb = to_i64 (eval b) in
        of_i64 (Int64.add va vb)
    | Comb(Comb(Const("word_sub",_), a), b) ->
        let va = to_i64 (eval a) and vb = to_i64 (eval b) in
        of_i64 (Int64.sub va vb)
    | Comb(Comb(Const("word_mul",_), a), b) ->
        let va = to_i64 (eval a) and vb = to_i64 (eval b) in
        of_i64 (Int64.mul va vb)
    | Comb(Comb(Const("word_shl",_), x), k) ->
        let kk = try Num.int_of_num (dest_numeral k) with _ -> failwith "FWD_WC_SIM_SHL" in
        let v = to_i64 (eval x) in
        if kk >= 64 then fwd_zero else of_i64 (Int64.shift_left v kk)
    | Comb(Comb(Const("word_ushr",_), x), k) ->
        let kk = try Num.int_of_num (dest_numeral k) with _ -> failwith "FWD_WC_SIM_USHR" in
        let v = to_i64 (eval x) in
        if kk >= 64 then fwd_zero else of_i64 (Int64.shift_right_logical v kk)
    | Comb(Comb(Const("word_subword",_), x), p) ->
        let (pt, lt) = try dest_pair p with _ -> failwith "FWD_WC_SIM_SUBWORD" in
        let pos = try Num.int_of_num (dest_numeral pt) with _ -> failwith "FWD_WC_SIM_POS" in
        let len = try Num.int_of_num (dest_numeral lt) with _ -> failwith "FWD_WC_SIM_LEN" in
        let v = to_i64 (eval x) in
        if pos >= 64 then fwd_zero else begin
          let sh = Int64.shift_right_logical v pos in
          let lm = if len >= 64 then -1L else if len <= 0 then 0L
                   else Int64.sub (Int64.shift_left 1L len) 1L in
          fwd_wc_i64_to_num (Int64.logand sh lm)
        end
    | _ ->
        let t = fwd_mk_int_val_atom w in
        let v = fwd_wc_lookup_num find_idx vals t in
        let m = to_i64 v in of_i64 m in
  eval w
in
let fwd_wc_rand_i64 st =
  let a = Int64.of_int (Random.State.bits st) in
  let b = Int64.of_int (Random.State.bits st) in
  let c = Int64.of_int (Random.State.bits st) in
  Int64.logor (Int64.shift_left (Int64.logand a 0x3fffffffL) 34)
    (Int64.logor (Int64.shift_left (Int64.logand b 0x3fffffffL) 4)
                 (Int64.logand c 0xfL))
in
let fwd_wc_sim_bounds tbl a =
  let (lo_opt, hi_opt) = fwd_pair_tbl_find tbl a in
  let lv = match lo_opt with
    | Some (v, _) when Num.is_integer_num v -> Some v | _ -> None in
  let hv = match hi_opt with
    | Some (v, _) when Num.is_integer_num v -> Some v | _ -> None in
  let (dl, dh) = match a with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_), _)) ->
        (Some fwd_zero, Some fwd_one)
    | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) ->
        let bits = bridge_word_width (type_of w) in
        if bits > 0 && bits <= 64 then
          (Some fwd_zero, Some (Num.sub_num (fwd_pow2 bits) fwd_one))
        else (None, None)
    | _ -> (None, None) in
  ((match lv with Some _ -> lv | None -> dl),
   (match hv with Some _ -> hv | None -> dh))
in
let fwd_wc_sim_samples_of rows tbl atoms free_atoms undecided =
  try
    let rows =
      if List.length rows > fwd_wc_max_rows then
        fwd_wc_prepare_rows rows undecided
      else rows in
    let rforms = List.map snd rows in
    if List.length rows > fwd_wc_max_rows then begin
      fwd_wc_cap "fwd_wc_max_rows" (List.length rows); ([], [], [])
    end else if rows = [] then begin
      fwd_wc_cap "wc_rows_disconnected" 0; ([], [], [])
    end else begin
      let universe = List.fold_left (fun acc a ->
          if List.exists (aconv a) acc then acc else acc @ [a]) [] atoms in
      let universe = List.fold_left (fun acc (xs, _) ->
          List.fold_left (fun acc (a, k) ->
              if Num.eq_num k fwd_zero || List.exists (aconv a) acc then acc
              else acc @ [a]) acc xs) universe rforms in
      let universe = List.fold_left (fun acc a ->
          if List.exists (aconv a) acc then acc else acc @ [a]) universe free_atoms in
      if List.length universe > fwd_wc_max_atoms then begin
        fwd_wc_cap "fwd_wc_max_atoms" (List.length universe); ([], [], [])
      end else begin
        let atom_arr = Array.of_list universe in
        let natoms = Array.length atom_arr in
        let (_, find_idx) = fwd_wc_make_index universe in
        let bnd = Array.map (fwd_wc_sim_bounds tbl) atom_arr in
        let is_bin = Array.map (fun (lo, hi) ->
            match lo, hi with
            | Some l, Some h -> Num.eq_num l fwd_zero && Num.eq_num h fwd_one
            | _ -> false) bnd in
        let check_bounds i v =
          let (lo, hi) = bnd.(i) in
          (match lo with Some l -> Num.le_num l v | None -> true) &&
          (match hi with Some h -> Num.le_num v h | None -> true) in
        (* free inputs must be plain word values of width <= 64 *)
        let free_specs = ref [] in
        let free_ok = ref true in
        let seen_free = ref [] in
        List.iter (fun a ->
            if not (List.exists (aconv a) !seen_free) then begin
              seen_free := a :: !seen_free;
              match fwd_dest_val_word_atom a with
              | Some w when (try let bits = bridge_word_width (type_of w) in
                                  bits > 0 && bits <= 64 with _ -> false) ->
                  (match find_idx a with
                   | Some i -> free_specs := !free_specs @ [(i, bridge_word_width (type_of w))]
                   | None -> free_ok := false)
              | _ -> free_ok := false
            end) free_atoms;
        if not !free_ok then begin
          fwd_wc_cap "wc_sim_free_atoms" (List.length free_atoms);
          ([], [], [])
        end else begin
          let rows_arr = Array.of_list rforms in
          let nrows = Array.length rows_arr in
          let row_contrib = Array.make nrows (fwd_zero, []) in
          (* precompute row atoms -> indices to speed per-sample solving *)
          Array.iteri (fun ri (xs, c) ->
              let acc = ref [] in
              List.iter (fun (a, k) ->
                  if not (Num.eq_num k fwd_zero) then
                    match find_idx a with
                    | Some i -> acc := (i, k) :: !acc
                    | None -> raise (Failure "FWD_WC_SIM_ATOM")) xs;
              row_contrib.(ri) <- (c, !acc)) rows_arr;
          let atom_rows = Array.make natoms [] in
          Array.iteri (fun ri (_, terms) ->
              List.iter (fun (i, _) ->
                  atom_rows.(i) <- ri :: atom_rows.(i)) terms) row_contrib;
          let atom_wordop = Array.map (fun a ->
              match fwd_dest_val_word_atom a with
              | Some w when fwd_wc_is_word_op w -> Some w
              | _ -> None) atom_arr in
          let sim_rej_bad = ref 0 and sim_rej_partial = ref 0
          and sim_rej_verify = ref 0 in
          let solve_sample seed =
            let st = Random.State.make [| 7919 + seed |] in
            let vals = Array.make natoms None in
            Array.iteri (fun i (lo, hi) ->
                match lo, hi with
                | Some l, Some h when Num.eq_num l h -> vals.(i) <- Some l
                | _ -> ()) bnd;
            let bad = ref false in
            List.iteri (fun j (i, bits) ->
                let hi =
                  if bits = 64 then -1L
                  else Int64.sub (Int64.shift_left 1L bits) 1L in
                let raw =
                  if seed < 8 then begin
                    match seed with
                    | 0 -> 0L
                    | 1 -> Int64.logand 1L hi
                    | 2 -> hi
                    | 3 -> Int64.of_int (j + 1)
                    | 4 -> Int64.sub hi (Int64.of_int (j + 1))
                    | 5 -> if j mod 2 = 0 then 0L else hi
                    | 6 -> Int64.of_int ((j * 3 + 1) mod 17)
                    | _ -> Int64.of_int ((seed * 5 + j * 7 + 3) mod 29)
                  end else fwd_wc_rand_i64 st in
                let v = fwd_wc_i64_to_num (Int64.logand raw hi) in
                match vals.(i) with
                | Some v0 when not (Num.eq_num v0 v) -> bad := true
                | _ -> vals.(i) <- Some v) !free_specs;
            if !bad then None else begin
              let row_unk = Array.make nrows 0 in
              Array.iteri (fun r (_, terms) ->
                  row_unk.(r) <- List.fold_left (fun acc (i, _) ->
                      if vals.(i) = None then acc + 1 else acc) 0 terms)
                row_contrib;
              let q = Queue.create () in
              Array.iteri (fun r n ->
                  if n > 0 && n <= 2 then Queue.add r q) row_unk;
              let progressed = ref true in
              let fuel = ref 0 in
              (try
                 let assign i v =
                   if vals.(i) = None then begin
                     vals.(i) <- Some v;
                     progressed := true;
                     List.iter (fun r ->
                         let n = row_unk.(r) - 1 in
                         row_unk.(r) <- n;
                         if n > 0 && n <= 2 then Queue.add r q) atom_rows.(i)
                   end in
                 while !progressed do
                   incr fuel;
                   if !fuel > 600 then failwith "FWD_WC_SIM_FUEL";
                   progressed := false;
                   while not (Queue.is_empty q) do
                     let r = Queue.pop q in
                     let (c0, terms) = row_contrib.(r) in
                     let nunk = row_unk.(r) in
                     if nunk > 0 && nunk <= 2 then begin
                       let known = ref c0 in
                       let unk = ref [] in
                       List.iter (fun (i, k) ->
                           match vals.(i) with
                           | Some v -> known := Num.add_num !known (Num.mult_num k v)
                           | None -> unk := (i, k) :: !unk) terms;
                       match List.rev !unk with
                       | [(i, k)] ->
                           let num = Num.minus_num !known in
                           (match fwd_wc_exact_div num k with
                            | Some v when check_bounds i v -> assign i v
                            | _ -> failwith "FWD_WC_SIM_INVALID")
                       | [(i1, k1); (i2, k2)] ->
                           let solved = ref None in
                           let try_bin ib kb io ko =
                             if is_bin.(ib) && !solved = None then begin
                               let cands = ref [] in
                               for bv = 0 to 1 do
                                 let bnum = Num.num_of_int bv in
                                 let num = Num.minus_num
                                     (Num.add_num !known (Num.mult_num kb bnum)) in
                                 match fwd_wc_exact_div num ko with
                                 | Some ov when check_bounds io ov && check_bounds ib bnum ->
                                     cands := (bnum, ov) :: !cands
                                 | _ -> ()
                               done;
                               match !cands with
                               | [(bnum, ov)] ->
                                   solved := Some ((ib, bnum), (io, ov))
                               | _ -> ()
                             end in
                           if !solved = None then try_bin i1 k1 i2 k2;
                           if !solved = None then try_bin i2 k2 i1 k1;
                           if !solved = None then begin
                             let bmod = fwd_wc_cong_modulus in
                             let is_b k = Num.eq_num (Num.abs_num k) bmod in
                             let is_1 k = Num.eq_num (Num.abs_num k) fwd_one in
                             let attempt ih kh il kl =
                               let base = Num.floor_num (Num.div_num (Num.minus_num !known) kh) in
                               let found = ref [] in
                               for d = -3 to 3 do
                                 let hv = Num.add_num base (Num.num_of_int d) in
                                 let num = Num.minus_num
                                     (Num.add_num !known (Num.mult_num kh hv)) in
                                 match fwd_wc_exact_div num kl with
                                 | Some lv when check_bounds ih hv && check_bounds il lv ->
                                     found := (hv, lv) :: !found
                                 | _ -> ()
                               done;
                               match !found with
                               | [(hv, lv)] -> Some ((ih, hv), (il, lv))
                               | _ -> None in
                             if is_b k1 && is_1 k2 then
                               (match attempt i1 k1 i2 k2 with
                                | Some p -> solved := Some p | None -> ())
                             else if is_b k2 && is_1 k1 then
                               (match attempt i2 k2 i1 k1 with
                                | Some p -> solved := Some p | None -> ())
                           end;
                           (match !solved with
                            | Some ((ia, va), (ib, vb)) ->
                                assign ia va; assign ib vb
                            | None -> ())
                       | _ -> ()
                     end
                   done;
                   Array.iteri (fun i _ ->
                       if vals.(i) = None then
                         match atom_wordop.(i) with
                         | Some w ->
                             (try
                                let v = fwd_wc_sim_eval_word find_idx vals w in
                                if check_bounds i v then assign i v
                                else failwith "FWD_WC_SIM_OOB"
                              with Failure s ->
                                if s = "FWD_WC_SIM_OOB" then raise (Failure s)
                                else fwd_wc_cap ("wc_sim_eval:" ^ s) 1)
                         | None -> ()) atom_arr;
                   fwd_stat_add "wc_sim_rounds" 1
                 done
               with Failure s ->
                 if s = "FWD_WC_SIM_INVALID" || s = "FWD_WC_SIM_OOB" then
                   bad := true
                 else fwd_wc_cap ("wc_sim:" ^ s) !fuel);
              if !bad then (incr sim_rej_bad; None) else begin
                let all = ref true in
                Array.iter (fun x -> if x = None then all := false) vals;
                if !all then begin
                  let va = Array.map (fun x -> Option.get x) vals in
                  let verified = ref true in
                  Array.iter (fun (c0, terms) ->
                      let sum = ref c0 in
                      List.iter (fun (i, k) ->
                          sum := Num.add_num !sum
                              (Num.mult_num k va.(i))) terms;
                      if not (Num.eq_num !sum fwd_zero) then
                        verified := false) row_contrib;
                  if !verified then Some va
                  else (incr sim_rej_verify; None)
                end else (incr sim_rej_partial; None)
              end
            end in
          let valid = ref [] in
          let s = ref 0 in
          while !s < fwd_wc_sim_samples do
            (match solve_sample !s with
             | Some v -> valid := v :: !valid
             | None -> ());
            incr s
          done;
          fwd_stat_add "wc_sim_calls" 1;
          fwd_stat_add "wc_sim_attempts" !s;
          let valid = List.rev !valid in
          let nvalid = List.length valid in
          fwd_wc_debug (Printf.sprintf
            "sim valid=%d rej_bad=%d rej_partial=%d rej_verify=%d"
            nvalid !sim_rej_bad !sim_rej_partial !sim_rej_verify);
          if nvalid < fwd_wc_sim_min_valid then begin
            fwd_wc_cap "fwd_wc_sim_min_valid" nvalid; ([], [], [])
          end else begin
            let samples = Array.of_list valid in
            let const_props = ref [] in
            let bound_props = ref [] in
            let sigs = Array.make natoms "" in
            let const_bin = Array.make natoms false in
            for i = 0 to natoms - 1 do
              let (lo_opt, hi_opt) = bnd.(i) in
              let vals_i = Array.map (fun s -> s.(i)) samples in
              let smin = ref vals_i.(0) and smax = ref vals_i.(0) in
              Array.iter (fun v ->
                  if Num.lt_num v !smin then smin := v;
                  if Num.gt_num v !smax then smax := v) vals_i;
              if is_bin.(i) then begin
                let buf = Buffer.create nvalid in
                let okbin = ref true in
                Array.iter (fun v ->
                    if Num.eq_num v fwd_zero then Buffer.add_char buf '0'
                    else if Num.eq_num v fwd_one then Buffer.add_char buf '1'
                    else okbin := false) vals_i;
                if !okbin then begin
                  sigs.(i) <- Buffer.contents buf;
                  if Num.eq_num !smin !smax then begin
                    const_bin.(i) <- true;
                    const_props := !const_props @
                      [(atom_arr.(i), !smin)]
                  end
                end
              end else begin
                match lo_opt, hi_opt with
                | Some lo, Some hi
                  when Num.is_integer_num lo && Num.is_integer_num hi &&
                       Num.le_num (Num.sub_num hi lo) (Num.num_of_int 8) &&
                       (Num.gt_num !smin lo || Num.lt_num !smax hi) ->
                    bound_props := !bound_props @
                      [(atom_arr.(i), !smin, !smax)]
                | _ -> ()
              end
            done;
            let groups = Hashtbl.create 128 in
            for i = 0 to natoms - 1 do
              if sigs.(i) <> "" && not const_bin.(i) then begin
                let prev = try Hashtbl.find groups sigs.(i) with Not_found -> [] in
                Hashtbl.replace groups sigs.(i) (i :: prev)
              end
            done;
            let pair_props = ref [] in
            let attempts = ref 0 in
            let group_list = ref [] in
            Hashtbl.iter (fun _ members ->
                let members = List.sort compare members in
                if List.length members > 1 then
                  group_list := members :: !group_list) groups;
            let group_list =
              List.sort (fun a b ->
                  let c = compare (List.length a) (List.length b) in
                  if c <> 0 then c else compare a b) !group_list in
            List.iter (fun members ->
                let rec emit = function
                  | [] -> ()
                  | x :: rest ->
                      List.iter (fun y ->
                          if !attempts < fwd_wc_sim_pair_attempts then begin
                            incr attempts;
                            pair_props := !pair_props @
                              [(atom_arr.(x), atom_arr.(y))]
                          end else fwd_wc_cap "fwd_wc_sim_pair_attempts" !attempts) rest;
                      emit rest in
                emit members) group_list;
            (!const_props, !bound_props, !pair_props)
          end
        end
      end
    end
  with Failure s ->
    fwd_wc_cap ("sim_fuel:" ^ s) (List.length rows);
    fwd_wc_debug ("sim: " ^ s); ([], [], [])
in
let fwd_wc_apply_bound_updates tbl updates =
  List.fold_left (fun tb (a, side, v, th) ->
      let (lo, hi) = fwd_tbl_find tb a in
      let set_lo =
        match lo with None -> true | Some (lv, _) -> Num.gt_num v lv in
      let set_hi =
        match hi with None -> true | Some (hv, _) -> Num.lt_num v hv in
      if side = 0 then
        (if set_lo then fwd_tbl_set tb a (Some (v, th), hi) else tb)
      else
        (if set_hi then fwd_tbl_set tb a (lo, Some (v, th)) else tb)) tbl updates
in
let fwd_wc_infer_stage rows tbl atoms free_atoms undecided residual modulus ~budget =
  if budget <= 0 then begin
    fwd_wc_cap "wc_stage_budget" 0; ([], [])
  end else
  let rows =
    if List.length rows > fwd_wc_max_rows then
      fwd_wc_prepare_rows rows undecided
    else rows in
  if rows = [] then begin
    fwd_wc_cap "wc_rows_disconnected" 0; ([], [])
  end else
  try
    let remaining = ref budget in
    let new_rows = ref [] in
    let bound_ups = ref [] in
    let all_seen = ref (List.map snd rows) in
    let append_rows rs =
      List.iter (fun (th, form) ->
          if !remaining > 0 &&
             not (List.exists (fun f -> fwd_elim_forms_proportional f form) !all_seen)
          then begin
            all_seen := !all_seen @ [form];
            new_rows := !new_rows @ [(th, form)];
            decr remaining
          end else if !remaining <= 0 then
            fwd_wc_cap "wc_stage_budget" budget) rs in
    let (meaning_rows, meaning_bounds) =
      fwd_wc_timed "wc_meaning" (fun () ->
          fwd_wc_meaning_rows rows atoms ~budget:!remaining) in
    append_rows meaning_rows;
    fwd_wc_debug (Printf.sprintf "meaning rows=%d bounds=%d" (List.length meaning_rows) (List.length meaning_bounds));
    bound_ups := !bound_ups @ meaning_bounds;
    let local_tbl =
      fwd_wc_apply_bound_updates tbl !bound_ups in
    let work_rows = rows @ !new_rows in
    if !remaining > 0 then begin
      let cong_rows =
        fwd_wc_timed "wc_cong" (fun () ->
            fwd_wc_cong_infer work_rows local_tbl atoms undecided
              ~budget:!remaining) in
      append_rows cong_rows;
      fwd_wc_debug (Printf.sprintf "cong rows=%d" (List.length cong_rows));
    end else fwd_wc_cap "wc_stage_budget" budget;
    let local_tbl = fwd_wc_apply_bound_updates tbl !bound_ups in
    let work_rows = ref (rows @ !new_rows) in
    let local_tbl = ref local_tbl in
    let add_sim_row th origin =
      if !remaining > 0 then
        match fwd_elim_row_form th with
        | Some form
          when not (List.exists (fun f -> fwd_elim_forms_proportional f form) !all_seen) ->
            all_seen := !all_seen @ [form];
            new_rows := !new_rows @ [(th, form)];
            work_rows := !work_rows @ [(th, form)];
            decr remaining;
            fwd_stat_add ("wc_" ^ origin) 1;
            true
        | _ -> false
      else begin
        fwd_wc_cap "wc_stage_budget" budget; false
      end in
    (* Step 5: before sampling, try every leftover pair whose residual
       coefficients are equal or cancel modulo the modulus; each pair is
       bounds-proved in the kernel by fwd_wc_prove_pair. *)
    if !remaining > 0 then begin
      fwd_wc_timed "wc_mod_pairs" (fun () ->
      let residue a =
        let k = bridge_lf_coeff a (fst residual) in
        if not (Num.is_integer_num k) then None
        else Some (fwd_mod_norm k modulus) in
      let cand = List.fold_left (fun acc a ->
          if List.exists (aconv a) acc then acc else acc @ [a]) [] undecided in
      let cand = List.filter (fun a ->
          fwd_wc_atom_is_binary !local_tbl a &&
          (match residue a with Some _ -> true | None -> false)) cand in
      let tried = ref 0 and proven = ref 0 in
      let rec over = function
        | [] -> ()
        | a :: rest ->
            List.iter (fun b ->
                if !remaining > 0 then begin
                  if !tried >= fwd_wc_mod_pair_attempts then
                    fwd_wc_cap "fwd_wc_mod_pair_attempts" !tried
                  else
                    match residue a, residue b with
                    | Some ra, Some rb
                      when Num.eq_num ra rb ||
                           Num.eq_num (fwd_mod_norm (Num.add_num ra rb) modulus)
                             fwd_zero ->
                        incr tried;
                        (match fwd_wc_prove_pair !work_rows !local_tbl a b with
                         | Some (th, form) ->
                             if add_sim_row th "wc_mod_pair" then incr proven
                         | None -> ())
                    | _ -> ()
                end else fwd_wc_cap "wc_stage_budget" budget) rest;
            over rest in
      over cand;
      fwd_wc_debug (Printf.sprintf "mod_pairs tried=%d proven=%d"
                      !tried !proven))
    end;
    (* Step 4: one-step lookahead for leftover binary atoms. *)
    if !remaining > 0 then begin
      if List.length undecided > fwd_wc_lookahead_max_atoms then
        fwd_wc_cap "fwd_wc_lookahead_max_atoms" (List.length undecided)
      else
        fwd_wc_timed "wc_lookahead" (fun () ->
        List.iter (fun a ->
            if !remaining > 0 && fwd_wc_atom_is_binary !local_tbl a then begin
              let derived =
                match fwd_wc_prove_value_lookahead !work_rows !local_tbl
                        atoms a fwd_zero with
                | Some r -> Some r
                | None ->
                    fwd_wc_prove_value_lookahead !work_rows !local_tbl
                      atoms a fwd_one in
              match derived with
              | Some (th, _) -> ignore (add_sim_row th "wc_lookahead")
              | None -> ()
            end else if !remaining <= 0 then
              fwd_wc_cap "wc_stage_budget" budget) undecided)
    end;
    let (const_props, bound_props, pair_props) =
      if !remaining > 0 then
        fwd_wc_timed "wc_sim" (fun () ->
            fwd_wc_sim_samples_of !work_rows !local_tbl atoms free_atoms undecided)
      else begin
        fwd_wc_cap "wc_stage_budget" budget; ([], [], [])
      end in
    let const_props =
      const_props @
      List.filter (fun (a, v) ->
          not (List.exists (fun (a', v') ->
              aconv a' a && Num.eq_num v' v) const_props))
        !fwd_wc_const_hints in
    let pair_props =
      pair_props @
      List.filter (fun (x, y) ->
          not (List.exists (fun (a, b) ->
              (aconv a x && aconv b y) || (aconv a y && aconv b x))
              pair_props))
        !fwd_wc_pair_hints in
    fwd_wc_debug (Printf.sprintf "props const=%d bound=%d pair=%d" (List.length const_props) (List.length bound_props) (List.length pair_props));
    List.iter (fun (a, smin, smax) ->
        if !remaining > 0 then begin
          let (lo_opt, hi_opt) = fwd_pair_tbl_find !local_tbl a in
          (match hi_opt with
           | Some (hi, _) when Num.lt_num smax hi ->
               (match fwd_wc_try_tighten_upper !work_rows !local_tbl a smax with
                | Some up -> bound_ups := !bound_ups @ [up]
                | None -> ())
           | _ -> ());
          (match lo_opt with
           | Some (lo, _) when Num.gt_num smin lo ->
               (match fwd_wc_try_tighten_lower !work_rows !local_tbl a smin with
                | Some up -> bound_ups := !bound_ups @ [up]
                | None -> ())
           | _ -> ());
          local_tbl := fwd_wc_apply_bound_updates tbl !bound_ups
        end else fwd_wc_cap "wc_stage_budget" budget) bound_props;
    let proven_consts = ref [] in
    List.iter (fun (a, v) ->
        if !remaining > 0 && fwd_wc_atom_is_binary !local_tbl a then begin
          let already =
            match fwd_pair_tbl_find !local_tbl a with
            | Some (lv, _), Some (hv, _) -> Num.eq_num lv hv
            | _ -> false in
          if not already then
            match fwd_wc_prove_const !work_rows !local_tbl a v with
            | Some (th, _) ->
                fwd_wc_hint_const_add a v;
                ignore (add_sim_row th "sim_const");
                proven_consts := (a, v) :: !proven_consts
            | None -> ()
        end else if !remaining <= 0 then
          fwd_wc_cap "wc_stage_budget" budget) const_props;
    let pair_tried = ref 0 in
    List.iter (fun (x, y) ->
        if !remaining > 0 && !pair_tried < fwd_wc_sim_pair_attempts then begin
          let skip =
            List.exists (fun (a, _) -> aconv a x) !proven_consts ||
            List.exists (fun (a, _) -> aconv a y) !proven_consts in
          let singleton a =
            match fwd_pair_tbl_find !local_tbl a with
            | Some (lv, _), Some (hv, _) -> Num.eq_num lv hv
            | _ -> false in
          if not skip && not (singleton x) && not (singleton y) then begin
            incr pair_tried;
            match fwd_wc_prove_pair !work_rows !local_tbl x y with
            | Some (th, _) ->
                fwd_wc_hint_pair_add x y;
                fwd_wc_debug (Printf.sprintf "pair ok %s = %s"
                                (string_of_term x) (string_of_term y));
                ignore (add_sim_row th "sim_pair")
            | None ->
                fwd_wc_debug (Printf.sprintf "pair fail %s = %s"
                                (string_of_term x) (string_of_term y))
          end
        end else if !remaining <= 0 then
          fwd_wc_cap "wc_stage_budget" budget
        else if !pair_tried >= fwd_wc_sim_pair_attempts then
          fwd_wc_cap "fwd_wc_sim_pair_attempts" !pair_tried) pair_props;
    let mask_rows =
      if !remaining > 0 then
        fwd_wc_mask_neg_rows !work_rows !local_tbl atoms ~budget:!remaining
      else begin
        fwd_wc_cap "wc_stage_budget" budget; []
      end in
    append_rows mask_rows;
    fwd_wc_debug (Printf.sprintf "stage out rows=%d bounds=%d left=%d" (List.length !new_rows) (List.length !bound_ups) !remaining);
    (!new_rows, !bound_ups)
  with Failure s ->
    fwd_wc_cap ("stage:" ^ s) (List.length rows);
    fwd_wc_debug ("stage: " ^ s); ([], [])
in
let fwd_close_branch_tac_body : tactic = fun (asl,w) ->
  let (rterm, rnum, operand, pterm, pnum, w_num) = fwd_parse_close_goal w in
  let (w_int_tm, w_eq_int_th) = fwd_expand_bignum_int w_num in
  let (w_int_tm, w_cond_th, _) = fwd_cond_eliminate_term w_int_tm in
  let w_eq_int_th = TRANS w_eq_int_th w_cond_th in
  (* Conditional atoms are rewritten into linear combinations of existing
     atoms; the rewrite theorem is closed and is embedded in each transformed
     assumption and in `w_eq_int_th`, so no branch-local fact is asserted. *)
  let asl_lin =
    List.map (fun (name,th) ->
        let t = concl th in
        if find_terms is_cond t = [] then (name, th)
        else
          let (t', eqth, _) = fwd_cond_eliminate_term t in
          (name, EQ_MP eqth th)) asl in
  let w_form = match bridge_lf_of_term w_int_tm with
    | Some f -> f
    | None -> failwith ("FWD_REAL: cannot linearise written bignum" ^ fwd_wc_cap_string ()) in
  let split_req = ref None in
  let last_dump_closure = ref (None : (string -> unit) option) in
  let rec prove_depth extra =
    split_req := None;
    fwd_contra_ref := None;
    fwd_timeout_reset ();
    fwd_dump_case_atoms := fwd_dump_case_atoms_of_extra extra;
    let final_th =
      try
        let asl_cur = asl_lin @ extra in
        let bool_rows = fwd_bool_fact_rows asl_cur in
        let ineq_ths = fwd_ineq_ths asl_cur in
        let rows = fwd_initial_rows asl_cur @ bool_rows in
        let atoms0 = fwd_collect_atoms rows in
        let atoms = setify (atoms0 @ fwd_lf_atoms w_form) in
        let ia = match fwd_find_atom_by_num atoms operand with
          | Some t -> t
          | None -> failwith ("FWD_REAL: input operand atom not found in decoded rows" ^ fwd_wc_cap_string ()) in
        let target_form = bridge_lf_add ([(ia, rnum)], fwd_zero)
                             (bridge_lf_neg w_form) in
        let tbl0 = fwd_initial_tbl atoms in
        let (base_rows, rows, atoms, tbl0, mask_records, refused_ops) =
          fwd_linearise_decoded rows atoms tbl0 in
        let tbl = fwd_propagate_checked rows tbl0 in
      let cond_atoms = fwd_condition_atoms_for_state asl_cur w in
      fwd_branch_condition_atoms := cond_atoms;
      fwd_implication_rows := [];
      let (rows, atoms, tbl) =
        fwd_derive_implication_rows rows atoms tbl cond_atoms in
      let forced = fwd_forced_eqs tbl atoms in
      let forced_rows = List.filter_map (fun (a,lv,eqth) ->
          match bridge_lf_row_of_thm eqth with
          | Some f when not (fwd_lf_zero f) -> Some(eqth,f)
          | _ -> None) forced in
      let pair_rows =
        fwd_derive_mask_pairs (base_rows @ forced_rows) (rows @ forced_rows)
          tbl mask_records in
      let rows_plus = rows @ forced_rows @ pair_rows in
      (let timeout_path () =
         try fwd_timeout_dump_select_path ()
         with _ -> fwd_dump_default_path in
       fwd_timeout_register (fun tag ->
           fwd_dump_write_to (timeout_path ()) ~atoms ~rows_acc:rows_plus
             ~tbl ~forced ~bad:[] ~split:[] ~residual:target_form ~tag);
       fwd_timeout_tick ());
      let row_forms = List.map snd rows_plus in
      let input_atoms =
        List.concat (List.filter_map (fun (_,(xs,_)) ->
          if not (Num.eq_num (bridge_lf_coeff ia xs) fwd_zero) then
            Some (List.filter (fun (a,_) -> not (aconv a ia)) xs)
          else None) rows_plus) in
      let free_atoms = List.map fst input_atoms in
      let update_tbl_eq tb a v eqth =
        let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
        let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
        let lo_th = let imp = fwd_prove_imps "update_tbl_eq" [eqth] lo_goal in
          MP imp eqth in
        let hi_th = let imp = fwd_prove_imps "update_tbl_eq" [eqth] hi_goal in
          MP imp eqth in
        fwd_tbl_set tb a (Some(v,lo_th), Some(v,hi_th)) in
      let word_bits =
        let rec find = function
          | [] -> None
          | a::rest -> (match fwd_val_word a with
              | Some w -> Some(bridge_word_width (type_of w))
              | None -> find rest) in
        find atoms in
      let tight_candidate = match word_bits with
        | None -> None
        | Some bits ->
            let B = fwd_pow2 bits in
            if Num.lt_num fwd_zero rnum && Num.lt_num rnum B then
              Some (Num.floor_num
                (Num.div_num (Num.sub_num B fwd_one) rnum), B)
            else None in
      let fwd_candidate_atoms rows_acc B =
        let out = ref [] in
        List.iter (fun (_,(xs,c)) ->
            let bitvals = List.filter (fun (a,_) ->
                match a with
                | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> true
                | _ -> false) xs in
            let is_pure_sub = match bitvals with
              | [(_,k)] -> Num.eq_num k (Num.minus_num B) &&
                           Num.eq_num c fwd_zero
              | _ -> false in
            if is_pure_sub then
              List.iter (fun (a,k) ->
                  if Num.eq_num k fwd_one then
                    match a with
                    | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) ->
                        if not (List.exists (aconv a) !out) then out := a :: !out
                    | _ -> ()) xs) rows_acc;
        List.rev !out in
      let try_tight_bounds rows_acc tb =
        match tight_candidate with
        | None -> tb
        | Some(cand, B) ->
            let cands = fwd_candidate_atoms rows_acc B in
            let tb = ref tb in
            List.iter (fun target ->
                let (_,hi0) = fwd_tbl_find !tb target in
                let needs = match hi0 with
                  | Some(hv,_) -> Num.lt_num cand hv
                  | None -> true in
                if needs then begin
                  match fwd_try_force_bound rows_acc !tb target 1 cand 8 with
                  | Some th ->
                      let (lo,_) = fwd_tbl_find !tb target in
                      tb := fwd_tbl_set !tb target (lo, Some(cand, th))
                  | None -> ()
                end) cands;
            !tb in
      let binary_probe_left = ref fwd_binary_probe_cap in
      let binary_probe_failed = ref ([] : term list) in
      let elim_rounds_left = ref fwd_elim_max_rounds in
      let elim_rows_added = ref 0 in
      let infer_facts_left = ref fwd_infer_max_facts in
      let wc_facts_left = ref fwd_wc_max_stage_facts in
      (* Unit elimination is not confluent in its pivot order.  The offline
         iterative model reduces the recorded residual again after adding
         derived rows, rather than restarting from the raw target form.  The
         first residual at an elimination step is equivalent to the target
         modulo the current rows (every step is an integer row combination),
         so keeping it as the base form preserves soundness and lets later
         augmented-row reductions compose.  Branches that never eliminate
         keep the original target-form reduction. *)
      let elim_base_residual = ref None in
      let root_branch = (extra = []) in
      let root_dump_written = ref false in
      let rel_cong_logged = ref false in
      let rec solve_residual rows_acc forced_acc tbl_acc =
        fwd_extra_ineq_ths :=
          ineq_ths @ List.map fst !fwd_implication_rows;
        let state_rows = ref rows_acc in
        let state_forced = ref forced_acc in
        let state_tbl = ref tbl_acc in
        let state_res = ref target_form in
        let state_bad = ref ([] : term list) in
        let state_split = ref ([] : term list) in
        let timeout_dump_now tag =
          let path =
            try fwd_timeout_dump_select_path ()
            with _ -> fwd_dump_default_path in
          fwd_dump_write_to path ~atoms ~rows_acc:!state_rows
            ~tbl:!state_tbl ~forced:!state_forced ~bad:!state_bad
            ~split:!state_split ~residual:!state_res ~tag in
        fwd_timeout_register timeout_dump_now;
        fwd_timeout_tick ();
        let row_forms = List.map snd rows_acc in
        let free_atoms = List.filter (fun a ->
            not (List.exists (fun (a',_,_) -> aconv a a') forced_acc))
            free_atoms in
        fwd_wc_debug "sr: start";
        (* Shadow the target form with the captured equivalent base after
           an elimination step; the unit-elim call line stays unchanged for
           the existing instrumentation patch anchor. *)
        let target_form = match !elim_base_residual with
          | Some form -> form
          | None -> target_form in
        let residual = fwd_unit_elim target_form row_forms free_atoms in
        fwd_wc_debug "sr: unit_elim";
        (* T11.138.T2: generic bound/affine elimination of non-binary
           residual leftovers using unit-coefficient rows when it strictly
           reduces the mod-p bad atom count without increasing non-binary
           leftovers (identity is an exact integer row combination). *)
        let residual =
          try fwd_nonbinary_affine_eliminate rows_acc tbl_acc residual pnum
          with Failure _ -> residual in
        fwd_wc_debug "sr: nonbinary";
        (* T11.127.1: exact modular closure before any forcing or split.  Only
           a verified closure replaces the residual; every cap or replay
           failure leaves it unchanged (fail-closed). *)
        let residual_pre_parity =
          let divisible f =
            List.for_all (fun (_,k) -> Num.eq_num (Num.mod_num k pnum) fwd_zero) (fst f) &&
            Num.eq_num (Num.mod_num (snd f) pnum) fwd_zero in
          if divisible residual then residual
          else if List.length rows_acc > fwd_mod_max_rows ||
                  List.length (fwd_collect_atoms rows_acc) > fwd_mod_max_columns then begin
            if List.length rows_acc > fwd_mod_max_rows then
              fwd_wc_cap "fwd_mod_max_rows" (List.length rows_acc)
            else
              fwd_wc_cap "fwd_mod_max_columns"
                (List.length (fwd_collect_atoms rows_acc));
            residual
          end else begin
            let (rows_mod, added) =
              try fwd_wc_timed "wc_mod_rows" (fun () ->
                    fwd_wc_mod_rows rows_acc tbl_acc atoms pnum)
              with Failure s ->
                fwd_wc_cap ("mod_rows:" ^ s) (List.length rows_acc); ([], []) in
            if added <> [] then state_rows := !state_rows @ added;
            if rows_mod = [] then residual
            else
              (match fwd_modular_reduce rows_mod residual pnum tbl_acc with
               | ("closed", r', _) -> r'
               | ("reduced", r', _) -> r'
               | ("cap_rows", _, _) ->
                   fwd_wc_cap "fwd_mod_max_rows" (List.length rows_mod); residual
               | ("cap_columns", _, _) ->
                   fwd_wc_cap "fwd_mod_max_columns"
                     (List.length (fwd_collect_atoms rows_mod)); residual
               | (st, _, _) ->
                   fwd_wc_cap ("fwd_mod_status:" ^ st) (List.length rows_mod);
                   residual)
          end in
        fwd_wc_debug "sr: modular";
        let rows_acc = !state_rows in
        (* T11.138.T3: parity-aware equivalence/complement classes collapse
           dependent certified 0/1 atoms to canonical representatives; every
           substituted relation is replayed in the kernel first and the
           rewrite is an exact combination of existing rows (fail-closed). *)
        let residual =
          try
            let (r_par, _, _) = fwd_parity_reduce rows_acc tbl_acc residual_pre_parity in
            r_par
          with Failure s ->
            fwd_wc_cap ("parity:" ^ s) (List.length rows_acc);
            residual_pre_parity in
        fwd_wc_debug "sr: parity";
        if not !rel_cong_logged && !fwd_branch_condition_atoms <> [] then begin
          rel_cong_logged := true;
          let fixed_atoms =
            fwd_fixed_atoms_of_tbl tbl_acc atoms @
            List.map (fun (a,_,_) -> a) forced_acc in
          let classes = fwd_condition_classify ~modulus:(Some pnum)
              ~goal_atoms:(List.map fst (fst residual)) ~residual
              ~fixed:fixed_atoms ~rows:(List.map snd rows_acc)
              !fwd_branch_condition_atoms in
          fwd_log_relevance "congruence" classes
        end;
        let bad = List.filter (fun (a,k) ->
            not (Num.eq_num (Num.mod_num k pnum) fwd_zero)) (fst residual) in
        let bad = if not (Num.eq_num (Num.mod_num (snd residual) pnum) fwd_zero) then
            (* constant not divisible: keep going with atoms *) bad else bad in
        let bad = List.filter (fun (a,_) ->
            not (List.exists (fun (a',_,_) -> aconv a a') forced_acc)) bad in
        let pre_bad_atoms =
          let bp = List.filter (fun (a,k) ->
              not (Num.eq_num (Num.mod_num k pnum) fwd_zero))
              (fst residual_pre_parity) in
          let bp = List.filter (fun (a,_) ->
              not (List.exists (fun (a',_,_) -> aconv a a') forced_acc)) bp in
          List.map fst bp in
        state_res := residual;
        state_bad := List.map fst bad;
        state_split := List.map fst bad;
        fwd_stat_state (List.map snd rows_acc, residual, List.map fst bad);
        fwd_timeout_tick ();
        let residual_divisible =
          List.for_all (fun (_,k) ->
            Num.eq_num (Num.mod_num k pnum) fwd_zero) (fst residual) &&
          Num.eq_num (Num.mod_num (snd residual) pnum) fwd_zero in
        if bad = [] then begin
          match fwd_try_linear_contradiction rows_acc tbl_acc with
          | Some fth ->
              fwd_contra_ref := Some fth;
              failwith "FWD_REAL_CONTRADICTION"
          | None ->
              if not residual_divisible then begin
                fwd_dump_refusal ~atoms ~rows_acc ~tbl:tbl_acc
                  ~forced:forced_acc ~bad:[] ~split:[] ~residual
                  ~tag:"residual_not_divisible";
                failwith ((Printf.sprintf
                  "FWD_UNCERTIFIABLE_ATOM: residual not divisible by modulus after forcing (atoms %d)"
                  (List.length (fst residual))) ^ fwd_wc_cap_string ())
              end else (rows_acc, residual, forced_acc, tbl_acc)
        end
        else begin
          fwd_wc_debug (Printf.sprintf "sr: bad=%d" (List.length bad));
          let progressed = ref false in
          let refused = ref [] in
          let rows_acc = state_rows in
          let forced_acc = state_forced in
          let tbl_ref = state_tbl in
          (let bad_now = List.map fst bad in
           state_bad := bad_now;
           state_split := bad_now;
           last_dump_closure := Some (fun tag ->
               fwd_dump_refusal ~atoms ~rows_acc:!rows_acc
                 ~tbl:!tbl_ref ~forced:!forced_acc ~bad:bad_now
                 ~split:bad_now ~residual ~tag);
           fwd_timeout_tick ());
          List.iter (fun (a,_) ->
            if not (List.exists (fun (a',_,_) -> aconv a a') !forced_acc) then begin
              match fwd_try_force_atom !rows_acc !tbl_ref a 6 with
              | ("forced", Some v, Some eqth, _) ->
                  let form = match bridge_lf_row_of_thm eqth with
                    | Some f -> f
                    | None -> failwith ("FWD_REAL: cannot linearise extra forced equality" ^ fwd_wc_cap_string ()) in
                  rows_acc := !rows_acc @ [(eqth, form)];
                  forced_acc := !forced_acc @ [(a,v,eqth)];
                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;
                  progressed := true
              | (_, _, _, msg) -> refused := msg :: !refused
            end) bad;
          if !progressed then begin
            let tb_prop =
              fwd_propagate_checked_or !rows_acc !tbl_ref !tbl_ref in
            let tb' = try_tight_bounds !rows_acc tb_prop in
            solve_residual !rows_acc !forced_acc tb'
          end else begin
            let tb' = try_tight_bounds !rows_acc !tbl_ref in
            if tb' != !tbl_ref then solve_residual !rows_acc !forced_acc tb'
            else begin
            if !refused <> [] then begin
              let bad_atoms = List.map fst bad in
              match List.find_opt (fun a ->
                  List.exists (aconv a) refused_ops) bad_atoms with
              | Some a ->
                  fwd_dump_refusal ~atoms ~rows_acc:!rows_acc
                    ~tbl:!tbl_ref ~forced:!forced_acc ~bad:bad_atoms
                    ~split:bad_atoms ~residual ~tag:"word_op_refused";
                  failwith (("FWD_WORD_OP_REFUSED: symbolic word operation not linearisable: " ^
                            string_of_term a) ^ fwd_wc_cap_string ())
              | None ->
                  let try_contra () =
                    match fwd_try_linear_contradiction !rows_acc !tbl_ref with
                    | Some fth ->
                        fwd_contra_ref := Some fth;
                        failwith "FWD_REAL_CONTRADICTION"
                    | None -> () in
                  let split_info a =
                    let (lo_opt, hi_opt) = fwd_tbl_find !tbl_ref a in
                    fwd_cert_split_info lo_opt hi_opt in
                  let (split_cands, split_over_limit) =
                    fwd_split_candidates fwd_split_limit bad_atoms split_info in
                  let binary_split_cands = List.filter (fun a ->
                      match fwd_tbl_find !tbl_ref a with
                      | Some((lv,_)), Some((hv,_)) ->
                          Num.eq_num lv fwd_zero && Num.eq_num hv fwd_one
                      | _ -> false) split_cands in
                  let bad_binary =
                    fwd_elim_binary_targets !tbl_ref bad_atoms in
                  let bad_qr =
                    fwd_elim_qr_targets !rows_acc bad_atoms in
                  let select_atoms =
                    let base = fwd_elim_pair_atoms !rows_acc in
                    let extra = List.filter (fun a ->
                        not (List.exists (aconv a) base)) !fwd_linear_select_flags in
                    base @ extra in
                  let binary_targets =
                    fwd_elim_target_order (bad_binary @ bad_qr) select_atoms in
                  let try_binary_elimination () =
                    if binary_targets = [] ||
                       !elim_rounds_left <= 0 ||
                       !elim_rows_added >= fwd_elim_max_added then None
                    else begin
                      let budget = min fwd_elim_max_added
                          (fwd_elim_max_added - !elim_rows_added) in
                      let (status_unused, new_rows) =
                        fwd_eliminate_binary_rows ~max_added:budget
                          !rows_acc binary_targets in
                      ignore status_unused;
                      if new_rows = [] then None
                      else begin
                        (match !elim_base_residual with
                         | Some _ -> ()
                         | None -> elim_base_residual := Some residual);
                        decr elim_rounds_left;
                        elim_rows_added :=
                          !elim_rows_added + List.length new_rows;
                        rows_acc := !rows_acc @ new_rows;
                        Some (solve_residual !rows_acc !forced_acc !tbl_ref)
                      end
                    end in
                  let try_probe_restart () =
                    if !binary_probe_left <= 0 then None
                    else
                      let is_failed a =
                        List.exists (aconv a) !binary_probe_failed in
                      let untried = List.filter (fun a -> not (is_failed a)) binary_split_cands in
                      let retried = List.filter is_failed binary_split_cands in
                      let rec go = function
                        | [] -> None
                        | a :: rest ->
                            if !binary_probe_left <= 0 then None
                            else begin
                              decr binary_probe_left;
                              match fwd_try_prove_binary_force !rows_acc !tbl_ref
                                      a fwd_binary_probe_rows with
                              | Some (v, eqth) ->
                                  binary_probe_failed :=
                                    List.filter (fun x -> not (aconv x a)) !binary_probe_failed;
                                  let form = match bridge_lf_row_of_thm eqth with
                                    | Some f -> f
                                    | None -> failwith ("FWD_REAL: cannot linearise probed equality" ^ fwd_wc_cap_string ()) in
                                  rows_acc := !rows_acc @ [(eqth, form)];
                                  forced_acc := !forced_acc @ [(a,v,eqth)];
                                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;
                                  let tb_prop = fwd_propagate_checked !rows_acc !tbl_ref in
                                  let new_forced = fwd_forced_eqs tb_prop atoms in
                                  List.iter (fun (a2,v2,eqth2) ->
                                      if not (List.exists (fun (a',_,_) -> aconv a2 a')
                                                !forced_acc) then begin
                                        let form2 = match bridge_lf_row_of_thm eqth2 with
                                          | Some f -> f
                                          | None -> failwith ("FWD_REAL: cannot linearise propagated forced equality" ^ fwd_wc_cap_string ()) in
                                        rows_acc := !rows_acc @ [(eqth2, form2)];
                                        forced_acc := !forced_acc @ [(a2,v2,eqth2)]
                                      end) new_forced;
                                  tbl_ref := tb_prop;
                                  let tb' = try_tight_bounds !rows_acc !tbl_ref in
                                  Some (solve_residual !rows_acc !forced_acc tb')
                              | None ->
                                  if not (is_failed a) then
                                    binary_probe_failed := a :: !binary_probe_failed;
                                  go rest
                            end in
                      go (untried @ retried) in
                  let uncertifiable () =
                    try_contra ();
                    fwd_dump_refusal ~atoms ~rows_acc:!rows_acc
                      ~tbl:!tbl_ref ~forced:!forced_acc ~bad:bad_atoms
                      ~split:split_cands ~residual ~tag:"uncertifiable_atom";
                    failwith ((Printf.sprintf
                      "FWD_UNCERTIFIABLE_ATOM: %d of %d residual quotient atoms not decidable to 0/1; atoms: %s; first: %s"
                      (List.length !refused) (List.length bad)
                      (String.concat ", " (List.map string_of_term bad_atoms))
                      (List.hd (List.rev !refused))) ^ fwd_wc_cap_string ()) in
                  let cond_lazy_pick () =
                    let split_fixed a =
                      List.exists (fun (_,th) ->
                          let t = concl th in
                          is_eq t && aconv (lhand t) a) extra in
                    let pick a =
                      let (lo_opt, hi_opt) = fwd_tbl_find !tbl_ref a in
                      match fwd_cert_split_info lo_opt hi_opt with
                      | Some(base, lo_th, hi_th) ->
                          ignore base;
                          Some (a, lo_th, hi_th)
                      | None -> None in
                    let rec go = function
                      | [] -> None
                      | a :: rest ->
                          if List.exists (aconv a) !fwd_cond_b_atoms &&
                             List.exists (aconv a) bad_atoms &&
                             not (split_fixed a) then
                            (match pick a with Some r -> Some r | None -> go rest)
                          else go rest in
                    go !fwd_cond_b_atoms in
                  let cond_tactic_split () =
                    match cond_lazy_pick () with
                    | Some (a, _, _) when extra = [] ->
                        (match List.find_opt (fun (a', _) -> aconv a' a)
                                 !fwd_cond_b_map with
                         | Some (_, c) -> Some c
                         | None -> None)
                    | _ -> None in
                  let raise_cond_split c =
                    fwd_cond_request := Some c;
                    failwith "FWD_COND_SPLIT_REQUEST" in
                  let lazy_cond_split () =
                    match cond_lazy_pick () with
                    | Some (a, lo_th, hi_th) ->
                        split_req := Some (a, lo_th, hi_th);
                        failwith "FWD_SPLIT_BLOCKED"
                    | None -> () in
                  fwd_timeout_tick ();
          (match try_binary_elimination () with
                   | Some res -> res
                   | None ->
                   (* T11.138/T11.138.T2: generic binary-atom inference:
                      same-residue grouped shared-sum facts, cross-residue
                      pair shared-sum facts with cheap infeasibility
                      pre-screening, failed-literal forced binary facts over
                      every certified 0/1 atom (explanation-producing
                      conflict generalisation), each replayed in the kernel
                      with premise hypotheses preserved. Added as equality
                      rows and re-solved before any split is attempted. *)
                   let safe f = try f () with Failure _ -> [] in
                   let remaining () = max 0 !infer_facts_left in
                   let pair_inferred =
                     if remaining () <= 0 then [] else
                       safe (fun () ->
                           fwd_pair_infer_rows ~max_derived:(remaining ())
                             !rows_acc !tbl_ref residual pnum bad_atoms) in
                   infer_facts_left :=
                     max 0 (remaining () - List.length pair_inferred);
                   let cross_inferred =
                     if remaining () <= 0 then [] else
                       safe (fun () ->
                           fwd_cross_pair_infer_rows ~max_derived:(remaining ())
                             !rows_acc !tbl_ref residual pnum bad_atoms) in
                   infer_facts_left :=
                     max 0 (remaining () - List.length cross_inferred);
                   let forced_inferred =
                     if remaining () <= 0 then [] else
                       safe (fun () ->
                           fwd_forced_binary_infer_rows ~max_facts:(remaining ())
                             !rows_acc !tbl_ref atoms pnum) in
                   infer_facts_left :=
                     max 0 (remaining () - List.length forced_inferred);
                   let mask_inferred =
                     if remaining () <= 0 then [] else
                       safe (fun () ->
                           fwd_mask_infer_rows ~max_derived:(remaining ())
                             !rows_acc !tbl_ref bad_atoms) in
                   infer_facts_left :=
                     max 0 (remaining () - List.length mask_inferred);
                   let (wc_infer_residual, wc_infer_bad_atoms) =
                     if pre_bad_atoms = [] then (residual, bad_atoms)
                     else (residual_pre_parity, pre_bad_atoms) in
                   let (wc_inferred, wc_bounds) =
                     if !wc_facts_left <= 0 then begin
                       fwd_wc_cap "fwd_wc_max_stage_facts" fwd_wc_max_stage_facts;
                       ([], [])
                     end else
                       (try fwd_wc_timed "wc_stage" (fun () ->
                              fwd_wc_infer_stage !rows_acc !tbl_ref atoms free_atoms
                                wc_infer_bad_atoms wc_infer_residual pnum
                                ~budget:!wc_facts_left)
                        with Failure s ->
                          fwd_wc_cap ("wc_stage_exn:" ^ s) (List.length !rows_acc);
                          ([], [])) in
                   if !wc_facts_left <= List.length wc_inferred &&
                      wc_inferred <> [] then
                     fwd_wc_cap "fwd_wc_max_stage_facts"
                       (!wc_facts_left - List.length wc_inferred);
                   wc_facts_left :=
                     max 0 (!wc_facts_left - List.length wc_inferred);
                   fwd_wc_debug (Printf.sprintf "sr: after wc stage=%d bounds=%d"
                                   (List.length wc_inferred) (List.length wc_bounds));
                   let combined =
                     pair_inferred @ cross_inferred @ forced_inferred @
                     mask_inferred @ wc_inferred in
                   let pair_rows =
                     List.fold_left (fun acc (th,form) ->
                         if List.exists (fun (_,f) ->
                             fwd_elim_forms_proportional f form) !rows_acc ||
                            List.exists (fun (_,f) ->
                                fwd_elim_forms_proportional f form) acc
                         then acc else acc @ [(th,form)]) [] combined in
                   let tbl_after_bounds =
                     fwd_wc_apply_bound_updates !tbl_ref wc_bounds in
                   let bound_changed = tbl_after_bounds != !tbl_ref in
                   fwd_wc_debug (Printf.sprintf "sr: pair_rows=%d bound_changed=%b"
                                   (List.length pair_rows) bound_changed);
                   if pair_rows <> [] || bound_changed then begin
                     rows_acc := !rows_acc @ pair_rows;
                     tbl_ref := tbl_after_bounds;
                     let tb_prop =
                       fwd_propagate_checked_or !rows_acc !tbl_ref !tbl_ref in
                     fwd_wc_debug "sr: after propagate";
                     let new_forced =
                       try fwd_forced_eqs tb_prop atoms
                       with Failure _ -> [] in
                     fwd_wc_debug (Printf.sprintf "sr: new_forced=%d" (List.length new_forced));
                     List.iter (fun (a2, v2, eqth2) ->
                         if not (List.exists (fun (a',_,_) -> aconv a2 a')
                                   !forced_acc) then
                           match bridge_lf_row_of_thm eqth2 with
                           | Some form2 ->
                               if not (List.exists (fun (_, f) ->
                                   fwd_elim_forms_proportional f form2) !rows_acc)
                               then begin
                                 rows_acc := !rows_acc @ [(eqth2, form2)];
                                 forced_acc := !forced_acc @ [(a2, v2, eqth2)]
                               end
                           | None -> ()) new_forced;
                     let tb_final =
                       fwd_propagate_checked_or !rows_acc tb_prop tb_prop in
                     fwd_wc_debug "sr: recurse";
                     solve_residual !rows_acc !forced_acc tb_final
                   end else begin
                   (if root_branch && not !root_dump_written then begin
                     root_dump_written := true;
                     let wrote =
                       fwd_root_dump ~atoms ~rows_acc:!rows_acc
                         ~tbl:!tbl_ref ~forced:!forced_acc ~bad:bad_atoms
                         ~split:split_cands ~residual ~tag:"root_state" in
                     if wrote && fwd_root_dump_only () then
                       failwith "FWD_ROOT_DUMP_ONLY"
                   end);
                   fwd_wc_debug (Printf.sprintf
                     "pre-split bad=%d split_cands=%d over=%b"
                     (List.length bad_atoms) (List.length split_cands) split_over_limit);
                   match fwd_split_plan fwd_split_limit bad_atoms with
                   | ("refuse", _, n) ->
                       (match try_probe_restart () with
                        | Some res -> res
                        | None ->
                            (match cond_tactic_split () with
                             | Some c -> raise_cond_split c
                             | None ->
                                 (lazy_cond_split ();
                                  try_contra ();
                                  fwd_dump_refusal ~atoms ~rows_acc:!rows_acc
                                    ~tbl:!tbl_ref ~forced:!forced_acc
                                    ~bad:bad_atoms
                                    ~split:(List.filter fwd_elim_term_is_bitval bad_atoms)
                                    ~residual ~tag:"split_refuse";
                                  failwith ((Printf.sprintf
                                    "FWD_SPLIT_LIMIT: refusing to split %d residual binary atoms (limit %d)"
                                    n fwd_split_limit) ^ fwd_wc_cap_string ()))))
                   | _ when split_over_limit ->
                       (match try_probe_restart () with
                        | Some res -> res
                        | None ->
                            (match cond_tactic_split () with
                             | Some c -> raise_cond_split c
                             | None ->
                                 (lazy_cond_split ();
                                  try_contra ();
                                  fwd_dump_refusal ~atoms ~rows_acc:!rows_acc
                                    ~tbl:!tbl_ref ~forced:!forced_acc
                                    ~bad:bad_atoms ~split:split_cands ~residual
                                    ~tag:"split_refuse";
                                  failwith ((Printf.sprintf
                                    "FWD_SPLIT_LIMIT: refusing to split %d residual binary atoms (limit %d)"
                                    (List.length split_cands) fwd_split_limit) ^ fwd_wc_cap_string ()))))
                   | _ ->
                       (match cond_tactic_split () with
                        | Some c -> raise_cond_split c
                        | None -> ());
                       let split_atom =
                         match List.find_opt (fun a ->
                             List.exists (aconv a) select_atoms) split_cands with
                         | Some a -> Some a
                         | None ->
                             (match split_cands with
                              | a :: _ -> Some a
                              | [] -> None) in
                       (match split_atom with
                        | Some a ->
                            let (lo_opt, hi_opt) = fwd_tbl_find !tbl_ref a in
                            (match fwd_cert_split_info lo_opt hi_opt with
                             | Some(base, lo_th, hi_th) ->
                                 ignore base;
                                 split_req := Some (a, lo_th, hi_th);
                                 failwith "FWD_SPLIT_BLOCKED"
                             | None -> uncertifiable ())
                        | None -> uncertifiable ())
                   end)
            end else begin
              let bad_now = List.map fst bad in
              fwd_dump_refusal ~atoms ~rows_acc:!rows_acc
                ~tbl:!tbl_ref ~forced:!forced_acc ~bad:bad_now
                ~split:bad_now ~residual ~tag:"force_failed";
              failwith ("FWD_REAL: cannot force residual quotient atoms" ^ fwd_wc_cap_string ())
            end
          end
        end
        end in
      let (rows_plus, residual, forced_all, tbl_solved) = solve_residual rows_plus forced tbl in
      fwd_wc_debug "pd: solved";
      (match fwd_linear_rows_contradiction rows_plus with
       | Some fth ->
           fwd_contra_ref := Some fth;
           failwith "FWD_REAL_CONTRADICTION"
       | None -> ());
      let row_forms = List.map snd rows_plus in
      let q_form = fwd_quotient_signed pnum residual in
      let q_int_tm = bridge_lf_term q_form in
      let left_num = mk_binop `(*):num->num->num` rterm operand in
      let left_int0 = mk_comb(`int_of_num:num->int`, left_num) in
      let left_int_th =
        CONV_RULE (RAND_CONV (fwd_push_of_num_conv THENC fwd_num_const_conv))
          (REFL left_int0) in
      let left_int_tm = rand (concl left_int_th) in
      let p_int_tm = mk_comb(`int_of_num:num->int`, pterm) in
      let want_int_tm =
        mk_eq(left_int_tm,
              mk_binop bridge_int_add_tm
                (mk_binop bridge_int_mul_tm q_int_tm p_int_tm)
                w_int_tm) in
      let goal_form = match fwd_lf_of_eq_tm want_int_tm with
        | Some f -> f
        | None -> failwith ("FWD_REAL: converted goal is not linear" ^ fwd_wc_cap_string ()) in
      fwd_wc_debug "pd: goal_form";
      let weights = fwd_solve_linear goal_form row_forms in
      fwd_wc_debug "pd: weights";
      let combined = fwd_combine_theorems rows_plus weights in
      fwd_wc_debug "pd: combined";
      let imp = try fwd_prove_imps "fwd_final_certificate" [combined] want_int_tm
        with _ -> failwith ("FWD_REAL: linear certificate did not bridge to goal" ^ fwd_wc_cap_string ()) in
      let want_int_th = MP imp combined in
      let rows = rows_plus in
      let forbidden = List.map (fun (_,th) -> concl th) asl_cur @ [w] in
      let tbl_final = List.fold_left (fun tb (a,v,eqth) ->
          update_tbl_eq tb a v eqth) tbl_solved forced_all in
      let lt_int = fwd_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in
      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in
      let w_lt_num = EQ_MP (ISPECL [w_num; pterm] FWD_LT_LT) lt_int' in
      let pos_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                         CONV_TAC NUM_LT_CONV) in
      let p_pos_int_th =
        EQ_MP (SYM (ISPECL [`0:num`; pterm] INT_OF_NUM_LT)) pos_th in
      let w_int_neg = mk_comb(`int_of_num:num->int`, w_num) in
      let eq_int =
        TRANS left_int_th
          (REWRITE_RULE [SYM w_eq_int_th] want_int_th) in
      let x_nonneg_th = prove(BRIDGE_INT_LE (bridge_int_lit fwd_zero) left_int0,
                              REWRITE_TAC[INT_OF_NUM_LE; LE_0]) in
      let q_nonneg_th =
        let ant = end_itlist CONJ [x_nonneg_th; p_pos_int_th; lt_int'; eq_int] in
        MP (SPECL [left_int0; q_int_tm; p_int_tm; w_int_neg]
              FWD_INT_QUOTIENT_NONNEG) ant in
      let q_num_tm = mk_comb(`num_of_int:int->num`, q_int_tm) in
      let q_rep_th = MP (ISPEC q_int_tm INT_OF_NUM_OF_INT) q_nonneg_th in
      let qv = mk_var("fwd_qnum", `:int`) in
      let q_lam = mk_abs(qv,
        mk_binop bridge_int_add_tm
          (mk_binop bridge_int_mul_tm qv p_int_tm) w_int_neg) in
      let q_sub_th = CONV_RULE
        ((LAND_CONV BETA_CONV) THENC (RAND_CONV BETA_CONV))
        (AP_TERM q_lam q_rep_th) in
      let eq_int_q = TRANS eq_int (SYM q_sub_th) in
      let prod_num_tm = mk_binop `(*):num->num->num` q_num_tm pterm in
      let h_mul = ISPECL [q_num_tm; pterm] INT_OF_NUM_MUL in
      let h_add = ISPECL [prod_num_tm; w_num] INT_OF_NUM_ADD in
      let eq_int2 = CONV_RULE (RAND_CONV (REWRITE_CONV [h_mul; h_add])) eq_int_q in
      let rhs_num_tm = mk_binop `(+):num->num->num` prod_num_tm w_num in
      let want_num_eq_th =
        EQ_MP (ISPECL [left_num; rhs_num_tm] INT_OF_NUM_EQ) eq_int2 in
      let base = ISPECL [pterm; rterm; operand; q_num_tm; w_num]
          FWD_MOD_UNIQ_CURRY in
      let th1 = MP base pos_th in
      let th2 = MP th1 want_num_eq_th in
      let th3 = MP th2 w_lt_num in
      th3
    with Failure s when s = "FWD_REAL_CONTRADICTION" ->
      (match !fwd_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith ("FWD_REAL: lost contradiction proof" ^ fwd_wc_cap_string ())) in
    final_th
  in
  let rec prove_split depth extra =
    try prove_depth extra
    with Failure s when s = "FWD_SPLIT_BLOCKED" ->
      let (a, lo_th, hi_th) = match !split_req with
        | Some r -> split_req := None; r
        | None -> failwith ("FWD_REAL: lost split request" ^ fwd_wc_cap_string ()) in
      fwd_wc_debug (Printf.sprintf "split depth=%d atom=%s" depth
                      (string_of_term a));
      if depth <= 0 then begin
        (match !last_dump_closure with
         | Some dump -> (try dump "split_depth_limit" with _ -> ())
         | None -> ());
        failwith ((Printf.sprintf
          "FWD_SPLIT_LIMIT: refusing to split atom %s beyond %d split levels"
          (string_of_term a) fwd_split_limit) ^ fwd_wc_cap_string ())
      end
      else begin
        let base_opt = fwd_cert_bound_lit 0 lo_th in
        let hi_val_opt = fwd_cert_bound_lit 1 hi_th in
        match base_opt, hi_val_opt with
        | Some base, Some hi_val ->
            (match fwd_cert_adjacent_base base hi_val with
             | Some _ ->
                 let prove_branch v =
                   let n = bridge_int_lit v in
                   let eq_tm = mk_eq(a, n) in
                   let eq_th = ASSUME eq_tm in
                   prove_split (depth - 1) (extra @ [("", eq_th)]) in
                 let th0 = prove_branch base in
                 let th1 = prove_branch hi_val in
                 let disj =
                   if Num.eq_num base fwd_zero && Num.eq_num hi_val fwd_one then
                     MP (SPEC a FWD_INT_BINARY_CASES) (CONJ lo_th hi_th)
                   else fwd_cert_adjacent_cases_thm a base lo_th hi_th in
                 DISJ_CASES disj th0 th1
             | None ->
                 (match !last_dump_closure with
                  | Some dump -> (try dump "split_bounds_uncertifiable" with _ -> ())
                  | None -> ());
                 failwith ((Printf.sprintf
                   "FWD_UNCERTIFIABLE_ATOM: split bounds for %s are not a certified width-one range"
                   (string_of_term a)) ^ fwd_wc_cap_string ()))
        | _ ->
            (match !last_dump_closure with
             | Some dump -> (try dump "split_bounds_literal" with _ -> ())
             | None -> ());
            failwith ((Printf.sprintf
              "FWD_UNCERTIFIABLE_ATOM: split bounds for %s are not numeric literals"
              (string_of_term a)) ^ fwd_wc_cap_string ())
      end
  in
  let final_th = prove_split fwd_split_limit [] in
  ACCEPT_TAC final_th (asl,w)
in
(* Transaction-scoped close: install fresh scratch state and clear the
   retaining references on every exit path (return or exception), so their
   lifetime is exactly the attempt. *)
let fwd_close_branch_tac : tactic = fun (asl,w) ->
  fwd_clear_attempt_refs ();
  bridge_clear_attempt_caches ();
  fwd_wc_hint_reset ();
  fwd_cond_b_atoms := [];
  fwd_cond_b_map := [];
  fwd_branch_condition_atoms := [];
  fwd_dump_case_atoms := [];
  fwd_cond_request := None;
  fwd_stat_branch_begin asl w;
  match fwd_close_branch_tac_body (asl,w) with
  | result ->
      fwd_clear_attempt_refs (); bridge_clear_attempt_caches ();
      fwd_wc_hint_reset ();
      fwd_cond_b_atoms := []; fwd_cond_b_map := [];
      fwd_branch_condition_atoms := [];
      fwd_dump_case_atoms := [];
      fwd_timeout_clear (); fwd_stat_emit "branch_ok"; result
  | exception exn ->
      fwd_clear_attempt_refs (); bridge_clear_attempt_caches ();
      fwd_wc_hint_reset ();
      fwd_cond_b_atoms := []; fwd_cond_b_map := [];
      fwd_branch_condition_atoms := [];
      fwd_dump_case_atoms := [];
      fwd_timeout_clear (); fwd_stat_emit "branch_exn"; raise exn
in
let rec fwd_cond_split_then_close_tac (asl,w) =
  match fwd_pick_nonconst_condition asl w with
  | Some c ->
      (fwd_keep_split_tac c THENL
         [fwd_cond_split_then_close_tac; fwd_cond_split_then_close_tac])
        (asl,w)
  | None -> fwd_close_branch_tac (asl,w)
in
(* Generic decoded forward-Montgomery constructor for a real modulus whose
   forward factor is not a small offset above the modulus.  The wrapper keeps
   the historical reference route for the small-constant regime (2^W = p + C
   with 1 <= C <= 4096) and otherwise dispatches to the decoded linear
   certificate close above.  The choice is a structural property of the
   modulus/exponent relation, never of a task id or modulus name. *)
let fwd_all_condition_terms asl w =
  let collect tm =
    List.map (fun t -> fst (dest_cond t)) (find_terms is_cond tm) in
  let conds = collect w @
              List.concat (List.map (fun (_,th) -> collect (concl th)) asl) in
  List.fold_left (fun acc c ->
      if List.exists (aconv c) acc then acc else acc @ [c]) [] conds
in
let rec fwd_decoded_after_flag_tac : tactic = fun (asl,w) ->
  try
    (RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
     BRIDGE_DECIDE_BITVALS_TAC THEN
     RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
     RULE_ASSUM_TAC fwd_norm_th THEN
     RULE_ASSUM_TAC (REWRITE_RULE FWD_WORD_CMP_RULES) THEN
     REWRITE_TAC FWD_WORD_CMP_RULES THEN
     BRIDGE_DECIDE_BITVALS_TAC THEN
     RULE_ASSUM_TAC fwd_norm_th THEN
     fwd_cond_split_then_close_tac) (asl,w)
  with Failure s ->
    if s = "FWD_COND_SPLIT_REQUEST" then
      (* Lazy condition split: only a condition whose bit-valued atom the
         solver left residual is split, and it is split at the word-level
         point where the conditionals are still present, so the branch facts
         also drive the existing word-mask rewrites. *)
      (match !fwd_cond_request with
       | Some c ->
           fwd_cond_request := None;
           (fwd_keep_split_tac c THENL
              [fwd_decoded_after_flag_tac; fwd_decoded_after_flag_tac]) (asl,w)
       | None -> failwith s)
    else
      (* A residual that could not be certified while a conditional is still
         present in the word-level state: split that condition lazily and
         retry; otherwise propagate the failure unchanged. *)
      (match fwd_all_condition_terms asl w with
       | c :: _ ->
           (fwd_keep_split_tac c THENL
              [fwd_decoded_after_flag_tac; fwd_decoded_after_flag_tac]) (asl,w)
       | [] -> failwith s)
in
let BRIDGE_FWD_MONT_DECODED_TAC exp pth : tactic =
  let _ = exp in
  fwd_cond_request := None;
  RULE_ASSUM_TAC(REWRITE_RULE [REAL_OF_NUM_CLAUSES; REAL_BITVAL_NOT;
                              ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
  BRIDGE_REWRITE_MODULUS pth THEN
  fwd_factor_rewrite_tac THEN
  BRIDGE_CANON_ZERO_SELECT_TAC THEN
  REWRITE_TAC[FWD_WORD_FLAG_TRUE] THEN
  fwd_decoded_after_flag_tac
in
let BRIDGE_FWD_MONT_REF_TAC expand pth : tactic =
  fun (asl,w) ->
    let old_route =
      try
        let lhs = if is_eq w then lhand w else failwith "" in
        let (prod,pterm) = dest_binop `(MOD):num->num->num` lhs in
        let (factor,_) = dest_binop `(*):num->num->num` prod in
        let (base,exp_tm) = dest_binop `(EXP):num->num->num` factor in
        if not (aconv base `2`) then failwith "";
        let exp_num =
          try dest_numeral exp_tm with _ ->
            dest_numeral (rand (concl (NUM_REDUCE_CONV exp_tm))) in
        let p_norm = try REWRITE_CONV [pth] pterm with _ -> failwith "" in
        let p_num = dest_numeral (rand (concl p_norm)) in
        let exp_val = Num.power_num (Num.num_of_int 2) exp_num in
        let diff = Num.sub_num exp_val p_num in
        let c_int = Num.int_of_num diff in
        c_int >= 1 && c_int <= 4096
      with _ -> false in
    if old_route then BRIDGE_FWD_MONT_REF_OLD_TAC expand pth (asl,w)
    else BRIDGE_FWD_MONT_DECODED_TAC expand pth (asl,w)
in
(fun g ->
  try
    (MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `a:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "a_" `read (memory :> bytes (x,8 * 6)) s0` THEN
X86_ACCSTEPS_TAC BIGNUM_TOMONT_P384_EXEC [2;3;4;5;6;7;8;9;10;11;12;13;17;20;22;23;24;25;26;27;28;29;30;31;32;33;37;38;39;40;41;42;43;44;45;46;47;48;49;50;51;52;53;54;55;56;57;60;63;65;66;67;68;69;70;71;72;73;74;75;76;80;81;82;83;84;85;86;87;88;89;90;91;92;93;94;95;96;97;98;99;100;103;106;108;109;110;111;112;113;114;115;116;117;118;119;123;124;125;126;127;128;129;130;131;132;133;134;135;136;137;138;139;140;141;142;143;146;149;151;152;153;154;155;156;157;158;159;160;161;162;164;165;166;167;168;169;170;171;174;177;179;180;181;182;183;184;185;186;187;188;189;190;194;197;199;200;201;202;203;204;205;206;207;208;209;210;215;217;219;221;223;225;226;231;232;233;234;235;236] (1--242) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
RULE_ASSUM_TAC(REWRITE_RULE [REAL_BITVAL_NOT; ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
CONV_TAC SYM_CONV THEN CONV_TAC(RAND_CONV BIGNUM_LEXPAND_CONV) THEN
ASM_REWRITE_TAC[] THEN DISCARD_STATE_TAC "s242" THEN
BRIDGE_FWD_MONT_REF_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_384) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_TOMONT_P384_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
