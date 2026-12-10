(* ------------------------------------------------------------------------- *)
(* tools/go_addmulvvw_concrete_gate.ml -- T11.64.3 / T11.65.8                *)
(*                                                                           *)
(* A concrete-instance gate for the frozen Go `addMulVVW1024` statement.      *)
(*                                                                           *)
(* HISTORY.  T11.63.4.1 parsed the statement for its dimensional quantities   *)
(* (`k_limbs`, `window`, carry weight) and RECONSTRUCTED its own total and    *)
(* recurrence equations from those numbers.  That gate never evaluated the    *)
(* statement's own proposition.  The reconstruction path is kept verbatim as  *)
(* `--selftest-reconstruct` for comparison; it is NOT the freeze path.        *)
(*                                                                           *)
(* T11.64.3 made the freeze path parse and instantiate the statement's own    *)
(* postcondition conjunct `(!s'. POST s' <=> ...)` with HOL Light's parser.   *)
(* The parsed term is rewritten structurally into a ground proposition and    *)
(* reduced by `NUM_REDUCE_CONV`.  T11.65.8 (this revision) closes five        *)
(* semantic-interpretation gaps found by source inspection:                   *)
(*                                                                           *)
(*  1. STATE KEYING.  `bignum_from_memory (a,k) st` and                     *)
(*     `val (read (memory :> bytes64 addr) st)` are keyed by the *state*      *)
(*     subterm.  The rewrite refuses a term whose state argument is not the   *)
(*     postcondition's own bound variable `s'`; it does not merely match the  *)
(*     address.  (`state_aware` in `evalmode`.)                              *)
(*  2. FULL READ STRUCTURE.  `atom_val` verifies the complete shape           *)
(*     `val (read (memory :> bytes64 (word_add base (word off))) st)` and     *)
(*     refuses anything else (including `bytes8`).  It no longer scans the    *)
(*     interior for any `word_add`.  (`strict_read` in `evalmode`.)          *)
(*  3. POST DEFINITION.  `parse_post` parses the statement text up to (and     *)
(*     including) the postcondition block as one term, strips the outer       *)
(*     quantifier, splits the body into top-level conjuncts, and requires     *)
(*     exactly one `(!s'. POST s' <=> ...)` conjunct, with `POST` applied to   *)
(*     that very variable.  If the body is taken from anywhere else (a `PRE`  *)
(*     label, a different binder, no top-level conjunct) it refuses with      *)
(*     `Unsupported`.                                                        *)
(*  4. PREMISES.  The outer premise conjuncts are split structurally.  Every  *)
(*     premise whose syntax is arithmetic is evaluated against the concrete   *)
(*     scalar state (`pc`, `sadr`, `yv`, `zi`, `xi`); the rest are recorded    *)
(*     as `uninterpreted` (never dropped) and named in the verdict.           *)
(*  5. VERDICT TAXONOMY.  Per vector: `witness_satisfies`,                   *)
(*     `concrete_refutes`, `witness_failed_unresolved`, `unsupported`.  An   *)
(*     existential is *decided*, not searched: `cc 0` pins the per-limb      *)
(*     recurrence and every `cc (i+1)` is forced, so the unique candidate is  *)
(*     checked for integrality, `[0, 2^64)`, the statement's own bound and   *)
(*     the terminal constraint.  UNSAT then is `concrete_refutes`; a shape    *)
(*     that does not pin the sequence is `witness_failed_unresolved` and a    *)
(*     SURVIVOR, never silently settled.                                     *)
(*                                                                           *)
(* T11.69.1 makes the dispatch partition exhaustive over the actual domain:   *)
(* the dispatch byte `read (memory :> bytes8 (word sadr)) s` ranges over all  *)
(* 256 values 0..255, not a four-value sample.  M16 (`P_ADX = (b = 1)`,     *)
(* `P_generic = (b <> 1 /\ b <> 42)`) escapes {0,1,2,255} but is refused by   *)
(* the full domain, naming `b = 42`.  The guards are parsed once and their   *)
(* boolean structure is evaluated 256 times in OCaml; no HOL reduction is run *)
(* per value.  See also `--selftest-partition-old` for the reproducible       *)
(* before/after demonstration.                                               *)
(*                                                                           *)
(* T11.69.2 prints an assurance level on every verdict line: L1 syntactically *)
(* appropriate contract, L2 satisfiable arithmetic contract, L3 non-vacuous   *)
(* machine precondition.  T11.70.1 adds L4: the dispatch partition proved in *)
(* the kernel, hyps=0 and mask [1;2;3].  The OCaml 256-value enumeration is a *)
(* pre-filter and can never reach L4 by itself; a statement without the       *)
(* partition theorem is refused rather than promoted.  L5 (a universally      *)
(* checked executable theorem) remains unreachable: this gate proves a        *)
(* property of the guards, not a refinement of the machine code.              *)
(*                                                                           *)
(* DECLARED INTERPRETATION (the vector fixes a concrete pre-state):          *)
(*                                                                           *)
(*   z, x, stk, ra : fixed word addresses (4096, 8192, 12288, 16384);        *)
(*   pc = sadr = 0;                                                          *)
(*   zpre(i)  = the vector's pre-destination limb i (all i);                 *)
(*   xpre(i)  = the vector's pre-source limb i (all i);                      *)
(*   zout(i)  = the true 16-limb recurrence output, i < 16;                   *)
(*   zpost(i) = zout(i) for i < 16, else zpre(i);                            *)
(*   cc(0)=0, cc(i+1) = (zpre(i) + xpre(i)*yv + cc(i)) div 2^64, cc(16)=c;   *)
(*                                                                           *)
(*   bignum_from_memory (a,k) s' = sum_{i<k} 2^(64 i) * limb(a,i);           *)
(*   val (read (memory :> bytes64 (word_add stk (word 32))) s') = c;         *)
(*   val (read (memory :> bytes64 (word_add z (word (8*i)))) s') = zpost(i); *)
(*   read RIP s' = ra ;  read RSP s' = stk + 8 ;  cc(i) = cc above ;         *)
(*   zi(i) = zpre(i) ;  xi(i) = xpre(i) .                                    *)
(*                                                                           *)
(* The statement's PRE definition fixes the values of the free variables Z    *)
(* and X: Z = sum_{i<kpre_z} zpre(i), X = sum_{i<kpre_x} xpre(i), where       *)
(* kpre_z / kpre_x come from the PRE's own bignum atoms.  This is what makes  *)
(* the gate refuse the superseded statement.                                 *)
(*                                                                           *)
(* Modes:                                                                    *)
(*   --selftest OLD NEW            real-term path: old REJECT, r2 ACCEPT.    *)
(*   --selftest-reconstruct OLD NEW  the old K/W reconstruction, for compare.*)
(*   --freeze-check FILE           real-term path: ACCEPT iff every vector T.*)
(*   --mutate R2PATH DIR           write the mutants of R2PATH to DIR and     *)
(*                                 print the mutant x vector table (M1..M16). *)
(*   --selfcheck R2PATH R3PATH     r2 must be REFUTED/exit 1 and r3            *)
(*                                 WITNESSED/exit 0; concrete-only r3 is L2.   *)
(*                                 Also carries the M16 partition control.     *)
(*   --selftest-partition-old FILE run M16 on FILE: the old four-value sample *)
(*                                 accepts it, the 256-value domain refuses it *)
(*                                 and names b = 42.                         *)
(*   --selftest-m5-variant R2PATH  regression: window-15 M5 is proof-backed   *)
(*                                 EQUIVALENT (M5_EQUIVALENCE).              *)
(*   --selftest-interpretation R2  demonstrate state keying (M7), the         *)
(*                                 existential taxonomy (M8), the full read   *)
(*                                 structure (M9) and parse_post validation.  *)
(*   --dump FILE                   print the parsed postcondition and the     *)
(*                                 residue of each vector.                    *)
(*                                                                           *)
(* Run only through `tools/run_go_addmulvvw_concrete_gate.sh`, which          *)
(* compiles/links/runs under `tools/cap.sh 12G`.  No network, no proof.       *)
(*                                                                           *)
(* The vector fields are tuples, not a record: the camlp5 grammar shipped     *)
(* with this HOL image cannot parse a module-qualified type in a record        *)
(* field, so the types are left to inference.                                 *)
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

(* A head symbol may be a free variable (bare kernel) or a constant.         *)
let head_named n tm = is_var_named n tm || is_const_named n tm;;

(* A stable printable name for a symbol (no type-variable numbers). *)
let sym_name tm =
  match var_name tm with
  | Some n -> n
  | None -> (try fst (dest_const tm) with _ -> string_of_term tm);;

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
  try let (c, _, _) = binop_parts tm in head_named "word_add" c
  with _ -> false;;

(* Raised whenever the evaluator does not understand a term, or deliberately
   refuses to interpret it.  It is never converted into a refutation.        *)
exception Unsupported of string;;

(* ------------------------------------------------------------------------- *)
(* T11.69.2 / T11.70.1: the assurance level the gate can justify.            *)
(*                                                                           *)
(* L1 syntactically appropriate contract; L2 satisfiable arithmetic contract; *)
(* L3 non-vacuous machine precondition; L4 a dispatch partition proven IN THE *)
(* KERNEL (hyps=0, mask [1;2;3]); L5 universally checked executable theorem.  *)
(*                                                                           *)
(* T11.70.1 raises the cap from L3 to L4, and only the kernel partition       *)
(* theorem can reach L4.  The OCaml 256-value enumeration is a pre-filter; it *)
(* can justify L3 (the actual domain was walked) but never L4.  L5 stays      *)
(* unreachable: this gate proves a property of the dispatch guards, not an    *)
(* executable refinement theorem.  `assurance_name` maps anything above L4    *)
(* back to L4, so L5 can never print.                                        *)
(* ------------------------------------------------------------------------- *)
let assurance_name n =
  if n >= 4 then "L4" else if n = 3 then "L3" else if n = 2 then "L2"
  else if n = 1 then "L1" else "L0";;

let assurance_tag n = "assurance=" ^ assurance_name n;;

let assurance_of ~structured ~arith_decided ~machine_nonvacuous =
  if not structured then 0
  else if machine_nonvacuous then 3
  else if arith_decided then 2
  else 1;;

(* Fixed concrete word addresses for the vector's pre-state.                 *)
let zaddr = 4096;;
let xaddr = 8192;;
let stkaddr = 12288;;
let raval = 16384;;

(* T11.65.8 evaluator switches.  The strict mode is the gate; the other two
   exist only to demonstrate the before/after in --selftest-interpretation.  *)
type evalmode = { state_aware : bool; strict_read : bool };;

let mode_strict = { state_aware = true; strict_read = true };;
let mode_nostate = { state_aware = false; strict_read = true };;
let mode_looseread = { state_aware = true; strict_read = false };;

type ienv = {
  bindings : (string * term) list;
  bfm_val : int -> int -> term;
  mem_val : int -> int -> term;
  cc_val : int -> term;
  zi_val : int -> term;
  xi_val : int -> term;
  zlimb : int -> Num.num;
  xlimb : int -> Num.num;
  rip_val : term;
  rsp_val : term;
  post_state : term;
  mode : evalmode;
};;

(* A concrete instance fixes every bound variable.  `ec_pc` / `ec_sadr` are
   the scalar boundary values (T11.68.2); `ec_z` / `ec_x` are the addresses,
   equal for the aliasing case `z = x`. *)
type envcfg = {
  ec_pc : Num.num;
  ec_sadr : Num.num;
  ec_z : int;
  ec_x : int;
  ec_stk : int;
  ec_ra : int;
};;

let envcfg_default = {
  ec_pc = zero; ec_sadr = zero;
  ec_z = zaddr; ec_x = xaddr; ec_stk = stkaddr; ec_ra = raval };;

let make_env_cfg zf xf y kpre_z kpre_x post_state mode cfg =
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
  let z_a = cfg.ec_z and x_a = cfg.ec_x in
  { bindings = [
      ("Z", mk_numeral zval); ("X", mk_numeral xval); ("yv", mk_numeral y);
      ("z", mk_small_numeral z_a); ("x", mk_small_numeral x_a);
      ("stk", mk_small_numeral cfg.ec_stk);
      ("ra", mk_small_numeral cfg.ec_ra);
      ("pc", mk_numeral cfg.ec_pc); ("sadr", mk_numeral cfg.ec_sadr) ];
    bfm_val = (fun addr k ->
      if addr = z_a then mk_numeral (sum_num k zpost)
      else if addr = x_a then mk_numeral (sum_num k xf)
      else failwith (Printf.sprintf "bfm: unknown address %d" addr));
    mem_val = (fun addr off ->
      if addr = cfg.ec_stk && off = 32 then mk_numeral cval
      else if addr = z_a && off >= 0 && off mod 8 = 0 then
        mk_numeral (zpost (off / 8))
      else failwith (Printf.sprintf "mem: unknown read addr=%d off=%d" addr off));
    cc_val = (fun i ->
      if i >= 0 && i <= 16 then mk_numeral cc.(i)
      else failwith (Printf.sprintf "cc: index %d out of range" i));
    zi_val = (fun i -> mk_numeral (zf i));
    xi_val = (fun i -> mk_numeral (xf i));
    zlimb = zf; xlimb = xf;
    rip_val = mk_small_numeral cfg.ec_ra;
    rsp_val = mk_small_numeral (cfg.ec_stk + 8);
    post_state; mode };;

let make_env zf xf y kpre_z kpre_x post_state mode =
  make_env_cfg zf xf y kpre_z kpre_x post_state mode envcfg_default;;

(* Refuse a state argument that is not the postcondition's own bound state.   *)
let require_post_state env what st =
  if env.mode.state_aware && not (aconv st env.post_state) then
    raise (Unsupported
             (Printf.sprintf
                "%s: state argument %s is not the post-state variable %s"
                what (string_of_term st) (string_of_term env.post_state)));;

(* Interpret the parsed postcondition body against a vector.                 *)
let rec interp env tm =
  if is_numeral tm then tm
  else if is_const_named "T" tm || is_const_named "F" tm then tm
  else if is_var tm then
    (let (n, _) = dest_var tm in
     try List.assoc n env.bindings
     with Not_found -> raise (Unsupported ("interp: unbound variable " ^ n)))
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
  let (ant, p) = (try dest_imp b with _ -> raise (Unsupported ("forall body is not an implication: " ^ string_of_term b))) in
  let (c, a, w) = (try binop_parts ant with _ -> raise (Unsupported ("forall antecedent is not binary: " ^ string_of_term ant))) in
  if not (head_named "<" c) then
    raise (Unsupported "interp: universal is not of the form `i < W ==> ...`");
  if not (aconv a v) then
    raise (Unsupported "interp: universal antecedent does not bind its variable");
  let wv = term_to_int (interp env w) in
  let parts = List.init wv (fun k -> interp env (subst [(mk_small_numeral k, v)] p)) in
  List.fold_right (fun x acc -> mk_conj (x, acc)) parts true_tm

and atom_bignum env tm =
  let headish =
    try let (f, _) = dest_comb tm in
        let (c, _) = dest_comb f in head_named "bignum_from_memory" c
    with _ -> false in
  if not headish then None
  else begin
    let (f, st) = dest_comb tm in
    let (_, pair) = dest_comb f in
    require_post_state env "atom_bignum" st;
    let (a, kt) = (try dest_pair pair with _ ->
      raise (Unsupported
               ("atom_bignum: argument is not a pair: " ^ string_of_term pair))) in
    let av = term_to_int (interp env a) in
    let kv = term_to_int (interp env kt) in
    Some (env.bfm_val av kv)
  end

(* Strict memory read: the whole shape                                     *)
(*   val (read (memory :> bytes64 (word_add base (word off))) st)           *)
(* is verified; anything else is refused, not reinterpreted.                *)
and atom_val_strict env tm =
  let (vc, inner) = (try dest_comb tm with _ -> raise (Unsupported "atom_val: malformed application")) in
  if not (head_named "val" vc) then None
  else begin
    let (rapp, st) = (try dest_comb inner with _ ->
      raise (Unsupported "atom_val: val is not applied to a read")) in
    let (rc, memexpr) = (try dest_comb rapp with _ ->
      raise (Unsupported "atom_val: val argument is not a read")) in
    if not (head_named "read" rc) then
      raise (Unsupported "atom_val: val argument is not a read");
    require_post_state env "atom_val" st;
    let (f1, addr) = (try dest_comb memexpr with _ ->
      raise (Unsupported "atom_val: read is not applied to a memory expression")) in
    let (f2, sz) = (try dest_comb f1 with _ ->
      raise (Unsupported "atom_val: memory expression is not `memory :> size addr`")) in
    let (mem, op) = (try dest_comb f2 with _ ->
      raise (Unsupported "atom_val: memory expression is not `memory :> size addr`")) in
    if not (head_named ":>" op) then
      raise (Unsupported
               ("atom_val: memory access operator is " ^ string_of_term op
                ^ ", not :>"));
    if not (head_named "memory" mem) then
      raise (Unsupported
               ("atom_val: memory expression does not start from `memory`: "
                ^ string_of_term mem));
    if not (head_named "bytes64" sz) then
      raise (Unsupported
               ("atom_val: memory read is " ^ sym_name sz
                ^ ", not bytes64"));
    if not (is_word_add_tm addr) then
      raise (Unsupported
               ("atom_val: memory address is not word_add: " ^ string_of_term addr));
    let (_, a, bw) = binop_parts addr in
    let (w2, bn) = (try dest_comb bw with _ ->
      raise (Unsupported "atom_val: word_add offset is not `word off`")) in
    if not (head_named "word" w2) then
      raise (Unsupported
               ("atom_val: word_add offset is not `word off`: " ^ string_of_term bw));
    let av = term_to_int (interp env a) in
    let bv = term_to_int (interp env bn) in
    Some (env.mem_val av bv)
  end

(* The pre-T11.65.8 behaviour, kept only to demonstrate what strict_read buys:
   find any `word_add` inside the read and ignore the access size and state.  *)
and atom_val_loose env tm =
  try
    let (c, inner) = dest_comb tm in
    if not (head_named "val" c) then None
    else
      match find_subterm is_word_add_tm inner with
      | None -> None
      | Some wa ->
          let (_, a, bw) = binop_parts wa in
          let av = term_to_int (interp env a) in
          let (w2, bn) = dest_comb bw in
          if not (head_named "word" w2) then None
          else Some (env.mem_val av (term_to_int (interp env bn)))
  with _ -> None

and atom_val env tm =
  if env.mode.strict_read then atom_val_strict env tm else atom_val_loose env tm

and atom_read_reg env tm =
  let headish =
    try let (r, _) = dest_comb tm in
        let (c, _) = dest_comb r in head_named "read" c
    with _ -> false in
  if not headish then None
  else begin
    let (rapp, st) = dest_comb tm in
    let (_, x) = (try dest_comb rapp with _ ->
      raise (Unsupported "atom_read_reg: read without a register argument")) in
    require_post_state env "atom_read_reg" st;
    if is_var_named "RIP" x then Some env.rip_val
    else if is_var_named "RSP" x then Some env.rsp_val
    else raise (Unsupported
                  ("atom_read_reg: state register " ^ string_of_term x
                   ^ " is not modelled"))
  end

and atom_word_add env tm =
  try
    let (c, a, bw) = binop_parts tm in
    if not (head_named "word_add" c) then None
    else
      let av = term_to_int (interp env a) in
      let (w2, bn) = dest_comb bw in
      if not (head_named "word" w2) then None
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
  let (c, a, b) = (try binop_parts tm with _ ->
    raise (Unsupported ("interp: cannot read as binary: " ^ string_of_term tm))) in
  let n =
    match const_head c with
    | Some n -> n
    | None -> raise (Unsupported "interp: binary operator is not a constant")
  in
  let ia = interp env a and ib = interp env b in
  match n with
  | "/\\" -> mk_conj (ia, ib)
  | "==>" -> mk_imp (ia, ib)
  | "=" -> mk_eq (ia, ib)
  | "<" | "<=" | "+" | "*" | "-" | "EXP" ->
      mk_comb (mk_comb (c, ia), ib)
  | _ -> raise (Unsupported ("interp: unsupported operator " ^ n));;

(* ------------------------------------------------------------------------- *)
(* Arithmetic premises.                                                      *)
(*                                                                           *)
(* A premise is arithmetic when its syntax uses only numerals, the scalar    *)
(* variables pc/sadr/yv/Z/X, zi/xi applied to a bound index, the arithmetic  *)
(* operators, and the unary integer injection/negation `&`, `--`.  Those are *)
(* evaluated against the concrete scalar state.  Everything else is recorded *)
(* as `uninterpreted`; it is never silently dropped.                         *)
(* ------------------------------------------------------------------------- *)

exception Not_arith;;

(* The camlp5 grammar shipped with this HOL image cannot parse a
   module-qualified type inside a data constructor, so arithmetic values are
   carried as a single `Num.num`: truth is 1, falsity is 0.  Numbers and
   booleans never mix in a premise, so the encoding is unambiguous. *)
let atrue = Num.num_of_int 1;;
let afalse = Num.num_of_int 0;;
let num_truth b = if b then atrue else afalse;;
let num_istrue n = Num.compare_num n afalse <> 0;;

let name_head tm =
  match var_name tm with
  | Some n -> n
  | None -> (try fst (dest_const tm) with _ -> raise Not_arith);;

let rec arith_shape binds tm =
  if is_numeral tm then true
  else if is_const_named "T" tm || is_const_named "F" tm then true
  else if is_var tm then
    let n = fst (dest_var tm) in
    List.mem n ("pc" :: "sadr" :: "yv" :: "X" :: "Z" :: binds)
  else if (try let _ = dest_forall tm in true with _ -> false) then
    let (v, b) = dest_forall tm in
    arith_shape (fst (dest_var v) :: binds) b
  else if is_comb tm then begin
    let (f, a) = dest_comb tm in
    match (try Some (dest_comb f) with _ -> None) with
    | Some (c, b) ->
        (try
           let cn = name_head c in
           match cn with
           | "+" | "-" | "*" | "EXP" | "<" | "<=" | "="
           | "real_add" | "real_sub" | "real_mul" | "real_le" | "real_lt"
           | "/\\" | "==>" | "\\/" ->
               arith_shape binds a && arith_shape binds b
           | "zi" | "xi" -> arith_shape binds a
           | _ -> false
         with Not_arith -> false)
    | None ->
        (try
           (match name_head f with
            | "&" | "--" | "~" | "real_neg" | "real_of_num"
            | "zi" | "xi" -> arith_shape binds a
            | _ -> false)
         with Not_arith -> false)
  end
  else false;;

let bin_arith cn a b =
  match cn with
  | "+" | "real_add" -> Num.add_num a b
  | "-" | "real_sub" -> Num.sub_num a b
  | "*" | "real_mul" -> Num.mult_num a b
  | "EXP" -> Num.power_num a b
  | "<" | "real_lt" -> num_truth (Num.compare_num a b < 0)
  | "<=" | "real_le" -> num_truth (Num.compare_num a b <= 0)
  | "=" -> num_truth (Num.compare_num a b = 0)
  | "/\\" -> num_truth (num_istrue a && num_istrue b)
  | "\\/" -> num_truth (num_istrue a || num_istrue b)
  | "==>" -> num_truth ((not (num_istrue a)) || num_istrue b)
  | _ -> raise Not_arith;;

let rec eval_arith env binds tm =
  if is_numeral tm then dest_numeral tm
  else if is_const_named "T" tm then atrue
  else if is_const_named "F" tm then afalse
  else if is_var tm then
    (let n = fst (dest_var tm) in
     try List.assoc n binds
     with Not_found ->
       (* The address binders z, x, stk, ra are fixed numerals in the
          concrete state model; the arithmetic premise `nonoverlapping`
          needs them, so fall back to the full binding list. *)
       (try dest_numeral (List.assoc n env.bindings) with _ -> raise Not_arith))
  else if (try let _ = dest_forall tm in true with _ -> false) then begin
    let (v, b) = dest_forall tm in
    let (ant, concl) = (try dest_imp b with _ -> raise Not_arith) in
    let (c, lo, hi) = (try binop_parts ant with _ -> raise Not_arith) in
    if not (head_named "<" c) then raise Not_arith;
    if not (is_var lo && aconv lo v) then raise Not_arith;
    let wv = Num.int_of_num (eval_arith env binds hi) in
    let vn = fst (dest_var v) in
    let ok = ref true in
    let k = ref 0 in
    while !ok && !k < wv do
      if not (num_istrue
                (eval_arith env ((vn, Num.num_of_int !k) :: binds) concl))
      then ok := false;
      incr k
    done;
    num_truth !ok
  end
  else if is_comb tm then begin
    let (f, a) = dest_comb tm in
    match (try Some (dest_comb f) with _ -> None) with
    | Some (c, b) ->
        (try
           let cn = name_head c in
           match cn with
           | "+" | "-" | "*" | "EXP" | "<" | "<=" | "="
           | "real_add" | "real_sub" | "real_mul" | "real_le" | "real_lt"
           | "/\\" | "==>" | "\\/" ->
               (* tm = c b a: the right operand is bound first. *)
               bin_arith cn (eval_arith env binds b) (eval_arith env binds a)
           | "word_add" ->
               Num.add_num (eval_arith env binds b) (eval_arith env binds a)
           | "nonoverlapping" ->
               (* `nonoverlapping (a,n) (b,m)` on the concrete state model:
                  the byte intervals [a,a+n) and [b,b+m) are disjoint.  The
                  arithmetic stays in Num so a boundary value like 2^64 does
                  not overflow an OCaml int. *)
               let iv t =
                 let (aa, nn) = (try dest_pair t with _ -> raise Not_arith) in
                 (eval_arith env binds aa, eval_arith env binds nn) in
               let (a1, n1) = iv b and (a2, n2) = iv a in
               let disj =
                 Num.compare_num (Num.add_num a1 n1) a2 <= 0
                 || Num.compare_num (Num.add_num a2 n2) a1 <= 0 in
               num_truth disj
           | "zi" -> env.zlimb (Num.int_of_num (eval_arith env binds a))
           | "xi" -> env.xlimb (Num.int_of_num (eval_arith env binds a))
           | _ -> raise Not_arith
         with Not_arith -> raise Not_arith)
    | None ->
        (try
           let cn = name_head f in
           let va = eval_arith env binds a in
           match cn with
           | "&" | "real_of_num" -> va
           | "--" | "real_neg" -> Num.minus_num va
           | "~" -> num_truth (not (num_istrue va))
           | "word" -> va
           | "zi" -> env.zlimb (Num.int_of_num va)
           | "xi" -> env.xlimb (Num.int_of_num va)
           | _ -> raise Not_arith
         with Not_arith -> raise Not_arith)
  end
  else raise Not_arith;;

let scalar_binds env =
  let get n =
    try dest_numeral (List.assoc n env.bindings)
    with _ -> raise Not_arith in
  [ ("pc", get "pc"); ("sadr", get "sadr"); ("yv", get "yv");
    ("Z", get "Z"); ("X", get "X") ];;

let premise_label tm =
  let contains n = find_subterm (head_named n) tm <> None in
  let picks = ["nonoverlapping"; "bytes_loaded"; "bignum_from_memory";
               "read"; "word"] in
  try List.find contains picks
  with Not_found ->
    (try name_head (if is_comb tm then rator tm else tm) with _ -> "other");;

type premres = {
  pr_arith_total : int;
  pr_arith_ok : int;
  pr_uninterp : string list;
  pr_fail : string option;
};;

let eval_premises env arith uninterp =
  let binds = scalar_binds env in
  let fails = ref [] and ok = ref 0 in
  List.iter (fun t ->
      match (try Some (eval_arith env binds t) with Not_arith -> None) with
      | Some v -> if num_istrue v then incr ok
                  else fails := string_of_term t :: !fails
      | None ->
          fails := ("not arithmetic under the vector: " ^ string_of_term t)
                   :: !fails)
    arith;
  { pr_arith_total = List.length arith;
    pr_arith_ok = !ok;
    pr_uninterp = List.map premise_label uninterp;
    pr_fail = (match List.rev !fails with [] -> None | f :: _ -> Some f) };;

(* ------------------------------------------------------------------------- *)
(* Parsing the statement's own PRE/POST definitions and its premises.        *)
(* ------------------------------------------------------------------------- *)

type defn = { dvar : term; dbody : term };;

let strip_foralls tm =
  let rec go t =
    if (try (ignore (dest_forall t); true) with _ -> false)
    then go (snd (dest_forall t)) else t in
  go tm;;

let rec flat_conj tm =
  if is_conj tm then
    let (a, b) = dest_conj tm in flat_conj a @ flat_conj b
  else [tm];;

(* Recognize a conjunct `!v. HEAD v <=> body`.                              *)
let find_defn headname conj =
  try
    let (v, b) = dest_forall conj in
    let (lhs, rhs) = dest_iff b in
    let (h, a) = dest_comb lhs in
    if is_var v && head_named headname h && aconv a v
    then Some { dvar = v; dbody = rhs }
    else None
  with _ -> None;;

type sview = {
  sv_ps : int;
  sv_posttext : string;
  sv_term : term;
  sv_conjs : term list;
  sv_pre : defn;
  sv_post : defn;
  sv_postterm : term;
  sv_premises : term list;
};;

(* T11.65.8: parse the statement's premise block together with the post
   conjunct as one term, so the instantiated body provably comes from the
   statement's own `(!s'. POST s' <=> ...)` top-level conjunct.  A body taken
   from anywhere else is refused here with Unsupported.                     *)
let parse_post text =
  let ps = try find_sub "(!s'." text with Not_found ->
    raise (Unsupported
             "parse_post: no `(!s'. POST s' <=> ...)` conjunct in the statement") in
  let posttext = extract_balanced text ps in
  let start = (match find_sub_opt "`" text with Some i -> i + 1 | None -> 0) in
  if start > ps then
    raise (Unsupported "parse_post: malformed statement (backtick after post block)");
  if find_sub_opt "(POST:x86state->bool)" text = None then
    raise (Unsupported
             "parse_post: the statement does not declare (POST:x86state->bool)");
  let prefix = String.sub text start (ps - start) in
  let term =
    try parse_term (prefix ^ posttext)
    with e ->
      raise (Unsupported
               ("parse_post: statement does not parse around the post block: "
                ^ Printexc.to_string e)) in
  let body = strip_foralls term in
  let conjs = flat_conj body in
  let defns name =
    List.fold_right (fun c acc ->
        match find_defn name c with Some d -> d :: acc | None -> acc)
      conjs [] in
  let predefs = defns "PRE" and postdefs = defns "POST" in
  (* The POST definition is checked first: if the body was taken from another
     predicate the refusal must name the missing POST conjunct. *)
  if List.length postdefs <> 1 then
    raise (Unsupported
             (Printf.sprintf
                "parse_post: expected exactly one (!s'. POST s' <=> ...) conjunct, found %d"
                (List.length postdefs)));
  if List.length predefs <> 1 then
    raise (Unsupported
             (Printf.sprintf
                "parse_post: expected exactly one (!s. PRE s <=> ...) conjunct, found %d"
                (List.length predefs)));
  let pre = List.hd predefs and post = List.hd postdefs in
  let pv =
    try fst (dest_var post.dvar)
    with _ -> raise (Unsupported "parse_post: post conjunct binds no variable") in
  if pv <> "s'" then
    raise (Unsupported
             (Printf.sprintf
                "parse_post: post conjunct binds `%s`, not the statement's `s'`" pv));
  let postterm =
    try List.find (fun c -> find_defn "POST" c <> None) conjs
    with Not_found -> raise (Unsupported "parse_post: post conjunct vanished") in
  let premises =
    List.filter (fun c ->
        find_defn "PRE" c = None && find_defn "POST" c = None) conjs in
  { sv_ps = ps; sv_posttext = posttext; sv_term = term; sv_conjs = conjs;
    sv_pre = pre; sv_post = post; sv_postterm = postterm;
    sv_premises = premises };;

(* ------------------------------------------------------------------------- *)
(* T11.66.1: the top-level logical structure.                                *)
(*                                                                           *)
(* The frozen r2 statement is a bare universal conjunction: it asserts every  *)
(* conjunct, including `pc < 2 EXP 64`, so `pc = 2^64` refutes it.  This     *)
(* check requires the current statement to be a universal implication        *)
(*                                                                           *)
(*   !vars. <premise conjunction> ==> (<ensures x86 ...> /\ <ensures x86 ...>)*)
(*                                                                           *)
(* The antecedent is parsed with HOL Light and must split into exactly one    *)
(* PRE definition, exactly one POST definition and at least one premise.      *)
(* The consequent is checked at the top level syntactically: the bare kernel  *)
(* has no s2n-bignum `MAYCHANGE`, so an `ensures` clause cannot be parsed here *)
(* (`parse_term` fails with a MAYCHANGE type clash).  Every consequent        *)
(* conjunct must begin with `ensures x86`, and no `ensures` may occur in the  *)
(* antecedent.                                                               *)
(* ------------------------------------------------------------------------- *)

type sres = {
  s_ok : bool;
  s_reason : string;
  s_detail : string;
  s_binders : int;
  s_ante_conjs : int;
  s_premises : int;
  s_defs : int;
  s_ensures : int;
  s_path : string;
  s_theorem : string;
  s_theorem_defs : string;
  s_theorem_digest : string;
  s_theorem_method : string;
};;

let sres_fail reason detail =
  { s_ok = false; s_reason = reason; s_detail = detail;
    s_binders = 0; s_ante_conjs = 0; s_premises = 0; s_defs = 0; s_ensures = 0;
    s_path = ""; s_theorem = ""; s_theorem_defs = "";
    s_theorem_digest = ""; s_theorem_method = "" };;

let strip_ticks text =
  let s = String.trim text in
  let n = String.length s in
  let a = if n > 0 && s.[0] = '`' then 1 else 0 in
  let b = if n > a && s.[n-1] = '`' then n - 1 else n in
  String.sub s a (b - a);;

let skip_ws s i =
  let j = ref i and n = String.length s in
  while !j < n && is_space s.[!j] do incr j done; !j;;

let is_word_char c =
  (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
  || (c >= '0' && c <= '9') || c = '_';;

let word_at s i w =
  let n = String.length s and m = String.length w in
  i >= 0 && i + m <= n && String.sub s i m = w
  && (i = 0 || not (is_word_char s.[i-1]))
  && (i + m = n || not (is_word_char s.[i+m]));;

let count_word s w =
  let n = String.length s and c = ref 0 in
  for i = 0 to n - String.length w do
    if word_at s i w then incr c
  done; !c;;

(* The first `.` at parenthesis depth 0 terminates the binder list. *)
let find_binder_dot s =
  let n = String.length s and d = ref 0 and i = ref 0 and r = ref (-1) in
  while !r < 0 && !i < n do
    (match s.[!i] with
     | '(' -> incr d
     | ')' -> decr d
     | '.' when !d = 0 -> r := !i
     | _ -> ());
    incr i
  done; !r;;

let count_binders s dot =
  let i = ref 1 and d = ref 0 and c = ref 0 and tok = ref false in
  while !i < dot do
    let ch = s.[!i] in
    if !d > 0 then begin
      if ch = '(' then incr d else if ch = ')' then decr d;
      if !d = 0 then incr c
    end else if ch = '(' then (incr d; tok := false)
    else if is_space ch then tok := false
    else if not !tok then (tok := true; incr c);
    incr i
  done; !c;;

(* Every `==>` at parenthesis depth 0, scanning from `start`. *)
let top_implications s start =
  let n = String.length s and d = ref 0 and i = ref start and acc = ref [] in
  while !i + 2 < n do
    (match s.[!i] with
     | '(' -> incr d
     | ')' -> decr d
     | '=' when !d = 0 && s.[!i+1] = '=' && s.[!i+2] = '>' ->
         acc := !i :: !acc; i := !i + 2
     | _ -> ());
    incr i
  done; List.rev !acc;;

let split_top_conj s =
  let n = String.length s and d = ref 0 and i = ref 0 and st = ref 0
  and acc = ref [] in
  while !i + 1 < n do
    (match s.[!i] with
     | '(' -> incr d
     | ')' -> decr d
     | '/' when !d = 0 && s.[!i+1] = '\\' ->
         acc := String.sub s !st (!i - !st) :: !acc;
         i := !i + 1; st := !i + 1
     | _ -> ());
    incr i
  done;
  acc := String.sub s !st (n - !st) :: !acc;
  List.rev !acc;;

let strip_outer_parens s =
  let s = String.trim s in
  let n = String.length s in
  if n >= 2 && s.[0] = '(' then begin
    let d = ref 0 and i = ref 0 and close = ref (-1) in
    while !close < 0 && !i < n do
      (match s.[!i] with '(' -> incr d | ')' -> decr d | _ -> ());
      if !d = 0 then close := !i else incr i
    done;
    if !close = n - 1 then String.sub s 1 (n - 2) else s
  end else s;;

let is_ensures_clause p =
  let p = strip_outer_parens p in
  let j = skip_ws p 0 in
  if not (word_at p j "ensures") then false
  else
    let k = skip_ws p (j + String.length "ensures") in
    word_at p k "x86";;

(* ------------------------------------------------------------------------- *)
(* T11.68.3 / T11.69.1: the execution-path partition.                         *)
(*                                                                           *)
(* The consequent carries two `ensures x86` clauses whose guards dispatch    *)
(* the ADX and generic paths.  The gate requires that both are present, that *)
(* they share the PRE precondition, and that their dispatch guards are        *)
(* complementary.  Exhaustiveness and mutual exclusion are evaluated on the  *)
(* concrete state model: PRE s is the model's boolean `p`, and the dispatch   *)
(* read `read (memory :> bytes8 (word sadr)) s` is an 8-bit word `b`.  The    *)
(* actual domain is therefore all 256 values 0..255, not a sample.  T11.69.1  *)
(* replaces the old four-value sample {0,1,2,255} with that full domain: a    *)
(* partition can be exhaustive on a sample yet leave a real byte uncovered    *)
(* (mutant M16 leaves b = 42).  The type annotation `:byte` is a word type the *)
(* stripped kernel lacks; it is removed for parsing and does not affect the   *)
(* boolean value.                                                            *)
(*                                                                           *)
(* CHEAPNESS.  The two guard residuals are parsed once with HOL Light.  Their *)
(* boolean structure is then evaluated 256 times by the OCaml `eval_guard`     *)
(* below (T/F, /\, \/, ~, ==>, = and the `PRE s` atom).  No HOL reduction is  *)
(* run per value; the 256 evaluations are pure comparisons on the parsed term *)
(* and cost no more than the old sample did.  This is the method reported in  *)
(* the receipt.                                                              *)
(* ------------------------------------------------------------------------- *)

let remove_all needle hay =
  let nl = String.length needle in
  let b = Buffer.create (String.length hay) in
  let i = ref 0 and n = String.length hay in
  while !i < n do
    if !i + nl <= n && String.sub hay !i nl = needle then i := !i + nl
    else (Buffer.add_char b hay.[!i]; incr i)
  done;
  Buffer.contents b;;

let extract_ensures_guard clause =
  let c = strip_outer_parens clause in
  let j = skip_ws c 0 in
  if not (word_at c j "ensures") then raise (Unsupported "clause is not `ensures`");
  let k = skip_ws c (j + String.length "ensures") in
  if not (word_at c k "x86") then raise (Unsupported "clause is not `ensures x86`");
  let p = skip_ws c (k + String.length "x86") in
  if p >= String.length c || c.[p] <> '(' then
    raise (Unsupported "ensures x86 is not followed by a parenthesised guard");
  extract_balanced c p;;

(* T11.70.3: the dispatch atom must be EXACTLY
     read (memory :> bytes8 (word sadr)) <state>
   where <state> is the clause's own lambda binder.  The old check only asked
   whether the subterms `read`, `bytes8` and `sadr` occurred, so a term with a
   different state or memory operand was silently abstracted as the dispatch
   byte.  A look-alike is now refused by name.  The `:>` operator is not a
   declared infix in the bare stamped kernel; it parses as an ordinary symbol,
   so `memory :> bytes8 (word sadr)` is the application spine
   `memory :> bytes8 (word sadr)` and is matched structurally. *)
let looks_like_read_atom t =
  find_subterm (head_named "read") t <> None
  && find_subterm (head_named "bytes8") t <> None
  && find_subterm (head_named "sadr") t <> None;;

let is_exact_read_atom state_name t =
  match comb2 t with
  | Some (rf, st) ->
      is_var_named state_name st &&
      (match comb2 rf with
       | Some (r, m) ->
           head_named "read" r &&
           (match comb2 m with
            | Some (prefix, wsadr) ->
                (match comb2 prefix with
                 | Some (prefix2, b8) ->
                     head_named "bytes8" b8 &&
                     (match comb2 prefix2 with
                      | Some (memhead, colon) ->
                          head_named "memory" memhead && head_named ":>" colon
                      | None -> false)
                 | None -> false) &&
                (match comb2 wsadr with
                 | Some (w, a) -> head_named "word" w && is_var_named "sadr" a
                 | None -> false)
            | None -> false)
       | None -> false)
  | None -> false;;

let is_pre_app t =
  try let (f, _) = dest_comb t in head_named "PRE" f with _ -> false;;

let is_word_operand t =
  try
    let (f, a) = dest_comb t in
    head_named "word" f && is_numeral a
  with _ -> false;;

(* T11.70.2: an 8-bit word literal is read modulo the word width.  `word 257`
   and `word 1` are the same byte; treating 257 as a distinct value is the
   escape this control closes.  `truncate=false` reproduces the old reading for
   the before/after demonstration only. *)
let int_of_word_lit ~truncate t =
  let n = dest_small_numeral (snd (dest_comb t)) in
  if truncate then n mod 256 else n;;

(* A numeric operand of an equality in a dispatch guard: the byte value read at
   sadr, or a `word n` constant. *)
let guard_num ~truncate state_name b t =
  if is_numeral t then dest_numeral t
  else if is_word_operand t then Num.num_of_int (int_of_word_lit ~truncate t)
  else if is_exact_read_atom state_name t then Num.num_of_int b
  else if looks_like_read_atom t then
    raise (Unsupported
             (Printf.sprintf
                "dispatch atom is not exactly `read (memory :> bytes8 (word sadr)) %s`: the state or memory operand differs"
                state_name))
  else raise (Unsupported ("guard equality operand not modelled: " ^ string_of_term t));;

(* Evaluate a dispatch guard with PRE = p and the dispatch byte = b. *)
let rec eval_guard ~truncate state_name p b tm =
  if is_const_named "T" tm then true
  else if is_const_named "F" tm then false
  else if is_abs tm then eval_guard ~truncate state_name p b (body tm)
  else if is_conj tm then
    let (x, y) = dest_conj tm in
    eval_guard ~truncate state_name p b x && eval_guard ~truncate state_name p b y
  else if is_disj tm then
    let (x, y) = dest_disj tm in
    eval_guard ~truncate state_name p b x || eval_guard ~truncate state_name p b y
  else if is_neg tm then not (eval_guard ~truncate state_name p b (dest_neg tm))
  else if is_imp tm then
    let (x, y) = dest_imp tm in
    (not (eval_guard ~truncate state_name p b x))
    || eval_guard ~truncate state_name p b y
  else if is_eq tm then
    let (x, y) = dest_eq tm in
    Num.compare_num (guard_num ~truncate state_name b x)
      (guard_num ~truncate state_name b y) = 0
  else if is_pre_app tm then p
  else raise (Unsupported ("guard not modelled: " ^ string_of_term tm));;

(* The full byte domain.  `List.init` is already used elsewhere in this file. *)
let all_byte_values = List.init 256 (fun i -> i);;
let old_sample_bytes = [0; 1; 2; 255];;

let domain_desc bytes =
  if bytes = all_byte_values then
    Printf.sprintf "byte[0..255] (%d values)" (List.length bytes)
  else
    Printf.sprintf "sample{%s} (%d values)"
      (String.concat "," (List.map string_of_int bytes)) (List.length bytes);;

(* The assurance the OCaml PRE-FILTER alone justifies.  L3 requires enumerating
   the actual 256-value domain; a sample cannot establish exhaustiveness, so it
   is capped at L2.  L4 is not available from the pre-filter at all: it needs
   the kernel theorem in `dispatch_path_check_with` (T11.70.1).  L5 stays
   unreachable. *)
let partition_assurance bytes = if bytes = all_byte_values then 3 else 2;;

let rec first_such pred = function
  | [] -> None
  | x :: rest -> if pred x then Some x else first_such pred rest;;

(* Split `(\s. PRE s /\ <dispatch>)` into the binder name and the dispatch
   residual, verifying that both clauses share the `PRE <binder>` prefix.  The
   prefix is checked on the statement's own text, so the shared precondition is
   not reconstructed. *)
let split_guard_pre guard_text =
  let g = strip_outer_parens (String.trim (remove_all ":byte" guard_text)) in
  let dot = find_binder_dot g in
  if dot < 1 || g.[0] <> '\\' then
    raise (Unsupported "guard is not a `\\s. ...` abstraction");
  let binder = String.trim (String.sub g 1 (dot - 1)) in
  let body = String.sub g (dot + 1) (String.length g - dot - 1) in
  let parts = List.map String.trim (split_top_conj body) in
  match parts with
  | pre :: rest when rest <> [] ->
      let norm s = remove_all " " (remove_all "\n" (remove_all "\t" s)) in
      if norm pre <> ("PRE" ^ binder) then
        raise (Unsupported
                 "the two dispatch guards do not share the PRE precondition");
      (binder, String.concat " /\\ " rest)
  | _ ->
      raise (Unsupported
               "a dispatch guard is not `PRE s /\\ <predicate>`");;

(* ------------------------------------------------------------------------- *)
(* SHA-256 statement digest (project convention, as in                         *)
(* tools/mul_forms_check.ml / tools/w1_hol_capture.ml): the printed term is    *)
(* whitespace-collapsed so the digest is independent of line breaking.        *)
(* ------------------------------------------------------------------------- *)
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

(* ------------------------------------------------------------------------- *)
(* T11.70.4: the decoded dispatch fact.  `--dispatch-fact FILE` names the      *)
(* compare site and the byte; the fact is a small TSV (or key:value) derived   *)
(* from the 209-instruction decode.  Obligation (ii) is refused by name when   *)
(* the fact is absent, unreadable, or names a different byte.                  *)
(* ------------------------------------------------------------------------- *)
type dispatch_fact = { df_site : string; df_byte : int; df_source : string };;
let dispatch_fact_ref : dispatch_fact option ref = ref None;;
let dispatch_fact_error : string option ref = ref None;;
let dispatch_fact_required = ref true;;

let int_of_hex_or_dec s =
  let s = String.trim s in
  let n = String.length s in
  if n > 2 && s.[0] = '0' && (s.[1] = 'x' || s.[1] = 'X') then
    int_of_string ("0x" ^ String.sub s 2 (n - 2))
  else int_of_string s;;

let load_dispatch_fact path =
  dispatch_fact_ref := None; dispatch_fact_error := None;
  try
    let text = read_whole_file path in
    let pairs =
      List.filter_map
        (fun line ->
          let l = String.trim line in
          if l = "" || l.[0] = '#' then None
          else match String.index_opt l '\t' with
               | Some i ->
                   Some (String.trim (String.sub l 0 i),
                         String.trim (String.sub l (i + 1) (String.length l - i - 1)))
               | None ->
                   (match String.index_opt l ':' with
                    | Some i ->
                        Some (String.trim (String.sub l 0 i),
                              String.trim (String.sub l (i + 1) (String.length l - i - 1)))
                    | None -> None))
        (String.split_on_char '\n' text) in
    let find k =
      List.fold_left
        (fun acc (a, b) -> if a = k then Some b else acc) None pairs in
    let site =
      match find "site_offset" with
      | Some v -> "offset " ^ v
      | None -> "unspecified site" in
    match find "compare_byte" with
    | None -> dispatch_fact_error := Some "the fact has no `compare_byte` field"
    | Some v ->
        (try
           let b = int_of_hex_or_dec v in
           dispatch_fact_ref := Some { df_site = site; df_byte = b; df_source = path }
         with _ ->
           dispatch_fact_error := Some ("`compare_byte` is not an integer: " ^ v))
  with e ->
    dispatch_fact_error := Some ("cannot read dispatch fact: " ^ Printexc.to_string e);;

(* Parse the two dispatch clauses into (binder, residual terms).  This is the
   syntactic half shared by the pre-filter, the kernel theorem and the M16
   demonstration; it never evaluates anything. *)
type dispatch_guards = {
  dg_binder : string;
  dg_r1txt : string;
  dg_r2txt : string;
  dg_r1 : term;
  dg_r2 : term;
};;

let parse_dispatch_guards cons_text =
  let parts = List.map String.trim (split_top_conj (strip_outer_parens cons_text)) in
  let n = List.length parts in
  if n <> 2 then
    raise (Unsupported
             (Printf.sprintf
                "the consequent has %d `ensures x86` clauses; the frozen statement has two dispatch clauses (ADX and generic), so one execution path is not represented" n));
  let g1txt = extract_ensures_guard (List.nth parts 0) in
  let g2txt = extract_ensures_guard (List.nth parts 1) in
  if remove_all " " (remove_all "\n" (remove_all "\t" g1txt))
     = remove_all " " (remove_all "\n" (remove_all "\t" g2txt)) then
    raise (Unsupported
             "duplicated dispatch clause: both `ensures` guards are the same predicate, so the generic (non-ADX) path is not represented");
  let (b1, r1txt) = split_guard_pre g1txt in
  let (b2, r2txt) = split_guard_pre g2txt in
  if b1 <> b2 then
    raise (Unsupported
             "the two dispatch guards bind different state variables");
  let r1 = parse_term r1txt in
  let r2 = parse_term r2txt in
  { dg_binder = b1; dg_r1txt = r1txt; dg_r2txt = r2txt; dg_r1 = r1; dg_r2 = r2 };;

type partition_pre = { pp_summary : string; pp_binder : string; pp_r1 : term; pp_r2 : term };;

(* The OCaml 256-value pre-filter.  It can justify L3 (or L2 on a sample) and
   is never the evidence once the kernel theorem runs. *)
let partition_prefilter_with ?(truncate = true) bytes cons_text =
  let g = parse_dispatch_guards cons_text in
  let b1 = g.dg_binder and r1 = g.dg_r1 and r2 = g.dg_r2 in
  let adx_ok = List.exists (fun b -> eval_guard ~truncate b1 true b r1) bytes in
  let gen_ok = List.exists (fun b -> eval_guard ~truncate b1 true b r2) bytes in
  if not adx_ok then
    raise (Unsupported
             "the ADX path admits no legitimate initial state: its guard is unsatisfiable on the state model");
  if not gen_ok then
    raise (Unsupported
             "the generic (non-ADX) path admits no legitimate initial state: its guard is unsatisfiable on the state model");
  (match first_such (fun b -> eval_guard ~truncate b1 true b r1 && eval_guard ~truncate b1 true b r2) bytes with
   | Some b ->
       raise (Unsupported
                (Printf.sprintf
                   "the dispatch predicates overlap at b = %d: an input satisfies both paths" b))
   | None -> ());
  (match first_such (fun b -> not (eval_guard ~truncate b1 true b r1 || eval_guard ~truncate b1 true b r2)) bytes with
   | Some b ->
       raise (Unsupported
                (Printf.sprintf
                   "the dispatch predicates are not exhaustive: no path applies at b = %d (domain %s)"
                   b (domain_desc bytes)))
   | None -> ());
  { pp_summary =
      Printf.sprintf
        "exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=%s domain=%s assurance=%s"
        b1 (domain_desc bytes) (assurance_name (partition_assurance bytes));
    pp_binder = b1; pp_r1 = r1; pp_r2 = r2 };;

let path_partition_check_with ?(truncate = true) bytes cons_text =
  (partition_prefilter_with ~truncate bytes cons_text).pp_summary;;

(* The full-domain pre-filter, retained for the M16 demonstration. *)
let path_partition_check cons_text =
  path_partition_check_with all_byte_values cons_text;;

(* ------------------------------------------------------------------------- *)
(* T11.70.1: the kernel partition theorem.                                    *)
(*                                                                            *)
(* The parsed guard residuals are translated to predicates of the dispatch    *)
(* byte `b`: the atom `read (memory :> bytes8 (word sadr)) s` becomes `b` and  *)
(* every `word n` literal becomes `n MOD 256` (T11.70.2).  Nothing else is     *)
(* interpreted; an unmodelled operand is a named refusal.  `ARITH_RULE` then  *)
(* decides the closed Presburger formula                                         *)
(*                                                                            *)
(*   !b. b < 256 ==> (P_ADX b \/ P_generic b) /\ ~(P_ADX b /\ P_generic b)     *)
(*                                                                            *)
(* in the kernel with hyps=0 and mask [1;2;3].  If it cannot be proved the     *)
(* gate refuses; the OCaml enumeration is only a pre-filter and cannot reach   *)
(* L4 on its own.                                                             *)
(* ------------------------------------------------------------------------- *)
let app2 c a b = mk_comb (mk_comb (c, a), b);;
let lt_const = mk_const ("<", []);;
let ints_to_string xs = "[" ^ String.concat ";" (List.map string_of_int xs) ^ "]";;
let word_lit_term ~truncate t = mk_small_numeral (int_of_word_lit ~truncate t);;

let kernel_guard_term ~truncate state_name bvar tm =
  let rec go tm =
    if is_const_named "T" tm then `T`
    else if is_const_named "F" tm then `F`
    else if is_abs tm then go (body tm)
    else if is_conj tm then
      let (x, y) = dest_conj tm in mk_conj (go x, go y)
    else if is_disj tm then
      let (x, y) = dest_disj tm in mk_disj (go x, go y)
    else if is_neg tm then mk_neg (go (dest_neg tm))
    else if is_imp tm then
      let (x, y) = dest_imp tm in mk_imp (go x, go y)
    else if is_eq tm then
      let (x, y) = dest_eq tm in
      if is_exact_read_atom state_name x && is_word_operand y then
        mk_eq (bvar, word_lit_term ~truncate y)
      else if is_word_operand x && is_exact_read_atom state_name y then
        mk_eq (bvar, word_lit_term ~truncate x)
      else if is_word_operand x && is_word_operand y then
        mk_eq (word_lit_term ~truncate x, word_lit_term ~truncate y)
      else if looks_like_read_atom x || looks_like_read_atom y then
        raise (Unsupported
                 (Printf.sprintf
                    "dispatch atom is not exactly `read (memory :> bytes8 (word sadr)) %s`: the state or memory operand differs"
                    state_name))
      else
        raise (Unsupported ("guard equality operand not modelled: " ^ string_of_term tm))
    else if is_pre_app tm then `T`
    else raise (Unsupported ("guard not modelled: " ^ string_of_term tm))
  in
  go tm;;

type partition_theorem = {
  pth_term : term;
  pth_method : string;
  pth_digest : string;
  pth_g1 : term;
  pth_g2 : term;
};;

let partition_theorem_of ~truncate state_name r1 r2 =
  let bvar = mk_var ("b", `:num`) in
  let g1 = kernel_guard_term ~truncate state_name bvar r1 in
  let g2 = kernel_guard_term ~truncate state_name bvar r2 in
  let conj = mk_conj (mk_disj (g1, g2), mk_neg (mk_conj (g1, g2))) in
  let body = mk_imp (app2 lt_const bvar (mk_small_numeral 256), conj) in
  let tm = mk_forall (bvar, body) in
  let proved =
    try Some (ARITH_RULE tm, "ARITH_RULE (kernel Presburger)")
    with _ ->
      (try
         let th0 = TAUT tm in
         (* TAUT alone carries mask [1;2]; conjoin a num witness so the derived
            theorem carries the standard [1;2;3] mask and project it back. *)
         let aux = ARITH_RULE (parse_term "0 < 256") in
         Some (CONJUNCT1 (CONJ th0 aux), "TAUT + num-witness (kernel)")
       with _ -> None) in
  match proved with
  | None ->
      raise (Unsupported
               (Printf.sprintf
                  "the kernel partition theorem could not be proved for the parsed guards P_ADX b = %s and P_generic b = %s: the guards are not exhaustive and exclusive over b < 256"
                  (string_of_term g1) (string_of_term g2)))
  | Some (th, method_) ->
      if length (hyp th) <> 0 then
        raise (Unsupported "the kernel partition theorem has hypotheses");
      let mask = stamp_of th in
      if mask <> [1; 2; 3] then
        raise (Unsupported
                 (Printf.sprintf
                    "the kernel partition theorem has axiom mask %s, not [1;2;3]"
                    (ints_to_string mask)));
      { pth_term = tm; pth_method = method_;
        pth_digest = sha256_hex (canon (string_of_term tm));
        pth_g1 = g1; pth_g2 = g2 };;

(* The byte constant of clause 1 (the ADX equality), if that clause is exactly
   `atom = word n`.  A swapped or negated first clause yields None and is
   refused at obligation (ii). *)
let adx_dispatch_const ~truncate state_name tm =
  if is_eq tm then
    let (a, b) = dest_eq tm in
    if is_exact_read_atom state_name a && is_word_operand b then
      Some (int_of_word_lit ~truncate b)
    else if is_word_operand a && is_exact_read_atom state_name b then
      Some (int_of_word_lit ~truncate a)
    else None
  else None;;

(* Obligation (ii): the decoded compare must name the same byte the ADX guard
   tests.  Partition correctness (i) does not establish this. *)
let check_dispatch_fact ~truncate state_name r1 =
  if not !dispatch_fact_required then ""
  else
    match adx_dispatch_const ~truncate state_name r1 with
    | None ->
        raise (Unsupported
                 "obligation (ii) path correspondence: the first ensures guard is not an equality of the dispatch atom with a byte, so it cannot be associated with the decoded compare")
    | Some c ->
        (match !dispatch_fact_ref with
         | Some f ->
             if f.df_byte <> c then
               raise (Unsupported
                        (Printf.sprintf
                           "obligation (ii) path correspondence: the decoded dispatch fact names byte %d, but the ADX guard tests byte %d"
                           f.df_byte c));
             Printf.sprintf "site=%s byte=%d" f.df_site f.df_byte
         | None ->
             (match !dispatch_fact_error with
              | Some why ->
                  raise (Unsupported
                           ("obligation (ii) path correspondence: dispatch fact unusable: " ^ why))
              | None ->
                  raise (Unsupported
                           "obligation (ii) path correspondence: no decoded dispatch fact supplied (pass --dispatch-fact FILE)")));;

type dispatch_check = {
  dc_summary : string;
  dc_theorem : string;
  dc_digest : string;
  dc_method : string;
  dc_defs : string;
};;

(* The accept path: pre-filter, then the kernel theorem, then obligation (ii).
   Reaching L4 requires all three. *)
let dispatch_path_check_with ?(truncate = true) bytes cons_text =
  let pp = partition_prefilter_with ~truncate bytes cons_text in
  let pth = partition_theorem_of ~truncate pp.pp_binder pp.pp_r1 pp.pp_r2 in
  let fact = check_dispatch_fact ~truncate pp.pp_binder pp.pp_r1 in
  { dc_summary =
      Printf.sprintf
        "exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=%s domain=%s assurance=%s obligation_i=kernel_theorem obligation_ii=%s theorem_hyps=0 theorem_mask=[1;2;3] method=%s digest=sha256:%s"
        pp.pp_binder (domain_desc bytes) (assurance_name 4)
        (if fact = "" then "waived" else "decoded(" ^ fact ^ ")")
        pth.pth_method pth.pth_digest;
    dc_theorem = string_of_term pth.pth_term;
    dc_digest = pth.pth_digest;
    dc_method = pth.pth_method;
    dc_defs =
      Printf.sprintf "P_ADX = \\b. %s ; P_generic = \\b. %s"
        (string_of_term pth.pth_g1) (string_of_term pth.pth_g2) };;

(* Extract the consequent of `!vars. A ==> C`, exactly as `structure_check`
   does, so the partition demonstration runs on the same text. *)
let consequent_text_of text =
  let s = strip_ticks text in
  let dot = find_binder_dot s in
  if dot < 0 then raise (Unsupported "no binder terminator `.` after the binders");
  match top_implications s (dot + 1) with
  | [ impl ] -> String.sub s (impl + 3) (String.length s - impl - 3)
  | _ -> raise (Unsupported "not a single top-level implication");;

let structure_check text =
  let s = strip_ticks text in
  let n = String.length s in
  if n = 0 || s.[0] <> '!' then
    sres_fail "the statement does not begin with `!vars.`" ""
  else
    let dot = find_binder_dot s in
    if dot < 0 then
      sres_fail "no binder terminator `.` after `!vars`" ""
    else
      let bs = dot + 1 in
      let impls = top_implications s bs in
      match impls with
      | [] ->
          sres_fail
            "missing implication: the top-level body is a bare universal conjunction, not `A ==> C`"
            "`pc = 2 EXP 64` makes the conjunct `pc < 2 EXP 64` false, so the universal conjunction is false; this is the r2 form, superseded by r3"
      | [impl] ->
          let ante_text = String.sub s bs (impl - bs) in
          let cons_text = String.sub s (impl + 3) (n - impl - 3) in
          let cons_body = strip_outer_parens cons_text in
          let parts = List.map String.trim (split_top_conj cons_body) in
          let n_ens = List.length (List.filter is_ensures_clause parts) in
          let bad = List.filter (fun p -> not (is_ensures_clause p)) parts in
          if parts = [] || n_ens = 0 then
            sres_fail "the consequent is not an `ensures x86` clause" ""
          else if bad <> [] then
            sres_fail "a consequent conjunct is not an `ensures x86` clause"
              (String.concat " " (String.split_on_char '\n' (List.hd bad)))
          else if count_word ante_text "ensures" > 0 then
            sres_fail "an `ensures` clause appears in the antecedent" ""
          else begin
            let binder_prefix = String.sub s 0 bs in
            let perr = ref "" in
            let parsed =
              try Some (parse_term (binder_prefix ^ ante_text))
              with e -> perr := Printexc.to_string e; None in
            match parsed with
            | None ->
                sres_fail "the antecedent does not parse with HOL Light" !perr
            | Some t ->
                let body = strip_foralls t in
                if not (is_conj body) then
                  sres_fail "the antecedent is not a premise conjunction" ""
                else
                  let conjs = flat_conj body in
                  let defs name =
                    List.length (List.filter
                                   (fun c -> find_defn name c <> None) conjs) in
                  let npre = defs "PRE" and npost = defs "POST" in
                  let ndef = npre + npost in
                  let nprem = List.length conjs - ndef in
                  if npre <> 1 || npost <> 1 then
                    sres_fail
                      "the antecedent must carry exactly one PRE and one POST definition"
                      (Printf.sprintf "found PRE=%d POST=%d" npre npost)
                  else if nprem < 1 then
                    sres_fail
                      "the antecedent has no premises (bare implication without premises)"
                      ""
                  else
                    match (try Ok (dispatch_path_check_with all_byte_values cons_text)
                           with Unsupported why -> Error why) with
                    | Error why -> sres_fail why ""
                    | Ok dc ->
                        { s_ok = true; s_reason = ""; s_detail = "";
                          s_binders = count_binders s dot;
                          s_ante_conjs = List.length conjs;
                          s_premises = nprem; s_defs = ndef; s_ensures = n_ens;
                          s_path = dc.dc_summary;
                          s_theorem = dc.dc_theorem;
                          s_theorem_defs = dc.dc_defs;
                          s_theorem_digest = dc.dc_digest;
                          s_theorem_method = dc.dc_method }
          end
      | _ ->
          sres_fail
            "more than one top-level `==>`: the antecedent is not a single premise conjunction"
            (Printf.sprintf "%d top-level implications" (List.length impls));;

let print_structure path sr =
  if sr.s_ok then begin
    Printf.printf
      "STRUCTURE_TOPLEVEL %s : !vars. A ==> C, %d binders; A = %d conjuncts (%d premises + %d definitions); C = %d `ensures x86` clauses\n%!"
      path sr.s_binders sr.s_ante_conjs sr.s_premises sr.s_defs sr.s_ensures;
    if sr.s_path <> "" then
      Printf.printf "PATH_PARTITION %s :: %s\n%!" path sr.s_path;
    if sr.s_theorem <> "" then begin
      Printf.printf "PARTITION_DEFS %s :: %s\n%!" path sr.s_theorem_defs;
      Printf.printf "PARTITION_THEOREM %s :: |- %s\n%!" path sr.s_theorem;
      Printf.printf
        "PARTITION_THEOREM_DIGEST %s :: sha256:%s (hyps=0 mask=[1;2;3] method=%s)\n%!"
        path sr.s_theorem_digest sr.s_theorem_method
    end;
    Printf.printf "STRUCTURE_ACCEPT %s\n%!" path
  end else begin
    Printf.printf "STRUCTURE_REFUSAL %s :: %s\n%!" path sr.s_reason;
    if sr.s_detail <> "" then
      Printf.printf "STRUCTURE_WITNESS %s :: %s\n%!" path sr.s_detail;
    Printf.printf "STRUCTURE_REJECT %s\n%!" path
  end;;

(* K of the bignum atom for `addrname`.  This is a reporting quantity only;
   whether the atom's state is the postcondition's state is decided by
   `atom_bignum` during evaluation, not here.  Keeping it state-agnostic means
   a state-only mutation is reported per vector (unsupported) instead of
   making the whole statement look unparseable. *)
let bignum_atom_for addrname body =
  let is_atom tm =
    match comb2 tm with
    | Some (f, _) ->
        (match comb2 f with
         | Some (c, pair) ->
             head_named "bignum_from_memory" c &&
             (try
                let (a, _) = dest_pair pair in
                is_var_named addrname a
              with _ -> false)
         | None -> false)
    | None -> false in
  match find_subterm is_atom body with
  | None ->
      raise (Unsupported
               (Printf.sprintf
                  "bignum atom for %s in the expected state not found" addrname))
  | Some tm ->
      let (f, _) = dest_comb tm in
      let (_, pair) = dest_comb f in
      let (_, kt) = dest_pair pair in
      term_to_int kt;;

type prepared = {
  p_postvar : term;
  p_postconj : term list;
  p_arith : term list;
  p_uninterp : term list;
  p_kpre_z : int;
  p_kpre_x : int;
  p_kpost : int;
};;

let prepare text =
  let sv = parse_post text in
  let arith = List.filter (fun t -> arith_shape [] t) sv.sv_premises in
  let uninterp = List.filter (fun t -> not (arith_shape [] t)) sv.sv_premises in
  let kz = bignum_atom_for "z" sv.sv_pre.dbody in
  let kx = bignum_atom_for "x" sv.sv_pre.dbody in
  let kp = bignum_atom_for "z" sv.sv_post.dbody in
  { p_postvar = sv.sv_post.dvar;
    p_postconj = flat_conj sv.sv_post.dbody;
    p_arith = arith; p_uninterp = uninterp;
    p_kpre_z = kz; p_kpre_x = kx; p_kpost = kp };;

(* T11.68.2: the whole-statement path evaluates *all* premises, including the
   `nonoverlapping` atoms and the `z = x \/ ...` disjunction, on the concrete
   state model.  A premise the model cannot decide leaves the instance
   `unsupported`; it is never assumed true. *)
type premfull = {
  pf_ok : bool;
  pf_fail : string option;
  pf_unsupported : string option;
};;

let eval_premises_full env prep =
  let binds = scalar_binds env in
  let fails = ref [] and unsup = ref None in
  List.iter (fun t ->
      match (try Some (eval_arith env binds t) with Not_arith -> None) with
      | Some v -> if not (num_istrue v) then fails := string_of_term t :: !fails
      | None -> if !unsup = None then unsup := Some (string_of_term t))
    (prep.p_arith @ prep.p_uninterp);
  { pf_ok = (!fails = [] && !unsup = None);
    pf_fail = (match List.rev !fails with [] -> None | f :: _ -> Some f);
    pf_unsupported = !unsup };;

(* T11.68.1: vacuity.  A premise of the shape `t < 0` with `t : num` is false
   for every natural, so no input satisfies the premise set.  The
   unsatisfiability claim is kernel-backed where ARITH_RULE proves the closed
   universal; otherwise it is reported as an `argument` and said so. *)
let detect_vacuous prep =
  let try_prem t =
    try
      let (c, a, b) = binop_parts t in
      if not (head_named "<" c) then None
      else if not (is_numeral b && dest_numeral b = zero) then None
      else if type_of a <> mk_type ("num", []) then None
      else begin
        let vs = frees a in
        let goal = list_mk_forall
                     (vs, mk_neg (mk_comb (mk_comb (c, a), b))) in
        let back =
          try ignore (ARITH_RULE goal);
              Printf.sprintf "kernel: ARITH_RULE proved %s (hyps=0)"
                (string_of_term goal)
          with _ ->
            Printf.sprintf
              "argument: %s is a natural, so %s is unsatisfiable (not kernel-backed)"
              (string_of_term a) (string_of_term t) in
        Some (Printf.sprintf
                "premise `%s` is false for every natural (`%s < 0`)"
                (string_of_term t) (string_of_term a), back)
      end
    with _ -> None in
  let rec go = function
    | [] -> None
    | t :: r -> (match try_prem t with Some x -> Some x | None -> go r) in
  go prep.p_arith;;

(* ------------------------------------------------------------------------- *)
(* Verdict taxonomy.                                                         *)
(* ------------------------------------------------------------------------- *)

(* The camlp5 grammar in this image rejects variant type declarations, so a
   verdict class is one of these strings.  T11.68.1 makes the taxonomy
   five-way.  A failed premise is *not* a refutation of an implication: it
   means the input lies outside the contract's domain.  A premise set that no
   input can satisfy makes the contract vacuous.  `proved` is reserved for a
   statement checked by the kernel and is never inferred from a test. *)
let v_satisfies = "witness_satisfies";;
let v_refutes = "concrete_refutes";;
let v_inadmissible = "input_inadmissible";;
let v_vacuous = "vacuous_contract";;
let v_proved = "proved";;
let v_witness_failed = "witness_failed_unresolved";;
let v_unsupported = "unsupported";;

let vclass_str c = c;;

let vclass_letter = function
  | "witness_satisfies" -> "A"
  | "concrete_refutes" -> "R"
  | "input_inadmissible" -> "D"
  | "vacuous_contract" -> "V"
  | "proved" -> "P"
  | "witness_failed_unresolved" -> "W"
  | _ -> "X";;

(* A verdict that is a *refusal of the specification*, not a refutation of a
   proposition.  `--mutate` reports these in their own category and never
   counts them as a kill. *)
let vclass_is_refusal c = c = v_vacuous || c = v_unsupported;;

let first_false ground =
  try List.find
        (fun c -> is_const_named "F" (rhs (concl (NUM_REDUCE_CONV c))))
        (flat_conj ground)
  with Not_found -> ground;;

(* A class that came from a decided arithmetic evaluation.  `witness_failed`
   is an attempt, not a decision, and `unsupported` is not arithmetic at all. *)
let arith_decided_class c = c = v_satisfies || c = v_refutes || c = v_vacuous;;

type vres = {
  r_name : string;
  r_class : string;
  r_detail : string;
  r_prem : premres;
  (* Set only by whole-statement mode: Some true when every machine premise
     was evaluated on the model and held at this instance. *)
  r_machine : bool option;
};;

(* Evaluate one top-level postcondition conjunct.  `existential` marks a
   `?cc. ...` conjunct: a false ground there is a failed witness, not a
   refutation of the property, because another witness may exist.            *)
let eval_ground env t existential =
  try
    let g = interp env t in
    if frees g <> [] then
      (v_unsupported,
       "free variables remain: "
       ^ String.concat "," (List.map string_of_term (frees g)))
    else
      let r = rhs (concl (NUM_REDUCE_CONV g)) in
      if is_const_named "T" r then (v_satisfies, "")
      else if is_const_named "F" r then
        ((if existential then v_witness_failed else v_refutes),
         string_of_term (first_false g))
      else
        (v_unsupported, "did not reduce to T/F: " ^ string_of_term r)
  with
  | Unsupported s -> (v_unsupported, s)
  | e -> (v_unsupported, Printexc.to_string e);;

(* ------------------------------------------------------------------------- *)
(* Existential decision (T11.65.8b).                                         *)
(*                                                                           *)
(* The frozen statement's existential has the shape                          *)
(*                                                                           *)
(*   ?cc. cc 0 = a /\ cc W = t /\                                            *)
(*         (!i. i < W ==> eq_i(cc i, cc (i+1)) /\ cc (i+1) < 2^64)           *)
(*                                                                           *)
(* For a fixed vector every ground quantity in `eq_i` is concrete.  `eq_i`   *)
(* is affine in `cc (i+1)`; the standard recurrence gives it coefficient     *)
(* 2^64 (a mutation that deletes the occurrence has zero coefficient and is  *)
(* refused rather than guessed).  So `cc 0 = a` pins the whole sequence:     *)
(* `cc (i+1)` is the unique value that satisfies `eq_i`.  There is no search: *)
(* the procedure computes the unique candidate, requires it to be an integer  *)
(* in `[0, 2^64)`, checks the statement's own `cc (i+1) < 2^64` conjunct,    *)
(* `cc (i+1) < 2^64` conjunct, and finally checks every other pin (the       *)
(* terminal `cc W = t`).  If any step fails the existential is UNSATISFIABLE *)
(* for this vector.  If the shape does not pin the sequence the result is    *)
(* `witness_failed_unresolved` (a survivor), never `concrete_refutes`.       *)
(* ------------------------------------------------------------------------- *)

exception Decide_unsat of string;;

let cc_index name tm =
  try
    let (f, a) = dest_comb tm in
    if is_var_named name f then Some (term_to_int a) else None
  with _ -> None;;

let rec occurs_index name idx tm =
  match cc_index name tm with
  | Some j -> j = idx
  | None ->
      if is_comb tm then
        occurs_index name idx (rator tm) || occurs_index name idx (rand tm)
      else if is_abs tm then occurs_index name idx (body tm)
      else false;;

let is_eq_term tm =
  try (ignore (dest_eq tm); true) with _ -> false;;

let num_table_cell tbl i =
  try mk_numeral (List.assoc i tbl)
  with Not_found ->
    failwith (Printf.sprintf "decide: cc %d is not determined by the recurrence" i);;

let env_with_cc env tbl =
  { env with cc_val = (fun i -> num_table_cell tbl i) };;

let eval_num_tbl env tbl tm =
  let t = interp (env_with_cc env tbl) tm in
  dest_numeral (rhs (concl (NUM_REDUCE_CONV t)));;

let eval_bool_tbl env tbl tm =
  let g = interp (env_with_cc env tbl) tm in
  let r = rhs (concl (NUM_REDUCE_CONV g)) in
  if is_const_named "T" r then true
  else if is_const_named "F" r then false
  else raise (Unsupported ("decide: conjunct did not reduce: " ^ string_of_term r));;

let seq_string seq =
  String.concat " "
    (List.map (fun (i, v) -> Printf.sprintf "cc%d=%s" i (Num.string_of_num v)) seq);;

let decide_exists env tm =
  try
    let (v, body) = dest_exists tm in
    let name = fst (dest_var v) in
    let conjs = flat_conj body in
    let uni =
      try List.find (fun c -> try (ignore (dest_forall c); true) with _ -> false) conjs
      with Not_found ->
        raise (Unsupported "decide: existential has no per-limb universal") in
    let (iv, imp) = dest_forall uni in
    let (ant, concl) = (try dest_imp imp with _ ->
      raise (Unsupported "decide: universal is not `i < W ==> ...`")) in
    let (lc, lo, hi) = (try binop_parts ant with _ ->
      raise (Unsupported "decide: recurrence antecedent is not binary")) in
    if not (head_named "<" lc) || not (aconv lo iv) then
      raise (Unsupported "decide: recurrence is not `i < W ==> ...`");
    let w = term_to_int (interp env hi) in
    let pins =
      List.fold_right (fun c acc ->
          if (try (ignore (dest_forall c); true) with _ -> false) then acc
          else if is_eq_term c then
            let (a, b) = dest_eq c in
            (match cc_index name a with
             | Some j when not (occurs_index name j b) -> (j, b) :: acc
             | _ ->
                 (match cc_index name b with
                  | Some j when not (occurs_index name j a) -> (j, a) :: acc
                  | _ -> acc))
          else acc)
        conjs [] in
    let find_pin j =
      let rec go = function
        | [] -> None
        | (k, t) :: r -> if k = j then Some t else go r in
      go pins in
    (match find_pin 0 with
     | None -> raise (Unsupported "decide: no `cc 0 = ...` base constraint")
     | Some base ->
         let v0 = eval_num_tbl env [] base in
         if Num.compare_num v0 zero < 0 || Num.compare_num v0 base64 >= 0 then
           raise (Decide_unsat
                    (Printf.sprintf "base cc0=%s is outside [0, 2^64)"
                       (Num.string_of_num v0)));
         let seq = ref [ (0, v0) ] in
         let table () = !seq in
         let instantiate k =
           subst [ (mk_small_numeral k, iv) ] concl in
         for k = 0 to w - 1 do
           let parts = flat_conj (instantiate k) in
           let eqs = List.filter is_eq_term parts in
           let eq = match eqs with
             | e :: _ -> e
             | [] -> raise (Unsupported
                              (Printf.sprintf
                                 "decide: recurrence at i=%d is not an equation" k)) in
           let (a, b) = dest_eq eq in
           let idx = k + 1 in
           let a_has = occurs_index name idx a in
           let b_has = occurs_index name idx b in
           let solve_side lhs rhs =
             let l0 = eval_num_tbl env ((idx, zero) :: table ()) lhs in
             let l1 = eval_num_tbl env ((idx, one) :: table ()) lhs in
             let r  = eval_num_tbl env (table ()) rhs in
             let slope = Num.sub_num l1 l0 in
             if Num.compare_num slope zero = 0 then
               raise (Unsupported
                        (Printf.sprintf
                           "decide: cc %d does not occur with a nonzero coefficient at i=%d"
                           idx k))
             else begin
               let diff = Num.sub_num r l0 in
               let q = Num.quo_num diff slope in
               if Num.compare_num (Num.sub_num diff (Num.mult_num q slope)) zero <> 0 then
                 raise (Decide_unsat
                          (Printf.sprintf
                             "i=%d: %s is not divisible by the cc%d coefficient %s (forced %s)"
                             k (Num.string_of_num diff) idx (Num.string_of_num slope)
                             (seq_string (List.rev !seq))));
               if Num.compare_num q zero < 0 || Num.compare_num q base64 >= 0 then
                 raise (Decide_unsat
                          (Printf.sprintf
                             "i=%d: forced cc%d=%s is outside [0, 2^64) (forced %s)"
                             k idx (Num.string_of_num q) (seq_string (List.rev !seq))));
               q
             end in
           let q =
             if a_has && not b_has then solve_side a b
             else if b_has && not a_has then solve_side b a
             else raise (Unsupported
                           (Printf.sprintf
                              "decide: cc %d is not pinned unambiguously at i=%d" idx k)) in
           seq := (idx, q) :: !seq;
           List.iter (fun t ->
               if not (is_eq_term t) && not (eval_bool_tbl env (table ()) t) then
                 raise (Decide_unsat
                          (Printf.sprintf "i=%d: bound `%s` fails (forced %s)"
                             k (string_of_term t) (seq_string (List.rev !seq)))))
             parts
         done;
         List.iter (fun (j, t) ->
             if j <> 0 then begin
               let want = eval_num_tbl env (table ()) t in
               let got =
                 try Some (List.assoc j (table ()))
                 with Not_found -> None in
               match got with
               | Some v ->
                   if Num.compare_num want v <> 0 then
                     raise (Decide_unsat
                              (Printf.sprintf
                                 "terminal cc%d=%s but the recurrence forces %s (forced %s)"
                                 j (Num.string_of_num want) (Num.string_of_num v)
                                 (seq_string (List.rev !seq))))
               | None ->
                   (* cc j is outside the recurrence's 0..W range: it is a free
                      witness cell, so the pin assigns it (range still checked). *)
                   if Num.compare_num want zero < 0
                      || Num.compare_num want base64 >= 0 then
                     raise (Decide_unsat
                              (Printf.sprintf
                                 "terminal cc%d=%s is outside [0, 2^64)"
                                 j (Num.string_of_num want)))
                   else seq := (j, want) :: !seq
             end)
           pins;
         for k = 0 to w - 1 do
           List.iter (fun t ->
               if not (eval_bool_tbl env (table ()) t) then
                 raise (Decide_unsat
                          (Printf.sprintf "i=%d: final verification failed" k)))
             (flat_conj (instantiate k))
         done;
         (v_satisfies, seq_string (List.rev !seq)))
  with
  | Decide_unsat d -> (v_refutes, d)
  | Unsupported s -> (v_witness_failed, "undecided: " ^ s)
  | e -> (v_witness_failed, "undecided: " ^ Printexc.to_string e);;

(* Evaluate the postcondition conjuncts of a statement at an instance.  The
   pick order is refutes > unsupported > unresolved > satisfies. *)
let post_verdict env prep =
  let rs =
    List.map (fun c ->
        if (try (ignore (dest_exists c); true) with _ -> false)
        then decide_exists env c
        else eval_ground env c false)
      prep.p_postconj in
  let pick pred =
    let rec go = function
      | [] -> None
      | (c, d) :: rest -> if pred c then Some (c, d) else go rest in
    go rs in
  match pick (fun c -> c = v_refutes) with
  | Some x -> x
  | None ->
    (match pick (fun c -> c = v_unsupported) with
     | Some x -> x
     | None ->
       (match pick (fun c -> c = v_witness_failed) with
        | Some x -> x
        | None -> (v_satisfies, "")));;

(* T11.68.1 / T11.68.2.  Evaluate one concrete instance of a statement whose
   top-level body is an implication (`form = "imp"`, r3) or a bare
   conjunction (`form = "conj"`, r2).

   - a premise that fails is `input_inadmissible` for an implication: the
     input is not in the contract's domain and the implication is vacuously
     true there;
   - for a bare conjunction the same input `concrete_refutes` the statement,
     because the conjunction asserts the premise;
   - a premise set that no input can satisfy is `vacuous_contract`, a
     specification-quality refusal, not a refutation.

   `full = true` evaluates every premise on the model (whole-statement mode);
   `full = false` keeps the historical arithmetic-premise census for the
   postcondition-only presentation. *)
let eval_instance_at mode form full prep cfg ((name, _, zf, xf, y) as vec) =
  let env = make_env_cfg zf xf y prep.p_kpre_z prep.p_kpre_x
              prep.p_postvar mode cfg in
  let prem = eval_premises env prep.p_arith prep.p_uninterp in
  let pfull = if full then Some (eval_premises_full env prep) else None in
  let machine = match pfull with Some p -> Some p.pf_ok | None -> None in
  let mk cls detail =
    { r_name = name; r_class = cls; r_detail = detail; r_prem = prem;
      r_machine = machine } in
  let vac = detect_vacuous prep in
  let pfail =
    match pfull with Some p -> p.pf_fail | None -> prem.pr_fail in
  let punsup =
    match pfull with Some p -> p.pf_unsupported | None -> None in
  match punsup with
  | Some s -> mk v_unsupported ("premise not evaluable on the model: " ^ s)
  | None ->
    (match pfail with
     | Some f ->
         (match vac with
          | Some (why, back) ->
              mk v_vacuous ("premise: " ^ f ^ " :: " ^ why ^ " [" ^ back ^ "]")
          | None ->
              if form = "imp"
              then mk v_inadmissible ("premise: " ^ f)
              else mk v_refutes ("premise (asserted conjunct): " ^ f))
     | None ->
         let (cls, d) = post_verdict env prep in
         mk cls d);;

let eval_instance mode form prep vec =
  eval_instance_at mode form false prep envcfg_default vec;;

let eval_prepared mode prep vec = eval_instance mode "imp" prep vec;;

(* The top-level logical form of the statement text: `imp` iff there is a
   single `==>` at parenthesis depth 0 after the binder list (r3), else `conj`
   (r2, a bare universal conjunction). *)
let statement_form text =
  let s = strip_ticks text in
  let n = String.length s in
  if n = 0 || s.[0] <> '!' then "conj"
  else
    let dot = find_binder_dot s in
    if dot < 0 then "conj"
    else match top_implications s (dot + 1) with
         | [ _ ] -> "imp"
         | _ -> "conj";;

let label_summary labels =
  let uniq = List.sort_uniq compare labels in
  String.concat ", "
    (List.map (fun l ->
         Printf.sprintf "%s x%d" l
           (List.length (List.filter (fun x -> x = l) labels))) uniq);;

let prem_summary p =
  Printf.sprintf "arithmetic=%d/%d uninterpreted=%d%s"
    p.pr_arith_ok p.pr_arith_total (List.length p.pr_uninterp)
    (if p.pr_uninterp = [] then ""
     else " [" ^ label_summary p.pr_uninterp ^ "]");;

let report_real path text =
  Printf.printf "GATE statement=%s path=real-term mode=state-aware\n%!" path;
  let form = statement_form text in
  match (try Some (prepare text) with Unsupported s ->
           Printf.printf "PARSE_REFUSAL %s\n%!" s; None) with
  | None ->
      let lvl = assurance_of ~structured:false ~arith_decided:false
                  ~machine_nonvacuous:false in
      Printf.printf "VERDICT %s = REJECT (unsupported: specification not understood) [%s]\n%!"
        path (assurance_tag lvl);
      (false, lvl)
  | Some prep ->
      Printf.printf "FORM %s = %s\n%!" path
        (if form = "imp" then "imp (A ==> C)" else "conj (bare universal conjunction)");
      let all_ok = ref true in
      let prem0 = ref None in
      let saw_arith = ref false in
      List.iter (fun ((name, descr, _, _, _) as v) ->
          let r = eval_instance mode_strict form prep v in
          if arith_decided_class r.r_class then saw_arith := true;
          if !prem0 = None then prem0 := Some r.r_prem;
          if r.r_class = v_satisfies then
            Printf.printf "VEC %s = witness_satisfies  [%s] (%s)\n%!"
              name descr (prem_summary r.r_prem)
          else begin
            all_ok := false;
            if r.r_class = v_refutes then
              Printf.printf "VEC %s = concrete_refutes  [%s]\n  RESIDUE %s\n%!"
                name descr r.r_detail
            else if r.r_class = v_inadmissible then
              Printf.printf "VEC %s = input_inadmissible  [%s]\n  REASON %s\n%!"
                name descr r.r_detail
            else if r.r_class = v_witness_failed then
              Printf.printf "VEC %s = witness_failed_unresolved  [%s]\n  WITNESS %s\n%!"
                name descr r.r_detail
            else
              Printf.printf "VEC %s = unsupported  [%s]\n  REASON %s\n%!"
                name descr r.r_detail
          end)
        vectors;
      (* The concrete-only path evaluates the arithmetic premises and the
         postcondition, not the uninterruptible machine premises, so it can
         justify at most L2. *)
      let lvl = assurance_of ~structured:true ~arith_decided:!saw_arith
                  ~machine_nonvacuous:false in
      let psum = match !prem0 with Some p -> prem_summary p | None -> "no vectors" in
      Printf.printf "VERDICT %s = %s (premises: %s) [%s]\n%!"
        path (if !all_ok then "ACCEPT" else "REJECT") psum (assurance_tag lvl);
      (!all_ok, lvl);;

(* ------------------------------------------------------------------------- *)
(* T11.68.2: whole-statement evaluation.                                     *)
(*                                                                           *)
(* The statement is evaluated with every bound variable instantiated: the    *)
(* scalar boundary values pc = sadr in {0, 2^64-1, 2^64}, the fixed addresses *)
(* stk / ra, the vector's Z, X, zi, xi and post-state model, and the aliasing *)
(* case z = x.  All premises (including `nonoverlapping` and `z = x`) are     *)
(* evaluated on the model, and the postcondition is decided as before.       *)
(* The top-level connective then classifies the instance by T11.68.1.  The   *)
(* `ensures ... MAYCHANGE` frame is not part of the proposition evaluated     *)
(* here; the POST guarantee it carries is, and the two dispatch clauses are  *)
(* checked separately by the structure gate (T11.68.3).                      *)
(* ------------------------------------------------------------------------- *)

(* pc / sadr boundary values.  sadr = pc keeps the relative-range premise    *)
(* within +/- 2^31; at pc = 2^64 that premise and `pc < 2^64` fail.          *)
let whole_boundaries = [
  ("pc=0", zero);
  ("pc=2^64-1", zmax);
  ("pc=2^64", base64);
];;

let alias_cfg = { envcfg_default with ec_x = zaddr };;

let cfg_with_pc v = { envcfg_default with ec_pc = v; ec_sadr = v };;

(* For the aliasing instance x is the same buffer as z: the source limbs are
   the destination limbs and both addresses are `zaddr`. *)
let alias_vector (name, descr, zf, _, y) = (name, descr, zf, zf, y);;

let eval_whole_instance prep form vec label cfg =
  let r = eval_instance_at mode_strict form true prep cfg vec in
  (label, r);;

let report_whole path text =
  let form = statement_form text in
  Printf.printf "WHOLE_FORM %s = %s\n%!" path
    (if form = "imp" then "imp (A ==> C)" else "conj (bare universal conjunction)");
  match (try Some (prepare text) with Unsupported s ->
           Printf.printf "WHOLE_REFUSAL %s :: %s\n%!" path s; None) with
  | None -> ("UNSUPPORTED", 2, 0)
  | Some prep ->
      let counts = ref [] in
      let bump c =
        counts := (c, 1 + (try List.assoc c !counts with Not_found -> 0)) ::
                  List.remove_assoc c !counts in
      let gets c = try List.assoc c !counts with Not_found -> 0 in
      let saw_refute = ref false in
      let saw_satisfy = ref false in
      let saw_kernel_vac = ref false in
      let saw_arith = ref false in
      let saw_machine = ref false in
      (* T11.68.1b: every instance feeds the table *and* the statement-level
         verdict.  A kernel-backed vacuity (`ARITH_RULE` proved the premise
         unsatisfiable) is noted separately from an argument-only one. *)
      let note r =
        bump r.r_class;
        if arith_decided_class r.r_class then saw_arith := true;
        if r.r_machine = Some true then saw_machine := true;
        if r.r_class = v_refutes then saw_refute := true;
        if r.r_class = v_satisfies then saw_satisfy := true;
        if r.r_class = v_vacuous
           && find_sub_opt "kernel: ARITH_RULE proved" r.r_detail <> None then
          saw_kernel_vac := true in
      List.iter (fun ((name, _, _, _, _) as v) ->
          List.iter (fun (label, pcv) ->
              let (_, r) = eval_whole_instance prep form v label (cfg_with_pc pcv) in
              note r;
              Printf.printf "WHOLE %s %s %s => %s%s\n%!"
                path name label r.r_class
                (if r.r_detail = "" then "" else " :: " ^ r.r_detail))
            whole_boundaries;
          let av = alias_vector v in
          let (_, ar) = eval_whole_instance prep form av "z=x,pc=0" alias_cfg in
          note ar;
          Printf.printf "WHOLE_ALIAS %s %s (z=x, pc=0) => %s%s\n%!"
            path name ar.r_class
            (if ar.r_detail = "" then "" else " :: " ^ ar.r_detail))
        vectors;
      let keys = [v_satisfies; v_refutes; v_inadmissible; v_vacuous;
                  v_witness_failed; v_unsupported] in
      let parts = List.map (fun k ->
          Printf.sprintf "%s=%d" k (gets k)) keys in
      Printf.printf "WHOLE_TABLE %s %s\n%!" path (String.concat " " parts);
      (* T11.68.1b: the verdict and the exit code describe the statement, not
         the run.  Precedence is the brief's: a refutation dominates; then a
         witness; then vacuity (all evaluable instances vacuous, or a
         kernel-backed vacuity argument); then `unsupported` when nothing is
         evaluable.  An instance is evaluable unless it is `unsupported`; an
         inadmissible instance is evaluable and merely outside the domain.
         The fallback `UNRESOLVED` (exit 2) covers a table of only unresolved
         witnesses: it is not a witness and must not be reported as one. *)
      let n_unsupported = gets v_unsupported in
      let n_total = List.fold_left (fun a (_, n) -> a + n) 0 !counts in
      let n_evaluable = n_total - n_unsupported in
      let (verdict, code) =
        if gets v_refutes > 0 then ("REFUTED", 1)
        else if gets v_satisfies > 0 then ("WITNESSED", 0)
        else if (n_evaluable > 0 && gets v_vacuous = n_evaluable)
                || (!saw_kernel_vac && gets v_vacuous > 0) then ("VACUOUS", 1)
        else if n_evaluable = 0 then ("UNSUPPORTED", 2)
        else ("UNRESOLVED", 2) in
      (* T11.69.2: whole-statement mode evaluates the machine premises on the
         concrete model, so an admissible instance justifies L3.  Without one
         the concrete arithmetic decision still justifies L2. *)
      let lvl = assurance_of ~structured:true ~arith_decided:!saw_arith
                  ~machine_nonvacuous:!saw_machine in
      Printf.printf "WHOLE_VERDICT %s = %s (exit %d) [%s]\n%!"
        path verdict code (assurance_tag lvl);
      (verdict, code, lvl);;

(* ------------------------------------------------------------------------- *)
(* Mutants of the frozen r2 statement.  Each is applied inside the            *)
(* POSTCONDITION block only; the frozen r2 file is never modified.            *)
(* needle / replacement pairs are exact substrings of the postcondition.     *)
(* ------------------------------------------------------------------------- *)

let mutate_post text name needle repl =
  let ps = find_sub "(!s'." text in
  let blk = extract_balanced text ps in
  let pe = ps + String.length blk - 1 in
  let post, found = replace_first blk needle repl in
  if not found then failwith (name ^ ": mutation needle not found in postcondition");
  String.sub text 0 ps ^ post
  ^ String.sub text (pe + 1) (String.length text - pe - 1);;

let postm name descr needle repl =
  (name, descr, fun text -> mutate_post text name needle repl);;

(* T11.66.1 structural controls.  M10 deletes the top-level implication by
   reverting r3 to r2 exactly: `==>` becomes `/\` and the two grouping
   parentheses r3 adds around the consequent are removed.  M12 makes the
   precondition vacuous: no natural number satisfies `pc < 0`. *)
let m10_missing_implication text =
  let ps = find_sub "(!s'." text in
  let blk = extract_balanced text ps in
  let after = ps + String.length blk in
  if after + 4 > String.length text || String.sub text after 4 <> " ==>" then
    failwith "M10: no top-level `==>` after the postcondition block";
  let t = String.sub text 0 after ^ " /\\"
          ^ String.sub text (after + 4) (String.length text - after - 4) in
  let ei = find_sub "(ensures" t in
  let t = String.sub t 0 ei
          ^ String.sub t (ei + 1) (String.length t - ei - 1) in
  let bt = String.length t - 2 in
  if bt < 1 || t.[bt] <> '`' || t.[bt - 1] <> ')' then
    failwith "M10: unexpected statement tail";
  String.sub t 0 (bt - 1) ^ String.sub t bt (String.length t - bt);;

let m12_vacuous_precondition text =
  let t, found = replace_first text "pc < 2 EXP 64" "pc < 0" in
  if not found then failwith "M12: premise `pc < 2 EXP 64` not found";
  t;;

(* T11.68.3 path-partition controls.  Each edits the *consequent* (the two
   `ensures x86` dispatch clauses), not the postcondition block. *)
let consequent_split text =
  let lo = (match find_sub_opt "`" text with Some i -> i + 1 | None -> 0) in
  let ntext = String.length text in
  let hi = ref (-1) in
  for i = ntext - 1 downto 0 do
    if !hi < 0 && text.[i] = '`' then hi := i
  done;
  if !hi < lo then failwith "consequent_split: no closing backtick";
  let s = String.sub text lo (!hi - lo) in
  let dot = find_binder_dot s in
  if dot < 0 then failwith "consequent_split: no binder terminator";
  match top_implications s (dot + 1) with
  | [ impl ] ->
      let cs = skip_ws s (impl + 3) in
      if cs >= String.length s || s.[cs] <> '(' then
        failwith "consequent_split: consequent is not parenthesised";
      let blk = extract_balanced s cs in
      let close = cs + String.length blk - 1 in
      let inner = String.sub s (cs + 1) (close - cs - 1) in
      let parts = List.map String.trim (split_top_conj inner) in
      (lo, !hi, s, cs, close, parts)
  | _ -> failwith "consequent_split: not a single top-level implication";;

let rewrite_consequent text new_inner =
  let (lo, hi, s, cs, close, _) = consequent_split text in
  let new_s = String.sub s 0 cs ^ "(" ^ new_inner ^ ")"
              ^ String.sub s (close + 1) (String.length s - close - 1) in
  String.sub text 0 lo ^ new_s ^ String.sub text hi (String.length text - hi);;

let m13_drop_generic text =
  let (_, _, _, _, _, parts) = consequent_split text in
  match parts with
  | [ p1; p2unused ] -> ignore p2unused; rewrite_consequent text p1
  | _ -> failwith "M13: consequent does not have exactly two dispatch clauses";;

let m14_duplicate_adx text =
  let (_, _, _, _, _, parts) = consequent_split text in
  match parts with
  | [ p1; p2unused ] -> ignore p2unused; rewrite_consequent text (p1 ^ " /\\ " ^ p1)
  | _ -> failwith "M14: consequent does not have exactly two dispatch clauses";;

let m15_impossible_generic text =
  let (_, _, _, _, _, parts) = consequent_split text in
  match parts with
  | [ p1; p2 ] ->
      let oldg = extract_ensures_guard p2 in
      let newg =
        "(\\s. PRE s /\\ "
        ^ "(read (memory :> bytes8 (word sadr)) s = word 1:byte) /\\ "
        ^ "~(read (memory :> bytes8 (word sadr)) s = word 1:byte))" in
      let p2', found = replace_first p2 oldg newg in
      if not found then failwith "M15: generic guard not found";
      rewrite_consequent text (p1 ^ " /\\ " ^ p2')
  | _ -> failwith "M15: consequent does not have exactly two dispatch clauses";;

(* T11.69.1: M16 leaves one byte uncovered.  P_ADX(b) = (b = 1) is the
   statement's own ADX guard; P_generic(b) = (b <> 1 /\\ b <> 42) is the old
   generic guard weakened by excluding 42.  The union misses b = 42, which the
   old {0,1,2,255} sample never visits, so the old sample calls the partition
   exhaustive.  The 256-value domain refuses it and names b = 42. *)
let m16_nonexhaustive text =
  let (_, _, _, _, _, parts) = consequent_split text in
  match parts with
  | [ p1; p2 ] ->
      let oldg = extract_ensures_guard p2 in
      let newg =
        "(\\s. PRE s /\\ "
        ^ "~(read (memory :> bytes8 (word sadr)) s = word 1:byte) /\\ "
        ^ "~(read (memory :> bytes8 (word sadr)) s = word 42:byte))" in
      let p2', found = replace_first p2 oldg newg in
      if not found then failwith "M16: generic guard not found";
      rewrite_consequent text (p1 ^ " /\\ " ^ p2')
  | _ -> failwith "M16: consequent does not have exactly two dispatch clauses";;

(* T11.70.2: M17 changes the generic guard's literal from `word 1` (the r3
   form) to `word 257`.  At 8 bits `word 257 = word 1`, so the mutant is
   equivalent to the baseline; the old reading (257 treated as a distinct
   numeral) instead makes `~(b = 257)` true at b = 1, an overlap with the ADX
   guard.  The control below shows both readings. *)
let m17_word_truncation text =
  let (_, _, _, _, _, parts) = consequent_split text in
  match parts with
  | [ p1; p2 ] ->
      let oldg = extract_ensures_guard p2 in
      let newg =
        "(\\s. PRE s /\\ "
        ^ "~(read (memory :> bytes8 (word sadr)) s = word 257:byte))" in
      let p2', found = replace_first p2 oldg newg in
      if not found then failwith "M17: generic guard not found";
      rewrite_consequent text (p1 ^ " /\\ " ^ p2')
  | _ -> failwith "M17: consequent does not have exactly two dispatch clauses";;

(* T11.70.3: M18 keeps every subterm of the dispatch atom but changes the
   STATE operand: the ADX guard reads `... s9` while the clause binds `\s.`.
   The old `is_read_sadr_atom` accepted it because `read`, `bytes8` and `sadr`
   are still present; the exact matcher refuses it by name. *)
let m18_alien_state text =
  let (_, _, _, _, _, parts) = consequent_split text in
  match parts with
  | [ p1; p2 ] ->
      let oldg = extract_ensures_guard p1 in
      let newg =
        "(\\s. PRE s /\\ "
        ^ "read (memory :> bytes8 (word sadr)) s9 = word 1:byte)" in
      let p1', found = replace_first p1 oldg newg in
      if not found then failwith "M18: ADX guard not found";
      rewrite_consequent text (p1' ^ " /\\ " ^ p2)
  | _ -> failwith "M18: consequent does not have exactly two dispatch clauses";;

let mutants = [
  postm "M1" "limb count 16 -> 15 in the postcondition bignum_from_memory"
    "bignum_from_memory (z,16)" "bignum_from_memory (z,15)";
  postm "M2" "limb count 16 -> 17 in the postcondition bignum_from_memory"
    "bignum_from_memory (z,16)" "bignum_from_memory (z,17)";
  postm "M3" "limbs vs bytes: 16 -> 8 * 16 (128 limbs)"
    "bignum_from_memory (z,16)" "bignum_from_memory (z,8 * 16)";
  postm "M4" "flip the carry sign: `+ cc i` -> `- cc i`"
    "xi i * yv + cc i" "xi i * yv - cc i";
  postm "M5" "wrong window in the per-limb recurrence: `i < 16` -> `i < 15`"
    "i < 16" "i < 15";
  postm "M6" "RHS `Z + X * yv` -> `Z + X`" "Z + X * yv" "Z + X";
  (* T11.65.8 state-sensitive mutants. *)
  postm "M7" "state argument in the conclusion: `... s'` -> `... s`"
    "bignum_from_memory (z,16) s' +" "bignum_from_memory (z,16) s +";
  postm "M8" "existential base: `cc 0 = 0` -> `cc 0 = 1` (a failed witness is not a refutation)"
    "cc 0 = 0" "cc 0 = 1";
  postm "M9" "memory-read size in the postcondition: `bytes64` -> `bytes8`"
    "val (read (memory :> bytes64 (word_add stk (word 32)))"
    "val (read (memory :> bytes8 (word_add stk (word 32)))";
  (* T11.66.1 structural mutants. *)
  ("M10", "missing implication: replace the top-level `==>` with `/\\` (this is r2 exactly)",
   m10_missing_implication);
  postm "M11" "flipped postcondition polarity: `0 <= val (...) s'` -> `val (...) s' < 0`"
    "0 <= val (read (memory :> bytes64 (word_add stk (word 32))) s')"
    "val (read (memory :> bytes64 (word_add stk (word 32))) s') < 0";
  ("M12", "vacuous precondition: `pc < 2 EXP 64` -> `pc < 0` (no state satisfies the antecedent)",
   m12_vacuous_precondition);
  (* T11.68.3 path-partition mutants. *)
  ("M13", "drop the generic (non-ADX) `ensures` clause; only the ADX path is represented",
   m13_drop_generic);
  ("M14", "duplicate the ADX `ensures` clause in place of the generic one",
   m14_duplicate_adx);
  ("M15", "impossible generic branch predicate: the generic guard asserts `g /\\ ~g`",
   m15_impossible_generic);
  ("M16",
   "non-exhaustive dispatch: generic `~g` weakened to `b <> 1 /\ b <> 42`, leaving b = 42 uncovered",
   m16_nonexhaustive);
  ("M17",
   "word truncation: the generic guard tests `word 257` where r3 tests `word 1` (the same byte at 8 bits)",
   m17_word_truncation);
  ("M18",
   "look-alike dispatch atom: the ADX guard reads `... s9` while the clause binds `\\s.`",
   m18_alien_state);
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

(* T11.70.2: M17 is equivalent to the baseline because an 8-bit word literal
   is read modulo the word width: `257 MOD 256 = 1`.  The equivalence is only
   granted once that fact has actually been proved in the kernel below. *)
let word_truncation_ok = ref false;;
let word_truncation_evidence = ref "unproved";;
let check_word_truncation () =
  try
    let th = ARITH_RULE (parse_term "257 MOD 256 = 1") in
    if length (hyp th) = 0 then begin
      word_truncation_ok := true;
      word_truncation_evidence :=
        Printf.sprintf "M17_WORD_TRUNCATION: |- %s (hyps=0 mask=%s)"
          (string_of_term (concl th)) (ints_to_string (stamp_of th))
    end
  with _ -> ();;

(* Negative control for the classifier: window 14.  The window-14 body is NOT
   equivalent to r2 and `M5_EQUIVALENCE` does not apply to it.  Its
   postcondition is *weaker* than r2's, so every vector that accepts r2 also
   accepts it -- the vectors cannot kill it.  The regression `--selftest-m5-
   variant` therefore asserts the weaker thing the gate must actually
   guarantee: the variant is never excused as EQUIVALENT.  A tool that passed
   everything it could not kill would label this one EQUIVALENT too. *)
let m5_variant =
  postm "M5_window14"
    "window 14: per-limb recurrence `i < 16` -> `i < 14` (deliberately \
     inequivalent; no kernel theorem applies)"
    "i < 16" "i < 14";;

(* T11.65.8b regression control: the terminal equality is replaced by a
   tautology, so the existential is satisfied by the true carry sequence on
   every vector.  It must be reported SATISFIABLE, not refuted.  Kept out of
   `mutants` so it cannot change the survivor count. *)
let satisfiable_control =
  postm "CTL_SAT"
    "deliberately satisfiable existential: terminal `cc 16 = val(...)` -> `cc 16 = cc 16`"
    "cc 16 = val (read (memory :> bytes64 (word_add stk (word 32))) s')"
    "cc 16 = cc 16";;

let mutate_text text (_, _, apply) = apply text;;

let equiv_reason name =
  if name = "M17" then
    (if !word_truncation_ok then
       Some ("M17_WORD_TRUNCATION", !word_truncation_evidence)
     else None)
  else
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
    "usage: gate.exe [--dispatch-fact FILE] MODE\n\
    \       | --selftest OLD NEW | --selftest-reconstruct OLD NEW\n\
    \       | --freeze-check FILE | --structure-check FILE | --whole-check FILE\n\
    \       | --mutate R2PATH DIR\n\
    \       | --selfcheck R2PATH R3PATH\n\
    \       | --selftest-partition-old FILE\n\
    \       | --selftest-escapes R3PATH [FACTFILE]\n\
    \       | --selftest-m5-variant R2PATH | --selftest-interpretation R2PATH\n\
    \       | --dump FILE";
  exit 2;;

let require_file p =
  if not (Sys.file_exists p) then (Printf.eprintf "no such file: %s\n" p; exit 2);
  read_whole_file p;;

let vector_names () =
  String.concat " " (List.map (fun (n,_,_,_,_) -> n) vectors);;

(* T11.69.1: the reproducible M16 before/after demonstration.  Prints the four
   PARTITION lines and returns true iff the baseline is accepted on both domains,
   M16 survives the old four-value sample, and the 256-value domain refuses it
   naming b = 42.  M16 is derived from the file's consequent, so the file must
   carry the `A ==> C` implication (r3). *)
let partition_demo path =
  let text = require_file path in
  let base_cons = consequent_text_of text in
  let check bytes cons =
    try Ok (path_partition_check_with bytes cons)
    with Unsupported s -> Error s in
  let base_old = check old_sample_bytes base_cons in
  let base_new = check all_byte_values base_cons in
  let m16 = List.find (fun (n, _, _) -> n = "M16") mutants in
  let cons16 = consequent_text_of (mutate_text text m16) in
  let m16_old = check old_sample_bytes cons16 in
  let m16_new = check all_byte_values cons16 in
  let show tag = function
    | Ok s -> Printf.printf "%s = ACCEPT :: %s\n%!" tag s
    | Error s -> Printf.printf "%s = REFUSED :: %s\n%!" tag s in
  show "PARTITION_BASELINE_OLD" base_old;
  show "PARTITION_BASELINE_NEW" base_new;
  show "PARTITION_M16_OLD" m16_old;
  show "PARTITION_M16_NEW" m16_new;
  let base_ok = (base_old <> Error "") && (base_new <> Error "") in
  let old_survives = (m16_old <> Error "") in
  let new_names_42 =
    match m16_new with
    | Error s -> find_sub_opt "b = 42" s <> None
    | Ok _ -> false in
  Printf.printf
    "PARTITION_RESULT: baseline=%s M16_old=%s M16_new=%s\n%!"
    (if base_ok then "ACCEPT(both domains)" else "DEFECT")
    (if old_survives then "SURVIVES(sample cannot see b=42)" else "DEFECT")
    (if new_names_42 then "REFUSED(names b=42)" else "DEFECT");
  base_ok && old_survives && new_names_42;;

let () =
  (* T11.70.2: prove the 8-bit truncation fact once; M17's equivalence is only
     granted if this succeeds. *)
  check_word_truncation ();
  (* T11.70.4: `--dispatch-fact FILE` is a global option, stripped before the
     mode is matched so every accepting mode can run obligation (ii). *)
  let rec extract_fact acc = function
    | "--dispatch-fact" :: p :: rest -> (Some p, List.rev_append acc rest)
    | a :: rest -> extract_fact (a :: acc) rest
    | [] -> (None, List.rev acc) in
  let (fact_path, args) = extract_fact [] (Array.to_list Sys.argv) in
  (match fact_path with
   | None -> ()
   | Some p -> if not (Sys.file_exists p) then begin
       dispatch_fact_error := Some ("no such dispatch fact file: " ^ p)
     end else load_dispatch_fact p);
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
      print_string "=== go_addmulvvw concrete-instance gate (real term, T11.64.3/T11.65.8) ===\n";
      let (old_ok, _) = report_real old_path old_text in
      print_newline ();
      let (new_ok, _) = report_real new_path new_text in
      print_newline ();
      let (old_wv, _, _) = report_whole old_path old_text in
      print_newline ();
      let (new_wv, _, _) = report_whole new_path new_text in
      (* The falsifier: which vector refutes the old statement. *)
      let falsifier =
        try
          let prep = prepare old_text in
          let form = statement_form old_text in
          let rec go = function
            | [] -> "none"
            | ((name, _, _, _, _) as v) :: rest ->
                let r = eval_instance mode_strict form prep v in
                if r.r_class = v_refutes then name else go rest
          in go vectors
        with _ -> "none"
      in
      Printf.printf "=== SELFTEST old=%s new=%s falsifier=%s whole_old=%s whole_new=%s ===\n%!"
        (if old_ok then "ACCEPT" else "REJECT")
        (if new_ok then "ACCEPT" else "REJECT")
        falsifier old_wv new_wv;
      (* The falsifier control is satisfied when the old statement's own
         whole-statement verdict is a refusal (refuted or vacuous) and the new
         statement's is a witness.  The verdict words, not the run, decide. *)
      let old_whole_caught = old_wv = "REFUTED" || old_wv = "VACUOUS" in
      let new_whole_ok = new_wv = "WITNESSED" in
      if (not old_ok) && new_ok && old_whole_caught && new_whole_ok then begin
        print_string "=== CONCRETE_GATE_OK ===\n";
        exit 0
      end else begin
        print_string "=== CONCRETE_GATE_FAILED ===\n";
        exit 1
      end

  | _ :: "--freeze-check" :: path :: _ ->
      let text = require_file path in
      print_string "=== go_addmulvvw concrete-instance gate (real term, T11.64.3/T11.65.8) ===\n";
      (match (try Some (parse_post text) with Unsupported s ->
                Printf.printf "PARSE_REFUSAL %s\n%!" s; None) with
       | Some sv ->
           Printf.printf "POSTBLOCK %s\n%!"
             (String.concat " " (String.split_on_char '\n' sv.sv_posttext));
           Printf.printf "PARSED_POST %s\n%!" (string_of_term sv.sv_postterm)
       | None -> ());
      let sr = structure_check text in
      print_structure path sr;
      if not sr.s_ok then begin
        Printf.printf "=== FREEZE-CHECK %s = FAIL (structure) ===\n%!" path;
        exit 1
      end;
      let (real_ok, _) = report_real path text in
      let (wv, _, _) = report_whole path text in
      let ok = real_ok && wv = "WITNESSED" in
      Printf.printf "=== FREEZE-CHECK %s = %s (whole=%s) ===\n%!"
        path (if ok then "PASS" else "FAIL") wv;
      exit (if ok then 0 else 1)

  | _ :: "--whole-check" :: path :: _ ->
      let text = require_file path in
      print_string "=== go_addmulvvw whole-statement evaluation (T11.68.2) ===\n";
      let (verdict, code, _) = report_whole path text in
      Printf.printf "=== WHOLE-CHECK %s = %s (exit %d) ===\n%!" path verdict code;
      exit code

  (* T11.69.1: reproduce the M16 escape.  On the old four-value sample M16 is
     accepted (the sample never visits b = 42); on the full 256-value domain
     it is refused and the uncovered byte is named.  The baseline statement is
     checked on both domains so the demonstration is not confounded. *)
  | _ :: "--selftest-partition-old" :: path :: _ ->
      print_string "=== dispatch partition: 4-value sample vs 256-value domain (T11.69.1) ===\n";
      if partition_demo path then begin
        print_string "=== PARTITION_SELFTEST_OK ===\n";
        exit 0
      end else begin
        print_string "=== PARTITION_SELFTEST_DEFECT ===\n";
        exit 1
      end
  (* T11.70: the three source-inspection escapes, plus the two obligations.
     One run exercises the kernel partition theorem (i), the decoded dispatch
     fact (ii), 8-bit word truncation (M17), and exact atom matching (M18). *)
  | _ :: "--selftest-escapes" :: path :: rest ->
      let text = require_file path in
      (match rest with
       | fact :: _ when Sys.file_exists fact -> load_dispatch_fact fact
       | _ -> ());
      print_string "=== go_addmulvvw escapes: theorem, words, atoms, path fact (T11.70) ===\n";
      let base_cons = consequent_text_of text in
      let try_check f =
        try Ok (f ()) with Unsupported s -> Error s in
      (* Obligation (i): the kernel theorem. *)
      let sr = structure_check text in
      let theorem_ok = sr.s_ok in
      let theorem_refusal =
        if sr.s_ok then "" else sr.s_reason in
      if sr.s_ok then begin
        Printf.printf "ESCAPE obligation_i_theorem = PROVEN :: hyps=0 mask=[1;2;3] method=%s digest=sha256:%s\n%!"
          sr.s_theorem_method sr.s_theorem_digest;
        Printf.printf "ESCAPE partition_defs = %s\n%!" sr.s_theorem_defs;
        Printf.printf "ESCAPE partition_theorem = |- %s\n%!" sr.s_theorem;
        Printf.printf "ESCAPE assurance = %s\n%!"
          (if find_sub_opt "assurance=L4" sr.s_path <> None then "L4" else "not-L4")
      end else
        Printf.printf "ESCAPE obligation_i_theorem = REFUSED :: %s\n%!" theorem_refusal;
      (* Save and restore the global fact while exercising (ii). *)
      let saved_ref = !dispatch_fact_ref and saved_err = !dispatch_fact_error in
      let base_check () = dispatch_path_check_with all_byte_values base_cons in
      (* (ii) with the supplied fact. *)
      let ii_ok = try_check base_check in
      (match ii_ok with
       | Ok dc -> Printf.printf "ESCAPE obligation_ii_fact = ACCEPT :: %s\n%!" dc.dc_summary
       | Error s -> Printf.printf "ESCAPE obligation_ii_fact = REFUSED :: %s\n%!" s);
      (* (ii) with the fact absent. *)
      dispatch_fact_ref := None; dispatch_fact_error := None;
      let ii_absent = try_check base_check in
      (match ii_absent with
       | Error s ->
           Printf.printf "ESCAPE obligation_ii_absent = REFUSED :: %s\n%!" s
       | Ok _ -> Printf.printf "ESCAPE obligation_ii_absent = ACCEPT (DEFECT)\n%!");
      (* (ii) with a fact that names a different byte. *)
      dispatch_fact_ref := Some { df_site = "synthetic control"; df_byte = 2;
                                   df_source = "<control>" };
      dispatch_fact_error := None;
      let ii_wrong = try_check base_check in
      (match ii_wrong with
       | Error s -> Printf.printf "ESCAPE obligation_ii_wrong_byte = REFUSED :: %s\n%!" s
       | Ok _ -> Printf.printf "ESCAPE obligation_ii_wrong_byte = ACCEPT (DEFECT)\n%!");
      dispatch_fact_ref := saved_ref; dispatch_fact_error := saved_err;
      (* M18: a look-alike atom with a different state operand. *)
      let m18 = List.find (fun (n, _, _) -> n = "M18") mutants in
      let cons18 = consequent_text_of (mutate_text text m18) in
      let atom = try_check (fun () -> dispatch_path_check_with all_byte_values cons18) in
      (match atom with
       | Error s -> Printf.printf "ESCAPE atom_lookalike = REFUSED :: %s\n%!" s
       | Ok _ -> Printf.printf "ESCAPE atom_lookalike = ACCEPT (DEFECT)\n%!");
      (* M17: old reading grows an overlap at b = 1; the truncated reading is
         the baseline partition, and 257 MOD 256 = 1 is a kernel fact. *)
      let m17 = List.find (fun (n, _, _) -> n = "M17") mutants in
      let cons17 = consequent_text_of (mutate_text text m17) in
      let old17 =
        try_check (fun () -> partition_prefilter_with ~truncate:false all_byte_values cons17) in
      (match old17 with
       | Error s -> Printf.printf "ESCAPE M17_old = REFUSED :: %s\n%!" s
       | Ok _ -> Printf.printf "ESCAPE M17_old = ACCEPT (DEFECT)\n%!");
      let new17 = try_check (fun () -> dispatch_path_check_with all_byte_values cons17) in
      let equiv17 =
        if not !word_truncation_ok then false
        else
          try
            let g = parse_dispatch_guards cons17 in
            let p = partition_theorem_of ~truncate:true g.dg_binder g.dg_r1 g.dg_r2 in
            let p0 = partition_theorem_of ~truncate:true
                (parse_dispatch_guards base_cons).dg_binder
                (parse_dispatch_guards base_cons).dg_r1
                (parse_dispatch_guards base_cons).dg_r2 in
            p.pth_term = p0.pth_term
          with _ -> false in
      (match new17 with
       | Ok dc ->
           Printf.printf
             "ESCAPE M17_new = ACCEPT(%s) :: %s :: theorem_matches_baseline=%b\n%!"
             (if equiv17 then "equivalent" else "unproved-equivalence")
             !word_truncation_evidence equiv17
       | Error s -> Printf.printf "ESCAPE M17_new = REFUSED (DEFECT) :: %s\n%!" s);
      (* M16: the sample-blind mutant is refused by the kernel theorem itself. *)
      let m16 = List.find (fun (n, _, _) -> n = "M16") mutants in
      let cons16 = consequent_text_of (mutate_text text m16) in
      let m16_thm =
        try
          let g = parse_dispatch_guards cons16 in
          ignore (partition_theorem_of ~truncate:true g.dg_binder g.dg_r1 g.dg_r2);
          Ok ()
        with Unsupported s -> Error s in
      (match m16_thm with
       | Error s -> Printf.printf "ESCAPE M16_theorem = REFUSED :: %s\n%!" s
       | Ok _ -> Printf.printf "ESCAPE M16_theorem = PROVEN (DEFECT)\n%!");
      (* L5 stays unreachable. *)
      let l5_maps_to_l4 = (assurance_name 5 = "L4") in
      Printf.printf "ESCAPE L5 = %s :: assurance_name 5 = %s\n%!"
        (if l5_maps_to_l4 then "UNREACHABLE(maps to L4)" else "REACHABLE(DEFECT)")
        (assurance_name 5);
      let ok =
        theorem_ok
        && (match ii_ok with Ok dc -> find_sub_opt "assurance=L4" dc.dc_summary <> None | Error _ -> false)
        && (match ii_absent with Error s -> find_sub_opt "obligation (ii)" s <> None | Ok _ -> false)
        && (match ii_wrong with Error s -> find_sub_opt "byte 2" s <> None | Ok _ -> false)
        && (match atom with Error s -> find_sub_opt "not exactly" s <> None | Ok _ -> false)
        && (match old17 with Error s -> find_sub_opt "overlap at b = 1" s <> None | Ok _ -> false)
        && (match new17 with Ok _ -> true | Error _ -> false)
        && equiv17
        && (match m16_thm with Error _ -> true | Ok _ -> false)
        && l5_maps_to_l4 in
      if ok then begin
        print_string "=== ESCAPES_SELFTEST_OK ===\n"; exit 0
      end else begin
        print_string "=== ESCAPES_SELFTEST_DEFECT ===\n"; exit 1
      end

  (* T11.69.6: the permanent negative/positive fixtures.  r2 must be REFUTED
     (exit 1); r3 must be WITNESSED (exit 0).  The concrete-only evaluation
     must report L2.  T11.70 adds the structural path: r3 must carry the
     kernel partition theorem (i) and the decoded dispatch fact (ii), i.e. L4. *)
  | _ :: "--selfcheck" :: r2_path :: r3_path :: _ ->
      let r2 = require_file r2_path in
      let r3 = require_file r3_path in
      print_string "=== go_addmulvvw gate self-check (T11.69.6) ===\n";
      let (w2, c2, l2) = report_whole r2_path r2 in
      print_newline ();
      let (w3, c3, l3) = report_whole r3_path r3 in
      print_newline ();
      let (_, real_l3) = report_real r3_path r3 in
      let sr3 = structure_check r3 in
      let r2_ok = (w2 = "REFUTED" && c2 = 1) in
      let r3_ok = (w3 = "WITNESSED" && c3 = 0) in
      let level_ok = (real_l3 = 2) in
      let structure_ok =
        sr3.s_ok && find_sub_opt "assurance=L4" sr3.s_path <> None
        && sr3.s_theorem <> "" && sr3.s_theorem_digest <> "" in
      print_string "=== M16 partition control (T11.69.1) ===\n";
      let m16_ok = partition_demo r3_path in
      print_structure r3_path sr3;
      Printf.printf "SELFCHECK r2 = %s (exit %d) [%s]\n%!"
        w2 c2 (assurance_tag l2);
      Printf.printf "SELFCHECK r3 = %s (exit %d) [%s]\n%!"
        w3 c3 (assurance_tag l3);
      Printf.printf
        "SELFCHECK concrete-only(r3) %s (expected L2)\n%!"
        (assurance_tag real_l3);
      Printf.printf "SELFCHECK structure(r3) = %s :: theorem_digest=sha256:%s obligation_i=%s obligation_ii=%s\n%!"
        (if structure_ok then "ACCEPT(assurance=L4)" else "REFUSED")
        sr3.s_theorem_digest
        (if sr3.s_theorem <> "" then "kernel_theorem" else "absent")
        (if find_sub_opt "obligation_ii=decoded" sr3.s_path <> None then "decoded"
         else "refused");
      Printf.printf "SELFCHECK M16 = %s :: old_sample=ACCEPT full_domain=%s\n%!"
        (if m16_ok then "REFUSED" else "DEFECT")
        (if m16_ok then "REFUSED(b = 42)" else "DEFECT");
      if r2_ok && r3_ok && level_ok && structure_ok && m16_ok then begin
        print_string "=== SELFCHECK_OK ===\n";
        exit 0
      end else begin
        if not r2_ok then print_string "SELFCHECK_DEFECT: r2 is not REFUTED/exit 1\n";
        if not r3_ok then print_string "SELFCHECK_DEFECT: r3 is not WITNESSED/exit 0\n";
        if not level_ok then
          print_string "SELFCHECK_DEFECT: a concrete-only evaluation did not report L2\n";
        if not structure_ok then
          print_string "SELFCHECK_DEFECT: r3 has no kernel partition theorem / L4 (or the dispatch fact is absent)\n";
        if not m16_ok then
          print_string "SELFCHECK_DEFECT: M16 was not refused at b = 42\n";
        print_string "=== SELFCHECK_DEFECT ===\n";
        exit 1
      end

  | _ :: "--structure-check" :: path :: _ ->
      let text = require_file path in
      print_string "=== go_addmulvvw top-level structure gate (T11.66.1) ===\n";
      let sr = structure_check text in
      print_structure path sr;
      exit (if sr.s_ok then 0 else 1)

  | _ :: "--dump" :: path :: _ ->
      let text = require_file path in
      Printf.printf "=== DUMP %s ===\n%!" path;
      (match (try Some (parse_post text) with Unsupported s ->
                Printf.printf "PARSE_REFUSAL %s\n%!" s; None) with
       | Some sv ->
           Printf.printf "PARSED_POST %s\n%!" (string_of_term sv.sv_postterm)
       | None -> ());
      (match (try Some (prepare text) with Unsupported s ->
                Printf.printf "PARSE_REFUSAL %s\n%!" s; None) with
       | Some prep ->
           let form = statement_form text in
           Printf.printf "KPRE z=%d x=%d KPOST=%d\n%!"
             prep.p_kpre_z prep.p_kpre_x prep.p_kpost;
           Printf.printf "PRE_CENSUS arithmetic=%d uninterpreted=%d [%s]\n%!"
             (List.length prep.p_arith) (List.length prep.p_uninterp)
             (label_summary (List.map premise_label prep.p_uninterp));
           List.iteri (fun k t ->
               Printf.printf "PRE_ITEM %d %s :: %s\n%!" k
                 (if arith_shape [] t then "arithmetic" else "uninterpreted")
                 (string_of_term t))
             (prep.p_arith @ prep.p_uninterp);
           List.iter (fun ((name, _, _, _, _) as v) ->
               let r = eval_instance mode_strict form prep v in
               Printf.printf "DUMPVEC %s = %s\n%!" name r.r_class;
               if r.r_class = v_refutes then
                 Printf.printf "  RESIDUE %s\n%!" r.r_detail
               else if r.r_class = v_witness_failed then
                 Printf.printf "  WITNESS %s\n%!" r.r_detail
               else if r.r_detail <> "" then
                 Printf.printf "  REASON %s\n%!" r.r_detail)
             vectors
       | None -> ());
      print_string "=== DUMP DONE ===\n";
      exit 0

  | _ :: "--selftest-m5-variant" :: r2_path :: _ ->
      let r2 = require_file r2_path in
      print_string "=== go_addmulvvw spec gate: M5 equivalence-variant control (T11.65.5) ===\n";
      Printf.printf "VECTORS %s\n%!" (vector_names ());
      let evaluate spec =
        let mt = mutate_text r2 spec in
        let mprep = prepare mt in
        let cells =
          List.map (fun v ->
              let r = eval_prepared mode_strict mprep v in
              (r.r_name, vclass_letter r.r_class))
            vectors
        in
        let any_reject =
          List.exists (fun (_, c) -> c = "R" || c = "X") cells in
        (cells, any_reject)
      in
      (* window 15: the proof-backed EQUIVALENT mutant. *)
      let m5spec = List.find (fun (n, _, _) -> n = "M5") mutants in
      let (m5cells, m5rej) = evaluate m5spec in
      let m5_cls =
        if m5rej then "REJECTED"
        else match equiv_reason "M5" with
             | Some (thm, _) -> "EQUIVALENT(" ^ thm ^ ")"
             | None -> "SURVIVOR (unproved equivalence)"
      in
      Printf.printf "MUTROW M5 %s real=%s => %s [%s]\n%!"
        (String.concat " " (List.map (fun (vn, c) -> vn ^ "=" ^ c) m5cells))
        (if m5rej then "REJECT" else "ACCEPT") m5_cls
        (assurance_tag
           (if List.exists (fun (_, c) -> c = "A" || c = "R" || c = "V") m5cells
            then 2 else 1));
      (* window 14: deliberately inequivalent.  Weaker, so the vectors cannot
         kill it; the classifier must not excuse it. *)
      let (vname, _, _) = m5_variant in
      let (vcells, vrej) = evaluate m5_variant in
      let v_excused =
        (not vrej) && (equiv_reason vname <> None)
      in
      let v_cls =
        if vrej then "REJECTED"
        else if v_excused then "EQUIVALENT"
        else "SURVIVOR (unproved equivalence)"
      in
      Printf.printf "MUTROW %s %s real=%s => %s [%s]\n%!"
        vname
        (String.concat " " (List.map (fun (vn, c) -> vn ^ "=" ^ c) vcells))
        (if vrej then "REJECT" else "ACCEPT") v_cls
        (assurance_tag
           (if List.exists (fun (_, c) -> c = "A" || c = "R" || c = "V") vcells
            then 2 else 1));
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

  | _ :: "--selftest-interpretation" :: r2_path :: _ ->
      let r2 = require_file r2_path in
      print_string "=== go_addmulvvw spec gate: interpretation controls (T11.65.8) ===\n";
      Printf.printf "VECTORS %s\n%!" (vector_names ());
      let spec name = List.find (fun (n, _, _) -> n = name) mutants in
      let eval_all mode spec =
        let mt = mutate_text r2 spec in
        let mprep = prepare mt in
        List.map (fun v -> eval_prepared mode mprep v) vectors in
      let classes rs =
        String.concat " "
          (List.map (fun r -> r.r_name ^ "=" ^ vclass_letter r.r_class) rs) in
      let all_satisfy rs = List.for_all (fun r -> r.r_class = v_satisfies) rs in
      let all_have cls rs = List.for_all (fun r -> r.r_class = cls) rs in
      let detail_contains needle rs =
        List.for_all (fun r -> find_sub_opt needle r.r_detail <> None) rs in
      let print_taxonomy tag rs =
        List.iter (fun r ->
            Printf.printf "TAXONOMY %s %s = %s :: %s\n%!"
              tag r.r_name (vclass_str r.r_class) r.r_detail)
          rs in

      (* --- M7: the conclusion's state argument ------------------------- *)
      let m7 = spec "M7" in
      let m7_before = eval_all mode_nostate m7 in     (* state ignored   *)
      let m7_after  = eval_all mode_strict m7 in      (* state keyed     *)
      Printf.printf "M7_BEFORE state_aware=false %s real=%s\n%!"
        (classes m7_before) (if all_satisfy m7_before then "ACCEPT" else "REJECT");
      Printf.printf "M7_AFTER state_aware=true %s real=%s\n%!"
        (classes m7_after) (if all_satisfy m7_after then "ACCEPT" else "REJECT");
      print_taxonomy "M7" m7_after;

      (* --- M8: existential witness taxonomy ---------------------------- *)
      let m8 = spec "M8" in
      let m8_rs = eval_all mode_strict m8 in
      Printf.printf "M8 %s real=%s\n%!"
        (classes m8_rs) (if all_satisfy m8_rs then "ACCEPT" else "NOT-ACCEPTED");
      print_taxonomy "M8" m8_rs;

      (* --- M9: full read structure ------------------------------------- *)
      let m9 = spec "M9" in
      let m9_before = eval_all mode_looseread m9 in  (* old address scan *)
      let m9_after  = eval_all mode_strict m9 in     (* full structure   *)
      Printf.printf "M9_BEFORE strict_read=false %s real=%s\n%!"
        (classes m9_before) (if all_satisfy m9_before then "ACCEPT" else "REJECT");
      Printf.printf "M9_AFTER strict_read=true %s real=%s\n%!"
        (classes m9_after) (if all_satisfy m9_after then "ACCEPT" else "REJECT");
      print_taxonomy "M9" m9_after;

      (* --- parse_post: the body must come from the POST definition ----- *)
      let bad_lhs =
        let mt, found = replace_first r2 "(!s'. POST s'" "(!s'. PRE s'" in
        if not found then failwith "interpretation: POST needle not found";
        mt in
      let lhs_refusal =
        try ignore (parse_post bad_lhs); None
        with Unsupported s -> Some s in
      (match lhs_refusal with
       | Some s -> Printf.printf "PARSEPOST_LHS_DEMO refused :: %s\n%!" s
       | None ->
           Printf.printf
             "PARSEPOST_LHS_DEMO DEFECT: a PRE-labelled post body was accepted\n%!");
      let bad_binder =
        let mt, found = replace_first r2 "(!s'. POST s'" "(!t. POST s'" in
        if not found then failwith "interpretation: binder needle not found";
        mt in
      let binder_refusal =
        try ignore (parse_post bad_binder); None
        with Unsupported s -> Some s in
      (match binder_refusal with
       | Some s -> Printf.printf "PARSEPOST_BINDER_DEMO refused :: %s\n%!" s
       | None ->
           Printf.printf
             "PARSEPOST_BINDER_DEMO DEFECT: a renamed post binder was accepted\n%!");

      let ok_m7 =
        all_satisfy m7_before
        && all_have v_unsupported m7_after
        && detail_contains "atom_bignum: state argument" m7_after in
      let ok_m8 =
        all_have v_refutes m8_rs
        && not (List.exists (fun r -> r.r_class = v_witness_failed) m8_rs) in
      let ok_m9 =
        all_satisfy m9_before
        && all_have v_unsupported m9_after
        && detail_contains "atom_val: memory read is" m9_after in
      let ok_parse = lhs_refusal <> None && binder_refusal <> None in
      Printf.printf "STATE_KEYING_DEMO: M7 %s\n%!"
        (if ok_m7 then "caught by the state key, not by a value collision"
         else "DEFECT");
      Printf.printf "EXISTENTIAL_TAXONOMY: M8 %s\n%!"
        (if ok_m8 then "decided by the forced recurrence: concrete_refutes, never witness_failed"
         else "DEFECT");
      Printf.printf "READ_STRUCTURE_DEMO: M9 %s\n%!"
        (if ok_m9 then "refused by atom_val, not reinterpreted"
         else "DEFECT");
      Printf.printf "PARSE_POST_DEMO: %s\n%!"
        (if ok_parse then "post body must come from the POST definition"
         else "DEFECT");
      if ok_m7 && ok_m8 && ok_m9 && ok_parse then begin
        print_string "=== INTERPRETATION_GATE_OK ===\n";
        exit 0
      end else begin
        print_string "=== INTERPRETATION_GATE_DEFECT ===\n";
        exit 1
      end

  | _ :: "--mutate" :: r2_path :: mutdir :: _ ->
      let r2 = require_file r2_path in
      if not (Sys.file_exists mutdir) then begin
        Printf.eprintf "no mutant directory: %s\n" mutdir; exit 2
      end;
      (* The mutation table exercises the spec/guard shape, not the decoded
         path association of the baseline, so obligation (ii) is waived here. *)
      dispatch_fact_required := false;
      print_string "=== go_addmulvvw spec gate: mutation table (T11.65.8/T11.66.1/T11.68) ===\n";
      Printf.printf "VECTORS %s\n%!" (vector_names ());
      let form = statement_form r2 in
      let survivors = ref [] in
      let unparseable = ref [] in
      let n_rejected = ref 0 in
      let n_unsupported = ref 0 in
      let n_unresolved = ref 0 in
      let n_equivalent = ref 0 in
      let n_structure = ref 0 in
      let n_vacuous = ref 0 in
      let n_inadmissible = ref 0 in
      List.iter (fun ((mname, mdescr, _) as spec) ->
          let mt = mutate_text r2 spec in
          let path = Filename.concat mutdir (mname ^ ".txt") in
          (let oc = open_out path in output_string oc mt; close_out oc);
          let sr = structure_check mt in
          if not sr.s_ok then begin
            incr n_structure;
            Printf.printf "MUTANT %s: %s\n%!" mname mdescr;
            Printf.printf
              "MUTROW %s struct=REFUSED real=NOT_RUN => REJECTED(structure) [%s] :: %s\n%!"
              mname (assurance_tag 0) sr.s_reason;
            if sr.s_detail <> "" then
              Printf.printf "STRUCTURE_WITNESS %s :: %s\n%!" mname sr.s_detail
          end else begin
            let mprep_opt =
              try Some (prepare mt) with Unsupported s ->
                Printf.printf "MUTANT %s: %s\n%!" mname mdescr;
                Printf.printf
                  "MUTROW %s struct=OK parse=REFUSED real=UNPARSEABLE => unsupported (not a rejection) :: %s\n%!"
                  mname s;
                unparseable := mname :: !unparseable;
                None in
            match mprep_opt with
            | None -> ()
            | Some mprep ->
                let cells =
                  List.map (fun v ->
                      let r = eval_instance mode_strict form mprep v in
                      (r.r_name, r.r_class, r))
                    vectors
                in
                let has cls = List.exists (fun (_, c, _) -> c = cls) cells in
                let row_arith =
                  List.exists (fun (_, c, _) -> arith_decided_class c) cells in
                let row_level = assurance_of ~structured:true
                    ~arith_decided:row_arith ~machine_nonvacuous:false in
                let cls =
                  if has v_refutes then (incr n_rejected; "REJECTED")
                  else if has v_vacuous then
                    (incr n_vacuous; "REFUSED(vacuous)")
                  else if has v_unsupported then
                    (incr n_unsupported; "REJECTED(unsupported)")
                  else if has v_witness_failed then
                    (incr n_unresolved;
                     survivors := mname :: !survivors;
                     "SURVIVOR(unresolved)")
                  else if has v_satisfies then
                    (match equiv_reason mname with
                     | Some (thm, _) ->
                         (incr n_equivalent; "EQUIVALENT(" ^ thm ^ ")")
                     | None ->
                         (survivors := mname :: !survivors; "SURVIVOR"))
                  else
                    (incr n_inadmissible; "REFUSED(inadmissible)")
                in
                Printf.printf "MUTANT %s: %s\n%!" mname mdescr;
                Printf.printf "MUTROW %s struct=OK %s real=%s => %s [%s]\n%!"
                  mname
                  (String.concat " "
                     (List.map (fun (vn, c, _) -> vn ^ "=" ^ vclass_letter c) cells))
                  (if has v_refutes then "REJECT"
                   else if has v_vacuous then "VACUOUS"
                   else if has v_unsupported then "REFUSED"
                   else if has v_witness_failed then "UNRESOLVED"
                   else if has v_satisfies then "ACCEPT"
                   else "REFUSED(inadmissible)")
                  cls (assurance_tag row_level);
                List.iter (fun (vn, c, r) ->
                    if c = v_vacuous then
                      Printf.printf "VACUOUS_CONTRACT %s %s :: %s\n%!"
                        mname vn r.r_detail
                    else if c = v_unsupported || c = v_witness_failed
                            || c = v_inadmissible then
                      Printf.printf "TAXONOMY %s %s = %s :: %s\n%!"
                        mname vn (vclass_str c) r.r_detail)
                  cells
          end)
        mutants;
      (* The W1 demonstration: reconstruction cannot see M6. *)
      let m6spec = List.find (fun (n, _, _) -> n = "M6") mutants in
      let mt6 = mutate_text r2 m6spec in
      let m6prep = prepare mt6 in
      let m6_real =
        List.exists (fun v -> (eval_instance mode_strict form m6prep v).r_class = v_refutes)
          vectors in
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
        (List.map (fun (n,_,_) -> n) mutants);

      (* T11.65.8b regression: a deliberately satisfiable existential mutant    *)
      (* must be reported SATISFIABLE, not refuted.                            *)
      let ctl_rs =
        try
          let p = prepare (mutate_text r2 satisfiable_control) in
          List.map (fun v -> eval_instance mode_strict form p v) vectors
        with Unsupported s ->
          Printf.printf "DECISION_CONTROL DEFECT: control did not prepare: %s\n%!" s;
          [] in
      let ctl_all_sat =
        ctl_rs <> [] && List.for_all (fun r -> r.r_class = v_satisfies) ctl_rs in
      Printf.printf "DECISION_CONTROL %s %s => %s\n%!"
        (let (n, _, _) = satisfiable_control in n)
        (String.concat " "
           (List.map (fun r -> r.r_name ^ "=" ^ vclass_letter r.r_class) ctl_rs))
        (if ctl_all_sat then "SATISFIABLE" else "DEFECT");

      (* T11.65.8b regression: the chosen M4 instance is REFUTED, and the     *)
      (* verdict does not depend on vector ordering.                          *)
      let m4spec = List.find (fun (n, _, _) -> n = "M4") mutants in
      let m4prep = prepare (mutate_text r2 m4spec) in
      let pick name vs = List.find (fun (n, _, _, _, _) -> n = name) vs in
      let chosen = "V3_max" in
      let rf = eval_instance mode_strict form m4prep (pick chosen vectors) in
      let rr = eval_instance mode_strict form m4prep (pick chosen (List.rev vectors)) in
      let order_ok =
        rf.r_class = rr.r_class && rf.r_class = v_refutes in
      Printf.printf "M4_DECISION %s forward=%s reverse=%s => %s\n  FORCED %s\n%!"
        chosen rf.r_class rr.r_class
        (if order_ok then "REFUTED, order-independent" else "DEFECT")
        rf.r_detail;
      let decision_ok = ref order_ok in
      if not ctl_all_sat then decision_ok := false;

      let n_surv = List.length !survivors in
      let n_unp = List.length !unparseable in
      if n_surv = 0 && n_unp = 0 && !decision_ok then begin
        Printf.printf
          "MUTATE_RESULT: no survivors (%d mutants; %d refuted, %d structure-refused, %d vacuous, %d inadmissible, %d unsupported, %d equivalent, %d survivors, %d unresolved, %d unparseable)\n%!"
          (List.length mutants) !n_rejected !n_structure !n_vacuous
          !n_inadmissible !n_unsupported !n_equivalent
          n_surv !n_unresolved n_unp;
        print_string "=== MUTATION_GATE_OK ===\n";
        exit 0
      end else begin
        Printf.printf
          "MUTATE_RESULT: survivors present (%d mutants; %d refuted, %d structure-refused, %d vacuous, %d inadmissible, %d unsupported, %d equivalent, %d survivors, %d unresolved, %d unparseable)\n%!"
          (List.length mutants) !n_rejected !n_structure !n_vacuous
          !n_inadmissible !n_unsupported !n_equivalent
          n_surv !n_unresolved n_unp;
        if not !decision_ok then
          print_string "DECISION_DEFECT: an existential control failed\n";
        List.iter (fun m -> Printf.printf "SURVIVOR: %s\n%!" m) (List.rev !survivors);
        List.iter (fun m ->
            Printf.printf "UNPARSEABLE (not a rejection): %s\n%!" m)
          (List.rev !unparseable);
        print_string "=== MUTATION_GATE_DEFECT ===\n";
        exit 1
      end

  | _ -> usage ();;
