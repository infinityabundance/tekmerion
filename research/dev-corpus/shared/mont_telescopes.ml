(* ========================================================================= *)
(* mont_telescopes.ml -- shared generic Montgomery telescope/carry helpers.  *)
(*                                                                           *)
(* Promoted from the XCII.632/XCII.637 scratch helper block (proto.ml) so the *)
(* kernel-checked width-parametric lemmas live in the committed tree.  This  *)
(* file is self-contained (it can be compiled as the module `Mont_telescopes`*)
(* or bundled at the head of `Mont_help` by                              *)
(* research/dev-corpus/mont/build_mont_help.sh).                             *)
(*                                                                           *)
(* Generic bindings (all kernel-checked at module load):                    *)
(*   term constants and mk_* helpers;                                       *)
(*   DEV_B64_EQ, VAL_POS_REAL, VAL_LE_REAL, VAL_LT_B_REAL,                   *)
(*   PROD_LE_REAL, VAL_PROD_LE_REAL, BITVAL_POS_REAL, BITVAL_LE1_REAL,       *)
(*   BITVAL_ZERO_LT1, BITVAL_NOT_REAL, BOUNDARY_ZERO, WORD_VAL_BITVAL,      *)
(*   WORD_VAL_BITVAL0, MONT_PIN_MOD, MONT_PIN, MONT_SUB_ZERO;               *)
(*   DEV_LT_SUC, DEV_LT_SUC_IMP, DEV_NUMSEG_LT_POS, DEV_RPOW_SUC_R,          *)
(*   DEV_R_ADD_STEP, DEV_R_ADD_STEP2, DEV_WC_TEL_LT_R, DEV_WC_TEL_N_R,       *)
(*   DEV_WC_TEL_LT_R_ALT, DEV_WC_TEL_N_R_ALT, BOR_STEP,                      *)
(*   DEV_BOR_TEL_LT_R_ALT, DEV_BOR_TEL_N_R_ALT;                              *)
(*   MONT_CELL_CARRY_ZERO, MONT_CARRY_ZERO_LT, MONT_TOP_BORROW_ZERO,         *)
(*   MONT_SUB_ZERO2, MONT_FOLD_EQ, MONT_ZERO_BOUND, PINMOD.                  *)
(* ========================================================================= *)

open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;

(* ---------- term constants ---------- *)
let r_add_tm = `(+) : real -> real -> real`;;
let r_mul_tm = `(*) : real -> real -> real`;;
let r_sub_tm = rator (rator `(&1:real) - (&2:real)`);;
let r_neg_tm = `(--):real->real`;;
let r_pow_tm = rator (rator `(&2:real) pow 2`);;
let r_of_num_tm = rator `(&2:real)`;;
let r_lt_tm = rator (rator `(&1:real) < (&2:real)`);;
let r_le_tm = rator (rator `(&1:real) <= (&2:real)`);;
let num_add_tm = `(+):num->num->num`;;
let num_sub_tm = `(-):num->num->num`;;
let num_mul_tm = `(*):num->num->num`;;
let num_eq_tm = rator (rator `((0:num) = 1)`);;
let num_lt_tm = rator (rator `((0:num) < 1)`);;
let val_tm = rator `val (wzero:int64)`;;
let bitval_tm = rator `bitval (bfalse:bool)`;;
let cond_tm = rator (rator (rator `if (&1:real) = &1 then (v0:real) else (v1:real)`));;

let mont_b = `(&2:real) pow 64`;;
let mont_b_conc = `&18446744073709551616`;;
let mont_val w = mk_comb(r_of_num_tm, mk_comb(val_tm, w));;
let mont_bit b = mk_comb(r_of_num_tm, mk_comb(bitval_tm, b));;
let mont_word s = mk_var(s,`:int64`);;
let mont_bool s = mk_var(s,`:bool`);;
let mont_num s = mk_var(s,`:num`);;
let mont_real s = mk_var(s,`:real`);;

let mk_radd a b = mk_binop r_add_tm a b;;
let mk_rsub a b = mk_binop r_sub_tm a b;;
let mk_rmul a b = mk_binop r_mul_tm a b;;
let mk_rpow a n = mk_binop r_pow_tm a n;;
let mk_nadd a b = mk_binop num_add_tm a b;;
let mk_nsub a b = mk_binop num_sub_tm a b;;
let mk_nmul a b = mk_binop num_mul_tm a b;;
let mk_nlt a b = mk_binop num_lt_tm a b;;
let mk_rlt a b = mk_binop r_lt_tm a b;;
let mk_rle a b = mk_binop r_le_tm a b;;
let mk_mul_lhs hi lo = mk_radd (mk_rmul mont_b (mont_val hi)) (mont_val lo);;
let mk_acc_lhs pos k =
  let c = mont_bool ("carry_s" ^ string_of_int k) in
  let s = mont_word ("sum_s" ^ string_of_int k) in
  let bterm = if pos then mont_b else mk_comb(r_neg_tm, mont_b) in
  mk_radd (mk_rmul bterm (mont_bit c)) (mont_val s);;

(* ---------- basic lemmas ---------- *)
print_string "L_DEV_B64_EQ\n";;
let DEV_B64_EQ = prove(
  `(&2:real) pow 64 = &18446744073709551616`,
  REWRITE_TAC[REAL_OF_NUM_POW; ARITH_RULE `2 EXP 64 = 18446744073709551616`]);;

print_string "L_VAL_POS_REAL\n";;
let VAL_POS_REAL = prove(`!w:int64. &0 <= &(val w)`,
  GEN_TAC THEN REWRITE_TAC[REAL_POS]);;
print_string "L_VAL_LE_REAL\n";;
let VAL_LE_REAL = prove(`!w:int64. &(val w) <= &18446744073709551615`,
  GEN_TAC THEN REWRITE_TAC[REAL_OF_NUM_LE] THEN
  MP_TAC (ISPEC `w:int64` VAL_BOUND) THEN
  REWRITE_TAC[DIMINDEX_64; ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  ARITH_TAC);;
print_string "L_VAL_LT_B_REAL\n";;
let VAL_LT_B_REAL = prove(`!w:int64. &(val w) < &18446744073709551616`,
  GEN_TAC THEN REWRITE_TAC[REAL_OF_NUM_LT] THEN
  MP_TAC (ISPEC `w:int64` VAL_BOUND) THEN
  REWRITE_TAC[DIMINDEX_64; ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN
  ARITH_TAC);;
print_string "L_PROD_LE_REAL\n";;
let PROD_LE_REAL = prove(
  `!a b:real. &0 <= a /\ a <= &18446744073709551615 /\
              &0 <= b /\ b <= &18446744073709551615
              ==> a * b <= &18446744073709551615 * &18446744073709551615`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  MATCH_MP_TAC REAL_LE_MUL2 THEN ASM_REWRITE_TAC[]);;
print_string "L_VAL_PROD_LE_REAL\n";;
let VAL_PROD_LE_REAL = prove(
  `!x:int64 y:int64. &(val x) * &(val y) <= &340282366920938463426481119284349108225`,
  REPEAT GEN_TAC THEN
  MP_TAC (SPECL [`&(val (x:int64))`; `&(val (y:int64))`] PROD_LE_REAL) THEN
  REWRITE_TAC[VAL_POS_REAL; VAL_LE_REAL] THEN
  REWRITE_TAC[REAL_ARITH `&18446744073709551615 * &18446744073709551615 =
     &340282366920938463426481119284349108225`] THEN
  DISCH_THEN ACCEPT_TAC);;
print_string "L_BITVAL_POS_REAL\n";;
let BITVAL_POS_REAL = prove(`!b:bool. &0 <= &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[REAL_POS]);;
print_string "L_BITVAL_LE1_REAL\n";;
let BITVAL_LE1_REAL = prove(`!b:bool. &(bitval b) <= &1`,
  GEN_TAC THEN REWRITE_TAC[REAL_OF_NUM_LE] THEN
  MP_TAC (ISPEC `b:bool` BITVAL_BOUND) THEN ARITH_TAC);;
print_string "L_BITVAL_ZERO_LT1\n";;
let BITVAL_ZERO_LT1 = prove(`!b:bool. &(bitval b) < &1 ==> &(bitval b) = &0`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN REAL_ARITH_TAC);;
print_string "L_BITVAL_NOT_REAL\n";;
let BITVAL_NOT_REAL = prove(`!b:bool. &(bitval (~b)) = &1 - &(bitval b)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN REAL_ARITH_TAC);;
print_string "L_BOUNDARY_ZERO\n";;
let BOUNDARY_ZERO = prove(`!w:int64. &(bitval (2 EXP 64 <= val w + 0)) = &0`,
  GEN_TAC THEN
  SUBGOAL_THEN `~(2 EXP 64 <= val(w:int64) + 0)` ASSUME_TAC THENL
   [MP_TAC (ISPEC `w:int64` VAL_BOUND) THEN
    REWRITE_TAC[DIMINDEX_64; ARITH_RULE `2 EXP 64 = 18446744073709551616`] THEN ARITH_TAC;
    ASM_REWRITE_TAC[BITVAL_CLAUSES]]);;
print_string "L_WORD_VAL_BITVAL\n";;
let WORD_VAL_BITVAL = prove(`!b:bool. &(val (word (bitval b))) = &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[VAL_WORD_BITVAL]);;
print_string "L_WORD_VAL_BITVAL0\n";;
let WORD_VAL_BITVAL0 = prove(`!b:bool. &(val (word (0 + bitval b))) = &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[ADD_CLAUSES; VAL_WORD_BITVAL]);;

print_string "L_MONT_PIN_MOD\n";;
let MONT_PIN_MOD = prove(
  `!a:num K:num C:num M:num. a < M /\ (K * C) MOD M = 1
      ==> (((a * K) MOD M) * C) MOD M = a`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(((a * K) MOD M) * C) MOD M = (a * (K * C)) MOD M`
    SUBST1_TAC THENL
   [REWRITE_TAC[SPECL [`(a:num) * (K:num)`; `(M:num)`; `(C:num)`] MOD_MULT_LMOD;
                 SPECL [`(a:num)`; `(K:num)`; `(C:num)`] MULT_ASSOC];
    ALL_TAC] THEN
  SUBGOAL_THEN `(a * (K * C)) MOD M = (a * ((K * C) MOD M)) MOD M`
    SUBST1_TAC THENL
   [MATCH_ACCEPT_TAC (SYM (SPECL [`(a:num)`; `(M:num)`; `(K:num) * (C:num)`] MOD_MULT_RMOD));
    ALL_TAC] THEN
  ASM_REWRITE_TAC[MULT_CLAUSES] THEN
  MATCH_ACCEPT_TAC (MATCH_MP (SPECL [`(a:num)`; `(M:num)`] MOD_LT) (ASSUME `a < M`)));;

print_string "L_MONT_PIN\n";;
let MONT_PIN = prove(
  `!(K:num) (C:num) (t:int64) (l:int64) (q:int64).
     word (val t * K) = l /\
     word (val l * C) = q /\
     (K * C) MOD 2 EXP 64 = 1
     ==> &(val q) = &(val t)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(val(t:int64) * K) MOD 2 EXP 64 = val(l:int64)` ASSUME_TAC THENL
   [MP_TAC (AP_TERM `val:int64->num` (ASSUME `word (val(t:int64) * K) = (l:int64)`)) THEN
    REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN DISCH_THEN ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `(val(l:int64) * C) MOD 2 EXP 64 = val(q:int64)` ASSUME_TAC THENL
   [MP_TAC (AP_TERM `val:int64->num` (ASSUME `word (val(l:int64) * C) = (q:int64)`)) THEN
    REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN DISCH_THEN ACCEPT_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `val(q:int64) = ((val(t:int64) * K) * C) MOD 2 EXP 64` SUBST_ALL_TAC THENL
   [REWRITE_TAC[SYM (ASSUME `(val(l:int64) * C) MOD 2 EXP 64 = val(q:int64)`);
                SYM (ASSUME `(val(t:int64) * K) MOD 2 EXP 64 = val(l:int64)`)] THEN
    MATCH_ACCEPT_TAC (SPECL [`val(t:int64) * (K:num)`; `2 EXP 64`; `(C:num)`] MOD_MULT_LMOD);
    ALL_TAC] THEN
  SUBGOAL_THEN `((val(t:int64) * K) * C) MOD 2 EXP 64 = val(t:int64)` SUBST_ALL_TAC THENL
   [MP_TAC (SPECL [`val(t:int64)`; `K:num`; `C:num`; `2 EXP 64`] MONT_PIN_MOD) THEN
    REWRITE_TAC[SPECL [`val(t:int64) * (K:num)`; `2 EXP 64`; `(C:num)`] MOD_MULT_LMOD] THEN
    DISCH_THEN MATCH_MP_TAC THEN
    ASM_REWRITE_TAC[REWRITE_RULE[DIMINDEX_64] (ISPEC `t:int64` VAL_BOUND)];
    MATCH_ACCEPT_TAC (REFL `(&(val(t:int64)):real)`)]);;

print_string "L_MONT_SUB_ZERO\n";;
let MONT_SUB_ZERO = prove(
  `!s:int64 (c:bool).
     --(&18446744073709551616) * &(bitval c) + &(val s) = &0 /\
     &(val s) < &18446744073709551616
     ==> &(val s) = &0 /\ &(bitval c) = &0`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  SUBGOAL_THEN `&(bitval c) < &1` ASSUME_TAC THENL
   [ASM_REAL_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&(bitval c) = &0` ASSUME_TAC THENL
   [MATCH_ACCEPT_TAC (MATCH_MP (ISPEC `c:bool` BITVAL_ZERO_LT1)
      (ASSUME `&(bitval c) < &1`)); ALL_TAC] THEN
  ASM_REAL_ARITH_TAC);;

(* ---------- real parametric telescopes ---------- *)
print_string "L_DEV_LT_SUC\n";;
let DEV_LT_SUC = prove(`!n:num. n < SUC n`,
  GEN_TAC THEN REWRITE_TAC[LT_SUC_LE; LE_REFL]);;
print_string "L_DEV_LT_SUC_IMP\n";;
let DEV_LT_SUC_IMP = prove(`!m n:num. m < n ==> m < SUC n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[LT_SUC_LE] THEN
  MATCH_MP_TAC LT_IMP_LE THEN ASM_REWRITE_TAC[]);;
print_string "L_DEV_NUMSEG_LT_POS\n";;
let DEV_NUMSEG_LT_POS = prove(`!n:num. 0 < n ==> {x | x < n} = 0..(n - 1)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_NUMSEG] THEN ASM_ARITH_TAC);;
print_string "L_DEV_RPOW_SUC_R\n";;
let DEV_RPOW_SUC_R = prove(`!B:real (m:num). (B pow m) * B = B pow (SUC m)`,
  GEN_TAC THEN GEN_TAC THEN REWRITE_TAC[real_pow; REAL_MUL_SYM]);;
print_string "L_DEV_R_ADD_STEP\n";;
let DEV_R_ADD_STEP = prove(
  `!S x q y z R c:real.
     S + z = R + c /\ x + q = y + z ==> (S + x) + q = (R + y) + c`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN ASM_REAL_ARITH_TAC);;
print_string "L_DEV_R_ADD_STEP2\n";;
let DEV_R_ADD_STEP2 = prove(
  `!S x q y z R c:real.
     S + z = R + c /\ q + x = y + z ==> (S + x) + q = (R + y) + c`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN ASM_REAL_ARITH_TAC);;
print_string "L_DEV_WC_TEL_LT_R\n";;
let DEV_WC_TEL_LT_R = prove(
  `!B:real (v:num->real) (u:num->real) (c:num->real) n.
     (!i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> sum {i | i < n} (\i. (B pow i) * v i) + (B pow n) * c n
       = sum {i | i < n} (\i. (B pow i) * u i) + c 0`,
  MAP_EVERY X_GEN_TAC [`B:real`; `v:num->real`; `u:num->real`; `c:num->real`] THEN
  INDUCT_TAC THENL
   [REWRITE_TAC[SUM_CLAUSES_NUMSEG_LT; real_pow; REAL_MUL_LID;
                REAL_ADD_LID; REAL_ADD_RID; REAL_OF_NUM_EQ; ARITH];
    POP_ASSUM (fun ih -> DISCH_THEN (fun heqs ->
      let n_tm = `n:num` in
      let i = `i:num` in
      let lt_i_n = `i < (n:num)` in
      let step_imp = SPECL [i; n_tm] DEV_LT_SUC_IMP in
      let eq_i = MP (SPEC i heqs) (MP step_imp (ASSUME lt_i_n)) in
      let hpre = GEN i (DISCH lt_i_n eq_i) in
      let tel_pre = MP ih hpre in
      let eqn = MP (SPEC n_tm heqs) (SPEC n_tm DEV_LT_SUC) in
      let scaled0 = AP_TERM (mk_comb(r_mul_tm, mk_rpow `B:real` n_tm)) eqn in
      let scaled = REWRITE_RULE [REAL_ADD_LDISTRIB; REAL_MUL_ASSOC; DEV_RPOW_SUC_R] scaled0 in
      let fv = `\i:num. ((B:real) pow i) * (v:num->real) i` in
      let fu = `\i:num. ((B:real) pow i) * (u:num->real) i` in
      let fvar = `f:num->real` in
      let sv_step = BETA_RULE (SPEC n_tm (INST [fv, fvar] (CONJUNCT2 SUM_CLAUSES_NUMSEG_LT))) in
      let su_step = BETA_RULE (SPEC n_tm (INST [fu, fvar] (CONJUNCT2 SUM_CLAUSES_NUMSEG_LT))) in
      let ltel, rtel = dest_eq (concl tel_pre) in
      let sv_n, _ = dest_binop r_add_tm ltel in
      let su_n, _ = dest_binop r_add_tm rtel in
      let cc = snd (dest_binop r_add_tm rtel) in
      let lsc, rsc = dest_eq (concl scaled) in
      let x, q = dest_binop r_add_tm lsc in
      let y, z = dest_binop r_add_tm rsc in
      let inst_add = SPECL [sv_n; x; q; y; z; su_n; cc] DEV_R_ADD_STEP in
      let step_eq = MP inst_add (CONJ tel_pre scaled) in
      let add1n = SYM (SPEC n_tm ADD1) in
      let step_th = REWRITE_RULE [add1n; SYM sv_step; SYM su_step; REAL_ADD_ASSOC] step_eq in
      ACCEPT_TAC step_th)) ]);;
print_string "L_DEV_WC_TEL_N_R\n";;
let DEV_WC_TEL_N_R = prove(
  `!B:real (v:num->real) (u:num->real) (c:num->real) n.
     0 < n /\
     (!i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> sum (0..n - 1) (\i. (B pow i) * v i) + (B pow n) * c n
       = sum (0..n - 1) (\i. (B pow i) * u i) + c 0`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    let hpos = CONJUNCT1 h and heq = CONJUNCT2 h in
    let n = `n:num` in
    let tel_lt = MP (SPECL [`B:real`;`v:num->real`;`u:num->real`;`c:num->real`; n] DEV_WC_TEL_LT_R) heq in
    let numseg_eq = MP (SPEC n DEV_NUMSEG_LT_POS) hpos in
    let tel = REWRITE_RULE [numseg_eq] tel_lt in
    ACCEPT_TAC tel));;
print_string "L_DEV_WC_TEL_LT_R_ALT\n";;
let DEV_WC_TEL_LT_R_ALT = prove(
  `!B:real (v:num->real) (u:num->real) (c:num->real) n.
     (!i. i < n ==> B * c (i + 1) + v i = u i + c i)
     ==> sum {i | i < n} (\i. (B pow i) * v i) + (B pow n) * c n
       = sum {i | i < n} (\i. (B pow i) * u i) + c 0`,
  MAP_EVERY X_GEN_TAC [`B:real`; `v:num->real`; `u:num->real`; `c:num->real`] THEN
  INDUCT_TAC THENL
   [REWRITE_TAC[SUM_CLAUSES_NUMSEG_LT; real_pow; REAL_MUL_LID;
                REAL_ADD_LID; REAL_ADD_RID; REAL_OF_NUM_EQ; ARITH];
    POP_ASSUM (fun ih -> DISCH_THEN (fun heqs ->
      let n_tm = `n:num` in
      let i = `i:num` in
      let lt_i_n = `i < (n:num)` in
      let step_imp = SPECL [i; n_tm] DEV_LT_SUC_IMP in
      let eq_i = MP (SPEC i heqs) (MP step_imp (ASSUME lt_i_n)) in
      let hpre = GEN i (DISCH lt_i_n eq_i) in
      let tel_pre = MP ih hpre in
      let eqn = MP (SPEC n_tm heqs) (SPEC n_tm DEV_LT_SUC) in
      let scaled0 = AP_TERM (mk_comb(r_mul_tm, mk_rpow `B:real` n_tm)) eqn in
      let scaled = REWRITE_RULE [REAL_ADD_LDISTRIB; REAL_MUL_ASSOC; DEV_RPOW_SUC_R] scaled0 in
      let fv = `\i:num. ((B:real) pow i) * (v:num->real) i` in
      let fu = `\i:num. ((B:real) pow i) * (u:num->real) i` in
      let fvar = `f:num->real` in
      let sv_step = BETA_RULE (SPEC n_tm (INST [fv, fvar] (CONJUNCT2 SUM_CLAUSES_NUMSEG_LT))) in
      let su_step = BETA_RULE (SPEC n_tm (INST [fu, fvar] (CONJUNCT2 SUM_CLAUSES_NUMSEG_LT))) in
      let ltel, rtel = dest_eq (concl tel_pre) in
      let sv_n, _ = dest_binop r_add_tm ltel in
      let su_n, _ = dest_binop r_add_tm rtel in
      let cc = snd (dest_binop r_add_tm rtel) in
      let lsc, rsc = dest_eq (concl scaled) in
      let q, x = dest_binop r_add_tm lsc in
      let y, z = dest_binop r_add_tm rsc in
      let inst_add = SPECL [sv_n; x; q; y; z; su_n; cc] DEV_R_ADD_STEP2 in
      let step_eq = MP inst_add (CONJ tel_pre scaled) in
      let add1n = SYM (SPEC n_tm ADD1) in
      let step_th = REWRITE_RULE [add1n; SYM sv_step; SYM su_step] step_eq in
      ACCEPT_TAC step_th)) ]);;
print_string "L_DEV_WC_TEL_N_R_ALT\n";;
let DEV_WC_TEL_N_R_ALT = prove(
  `!B:real (v:num->real) (u:num->real) (c:num->real) n.
     0 < n /\
     (!i. i < n ==> B * c (i + 1) + v i = u i + c i)
     ==> sum (0..n - 1) (\i. (B pow i) * v i) + (B pow n) * c n
       = sum (0..n - 1) (\i. (B pow i) * u i) + c 0`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    let hpos = CONJUNCT1 h and heq = CONJUNCT2 h in
    let n = `n:num` in
    let tel_lt = MP (SPECL [`B:real`;`v:num->real`;`u:num->real`;`c:num->real`; n] DEV_WC_TEL_LT_R_ALT) heq in
    let numseg_eq = MP (SPEC n DEV_NUMSEG_LT_POS) hpos in
    let tel = REWRITE_RULE [numseg_eq] tel_lt in
    ACCEPT_TAC tel));;
print_string "L_BOR_STEP\n";;
let BOR_STEP = prove(
  `!B cnext ccur v u:real. --B * cnext + v = u - ccur ==> B * --cnext + v = u + --ccur`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[REAL_MUL_LNEG; REAL_MUL_RNEG; real_sub; REAL_NEG_NEG] THEN
  DISCH_THEN ACCEPT_TAC);;
print_string "L_DEV_BOR_TEL_LT_R_ALT\n";;
let DEV_BOR_TEL_LT_R_ALT = prove(
  `!B:real (v:num->real) (u:num->real) (c:num->real) n.
     (!i. i < n ==> --B * c (i + 1) + v i = u i - c i)
     ==> sum {i | i < n} (\i. (B pow i) * v i) - (B pow n) * c n
       = sum {i | i < n} (\i. (B pow i) * u i) - c 0`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    let B = `B:real` and v=`v:num->real` and u=`u:num->real` and c=`c:num->real` and n=`n:num` in
    let cneg = mk_abs(`i:num`, mk_comb(r_neg_tm, mk_comb(c, `i:num`))) in
    let heq' = GEN `i:num` (DISCH `i < n`
      (MATCH_MP BOR_STEP (MP (SPEC `i:num` h) (ASSUME `i < n`)))) in
    let tel = BETA_RULE (MP (BETA_RULE (SPECL [B;v;u;cneg;n] DEV_WC_TEL_LT_R_ALT)) heq') in
    let tel' = REWRITE_RULE [REAL_MUL_RNEG; GSYM real_sub] tel in
    ACCEPT_TAC tel'));;
print_string "L_DEV_BOR_TEL_N_R_ALT\n";;
let DEV_BOR_TEL_N_R_ALT = prove(
  `!B:real (v:num->real) (u:num->real) (c:num->real) n.
     0 < n /\
     (!i. i < n ==> --B * c (i + 1) + v i = u i - c i)
     ==> sum (0..n - 1) (\i. (B pow i) * v i) - (B pow n) * c n
       = sum (0..n - 1) (\i. (B pow i) * u i) - c 0`,
  REPEAT GEN_TAC THEN DISCH_THEN(fun h ->
    let hpos = CONJUNCT1 h and heq = CONJUNCT2 h in
    let n = `n:num` in
    let tel_lt = MP (SPECL [`B:real`;`v:num->real`;`u:num->real`;`c:num->real`; n] DEV_BOR_TEL_LT_R_ALT) heq in
    let numseg_eq = MP (SPEC n DEV_NUMSEG_LT_POS) hpos in
    let tel = REWRITE_RULE [numseg_eq] tel_lt in
    ACCEPT_TAC tel));;

(* ---------- carry and bound lemmas ---------- *)
print_string "L_MONT_CELL_CARRY_ZERO\n";;
let MONT_CELL_CARRY_ZERO = prove(
  `!P:real HI:real LO:real V1:real H1:real V2:real H2:real PREV:real TOLD:real C1:real (b2:bool) C3:real (b4:bool).
     &0 <= HI /\ &0 <= LO /\ &0 <= V1 /\ &0 <= H1 /\
     &0 <= V2 /\ &0 <= H2 /\
     &0 <= PREV /\ PREV <= &18446744073709551615 /\
     &0 <= TOLD /\ TOLD <= &18446744073709551615 /\
     P <= &340282366920938463426481119284349108225 /\
     &18446744073709551616 * HI + LO = P /\
     &18446744073709551616 * C1 + V1 = LO + PREV /\
     &18446744073709551616 * &(bitval b2) + H1 = HI + C1 /\
     &18446744073709551616 * C3 + V2 = V1 + TOLD /\
     &18446744073709551616 * &(bitval b4) + H2 = H1 + C3
     ==> &(bitval b2) = &0 /\ &(bitval b4) = &0`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  SUBGOAL_THEN `&(bitval b2) + &(bitval b4) < &1` ASSUME_TAC THENL
   [ASM_REAL_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&0 <= &(bitval b2) /\ &(bitval b2) <= &1` STRIP_ASSUME_TAC THENL
   [REWRITE_TAC[REAL_POS; REAL_OF_NUM_LE] THEN MP_TAC (ISPEC `b2:bool` BITVAL_BOUND) THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&0 <= &(bitval b4) /\ &(bitval b4) <= &1` STRIP_ASSUME_TAC THENL
   [REWRITE_TAC[REAL_POS; REAL_OF_NUM_LE] THEN MP_TAC (ISPEC `b4:bool` BITVAL_BOUND) THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&(bitval b2) < &1` ASSUME_TAC THENL [ASM_REAL_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `&(bitval b4) < &1` ASSUME_TAC THENL [ASM_REAL_ARITH_TAC; ALL_TAC] THEN
  CONJ_TAC THENL
   [MP_TAC (SPEC `b2:bool` BITVAL_ZERO_LT1) THEN ASM_REWRITE_TAC[];
    MP_TAC (SPEC `b4:bool` BITVAL_ZERO_LT1) THEN ASM_REWRITE_TAC[]]);;

print_string "L_MONT_CARRY_ZERO_LT\n";;
let MONT_CARRY_ZERO_LT = prove(
  `!b:bool s rhs K:real.
     &1 < &18446744073709551616 /\ &0 <= s /\ rhs <= K /\
     K < &18446744073709551616 /\
     &18446744073709551616 * &(bitval b) + s = rhs
     ==> &(bitval b) = &0`,
  REPEAT GEN_TAC THEN DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  SUBGOAL_THEN `&(bitval b) < &1` ASSUME_TAC THENL
   [ASM_REAL_ARITH_TAC; ALL_TAC] THEN
  MATCH_ACCEPT_TAC (MATCH_MP (SPEC `b:bool` BITVAL_ZERO_LT1)
    (ASSUME `&(bitval b) < &1`)));;

print_string "L_MONT_TOP_BORROW_ZERO\n";;
let MONT_TOP_BORROW_ZERO = prove(
  `!s:real (b:bool) t:real.
     &0 <= s /\ s <= &18446744073709551615 /\
     t = s - &18446744073709551616 * &(bitval b) /\ -- &1 < t
     ==> &(bitval b) = &0`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `b:bool` THENL
   [REWRITE_TAC[BITVAL_CLAUSES; REAL_MUL_RID] THEN
    DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN ASM_REAL_ARITH_TAC;
    REWRITE_TAC[BITVAL_CLAUSES] THEN
    DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
    MATCH_ACCEPT_TAC (REFL `(&0:real)`)]);;

print_string "L_MONT_SUB_ZERO2\n";;
let MONT_SUB_ZERO2 = prove(
  `!s:int64 (c:bool) a:int64 b:int64.
     --(&18446744073709551616) * &(bitval c) + &(val s) =
       &(val a) - &(val b) /\
     &(val a) = &(val b) /\
     &(val s) < &18446744073709551616
     ==> &(val s) = &0 /\ &(bitval c) = &0`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  MP_TAC (SPECL [`s:int64`; `c:bool`] MONT_SUB_ZERO) THEN
  DISCH_THEN MATCH_MP_TAC THEN CONJ_TAC THENL
   [ASM_REAL_ARITH_TAC;
    MP_TAC (ISPEC `s:int64` VAL_LT_B_REAL) THEN
    REWRITE_TAC[DEV_B64_EQ] THEN DISCH_THEN ACCEPT_TAC]);;

print_string "L_MONT_FOLD_EQ\n";;
let MONT_FOLD_EQ = prove(
  `!w C:real. C = &0
     ==> &18446744073709551616 * C + w = w + &0`,
  REPEAT GEN_TAC THEN DISCH_THEN SUBST1_TAC THEN REAL_ARITH_TAC);;

print_string "L_MONT_ZERO_BOUND\n";;
let MONT_ZERO_BOUND = prove(
  `&0 <= &0 /\ &0 <= &18446744073709551615`,
  REWRITE_TAC[REAL_POS; REAL_OF_NUM_LE] THEN ARITH_TAC);;

print_string "L_PINMOD\n";;
let PINMOD = prove(
  `(1594163068045332025 * 4294967305) MOD 2 EXP 64 = 1`,
  CONV_TAC NUM_REDUCE_CONV);;

print_string "PROTO_LEMMAS_OK\n";;
