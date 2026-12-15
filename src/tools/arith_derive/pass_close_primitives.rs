//! Reusable HOL Light arithmetic primitives for the `madd` pass-carries closing.
//!
//! T11.103.8 + T11.104.16: the closing tactic of XCII.438 originally carried
//! every supporting lemma as one 791-line text.  The lemmas below are the
//! routine-independent arithmetic steps of that closing: the pass-carries
//! witness, the `MOD`/`DIV` identity and split lemma, the partial-sum bound, the
//! real-to-natural carry bridges (`CARRY2`, `CARRY3`, `CARRYM`), the total
//! conservation identity and its zero top-carry consequence, the partial-sum
//! total bound, the generic `nsum` split, the `MIN` projections and the
//! 64-bit word-clock lemma.  None names the routine, a register, a state or a
//! benchmark path, so each can be reused by any closing that needs the same
//! arithmetic fact.
//!
//! Each primitive is authored once as a macro literal (the single source of
//! truth).  The typed [`PassClosePrimitive`] view and the named `pub const`
//! strings are derived from those same macros, and `pass_close.rs` assembles
//! `PASS_CLOSE_TACTIC` from them with `concat!`; there is no second copy of the
//! text.  The retained routine-specific wrapper (shape selectors, term
//! destructuring and the final `TOTAL_EQ`/`CS6_ZERO` wiring) stays in
//! `pass_close.rs` and is recorded as the routine-specific text.

/// `let MADD_PASS_CARRIES = prove ... in` — reusable arithmetic primitive.
macro_rules! madd_pass_carries_text {
    () => {
        r####"let MADD_PASS_CARRIES = prove
 (`!qB:num qB2:num qB3:num qh0:num ql0:num qP:num qS4:num qS5:num qS6:num
     qC:num qPM:num qPH:num qK1:num.
     qB = 2 EXP 64 /\ qB2 = qB*qB /\ qB3 = qB2*qB /\
     qP = qPH*qB + qPM /\
     ql0 + qPM = qS4 + qB*qK1 /\
     qS4 < qB /\ qS5 < qB /\ qS6 < qB /\
     qB*qh0 + ql0 + qP = qS4 + qB*qS5 + qB2*qS6 + qB3*qC
     ==> ?plo:num hp:num k1:num k2:num a13:num a14:num a15:num.
           qB = 2 EXP 64 /\ qB2 = qB*qB /\ qB3 = qB2*qB /\
           a13 + qB*a14 + qB2*a15 = qB*qh0 + ql0 /\
           plo + qB*hp = qP /\
           a13 + plo = qS4 + qB*k1 /\
           a14 + hp + k1 = qS5 + qB*k2 /\
           a15 + k2 = qS6 + qB*qC`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  EXISTS_TAC `qPM:num` THEN EXISTS_TAC `qPH:num` THEN
  EXISTS_TAC `qK1:num` THEN EXISTS_TAC `(qS6 + qB*qC):num` THEN
  EXISTS_TAC `ql0:num` THEN EXISTS_TAC `qh0:num` THEN EXISTS_TAC `(0:num)` THEN
  REPEAT CONJ_TAC THENL
   [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ;
     CONV_TAC NUM_RING ;
     MATCH_MP_TAC (NUM_RING
       `(qB:num) = 2 EXP 64 /\ qP = qPH*qB + qPM
        ==> qPM + qB*qPH = qP`) THEN ASM_REWRITE_TAC[] ;
     MATCH_ACCEPT_TAC (ASSUME `ql0 + qPM = qS4 + qB*qK1`) ;
     MATCH_MP_TAC (NUM_RING
       `(qB:num) = 2 EXP 64 /\ qB2 = qB*qB /\ qB3 = qB2*qB /\
        qP = qPH*qB + qPM /\ ql0 + qPM = qS4 + qB*qK1 /\
        qB*qh0 + ql0 + qP = qS4 + qB*qS5 + qB2*qS6 + qB3*qC
        ==> qh0 + qPH + qK1 = qS5 + qB*(qS6 + qB*qC)`) THEN ASM_REWRITE_TAC[] ;
     CONV_TAC NUM_RING ]) in"####
    };
}
pub(crate) use madd_pass_carries_text;
pub const MADD_PASS_CARRIES: &str = madd_pass_carries_text!();

/// `let MOD_DIV_ID = prove ... in` — reusable arithmetic primitive.
macro_rules! mod_div_id_text {
    () => {
        r####"let MOD_DIV_ID = prove
 (`!n b r q:num. ~(b = 0) /\ r = n MOD b /\ q = n DIV b ==> n = r + b*q`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST1_TAC (ASSUME `r:num = n MOD b`) THEN
  SUBST1_TAC (ASSUME `q:num = n DIV b`) THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `n DIV b * b + n MOD b` THEN CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (CONJUNCT1 (MATCH_MP (SPECL [`n:num`;`b:num`] DIVISION)
                                  (ASSUME `~(b = 0)`))) ;
     SUBGOAL_THEN `n DIV b * b = b * (n DIV b)` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (SPECL [`n DIV b:num`;`b:num`] MULT_SYM) ; ALL_TAC ] THEN
     REWRITE_TAC[(ASSUME `n DIV b * b = b * (n DIV b)`)] THEN
     MATCH_ACCEPT_TAC (SPECL [`b * (n DIV b):num`;`n MOD b:num`] ADD_SYM) ]) in"####
    };
}
pub(crate) use mod_div_id_text;
pub const MOD_DIV_ID: &str = mod_div_id_text!();

/// `let sft_opt = prove ... in` — reusable arithmetic primitive.
macro_rules! mod_div_split_text {
    () => {
        r####"let sft_opt =
   try Some (prove
 (`!b b2 b3 h0 l0 pp s4 s5 s6 cc pm kk:num.
     b = 2 EXP 64 /\ b2 = b*b /\ b3 = b2*b /\
     pm = pp MOD b /\ kk = (l0 + pm) DIV b /\
     s4 < b /\ l0 < 2 EXP 64 /\
     b*h0 + l0 + pp = s4 + b*s5 + b2*s6 + b3*cc
     ==> l0 + pm = s4 + b*kk`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(b = 0)` ASSUME_TAC THENL
   [ UNDISCH_TAC `b = 2 EXP 64` THEN DISCH_THEN SUBST1_TAC THEN
     CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBGOAL_THEN `b*h0 + l0 + pp = s4 + b*(s5 + b*s6 + b2*cc)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (NUM_RING
       `(b:num) = 2 EXP 64 /\ b2 = b*b /\ b3 = b2*b /\
        b*h0 + l0 + pp = s4 + b*s5 + b2*s6 + b3*cc
        ==> b*h0 + l0 + pp = s4 + b*(s5 + b*s6 + b2*cc)`) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(b*h0 + l0 + pp) MOD b = (s4 + b*(s5 + b*s6 + b2*cc)) MOD b` ASSUME_TAC THENL
   [ REWRITE_TAC[(ASSUME `b*h0 + l0 + pp = s4 + b*(s5 + b*s6 + b2*cc)`)] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(b*h0 + l0 + pp) MOD b = (l0 + pp) MOD b` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_MULT_ADD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(s4 + b*(s5 + b*s6 + b2*cc)) MOD b = s4 MOD b` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_MULT_ADD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `s4 MOD b = s4` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (MATCH_MP (SPECL [`s4:num`;`b:num`] MOD_LT) (ASSUME `s4 < b`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pp) MOD b = s4 MOD b` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `(b*h0 + l0 + pp) MOD b = (l0 + pp) MOD b`);
        (ASSUME `(s4 + b*(s5 + b*s6 + b2*cc)) MOD b = s4 MOD b`)]
        (ASSUME `(b*h0 + l0 + pp) MOD b = (s4 + b*(s5 + b*s6 + b2*cc)) MOD b`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pp) MOD b = s4` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `s4 MOD b = s4`)]
        (ASSUME `(l0 + pp) MOD b = s4 MOD b`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `l0 MOD b = l0` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (MATCH_MP (SPECL [`l0:num`;`b:num`] MOD_LT)
        (REWRITE_RULE[GSYM (ASSUME `b = 2 EXP 64`)] (ASSUME `l0 < 2 EXP 64`))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pm) MOD b = (l0 + pp) MOD b` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `l0 MOD b = l0`);
        (GSYM (ASSUME `pm = pp MOD b`))]
        (SPECL [`l0:num`;`pp:num`;`b:num`] MOD_ADD_MOD)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pm) MOD b = s4` ASSUME_TAC THENL
   [ MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `(l0 + pp) MOD b` THEN CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC (ASSUME `(l0 + pm) MOD b = (l0 + pp) MOD b`) ;
        MATCH_ACCEPT_TAC (ASSUME `(l0 + pp) MOD b = s4`) ] ; ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`l0 + pm:num`;`b:num`;`s4:num`;`kk:num`] MOD_DIV_ID) THEN
  REPEAT CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (ASSUME `~(b = 0)`) ;
     MATCH_ACCEPT_TAC (SYM (ASSUME `(l0 + pm) MOD b = s4`)) ;
     MATCH_ACCEPT_TAC (ASSUME `kk = (l0 + pm) DIV b`) ]))
   with e -> (print_string ("SPLIT_LEMMA_EXN: " ^ Printexc.to_string e ^ "\n");
              print_newline(); None) in"####
    };
}
pub(crate) use mod_div_split_text;
pub const MOD_DIV_SPLIT: &str = mod_div_split_text!();

/// `let PARTIAL_SUM_BOUND = prove ... in` — reusable arithmetic primitive.
macro_rules! partial_sum_bound_text {
    () => {
        r####"let PARTIAL_SUM_BOUND = prove
  (`!a b m n i j:num. m < 2 EXP 64
      ==> nsum {k | k < (MIN (SUC i) m) - (SUC i - n) - j}
            (\k. bigdigit b (i - (SUC i - n + k)) * bigdigit a (SUC i - n + k))
          <= (2 EXP 64 - 1) EXP 3`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   SUBGOAL_THEN `(2 EXP 64 - 1) EXP 3 = (2 EXP 64 - 1) * ((2 EXP 64 - 1) * (2 EXP 64 - 1))` SUBST1_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   MATCH_MP_TAC LE_TRANS THEN
   EXISTS_TAC `((MIN (SUC i) m) - (SUC i - n) - j) * ((2 EXP 64 - 1) * (2 EXP 64 - 1))` THEN
   CONJ_TAC THENL
    [ MATCH_MP_TAC LE_TRANS THEN
      EXISTS_TAC `nsum {k | k < (MIN (SUC i) m) - (SUC i - n) - j} (\k. (2 EXP 64 - 1) * (2 EXP 64 - 1))` THEN
      CONJ_TAC THENL
       [ MATCH_MP_TAC NSUM_LE THEN
         REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN
         X_GEN_TAC `k:num` THEN DISCH_TAC THEN
         MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THENL
          [ MP_TAC (ISPECL [`b:num`; `i - (SUC i - n + k)`] BIGDIGIT_BOUND) THEN ARITH_TAC ;
            MP_TAC (ISPECL [`a:num`; `SUC i - n + k`] BIGDIGIT_BOUND) THEN ARITH_TAC ] ;
         SIMP_TAC[LE_REFL; NSUM_CONST; FINITE_NUMSEG_LT; CARD_NUMSEG_LT] ] ;
      REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN
      SUBGOAL_THEN `MIN (SUC i) m - (SUC i - n) - j <= m` ASSUME_TAC THENL
       [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `MIN (SUC i) m - (SUC i - n)` THEN
         CONJ_TAC THENL
          [ ARITH_TAC ;
            MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `MIN (SUC i) m` THEN
            CONJ_TAC THENL [ ARITH_TAC ; REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC ] ] ;
         ALL_TAC ] THEN
      UNDISCH_TAC `MIN (SUC i) m - (SUC i - n) - j <= m` THEN
      UNDISCH_TAC `m < 2 EXP 64` THEN
      SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` SUBST1_TAC THENL
       [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN ARITH_TAC ]) in"####
    };
}
pub(crate) use partial_sum_bound_text;
pub const PARTIAL_SUM_BOUND: &str = partial_sum_bound_text!();

/// `let CARRY2 = prove ... in` — reusable arithmetic primitive.
macro_rules! carry2_text {
    () => {
        r####"let CARRY2 = prove
  (`!cs:num S:num x:num y:num.
      &2 pow 64 * &cs + &S = &x + &y
      ==> (2 EXP 64) * cs + S = x + y`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MP_TAC (ASSUME `&2 pow 64 * &cs + &S = &x + &y`) THEN
   REWRITE_TAC[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ] THEN
   DISCH_TAC THEN ASM_REWRITE_TAC[]) in"####
    };
}
pub(crate) use carry2_text;
pub const CARRY2: &str = carry2_text!();

/// `let CARRY3 = prove ... in` — reusable arithmetic primitive.
macro_rules! carry3_text {
    () => {
        r####"let CARRY3 = prove
  (`!cs:num S:num x:num y:num z:num.
      &2 pow 64 * &cs + &S = &x + &y + &z
      ==> (2 EXP 64) * cs + S = x + y + z`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MP_TAC (ASSUME `&2 pow 64 * &cs + &S = &x + &y + &z`) THEN
   REWRITE_TAC[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ] THEN
   DISCH_TAC THEN ASM_REWRITE_TAC[]) in"####
    };
}
pub(crate) use carry3_text;
pub const CARRY3: &str = carry3_text!();

/// `let CARRYM = prove ... in` — reusable arithmetic primitive.
macro_rules! carrym_text {
    () => {
        r####"let CARRYM = prove
  (`!cs:num S:num x:num y:num.
      &2 pow 64 * &cs + &S = &x * &y
      ==> (2 EXP 64) * cs + S = x * y`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MP_TAC (ASSUME `&2 pow 64 * &cs + &S = &x * &y`) THEN
   REWRITE_TAC[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ] THEN
   DISCH_TAC THEN ASM_REWRITE_TAC[]) in"####
    };
}
pub(crate) use carrym_text;
pub const CARRYM: &str = carrym_text!();

/// `let TOTAL_EQ = prove ... in` — reusable arithmetic primitive.
macro_rules! total_eq_text {
    () => {
        r####"let TOTAL_EQ = prove
  (`!B B2 B3 h0 l0 P P' M cs4 cs5 cs6 S4 S5 S6 X Y Z C' mu mh:num.
      B = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
      B*cs4 + S4 = X + mu /\
      B*cs5 + S5 = Y + mh + cs4 /\
      B*cs6 + S6 = Z + cs5 /\
      B*mh + mu = M /\
      X + B*Y + B2*Z + B3*C' = B*h0 + l0 + P' /\
      C' = 0 /\ P = P' + M
      ==> S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P`,
   REPEAT GEN_TAC THEN
   MATCH_ACCEPT_TAC (NUM_RING
    `(B:num) = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
     B*cs4 + S4 = X + mu /\
     B*cs5 + S5 = Y + mh + cs4 /\
     B*cs6 + S6 = Z + cs5 /\
     B*mh + mu = M /\
     X + B*Y + B2*Z + B3*C' = B*h0 + l0 + P' /\
     C' = 0 /\ P = P' + M
     ==> S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P`)) in"####
    };
}
pub(crate) use total_eq_text;
pub const TOTAL_EQ: &str = total_eq_text!();

/// `let CS6_ZERO = prove ... in` — reusable arithmetic primitive.
macro_rules! cs6_zero_text {
    () => {
        r####"let CS6_ZERO = prove
  (`!B B2 B3 h0 l0 P S4 S5 S6 cs6:num.
      S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P /\
      B*h0 + l0 + P < B3
      ==> cs6 = 0`,
   REPEAT GEN_TAC THEN STRIP_TAC THEN
   ASM_CASES_TAC `cs6 = 0` THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
   SUBGOAL_THEN `1 <= cs6` ASSUME_TAC THENL
    [ UNDISCH_TAC `~(cs6 = 0)` THEN ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `B3 <= B3 * cs6` ASSUME_TAC THENL
    [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `B3 * 1` THEN CONJ_TAC THENL
       [ REWRITE_TAC[MULT_CLAUSES; LE_REFL] ;
         MATCH_MP_TAC LE_MULT2 THEN REWRITE_TAC[LE_REFL] THEN FIRST_ASSUM ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   UNDISCH_TAC `S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P` THEN
   UNDISCH_TAC `B*h0 + l0 + P < B3` THEN
   UNDISCH_TAC `B3 <= B3 * cs6` THEN
   ARITH_TAC) in"####
    };
}
pub(crate) use cs6_zero_text;
pub const CS6_ZERO: &str = cs6_zero_text!();

/// `let P_TOTAL_BOUND = prove ... in` — reusable arithmetic primitive.
macro_rules! p_total_bound_text {
    () => {
        r####"let P_TOTAL_BOUND = prove
  (`!B h0 l0 P:num.
      B = 2 EXP 64 /\ h0 < B /\ l0 < B /\ P <= (B - 1) EXP 3
      ==> B*h0 + l0 + P < 2 EXP (3 * 64)`,
   REPEAT GEN_TAC THEN STRIP_TAC THEN
   SUBST_ALL_TAC (ASSUME `(B:num) = 2 EXP 64`) THEN
   SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` ASSUME_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   SUBST_ALL_TAC (ASSUME `2 EXP 64 = 18446744073709551616`) THEN
   SUBGOAL_THEN `(18446744073709551616 - 1) EXP 3 = 6277101735386680762814942322444851025767571854389858533375` ASSUME_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   SUBST_ALL_TAC (ASSUME `(18446744073709551616 - 1) EXP 3 = 6277101735386680762814942322444851025767571854389858533375`) THEN
   SUBGOAL_THEN `2 EXP (3 * 64) = 6277101735386680763835789423207666416102355444464034512896` ASSUME_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   SUBST_ALL_TAC (ASSUME `2 EXP (3 * 64) = 6277101735386680763835789423207666416102355444464034512896`) THEN
   ASM_ARITH_TAC) in"####
    };
}
pub(crate) use p_total_bound_text;
pub const P_TOTAL_BOUND: &str = p_total_bound_text!();

/// `let SPLIT_GENERIC = prove ... in` — reusable arithmetic primitive.
macro_rules! split_generic_text {
    () => {
        r####"let SPLIT_GENERIC = prove
  (`!f:num->num K:num.
      0 < K
      ==> nsum {j | j < K} f = nsum {j | j < K - 1} f + f (K - 1)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   SUBGOAL_THEN `K = SUC (K - 1)` ASSUME_TAC THENL
    [ UNDISCH_TAC `0 < K` THEN ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `nsum {j | j < SUC (K - 1)} f = nsum {j | j < K - 1} f + f (K - 1)` ASSUME_TAC THENL
    [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT] ;
      MATCH_ACCEPT_TAC (REWRITE_RULE[SYM (ASSUME `K = SUC (K - 1)`)]
        (ASSUME `nsum {j | j < SUC (K - 1)} f = nsum {j | j < K - 1} f + f (K - 1)`)) ]) in"####
    };
}
pub(crate) use split_generic_text;
pub const SPLIT_GENERIC: &str = split_generic_text!();

/// `let MIN_LE_L = prove ... in` — reusable arithmetic primitive.
macro_rules! min_le_l_text {
    () => {
        r####"let MIN_LE_L = prove
  (`!a b:num. MIN a b <= a`,
   REPEAT GEN_TAC THEN REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC) in"####
    };
}
pub(crate) use min_le_l_text;
pub const MIN_LE_L: &str = min_le_l_text!();

/// `let MIN_LE_R = prove ... in` — reusable arithmetic primitive.
macro_rules! min_le_r_text {
    () => {
        r####"let MIN_LE_R = prove
  (`!a b:num. MIN a b <= b`,
   REPEAT GEN_TAC THEN REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC) in"####
    };
}
pub(crate) use min_le_r_text;
pub const MIN_LE_R: &str = min_le_r_text!();

/// `let WORD_P64 = prove ... in` — reusable arithmetic primitive.
macro_rules! word_p64_text {
    () => {
        r####"let WORD_P64 = prove
  (`!k:num. word(k + 18446744073709551616):int64 = word k`,
   GEN_TAC THEN
   ONCE_REWRITE_TAC[WORD_ADD] THEN
   SUBGOAL_THEN `word(18446744073709551616):int64 = word 0` SUBST1_TAC THENL
    [ CONV_TAC WORD_REDUCE_CONV ; ALL_TAC ] THEN
   REWRITE_TAC[WORD_ADD_0]) in"####
    };
}
pub(crate) use word_p64_text;
pub const WORD_P64: &str = word_p64_text!();

/// The reusable arithmetic primitives of the `madd` closing, in assembly order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PassClosePrimitive {
    MaddPassCarries,
    ModDivId,
    ModDivSplit,
    PartialSumBound,
    Carry2,
    Carry3,
    CarryM,
    TotalEq,
    Cs6Zero,
    PTotalBound,
    SplitGeneric,
    MinLeL,
    MinLeR,
    WordP64,
}

impl PassClosePrimitive {
    /// Every primitive, in the order the closing binds them.
    pub const ALL: &'static [PassClosePrimitive] = &[
        PassClosePrimitive::MaddPassCarries,
        PassClosePrimitive::ModDivId,
        PassClosePrimitive::ModDivSplit,
        PassClosePrimitive::PartialSumBound,
        PassClosePrimitive::Carry2,
        PassClosePrimitive::Carry3,
        PassClosePrimitive::CarryM,
        PassClosePrimitive::TotalEq,
        PassClosePrimitive::Cs6Zero,
        PassClosePrimitive::PTotalBound,
        PassClosePrimitive::SplitGeneric,
        PassClosePrimitive::MinLeL,
        PassClosePrimitive::MinLeR,
        PassClosePrimitive::WordP64,
    ];

    /// Stable component name (matches the `pub const`).
    pub const fn name(self) -> &'static str {
        match self {
            PassClosePrimitive::MaddPassCarries => "MADD_PASS_CARRIES",
            PassClosePrimitive::ModDivId => "MOD_DIV_ID",
            PassClosePrimitive::ModDivSplit => "MOD_DIV_SPLIT",
            PassClosePrimitive::PartialSumBound => "PARTIAL_SUM_BOUND",
            PassClosePrimitive::Carry2 => "CARRY2",
            PassClosePrimitive::Carry3 => "CARRY3",
            PassClosePrimitive::CarryM => "CARRYM",
            PassClosePrimitive::TotalEq => "TOTAL_EQ",
            PassClosePrimitive::Cs6Zero => "CS6_ZERO",
            PassClosePrimitive::PTotalBound => "P_TOTAL_BOUND",
            PassClosePrimitive::SplitGeneric => "SPLIT_GENERIC",
            PassClosePrimitive::MinLeL => "MIN_LE_L",
            PassClosePrimitive::MinLeR => "MIN_LE_R",
            PassClosePrimitive::WordP64 => "WORD_P64",
        }
    }

    /// The HOL Light `let` binding name of this primitive.
    pub const fn binding(self) -> &'static str {
        match self {
            PassClosePrimitive::MaddPassCarries => "MADD_PASS_CARRIES",
            PassClosePrimitive::ModDivId => "MOD_DIV_ID",
            PassClosePrimitive::ModDivSplit => "sft_opt",
            PassClosePrimitive::PartialSumBound => "PARTIAL_SUM_BOUND",
            PassClosePrimitive::Carry2 => "CARRY2",
            PassClosePrimitive::Carry3 => "CARRY3",
            PassClosePrimitive::CarryM => "CARRYM",
            PassClosePrimitive::TotalEq => "TOTAL_EQ",
            PassClosePrimitive::Cs6Zero => "CS6_ZERO",
            PassClosePrimitive::PTotalBound => "P_TOTAL_BOUND",
            PassClosePrimitive::SplitGeneric => "SPLIT_GENERIC",
            PassClosePrimitive::MinLeL => "MIN_LE_L",
            PassClosePrimitive::MinLeR => "MIN_LE_R",
            PassClosePrimitive::WordP64 => "WORD_P64",
        }
    }

    /// The primitive's HOL Light source text (the macro literal itself).
    pub const fn text(self) -> &'static str {
        match self {
            PassClosePrimitive::MaddPassCarries => MADD_PASS_CARRIES,
            PassClosePrimitive::ModDivId => MOD_DIV_ID,
            PassClosePrimitive::ModDivSplit => MOD_DIV_SPLIT,
            PassClosePrimitive::PartialSumBound => PARTIAL_SUM_BOUND,
            PassClosePrimitive::Carry2 => CARRY2,
            PassClosePrimitive::Carry3 => CARRY3,
            PassClosePrimitive::CarryM => CARRYM,
            PassClosePrimitive::TotalEq => TOTAL_EQ,
            PassClosePrimitive::Cs6Zero => CS6_ZERO,
            PassClosePrimitive::PTotalBound => P_TOTAL_BOUND,
            PassClosePrimitive::SplitGeneric => SPLIT_GENERIC,
            PassClosePrimitive::MinLeL => MIN_LE_L,
            PassClosePrimitive::MinLeR => MIN_LE_R,
            PassClosePrimitive::WordP64 => WORD_P64,
        }
    }
}

/// Render a sequence of primitives as a HOL Light `let ... in` prelude.
///
/// The first primitive is preceded by `(` and each subsequent one by `"\n "`
/// (the exact layout of the closing's lemma prelude), with no trailing
/// separator.  This is the reusable composition helper: callers can bind any
/// subset of [`PassClosePrimitive::ALL`], and `pass_close.rs` checks that its
/// compiled-in assembly starts with `render_bindings(PassClosePrimitive::ALL)`.
pub fn render_bindings(primitives: &[PassClosePrimitive]) -> String {
    let mut out = String::new();
    for (index, primitive) in primitives.iter().enumerate() {
        if index == 0 {
            out.push('(');
        } else {
            out.push_str("\n ");
        }
        out.push_str(primitive.text());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::sha256;

    const TACTIC_SHA256: &str = "7860ce2c7af926cf7837fb85b2d46ea69315c1db989a8ac533059a1fd786ffe5";

    #[test]
    fn every_primitive_is_a_standalone_let_proof() {
        for primitive in PassClosePrimitive::ALL {
            let text = primitive.text();
            assert!(
                text.starts_with(&format!("let {} =", primitive.binding())),
                "{} must start with its let binding; got {:?}",
                primitive.name(),
                &text[..text.len().min(40)]
            );
            assert!(
                text.ends_with(" in"),
                "{} must end its let block with `in`",
                primitive.name()
            );
            assert!(
                text.contains("prove") || text.contains("try Some (prove"),
                "{} must be a proved lemma",
                primitive.name()
            );
            assert!(
                !text.contains(".bench") && !text.contains("findshape"),
                "{} must be routine-independent",
                primitive.name()
            );
        }
    }

    #[test]
    fn named_constants_are_the_primitive_texts() {
        let pairs = [
            (PassClosePrimitive::MaddPassCarries, MADD_PASS_CARRIES),
            (PassClosePrimitive::ModDivId, MOD_DIV_ID),
            (PassClosePrimitive::ModDivSplit, MOD_DIV_SPLIT),
            (PassClosePrimitive::PartialSumBound, PARTIAL_SUM_BOUND),
            (PassClosePrimitive::Carry2, CARRY2),
            (PassClosePrimitive::Carry3, CARRY3),
            (PassClosePrimitive::CarryM, CARRYM),
            (PassClosePrimitive::TotalEq, TOTAL_EQ),
            (PassClosePrimitive::Cs6Zero, CS6_ZERO),
            (PassClosePrimitive::PTotalBound, P_TOTAL_BOUND),
            (PassClosePrimitive::SplitGeneric, SPLIT_GENERIC),
            (PassClosePrimitive::MinLeL, MIN_LE_L),
            (PassClosePrimitive::MinLeR, MIN_LE_R),
            (PassClosePrimitive::WordP64, WORD_P64),
        ];
        for (primitive, constant) in pairs {
            assert_eq!(primitive.text(), constant);
        }
    }

    #[test]
    fn primitives_can_be_recombined_and_rendered_in_order() {
        let prelude = render_bindings(PassClosePrimitive::ALL);
        assert!(prelude.starts_with("(let MADD_PASS_CARRIES ="));
        for primitive in PassClosePrimitive::ALL {
            assert_eq!(
                prelude.matches(primitive.text()).count(),
                1,
                "{} must occur once in the rendered prelude",
                primitive.name()
            );
        }
        // A different subset renders as a standalone closing prelude, so the
        // primitives are genuinely reusable outside the `madd` wrapper.
        let subset = render_bindings(&[
            PassClosePrimitive::Carry2,
            PassClosePrimitive::Carry3,
            PassClosePrimitive::CarryM,
            PassClosePrimitive::WordP64,
        ]);
        assert!(subset.starts_with("(let CARRY2 = prove"));
        assert!(subset.contains("\n let CARRY3 = prove"));
        assert!(subset.contains("\n let CARRYM = prove"));
        assert!(subset.ends_with(PassClosePrimitive::WordP64.text()));
        assert!(!subset.contains("findshape"));
    }

    #[test]
    fn the_tactic_pins_the_exact_primitive_text() {
        let tactic = crate::tools::arith_derive::PASS_CLOSE_TACTIC;
        let prelude = render_bindings(PassClosePrimitive::ALL);
        assert!(
            tactic.starts_with(&prelude),
            "PASS_CLOSE_TACTIC must start with the rendered primitive prelude"
        );
        assert_eq!(
            sha256::hex(tactic.as_bytes()),
            TACTIC_SHA256,
            "the compiled-in closing bytes must be unchanged"
        );
    }
}
