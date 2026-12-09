(* ------------------------------------------------------------------------- *)
(* tools/go_addmulvvw_concrete_gate.ml -- T11.63.4.1                          *)
(*                                                                           *)
(* A concrete-instance gate for the frozen Go `addMulVVW1024` statement.      *)
(*                                                                           *)
(* Why it exists.  The superseded statement (`go-addmulvvw-statement.txt`)    *)
(* passed every static dimension check but was still false: it wrote         *)
(* `bignum_from_memory (z,8 * 16)` / `(x,8 * 16)`, i.e. a LIMB count of 128, *)
(* while the routine only ever touches 16 limbs.  A static parser can see     *)
(* the mismatch in the count expression, but only an *evaluated instance*     *)
(* shows the statement is unsatisfiable.  This gate instantiates the          *)
(* postcondition's arithmetic with concrete vectors and reduces it in HOL     *)
(* with `NUM_REDUCE_CONV`; a statement that yields `false` on any admissible  *)
(* vector is refused.                                                        *)
(*                                                                           *)
(* What is instantiated.  `bignum_from_memory (a,k) s` is, in the s2n-bignum  *)
(* library, exactly                                                          *)
(*                                                                           *)
(*   nsum {i | i < k} (2 EXP (64 * i) * val(read (memory :> bytes64 ...)))    *)
(*                                                                           *)
(* so for a concrete memory its value is a finite sum of numeral products.    *)
(* The gate expands that sum with the statement's own limb count K (read      *)
(* from the statement text, e.g. `8 * 16` or `16`), evaluates each product    *)
(* and the total with `NUM_REDUCE_CONV`, and compares                        *)
(*                                                                           *)
(*   (sum_{i<K} 2^(64i) z'_i) + 2^W * c  =  (sum_{i<K} 2^(64i) z_i)          *)
(*                                        + (sum_{i<K} 2^(64i) x_i) * y       *)
(*                                                                           *)
(* where W is the statement's own carry weight (`2 EXP (64 * 16)`, W=1024).  *)
(* It also evaluates the per-limb recurrence conjuncts (`cc 0 = 0`,           *)
(* `cc window = c`, `z'_i + 2^64 cc_{i+1} = z_i + x_i y + cc_i`,             *)
(* `cc_{i+1} < 2^64`) on the same vector.                                    *)
(*                                                                           *)
(* The vectors.  A vector fixes the 16 written destination limbs, the 16      *)
(* in-window source limbs, any source limb *beyond* the window (which the     *)
(* routine never reads, but a too-large K does), and `y`.  `z'` and `cc` are  *)
(* derived by the true 16-limb recurrence, so the recurrence conjuncts hold    *)
(* for both revisions; the total is where the limb-count error shows.         *)
(*                                                                           *)
(*   V0_falsifier  z=0, x_0..15=0, x_16=1, y=1                               *)
(*                 -> written z'=0, c=0.  New K=16: X=0 so 0 = 0 (true).      *)
(*                    Old K=128: X=2^1024 so 0 = 2^1024 (FALSE).             *)
(*   V1_zero       all zero, y=0                         (true for both)      *)
(*   V2_single     z_0=3, x_0=2, y=5                     (true for both)      *)
(*   V3_max        z_i=x_i=2^64-1 (i<16), y=2^64-1       (true for both)      *)
(*   V4_carry      z_i=1, x_i=2^64-1 (i<16), y=2^64-1    (true for both)      *)
(*                                                                           *)
(* Modes.                                                                     *)
(*   ./gate.exe --selftest OLD NEW   reject OLD on V0, accept NEW on all.     *)
(*   ./gate.exe --freeze-check FILE  accept iff every vector is true.         *)
(*                                                                           *)
(* Run it only through `tools/run_go_addmulvvw_concrete_gate.sh`, which       *)
(* compiles/links/runs it under `tools/cap.sh 12G`.  No network, no proof.    *)
(*                                                                           *)
(* The vector fields are tuples, not a record: the camlp5 grammar shipped     *)
(* with this HOL image cannot parse a module-qualified type (`Z.t`) in a      *)
(* record field, so the types are left to inference.                         *)
(* ------------------------------------------------------------------------- *)

open Hol_lib;;

(* ------------------------------------------------------------------------- *)
(* Small string helpers (no Str dependency).                                  *)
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

(* Evaluate a small num expression with HOL itself and return its value.     *)
let eval_num_to_int expr =
  let th = NUM_REDUCE_CONV (parse_term expr) in
  dest_small_numeral (rhs (concl th));;

(* Reduce a closed bool term; true iff NUM_REDUCE_CONV yields `<=> T`.       *)
let eval_bool tm =
  let th = NUM_REDUCE_CONV tm in
  try ignore (EQT_ELIM th); true with _ -> false;;

(* Reduce a closed num term and return its decimal string.                   *)
let eval_num_to_string tm =
  let th = NUM_REDUCE_CONV tm in
  string_of_term (rhs (concl th));;

(* ------------------------------------------------------------------------- *)
(* Parse the statement's own dimensional quantities.                         *)
(* ------------------------------------------------------------------------- *)

type statement = {
  path : string;
  k_limbs : int;          (* bignum_from_memory limb count, e.g. 8*16 or 16 *)
  window : int;           (* per-limb recurrence bound, e.g. 16           *)
  weight_inner : string;  (* inner text of 2 EXP (64 * <inner>)           *)
  factor : string;        (* "2 EXP (64 * <inner>)" verbatim               *)
};;

let parse_statement path =
  let text = read_whole_file path in
  let kz_expr = capture_to_rparen text "bignum_from_memory (z," in
  let kx_expr = capture_to_rparen text "bignum_from_memory (x," in
  let kz = eval_num_to_int kz_expr in
  let kx = eval_num_to_int kx_expr in
  if kz <> kx then
    failwith (Printf.sprintf
      "%s: bignum_from_memory limb counts disagree: z=%d x=%d" path kz kx);
  let weight_inner = capture_to_rparen text "2 EXP (64 *" in
  let factor = "2 EXP (64 * " ^ weight_inner ^ ")" in
  let window = capture_int_after text "i < " in
  { path; k_limbs = kz; window; weight_inner; factor };;

(* ------------------------------------------------------------------------- *)
(* Concrete vectors and the true 16-limb recurrence.                         *)
(*                                                                           *)
(* A vector is (name, description, z-function, x-function, y).  The x        *)
(* function may be nonzero beyond the window; the routine never reads there, *)
(* but a statement with K > window does.                                     *)
(* ------------------------------------------------------------------------- *)

let base64 = Num.power_num (Num.num_of_int 2) (Num.num_of_int 64);;
let zmax = Num.sub_num base64 (Num.num_of_int 1);;
let zero = Num.num_of_int 0;;
let one = Num.num_of_int 1;;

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
];;

(* The routine's true semantics: z'_i = (z_i + x_i*y + cc_i) mod B and       *)
(* cc_{i+1} = (z_i + x_i*y + cc_i) div B, over the window.                   *)
let run_window window zf xf y =
  let cc = ref zero in
  let zout = Array.make window zero in
  for i = 0 to window - 1 do
    let t = Num.add_num (Num.add_num (zf i) (Num.mult_num (xf i) y)) !cc in
    zout.(i) <- Num.mod_num t base64;
    cc := Num.quo_num t base64
  done;
  (zout, !cc);;

(* ------------------------------------------------------------------------- *)
(* Terms.                                                                     *)
(* ------------------------------------------------------------------------- *)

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
              ^ " * " ^ Num.string_of_num y ^ " + " ^ Num.string_of_num cc.(i) ^ ")")
             :: ("(" ^ Num.string_of_num cc.(i + 1) ^ " < 2 EXP 64)") :: !parts
  done;
  String.concat " /\\ " (List.rev !parts);;

(* ------------------------------------------------------------------------- *)
(* Evaluate one vector against a statement.                                  *)
(* ------------------------------------------------------------------------- *)

type result = {
  total_ok : bool;
  recurrence_ok : bool;
  lhs : string;
  rhs : string;
};;

let eval_vector st (name, descr, zf, xf, y) =
  let zout, carry = run_window st.window zf xf y in
  let total_tm = parse_term (total_string st zf xf y zout carry) in
  let rec_tm = parse_term (recurrence_string st zf xf y zout carry) in
  let total_ok = eval_bool total_tm in
  let recurrence_ok = eval_bool rec_tm in
  let zout_at i = if i < Array.length zout then zout.(i) else zero in
  let k = st.k_limbs in
  let lhs_tm = parse_term
    ("(" ^ sum_string k (fun i -> zout_at i) ^ ")"
     ^ " + (" ^ st.factor ^ " * " ^ Num.string_of_num carry ^ ")") in
  let rhs_tm = parse_term
    ("(" ^ sum_string k (fun i -> zf i) ^ ")"
     ^ " + (" ^ sum_string k (fun i -> xf i) ^ ") * " ^ Num.string_of_num y) in
  ignore name; ignore descr;
  { total_ok;
    recurrence_ok;
    lhs = eval_num_to_string lhs_tm;
    rhs = eval_num_to_string rhs_tm };;

(* ------------------------------------------------------------------------- *)
(* Report.                                                                   *)
(* ------------------------------------------------------------------------- *)

let report_statement st =
  Printf.printf "GATE statement=%s K=%d window=%d factor=%s\n%!"
    st.path st.k_limbs st.window st.factor;
  let all_ok = ref true in
  List.iter (fun (name, descr, zf, xf, y) ->
      let r = eval_vector st (name, descr, zf, xf, y) in
      let ok = r.total_ok && r.recurrence_ok in
      if not ok then all_ok := false;
      Printf.printf
        "VEC %s total=%b recurrence=%b lhs=%s rhs=%s  [%s]\n%!"
        name r.total_ok r.recurrence_ok r.lhs r.rhs descr)
    vectors;
  Printf.printf "VERDICT %s = %s\n%!"
    st.path (if !all_ok then "ACCEPT" else "REJECT");
  !all_ok;;

(* The decisive falsifier, checked explicitly for the selftest.              *)
let falsifier_total_ok st =
  let r = eval_vector st (List.hd vectors) in
  r.total_ok;;

(* ------------------------------------------------------------------------- *)
(* CLI.                                                                      *)
(* ------------------------------------------------------------------------- *)

let usage () =
  prerr_endline
    "usage: gate.exe --selftest OLD NEW | --freeze-check FILE";
  exit 2;;

let () =
  let args = Array.to_list Sys.argv in
  match args with
  | _ :: "--selftest" :: old_path :: new_path :: _ ->
      let old_st = parse_statement old_path in
      let new_st = parse_statement new_path in
      print_string "=== go_addmulvvw concrete-instance gate (T11.63.4.1) ===\n";
      let old_ok = report_statement old_st in
      print_newline ();
      let new_ok = report_statement new_st in
      let old_falsifier = falsifier_total_ok old_st in
      let old_rejected = not old_ok in
      let new_accepted = new_ok in
      let falsifier_fires = not old_falsifier in
      Printf.printf
        "=== SELFTEST old=%s new=%s old_falsifier=%s ===\n%!"
        (if old_rejected then "REJECT" else "ACCEPT")
        (if new_accepted then "ACCEPT" else "REJECT")
        (if falsifier_fires then "FALSE" else "TRUE");
      if old_rejected && new_accepted && falsifier_fires then begin
        print_string "=== CONCRETE_GATE_OK ===\n";
        exit 0
      end else begin
        print_string "=== CONCRETE_GATE_FAILED ===\n";
        exit 1
      end
  | _ :: "--freeze-check" :: path :: _ ->
      let st = parse_statement path in
      print_string "=== go_addmulvvw concrete-instance gate (T11.63.4.1) ===\n";
      let ok = report_statement st in
      Printf.printf "=== FREEZE-CHECK %s = %s ===\n%!"
        path (if ok then "PASS" else "FAIL");
      exit (if ok then 0 else 1)
  | _ -> usage ();;
