let REAL_SUB_B1 = prove(
  `(&18446744073709551616:real) - &1 = &18446744073709551615`,
  MP_TAC (SPECL [`1`; `18446744073709551616`] REAL_OF_NUM_SUB) THEN
  CONV_TAC NUM_REDUCE_CONV);;

let R_SUB_0_1 = prove(`(&0:real) - &1 = -- &1`, REAL_ARITH_TAC);;
let R_NEG_B_ZERO = prove(
  `!x:real. --(&18446744073709551616:real) + x = (&0:real) <=>
            x = (&18446744073709551616:real)`,
  REAL_ARITH_TAC);;
let R_NEG_B_M1 = prove(
  `!x:real. --(&18446744073709551616:real) + x = (&0:real) - &1 <=>
            x = (&18446744073709551615:real)`,
  REAL_ARITH_TAC);;

let VAL_WORD_SUB_01 = prove(
  `val(word_sub (word 0:int64) (word 1:int64)) = 18446744073709551615`,
  REWRITE_TAC[VAL_WORD_SUB_CASES; VAL_WORD_0; VAL_WORD_1; DIMINDEX_64] THEN
  ASM_ARITH_TAC);;

let MONT_SELECT_VAL = prove(
  `!x:int64 y:int64 cond:int64 mask:int64.
      (cond = word 0 \/ cond = word 1) /\
      mask = word_sub (word 0) cond
      ==> val(word_or (word_and x mask) (word_and y (word_not mask))) =
          if cond = word 1 then val x else val y`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(fun th ->
    let h1 = CONJUNCT1 th and h2 = CONJUNCT2 th in
    ASSUME_TAC h2 THEN DISJ_CASES_TAC h1) THENL
   [ASM_REWRITE_TAC[WORD_SUB_REFL; WORD_NE_10; COND_CLAUSES] THEN
    REWRITE_TAC[GSYM VAL_EQ] THEN CONV_TAC WORD_BLAST;
    ASM_REWRITE_TAC[WORD_SUB_REFL] THEN SIMP_TAC[] THEN
    REWRITE_TAC[GSYM VAL_EQ] THEN CONV_TAC WORD_BLAST]);;

let MONT_MASK_EQ = prove(
  `!mask:int64 cond:int64 c:bool.
      --(&18446744073709551616) * &(bitval c) + &(val mask) =
        &0 - &(val cond) /\
      (cond = word 0 \/ cond = word 1)
      ==> mask = word_sub (word 0) cond`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[TAUT `((A:bool) /\ (B:bool) ==> (C:bool)) <=> (B ==> A ==> C)`] THEN
  DISCH_TAC THEN
  DISJ_CASES_TAC (ASSUME `(cond:int64 = word 0) \/ (cond = word 1)`) THENL
   [ (* cond = word 0 *)
     ASM_REWRITE_TAC[VAL_WORD_0; REAL_SUB_REFL] THEN
     BOOL_CASES_TAC `c:bool` THENL
      [ (* c = Tv *)
        ASM_REWRITE_TAC[BITVAL_CLAUSES; REAL_MUL_RID] THEN
        DISCH_TAC THEN
        SUBGOAL_THEN `&(val(mask:int64)) = (&18446744073709551616:real)` ASSUME_TAC THENL
         [FIRST_ASSUM(MP_TAC o REWRITE_RULE[R_NEG_B_ZERO]) THEN SIMP_TAC[];
          SUBGOAL_THEN `F` ASSUME_TAC THENL
           [MP_TAC (SPEC `mask:int64` VAL_LT_B_REAL) THEN ASM_REAL_ARITH_TAC;
            ASM_MESON_TAC[]]];
      (* c = F *)
        ASM_REWRITE_TAC[BITVAL_CLAUSES; REAL_MUL_RZERO; REAL_ADD_LID] THEN
        DISCH_TAC THEN
        FIRST_ASSUM(fun th -> ASSUME_TAC(REWRITE_RULE[REAL_OF_NUM_EQ] th)) THEN
        ASM_REWRITE_TAC[WORD_SUB_REFL; GSYM VAL_EQ_0]];
    (* cond = word 1 *)
    ASM_REWRITE_TAC[VAL_WORD_1] THEN
    BOOL_CASES_TAC `c:bool` THENL
     [ (* c = Tv *)
       ASM_REWRITE_TAC[BITVAL_CLAUSES; REAL_MUL_RID] THEN
       DISCH_TAC THEN
       SUBGOAL_THEN `val(mask:int64) = 18446744073709551615` ASSUME_TAC THENL
        [FIRST_ASSUM(MP_TAC o REWRITE_RULE[R_NEG_B_M1; REAL_OF_NUM_EQ]) THEN SIMP_TAC[];
         REWRITE_TAC[GSYM VAL_EQ] THEN ASM_REWRITE_TAC[] THEN
         REWRITE_TAC[VAL_WORD_SUB_01]];
      (* c = F *)
       ASM_REWRITE_TAC[BITVAL_CLAUSES; REAL_MUL_RZERO; REAL_ADD_LID] THEN
       DISCH_TAC THEN
       SUBGOAL_THEN `F` ASSUME_TAC THENL
        [MP_TAC (SPEC `mask:int64` VAL_POS_REAL) THEN
         FIRST_ASSUM(MP_TAC o REWRITE_RULE[R_SUB_0_1]) THEN ASM_REAL_ARITH_TAC;
         ASM_MESON_TAC[]]]]);;

let MONT_COND_OR = prove(
  `!w:int64 b:bool.
      (w = word 0 \/ w = word 1)
      ==> word_or w (word (0 + bitval b)) =
          if (val w = 1 \/ bitval b = 1) then word 1 else word 0`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(DISJ_CASES_TAC) THEN
  ASM_REWRITE_TAC[ADD_CLAUSES; VAL_WORD_0; VAL_WORD_1] THEN
  BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; WORD_BITVAL; COND_CLAUSES;
                  ARITH_RULE `(0:num) = 1 <=> F`;
                  ARITH_RULE `(1:num) = 1 <=> T`;
                  CONJUNCT1 WORD_OR_0; CONJUNCT2 WORD_OR_0; WORD_OR_REFL] THEN
  TRY(ONCE_REWRITE_TAC[WORD_OR_SYM] THEN
      REWRITE_TAC[CONJUNCT1 WORD_OR_0; CONJUNCT2 WORD_OR_0; WORD_OR_REFL]));;

let WORD_NE_01 = prove(`~((word 0:int64) = word 1)`, MESON_TAC[WORD_NE_10]);;

let MONT_SELECT_SUM = prove(
 `!x0 x1 x2 x3 y0 y1 y2 y3 cond mask:int64.
    (cond = word 0 \/ cond = word 1) /\
    mask = word_sub (word 0) cond
    ==> val(word_or (word_and x0 mask) (word_and y0 (word_not mask))) +
        18446744073709551616 * val(word_or (word_and x1 mask) (word_and y1 (word_not mask))) +
        340282366920938463463374607431768211456 * val(word_or (word_and x2 mask) (word_and y2 (word_not mask))) +
        6277101735386680763835789423207666416102355444464034512896 * val(word_or (word_and x3 mask) (word_and y3 (word_not mask))) =
        if cond = word 1 then
          val x0 + 18446744073709551616 * val x1 + 340282366920938463463374607431768211456 * val x2 + 6277101735386680763835789423207666416102355444464034512896 * val x3
        else
          val y0 + 18446744073709551616 * val y1 + 340282366920938463463374607431768211456 * val y2 + 6277101735386680763835789423207666416102355444464034512896 * val y3`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[TAUT `((A:bool) /\ (B:bool) ==> (C:bool)) <=> (A ==> B ==> C)`] THEN
  DISCH_TAC THEN DISCH_TAC THEN
  DISJ_CASES_TAC (ASSUME `(cond:int64 = word 0) \/ (cond = word 1)`) THENL
   [ (let mk x y =
          let hd = DISJ1 (ASSUME `cond:int64 = word 0`) `cond:int64 = word 1` in
          let hm = ASSUME `mask:int64 = word_sub (word 0) cond` in
          MP (SPECL [x;y;`cond:int64`;`mask:int64`] MONT_SELECT_VAL) (CONJ hd hm) in
      let e0 = mk `x0:int64` `y0:int64` and e1 = mk `x1:int64` `y1:int64`
      and e2 = mk `x2:int64` `y2:int64` and e3 = mk `x3:int64` `y3:int64` in
      ASM_REWRITE_TAC[WORD_NE_01; COND_CLAUSES; e0;e1;e2;e3]);
     (let mk x y =
          let hd = DISJ2 `cond:int64 = word 0` (ASSUME `cond:int64 = word 1`) in
          let hm = ASSUME `mask:int64 = word_sub (word 0) cond` in
          MP (SPECL [x;y;`cond:int64`;`mask:int64`] MONT_SELECT_VAL) (CONJ hd hm) in
      let e0 = mk `x0:int64` `y0:int64` and e1 = mk `x1:int64` `y1:int64`
      and e2 = mk `x2:int64` `y2:int64` and e3 = mk `x3:int64` `y3:int64` in
      ASM_REWRITE_TAC[e0;e1;e2;e3])]);;

let MONT_TEL_ADD = prove(
 `!r0 r1 r2 r3 s0 s1 s2 s3 c0 c1 c2 c3:num.
   18446744073709551616 * c0 + s0 = r0 + 4294967305 /\
   18446744073709551616 * c1 + s1 = r1 + c0 /\
   18446744073709551616 * c2 + s2 = r2 + c1 /\
   18446744073709551616 * c3 + s3 = r3 + c2
   ==> (s0 + 18446744073709551616 * s1 +
        340282366920938463463374607431768211456 * s2 +
        6277101735386680763835789423207666416102355444464034512896 * s3) +
       115792089237316195423570985008687907853269984665640564039457584007913129639936 * c3 =
       (r0 + 18446744073709551616 * r1 +
        340282366920938463463374607431768211456 * r2 +
        6277101735386680763835789423207666416102355444464034512896 * r3) + 4294967305`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_ARITH_TAC);;

let MONT_TEL_PROD = prove(
 `!q0 q1 q2 q3 h0 h1 h2 h3 l0 l1 l2 l3:num.
   18446744073709551616 * h0 + l0 = q0 * 4294967305 /\
   18446744073709551616 * h1 + l1 = q1 * 4294967305 /\
   18446744073709551616 * h2 + l2 = q2 * 4294967305 /\
   18446744073709551616 * h3 + l3 = q3 * 4294967305
   ==> 18446744073709551616 *
        (h0 + 18446744073709551616 * h1 +
         340282366920938463463374607431768211456 * h2 +
         6277101735386680763835789423207666416102355444464034512896 * h3) +
       (l0 + 18446744073709551616 * l1 +
         340282366920938463463374607431768211456 * l2 +
         6277101735386680763835789423207666416102355444464034512896 * l3) =
       4294967305 *
        (q0 + 18446744073709551616 * q1 +
         340282366920938463463374607431768211456 * q2 +
         6277101735386680763835789423207666416102355444464034512896 * q3)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_ARITH_TAC);;

let MONT_EQ_TO_MONT = prove(
 `!AB Q Tv H L:num.
   AB + 115792089237316195423570985008687907853269984665640564039457584007913129639936 * Q =
   115792089237316195423570985008687907853269984665640564039457584007913129639936 * Tv +
   18446744073709551616 * H + L /\
   18446744073709551616 * H + L = 4294967305 * Q
   ==> AB + 115792089237316195423570985008687907853269984665640564039457584007908834672631 * Q =
       115792089237316195423570985008687907853269984665640564039457584007913129639936 * Tv`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ASM_ARITH_TAC);;

let MONT_T_LT_2P = prove(
 `!AB Q Tv:num.
    Q < 115792089237316195423570985008687907853269984665640564039457584007913129639936 /\
    AB <= 115792089237316195423570985008687907853269984665640564039457584007913129639936 *
          115792089237316195423570985008687907853269984665640564039457584007908834672631 /\
    AB + 115792089237316195423570985008687907853269984665640564039457584007908834672631 * Q =
    115792089237316195423570985008687907853269984665640564039457584007913129639936 * Tv
    ==> Tv < 2 * 115792089237316195423570985008687907853269984665640564039457584007908834672631`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;

(* ========================================================================= *)
(* T11.116.7 width-generic selection/correction lemmas.                       *)
(*                                                                           *)
(* Each of these facts was previously re-proved once per limb width n=4..9   *)
(* after substituting the width-dependent modulus/radix numerals.  They are  *)
(* now proved once symbolically over the radix R, reduction constant C and   *)
(* modulus P, and instantiated at each width below (MONT_SELECT_MOD for n=4   *)
(* here; MONT_SELECT_MOD_N5..N9 and MONT_CORRECTION_N5..N9 in the generated  *)
(* width file).  No task id, modulus literal, limb count or register name     *)
(* occurs in the generic statements or proofs.                                *)
(* ========================================================================= *)

let mont_coprime_shift = prove(
 `!P C R:num. P + C = R /\ coprime(C,R) ==> coprime(P,R)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[COPRIME_GCD] THEN NUMBER_TAC);;

let mont_coprime_r_pow2 = prove(
 `!k C:num. ODD C ==> coprime(C, 2 EXP k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC COPRIME_EXP THEN
  REWRITE_TAC[COPRIME_2] THEN ASM_REWRITE_TAC[]);;

let mont_t_lt_2p_gen = prove(
 `!R P Q AB Tv:num.
   0 < R /\ 0 < P /\ Q < R /\ AB <= R * P /\ AB + P * Q = R * Tv
   ==> Tv < 2 * P`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  (SUBGOAL_THEN `P * Q < P * R` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_MULT_LCANCEL] THEN
     SUBGOAL_THEN `~(P = 0)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_SIMP_TAC[];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `P * Q < R * P` ASSUME_TAC THENL
   [ SUBST1_TAC (SPECL [`R:num`;`P:num`] MULT_SYM) THEN ASM_SIMP_TAC[];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `AB + P * Q < R * P + R * P` ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_ADD2 THEN CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC;
     ALL_TAC]) THEN
  (SUBGOAL_THEN `R * P + R * P = R * (2 * P)` ASSUME_TAC THENL
   [ SIMP_TAC[MULT_2; LEFT_ADD_DISTRIB]; ALL_TAC]) THEN
  (SUBGOAL_THEN `R * Tv < R * (2 * P)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC; ALL_TAC]) THEN
  UNDISCH_TAC `R * Tv < R * (2 * P)` THEN
  REWRITE_TAC[LT_MULT_LCANCEL] THEN
  STRIP_TAC THEN ASM_SIMP_TAC[]);;

let mont_select_mod_gen = prove(
 `!R C P Rlow s Sval c cond sel Tv:num.
   0 < P ==> P + C = R ==>
   Rlow < R /\
   s <= 1 /\
   Tv = Rlow + R * s /\
   Sval < R /\
   c <= 1 /\
   Sval + R * c = Rlow + C /\
   Tv < 2 * P /\
   cond <= 1 /\
   (cond = 1 <=> (s = 1 \/ c = 1)) /\
   (cond = 1 ==> sel = Sval) /\
   (cond = 0 ==> sel = Rlow)
   ==> sel = Tv MOD P`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN DISCH_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `Tv MOD P = if Tv < P then Tv else Tv - P` ASSUME_TAC THENL
   [ASM_SIMP_TAC[MOD_CASES]; ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `(s = 0 \/ s = 1) /\ (c = 0 \/ c = 1) /\ (cond = 0 \/ cond = 1)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  POP_ASSUM(REPEAT_TCL CONJUNCTS_THEN (REPEAT_TCL DISJ_CASES_THEN SUBST_ALL_TAC)) THEN
  RULE_ASSUM_TAC(REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES; COND_CLAUSES;
    ARITH_RULE `(0:num) = 1 <=> F`; ARITH_RULE `(1:num) = 0 <=> F`; IMP_CLAUSES]) THEN
  ASM_SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES; COND_CLAUSES; IMP_CLAUSES;
    ARITH_RULE `(0:num) = 1 <=> F`; ARITH_RULE `(1:num) = 0 <=> F`] THEN
  TRY(ASM_ARITH_TAC) THEN
  COND_CASES_TAC THEN
  RULE_ASSUM_TAC(REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES]) THEN
  ASM_SIMP_TAC[MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN
  ASM_ARITH_TAC);;

let mont_require_conv label tm =
  try EQT_ELIM (NUM_REDUCE_CONV tm)
  with _ -> failwith ("mont_inst: " ^ label ^ " not satisfied");;

let mont_num_term s = mk_numeral (num_of_string s);;

let mont_inst_select_mod r_s c_s p_s =
  let r = mont_num_term r_s and c = mont_num_term c_s and p = mont_num_term p_s in
  let zero = `0:num` in
  let side1 = mont_require_conv "0 < P"
    (mk_binop `(<):num->num->bool` zero p) in
  let side2 = mont_require_conv "P + C = R"
    (mk_eq (mk_binop `(+):num->num->num` p c, r)) in
  let vs = List.map (fun s -> mk_var(s,`:num`))
    ["Rlow";"s";"Sval";"c";"cond";"sel";"Tv"] in
  let th = MP (MP (SPECL (r :: c :: p :: vs) mont_select_mod_gen) side1) side2 in
  GENL vs th;;

(* n = 4 instance (kept at the original binding name/position). *)
let MONT_SELECT_MOD = mont_inst_select_mod
  "115792089237316195423570985008687907853269984665640564039457584007913129639936"
  "4294967305"
  "115792089237316195423570985008687907853269984665640564039457584007908834672631";;

let MONT_CONG_CANCEL = prove(
 `!P R Tv AB iv:num.
   ~(P = 0) /\
   ((R * Tv == AB) (mod P) /\ (iv * R == 1) (mod P))
   ==> (Tv == iv * AB) (mod P)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC
             (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC)) THEN
  SUBGOAL_THEN `((iv:num) * ((R:num) * (Tv:num)) == (iv:num) * (AB:num)) (mod (P:num))` ASSUME_TAC THENL
   [MATCH_MP_TAC CONG_LMUL THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `(((iv:num) * (R:num)) * (Tv:num) == (1:num) * (Tv:num)) (mod (P:num))` ASSUME_TAC THENL
   [MATCH_MP_TAC CONG_RMUL THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[GSYM MULT_ASSOC; MULT_CLAUSES]) THEN
  SUBGOAL_THEN `((Tv:num) == (iv:num) * ((R:num) * (Tv:num))) (mod (P:num))` ASSUME_TAC THENL
   [ONCE_REWRITE_TAC[CONG_SYM] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[CONG]) THEN
  REWRITE_TAC[CONG] THEN ASM_REWRITE_TAC[]);;

let mont_correction_gen = prove(
 `!R C P AB Q Tv Rlow s Sval c cond sel:num.
   0 < P ==> P + C = R ==> coprime(C,R) ==>
   Q < R /\
   AB <= R * P /\
   AB + P * Q = R * Tv /\
   Rlow < R /\
   s <= 1 /\
   Tv = Rlow + R * s /\
   Sval < R /\
   c <= 1 /\
   Sval + R * c = Rlow + C /\
   cond <= 1 /\
   (cond = 1 <=> (s = 1 \/ c = 1)) /\
   (cond = 1 ==> sel = Sval) /\
   (cond = 0 ==> sel = Rlow)
   ==> sel = (inverse_mod P R * AB) MOD P`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN DISCH_TAC THEN DISCH_TAC THEN
  STRIP_TAC THEN
  (SUBGOAL_THEN `Tv < 2 * P` ASSUME_TAC THENL
   [ MATCH_MP_TAC (SPECL [`R:num`;`P:num`;`Q:num`;`AB:num`;`Tv:num`] mont_t_lt_2p_gen) THEN
     (SUBGOAL_THEN `0 < R` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC]) THEN
     ASM_SIMP_TAC[];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `sel = Tv MOD P` ASSUME_TAC THENL
   [ MP_TAC (SPECL [`R:num`;`C:num`;`P:num`;`Rlow:num`;`s:num`;`Sval:num`;`c:num`;`cond:num`;`sel:num`;`Tv:num`] mont_select_mod_gen) THEN
     ASM_SIMP_TAC[];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `(Tv == inverse_mod P R * AB) (mod P)` ASSUME_TAC THENL
   [ MATCH_MP_TAC MONT_CONG_CANCEL THEN
     EXISTS_TAC `R:num` THEN
     CONJ_TAC THENL
      [ ASM_ARITH_TAC;
        CONJ_TAC THENL
         [ REWRITE_TAC[CONG] THEN MATCH_MP_TAC MOD_EQ THEN
           EXISTS_TAC `Q:num` THEN ASM_ARITH_TAC;
           MATCH_MP_TAC INVERSE_MOD_LMUL THEN
           MATCH_MP_TAC (SPECL [`P:num`;`C:num`;`R:num`] mont_coprime_shift) THEN
           ASM_SIMP_TAC[] ] ];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `Tv MOD P = (inverse_mod P R * AB) MOD P` ASSUME_TAC THENL
   [ POP_ASSUM MP_TAC THEN REWRITE_TAC[CONG] THEN SIMP_TAC[];
     ALL_TAC]) THEN
  ASM_REWRITE_TAC[]);;

let mont_inst_correction r_s c_s p_s n =
  if n < 1 then failwith "mont_inst: width must be positive";
  let r = mont_num_term r_s and c = mont_num_term c_s and p = mont_num_term p_s in
  let zero = `0:num` in
  let side1 = mont_require_conv "0 < P"
    (mk_binop `(<):num->num->bool` zero p) in
  let side2 = mont_require_conv "P + C = R"
    (mk_eq (mk_binop `(+):num->num->num` p c, r)) in
  let odd_c = mont_require_conv "ODD C" (mk_comb (`ODD`, c)) in
  let exp_tm = mont_num_term (string_of_int (64 * n)) in
  let pow_tm = mk_binop `(EXP):num->num->num` (mont_num_term "2") exp_tm in
  let pow_eq = mont_require_conv "R = 2 EXP (64 * n)"
    (mk_eq (pow_tm, r)) in
  let cop0 = MP (SPECL [exp_tm; c] mont_coprime_r_pow2) odd_c in
  let cop = CONV_RULE (RAND_CONV (REWRITE_CONV[pow_eq])) cop0 in
  let vs = List.map (fun s -> mk_var(s,`:num`))
    ["AB";"Q";"Tv";"Rlow";"s";"Sval";"c";"cond";"sel"] in
  let th = MP (MP (MP (SPECL (r :: c :: p :: vs) mont_correction_gen) side1) side2) cop in
  GENL vs th;;

(* n = 4 instance (kept at the original binding name/position). *)
let MONT_CORRECTION_N4 = mont_inst_correction
  "115792089237316195423570985008687907853269984665640564039457584007913129639936"
  "4294967305"
  "115792089237316195423570985008687907853269984665640564039457584007908834672631" 4;;

let SUM4_WORDLIST = prove(
 `!a0 a1 a2 a3:int64.
   val a0 + 18446744073709551616 * val a1 +
   340282366920938463463374607431768211456 * val a2 +
   6277101735386680763835789423207666416102355444464034512896 * val a3 =
   bignum_of_wordlist [a0;a1;a2;a3]`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[bignum_of_wordlist] THEN
  ASM_ARITH_TAC);;

let VAL_LT_B_NUM = prove(`!w:int64. val w < 18446744073709551616`,
  GEN_TAC THEN MP_TAC (SPEC `w:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN SIMP_TAC[]);;

let SUM4_WORD_LT_R = prove(
 `!a0:int64 a1:int64 a2:int64 a3:int64.
   val a0 + 18446744073709551616 * val a1 +
   340282366920938463463374607431768211456 * val a2 +
   6277101735386680763835789423207666416102355444464034512896 * val a3 <
   115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `val(a0:int64) < 18446744073709551616 /\
                val(a1:int64) < 18446744073709551616 /\
                val(a2:int64) < 18446744073709551616 /\
                val(a3:int64) < 18446744073709551616` STRIP_ASSUME_TAC THENL
   [REWRITE_TAC[VAL_LT_B_NUM]; ASM_ARITH_TAC]);;


let MONT_CELL_REAL_NUM = prove(
 `!q:int64 h:int64 l:int64.
   (&2 pow 64) * &(val h) + &(val l) = &(val q) * &4294967305
   ==> 18446744073709551616 * val h + val l = val q * 4294967305`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[REAL_OF_NUM_POW;
              ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  DISCH_THEN(fun th -> ACCEPT_TAC
    (REWRITE_RULE[REAL_OF_NUM_ADD; REAL_OF_NUM_MUL; REAL_OF_NUM_EQ] th)));;

let MONT_ADD_C_REAL_NUM = prove(
 `!s:int64 r:int64 c:bool.
   (&2 pow 64) * &(bitval c) + &(val s) = &(val r) + &4294967305
   ==> 18446744073709551616 * bitval c + val s = val r + 4294967305`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[REAL_OF_NUM_POW;
              ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  DISCH_THEN(fun th -> ACCEPT_TAC
    (REWRITE_RULE[REAL_OF_NUM_ADD; REAL_OF_NUM_MUL;
                  REAL_OF_NUM_EQ] th)));;

let MONT_ADD_B_REAL_NUM = prove(
 `!s:int64 r:int64 c:bool b:bool.
   (&2 pow 64) * &(bitval c) + &(val s) = &(val r) + &(bitval b)
   ==> 18446744073709551616 * bitval c + val s = val r + bitval b`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[REAL_OF_NUM_POW;
              ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  DISCH_THEN(fun th -> ACCEPT_TAC
    (REWRITE_RULE[REAL_OF_NUM_ADD; REAL_OF_NUM_MUL;
                  REAL_OF_NUM_EQ] th)));;

let MONT_NOT_IFF_F = TAUT `!p:bool. ~p <=> (p <=> F)`;;

let MONT_COND_SPEC = prove(
 `!w:int64 b:bool cond:int64.
    (w = word 0 \/ w = word 1) /\
    cond = word_or w (word (0 + bitval b))
    ==> (cond = word 0 \/ cond = word 1) /\
        val cond <= 1 /\
        (val cond = 1 <=> (val w = 1 \/ bitval b = 1))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[TAUT `((A:bool) /\ (B:bool) ==> (C:bool)) <=> (A ==> B ==> C)`] THEN
  DISCH_TAC THEN DISCH_TAC THEN
  let hw = ASSUME `(w:int64 = word 0) \/ (w = word 1)` in
  let hc = ASSUME `(cond:int64) = word_or (w:int64) (word (0 + bitval (b:bool)))` in
  let cor = MP (SPECL [`(w:int64)`; `(b:bool)`] MONT_COND_OR) hw in
  let ceq = TRANS hc cor in
  let ctm = `(val(w:int64) = 1) \/ bitval(b:bool) = 1` in
  ASM_CASES_TAC ctm THENL
   [ (let hct = ASSUME ctm in
      let hceq = EQT_INTRO hct in
      let cond1 = REWRITE_RULE[hceq; COND_CLAUSES] ceq in
      ASM_REWRITE_TAC[cond1; hceq; VAL_WORD_1; WORD_NE_01;
                      ARITH_RULE `(1:num) <= 1 <=> T`;
                      ARITH_RULE `(1:num) = 1 <=> T`] THEN
      SIMP_TAC[]);
     (let hnot = ASSUME `~((val(w:int64) = 1) \/ bitval(b:bool) = 1)` in
      let hcf = EQ_MP (SPEC ctm MONT_NOT_IFF_F) hnot in
      let cond0 = REWRITE_RULE[hcf; COND_CLAUSES] ceq in
      ASM_REWRITE_TAC[cond0; hcf; VAL_WORD_0; WORD_NE_01;
                      ARITH_RULE `(0:num) <= 1 <=> T`;
                      ARITH_RULE `(0:num) = 1 <=> F`] THEN
      SIMP_TAC[])]);;


let MONT_WSUM4_R = prove(
 `!a0 a1 a2 a3:num.
    a0 + (18446744073709551616 * a1 +
          (340282366920938463463374607431768211456 * a2 +
           6277101735386680763835789423207666416102355444464034512896 * a3)) =
    a0 + 18446744073709551616 * a1 +
    340282366920938463463374607431768211456 * a2 +
    6277101735386680763835789423207666416102355444464034512896 * a3`,
  REPEAT GEN_TAC THEN ASM_ARITH_TAC);;

let MONT_TV_REASSOC = prove(
 `!a0 a1 a2 a3 b:num.
    a0 + (18446744073709551616 * a1 +
          (340282366920938463463374607431768211456 * a2 +
           (6277101735386680763835789423207666416102355444464034512896 * a3 +
            115792089237316195423570985008687907853269984665640564039457584007913129639936 * b))) =
    (a0 + 18446744073709551616 * a1 +
     340282366920938463463374607431768211456 * a2 +
     6277101735386680763835789423207666416102355444464034512896 * a3) +
    115792089237316195423570985008687907853269984665640564039457584007913129639936 * b`,
  REPEAT GEN_TAC THEN ASM_ARITH_TAC);;

let WORD_EQ_01 = prove(`((word 0:int64) = word 1) <=> F`, MESON_TAC[WORD_NE_01]);;
let WORD_EQ_11 = prove(`((word 1:int64) = word 1) <=> T`, REWRITE_TAC[]);;

let MONT_SELECT_COND_IMP = prove(
 `!sel:num Sval:num Rlow:num cond:int64.
    sel = (if cond = word 1 then Sval else Rlow) /\
    (cond = word 0 \/ cond = word 1)
    ==> (val cond = 1 ==> sel = Sval) /\
        (val cond = 0 ==> sel = Rlow)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[TAUT `((A:bool) /\ (B:bool) ==> (C:bool)) <=> (A ==> B ==> C)`] THEN
  DISCH_TAC THEN DISCH_TAC THEN
  DISJ_CASES_TAC (ASSUME `(cond:int64 = word 0) \/ (cond = word 1)`) THENL
   [ SUBST_ALL_TAC (ASSUME `(cond:int64) = word 0`) THEN
     ASM_REWRITE_TAC[WORD_EQ_01; COND_CLAUSES; VAL_WORD_0;
                     ARITH_RULE `(0:num) = 1 <=> F`;
                     ARITH_RULE `(0:num) = 0 <=> T`] THEN
     SIMP_TAC[];
     SUBST_ALL_TAC (ASSUME `(cond:int64) = word 1`) THEN
     ASM_REWRITE_TAC[WORD_EQ_11; COND_CLAUSES; VAL_WORD_1;
                     ARITH_RULE `(1:num) = 1 <=> T`;
                     ARITH_RULE `(1:num) = 0 <=> F`] THEN
     SIMP_TAC[]]);;


let MONT_CELL_REAL_NUM_GEN = prove(
 `!C:num q:int64 h:int64 l:int64.
   (&2 pow 64) * &(val h) + &(val l) = &(val q) * &C
   ==> 18446744073709551616 * val h + val l = val q * C`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[REAL_OF_NUM_POW;
              ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  DISCH_THEN(fun th -> ACCEPT_TAC
    (REWRITE_RULE[REAL_OF_NUM_ADD; REAL_OF_NUM_MUL; REAL_OF_NUM_EQ] th)));;

let MONT_ADD_C_REAL_NUM_GEN = prove(
 `!C:num s:int64 r:int64 c:bool.
   (&2 pow 64) * &(bitval c) + &(val s) = &(val r) + &C
   ==> 18446744073709551616 * bitval c + val s = val r + C`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[REAL_OF_NUM_POW;
              ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  DISCH_THEN(fun th -> ACCEPT_TAC
    (REWRITE_RULE[REAL_OF_NUM_ADD; REAL_OF_NUM_MUL;
                  REAL_OF_NUM_EQ] th)));;
print_string "L_GEN_CONV_OK\n"; flush stdout;;
