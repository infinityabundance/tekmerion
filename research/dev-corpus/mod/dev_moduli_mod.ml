(* XCII.598 private digit-serial mod corpus moduli.
   n = 2^(64L) - C (C odd), so B^L == C (mod n). *)
open Hol_lib;;
open X25_prelude_x86;;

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

(* The one-digit transport: highdigits n i = B*highdigits n (i+1) + bigdigit n i. *)
let DEV_HIGHDIGIT_STEP = prove(
  `!n i. highdigits n i =
          2 EXP 64 * highdigits n (i + 1) + bigdigit n i`,
  ACCEPT_TAC HIGHDIGITS_STEP);;

(* The loaded word is bigdigit n i. *)
let DEV_BIGDIGIT_READ = prove(
  `!a k s i. i < k
      ==> bigdigit (bignum_from_memory (a,k) s) i =
          val (read (memory :> bytes64 (word_add a (word (8 * i)))) s)`,
  REPEAT STRIP_TAC THEN
  REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN
  ASM_REWRITE_TAC[]);;

(* The correction: if E is the limb base and n = E-C, one masked
   conditional subtraction of C returns w2 MOD n for w2 < 2n. *)
let DEV_CORRECTION = prove(
  `!E C w2. C <= E /\ w2 < 2 * (E - C)
      ==> (if E <= w2 + C then (w2 + C) - E else w2) =
          w2 MOD (E - C)`,
  REPEAT STRIP_TAC THEN
  MP_TAC (ISPECL [`w2:num`; `E - C:num`] MOD_CASES) THEN
  ANTS_TAC THENL [ASM_ARITH_TAC; DISCH_THEN SUBST1_TAC] THEN
  ASM_CASES_TAC `w2 < E - C` THEN ASM_REWRITE_TAC[] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[NOT_LT]) THEN
  ASM_CASES_TAC `E <= w2 + C` THEN ASM_ARITH_TAC);;
