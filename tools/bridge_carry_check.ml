open Hol_lib;;
open Hol_loader;;
(* tools/bridge_carry.ml — small-multiple composition certificates for the
 * reduction/tripling telescopes of Axis A.
 *
 *   MUL_SUC             (k+1)*x = k*x + x            (needs distributivity)
 *   RESIDUE_SUM         compose quotient/remainder witnesses across a sum
 *   SMALL_MULTIPLE_STEP if k*x has residue rk and rk+x has residue r,
 *                       then (k+1)*x has residue r   (the n -> 2n -> 3n fold)
 *
 * Together with SMALL_MULTIPLE_RESIDUE[_NOCANON] (tools/bridge_triple.ml), these
 * are the number-theoretic steps a tripling close folds through: 3n = n+n+n is
 * reached by SMALL_MULTIPLE_STEP from 2n. RESIDUE_SUM needs no a<p/b<p and no
 * gcd; SMALL_MULTIPLE_STEP needs only x<p and the two witnesses.
 * All proven with 0 hypotheses, using only MOD_UNIQ / MOD_LT / MOD_ADD_MOD and
 * arithmetic. See research/receipts/telos033-residue-sum.md.
 *)
let MUL_SUC = prove
 (`!k x:num. (k + 1) * x = k * x + x`,
  REWRITE_TAC[RIGHT_ADD_DISTRIB; MULT_CLAUSES]);;
let RESIDUE_SUM = prove
 (`!p a b qa ra qb rb q r.
    0 < p /\ a = qa * p + ra /\ ra < p /\
    b = qb * p + rb /\ rb < p /\
    ra + rb = q * p + r /\ r < p
    ==> (a + b) MOD p = r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `a MOD p = ra` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `qa:num` THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `a = qa * p + ra`) ; ACCEPT_TAC (ASSUME `ra < p`) ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `b MOD p = rb` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `qb:num` THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `b = qb * p + rb`) ; ACCEPT_TAC (ASSUME `rb < p`) ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(a + b) MOD p = (ra + rb) MOD p` SUBST1_TAC THENL
   [ SUBGOAL_THEN `(a + b) MOD p = ((a MOD p) + (b MOD p)) MOD p` SUBST1_TAC THENL
      [ ACCEPT_TAC (GSYM (ISPECL [`a:num`; `b:num`; `p:num`] MOD_ADD_MOD)) ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `q:num` THEN CONJ_TAC THENL
   [ ACCEPT_TAC (ASSUME `ra + rb = q * p + r`) ; ACCEPT_TAC (ASSUME `r < p`) ]);;
let SMALL_MULTIPLE_STEP = prove
 (`!p k x qk rk q r.
    0 < p /\ x < p /\ k * x = qk * p + rk /\ rk < p /\
    rk + x = q * p + r /\ r < p
    ==> ((k + 1) * x) MOD p = r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[MUL_SUC] THEN
  SUBGOAL_THEN `k * x + x = (qk + q) * p + r` ASSUME_TAC THENL
   [ REWRITE_TAC[RIGHT_ADD_DISTRIB] THEN
     UNDISCH_TAC `k * x = qk * p + rk` THEN
     UNDISCH_TAC `rk + x = q * p + r` THEN
     ARITH_TAC ; ALL_TAC ] THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `qk + q:num` THEN CONJ_TAC THENL
   [ ACCEPT_TAC (ASSUME `k * x + x = (qk + q) * p + r`) ;
     ACCEPT_TAC (ASSUME `r < p`) ]);;
Printf.printf "MUL_SUC hyps=%d\n%!" (List.length (hyp MUL_SUC));;
Printf.printf "RESIDUE_SUM hyps=%d\n%!" (List.length (hyp RESIDUE_SUM));;
Printf.printf "SMALL_MULTIPLE_STEP hyps=%d\n%!" (List.length (hyp SMALL_MULTIPLE_STEP));;
