open Hol_lib;;
open Hol_loader;;
(* tools/bridge_triple.ml — width-parametric short-reduction certificate for
 * tripling (the `3n` reduction step). Prepared, kernel-checked, not yet wired
 * into a close; kept separate from `tools/bridge.ml` (the LXXIII bridge_seeded.ml
 * precedent) so bridge.ml stays byte-identical and no digest moves.
 * See research/receipts/xcii1-triple-shortred-lemma.md.
 *
 * The human tripling proofs introduce a per-width lemma
 * (`p256genshortredlemma`, `p384genshortredlemma`, `p256k1veryshortredlemma`,
 * `sm2genshortredlemma`) of the same shape with a fixed prime and a fixed limb
 * base. This is the single parametric statement that subsumes all of them for a
 * dense prime (p in (3E/4, E]): with q = n DIV E + 1,
 *
 *   n < 3E  ==>  q <= 3  /\  q*p <= n+p  /\  n < q*p+p
 *
 * For p256/p384/p256k1/sm2 the hypotheses `p <= E` and `3E <= 4p` hold, so this
 * instantiates to each of those lemmas. p521 is sparse (p ~ 2^521, E = 2^576, so
 * 3n never reaches E); its tripling uses a different overflow-bit route and is
 * not an instance of this lemma.
 *
 * Only core HOL lemmas are used (DIVISION_0, MOD_LT_EQ, LE_LDIV_EQ), so the file
 * is self-contained.
 *)

let TRIPLE_SHORT_RED = prove
 (`!p E n. 0 < p /\ p <= E /\ 3 * E <= 4 * p /\ n < 3 * E
    ==> (let q = n DIV E + 1 in q <= 3 /\ q * p <= n + p /\ n < q * p + p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN CONV_TAC let_CONV THEN
  SUBGOAL_THEN `0 < E` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `~(E = 0)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `n MOD E < E` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `n DIV E <= 2` ASSUME_TAC THENL
   [ REWRITE_TAC[MATCH_MP LE_LDIV_EQ (ASSUME `~(E = 0)`)] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `n = (n DIV E) * E + (n MOD E)` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`n:num`; `E:num`] DIVISION_0) THEN ASM_REWRITE_TAC[] THEN
     STRIP_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `n DIV E = 0 \/ n DIV E = 1 \/ n DIV E = 2` MP_TAC THENL
   [ ASM_ARITH_TAC ;
     STRIP_TAC THEN
     POP_ASSUM (fun h -> RULE_ASSUM_TAC (REWRITE_RULE[h]) THEN REWRITE_TAC[h]) THEN
     ASM_ARITH_TAC ]) ;;

(* The coefficient-parametric residue identity: a checked quotient witness
 * `k*x = q*p + r` with `0 <= r < p` gives `(k*x) MOD p = r`, and bounds the
 * quotient `q < k` under the input range `x < p`. This is the single theorem
 * that justifies the residue step for any small multiple `k`, independent of the
 * machine-code pattern that supplies the witness. *)
let SMALL_MULTIPLE_RESIDUE = prove
 (`!p k x q r. 0 < p /\ 0 < k /\ x < p /\ k * x = q * p + r /\ r < p
    ==> q < k /\ (k * x) MOD p = r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN CONJ_TAC THENL
   [ SUBGOAL_THEN `k * x < k * p` ASSUME_TAC THENL
      [ REWRITE_TAC[LT_MULT_LCANCEL] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `q * p < k * p` ASSUME_TAC THENL
      [ UNDISCH_TAC `k * x = q * p + r` THEN UNDISCH_TAC `k * x < k * p` THEN
        ARITH_TAC ; ALL_TAC ] THEN
     ACCEPT_TAC (CONJUNCT1
       (EQ_MP (ISPECL [`q:num`; `k:num`; `p:num`] LT_MULT_RCANCEL)
              (ASSUME `q * p < k * p`))) ;
     MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `q:num` THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `k * x = q * p + r`) ;
        ACCEPT_TAC (ASSUME `r < p`) ] ]) ;;

(* Noncanonical-input generalisation (the tripling theorem has no `x < p`).
 * The residue identity needs only the quotient witness and `0 <= r < p`; the
 * canonical `x < p` assumption is NOT required. *)
let SMALL_MULTIPLE_RESIDUE_NOCANON = prove
 (`!p k x q r. 0 < p /\ k * x = q * p + r /\ r < p ==> (k * x) MOD p = r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `q:num` THEN
  CONJ_TAC THENL [ ACCEPT_TAC (ASSUME `k * x = q * p + r`) ;
                   ACCEPT_TAC (ASSUME `r < p`) ]) ;;

(* The quotient bound from the machine representation `x < E` (E = 2^(w*L)),
 * not from `x < p`:  `q <= floor(k*(E-1)/p)`. *)
let SMALL_MULTIPLE_QUOTIENT_BOUND = prove
 (`!p k x E q r. 0 < p /\ 0 < k /\ x < E /\ k * x = q * p + r /\ r < p
    ==> q <= (k * (E - 1)) DIV p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(p = 0)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `k * x <= k * (E - 1)` ASSUME_TAC THENL
   [ REWRITE_TAC[LE_MULT_LCANCEL] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `q * p <= k * (E - 1)` ASSUME_TAC THENL
   [ UNDISCH_TAC `k * x = q * p + r` THEN UNDISCH_TAC `k * x <= k * (E - 1)` THEN ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `p * q <= k * (E - 1)` ASSUME_TAC THENL
   [ SUBST1_TAC (SPECL [`p:num`; `q:num`] MULT_SYM) THEN
     ACCEPT_TAC (ASSUME `q * p <= k * (E - 1)`) ; ALL_TAC ] THEN
  ACCEPT_TAC (EQ_MP (GSYM (MP (ISPECL [`p:num`; `k * (E - 1)`; `q:num`] LE_RDIV_EQ) (ASSUME `~(p = 0)`)))
               (ASSUME `p * q <= k * (E - 1)`))) ;;
Printf.printf "TRIPLE_SHORT_RED hyps=%d\n%!" (List.length (hyp TRIPLE_SHORT_RED));;
Printf.printf "SMALL_MULTIPLE_RESIDUE hyps=%d\n%!" (List.length (hyp SMALL_MULTIPLE_RESIDUE));;
Printf.printf "SMALL_MULTIPLE_RESIDUE_NOCANON hyps=%d\n%!" (List.length (hyp SMALL_MULTIPLE_RESIDUE_NOCANON));;
Printf.printf "SMALL_MULTIPLE_QUOTIENT_BOUND hyps=%d\n%!" (List.length (hyp SMALL_MULTIPLE_QUOTIENT_BOUND));;
