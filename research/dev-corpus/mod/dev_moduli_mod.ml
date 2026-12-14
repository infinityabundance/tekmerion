(* XCII.598 private digit-serial mod corpus moduli.
   n = 2^(64L) - C (C odd), so B^L == C (mod n). *)
open Hol_lib;;
open X25_prelude_x86;;
open X25_bridge;;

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

(* XCII.598e: the borrow+correction telescope for the L=4, C=1 step.
   Given the +C and borrow-chain limb equations (nat plus forms) and
   `mask + c19 = 1`, `c26 = 0`, the four final limbs reconstruct
   `fin + n*c19 = w2` (n = 2^256-1).  Concrete powers keep it linear; note
   `ARITH_TAC` proves the implication directly (do NOT strip first). *)
let DEV_CORR_TELESCOPE = prove(
  `!s12 s13 s14 s15 s16 s17 s18 s19 s23 s24 s25 s26 mask
     c16 c17 c18 c19 c23 c24 c25 c26.
      s16 + 18446744073709551616 * c16 = s12 + 1 /\
      s17 + 18446744073709551616 * c17 = s13 + c16 /\
      s18 + 18446744073709551616 * c18 = s14 + c17 /\
      s19 + 18446744073709551616 * c19 = s15 + c18 /\
      s23 + mask = s16 + 18446744073709551616 * c23 /\
      s24 + c23 = s17 + 18446744073709551616 * c24 /\
      s25 + c24 = s18 + 18446744073709551616 * c25 /\
      s26 + c25 = s19 + 18446744073709551616 * c26 /\
      mask + c19 = 1 /\ c26 = 0
      ==> (s23 + 18446744073709551616 * s24
           + 340282366920938463463374607431768211456 * s25
           + 6277101735386680763835789423207666416102355444464034512896 * s26)
          + 115792089237316195423570985008687907853269984665640564039457584007913129639935 * c19
        = (s12 + 18446744073709551616 * s13
           + 340282366920938463463374607431768211456 * s14
           + 6277101735386680763835789423207666416102355444464034512896 * s15)`,
  ARITH_TAC);;

(* XCII.602: the real->num transfer (parser, typed failures, dependency filter,
   six shape lemmas, `DEV_TRANSFER_ALL`) lives in the shared, architecture-
   neutral library `research/dev-corpus/shared/x25_bridge.ml` (`X25_bridge`).
   It is opened above and linked alongside this module; nothing is duplicated
   here.  The mod-specific lemmas below are the only neighbours it needs. *)

(* XCII.598i: word-add carry split.  For two 64-bit words the low limb plus
   B times the true carry equals the sum.  This is the word-level fact the
   fold-2 bridge needs (the 18 DESUM equations alone cannot supply it). *)
let DEV_WORDADD_SPLIT = prove(
  `!(x:int64) (y:int64).
     val (word_add x y) +
     18446744073709551616 * ((val x + val y) DIV 18446744073709551616)
     = val x + val y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[VAL_WORD_ADD; DIMINDEX_64] THEN
  MP_TAC (SPECL [`val(x:int64)+val(y:int64)`; `18446744073709551616`]
          (CONJUNCT1 DIVISION_SIMP)) THEN
  REWRITE_TAC[MULT_SYM] THEN ARITH_TAC);;

