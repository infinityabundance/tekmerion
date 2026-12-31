open Hol_lib;;
open Hol_loader;;
open X25_prelude_x86;;
open X25_defs;;

let bignum_cmul_p521_alt_mc = define_from_elf "bignum_cmul_p521_alt_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p521/bignum_cmul_p521_alt.o";;
let bignum_cmul_p521_alt_tmc = define_trimmed "bignum_cmul_p521_alt_tmc" bignum_cmul_p521_alt_mc;;
let BIGNUM_CMUL_P521_ALT_EXEC = X86_MK_CORE_EXEC_RULE bignum_cmul_p521_alt_tmc;;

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
`!z c x a pc.
        nonoverlapping (word pc,0x11b) (z,8 * 9)
        ==> ensures x86
             (\s. bytes_loaded s (word pc) (BUTLAST bignum_cmul_p521_alt_tmc) /\
                  read RIP s = word(pc + 0x6) /\
                  C_ARGUMENTS [z; c; x] s /\
                  bignum_from_memory (x,9) s = a)
             (\s. read RIP s = word (pc + 0x114) /\
                  (a < p_521
                   ==> bignum_from_memory (z,9) s = (val c * a) MOD p_521))
             (MAYCHANGE [RIP; RSI; RAX; RCX; RDX; R8; R9; R10; R11;
                         RBX; RBP; R12; R13] ,,
              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
              MAYCHANGE [memory :> bignum(z,9)])`;;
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
(* T11.143.1 measurement instrumentation.  Default-off and deterministic:
   enabled only by TEKMERION_BLC_STATS=1 (or directly by a test).  Every
   counter update is gated, so production runs do no extra arithmetic. *)
let blc_stat_enabled =
  ref (try Sys.getenv "TEKMERION_BLC_STATS" = "1" with Not_found -> false)
in
let blc_stat_lp_calls = ref 0
in
let blc_stat_lp_ok = ref 0
in
let blc_stat_lp_fail = ref 0
in
let blc_stat_lp_seconds = ref 0.0
in
let blc_stat_reset () =
  blc_stat_lp_calls := 0; blc_stat_lp_ok := 0;
  blc_stat_lp_fail := 0; blc_stat_lp_seconds := 0.0
in
let blc_stat_add_elapsed t0 =
  if !blc_stat_enabled then
    blc_stat_lp_seconds := !blc_stat_lp_seconds +. (Sys.time () -. t0)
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
    if !blc_stat_enabled then incr blc_stat_lp_calls;
    let lp_t0 = if !blc_stat_enabled then Sys.time () else 0.0 in
    let z =
      try
        let z = match blc_cert_lp_feasible matrix rhs ncols with
          | Some z -> z
          | None -> failwith "BLC_CERT_NOMATCH" in
        if !blc_stat_enabled then incr blc_stat_lp_ok;
        blc_stat_add_elapsed lp_t0;
        z
      with e ->
        if !blc_stat_enabled then incr blc_stat_lp_fail;
        blc_stat_add_elapsed lp_t0;
        raise e in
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
        if cuts = [] then failwith "BLC_CERT_NOMATCH";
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
(* bridge_cmul.ml -- generic constant-multiply-mod full-reduction close.     *)
(*                                                                           *)
(* Goal shape (after the decoded instruction simulation):                    *)
(*                                                                           *)
(*   (val c * a) MOD p = bignum_of_wordlist [w_0; ...; w_{n-1}]               *)
(*                                                                           *)
(* with an explicit full-reduction guard `a < p' and an odd modulus p        *)
(* supplied by the caller's definition theorem.  Nothing here names a task   *)
(* id, a register, or a modulus literal:                                     *)
(*                                                                           *)
(*   * the limb count n is read from the goal's bignum list;                 *)
(*   * the modulus and its numeral come from the supplied definition theorem;*)
(*   * the guard is found structurally as `a < p' and is required (a        *)
(*     product-below-modulus `a < 2^k' witness is refused);                  *)
(*   * the product `val c * a' is linearised through the decoded digit       *)
(*     relation and the decoded product rows, so it becomes an integer      *)
(*     linear form over the machine words;                                   *)
(*   * the decoded machine equations are turned into a finite-range bound /  *)
(*     contradiction closure plus an exact integer linear certificate; the   *)
(*     quotient Q is extracted from the divisible residual and the residue   *)
(*     is closed by a generic remainder-uniqueness lemma.                    *)
(* ========================================================================= *)

let CMUL_B64_NUM = prove
 (`2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV)
in
let CMUL_PULL_FACTOR = prove
 (`!c k x:num. c * (k * x) = k * (c * x)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[MULT_AC])
in
let CMUL_VAL_LE = prove
 (`!x:int64. val x <= 18446744073709551615`,
  GEN_TAC THEN MP_TAC (ISPEC `x:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[CMUL_B64_NUM] THEN ARITH_TAC)
in
let CMUL_PROD_LE = prove
 (`!(x:int64) (y:int64).
     val x * val y <= 18446744073709551615 * 18446744073709551615`,
  REPEAT GEN_TAC THEN MATCH_MP_TAC LE_MULT2 THEN REWRITE_TAC[CMUL_VAL_LE])
in
let CMUL_B_LT_CANCEL = prove
 (`!(n:num) (p:num).
     18446744073709551616 * n < 18446744073709551616 * p
     ==> n < p`,
  REPEAT GEN_TAC THEN REWRITE_TAC[LT_MULT_LCANCEL] THEN
  DISCH_THEN(CONJUNCTS_THEN2 (K ALL_TAC) ACCEPT_TAC))
in
let CMUL_PROD_HI_BOUND = prove
 (`!(x:int64) (y:int64) (h:int64) (l:int64).
     18446744073709551616 * val h + val l = val x * val y
     ==> val h <= 18446744073709551614`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= val(x:int64) * val(y:int64)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[LE_ADD]; ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= 18446744073709551615 * 18446744073709551615` ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `val(x:int64) * val(y:int64)` THEN
     CONJ_TAC THENL [ ASM_MESON_TAC[];
                      MATCH_ACCEPT_TAC (ISPECL [`x:int64`;`y:int64`] CMUL_PROD_LE) ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) < 18446744073709551616 * 18446744073709551615` ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_TRANS THEN EXISTS_TAC `18446744073709551615 * 18446744073709551615` THEN
     CONJ_TAC THENL [ ASM_MESON_TAC[]; CONV_TAC NUM_REDUCE_CONV ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `val(h:int64) < 18446744073709551615` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMUL_B_LT_CANCEL THEN ASM_MESON_TAC[] ;
     ALL_TAC ] THEN
  ASM_ARITH_TAC)
in
let CMUL_PROD_HI_BOUND_CONST = prove
 (`!(x:int64) (k:num) (h:int64) (l:int64).
      k <= 18446744073709551615
      ==> 18446744073709551616 * val h + val l = val x * k
      ==> val h <= 18446744073709551614`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val(x:int64) <= 18446744073709551615` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:int64` VAL_BOUND_64) THEN
     SUBGOAL_THEN `2 EXP 64 = 18446744073709551616`
       (fun t -> REWRITE_TAC[t]) THENL
      [ CONV_TAC NUM_REDUCE_CONV; ARITH_TAC ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= val(x:int64) * k`
    ASSUME_TAC THENL
   [ ASM_MESON_TAC[LE_ADD]; ALL_TAC ] THEN
  SUBGOAL_THEN `val(x:int64) * k <= 18446744073709551615 * 18446744073709551615`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THEN ASM_REWRITE_TAC[];
     ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= 18446744073709551615 * 18446744073709551615`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `val(x:int64) * k` THEN
     ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) < 18446744073709551616 * 18446744073709551615`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_TRANS THEN
     EXISTS_TAC `18446744073709551615 * 18446744073709551615` THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `val(h:int64) < 18446744073709551615` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_MULT_LCANCEL] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  ASM_ARITH_TAC)
in
let CMR_INT_TO_NUM_LE = prove
 (`!m n:num. m <= n ==> (&m:int) <= (&n:int)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  ACCEPT_TAC (EQ_MP (SYM (ISPECL [`m:num`;`n:num`] INT_OF_NUM_LE))
                    (ASSUME `m <= n`)))
in
let cmul_b64_tm = mk_numeral (Num.power_num (Num.num_of_int 2) (Num.num_of_int 64))
in
let cmr_is_val_term_raw tm =
  match tm with
  | Comb(Const("val",_),_) -> true
  | _ -> false
in
let cmr_addends tm =
  let rec go acc t =
    match t with
    | Comb(Comb(Const("+",_),a),b) -> go (go acc a) b
    | _ -> t :: acc in
  List.rev (go [] tm)
in
let cmr_dest_product_eq th0 =
  let th = REWRITE_RULE[CMUL_B64_NUM] th0 in
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:num` then None else
  let (l,r) = dest_eq t in
  let dest_prod tm =
    match tm with
    | Comb(Comb(Const("*",_),a),b) ->
        (match a,b with
         | Comb(Const("val",_),wa), Comb(Const("val",_),wb) -> Some(wa,Some wb,None,false)
         | Comb(Const("val",_),wa), k when is_numeral k -> Some(wa,None,Some k,false)
         | k, Comb(Const("val",_),wb) when is_numeral k -> Some(wb,None,Some k,true)
         | _ -> None)
    | _ -> None in
  let dest_lin tm =
    let parts = cmr_addends tm in
    if List.length parts <> 2 then None else
    let scaled tm =
      match tm with
      | Comb(Comb(Const("*",_),coef), pv)
        when aconv coef cmul_b64_tm && cmr_is_val_term_raw pv -> Some pv
      | _ -> None in
    let plain tm = if cmr_is_val_term_raw tm then Some tm else None in
    match parts with
    | [a; b] ->
        (match scaled a, plain b with
         | Some hv, Some lv -> Some(hv, lv)
         | _ ->
             (match scaled b, plain a with
              | Some hv, Some lv -> Some(hv, lv)
              | _ -> None))
    | _ -> None in
  let try_one th l r =
    match dest_lin l, dest_prod r with
    | Some(hv,lv), Some(xw,yw,kopt,swapped) -> Some(th,hv,lv,xw,yw,kopt,swapped)
    | _ -> None in
  match try_one th l r with
  | Some x -> Some x
  | None -> try_one (SYM th) r l
in
let cmr_collect_product_bounds bounds_ref : tactic = fun (asl,w) ->
  List.iter (fun (_,th) ->
      match cmr_dest_product_eq th with
      | None -> ()
      | Some(th', hv, lv, xw, yw_opt, k_opt, swapped) ->
          ignore lv; ignore xw;
          (try
             let th_use =
               match yw_opt, k_opt with
               | Some _, None -> th'
               | None, Some _ ->
                   if swapped then
                     CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) th'
                   else th'
               | _ -> failwith "product shape" in
             let hb =
               match yw_opt, k_opt with
               | Some _, None -> MATCH_MP CMUL_PROD_HI_BOUND th_use
               | None, Some k ->
                   let k_ok = prove
                     (mk_binop `(<=):num->num->bool` k
                        `18446744073709551615`,
                      CONV_TAC NUM_REDUCE_CONV) in
                   let hw = rand hv and lw = rand lv in
                   let inst = ISPECL [xw; k; hw; lw] CMUL_PROD_HI_BOUND_CONST in
                   MP (MP inst k_ok) th_use
               | _ -> failwith "product shape" in
             let lhs = lhand (concl hb) and rhs = rand (concl hb) in
             let int_th = MP (ISPECL [lhs; rhs] CMR_INT_TO_NUM_LE) hb in
             let atom = mk_comb(`int_of_num:num->int`, lhs) in
             bounds_ref := (atom, int_th) :: !bounds_ref
           with _ -> ())) asl;
  ALL_TAC (asl,w)
in
(* Proof-producing linear-certificate engine prototype for private real
   forward Montgomery witnesses. *)

let cmr_zero = Num.num_of_int 0
in
let cmr_one = Num.num_of_int 1
in
let cmr_two = Num.num_of_int 2
in
let cmr_pow2 k = Num.power_num cmr_two (Num.num_of_int k)
in
(* Normalise closed num constants inside int_of_num, e.g. &(2 EXP 64). *)
let rec cmr_num_const_conv tm =
  if is_comb tm then begin
    let th1 = cmr_num_const_conv (rator tm) in
    let th2 = cmr_num_const_conv (rand tm) in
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
    ABS v (cmr_num_const_conv b)
  else REFL tm
in
let cmr_norm_th th =
  CONV_RULE cmr_num_const_conv th
in
let CMR_VAL_HI_64 = prove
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
let CMR_TWO64_NUM = prove
 (`2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV)
in
let CMR_NUM_LE_64 = prove
 (`!w:int64. ~(18446744073709551616 <= val w)`,
  GEN_TAC THEN MP_TAC (ISPEC `w:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[CMR_TWO64_NUM] THEN ARITH_TAC)
in
let CMR_NUM_LT_64 = prove
 (`!w:int64. val w < 18446744073709551616`,
  GEN_TAC THEN REWRITE_TAC[SYM CMR_TWO64_NUM; VAL_BOUND_64])
in
let CMR_INT_LE_64 = prove
 (`!w:int64. ~((&18446744073709551616):int <= &(val w))`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LE] THEN
  ACCEPT_TAC (ISPEC `w:int64` CMR_NUM_LE_64))
in
let CMR_INT_LT_64 = prove
 (`!w:int64. ((&(val w)):int < &18446744073709551616)`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (ISPEC `w:int64` CMR_NUM_LT_64))
in
let CMR_BITVAL_INT_EQ_1 = prove
 (`!b:bool. (&(bitval b):int) = &1 ==> b`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (REWRITE_RULE[INT_OF_NUM_EQ] (ASSUME `(&(bitval b):int) = &1`)) THEN
  REWRITE_TAC[BITVAL_EQ_1])
in
let CMR_BITVAL_INT_EQ_0 = prove
 (`!b:bool. (&(bitval b):int) = &0 ==> ~b`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (REWRITE_RULE[INT_OF_NUM_EQ] (ASSUME `(&(bitval b):int) = &0`)) THEN
  REWRITE_TAC[BITVAL_EQ_0])
in
let CMR_BITVAL_OF_TRUE = prove
 (`!b:bool. b ==> (&(bitval b):int) = &1`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[INT_OF_NUM_EQ; BITVAL_EQ_1] THEN ASM_REWRITE_TAC[])
in
let CMR_BITVAL_OF_FALSE = prove
 (`!b:bool. ~b ==> (&(bitval b):int) = &0`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[INT_OF_NUM_EQ; BITVAL_EQ_0] THEN ASM_REWRITE_TAC[])
in
let CMR_NUM_LT1 = prove
 (`!n:num. n < 1 ==> n = 0`,
  ARITH_TAC)
in
let CMR_NUM_POS1 = prove
 (`!n:num. 0 < n /\ n <= 1 ==> n = 1`,
  ARITH_TAC)
in
let CMR_BITVAL_INT_LT1 = prove
 (`!b:bool. (&(bitval b):int) < &1 ==> (&(bitval b):int) = &0`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ASSUME `(&(bitval b):int) < &1`) THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN DISCH_TAC THEN
  SUBGOAL_THEN `bitval b = 0` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMR_NUM_LT1 THEN ACCEPT_TAC (ASSUME `bitval b < 1`);
     ASM_REWRITE_TAC[] ])
in
let CMR_BITVAL_INT_GT0 = prove
 (`!b:bool. &0 < (&(bitval b):int) ==> (&(bitval b):int) = &1`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ASSUME `&0 < (&(bitval b):int)`) THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN DISCH_TAC THEN
  SUBGOAL_THEN `bitval b = 1` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMR_NUM_POS1 THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `0 < bitval b`);
        ACCEPT_TAC (ISPEC `b:bool` BITVAL_BOUND) ];
     ASM_REWRITE_TAC[] ])
in
let CMR_BITVAL_NE0 = prove
 (`!b:bool. ~((&(bitval b)):int = &0) <=> ((&(bitval b)):int = &1)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let CMR_BITVAL_NE1 = prove
 (`!b:bool. ~((&(bitval b)):int = &1) <=> ((&(bitval b)):int = &0)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let CMR_WORD_CMP_RULES =
  [CMR_INT_LE_64; CMR_INT_LT_64; CMR_NUM_LE_64; CMR_NUM_LT_64;
   CMR_BITVAL_NE0; CMR_BITVAL_NE1;
   BITVAL_CLAUSES; EQ_CLAUSES; NOT_CLAUSES]
in
let cmr_int_atom_parts tm =
  match tm with
  | Comb(Const("int_of_num",_), n) -> Some n
  | _ -> None
in
let cmr_val_word tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None
in
let cmr_lf_zero (xs,c) =
  xs = [] && Num.eq_num c cmr_zero
in
let cmr_lf_atoms (xs,_) = List.map fst xs
in
(* ------------------------------------------------------------------------- *)
(* Guarded integer linear close and bounded explicit linear certificate.     *)
(*                                                                           *)
(* The CMUL closure searches hand a depth-limited bundle of decoded          *)
(* equalities, interval bounds and comparison facts to `INT_ARITH_TAC'.  On  *)
(* a large bundle the rational decision procedure allocates without bound    *)
(* (T11.139.17 receipt).  The replacement is structural and generic:         *)
(*   * `cmr_int_arith_guard_limit' is a small assumption-count threshold;    *)
(*     `cmr_guarded_int_arith' refuses general `INT_ARITH_TAC' above it      *)
(*     with a diagnostic and never silently falls back;                     *)
(*   * above the threshold `cmr_linear_cert_prove' solves the rational       *)
(*     Farkas feasibility system over the hypotheses' linear forms with      *)
(*     exact `Num' arithmetic (bounded Phase-I simplex, Bland's rule),       *)
(*     applies bounded Chvatal-Gomory rounding cuts for integer             *)
(*     infeasibility, clears denominators, and replays the certificate with  *)
(*     derived kernel rules only.  No axiom, oracle or unchecked native      *)
(*     computation is used.                                                  *)
(* ------------------------------------------------------------------------- *)

(* BEGIN CMR_CERT_STANDALONE *)

let cmr_eq_scale th k =
  if Num.eq_num k cmr_one then th
  else if Num.eq_num k (Num.minus_num cmr_one) then SYM th
  else if Num.lt_num k cmr_zero then
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit (Num.minus_num k))) (SYM th)
  else
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th
in
let cmr_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2)
in
let cmr_int_arith_guard_limit = 8
in
let cmr_pos_le k = ISPEC (mk_numeral k) INT_POS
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

let cmr_failure_message_limit = 512
in
let cmr_truncate_failure_message s =
  if String.length s <= cmr_failure_message_limit then s
  else
    String.sub s 0 cmr_failure_message_limit ^
      Printf.sprintf "...(truncated %d bytes)"
        (String.length s - cmr_failure_message_limit)
in
let cmr_reclaim_growth_bytes = 32 * 1024 * 1024
in
let cmr_reclaim_count = ref 0
in
let cmr_reclaim_after_failure
    ?(threshold_bytes = cmr_reclaim_growth_bytes) before_live_words =
  let after_live_words = (Gc.quick_stat ()).Gc.live_words in
  let word_bytes = Sys.word_size / 8 in
  if after_live_words > before_live_words &&
     (after_live_words - before_live_words) * word_bytes >= threshold_bytes
  then begin
    incr cmr_reclaim_count;
    Gc.full_major ()
  end
in
let cmr_guarded_int_arith label ths goal =
  let n = List.length ths in
  if n > cmr_int_arith_guard_limit then
    failwith (Printf.sprintf
      "CMR_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d)"
      label n cmr_int_arith_guard_limit)
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try prove(bridge_mk_imps ths goal, INT_ARITH_TAC)
    with Failure s ->
      cmr_reclaim_after_failure before;
      failwith (cmr_truncate_failure_message s)
  end
in
let CMR_NOT_NEG_GE = prove
 (`!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`,
  GEN_TAC THEN INT_ARITH_TAC)
in
(* The single discrete integer step used by Chvatal-Gomory rounding:
   for integer `x` and `y`, `x < y + 1` already gives `x <= y`.  Derived
   from `INT_LT_DISCRETE` and addition cancellation; no new axiom. *)
let CMR_INT_LT_SUC_LE = prove
 (`!x y:int. x < y + &1 ==> x <= y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_LT_DISCRETE; INT_LE_RADD])
in
(* T11.142.1 measurement instrumentation.  Default-off and deterministic:
   enabled only by TEKMERION_CMUL_STATS=1 (or directly by a test).  Every
   counter update is gated, so production runs do no extra arithmetic. *)
let cmr_stat_enabled =
  ref (try Sys.getenv "TEKMERION_CMUL_STATS" = "1" with Not_found -> false)
in
let cmr_stat_q_total = ref 0
in
let cmr_stat_q_prop_proven = ref 0
in
let cmr_stat_q_reduced = ref 0
in
let cmr_stat_q_fallback = ref 0
in
let cmr_stat_q_unsupported = ref 0
in
let cmr_stat_q_prop_inconclusive = ref 0
in
let cmr_stat_q_refused = ref 0
in
let cmr_stat_q_budget = ref 0
in
let cmr_stat_q_eq_splits = ref 0
in
let cmr_stat_q_prem_before_sum = ref 0
in
let cmr_stat_q_prem_before_max = ref 0
in
let cmr_stat_q_prem_reduced_calls = ref 0
in
let cmr_stat_q_prem_reduced_sum = ref 0
in
let cmr_stat_q_prem_reduced_max = ref 0
in
let cmr_stat_q_prem_full_calls = ref 0
in
let cmr_stat_q_prem_full_sum = ref 0
in
let cmr_stat_q_prem_full_max = ref 0
in
let cmr_stat_q_solver_actual_sum = ref 0
in
let cmr_stat_q_solver_actual_max = ref 0
in
let cmr_stat_q_rows_sum = ref 0
in
let cmr_stat_q_extra_sum = ref 0
in
let cmr_stat_q_bounds_sum = ref 0
in
let cmr_stat_q_prop_calls = ref 0
in
let cmr_stat_q_prop_support_sum = ref 0
in
let cmr_stat_q_prop_support_max = ref 0
in
let cmr_stat_q_prop_seconds = ref 0.0
in
let cmr_stat_q_select_seconds = ref 0.0
in
let cmr_stat_q_solver_seconds = ref 0.0
in
let cmr_stat_q_seconds = ref 0.0
in
let cmr_stat_cert_calls = ref 0
in
let cmr_stat_cert_eq = ref 0
in
let cmr_stat_cert_ineq = ref 0
in
let cmr_stat_cert_atoms = ref 0
in
let cmr_stat_cert_rows = ref 0
in
let cmr_stat_cert_cols = ref 0
in
let cmr_stat_lp_calls = ref 0
in
let cmr_stat_lp_rows = ref 0
in
let cmr_stat_lp_cols = ref 0
in
let cmr_stat_lp_seconds = ref 0.0
in
(* T11.148.1 equality-elimination instrumentation (gated by the same
   TEKMERION_CMUL_STATS switch; detailed per-query metrics additionally need
   TEKMERION_CMR_ELIM_STATS=1). *)
let cmr_stat_elim_attempts = ref 0
in
let cmr_stat_elim_ok = ref 0
in
let cmr_stat_elim_inconsistent = ref 0
in
let cmr_stat_elim_fallback = ref 0
in
let cmr_stat_elim_cache_hits = ref 0
in
let cmr_stat_elim_pivots = ref 0
in
let cmr_stat_elim_rank_sum = ref 0
in
let cmr_stat_elim_dependent_sum = ref 0
in
let cmr_stat_elim_fillin_sum = ref 0
in
let cmr_stat_elim_max_coeff_chars = ref 0
in
let cmr_stat_elim_seconds = ref 0.0
in
let cmr_stat_elim_replay_seconds = ref 0.0
in
(* T11.149.1 typed-outcome, reduced-cut, countermodel and premise-cache
   counters (same gating: updated only when CMUL stats are enabled). *)
let cmr_stat_elim_rat_infeasible = ref 0
in
let cmr_stat_elim_full_skipped = ref 0
in
let cmr_stat_elim_inconclusive = ref 0
in
let cmr_stat_elim_prem_cache_hits = ref 0
in
let cmr_stat_elim_prem_cache_misses = ref 0
in
let cmr_stat_elim_diag_work = ref 0
in
let cmr_stat_elim_cm_checked = ref 0
in
let cmr_stat_elim_cm_valid = ref 0
in
let cmr_stat_elim_cm_invalid = ref 0
in
let cmr_stat_elim_cut_reduced = ref 0
in
let cmr_stat_elim_cut_full_fallback = ref 0
in
let cmr_elim_stats_enabled =
  ref (try Sys.getenv "TEKMERION_CMR_ELIM_STATS" = "1"
       with Not_found -> false)
in
let cmr_cert_eq_elim_enabled =
  ref (try
         let v = Sys.getenv "TEKMERION_CMR_EQ_ELIM" in
         not (v = "off" || v = "legacy")
       with Not_found -> true)
in
let cmr_stat_add_max r n =
  if !cmr_stat_enabled && n > !r then r := n
in
let cmr_stat_reset () =
  cmr_stat_q_total := 0; cmr_stat_q_prop_proven := 0;
  cmr_stat_q_reduced := 0; cmr_stat_q_fallback := 0;
  cmr_stat_q_unsupported := 0; cmr_stat_q_prop_inconclusive := 0;
  cmr_stat_q_refused := 0; cmr_stat_q_budget := 0;
  cmr_stat_q_eq_splits := 0; cmr_stat_q_prem_before_sum := 0;
  cmr_stat_q_prem_before_max := 0; cmr_stat_q_prem_reduced_calls := 0;
  cmr_stat_q_prem_reduced_sum := 0; cmr_stat_q_prem_reduced_max := 0;
  cmr_stat_q_prem_full_calls := 0; cmr_stat_q_prem_full_sum := 0;
  cmr_stat_q_prem_full_max := 0; cmr_stat_q_solver_actual_sum := 0;
  cmr_stat_q_solver_actual_max := 0; cmr_stat_q_rows_sum := 0;
  cmr_stat_q_extra_sum := 0; cmr_stat_q_bounds_sum := 0;
  cmr_stat_q_prop_calls := 0; cmr_stat_q_prop_support_sum := 0;
  cmr_stat_q_prop_support_max := 0; cmr_stat_q_prop_seconds := 0.0;
  cmr_stat_q_select_seconds := 0.0; cmr_stat_q_solver_seconds := 0.0;
  cmr_stat_q_seconds := 0.0; cmr_stat_cert_calls := 0;
  cmr_stat_cert_eq := 0; cmr_stat_cert_ineq := 0;
  cmr_stat_cert_atoms := 0; cmr_stat_cert_rows := 0;
  cmr_stat_cert_cols := 0; cmr_stat_lp_calls := 0;
  cmr_stat_lp_rows := 0; cmr_stat_lp_cols := 0;
  cmr_stat_lp_seconds := 0.0;
  cmr_stat_elim_attempts := 0; cmr_stat_elim_ok := 0;
  cmr_stat_elim_inconsistent := 0; cmr_stat_elim_fallback := 0;
  cmr_stat_elim_cache_hits := 0; cmr_stat_elim_pivots := 0;
  cmr_stat_elim_rank_sum := 0; cmr_stat_elim_dependent_sum := 0;
  cmr_stat_elim_fillin_sum := 0; cmr_stat_elim_max_coeff_chars := 0;
  cmr_stat_elim_seconds := 0.0; cmr_stat_elim_replay_seconds := 0.0;
  cmr_stat_elim_rat_infeasible := 0; cmr_stat_elim_full_skipped := 0;
  cmr_stat_elim_inconclusive := 0; cmr_stat_elim_prem_cache_hits := 0;
  cmr_stat_elim_prem_cache_misses := 0; cmr_stat_elim_diag_work := 0;
  cmr_stat_elim_cm_checked := 0; cmr_stat_elim_cm_valid := 0;
  cmr_stat_elim_cm_invalid := 0; cmr_stat_elim_cut_reduced := 0;
  cmr_stat_elim_cut_full_fallback := 0
in
let cmr_stat_emit_summary total_seconds alloc_words =
  if !cmr_stat_enabled then begin
    let word_bytes = Sys.word_size / 8 in
    Printf.eprintf
      "CMR_GD_SUMMARY goal_queries=%d prop_proven=%d reduced_support=%d fallback=%d unsupported=%d prop_inconclusive=%d refused=%d budget=%d equality_splits=%d prem_before_sum=%d prem_before_max=%d prem_reduced_calls=%d prem_reduced_sum=%d prem_reduced_max=%d prem_full_calls=%d prem_full_sum=%d prem_full_max=%d solver_actual_sum=%d solver_actual_max=%d rows_sum=%d extra_sum=%d bounds_sum=%d prop_calls=%d prop_support_sum=%d prop_support_max=%d cert_calls=%d cert_eq=%d cert_ineq=%d cert_atoms=%d cert_rows=%d cert_cols=%d lp_calls=%d lp_rows=%d lp_cols=%d prop_seconds=%.6f select_seconds=%.6f solver_seconds=%.6f q_seconds=%.6f total_seconds=%.6f allocated_bytes=%.0f\n%!"
      !cmr_stat_q_total !cmr_stat_q_prop_proven !cmr_stat_q_reduced
      !cmr_stat_q_fallback !cmr_stat_q_unsupported !cmr_stat_q_prop_inconclusive
      !cmr_stat_q_refused !cmr_stat_q_budget !cmr_stat_q_eq_splits
      !cmr_stat_q_prem_before_sum !cmr_stat_q_prem_before_max
      !cmr_stat_q_prem_reduced_calls !cmr_stat_q_prem_reduced_sum
      !cmr_stat_q_prem_reduced_max !cmr_stat_q_prem_full_calls
      !cmr_stat_q_prem_full_sum !cmr_stat_q_prem_full_max
      !cmr_stat_q_solver_actual_sum !cmr_stat_q_solver_actual_max
      !cmr_stat_q_rows_sum !cmr_stat_q_extra_sum !cmr_stat_q_bounds_sum
      !cmr_stat_q_prop_calls !cmr_stat_q_prop_support_sum
      !cmr_stat_q_prop_support_max !cmr_stat_cert_calls !cmr_stat_cert_eq
      !cmr_stat_cert_ineq !cmr_stat_cert_atoms !cmr_stat_cert_rows
      !cmr_stat_cert_cols !cmr_stat_lp_calls !cmr_stat_lp_rows
      !cmr_stat_lp_cols !cmr_stat_q_prop_seconds !cmr_stat_q_select_seconds
      !cmr_stat_q_solver_seconds !cmr_stat_q_seconds total_seconds
      (alloc_words *. float_of_int word_bytes);
    Printf.eprintf
      "CMR_EQ_ELIM_SUMMARY attempts=%d ok=%d inconsistent=%d fallback=%d cache_hits=%d pivots=%d rank_sum=%d dependent_sum=%d fillin_sum=%d max_coeff_chars=%d elim_seconds=%.6f replay_seconds=%.6f\n%!"
      !cmr_stat_elim_attempts !cmr_stat_elim_ok
      !cmr_stat_elim_inconsistent !cmr_stat_elim_fallback
      !cmr_stat_elim_cache_hits !cmr_stat_elim_pivots
      !cmr_stat_elim_rank_sum !cmr_stat_elim_dependent_sum
      !cmr_stat_elim_fillin_sum !cmr_stat_elim_max_coeff_chars
      !cmr_stat_elim_seconds !cmr_stat_elim_replay_seconds
  end
in
(* Content-addressed memo for closed polynomial identities.  Every entry is
   re-checked to have no hypotheses and exactly the requested conclusion. *)
let cmr_intring_cache_max = 1024
in
let cmr_intring_cache : (int, (term * thm) list) Hashtbl.t = Hashtbl.create 64
in
let cmr_intring_cache_size = ref 0
in
let cmr_intring_cache_reset () =
  Hashtbl.clear cmr_intring_cache;
  cmr_intring_cache_size := 0
in
let cmr_prove_int_ring tm =
  let h = Hashtbl.hash_param 12 128 tm in
  let hit =
    match Hashtbl.find_opt cmr_intring_cache h with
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
        if !cmr_intring_cache_size >= cmr_intring_cache_max then
          cmr_intring_cache_reset ();
        let entries =
          match Hashtbl.find_opt cmr_intring_cache h with
          | Some e -> e | None -> [] in
        Hashtbl.replace cmr_intring_cache h ((tm, th) :: entries);
        incr cmr_intring_cache_size
      end;
      th
in
let cmr_cert_lcm a b =
  if Num.eq_num a cmr_zero || Num.eq_num b cmr_zero then cmr_zero
  else Num.div_num (Num.mult_num a b) (gcd_num a b)
in
(* Exact rational Phase-I simplex for `A z = b, z >= 0', with Bland's rule.   *)
(* Returns the feasible nonnegative solution or `None' (infeasible).        *)
let cmr_cert_lp_feasible matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith "CMR_CERT: simplex matrix/rhs row mismatch";
  if m = 0 then Some (Array.make ncols cmr_zero) else begin
    let total = ncols + m in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) cmr_zero in
      let neg = Num.lt_num rhs.(i) cmr_zero in
      for j = 0 to ncols - 1 do
        let v = matrix.(i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + i) <- cmr_one;
      row.(total) <- if neg then Num.minus_num rhs.(i) else rhs.(i);
      row) in
    let basis = Array.init m (fun i -> ncols + i) in
    let obj = Array.make total cmr_zero in
    for j = 0 to ncols - 1 do
      let s = ref cmr_zero in
      for i = 0 to m - 1 do s := Num.add_num !s tab.(i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let max_iterations = 20000 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        (* Most negative reduced cost, ties to the lowest column index. *)
        let best = ref cmr_zero in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        (* Bland's rule guarantees termination on degenerate tails. *)
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) cmr_zero then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith "CMR_CERT: simplex iteration budget exceeded";
        let e = !enter in
        let leave = ref (-1) and best = ref cmr_zero in
        for i = 0 to m - 1 do
          let c = tab.(i).(e) in
          if Num.lt_num cmr_zero c then begin
            let theta = Num.div_num tab.(i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(i) < basis.(!leave)) then begin
              best := theta; leave := i
            end
          end
        done;
        if !leave < 0 then
          failwith "CMR_CERT: simplex ratio-test failure";
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          if not (Num.eq_num tab.(l).(q) cmr_zero) then
            tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        let nz_all = ref [] and nz_obj = ref [] in
        for q = total downto 0 do
          if not (Num.eq_num tab.(l).(q) cmr_zero) then begin
            nz_all := q :: !nz_all;
            if q < total then nz_obj := q :: !nz_obj
          end
        done;
        let nz_all = !nz_all and nz_obj = !nz_obj in
        for i = 0 to m - 1 do
          if i <> l then begin
            let fac = tab.(i).(e) in
            if not (Num.eq_num fac cmr_zero) then
              List.iter (fun q ->
                  tab.(i).(q) <-
                    Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q)))
                nz_all
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac cmr_zero) then
          List.iter (fun q ->
              obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
            nz_obj;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    (try
       if Sys.getenv "TEKMERION_CMUL_STATS" = "1" then
         Printf.eprintf "CMR_LP event=simplex rows=%d cols=%d pivots=%d\n%!"
           m ncols !iterations
     with Not_found -> ());
    let value = ref cmr_zero in
    for i = 0 to m - 1 do
      if basis.(i) >= ncols then value := Num.add_num !value tab.(i).(total)
    done;
    if not (Num.eq_num !value cmr_zero) then (
      None) else begin
      let z = Array.make ncols cmr_zero in
      for i = 0 to m - 1 do
        if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) cmr_zero then
          failwith "CMR_CERT: negative solution entry"
      done;
      for i = 0 to m - 1 do
        let s = ref cmr_zero in
        for j = 0 to ncols - 1 do
          let a = matrix.(i).(j) in
          if not (Num.eq_num a cmr_zero) && not (Num.eq_num z.(j) cmr_zero) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(i)) then
          failwith "CMR_CERT: simplex primal replay mismatch"
      done;
      Some z
    end
  end
in
(* T11.149.1: typed Phase-I simplex outcome with bounded Farkas dual
   extraction.  `cmr_cert_lp_feasible' above is kept verbatim because the
   differential zero-skip selftest extracts it standalone.  The typed solver
   distinguishes three outcomes (encoded as tagged tuples because HOL Light
   parses the bridge under camlp5r, which rejects standard variant type
   declarations):
     - ("feasible", z, "")     : completed Phase-I, artificial sum zero;
     - ("infeasible", eta, "") : completed Phase-I, positive artificial sum.
       eta is an exact rational Farkas vector over the ORIGINAL rows with
       eta^T A >= 0 and eta^T b < 0 (row sign normalisation undone), replayed
       independently before being returned;
     - ("inconclusive", [||], msg) : iteration budget, ratio-test, structural,
       negative-solution or primal/dual replay failure.  Exhaustion and
       reconstruction mismatches are never classified as infeasibility.
   The certificate-search outcome uses the same tags in a 4-tuple
   (tag, array, total_col, message): "found", "infeasible", "inconclusive". *)
let cmr_lp_out_feasible z = ("feasible", z, "")
in
let cmr_lp_out_infeasible eta = ("infeasible", eta, "")
in
let cmr_lp_out_inconclusive msg = ("inconclusive", [||], msg)
in
let cmr_cert_out_found z tc = ("found", z, tc, "")
in
let cmr_cert_out_infeasible eta = ("infeasible", eta, 0, "")
in
let cmr_cert_out_inconclusive msg = ("inconclusive", [||], 0, msg)
in
let cmr_cert_lp_max_iterations = ref 20000
in
let cmr_cert_lp_typed matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    cmr_lp_out_inconclusive "CMR_CERT: simplex matrix/rhs row mismatch"
  else if m = 0 then
    cmr_lp_out_feasible (Array.make ncols cmr_zero)
  else begin
    let total = ncols + m in
    let sign = Array.make m cmr_one in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) cmr_zero in
      let neg = Num.lt_num rhs.(i) cmr_zero in
      if neg then sign.(i) <- Num.minus_num cmr_one;
      for j = 0 to ncols - 1 do
        let v = matrix.(i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + i) <- cmr_one;
      row.(total) <- if neg then Num.minus_num rhs.(i) else rhs.(i);
      row) in
    let basis = Array.init m (fun i -> ncols + i) in
    let obj = Array.make total cmr_zero in
    for j = 0 to ncols - 1 do
      let s = ref cmr_zero in
      for i = 0 to m - 1 do s := Num.add_num !s tab.(i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let max_iterations = !cmr_cert_lp_max_iterations in
    let stop = ref None in
    let rec loop () =
      if !stop = None then begin
        let enter = ref (-1) in
        if !iterations < 2000 then begin
          let best = ref cmr_zero in
          for j = 0 to total - 1 do
            if Num.lt_num obj.(j) !best then begin
              best := obj.(j); enter := j
            end
          done
        end else begin
          let j = ref 0 in
          while !enter < 0 && !j < total do
            if Num.lt_num obj.(!j) cmr_zero then enter := !j;
            incr j
          done
        end;
        if !enter >= 0 then begin
          incr iterations;
          if !iterations > max_iterations then
            stop := Some "CMR_CERT: simplex iteration budget exceeded"
          else begin
            let e = !enter in
            let leave = ref (-1) and best = ref cmr_zero in
            for i = 0 to m - 1 do
              let c = tab.(i).(e) in
              if Num.lt_num cmr_zero c then begin
                let theta = Num.div_num tab.(i).(total) c in
                if !leave < 0 || Num.lt_num theta !best ||
                   (Num.eq_num theta !best && basis.(i) < basis.(!leave)) then begin
                  best := theta; leave := i
                end
              end
            done;
            if !leave < 0 then
              stop := Some "CMR_CERT: simplex ratio-test failure"
            else begin
              let l = !leave in
              let piv = tab.(l).(e) in
              for q = 0 to total do
                if not (Num.eq_num tab.(l).(q) cmr_zero) then
                  tab.(l).(q) <- Num.div_num tab.(l).(q) piv
              done;
              let nz_all = ref [] and nz_obj = ref [] in
              for q = total downto 0 do
                if not (Num.eq_num tab.(l).(q) cmr_zero) then begin
                  nz_all := q :: !nz_all;
                  if q < total then nz_obj := q :: !nz_obj
                end
              done;
              let nz_all = !nz_all and nz_obj = !nz_obj in
              for i = 0 to m - 1 do
                if i <> l then begin
                  let fac = tab.(i).(e) in
                  if not (Num.eq_num fac cmr_zero) then
                    List.iter (fun q ->
                        tab.(i).(q) <-
                          Num.sub_num tab.(i).(q)
                            (Num.mult_num fac tab.(l).(q)))
                      nz_all
                end
              done;
              let fac = obj.(e) in
              if not (Num.eq_num fac cmr_zero) then
                List.iter (fun q ->
                    obj.(q) <-
                      Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
                  nz_obj;
              basis.(l) <- e;
              loop ()
            end
          end
        end
      end in
    loop ();
    match !stop with
    | Some msg -> cmr_lp_out_inconclusive msg
    | None ->
        let value = ref cmr_zero in
        for i = 0 to m - 1 do
          if basis.(i) >= ncols then
            value := Num.add_num !value tab.(i).(total)
        done;
        if not (Num.eq_num !value cmr_zero) then begin
          let eta = Array.init m (fun i ->
              let y_tilde = Num.sub_num obj.(ncols + i) cmr_one in
              Num.mult_num sign.(i) y_tilde) in
          (* Independent dual replay over the original (un-normalised) data. *)
          let dual_ok = ref true in
          for j = 0 to ncols - 1 do
            let s = ref cmr_zero in
            for i = 0 to m - 1 do
              let a = matrix.(i).(j) in
              if not (Num.eq_num a cmr_zero) &&
                 not (Num.eq_num eta.(i) cmr_zero) then
                s := Num.add_num !s (Num.mult_num eta.(i) a)
            done;
            if Num.lt_num !s cmr_zero then dual_ok := false
          done;
          let eb = ref cmr_zero in
          for i = 0 to m - 1 do
            let b = rhs.(i) in
            if not (Num.eq_num b cmr_zero) &&
               not (Num.eq_num eta.(i) cmr_zero) then
              eb := Num.add_num !eb (Num.mult_num eta.(i) b)
          done;
          if not !dual_ok || Num.le_num cmr_zero !eb then
            cmr_lp_out_inconclusive "CMR_CERT: simplex dual replay mismatch"
          else cmr_lp_out_infeasible eta
        end else begin
          let z = Array.make ncols cmr_zero in
          for i = 0 to m - 1 do
            if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
          done;
          let bad = ref None in
          for j = 0 to ncols - 1 do
            if !bad = None && Num.lt_num z.(j) cmr_zero then
              bad := Some "CMR_CERT: negative solution entry"
          done;
          for i = 0 to m - 1 do
            if !bad = None then begin
              let s = ref cmr_zero in
              for j = 0 to ncols - 1 do
                let a = matrix.(i).(j) in
                if not (Num.eq_num a cmr_zero) &&
                   not (Num.eq_num z.(j) cmr_zero) then
                  s := Num.add_num !s (Num.mult_num a z.(j))
              done;
              if not (Num.eq_num !s rhs.(i)) then
                bad := Some "CMR_CERT: simplex primal replay mismatch"
            end
          done;
          match !bad with
          | Some msg -> cmr_lp_out_inconclusive msg
          | None -> cmr_lp_out_feasible z
        end
  end
in
let cmr_cert_lf_le tm =
  match tm with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb -> Some(bridge_lf_add fb (bridge_lf_neg fa))
       | _ -> None)
  | _ -> None
in
let cmr_cert_lf_lt tm =
  match tm with
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb ->
           Some(bridge_lf_add (bridge_lf_add fb (bridge_lf_neg fa))
                              ([], Num.minus_num cmr_one))
       | _ -> None)
  | _ -> None
in
let cmr_cert_lf_eq tm =
  if is_eq tm && type_of (lhand tm) = `:int` then
    match bridge_lf_of_term (lhand tm), bridge_lf_of_term (rand tm) with
    | Some fl, Some fr -> Some(bridge_lf_add fl (bridge_lf_neg fr))
    | _ -> None
  else None
in
let cmr_cg_node_form (f,_,_,_) = f
in
let cmr_cg_node_thunk (_,t,_,_) = t
in
let cmr_cg_node_parents (_,_,p,_) = p
in
let cmr_cg_node_div (_,_,_,d) = d
in
let cmr_cert_form_eq (xs,c) (ys,d) =
  Num.eq_num c d &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t ys)) xs &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t xs)) ys
in
(* T11.148.1: provenance-carrying equality elimination for the rational
   certificate search.  Every equality form E_j (= l - r) is kept as an exact
   linear form; the echelon basis rows carry exact rational coefficients over
   the original equality forms.  Reducing a form f produces fhat and a
   coefficient array T such that `f = fhat - sum_j T_j * E_j' (equivalently
   `fhat = f + sum_j T_j * E_j'), and the reduced LP certificate is expanded
   back to an ordinary certificate over the original constraints before the
   existing exact replay and kernel proof construction.  Nothing here is
   trusted: the reconstructed certificate is replayed against the original
   hypotheses and checked by the kernel.  Pivot choice prefers unit
   coefficients, then smaller absolute coefficients, then atoms occurring in
   fewer equality rows (deterministic, equality-only, so bases are reusable). *)

let cmr_cert_num_chars k =
  String.length (Num.string_of_num (Num.abs_num k))
in
let cmr_cert_form_nnz f = List.length (fst f)
in
let cmr_cert_form_max_chars f =
  List.fold_left (fun m (_,k) -> max m (cmr_cert_num_chars k))
    (cmr_cert_num_chars (snd f)) (fst f)
in
let cmr_cert_reduce_with_prov f prov basis =
  List.fold_left (fun (f,p) (piv,bf,pbf) ->
      let coeff = bridge_lf_coeff piv (fst f) in
      if Num.eq_num coeff cmr_zero then (f,p)
      else
        let bpiv = bridge_lf_coeff piv (fst bf) in
        if Num.eq_num bpiv cmr_zero then (f,p)
        else
          let alpha = Num.div_num coeff bpiv in
          let f' = bridge_lf_add f
              (bridge_lf_scale (Num.minus_num alpha) bf) in
          let p' = Array.mapi (fun j x ->
              Num.sub_num x (Num.mult_num alpha pbf.(j))) p in
          (f',p')) (f,prov) basis
in
(* T11.149.1: exact rational dual countermodel extraction and validation.
   `eta' is a Farkas vector over LP rows with eta^T A >= 0, eta^T b < 0.
   For an LP whose rows are atoms followed by the constant row with b = -1,
   eta_last > 0 and `assignment = eta_atoms / eta_last' is an exact rational
   assignment to the atoms satisfying every inequality form (>= 0), every
   equality form (= 0, because both signs are columns) and the negated goal
   form (>= 0), i.e. a rational countermodel.  It is validated independently
   before any use and is never treated as integer/executable non-entailment. *)
let cmr_cert_assign_lookup assign a =
  match List.find_opt (fun (u,_) -> aconv u a) assign with
  | Some(_,v) -> v
  | None -> cmr_zero
in
let cmr_cert_eval_lf assign f =
  let (xs,c) = f in
  List.fold_left (fun acc (a,k) ->
      if Num.eq_num k cmr_zero then acc
      else
        Num.add_num acc
          (Num.mult_num k (cmr_cert_assign_lookup assign a)))
    c xs
in
let cmr_cert_validate_assignment assign eq_forms ineq_forms n_form =
  List.for_all (fun f ->
      Num.eq_num (cmr_cert_eval_lf assign f) cmr_zero) eq_forms &&
  List.for_all (fun f ->
      Num.le_num cmr_zero (cmr_cert_eval_lf assign f)) ineq_forms &&
  Num.le_num cmr_zero (cmr_cert_eval_lf assign n_form)
in
let cmr_cert_validate_reduced_assignment assign forms_arr goal_form =
  Array.fold_left (fun ok f ->
      ok && Num.le_num cmr_zero (cmr_cert_eval_lf assign f))
    true forms_arr &&
  Num.le_num cmr_zero (cmr_cert_eval_lf assign goal_form)
in
let cmr_cert_dual_assignment atoms_arr eta =
  let m_atoms = Array.length atoms_arr in
  if Array.length eta <> m_atoms + 1 then None
  else begin
    let t = eta.(m_atoms) in
    if Num.le_num t cmr_zero then None
    else
      Some (List.init m_atoms (fun i ->
          (atoms_arr.(i), Num.div_num eta.(i) t)))
  end
in
(* Lift a reduced-space assignment through the triangular equality basis
   (`x = x0 + N y'): basis rows are processed in reverse, each normalised
   pivot coefficient is 1, so the pivot is the unique remaining unknown. *)
let cmr_cert_lift_assignment basis red_assign =
  List.fold_left (fun assign (piv, bf, _) ->
      let (xs, c) = bf in
      let s = ref c in
      List.iter (fun (a,k) ->
          if not (aconv a piv) && not (Num.eq_num k cmr_zero) then
            s := Num.add_num !s
                (Num.mult_num k (cmr_cert_assign_lookup assign a))) xs;
      (piv, Num.minus_num !s) :: assign)
    red_assign (List.rev basis)
in
let cmr_cert_note_countermodel_validation ok =
  if !cmr_stat_enabled then begin
    incr cmr_stat_elim_cm_checked;
    if ok then incr cmr_stat_elim_cm_valid
    else incr cmr_stat_elim_cm_invalid
  end
in
let cmr_cert_eq_basis_cache_max = 64
in
let cmr_cert_eq_basis_cache_size = ref 0
in
let cmr_cert_eq_basis_cache :
    (int, (term list * int * (term * ((term * Num.num) list * Num.num) * Num.num array) list * int * int) list) Hashtbl.t =
  Hashtbl.create 16
in
let rec cmr_cert_term_list_aconv xs ys =
  match xs, ys with
  | [], [] -> true
  | x :: xs', y :: ys' -> aconv x y && cmr_cert_term_list_aconv xs' ys'
  | _ -> false
in
let cmr_cert_build_eq_basis eq_forms =
  let n = Array.length eq_forms in
  let all_atoms = setify (List.concat (List.map (fun f -> cmr_lf_atoms f)
      (Array.to_list eq_forms))) in
  let occ = List.map (fun a ->
      let c = Array.fold_left (fun acc f ->
          if Num.eq_num (bridge_lf_coeff a (fst f)) cmr_zero then acc
          else acc + 1) 0 eq_forms in
      (a, c)) all_atoms in
  let occ_count a =
    try snd (List.find (fun (u,_) -> aconv u a) occ) with Not_found -> 0 in
  let pick_pivot f =
    let atoms = List.filter (fun (_,k) ->
        not (Num.eq_num k cmr_zero)) (fst f) in
    let rec best cur = function
      | [] -> cur
      | (a,k) :: rest ->
          let uk = Num.eq_num (Num.abs_num k) cmr_one in
          let ak = Num.abs_num k in
          let oc = occ_count a in
          let better = match cur with
            | None -> true
            | Some(_,_,uk0,ak0,oc0) ->
                if uk <> uk0 then uk
                else if not (Num.eq_num ak ak0) then Num.lt_num ak ak0
                else if oc <> oc0 then oc < oc0
                else false in
          best (if better then Some(a,k,uk,ak,oc) else cur) rest in
    match best None atoms with
    | None -> None
    | Some(a,k,_,_,_) -> Some(a,k) in
  let basis = ref [] in
  let rank = ref 0 and dependent = ref 0 and inconsistent = ref false in
  for i = 0 to n - 1 do
    if not !inconsistent then begin
      let prov0 = Array.make n cmr_zero in
      prov0.(i) <- cmr_one;
      let (f,p) = cmr_cert_reduce_with_prov eq_forms.(i) prov0 !basis in
      match pick_pivot f with
      | None ->
          if Num.eq_num (snd f) cmr_zero then incr dependent
          else inconsistent := true
      | Some(a,coeff) ->
          let inv = Num.div_num cmr_one coeff in
          let bf = bridge_lf_scale inv f in
          let pbf = Array.map (fun x -> Num.mult_num inv x) p in
          basis := !basis @ [(a,bf,pbf)];
          incr rank
    end
  done;
  ((if !inconsistent then 1 else 0), !basis, !rank, !dependent)
in
(* T11.149.1: bounded cache of reduced inequality premises and their
   provenance arrays, keyed by the ordered equality and inequality term lists
   with `aconv' collision verification.  Repeated queries under the same
   unchanged context (only the negated goal changes) reuse the transformed
   premises instead of re-reducing every inequality. *)
let cmr_cert_red_prem_cache_max = 32
in
let cmr_cert_red_prem_cache_size = ref 0
in
let cmr_cert_red_prem_cache :
    (int, (term list * term list * (((term * Num.num) list * Num.num) * Num.num array) array) list) Hashtbl.t =
  Hashtbl.create 8
in
let cmr_cert_eq_basis_cache_clear () =
  Hashtbl.clear cmr_cert_eq_basis_cache;
  cmr_cert_eq_basis_cache_size := 0;
  Hashtbl.clear cmr_cert_red_prem_cache;
  cmr_cert_red_prem_cache_size := 0
in
let cmr_cert_get_eq_basis eq_terms eq_forms =
  let h = Hashtbl.hash_param 12 128 eq_terms in
  let bucket =
    match Hashtbl.find_opt cmr_cert_eq_basis_cache h with
    | Some l -> l | None -> [] in
  match List.find_opt (fun (ts,_,_,_,_) ->
      cmr_cert_term_list_aconv ts eq_terms) bucket with
  | Some(_, status, basis, rank, dependent) ->
      (status, basis, rank, dependent, true)
  | None ->
      let (status, basis, rank, dependent) =
        cmr_cert_build_eq_basis eq_forms in
      let bucket' =
        if !cmr_cert_eq_basis_cache_size >= cmr_cert_eq_basis_cache_max then begin
          Hashtbl.clear cmr_cert_eq_basis_cache;
          cmr_cert_eq_basis_cache_size := 0;
          []
        end else bucket in
      Hashtbl.replace cmr_cert_eq_basis_cache h
        ((eq_terms, status, basis, rank, dependent) :: bucket');
      incr cmr_cert_eq_basis_cache_size;
      (status, basis, rank, dependent, false)
in
let cmr_cert_get_red_prem eq_terms ineq_terms eq_forms ineq_forms basis =
  let n_eq = Array.length eq_forms in
  let h = Hashtbl.hash_param 12 128 (eq_terms, ineq_terms) in
  let bucket =
    match Hashtbl.find_opt cmr_cert_red_prem_cache h with
    | Some l -> l | None -> [] in
  match List.find_opt (fun (et,it,_) ->
      cmr_cert_term_list_aconv et eq_terms &&
      cmr_cert_term_list_aconv it ineq_terms) bucket with
  | Some(_,_,red) -> (red, true)
  | None ->
      let red = Array.map (fun f ->
          let p0 = Array.make n_eq cmr_zero in
          cmr_cert_reduce_with_prov f p0 basis) ineq_forms in
      let bucket' =
        if !cmr_cert_red_prem_cache_size >= cmr_cert_red_prem_cache_max then begin
          Hashtbl.clear cmr_cert_red_prem_cache;
          cmr_cert_red_prem_cache_size := 0;
          []
        end else bucket in
      Hashtbl.replace cmr_cert_red_prem_cache h
        ((eq_terms, ineq_terms, red) :: bucket');
      incr cmr_cert_red_prem_cache_size;
      (red, false)
in
let cmr_cert_nonneg hyps_terms g_tm =
  let zero_tm = bridge_int_lit cmr_zero in
  let one_tm = bridge_int_lit cmr_one in
  let sub_tm = `(-):int->int->int` in
  let le_zero_tm = mk_comb(`(<=):int->int->bool`, zero_tm) in
  let eqs = ref [] and ineqs = ref [] in
  List.iteri (fun idx tm ->
      match tm with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
          (match cmr_cert_lf_le tm with
           | Some f -> ineqs := (idx, tm, 0, a, b, f) :: !ineqs
           | None -> ())
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
          (match cmr_cert_lf_lt tm with
           | Some f -> ineqs := (idx, tm, 1, a, b, f) :: !ineqs
           | None -> ())
      | _ when is_eq tm && type_of (lhand tm) = `:int` ->
          (match cmr_cert_lf_eq tm with
           | Some f -> eqs := (idx, tm, f) :: !eqs
           | None -> ())
      | _ -> ()) hyps_terms;
  let eqs = List.rev !eqs and ineqs = List.rev !ineqs in
  let g_form = match bridge_lf_of_term g_tm with
    | Some f -> f
    | None -> failwith "CMR_CERT: goal is not linear" in
  let n_form =
    bridge_lf_add (bridge_lf_scale (Num.minus_num cmr_one) g_form)
                  ([], Num.minus_num cmr_one) in
  let n_tm =
    mk_binop sub_tm (mk_comb(bridge_int_neg_tm, g_tm)) one_tm in
  let atoms =
    setify (List.concat (List.map cmr_lf_atoms
      (g_form :: List.map (fun (_,_,f) -> f) eqs
              @ List.map (fun (_,_,_,_,_,f) -> f) ineqs))) in
  let n_eq = List.length eqs and n_ineq = List.length ineqs in
  let eq_arr = Array.of_list eqs and ineq_arr = Array.of_list ineqs in
  let atoms_arr = Array.of_list atoms in
  let m_atoms = Array.length atoms_arr in
  if !cmr_stat_enabled then begin
    incr cmr_stat_cert_calls;
    cmr_stat_cert_eq := !cmr_stat_cert_eq + n_eq;
    cmr_stat_cert_ineq := !cmr_stat_cert_ineq + n_ineq;
    cmr_stat_cert_atoms := !cmr_stat_cert_atoms + m_atoms;
    cmr_stat_cert_rows := !cmr_stat_cert_rows + (m_atoms + 1);
    cmr_stat_cert_cols := !cmr_stat_cert_cols + (2 * n_eq + n_ineq + 1)
  end;
  let base_forms = Array.map (fun (_,_,_,_,_,f) -> f) ineq_arr in
  let nonneg_ineq_th kind tm a b =
    if kind = 0 then
      EQ_MP (SYM (ISPECL [b; a] INT_SUB_LE)) (ASSUME tm)
    else
      let a1 = mk_binop bridge_int_add_tm a one_tm in
      let th1 = EQ_MP (ISPECL [a; b] INT_LT_DISCRETE) (ASSUME tm) in
      EQ_MP (SYM (ISPECL [b; a1] INT_SUB_LE)) th1 in
  let solve_lp ineq_forms_arr =
    let n_all_ineq = Array.length ineq_forms_arr in
    let total_col = 2 * n_eq + n_all_ineq in
    let ncols = total_col + 1 in
    let m = m_atoms + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols cmr_zero) in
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
      if r < m_atoms then cmr_zero else Num.minus_num cmr_one) in
    if !cmr_stat_enabled then begin
      incr cmr_stat_lp_calls;
      cmr_stat_lp_rows := !cmr_stat_lp_rows + m;
      cmr_stat_lp_cols := !cmr_stat_lp_cols + ncols
    end;
    let lp_t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
    let lp_elapsed () =
      if !cmr_stat_enabled then
        cmr_stat_lp_seconds := !cmr_stat_lp_seconds +. (Sys.time () -. lp_t0) in
    let res =
      try cmr_cert_lp_typed matrix rhs ncols
      with e -> lp_elapsed (); raise e in
    lp_elapsed ();
    match res with
    | ("feasible", z, _) -> cmr_cert_out_found z total_col
    | ("infeasible", eta, _) ->
        (* Independently validate the full-space rational countermodel. *)
        let cm_ok =
          match cmr_cert_dual_assignment atoms_arr eta with
          | None -> false
          | Some assign ->
              cmr_cert_validate_assignment assign
                (Array.to_list (Array.map (fun (_,_,f) -> f) eq_arr))
                (Array.to_list ineq_forms_arr) n_form in
        cmr_cert_note_countermodel_validation cm_ok;
        cmr_cert_out_infeasible eta
    | (_, _, msg) -> cmr_cert_out_inconclusive msg in
  (* Reduced rational LP for the equality-eliminated system: no equality
     columns, only the inequality multipliers and the negated-goal multiplier. *)
  let solve_reduced forms_arr goal_form =
    let n_all_ineq = Array.length forms_arr in
    let total_col = n_all_ineq in
    let ncols = total_col + 1 in
    let atoms_red = setify (List.concat (List.map cmr_lf_atoms
        (Array.to_list forms_arr @ [goal_form]))) in
    let atoms_red_arr = Array.of_list atoms_red in
    let m_atoms_red = Array.length atoms_red_arr in
    let m = m_atoms_red + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols cmr_zero) in
    for r = 0 to m - 1 do
      let row = matrix.(r) in
      let coeff f =
        if r < m_atoms_red then bridge_lf_coeff atoms_red_arr.(r) (fst f)
        else snd f in
      for j = 0 to n_all_ineq - 1 do
        row.(j) <- coeff forms_arr.(j)
      done;
      row.(total_col) <- coeff goal_form
    done;
    let rhs = Array.init m (fun r ->
        if r < m_atoms_red then cmr_zero else Num.minus_num cmr_one) in
    if !cmr_stat_enabled then begin
      incr cmr_stat_lp_calls;
      cmr_stat_lp_rows := !cmr_stat_lp_rows + m;
      cmr_stat_lp_cols := !cmr_stat_lp_cols + ncols
    end;
    let lp_t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
    let lp_elapsed () =
      if !cmr_stat_enabled then
        cmr_stat_lp_seconds := !cmr_stat_lp_seconds +. (Sys.time () -. lp_t0) in
    let res =
      try cmr_cert_lp_typed matrix rhs ncols
      with e -> lp_elapsed (); raise e in
    lp_elapsed ();
    match res with
    | ("feasible", z, _) -> cmr_cert_out_found z total_col
    | ("infeasible", eta, _) -> cmr_cert_out_infeasible eta
    | (_, _, msg) -> cmr_cert_out_inconclusive msg in
  let cut_forms = ref [] in
  let proof_of_node_opt = ref (None : (int -> thm) option) in
  let base_count_ref = ref 0 in
  let elim_report = ref None in
  let replay_seconds_ref = ref 0.0 in
  let eq_forms_arr = Array.map (fun (_,_,f) -> f) eq_arr in
  let ineq_forms_only = Array.map (fun (_,_,_,_,_,f) -> f) ineq_arr in
  let elim_info = ref None in
  let eq_terms = List.map (fun (_,tm,_) -> tm) eqs in
  let ineq_terms = List.map (fun (_,tm,_,_,_,_) -> tm) ineqs in
  let elim_attempt () =
    let diag_on = !cmr_elim_stats_enabled in
    let t_start = if diag_on then Sys.time () else 0.0 in
    let rows_before = ref 0 and cols_before = ref 0 in
    let orig_eq_nnz = ref 0 and orig_red_nnz = ref 0 in
    let coeff_before = ref 0 in
    (* T11.149.1: every diagnostic quantity (form sizes, fill-in,
       provenance nonzeros, coefficient string lengths) is computed ONLY
       when detailed elimination stats are enabled, not merely printed then. *)
    if diag_on then begin
      incr cmr_stat_elim_diag_work;
      orig_eq_nnz := Array.fold_left (fun s f -> s + cmr_cert_form_nnz f)
          0 eq_forms_arr;
      orig_red_nnz :=
        Array.fold_left (fun s f -> s + cmr_cert_form_nnz f)
          0 ineq_forms_only + cmr_cert_form_nnz n_form;
      coeff_before := (
        let m0 = cmr_cert_form_max_chars n_form in
        let m0 = Array.fold_left (fun m f -> max m (cmr_cert_form_max_chars f)) m0 eq_forms_arr in
        Array.fold_left (fun m f -> max m (cmr_cert_form_max_chars f)) m0 ineq_forms_only);
      rows_before := m_atoms + 1;
      cols_before := 2 * n_eq + n_ineq + 1
    end;
    let set_report status rank dependent cache_hit rows_after cols_after
        fill prov_nnz coeff_after elim_sec red_sec =
      if !cmr_elim_stats_enabled then
        elim_report := Some(status, n_eq, rank, dependent, cache_hit,
          !rows_before, rows_after, !cols_before, cols_after, fill, prov_nnz,
          !coeff_before, coeff_after, elim_sec, red_sec) in
    if !cmr_stat_enabled then incr cmr_stat_elim_attempts;
    let (status, basis, rank, dependent, cache_hit) =
      cmr_cert_get_eq_basis eq_terms eq_forms_arr in
    if cache_hit && !cmr_stat_enabled then incr cmr_stat_elim_cache_hits;
    if status <> 0 then begin
      let t = if diag_on then Sys.time () -. t_start else 0.0 in
      if !cmr_stat_enabled then begin
        incr cmr_stat_elim_inconsistent;
        cmr_stat_elim_seconds := !cmr_stat_elim_seconds +. t;
        cmr_stat_elim_rank_sum := !cmr_stat_elim_rank_sum + rank;
        cmr_stat_elim_dependent_sum := !cmr_stat_elim_dependent_sum + dependent
      end;
      set_report "inconsistent" rank dependent cache_hit
        !rows_before (n_ineq + 1) 0 0 !coeff_before t 0.0;
      cmr_cert_out_inconclusive "inconsistent equality basis"
    end else begin
      let (red_ineq, prem_hit) =
        cmr_cert_get_red_prem eq_terms ineq_terms
          eq_forms_arr ineq_forms_only basis in
      if !cmr_stat_enabled then begin
        if prem_hit then incr cmr_stat_elim_prem_cache_hits
        else incr cmr_stat_elim_prem_cache_misses
      end;
      let (nhat, nprov) =
        cmr_cert_reduce_with_prov n_form (Array.make n_eq cmr_zero) basis in
      let red_forms = Array.map fst red_ineq in
      elim_info := Some (basis, red_ineq, nprov);
      let rows_after = ref 0 and cols_after = ref 0 and fill = ref 0 in
      let prov_nnz = ref 0 and coeff_after = ref 0 in
      if diag_on then begin
        incr cmr_stat_elim_diag_work;
        let atoms_after = setify (List.concat (List.map cmr_lf_atoms
            (Array.to_list red_forms @ [nhat]))) in
        rows_after := List.length atoms_after + 1;
        cols_after := n_ineq + 1;
        let basis_nnz = List.fold_left (fun s (_,bf,_) ->
            s + cmr_cert_form_nnz bf) 0 basis in
        let red_nnz = Array.fold_left (fun s f ->
            s + cmr_cert_form_nnz f) (cmr_cert_form_nnz nhat) red_forms in
        fill := max 0 (basis_nnz + red_nnz - !orig_eq_nnz - !orig_red_nnz);
        prov_nnz :=
          Array.fold_left (fun s (_,p) ->
              Array.fold_left (fun s x ->
                  if Num.eq_num x cmr_zero then s else s + 1) s p)
            0 red_ineq +
          Array.fold_left (fun s x ->
              if Num.eq_num x cmr_zero then s else s + 1) 0 nprov;
        coeff_after := max (cmr_cert_form_max_chars nhat)
            (Array.fold_left (fun m f -> max m (cmr_cert_form_max_chars f))
               0 red_forms);
        List.iter (fun (_,bf,p) ->
            coeff_after := max !coeff_after (cmr_cert_form_max_chars bf);
            Array.iter (fun x ->
                coeff_after := max !coeff_after (cmr_cert_num_chars x)) p) basis
      end;
      let t_red = if diag_on then Sys.time () else 0.0 in
      let solve_res =
        try solve_reduced red_forms nhat
        with Failure s -> cmr_cert_out_inconclusive s in
      let t_after_solve = if diag_on then Sys.time () else 0.0 in
      let record_metrics success = begin
        let elim_sec = if diag_on then t_red -. t_start else 0.0 in
        let red_sec = if diag_on then t_after_solve -. t_red else 0.0 in
        if !cmr_stat_enabled then begin
          if success then incr cmr_stat_elim_ok;
          cmr_stat_elim_seconds := !cmr_stat_elim_seconds +. elim_sec;
          cmr_stat_elim_rank_sum := !cmr_stat_elim_rank_sum + rank;
          cmr_stat_elim_pivots := !cmr_stat_elim_pivots + rank;
          cmr_stat_elim_dependent_sum := !cmr_stat_elim_dependent_sum + dependent;
          if diag_on then begin
            cmr_stat_elim_fillin_sum := !cmr_stat_elim_fillin_sum + !fill;
            cmr_stat_elim_max_coeff_chars :=
              max !cmr_stat_elim_max_coeff_chars !coeff_after
          end
        end;
        (elim_sec, red_sec)
      end in
      match solve_res with
      | ("infeasible", eta_red, _, _) ->
          if !cmr_stat_enabled then incr cmr_stat_elim_rat_infeasible;
          let atoms_red = setify (List.concat (List.map cmr_lf_atoms
              (Array.to_list red_forms @ [nhat]))) in
          let atoms_red_arr = Array.of_list atoms_red in
          let cm_ok =
            match cmr_cert_dual_assignment atoms_red_arr eta_red with
            | None -> false
            | Some red_assign ->
                cmr_cert_validate_reduced_assignment
                  red_assign red_forms nhat &&
                (let full = cmr_cert_lift_assignment basis red_assign in
                 cmr_cert_validate_assignment full
                   (Array.to_list eq_forms_arr)
                   (Array.to_list ineq_forms_only) n_form) in
          cmr_cert_note_countermodel_validation cm_ok;
          let (elim_sec, red_sec) = record_metrics false in
          set_report "reduced_infeasible" rank dependent cache_hit
            !rows_after !cols_after !fill !prov_nnz !coeff_after
            elim_sec red_sec;
          cmr_cert_out_infeasible eta_red
      | ("inconclusive", _, _, msg) ->
          if !cmr_stat_enabled then incr cmr_stat_elim_inconclusive;
          let (elim_sec, red_sec) = record_metrics false in
          set_report "inconclusive_fallback" rank dependent cache_hit
            !rows_after !cols_after !fill !prov_nnz !coeff_after
            elim_sec red_sec;
          cmr_cert_out_inconclusive msg
      | (_, zred, total_red, _) ->
          let mu j = zred.(j) in
          let nu = zred.(total_red) in
          let lambda = Array.make n_eq cmr_zero in
          for j = 0 to n_ineq - 1 do
            let m = mu j in
            if not (Num.eq_num m cmr_zero) then begin
              let (_,p) = red_ineq.(j) in
              for k = 0 to n_eq - 1 do
                lambda.(k) <- Num.add_num lambda.(k)
                    (Num.mult_num m p.(k))
              done
            end
          done;
          if not (Num.eq_num nu cmr_zero) then
            for k = 0 to n_eq - 1 do
              lambda.(k) <- Num.add_num lambda.(k)
                  (Num.mult_num nu nprov.(k))
            done;
          let comb = ref ([], cmr_zero) in
          for i = 0 to n_eq - 1 do
            comb := bridge_lf_add !comb
                (bridge_lf_scale lambda.(i) eq_forms_arr.(i))
          done;
          for j = 0 to n_ineq - 1 do
            comb := bridge_lf_add !comb
                (bridge_lf_scale (mu j) ineq_forms_only.(j))
          done;
          comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
          let replay_ok =
            fst !comb = [] &&
            Num.eq_num (snd !comb) (Num.minus_num cmr_one) in
          let nonneg_ok =
            (let ok = ref true in
             for j = 0 to n_ineq - 1 do
               if Num.lt_num (mu j) cmr_zero then ok := false
             done;
             if Num.lt_num nu cmr_zero then ok := false;
             !ok) in
          if not replay_ok || not nonneg_ok then begin
            let (elim_sec, red_sec) = record_metrics false in
            set_report
              (if not replay_ok then "mismatch_fallback"
               else "negative_multiplier_fallback")
              rank dependent cache_hit !rows_after !cols_after !fill !prov_nnz
              !coeff_after elim_sec red_sec;
            cmr_cert_out_inconclusive
              (if not replay_ok then "reduced certificate replay mismatch"
               else "negative reduced multiplier")
          end else begin
            let total_col_orig = 2 * n_eq + n_ineq in
            let z = Array.make (total_col_orig + 1) cmr_zero in
            for j = 0 to n_ineq - 1 do
              z.(2 * n_eq + j) <- mu j
            done;
            z.(total_col_orig) <- nu;
            for i = 0 to n_eq - 1 do
              let l = lambda.(i) in
              if Num.lt_num l cmr_zero then
                z.(n_eq + i) <- Num.minus_num l
              else z.(i) <- l
            done;
            let (elim_sec, red_sec) = record_metrics true in
            set_report "success" rank dependent cache_hit !rows_after !cols_after
              !fill !prov_nnz !coeff_after elim_sec red_sec;
            cmr_cert_out_found z total_col_orig
          end
    end in
  let elim_attempted = ref false in
  let elim_succeeded = ref false in
  let base_from_elim_rat = ref false in
  let full_base_outcome () =
    match (try Some (solve_lp base_forms) with Failure _ -> None) with
    | Some ("inconclusive", _, _, msg) -> failwith msg
    | Some r -> r
    | None -> failwith "CMR_CERT: full rational solve failed" in
  let z_and_col =
    let elim_res =
      if n_eq > 0 && !cmr_cert_eq_elim_enabled then begin
        elim_attempted := true;
        (try Some (elim_attempt ())
         with Failure s -> Some (cmr_cert_out_inconclusive s))
      end else None in
    let base_outcome =
      match elim_res with
      | Some (("found", _, _, _) as r) ->
          elim_succeeded := true; r
      | Some (("infeasible", _, _, _) as r) ->
          base_from_elim_rat := true; r
      | Some (("inconclusive", _, _, _)) | None -> full_base_outcome () in
    (if !elim_attempted && not !elim_succeeded && !cmr_stat_enabled then
       incr cmr_stat_elim_fallback);
    match base_outcome with
    | ("found", z, total_col, _) -> Some (z, total_col)
    | ("infeasible", _, _, _) ->
        if !base_from_elim_rat && !cmr_stat_enabled then
          incr cmr_stat_elim_full_skipped;
        None
    | (_, _, _, msg) -> failwith msg in
  let (z, total_col) =
    match z_and_col with
    | Some res -> res
    | None ->
        let dummy_node = (([], cmr_zero), None, [], cmr_one) in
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
            nodes.(i) <- (form, Some thunk, [], cmr_one)) source_list;
        let node_count = ref base_count in
        let form_tbl : (int, ((term * Num.num) list * Num.num) list) Hashtbl.t =
          Hashtbl.create 256 in
        let form_hash f = Hashtbl.hash_param 8 64 f in
        let form_exists f =
          match Hashtbl.find_opt form_tbl (form_hash f) with
          | None -> false
          | Some entries ->
              List.exists (fun f0 -> cmr_cert_form_eq f0 f) entries in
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
            let forms = List.map (fun i -> cmr_cg_node_form nodes.(i)) ids in
            let comb = ref ([], cmr_zero) in
            List.iter2 (fun form w ->
                comb := bridge_lf_add !comb (bridge_lf_scale w form))
              forms weights;
            let (xs,c) = !comb in
            if List.for_all (fun (_,k) -> Num.is_integer_num k) xs &&
               Num.is_integer_num c then begin
              let g = List.fold_left (fun acc (_,k) ->
                  let ak = Num.abs_num k in
                  if Num.eq_num ak cmr_zero then acc
                  else if Num.eq_num acc cmr_zero then ak
                  else gcd_num acc ak) cmr_zero xs in
              if Num.gt_num g cmr_one then begin
                let q = Num.floor_num (Num.div_num c g) in
                let rem = Num.sub_num c (Num.mult_num g q) in
                if not (Num.eq_num rem cmr_zero) &&
                   Num.le_num cmr_zero rem && Num.lt_num rem g then begin
                  let xs' = List.map (fun (a,k) ->
                      let kq = Num.div_num k g in
                      if not (Num.is_integer_num kq) then
                        failwith "CMR_CERT: non-integral CG coefficient";
                      (a, kq)) xs in
                  let parents = List.filter (fun (_,w) ->
                      not (Num.eq_num w cmr_zero))
                      (List.combine ids weights) in
                  ignore (add_cut_node (xs', q) parents g)
                end
              end
            end
          end in
        for i = 0 to base_count - 1 do
          try_add_cut [i] [cmr_one]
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
              let fi = cmr_cg_node_form nodes.(!i)
              and fj = cmr_cg_node_form nodes.(!j) in
              let share = List.exists (fun (a,_) ->
                  List.exists (fun (b,_) -> aconv a b) (fst fj)) (fst fi) in
              if share then begin
                incr pairs_checked;
                try_add_cut [!i; !j] [cmr_one; cmr_one]
              end;
              incr j
            done;
            incr i
          done
        done;
        let cuts_rev = ref [] in
        for i = base_count to !node_count - 1 do
          cuts_rev := cmr_cg_node_form nodes.(i) :: !cuts_rev
        done;
        let cuts = List.rev !cuts_rev in
        cut_forms := cuts;
        if cuts = [] then failwith "CMR_CERT_NOMATCH";
        let cut_arr = Array.of_list cuts in
        let all_forms = Array.append base_forms cut_arr in
        let full_cut_solve () =
          match solve_lp all_forms with
          | ("found", z, tc, _) -> (z, tc)
          | ("infeasible", _, _, _) -> failwith "CMR_CERT_NOMATCH"
          | (_, _, _, msg) -> failwith msg in
        (* T11.149.1: reduce each integer cut's rational certificate-search
           representation through the same equality basis with provenance
           `Chat_k = C_k + sum_j S_kj E_j', solve the reduced LP, reconstruct
           the original equality multipliers and verify the exact original
           replay before handing the certificate to the existing kernel proof
           construction.  Cuts keep their original integer semantics: no
           integer rounding is applied to rationally transformed forms. *)
        let reduced_cut_opt =
          match !elim_info with
          | None -> None
          | Some (basis, red_ineq, nprov) ->
              let n_cut = Array.length cut_arr in
              let red_cuts = Array.map (fun f ->
                  let p0 = Array.make n_eq cmr_zero in
                  cmr_cert_reduce_with_prov f p0 basis) cut_arr in
              let red_ineq_forms = Array.map fst red_ineq in
              let red_cut_forms = Array.map fst red_cuts in
              let combined = Array.append red_ineq_forms red_cut_forms in
              let (nhat, _) =
                cmr_cert_reduce_with_prov n_form
                  (Array.make n_eq cmr_zero) basis in
              match solve_reduced combined nhat with
              | ("infeasible", eta_red, _, _) ->
                  let atoms_red = setify (List.concat (List.map cmr_lf_atoms
                      (Array.to_list combined @ [nhat]))) in
                  let atoms_red_arr = Array.of_list atoms_red in
                  let cm_ok =
                    match cmr_cert_dual_assignment atoms_red_arr eta_red with
                    | None -> false
                    | Some red_assign ->
                        cmr_cert_validate_reduced_assignment
                          red_assign combined nhat &&
                        (let full = cmr_cert_lift_assignment basis red_assign in
                         cmr_cert_validate_assignment full
                           (Array.to_list eq_forms_arr)
                           (Array.to_list
                              (Array.append ineq_forms_only cut_arr))
                           n_form) in
                  cmr_cert_note_countermodel_validation cm_ok;
                  failwith "CMR_CERT_NOMATCH"
              | ("inconclusive", _, _, _) ->
                  if !cmr_stat_enabled then
                    incr cmr_stat_elim_cut_full_fallback;
                  Some (full_cut_solve ())
              | (_, zred, total_red, _) ->
                  let mu j = zred.(j) in
                  let gamma k = zred.(n_ineq + k) in
                  let nu = zred.(total_red) in
                  let lambda = Array.make n_eq cmr_zero in
                  for j = 0 to n_ineq - 1 do
                    let m = mu j in
                    if not (Num.eq_num m cmr_zero) then begin
                      let (_,p) = red_ineq.(j) in
                      for k = 0 to n_eq - 1 do
                        lambda.(k) <- Num.add_num lambda.(k)
                            (Num.mult_num m p.(k))
                      done
                    end
                  done;
                  for k = 0 to n_cut - 1 do
                    let g = gamma k in
                    if not (Num.eq_num g cmr_zero) then begin
                      let (_,p) = red_cuts.(k) in
                      for j = 0 to n_eq - 1 do
                        lambda.(j) <- Num.add_num lambda.(j)
                            (Num.mult_num g p.(j))
                      done
                    end
                  done;
                  if not (Num.eq_num nu cmr_zero) then
                    for k = 0 to n_eq - 1 do
                      lambda.(k) <- Num.add_num lambda.(k)
                          (Num.mult_num nu nprov.(k))
                    done;
                  let comb = ref ([], cmr_zero) in
                  for i = 0 to n_eq - 1 do
                    comb := bridge_lf_add !comb
                        (bridge_lf_scale lambda.(i) eq_forms_arr.(i))
                  done;
                  for j = 0 to n_ineq - 1 do
                    comb := bridge_lf_add !comb
                        (bridge_lf_scale (mu j) ineq_forms_only.(j))
                  done;
                  for k = 0 to n_cut - 1 do
                    comb := bridge_lf_add !comb
                        (bridge_lf_scale (gamma k) cut_arr.(k))
                  done;
                  comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
                  let replay_ok =
                    fst !comb = [] &&
                    Num.eq_num (snd !comb) (Num.minus_num cmr_one) in
                  let nonneg_ok =
                    (let ok = ref true in
                     for j = 0 to n_ineq - 1 do
                       if Num.lt_num (mu j) cmr_zero then ok := false
                     done;
                     for k = 0 to n_cut - 1 do
                       if Num.lt_num (gamma k) cmr_zero then ok := false
                     done;
                     if Num.lt_num nu cmr_zero then ok := false;
                     !ok) in
                  if not replay_ok || not nonneg_ok then begin
                    if !cmr_stat_enabled then
                      incr cmr_stat_elim_cut_full_fallback;
                    Some (full_cut_solve ())
                  end else begin
                    let total_col_orig = 2 * n_eq + n_ineq + n_cut in
                    let z = Array.make (total_col_orig + 1) cmr_zero in
                    for j = 0 to n_ineq - 1 do
                      z.(2 * n_eq + j) <- mu j
                    done;
                    for k = 0 to n_cut - 1 do
                      z.(2 * n_eq + n_ineq + k) <- gamma k
                    done;
                    z.(total_col_orig) <- nu;
                    for i = 0 to n_eq - 1 do
                      let l = lambda.(i) in
                      if Num.lt_num l cmr_zero then
                        z.(n_eq + i) <- Num.minus_num l
                      else z.(i) <- l
                    done;
                    if !cmr_stat_enabled then
                      incr cmr_stat_elim_cut_reduced;
                    Some (z, total_col_orig)
                  end in
        let res =
          match reduced_cut_opt with
          | Some r -> r
          | None -> full_cut_solve () in
        let proof_cache = ref [] in
        let rec proof_of_node idx =
          try List.assoc idx !proof_cache with Not_found ->
            let node = nodes.(idx) in
            let th =
              match cmr_cg_node_thunk node with
              | Some f -> f ()
              | None ->
                  let parents = cmr_cg_node_parents node in
                  let pieces = List.map (fun (pi,w) ->
                      let hp = proof_of_node pi in
                      let p = rand (concl hp) in
                      if Num.eq_num w cmr_one then (hp, p)
                      else
                        let hs = MP (ISPECL [bridge_int_lit w; p] INT_LE_MUL)
                                   (CONJ (cmr_pos_le w) hp) in
                        (hs, rand (concl hs))) parents in
                  let (h_sum,s_tm) = match pieces with
                    | [] -> failwith "CMR_CERT: empty CG proof step"
                    | (h0,p0)::rest ->
                        List.fold_left (fun (h,p) (h2,p2) ->
                            let h' = MP (ISPECL [p; p2] INT_LE_ADD)
                                       (CONJ h h2) in
                            (h', rand (concl h'))) (h0,p0) rest in
                  let f_raw = List.fold_left (fun acc (pi,w) ->
                      bridge_lf_add acc
                        (bridge_lf_scale w (cmr_cg_node_form nodes.(pi))))
                      ([], cmr_zero) parents in
                  let f_raw_tm = bridge_lf_term f_raw in
                  let h_norm =
                    if aconv s_tm f_raw_tm then h_sum
                    else
                      let heq = prove(mk_eq(s_tm, f_raw_tm),
                                      CONV_TAC INT_RING) in
                      EQ_MP (AP_TERM le_zero_tm heq) h_sum in
                  let g = cmr_cg_node_div node in
                  if Num.eq_num g cmr_one then h_norm
                  else begin
                    let q_cut = snd (cmr_cg_node_form node) in
                    let r = Num.sub_num (snd f_raw)
                        (Num.mult_num g q_cut) in
                    let target_tm = bridge_lf_term (cmr_cg_node_form node) in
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
                    MP (ISPECL [zero_tm; target_tm] CMR_INT_LT_SUC_LE)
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
  let replay_t0 =
    if !cmr_elim_stats_enabled && !elim_report <> None then Sys.time ()
    else 0.0 in
  let comb = ref ([], cmr_zero) in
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
     not (Num.eq_num (snd !comb) (Num.minus_num cmr_one)) then
    failwith "CMR_CERT: rational certificate replay mismatch";
  let replay_dt =
    if !cmr_elim_stats_enabled && !elim_report <> None
    then Sys.time () -. replay_t0 else 0.0 in
  replay_seconds_ref := replay_dt;
  if !cmr_stat_enabled && replay_dt > 0.0 then
    cmr_stat_elim_replay_seconds :=
      !cmr_stat_elim_replay_seconds +. replay_dt;
  let den_acc = ref cmr_one in
  let add_den q =
    den_acc := cmr_cert_lcm !den_acc
      (Num.abs_num (snd (numdom q))) in
  for i = 0 to n_eq - 1 do add_den (lam i) done;
  for j = 0 to n_ineq - 1 do add_den (mu j) done;
  for k = 0 to n_cut - 1 do add_den (mu_cut k) done;
  add_den nu;
  let D = !den_acc in
  if not (Num.is_integer_num D) || Num.le_num D cmr_zero then
    failwith "CMR_CERT: invalid cleared denominator";
  let int_w q =
    let w = Num.mult_num q D in
    if not (Num.is_integer_num w) then
      failwith "CMR_CERT: non-integral cleared weight";
    w in
  (* Equality combination `EL = ER'. *)
  let eq_pieces = List.filter_map (fun i ->
      let (_,tm,_) = eq_arr.(i) in
      let w = int_w (lam i) in
      if Num.eq_num w cmr_zero then None
      else Some(cmr_eq_scale (ASSUME tm) w)) (List.init n_eq (fun i -> i)) in
  let eq_combo_opt =
    match eq_pieces with
    | [] -> None
    | p0 :: ps -> Some(List.fold_left cmr_eq_add p0 ps) in
  (* Inequality combination `0 <= I_sum'. *)
  let le_pieces = ref [] in
  for j = 0 to n_ineq - 1 do
    let (_,tm,kind,a,b,_) = ineq_arr.(j) in
    let m = int_w (mu j) in
    if Num.lt_num m cmr_zero then
      failwith "CMR_CERT: negative inequality multiplier";
    if not (Num.eq_num m cmr_zero) then begin
      let h0 = nonneg_ineq_th kind tm a b in
      let p = rand (concl h0) in
      if Num.eq_num m cmr_one then le_pieces := (h0, p) :: !le_pieces
      else begin
        let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                   (CONJ (cmr_pos_le m) h0) in
        le_pieces := (hs, rand (concl hs)) :: !le_pieces
      end
    end
  done;
  (match !proof_of_node_opt with
   | None -> ()
   | Some proof_of_node ->
       for k = 0 to n_cut - 1 do
         let m = int_w (mu_cut k) in
         if Num.lt_num m cmr_zero then
           failwith "CMR_CERT: negative cut multiplier";
         if not (Num.eq_num m cmr_zero) then begin
           let th_cut = proof_of_node (!base_count_ref + k) in
           let p = rand (concl th_cut) in
           if Num.eq_num m cmr_one then
             le_pieces := (th_cut, p) :: !le_pieces
           else begin
             let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                        (CONJ (cmr_pos_le m) th_cut) in
             le_pieces := (hs, rand (concl hs)) :: !le_pieces
           end
         end
       done);
  let nu_w = int_w nu in
  if Num.lt_num nu_w cmr_zero then
    failwith "CMR_CERT: negative goal-negation multiplier";
  if not (Num.eq_num nu_w cmr_zero) then begin
    let ptm = BRIDGE_INT_LE zero_tm n_tm in
    let h0 = ASSUME ptm in
    if Num.eq_num nu_w cmr_one then le_pieces := (h0, n_tm) :: !le_pieces
    else begin
      let hs = MP (ISPECL [bridge_int_lit nu_w; n_tm] INT_LE_MUL)
                 (CONJ (cmr_pos_le nu_w) h0) in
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
        cmr_prove_int_ring (mk_eq(i_sum_tm, minus_D_tm))
    | Some eq_combo ->
        let el = lhand (concl eq_combo)
        and er = rand (concl eq_combo) in
        let eq_delta = mk_binop sub_tm el er in
        let h_eq0 = EQ_MP (SYM (ISPECL [el; er] INT_SUB_0)) eq_combo in
        let h_add_zero =
          TRANS (MK_COMB(AP_TERM bridge_int_add_tm h_eq0, REFL i_sum_tm))
                (ISPEC i_sum_tm INT_ADD_LID) in
        let h_id =
          cmr_prove_int_ring (mk_eq(mk_binop bridge_int_add_tm eq_delta i_sum_tm,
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
  let h_goal = EQ_MP (SPEC g_tm CMR_NOT_NEG_GE) h_not_neg in
  (if !cmr_elim_stats_enabled then
     match !elim_report with
     | None -> ()
     | Some(status, eqn, rank, dependent, cache_hit, rows_before,
            rows_after, cols_before, cols_after, fill, prov_nnz,
            coeff_before, coeff_after, elim_sec, red_sec) ->
         Printf.eprintf
           "CMR_ELIM eqs=%d status=%s rank=%d dependent=%d pivots=%d cache_hit=%d rows_before=%d rows_after=%d cols_before=%d cols_after=%d fill_in=%d prov_nnz=%d coeff_chars_before=%d coeff_chars_after=%d elim_seconds=%.6f reduced_solve_seconds=%.6f replay_seconds=%.6f\n%!"
           eqn status rank dependent rank (if cache_hit then 1 else 0)
           rows_before rows_after cols_before cols_after fill prov_nnz
           coeff_before coeff_after elim_sec red_sec !replay_seconds_ref);
  h_goal
in
let cmr_linear_cert_prove ths goal =
  let hyps_terms = List.map concl ths in
  let goff = `(-):int->int->int` in
  let finish h_goal =
    let th = itlist (fun tm t -> DISCH tm t) hyps_terms h_goal in
    let expected = bridge_mk_imps ths goal in
    if not (aconv (concl th) expected) then
      failwith "CMR_CERT: conclusion mismatch";
    if hyp th <> [] then
      failwith "CMR_CERT: certificate left hypotheses";
    th in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      let g_tm = mk_binop goff b a in
      let h_raw = cmr_cert_nonneg hyps_terms g_tm in
      finish (EQ_MP (ISPECL [b; a] INT_SUB_LE) h_raw)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      let a1 = mk_binop bridge_int_add_tm a (bridge_int_lit cmr_one) in
      let g_tm = mk_binop goff b a1 in
      let h_raw = cmr_cert_nonneg hyps_terms g_tm in
      let h_le = EQ_MP (ISPECL [b; a1] INT_SUB_LE) h_raw in
      finish (EQ_MP (SYM (ISPECL [a; b] INT_LT_DISCRETE)) h_le)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      let l = lhand goal and r = rand goal in
      let h_lr = EQ_MP (ISPECL [r; l] INT_SUB_LE)
                   (cmr_cert_nonneg hyps_terms (mk_binop goff r l)) in
      let h_rl = EQ_MP (ISPECL [l; r] INT_SUB_LE)
                   (cmr_cert_nonneg hyps_terms (mk_binop goff l r)) in
      let h_eq = EQ_MP (ISPECL [l; r] INT_LE_ANTISYM) (CONJ h_lr h_rl) in
      finish h_eq
  | _ when aconv goal `F` ->
      let h = cmr_cert_nonneg hyps_terms
          (bridge_int_lit (Num.minus_num cmr_one)) in
      let p_ground = concl h in
      finish (EQ_MP (INT_LE_CONV p_ground) h)
  | _ -> failwith "CMR_CERT: unsupported goal shape"
in
(* The guarded implication close used by the CMUL closure searches.  Above the
   threshold only the bounded explicit linear certificate is attempted; there
   is no fallback to general `INT_ARITH_TAC' over a large hypothesis bundle. *)
let cmr_prove_imps label ths goal =
  let n = List.length ths in
  if n <= cmr_int_arith_guard_limit then
    cmr_guarded_int_arith label ths goal
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try cmr_linear_cert_prove ths goal
    with Failure s ->
      cmr_reclaim_after_failure before;
      let msg =
        if s = "CMR_CERT_NOMATCH" then
          Printf.sprintf
            "CMR_CERT_NOMATCH: no explicit linear certificate for %s (%d assumptions)"
            label n
        else
          Printf.sprintf
            "CMR_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d): %s"
            label n cmr_int_arith_guard_limit s in
      failwith (cmr_truncate_failure_message msg)
  end
in
(* END CMR_CERT_STANDALONE *)
(* BEGIN CMR_QUOT_STANDALONE *)
(* Generic word-operation linearisation, product-bound and quotient-error
   certificate helpers for the constant-multiply-mod close.  Nothing here
   names a task, register, atom or modulus literal: every rule is driven by
   the term structure, word widths and the supplied modulus. *)

let cmr_q_pow2 k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k)
in
(* Opt-in diagnostic logging (TEKMERION_CMR_DEBUG=1).  Default off; only
   prints terms, candidates and failed obligations, never affects proofs. *)
let cmr_dbg_enabled =
  (try Sys.getenv "TEKMERION_CMR_DEBUG" = "1" with Not_found -> false)
in
let cmr_dbg_msg s =
  if cmr_dbg_enabled then begin
    prerr_string ("CMR_DBG " ^ s ^ "\n"); flush stderr
  end
in
(* Certified quotient-strategy range envelopes.  The strategies prove these
   bounds explicitly; the descriptors are kept for diagnostics and tests so
   the intended envelope is never inferred from absent failure messages. *)
let cmr_q_strategy_names = ["none"; "add"; "sub"; "either"]
in
(* T11.148.1: default-on envelope ordering.  Simpler correction envelopes
   (`none` = [0,p), then `add`/`sub` = width 2p, then `either` = [-p,2p))
   are tried across all quotient candidates before broader envelopes.  Setting
   TEKMERION_CMR_ORDER=legacy restores the old per-candidate
   add -> none -> sub -> either policy for controlled comparison. *)
let cmr_q_order_legacy =
  ref (try Sys.getenv "TEKMERION_CMR_ORDER" = "legacy"
       with Not_found -> false)
in
let cmr_q_order_name () =
  if !cmr_q_order_legacy then "legacy" else "envelope"
in
(* Deterministic scheduling helpers (T11.148.1).  The envelope order is a list
   of strategy passes, each applied across every candidate before the next
   pass; the legacy order is the old per-candidate
   add -> none -> sub -> either sequence. *)
let cmr_q_envelope_pass_order = ["none"; "add"; "sub"; "either"]
in
let cmr_q_legacy_strategy_order = ["add"; "none"; "sub"; "either"]
in
let cmr_q_strategy_envelope_rank name =
  match name with
  | "none" -> 0
  | "add" | "sub" -> 1
  | "either" -> 2
  | _ -> failwith ("cmr_q_strategy_envelope_rank: unknown strategy " ^ name)
in
let cmr_q_envelope_plan n =
  List.concat (List.map (fun strat ->
      List.map (fun idx -> (idx, strat))
        (List.init n (fun i -> i))) cmr_q_envelope_pass_order)
in
let cmr_q_legacy_plan n =
  List.concat (List.map (fun idx ->
      List.map (fun strat -> (idx, strat))
        cmr_q_legacy_strategy_order) (List.init n (fun i -> i)))
in
(* Per-candidate bound caches are allocated once for the whole search and
   looked up by candidate index, so they persist across envelope passes. *)
let cmr_q_make_cand_caches n = Array.init n (fun _ -> ref [])
in
let cmr_q_cand_cache caches idx = caches.(idx)
in
let cmr_q_strategy_name name = name
in
let cmr_q_strategy_envelope pnum name =
  match name with
  | "none" -> (cmr_zero, pnum)
  | "add" -> (Num.minus_num pnum, pnum)
  | "sub" -> (cmr_zero, Num.mult_num (Num.num_of_int 2) pnum)
  | "either" ->
      (Num.minus_num pnum, Num.mult_num (Num.num_of_int 2) pnum)
  | _ -> failwith ("cmr_q_strategy_envelope: unknown strategy " ^ name)
in
(* Bounded bound-obligation memoisation for the sequential quotient strategies.
   Every strategy in the same unchanged context (identical rows, extra facts and
   bound table) proves a lower and an upper bound on its residual; several of
   those obligations are syntactically identical across strategies.  The cache
   is keyed by the goal term and records proved theorems and failed attempts.
   An entry is (Some th, "") for a proved bound and (None, reason) for a failed
   attempt.  The cache never invents a proof and never changes a successful
   theorem. *)
let cmr_q_bound_memo_find cache goal =
  let rec go = function
    | [] -> None
    | (g, e) :: rest -> if aconv g goal then Some e else go rest in
  go !cache
in
let cmr_q_bound_memo_store cache goal entry =
  cache := (goal, entry) :: !cache
in
let cmr_q_bound_memo_prove cache goal prove_fn =
  match cmr_q_bound_memo_find cache goal with
  | Some((Some th, _) as e) -> (e, true)
  | Some((None, _) as e) -> (e, true)
  | None ->
      (try
         let th = prove_fn () in
         let e = (Some th, "") in
         cmr_q_bound_memo_store cache goal e;
         (e, false)
       with Failure s ->
         let e = (None, s) in
         cmr_q_bound_memo_store cache goal e;
         (e, false))
in
(* Explicit success-path logging helpers (gated by TEKMERION_CMR_DEBUG=1).
   Keeping the formatting in named helpers makes the success instrumentation
   directly testable without inferring success from absent failure lines. *)
let cmr_q_dbg_quot_success idx cand_name name last_branch branches reasons elapsed_s =
  if cmr_dbg_enabled then
    cmr_dbg_msg (Printf.sprintf
      "QUOT_SUCCESS idx=%d atom=%s candidate=%s strategy=%s branch=%s branches=%s reason=%s elapsed_s=%.3f"
      idx cand_name cand_name name last_branch branches reasons elapsed_s)
in
let cmr_q_dbg_exact_close residual_string =
  if cmr_dbg_enabled then
    cmr_dbg_msg (Printf.sprintf
      "QUOT_CLOSE candidate=EXACT strategy=exact branch=exact reason=EXACT_MULTIPLE_CLOSE quiet_residual=yes residual=%s"
      residual_string)
in
(* Reduce `val(word n)` for a closed numeral n at the word's own width using
   the library identity `VAL_WORD`.  Self-contained: no bridge-only helper. *)
let cmr_q_val_word_const_conv tm =
  match tm with
  | Comb(Const("val",_), (Comb(Const("word",_), n) as w))
      when frees n = [] ->
      let bits = bridge_word_width (type_of w) in
      let th = SPEC n (INST_TYPE [bridge_finty bits, `:N`] VAL_WORD) in
      (try CONV_RULE (RAND_CONV (DEPTH_CONV DIMINDEX_CONV THENC
                                 NUM_REDUCE_CONV)) th
       with _ -> th)
  | _ -> REFL tm
in
(* Normalise closed num and int constants inside a term, including constants
   under word constructors such as `word (2 EXP 32 - 1)'. *)
let rec cmr_q_norm_conv tm =
  if is_comb tm then begin
    let th1 = cmr_q_norm_conv (rator tm) in
    let th2 = cmr_q_norm_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let t' = rand (concl th) in
    if type_of t' = `:num` && frees t' = [] && not (is_numeral t') then
      (try
         let n1 = try NUM_REDUCE_CONV t' with _ -> REFL t' in
         let nt = rand (concl n1) in
         let n2 = try cmr_q_val_word_const_conv nt with _ -> REFL nt in
         let nt2 = rand (concl n2) in
         let n3 = try NUM_REDUCE_CONV nt2 with _ -> REFL nt2 in
         let nth = TRANS n1 (TRANS n2 n3) in
         if aconv (rand (concl nth)) t' then th else TRANS th nth
       with _ -> th)
    else if type_of t' = `:int` && frees t' = [] then
      (try
         let nth = INT_REDUCE_CONV t' in
         if aconv (rand (concl nth)) t' then th else TRANS th nth
       with _ -> th)
    else th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in ABS v (cmr_q_norm_conv b)
  else REFL tm
in
let cmr_q_norm_th th = CONV_RULE cmr_q_norm_conv th
in
let cmr_q_norm_word_th th =
  cmr_q_norm_th (CONV_RULE (DEPTH_CONV DIMINDEX_CONV) th)
in
let cmr_q_prove_num_side side =
  try prove(side, CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV))
  with _ -> failwith "CMR_Q_WORD_OP: cannot discharge side condition"
in
let cmr_q_imp_inst bits lem args =
  let lem = SPECL args (INST_TYPE [bridge_finty bits, `:N`] lem) in
  if is_imp (concl lem) then
    let (ant,_) = dest_imp (concl lem) in
    MP lem (cmr_q_prove_num_side ant)
  else lem
in
let CMQ_INT_SUB = prove
 (`!(m:num) (n:num). m <= n ==> &(n - m):int = &n - &m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPECL [`m:num`; `n:num`] INT_OF_NUM_SUB) THEN
  ASM_REWRITE_TAC[] THEN DISCH_THEN (fun th -> REWRITE_TAC[SYM th]))
in
let CMQ_LE_TWO_MUL = prove (`!(y:num). 1 <= y ==> 1 <= 2 * y`, ARITH_TAC)
in
let CMQ_ONE_LE_EXP2 = prove
 (`!(k:num). 1 <= 2 EXP k`,
  INDUCT_TAC THEN REWRITE_TAC[EXP; LE_REFL] THEN
  MP_TAC (ISPEC `2 EXP k` CMQ_LE_TWO_MUL) THEN ASM_REWRITE_TAC[])
in
let CMQ_INT_EXP_PRED = prove
 (`!(k:num). &(2 EXP k - 1):int = &(2 EXP k) - &1`,
  GEN_TAC THEN MATCH_ACCEPT_TAC
    (MATCH_MP (SPECL [`1`; `2 EXP k:num`] CMQ_INT_SUB) (SPEC `k:num` CMQ_ONE_LE_EXP2)))
in
let CMQ_INT_EXP_PRED_POW = prove
 (`!(k:num). &(2 EXP k - 1):int = &2 pow k - &1`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_POW; CMQ_INT_EXP_PRED])
in
let CMQ_DIVMOD_EQ = prove
 (`!(m:num) (n:num). n * (m DIV n) + m MOD n = m`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `m DIV n * n + m MOD n = m` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`m:num`; `n:num`] (CONJUNCT1 DIVISION_SIMP)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `n * (m DIV n) = m DIV n * n` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`n:num`; `m DIV n:num`] MULT_SYM) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let CMQ_DIVMOD_MOD = prove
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
let CMQ_VAL_DIVMOD_SUBWORD = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val x):int = &(2 EXP k) * &(val(word_ushr x k)) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_USHR; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[INT_OF_NUM_MUL; INT_OF_NUM_ADD] THEN
  REWRITE_TAC[GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL; INT_OF_NUM_EQ] THEN
  MATCH_ACCEPT_TAC (SYM (ISPECL [`val (x:N word)`; `2 EXP k`] CMQ_DIVMOD_EQ)))
in
let CMQ_WORD_AND_MASK_SUBWORD = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     word_and (word (2 EXP k - 1)) x = word_subword x (0,k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[WORD_EQ_BITS_ALT] THEN X_GEN_TAC `i:num` THEN DISCH_TAC THEN
  ASM_SIMP_TAC[MIN; BIT_WORD_AND; BIT_MASK_WORD; BIT_WORD_SUBWORD;
               ADD_CLAUSES])
in
let CMQ_VAL_MASK_LOW_HALF = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_and (word (2 EXP k - 1)) x)):int =
     &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_and (word (2 EXP (k:num) - 1)) (x:N word) =
                word_subword (x:N word) (0,k)` SUBST1_TAC THENL
   [ MATCH_MP_TAC CMQ_WORD_AND_MASK_SUBWORD THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  REFL_TAC)
in
let CMQ_VAL_MASK_LOW_HALF_SYM = prove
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
  MATCH_MP_TAC CMQ_VAL_MASK_LOW_HALF THEN ASM_REWRITE_TAC[])
in
(* Exact SBB/NOT mask family over an abstract width N.  `sbb r,r`
   materialises `word_neg(word(bitval b))` and a following `not` gives
   `word_not(word_neg(word(bitval b)))`; both are exact integer multiples
   of the all-ones mask.  The double negation is the bitval involute. *)
let CMQ_BITVAL_NOT = prove
 (`!(b:bool). &(bitval(~b)):int = &1 - &(bitval b)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV)
in
let CMQ_VAL_WORD_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_neg(word(bitval b):N word))):int =
     &(2 EXP dimindex(:N) - 1) * &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[GSYM CMQ_INT_EXP_PRED_POW; INT_VAL_WORD_MASK])
in
let CMQ_VAL_WORD_NOT_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_not(word_neg(word(bitval b):N word)))):int =
     &(2 EXP dimindex(:N) - 1) * (&1 - &(bitval b))`,
  GEN_TAC THEN
  REWRITE_TAC[INT_VAL_WORD_NOT; GSYM CMQ_INT_EXP_PRED_POW;
              CMQ_VAL_WORD_NEG_BITVAL] THEN
  CONV_TAC INT_RING)
in
let CMQ_VAL_WORD_NOT_BITVAL = prove
 (`!(b:bool). &(val(word_not(word(bitval b):N word))):int =
     &(2 EXP dimindex(:N) - 1) - &(bitval b)`,
  GEN_TAC THEN
  REWRITE_TAC[INT_VAL_WORD_NOT; VAL_WORD_BITVAL;
              GSYM CMQ_INT_EXP_PRED_POW])
in
let CMQ_VAL_WORD_NEG_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_neg(word_neg(word(bitval b):N word)))):int =
     &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[WORD_NEG_NEG; VAL_WORD_BITVAL])
in
let CMQ_WORD_NOT_NEG_BITVAL = prove
 (`!(b:bool). word_not(word_neg(word(bitval b):N word)) =
     word_neg(word(bitval(~b)))`,
  GEN_TAC THEN MATCH_ACCEPT_TAC (SPEC `b:bool` WORD_NOT_MASK))
in
let CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT = prove
 (`!(b:bool). &(val(word_not(word_neg(word(bitval b):N word)))):int =
     &(2 EXP dimindex(:N) - 1) * &(bitval(~b))`,
  GEN_TAC THEN REWRITE_TAC[WORD_NOT_MASK; CMQ_VAL_WORD_NEG_BITVAL])
in
let CMQ_WORD_NOT_AS_SUB_UINT_MAX = prove
 (`!x:N word. word_not x = word_sub word_UINT_MAX x`,
  GEN_TAC THEN REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NOT; VAL_WORD_SUB_CASES;
                           VAL_WORD_UINT_MAX] THEN
  SUBGOAL_THEN `val (x:N word) <= 2 EXP dimindex(:N) - 1` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:N word` VAL_BOUND) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let CMQ_WORD_NOT_NEG_BITVAL_AS_SUB = prove
 (`!(b:bool).
     word_not(word_neg(word(bitval b):N word)) =
     word_sub (word(2 EXP dimindex(:N) - 1):N word) (word_neg(word(bitval b)))`,
  GEN_TAC THEN
  SUBGOAL_THEN `word(2 EXP dimindex(:N) - 1):N word = word_UINT_MAX`
    (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[word_UINT_MAX] ;
     MATCH_ACCEPT_TAC
       (ISPEC `word_neg(word(bitval b):N word)` CMQ_WORD_NOT_AS_SUB_UINT_MAX) ])
in
(* Exact split/ushr values of the SBB/NOT bitval masks and their
   complements at a split point k <= dimindex(:N).  The split rows connect
   word_subword/word_ushr of a recognised mask word to its base row. *)
let CMQ_WORD_NEG_1_UINT_MAX = prove
 (`word_neg(word 1:N word) = word_UINT_MAX`,
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NEG_1; VAL_WORD_UINT_MAX])
in
let CMQ_EXP_MASK_LT = prove
 (`!k d:num. k <= d ==> 2 EXP k - 1 < 2 EXP d`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `2 EXP k <= 2 EXP d` ASSUME_TAC THENL
   [ REWRITE_TAC[LE_EXP; ARITH_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC)
in
let CMQ_VAL_WORD_BITVAL_SCALE = prove
 (`!(m:num) (b:bool). m < 2 EXP dimindex(:N) ==>
     &(val(word(m * bitval b):N word)):int = &m * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; VAL_WORD_0;
                  INT_MUL_RZERO; INT_MUL_RID] THEN
  ASM_SIMP_TAC[VAL_WORD_EQ])
in
let CMQ_WORD_SUBWORD_NEG_1 = prove
 (`!k. k <= dimindex(:N) ==>
     word_subword (word_neg(word 1:N word)) (0,k):N word =
       word(2 EXP k - 1)`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[CMQ_WORD_NEG_1_UINT_MAX; word_UINT_MAX] THEN
  MP_TAC (MP (SPECL [`word(2 EXP dimindex(:N) - 1):N word`; `k:num`]
                CMQ_WORD_AND_MASK_SUBWORD)
             (ASSUME `k <= dimindex(:N)`)) THEN
  DISCH_THEN (fun th -> REWRITE_TAC[SYM th]) THEN
  REWRITE_TAC[WORD_AND_MASK_WORDS] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[])
in
let CMQ_WORD_USHR_NEG_1 = prove
 (`!k. k <= dimindex(:N) ==>
     word_ushr (word_neg(word 1:N word)) k:N word =
       word(2 EXP (dimindex(:N) - k) - 1)`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[CMQ_WORD_NEG_1_UINT_MAX; word_UINT_MAX] THEN
  MATCH_ACCEPT_TAC (MP (SPECL [`dimindex(:N)`; `k:num`] WORD_USHR_MASK_WORD)
                       (SPEC `dimindex(:N)` LE_REFL)))
in
let CMQ_VAL_WORD_SUBWORD_MASK_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_subword (word_neg(word(bitval b):N word)) (0,k):N word)):int =
       &(2 EXP k - 1) * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_subword (word_neg(word(bitval b):N word)) (0,k):N word =
                word((2 EXP k - 1) * bitval b)` SUBST1_TAC THENL
   [ BOOL_CASES_TAC `b:bool` THEN
     ASM_SIMP_TAC[BITVAL_CLAUSES; WORD_NEG_0; WORD_SUBWORD_0;
                  MULT_CLAUSES; CMQ_WORD_SUBWORD_NEG_1] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (SPECL [`2 EXP k - 1:num`; `b:bool`] CMQ_VAL_WORD_BITVAL_SCALE) THEN
  ACCEPT_TAC (MP (SPECL [`k:num`; `dimindex(:N)`] CMQ_EXP_MASK_LT)
                 (ASSUME `k <= dimindex(:N)`)))
in
let CMQ_VAL_WORD_USHR_MASK_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_ushr (word_neg(word(bitval b):N word)) k)):int =
       &(2 EXP (dimindex(:N) - k) - 1) * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_ushr (word_neg(word(bitval b):N word)) k:N word =
                word((2 EXP (dimindex(:N) - k) - 1) * bitval b)`
    SUBST1_TAC THENL
   [ BOOL_CASES_TAC `b:bool` THEN
     ASM_SIMP_TAC[BITVAL_CLAUSES; WORD_NEG_0; WORD_USHR_0;
                  MULT_CLAUSES; CMQ_WORD_USHR_NEG_1] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (SPECL [`2 EXP (dimindex(:N) - k) - 1:num`; `b:bool`]
                CMQ_VAL_WORD_BITVAL_SCALE) THEN
  SUBGOAL_THEN `dimindex(:N) - k <= dimindex(:N)` ASSUME_TAC THENL
   [ ARITH_TAC ; ALL_TAC ] THEN
  ACCEPT_TAC (MP (SPECL [`dimindex(:N) - k:num`; `dimindex(:N)`]
                  CMQ_EXP_MASK_LT)
                  (ASSUME `dimindex(:N) - k <= dimindex(:N)`)))
in
let CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_subword (word_not(word_neg(word(bitval b):N word)))
                        (0,k):N word)):int =
       &(2 EXP k - 1) * (&1 - &(bitval b))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `&(val(word_subword
                     (word_neg(word(bitval (~b)):N word)) (0,k):N word)):int =
                &(2 EXP k - 1) * &(bitval(~b))` ASSUME_TAC THENL
   [ ACCEPT_TAC (MP (SPECL [`~b:bool`; `k:num`]
                     CMQ_VAL_WORD_SUBWORD_MASK_BITVAL)
                     (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  REWRITE_TAC[WORD_NOT_MASK] THEN
  ASM_REWRITE_TAC[CMQ_BITVAL_NOT] THEN
  CONV_TAC INT_RING)
in
let CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_ushr (word_not(word_neg(word(bitval b):N word))) k)):int =
       &(2 EXP (dimindex(:N) - k) - 1) * (&1 - &(bitval b))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `&(val(word_ushr
                     (word_neg(word(bitval (~b)):N word)) k)):int =
                &(2 EXP (dimindex(:N) - k) - 1) * &(bitval(~b))` ASSUME_TAC THENL
   [ ACCEPT_TAC (MP (SPECL [`~b:bool`; `k:num`]
                     CMQ_VAL_WORD_USHR_MASK_BITVAL)
                     (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  REWRITE_TAC[WORD_NOT_MASK] THEN
  ASM_REWRITE_TAC[CMQ_BITVAL_NOT] THEN
  CONV_TAC INT_RING)
in
let CMQ_VAL_SUBWORD_LT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==> val(word_subword x (0,k):N word) < 2 EXP k`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ACCEPT_TAC (EQ_MP (SYM (SPECL [`val (x:N word)`; `2 EXP k`] MOD_LT_EQ_LT))
    (MP (SPEC `2 EXP k` (ARITH_RULE `!n:num. 1 <= n ==> 0 < n`))
        (SPEC `k:num` CMQ_ONE_LE_EXP2))))
in
let CMQ_INT_LT_LE_PRED = INT_ARITH
 `!(x:int) (y:int). x < y ==> x <= y - &1`
in
let CMQ_VAL_SUBWORD_HI = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_subword x (0,k):N word)):int <= &(2 EXP k) - &1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_SUBWORD_LT)
                 (ASSUME `k <= dimindex(:N)`)))
in
let CMQ_VAL_USHR_HI = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     val(word_ushr x k) < 2 EXP (dimindex(:N) - k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_USHR] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) = 2 EXP k * 2 EXP (dimindex(:N) - k)`
    ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(2 EXP k = 0)` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[RDIV_LT_EQ] THEN
  SUBGOAL_THEN `val (x:N word) < 2 EXP k * 2 EXP (dimindex(:N) - k)`
    ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:N word` VAL_BOUND) THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  FIRST_ASSUM ACCEPT_TAC)
in
let CMQ_VAL_USHR_HI_INT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_ushr x k)):int <= &(2 EXP (dimindex(:N) - k)) - &1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_USHR_HI)
                 (ASSUME `k <= dimindex(:N)`)))
in
let CMQ_VAL_SHL_LOW = prove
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
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[CMQ_DIVMOD_MOD] THEN
  REWRITE_TAC[INT_OF_NUM_MUL] THEN REFL_TAC)
in
let CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN = prove
 (`!(h:N word) (l:N word) k. k <= dimindex(:N) ==>
     &(val(word_subword (word_join h l:(N tybit0)word) (k,dimindex(:N)):N word)):int =
       &(2 EXP (dimindex(:N) - k)) * &(val(word_subword h (0,k):N word)) +
       &(val(word_ushr l k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
    `val(word_subword (word_join (h:N word) (l:N word):(N tybit0)word)
                      (k,dimindex(:N)):N word) =
     2 EXP (dimindex(:N) - k) * val(word_subword (h:N word) (0,k):N word) +
     val(word_ushr (l:N word) k)`
    SUBST1_TAC THENL
   [ MP_TAC (MP (ISPECL [`h:N word`; `l:N word`; `k:num`]
                   VAL_WORD_SUBWORD_JOIN_FULL)
                (ASSUME `k <= dimindex(:N)`)) THEN
     REWRITE_TAC[VAL_WORD_SUBWORD; VAL_WORD_USHR; EXP; DIV_1] THEN
     SUBGOAL_THEN `MIN k (dimindex(:N)) = k` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
     REWRITE_TAC[INT_OF_NUM_ADD; INT_OF_NUM_MUL]])
in
let CMQ_VAL_SUBWORD_JOIN_SPLIT = prove
 (`!(h:N word) (l:N word) k. dimindex(:N) = 2 * k ==>
     &(val(word_subword (word_join h l:(N tybit0)word) (k,dimindex(:N)):N word)):int =
       &(2 EXP k) * &(val(word_subword h (0,k):N word)) +
       &(val(word_ushr l k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `k <= dimindex(:N)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  MP_TAC (MP (SPECL [`h:N word`; `l:N word`; `k:num`]
                    CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN)
               (ASSUME `k <= dimindex(:N)`)) THEN
  SUBGOAL_THEN `dimindex(:N) - k = k` SUBST1_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC)
in
(* High-ones mask `word (2^N - 2^k)` and its `word_not(word(2^k - 1))`
   complement form.  The low `k` bits are free, the high `N - k` bits are
   all ones; OR-ing it into `x` keeps the low `k` bits of `x` and forces
   the high bits. *)
let CMQ_WORD_HIGH_MASK = prove
 (`!k. k <= dimindex(:N) ==>
     word(2 EXP dimindex(:N) - 2 EXP k):N word =
       word_not(word(2 EXP k - 1))`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NOT; VAL_WORD] THEN
  SUBGOAL_THEN `2 EXP k <= 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ REWRITE_TAC[LE_EXP; ARITH_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) - 2 EXP k < 2 EXP dimindex(:N)`
    ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP k - 1 < 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_LT] THEN
  MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC)
in
let CMQ_VAL_WORD_HIGH_MASK = prove
 (`!k. k <= dimindex(:N) ==>
     &(val(word_not(word(2 EXP k - 1):N word))):int =
       &(2 EXP dimindex(:N) - 2 EXP k)`,
  GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_not(word(2 EXP k - 1):N word):N word =
                word(2 EXP dimindex(:N) - 2 EXP k)` SUBST1_TAC THENL
   [ ACCEPT_TAC (SYM (MP (SPEC `k:num` CMQ_WORD_HIGH_MASK)
                          (ASSUME `k <= dimindex(:N)`))) ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD] THEN
  SUBGOAL_THEN `1 <= 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ ACCEPT_TAC (SPEC `dimindex(:N)` CMQ_ONE_LE_EXP2) ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) - 2 EXP k < 2 EXP dimindex(:N)`
    ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_LT])
in
let CMQ_VAL_WORD_OR_HIGH_MASK = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or x (word(2 EXP dimindex(:N) - 2 EXP k):N word))):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word(2 EXP dimindex(:N) - 2 EXP k):N word =
                word_not(word(2 EXP k - 1))` SUBST1_TAC THENL
   [ MATCH_MP_TAC CMQ_WORD_HIGH_MASK THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `word_or (x:N word) (word_not(word(2 EXP k - 1):N word)) =
                word_or (word_and x (word(2 EXP k - 1)):N word)
                        (word_not(word(2 EXP k - 1):N word))`
    SUBST1_TAC THENL
   [ REWRITE_TAC[WORD_EQ_BITS_ALT; BIT_WORD_OR; BIT_WORD_AND;
                  BIT_WORD_NOT; BIT_MASK_WORD] THEN
     X_GEN_TAC `i:num` THEN DISCH_TAC THEN
     SUBGOAL_THEN `(i < dimindex(:N) /\ i < k) <=> i < k`
       (fun th -> REWRITE_TAC[th]) THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_CASES_TAC `i < k` THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `word_and (word_and (x:N word) (word(2 EXP k - 1)))
              (word_not(word(2 EXP k - 1):N word)) = word 0`
    ASSUME_TAC THENL
   [ REWRITE_TAC[WORD_EQ_BITS_ALT; BIT_WORD_AND; BIT_WORD_NOT;
                  BIT_WORD_0; BIT_MASK_WORD] THEN
     X_GEN_TAC `i:num` THEN DISCH_TAC THEN
     SUBGOAL_THEN `(i < dimindex(:N) /\ i < k) <=> i < k`
       (fun th -> REWRITE_TAC[th]) THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_CASES_TAC `i < k` THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `val(word_or (word_and (x:N word) (word(2 EXP k - 1)))
                 (word_not(word(2 EXP k - 1):N word))):num =
     val(word_and (x:N word) (word(2 EXP k - 1))) +
     val(word_not(word(2 EXP k - 1):N word))`
    SUBST1_TAC THENL
   [ MATCH_MP_TAC (ISPECL
       [`word_and (x:N word) (word(2 EXP k - 1)):N word`;
        `word_not(word(2 EXP k - 1):N word)`]
       VAL_WORD_OR_DISJOINT) THEN
     FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[GSYM INT_OF_NUM_ADD] THEN
  SUBGOAL_THEN `&(val(word_and (x:N word) (word(2 EXP k - 1)))):int =
                &(val(word_subword x (0,k):N word))` SUBST1_TAC THENL
   [ ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_MASK_LOW_HALF_SYM)
                    (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `&(val(word_not(word(2 EXP k - 1):N word))):int =
                &(2 EXP dimindex(:N) - 2 EXP k)` SUBST1_TAC THENL
   [ ACCEPT_TAC (MP (SPEC `k:num` CMQ_VAL_WORD_HIGH_MASK)
                    (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  CONV_TAC INT_RING)
in
let CMQ_VAL_WORD_OR_HIGH_MASK_SYM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or (word(2 EXP dimindex(:N) - 2 EXP k):N word) x)):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_or (word(2 EXP dimindex(:N) - 2 EXP k):N word) (x:N word) =
                word_or x (word(2 EXP dimindex(:N) - 2 EXP k):N word)`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL
       [`word(2 EXP dimindex(:N) - 2 EXP k):N word`; `x:N word`] WORD_OR_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_WORD_OR_HIGH_MASK THEN ASM_REWRITE_TAC[])
in
let CMQ_VAL_WORD_OR_HIGH_MASK_NOT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or x (word_not(word(2 EXP k - 1):N word)))):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_not(word(2 EXP k - 1):N word):N word =
                word(2 EXP dimindex(:N) - 2 EXP k)` SUBST1_TAC THENL
   [ ACCEPT_TAC (SYM (MP (SPEC `k:num` CMQ_WORD_HIGH_MASK)
                          (ASSUME `k <= dimindex(:N)`))) ; ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_WORD_OR_HIGH_MASK THEN ASM_REWRITE_TAC[])
in
let CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or (word_not(word(2 EXP k - 1):N word)) x)):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_or (word_not(word(2 EXP k - 1):N word)) (x:N word) =
                word_or x (word_not(word(2 EXP k - 1):N word))`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL
       [`word_not(word(2 EXP k - 1):N word)`; `x:N word`] WORD_OR_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_WORD_OR_HIGH_MASK_NOT THEN ASM_REWRITE_TAC[])
in
let CMQ_INT_BINARY_CASES = INT_ARITH
 (`!(x:int). &0 <= x /\ x <= &1 ==> x = &0 \/ x = &1`)
in
let CMQ_INT_ADJACENT_CASES = INT_ARITH
 (`!(a:int) (b:int) (x:int). b = a + &1 ==> a <= x /\ x <= b ==> x = a \/ x = b`)
in
let CMQ_INT_LT_LE_CASES = INT_ARITH
 (`!(x:int). x < &0 \/ &0 <= x`)
in
let CMQ_INT_LT_OR_LE = INT_ARITH
 (`!(x:int) (y:int). x < y \/ y <= x`)
in
let CMQ_INT_LE_PRED_LT = INT_ARITH
 (`!(x:int) (y:int). x <= y - &1 ==> x < y`)
in
let CMQ_VAL_NONNEG = prove
 (`!(x:N word). (&0:int) <= &(val x)`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LE; LE_0])
in
let CMQ_VAL_LE_WIDTH = prove
 (`!(x:N word). &(val x):int <= &(2 EXP dimindex(:N)) - &1`,
  GEN_TAC THEN
  SUBGOAL_THEN `&(val (x:N word)):int < &(2 EXP dimindex(:N))` ASSUME_TAC THENL
   [ REWRITE_TAC[INT_OF_NUM_LT] THEN
     ACCEPT_TAC (ISPEC `x:N word` VAL_BOUND) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN FIRST_ASSUM ACCEPT_TAC)
in
let CMQ_VAL_EQ_INT = prove
 (`!(x:N word) (y:N word). x = y ==> &(val x):int = &(val y)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REWRITE_TAC[])
in
let CMQ_PROD_BOUND = prove
 (`!(K:int) (H:int) (L:int) (U:int) (V:int) (B:int).
     K * H + L = U * V ==> (&0:int) <= V ==> U <= B ==> K * H + L <= B * V`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(U:int) * V <= B * V` ASSUME_TAC THENL
   [ MATCH_MP_TAC INT_LE_RMUL THEN CONJ_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let CMQ_INT_ZERO_SUB_ONE = prove
 (`(&0:int) - (&1:int) = -- (&1:int)`, CONV_TAC INT_REDUCE_CONV)
in
let CMQ_INT_LT_NEG1 = prove
 (`!q:int. q < (&0:int) ==> q <= -- (&1:int)`,
  GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `(q:int) <= (&0:int) - (&1:int)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`q:int`; `&0:int`] CMQ_INT_LT_LE_PRED) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `-- (&1:int) = (&0:int) - (&1:int)` SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (SYM CMQ_INT_ZERO_SUB_ONE) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let CMQ_INT_ADD_LT_ZERO = INT_ARITH
 (`!(a:int) (p:int) (w:int). a <= --p /\ w < p ==> a + w < (&0:int)`)
in
let CMQ_INT_NONNEG_CONTR = prove
 (`!(x:int) (a:int) (q:int).
     (&0:int) <= x /\ x = a /\ a < (&0:int) ==> (&0:int) <= q`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(x:int) < (&0:int)` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_MESON_TAC[INT_LET_ANTISYM])
in
let CMQ_INT_QUOTIENT_NONNEG = prove
 (`!(x:int) (q:int) (p:int) (w:int).
     (&0:int) <= x /\ (&0:int) < p /\ w < p /\ x = q * p + w ==>
     (&0:int) <= q`,
  REPEAT GEN_TAC THEN REPEAT STRIP_TAC THEN
  ASM_CASES_TAC `(&0:int) <= (q:int)` THENL
   [ ASM_REWRITE_TAC[] ;
     SUBGOAL_THEN `(q:int) < (&0:int)` ASSUME_TAC THENL
      [ REWRITE_TAC[GSYM INT_NOT_LE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) <= -- (&1:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC CMQ_INT_LT_NEG1 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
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
          CMQ_INT_ADD_LT_ZERO) THEN
        CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]] ; ALL_TAC ] THEN
     MATCH_MP_TAC (ISPECL [`(x:int)`; `(q:int) * (p:int) + (w:int)`; `(q:int)`]
       CMQ_INT_NONNEG_CONTR) THEN
     REPEAT CONJ_TAC THEN REPEAT (ASM_REWRITE_TAC[])])
in
(* Generic quotient-envelope and correction lemmas.  They are abstract over
   widths and polynomial constants; no task, register, modulus or atom name is
   inspected. *)
let CMQ_COND_WRAP_BOUND = prove
 (`!t B:int. &1 <= B /\ &0 <= t /\ t <= B ==>
     &0 <= (if t < B then t else t - B) /\
     (if t < B then t else t - B) <= B - &1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ;
     ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ])
in
let CMQ_COND_WRAP_EQ = prove
 (`!t B:int. &1 <= B /\ t < B ==>
     (if t < B then t else t - B) = t`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[])
in
let CMQ_COND_WRAP_GE = prove
 (`!t B:int. &1 <= B /\ B <= t ==>
     (if t < B then t else t - B) = t - B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~((t:int) < (B:int))` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[])
in
let CMQ_VAL_WORD_AND_LE = prove
 (`!(x:N word) (y:N word).
     &(val(word_and x y)):int <= &(val x) /\
     &(val(word_and x y)):int <= &(val y)`,
  REPEAT GEN_TAC THEN CONJ_TAC THENL
   [ ACCEPT_TAC
       (EQ_MP (SYM (ISPECL [`val((word_and (x:N word)) (y:N word))`;
                            `val((x:N word))`] INT_OF_NUM_LE))
          (SPECL [`x:N word`; `y:N word`] (CONJUNCT1 VAL_WORD_AND_LE))) ;
     ACCEPT_TAC
       (EQ_MP (SYM (ISPECL [`val((word_and (x:N word)) (y:N word))`;
                            `val((y:N word))`] INT_OF_NUM_LE))
          (SPECL [`x:N word`; `y:N word`] (CONJUNCT2 VAL_WORD_AND_LE))) ])
in
let CMQ_VAL_WORD_ADD_AND_OR = prove
 (`!(x:N word) (y:N word).
     (&(val x):int) + &(val y) =
     &(val(word_and x y)) + &(val(word_or x y))`,
  REPEAT GEN_TAC THEN
  MP_TAC (ISPECL [`x:N word`; `y:N word`] VAL_WORD_ADD_AND_OR) THEN
  DISCH_THEN (fun th ->
    ACCEPT_TAC
      (CONV_RULE (BINOP_CONV (REWRITE_CONV [GSYM INT_OF_NUM_ADD]))
         (AP_TERM `int_of_num:num->int` th))))
in
let CMQ_HIGH_WORD_LT_BASE = prove
 (`!h l a c p B C:int.
     &0 < p /\ p < B /\ &0 <= a /\ a < p /\
     &0 <= c /\ c <= C /\ &1 <= C /\ &0 <= l /\ h * B + l = c * a
     ==> h <= C - &1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(&0:int) <= (B:int) - &2` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(a:int) <= (B:int) - &2` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(c:int) * (a:int) <= (C:int) * ((B:int) - &2)`
    ASSUME_TAC THENL
   [ SUBGOAL_THEN `(c:int) * (a:int) <= (c:int) * ((B:int) - &2)`
       ASSUME_TAC THENL
      [ MATCH_MP_TAC INT_LE_LMUL THEN CONJ_TAC THEN ASM_REWRITE_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(c:int) * ((B:int) - &2) <= (C:int) * ((B:int) - &2)`
       ASSUME_TAC THENL
      [ MATCH_MP_TAC INT_LE_RMUL THEN CONJ_TAC THEN ASM_REWRITE_TAC[] ;
        ALL_TAC ] THEN
     MATCH_MP_TAC INT_LE_TRANS THEN
     EXISTS_TAC `(c:int) * ((B:int) - &2)` THEN
     CONJ_TAC THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) * (B:int) <= (C:int) * ((B:int) - &2)`
    ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * (B:int) =
      (C:int) * ((B:int) - &2) + &2 * (C:int)` ASSUME_TAC THENL
   [ CONV_TAC INT_RING ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * ((B:int) - &2) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) * (B:int) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC INT_LET_TRANS THEN
     EXISTS_TAC `(C:int) * ((B:int) - &2)` THEN
     CONJ_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(&0:int) < (B:int)` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) < (C:int)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[INT_LT_RMUL_EQ] ; ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN FIRST_ASSUM ACCEPT_TAC)
in
let CMQ_HIGH_WORD_LT_DIVIDEND = prove
 (`!h l D B C:int.
     &0 < B /\ &0 <= l /\ h * B + l = D /\
     D <= C * (B - &2) /\ &1 <= C
     ==> h <= C - &1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(h:int) * (B:int) <= (C:int) * ((B:int) - &2)`
    ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * (B:int) =
      (C:int) * ((B:int) - &2) + &2 * (C:int)` ASSUME_TAC THENL
   [ CONV_TAC INT_RING ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * ((B:int) - &2) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) * (B:int) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC INT_LET_TRANS THEN
     EXISTS_TAC `(C:int) * ((B:int) - &2)` THEN
     CONJ_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) < (C:int)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[INT_LT_RMUL_EQ] ; ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN FIRST_ASSUM ACCEPT_TAC)
in
let CMQ_QUOTIENT_RESIDUAL_DECOMP = prove
 (`!h l p d B k:int.
     B = p + d ==>
     (h * B + l) - (h + k) * p = l + h * d - k * p`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  ASM_REWRITE_TAC[] THEN CONV_TAC INT_RING)
in
let CMQ_REM_ADD_ENVELOPE = prove
 (`!p q r:int.
     &0 < p /\ --p <= r /\ r < p ==>
     &0 <= (if r < &0 then r + p else r) /\
     (if r < &0 then r + p else r) < p /\
     (if r < &0 then q - &1 else q) * p +
       (if r < &0 then r + p else r) = q * p + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
     SUBGOAL_THEN `(&0:int) <= (r:int)` ASSUME_TAC THENL
      [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_REWRITE_TAC[] ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ])
in
let CMQ_REM_SUB_ENVELOPE = prove
 (`!p q r:int.
     &0 < p /\ &0 <= r /\ r < &2 * p ==>
     &0 <= (if r < p then r else r - p) /\
     (if r < p then r else r - p) < p /\
     (if r < p then q else q + &1) * p +
       (if r < p then r else r - p) = q * p + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
     SUBGOAL_THEN `(p:int) <= (r:int)` ASSUME_TAC THENL
      [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ])
in
let CMQ_REM_EITHER_ENVELOPE = prove
 (`!p q r:int.
     &0 < p /\ --p <= r /\ r < &2 * p ==>
     &0 <= (if r < &0 then r + p else if r < p then r else r - p) /\
     (if r < &0 then r + p else if r < p then r else r - p) < p /\
     (if r < &0 then q - &1 else if r < p then q else q + &1) * p +
       (if r < &0 then r + p else if r < p then r else r - p) = q * p + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
     SUBGOAL_THEN `(&0:int) <= (r:int)` ASSUME_TAC THENL
      [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
     COND_CASES_TAC THENL
      [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
         [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
        SUBGOAL_THEN `(p:int) <= (r:int)` ASSUME_TAC THENL
         [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
        ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
         [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ] ])
in
(* Word/value atom helpers. *)
let cmr_q_dest_val_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None
in
let cmr_q_word_const t =
  match t with
  | Comb(Const("word",_), n) -> (try Some(dest_numeral n) with _ -> None)
  | _ -> None
in
let cmr_q_is_word_const t =
  match cmr_q_word_const t with Some _ -> true | None -> false
in
let cmr_q_word_binary name t =
  match t with
  | Comb(Comb(Const(nm,_),a),b) when nm = name -> Some(a,b)
  | _ -> None
in
let cmr_q_word_shift name t =
  match t with
  | Comb(Comb(Const(nm,_),x),k) when nm = name -> Some(x,k)
  | _ -> None
in
let cmr_q_word_subword t =
  match t with
  | Comb(Comb(Const("word_subword",_),w),p) ->
      (try let (i,l) = dest_pair p in Some(w,i,l) with _ -> None)
  | _ -> None
in
(* Recognise the unary word_neg/word_not compositions of `word(bitval b)`
   and return the exact integer value lemma specialized to the width. *)
let cmr_q_word_bitval t =
  match t with
  | Comb(Const("word",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None
in
let cmr_q_word_neg_operand t =
  match t with
  | Comb(Const("word_neg",_), a) -> Some a
  | _ -> None
in
let cmr_q_word_not_operand t =
  match t with
  | Comb(Const("word_not",_), a) -> Some a
  | _ -> None
in
let cmr_q_unary_bitval_thm bits w =
  let apply lem b =
    cmr_q_norm_word_th
      (SPEC b (INST_TYPE [bridge_finty bits, `:N`] lem)) in
  match w with
  | Comb(Const("word_neg",_), inner) ->
      (match cmr_q_word_neg_operand inner with
       | Some inner2 ->
           (match cmr_q_word_bitval inner2 with
            | Some b -> Some(apply CMQ_VAL_WORD_NEG_NEG_BITVAL b)
            | None -> None)
       | None ->
           (match cmr_q_word_bitval inner with
            | Some b -> Some(apply CMQ_VAL_WORD_NEG_BITVAL b)
            | None -> None))
  | Comb(Const("word_not",_), inner) ->
      (match cmr_q_word_neg_operand inner with
       | Some inner2 ->
           (match cmr_q_word_bitval inner2 with
            | Some b -> Some(apply CMQ_VAL_WORD_NOT_NEG_BITVAL b)
            | None -> None)
       | None ->
           (match cmr_q_word_bitval inner with
            | Some b -> Some(apply CMQ_VAL_WORD_NOT_BITVAL b)
            | None -> None))
  | _ -> None
in
let cmr_q_unary_split_info x =
  match cmr_q_word_neg_operand x with
  | Some inner ->
      (match cmr_q_word_bitval inner with
       | Some b -> Some(b, false)
       | None -> None)
  | None ->
      (match cmr_q_word_not_operand x with
       | Some inner ->
           (match cmr_q_word_neg_operand inner with
            | Some inner2 ->
                (match cmr_q_word_bitval inner2 with
                 | Some b -> Some(b, true)
                 | None -> None)
            | None -> None)
       | None -> None)
in
let cmr_q_unary_split_thms bits b complement k =
  let ktm = mk_numeral (Num.num_of_int k) in
  let sub_lem = if complement then CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL
                else CMQ_VAL_WORD_SUBWORD_MASK_BITVAL in
  let ushr_lem = if complement then CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL
                 else CMQ_VAL_WORD_USHR_MASK_BITVAL in
  let mk lem =
    cmr_q_norm_word_th (cmr_q_imp_inst bits lem [b; ktm]) in
  [mk sub_lem; mk ushr_lem]
in
let cmr_q_elim_mask_exponent m bits =
  let rec go k =
    if k > bits then None
    else
      let two_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num m (Num.sub_num two_k cmr_one) then Some k
      else go (k + 1) in
  go 1
in
(* Recognise the high-ones mask `2^N - 2^k` (low k bits free) and its
   complement form `word_not(word(2^k - 1))`.  Shape only: no literal
   carries a task, register, modulus or atom name. *)
let cmr_q_elim_high_mask_exponent m bits =
  let two_n = Num.power_num (Num.num_of_int 2) (Num.num_of_int bits) in
  let rec go k =
    if k > bits then None
    else
      let two_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num m (Num.sub_num two_n two_k) then Some k
      else go (k + 1) in
  go 0
in
let cmr_q_elim_not_mask_exponent m bits =
  let rec go k =
    if k > bits then None
    else
      let two_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num m (Num.sub_num two_k cmr_one) then Some k
      else go (k + 1) in
  go 0
in
let cmr_q_word_not_const t =
  match t with
  | Comb(Const("word_not",_), w) -> cmr_q_word_const w
  | _ -> None
in
(* ---- Compositional word normalisation (T11.145.2). ------------------ *)
(* General identities over arbitrary word widths.  Each is proved with
   zero hypotheses from the word library; nothing here names a task,
   register, modulus or atom. *)

let CMQ_VAL_WORD_NOT_GEN = prove
 (`!(x:N word). &(val(word_not x)):int =
    &(2 EXP dimindex(:N)) - &1 - &(val x)`,
  GEN_TAC THEN REWRITE_TAC[GSYM INT_OF_NUM_POW; INT_VAL_WORD_NOT])
in
let CMQ_MOD_POW_SHIFT = prove
 (`!(v:num) k N:num. k <= N ==>
     (2 EXP k * v) MOD (2 EXP N) =
     2 EXP k * (v MOD 2 EXP (N - k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `2 EXP N = 2 EXP k * 2 EXP (N - k)` SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN
     SUBGOAL_THEN `k + (N - k) = N` SUBST1_TAC THENL
      [ ASM_ARITH_TAC ; REFL_TAC ] ;
     ALL_TAC ] THEN
  ACCEPT_TAC (SPECL [`2 EXP k`; `v:num`; `2 EXP (N - k)`] MOD_MULT2))
in
let CMQ_VAL_SHL_SUBWORD_GEN_NUM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     val(word_shl x k) =
       2 EXP k * val(word_subword x (0,dimindex(:N) - k):N word)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SHL; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN (dimindex(:N) - k) (dimindex(:N)) = dimindex(:N) - k`
    SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  MATCH_ACCEPT_TAC (MP (ISPECL [`val (x:N word)`; `k:num`; `dimindex(:N)`]
    CMQ_MOD_POW_SHIFT) (ASSUME `k <= dimindex(:N)`)))
in
let CMQ_VAL_SHL_SUBWORD_GEN = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_shl x k)):int =
       &(2 EXP k) * &(val(word_subword x (0,dimindex(:N) - k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_ACCEPT_TAC
    (CONV_RULE (REWRITE_CONV [GSYM INT_OF_NUM_MUL])
      (AP_TERM `int_of_num:num->int`
        (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_SHL_SUBWORD_GEN_NUM)
            (ASSUME `k <= dimindex(:N)`)))))
in
let CMQ_VAL_SHL_USHR_RECON_NUM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     2 EXP k * val x =
       val(word_shl x k) +
       2 EXP dimindex(:N) * val(word_ushr x (dimindex(:N) - k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val x DIV 2 EXP (dimindex(:N) - k) =
                (2 EXP k * val (x:N word)) DIV
                  (2 EXP k * 2 EXP (dimindex(:N) - k))` ASSUME_TAC THENL
   [ CONV_TAC SYM_CONV THEN MATCH_MP_TAC DIV_MULT2 THEN
     REWRITE_TAC[EXP_EQ_0; ARITH_EQ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) =
                2 EXP k * 2 EXP (dimindex(:N) - k)` ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN
     SUBGOAL_THEN `k + (dimindex(:N) - k) = dimindex(:N)` SUBST1_TAC THENL
      [ ASM_ARITH_TAC ; REFL_TAC ] ;
     ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_SHL; VAL_WORD_USHR] THEN
  ASM_REWRITE_TAC[] THEN
  CONV_TAC (RAND_CONV (ONCE_REWRITE_CONV [ADD_SYM] THENC
    LAND_CONV (ONCE_REWRITE_CONV [MULT_SYM]))) THEN
  MATCH_ACCEPT_TAC (SYM (ISPECL
    [`2 EXP k * val (x:N word)`;
     `2 EXP k * 2 EXP (dimindex(:N) - k)`] (CONJUNCT1 DIVISION_SIMP))))
in
let CMQ_VAL_SHL_USHR_RECON = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(2 EXP k) * &(val x):int =
       &(val(word_shl x k)) +
       &(2 EXP dimindex(:N)) * &(val(word_ushr x (dimindex(:N) - k)))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_ACCEPT_TAC
    (CONV_RULE (REWRITE_CONV [GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL])
      (AP_TERM `int_of_num:num->int`
        (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_SHL_USHR_RECON_NUM)
            (ASSUME `k <= dimindex(:N)`)))))
in
let CMQ_VAL_WORD_ADD_AND_XOR_INT = prove
 (`!(x:N word) (y:N word).
    (&(val x):int) + (&(val y):int) =
      ((&2:int) * (&(val(word_and x y)):int)) + (&(val(word_xor x y)):int)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_OF_NUM_ADD; INT_OF_NUM_MUL; VAL_WORD_ADD_AND_XOR])
in
let CMQ_VAL_WORD_SUB_BORROW = prove
 (`!(x:N word) (y:N word).
    &(val(word_sub x y)):int =
      &(val x) - &(val y) +
      &(2 EXP dimindex(:N)) * &(bitval (~(&(val y):int <= &(val x):int)))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM INT_OF_NUM_POW; INT_VAL_WORD_SUB_CASES] THEN
  COND_CASES_TAC THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES] THEN
  INT_ARITH_TAC)
in
let CMQ_VAL_WORD_NEG_INT = prove
 (`!(x:N word).
    &(val(word_neg x)):int =
      &(2 EXP dimindex(:N)) * &(bitval(~(x = word 0))) - &(val x)`,
  GEN_TAC THEN REWRITE_TAC[GSYM INT_OF_NUM_POW; INT_VAL_WORD_NEG])
in
let CMQ_VAL_WORD_JOIN_INT = prove
 (`!(v:M word) (w:N word).
    dimindex(:M) + dimindex(:N) = dimindex(:P) ==>
    &(val((word_join:(M)word->(N)word->(P)word) v w)):int =
      &(2 EXP dimindex(:N)) * &(val v) + &(val w)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val((word_join:(M)word->(N)word->(P)word) v w) =
      2 EXP dimindex(:N) * val v + val w` ASSUME_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_JOIN_SIMPLE THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  MATCH_ACCEPT_TAC
    (CONV_RULE (REWRITE_CONV [GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL])
      (AP_TERM `int_of_num:num->int` (ASSUME
        `val((word_join:(M)word->(N)word->(P)word) v w) =
         2 EXP dimindex(:N) * val v + val w`))))
in
let CMQ_VAL_DIV_MOD_RUN = prove
 (`!(x:N word) s l. s + l <= dimindex(:N) ==>
     (val x DIV 2 EXP s) MOD 2 EXP l =
     nsum {i | s <= i /\ i < s + l} (\i. 2 EXP (i - s) * bitval(bit i x))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_DIV_ALT] THEN
  SUBGOAL_THEN
   `nsum {i | i < dimindex(:N) - s} (\i. 2 EXP i * bitval(bit (i + s) (x:N word))) MOD 2 EXP l =
    nsum {i | i < dimindex(:N) - s /\ i < l} (\i. 2 EXP i * bitval(bit (i + s) (x:N word)))`
   SUBST1_TAC THENL
   [ SIMP_TAC[BINARY_DIGITSUM_MOD; FINITE_NUMSEG_LT; IN_ELIM_THM] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `{i:num | s <= i /\ i < s + l} =
    IMAGE (\i:num. i + s) {i:num | i < dimindex(:N) - s /\ i < l}`
   SUBST1_TAC THENL
   [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_IMAGE] THEN
     X_GEN_TAC `j:num` THEN EQ_TAC THENL
      [ STRIP_TAC THEN EXISTS_TAC `j - s` THEN ASM_ARITH_TAC ;
        DISCH_THEN(X_CHOOSE_THEN `i:num` STRIP_ASSUME_TAC) THEN ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum (IMAGE (\i:num. i + s) {i:num | i < dimindex(:N) - s /\ i < l})
         (\j:num. 2 EXP (j - s) * bitval(bit j (x:N word))) =
    nsum {i:num | i < dimindex(:N) - s /\ i < l}
         ((\j:num. 2 EXP (j - s) * bitval(bit j (x:N word))) o (\i:num. i + s))`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_IMAGE THEN
     REWRITE_TAC[IN_ELIM_THM] THEN
     REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[o_DEF; ADD_SUB] THEN
  MATCH_MP_TAC NSUM_EQ THEN
  REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[])
in
let CMQ_LE_EXP2 = prove
 (`!l:num. 1 <= 2 EXP l`,
  INDUCT_TAC THEN REWRITE_TAC[EXP] THENL
   [ ARITH_TAC ; ASM_ARITH_TAC ])
in
let CMQ_SUM_POW2_LT = prove
 (`!l:num. nsum {i | i < l} (\i. 2 EXP i) = 2 EXP l - 1`,
  INDUCT_TAC THENL
   [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; ARITH] ;
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `1 <= 2 EXP l` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (SPEC `l:num` CMQ_LE_EXP2) ; ARITH_TAC ] ])
in
let CMQ_RUN_MASK_SUM = prove
 (`!(s:num) l. nsum {i | s <= i /\ i < s + l} (\i. 2 EXP i) =
              2 EXP s * (2 EXP l - 1)`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `{i:num | s <= i /\ i < s + l} =
                IMAGE (\i:num. s + i) {i:num | i < l}` SUBST1_TAC THENL
   [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_IMAGE] THEN
     X_GEN_TAC `j:num` THEN EQ_TAC THENL
      [ STRIP_TAC THEN EXISTS_TAC `j - s` THEN ASM_ARITH_TAC ;
        DISCH_THEN(X_CHOOSE_THEN `i:num` STRIP_ASSUME_TAC) THEN ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum (IMAGE (\i:num. s + i) {i:num | i < l}) (\j:num. 2 EXP j) =
    nsum {i:num | i < l} ((\j:num. 2 EXP j) o (\i:num. s + i))`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_IMAGE THEN
     REWRITE_TAC[IN_ELIM_THM] THEN
     REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[o_DEF; EXP_ADD; NSUM_LMUL; CMQ_SUM_POW2_LT])
in
let CMQ_VAL_BITS_OF_WORD = prove
 (`!(x:N word). val x = nsum (bits_of_word x) (\i:num. 2 EXP i)`,
  GEN_TAC THEN
  SUBGOAL_THEN `bits_of_word (x:N word) SUBSET {i | i < dimindex(:N)}`
    ASSUME_TAC THENL [ MATCH_ACCEPT_TAC BITS_OF_WORD_SUBSET_NUMSEG ; ALL_TAC ] THEN
  REWRITE_TAC[val_def] THEN

  MATCH_MP_TAC NSUM_EQ_SUPERSET THEN
  ASM_REWRITE_TAC[FINITE_BITS_OF_WORD] THEN
  CONJ_TAC THENL
   [ X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_BITS_OF_WORD] THEN DISCH_TAC THEN
     ASM_REWRITE_TAC[bitval; MULT_CLAUSES] ;
     X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_ELIM_THM; IN_BITS_OF_WORD] THEN
     DISCH_TAC THEN ASM_REWRITE_TAC[bitval; MULT_CLAUSES] ])
in
let CMQ_RUN_INTERVAL_DISJOINT = prove
 (`!(s:num) ls u lu i.
     (s + ls <= u \/ u + lu <= s) /\
     s <= i /\ i < s + ls /\ u <= i /\ i < u + lu ==> F`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC
    (CONJUNCTS_THEN2 ASSUME_TAC (CONJUNCTS_THEN2 ASSUME_TAC
      (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC)))) THEN
  ASM_CASES_TAC `s + ls <= u` THENL
   [ ASM_ARITH_TAC ;
     SUBGOAL_THEN `u + lu <= s` ASSUME_TAC THENL
      [ ASM_MESON_TAC[] ; ASM_ARITH_TAC ] ])
in
let CMQ_RUN_IMAGE_SUM = prove
 (`!(R:num->bool) (len:num->num) (b:num->num).
     (!a c:num. a IN R /\ c IN R /\
        {i:num | a <= i /\ i < a + len a} =
        {i:num | c <= i /\ i < c + len c} ==> a = c)
     ==> nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} b) =
         nsum (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)
              (\t:num->bool. nsum t b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC NSUM_EQ_GENERAL THEN
  EXISTS_TAC `\s:num. {i:num | s <= i /\ i < s + len s}` THEN
  CONJ_TAC THENL
   [ REWRITE_TAC[IN_IMAGE; EXISTS_UNIQUE_THM] THEN
     REPEAT GEN_TAC THEN
     DISCH_THEN(X_CHOOSE_THEN `x:num` STRIP_ASSUME_TAC) THEN
     CONJ_TAC THENL
      [ EXISTS_TAC `x:num` THEN ASM_REWRITE_TAC[] ;
        REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_MESON_TAC[] ] ;
     REWRITE_TAC[IN_IMAGE] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
     ASM_MESON_TAC[] ])
in
let CMQ_RUN_UNION_SET = prove
 (`!(R:num->bool) (len:num->num).
     {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} =
     UNIONS (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM SUBSET_ANTISYM_EQ] THEN
  CONJ_TAC THEN
  REWRITE_TAC[SUBSET; IN_ELIM_THM; IN_UNIONS; IN_IMAGE] THENL
   [ X_GEN_TAC `i:num` THEN
     DISCH_THEN(X_CHOOSE_THEN `s:num` STRIP_ASSUME_TAC) THEN
     EXISTS_TAC `{j:num | s <= j /\ j < s + len s}` THEN
     CONJ_TAC THENL
      [ EXISTS_TAC `s:num` THEN
        CONJ_TAC THENL
         [ (CONV_TAC (RAND_CONV BETA_CONV) ORELSE ALL_TAC) THEN REFL_TAC ;
           ASM_REWRITE_TAC[] ] ;
        REWRITE_TAC[IN_ELIM_THM] THEN ASM_REWRITE_TAC[] ] ;
     X_GEN_TAC `i:num` THEN
     DISCH_THEN(X_CHOOSE_THEN `t:num->bool`
       (CONJUNCTS_THEN2
         (X_CHOOSE_THEN `s:num`
            (CONJUNCTS_THEN2 (LABEL_TAC "HFEQ") (LABEL_TAC "HSR")))
         (LABEL_TAC "HIT"))) THEN
     EXISTS_TAC `s:num` THEN
     SUBGOAL_THEN `i IN {j:num | s <= j /\ j < s + len s}` (LABEL_TAC "HIF") THENL
      [ USE_THEN "HIT" (fun hit -> USE_THEN "HFEQ" (fun h ->
          let h' = CONV_RULE (DEPTH_CONV BETA_CONV) h in
          ACCEPT_TAC (REWRITE_RULE[h'] hit))) ;
        ALL_TAC ] THEN
     USE_THEN "HIF" (fun h -> STRIP_ASSUME_TAC (REWRITE_RULE[IN_ELIM_THM] h)) THEN
     ASM_MESON_TAC[] ])
in
let CMQ_RUN_BITS_SUM = prove
 (`!(R:num->bool) (len:num->num) (b:num->num).
     FINITE R /\
     (!s. s IN R ==> 0 < len s) /\
     (!s t. s IN R /\ t IN R /\ ~(s = t) ==>
            s + len s <= t \/ t + len t <= s)
     ==> nsum {i | ?s. s IN R /\ s <= i /\ i < s + len s} b =
         nsum R (\s. nsum {i | s <= i /\ i < s + len s} b)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (LABEL_TAC "HFIN")
    (CONJUNCTS_THEN2 (LABEL_TAC "HPOS") (LABEL_TAC "HDISJ"))) THEN
  SUBGOAL_THEN
   `!a c:num. a IN R /\ c IN R /\
      {i:num | a <= i /\ i < a + len a} =
      {i:num | c <= i /\ i < c + len c} ==> a = c`
   (LABEL_TAC "HINJ") THENL
   [ REPEAT GEN_TAC THEN
     DISCH_THEN(CONJUNCTS_THEN2 (LABEL_TAC "HAR")
       (CONJUNCTS_THEN2 (LABEL_TAC "HCR") (LABEL_TAC "HEQ"))) THEN
     USE_THEN "HPOS" (fun hp ->
       USE_THEN "HAR" (fun har ->
         SUBGOAL_THEN `0 < len (a:num)` (LABEL_TAC "HPA") THENL
          [ MATCH_MP_TAC hp THEN ACCEPT_TAC har ; ALL_TAC ])) THEN
     USE_THEN "HPOS" (fun hp ->
       USE_THEN "HCR" (fun hcr ->
         SUBGOAL_THEN `0 < len (c:num)` (LABEL_TAC "HPC") THENL
          [ MATCH_MP_TAC hp THEN ACCEPT_TAC hcr ; ALL_TAC ])) THEN
     SUBGOAL_THEN `a IN {i:num | a <= i /\ i < a + len a}`
       (LABEL_TAC "HINA") THENL
      [ REWRITE_TAC[IN_ELIM_THM] THEN USE_THEN "HPA" (fun h -> ASM_ARITH_TAC) ; ALL_TAC ] THEN
     USE_THEN "HEQ" (fun heq ->
       SUBGOAL_THEN `a IN {i:num | c <= i /\ i < c + len c}`
         (LABEL_TAC "HINAC") THENL
        [ USE_THEN "HINA" (fun h -> ACCEPT_TAC (REWRITE_RULE[heq] h)) ;
          ALL_TAC ]) THEN
     USE_THEN "HINAC" (fun h ->
       SUBGOAL_THEN `c <= a` (LABEL_TAC "HLE1") THENL
        [ ACCEPT_TAC (CONJUNCT1 (REWRITE_RULE[IN_ELIM_THM] h)) ; ALL_TAC ]) THEN
     SUBGOAL_THEN `c IN {i:num | c <= i /\ i < c + len c}`
       (LABEL_TAC "HINC") THENL
      [ REWRITE_TAC[IN_ELIM_THM] THEN USE_THEN "HPC" (fun h -> ASM_ARITH_TAC) ; ALL_TAC ] THEN
     USE_THEN "HEQ" (fun heq ->
       SUBGOAL_THEN `c IN {i:num | a <= i /\ i < a + len a}`
         (LABEL_TAC "HINCA") THENL
        [ USE_THEN "HINC" (fun h -> ACCEPT_TAC (REWRITE_RULE[SYM heq] h)) ;
          ALL_TAC ]) THEN
     USE_THEN "HINCA" (fun h ->
       SUBGOAL_THEN `a <= c` (LABEL_TAC "HLE2") THENL
        [ ACCEPT_TAC (CONJUNCT1 (REWRITE_RULE[IN_ELIM_THM] h)) ; ALL_TAC ]) THEN
     USE_THEN "HLE1" (fun h1 -> USE_THEN "HLE2" (fun h2 -> ASM_ARITH_TAC)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} b) =
    nsum (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)
         (\t:num->bool. nsum t b)`
   (LABEL_TAC "HCONG") THENL
   [ MATCH_MP_TAC CMQ_RUN_IMAGE_SUM THEN
     USE_THEN "HINJ" (fun h -> MATCH_ACCEPT_TAC h) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `{i:num | ?s. s IN R /\ s <= i /\ i < s + len s} =
    UNIONS (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)`
   (LABEL_TAC "HUNION") THENL
   [ MATCH_ACCEPT_TAC CMQ_RUN_UNION_SET ;
     ALL_TAC ] THEN
  USE_THEN "HUNION" (fun hu ->
    USE_THEN "HCONG" (fun hc -> REWRITE_TAC[hu; hc])) THEN
  MATCH_MP_TAC NSUM_UNIONS_NONZERO THEN
  REPEAT CONJ_TAC THENL
   [ MATCH_MP_TAC FINITE_IMAGE THEN USE_THEN "HFIN" ACCEPT_TAC ;
     X_GEN_TAC `t:num->bool` THEN REWRITE_TAC[IN_IMAGE] THEN
     DISCH_THEN(X_CHOOSE_THEN `s:num` STRIP_ASSUME_TAC) THEN
     ASM_REWRITE_TAC[] THEN
     CONV_TAC (RAND_CONV (DEPTH_CONV BETA_CONV)) THEN
     MATCH_MP_TAC FINITE_SUBSET THEN
     EXISTS_TAC `{i:num | i < s + len s}` THEN
     CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC FINITE_NUMSEG_LT ;
        REWRITE_TAC[SUBSET; IN_ELIM_THM] THEN ARITH_TAC ] ;
     REPEAT GEN_TAC THEN REWRITE_TAC[IN_IMAGE] THEN
     DISCH_THEN(CONJUNCTS_THEN2
       (X_CHOOSE_THEN `s:num`
          (CONJUNCTS_THEN2 (LABEL_TAC "HBSe") (LABEL_TAC "HBSR")))
       (CONJUNCTS_THEN2
         (X_CHOOSE_THEN `u:num`
            (CONJUNCTS_THEN2 (LABEL_TAC "HBUe") (LABEL_TAC "HBUR")))
         (CONJUNCTS_THEN2 (LABEL_TAC "HNE")
           (CONJUNCTS_THEN2 (LABEL_TAC "HXt1") (LABEL_TAC "HXt2"))))) THEN
     RULE_ASSUM_TAC (CONV_RULE (DEPTH_CONV BETA_CONV)) THEN
     SUBGOAL_THEN `~((s:num) = (u:num))` (LABEL_TAC "HNSU") THENL
      [ ASM_MESON_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `x IN {i:num | s <= i /\ i < s + len s}` (LABEL_TAC "HXBs") THENL
      [ ASM_MESON_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `x IN {i:num | u <= i /\ i < u + len u}` (LABEL_TAC "HXBu") THENL
      [ ASM_MESON_TAC[] ; ALL_TAC ] THEN
     USE_THEN "HXBs" (fun h -> STRIP_ASSUME_TAC (REWRITE_RULE[IN_ELIM_THM] h)) THEN
     USE_THEN "HXBu" (fun h -> STRIP_ASSUME_TAC (REWRITE_RULE[IN_ELIM_THM] h)) THEN
     USE_THEN "HDISJ" (fun hd ->
       USE_THEN "HBSR" (fun hsr -> USE_THEN "HBUR" (fun hur ->
         USE_THEN "HNSU" (fun hnsu ->
           SUBGOAL_THEN `(s:num) + len s <= u \/ u + len u <= s` (LABEL_TAC "HDSU") THENL
            [ MATCH_MP_TAC hd THEN
              CONJ_TAC THENL
               [ ACCEPT_TAC hsr ;
                 CONJ_TAC THENL [ ACCEPT_TAC hur ; ACCEPT_TAC hnsu ] ] ;
              ALL_TAC ])))) THEN
     SUBGOAL_THEN `F` (LABEL_TAC "HFF") THENL
      [ MATCH_MP_TAC CMQ_RUN_INTERVAL_DISJOINT THEN ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     ASM_MESON_TAC[] ])
in
let CMQ_SUBSET_INTER_COMM = prove
 (`!(s:num->bool) (t:num->bool). s SUBSET t ==> t INTER s = s`,
  REWRITE_TAC[EXTENSION; SUBSET; IN_INTER] THEN MESON_TAC[])
in
let CMQ_VAL_WORD_AND_MASK_RUNS = prove
 (`!(x:N word) (R:num->bool) (len:num->num).
     FINITE R /\
     (!s. s IN R ==> 0 < len s) /\
     (!s. s IN R ==> s + len s <= dimindex(:N)) /\
     (!s t. s IN R /\ t IN R /\ ~(s = t) ==>
            s + len s <= t \/ t + len t <= s)
     ==> val(word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) (x:N word)) =
         nsum R (\s:num. 2 EXP s * ((val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s)))`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (LABEL_TAC "HFIN")
    (CONJUNCTS_THEN2 (LABEL_TAC "HPOS")
      (CONJUNCTS_THEN2 (LABEL_TAC "HBND") (LABEL_TAC "HDISJ")))) THEN
  SUBGOAL_THEN
   `nsum R (\s:num. 2 EXP s * (2 EXP len s - 1)) =
    nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} (\i:num. 2 EXP i)`
   (LABEL_TAC "HMASK") THENL
   [ SUBGOAL_THEN
      `nsum R (\s:num. 2 EXP s * (2 EXP len s - 1)) =
       nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} (\i:num. 2 EXP i))`
      (LABEL_TAC "HINNER") THENL
      [ MATCH_MP_TAC NSUM_EQ THEN
        X_GEN_TAC `s:num` THEN DISCH_TAC THEN
        REWRITE_TAC[CMQ_RUN_MASK_SUM] THEN REFL_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
      `nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} (\i:num. 2 EXP i) =
       nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} (\i:num. 2 EXP i))`
      (LABEL_TAC "HSPLIT") THENL
      [ MATCH_MP_TAC CMQ_RUN_BITS_SUM THEN
        CONJ_TAC THENL
         [ USE_THEN "HFIN" (fun h -> ACCEPT_TAC h) ;
           CONJ_TAC THENL
            [ USE_THEN "HPOS" (fun h -> ACCEPT_TAC h) ;
              USE_THEN "HDISJ" (fun h -> ACCEPT_TAC h) ] ] ;
        ALL_TAC ] THEN
     USE_THEN "HINNER" (fun hi ->
       USE_THEN "HSPLIT" (fun hs -> REWRITE_TAC[hi; hs] THEN REFL_TAC)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `{i:num | ?s. s IN R /\ s <= i /\ i < s + len s} SUBSET {i:num | i < dimindex(:N)}`
   (LABEL_TAC "HSUB") THENL
   [ REWRITE_TAC[SUBSET; IN_ELIM_THM] THEN
     X_GEN_TAC `i:num` THEN
     DISCH_THEN(X_CHOOSE_THEN `s:num`
       (CONJUNCTS_THEN2 (LABEL_TAC "HSR")
         (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC))) THEN
     USE_THEN "HBND" (fun hb -> USE_THEN "HSR" (fun hsr ->
       SUBGOAL_THEN `s + len s <= dimindex(:N)` (LABEL_TAC "HBN") THENL
        [ MATCH_MP_TAC hb THEN ACCEPT_TAC hsr ; ALL_TAC ])) THEN
     ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `FINITE {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}`
    (LABEL_TAC "HFINS") THENL
   [ MATCH_MP_TAC FINITE_SUBSET THEN
     EXISTS_TAC `{i:num | i < dimindex(:N)}` THEN
     CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC FINITE_NUMSEG_LT ;
        USE_THEN "HSUB" (fun h -> ACCEPT_TAC h) ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bits_of_word (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) =
    {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}`
   (LABEL_TAC "HBITS") THENL
   [ USE_THEN "HMASK" (fun hm -> REWRITE_TAC[BITS_OF_WORD_WORD; hm]) THEN
     USE_THEN "HFINS" (fun hf ->
       REWRITE_TAC[MATCH_MP BITS_OF_NUM_NSUM hf]) THEN
     USE_THEN "HSUB" (fun h ->
       ACCEPT_TAC (MATCH_MP CMQ_SUBSET_INTER_COMM h)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) (x:N word)) =
    nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}
         (\i:num. 2 EXP i * bitval(bit i (x:N word)))`
   (LABEL_TAC "HVAL") THENL
   [ REWRITE_TAC[CMQ_VAL_BITS_OF_WORD] THEN
     SUBGOAL_THEN
      `bits_of_word (word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) (x:N word)) =
       {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} INTER bits_of_word (x:N word)`
      (LABEL_TAC "HBW") THENL
      [ REWRITE_TAC[BITS_OF_WORD_AND] THEN
        USE_THEN "HBITS" (fun hb -> REWRITE_TAC[hb]) ;
        ALL_TAC ] THEN
     USE_THEN "HBW" (fun hbw -> REWRITE_TAC[hbw]) THEN
     CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC NSUM_EQ_SUPERSET THEN
     REPEAT CONJ_TAC THENL
      [ MATCH_MP_TAC FINITE_SUBSET THEN
        EXISTS_TAC `{i:num | ?s. s IN R /\ s <= i /\ i < s + len s}` THEN
        CONJ_TAC THENL
         [ USE_THEN "HFINS" (fun h -> ACCEPT_TAC h) ;
           REWRITE_TAC[SUBSET; IN_INTER] THEN MESON_TAC[] ] ;
        REWRITE_TAC[SUBSET; IN_INTER] THEN MESON_TAC[] ;
        X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_INTER; IN_BITS_OF_WORD] THEN
        STRIP_TAC THEN ASM_SIMP_TAC[bitval; MULT_CLAUSES] ;
        X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_INTER; IN_BITS_OF_WORD] THEN
        STRIP_TAC THEN
        SUBGOAL_THEN `~bit i (x:N word)` ASSUME_TAC THENL
         [ ASM_MESON_TAC[] ;
           ASM_SIMP_TAC[bitval; MULT_CLAUSES] ] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}
         (\i:num. 2 EXP i * bitval(bit i (x:N word))) =
    nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s}
           (\i:num. 2 EXP i * bitval(bit i (x:N word))))`
   (LABEL_TAC "HSPLIT2") THENL
   [ MATCH_MP_TAC CMQ_RUN_BITS_SUM THEN
     CONJ_TAC THENL
      [ USE_THEN "HFIN" (fun h -> ACCEPT_TAC h) ;
        CONJ_TAC THENL
         [ USE_THEN "HPOS" (fun h -> ACCEPT_TAC h) ;
           USE_THEN "HDISJ" (fun h -> ACCEPT_TAC h) ] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s}
              (\i:num. 2 EXP i * bitval(bit i (x:N word)))) =
    nsum R (\s:num. 2 EXP s * ((val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s)))`
   (LABEL_TAC "HFINAL") THENL
   [ MATCH_MP_TAC NSUM_EQ THEN
     X_GEN_TAC `s:num` THEN DISCH_THEN(LABEL_TAC "HSR") THEN
     USE_THEN "HBND" (fun hb -> USE_THEN "HSR" (fun hsr ->
       SUBGOAL_THEN `s + len s <= dimindex(:N)` (LABEL_TAC "HBN") THENL
        [ MATCH_MP_TAC hb THEN ACCEPT_TAC hsr ; ALL_TAC ])) THEN
     SUBGOAL_THEN
      `(val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s) =
       nsum {i:num | s <= i /\ i < s + len s}
            (\i:num. 2 EXP (i - s) * bitval(bit i (x:N word)))`
      (LABEL_TAC "HQM") THENL
      [ MATCH_MP_TAC CMQ_VAL_DIV_MOD_RUN THEN USE_THEN "HBN" (fun h -> ACCEPT_TAC h) ;
        ALL_TAC ] THEN
     USE_THEN "HQM" (fun hqm -> REWRITE_TAC[hqm]) THEN
     REWRITE_TAC[GSYM NSUM_LMUL] THEN
     MATCH_MP_TAC NSUM_EQ THEN
     X_GEN_TAC `i:num` THEN
     DISCH_THEN(MP_TAC o REWRITE_RULE[IN_ELIM_THM]) THEN
     STRIP_TAC THEN
     SUBGOAL_THEN `s + (i - s) = i` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `2 EXP i = 2 EXP s * 2 EXP (i - s)` (LABEL_TAC "HEXP") THENL
      [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     USE_THEN "HEXP" (fun hexp ->
       REWRITE_TAC[hexp; MULT_ASSOC] THEN REFL_TAC) ;
     ALL_TAC ] THEN
  USE_THEN "HVAL" (fun hv ->
    USE_THEN "HSPLIT2" (fun hs ->
      USE_THEN "HFINAL" (fun hf -> REWRITE_TAC[hv; hs; hf] THEN REFL_TAC))))
in
let CMQ_VAL_RUN_SUBWORD = prove
 (`!(x:N word) s l. s + l <= dimindex(:N) ==>
     (val x DIV 2 EXP s) MOD 2 EXP l =
     val(word_subword x (s,l):N word)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD] THEN
  SUBGOAL_THEN `MIN l (dimindex(:N)) = l` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_ARITH_TAC ;
     REFL_TAC ])
in
let CMQ_VAL_RUN_USHR = prove
 (`!(x:N word) s l. s + l = dimindex(:N) ==>
     (val x DIV 2 EXP s) MOD 2 EXP l = val(word_ushr x s)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `l = dimindex(:N) - s` SUBST1_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `s <= dimindex(:N)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_USHR] THEN
  MATCH_MP_TAC MOD_LT THEN
  MP_TAC (ISPECL [`x:N word`; `s:num`] CMQ_VAL_USHR_HI) THEN
  ASM_SIMP_TAC[VAL_WORD_USHR])
in
let CMQ_VAL_SUBWORD_USHR = prove
 (`!(x:N word) s. s <= dimindex(:N) ==>
     val(word_subword x (s, dimindex(:N) - s):N word) =
     val(word_ushr x s)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD; VAL_WORD_USHR] THEN
  SUBGOAL_THEN `MIN (dimindex(:N) - s) (dimindex(:N)) =
                dimindex(:N) - s` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  MATCH_MP_TAC MOD_LT THEN
  MP_TAC (ISPECL [`x:N word`; `s:num`] CMQ_VAL_USHR_HI) THEN
  ASM_SIMP_TAC[VAL_WORD_USHR])
in
let CMQ_WORD_EQ_OF_VAL = prove
 (`!(x:N word) n. val x = n ==> x = word n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word(val (x:N word)) = x` ASSUME_TAC THENL
   [ ACCEPT_TAC (ISPEC `x:N word` WORD_VAL) ; ALL_TAC ] THEN
  SUBGOAL_THEN `word n = word(val (x:N word))` ASSUME_TAC THENL
   [ AP_TERM_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_MESON_TAC[])
in
let CMQ_VAL_WORD_AND_MASK_RUNS_SYM = prove
 (`!(x:N word) (R:num->bool) (len:num->num).
     FINITE R /\
     (!s. s IN R ==> 0 < len s) /\
     (!s. s IN R ==> s + len s <= dimindex(:N)) /\
     (!s t. s IN R /\ t IN R /\ ~(s = t) ==>
            s + len s <= t \/ t + len t <= s)
     ==> val(word_and (x:N word)
                      (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word)) =
         nsum R (\s:num. 2 EXP s * ((val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s)))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `word_and (x:N word)
             (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) =
    word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word)
             (x:N word)` SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL
       [`x:N word`;
        `word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word`]
       WORD_AND_SYM) ;
     ALL_TAC ] THEN
  MP_TAC (ISPECL [`x:N word`; `R:num->bool`; `len:num->num`]
                   CMQ_VAL_WORD_AND_MASK_RUNS) THEN
  ASM_REWRITE_TAC[] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC)
in
(* Certified constant folding of closed word expressions.  A closed
   subterm is reduced when its size is bounded, using the kernel word
   reduction conversion; every step is a proved equality. *)
let rec cmr_q_fold_term_nodes tm =
  if is_comb tm then
    1 + cmr_q_fold_term_nodes (rator tm) + cmr_q_fold_term_nodes (rand tm)
  else if is_abs tm then 1 + cmr_q_fold_term_nodes (snd (dest_abs tm))
  else 1
in
let cmr_q_fold_max_nodes = 512
in
let rec cmr_q_fold_has_word_type tm =
  (try ignore(bridge_word_width (type_of tm)); true with _ -> false) ||
  (if is_comb tm then
     cmr_q_fold_has_word_type (rator tm) || cmr_q_fold_has_word_type (rand tm)
   else if is_abs tm then cmr_q_fold_has_word_type (snd (dest_abs tm))
   else false)
in
let rec cmr_q_word_const_fold_conv tm =
  let base =
    if is_comb tm then
      MK_COMB(cmr_q_word_const_fold_conv (rator tm),
              cmr_q_word_const_fold_conv (rand tm))
    else if is_abs tm then
      let (v,b) = dest_abs tm in
      ABS v (cmr_q_word_const_fold_conv b)
    else REFL tm in
  let t = rand (concl base) in
  let ty = type_of t in
  let is_word_t =
    (try ignore(bridge_word_width ty); true with _ -> false) in
  let is_arith_t = (ty = `:num` || ty = `:int`) in
  if frees t = [] && cmr_q_fold_term_nodes t <= cmr_q_fold_max_nodes &&
     (is_word_t || is_arith_t) then
    let th1 = try cmr_q_norm_conv t with _ -> REFL t in
    let t1 = rand (concl th1) in
    let th2 =
      if is_word_t || cmr_q_fold_has_word_type t1 then
        (try WORD_REDUCE_CONV t1 with _ -> REFL t1)
      else REFL t1 in
    let t2 = rand (concl th2) in
    let th2b = try cmr_q_val_word_const_conv t2 with _ -> REFL t2 in
    let t2b = rand (concl th2b) in
    let th3 = try cmr_q_norm_conv t2b with _ -> REFL t2b in
    let th_all = TRANS th1 (TRANS th2 (TRANS th2b th3)) in
    if aconv (rand (concl th_all)) t then base else TRANS base th_all
  else base
in
let cmr_q_val_nonneg w =
  let bits = bridge_word_width (type_of w) in
  cmr_q_norm_word_th
    (SPEC w (INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_NONNEG))
in
let cmr_q_val_le_width w =
  let bits = bridge_word_width (type_of w) in
  cmr_q_norm_word_th
    (SPEC w (INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_LE_WIDTH))
in
let cmr_q_word_eq_to_int th =
  let t = concl th in
  if not (is_eq t) then failwith "CMR_Q: word equality expected";
  let (l,r) = dest_eq t in
  let bits = bridge_word_width (type_of l) in
  MP (ISPECL [l; r] (INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_EQ_INT)) th
in
(* T11.146.1: general kernel-certified decomposition of an arbitrary constant
   bit mask into disjoint contiguous runs.  The zero-hypothesis lemmas are
   CMQ_VAL_WORD_AND_MASK_RUNS and its symmetric form; the runtime builder
   specialises them to concrete runs and rewrites the run values to shared
   `word_subword` / `word_ushr` atoms (never a fresh independent variable for
   an already-shared shift or low subword).  Every produced row is a kernel
   theorem of the integer equality `&(val(word_and mask x)) = sum_i c_i *
   &(val(shared_i))`; no task, register, modulus or mask literal is named. *)
let cmr_q_const_ty name ty =
  mk_const(name, List.map (fun tv -> (ty, tv)) (tyvars (get_const_type name)))
in
let cmr_q_mask_runs m bits =
  let two = Num.num_of_int 2 in
  if Num.lt_num m cmr_zero then None else
  let rec go i rem cur acc =
    if i >= bits then
      Some(List.rev (match cur with Some(s,l) -> (s,l)::acc | None -> acc))
    else if Num.eq_num rem cmr_zero then
      Some(List.rev (match cur with Some(s,l) -> (s,l)::acc | None -> acc))
    else
      let q = Num.quo_num rem two in
      let r = Num.mod_num rem two in
      if Num.eq_num r cmr_one then
        (match cur with
         | Some(s,l) -> go (i+1) q (Some(s,l+1)) acc
         | None -> go (i+1) q (Some(i,1)) acc)
      else
        let acc = match cur with Some(s,l) -> (s,l)::acc | None -> acc in
        go (i+1) q None acc in
  match go 0 m None [] with
  | Some rs when rs <> [] -> Some rs
  | _ -> None
in
let cmr_q_mask_runs_to_terms x bits s l =
  let wty = bridge_finty bits in
  mk_comb(mk_comb(cmr_q_const_ty "word_subword" wty, x),
          mk_pair(mk_numeral (Num.num_of_int s),
                  mk_numeral (Num.num_of_int l)))
in
let cmr_q_word_ushr_tm x bits s =
  let wty = bridge_finty bits in
  mk_comb(mk_comb(cmr_q_const_ty "word_ushr" wty, x),
          mk_numeral (Num.num_of_int s))
in
let cmr_q_val_num_tm w =
  let bits = bridge_word_width (type_of w) in
  mk_comb(cmr_q_const_ty "val" (bridge_finty bits), w)
in
let rec cmr_q_strip_conj t =
  if is_binop `(/\):bool->bool->bool` t then
    let (a,b) = dest_binop `(/\):bool->bool->bool` t in
    cmr_q_strip_conj a @ cmr_q_strip_conj b
  else [t]
in
let cmr_q_find_app_const name tm =
  let rec go t =
    if is_comb t && is_const (rator t) &&
       fst (dest_const (rator t)) = name then Some t
    else if is_comb t then
      (match go (rator t) with Some _ as r -> r | None -> go (rand t))
    else if is_abs t then go (snd (dest_abs t))
    else None in
  go tm
in
let cmr_q_mk_in_num x s =
  let c = cmr_q_const_ty "IN" `:num` in
  mk_comb(mk_comb(c, x), s)
in
let cmr_q_nsum_clauses_num =
  INST_TYPE (List.map (fun tv -> (`:num`, tv))
    (type_vars_in_term (concl NSUM_CLAUSES))) NSUM_CLAUSES
in
let cmr_q_mk_set_num terms = mk_setenum(terms, `:num`)
in
(* Expand `nsum s f` over an explicit finite set enumeration without the
   unbounded simplifier: apply NSUM_CLAUSES one insertion at a time, proving
   finiteness and non-membership of the head by kernel ground arithmetic. *)
let rec cmr_q_nsum_expand f s =
  match dest_setenum s with
  | [] ->
      CONV_RULE (DEPTH_CONV BETA_CONV)
        (SPEC f (CONJUNCT1 cmr_q_nsum_clauses_num))
  | x :: rest_terms ->
      let rest = cmr_q_mk_set_num rest_terms in
      let ex_rest = cmr_q_nsum_expand f rest in
      let fin_const = cmr_q_const_ty "FINITE" `:num` in
      let fin = prove(mk_comb(fin_const, rest),
                      REWRITE_TAC[FINITE_INSERT; FINITE_EMPTY]) in
      let nin = prove(mk_neg(cmr_q_mk_in_num x rest),
                      REWRITE_TAC[IN_INSERT; NOT_IN_EMPTY] THEN
                      CONV_TAC (DEPTH_CONV BETA_CONV) THEN
                      TRY (CONV_TAC NUM_REDUCE_CONV) THEN
                      TRY ARITH_TAC) in
      let step =
        MP (SPECL [x; f; rest] (CONJUNCT2 cmr_q_nsum_clauses_num)) fin in
      let step = REWRITE_RULE [EQF_INTRO nin; COND_CLAUSES] step in
      REWRITE_RULE [ex_rest] step
in
(* Convert `&(num_term)` into its integer linear form as a proved equality,
   using the additive/multiplicative numeral distribution in the kernel. *)
let rec cmr_q_num_int_th tm =
  match tm with
  | Comb(Comb(Const("+",_),a),b) when type_of a = `:num` ->
      let (ta, ia) = cmr_q_num_int_th a in
      let (tb, ib) = cmr_q_num_int_th b in
      let h = SYM (ISPECL [a;b] INT_OF_NUM_ADD) in
      let combo = MK_COMB(AP_TERM bridge_int_add_tm ta, tb) in
      (TRANS h combo, mk_binop bridge_int_add_tm ia ib)
  | Comb(Comb(Const("*",_),a),b) when type_of a = `:num` ->
      let (ta, ia) = cmr_q_num_int_th a in
      let (tb, ib) = cmr_q_num_int_th b in
      let h = SYM (ISPECL [a;b] INT_OF_NUM_MUL) in
      let combo = MK_COMB(AP_TERM bridge_int_mul_tm ta, tb) in
      (TRANS h combo, mk_binop bridge_int_mul_tm ia ib)
  | _ ->
      let t = mk_comb(`int_of_num:num->int`, tm) in
      (REFL t, t)
in
(* Build the certified integer row for a constant multi-run mask AND atom.
   Returns (row theorem, run list) or None when the shape is not applicable. *)
let cmr_q_mask_runs_row atom x mask_num const_left =
  try
    let bits = bridge_word_width (type_of x) in
    let mask_low = Num.mod_num mask_num (cmr_q_pow2 bits) in
    if not (Num.eq_num mask_low mask_num) then failwith "high mask bits";
    let runs = match cmr_q_mask_runs mask_low bits with
      | Some rs -> rs | None -> failwith "no runs" in
    let ty = bridge_finty bits in
    let num_tm k = mk_numeral (Num.num_of_int k) in
    let starts = List.map fst runs in
    let r_tm = mk_fset (List.map num_tm starts) in
    let sv = mk_var("cmr_run_s", `:num`) in
    let len_body = List.fold_right (fun (s,l) acc ->
        mk_cond(mk_eq(sv, num_tm s), num_tm l, acc)) runs (num_tm 0) in
    let len_tm = mk_abs(sv, len_body) in
    let lem = if const_left then CMQ_VAL_WORD_AND_MASK_RUNS
              else CMQ_VAL_WORD_AND_MASK_RUNS_SYM in
    let inst_th = SPECL [x; r_tm; len_tm] (INST_TYPE [ty, `:N`] lem) in
    let (ant_t, concl_t) = dest_imp (concl inst_th) in
    let (lhs_t, rhs_t) = dest_eq concl_t in
    let len_eqs = List.map (fun (s,l) ->
        prove(mk_eq(mk_comb(len_tm, num_tm s), num_tm l),
          CONV_TAC (DEPTH_CONV BETA_CONV) THEN
          REWRITE_TAC[COND_CLAUSES] THEN
          CONV_TAC NUM_REDUCE_CONV)) runs in
    let dim_tm = match cmr_q_find_app_const "dimindex" ant_t with
      | Some t -> t | None -> failwith "dimindex" in
    let dim_eq = prove(mk_eq(dim_tm, num_tm bits),
        CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV)) in
    let side_goals = cmr_q_strip_conj ant_t in
    let rec solve_disj_tac (asl,w) =
      let disjs = List.filter (fun (_,th) -> is_disj (concl th)) asl in
      match disjs with
      | (_,h) :: _ ->
          (DISJ_CASES_TAC h THENL [solve_disj_tac; solve_disj_tac]) (asl,w)
      | [] ->
          let eqs = List.filter (fun (_,th) ->
              is_eq (concl th) && is_var (lhs (concl th))) asl in
          (match eqs with
           | (_,h) :: _ -> (SUBST_ALL_TAC h THEN solve_disj_tac) (asl,w)
           | [] ->
               (ASM_REWRITE_TAC (len_eqs @ [dim_eq; COND_CLAUSES]) THEN
                TRY (CONV_TAC (DEPTH_CONV BETA_CONV)) THEN
                TRY ARITH_TAC THEN ASM_REWRITE_TAC[] THEN
                TRY ARITH_TAC THEN TRY (ASM_MESON_TAC[])) (asl,w)) in
    let side_tac i =
      if i = 0 then REWRITE_TAC[FINITE_INSERT; FINITE_EMPTY]
      else REPEAT GEN_TAC THEN REWRITE_TAC[IN_INSERT; NOT_IN_EMPTY] THEN
           REPEAT STRIP_TAC THEN solve_disj_tac in
    let side_ths = List.mapi (fun i g -> prove(g, side_tac i)) side_goals in
    let ant_th = end_itlist CONJ side_ths in
    let num_eq_th = MP inst_th ant_th in
    let w_and = rand lhs_t in
    let mask_tm =
      let word_arg =
        match w_and with
        | Comb(Comb(Const("word_and",_), a), b) ->
            if const_left then a else b
        | _ -> failwith "word_and" in
      (match word_arg with
       | Comb(Const("word",_), n) -> n
       | _ -> failwith "word mask") in
    let mask_eq_th = prove(mk_eq(mask_tm, mk_numeral mask_low),
        SIMP_TAC[NSUM_CLAUSES; FINITE_EMPTY; FINITE_INSERT; IN_INSERT;
                 NOT_IN_EMPTY; COND_CLAUSES; BETA_THM] THEN
        REWRITE_TAC len_eqs THEN CONV_TAC NUM_REDUCE_CONV) in
    let shared_word (s,l) =
      if s = 0 then cmr_q_mask_runs_to_terms x bits s l
      else if s + l = bits then cmr_q_word_ushr_tm x bits s
      else cmr_q_mask_runs_to_terms x bits s l in
    let run_eqs = List.map (fun (s,l) ->
        let lem =
          if s > 0 && s + l = bits then CMQ_VAL_RUN_USHR
          else CMQ_VAL_RUN_SUBWORD in
        let si = SPECL [x; num_tm s; num_tm l]
            (INST_TYPE [ty, `:N`] lem) in
        let (a,_) = dest_imp (concl si) in
        MP si (cmr_q_prove_num_side a)) runs in
    let (rhs_nsum_app, rhs_f_lam) = dest_comb rhs_t in
    let (_, rhs_r_arg) = dest_comb rhs_nsum_app in
    let ex_t = cmr_q_nsum_expand rhs_f_lam rhs_r_arg in
    let eq_rws = List.concat (List.map (fun s ->
        List.map (fun t ->
          if s = t then EQT_INTRO (REFL (num_tm s))
          else EQF_INTRO (prove(mk_neg(mk_eq(num_tm s, num_tm t)),
                                CONV_TAC NUM_REDUCE_CONV))) starts) starts) in
    let pow_rws = List.map (fun s ->
        prove(mk_eq(mk_binop `(EXP):num->num->num` (num_tm 2) (num_tm s),
                    mk_numeral (cmr_q_pow2 s)),
              CONV_TAC NUM_REDUCE_CONV)) starts in
    let terms = List.map (fun (s,l) ->
        mk_binop `(*):num->num->num`
          (mk_numeral (cmr_q_pow2 s))
          (cmr_q_val_num_tm (shared_word (s,l)))) runs in
    let rhs_sum = List.fold_right (fun t acc ->
        mk_binop `(+):num->num->num` t acc) terms (num_tm 0) in
    let rhs_expand_th = prove(mk_eq(rhs_t, rhs_sum),
        REWRITE_TAC [ex_t] THEN
        REWRITE_TAC (eq_rws @ [COND_CLAUSES]) THEN
        REWRITE_TAC run_eqs THEN
        REWRITE_TAC pow_rws THEN
        REFL_TAC) in
    let num_eq2 = TRANS
        (CONV_RULE (LAND_CONV (REWRITE_CONV [mask_eq_th])) num_eq_th)
        rhs_expand_th in
    let int_th0 = AP_TERM `int_of_num:num->int` num_eq2 in
    let (rhs_int_th, _) = cmr_q_num_int_th rhs_sum in
    let int_th = TRANS int_th0 rhs_int_th in
    if aconv (lhand (concl int_th)) atom then Some(int_th, runs)
    else None
  with _ -> None
in
(* Linearise generic word operations into int equalities and tight bounds.
   Returns (equality theorems, (atom, side, value, bound theorem) list). *)
(* T11.146.1: bounded certified BIDIRECTIONAL propagation between integer
   value equalities and word equalities.  Every derived theorem is obtained
   only by kernel inference from the supplied certified theorems; branch-local
   hypotheses on supplied theorems are carried through automatically by MP /
   MK_COMB / TRANS.  The loop is deterministic and bounded in rounds, new
   facts and a fixed atom scan order. *)
let cmr_q_lf_of_eq_th th =
  let t = concl th in
  if is_eq t && type_of (lhand t) = `:int` then
    match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
    | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
    | _ -> None
  else None
in
let cmr_q_lf_is_zero (xs,c) = xs = [] && Num.eq_num c cmr_zero
in
(* Recognise `&(val w) = &n` (either orientation) and return the certified
   number equality `val w = n`, preserving the source theorem's hypotheses. *)
let cmr_q_int_val_eq_info th =
  let parse th0 =
    let t = concl th0 in
    if is_eq t && type_of (lhand t) = `:int` then
      let (l,r) = dest_eq t in
      match l, r with
      | Comb(Const("int_of_num",_), (Comb(Const("val",_), w) as vt)),
        Comb(Const("int_of_num",_), n) when type_of n = `:num` ->
          Some(w, vt, n, th0)
      | _ -> None
    else None in
  match parse th with
  | Some _ as x -> x
  | None -> if is_eq (concl th) then parse (SYM th) else None
in
let cmr_q_val_eq_to_word_eq th =
  match cmr_q_int_val_eq_info th with
  | None -> None
  | Some(w, vt, n_tm, eq_th) ->
      let bits = bridge_word_width (type_of w) in
      let val_eq = EQ_MP (ISPECL [vt; n_tm] INT_OF_NUM_EQ) eq_th in
      let lem = INST_TYPE [bridge_finty bits, `:N`] CMQ_WORD_EQ_OF_VAL in
      let w_eq = MP (SPECL [w; n_tm] lem) val_eq in
      Some(w, n_tm, w_eq)
in
(* Recognise a word equality with one side a closed `word n` and the other a
   non-closed word term; return it oriented as `w = word n`. *)
let cmr_q_word_eq_info th =
  let info th0 =
    let t = concl th0 in
    if is_eq t then
      let (l,r) = dest_eq t in
      let is_word tm =
        try ignore(bridge_word_width (type_of tm)); true with _ -> false in
      let is_closed_word_const tm =
        match tm with
        | Comb(Const("word",_), n) -> frees n = []
        | _ -> false in
      if is_word l && is_word r && frees l <> [] && is_closed_word_const r then
        Some(l, r, th0)
      else if is_word l && is_word r && frees r <> [] &&
              is_closed_word_const l then
        Some(r, l, SYM th0)
      else None
    else None in
  match info th with
  | Some _ as x -> x
  | None -> if is_eq (concl th) then info (SYM th) else None
in
let cmr_q_replace_word_term lhs rhs eq_th tm =
  let rec go t =
    if aconv t lhs then (eq_th, rhs)
    else if is_comb t then
      let (thf, f') = go (rator t) in
      let (tha, a') = go (rand t) in
      let t' = mk_comb(f', a') in
      if aconv t' t then (REFL t, t)
      else (MK_COMB(thf, tha), t')
    else if is_abs t then
      let (v,b) = dest_abs t in
      let (thb, b') = go b in
      if aconv b' b then (REFL t, t)
      else (ABS v thb, mk_abs(v,b'))
    else (REFL t, t) in
  go tm
in
let cmr_q_fold_atom_with_rule atom w lhs rhs rule_th =
  let (weq, w') = cmr_q_replace_word_term lhs rhs rule_th w in
  if aconv w' w then None
  else if frees w' <> [] then None
  else
    let fold = cmr_q_word_const_fold_conv w' in
    let weq_full = TRANS weq fold in
    let bits = bridge_word_width (type_of w) in
    let val_fn = cmr_q_const_ty "val" (bridge_finty bits) in
    let hint = AP_TERM `int_of_num:num->int`
        (AP_TERM val_fn weq_full) in
    let hint_n = cmr_q_norm_th hint in
    if aconv (lhand (concl hint_n)) atom then
      match bridge_lf_of_term (rand (concl hint_n)) with
      | Some([], _) -> Some hint_n
      | _ -> None
    else None
in
let cmr_q_word_eq_to_int_val_eq th =
  match cmr_q_word_eq_info th with
  | Some(w, rhs_word, eqth) when frees rhs_word = [] ->
      let bits = bridge_word_width (type_of w) in
      let val_fn = cmr_q_const_ty "val" (bridge_finty bits) in
      let hint = AP_TERM `int_of_num:num->int`
          (AP_TERM val_fn eqth) in
      let hint_n = cmr_q_norm_th hint in
      (match bridge_lf_of_term (rand (concl hint_n)) with
       | Some([], _) -> Some hint_n
       | _ -> None)
  | _ -> None
in
let cmr_q_feedback_pass max_rounds max_new atoms rows extra_facts =
  let rows_ref = ref rows and extra_ref = ref extra_facts in
  let added = ref 0 in
  let present th =
    let c = concl th in
    List.exists (fun th' -> aconv (concl th') c)
      (List.map fst !rows_ref @ !extra_ref) in
  let add_word th =
    if !added < max_new && not (present th) then begin
      extra_ref := !extra_ref @ [th]; incr added; true
    end else false in
  let add_int th =
    if !added < max_new && not (present th) then
      match cmr_q_lf_of_eq_th th with
      | Some f when not (cmr_q_lf_is_zero f) ->
          rows_ref := !rows_ref @ [(th, f)]; incr added; true
      | _ -> false
    else false in
  let rec round k =
    if k >= max_rounds || !added >= max_new then ()
    else begin
      let before = !added in
      let all0 = List.map fst !rows_ref @ !extra_ref in
      List.iter (fun th ->
          match cmr_q_val_eq_to_word_eq th with
          | Some(_, _, weq) -> ignore(add_word weq)
          | None -> ()) all0;
      let all1 = List.map fst !rows_ref @ !extra_ref in
      List.iter (fun th ->
          match cmr_q_word_eq_to_int_val_eq th with
          | Some ieq -> ignore(add_int ieq)
          | None -> ()) all1;
      let all2 = List.map fst !rows_ref @ !extra_ref in
      let rules = List.fold_left (fun acc th ->
          match cmr_q_word_eq_info th with
          | Some(lhs, rhs, eqth)
              when frees rhs = [] && frees lhs <> [] ->
              if List.exists (fun (l,r,_) -> aconv l lhs && aconv r rhs) acc
              then acc else acc @ [(lhs, rhs, eqth)]
          | _ -> acc) [] all2 in
      List.iter (fun atom ->
          match cmr_q_dest_val_atom atom with
          | Some w when frees w <> [] ->
              List.iter (fun (lhs, rhs, rule_th) ->
                  match cmr_q_fold_atom_with_rule atom w lhs rhs rule_th with
                  | Some eqth -> ignore(add_int eqth)
                  | None -> ()) rules
          | _ -> ()) atoms;
      if !added = before then ()
      else round (k + 1)
    end in
  round 0;
  (!rows_ref, !extra_ref)
in
let cmr_q_linearise_word_ops atoms word_eq_thms =
  let rows = ref [] and bounds = ref [] in
  let add_row th =
    let thn = cmr_q_norm_word_th th in
    let c = concl thn in
    if not (List.exists (fun th' -> aconv (concl th') c) !rows) then
      rows := !rows @ [thn] in
  let add_bound atom side v th =
    let thn = cmr_q_norm_word_th th in
    bounds := !bounds @ [(atom, side, v, thn)] in
  let add_unary_row x =
    match cmr_q_unary_bitval_thm (bridge_word_width (type_of x)) x with
    | None -> ()
    | Some th ->
        (match concl th with
         | Comb(Comb(Const("=",_), lhs), _) ->
             (match cmr_q_dest_val_atom lhs with
              | Some xw when aconv xw x -> add_row th
              | _ -> ())
         | _ -> ()) in
  let add_unary_split_rows x k =
    let bits = bridge_word_width (type_of x) in
    let k_int = try Num.int_of_num (dest_numeral k) with _ -> -1 in
    if k_int <= 0 || k_int > bits then ()
    else match cmr_q_unary_split_info x with
      | None -> ()
      | Some(b, complement) ->
          List.iter add_row (cmr_q_unary_split_thms bits b complement k_int) in
  let split_done = ref [] in
  let register_split x k =
    let bits = bridge_word_width (type_of x) in
    let k_int = try Num.int_of_num (dest_numeral k) with _ -> -1 in
    if k_int <= 0 || k_int > bits then ()
    else if List.exists (fun (x',k') -> aconv x x' && aconv k k') !split_done then ()
    else begin
      let th = cmr_q_imp_inst bits CMQ_VAL_DIVMOD_SUBWORD [x; k] in
      let thn = cmr_q_norm_word_th th in
      let t = concl thn in
      if is_eq t then begin
        let (lhs, rhs) = dest_eq t in
        match rhs with
        | Comb(Comb(Const("int_add",_), mulpart), lo_atom) ->
            (match mulpart with
             | Comb(Comb(Const("int_mul",_), coefv), hi_atom) ->
                 (match cmr_q_dest_val_atom lhs, cmr_q_dest_val_atom hi_atom,
                        cmr_q_dest_val_atom lo_atom with
                  | Some lw, Some hw, Some low when aconv lw x ->
                      add_row thn;
                      add_unary_row x;
                      add_unary_split_rows x k;
                      add_bound hi_atom 0 cmr_zero (cmr_q_val_nonneg hw);
                      add_bound lo_atom 0 cmr_zero (cmr_q_val_nonneg low);
                      let hi_hi_th = cmr_q_norm_word_th
                          (cmr_q_imp_inst bits CMQ_VAL_USHR_HI_INT [x; k]) in
                      (match concl hi_hi_th with
                       | Comb(Comb(Const("int_le",_), hlhs), hrhs)
                           when aconv hlhs hi_atom ->
                           (match bridge_lf_of_term hrhs with
                            | Some([], hv) -> add_bound hi_atom 1 hv hi_hi_th
                            | _ -> ())
                       | _ -> ());
                      let lo_hi_th = cmr_q_norm_word_th
                          (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_HI [x; k]) in
                      (match concl lo_hi_th with
                       | Comb(Comb(Const("int_le",_), llhs), lrhs)
                           when aconv llhs lo_atom ->
                           (match bridge_lf_of_term lrhs with
                            | Some([], lv) -> add_bound lo_atom 1 lv lo_hi_th
                            | _ -> ())
                       | _ -> ());
                      split_done := (x, k) :: !split_done
                  | _ -> ())
             | _ -> ())
        | _ -> ()
      end
    end in
  let bits_of w = bridge_word_width (type_of w) in
  let mask_row atom x maskw m const_left =
    let handled = ref false in
    (match cmr_q_elim_mask_exponent m (bits_of x) with
     | None -> ()
     | Some k ->
         (try
            let ktm = mk_numeral (Num.num_of_int k) in
            let lem = if const_left then CMQ_VAL_MASK_LOW_HALF
                      else CMQ_VAL_MASK_LOW_HALF_SYM in
            let th = cmr_q_norm_word_th (cmr_q_imp_inst (bits_of x) lem [x; ktm]) in
            if is_eq (concl th) then begin
              let (lhs, _) = dest_eq (concl th) in
              if aconv lhs atom then begin
                add_row th;
                register_split x ktm;
                handled := true
              end
            end
          with _ -> ()));
    if not !handled then
      (match cmr_q_mask_runs_row atom x m const_left with
       | Some(th, runs) ->
           add_row th;
           List.iter (fun (s,l) ->
               if s = 0 && l > 0 && l <= bits_of x then
                 register_split x (mk_numeral (Num.num_of_int l))
               else if s > 0 && s + l = bits_of x then
                 register_split x (mk_numeral (Num.num_of_int s))
             ) runs
       | None -> ()) in
  let or_mask_spec w1 w2 =
    let bits = bits_of w1 in
    if bits_of w2 <> bits then None
    else
      let spec t =
        match cmr_q_word_const t with
        | Some m ->
            (match cmr_q_elim_high_mask_exponent m bits with
             | Some k -> Some(k, false)
             | None -> None)
        | None ->
            (match cmr_q_word_not_const t with
             | Some m ->
                 (match cmr_q_elim_not_mask_exponent m bits with
                  | Some k -> Some(k, true)
                  | None -> None)
             | None -> None) in
      match spec w1, spec w2 with
      | Some(k, is_not), None -> Some(w2, k, is_not, true)
      | None, Some(k, is_not) -> Some(w1, k, is_not, false)
      | _ -> None in
  let or_mask_lemma is_not const_left =
    match is_not, const_left with
    | false, true -> CMQ_VAL_WORD_OR_HIGH_MASK_SYM
    | false, false -> CMQ_VAL_WORD_OR_HIGH_MASK
    | true, true -> CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM
    | true, false -> CMQ_VAL_WORD_OR_HIGH_MASK_NOT in
  let or_mask_row atom w1 w2 =
    match or_mask_spec w1 w2 with
    | None -> ()
    | Some(x, k, is_not, const_left) ->
        (try
           let bits = bits_of x in
           let ktm = mk_numeral (Num.num_of_int k) in
           let lem = or_mask_lemma is_not const_left in
           let th = cmr_q_norm_word_th (cmr_q_imp_inst bits lem [x; ktm]) in
           if is_eq (concl th) then begin
             let (lhs, _) = dest_eq (concl th) in
             if aconv lhs atom then begin
               add_row th;
               register_split x ktm
             end
           end
         with _ -> ()) in
  List.iter (fun atom ->
      match cmr_q_dest_val_atom atom with
      | None -> ()
      | Some w ->
          add_unary_row w;
          (match cmr_q_word_binary "word_and" w with
           | Some(w1, w2) ->
               (match cmr_q_word_const w1, cmr_q_word_const w2 with
                | Some m, _ -> mask_row atom w2 w1 m true
                | None, Some m -> mask_row atom w1 w2 m false
                | None, None -> ())
           | None ->
               (match cmr_q_word_binary "word_or" w with
                | Some(w1, w2) -> or_mask_row atom w1 w2
                | None ->
               (match cmr_q_word_subword w with
                | Some(jw, ki, li) ->
                    (match cmr_q_word_binary "word_join" jw with
                     | Some(h, l) ->
                         (try
                            let kv = dest_numeral ki and lv = dest_numeral li in
                            let bits = bits_of h in
                            if bits_of l = bits &&
                               not (cmr_q_is_word_const h || cmr_q_is_word_const l) &&
                               Num.eq_num lv (Num.num_of_int bits) &&
                               Num.le_num kv (Num.num_of_int bits)
                            then begin
                              let th = cmr_q_norm_word_th
                                  (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ki]) in
                              let (lhs,_) = dest_eq (concl th) in
                              if aconv lhs atom then begin
                                add_row th;
                                register_split h ki;
                                register_split l ki
                              end
                            end
                            else begin
                              (* plain low-subword atom *)
                              match cmr_q_word_subword w with
                              | Some(x, i, l) ->
                                  (try
                                     if Num.eq_num (dest_numeral i) cmr_zero &&
                                        Num.le_num (dest_numeral l) (Num.num_of_int (bits_of x))
                                     then register_split x l
                                   with _ -> ())
                              | None -> ()
                            end
                          with _ -> ())
                     | None ->
                         (match cmr_q_word_subword w with
                          | Some(x, i, l) ->
                              (try
                                 if Num.eq_num (dest_numeral i) cmr_zero &&
                                    Num.le_num (dest_numeral l) (Num.num_of_int (bits_of x))
                                 then register_split x l
                               with _ -> ())
                          | None -> ()))
                | None ->
                    (match cmr_q_word_shift "word_ushr" w with
                     | Some(x, k) ->
                         (try
                            if Num.le_num (dest_numeral k) (Num.num_of_int (bits_of x))
                            then register_split x k
                          with _ -> ())
                     | None -> ()))))
    ) atoms;
  (* Word equality theorems from the context. *)
  let handle_shl eq_th op_word other =
    match cmr_q_word_shift "word_shl" op_word with
    | Some(x, k) ->
        (try
           let bits = bits_of x in
           let kv = dest_numeral k in
           if Num.eq_num (Num.mult_num (Num.num_of_int 2) kv)
                 (Num.num_of_int bits) then begin
             let th_val = cmr_q_norm_word_th
                 (cmr_q_imp_inst bits CMQ_VAL_SHL_LOW [x; k]) in
             let th_eq_int = cmr_q_word_eq_to_int eq_th in
             let th_row = TRANS (SYM th_eq_int) th_val in
             add_row th_row;
             register_split x k
           end
         with _ -> ())
    | None -> () in
  let handle_ushr eq_th op_word other =
    match cmr_q_word_shift "word_ushr" op_word with
    | Some(x, k) ->
        (try
           let bits = bits_of x in
           if Num.le_num (dest_numeral k) (Num.num_of_int bits) then begin
             let th_eq_int = cmr_q_word_eq_to_int eq_th in
             add_row (SYM th_eq_int);
             register_split x k
           end
         with _ -> ())
    | None -> () in
  let handle_join_subword eq_th op_word other =
    match cmr_q_word_subword op_word with
    | Some(jw, ki, li) ->
        (match cmr_q_word_binary "word_join" jw with
         | Some(h, l) ->
             (try
                let bits = bits_of h in
                let kv = dest_numeral ki and lv = dest_numeral li in
                if bits_of l = bits &&
                   not (cmr_q_is_word_const h) && not (cmr_q_is_word_const l) &&
                   Num.eq_num lv (Num.num_of_int bits) &&
                   Num.le_num kv (Num.num_of_int bits)
                then begin
                  let th_val = cmr_q_norm_word_th
                      (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ki]) in
                  let th_eq_int = cmr_q_word_eq_to_int eq_th in
                  let th_row = TRANS (SYM th_eq_int) th_val in
                  add_row th_row;
                  register_split h ki;
                  register_split l ki
                end
              with _ -> ())
         | None -> ())
    | None -> () in
  let handle_mask eq_th op_word other =
    match cmr_q_word_binary "word_and" op_word with
    | Some(w1, w2) ->
        (match cmr_q_word_const w1, cmr_q_word_const w2 with
         | Some m, _ | None, Some m ->
             let x = if cmr_q_is_word_const w1 then w2 else w1 in
             let const_left = cmr_q_is_word_const w1 in
             (try
                match cmr_q_elim_mask_exponent m (bits_of x) with
                | None -> ()
                | Some k ->
                    let ktm = mk_numeral (Num.num_of_int k) in
                    let lem = if const_left then CMQ_VAL_MASK_LOW_HALF
                              else CMQ_VAL_MASK_LOW_HALF_SYM in
                    let th_val = cmr_q_norm_word_th
                        (cmr_q_imp_inst (bits_of x) lem [x; ktm]) in
                    let th_eq_int = cmr_q_word_eq_to_int eq_th in
                    let th_row = TRANS (SYM th_eq_int) th_val in
                    add_row th_row;
                    register_split x ktm
              with _ -> ())
         | _ -> ())
    | None -> () in
  let handle_or_mask eq_th op_word other =
    match cmr_q_word_binary "word_or" op_word with
    | Some(w1, w2) ->
        (match or_mask_spec w1 w2 with
         | None -> ()
         | Some(x, k, is_not, const_left) ->
             (try
                let bits = bits_of x in
                let ktm = mk_numeral (Num.num_of_int k) in
                let lem = or_mask_lemma is_not const_left in
                let th_val = cmr_q_norm_word_th
                    (cmr_q_imp_inst bits lem [x; ktm]) in
                let th_eq_int = cmr_q_word_eq_to_int eq_th in
                let th_row = TRANS (SYM th_eq_int) th_val in
                add_row th_row;
                register_split x ktm
              with _ -> ()))
    | None -> () in
  List.iter (fun th ->
      let t = concl th in
      let is_word_eq =
        is_eq t &&
        (try ignore(bridge_word_width (type_of (lhand t))); true with _ -> false) in
      if is_word_eq then begin
        let (l,r) = dest_eq t in
        let orient op_test =
          if op_test l then Some(th, l, r)
          else if op_test r then Some(SYM th, r, l)
          else None in
        let is_shl x =
          match cmr_q_word_shift "word_shl" x with Some _ -> true | None -> false in
        let is_ushr x =
          match cmr_q_word_shift "word_ushr" x with Some _ -> true | None -> false in
        let is_join_sub x =
          match cmr_q_word_subword x with
          | Some(jw,_,_) -> (match cmr_q_word_binary "word_join" jw with Some _ -> true | None -> false)
          | None -> false in
        let is_mask x =
          match cmr_q_word_binary "word_and" x with
          | Some(a,b) -> cmr_q_is_word_const a || cmr_q_is_word_const b
          | None -> false in
        let is_or_mask x =
          let is_not_const t = match cmr_q_word_not_const t with Some _ -> true | None -> false in
          match cmr_q_word_binary "word_or" x with
          | Some(a,b) -> cmr_q_is_word_const a || cmr_q_is_word_const b ||
                         is_not_const a || is_not_const b
          | None -> false in
        let handle_one = ref false in
        (match orient is_shl with
         | Some(th',op,other) -> handle_shl th' op other; handle_one := true
         | None -> ());
        if not !handle_one then
          (match orient is_join_sub with
           | Some(th',op,other) -> handle_join_subword th' op other; handle_one := true
           | None -> ());
        if not !handle_one then
          (match orient is_mask with
           | Some(th',op,other) -> handle_mask th' op other; handle_one := true
           | None -> ());
        if not !handle_one then
          (match orient is_or_mask with
           | Some(th',op,other) -> handle_or_mask th' op other; handle_one := true
           | None -> ());
        if not !handle_one then
          (match orient is_ushr with
           | Some(th',op,other) -> handle_ushr th' op other; handle_one := true
           | None -> ())
      end) word_eq_thms;
  (* ---- Compositional word normalisation pass (T11.145.2). ---- *)
  (* The exact unary bitval-mask rows already handle word_neg/word_not of
     `word(bitval b)` compositions; keep those canonical and add the
     general rules only for atoms outside that special family. *)
  let unary_bitval_row_atom th =
    match concl th with
    | Comb(Comb(Const("=",_),l), _) ->
        (match cmr_q_dest_val_atom l with
         | Some w -> cmr_q_unary_bitval_thm (bits_of w) w <> None
         | None -> false)
    | _ -> false in
  let add_complement_row x =
    if frees x <> [] then
      try
        let bits = bits_of x in
        let th = cmr_q_imp_inst bits CMQ_VAL_WORD_NOT_GEN [x] in
        if not (unary_bitval_row_atom th) then add_row th
      with _ -> () in
  let add_shl_rows x k =
    try
      let bits = bits_of x in
      let k_int = Num.int_of_num (dest_numeral k) in
      if frees x <> [] && k_int >= 0 && k_int <= bits then begin
        let ktm = mk_numeral (Num.num_of_int k_int) in
        (try add_row (cmr_q_imp_inst bits CMQ_VAL_SHL_SUBWORD_GEN [x; ktm])
         with _ -> ());
        (try add_row (cmr_q_imp_inst bits CMQ_VAL_SHL_USHR_RECON [x; ktm])
         with _ -> ());
        register_split x ktm
      end
    with _ -> () in
  let add_xor_row a b =
    if frees a <> [] || frees b <> [] then
      try
        let bits = bits_of a in
        if bits_of b = bits then
          add_row (cmr_q_imp_inst bits CMQ_VAL_WORD_ADD_AND_XOR_INT [a; b])
      with _ -> () in
  let add_sub_row a b =
    if frees a <> [] || frees b <> [] then
      try
        let bits = bits_of a in
        if bits_of b = bits then
          add_row (cmr_q_imp_inst bits CMQ_VAL_WORD_SUB_BORROW [a; b])
      with _ -> () in
  let add_neg_row a =
    if frees a <> [] then
      try
        let bits = bits_of a in
        let th = cmr_q_imp_inst bits CMQ_VAL_WORD_NEG_INT [a] in
        if not (unary_bitval_row_atom th) then add_row th
      with _ -> () in
  let finty_of_term t =
    match type_of t with
    | Tyapp("word",[n]) -> n
    | _ -> failwith "not a word" in
  let add_join_row w a b =
    try
      let wa = bits_of a and wb = bits_of b and wr = bits_of w in
      if wr = wa + wb && (frees a <> [] || frees b <> []) then begin
        let th = INST_TYPE
            [finty_of_term a, `:M`; finty_of_term b, `:N`;
             finty_of_term w, `:P`] CMQ_VAL_WORD_JOIN_INT in
        let th = SPECL [a; b] th in
        let side = fst (dest_imp (concl th)) in
        let th = cmr_q_norm_word_th (MP th (cmr_q_prove_num_side side)) in
        add_row th
      end
    with _ -> () in
  let add_subword_rows w x ki li =
    try
      let bits_x = bits_of x and bits_w = bits_of w in
      let kv = dest_numeral ki and lv = dest_numeral li in
      let k_int = Num.int_of_num kv and l_int = Num.int_of_num lv in
      if k_int = 0 && l_int >= 0 && l_int <= bits_x && frees x <> [] then
        register_split x (mk_numeral (Num.num_of_int l_int));
      if bits_x = bits_w && k_int >= 0 && l_int >= 0 &&
         k_int + l_int >= bits_x && frees x <> [] then begin
        let thw = cmr_q_imp_inst bits_x WORD_SUBWORD_AS_USHR [x; ki; li] in
        add_row (cmr_q_word_eq_to_int thw)
      end
    with _ -> () in
  let seen_word = ref [] in
  let collected = ref [] in
  let mark_word w =
    if List.exists (aconv w) !seen_word then false
    else (seen_word := w :: !seen_word; collected := w :: !collected; true) in
  let rec walk_term t =
    if (try ignore(bridge_word_width (type_of t)); true with _ -> false)
    then walk_word t
    else if is_comb t then begin
      walk_term (rator t);
      walk_term (rand t)
    end else if is_abs t then
      walk_term (snd (dest_abs t))
    else ()
  and walk_word w =
    if mark_word w then begin
      let rec walk_args u =
        if is_comb u then begin
          let (f,a) = dest_comb u in
          walk_term a; walk_args f
        end else if is_abs u then walk_args (snd (dest_abs u)) else () in
      walk_args w
    end in
  List.iter (fun atom ->
      match cmr_q_dest_val_atom atom with
      | Some w -> walk_word w
      | None -> ()) atoms;
  List.iter (fun th ->
      let t = concl th in
      if is_eq t &&
         (try ignore(bridge_word_width (type_of (lhand t))); true with _ -> false)
      then walk_term (lhand t)
    ) word_eq_thms;
  (* Complement rows are added before the other new rows so that, after
     the final reversal, the shift rows precede the complement row in the
     elimination basis: a shift row may introduce the complemented word
     value that the complement row then eliminates. *)
  List.iter (fun w ->
      match cmr_q_word_not_operand w with
      | Some x -> add_complement_row x
      | None -> ()) !collected;
  List.iter (fun w ->
      (match cmr_q_word_shift "word_shl" w with
       | Some(x,k) -> add_shl_rows x k
       | None -> ());
      (match cmr_q_word_shift "word_ushr" w with
       | Some(x,k) ->
           (try
              let bits = bits_of x in
              let k_int = Num.int_of_num (dest_numeral k) in
              if frees x <> [] && k_int >= 0 && k_int <= bits then begin
                let j = bits - k_int in
                let jtm = mk_numeral (Num.num_of_int j) in
                add_shl_rows x jtm;
                register_split x k
              end
            with _ -> ())
       | None -> ());
      (match cmr_q_word_binary "word_xor" w with
       | Some(a,b) -> add_xor_row a b
       | None -> ());
      (match cmr_q_word_binary "word_sub" w with
       | Some(a,b) -> add_sub_row a b
       | None -> ());
      (match w with
       | Comb(Const("word_neg",_), a) -> add_neg_row a
       | _ -> ());
      (match cmr_q_word_binary "word_join" w with
       | Some(a,b) -> add_join_row w a b
       | None -> ());
      (match cmr_q_word_subword w with
       | Some(x,ki,li) -> add_subword_rows w x ki li
       | None -> ())
    ) !collected;
  (List.rev !rows, List.rev !bounds)
in
(* Derive linear product upper bounds from nonlinear decoded product rows
   `K * val h + val l = val u * val v' with K = 2^(word width of a factor). *)
let cmr_q_parse_scaled_sum t =
  match t with
  | Comb(Comb(Const("int_add",_), a), b) ->
      let scaled = match a with
        | Comb(Comb(Const("int_mul",_), c), h) ->
            (match bridge_lf_num c with Some K -> Some(K, h, b) | None -> None)
        | _ -> None in
      (match scaled with
       | Some _ -> scaled
       | None ->
           (match b with
            | Comb(Comb(Const("int_mul",_), c), h) ->
                (match bridge_lf_num c with Some K -> Some(K, h, a) | None -> None)
            | _ -> None))
  | _ -> None
in
let cmr_q_parse_val_product t =
  match t with
  | Comb(Comb(Const("int_mul",_), a), b) ->
      (match cmr_q_dest_val_atom a, cmr_q_dest_val_atom b with
       | Some wa, Some wb -> Some(a, wa, b, wb)
       | _ -> None)
  | _ -> None
in
let cmr_q_derive_product_bounds asl_thms =
  let facts = ref [] in
  let add_fact th =
    let thn = cmr_q_norm_th th in
    if not (List.exists (fun th' -> aconv (concl th') (concl thn)) !facts) then
      facts := !facts @ [thn] in
  List.iter (fun th ->
      let t = concl th in
      if is_eq t && type_of (lhand t) = `:int` then begin
        let (l, r) = dest_eq t in
        let parsed =
          match cmr_q_parse_scaled_sum l, cmr_q_parse_val_product r with
          | Some(K, h, lo), Some(u, wu, v, wv) -> Some(K, h, lo, u, wu, v, wv, th)
          | _ ->
              (match cmr_q_parse_scaled_sum r, cmr_q_parse_val_product l with
               | Some(K, h, lo), Some(u, wu, v, wv) -> Some(K, h, lo, u, wu, v, wv, SYM th)
               | _ -> None) in
        match parsed with
        | None -> ()
        | Some(K, h, lo, u, wu, v, wv, eq_th) ->
            (* check the scaled term is K * h (constant on the left) *)
            let scaled_ok =
              match lhand (concl eq_th) with
              | Comb(Comb(Const("int_add",_), st), _) ->
                  (match st with
                   | Comb(Comb(Const("int_mul",_), c), hh) ->
                       (match bridge_lf_num c with
                        | Some K' -> Num.eq_num K' K && aconv hh h
                        | None -> false)
                   | _ -> false)
              | _ -> false in
            if scaled_ok then begin
              let try_direction oriented_th u_atom w_u v_atom w_v =
                let bits = bridge_word_width (type_of w_u) in
                if Num.eq_num K (cmr_q_pow2 bits) then begin
                  try
                    let u_le_th = cmr_q_val_le_width w_u in
                    let u_bound =
                      match concl u_le_th with
                      | Comb(Comb(Const("int_le",_), ul), ur)
                          when aconv ul u_atom -> Some ur
                      | _ -> None in
                    match u_bound with
                    | None -> ()
                    | Some btm ->
                        let v_nonneg = cmr_q_val_nonneg w_v in
                        let lem = ISPECL
                            [bridge_int_lit K; h; lo; u_atom; v_atom; btm]
                            CMQ_PROD_BOUND in
                        let th1 = MP lem oriented_th in
                        let th2 = MP th1 v_nonneg in
                        let th3 = MP th2 u_le_th in
                        add_fact th3
                  with _ -> ()
                end in
              let eq_comm = CONV_RULE
                  (RAND_CONV (ONCE_REWRITE_CONV [INT_MUL_SYM])) eq_th in
              try_direction eq_th u wu v wv;
              try_direction eq_comm v wv u wu
            end
      end) asl_thms;
  !facts
in
(* Generic bitwise-AND linearisation.  For every `word_and x y` atom whose
   operands are not word constants, add the exact integer identity
   `val x + val y = val(word_and x y) + val(word_or x y)` and the two
   monotonicity bounds `val(word_and x y) <= val x`, `<= val y`.  Word-or
   atoms receive their normal word-width bounds in the table.  No task,
   register, modulus or atom name is inspected. *)
let cmr_q_word_and_linearise atoms =
  let rows = ref [] and facts = ref [] in
  let add_row th =
    let c = concl th in
    if not (List.exists (fun th2 -> aconv (concl th2) c) !rows) then
      rows := !rows @ [th] in
  let add_fact th =
    let c = concl th in
    if not (List.exists (fun th2 -> aconv (concl th2) c) !facts) then
      facts := !facts @ [th] in
  let val_atom w =
    let bits = bridge_word_width (type_of w) in
    let theta = List.map (fun tv -> (bridge_finty bits, tv))
        (tyvars (get_const_type "val")) in
    mk_comb(`int_of_num:num->int`, mk_comb(mk_const("val", theta), w)) in
  let is_const t = cmr_q_is_word_const t in
  let is_and t =
    match cmr_q_word_binary "word_and" t with Some _ -> true | None -> false in
  let rec leaves w =
    match cmr_q_word_binary "word_and" w with
    | Some(a,b) when not (is_const a || is_const b) -> leaves a @ leaves b
    | _ -> [w] in
  let rec prove_le w l =
    if aconv w l then ISPEC (val_atom l) INT_LE_REFL
    else
      match cmr_q_word_binary "word_and" w with
      | Some(a,b) when not (is_const a || is_const b) ->
          let bits = bridge_word_width (type_of a) in
          let inst = INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_WORD_AND_LE in
          let conj = SPECL [a;b] inst in
          let in_a = List.exists (fun lf -> aconv lf l) (leaves a) in
          let h = if in_a then CONJUNCT1 conj else CONJUNCT2 conj in
          let other = if in_a then a else b in
          if aconv other l then h
          else MP (ISPECL [val_atom w; val_atom other; val_atom l] INT_LE_TRANS)
                 (CONJ h (prove_le other l))
      | _ -> ISPEC (val_atom w) INT_LE_REFL in
  let rec process w =
    match cmr_q_word_binary "word_and" w with
    | Some(a,b) when not (is_const a || is_const b) ->
        process a; process b;
        let bits = bridge_word_width (type_of a) in
        let inst = INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_WORD_ADD_AND_OR in
        add_row (SPECL [a;b] inst);
        List.iter (fun l -> add_fact (prove_le w l)) (leaves w)
    | _ -> () in
  List.iter (fun atom ->
      match cmr_q_dest_val_atom atom with
      | Some w when is_and w -> process w
      | _ -> ()) atoms;
  (!rows, !facts)
in
(* END CMR_QUOT_STANDALONE *)

let cmr_val_hi_le atom w =
  if type_of w = `:int64` then ISPEC w CMR_VAL_HI_64
  else begin
    let bits = bridge_word_width (type_of w) in
    let hi = Num.sub_num (cmr_pow2 bits) cmr_one in
    let h = cmr_norm_th (BRIDGE_BOUND_VAL_HI w) in
    let goal = mk_binop `(<=):int->int->bool` atom (bridge_int_lit hi) in
    let th = cmr_prove_imps "cmr_val_hi_le" [h] goal in
    MP th h
  end
in
(* bounds table: atom -> (lower option, upper option), each (value, theorem).
   Lower theorem proves `lit v <= atom`; upper theorem proves `atom <= lit v`. *)

let cmr_tbl_find tbl t =
  try snd (List.find (fun (u,_) -> aconv u t) tbl)
  with Not_found -> (None,None)
in
let cmr_tbl_set tbl t e =
  (t,e) :: List.filter (fun (u,_) -> not (aconv u t)) tbl
in
let cmr_initial_tbl atoms =
  List.fold_left (fun tbl t ->
    match t with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
        let lo = (cmr_zero, BRIDGE_BOUND_NONNEG t) in
        let hi = (cmr_one, BRIDGE_BOUND_BITVAL_HI t) in
        cmr_tbl_set tbl t (Some lo, Some hi)
    | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) ->
        let bits = bridge_word_width (type_of w) in
        let hi_v = Num.sub_num (cmr_pow2 bits) cmr_one in
        let lo = (cmr_zero, BRIDGE_BOUND_NONNEG t) in
        let hi = (hi_v, cmr_val_hi_le t w) in
        cmr_tbl_set tbl t (Some lo, Some hi)
    | Comb(Const("int_of_num",_),_) ->
        let lo = (cmr_zero, BRIDGE_BOUND_NONNEG t) in
        cmr_tbl_set tbl t (Some lo, None)
    | _ -> tbl) [] atoms
in
let cmr_contra_ref = ref (None : thm option)
in
let cmr_bound_tgt atom side v =
  if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) atom
  else BRIDGE_INT_LE atom (bridge_int_lit v)
in
let cmr_prove_bound atom ths side v =
  let goal = cmr_bound_tgt atom side v in
  let th = cmr_prove_imps "cmr_prove_bound" ths goal in
  List.fold_left (fun acc h -> MP acc h) th ths
in
let cmr_contradiction lo_th hi_th lo hi =
  if not (Num.lt_num hi lo) then failwith "cmr_contradiction: not contradictory" else
  let th = cmr_prove_imps "cmr_contradiction" [lo_th; hi_th] `F` in
  let fth = List.fold_left (fun acc h -> MP acc h) th [lo_th; hi_th] in
  cmr_contra_ref := Some fth;
  failwith "CMR_REAL_CONTRADICTION"
in
(* bounds of the rest of a row on one side; side 0 = lower, 1 = upper. *)
let cmr_rest_bounds tbl xs c a side =
  List.fold_left (fun acc (x,k) ->
    if aconv x a || Num.eq_num k cmr_zero then acc else
    match acc with
    | None -> None
    | Some (v,ths) ->
        let (lo,hi) = cmr_tbl_find tbl x in
        let positive = Num.lt_num cmr_zero k in
        let needs_lo = if side = 0 then positive else not positive in
        let bnd = if needs_lo then lo else hi in
        (match bnd with
         | None -> None
         | Some(bv,bth) ->
             Some(Num.add_num v (Num.mult_num k bv), bth :: ths)))
    (Some(c,[])) xs
in
let cmr_try_row tbl th (xs,c) changed =
  List.fold_left (fun tbl (a,k) ->
    if Num.eq_num k cmr_zero then tbl else
    let rest_lo = cmr_rest_bounds tbl xs c a 0 in
    let rest_hi = cmr_rest_bounds tbl xs c a 1 in
    let tbl = ref tbl in
    (* lower bound on a *)
    let tbl = match rest_lo, rest_hi with
      | Some(rlo,rlo_ths), Some(rhi,rhi_ths) ->
          let positive = Num.lt_num cmr_zero k in
          let (qlo,lo_ths) = if positive then
              (Num.div_num (Num.minus_num rhi) k, rhi_ths)
            else
              (Num.div_num (Num.minus_num rlo) k, rlo_ths) in
          let (qhi,hi_ths) = if positive then
              (Num.div_num (Num.minus_num rlo) k, rlo_ths)
            else
              (Num.div_num (Num.minus_num rhi) k, rhi_ths) in
          let alo = Num.ceiling_num qlo and ahi = Num.floor_num qhi in
          let (lo_cur,hi_cur) = cmr_tbl_find !tbl a in
          let tbl1 =
            match lo_cur with
            | Some(lv,_) when Num.le_num alo lv ->
                (match hi_cur with
                 | Some(hv,hth) when Num.lt_num hv alo ->
                     let lo_th = cmr_prove_bound a (th :: lo_ths) 0 alo in
                     cmr_contradiction lo_th hth alo hv
                 | _ -> !tbl)
            | _ ->
                let lo_th = cmr_prove_bound a (th :: lo_ths) 0 alo in
                (match hi_cur with
                 | Some(hv,hth) when Num.lt_num hv alo ->
                     cmr_contradiction lo_th hth alo hv
                 | _ -> ());
                changed := true;
                let (l0,h0) = cmr_tbl_find !tbl a in
                cmr_tbl_set !tbl a (Some(alo,lo_th), h0) in
          let (lo_cur2,hi_cur2) = cmr_tbl_find tbl1 a in
          let tbl2 =
            match hi_cur2 with
            | Some(hv,_) when Num.le_num hv ahi ->
                (match lo_cur2 with
                 | Some(lv,lth) when Num.lt_num ahi lv ->
                     let hi_th = cmr_prove_bound a (th :: hi_ths) 1 ahi in
                     cmr_contradiction lth hi_th lv ahi
                 | _ -> tbl1)
            | _ ->
                let hi_th = cmr_prove_bound a (th :: hi_ths) 1 ahi in
                (match lo_cur2 with
                 | Some(lv,lth) when Num.lt_num ahi lv ->
                     cmr_contradiction lth hi_th lv ahi
                 | _ -> ());
                changed := true;
                let (l1,_) = cmr_tbl_find tbl1 a in
                cmr_tbl_set tbl1 a (l1, Some(ahi,hi_th)) in
          tbl2
      | _ -> !tbl in
    tbl) tbl xs
in
let cmr_propagate rows tbl0 =
  let rec loop tbl it =
    if it > 1000 then failwith "cmr_propagate: iteration limit" else
    let changed = ref false in
    let tbl' = List.fold_left (fun tbl (th,form) ->
        cmr_try_row tbl th form changed) tbl rows in
    if !changed then loop tbl' (it+1) else tbl'
  in loop tbl0 0
in
let cmr_initial_rows asl =
  List.filter_map (fun (_,th) ->
    match bridge_lf_row_of_thm th with
    | Some f when not (cmr_lf_zero f) -> Some(th,f)
    | _ -> None) asl
in
let cmr_collect_atoms rows =
  setify (List.concat (List.map (fun (_,(xs,_)) -> List.map fst xs) rows))
in
let cmr_forced_eqs tbl atoms =
  List.filter_map (fun a ->
    let (lo,hi) = cmr_tbl_find tbl a in
    match lo,hi with
    | Some(lv,lth), Some(hv,hth) when Num.eq_num lv hv ->
        let goal = mk_eq(a, bridge_int_lit lv) in
        let th = cmr_linear_cert_prove [lth; hth] goal in
        let eqth = List.fold_left (fun acc h -> MP acc h) th [lth; hth] in
        Some(a,lv,eqth)
    | _ -> None) atoms
in
(* Solver: express goal form as a rational linear combination of row forms. *)
let cmr_combo_addc xs key k =
  if Num.eq_num k cmr_zero then xs else
  let rec go acc = function
    | [] -> List.rev ((key,k)::acc)
    | (s,j)::rest when s = key ->
        let j' = Num.add_num j k in
        if Num.eq_num j' cmr_zero then List.rev_append acc rest
        else List.rev_append acc ((s,j')::rest)
    | p::rest -> go (p::acc) rest in
  go [] xs
in
let cmr_combo_add xs ys =
  List.fold_left (fun a (k,j) -> cmr_combo_addc a k j) xs ys
in
let cmr_combo_scale k xs =
  if Num.eq_num k cmr_zero then []
  else List.map (fun (i,j) -> (i, Num.mult_num k j)) xs
in
let cmr_solve_linear goal rows =
  let reduce f cb basis =
    List.fold_left (fun (f,cb) (p,bf,bcb) ->
        let coeff = bridge_lf_coeff p (fst f) in
        if Num.eq_num coeff cmr_zero then (f,cb) else
        let pc = bridge_lf_coeff p (fst bf) in
        if Num.eq_num pc cmr_zero then (f,cb) else
        let alpha = Num.div_num coeff pc in
        let f' = bridge_lf_add f (bridge_lf_scale (Num.minus_num alpha) bf) in
        let cb' = cmr_combo_add cb
                    (cmr_combo_scale (Num.minus_num alpha) bcb) in
        (f',cb')) (f,cb) basis in
  let basis = ref [] in
  List.iteri (fun i f ->
      let (fr,cr) = reduce f [(i, cmr_one)] !basis in
      if not (cmr_lf_zero fr) then begin
        let pivot = fst (List.hd (fst fr)) in
        basis := !basis @ [(pivot,fr,cr)]
      end) rows;
  let (res,cb) = reduce goal [] !basis in
  if not (cmr_lf_zero res) then
    failwith "CMR_REAL: target is not in the linear span of decoded rows";
  let lcm a b =
    if Num.eq_num a cmr_zero || Num.eq_num b cmr_zero then cmr_zero
    else let g = gcd_num a b in Num.div_num (Num.mult_num a b) g in
  let den = List.fold_left (fun acc (_,q) ->
      let (_,d) = numdom q in lcm acc (Num.abs_num d)) cmr_one cb in
  List.filter_map (fun (i,q) ->
      let (n,d) = numdom q in
      let w = Num.mult_num n (Num.div_num den d) in
      if Num.eq_num w cmr_zero then None
      else if not (Num.is_integer_num w) then
        failwith "CMR_REAL: non-integral certificate weight"
      else Some(i,w)) cb
in
(* Unit elimination for the quotient residual (port of the offline model). *)
let cmr_unit_elim target rows free =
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
            if Num.eq_num (Num.abs_num k) cmr_one &&
               not (choose_pivot a) then Some a else None) d in
        if cands <> [] then begin
          let in_cur a = not (Num.eq_num (bridge_lf_coeff a (fst !cur)) cmr_zero) in
          let appears_elsewhere a =
            List.exists (fun (d2,_) ->
              (d2 != d) && not (Num.eq_num (bridge_lf_coeff a d2) cmr_zero)) !rs in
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
        if not (Num.eq_num ka cmr_zero) then begin
          let cur_wo = (List.filter (fun (x,_) -> not (aconv x a)) (fst !cur), snd !cur) in
          cur := bridge_lf_add cur_wo (bridge_lf_scale ka expr)
        end;
        let newrs = List.mapi (fun rj rowj ->
            if rj = rindex then None else
            let (dj,cj) = rowj in
            let ka = bridge_lf_coeff a dj in
            if Num.eq_num ka cmr_zero then Some rowj else
            let wo = (List.filter (fun (x,_) -> not (aconv x a)) dj, cj) in
            Some (bridge_lf_add wo (bridge_lf_scale ka expr))) !rs in
        rs := List.filter_map (fun x -> x) newrs;
        pivots := a :: !pivots;
        changed := true
  done;
  !cur
in
(* Rational row reduction of the target against the decoded rows.  Unlike
   unit elimination this can pivot weighted carry atoms (for example a carry
   with coefficient 2^64 in an accumulator row).  Free input atoms are never
   pivoted. *)
let cmr_eliminate target rows free =
  let is_free a = List.exists (aconv a) free in
  let abs_num k = Num.abs_num k in
  let pick_pivot f =
    let atoms = List.filter (fun (a,k) ->
        not (Num.eq_num k cmr_zero) && not (is_free a)) (fst f) in
    let rec best cur = function
      | [] -> cur
      | (a,k)::rest ->
          let score = abs_num k in
          (match cur with
           | None -> best (Some(a,k,score)) rest
           | Some(_,_,s) ->
               let better =
                 if Num.eq_num score cmr_one && not (Num.eq_num s cmr_one) then true
                 else if Num.eq_num s cmr_one then false
                 else Num.lt_num score s in
               best (if better then Some(a,k,score) else cur) rest) in
    best None atoms in
  let basis = ref [] in
  List.iter (fun f0 ->
      let rec reduce f =
        match !basis with
        | [] -> f
        | (p,bf)::rest ->
            let coeff = bridge_lf_coeff p (fst f) in
            if Num.eq_num coeff cmr_zero then reduce f
            else
              let alpha = Num.div_num coeff (bridge_lf_coeff p (fst bf)) in
              reduce (bridge_lf_add f (bridge_lf_scale (Num.minus_num alpha) bf)) in
      let f = List.fold_left (fun acc (p,bf) ->
          let coeff = bridge_lf_coeff p (fst acc) in
          if Num.eq_num coeff cmr_zero then acc
          else
            let alpha = Num.div_num coeff (bridge_lf_coeff p (fst bf)) in
            bridge_lf_add acc (bridge_lf_scale (Num.minus_num alpha) bf)) f0 !basis in
      let _ = reduce in
      match pick_pivot f with
      | None -> ()
      | Some(p,coeff,_) ->
          let inv = Num.div_num cmr_one coeff in
          let bf = bridge_lf_scale inv f in
          basis := !basis @ [(p,bf)]) rows;
  let f = List.fold_left (fun acc (p,bf) ->
      let coeff = bridge_lf_coeff p (fst acc) in
      if Num.eq_num coeff cmr_zero then acc
      else
        let alpha = Num.div_num coeff (bridge_lf_coeff p (fst bf)) in
        bridge_lf_add acc (bridge_lf_scale (Num.minus_num alpha) bf)) target !basis in
  f
in
let cmr_quotient pnum residual =
  let (xs,c) = residual in
  let div_chk k =
    let q = Num.quo_num k pnum in
    if not (Num.eq_num (Num.mod_num k pnum) cmr_zero) ||
       not (Num.eq_num (Num.mult_num q pnum) k) then
      failwith "CMR_REAL: residual is not a multiple of the modulus";
    if Num.lt_num q cmr_zero then
      failwith "CMR_REAL: quotient residual has a negative coefficient";
    q in
  let xq = List.filter_map (fun (a,k) ->
      let q = div_chk k in
      if Num.eq_num q cmr_zero then None else Some(a,q)) xs in
  let cq = div_chk c in
  (xq, cq)
in
(* Build a num expression from a linear form whose atoms are &(num term). *)
let cmr_num_of_atom atom =
  match atom with
  | Comb(Const("int_of_num",_), n) -> n
  | _ -> failwith "CMR_REAL: non-int_of_num atom in quotient"
in
let cmr_num_lin_term (xs,c) =
  let terms = List.filter_map (fun (a,k) ->
      if Num.eq_num k cmr_zero then None else
      let n = cmr_num_of_atom a in
      let t = if Num.eq_num k cmr_one then n
              else mk_binop `(*):num->num->num` (mk_numeral k) n in
      Some t) xs in
  let terms = if Num.eq_num c cmr_zero then terms else terms @ [mk_numeral c] in
  match terms with
  | [] -> `0`
  | t::ts -> List.fold_left (fun a b -> mk_binop `(+):num->num->num` a b) t ts
in
(* build combined theorem for weights over rows (th, form) *)

let cmr_combine_theorems rows weights =
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k cmr_zero then None else
      let th = fst (List.nth rows i) in
      if Num.lt_num k cmr_zero then
        Some (cmr_eq_scale (SYM th) (Num.minus_num k))
      else
        Some (cmr_eq_scale th k)) weights in
  match pieces with
  | [] -> failwith "CMR_REAL: empty linear combination"
  | p0 :: ps -> List.fold_left (fun acc p -> cmr_eq_add acc p) p0 ps
in
let CMR_FACTOR_SPLIT = prove
 (`!p q r b:num. ((q * p + r) * b) MOD p = (r * b) MOD p`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `(q * p + r) * b = (q * b) * p + r * b`
    (fun th -> REWRITE_TAC[th; CONJUNCT1 MOD_MULT_ADD]) THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_AC])
in
let CMR_MOD_UNIQ_CURRY = prove
 (`!p r a Q W:num. 0 < p ==> r * a = Q * p + W ==> W < p ==> (r * a) MOD p = W`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `Q:num` THEN ASM_REWRITE_TAC[])
in
let CMR_LE_FALSE_LT = prove
 (`!x y:int. (x <= y ==> F) <=> y < x`,
  REPEAT GEN_TAC THEN REWRITE_TAC[INT_NOT_LE])
in
let CMR_LT_LT = prove
 (`!x y:num. ((&x:int) < &y) <=> x < y`,
  REWRITE_TAC[INT_OF_NUM_LT])
in
let CMR_WORD_FLAG_TRUE = prove
 (`!b:bool. ~((if b then (word 1:int64) else word 0) = word 0) <=> b`,
  GEN_TAC THEN ASM_CASES_TAC `b:bool` THEN ASM_REWRITE_TAC[WORD_NE_10])
in
(* Try to prove a single atom is 0 or 1 from a depth-limited closure of
   equalities and interval bounds using INT_ARITH.  This is generic: no atom
   names are inspected; the closure is grown by shared atoms. *)
let cmr_row_atoms (th, (xs, _)) =
  ignore th; List.map fst xs
in
(* Turn a boolean comparison hypothesis (or its negation) into an integer
   comparison fact usable by INT_ARITH.  Non-comparison hypotheses yield
   None. *)
let cmr_arith_fact_of_th th =
  let is_cmp_int tm =
    is_binop `(<=):int->int->bool` tm || is_binop `(<):int->int->bool` tm in
  let pt = concl th in
  if is_cmp_int pt then Some th
  else if is_neg pt then
    let rewritten = try REWRITE_RULE[INT_NOT_LE; INT_NOT_LT] th with _ -> th in
    if is_cmp_int (concl rewritten) then Some rewritten else None
  else None
in
(* Extract an arithmetic comparison from a decoded condition fact
   `&(bitval P) = &1` or `&(bitval P) = &0` (also the num form
   `bitval P = 1/0`).  The branch split retains the bitval equality; this
   recovers the underlying comparison so the integer solver can use it.
   Non-comparison condition atoms yield no fact. *)
let cmr_cmp_facts_of_th th =
  let t = concl th in
  if not (is_eq t) then [] else
  let (l,r) = dest_eq t in
  let int_bv tm = match tm with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_), p)) -> Some p
    | _ -> None in
  let int_v tm = match tm with
    | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
    | _ -> None in
  let num_bv tm = match tm with
    | Comb(Const("bitval",_), p) -> Some p
    | _ -> None in
  let num_v tm = if is_numeral tm then Some(dest_numeral tm) else None in
  let parsed =
    match int_bv l, int_v r with
    | Some p, Some v -> Some(true, p, v, th)
    | _ ->
        (match int_v l, int_bv r with
         | Some v, Some p -> Some(true, p, v, SYM th)
         | _ ->
             (match num_bv l, num_v r with
              | Some p, Some v -> Some(false, p, v, th)
              | _ ->
                  (match num_v l, num_bv r with
                   | Some v, Some p -> Some(false, p, v, SYM th)
                   | _ -> None))) in
  match parsed with
  | None -> []
  | Some(is_int, p, v, hth) ->
      let is_one = Num.eq_num v cmr_one in
      let is_zero = Num.eq_num v cmr_zero in
      if not (is_one || is_zero) then [] else
      let base =
        if is_int then
          if is_one then MP (ISPEC p CMR_BITVAL_INT_EQ_1) hth
          else MP (ISPEC p CMR_BITVAL_INT_EQ_0) hth
        else
          if is_one then EQ_MP (ISPEC p BITVAL_EQ_1) hth
          else EQ_MP (ISPEC p BITVAL_EQ_0) hth in
      (match cmr_arith_fact_of_th base with Some th -> [th] | None -> [])
in
(* Top-level integer linear atoms in a term: `&(val w)` and `&(bitval b)`.
   A `bitval` of a comparison is opaque to integer linear arithmetic, so its
   interior is not traversed. *)
let rec cmr_lf_atom_terms tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> [tm]
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> [tm]
  | Comb(f,x) -> cmr_lf_atom_terms f @ cmr_lf_atom_terms x
  | _ -> []
in
(* Prove a single atom of an arithmetic accumulator row is 0 or 1 from a
   depth-limited closure of equalities, interval bounds and decoded condition
   comparisons.  No atom names or constants are inspected: the closure grows
   only by shared atoms. *)
let cmr_try_force_atom_once rows extra_facts tbl target max_rows fuel0 =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier)
            (cmr_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with
          | 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map cmr_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] fuel0 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map cmr_row_atoms selected)) in
  let atom_terms th = cmr_lf_atom_terms (concl th) in
  let relevant th =
    let ts = atom_terms th in
    ts <> [] && List.for_all (fun u -> List.exists (aconv u) atoms) ts in
  let all_cmp =
    List.concat (List.map (fun (th,_) -> cmr_cmp_facts_of_th th) rows) @
    extra_facts in
  let cmp_ths = List.filter relevant all_cmp in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = cmr_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths @ cmp_ths in
  let target_bitval_b =
    match target with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
    | _ -> None in
  let try_val v =
    try
      let (goal, conv) =
        match target_bitval_b with
        | Some b ->
            if Num.eq_num v cmr_zero then
              (BRIDGE_INT_LT target (bridge_int_lit cmr_one),
               fun h -> MP (ISPEC b CMR_BITVAL_INT_LT1) h)
            else
              (BRIDGE_INT_LT (bridge_int_lit cmr_zero) target,
               fun h -> MP (ISPEC b CMR_BITVAL_INT_GT0) h)
        | None ->
            (mk_eq(target, bridge_int_lit v), fun h -> h) in
      let th = cmr_prove_imps "cmr_try_force_atom_once" ths goal in
      let h = List.fold_left (fun acc h -> MP acc h) th ths in
      Some(conv h)
    with Failure _ -> None in
  match try_val cmr_zero with
  | Some th -> Some(cmr_zero, th)
  | None ->
      (match try_val cmr_one with
       | Some th -> Some(cmr_one, th)
       | None -> None)
in
let cmr_try_force_atom rows extra_facts tbl target max_rows =
  let attempts = [(2,1);(3,2);(4,2);(6,3);(max_rows,3);(10,5);(12,6)] in
  let rec go = function
    | [] -> None
    | (mr,fu) :: rest ->
        (match cmr_try_force_atom_once rows extra_facts tbl target mr fu with
         | Some _ as res -> res
         | None -> go rest) in
  go attempts
in
let cmr_try_force_bound rows tbl target side v max_rows =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier) (cmr_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map cmr_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] 4 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map cmr_row_atoms selected)) in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = cmr_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths in
  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target
             else BRIDGE_INT_LE target (bridge_int_lit v) in
  try
    let th = cmr_prove_imps "cmr_try_force_bound" ths goal in
    Some(List.fold_left (fun acc h -> MP acc h) th ths)
  with Failure _ -> None
in
(* Try to prove the branch is contradictory from a depth-limited closure of
   equalities, interval bounds and decoded comparison facts around `target`.
   Used only when the residual is not a modulus multiple, i.e. the branch is
   infeasible.  No atom names or constants are inspected. *)
let cmr_try_contradiction rows extra_facts tbl target max_rows =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier)
            (cmr_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with
          | 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map cmr_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] 5 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map cmr_row_atoms selected)) in
  let atom_terms th = cmr_lf_atom_terms (concl th) in
  let relevant th =
    let ts = atom_terms th in
    ts <> [] && List.for_all (fun u -> List.exists (aconv u) atoms) ts in
  let cmp_ths =
    (List.concat (List.map (fun (th,_) -> cmr_cmp_facts_of_th th) rows) @
     extra_facts) |> List.filter relevant in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = cmr_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths @ cmp_ths in
  try
    let th = cmr_prove_imps "cmr_try_contradiction" ths `F` in
    Some(List.fold_left (fun acc h -> MP acc h) th ths)
  with Failure _ -> None
in
let CMR_OF_NUM_ADD = prove
 (`!m n:num. (&(m + n):int) = &m + &n`,
  REWRITE_TAC[INT_OF_NUM_ADD])
in
let CMR_OF_NUM_MUL = prove
 (`!m n:num. (&(m * n):int) = &m * &n`,
  REWRITE_TAC[INT_OF_NUM_MUL])
in
let rec cmr_push_of_num_conv tm =
  if is_comb tm then begin
    let th1 = cmr_push_of_num_conv (rator tm) in
    let th2 = cmr_push_of_num_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let t = rand (concl th) in
    match t with
    | Comb(Const("int_of_num",_), Comb(Comb(Const("+",_),a),b))
        when type_of a = `:num` ->
        let pth = ISPECL [a;b] CMR_OF_NUM_ADD in
        let pth' = CONV_RULE (RAND_CONV cmr_push_of_num_conv) pth in
        TRANS th pth'
    | Comb(Const("int_of_num",_), Comb(Comb(Const("*",_),a),b))
        when type_of a = `:num` ->
        let pth = ISPECL [a;b] CMR_OF_NUM_MUL in
        let pth' = CONV_RULE (RAND_CONV cmr_push_of_num_conv) pth in
        TRANS th pth'
    | _ -> th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in
    ABS v (cmr_push_of_num_conv b)
  else REFL tm
in
let cmr_expand_bignum_int w_num =
  let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
  let eq = AP_TERM `int_of_num:num->int` w_conv in
  let eq = CONV_RULE (RAND_CONV (cmr_push_of_num_conv THENC cmr_num_const_conv)) eq in
  (rand (concl eq), eq)
in
let cmr_lf_of_eq_tm tm =
  if is_eq tm && type_of (lhand tm) = `:int` then
    match bridge_lf_of_term (lhand tm), bridge_lf_of_term (rand tm) with
    | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
    | _ -> None
  else None
in
let cmr_find_atom_by_num atoms n =
  List.find_opt (fun t ->
    match cmr_int_atom_parts t with
    | Some n' -> aconv n' n
    | None -> false) atoms
in
let cmr_find_atom_by_word atoms wd =
  List.find_opt (fun t ->
    match cmr_val_word t with
    | Some w' -> aconv w' wd
    | None -> false) atoms
in
let cmr_prove_w_lt_p rows tbl atoms forbidden w_int_tm pnum =
  let rec pick i =
    let v = mk_var("cmr_w"^string_of_int i, `:int`) in
    if List.exists (fun t -> mem v (frees t)) forbidden then pick (i+1) else v in
  let wv = pick 0 in
  let h_ge_tm = BRIDGE_INT_LE (bridge_int_lit pnum) wv in
  let h_eq_tm = mk_eq(wv, w_int_tm) in
  let h_ge_th = ASSUME h_ge_tm in
  let h_eq_th = ASSUME h_eq_tm in
  let eq_form = match bridge_lf_row_of_thm h_eq_th with
    | Some f when not (cmr_lf_zero f) -> f
    | _ -> failwith "CMR_REAL: cannot linearise bound definition" in
  let rows_aug = (h_eq_th, eq_form) :: rows in
  let tbl_aug = cmr_tbl_set tbl wv (Some(pnum, h_ge_th), None) in
  cmr_contra_ref := None;
  let fth =
    try
      ignore(cmr_propagate rows_aug tbl_aug);
      failwith "CMR_REAL: could not prove output bound"
    with Failure s when s = "CMR_REAL_CONTRADICTION" ->
      (match !cmr_contra_ref with
       | Some th -> th
       | None -> failwith "CMR_REAL: lost contradiction proof") in
  let imp1 = DISCH h_eq_tm (DISCH h_ge_tm fth) in
  let gen = GEN wv imp1 in
  let spec = SPEC w_int_tm gen in
  let le_false = MP spec (REFL w_int_tm) in
  let lt_int = EQ_MP (ISPECL [bridge_int_lit pnum; w_int_tm] CMR_LE_FALSE_LT) le_false in
  lt_int
in
(* ------------------------------------------------------------------------- *)
(* Goal parsing and product linearisation.                                   *)
(* ------------------------------------------------------------------------- *)

let cmr_is_val_term tm =
  match tm with
  | Comb(Const("val",_),_) -> true
  | _ -> false
in
let cmr_val_word tm =
  match tm with
  | Comb(Const("val",_), w) -> Some w
  | _ -> None
in
let cmr_is_bignum_term tm =
  match tm with
  | Comb(f,_) ->
      (try fst(dest_const f) = "bignum_of_wordlist" with _ -> false)
  | _ -> false
in
let cmr_short t =
  let s = string_of_term t in
  if String.length s > 300 then String.sub s 0 300 ^ "..." else s
in
let cmr_parse_initial_goal w =
  if not (is_eq w) then failwith "BRIDGE_CMUL_TAC: goal is not an equality";
  let (l,r) = dest_eq w in
  let (dividend,pterm,bignum) =
    try
      let (prod,p) = dest_binop `(MOD):num->num->num` l in
      if cmr_is_bignum_term r then (prod,p,r)
      else failwith ""
    with _ ->
      let (prod,p) = dest_binop `(MOD):num->num->num` r in
      if cmr_is_bignum_term l then (prod,p,l)
      else failwith "BRIDGE_CMUL_TAC: goal lacks a MOD/bignum_of_wordlist side" in
  let (cword,a) =
    match dividend with
    | Comb(Comb(Const("*",_),u),v) ->
        (match u,v with
         | Comb(Const("val",_),cw), av when is_var av -> (cw,av)
         | av, Comb(Const("val",_),cw) when is_var av -> (cw,av)
         | _ -> failwith ("BRIDGE_CMUL_TAC: dividend is not `val c * a`: " ^
                          cmr_short dividend))
    | _ -> failwith ("BRIDGE_CMUL_TAC: dividend is not a product: " ^
                     cmr_short dividend) in
  let elems = dest_list (rand bignum) in
  if elems = [] then failwith "BRIDGE_CMUL_TAC: empty result limb list";
  let n = List.length elems in
  (dividend,cword,a,pterm,n,bignum)
in
let cmr_parse_close_goal w =
  if not (is_eq w) then failwith "CMR_REAL: goal not equality";
  let (lhs,rhs) = dest_eq w in
  let (dividend,pterm) = dest_binop `(MOD):num->num->num` lhs in
  if not (cmr_is_bignum_term rhs) then
    failwith "CMR_REAL: right side is not bignum_of_wordlist";
  let pnum = try dest_numeral pterm with _ ->
    failwith "CMR_REAL: modulus is not a numeral after rewrite" in
  (dividend,pterm,pnum,rhs)
in
(* Find the digit relation `val a_0 + B*val a_1 + ... = a' and return the
   product rules `val x * val y = linear' from the decoded context. *)
let cmr_find_digit_rule asl a =
  let found = List.find_opt (fun (_,th) ->
      let t = concl th in
      is_eq t && type_of (lhand t) = `:num` &&
      ((is_var (rand t) && aconv (rand t) a &&
        not (free_in a (lhand t))) ||
       (is_var (lhand t) && aconv (lhand t) a &&
        not (free_in a (rand t))))) asl in
  match found with
  | Some(_,th) ->
      if aconv (rand (concl th)) a then SYM th else th
  | None -> failwith "BRIDGE_CMUL_TAC: input digit relation not found"
in
let cmr_product_rules asl =
  let rules = ref [] in
  List.iter (fun (_,th) ->
      let t = concl th in
      if is_eq t && type_of (lhand t) = `:num` then begin
        let (l,r) = dest_eq t in
        let is_vv tm =
          match tm with
          | Comb(Comb(Const("*",_),a),b) ->
              cmr_is_val_term a && cmr_is_val_term b
          | _ -> false in
        let orient =
          if is_vv r && not (is_vv l) then Some(SYM th)
          else if is_vv l && not (is_vv r) then Some th
          else None in
        match orient with
        | None -> ()
        | Some oth ->
            let swapped =
              CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) oth in
            rules := oth :: !rules;
            if not (aconv (lhand(concl oth)) (lhand(concl swapped))) then
              rules := swapped :: !rules
      end) asl;
  List.rev !rules
in
let cmr_rewrite_product_tac a : tactic = fun (asl,w) ->
  let digit = cmr_find_digit_rule asl a in
  let rules = cmr_product_rules asl in
  if rules = [] then
    failwith "BRIDGE_CMUL_TAC: no decoded product rows to linearise `val c * a'" else
  let conv = REWRITE_CONV (LEFT_ADD_DISTRIB :: CMUL_PULL_FACTOR ::
                           digit :: rules) in
  (CONV_TAC (LAND_CONV (LAND_CONV conv))) (asl,w)
in
(* ------------------------------------------------------------------------- *)
(* Expand a num linear term to its integer linear form.                      *)
(* ------------------------------------------------------------------------- *)

let cmr_expand_num_int d_num =
  let t0 = mk_comb(`int_of_num:num->int`, d_num) in
  let th = CONV_RULE (RAND_CONV (cmr_push_of_num_conv THENC cmr_num_const_conv))
                     (REFL t0) in
  (rand (concl th), th)
in
(* Extract the upper bound `a < p' from the guard hypothesis in `asl'. *)
let cmr_find_guard_bound asl operand pnum =
  let atom = mk_comb(`int_of_num:num->int`, operand) in
  let p_int = bridge_int_lit pnum in
  let p_num = mk_numeral pnum in
  let to_num_int_rhs tm =
    try match tm with
      | Comb(Const("int_of_num",_), n) ->
          let n' = if is_numeral n then n else rand (concl (NUM_REDUCE_CONV n)) in
          if aconv n' p_num then true else false
      | _ -> aconv tm p_int
    with _ -> false in
  let found = List.find_opt (fun (_,th) ->
      let t = concl th in
      (is_binop `(<):int->int->bool` t &&
       aconv (lhand t) atom && to_num_int_rhs (rand t)) ||
      (is_binop `(<):num->num->bool` t &&
       aconv (lhand t) operand && aconv (rand t) p_num)) asl in
  match found with
  | None -> None
  | Some(_,th) ->
      let t = concl th in
      let int_th =
        if type_of t = `:bool` && is_binop `(<):int->int->bool` t then th
        else CONV_RULE NUM_TO_INT_CONV th in
      let goal_le = BRIDGE_INT_LE atom (bridge_int_lit (Num.sub_num pnum cmr_one)) in
      let imp = cmr_prove_imps "cmr_find_guard_bound" [int_th] goal_le in
      Some(atom, MP imp int_th)
in
(* Generic remainder uniqueness for an arbitrary dividend linear term. *)
let CMR_MOD_UNIQ = prove
 (`!p a Q W:num. 0 < p ==> a = Q * p + W ==> W < p ==> a MOD p = W`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `Q:num` THEN ASM_REWRITE_TAC[MULT_SYM])
in
(* ------------------------------------------------------------------------- *)
(* The close.                                                                *)
(* ------------------------------------------------------------------------- *)

let cmr_condition_terms (asl,w) =
  let pred u = match u with
    | Comb(Const("bitval",_), p) ->
        is_binop `(<=):int->int->bool` p || is_binop `(<):int->int->bool` p
    | _ -> false in
  let terms = w :: List.map (fun (_,th) -> concl th) asl in
  let bvs = List.concat (List.map (fun t -> find_terms pred t) terms) in
  let ps = List.map (fun u -> rand u) bvs in
  List.fold_left (fun acc p ->
      if List.exists (aconv p) acc then acc else acc @ [p]) [] ps
in
let cmr_condition_decided asl p =
  let bv_eq_const t =
    if not (is_eq t) then false else
    let (l,r) = dest_eq t in
    let is_bv tm = match tm with
      | Comb(Const("int_of_num",_), Comb(Const("bitval",_), q)) -> aconv q p
      | Comb(Const("bitval",_), q) -> aconv q p
      | _ -> false in
    let is_const tm = match tm with
      | Comb(Const("int_of_num",_), n) when is_numeral n -> true
      | _ -> is_numeral tm in
    (is_bv l && is_const r) || (is_bv r && is_const l) in
  List.exists (fun (_,th) ->
      let t = concl th in
      aconv t p || aconv t (mk_neg p) || bv_eq_const t) asl
in
let rec cmr_split_conditions_go done_ (asl,w) =
  let cands = List.filter (fun p ->
      not (List.exists (aconv p) done_)) (cmr_condition_terms (asl,w)) in
  match List.find_opt (fun p -> not (cmr_condition_decided asl p)) cands with
  | None -> ALL_TAC (asl,w)
  | Some p ->
      let done' = p :: done_ in
      (ASM_CASES_TAC p THENL
        [ (fun g ->
            let hp = ASSUME p in
            let fact = MP (ISPEC p CMR_BITVAL_OF_TRUE) hp in
            EVERY [ASSUME_TAC hp; ASSUME_TAC fact] g) THEN
          cmr_split_conditions_go done';
          (fun g ->
            let hn = ASSUME (mk_neg p) in
            let fact = MP (ISPEC p CMR_BITVAL_OF_FALSE) hn in
            EVERY [ASSUME_TAC hn; ASSUME_TAC fact] g) THEN
          cmr_split_conditions_go done' ]) (asl,w)
in
let cmr_split_conditions_tac = cmr_split_conditions_go []
in
(* Generic derived facts for a shift/mask reduction step: a decoded row
   `B*h + l = x*K` with B = M*K and K,M numerals bounds `x - M*h` to
   [0,M-1]; a companion row `B*h2 + l2 = h*M` gives `l2 = M*h`; and a
   row `-B*c + s = x - l2` gives `c = 0` and `s <= M-1`.  These are pure
   arithmetic consequences of the decoded rows and word bounds; no task,
   modulus or register names are inspected. *)
let cmr_sub_expr a b =
  mk_binop `(-):int->int->int` a b
in
let cmr_mul_const a k =
  if Num.eq_num k cmr_one then a
  else mk_binop bridge_int_mul_tm (bridge_int_lit k) a
in
let cmr_atom_bounds tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  (match lo with Some(_,th) -> [th] | None -> []) @
  (match hi with Some(_,th) -> [th] | None -> [])
in
let cmr_mp_prove ths goal =
  let th = cmr_prove_imps "cmr_mp_prove" ths goal in
  List.fold_left (fun acc h -> MP acc h) th ths
in
let cmr_bitval_of_atom a =
  match a with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None
in
let cmr_derive_shift_facts rows tbl =
  let big = cmr_pow2 64 in
  let facts = ref [] in
  let add_fact th = facts := th :: !facts in
  let shifts = ref [] in
  List.iter (fun (th,(xs,c)) ->
      if Num.eq_num c cmr_zero && List.length xs = 3 then begin
        let h_opt = List.find_opt (fun (_,k) ->
            Num.eq_num (Num.abs_num k) big) xs in
        let l_opt = List.find_opt (fun (_,k) ->
            Num.eq_num (Num.abs_num k) cmr_one) xs in
        match h_opt, l_opt with
        | Some(h,_), Some(l,_) ->
            let rest = List.filter (fun (a,_) ->
                not (aconv a h) && not (aconv a l)) xs in
            (match rest with
             | [(x,kx)] ->
                 let k = Num.abs_num kx in
                 if Num.lt_num cmr_one k && Num.lt_num k big &&
                    Num.eq_num (Num.mod_num big k) cmr_zero then begin
                   let m = Num.quo_num big k in
                   if Num.lt_num cmr_one m then begin
                     let ths = th :: List.concat
                         (List.map (cmr_atom_bounds tbl) [h;l;x]) in
                     let expr = cmr_sub_expr x (cmr_mul_const h m) in
                     try
                       let h_up = cmr_mp_prove ths
                           (BRIDGE_INT_LE h
                              (bridge_int_lit (Num.sub_num k cmr_one))) in
                       let d_lo = cmr_mp_prove ths
                           (BRIDGE_INT_LE (bridge_int_lit cmr_zero) expr) in
                       let d_hi = cmr_mp_prove ths
                           (BRIDGE_INT_LE expr
                              (bridge_int_lit (Num.sub_num m cmr_one))) in
                       add_fact h_up; add_fact d_lo; add_fact d_hi;
                       shifts := (h,l,x,k,m,h_up,d_lo,d_hi) :: !shifts
                     with Failure _ -> ()
                   end
                 end
             | _ -> ())
        | _ -> ()
      end) rows;
  let lmappings = ref [] in
  let bound_updates = ref [] in
  List.iter (fun (h,l,x,k,m,h_up,d_lo,d_hi) ->
      List.iter (fun (th2,(xs2,c2)) ->
          if Num.eq_num c2 cmr_zero && List.length xs2 = 3 then begin
            match List.find_opt (fun (a,_) -> aconv a h) xs2 with
            | Some(_,kh) when Num.eq_num (Num.abs_num kh) m ->
                let rest = List.filter (fun (a,_) ->
                    not (aconv a h)) xs2 in
                (match rest with
                 | [(h2,kh2);(l2,kl2)]
                   when Num.eq_num (Num.abs_num kh2) big &&
                        Num.eq_num (Num.abs_num kl2) cmr_one ->
                     let ths2 = th2 :: h_up :: List.concat
                         (List.map (cmr_atom_bounds tbl) [h;h2;l2]) in
                     (try
                        let l2_eq = cmr_mp_prove ths2
                            (mk_eq(l2, cmr_mul_const h m)) in
                        add_fact l2_eq;
                        lmappings :=
                          (x,h,m,l2,d_lo,d_hi,l2_eq) :: !lmappings
                      with Failure _ -> ())
                 | _ -> ())
            | _ -> ()
          end) rows) !shifts;
  List.iter (fun (x,h,m,l2,d_lo,d_hi,l2_eq) ->
      List.iter (fun (th3,(xs3,c3)) ->
          if Num.eq_num c3 cmr_zero && List.length xs3 = 4 then begin
            let has_x = List.exists (fun (a,_) -> aconv a x) xs3 in
            let has_l2 = List.exists (fun (a,_) -> aconv a l2) xs3 in
            if has_x && has_l2 then begin
              let rest = List.filter (fun (a,_) ->
                  not (aconv a x) && not (aconv a l2)) xs3 in
              match rest with
              | [(c, kc); (s, ks)] when Num.eq_num (Num.abs_num kc) big &&
                                     Num.eq_num (Num.abs_num ks) cmr_one ->
                  let ths3 = th3 :: l2_eq :: d_lo :: d_hi ::
                             List.concat (List.map (cmr_atom_bounds tbl) [c;s]) in
                  (try
                     let c_lt1_th = cmr_mp_prove ths3
                         (BRIDGE_INT_LT c (bridge_int_lit cmr_one)) in
                     let c_zero_th =
                       match cmr_bitval_of_atom c with
                       | Some b -> MP (ISPEC b CMR_BITVAL_INT_LT1) c_lt1_th
                       | None -> failwith "not bitval" in
                     add_fact c_zero_th;
                     let s_bound = cmr_mp_prove (c_zero_th :: ths3)
                         (BRIDGE_INT_LE s
                            (bridge_int_lit (Num.sub_num m cmr_one))) in
                     add_fact s_bound;
                     bound_updates := (c, s, m, c_zero_th, s_bound) :: !bound_updates
                   with Failure _ -> ())
              | _ -> ()
            end
          end) rows) !lmappings;
  let tbl_out = List.fold_left (fun tb (c,s,m,c_zero_th,s_bound) ->
      let lo_c = cmr_mp_prove [c_zero_th]
          (BRIDGE_INT_LE (bridge_int_lit cmr_zero) c) in
      let hi_c = cmr_mp_prove [c_zero_th]
          (BRIDGE_INT_LE c (bridge_int_lit cmr_zero)) in
      let tb = cmr_tbl_set tb c (Some(cmr_zero,lo_c), Some(cmr_zero,hi_c)) in
      let (lo_s,_) = cmr_tbl_find tb s in
      cmr_tbl_set tb s (lo_s, Some(Num.sub_num m cmr_one, s_bound))) tbl !bound_updates in
  (!facts, tbl_out)
in
(* Generic quotient-error closure helpers (T11.139.28).  These operate on the
   existing decoded-row/tbl/certificate layer only; no task, register, atom or
   modulus literal is inspected.  Every certificate call is bounded. *)

let cmr_update_tbl_eq tb a v eqth =
  let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
  let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
  let lo_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] lo_goal in
    MP imp eqth in
  let hi_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] hi_goal in
    MP imp eqth in
  cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th))
in
let cmr_q_apply_bounds tbl bnds =
  List.fold_left (fun tb (atom, side, v, th) ->
      let (lo, hi) = cmr_tbl_find tb atom in
      if side = 0 then
        let lo' = match lo with
          | None -> Some(v, th)
          | Some(ov, _) when Num.lt_num ov v -> Some(v, th)
          | _ -> lo in
        cmr_tbl_set tb atom (lo', hi)
      else
        let hi' = match hi with
          | None -> Some(v, th)
          | Some(ov, _) when Num.lt_num v ov -> Some(v, th)
          | _ -> hi in
        cmr_tbl_set tb atom (lo, hi')) tbl bnds
in
(* BEGIN CMR_GOALDIR_STANDALONE *)
(* T11.142.1: explanation-producing goal-directed premise selection.

   The propagation rule, bound certificates and contradiction construction are
   the existing certified machinery (`cmr_prove_bound`, `cmr_contradiction`,
   `cmr_prove_imps`).  This layer adds dependency-carrying copies of the same
   table/propagation steps, uses the goal (or its integer negation) to drive a
   local propagation, returns a kernel-checked derivation directly when that
   propagation finds a contradiction, and otherwise restricts a replay to the
   support closure around the goal atoms.  The full premise bundle and the
   existing certificate solver remain the fail-closed fallback.

   No task, register, modulus or atom name is inspected. *)

let CMR_GD_LE_REFUTE = prove
 (`!a b:int. ((&1 <= a - b) ==> F) <=> a <= b`,
  REPEAT GEN_TAC THEN INT_ARITH_TAC)
in
let CMR_GD_LT_REFUTE = prove
 (`!a b:int. ((&0 <= a - b) ==> F) <=> a < b`,
  REPEAT GEN_TAC THEN INT_ARITH_TAC)
in
(* Encoding tags (plain tuples; no top-level type declarations, because the
   emitter inlines this file as a let-chain). *)
let cmr_gd_result_ok = 0
in
let cmr_gd_result_contra = 1
in
let cmr_gd_result_budget = 2
in
let cmr_gd_result_inconclusive = 3
in
let cmr_gd_outcome_prop = 0
in
let cmr_gd_outcome_reduced = 1
in
let cmr_gd_outcome_fallback = 2
in
let cmr_gd_tbl_create () = Hashtbl.create 1024
in
let cmr_gd_tbl_set tbl atom entry =
  let h = Hashtbl.hash_param 12 64 atom in
  let cur = match Hashtbl.find_opt tbl h with Some l -> l | None -> [] in
  let rest = List.filter (fun (u,_) -> not (aconv u atom)) cur in
  Hashtbl.replace tbl h ((atom,entry) :: rest)
in
let cmr_gd_tbl_find tbl atom =
  let h = Hashtbl.hash_param 12 64 atom in
  match Hashtbl.find_opt tbl h with
  | None -> (None,None)
  | Some l ->
      (try snd (List.find (fun (u,_) -> aconv u atom) l)
       with Not_found -> (None,None))
in
let rec cmr_gd_id_cons i ids =
  match ids with
  | [] -> [i]
  | x :: rest ->
      if i = x then ids
      else if i < x then i :: ids
      else x :: cmr_gd_id_cons i rest
in
let rec cmr_gd_id_union a b =
  match a, b with
  | [], ys -> ys
  | xs, [] -> xs
  | x :: xs, y :: ys ->
      if x = y then x :: cmr_gd_id_union xs ys
      else if x < y then x :: cmr_gd_id_union xs (y :: ys)
      else y :: cmr_gd_id_union (x :: xs) ys
in
(* Dependency-carrying numeric propagation (the same bound rule as
   cmr_rest_bounds/cmr_try_row/cmr_propagate, recording the origin premise
   indices of every tightened bound).  No certificate is constructed in this
   speculative pass; when a contradiction is detected, the traced premise
   subset is replayed once through the existing certified `cmr_propagate`.
   That keeps inconclusive queries cheap and returns a kernel-checked
   propagation derivation for every successful one. *)
let cmr_gd_num_rest_bounds tbl xs c a side =
  List.fold_left (fun acc (x,k) ->
    if aconv x a || Num.eq_num k cmr_zero then acc else
    match acc with
    | None -> None
    | Some (v, ids) ->
        let (lo,hi) = cmr_gd_tbl_find tbl x in
        let positive = Num.lt_num cmr_zero k in
        let needs_lo = if side = 0 then positive else not positive in
        let bnd = if needs_lo then lo else hi in
        (match bnd with
         | None -> None
         | Some (bv,_,bids) ->
             Some(Num.add_num v (Num.mult_num k bv),
                  cmr_gd_id_union bids ids)))
    (Some(c,[])) xs
in
let cmr_gd_num_try_row tbl row_id row_th (xs,c) changed contra_sup_ref =
  List.iter (fun (a,k) ->
    if not (Num.eq_num k cmr_zero) then begin
      let rest_lo = cmr_gd_num_rest_bounds tbl xs c a 0 in
      let rest_hi = cmr_gd_num_rest_bounds tbl xs c a 1 in
      match rest_lo, rest_hi with
      | Some(rlo,rlo_ids), Some(rhi,rhi_ids) ->
          let positive = Num.lt_num cmr_zero k in
          let (qlo,lo_ids) = if positive then
              (Num.div_num (Num.minus_num rhi) k, rhi_ids)
            else
              (Num.div_num (Num.minus_num rlo) k, rlo_ids) in
          let (qhi,hi_ids) = if positive then
              (Num.div_num (Num.minus_num rlo) k, rlo_ids)
            else
              (Num.div_num (Num.minus_num rhi) k, rhi_ids) in
          let alo = Num.ceiling_num qlo and ahi = Num.floor_num qhi in
          let lo_support = cmr_gd_id_cons row_id lo_ids in
          let hi_support = cmr_gd_id_cons row_id hi_ids in
          let (lo_cur,hi_cur) = cmr_gd_tbl_find tbl a in
          (match lo_cur with
           | Some(lv,_,_) when Num.le_num alo lv ->
               (match hi_cur with
                | Some(hv,_,hids) when Num.lt_num hv alo ->
                    contra_sup_ref := cmr_gd_id_union lo_support hids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ())
           | _ ->
               (match hi_cur with
                | Some(hv,_,hids) when Num.lt_num hv alo ->
                    contra_sup_ref := cmr_gd_id_union lo_support hids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ());
               changed := true;
               let (_,hi0) = cmr_gd_tbl_find tbl a in
               cmr_gd_tbl_set tbl a (Some(alo,row_th,lo_support), hi0));
          let (lo_cur2,hi_cur2) = cmr_gd_tbl_find tbl a in
          (match hi_cur2 with
           | Some(hv,_,_) when Num.le_num hv ahi ->
               (match lo_cur2 with
                | Some(lv,_,lids) when Num.lt_num ahi lv ->
                    contra_sup_ref := cmr_gd_id_union hi_support lids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ())
           | _ ->
               (match lo_cur2 with
                | Some(lv,_,lids) when Num.lt_num ahi lv ->
                    contra_sup_ref := cmr_gd_id_union hi_support lids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ());
               changed := true;
               let (l1,_) = cmr_gd_tbl_find tbl a in
               cmr_gd_tbl_set tbl a (l1, Some(ahi,row_th,hi_support)))
      | _ -> ()
    end) xs
in
let cmr_gd_num_propagate rows_dep tbl contra_sup_ref =
  let rec loop it =
    if it > 32 then failwith "cmr_gd_num_iteration_limit" else
    let changed = ref false in
    List.iter (fun (rid,th,form) ->
        cmr_gd_num_try_row tbl rid th form changed contra_sup_ref) rows_dep;
    if !changed then loop (it+1) else ()
  in loop 0
in
(* Replay a traced support subset with the existing certified propagation
   (cmr_rest_bounds / cmr_try_row / cmr_propagate / cmr_contradiction).  The
   subset contains only the premises the numeric pass actually used plus any
   fresh local assumptions (all of which are discharged by the caller). *)
let cmr_gd_certified_replay base_dtbl rows_dep support_ids
    fresh_tbl fresh_rows =
  let sup = List.filter (fun i -> i >= 0) support_ids in
  let in_sup i = List.mem i sup in
  let sub_rows = List.filter_map (fun (rid,th,form) ->
      if rid >= 0 && in_sup rid then Some(th,form) else None) rows_dep in
  let rows_all = sub_rows @ fresh_rows in
  let atoms = ref [] in
  let add_atom a =
    if not (List.exists (aconv a) !atoms) then atoms := a :: !atoms in
  List.iter (fun (_,(xs,_)) ->
      List.iter (fun (a,_) -> add_atom a) xs) rows_all;
  let sub_tbl = ref [] in
  List.iter (fun atom ->
      let (lo,hi) = cmr_gd_tbl_find base_dtbl atom in
      let pick b = match b with
        | Some(v,th,_) -> Some(v,th)
        | None -> None in
      let lo' = pick lo and hi' = pick hi in
      (match lo', hi' with
       | None, None -> ()
       | _ -> sub_tbl := cmr_tbl_set !sub_tbl atom (lo',hi'))) !atoms;
  let tbl0 = List.fold_left (fun tbl (atom,lo,hi) ->
      cmr_tbl_set tbl atom (lo,hi)) !sub_tbl fresh_tbl in
  let saved = !cmr_contra_ref in
  let restore () = cmr_contra_ref := saved in
  let res = ref None in
  (try
     ignore(cmr_propagate rows_all tbl0);
     restore ()
   with
   | Failure s when s = "CMR_REAL_CONTRADICTION" ->
       res := !cmr_contra_ref;
       restore ()
   | Failure _ -> restore ()
   | e -> restore (); raise e);
  !res
in
let cmr_gd_check_original_contra base_dtbl rows_dep =
  let local = Hashtbl.copy base_dtbl in
  let contra_sup = ref [] in
  let found = ref false in
  (try
     cmr_gd_num_propagate rows_dep local contra_sup
   with
   | Failure s when s = "CMR_GD_NUM_CONTRADICTION" -> found := true
   | Failure s when s = "cmr_gd_num_iteration_limit" ->
       if !cmr_stat_enabled then incr cmr_stat_q_budget
   | e -> raise e);
  if not !found then None
  else
    (match cmr_gd_certified_replay base_dtbl rows_dep !contra_sup [] [] with
     | Some fth -> Some(fth, !contra_sup)
     | None -> None)
in
let cmr_gd_pick_var forbidden =
  let rec go i =
    let v = mk_var("cmr_gd_w" ^ string_of_int i, `:int`) in
    if List.exists (fun u -> u = v) forbidden then go (i+1) else v
  in go 0
in
let cmr_gd_refute_form base_dtbl rows_dep forbidden form_tm side bound_val =
  let wv = cmr_gd_pick_var forbidden in
  let h_eq_tm = mk_eq(wv, form_tm) in
  let h_eq_th = ASSUME h_eq_tm in
  match bridge_lf_row_of_thm h_eq_th with
  | None -> None
  | Some row_form ->
      let h_bnd_tm =
        if side = 0 then BRIDGE_INT_LE (bridge_int_lit bound_val) wv
        else BRIDGE_INT_LE wv (bridge_int_lit bound_val) in
      let h_bnd_th = ASSUME h_bnd_tm in
      let local = Hashtbl.copy base_dtbl in
      let fresh_entry =
        if side = 0 then (Some(bound_val,h_bnd_th,[-2]), None)
        else (None, Some(bound_val,h_bnd_th,[-2])) in
      cmr_gd_tbl_set local wv fresh_entry;
      let rows_aug = (-1,h_eq_th,row_form) :: rows_dep in
      let contra_sup = ref [] in
      let found = ref false in
      (try
         cmr_gd_num_propagate rows_aug local contra_sup
       with
       | Failure s when s = "CMR_GD_NUM_CONTRADICTION" -> found := true
       | Failure s when s = "cmr_gd_num_iteration_limit" ->
           if !cmr_stat_enabled then incr cmr_stat_q_budget
       | e -> raise e);
      if not !found then None
      else begin
        let fresh_lo =
          if side = 0 then Some(bound_val,h_bnd_th) else None in
        let fresh_hi =
          if side = 1 then Some(bound_val,h_bnd_th) else None in
        match cmr_gd_certified_replay base_dtbl rows_dep !contra_sup
                [(wv, fresh_lo, fresh_hi)] [(h_eq_th, row_form)] with
        | None -> None
        | Some fth ->
            let imp1 = DISCH h_eq_tm (DISCH h_bnd_tm fth) in
            let gen = GEN wv imp1 in
            let spec = SPEC form_tm gen in
            let le_false = MP spec (REFL form_tm) in
            Some(le_false, !contra_sup)
      end
in
let cmr_gd_direct_le base_dtbl a b =
  let goal = BRIDGE_INT_LE a b in
  let mk th =
    try Some(MP (cmr_prove_imps "cmr_gd_direct" [th] goal) th)
    with Failure _ -> None in
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some([(atom,ka)],ca), Some([],cb)
      when Num.eq_num ka cmr_one && Num.eq_num ca cmr_zero ->
      let (_,hi) = cmr_gd_tbl_find base_dtbl atom in
      (match hi with
       | Some(hv,hth,_) when Num.le_num hv cb -> mk hth
       | _ -> None)
  | Some([],ca), Some([(atom,kb)],cb)
      when Num.eq_num kb cmr_one && Num.eq_num cb cmr_zero ->
      let (lo,_) = cmr_gd_tbl_find base_dtbl atom in
      (match lo with
       | Some(lv,lth,_) when Num.le_num ca lv -> mk lth
       | _ -> None)
  | _ -> None
in
let cmr_gd_refute_le base_dtbl rows_dep forbidden a b =
  let form_tm = mk_binop `(-):int->int->int` a b in
  match cmr_gd_refute_form base_dtbl rows_dep forbidden form_tm 0 cmr_one with
  | None -> None
  | Some(le_false, sup) ->
      (try Some(EQ_MP (ISPECL [a;b] CMR_GD_LE_REFUTE) le_false, sup)
       with Failure _ -> None)
in
let cmr_gd_refute_lt base_dtbl rows_dep forbidden a b =
  let form_tm = mk_binop `(-):int->int->int` a b in
  match cmr_gd_refute_form base_dtbl rows_dep forbidden form_tm 0 cmr_zero with
  | None -> None
  | Some(le_false, sup) ->
      (try Some(EQ_MP (ISPECL [a;b] CMR_GD_LT_REFUTE) le_false, sup)
       with Failure _ -> None)
in
let cmr_gd_goal_atoms goal =
  let atoms_of_tm tm =
    match bridge_lf_of_term tm with
    | Some f -> List.map fst (fst f)
    | None -> [] in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      setify (atoms_of_tm a @ atoms_of_tm b)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      setify (atoms_of_tm a @ atoms_of_tm b)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      setify (atoms_of_tm (lhand goal) @ atoms_of_tm (rand goal))
  | _ -> []
in
let cmr_gd_th_atoms th =
  let t = concl th in
  let terms =
    match t with
    | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` -> [a;b]
    | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` -> [a;b]
    | _ when is_eq t && type_of (lhand t) = `:int` -> [lhand t; rand t]
    | _ -> [] in
  List.concat (List.map (fun tm ->
      match bridge_lf_of_term tm with
      | Some f -> List.map fst (fst f)
      | None -> []) terms)
in
let cmr_gd_support_select goal_atoms rows_dep dtbl extra_dep
    max_premises max_fuel =
  let goal_atoms = setify goal_atoms in
  if goal_atoms = [] then None
  else begin
    let invalid = ref false in
    let atom_sel = ref goal_atoms in
    let id_sel = ref [] in
    let nonbound_sel = ref [] in
    let add_id i =
      if i < 0 then invalid := true
      else if not (List.mem i !id_sel) then id_sel := i :: !id_sel in
    let add_atom a =
      if not (List.exists (aconv a) !atom_sel) then
        atom_sel := !atom_sel @ [a] in
    let add_atom_bounds a =
      let (lo,hi) = cmr_gd_tbl_find dtbl a in
      (match lo with Some(_,_,ids) -> List.iter add_id ids | None -> ());
      (match hi with Some(_,_,ids) -> List.iter add_id ids | None -> ()) in
    List.iter add_atom_bounds goal_atoms;
    let over () = List.length !nonbound_sel >= max_premises in
    let add_nonbound i =
      if i < 0 then invalid := true
      else if not (List.mem i !nonbound_sel) then begin
        nonbound_sel := i :: !nonbound_sel;
        add_id i
      end in
    let rec grow fuel =
      if fuel <= 0 || over () then ()
      else begin
        let frontier = !atom_sel in
        let touched a = List.exists (aconv a) frontier in
        let adds_new atoms =
          List.exists (fun a -> not (List.exists (aconv a) frontier)) atoms in
        let row_cands = List.filter_map (fun (rid,th,(xs,_)) ->
            let ats = List.map fst xs in
            if not (List.mem rid !nonbound_sel) &&
               List.exists (fun (a,_) -> touched a) xs && adds_new ats
            then Some(List.length xs, rid, xs) else None) rows_dep in
        let row_cands = List.sort (fun (n1,r1,_) (n2,r2,_) ->
            if n1 <> n2 then compare n1 n2 else compare r1 r2) row_cands in
        List.iter (fun (_,rid,xs) ->
            if not (over ()) then begin
              if rid < 0 then invalid := true
              else begin
                add_nonbound rid;
                List.iter (fun (a,_) -> add_atom a) xs;
                List.iter (fun (a,_) -> add_atom_bounds a) xs
              end
            end) row_cands;
        let fact_cands = List.filter_map (fun (fid,th) ->
            let ats = cmr_gd_th_atoms th in
            if not (List.mem fid !nonbound_sel) &&
               ats <> [] && List.exists touched ats && adds_new ats
            then Some(List.length ats, fid, ats) else None) extra_dep in
        let fact_cands = List.sort (fun (n1,f1,_) (n2,f2,_) ->
            if n1 <> n2 then compare n1 n2 else compare f1 f2) fact_cands in
        List.iter (fun (_,fid,ats) ->
            if not (over ()) then begin
              if fid < 0 then invalid := true
              else begin
                add_nonbound fid;
                List.iter add_atom ats;
                List.iter add_atom_bounds ats
              end
            end) fact_cands;
        grow (fuel - 1)
      end in
    grow max_fuel;
    let atoms_now = !atom_sel in
    let final_cap = max_premises * 4 in
    let all_inside allowed ats =
      List.for_all (fun a -> List.exists (aconv a) allowed) ats in
    List.iter (fun (rid,th,(xs,_)) ->
        if List.length !nonbound_sel < final_cap &&
           not (List.mem rid !nonbound_sel) then begin
          let ats = List.map fst xs in
          if ats <> [] && all_inside atoms_now ats then add_nonbound rid
        end) rows_dep;
    List.iter (fun (fid,th) ->
        if List.length !nonbound_sel < final_cap &&
           not (List.mem fid !nonbound_sel) then begin
          let ats = cmr_gd_th_atoms th in
          if ats = [] || all_inside atoms_now ats then add_nonbound fid
        end) extra_dep;
    if !invalid || !id_sel = [] then None else Some !id_sel
  end
in
let cmr_gd_goal_form goal =
  let lf tm = bridge_lf_of_term tm in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match lf a, lf b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match lf a, lf b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      (match lf (lhand goal), lf (rand goal) with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | _ -> None
in
let cmr_gd_elim_rows goal_form rows_dep =
  let union_ids a b =
    List.fold_left (fun acc i ->
        if List.mem i acc then acc else i :: acc) a b in
  let basis = ref [] in
  List.iter (fun (rid,th,form) ->
      if rid >= 0 then begin
        let f = ref form and sup = ref [rid] in
        let changed = ref true and steps = ref 0 in
        while !changed && !steps < 8 do
          incr steps;
          changed := false;
          List.iter (fun (p,bf,bsup) ->
              let k = bridge_lf_coeff p (fst !f) in
              if not (Num.eq_num k cmr_zero) then begin
                f := bridge_lf_add !f (bridge_lf_scale (Num.minus_num k) bf);
                sup := union_ids bsup !sup;
                changed := true
              end) !basis
        done;
        let pick = List.fold_left (fun cur (a,k) ->
            let ak = Num.abs_num k in
            if Num.eq_num ak cmr_zero then cur else
            match cur with
            | None -> Some(a,ak)
            | Some(_,sk) ->
                let better =
                  (Num.eq_num ak cmr_one && not (Num.eq_num sk cmr_one)) ||
                  ((not (Num.eq_num ak cmr_one)) &&
                   (not (Num.eq_num sk cmr_one)) && Num.lt_num ak sk) in
                if better then Some(a,ak) else cur) None (fst !f) in
        (match pick with
         | None -> ()
         | Some(p,kp) ->
             let inv = Num.div_num cmr_one kp in
             let bf = bridge_lf_scale inv !f in
             basis := !basis @ [(p,bf,!sup)])
      end) rows_dep;
  let g = ref goal_form and gsup = ref [] in
  List.iter (fun (p,bf,bsup) ->
      let k = bridge_lf_coeff p (fst !g) in
      if not (Num.eq_num k cmr_zero) then begin
        g := bridge_lf_add !g (bridge_lf_scale (Num.minus_num k) bf);
        gsup := union_ids bsup !gsup
      end) !basis;
  (!g, !gsup)
in
let cmr_gd_elim_support goal rows_dep dtbl extra_dep =
  match cmr_gd_goal_form goal with
  | None -> None
  | Some gform ->
      let (res, rids) = cmr_gd_elim_rows gform rows_dep in
      let atoms = setify (List.map fst (fst res)) in
      let ids = ref [] in
      let add i =
        if i >= 0 && not (List.mem i !ids) then ids := i :: !ids in
      List.iter add rids;
      List.iter (fun a ->
          let (lo,hi) = cmr_gd_tbl_find dtbl a in
          (match lo with Some(_,_,is) -> List.iter add is | None -> ());
          (match hi with Some(_,_,is) -> List.iter add is | None -> ())) atoms;
      List.iter (fun (fid,th) ->
          let ats = cmr_gd_th_atoms th in
          if ats <> [] &&
             List.for_all (fun a -> List.exists (aconv a) atoms) ats
          then add fid) extra_dep;
      if !ids = [] then None else Some !ids
in
let cmr_gd_filter_ids ths ids =
  let rec go i = function
    | [] -> []
    | th :: rest ->
        if List.mem i ids then th :: go (i+1) rest else go (i+1) rest
  in go 0 ths
in
let cmr_gd_prem_table ths =
  let tbl = Hashtbl.create (List.length ths * 2 + 7) in
  List.iteri (fun i th ->
      let t = concl th in
      let h = Hashtbl.hash_param 12 64 t in
      let cur = match Hashtbl.find_opt tbl h with Some l -> l | None -> [] in
      Hashtbl.replace tbl h ((t,i) :: cur)) ths;
  tbl
in
let cmr_gd_prem_lookup tbl th =
  let t = concl th in
  let h = Hashtbl.hash_param 12 64 t in
  match Hashtbl.find_opt tbl h with
  | None -> None
  | Some l ->
      (try Some (snd (List.find (fun (t',_) -> aconv t' t) l))
       with Not_found -> None)
in
let cmr_gd_make_base_dtbl tbl prem_lookup ids_ok =
  let dtbl = cmr_gd_tbl_create () in
  let mk b =
    match b with
    | None -> None
    | Some(v,th) ->
        let ids =
          match prem_lookup th with
          | Some i -> [i]
          | None -> (ids_ok := false; [-1]) in
        Some(v,th,ids) in
  List.iter (fun (atom,(lo,hi)) ->
      cmr_gd_tbl_set dtbl atom (mk lo, mk hi)) tbl;
  dtbl
in
let cmr_gd_full_solve label ths goal =
  let n = List.length ths in
  if !cmr_stat_enabled then begin
    incr cmr_stat_q_prem_full_calls;
    cmr_stat_q_prem_full_sum := !cmr_stat_q_prem_full_sum + n;
    cmr_stat_add_max cmr_stat_q_prem_full_max n;
    cmr_stat_q_solver_actual_sum := !cmr_stat_q_solver_actual_sum + n;
    cmr_stat_add_max cmr_stat_q_solver_actual_max n
  end;
  let t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
  try
    let imp = cmr_prove_imps label ths goal in
    let th = List.fold_left (fun acc h -> MP acc h) imp ths in
    if !cmr_stat_enabled then
      cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
        (Sys.time () -. t0);
    th
  with Failure s ->
    if !cmr_stat_enabled then
      cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
        (Sys.time () -. t0);
    raise (Failure s)
in
let cmr_gd_reduced_solve label ths subgoal ids =
  let rths = cmr_gd_filter_ids ths ids in
  let n = List.length rths in
  let total = List.length ths in
  if n <= 0 || n >= total || n > 64 then None
  else begin
    if !cmr_stat_enabled then begin
      incr cmr_stat_q_prem_reduced_calls;
      cmr_stat_q_prem_reduced_sum := !cmr_stat_q_prem_reduced_sum + n;
      cmr_stat_add_max cmr_stat_q_prem_reduced_max n;
      cmr_stat_q_solver_actual_sum := !cmr_stat_q_solver_actual_sum + n;
      cmr_stat_add_max cmr_stat_q_solver_actual_max n
    end;
    let t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
    try
      let imp = cmr_prove_imps label rths subgoal in
      let th = List.fold_left (fun acc h -> MP acc h) imp rths in
      if !cmr_stat_enabled then
        cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
          (Sys.time () -. t0);
      Some th
    with Failure _ ->
      if !cmr_stat_enabled then
        cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
          (Sys.time () -. t0);
      None
  end
in
let cmr_q_dedup_ths ths =
  List.fold_left (fun acc th ->
      if List.exists (fun th' -> aconv (concl th') (concl th)) acc then acc
      else acc @ [th]) [] ths
in
let cmr_q_bound_thms tbl =
  List.concat (List.map (fun (_, (lo, hi)) ->
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) tbl)
in
let cmr_q_all_cert_thms rows extra_facts tbl =
  cmr_q_dedup_ths (List.map fst rows @ extra_facts @ cmr_q_bound_thms tbl)
in
let cmr_q_prove_all label rows extra_facts tbl goal =
  let t_start = if !cmr_stat_enabled then Sys.time () else 0.0 in
  let solver_before = if !cmr_stat_enabled then !cmr_stat_q_solver_actual_sum else 0 in
  let ths = cmr_q_all_cert_thms rows extra_facts tbl in
  let n_before = List.length ths in
  if !cmr_stat_enabled then begin
    incr cmr_stat_q_total;
    cmr_stat_q_prem_before_sum := !cmr_stat_q_prem_before_sum + n_before;
    cmr_stat_add_max cmr_stat_q_prem_before_max n_before;
    cmr_stat_q_rows_sum := !cmr_stat_q_rows_sum + List.length rows;
    cmr_stat_q_extra_sum := !cmr_stat_q_extra_sum + List.length extra_facts;
    cmr_stat_q_bounds_sum := !cmr_stat_q_bounds_sum +
      List.length (cmr_q_bound_thms tbl)
  end;
  try
    let prem_tbl = cmr_gd_prem_table ths in
    let prem_lookup th = cmr_gd_prem_lookup prem_tbl th in
    let ids_ok = ref true in
    let rows_dep = List.map (fun (th,form) ->
        let rid = match prem_lookup th with
          | Some i -> i
          | None -> (ids_ok := false; -1) in
        (rid, th, form)) rows in
    let base_dtbl = cmr_gd_make_base_dtbl tbl prem_lookup ids_ok in
    let extra_dep = List.filter_map (fun th ->
        match prem_lookup th with
        | Some i -> Some(i, th)
        | None -> (ids_ok := false; None)) extra_facts in
    let forbidden_vars =
      let terms = goal :: List.concat
          (List.map (fun th -> concl th :: hyp th) ths) in
      List.fold_left (fun acc t ->
          List.fold_left (fun acc v ->
              if List.mem v acc then acc else v :: acc) acc (frees t)) [] terms in
    let run_prop f =
      if !cmr_stat_enabled then begin
        incr cmr_stat_q_prop_calls;
        let t0 = Sys.time () in
        let r = f () in
        cmr_stat_q_prop_seconds := !cmr_stat_q_prop_seconds +.
          (Sys.time () -. t0);
        r
      end else f () in
    let base_cache = ref None in
    let get_base_prop () =
      match !base_cache with
      | Some r -> r
      | None ->
          let r = run_prop (fun ()
              -> cmr_gd_check_original_contra base_dtbl rows_dep) in
          base_cache := Some r;
          r in
    let goal_kind =
      match goal with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` -> (0,a,b)
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` -> (1,a,b)
      | _ when is_eq goal && type_of (lhand goal) = `:int` ->
          (2, lhand goal, rand goal)
      | _ when aconv goal `F` -> (3, goal, goal)
      | _ -> (4, goal, goal) in
    let prop_res = ref None in
    let eq_partial = ref None in
    (match goal_kind with
     | (0,a,b) ->
         (match cmr_gd_direct_le base_dtbl a b with
          | Some th -> prop_res := Some(th, [])
          | None ->
              (match run_prop (fun () ->
                   cmr_gd_refute_le base_dtbl rows_dep forbidden_vars a b) with
               | Some(th,sup) -> prop_res := Some(th,sup)
               | None -> ()))
     | (1,a,b) ->
         (match run_prop (fun () ->
              cmr_gd_refute_lt base_dtbl rows_dep forbidden_vars a b) with
          | Some(th,sup) -> prop_res := Some(th,sup)
          | None -> ())
     | (2,a,b) ->
         if !cmr_stat_enabled then incr cmr_stat_q_eq_splits;
         let r1 = match cmr_gd_direct_le base_dtbl a b with
           | Some th -> Some(th, [])
           | None -> run_prop (fun () ->
               cmr_gd_refute_le base_dtbl rows_dep forbidden_vars a b) in
         let r2 = match cmr_gd_direct_le base_dtbl b a with
           | Some th -> Some(th, [])
           | None -> run_prop (fun () ->
               cmr_gd_refute_le base_dtbl rows_dep forbidden_vars b a) in
         (match r1, r2 with
          | Some(h1,sup1), Some(h2,sup2) ->
              (try
                 let eqth =
                   EQ_MP (ISPECL [a;b] INT_LE_ANTISYM) (CONJ h1 h2) in
                 prop_res := Some(eqth, sup1 @ sup2)
               with Failure _ -> ())
          | Some(h1,sup1), None ->
              eq_partial := Some(0,a,b,h1,sup1)
          | None, Some(h2,sup2) ->
              eq_partial := Some(1,a,b,h2,sup2)
          | None,None -> ())
     | (3,_,_) ->
         (match get_base_prop () with
          | Some(fth,sup) -> prop_res := Some(fth,sup)
          | None -> ())
     | _ -> ());
    let solve_subgoal sub_label subgoal =
      match get_base_prop () with
      | Some(fth,_) ->
          (try (CONTR subgoal fth, cmr_gd_outcome_prop)
           with Failure _ ->
             (cmr_gd_full_solve label ths subgoal, cmr_gd_outcome_fallback))
      | None ->
          if !cmr_stat_enabled then incr cmr_stat_q_prop_inconclusive;
          let goal_atoms = cmr_gd_goal_atoms subgoal in
          let seen = ref [] in
          let attempt_sel sel =
            match sel with
            | None -> None
            | Some ids ->
                let k = List.sort compare ids in
                if List.mem k !seen then None
                else begin
                  seen := k :: !seen;
                  cmr_gd_reduced_solve (sub_label ^ "_red") ths subgoal ids
                end in
          let select_timed f =
            if !ids_ok then begin
              let t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
              let r = f () in
              if !cmr_stat_enabled then
                cmr_stat_q_select_seconds := !cmr_stat_q_select_seconds +.
                  (Sys.time () -. t0);
              r
            end else None in
          let rec try_tiers = function
            | [] -> None
            | tier :: rest ->
                let sel = select_timed (fun () ->
                    cmr_gd_support_select goal_atoms rows_dep base_dtbl
                      extra_dep tier 4) in
                (match attempt_sel sel with
                 | Some th -> Some th
                 | None -> try_tiers rest) in
          let elim_res =
            match attempt_sel (select_timed (fun () ->
                cmr_gd_elim_support subgoal rows_dep base_dtbl extra_dep)) with
            | Some th -> Some th
            | None -> try_tiers [2;4] in
          (match elim_res with
           | Some th -> (th, cmr_gd_outcome_reduced)
           | None ->
               (cmr_gd_full_solve label ths subgoal,
                cmr_gd_outcome_fallback)) in
    let final_th, outcome, prop_sup =
      match !prop_res with
      | Some(th,sup) -> (th, cmr_gd_outcome_prop, sup)
      | None ->
          (match goal_kind, !eq_partial with
           | (2,a,b), Some(0,_,_,h_ab,sup) ->
               let (h_ba, tag) = solve_subgoal (label ^ "_eq_rev")
                   (BRIDGE_INT_LE b a) in
               let eqth =
                 EQ_MP (ISPECL [a;b] INT_LE_ANTISYM) (CONJ h_ab h_ba) in
               (eqth, tag, sup)
           | (2,a,b), Some(1,_,_,h_ba,sup) ->
               let (h_ab, tag) = solve_subgoal (label ^ "_eq_fwd")
                   (BRIDGE_INT_LE a b) in
               let eqth =
                 EQ_MP (ISPECL [a;b] INT_LE_ANTISYM) (CONJ h_ab h_ba) in
               (eqth, tag, sup)
           | (4,_,_), _ ->
               if !cmr_stat_enabled then incr cmr_stat_q_unsupported;
               let th = cmr_gd_full_solve label ths goal in
               (th, cmr_gd_outcome_fallback, [])
           | _ ->
               let (th, tag) = solve_subgoal label goal in
               (th, tag, [])) in
    if !cmr_stat_enabled then begin
      let elapsed = Sys.time () -. t_start in
      cmr_stat_q_seconds := !cmr_stat_q_seconds +. elapsed;
      let sup_ids = List.fold_left (fun acc i ->
          if i < 0 || List.mem i acc then acc else i :: acc) [] prop_sup in
      let sup_n = List.length sup_ids in
      cmr_stat_q_prop_support_sum := !cmr_stat_q_prop_support_sum + sup_n;
      cmr_stat_add_max cmr_stat_q_prop_support_max sup_n;
      if outcome = cmr_gd_outcome_prop then incr cmr_stat_q_prop_proven
      else if outcome = cmr_gd_outcome_reduced then incr cmr_stat_q_reduced
      else incr cmr_stat_q_fallback;
      let solver_used =
        !cmr_stat_q_solver_actual_sum - solver_before in
      let out_name = if outcome = cmr_gd_outcome_prop then "prop_proven"
        else if outcome = cmr_gd_outcome_reduced then "reduced_support"
        else "fallback" in
      Printf.eprintf
        "CMR_GD event=query label=%s outcome=%s premises_before=%d premises_solver=%d prop_support=%d\n%!"
        label out_name n_before solver_used sup_n
    end;
    final_th
  with Failure s ->
    if !cmr_stat_enabled then begin
      cmr_stat_q_seconds := !cmr_stat_q_seconds +. (Sys.time () -. t_start);
      incr cmr_stat_q_refused;
      let solver_used =
        !cmr_stat_q_solver_actual_sum - solver_before in
      Printf.eprintf
        "CMR_GD event=query label=%s outcome=refused premises_before=%d premises_solver=%d reason=%s\n%!"
        label n_before solver_used s
    end;
    raise (Failure s)
in
(* END CMR_GOALDIR_STANDALONE *)

let cmr_q_residual_form target_form free_atoms rows =
  cmr_eliminate target_form (List.map snd rows) free_atoms
in
let cmr_q_residual_bad target_form free_atoms rows pnum =
  let residual = cmr_q_residual_form target_form free_atoms rows in
  List.filter_map (fun (a,k) ->
      if Num.eq_num (Num.mod_num k pnum) cmr_zero then None else Some a) (fst residual)
in
(* Linear facts `lhs <= rhs` (or `lhs < rhs`) from the decoded context,
   represented as `rhs - lhs (- 1) >= 0`.  They are only used to derive
   candidate table bounds via exact certificates; no name or literal is
   inspected. *)
let cmr_q_ineq_forms extra_facts =
  List.filter_map (fun th ->
      let t = concl th in
      match t with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some fa, Some fb ->
               Some(th, bridge_lf_add fb (bridge_lf_neg fa))
           | _ -> None)
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some fa, Some fb ->
               Some(th, bridge_lf_add
                      (bridge_lf_add fb (bridge_lf_neg fa))
                      ([], Num.minus_num cmr_one))
           | _ -> None)
      | _ -> None) extra_facts
in
let cmr_q_ineq_pass extra_facts tbl0 =
  let forms = cmr_q_ineq_forms extra_facts in
  let changed = ref false in
  let tbl = ref tbl0 in
  let rec loop it =
    if it >= 4 then !tbl else begin
      changed := false;
      List.iter (fun (th,(xs,c)) ->
          List.iter (fun (a,k) ->
              if not (Num.eq_num k cmr_zero) then begin
                match cmr_rest_bounds !tbl xs c a 1 with
                | None -> ()
                | Some(rhi,bths) ->
                    let q = Num.div_num (Num.minus_num rhi) k in
                    if Num.lt_num cmr_zero k then begin
                      let v = Num.ceiling_num q in
                      let (lo_cur,_) = cmr_tbl_find !tbl a in
                      let better = match lo_cur with
                        | None -> true
                        | Some(lv,_) -> Num.lt_num lv v in
                      if better then begin
                        let goal = BRIDGE_INT_LE (bridge_int_lit v) a in
                        let ths = th :: bths in
                        (try
                           let proof = cmr_mp_prove ths goal in
                           let (_,hi0) = cmr_tbl_find !tbl a in
                           tbl := cmr_tbl_set !tbl a (Some(v,proof), hi0);
                           changed := true
                         with Failure _ -> ())
                      end
                    end else begin
                      let v = Num.floor_num q in
                      let (_,hi_cur) = cmr_tbl_find !tbl a in
                      let better = match hi_cur with
                        | None -> true
                        | Some(hv,_) -> Num.lt_num v hv in
                      if better then begin
                        let goal = BRIDGE_INT_LE a (bridge_int_lit v) in
                        let ths = th :: bths in
                        (try
                           let proof = cmr_mp_prove ths goal in
                           let (lo0,_) = cmr_tbl_find !tbl a in
                           tbl := cmr_tbl_set !tbl a (lo0, Some(v,proof));
                           changed := true
                         with Failure _ -> ())
                      end
                    end
              end) xs) forms;
      if !changed then loop (it+1) else !tbl
    end in
  loop 0
in
let cmr_q_small_domain tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  match lo, hi with
  | Some(lv,_), Some(hv,_) when
      Num.le_num (Num.sub_num hv lv) (Num.num_of_int 4) ->
      let rec go acc v =
        if Num.lt_num hv v then List.rev acc
        else go (v :: acc) (Num.add_num v cmr_one) in
      Some(go [] lv)
  | _ -> None
in
let cmr_q_relation_goals tbl residual pnum =
  let (xs,c) = residual in
  let bad = List.filter (fun (_,k) ->
      not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) xs in
  let bad_atoms = List.map fst bad in
  let doms = List.map (fun a ->
      match cmr_q_small_domain tbl a with
      | Some d -> Some(a,d)
      | None -> None) bad_atoms in
  if bad_atoms = [] || List.exists (fun x -> x = None) doms then []
  else begin
    let doms = List.filter_map (fun x -> x) doms in
    let size = List.fold_left (fun acc (_,d) ->
        Num.mult_num acc (Num.num_of_int (List.length d))) cmr_one doms in
    if Num.lt_num (Num.num_of_int 256) size then []
    else begin
      let rec enum = function
        | [] -> [[]]
        | (a,vals)::rest ->
            let tails = enum rest in
            List.concat (List.map (fun v ->
                List.map (fun tl -> (a,v)::tl) tails) vals) in
      let assignments = enum doms in
      let eval asg =
        let s = List.fold_left (fun acc (a,y) ->
            let k = bridge_lf_coeff a bad in
            Num.add_num acc (Num.mult_num k y)) c asg in
        Num.mod_num s pnum in
      let feasible = List.filter (fun asg ->
          Num.eq_num (eval asg) cmr_zero) assignments in
      if feasible = [] then []
      else begin
        let rels = ref [] in
        let add_rel terms const =
          if not (List.exists (fun (t',c') ->
              Num.eq_num c' const &&
              List.for_all (fun (a,k) ->
                  Num.eq_num k (bridge_lf_coeff a t')) terms &&
              List.for_all (fun (a,k) ->
                  Num.eq_num k (bridge_lf_coeff a terms)) t') !rels)
          then rels := (terms, const) :: !rels in
        List.iter (fun a ->
            let vals = List.map (fun asg -> List.assoc a asg) feasible in
            match vals with
            | v::_ when List.for_all (Num.eq_num v) vals ->
                add_rel [(a,cmr_one)] v
            | _ -> ()) bad_atoms;
        let n = List.length bad_atoms in
        for i = 0 to n-1 do
          for j = i+1 to n-1 do
            let a = List.nth bad_atoms i and b = List.nth bad_atoms j in
            List.iter (fun (s1,s2) ->
                let vals = List.map (fun asg ->
                    Num.add_num (Num.mult_num s1 (List.assoc a asg))
                      (Num.mult_num s2 (List.assoc b asg))) feasible in
                match vals with
                | v::_ when List.for_all (Num.eq_num v) vals ->
                    add_rel [(a,s1);(b,s2)] v
                | _ -> ()) [(cmr_one,cmr_one);(cmr_one,Num.minus_num cmr_one)]
          done
        done;
        List.map (fun (terms,const) ->
            let lhs = bridge_lf_term (terms, cmr_zero) in
            mk_eq(lhs, bridge_int_lit const)) !rels
      end
    end
  end
in
let cmr_q_endpoint_values tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  let vals = (match lo with Some(v,_) -> [v] | None -> []) @
             (match hi with Some(v,_) -> [v] | None -> []) in
  List.fold_left (fun acc v ->
      if List.exists (Num.eq_num v) acc then acc else acc @ [v]) [] vals
in
let cmr_q_force_endpoint_pass label rows extra_facts tbl a attempts_ref max_attempts =
  let vals = cmr_q_endpoint_values tbl a in
  let rec go = function
    | [] -> None
    | v :: rest ->
        if !attempts_ref >= max_attempts then None
        else begin
          incr attempts_ref;
          let goal = mk_eq(a, bridge_int_lit v) in
          match (try Some(cmr_q_prove_all label rows extra_facts tbl goal)
                 with Failure _ -> None) with
          | Some eqth -> Some(v, eqth)
          | None -> go rest
        end in
  go vals
in
let cmr_q_add_forced rows a v eqth =
  let form = match bridge_lf_row_of_thm eqth with
    | Some f when not (cmr_lf_zero f) -> f
    | _ -> failwith "CMR_Q: cannot linearise forced equality" in
  rows @ [(eqth, form)]
in
let cmr_q_cond_wrap_info a =
  if not (is_cond a) then None else
  try
    let (c,(x,y)) = dest_cond a in
    if not (is_binop `(<):int->int->bool` c) then None else
    let (t,B) = dest_binop `(<):int->int->bool` c in
    if not (aconv x t) then None else
    if not (is_binop `(-):int->int->int` y) then None else
    let (y1,y2) = dest_binop `(-):int->int->int` y in
    if aconv y1 t && aconv y2 B then Some(a,t,B) else None
  with _ -> None
in
let cmr_q_product_rhs_val_atom extra_facts =
  let counts = ref [] in
  let bump a =
    let rec go = function
      | [] -> [(a,1)]
      | (b,n)::rest when aconv a b -> (b,n+1)::rest
      | p::rest -> p :: go rest in
    counts := go !counts in
  List.iter (fun th ->
      let t = concl th in
      let rhs = match t with
        | Comb(Comb(Const("int_le",_),_),b) when type_of b = `:int` -> Some b
        | Comb(Comb(Const("int_lt",_),_),b) when type_of b = `:int` -> Some b
        | _ -> None in
      match rhs with
      | None -> ()
      | Some b ->
          (match bridge_lf_of_term b with
           | Some([(a,k)],_) when not (Num.eq_num k cmr_zero) ->
               (match cmr_q_dest_val_atom a with
                | Some _ -> bump a
                | None -> ())
           | _ -> ())) extra_facts;
  match !counts with
  | [] -> None
  | (a,n)::rest ->
      let best = List.fold_left (fun (ba,bn) (x,m) ->
          if m > bn then (x,m) else (ba,bn)) (a,n) rest in
      if snd best > 1 then Some(fst best) else None
in
let cmr_q_ground_prove tag goal =
  try Some(cmr_q_prove_all tag [] [] [] goal)
  with Failure _ ->
    try Some(prove(goal, CONV_TAC INT_REDUCE_CONV))
    with Failure _ -> None
in
let cmr_q_high_word_bound_facts label pnum operand d_int_tm d_form
    rows extra_facts tbl =
  let pnum_int = bridge_int_lit pnum in
  let rec bitlen k pow =
    if Num.lt_num pnum pow then k
    else bitlen (k+1) (Num.mult_num pow (Num.num_of_int 2)) in
  let n = bitlen 0 (Num.num_of_int 1) in
  let base_num = Num.power_num (Num.num_of_int 2) (Num.num_of_int n) in
  let base_tm = bridge_int_lit base_num in
  let atoms = List.fold_left (fun acc (_,(xs,_)) ->
      List.fold_left (fun acc (a,_) ->
          if List.exists (aconv a) acc then acc else a :: acc) acc xs)
      [] rows in
  let infos = List.filter_map cmr_q_cond_wrap_info atoms in
  let c_atom_opt = cmr_q_product_rhs_val_atom extra_facts in
  let proved ths =
    let rec go acc = function
      | [] -> Some(List.rev acc)
      | None :: _ -> None
      | Some th :: rest -> go (th :: acc) rest in
    go [] ths in
  List.concat (List.map (fun (w0,t,bw0) ->
      match c_atom_opt, bridge_lf_of_term t with
      | Some c_tm, Some([(h_atom,k)],c0) when Num.eq_num k cmr_one ->
          (match cmr_q_dest_val_atom c_tm with
           | None -> []
           | Some cw ->
               let cbits = bridge_word_width (type_of cw) in
               let c_num = Num.sub_num (cmr_pow2 cbits) cmr_one in
               let c_tm_int = bridge_int_lit c_num in
               let ell_form = bridge_lf_add d_form
                   (bridge_lf_neg
                      (bridge_lf_scale base_num ([(h_atom,cmr_one)], cmr_zero))) in
               let ell_tm = bridge_lf_term ell_form in
               let lt a b = mk_binop `(<):int->int->bool` a b in
               let le a b = BRIDGE_INT_LE a b in
               let bminus2 = mk_binop `(-):int->int->int` base_tm
                   (bridge_int_lit (Num.num_of_int 2)) in
               let c_upper = mk_binop bridge_int_mul_tm c_tm_int bminus2 in
               let pre = label ^ "_hw" in
               let goals =
                 [ ("base_pos", lt (bridge_int_lit cmr_zero) base_tm) ;
                   ("ell_nonneg", le (bridge_int_lit cmr_zero) ell_tm) ;
                   ("decomp", mk_eq(
                      mk_binop bridge_int_add_tm
                        (mk_binop bridge_int_mul_tm h_atom base_tm) ell_tm,
                      d_int_tm)) ;
                   ("D_upper", le d_int_tm c_upper) ;
                   ("one_le_C", le (bridge_int_lit cmr_one) c_tm_int) ] in
               let ths = List.map (fun (tag,g) ->
                   try Some(cmr_q_prove_all (pre ^ "_" ^ tag)
                       rows extra_facts tbl g)
                   with Failure _ ->
                     (if tag = "base_pos" || tag = "one_le_C"
                      then cmr_q_ground_prove (pre ^ "_" ^ tag) g
                      else if tag = "decomp"
                      then (try Some(prove(g, CONV_TAC INT_RING)) with Failure _ -> None)
                      else None)) goals in
               (match proved ths with
                | None -> []
                | Some ths ->
                    let ant = end_itlist CONJ ths in
                    let hle = MP (ISPECL
                        [h_atom; ell_tm; d_int_tm; base_tm; c_tm_int]
                        CMQ_HIGH_WORD_LT_DIVIDEND) ant in
                    [hle]))
      | _ -> []) infos)
in
let cmr_q_wrap_pass label rows extra_facts tbl =
  let atoms = List.fold_left (fun acc (_,(xs,_)) ->
      List.fold_left (fun acc (a,_) ->
          if List.exists (aconv a) acc then acc else a :: acc) acc xs)
      [] rows in
  let infos = List.filter_map cmr_q_cond_wrap_info atoms in
  let rows = ref rows and tbl = ref tbl and changed = ref false in
  List.iter (fun (a,t,B) ->
      let one_goal = BRIDGE_INT_LE (bridge_int_lit cmr_one) B in
      let h_one =
        try Some(cmr_q_prove_all (label ^ "_wrap_one")
            !rows extra_facts !tbl one_goal)
        with Failure _ -> None in
      match h_one with
      | None -> ()
      | Some h_one ->
          let try_eq h_cond lem =
            try
              let ant = CONJ h_one h_cond in
              let eq_th = MP (ISPECL [t;B] lem) ant in
              let form = match bridge_lf_row_of_thm eq_th with
                | Some f when not (cmr_lf_zero f) -> Some f
                | _ -> None in
              match form with
              | None -> false
              | Some f ->
                  if List.exists (fun (th,_) ->
                      aconv (concl th) (concl eq_th)) !rows then true
                  else begin
                    rows := !rows @ [(eq_th, f)];
                    changed := true;
                    true
                  end
            with Failure _ -> false in
          let did_eq =
            (try
               let h = cmr_q_prove_all (label ^ "_wrap_lt")
                   !rows extra_facts !tbl (mk_binop `(<):int->int->bool` t B) in
               try_eq h CMQ_COND_WRAP_EQ
             with Failure _ -> false) ||
            (try
               let h = cmr_q_prove_all (label ^ "_wrap_ge")
                   !rows extra_facts !tbl (BRIDGE_INT_LE B t) in
               try_eq h CMQ_COND_WRAP_GE
             with Failure _ -> false) in
          if not did_eq then begin
            try
              let h0 = cmr_q_prove_all (label ^ "_wrap_lo")
                  !rows extra_facts !tbl
                  (BRIDGE_INT_LE (bridge_int_lit cmr_zero) t) in
              let hle = cmr_q_prove_all (label ^ "_wrap_hi")
                  !rows extra_facts !tbl (BRIDGE_INT_LE t B) in
              let ant = CONJ h_one (CONJ h0 hle) in
              let bnd = MP (ISPECL [t;B] CMQ_COND_WRAP_BOUND) ant in
              let lo_th = CONJUNCT1 bnd and hi_th = CONJUNCT2 bnd in
              match bridge_lf_num B with
              | Some bnum ->
                  let hi_v = Num.sub_num bnum cmr_one in
                  let tbl' = cmr_q_apply_bounds !tbl
                      [(a,0,cmr_zero,lo_th);(a,1,hi_v,hi_th)] in
                  tbl := tbl';
                  changed := true
              | None -> ()
            with Failure _ -> ()
          end) infos;
  (!rows, !tbl, !changed)
in
let cmr_q_quiet_pass label target_form free_atoms pnum atoms_all
    rows_in extra_facts tbl_in forced_in max_attempts =
  let attempts = ref 0 in
  let rec loop rows tbl forced =
    if !attempts >= max_attempts then (rows, tbl, forced)
    else begin
      let tbl =
        try cmr_q_ineq_pass extra_facts tbl with Failure _ -> tbl in
      let tbl =
        try cmr_propagate rows tbl with Failure _ -> tbl in
      let (rows, tbl, _) =
        cmr_q_wrap_pass label rows extra_facts tbl in
      let bad = cmr_q_residual_bad target_form free_atoms rows pnum in
      let is_forced a = List.exists (fun (a',_,_) -> aconv a a') forced in
      let small a =
        match cmr_tbl_find tbl a with
        | Some(lv,_), Some(hv,_) -> Num.le_num (Num.sub_num hv lv) cmr_one
        | _ -> false in
      let bad_cands = List.filter (fun a ->
          not (is_forced a) && small a) bad in
      let other_cands = List.filter (fun a ->
          not (is_forced a) && small a &&
          not (List.exists (aconv a) bad)) atoms_all in
      let cands = bad_cands @ other_cands in
      let res = List.fold_left (fun acc a ->
          match acc with
          | Some _ -> acc
          | None ->
              (match cmr_q_force_endpoint_pass label rows extra_facts tbl a
                       attempts max_attempts with
               | Some(v,eqth) ->
                   let rows' = cmr_q_add_forced rows a v eqth in
                   let tbl' = cmr_update_tbl_eq tbl a v eqth in
                   Some(rows', tbl', forced @ [(a,v,eqth)])
               | None -> None)) None cands in
      match res with
      | Some(rows',tbl',forced') -> loop rows' tbl' forced'
      | None ->
          if !attempts >= max_attempts then (rows, tbl, forced)
          else begin
            let residual = cmr_q_residual_form target_form free_atoms rows in
            let goals = cmr_q_relation_goals tbl residual pnum in
            let rec try_rels = function
              | [] -> (rows, tbl, forced)
              | goal :: rest ->
                  if !attempts >= max_attempts then (rows, tbl, forced)
                  else begin
                    incr attempts;
                    match
                      (try Some(cmr_q_prove_all "cmr_q_relation"
                                  rows extra_facts tbl goal)
                       with Failure _ -> None) with
                    | Some eqth ->
                        let form = match bridge_lf_row_of_thm eqth with
                          | Some f when not (cmr_lf_zero f) -> f
                          | _ -> failwith "CMR_Q: cannot linearise relation" in
                        loop (rows @ [(eqth, form)]) tbl forced
                    | None -> try_rels rest
                  end in
            try_rels goals
          end
    end in
  loop rows_in tbl_in forced_in
in
let cmr_q_branch_force label target_form free_atoms pnum atoms_all
    rows_in extra_facts tbl_in forced_in max_attempts =
  let attempts = ref 0 in
  let idx_of a =
    let rec go i = function
      | [] -> 1000000
      | b :: rest -> if aconv a b then i else go (i + 1) rest in
    go 0 atoms_all in
  let rec loop rows tbl forced =
    if !attempts >= max_attempts then (rows, tbl, forced)
    else begin
      let is_forced a = List.exists (fun (a',_,_) -> aconv a a') forced in
      let width_in tb a =
        match cmr_tbl_find tb a with
        | Some(lv,_), Some(hv,_) -> Some(Num.sub_num hv lv)
        | _ -> None in
      let key_in tb a =
        match width_in tb a with
        | Some w -> (0, w, idx_of a)
        | None -> (1, cmr_zero, idx_of a) in
      let cmp_key (u1,w1,i1) (u2,w2,i2) =
        if u1 <> u2 then compare u1 u2
        else let c = Num.compare_num w1 w2 in
             if c <> 0 then c else compare i1 i2 in
      let forms_atoms f = List.map fst (fst f) in
      let score_atom a =
        let scores = List.filter_map (fun (_,f) ->
            let ats = forms_atoms f in
            if List.exists (aconv a) ats && List.exists is_forced ats then
              let unk = List.filter (fun x -> not (is_forced x)) ats in
              Some (List.length unk)
            else None) rows in
        let min_unk = List.fold_left min 1000000 scores in
        let w = match width_in tbl a with Some w -> w | None -> cmr_q_pow2 300 in
        (min_unk, w, idx_of a) in
      let bad = cmr_q_residual_bad target_form free_atoms rows pnum in
      let bad = List.filter (fun a -> not (is_forced a)) bad in
      if bad = [] then (rows, tbl, forced)
      else begin
        let bad_bins = List.sort (fun a b -> cmp_key (key_in tbl a) (key_in tbl b))
            (List.filter (fun a ->
                 match width_in tbl a with Some w -> Num.le_num w cmr_one | None -> false) bad) in
        let unit_atoms =
          List.fold_left (fun acc (_,(xs,_)) ->
              if List.exists is_forced (List.map fst xs) then
                List.fold_left (fun acc (a,k) ->
                    if Num.eq_num (Num.abs_num k) cmr_one && not (is_forced a) &&
                       (match width_in tbl a with Some _ -> true | None -> false)
                    then if List.exists (aconv a) acc then acc else acc @ [a]
                    else acc) acc xs
              else acc) [] rows in
        let unit_cands = List.sort (fun a b ->
            cmp_key (score_atom a) (score_atom b)) unit_atoms in
        let all_cands = List.sort (fun a b -> cmp_key (key_in tbl a) (key_in tbl b))
            (List.filter (fun a ->
                 match width_in tbl a with Some _ -> true | None -> false) bad) in
        let rec try_list = function
          | [] -> None
          | a :: rest ->
              if !attempts >= max_attempts then None
              else
                (match cmr_q_force_endpoint_pass label rows extra_facts tbl a
                         attempts max_attempts with
                 | Some(v,eqth) -> Some(a,v,eqth)
                 | None -> try_list rest) in
        let res =
          match try_list bad_bins with
          | Some _ as r -> r
          | None ->
              (match try_list unit_cands with
               | Some _ as r -> r
               | None -> try_list all_cands) in
        match res with
        | Some(a,v,eqth) ->
            let rows' = cmr_q_add_forced rows a v eqth in
            let tbl' = cmr_update_tbl_eq tbl a v eqth in
            loop rows' tbl' (forced @ [(a,v,eqth)])
        | None -> (rows, tbl, forced)
      end
    end in
  loop rows_in tbl_in forced_in
in
let cmr_q_lf_same f1 f2 =
  cmr_lf_zero (bridge_lf_add f1 (bridge_lf_neg f2))
in
let cmr_q_folded_val_atom a =
  match cmr_q_dest_val_atom a with
  | Some w ->
      (match cmr_q_word_subword w with
       | Some(jw,_,_) ->
           (match cmr_q_word_binary "word_join" jw with
            | Some _ -> true
            | None -> false)
       | None -> false)
  | None -> false
in
let cmr_q_quotient_candidates pnum rows =
  let cands = ref [] in
  let add_form a sign form =
    if List.length !cands < 64 &&
       not (List.exists (fun (_,_,f') -> cmr_q_lf_same form f') !cands) then
      cands := !cands @ [(a, sign, form)] in
  let add a sign =
    let form = if sign > 0 then ([(a,cmr_one)], cmr_zero)
               else ([(a,Num.minus_num cmr_one)], cmr_zero) in
    add_form a sign form in
  let add_off a off =
    let form = if Num.eq_num off cmr_zero then ([(a,cmr_one)], cmr_zero)
               else ([(a,cmr_one)], off) in
    add_form a 1 form in
  List.iter (fun (_,(xs,c)) ->
      List.iter (fun (a,k) ->
          if Num.eq_num k pnum || Num.eq_num k (Num.minus_num pnum) then begin
            add a 1; add a (-1)
          end;
          if cmr_q_folded_val_atom a then begin
            add_off a (Num.minus_num cmr_one);
            add_off a cmr_zero;
            add_off a cmr_one
          end) xs;
      if List.length xs = 3 then begin
        let info = List.filter_map (fun (a,k) ->
            match cmr_q_dest_val_atom a with
            | Some w -> Some(a, k, bridge_word_width (type_of w))
            | None -> None) xs in
        List.iter (fun (h,kh,bits) ->
            let big = cmr_q_pow2 bits in
            if Num.eq_num (Num.abs_num kh) big then begin
              let rest = List.filter (fun (a,_) -> not (aconv a h)) xs in
              match rest with
              | [(l,kl); (x,kx)]
                  when Num.eq_num (Num.abs_num kl) cmr_one &&
                       Num.lt_num cmr_one (Num.abs_num kx) &&
                       not (Num.eq_num (Num.abs_num kx) big) ->
                  let preferred = if Num.lt_num kx cmr_zero then 1 else -1 in
                  add x preferred; add x (-preferred)
              | _ -> ()
            end) info
      end;
      if List.length xs = 4 &&
         Num.le_num (Num.abs_num c) cmr_one &&
         not (Num.eq_num c cmr_zero) then begin
        let val_info = List.filter_map (fun (a,k) ->
            match cmr_q_dest_val_atom a with
            | Some w -> Some(a, k, bridge_word_width (type_of w))
            | None -> None) xs in
        let max_bits = List.fold_left (fun m (_,_,b) -> max m b) 0 val_info in
        let big = cmr_q_pow2 max_bits in
        let has_big_carry = List.exists (fun (_,k) ->
            Num.eq_num (Num.abs_num k) big) xs in
        if has_big_carry && max_bits > 0 then
          let off = Num.minus_num c in
          List.iter (fun (a,k,_) ->
              if Num.eq_num (Num.abs_num k) cmr_one then begin
                add_off a cmr_zero;
                add_off a off
              end) val_info
      end;
      (* Generic structural quotient probe: any row containing a coefficient
         equal to the word base 2^bits of its word-valued atoms can expose a
         quotient-like word value with unit coefficient.  No atom name,
         modulus or routine literal is inspected; order is deterministic. *)
      let val_info_all = List.filter_map (fun (a,k) ->
          match cmr_q_dest_val_atom a with
          | Some w -> Some(a, k, bridge_word_width (type_of w))
          | None -> None) xs in
      if val_info_all <> [] then begin
        let max_bits_all = List.fold_left (fun m (_,_,b) -> max m b) 0 val_info_all in
        let big_all = cmr_q_pow2 max_bits_all in
        let has_big_all = List.exists (fun (_,k) ->
            Num.eq_num (Num.abs_num k) big_all) xs in
        if has_big_all && max_bits_all > 0 then
          List.iter (fun (a,k,_) ->
              if Num.eq_num (Num.abs_num k) cmr_one then
                add_off a cmr_zero) val_info_all
      end) rows;
  !cands
in
let cmr_q_try_quotient_error pnum pterm operand dividend w_num
    d_int_tm d_eq_int_th w_int_tm w_eq_int_th d_form w_form
    rows_in extra_facts tbl_in atoms_all free_atoms forced_in w =
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let q_start = if cmr_dbg_enabled then Sys.time () else 0.0 in
  let q_failed_obligations = ref 0 in
  let q_failed_seconds = ref 0.0 in
  let q_candidate_attempts = ref 0 in
  let q_bound_reuse = ref 0 in
  let q_bound_fail_reuse = ref 0 in
  let q_success_info = ref None in
  let high_facts =
    try cmr_q_high_word_bound_facts "cmr_q_hw" pnum operand
        d_int_tm d_form rows_in extra_facts tbl_in
    with Failure _ -> [] in
  let extra_facts = extra_facts @ high_facts in
  let (rows, tbl, forced) =
    cmr_q_quiet_pass "cmr_q_quiet" target_form free_atoms pnum atoms_all
      rows_in extra_facts tbl_in forced_in 48 in
  let cmr_dbg_form_string (xs,c) =
    String.concat " + "
      (List.map (fun (a,k) -> Num.string_of_num k ^ "*" ^ string_of_term a) xs)
    ^ " + " ^ Num.string_of_num c in
  let candidates = cmr_q_quotient_candidates pnum rows in
  if cmr_dbg_enabled then begin
    cmr_dbg_msg (Printf.sprintf "QUOT_QUIET_DONE elapsed_s=%.3f rows=%d candidates=%d"
      (Sys.time () -. q_start) (List.length rows) (List.length candidates));
    List.iteri (fun i (_,f) ->
        cmr_dbg_msg (Printf.sprintf "QUIET_ROW[%d] %s" i (cmr_dbg_form_string f))) rows;
    let res = cmr_q_residual_form target_form free_atoms rows in
    cmr_dbg_msg ("QUIET_RESIDUAL " ^ cmr_dbg_form_string res);
    List.iteri (fun i (a, sign, f) ->
        cmr_dbg_msg (Printf.sprintf "QUOT_CAND[%d] atom=%s sign=%d form=%s"
          i (string_of_term a) sign (cmr_dbg_form_string f))) candidates
  end;
  let log_summary close_reason =
    if cmr_dbg_enabled then begin
      let elapsed = Sys.time () -. q_start in
      let success = match !q_success_info with
        | None -> ""
        | Some(idx, atom, strat, branches) ->
            Printf.sprintf
              " success_index=%d success_candidate=%s success_strategy=%s success_branches=%s"
              idx atom strat branches in
      cmr_dbg_msg (Printf.sprintf
        "QUOT_SUMMARY close=%s elapsed_s=%.3f candidates=%d candidate_attempts=%d failed_obligations=%d failed_obligation_cpu_s=%.3f bound_reuse=%d bound_fail_reuse=%d%s"
        close_reason elapsed (List.length candidates) !q_candidate_attempts
        !q_failed_obligations !q_failed_seconds !q_bound_reuse !q_bound_fail_reuse
        success)
    end in
  let p_int_tm = mk_comb(`int_of_num:num->int`, pterm) in
  let two_int_tm = bridge_int_lit (Num.num_of_int 2) in
  let two_p_int_tm = mk_binop bridge_int_mul_tm two_int_tm p_int_tm in
  let finish_branch tag extra_b rows_b tbl_b q_branch_form =
    let qb_int_tm = bridge_lf_term q_branch_form in
    let want_int_tm = mk_eq(d_int_tm,
        mk_binop bridge_int_add_tm
          (mk_binop bridge_int_mul_tm qb_int_tm p_int_tm)
          w_int_tm) in
    let want_int_th = cmr_q_prove_all ("cmr_q_final_" ^ tag)
        rows_b extra_b tbl_b want_int_tm in
    let w_lt_int =
      try cmr_q_prove_all ("cmr_q_wlt_" ^ tag) rows_b extra_b tbl_b
          (mk_binop `(<):int->int->bool` w_int_tm p_int_tm)
      with Failure _ ->
        let pminus = mk_binop `(-):int->int->int` p_int_tm
            (bridge_int_lit cmr_one) in
        let le_th = cmr_q_prove_all ("cmr_q_wle_" ^ tag) rows_b extra_b tbl_b
            (BRIDGE_INT_LE w_int_tm pminus) in
        MP (ISPECL [w_int_tm; p_int_tm] CMQ_INT_LE_PRED_LT) le_th in
    let x_nonneg = prove(
        BRIDGE_INT_LE (bridge_int_lit cmr_zero)
          (mk_comb(`int_of_num:num->int`, dividend)),
        REWRITE_TAC[INT_OF_NUM_LE; LE_0]) in
    let x_nonneg = REWRITE_RULE [d_eq_int_th] x_nonneg in
    let pos_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                       CONV_TAC NUM_LT_CONV) in
    let p_pos_int_th =
      EQ_MP (SYM (ISPECL [`0:num`; pterm] INT_OF_NUM_LT)) pos_th in
    let q_nonneg_th =
      let ant = CONJ x_nonneg (CONJ p_pos_int_th (CONJ w_lt_int want_int_th)) in
      MP (SPECL [d_int_tm; qb_int_tm; p_int_tm; w_int_tm]
            CMQ_INT_QUOTIENT_NONNEG) ant in
    let q_num_tm = mk_comb(`num_of_int:int->num`, qb_int_tm) in
    let q_rep_th = MP (ISPEC qb_int_tm INT_OF_NUM_OF_INT) q_nonneg_th in
    let w_int_neg = mk_comb(`int_of_num:num->int`, w_num) in
    let eq_int = TRANS d_eq_int_th
        (REWRITE_RULE [SYM w_eq_int_th] want_int_th) in
    let qv = mk_var("cmr_qnum", `:int`) in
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
      EQ_MP (ISPECL [dividend; rhs_num_tm] INT_OF_NUM_EQ) eq_int2 in
    let w_lt_num =
      let lt' = REWRITE_RULE [GSYM w_eq_int_th] w_lt_int in
      EQ_MP (ISPECL [w_num; pterm] CMR_LT_LT) lt' in
    let pos_num_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                           CONV_TAC NUM_LT_CONV) in
    let base_th = ISPECL [pterm; dividend; q_num_tm; w_num] CMR_MOD_UNIQ in
    MP (MP (MP base_th pos_num_th) want_num_eq_th) w_lt_num in
  (* The quiet pass may already reduce the target to an exact nonnegative
     multiple of the modulus.  Close that case directly instead of
     discarding the forced rows and searching quotient-error branches. *)
  let exact_opt =
    try
      let residual = cmr_q_residual_form target_form free_atoms rows in
      let q_form = cmr_quotient pnum residual in
      let th = finish_branch "exact" extra_facts rows tbl q_form in
      cmr_q_dbg_exact_close (cmr_dbg_form_string residual);
      Some th
    with Failure s ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg (Printf.sprintf
           "QUOT_EXACT_SKIP reason=%s quiet_residual=no" s);
       None) in
  match exact_opt with
  | Some th ->
      log_summary "EXACT_MULTIPLE_CLOSE";
      Some th
  | None ->
  let current_candidate = ref "" in
  let current_strategy = ref "" in
  let branch_trace = ref [] in
  let branch_for tag extra_extra assumes q_branch_form =
    let rec close_rec extra_assumes rows_cur tbl_cur forced_cur depth =
      let extra_b = extra_facts @ extra_extra @
          List.map (fun tm -> ASSUME tm) (assumes @ extra_assumes) in
      let (rows_c, tbl_c, forced_c) =
        if extra_assumes = [] && assumes = [] && extra_extra = [] then
          (rows_cur, tbl_cur, forced_cur)
        else
          cmr_q_branch_force ("cmr_q_" ^ tag) target_form free_atoms pnum
            atoms_all rows_cur extra_b tbl_cur forced_cur 80 in
      let finish_or_contra () =
        try Some(finish_branch tag extra_b rows_c tbl_c q_branch_form,
                 "FINISH_BRANCH")
        with Failure _ ->
          (try
             let fth = cmr_q_prove_all ("cmr_q_contra_" ^ tag)
                 rows_c extra_b tbl_c `F` in
             Some(CONTR w fth, "BRANCH_CONTRADICTION")
           with Failure _ -> None) in
      match finish_or_contra () with
      | Some(th, reason) ->
          (if cmr_dbg_enabled then begin
             branch_trace := !branch_trace @ [(tag, reason)];
             cmr_dbg_msg (Printf.sprintf
               "BRANCH_CLOSE atom=%s strategy=%s branch=%s reason=%s"
               !current_candidate !current_strategy tag reason)
           end);
          th
      | None ->
          if depth <= 0 then
            failwith ("CMR_Q: branch " ^ tag ^ " unavailable")
          else begin
            let bad = cmr_q_residual_bad target_form free_atoms rows_c pnum in
            let is_forced a = List.exists (fun (a',_,_) -> aconv a a') forced_c in
            let is_assumed a = List.exists (fun tm ->
                is_eq tm && aconv (lhand tm) a) extra_assumes in
            let cands = List.filter (fun a ->
                not (is_forced a) && not (is_assumed a)) bad in
            let small_cands = List.filter (fun a ->
                match cmr_tbl_find tbl_c a with
                | Some(lv,_), Some(hv,_) ->
                    Num.eq_num lv cmr_zero && Num.eq_num hv cmr_one
                | _ -> false) cands in
            match small_cands with
            | [] -> failwith ("CMR_Q: branch " ^ tag ^ " unavailable")
            | a :: _ ->
                let (lo, hi) = cmr_tbl_find tbl_c a in
                (match lo, hi with
                 | Some(lv, lth), Some(hv, hth) ->
                     let ant = CONJ lth hth in
                     let disj = MP (SPEC a CMQ_INT_BINARY_CASES) ant in
                     let (t0, t1) = dest_disj (concl disj) in
                     ignore (lv, hv);
                     let th0 = close_rec (extra_assumes @ [t0])
                         rows_c tbl_c forced_c (depth - 1) in
                     let th1 = close_rec (extra_assumes @ [t1])
                         rows_c tbl_c forced_c (depth - 1) in
                     DISJ_CASES disj th0 th1
                 | _ -> failwith ("CMR_Q: branch " ^ tag ^ " unavailable"))
          end in
    close_rec [] rows tbl forced 4 in
  let candidates_len = List.length candidates in
  (* Per-candidate bound caches are hoisted out of the candidate visit so
     they survive across envelope passes for the same candidate/context.
     This preserves the T11.147 bound reuse when the outer order changes. *)
  let cand_caches = cmr_q_make_cand_caches candidates_len in
  let cand_seen = Array.make candidates_len false in
  let cand_dead = Array.make candidates_len false in
  let cand_strategies idx (q_atom, _, q_form) =
    let cand_name = string_of_term q_atom in
    if not cand_seen.(idx) then begin
      cand_seen.(idx) <- true;
      if cmr_dbg_enabled then begin
        incr q_candidate_attempts;
        cmr_dbg_msg (Printf.sprintf "TRY_CAND idx=%d atom=%s form=%s"
          idx cand_name (cmr_dbg_form_string q_form))
      end
    end;
    current_candidate := cand_name;
    let bound_cache = cmr_q_cand_cache cand_caches idx in
    let prove_bound side label goal =
      match cmr_q_bound_memo_prove bound_cache goal (fun () ->
          cmr_q_prove_all label rows extra_facts tbl goal) with
      | ((Some th, _), reused) ->
          (if reused && cmr_dbg_enabled then begin
             incr q_bound_reuse;
             cmr_dbg_msg (Printf.sprintf
               "QUOT_BOUND_REUSE atom=%s strategy=%s side=%s result=proved"
               cand_name !current_strategy side)
           end);
          th
      | ((None, s), reused) ->
          (if reused && cmr_dbg_enabled then begin
             incr q_bound_fail_reuse;
             cmr_dbg_msg (Printf.sprintf
               "QUOT_BOUND_REUSE atom=%s strategy=%s side=%s result=failed reason=%s"
               cand_name !current_strategy side s)
           end);
          raise (Failure s) in
    let attempt name f =
      if cmr_dbg_enabled then begin
        current_strategy := name;
        branch_trace := []
      end;
      let t0 = if cmr_dbg_enabled then Sys.time () else 0.0 in
      try
        let th = f () in
        (if cmr_dbg_enabled then begin
           let elapsed_s = Sys.time () -. t0 in
           let dedup xs =
             List.fold_left (fun acc x ->
                 if List.mem x acc then acc else acc @ [x]) [] xs in
           let branches =
             if !branch_trace = [] then "none"
             else String.concat ","
                 (dedup (List.map fst !branch_trace)) in
           let branch_reasons =
             if !branch_trace = [] then "NONE"
             else String.concat ","
                 (dedup (List.map snd !branch_trace)) in
           let last_branch =
             match List.rev !branch_trace with
             | (b, _) :: _ -> b
             | [] -> "none" in
           q_success_info := Some(idx, cand_name, name, branches);
           cmr_q_dbg_quot_success idx cand_name name last_branch
             branches branch_reasons elapsed_s
         end);
        Some th
      with Failure s ->
        (if cmr_dbg_enabled then begin
           let elapsed_s = Sys.time () -. t0 in
           incr q_failed_obligations;
           q_failed_seconds := !q_failed_seconds +. elapsed_s;
           cmr_dbg_msg (Printf.sprintf
             "OBLIGATION_FAIL atom=%s strategy=%s elapsed_s=%.3f reason=%s"
             cand_name name elapsed_s s)
         end);
        None in
    let r_form = bridge_lf_add d_form
        (bridge_lf_neg (bridge_lf_scale pnum q_form)) in
    let r_int_tm = bridge_lf_term r_form in
    let q_neg_form = bridge_lf_add q_form ([], Num.minus_num cmr_one) in
    let q_pos_form = bridge_lf_add q_form ([], cmr_one) in
    let try_add () =
      let r_ge = prove_bound "lower" "cmr_q_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit (Num.minus_num pnum)) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm (bridge_int_lit pnum)) in
      let disj0 = SPEC r_int_tm CMQ_INT_LT_LE_CASES in
      let (neg_tm, pos_tm) = dest_disj (concl disj0) in
      let imp_neg = branch_for "neg" [r_ge; r_lt] [neg_tm] q_neg_form in
      let imp_pos = branch_for "pos" [r_ge; r_lt] [pos_tm] q_form in
      DISJ_CASES disj0 imp_neg imp_pos in
    let try_none () =
      let r_ge = prove_bound "lower" "cmr_q_none_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit cmr_zero) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_none_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm (bridge_int_lit pnum)) in
      branch_for "none" [r_ge; r_lt] [] q_form in
    let try_sub () =
      let r_ge = prove_bound "lower" "cmr_q_sub_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit cmr_zero) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_sub_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm two_p_int_tm) in
      let disj = SPECL [r_int_tm; p_int_tm] CMQ_INT_LT_OR_LE in
      let (lt_tm, ge_tm) = dest_disj (concl disj) in
      let imp_lt = branch_for "sub_lt" [r_ge; r_lt] [lt_tm] q_form in
      let imp_ge = branch_for "sub_ge" [r_ge; r_lt] [ge_tm] q_pos_form in
      DISJ_CASES disj imp_lt imp_ge in
    let try_either () =
      let r_ge = prove_bound "lower" "cmr_q_either_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit (Num.minus_num pnum)) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_either_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm two_p_int_tm) in
      let disj0 = SPEC r_int_tm CMQ_INT_LT_LE_CASES in
      let (neg_tm, pos_tm) = dest_disj (concl disj0) in
      let imp_neg = branch_for "either_neg" [r_ge; r_lt]
          [neg_tm] q_neg_form in
      let imp_pos =
        let disj2 = SPECL [r_int_tm; p_int_tm] CMQ_INT_LT_OR_LE in
        let (lt_tm, ge_tm) = dest_disj (concl disj2) in
        let imp_lt = branch_for "either_pos_lt" [r_ge; r_lt]
            [pos_tm; lt_tm] q_form in
        let imp_ge = branch_for "either_pos_ge" [r_ge; r_lt]
            [pos_tm; ge_tm] q_pos_form in
        DISJ_CASES disj2 imp_lt imp_ge in
      DISJ_CASES disj0 imp_neg imp_pos in
    (cand_name, attempt, try_add, try_none, try_sub, try_either) in
  let rec try_cands_legacy idx = function
    | [] ->
        (if cmr_dbg_enabled then
           cmr_dbg_msg (Printf.sprintf "QUOT_CANDIDATES_EXHAUSTED candidates=%d" idx));
        None
    | ((q_atom, _, q_form) as cand) :: rest ->
        if cand_dead.(idx) then try_cands_legacy (idx + 1) rest else
        (try
           let (cand_name, attempt, try_add, try_none, try_sub, try_either) =
             cand_strategies idx cand in
           let res =
             match attempt "add" (fun () -> try_add ()) with
             | Some _ as r -> r
             | None ->
                 (match attempt "none" (fun () -> try_none ()) with
                  | Some _ as r -> r
                  | None ->
                      (match attempt "sub" (fun () -> try_sub ()) with
                       | Some _ as r -> r
                       | None -> attempt "either" (fun () -> try_either ()))) in
           (match res with
            | Some th -> Some th
            | None ->
                (if cmr_dbg_enabled then
                   cmr_dbg_msg (Printf.sprintf
                     "QUOT_CAND_FAIL idx=%d atom=%s failed_obligations_total=%d"
                     idx cand_name !q_failed_obligations));
                try_cands_legacy (idx + 1) rest)
         with Failure s ->
           (if cmr_dbg_enabled then
              cmr_dbg_msg (Printf.sprintf
                "OBLIGATION_FAIL atom=%s strategy=outer reason=%s"
                (string_of_term q_atom) s));
           cand_dead.(idx) <- true;
           try_cands_legacy (idx + 1) rest) in
  let run_strategy idx ((q_atom, _, _) as cand) strat =
    if cand_dead.(idx) then None else
    try
      let (cand_name, attempt, try_add, try_none, try_sub, try_either) =
        cand_strategies idx cand in
      let res = match strat with
        | "none" -> attempt "none" (fun () -> try_none ())
        | "add" -> attempt "add" (fun () -> try_add ())
        | "sub" -> attempt "sub" (fun () -> try_sub ())
        | "either" -> attempt "either" (fun () -> try_either ())
        | _ -> failwith ("cmr_q: unknown strategy " ^ strat) in
      (match res with
       | Some th -> Some th
       | None ->
           (if cmr_dbg_enabled && strat = "either" then
              cmr_dbg_msg (Printf.sprintf
                "QUOT_CAND_FAIL idx=%d atom=%s failed_obligations_total=%d"
                idx cand_name !q_failed_obligations));
           None)
    with Failure s ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg (Printf.sprintf
           "OBLIGATION_FAIL atom=%s strategy=outer reason=%s"
           (string_of_term q_atom) s));
      cand_dead.(idx) <- true;
      None in
  let run_new_order () =
    let rec passes = function
      | [] ->
          (if cmr_dbg_enabled then
             cmr_dbg_msg (Printf.sprintf "QUOT_CANDIDATES_EXHAUSTED candidates=%d"
                            candidates_len));
          None
      | strat :: rest ->
          let rec scan idx = function
            | [] -> passes rest
            | cand :: tail ->
                (match run_strategy idx cand strat with
                 | Some th -> Some th
                 | None -> scan (idx + 1) tail)
          in
          scan 0 candidates
    in
    passes cmr_q_envelope_pass_order in
  let result =
    if !cmr_q_order_legacy then try_cands_legacy 0 candidates
    else run_new_order () in
  (if cmr_dbg_enabled then
     (match result with
      | Some _ -> log_summary "QUOTIENT_STRATEGY_CLOSE"
      | None -> log_summary "CANDIDATES_EXHAUSTED"));
  result
in
let cmr_close_branch_tac operand bounds : tactic = fun (asl,w) ->
  let (dividend, pterm, pnum, w_num) = cmr_parse_close_goal w in
  let (w_int_tm, w_eq_int_th) = cmr_expand_bignum_int w_num in
  let w_form = match bridge_lf_of_term w_int_tm with
    | Some f -> f
    | None -> failwith "CMR_REAL: cannot linearise written bignum" in
  let (d_int_tm, d_eq_int_th) = cmr_expand_num_int dividend in
  let d_form = match bridge_lf_of_term d_int_tm with
    | Some f -> f
    | None -> failwith "CMR_REAL: cannot linearise dividend" in
  let rows0 = cmr_initial_rows asl in
  let cmr_dbg_form_string (xs,c) =
    String.concat " + "
      (List.map (fun (a,k) -> Num.string_of_num k ^ "*" ^ string_of_term a) xs)
    ^ " + " ^ Num.string_of_num c in
  if cmr_dbg_enabled then begin
    cmr_dbg_msg ("GOAL " ^ string_of_term w);
    List.iteri (fun i (_,th) ->
        cmr_dbg_msg (Printf.sprintf "ASL[%d] %s" i (string_of_term (concl th)))) asl;
    List.iteri (fun i (_,f) ->
        cmr_dbg_msg (Printf.sprintf "ROW0[%d] %s" i (cmr_dbg_form_string f))) rows0
  end;
  let extra_base = List.filter_map (fun (_,th) -> cmr_arith_fact_of_th th) asl in
  let prod_facts = cmr_q_derive_product_bounds (List.map snd asl) in
  let atoms_pre = setify (cmr_collect_atoms rows0 @ cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let (word_rows_th, word_bounds) =
    cmr_q_linearise_word_ops atoms_pre (List.map snd asl) in
  let word_row_pairs = List.filter_map (fun th ->
      match bridge_lf_row_of_thm th with
      | Some f when not (cmr_lf_zero f) -> Some(th,f)
      | _ -> None) word_rows_th in
  let rows_pre = rows0 @ word_row_pairs in
  let and_atoms = setify (cmr_collect_atoms rows_pre @
                          cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let (word_and_rows_th, word_and_facts) =
    cmr_q_word_and_linearise and_atoms in
  let word_and_row_pairs = List.filter_map (fun th ->
      match bridge_lf_row_of_thm th with
      | Some f when not (cmr_lf_zero f) -> Some(th,f)
      | _ -> None) word_and_rows_th in
  let rows = rows_pre @ word_and_row_pairs in
  let extra_facts = extra_base @ prod_facts @ word_and_facts in
  let extra_atoms = setify (List.concat (List.map (fun th ->
      cmr_lf_atom_terms (concl th)) extra_facts)) in
  let atoms = setify (cmr_collect_atoms rows @ cmr_lf_atoms w_form @
                      cmr_lf_atoms d_form @
                      List.map (fun (a,_,_,_) -> a) word_bounds @
                      extra_atoms) in
  let rows_pre_feedback = rows in
  let (rows, extra_facts) =
    cmr_q_feedback_pass 3 12 atoms rows extra_facts in
  let extra_atoms = setify (List.concat (List.map (fun th ->
      cmr_lf_atom_terms (concl th)) extra_facts)) in
  let atoms = setify (cmr_collect_atoms rows @ cmr_lf_atoms w_form @
                      cmr_lf_atoms d_form @
                      List.map (fun (a,_,_,_) -> a) word_bounds @
                      extra_atoms) in
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let tbl0 = cmr_initial_tbl atoms in
  let tbl0 = List.fold_left (fun tb (atom, bth) ->
      let (lo,_) = cmr_tbl_find tb atom in
      let hi_v = Num.sub_num (cmr_pow2 64) cmr_two in
      cmr_tbl_set tb atom (lo, Some(hi_v, bth))) tbl0 bounds in
  let tbl0 = cmr_q_apply_bounds tbl0 word_bounds in
  let tbl0 = match cmr_find_guard_bound asl operand pnum with
    | Some(atom, bth) ->
        let (lo,_) = cmr_tbl_find tbl0 atom in
        cmr_tbl_set tbl0 atom (lo, Some(Num.sub_num pnum cmr_one, bth))
    | None -> failwith "BRIDGE_CMUL_TAC: guard bound `a < p` not found in int context" in
  let tbl0 = List.fold_left (fun tb (th, (xs,c)) ->
      if List.exists (fun (th',_) -> aconv (concl th') (concl th))
           rows_pre_feedback then tb
      else
        match xs with
        | [(a,k)] when Num.eq_num (Num.abs_num k) cmr_one ->
            let v = Num.div_num (Num.minus_num c) k in
            if Num.is_integer_num v then
              (try
                 let goal = mk_eq(a, bridge_int_lit v) in
                 let imp = cmr_prove_imps "cmr_q_feedback_tbl" [th] goal in
                 let eqth = MP imp th in
                 let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
                 let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
                 let lo_th = MP (cmr_prove_imps "cmr_q_feedback_lo"
                     [eqth] lo_goal) eqth in
                 let hi_th = MP (cmr_prove_imps "cmr_q_feedback_hi"
                     [eqth] hi_goal) eqth in
                 cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th))
               with _ -> tb)
            else tb
        | _ -> tb) tbl0 rows in
  let ia_opt = cmr_find_atom_by_num atoms operand in
  let input_atoms = match ia_opt with
    | Some ia ->
        List.concat (List.filter_map (fun (_,(xs,_)) ->
          if not (Num.eq_num (bridge_lf_coeff ia xs) cmr_zero) then
            Some (List.filter (fun (a,_) -> not (aconv a ia)) xs)
          else None) rows)
    | None -> [] in
  let free_atoms = List.map fst input_atoms in
  cmr_contra_ref := None;
  let branch_contra_ref = ref None in
  let final_th =
    try
      let tbl = cmr_propagate rows tbl0 in
      let (shift_facts, tbl) = cmr_derive_shift_facts rows tbl in
      let extra_facts = extra_facts @ shift_facts in
      let forced = cmr_forced_eqs tbl atoms in
      let forced_rows = List.filter_map (fun (a,lv,eqth) ->
          match bridge_lf_row_of_thm eqth with
          | Some f when not (cmr_lf_zero f) -> Some(eqth,f)
          | _ -> None) forced in
      let rows_plus = rows @ forced_rows in
      let update_tbl_eq tb a v eqth =
        let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
        let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
        let lo_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] lo_goal in
          MP imp eqth in
        let hi_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] hi_goal in
          MP imp eqth in
        cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th)) in
      let qerr_opt =
        try
          cmr_q_try_quotient_error pnum pterm operand dividend w_num
            d_int_tm d_eq_int_th w_int_tm w_eq_int_th d_form w_form
            rows_plus extra_facts tbl atoms free_atoms forced w
        with Failure _ -> None in
      (match qerr_opt with
       | Some th ->
           (if cmr_dbg_enabled then
              cmr_dbg_msg "CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH");
           th
       | None ->
           (if cmr_dbg_enabled then
              cmr_dbg_msg "CLOSE_PATH reason=OUTER_RESIDUAL_FALLBACK");

      let rec solve_residual rows_acc forced_acc tbl_acc =
        let row_forms = List.map snd rows_acc in
        let residual = cmr_eliminate target_form row_forms free_atoms in
        let bad = List.filter (fun (a,k) ->
            not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) (fst residual) in
        let bad = List.filter (fun (a,_) ->
            not (List.exists (fun (a',_,_) -> aconv a a') forced_acc)) bad in
        if bad = [] then (rows_acc, residual, forced_acc, tbl_acc)
        else begin
          let progressed = ref false in
          let rows_acc = ref rows_acc in
          let forced_acc = ref forced_acc in
          let tbl_ref = ref tbl_acc in
          List.iter (fun (a,_) ->
            if not (List.exists (fun (a',_,_) -> aconv a a') !forced_acc) then begin
              match cmr_try_force_atom !rows_acc extra_facts !tbl_ref a 8 with
              | Some(v,eqth) ->
                  let form = match bridge_lf_row_of_thm eqth with
                    | Some f -> f
                    | None -> failwith "CMR_REAL: cannot linearise extra forced equality" in
                  rows_acc := !rows_acc @ [(eqth, form)];
                  forced_acc := !forced_acc @ [(a,v,eqth)];
                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;
                  progressed := true
              | None -> ()
            end) bad;
          if !progressed then
            solve_residual !rows_acc !forced_acc !tbl_ref
          else begin
            let fmt_bad = String.concat "; "
              (List.map (fun (a,k) ->
                   cmr_short a ^ " coeff=" ^ Num.string_of_num k) bad) in
            let fmt_free = String.concat ", " (List.map cmr_short free_atoms) in
            failwith ("CMR_REAL: cannot force residual quotient atoms count=" ^
                      string_of_int (List.length bad) ^ " bad=[" ^ fmt_bad ^"] free=[" ^ fmt_free ^ "] rows=" ^
                      string_of_int (List.length !rows_acc))
          end
        end in
      let (rows_plus, residual, forced_all, tbl_solved) =
        solve_residual rows_plus forced tbl in
      let row_forms = List.map snd rows_plus in
      let quotient_opt =
        try Some(cmr_quotient pnum residual)
        with Failure s ->
          let cand = List.map (fun (a,_,_) -> a) forced_all @ atoms in
          let rec try_contra = function
            | [] -> None
            | a :: rest ->
                (match cmr_try_contradiction rows_plus extra_facts tbl_solved
                           a 12 with
                 | Some fth -> Some fth
                 | None -> try_contra rest) in
          (match try_contra cand with
           | Some fth ->
               branch_contra_ref := Some fth;
               failwith "CMR_REAL_BRANCH_CONTRADICTION"
           | None -> raise (Failure s)) in
      let q_form = match quotient_opt with Some q -> q | None -> assert false in
      let q_num_tm = cmr_num_lin_term q_form in
      let right_num = mk_binop `(+):num->num->num`
          (mk_binop `(*):num->num->num` q_num_tm pterm) w_num in
      let want_num_eq_tm = mk_eq(dividend, right_num) in
      let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
      let th_w = REWRITE_CONV [w_conv] want_num_eq_tm in
      let expanded = rand (concl th_w) in
      let th_i = NUM_TO_INT_CONV expanded in
      let norm_conv = cmr_num_const_conv THENC
                      REWRITE_CONV bridge_int_clean_rules in
      let th_i_norm = CONV_RULE (RAND_CONV norm_conv) th_i in
      let th_conv = TRANS th_w th_i_norm in
      let want_int_tm = rand (concl th_conv) in
      let goal_form = match cmr_lf_of_eq_tm want_int_tm with
        | Some f -> f
        | None -> failwith "CMR_REAL: converted goal is not linear" in
      let weights = cmr_solve_linear goal_form row_forms in
      let combined = cmr_combine_theorems rows_plus weights in
      let imp = try cmr_linear_cert_prove [combined] want_int_tm
        with _ -> failwith "CMR_REAL: linear certificate did not bridge to goal" in
      let want_int_th = MP imp combined in
      let want_num_eq_th = EQ_MP (SYM th_conv) want_int_th in
      let forbidden = List.map (fun (_,th) -> concl th) asl @ [w] in
      let tbl_final = List.fold_left (fun tb (a,v,eqth) ->
          update_tbl_eq tb a v eqth) tbl_solved forced_all in
      let lt_int = cmr_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in
      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in
      let w_lt_num = EQ_MP (ISPECL [w_num; pterm] CMR_LT_LT) lt_int' in
      let pos_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                         CONV_TAC NUM_LT_CONV) in
      let base = ISPECL [pterm; dividend; q_num_tm; w_num] CMR_MOD_UNIQ in
      let th1 = MP base pos_th in
      let th2 = MP th1 want_num_eq_th in
      let th3 = MP th2 w_lt_num in
      (if cmr_dbg_enabled then
         cmr_dbg_msg "OUTER_CLOSE reason=OUTER_EXACT_RESIDUAL");
      th3
)    with
    | Failure s when s = "CMR_REAL_CONTRADICTION" ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg "OUTER_CLOSE reason=OUTER_CONTRADICTION");
      (match !cmr_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith "CMR_REAL: lost contradiction proof")
    | Failure s when s = "CMR_REAL_BRANCH_CONTRADICTION" ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg "OUTER_CLOSE reason=OUTER_BRANCH_CONTRADICTION");
      (match !branch_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith "CMR_REAL: lost branch contradiction proof") in
  ACCEPT_TAC final_th (asl,w)
in
(* ------------------------------------------------------------------------- *)
(* Entry point.                                                              *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_CMUL_TAC pth : tactic =
  fun g0 ->
    cmr_stat_reset ();
    let (asl0,w0) = g0 in
    let (dividend0,cword,operand,pterm0,n,bignum0) =
      cmr_parse_initial_goal w0 in
    let _ = cword and _ = dividend0 and _ = bignum0 in
    if n < 2 then failwith "BRIDGE_CMUL_TAC: need at least two limbs";
    let (pth_ty,pth_rhs) = dest_eq (concl pth) in
    if not (aconv pth_ty pterm0) then
      failwith "BRIDGE_CMUL_TAC: modulus theorem is not the goal modulus";
    let pnum = dest_numeral pth_rhs in
    if Num.le_num pnum cmr_one then
      failwith "BRIDGE_CMUL_TAC: modulus must be > 1";
    (* Require the explicit full-reduction guard `a < p'; a guarded
       `a < 2^k' product-bound witness does not satisfy it. *)
    let guard_tm = mk_binop `(<):num->num->bool` operand pterm0 in
    if not (List.exists (fun (_,th) -> aconv (concl th) guard_tm) asl0) then
      failwith "BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'";
    let bounds_ref = ref [] in
    let pipeline =
      BRIDGE_REWRITE_MODULUS pth THEN
      RULE_ASSUM_TAC(REWRITE_RULE
        [REAL_OF_NUM_CLAUSES; VAL_WORD_BITVAL; REAL_BITVAL_NOT; ADD_CLAUSES]) THEN
      cmr_collect_product_bounds bounds_ref THEN
      cmr_rewrite_product_tac operand THEN
      BRIDGE_CANON_ZERO_SELECT_TAC THEN
      REWRITE_TAC[CMR_WORD_FLAG_TRUE] THEN
      BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
      RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      RULE_ASSUM_TAC (REWRITE_RULE CMR_WORD_CMP_RULES) THEN
      REWRITE_TAC CMR_WORD_CMP_RULES THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      cmr_split_conditions_tac THEN
      RULE_ASSUM_TAC (CONV_RULE cmr_q_word_const_fold_conv) THEN
      (fun g -> cmr_close_branch_tac operand !bounds_ref g)
    in
    let t_total = if !cmr_stat_enabled then Sys.time () else 0.0 in
    let alloc_before =
      if !cmr_stat_enabled then begin
        let st = Gc.quick_stat () in
        st.Gc.minor_words +. st.Gc.major_words
      end else 0.0 in
    let emit () =
      if !cmr_stat_enabled then begin
        let st = Gc.quick_stat () in
        let alloc_after = st.Gc.minor_words +. st.Gc.major_words in
        cmr_stat_emit_summary (Sys.time () -. t_total)
          (alloc_after -. alloc_before)
      end in
    try
      let res = pipeline g0 in
      emit ();
      res
    with e ->
      emit ();
      raise e
in
(fun g ->
  try
    (MAP_EVERY X_GEN_TAC [`z:int64`; `c:int64`; `x:int64`; `a:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "a_" `read (memory :> bytes (x,8 * 9)) s0` THEN
X86_ACCSTEPS_TAC BIGNUM_CMUL_P521_ALT_EXEC [3;7;9;10;12;14;15;17;19;20;22;24;25;27;29;30;32;34;35;37;38;41;42;44;45;56;58;60;61;63;65;67;69;71;73;75;77] (1--79) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
CONV_TAC SYM_CONV THEN CONV_TAC(RAND_CONV BIGNUM_LEXPAND_CONV) THEN
ASM_REWRITE_TAC[] THEN
RULE_ASSUM_TAC(REWRITE_RULE [REAL_BITVAL_NOT; ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
DISCARD_STATE_TAC "s79" THEN
BRIDGE_CMUL_TAC p_521) g
  with e ->
    Printf.printf "ANSWER_EXCEPTION: %s\n%!" (Printexc.to_string e);
    raise e)
)
) with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;
print_string "===RESIDUAL===\n";;
(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "BIGNUM_CMUL_P521_ALT_CORRECT" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;
print_string "===END===\n";;
