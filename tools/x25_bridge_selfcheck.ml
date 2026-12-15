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
(*   4. the grammar boundary is typed: exact numeral powers (`&2 pow 64`,   *)
(*      `&(2 EXP 64)`, `&N pow M`) transfer and emit the exact numeral; a     *)
(*      non-numeral power, `--&N` (no space), `(val w):real` on the left, a   *)
(*      non-equation, and an over-tight budget remain typed failures;         *)
(*   5. a clean audit has zero failures and the marker reports the count;    *)
(*   6. XCII.606: goal-directed closure selects a minimal subset; the parse   *)
(*      budget fires during parsing; identities are stable across reordering *)
(*      and derived from content; irrelevant and unsupported are distinct;   *)
(*      contribution to the target closure/unused is recorded and printed.   *)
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

let starts_with prefix s =
  let n = String.length prefix in
  String.length s >= n && String.sub s 0 n = prefix;;

let contains s sub =
  let n = String.length s and m = String.length sub in
  let rec go i =
    if i + m > n then false
    else if String.sub s i m = sub then true
    else go (i + 1)
  in
  go 0;;

let outcome_for id audit =
  List.find (fun out -> out.dev_outcome_id = id) audit.dev_outcomes;;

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

(* XCII.645: exact numeral powers are numeral atoms and linearize to their
   evaluated `num` value. *)
let hPow64 = ASSUME
  `&(val (wp:int64)) =
      &2 pow 64 * &(val (xp:int64)) + &(val (yp:int64))`;;
check "candidate_accepts_pow64" (dev_candidate (concl hPow64));;
let audit_pow64 = dev_transfer_audit [hPow64];;
show_audit "pow64" audit_pow64;;
check "pow64_transfers"
  (audit_pow64.dev_count = 1 && audit_pow64.dev_failures = []);;
check "pow64_exact_num_conclusion"
  (concl (List.hd audit_pow64.dev_transferred) =
   `val (wp:int64) = 18446744073709551616 * val (xp:int64) + val (yp:int64)`);;

let hPowGen = ASSUME
  `&(val (wg:int64)) = &3 pow 4 * &(val (xg:int64)) + &1`;;
let audit_pow_gen = dev_transfer_audit [hPowGen];;
check "general_pow_transfers"
  (audit_pow_gen.dev_count = 1 &&
   concl (List.hd audit_pow_gen.dev_transferred) =
   `val (wg:int64) = 81 * val (xg:int64) + 1`);;

let hExp64 = ASSUME
  `&(val (we:int64)) = &(2 EXP 64) * &(val (xe:int64))`;;
let audit_exp64 = dev_transfer_audit [hExp64];;
check "exp64_transfers"
  (audit_exp64.dev_count = 1 &&
   concl (List.hd audit_exp64.dev_transferred) =
   `val (we:int64) = 18446744073709551616 * val (xe:int64)`);;

let hPowNeg = ASSUME
  `&(val (wn:int64)) =
      --(&2 pow 64) * &(bitval (cn:bool)) + &(val (xn:int64))`;;
let audit_pow_neg = dev_transfer_audit [hPowNeg];;
check "negative_pow_factor_transfers"
  (audit_pow_neg.dev_count = 1 &&
   concl (List.hd audit_pow_neg.dev_transferred) =
   `val (wn:int64) + 18446744073709551616 * bitval (cn:bool) =
    val (xn:int64)`);;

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

(* A power of a non-numeral base/exponent stays outside the grammar. *)
check "non_numeral_pow_base_is_shape_unsupported"
  (try
     ignore (dev_lin `&(val (x:int64)) pow 4`); false
   with Dev_shape_unsupported _ -> true | _ -> false);;
check "non_numeral_pow_product_is_shape_unsupported"
  (try
     ignore (dev_lin `&(val (x:int64)) pow 4 * &(val (y:int64))`); false
   with Dev_shape_unsupported _ -> true | _ -> false);;
check "variable_exp_is_shape_unsupported"
  (try
     ignore (dev_lin `&(2 EXP (n:num))`); false
   with Dev_shape_unsupported _ -> true | _ -> false);;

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
check "power_budget_fires"
  (try
     ignore (dev_transfer_th ~max_monomials:0 hPow64); false
   with Dev_budget_exceeded n -> n = 0 | _ -> false);;

(* The audit records a candidate that fails; here the budget is forced. *)
let audit_budget = dev_transfer_audit ~max_monomials:0 [hA];;
check "audit_records_typed_failure"
  (audit_budget.dev_failures <> [] &&
   List.for_all (fun (_, e) -> dev_failure_label e = "BudgetExceeded")
     audit_budget.dev_failures);;

(* ------------------------------------------------------------------------- *)
(* 4b. XCII.606: goal-directed closure, incremental budget, stable ids,       *)
(*     irrelevant vs unsupported, and certified contribution.                *)
(* ------------------------------------------------------------------------- *)

let hG1 = ASSUME `&(val (wg:int64)) = &(val (ag:int64)) + &1`;;
let hG2 = ASSUME `&(val (ag:int64)) = &(val (bg:int64)) + &1`;;
let hG3 = ASSUME `&(val (qg:int64)) = &(val (pg:int64)) + &1`;;
let hBack = ASSUME `&(val (zg:int64)) = &(val (wg:int64))`;;
let targetG = `val (wg:int64) = val (bg:int64) + 2`;;

let clG = dev_dependency_closure targetG [hG3; hG1; hG2];;
check "closure_selects_minimal_subset"
  (List.length clG.dev_closure_ths = 2 &&
   List.exists (fun th -> concl th = concl hG1) clG.dev_closure_ths &&
   List.exists (fun th -> concl th = concl hG2) clG.dev_closure_ths &&
   not (List.exists (fun th -> concl th = concl hG3) clG.dev_closure_ths) &&
   not clG.dev_closure_truncated);;
check "closure_target_atoms_match"
  (List.map string_of_term clG.dev_closure_target_atoms =
   List.map string_of_term (dev_atoms targetG));;

let audit_goal = dev_transfer_audit ~target:targetG [hG3; hG1; hG2];;
check "goal_audit_transfers_closure" (audit_goal.dev_count = 2);;
check "goal_audit_irrelevant_outside_closure" (audit_goal.dev_irrelevant = 1);;
let outG3 = outcome_for (dev_fact_id (concl hG3)) audit_goal;;
check "grammar_valid_outside_closure_is_irrelevant"
  (outG3.dev_outcome_status = "irrelevant" &&
   outG3.dev_outcome_supported = true &&
   outG3.dev_outcome_in_closure = false);;
check "goal_audit_contributing"
  (audit_goal.dev_contributing = 2 && audit_goal.dev_unused = 0);;

(* XCII.612: the live tactics keep the grammar-complete transfer set while the
   closure still reports the outside-closure fact as outside/unused. *)
let audit_goal_all =
  dev_transfer_audit ~target:targetG ~transfer_outside_closure:true
    [hG3; hG1; hG2];;
let outG3all = outcome_for (dev_fact_id (concl hG3)) audit_goal_all;;
check "outside_closure_transfer_keeps_count"
  (audit_goal_all.dev_count = 3 && audit_goal_all.dev_irrelevant = 0 &&
   outG3all.dev_outcome_status = "transferred" &&
   outG3all.dev_outcome_in_closure = false &&
   outG3all.dev_outcome_contribution = ["outside-closure"] &&
   audit_goal_all.dev_unused = 1);;
check "contribution_record_present"
  (List.for_all
     (fun out ->
        out.dev_outcome_status <> "transferred" ||
        out.dev_outcome_contribution <> [])
     audit_goal.dev_outcomes);;
check "contribution_target_feed"
  (List.exists
     (fun out ->
        out.dev_outcome_status = "transferred" &&
        List.exists (starts_with "target:") out.dev_outcome_contribution)
     audit_goal.dev_outcomes);;

let audit_back = dev_transfer_audit ~target:targetG [hBack; hG1; hG2];;
let outBack = outcome_for (dev_fact_id (concl hBack)) audit_back;;
check "unused_contribution_reported"
  (audit_back.dev_count = 3 && audit_back.dev_contributing = 2 &&
   audit_back.dev_unused = 1 &&
   outBack.dev_outcome_status = "transferred" &&
   outBack.dev_outcome_contribution = ["unused"]);;

(* Incremental parse budget: the second monomial crosses the cap before the
   later, unsupported `ri` term is visited.  The old post-parse check would
   have reported ShapeUnsupported from `ri` instead. *)
let incrTerm = `&(val (ai:int64)) + &(val (bi:int64)) + (ri:real)`;;
check "incremental_budget_stops_before_later_shape_error"
  (try
     ignore (dev_lin ~max_monomials:1 incrTerm); false
   with
   | Dev_budget_exceeded n -> n = 1
   | _ -> false);;
check "incremental_transfer_budget_is_budget"
  (try
     ignore (dev_transfer_th ~max_monomials:1 hA); false
   with
   | Dev_budget_exceeded n -> n = 1
   | _ -> false);;

(* Stable identities: content-derived, distinct, and invariant under reordering
   of the assumption list (failure tags are compared instead of indices). *)
let idA = dev_fact_id (concl hA);;
let idP = dev_fact_id (concl hProd);;
check "stable_fact_ids_distinct" (idA <> idP);;
let fail_tags1 =
  List.map fst (dev_transfer_audit ~max_monomials:0 [hA; hProd]).dev_failures;;
let fail_tags2 =
  List.map fst (dev_transfer_audit ~max_monomials:0 [hProd; hA]).dev_failures;;
check "stable_fact_ids_reorder_invariant" (fail_tags1 = List.rev fail_tags2);;
check "fact_ids_not_candidate_indices"
  (List.for_all (fun s -> not (String.contains s '#')) fail_tags1);;

(* Irrelevant vs unsupported: `hRaw` is a real equation outside the grammar
   (NonIntegralAtom); `hNum`/`hBound`/`hWord` are a different domain. *)
let audit_cls = dev_transfer_audit [hA; hRaw; hNum; hBound; hWord];;
check "irrelevant_unsupported_distinguished"
  (audit_cls.dev_count = 1 && audit_cls.dev_considered = 1 &&
   audit_cls.dev_skipped = 4 && audit_cls.dev_irrelevant = 3 &&
   audit_cls.dev_unsupported = 1 && audit_cls.dev_failures = []);;
let outRaw = outcome_for (dev_fact_id (concl hRaw)) audit_cls;;
check "unsupported_keeps_typed_label"
  (outRaw.dev_outcome_status = "unsupported" &&
   outRaw.dev_outcome_supported = false &&
   outRaw.dev_outcome_failure_label = "NonIntegralAtom" &&
   String.length outRaw.dev_outcome_failure_detail > 0);;
check "unsupported_failure_record"
  (List.exists (fun (_, e) -> dev_failure_label e = "NonIntegralAtom")
     audit_cls.dev_unsupported_failures);;
let outNum = outcome_for (dev_fact_id (concl hNum)) audit_cls;;
check "irrelevant_status"
  (outNum.dev_outcome_status = "irrelevant" &&
   outNum.dev_outcome_supported = false);;

(* ------------------------------------------------------------------------- *)
(* 5. Marker line (historical fields preserved, new fields additive).        *)
(* ------------------------------------------------------------------------- *)

let marker = String.concat " " (dev_marker_lines audit_all);;
Printf.printf "     marker: %s\n%!" marker;;
check "marker_has_count"
  (String.length marker >= 20 && String.sub marker 0 20 = "DEV_TRANSFER_COUNT=2");;

let goal_lines = dev_marker_lines audit_goal;;
let goal_bridge =
  List.find (starts_with "DEV_TRANSFER_BRIDGE ") goal_lines;;
check "marker_existing_fields_ordered"
  (starts_with
     "DEV_TRANSFER_BRIDGE count=2 considered=3 skipped=0 failed=0 failures=[]"
     goal_bridge);;
check "marker_additive_fields"
  (contains goal_bridge
     " irrelevant=1 unsupported=0 contributing=2 unused=0");;
check "marker_contribution_line"
  (List.exists
     (fun s ->
        starts_with "DEV_TRANSFER_CONTRIBUTION target=[" s &&
        contains s "contributing=2 unused=0")
     goal_lines);;
let cls_lines = dev_marker_lines audit_cls;;
check "marker_unsupported_line"
  (List.exists (starts_with "DEV_TRANSFER_UNSUPPORTED count=1 ") cls_lines);;

(* ------------------------------------------------------------------------- *)

Printf.printf "X25_BRIDGE_SELFCHECK checks=%d fail=%d\n%!" !checks !failures;;
if !failures <> 0 then exit 1;;
