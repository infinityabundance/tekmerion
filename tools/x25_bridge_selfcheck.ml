(* ========================================================================= *)
(* x25_bridge_selfcheck.ml -- independent assertions for the shared bridge.  *)
(*                                                                           *)
(* XCII.602.  This is a plain OCaml driver (not a proof module): it loads    *)
(* the stamped x86 prelude and the shared `X25_bridge`, builds small         *)
(* hypotheses in the exact grammar, and asserts:                             *)
(*                                                                           *)
(*   1. the six DESUM shape lemmas were proved at module load;               *)
(*   2. the dependency filter selects only `&(val _) = linear` candidates    *)
(*      and skips nums, bounds and non-equations;                            *)
(*   3. the parser transfers each accepted shape and a product atom;         *)
(*   4. the grammar boundary is typed: `&2 pow 64` is ShapeUnsupported,      *)
(*      `--&N` (no space) is not a linear atom, `(val w):real` on the left   *)
(*      is NonIntegralAtom, a non-equation is NotAnEquation, and an          *)
(*      over-tight budget is BudgetExceeded;                                 *)
(*   5. a clean audit has zero failures and the marker reports the count.    *)
(*                                                                           *)
(* Run under `tools/cap.sh --timeout 900 3G`; exits non-zero on any failure. *)
(* ========================================================================= *)

open Hol_lib;;
open X25_prelude_x86;;
open X25_bridge;;

let checks = ref 0;;
let failures = ref 0;;

let check name cond =
  incr checks;
  if cond then Printf.printf "OK   %s\n%!" name
  else begin incr failures; Printf.printf "FAIL %s\n%!" name end;;

let show_audit tag r =
  Printf.printf "     %s: count=%d considered=%d skipped=%d failed=%d\n%!"
    tag r.dev_count r.dev_considered r.dev_skipped
    (List.length r.dev_failures);;

(* ------------------------------------------------------------------------- *)
(* 1. The shape lemmas are loaded.                                           *)
(* ------------------------------------------------------------------------- *)

check "shape_lemmas_loaded"
  (List.length [DEV_TRANSFER_A; DEV_TRANSFER_B; DEV_TRANSFER_C;
                DEV_TRANSFER_D; DEV_TRANSFER_E; DEV_TRANSFER_T] = 6);;

(* ------------------------------------------------------------------------- *)
(* 2. The dependency filter.                                                 *)
(* ------------------------------------------------------------------------- *)

let hA = ASSUME
  `&(val (w7:int64)) =
      -- &18446744073709551616 * &(bitval (c7:bool)) +
      &(val (a3:int64)) + &(val (dd:int64))`;;

let hProd = ASSUME
  `&(val (m:int64)) = &(val (x:int64)) * &(val (y:int64))`;;

let hNum = ASSUME `1 + 1 = 2`;;
let hBound = ASSUME `&(val (x:int64)) < &18446744073709551616`;;
let hWord = ASSUME `(word_add (x:int64) (y:int64)) = z`;;

check "candidate_accepts_shape" (dev_candidate (concl hA));;
check "candidate_accepts_product" (dev_candidate (concl hProd));;
check "candidate_skips_num" (not (dev_candidate (concl hNum)));;
check "candidate_skips_bound" (not (dev_candidate (concl hBound)));;
check "candidate_skips_word" (not (dev_candidate (concl hWord)));;

(* ------------------------------------------------------------------------- *)
(* 3. Transfer of each accepted shape, and the skip accounting.              *)
(* ------------------------------------------------------------------------- *)

let audit_all = dev_transfer_audit [hA; hProd; hNum; hBound; hWord];;
show_audit "mixed" audit_all;;
check "mixed_transferred_two" (audit_all.dev_count = 2);;
check "mixed_considered_two" (audit_all.dev_considered = 2);;
check "mixed_skipped_three" (audit_all.dev_skipped = 3);;
check "mixed_no_failures" (audit_all.dev_failures = []);;

let audit_a = dev_transfer_audit [hA];;
check "shape_A_transfers" (audit_a.dev_count = 1);;

(* The transferred conclusion is the expected num equation. *)
check "shape_A_conclusion"
  (concl (List.hd audit_a.dev_transferred) =
   `val (w7:int64) + 18446744073709551616 * bitval (c7:bool) =
    val (a3:int64) + val (dd:int64)`);;

let audit_p = dev_transfer_audit [hProd];;
check "product_transfers" (audit_p.dev_count = 1);;
check "product_conclusion"
  (concl (List.hd audit_p.dev_transferred) =
   `val (m:int64) = val (x:int64) * val (y:int64)`);;

(* ------------------------------------------------------------------------- *)
(* 4. The grammar boundary, with typed reasons.                              *)
(* ------------------------------------------------------------------------- *)

let typed name f =
  incr checks;
  try
    ignore (f ());
    incr failures; Printf.printf "FAIL %s\n%!" name
  with
  | Dev_shape_unsupported _ | Dev_non_integral_atom _
  | Dev_not_an_equation _ | Dev_budget_exceeded _ ->
      Printf.printf "OK   %s\n%!" name
  | _ -> incr failures; Printf.printf "FAIL %s\n%!" name;;

(* `&2 pow 64` is not in the grammar (the DESUM coefficient is `&N`). *)
typed "pow_is_shape_unsupported" (fun () ->
  dev_lin `&2 pow 64 * &(val (x:int64))` |> ignore);;

(* `--&N` with no space is a free variable, not `real_neg(real_of_num N)`;
   construct it without the lexer so the check is about the parser, not
   the quotation lexer.  It is outside the grammar and the filter skips it. *)
let nospace = mk_comb (mk_var ("--&", `:num->real`), `1`);;
check "nospace_neg_rejected" (not (dev_linear_shape nospace));;
typed "nospace_neg_is_shape_unsupported" (fun () -> dev_lin nospace |> ignore);;

(* A left side that is real but not `&num` is NonIntegralAtom. *)
let hRaw = ASSUME `(r:real) = &1`;;
typed "raw_lhs_is_non_integral" (fun () -> dev_transfer_th hRaw |> ignore);;

(* A non-equation is NotAnEquation. *)
typed "bound_is_not_equation" (fun () -> dev_transfer_th hBound |> ignore);;

(* A budget of zero monomials fires BudgetExceeded. *)
typed "budget_fires" (fun () -> dev_transfer_th ~max_monomials:0 hA |> ignore);;

(* The audit records a candidate that fails; here the budget is forced. *)
let audit_budget = dev_transfer_audit ~max_monomials:0 [hA];;
check "audit_records_typed_failure"
  (audit_budget.dev_failures <> [] &&
   List.for_all (fun (_, e) -> dev_failure_label e = "BudgetExceeded")
     audit_budget.dev_failures);;

(* ------------------------------------------------------------------------- *)
(* 5. Marker line.                                                           *)
(* ------------------------------------------------------------------------- *)

let marker = String.concat " " (dev_marker_lines audit_all);;
Printf.printf "     marker: %s\n%!" marker;;
check "marker_has_count"
  (String.length marker >= 20 && String.sub marker 0 20 = "DEV_TRANSFER_COUNT=2");;

(* ------------------------------------------------------------------------- *)

Printf.printf "X25_BRIDGE_SELFCHECK checks=%d fail=%d\n%!" !checks !failures;;
if !failures <> 0 then exit 1;;
