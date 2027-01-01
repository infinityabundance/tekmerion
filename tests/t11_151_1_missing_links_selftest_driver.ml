(* Driver for tests/t11_151_1_missing_links_selftest.sh.
 *
 * Checks (a)-(g) of the T11.151.1 missing-links brief in the real HOL
 * Light kernel.  All terms are abstract variables, generic widths and
 * small constants; no task, modulus, register or atom name appears.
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
let val_tm64 w =
  let theta = List.map (fun tv -> (finty 64, tv))
      (tyvars (get_const_type "val")) in
  mk_comb(mk_const("val", theta), w);;
let w0 = mk_comb(inst_word1 "word" 64, mk_numeral (num 0));;
let ilit k = bridge_int_lit (num k);;
let nlit k = mk_numeral (num k);;

(* (a) word_or x (word 0) simplification before unknown collection. *)
let xv = mk_var("x", w64);;
let or_zero = mk_comb(mk_comb(inst_word1 "word_or" 64, xv), w0);;
let th_a1 = FWD_MISSING_LINKS_CONV or_zero;;
ok "a_word_or_zero_right" (aconv (concl th_a1) (mk_eq(or_zero, xv)) && hyp_free th_a1);;
let or_zero_r = mk_comb(mk_comb(inst_word1 "word_or" 64, w0), xv);;
let th_a2 = FWD_MISSING_LINKS_CONV or_zero_r;;
ok "a_word_or_zero_left" (aconv (concl th_a2) (mk_eq(or_zero_r, xv)) && hyp_free th_a2);;
ok "a_word_or_zero_lemmas" (hyp_free FWD_WORD_OR_ZERO_L && hyp_free FWD_WORD_OR_ZERO_R);;

(* (b) plain-number <=/< assumptions lift to integer inequalities. *)
let th_b1 =
  fwd_lift_num_ineq_th
    (ASSUME (mk_binop `(<=):num->num->bool` (nlit 3) (nlit 7)));;
ok "b_num_le_lift"
  (match th_b1 with
   | Some th -> (match concl th with
       | Comb(Comb(Const("int_le",_), a), b) -> type_of a = `:int` && type_of b = `:int`
       | _ -> false)
   | None -> false);;
let th_b2 =
  fwd_lift_num_ineq_th
    (ASSUME (mk_binop `(<):num->num->bool` (nlit 2) (nlit 9)));;
ok "b_num_lt_lift"
  (match th_b2 with
   | Some th -> (match concl th with
       | Comb(Comb(Const("int_lt",_), a), _) -> type_of a = `:int`
       | _ -> false)
   | None -> false);;
let int_le_tm = mk_binop `(<=):int->int->bool` (ilit 1) (ilit 2);;
let th_b3 = fwd_lift_num_ineq_th (ASSUME int_le_tm);;
ok "b_int_passthrough"
  (match th_b3 with Some th -> aconv (concl th) int_le_tm | None -> false);;
ok "b_not_ineq_dropped"
  (fwd_lift_num_ineq_th (ASSUME (mk_eq(ilit 3, ilit 3))) = None);;

(* (c) borrow equation and next-borrow identification. *)
let qv = mk_var("q", w64);;
let th_c1 = SPEC qv (INST_TYPE [finty 64, `:N`] FWD_INT_VAL_WORD_SUB_ZERO_BORROW);;
let c1_lhs_ok =
  match concl th_c1 with
  | Comb(Comb(Const("=",_), l), r) ->
      type_of l = `:int` &&
      (match l with
       | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) ->
           (match w with
            | Comb(Comb(Const("word_sub",_), z), x0) ->
                (try Num.eq_num (dest_numeral (rand z)) (num 0) && aconv x0 qv
                 with _ -> false)
            | _ -> false)
       | _ -> false) &&
      type_of r = `:int`
  | _ -> false;;
ok "c_borrow_value_equation" (c1_lhs_ok && hyp_free th_c1);;
let th_c2 = SPEC qv (INST_TYPE [finty 64, `:N`] FWD_VAL_WORD_SUB_ZERO_POS);;
ok "c_next_borrow_same_atom"
  (hyp_free th_c2 &&
   (match concl th_c2 with
    | Comb(Comb(Const("=",_), _), r) ->
        aconv r (mk_binop `(<):num->num->bool` `0:num` (val_tm64 qv))
    | _ -> false));;
let qpos = mk_binop `(<):num->num->bool` `0:num` (val_tm64 qv);;
let th_c3 = SPEC qpos FWD_BITVAL_INT_EQ_ONE;;
ok "c_b_is_one_iff_q_positive"
  (hyp_free th_c3 && is_iff (concl th_c3));;

(* (d) word_ushr high/low split and tight subword bound. *)
let side32 = prove(`32 <= dimindex(:64)`,
  CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV));;
let th_d1 =
  MP (SPECL [qv; nlit 32] (INST_TYPE [finty 64, `:N`] FWD_VAL_DIVMOD_SUBWORD)) side32;;
ok "d_ushr_divmod_split"
  (hyp_free th_d1 && type_of (lhand (concl th_d1)) = `:int`);;
let th_d2 =
  MP (SPECL [qv; nlit 32] (INST_TYPE [finty 64, `:N`] FWD_VAL_SUBWORD_HI)) side32;;
ok "d_subword_tight_bound"
  (hyp_free th_d2 &&
   (match concl th_d2 with
    | Comb(Comb(Const("int_le",_), a), _) -> type_of a = `:int`
    | _ -> false));;

(* (e) step-wise composition equals the direct telescoping form. *)
let step_abstract = prove
 (`!(B:int) (p:int) (in0:int) (q0:int) (d0:int) (q1:int) (d1:int).
     B * (B * in0 - q0 * p + p * d0) - q1 * p + p * d1 =
     B * B * in0 - (B * q0 + q1) * p + p * (B * d0 + d1)`,
  REPEAT GEN_TAC THEN CONV_TAC INT_RING);;
ok "e_stepwise_two_step_matches_direct" (hyp_free step_abstract);;
let ovf_goal =
  mk_binop `(/\):bool->bool->bool`
    (mk_eq(mk_binop `(-):int->int->int`
       (mk_binop `(+):int->int->int`
          (mk_binop `(*):int->int->int` (ilit 16) (ilit 10))
          (ilit 11))
       (mk_binop `(*):int->int->int` (ilit 15) (ilit 11)), ilit 6))
    (mk_binop `(<):int->int->bool` (ilit 6) (ilit 11));;
let th_ovf = prove(ovf_goal, CONV_TAC INT_REDUCE_CONV);;
ok "e_stepwise_concrete_instance" (hyp_free th_ovf);;
ok "e_mask_link_lemma" (hyp_free FWD_VAL_AND_MASK_D && hyp_free FWD_VAL_AND_MASK_D_SYM);;

(* (f) real-input case filter. *)
let vx = mk_var("xr", `:int`);;
let vy = mk_var("yr", `:int`);;
let mkrow xs c = (xs, c);;
let bnd_zero_ten =
  [(vx, (Some (num 0), Some (num 10)));
   (vy, (Some (num 0), Some (num 10)))];;
let infeas_rows =
  [ mkrow [(vx, num 1)] (Num.minus_num (num 1));
    mkrow [(vx, num 1)] (Num.minus_num (num 2)) ];;
ok "f_filter_refuses_no_real_run"
  (fwd_case_real_fit ~samples:16 ~seed:1 infeas_rows bnd_zero_ten = false);;
let nonint_rows = [ mkrow [(vx, num 2)] (Num.minus_num (num 3)) ];;
let bnd_bin = [(vx, (Some (num 0), Some (num 1)))];;
ok "f_filter_refuses_non_integer_case"
  (fwd_case_real_fit ~samples:16 ~seed:1 nonint_rows bnd_bin = false);;
let feas_rows =
  [ mkrow [(vx, num 1)] (Num.minus_num (num 5));
    mkrow [(vx, num 1); (vy, num 1)] (Num.minus_num (num 7)) ];;
ok "f_filter_accepts_feasible_case"
  (fwd_case_real_fit ~samples:16 ~seed:1 feas_rows bnd_zero_ten = true);;
let bin_rows = [ mkrow [(vx, num 1)] (num 0) ];;
ok "f_filter_binary_case"
  (fwd_case_real_fit ~samples:16 ~seed:1 bin_rows bnd_bin = true);;

(* (g) overflow (csetm all-ones mask) and in >= p reduction. *)
let cb = mk_var("c", `:bool`);;
ok "g_csetm_mask_identity" (hyp_free FWD_CSETM_MASK && hyp_free FWD_CSETM_MASK2);;
ok "g_word_or_mask_overflow_branch"
  (hyp_free (ISPECL [cb; xv] (INST_TYPE [finty 64, `:N`] FWD_WORD_OR_MASK)) &&
   hyp_free (ISPECL [cb; xv] (INST_TYPE [finty 64, `:N`] FWD_WORD_OR_MASK_SYM)));;
ok "g_overflow_instance" (hyp_free th_ovf);;
let red_goal =
  mk_binop `(/\):bool->bool->bool`
    (mk_binop `(<):num->num->bool`
       (mk_binop `(-):num->num->num` (nlit 20) (nlit 11)) (nlit 11))
    (mk_binop `(<):num->num->bool`
       (mk_binop `(-):num->num->num` (nlit 20) (nlit 11)) (nlit 20));;
ok "g_in_ge_p_initial_reduction"
  (hyp_free (prove(red_goal, CONV_TAC NUM_REDUCE_CONV)));;
ok "g_split_limit_unchanged" (fwd_split_limit = 4);;

Printf.printf "T11_151_1_MISSING_LINKS_KERNEL checks=%d failures=%d\n%!" !checks !failures;;
