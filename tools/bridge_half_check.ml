open Hol_lib;;
open Hol_loader;;
(* tools/bridge_half.ml — halving residue certificate for odd primes.
 * The `bignum_half` spec is  bignum(z) = (inverse_mod p 2 * n) MOD p  with n < p.
 * Since p is odd, inverse_mod p 2 = (p+1) DIV 2, and the machine computes
 *   h = (n + (if ODD n then p else 0)) DIV 2 .
 * HALF_RESIDUE proves  h = (n * ((p+1) DIV 2)) MOD p  for EVERY odd prime p
 * (p256, p384, p256k1, sm2, p521 are all odd), with no curve-specific constants.
 * Supporting lemmas: parity (EVEN_NOT_SUC2), the doubled-residue split
 * (MOD_TWICE), and modular cancellation by 2 (MOD_CANCEL_2) — the last is the
 * general "2 is invertible mod an odd modulus" fact, reused for any halving /
 * odd-modulus selection. All four are proven with 0 hypotheses; only core num
 * lemmas are used (MOD_UNIQ, MOD_MULT_LMOD, DIVISION_0, MOD_LT_EQ, LEF... etc).
 * Kept in its own file (LXXIII / bridge_seeded.ml precedent) so tools/bridge.ml
 * stays byte-identical and no inlined-answer digest moves.
 * See research/receipts/xcii2-half-residue-certificate.md.
 *)

let EVEN_NOT_SUC2 = prove
 (`!x y. ~(2 * x = 2 * y + 1)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `EVEN (2 * x)` ASSUME_TAC THENL
   [ REWRITE_TAC[EVEN_DOUBLE] ; ALL_TAC ] THEN
  SUBGOAL_THEN `ODD (2 * x)` ASSUME_TAC THENL
   [ SUBGOAL_THEN `2 * y + 1 = SUC (2 * y)` ASSUME_TAC THENL
      [ ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REWRITE_TAC[ODD_DOUBLE] ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(EVEN (2 * x) /\ ODD (2 * x))` MP_TAC THENL
   [ REWRITE_TAC[EVEN_AND_ODD] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;

let MOD_TWICE = prove
 (`!p x. 0 < p /\ x < p
    ==> (2 * x) MOD p = (if 2 * x < p then 2 * x else 2 * x - p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN COND_CASES_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ;
     SUBGOAL_THEN `2 * x = (2 * x - p) + 1 * p` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(2 * x) MOD p = (2 * x - p) MOD p` SUBST1_TAC THENL
      [ ACCEPT_TAC (MP (ISPECL [`2 * x:num`; `2 * x - p`; `p:num`; `1`] MOD_EQ)
                     (ASSUME `2 * x = (2 * x - p) + 1 * p`)) ;
        MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ] ]);;

let MOD_CANCEL_2 = prove
 (`!p a b. ODD p /\ a < p /\ b < p /\ (2 * a) MOD p = (2 * b) MOD p ==> a = b`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `?k. p = 2 * k + 1` STRIP_ASSUME_TAC THENL
   [ MP_TAC (ISPEC `p:num` ODD_EXISTS) THEN ASM_REWRITE_TAC[] THEN
     REPEAT STRIP_TAC THEN EXISTS_TAC `m:num` THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBST_ALL_TAC (ASSUME `p = 2 * k + 1`) THEN
  SUBGOAL_THEN `0 < 2 * k + 1` ASSUME_TAC THENL [ ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * a) MOD (2 * k + 1) =
                (if 2 * a < 2 * k + 1 then 2 * a else 2 * a - (2 * k + 1))`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_TWICE THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * b) MOD (2 * k + 1) =
                (if 2 * b < 2 * k + 1 then 2 * b else 2 * b - (2 * k + 1))`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_TWICE THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_CASES_TAC `2 * a < 2 * k + 1` THENL
   [ ASM_CASES_TAC `2 * b < 2 * k + 1` THENL
      [ UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN ASM_ARITH_TAC ;
        UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
        SUBGOAL_THEN `2 * b = 2 * (a + k) + 1` ASSUME_TAC THENL
         [ ASM_ARITH_TAC ; ALL_TAC ] THEN
        MP_TAC (ISPECL [`b:num`; `a + k:num`] EVEN_NOT_SUC2) THEN
        ASM_REWRITE_TAC[] ] ;
     ASM_CASES_TAC `2 * b < 2 * k + 1` THENL
      [ UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN
        SUBGOAL_THEN `2 * a = 2 * (b + k) + 1` ASSUME_TAC THENL
         [ ASM_ARITH_TAC ; ALL_TAC ] THEN
        MP_TAC (ISPECL [`a:num`; `b + k:num`] EVEN_NOT_SUC2) THEN
        ASM_REWRITE_TAC[] ;
        UNDISCH_TAC `(2 * a) MOD (2 * k + 1) = (2 * b) MOD (2 * k + 1)` THEN
        ASM_REWRITE_TAC[] THEN STRIP_TAC THEN ASM_ARITH_TAC ] ]);;

let HALF_SUM_EVEN = prove
 (`!p n. ODD p ==> EVEN (n + (if ODD n then p else 0))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN COND_CASES_TAC THENL
   [ REWRITE_TAC[EVEN_ADD] THEN ASM_REWRITE_TAC[GSYM NOT_ODD] ;
     REWRITE_TAC[ADD_CLAUSES] THEN ASM_REWRITE_TAC[GSYM NOT_ODD] ]);;


let HALF_RESIDUE = prove
 (`!p n. 0 < p /\ ODD p /\ n < p
    ==> (n + (if ODD n then p else 0)) DIV 2
        = (n * ((p + 1) DIV 2)) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `EVEN (n + (if ODD n then p else 0))` ASSUME_TAC THENL
   [ MATCH_MP_TAC HALF_SUM_EVEN THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(n + (if ODD n then p else 0)) MOD 2 = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[GSYM EVEN_MOD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 * ((n + (if ODD n then p else 0)) DIV 2) = n + (if ODD n then p else 0)` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`n + (if ODD n then p else 0)`; `2`] DIVISION_0) THEN
     REWRITE_TAC[ASSUME `(n + (if ODD n then p else 0)) MOD 2 = 0`] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(if ODD n then p else 0) <= p` ASSUME_TAC THENL
   [ COND_CASES_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(n + (if ODD n then p else 0)) DIV 2 < p` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p = n` ASSUME_TAC THENL
   [ REWRITE_TAC[ASSUME `2 * ((n + (if ODD n then p else 0)) DIV 2) = n + (if ODD n then p else 0)`] THEN
     COND_CASES_TAC THENL
      [ ASM_REWRITE_TAC[] THEN MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN CONJ_TAC THENL
         [ ARITH_TAC ; ASM_ARITH_TAC ] ;
        ASM_REWRITE_TAC[ADD_CLAUSES] THEN MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `EVEN (p + 1)` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `p:num` ODD_EXISTS) THEN ASM_REWRITE_TAC[] THEN
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `p + 1 = 2 * (m + 1)` ASSUME_TAC THENL [ASM_ARITH_TAC;ALL_TAC] THEN
     ASM_REWRITE_TAC[EVEN_DOUBLE] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(p + 1) MOD 2 = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[GSYM EVEN_MOD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 * ((p + 1) DIV 2) = p + 1` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`p + 1`;`2`] DIVISION_0) THEN
     REWRITE_TAC[ASSUME `(p + 1) MOD 2 = 0`] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p = n` ASSUME_TAC THENL
   [ SUBGOAL_THEN `2 * ((n * ((p + 1) DIV 2)) MOD p) = ((n * ((p + 1) DIV 2)) MOD p) * 2` ASSUME_TAC THENL [ARITH_TAC;ALL_TAC] THEN
     REWRITE_TAC[ASSUME `2 * ((n * ((p + 1) DIV 2)) MOD p) = ((n * ((p + 1) DIV 2)) MOD p) * 2`] THEN
     REWRITE_TAC[MOD_MULT_LMOD] THEN
     SUBGOAL_THEN `(n * ((p + 1) DIV 2)) * 2 = n * (p + 1)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `(n * ((p + 1) DIV 2)) * 2 = n * (2 * ((p + 1) DIV 2))` ASSUME_TAC THENL
         [ REWRITE_TAC[MULT_AC] ; ALL_TAC ] THEN
        SUBGOAL_THEN `n * (2 * ((p + 1) DIV 2)) = n * (p + 1)` ASSUME_TAC THENL
         [ REWRITE_TAC[ASSUME `2 * ((p + 1) DIV 2) = p + 1`] ; ALL_TAC ] THEN
        MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `n * (2 * ((p + 1) DIV 2))` THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     REWRITE_TAC[ASSUME `(n * ((p + 1) DIV 2)) * 2 = n * (p + 1)`] THEN
     MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `n:num` THEN CONJ_TAC THENL
      [ REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_CLAUSES] ; ASM_ARITH_TAC ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(n * ((p + 1) DIV 2)) MOD p < p` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p =
                (2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p` ASSUME_TAC THENL
   [ ACCEPT_TAC (TRANS (ASSUME `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p = n`)
                       (GSYM (ASSUME `(2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p = n`))) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`p:num`; `(n + (if ODD n then p else 0)) DIV 2`; `(n * ((p + 1) DIV 2)) MOD p`] MOD_CANCEL_2) THEN REPEAT CONJ_TAC THENL
   [ ACCEPT_TAC (ASSUME `ODD p`) ;
     ACCEPT_TAC (ASSUME `(n + (if ODD n then p else 0)) DIV 2 < p`) ;
     ACCEPT_TAC (ASSUME `(n * ((p + 1) DIV 2)) MOD p < p`) ;
     ACCEPT_TAC (ASSUME `(2 * ((n + (if ODD n then p else 0)) DIV 2)) MOD p = (2 * ((n * ((p + 1) DIV 2)) MOD p)) MOD p`) ]);;

Printf.printf "EVEN_NOT_SUC2 hyps=%d\n%!" (List.length (hyp EVEN_NOT_SUC2));;
Printf.printf "MOD_TWICE hyps=%d\n%!" (List.length (hyp MOD_TWICE));;
Printf.printf "MOD_CANCEL_2 hyps=%d\n%!" (List.length (hyp MOD_CANCEL_2));;
Printf.printf "HALF_SUM_EVEN hyps=%d\n%!" (List.length (hyp HALF_SUM_EVEN));;
Printf.printf "HALF_RESIDUE hyps=%d\n%!" (List.length (hyp HALF_RESIDUE));;
