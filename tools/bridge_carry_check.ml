open Hol_lib;;
open Hol_loader;;
(* tools/bridge_carry.ml — additive residue-composition certificate.
 *
 * RESIDUE_SUM: given quotient/remainder witnesses for a and b (a = qa*p+ra,
 * b = qb*p+rb, residues < p), and a witness for ra+rb, the residue of a+b is
 * that of ra+rb. It needs neither a<p nor b<p (noncanonical-friendly) and no
 * gcd/coprimality, so it composes the per-limb steps of a reduction/tripling
 * telescope: 3n = n+n+n folds through it. It is the additive companion to
 * SMALL_MULTIPLE_RESIDUE[_NOCANON] (tools/bridge_triple.ml).
 *
 * Proven with 0 hypotheses; uses only MOD_UNIQ and MOD_ADD_MOD.
 * See research/receipts/telos033-residue-sum.md.
 *)
let RESIDUE_SUM = prove
 (`!p a b qa ra qb rb q r.
    0 < p /\ a = qa * p + ra /\ ra < p /\
    b = qb * p + rb /\ rb < p /\
    ra + rb = q * p + r /\ r < p
    ==> (a + b) MOD p = r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `a MOD p = ra` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `qa:num` THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `a = qa * p + ra`) ;
        ACCEPT_TAC (ASSUME `ra < p`) ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `b MOD p = rb` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `qb:num` THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `b = qb * p + rb`) ;
        ACCEPT_TAC (ASSUME `rb < p`) ] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(a + b) MOD p = (ra + rb) MOD p` SUBST1_TAC THENL
   [ SUBGOAL_THEN `(a + b) MOD p = ((a MOD p) + (b MOD p)) MOD p` SUBST1_TAC THENL
      [ ACCEPT_TAC (GSYM (ISPECL [`a:num`; `b:num`; `p:num`] MOD_ADD_MOD)) ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `q:num` THEN CONJ_TAC THENL
   [ ACCEPT_TAC (ASSUME `ra + rb = q * p + r`) ;
     ACCEPT_TAC (ASSUME `r < p`) ]);;
Printf.printf "RESIDUE_SUM hyps=%d\n%!" (List.length (hyp RESIDUE_SUM));;
