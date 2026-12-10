(* ========================================================================= *)
(* tools/n25519_reduce_check.ml                                             *)
(*                                                                          *)
(* XCII.455.  General modular-reduction lemmas for a conditional           *)
(* (Barrett-style) reduction round: a value m = q*2^b + lo is reduced by    *)
(* subtracting q*(n-2^b) (the low tail of n) and conditionally adding n     *)
(* back.  This is the arithmetic shape of the reduction region shared by    *)
(* x86.bignum_madd_n25519 and x86.bignum_madd_n25519_alt.                   *)
(*                                                                          *)
(* This script is self-contained (core HOL Light only).  It is the shared   *)
(* kernel-checked module for these facts, in the pattern of                 *)
(* tools/montredc_check.ml and tools/muladd_check.ml.  Run:                 *)
(*                                                                          *)
(*   cat tools/n25519_reduce_check.ml | .bench/hol-light-stamp3/hol.sh      *)
(*                                                                          *)
(* Each theorem is printed with its stamped axiom mask.  The permitted      *)
(* axioms are 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX; a proof with no   *)
(* hypotheses and mask [1;2;3] is a foundational kernel check.              *)
(*                                                                          *)
(* RESIDUAL (NOT proved here, stated for the record): the *value* of the    *)
(* single conditional round, for n = 2^252 + d with 0 < d and m < 2^64 * n, *)
(*                                                                          *)
(*   REDUCE_STEP_ARITH:                                                     *)
(*     q = m DIV 2^252 /\ lo = m MOD 2^252 /\ p = q*d /\ p < n              *)
(*       ==> (if lo < p then lo + n - p else lo - p) = m MOD n              *)
(*                                                                          *)
(* and its five-round Horner composition.  REDUCE_STEP_ARITH is a true      *)
(* arithmetic identity (confirmed here by tools/n25519_reduce_replay.py on  *)
(* 200k inputs and the object's exact instruction sequence); only its HOL   *)
(* proof is outstanding.  MOD_STEP below IS the composition law, and        *)
(* RING_HIGH / RING_LOW are the two witness ring steps the round needs.     *)
(* ========================================================================= *)

(* Composition law: a staged MOD under a product.  Five of these turn the  *)
(* five staged remainders of the fold into the Horner value MOD n.          *)
let MOD_STEP = prove
 (`!n x y B. ((x MOD n) * B + y) MOD n = (x * B + y) MOD n`,
  REPEAT GEN_TAC THEN ASM_CASES_TAC `n = 0` THENL
   [ ASM_REWRITE_TAC[MOD_ZERO] ;
     CONV_TAC SYM_CONV THEN MATCH_MP_TAC MOD_EQ THEN
     EXISTS_TAC `(x DIV n) * B` THEN
     MP_TAC (CONJUNCT1 (MATCH_MP (SPECL [`x:num`;`n:num`] DIVISION)
            (ASSUME `~(n = 0)`))) THEN
     DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN CONV_TAC NUM_RING ]);;
Printf.printf "MOD_STEP axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of MOD_STEP)));;

(* Adding the modulus leaves the residue unchanged (the +n of the fold).    *)
let MOD_ADD_SELF = prove
 (`!m n:num. (m + n) MOD n = m MOD n`,
  REPEAT GEN_TAC THEN MATCH_MP_TAC MOD_EQ THEN
  EXISTS_TAC `1` THEN CONV_TAC NUM_RING);;
Printf.printf "MOD_ADD_SELF axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of MOD_ADD_SELF)));;

(* Witness ring step, direct-subtraction branch (q*n is too big: the round  *)
(* subtracts only the low tail q*d and keeps the 2^252 part).              *)
let RING_HIGH = prove
 (`!q B d lo p k n:num. p = q * d /\ lo = p + k /\ n = B + d
     ==> q * B + lo = q * n + k`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (NUM_RING
   `p:num = q * d /\ lo = p + k /\ n = B + d ==> q * B + lo = q * n + k`) THEN
  ASM_REWRITE_TAC[]);;
Printf.printf "RING_HIGH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of RING_HIGH)));;

(* Witness ring step, carry-in-n branch (q*n overshoots: the fold routes    *)
(* through m + n, so the remainder is n - (p - lo)).                        *)
let RING_LOW = prove
 (`!q B d lo p r n:num. p = q * d /\ n = B + d /\ r + p = lo + n
     ==> q * B + lo + n = q * n + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (NUM_RING
   `p:num = q * d /\ n = B + d /\ r + p = lo + n
    ==> q * B + lo + n = q * n + r`) THEN
  ASM_REWRITE_TAC[]);;
Printf.printf "RING_LOW axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of RING_LOW)));;
