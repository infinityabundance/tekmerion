(* Driver for tests/t11_151_2_stepwise_closure_selftest.sh.
 *
 * Kernel-checks generic, abstract instances of the T11.151.2 step-wise
 * closure mechanisms: (i) multi-step closure with saved per-step facts,
 * (ii) sign/borrow splits and carry-pair forcing, (iii) quotient overflow
 * (`csetm` all-ones) and `in >= p` initial reduction, (iv) the real-input
 * case filter, and (v) soundness (no extra hypotheses).  Every term uses
 * abstract variables, generic widths and small constants; no task, modulus,
 * register or atom name appears.
 *)
open Hol_lib;;

let failures = ref 0 and checks = ref 0;;
let ok name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin Printf.printf "FAIL %s\n%!" name; incr failures end;;
let num = Num.num_of_int;;
let finty bits = mk_finty (Num.num_of_int bits);;
let inst_word1 name bits =
  let theta = List.map (fun tv -> (finty bits, tv))
      (tyvars (get_const_type name)) in
  mk_const(name, theta);;
let hyp_free th = hyp th = [];;
let w64 = mk_type("word", [finty 64]);;
let xv = mk_var("x", w64);;
let iv s = mk_var(s, `:int`);;
let il k = bridge_int_lit (num k);;
let iadd a b = mk_binop `(+):int->int->int` a b;;
let isub a b = mk_binop `(-):int->int->int` a b;;
let imul a b = mk_binop `(*):int->int->int` a b;;
let ieq a b = mk_eq(a, b);;
let ile a b = mk_binop `(<=):int->int->bool` a b;;
let ilt a b = mk_binop `(<):int->int->bool` a b;;

(* Soundness helper: fwd_prove_imps yields a hyp-free implication whose
 * modus-ponens application has exactly the supplied hypotheses, and the
 * discharged theorem is closed. *)
let prove_from label ths goal =
  let imp = fwd_prove_imps label ths goal in
  let imp_closed = hyp imp = [] in
  let applied = List.fold_left (fun acc h -> MP acc h) imp ths in
  let exact =
    List.for_all (fun h ->
        List.exists (fun h2 -> aconv h (concl h2)) ths) (hyp applied) &&
    List.length (hyp applied) = List.length ths in
  let closed = List.fold_left (fun acc h -> DISCH (concl h) acc) applied ths in
  (closed, imp_closed && exact && hyp_free closed);;

(* (i) Multi-step (four-step) reduction closure with saved per-step facts.
 * Each step saves out = B*in - q*p + p*d and the composed output is the
 * direct four-step telescoping form. *)
let stepwise_compose = prove
 (`!(B:int) (p:int) (inw:int)
     (q0:int) (q1:int) (q2:int) (q3:int)
     (d0:int) (d1:int) (d2:int) (d3:int).
    B*(B*(B*(B*inw - q0*p + p*d0) - q1*p + p*d1) - q2*p + p*d2)
      - q3*p + p*d3 =
    B*B*B*B*inw
      - (B*B*B*q0 + B*B*q1 + B*q2 + q3)*p
      + p*(B*B*B*d0 + B*B*d1 + B*d2 + d3)`,
  REPEAT GEN_TAC THEN CONV_TAC INT_RING);;
ok "i_stepwise_four_step_composition" (hyp_free stepwise_compose);;

let step_saved_neg_ge = INT_ARITH
  `!(p:int) (r:int). &0 < p /\ --p <= r /\ r < &0 ==> &0 <= r + p`;;
let step_saved_neg_lt = INT_ARITH
  `!(p:int) (r:int). &0 < p /\ r < &0 ==> r + p < p`;;
let step_saved_pos = INT_ARITH
  `!(p:int) (r:int). &0 < p /\ &0 <= r /\ r < p ==> &0 <= r /\ r < p`;;
ok "i_stepwise_negative_sign_adds_p_ge" (hyp_free step_saved_neg_ge);;
ok "i_stepwise_negative_sign_adds_p_lt" (hyp_free step_saved_neg_lt);;
ok "i_stepwise_nonnegative_sign_ge" (hyp_free step_saved_pos);;

(* Saved output relation substituted into the next step's input premise. *)
let bv = iv "B";;
let pv = iv "p";;
let inw = iv "inw";;
let q0 = iv "q0";;
let d0 = iv "d0";;
let out0 = iv "out0";;
let saved_eq = ieq out0 (iadd (isub (imul bv inw) (imul q0 pv)) (imul pv d0));;
let saved_lt =
  ile (iadd (isub (imul bv inw) (imul q0 pv)) (imul pv d0))
      (isub pv (il 1));;
let next_goal = ilt out0 pv;;
let h_eq = ASSUME saved_eq;;
let h_lt = ASSUME saved_lt;;
let saved_imp = fwd_prove_imps "t11_151_2_saved" [h_eq; h_lt] next_goal;;
let saved_applied = MP (MP saved_imp h_eq) h_lt;;
ok "i_saved_fact_transfers_to_next_lt"
  (hyp_free saved_imp &&
   List.for_all (fun h ->
       List.exists (fun h2 -> aconv h (concl h2)) [h_eq; h_lt])
     (hyp saved_applied));;

(* (ii) Sign/borrow splits and carry-pair forcing.
 * Two carries in {0,1} force the mask equation m = (B-1)*(c1-c2); all four
 * sign cases are discharged through the guarded implication prover and
 * combined with FWD_INT_BINARY_CASES / DISJ_CASES. *)
let bm = iv "bm";;
let c1 = iv "c1m";;
let c2 = iv "c2m";;
let mm = iv "mm";;
let um = iv "um";;
let vm = iv "vm";;
let row1 = ieq mm (iadd (imul bm c1) (isub um vm));;
let row2 = ieq (isub um vm) (iadd (isub (isub (il 0) (imul bm c2)) c1) c2);;
let mask_goal = ieq mm (imul (isub bm (il 1)) (isub c1 c2));;
let branch_th v1 v2 =
  let ths = [ASSUME row1; ASSUME row2;
             ASSUME (ieq c1 (il v1)); ASSUME (ieq c2 (il v2))] in
  prove_from (Printf.sprintf "t11_151_2_carry_%d_%d" v1 v2) ths mask_goal;;
let b00, ok00 = branch_th 0 0;;
let b01, ok01 = branch_th 0 1;;
let b10, ok10 = branch_th 1 0;;
let b11, ok11 = branch_th 1 1;;
ok "ii_carry_split_guarded_prover_sound"
  (ok00 && ok01 && ok10 && ok11 &&
   hyp_free b00 && hyp_free b01 && hyp_free b10 && hyp_free b11);;
let apply_branch b h1 h2 hc1 hc2 =
  MP (MP (MP (MP b hc2) hc1) h2) h1;;
let hrow1 = ASSUME row1;;
let hrow2 = ASSUME row2;;
let hlo1 = ASSUME (ile (il 0) c1);;
let hhi1 = ASSUME (ile c1 (il 1));;
let hlo2 = ASSUME (ile (il 0) c2);;
let hhi2 = ASSUME (ile c2 (il 1));;
let d1 = MP (SPEC c1 FWD_INT_BINARY_CASES) (CONJ hlo1 hhi1);;
let d2 = MP (SPEC c2 FWD_INT_BINARY_CASES) (CONJ hlo2 hhi2);;
let branch_c1 v1 =
  let h10 = ASSUME (ieq c1 (il v1)) in
  let left = apply_branch (if v1 = 0 then b00 else b10) hrow1 hrow2 h10
      (ASSUME (ieq c2 (il 0))) in
  let right = apply_branch (if v1 = 0 then b01 else b11) hrow1 hrow2 h10
      (ASSUME (ieq c2 (il 1))) in
  DISJ_CASES d2 left right;;
let carry_mask_raw = DISJ_CASES d1 (branch_c1 0) (branch_c1 1);;
let carry_allowed =
  [row1; row2; ile (il 0) c1; ile c1 (il 1); ile (il 0) c2; ile c2 (il 1)];;
ok "ii_carry_pair_forces_mask_identity"
  (aconv (concl carry_mask_raw) mask_goal &&
   List.for_all (fun h -> List.exists (aconv h) carry_allowed)
     (hyp carry_mask_raw));;
let carry_mask_th =
  List.fold_left (fun acc tm -> DISCH tm acc) carry_mask_raw carry_allowed;;
ok "ii_carry_pair_mask_closed_sound" (hyp_free carry_mask_th);;

(* Fixed carry pair (c1 = c2 = 1) collapses the mask to zero. *)
let fixed_mask = INT_ARITH
  `!(B:int). (B - &1) * (&1 - &1) = &0`;;
ok "ii_fixed_carry_pair_mask_zero" (hyp_free fixed_mask);;

(* Borrow/carry split compatibility with the bitval case rule. *)
ok "ii_binary_case_rule_hyp_free" (hyp_free FWD_INT_BINARY_CASES);;
ok "ii_guard_and_links_present"
  (hyp_free FWD_INT_VAL_WORD_SUB_BORROW &&
   hyp_free FWD_VAL_WORD_SUB_ZERO_POS &&
   hyp_free FWD_VAL_AND_MASK_D && hyp_free FWD_VAL_AND_MASK_D_SYM);;

(* (iii) Overflow (csetm all-ones quotient) and in >= p initial reduction. *)
let cb = mk_var("c", `:bool`);;
let csetm_mask = SPEC cb (INST_TYPE [finty 64, `:N`] FWD_CSETM_MASK);;
let csetm_mask2 = SPEC cb (INST_TYPE [finty 64, `:N`] FWD_CSETM_MASK2);;
ok "iii_csetm_all_ones_mask_hyp_free"
  (hyp_free csetm_mask && hyp_free csetm_mask2);;
let or_mask = SPECL [cb; xv] (INST_TYPE [finty 64, `:N`] FWD_WORD_OR_MASK);;
let or_mask_sym =
  SPECL [cb; xv] (INST_TYPE [finty 64, `:N`] FWD_WORD_OR_MASK_SYM);;
ok "iii_overflow_word_or_mask_hyp_free"
  (hyp_free or_mask && hyp_free or_mask_sym);;
let in_ge_p_ge = INT_ARITH
  `!(p:int) (inw:int). &0 < p /\ p <= inw ==> &0 <= inw - p`;;
let in_ge_p_lt = INT_ARITH
  `!(p:int) (inw:int). p <= inw /\ inw < p + p ==> inw - p < p`;;
ok "iii_in_ge_p_initial_reduction_lower" (hyp_free in_ge_p_ge);;
ok "iii_in_ge_p_initial_reduction_upper" (hyp_free in_ge_p_lt);;
let overflow_fixed_zero = prove
  (`!(B:int). (B - &1) * (&1 - &1) = &0`,
   GEN_TAC THEN CONV_TAC INT_RING);;
ok "iii_overflow_all_ones_mask_zero" (hyp_free overflow_fixed_zero);;

(* (iv) Real-input case filter (generic concrete integer sampling). *)
let vx = mk_var("xr", `:int`);;
let vy = mk_var("yr", `:int`);;
let mkrow xs c = (xs, c);;
let bnd_zero_ten =
  [(vx, (Some (num 0), Some (num 10)));
   (vy, (Some (num 0), Some (num 10)))];;
let infeas_rows =
  [ mkrow [(vx, num 1)] (Num.minus_num (num 1));
    mkrow [(vx, num 1)] (Num.minus_num (num 2)) ];;
ok "iv_filter_refuses_no_real_run"
  (fwd_case_real_fit ~samples:16 ~seed:1 infeas_rows bnd_zero_ten = false);;
let nonint_rows = [ mkrow [(vx, num 2)] (Num.minus_num (num 3)) ];;
let bnd_bin = [(vx, (Some (num 0), Some (num 1)))];;
ok "iv_filter_refuses_non_integer_case"
  (fwd_case_real_fit ~samples:16 ~seed:1 nonint_rows bnd_bin = false);;
let feas_rows =
  [ mkrow [(vx, num 1)] (Num.minus_num (num 5));
    mkrow [(vx, num 1); (vy, num 1)] (Num.minus_num (num 7)) ];;
ok "iv_filter_accepts_feasible_case"
  (fwd_case_real_fit ~samples:16 ~seed:1 feas_rows bnd_zero_ten = true);;
let bin_rows = [ mkrow [(vx, num 1)] (num 0) ];;
ok "iv_filter_binary_case"
  (fwd_case_real_fit ~samples:16 ~seed:1 bin_rows bnd_bin = true);;

(* (v) Soundness: all closed theorems above have no hypotheses, and the
 * split-step prover keeps hypotheses exact; split limit remains 4. *)
ok "v_all_closed_theorems_hyp_free"
  (hyp_free stepwise_compose && hyp_free step_saved_neg_ge &&
   hyp_free step_saved_neg_lt && hyp_free step_saved_pos &&
   hyp_free saved_imp && hyp_free carry_mask_th &&
   hyp_free fixed_mask && hyp_free in_ge_p_ge &&
   hyp_free in_ge_p_lt && hyp_free overflow_fixed_zero &&
   hyp_free FWD_INT_BINARY_CASES && hyp_free FWD_CSETM_MASK &&
   hyp_free FWD_CSETM_MASK2 && hyp_free FWD_WORD_OR_MASK &&
   hyp_free FWD_WORD_OR_MASK_SYM);;
ok "v_stepwise_split_limit_unchanged" (fwd_split_limit = 4);;

Printf.printf "T11_151_2_STEPWISE_KERNEL checks=%d failures=%d\n%!" !checks !failures;;
