(* ------------------------------------------------------------------------- *)
(* tools/go_addmulvvw_concrete_gate.ml -- T11.64.3 (part A)                  *)
(*                                                                           *)
(* A concrete-instance gate for the frozen Go `addMulVVW1024` statement.      *)
(*                                                                           *)
(* HISTORY.  T11.63.4.1 built a gate that PARSED the statement for its        *)
(* dimensional quantities (`k_limbs` from `bignum_from_memory (z,16)`,        *)
(* `window` from `i < 16`, the carry weight `2 EXP (64 * 16)`) and then       *)
(* RECONSTRUCTED its own total/recurrence equation from those numbers.  That *)
(* gate refused the superseded statement, but only because the reconstructed  *)
(* equation happened to use the same limb count on both sides.  It never      *)
(* evaluated the statement's own proposition: changing `Z + X * yv` to        *)
(* `Z + X` in the specification would not be noticed.  That reconstruction    *)
(* path is kept verbatim as `--selftest-reconstruct` for comparison; it is    *)
(* NOT the freeze path any more.                                             *)
(*                                                                           *)
(* WHAT THIS GATE DOES NOW (W1 fix).  `--freeze-check` and `--selftest`      *)
(* extract the statement's own postcondition conjunct                        *)
(*                                                                           *)
(*     (!s'. POST s' <=> ...)                                                *)
(*                                                                           *)
(* and `parse_term` it with HOL Light's parser -- the whole arithmetic and    *)
(* logical structure, including `Z + X * yv`, the carry sign, the window     *)
(* `i < 16`, the limb count `16`, and the existential `?cc.` are exactly as  *)
(* written in the file.  Nothing is rebuilt from extracted dimensions.        *)
(*                                                                           *)
(* The parsed term is then instantiated on a concrete vector.  The only      *)
(* symbols that cannot be evaluated without the x86 state model are the state *)
(* atoms; each is replaced by the value the vector assigns under the         *)
(* DECLARED INTERPRETATION below.  The replacement is a structural term      *)
(* rewrite on the parsed term (recognising atoms by their head constant and  *)
(* their own arguments -- so a limb-count or window mutation inside the atom *)
(* changes how that atom is read) and quantifiers are eliminated by           *)
(* finite expansion of the concrete bounded `!i. i < W` and by witnessing     *)
(* the `?cc` with the vector's carry sequence.  The resulting ground          *)
(* proposition is reduced with `NUM_REDUCE_CONV`; `|- T` is ACCEPT, `|- F` is *)
(* REJECT (the residue is printed), anything else is a REFUSAL.               *)
(*                                                                           *)
(* DECLARED INTERPRETATION (the vector fixes a concrete pre-state):          *)
(*                                                                           *)
(*   z, x, stk, ra : fixed word addresses (4096, 8192, 12288, 16384);        *)
(*   zpre(i)  = the vector's pre-destination limb i (all i, 0 beyond 16     *)
(*              except where a vector places a value there);                 *)
(*   xpre(i)  = the vector's pre-source limb i (all i);                      *)
(*   zout(i)  = the true 16-limb recurrence output, i < 16;                  *)
(*   zpost(i) = zout(i) for i < 16, else zpre(i)  (the routine writes only    *)
(*              the first 16 limbs, so beyond them the pre-value persists);  *)
(*   cc(0)=0, cc(i+1) = (zpre(i) + xpre(i)*yv + cc(i)) div 2^64, cc(16)=c;   *)
(*                                                                           *)
(*   bignum_from_memory (a,k) s' = sum_{i<k} 2^(64 i) * limb(a,i)            *)
(*       with limb(z,i) = zpost(i), limb(x,i) = xpre(i);                     *)
(*   val (read (memory :> bytes64 (word_add stk (word 32))) s') = c = cc(16);*)
(*   val (read (memory :> bytes64 (word_add z (word (8*i)))) s') = zpost(i); *)
(*   read RIP s' = ra ;  read RSP s' = stk + 8 ;  cc(i) = cc above ;         *)
(*   zi(i) = zpre(i) ;  xi(i) = xpre(i) .                                    *)
(*                                                                           *)
(* The statement's PRE is read only to fix the values of the free variables  *)
(* Z and X: Z = sum_{i<kpre_z} zpre(i), X = sum_{i<kpre_x} xpre(i), where     *)
(* kpre_z / kpre_x are the limb counts the statement's own PRE atoms         *)
(* `bignum_from_memory (z,k)` / `(x,k)` use.  This is what makes the gate    *)
(* refuse the superseded statement: its PRE reads 8*16 = 128 limbs of x, so  *)
(* V0's x_16 = 1 enters X even though the routine multiplies only 16 limbs.  *)
(* (Only the postcondition equation itself is parsed and evaluated; the PRE   *)
(* gives the vector its operand values.)                                     *)
(*                                                                           *)
(* Modes:                                                                    *)
(*   --selftest OLD NEW            real-term path: old REJECT, r2 ACCEPT.    *)
(*   --selftest-reconstruct OLD NEW  the old K/W reconstruction, for compare.*)
(*   --freeze-check FILE           real-term path: ACCEPT iff every vector T.*)
(*   --mutate R2PATH DIR           generate six mutants of R2PATH, write them *)
(*                                 to DIR, print the mutant x vector table.  *)
(*   --selftest-m5-variant R2PATH  regression: window-15 M5 is proof-backed   *)
(*                                 EQUIVALENT (M5_EQUIVALENCE) and the        *)
(*                                 window-14 variant is not excused.           *)
(*   --dump FILE                   print the parsed postcondition and the     *)
(*                                 residue of each vector (for the receipt). *)
(*                                                                           *)
(* Run only through `tools/run_go_addmulvvw_concrete_gate.sh`, which         *)
(* compiles/links/runs under `tools/cap.sh 12G`.  No network, no proof.       *)
(*                                                                           *)
(* The vector fields are tuples, not a record: the camlp5 grammar shipped    *)
(* with this HOL image cannot parse a module-qualified type in a record      *)
(* field, so the types are left to inference.                                *)
(* ------------------------------------------------------------------------- *)

open Hol_lib;;

let true_tm = mk_const ("T", []);;

(* ------------------------------------------------------------------------- *)
(* Small string helpers (no Str dependency).                                 *)
(* ------------------------------------------------------------------------- *)

let is_space c = c = ' ' || c = '\n' || c = '\t' || c = '\r';;

let read_whole_file path =
  let ic = open_in path in
  let n = in_channel_length ic in
  let s = really_input_string ic n in
  close_in ic; s;;

let find_sub_from needle hay start =
  let nl = String.length needle and hl = String.length hay in
  let rec go i =
    if i + nl > hl then raise Not_found
    else if String.sub hay i nl = needle then i
    else go (i + 1)
  in
  go start;;

let find_sub needle hay = find_sub_from needle hay 0;;

let find_sub_opt needle hay = try Some (find_sub needle hay) with Not_found -> None;;

(* Capture the text after `marker` up to the next `)`, skipping spaces.      *)
let capture_to_rparen text marker =
  let i = find_sub marker text in
  let j = ref (i + String.length marker) in
  while is_space text.[!j] do incr j done;
  let start = !j in
  let k = ref start in
  while text.[!k] <> ')' do incr k done;
  String.trim (String.sub text start (!k - start));;

(* First decimal run after the first occurrence of `marker`.                 *)
let capture_int_after text marker =
  let i = find_sub marker text in
  let j = ref (i + String.length marker) in
  while !j < String.length text && not (text.[!j] >= '0' && text.[!j] <= '9')
  do incr j done;
  let start = !j in
  while !j < String.length text && text.[!j] >= '0' && text.[!j] <= '9'
  do incr j done;
  int_of_string (String.sub text start (!j - start));;

(* Extract the balanced parenthesised substring that starts at index `start`
   (which must be a '(').                                                     *)
let extract_balanced text start =
  let depth = ref 0 and j = ref start and fin = ref (-1) in
  while !fin < 0 do
    (match text.[!j] with '(' -> incr depth | ')' -> decr depth | _ -> ());
    if !depth = 0 then fin := !j else incr j
  done;
  String.sub text start (!fin - start + 1);;

(* Find `marker` (which must start with '(') and return its balanced block.   *)
let extract_block text marker =
  let i = find_sub marker text in
  extract_balanced text i;;

(* Replace the first occurrence of `needle`; return (result, found).          *)
let replace_first hay needle repl =
  match find_sub_opt needle hay with
  | None -> (hay, false)
  | Some i ->
      let nl = String.length needle in
      (String.sub hay 0 i ^ repl
       ^ String.sub hay (i + nl) (String.length hay - i - nl), true);;

(* ------------------------------------------------------------------------- *)
(* Numerals and the true 16-limb recurrence.                                 *)
(* ------------------------------------------------------------------------- *)

let base64 = Num.power_num (Num.num_of_int 2) (Num.num_of_int 64);;
let zmax = Num.sub_num base64 (Num.num_of_int 1);;
let zero = Num.num_of_int 0;;
let one = Num.num_of_int 1;;

(* sum_{i<k} 2^(64 i) * f i *)
let sum_num k f =
  let acc = ref zero in
  for i = 0 to k - 1 do
    let p = Num.power_num base64 (Num.num_of_int i) in
    acc := Num.add_num !acc (Num.mult_num p (f i))
  done;
  !acc;;

(* evaluate a small ground num term with HOL and return its int value.        *)
let term_to_int tm =
  let th = NUM_REDUCE_CONV tm in
  dest_small_numeral (rhs (concl th));;

(* ------------------------------------------------------------------------- *)
(* Concrete vectors.  zf = pre-destination limbs, xf = pre-source limbs,     *)
(* y = the multiplier.  zf(i) for i >= 16 is the pre-destination value that  *)
(* persists beyond the 16 limbs the routine writes (V5 uses this).           *)
(* ------------------------------------------------------------------------- *)

let vectors = [
  ("V0_falsifier",
   "z=0, x_0..15=0, x_16=1, y=1",
   (fun _ -> zero),
   (fun i -> if i = 16 then one else zero),
   one);
  ("V1_zero",
   "z=0, x=0, y=0",
   (fun _ -> zero),
   (fun _ -> zero),
   zero);
  ("V2_single",
   "z_0=3, x_0=2, y=5",
   (fun i -> if i = 0 then Num.num_of_int 3 else zero),
   (fun i -> if i = 0 then Num.num_of_int 2 else zero),
   Num.num_of_int 5);
  ("V3_max",
   "z_i=x_i=2^64-1 for i<16, y=2^64-1",
   (fun i -> if i >= 0 && i < 16 then zmax else zero),
   (fun i -> if i >= 0 && i < 16 then zmax else zero),
   zmax);
  ("V4_carry",
   "z_i=1, x_i=2^64-1 for i<16, y=2^64-1",
   (fun i -> if i >= 0 && i < 16 then one else zero),
   (fun i -> if i >= 0 && i < 16 then zmax else zero),
   zmax);
  (* Added by T11.64.3 to kill M2 (limb count 17) and M3 (8*16 limbs): a
     destination limb just beyond the written 16 is nonzero, admissible
     because the precondition constrains only bignum(z,16) and the routine's
     MAYCHANGE covers only the first 16 limbs. *)
  ("V5_beyond16",
   "z_0=3, x_0=2, y=5, z_16=7 (pre-destination limb beyond the window)",
   (fun i -> if i = 0 then Num.num_of_int 3 else if i = 16 then Num.num_of_int 7 else zero),
   (fun i -> if i = 0 then Num.num_of_int 2 else zero),
   Num.num_of_int 5);
];;

(* ------------------------------------------------------------------------- *)
(* Reconstruction path (T11.63.4.1), kept verbatim for comparison only.       *)
(* It parses K/W from the text and rebuilds its own equation.  It cannot see  *)
(* a change to the postcondition's `Z + X * yv`; `--mutate` shows that.       *)
(* ------------------------------------------------------------------------- *)

type statement = {
  path : string;
  k_limbs : int;          (* bignum_from_memory limb count, from the text *)
  window : int;           (* per-limb recurrence bound, from the text     *)
  weight_inner : string;  (* inner text of 2 EXP (64 * <inner>)           *)
  factor : string;        (* "2 EXP (64 * <inner>)" verbatim               *)
};;

let parse_statement_text text =
  let kz_expr = capture_to_rparen text "bignum_from_memory (z," in
  let kx_expr = capture_to_rparen text "bignum_from_memory (x," in
  let kz = term_to_int (parse_term kz_expr) in
  let kx = term_to_int (parse_term kx_expr) in
  if kz <> kx then
    failwith (Printf.sprintf "recon: limb counts disagree: z=%d x=%d" kz kx);
  let weight_inner = capture_to_rparen text "2 EXP (64 *" in
  let factor = "2 EXP (64 * " ^ weight_inner ^ ")" in
  let window = capture_int_after text "i < " in
  { path = "<text>"; k_limbs = kz; window; weight_inner; factor };;

let parse_statement path = parse_statement_text (read_whole_file path);;

let run_window window zf xf y =
  let cc = ref zero in
  let zout = Array.make window zero in
  for i = 0 to window - 1 do
    let t = Num.add_num (Num.add_num (zf i) (Num.mult_num (xf i) y)) !cc in
    zout.(i) <- Num.mod_num t base64;
    cc := Num.quo_num t base64
  done;
  (zout, !cc);;

let zpow i = "2 EXP (" ^ string_of_int (64 * i) ^ ")" ;;

let sum_string k f =
  if k <= 0 then "0"
  else
    String.concat " + "
      (List.init k (fun i ->
         "(" ^ zpow i ^ " * " ^ Num.string_of_num (f i) ^ ")"));;

let total_string st zf xf y zout carry =
  let k = st.k_limbs in
  let zout_at i = if i < Array.length zout then zout.(i) else zero in
  "(" ^ sum_string k (fun i -> zout_at i) ^ ")"
  ^ " + (" ^ st.factor ^ " * " ^ Num.string_of_num carry ^ ")"
  ^ " = "
  ^ "(" ^ sum_string k (fun i -> zf i) ^ ")"
  ^ " + (" ^ sum_string k (fun i -> xf i) ^ ") * " ^ Num.string_of_num y;;

let recurrence_string st zf xf y zout carry =
  let w = st.window in
  let cc = Array.make (w + 1) zero in
  let acc = ref zero in
  for i = 0 to w - 1 do
    cc.(i) <- !acc;
    let t = Num.add_num (Num.add_num (zf i) (Num.mult_num (xf i) y)) !acc in
    acc := Num.quo_num t base64
  done;
  cc.(w) <- !acc;
  let parts = ref [ "0 = " ^ Num.string_of_num cc.(0) ;
                    Num.string_of_num cc.(w) ^ " = " ^ Num.string_of_num carry ] in
  for i = 0 to w - 1 do
    parts := ("(" ^ Num.string_of_num zout.(i) ^ " + 2 EXP 64 * "
              ^ Num.string_of_num cc.(i + 1) ^ " = "
              ^ Num.string_of_num (zf i) ^ " + " ^ Num.string_of_num (xf i)
              ^ " * " ^ Num.string_of_num y ^ " + " ^ Num.string_of_num cc.(i)
              ^ ")")
             :: ("(" ^ Num.string_of_num cc.(i + 1) ^ " < 2 EXP 64)") :: !parts
  done;
  String.concat " /\\ " (List.rev !parts);;

let eval_bool tm =
  let th = NUM_REDUCE_CONV tm in
  try ignore (EQT_ELIM th); true with _ -> false;;

type result = {
  total_ok : bool;
  recurrence_ok : bool;
  lhs : string;
  rhs : string;
};;

let parse_checked what s =
  try parse_term s
  with e ->
    failwith (what ^ ": " ^ Printexc.to_string e ^ " :: "
              ^ String.sub s 0 (min 400 (String.length s)));;

let eval_vector st (name, descr, zf, xf, y) =
  let zout, carry = run_window st.window zf xf y in
  let total_tm = parse_checked "total" (total_string st zf xf y zout carry) in
  let rec_tm = parse_checked "recurrence" (recurrence_string st zf xf y zout carry) in
  let total_ok = eval_bool total_tm in
  let recurrence_ok = eval_bool rec_tm in
  let zout_at i = if i < Array.length zout then zout.(i) else zero in
  let k = st.k_limbs in
  let lhs_tm = parse_checked "lhs"
    ("(" ^ sum_string k (fun i -> zout_at i) ^ ")"
     ^ " + (" ^ st.factor ^ " * " ^ Num.string_of_num carry ^ ")") in
  let rhs_tm = parse_checked "rhs"
    ("(" ^ sum_string k (fun i -> zf i) ^ ")"
     ^ " + (" ^ sum_string k (fun i -> xf i) ^ ") * " ^ Num.string_of_num y) in
  ignore name; ignore descr;
  { total_ok; recurrence_ok;
    lhs = string_of_term (rhs (concl (NUM_REDUCE_CONV lhs_tm)));
    rhs = string_of_term (rhs (concl (NUM_REDUCE_CONV rhs_tm))) };;

let recon_all_ok st =
  List.for_all (fun v ->
      let r = eval_vector st v in r.total_ok && r.recurrence_ok) vectors;;

let report_recon st =
  Printf.printf "GATE(recon) statement=%s K=%d window=%d factor=%s\n%!"
    st.path st.k_limbs st.window st.factor;
  let all_ok = ref true in
  List.iter (fun ((name, descr, _, _, _) as v) ->
      let r = eval_vector st v in
      let ok = r.total_ok && r.recurrence_ok in
      if not ok then all_ok := false;
      Printf.printf "VEC(recon) %s total=%b recurrence=%b lhs=%s rhs=%s [%s]\n%!"
        name r.total_ok r.recurrence_ok r.lhs r.rhs descr)
    vectors;
  Printf.printf "VERDICT(recon) %s = %s\n%!"
    st.path (if !all_ok then "ACCEPT" else "REJECT");
  !all_ok;;

(* ------------------------------------------------------------------------- *)
(* Real-term evaluation.                                                     *)
(*                                                                           *)
(* The parsed postcondition is rewritten structurally into a ground          *)
(* proposition; atoms are recognised by their head constant and their own    *)
(* arguments (never by extracted K/W), so a mutation inside an atom changes  *)
(* the value the atom reads.                                                 *)
(* ------------------------------------------------------------------------- *)

let is_const_named n tm =
  try fst (dest_const tm) = n with _ -> false;;

(* In the bare stamped kernel the s2n identifiers (`bignum_from_memory`,      *)
(* `read`, `val`, `word_add`, `word`, `RIP`, ...) are not defined constants:  *)
(* the parser invents them as free variables.  So the state atoms are        *)
(* recognised by variable name, not by constant name.                        *)
let var_name tm = try Some (fst (dest_var tm)) with _ -> None;;

let is_var_named n tm = var_name tm = Some n;;

let const_head tm = try Some (fst (dest_const tm)) with _ -> None;;

let comb2 tm = try Some (dest_comb tm) with _ -> None;;

(* binary application comb(comb(c,a),b) *)
let binop_parts tm =
  let (ca, b) = dest_comb tm in
  let (c, a) = dest_comb ca in
  (c, a, b);;

let rec find_subterm p tm =
  if p tm then Some tm
  else if is_comb tm then
    (match find_subterm p (rator tm) with
     | Some x -> Some x
     | None -> find_subterm p (rand tm))
  else if is_abs tm then find_subterm p (body tm)
  else None;;

let is_word_add_tm tm =
  try let (c, _, _) = binop_parts tm in is_var_named "word_add" c
  with _ -> false;;

(* Fixed concrete word addresses for the vector's pre-state.                 *)
let zaddr = 4096;;
let xaddr = 8192;;
let stkaddr = 12288;;
let raval = 16384;;

(* Value of bignum_from_memory (a,k) and of the 8-byte read at (a,off).       *)

type ienv = {
  bindings : (string * term) list;
  bfm_val : int -> int -> term;
  mem_val : int -> int -> term;
  cc_val : int -> term;
  zi_val : int -> term;
  xi_val : int -> term;
  rip_val : term;
  rsp_val : term;
};;

let make_env zf xf y kpre_z kpre_x =
  let zout = Array.make 16 zero in
  let cc = Array.make 17 zero in
  let acc = ref zero in
  for i = 0 to 15 do
    cc.(i) <- !acc;
    let t = Num.add_num (Num.add_num (zf i) (Num.mult_num (xf i) y)) !acc in
    zout.(i) <- Num.mod_num t base64;
    acc := Num.quo_num t base64
  done;
  cc.(16) <- !acc;
  let cval = !acc in
  let zpost i = if i < 16 then zout.(i) else zf i in
  let zval = sum_num kpre_z zf in
  let xval = sum_num kpre_x xf in
  { bindings = [
      ("Z", mk_numeral zval); ("X", mk_numeral xval); ("yv", mk_numeral y);
      ("z", mk_small_numeral zaddr); ("x", mk_small_numeral xaddr);
      ("stk", mk_small_numeral stkaddr); ("ra", mk_small_numeral raval);
      ("pc", mk_small_numeral 0); ("sadr", mk_small_numeral 0) ];
    bfm_val = (fun addr k ->
      if addr = zaddr then mk_numeral (sum_num k zpost)
      else if addr = xaddr then mk_numeral (sum_num k xf)
      else failwith (Printf.sprintf "bfm: unknown address %d" addr));
    mem_val = (fun addr off ->
      if addr = stkaddr && off = 32 then mk_numeral cval
      else if addr = zaddr && off >= 0 && off mod 8 = 0 then
        mk_numeral (zpost (off / 8))
      else failwith (Printf.sprintf "mem: unknown read addr=%d off=%d" addr off));
    cc_val = (fun i ->
      if i >= 0 && i <= 16 then mk_numeral cc.(i)
      else failwith (Printf.sprintf "cc: index %d out of range" i));
    zi_val = (fun i -> mk_numeral (zf i));
    xi_val = (fun i -> mk_numeral (xf i));
    rip_val = mk_small_numeral raval;
    rsp_val = mk_small_numeral (stkaddr + 8) };;

(* Interpret the parsed postcondition body against a vector.                 *)
let rec interp env tm =
  if is_numeral tm then tm
  else if is_const_named "T" tm || is_const_named "F" tm then tm
  else if is_var tm then
    (let (n, _) = dest_var tm in
     try List.assoc n env.bindings
     with Not_found -> failwith ("interp: unbound variable " ^ n))
  else if (try let _ = dest_exists tm in true with _ -> false) then
    interp env (snd (dest_exists tm))
  else if (try let _ = dest_forall tm in true with _ -> false) then
    expand_forall env tm
  else
    (match try_atoms env tm with
     | Some v -> v
     | None -> interp_binop env tm)

and expand_forall env tm =
  let (v, b) = dest_forall tm in
  let (ant, p) = (try dest_imp b with _ -> failwith ("forall body not an implication: " ^ string_of_term b)) in
  let (c, a, w) = (try binop_parts ant with _ -> failwith ("forall antecedent not binary: " ^ string_of_term ant)) in
  if not (is_const_named "<" c) then
    failwith "interp: universal is not of the form `i < W ==> ...`";
  if not (aconv a v) then
    failwith "interp: universal antecedent does not bind its variable";
  let wv = term_to_int (interp env w) in
  let parts = List.init wv (fun k -> interp env (subst [(mk_small_numeral k, v)] p)) in
  List.fold_right (fun x acc -> mk_conj (x, acc)) parts true_tm

and atom_bignum env tm =
  try
    let (f, sarg0) = dest_comb tm in
    let (c, pair) = dest_comb f in
    if not (is_var_named "bignum_from_memory" c) then None
    else
      let (a, kt) = dest_pair pair in
      let av = term_to_int (interp env a) in
      let kv = term_to_int (interp env kt) in
      Some (env.bfm_val av kv)
  with _ -> None

and atom_val env tm =
  try
    let (c, inner) = dest_comb tm in
    if not (is_var_named "val" c) then None
    else
      match find_subterm is_word_add_tm inner with
      | None -> None
      | Some wa ->
          let (_, a, bw) = binop_parts wa in
          let av = term_to_int (interp env a) in
          let (w2, bn) = dest_comb bw in
          if not (is_var_named "word" w2) then None
          else
            let bv = term_to_int (interp env bn) in
            Some (env.mem_val av bv)
  with _ -> None

and atom_read_reg env tm =
  try
    let (rapp, sarg0) = dest_comb tm in
    let (rc, x) = dest_comb rapp in
    if not (is_var_named "read" rc) then None
    else if is_var_named "RIP" x then Some env.rip_val
    else if is_var_named "RSP" x then Some env.rsp_val
    else None
  with _ -> None

and atom_word_add env tm =
  try
    let (c, a, bw) = binop_parts tm in
    if not (is_var_named "word_add" c) then None
    else
      let av = term_to_int (interp env a) in
      let (w2, bn) = dest_comb bw in
      if not (is_var_named "word" w2) then None
      else Some (mk_small_numeral (av + term_to_int (interp env bn)))
  with _ -> None

and atom_applied env tm =
  try
    let (f, arg) = dest_comb tm in
    let (n, _) = dest_var f in
    let iv = term_to_int (interp env arg) in
    match n with
    | "cc" -> Some (env.cc_val iv)
    | "zi" -> Some (env.zi_val iv)
    | "xi" -> Some (env.xi_val iv)
    | _ -> None
  with _ -> None

and try_atoms env tm =
  match atom_bignum env tm with
  | Some v -> Some v
  | None ->
    (match atom_val env tm with
     | Some v -> Some v
     | None ->
       (match atom_read_reg env tm with
        | Some v -> Some v
        | None ->
          (match atom_word_add env tm with
           | Some v -> Some v
           | None -> atom_applied env tm)))

and interp_binop env tm =
  let (c, a, b) = (try binop_parts tm with _ -> failwith ("interp: cannot read as binary: " ^ string_of_term tm)) in
  let n =
    match const_head c with
    | Some n -> n
    | None -> failwith "interp: binary operator is not a constant"
  in
  let ia = interp env a and ib = interp env b in
  match n with
  | "/\\" -> mk_conj (ia, ib)
  | "==>" -> mk_imp (ia, ib)
  | "=" -> mk_eq (ia, ib)
  | "<" | "<=" | "+" | "*" | "-" | "EXP" ->
      mk_comb (mk_comb (c, ia), ib)
  | _ -> failwith ("interp: unsupported operator " ^ n);;

(* K of the postcondition's own bignum_from_memory atom (parsed term).        *)
let post_bignum_k body =
  let is_bfm tm =
    match comb2 tm with
    | Some (f, _) ->
        (match comb2 f with
         | Some (c, _) -> is_var_named "bignum_from_memory" c
         | None -> false)
    | None -> false
  in
  match find_subterm is_bfm body with
  | None -> failwith "post: no bignum_from_memory atom"
  | Some tm ->
      let (f, sarg0) = dest_comb tm in
      let (_, pair) = dest_comb f in
      let (_, kt) = dest_pair pair in
      term_to_int kt;;

(* K of a PRE bignum_from_memory atom: the vector's operand value.            *)
let pre_count text post_start which =
  let region = String.sub text 0 post_start in
  let needle =
    if which = 'z' then "bignum_from_memory (z," else "bignum_from_memory (x,"
  in
  let i = find_sub needle region in
  let j = ref i in
  while region.[!j] <> '(' do incr j done;
  let blk = extract_balanced region !j in
  let close = !j + String.length blk - 1 in
  let atom = String.sub region i (close - i + 1) in
  let t = parse_term atom in
  let (_, pair) = dest_comb t in
  let (_, kt) = dest_pair pair in
  term_to_int kt;;

let rec flat_conj tm =
  if is_conj tm then
    let (a, b) = dest_conj tm in flat_conj a @ flat_conj b
  else [tm];;

let first_false ground =
  try List.find
        (fun c -> is_const_named "F" (rhs (concl (NUM_REDUCE_CONV c))))
        (flat_conj ground)
  with Not_found -> ground;;

(* verdict codes: 0 = accept, 1 = reject (proposition is F), 2 = refuse.   *)
let v_accept = 0;;
let v_reject = 1;;
let v_refuse = 2;;

(* Parse the real postcondition of `text`.                                  *)
let parse_post text =
  let ps = find_sub "(!s'." text in
  let post = extract_balanced text ps in
  let tm = parse_term post in
  let (sv0, iff) = dest_forall tm in
  let (lhs0, body) = dest_iff iff in
  (ps, post, tm, body);;

(* Parse a statement's postcondition once: (body, kpre_z, kpre_x, kpost).   *)
let prepare text =
  let (ps, _, _, body) = parse_post text in
  let kz = pre_count text ps 'z' in
  let kx = pre_count text ps 'x' in
  let kp = post_bignum_k body in
  (body, kz, kx, kp);;

let eval_prepared (body, kz, kx, kp) ((name, _, zf, xf, y) as vec) =
  try
    let env = make_env zf xf y kz kx in
    let ground = interp env body in
    if frees ground <> [] then (name, v_refuse, ground)
    else
      let th = NUM_REDUCE_CONV ground in
      let r = rhs (concl th) in
      if is_const_named "T" r then (name, v_accept, ground)
      else if is_const_named "F" r then (name, v_reject, ground)
      else (name, v_refuse, ground)
  with e -> failwith (name ^ ": " ^ Printexc.to_string e);;

let real_eval text vec = eval_prepared (prepare text) vec;;

let rstep_char v = if v = v_accept then "A" else if v = v_reject then "R" else "X";;

let real_all_ok text =
  let prep = prepare text in
  List.for_all (fun v -> match eval_prepared prep v with (_, st, _) -> st = v_accept)
    vectors;;

let report_real path text =
  Printf.printf "GATE statement=%s path=real-term\n%!" path;
  let prep = prepare text in
  let all_ok = ref true in
  List.iter (fun ((name, descr, _, _, _) as v) ->
      let (_, st, g) = eval_prepared prep v in
      if st = v_accept then
        Printf.printf "VEC %s = ACCEPT  [%s]\n%!" name descr
      else begin
        all_ok := false;
        if st = v_reject then
          Printf.printf "VEC %s = REJECT  [%s]\n  RESIDUE %s\n%!"
            name descr (string_of_term (first_false g))
        else
          Printf.printf "VEC %s = REFUSE  [%s]\n  RESIDUE %s\n%!"
            name descr (string_of_term g)
      end)
    vectors;
  Printf.printf "VERDICT %s = %s\n%!"
    path (if !all_ok then "ACCEPT" else "REJECT");
  !all_ok;;

(* ------------------------------------------------------------------------- *)
(* Mutants of the frozen r2 statement.  Each is applied inside the            *)
(* POSTCONDITION block only; the frozen r2 file is never modified.            *)
(* needle / replacement pairs are exact substrings of the postcondition.     *)
(* ------------------------------------------------------------------------- *)

let mutants = [
  ("M1", "limb count 16 -> 15 in the postcondition bignum_from_memory",
   "bignum_from_memory (z,16)", "bignum_from_memory (z,15)");
  ("M2", "limb count 16 -> 17 in the postcondition bignum_from_memory",
   "bignum_from_memory (z,16)", "bignum_from_memory (z,17)");
  ("M3", "limbs vs bytes: 16 -> 8 * 16 (128 limbs)",
   "bignum_from_memory (z,16)", "bignum_from_memory (z,8 * 16)");
  ("M4", "flip the carry sign: `+ cc i` -> `- cc i`",
   "xi i * yv + cc i", "xi i * yv - cc i");
  ("M5", "wrong window in the per-limb recurrence: `i < 16` -> `i < 15`",
   "i < 16", "i < 15");
  ("M6", "RHS `Z + X * yv` -> `Z + X`", "Z + X * yv", "Z + X");
];;

(* A mutant accepted by every vector is normally a gate defect.  M5 is the one
   case where a *kernel theorem* says the two bodies are logically equivalent;
   the theorem is `M5_EQUIVALENCE` in `tools/conservation_check.ml`, proved in
   the T11.65 run at `hyps=0 stamp=[1; 2; 3]`.  It is a genuine proof, not the
   analytic telescoping argument the T11.64.3 gate originally printed: the
   theorem derives the i=15 recurrence from the aggregate over 16 limbs, the
   fifteen recurrences and `cc 16 = c`, with no truncated subtraction.

   An equivalence is only granted from this table, i.e. only when a theorem is
   cited.  A mutant with no citation is a SURVIVOR, so the tool cannot excuse
   what it did not prove. *)
let proved_equivalent = [
  ("M5", "M5_EQUIVALENCE",
   "tools/conservation_check.ml: M5_EQUIVALENCE (hyps=0, stamp=[1;2;3])");
];;

(* Negative control for the classifier: window 14.  The window-14 body is NOT
   equivalent to r2 and `M5_EQUIVALENCE` does not apply to it.  Its
   postcondition is *weaker* than r2's, so every vector that accepts r2 also
   accepts it -- the vectors cannot kill it.  The regression `--selftest-m5-
   variant` therefore asserts the weaker thing the gate must actually
   guarantee: the variant is never excused as EQUIVALENT.  A tool that passed
   everything it could not kill would label this one EQUIVALENT too. *)
let m5_variant =
  ("M5_window14",
   "window 14: per-limb recurrence `i < 16` -> `i < 14` (deliberately \
    inequivalent; no kernel theorem applies)",
   "i < 16", "i < 14");;

let mutate_text text (name, mdescr0, needle, repl) =
  let ps = find_sub "(!s'." text in
  let blk = extract_balanced text ps in
  let pe = ps + String.length blk - 1 in
  let post, found = replace_first blk needle repl in
  if not found then failwith (name ^ ": mutation needle not found in postcondition");
  String.sub text 0 ps ^ post
  ^ String.sub text (pe + 1) (String.length text - pe - 1);;

let equiv_reason name =
  try
    let (_, thm, ev) =
      List.find (fun (n, _, _) -> n = name) proved_equivalent in
    Some (thm, ev)
  with Not_found -> None;;

(* ------------------------------------------------------------------------- *)
(* CLI.                                                                      *)
(* ------------------------------------------------------------------------- *)

let usage () =
  prerr_endline
    "usage: gate.exe --selftest OLD NEW | --selftest-reconstruct OLD NEW\n\
    \       | --freeze-check FILE | --mutate R2PATH DIR\n\
    \       | --selftest-m5-variant R2PATH | --dump FILE";
  exit 2;;

let require_file p =
  if not (Sys.file_exists p) then (Printf.eprintf "no such file: %s\n" p; exit 2);
  read_whole_file p;;

let () =
  let args = Array.to_list Sys.argv in
  match args with
  | _ :: "--selftest-reconstruct" :: old_path :: new_path :: _ ->
      print_string "=== go_addmulvvw concrete-instance gate (reconstruction, T11.63.4.1) ===\n";
      let old_st = parse_statement old_path in
      let new_st = parse_statement new_path in
      let old_ok = report_recon old_st in
      print_newline ();
      let new_ok = report_recon new_st in
      Printf.printf "=== SELFTEST(recon) old=%s new=%s ===\n%!"
        (if old_ok then "ACCEPT" else "REJECT")
        (if new_ok then "ACCEPT" else "REJECT");
      exit (if (not old_ok) && new_ok then 0 else 1)

  | _ :: "--selftest" :: old_path :: new_path :: _ ->
      let old_text = require_file old_path in
      let new_text = require_file new_path in
      print_string "=== go_addmulvvw concrete-instance gate (real term, T11.64.3) ===\n";
      let old_ok = report_real old_path old_text in
      print_newline ();
      let new_ok = report_real new_path new_text in
      (* The falsifier: which vector refuses the old statement. *)
      let falsifier =
        try
          let prep = prepare old_text in
          let rec go = function
            | [] -> "none"
            | ((name, _, _, _, _) as v) :: rest ->
                (match eval_prepared prep v with (_, st, _) -> if st = v_reject then name else go rest)
          in go vectors
        with _ -> "none"
      in
      Printf.printf "=== SELFTEST old=%s new=%s falsifier=%s ===\n%!"
        (if old_ok then "ACCEPT" else "REJECT")
        (if new_ok then "ACCEPT" else "REJECT")
        falsifier;
      if (not old_ok) && new_ok then begin
        print_string "=== CONCRETE_GATE_OK ===\n";
        exit 0
      end else begin
        print_string "=== CONCRETE_GATE_FAILED ===\n";
        exit 1
      end

  | _ :: "--freeze-check" :: path :: _ ->
      let text = require_file path in
      print_string "=== go_addmulvvw concrete-instance gate (real term, T11.64.3) ===\n";
      let (ps0, post, tm, body0) = parse_post text in
      Printf.printf "POSTBLOCK %s\n%!" (String.concat " " (String.split_on_char '\n' post));
      Printf.printf "PARSED_POST %s\n%!" (string_of_term tm);
      let ok = report_real path text in
      Printf.printf "=== FREEZE-CHECK %s = %s ===\n%!"
        path (if ok then "PASS" else "FAIL");
      exit (if ok then 0 else 1)

  | _ :: "--dump" :: path :: _ ->
      let text = require_file path in
      let (ps, post0, tm, body) = parse_post text in
      let kz = pre_count text ps 'z' in
      let kx = pre_count text ps 'x' in
      let kp = post_bignum_k body in
      Printf.printf "=== DUMP %s ===\n%!" path;
      Printf.printf "PARSED_POST %s\n%!" (string_of_term tm);
      Printf.printf "KPRE z=%d x=%d KPOST=%d\n%!" kz kx kp;
      let prep = prepare text in
      List.iter (fun ((name, _, _, _, _) as v) ->
          let (_, st, g) = eval_prepared prep v in
          if st = v_accept then Printf.printf "DUMPVEC %s = ACCEPT\n%!" name
          else if st = v_reject then
            Printf.printf "DUMPVEC %s = REJECT\n  RESIDUE %s\n%!"
              name (string_of_term (first_false g))
          else Printf.printf "DUMPVEC %s = REFUSE\n  RESIDUE %s\n%!"
                 name (string_of_term g))
        vectors;
      print_string "=== DUMP DONE ===\n";
      exit 0

  | _ :: "--selftest-m5-variant" :: r2_path :: _ ->
      let r2 = require_file r2_path in
      print_string "=== go_addmulvvw spec gate: M5 equivalence-variant control (T11.65.5) ===\n";
      Printf.printf "VECTORS %s\n%!"
        (String.concat " " (List.map (fun (n,_,_,_,_) -> n) vectors));
      let evaluate spec =
        let mt = mutate_text r2 spec in
        let mprep = prepare mt in
        let cells =
          List.map (fun v ->
              let (vn, st, _) = eval_prepared mprep v in (vn, rstep_char st))
            vectors
        in
        let any_reject = List.exists (fun (_, c) -> c = "R" || c = "X") cells in
        (cells, any_reject)
      in
      (* window 15: the proof-backed EQUIVALENT mutant. *)
      let m5spec = List.find (fun (n, _, _, _) -> n = "M5") mutants in
      let (m5cells, m5rej) = evaluate m5spec in
      let m5_cls =
        if m5rej then "REJECTED"
        else match equiv_reason "M5" with
             | Some (thm, _) -> "EQUIVALENT(" ^ thm ^ ")"
             | None -> "SURVIVOR (unproved equivalence)"
      in
      Printf.printf "MUTROW M5 %s real=%s => %s\n%!"
        (String.concat " " (List.map (fun (vn, c) -> vn ^ "=" ^ c) m5cells))
        (if m5rej then "REJECT" else "ACCEPT") m5_cls;
      (* window 14: deliberately inequivalent.  Weaker, so the vectors cannot
         kill it; the classifier must not excuse it. *)
      let (vname, _, _, _) = m5_variant in
      let (vcells, vrej) = evaluate m5_variant in
      let v_excused =
        (not vrej) && (equiv_reason vname <> None)
      in
      let v_cls =
        if vrej then "REJECTED"
        else if v_excused then "EQUIVALENT"
        else "SURVIVOR (unproved equivalence)"
      in
      Printf.printf "MUTROW %s %s real=%s => %s\n%!"
        vname
        (String.concat " " (List.map (fun (vn, c) -> vn ^ "=" ^ c) vcells))
        (if vrej then "REJECT" else "ACCEPT") v_cls;
      if m5_cls = "EQUIVALENT(M5_EQUIVALENCE)" && not v_excused then begin
        Printf.printf "EQUIVALENT (M5_EQUIVALENCE)\n%!";
        Printf.printf
          "M5_VARIANT_RESULT: window-14 is inequivalent and %s\n%!"
          (if vrej then "was rejected by a vector"
           else "is a SURVIVOR, not excused as equivalent");
        print_string "=== M5_VARIANT_OK ===\n";
        exit 0
      end else begin
        if m5_cls <> "EQUIVALENT(M5_EQUIVALENCE)" then
          Printf.printf
            "M5_VARIANT_DEFECT: M5 (window 15) classified %s, not proof-backed EQUIVALENT\n%!"
            m5_cls;
        if v_excused then
          print_string
            "M5_VARIANT_DEFECT: the window-14 variant was excused as EQUIVALENT\n";
        print_string "=== M5_VARIANT_DEFECT ===\n";
        exit 1
      end

  | _ :: "--mutate" :: r2_path :: mutdir :: _ ->
      let r2 = require_file r2_path in
      if not (Sys.file_exists mutdir) then begin
        Printf.eprintf "no mutant directory: %s\n" mutdir; exit 2
      end;
      print_string "=== go_addmulvvw spec gate: mutation table (T11.64.3) ===\n";
      Printf.printf "VECTORS %s\n%!"
        (String.concat " " (List.map (fun (n,_,_,_,_) -> n) vectors));
      let survivors = ref [] in
      List.iter (fun ((mname, mdescr, _, _) as spec) ->
          let mt = mutate_text r2 spec in
          let path = Filename.concat mutdir (mname ^ ".txt") in
          (let oc = open_out path in output_string oc mt; close_out oc);
          let mprep = prepare mt in
          let cells =
            List.map (fun v ->
                let (vn, st, _) = eval_prepared mprep v in (vn, rstep_char st))
              vectors
          in
          let recon = recon_all_ok (parse_statement_text mt) in
          let any_reject = List.exists (fun (_, c) -> c = "R" || c = "X") cells in
          let cls =
            if any_reject then "REJECTED"
            else match equiv_reason mname with
                 | Some (thm, _) -> "EQUIVALENT(" ^ thm ^ ")"
                 | None -> (survivors := mname :: !survivors; "SURVIVOR")
          in
          Printf.printf "MUTANT %s: %s\n%!" mname mdescr;
          Printf.printf "MUTROW %s %s real=%s recon=%s => %s\n%!"
            mname
            (String.concat " " (List.map (fun (vn, c) -> vn ^ "=" ^ c) cells))
            (if any_reject then "REJECT" else "ACCEPT")
            (if recon then "ACCEPT" else "REJECT")
            cls)
        mutants;
      (* The W1 demonstration: reconstruction cannot see M6. *)
      let m6spec = List.find (fun (n, _, _, _) -> n = "M6") mutants in
      let mt6 = mutate_text r2 m6spec in
      let m6prep = prepare mt6 in
      let m6_real = List.exists (fun v -> match eval_prepared m6prep v with (_, st, _) -> st = v_reject) vectors in
      let m6_recon = recon_all_ok (parse_statement_text mt6) in
      Printf.printf "M6_DEMO real=%s reconstruction=%s (%s)\n%!"
        (if m6_real then "REJECT" else "ACCEPT")
        (if m6_recon then "ACCEPT" else "REJECT")
        "reconstruction rebuilds Z + X*yv and cannot see `Z + X*yv -> Z + X`";
      List.iter (fun m ->
          match equiv_reason m with
          | Some (thm, ev) ->
              Printf.printf "EQUIVALENT (%s): %s [%s]\n%!" thm m ev
          | None -> ())
        (List.map (fun (n,_,_,_) -> n) mutants);
      if !survivors = [] then begin
        Printf.printf "MUTATE_RESULT: no defective survivors (%d mutants)\n%!" (List.length mutants);
        print_string "=== MUTATION_GATE_OK ===\n";
        exit 0
      end else begin
        List.iter (fun m -> Printf.printf "SURVIVOR: %s\n%!" m) (List.rev !survivors);
        print_string "=== MUTATION_GATE_DEFECT ===\n";
        exit 1
      end

  | _ -> usage ();;
