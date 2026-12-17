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
    if word_ule pw x then word_sub x pw else x`;;

let ref_fwd_iter = define
 `(ref_fwd_iter 0 (pw:W word) (x:W word) = ref_fwd_norm pw x) /\
  (ref_fwd_iter (SUC c) pw x =
     ref_add pw (ref_fwd_iter c pw x) (ref_fwd_norm pw x))`;;

let FWD_EXP_HALF = prove
 (`!n. 1 <= n ==> 2 EXP n = 2 * 2 EXP (n - 1)`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `2 EXP n = 2 EXP ((n - 1) + 1)`
    (fun th -> REWRITE_TAC[th]) THENL
   [ AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[EXP_ADD; EXP_1] THEN ARITH_TAC);;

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
     MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ]);;

let FWD_SUC_SUC_MUL = prove
 (`!c x:num. SUC (SUC c) * x = (SUC c * x) + x`,
  REWRITE_TAC[ADD1; RIGHT_ADD_DISTRIB; MULT_CLAUSES]);;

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
     REWRITE_TAC[MOD_ADD_MOD; FWD_SUC_SUC_MUL] THEN REFL_TAC ]);;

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
  ASM_REWRITE_TAC[]);;

(* The generic ground identity used to move the forward factor to the
   reduction constant.  It holds for every p because MOD_MULT_ADD carries the
   multiple of p through. *)
let FWD_MOD_EQ = prove
 (`!p c b:num. ((p + c) * b) MOD p = (c * b) MOD p`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_SYM; MOD_MULT_ADD]);;

(* Unary numerals let the recursive reference definition unfold by ordinary
   rewriting without a numeral-conversion loop. *)
let BRIDGE_FWD_UNARY n =
  let suc = `SUC` in
  let rec go k = if k <= 0 then `0` else mk_comb(suc, go (k - 1)) in
  go n;;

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

let BRIDGE_FWD_MONT_REF_TAC expand pth : tactic =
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
  go;;
