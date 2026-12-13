(* XCII.598 private digit-serial mod corpus moduli.
   n = 2^(64L) - C (C odd), so B^L == C (mod n). *)
open Hol_lib;;

let n_dev_c1_n4 = new_definition `n_dev_c1_n4 = 115792089237316195423570985008687907853269984665640564039457584007913129639935`;;
let n_dev_c3_n4 = new_definition `n_dev_c3_n4 = 115792089237316195423570985008687907853269984665640564039457584007913129639933`;;
let n_dev_c1_n6 = new_definition `n_dev_c1_n6 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306815`;;
let n_dev_c3_n6 = new_definition `n_dev_c3_n6 = 39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306813`;;
let n_dev_c1_n8 = new_definition `n_dev_c1_n8 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084095`;;
let n_dev_c3_n8 = new_definition `n_dev_c3_n8 = 13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084093`;;

(* The digit recurrence for the corpus body, parameterised by the
   decoded B and C and the body's fold equations.  If E = B EXP L,
   m * B + d = tlo + thi * E, tlo + thi * C = w + h * E, and
   w2 = w + h * C, then (m*B+d) MOD (E-C) = w2 MOD (E-C). *)
let DEV_DIGIT_RECURRENCE = prove(
  `!B L C m d tlo thi h w w2.
      m * B + d = tlo + thi * (B EXP L) /\
      tlo + thi * C = w + h * (B EXP L) /\
      w2 = w + h * C /\
      C <= B EXP L
      ==> (m * B + d) MOD ((B EXP L) - C) =
          w2 MOD ((B EXP L) - C)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
    `(m * B + d) + (thi + h) * C = w2 + (thi + h) * (B EXP L)`
    ASSUME_TAC THENL
   [REWRITE_TAC[RIGHT_ADD_DISTRIB] THEN ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN
    `(thi + h) * (B EXP L) =
     (thi + h) * C + (thi + h) * ((B EXP L) - C)`
    SUBST_ALL_TAC THENL
   [REWRITE_TAC[GSYM LEFT_ADD_DISTRIB] THEN
    AP_TERM_TAC THEN ASM_ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN
    `m * B + d = w2 + (thi + h) * ((B EXP L) - C)`
    SUBST1_TAC THENL
   [MATCH_MP_TAC
      (SPEC `(thi + h) * C`
        (ARITH_RULE
          `!x (a:num) b y. a + x = b + (x + y) ==> a = b + y`)) THEN
    ASM_REWRITE_TAC[];
    REWRITE_TAC[MOD_MULT_ADD]]);;
