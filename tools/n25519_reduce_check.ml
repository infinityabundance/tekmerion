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
(* PROVED HERE (T11.104.10): the *value* of the single conditional round,  *)
(* for n = B + d with 1 < B and 0 < d (the m < 2^64*n corpus bound is not  *)
(* needed for the identity):                                                *)
(*                                                                          *)
(*   REDUCE_STEP_ARITH:                                                     *)
(*     q = m DIV B /\ lo = m MOD B /\ p = q*d /\ p < n                      *)
(*       ==> (if lo < p then lo + n - p else lo - p) = m MOD n              *)
(*                                                                          *)
(* together with its width-specialised instance REDUCE_STEP_ARITH_25519 at  *)
(* B = 2^252 and d = 27742317777372353535851937790883648493 (the remainder  *)
(* of the curve25519 basepoint order below 2^252).  MOD_STEP below is the  *)
(* composition law, and RING_HIGH / RING_LOW are the two witness ring steps *)
(* the round needs.  What remains outside this file is the five-round Horner*)
(* application and the instruction-level x86 simulation.                  *)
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

(* Ring steps for the two branches of the conditional round.  They are     *)
(* stated with q split as k + 1 in the borrow branch so that no            *)
(* subtraction appears inside a ring expression; the r witness is        *)
(* supplied by SUB_ADD in the main proof.                                  *)
let ROUND_RING_ADD = prove
 (`!q k B d n lo p r m:num.
     q = k + 1 /\ n = B + d /\ p = q * d /\
     m = q * B + lo /\ r + p = lo + n
     ==> m = k * n + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (NUM_RING
   `q = k + 1 /\ n = B + d /\ p = q * d /\
    m = q * B + lo /\ r + p = lo + n
    ==> m = k * n + r`) THEN
  ASM_MESON_TAC[]);;
Printf.printf "ROUND_RING_ADD axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of ROUND_RING_ADD)));;

let ROUND_RING_LOW = prove
 (`!q B d n lo p r m:num.
     n = B + d /\ p = q * d /\ m = q * B + lo /\ r + p = lo
     ==> m = q * n + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (NUM_RING
   `n = B + d /\ p = q * d /\ m = q * B + lo /\ r + p = lo
    ==> m = q * n + r`) THEN
  ASM_MESON_TAC[]);;
Printf.printf "ROUND_RING_LOW axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of ROUND_RING_LOW)));;

(* Value of the single conditional round.                                  *)
let REDUCE_STEP_ARITH = prove
 (`!B d m q lo p n:num.
     1 < B /\ 0 < d /\ n = B + d /\
     q = m DIV B /\ lo = m MOD B /\ p = q * d /\ p < n
     ==> (if lo < p then lo + n - p else lo - p) = m MOD n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(B = 0)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ARITH_RULE `1 < B ==> ~(B = 0)`) THEN
     ASM_MESON_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `m = q * B + lo` ASSUME_TAC THENL
   [ ASM_MESON_TAC[DIVISION] ; ALL_TAC ] THEN
  SUBGOAL_THEN `lo < B` ASSUME_TAC THENL
   [ ASM_MESON_TAC[DIVISION] ; ALL_TAC ] THEN
  SUBGOAL_THEN `q * B + p = q * n` ASSUME_TAC THENL
   [ MATCH_MP_TAC (NUM_RING
       `n = B + d /\ p = q * d ==> q * B + p = q * n`) THEN
     ASM_MESON_TAC[] ; ALL_TAC ] THEN
  COND_CASES_TAC THENL
   [ (* lo < p *)
     SUBGOAL_THEN `0 < q` ASSUME_TAC THENL
      [ REWRITE_TAC[LT_NZ] THEN
        ASM_MESON_TAC[MULT_CLAUSES; NOT_LT; LE_0] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `q = (q - 1) + 1` ASSUME_TAC THENL
      [ CONV_TAC SYM_CONV THEN MATCH_MP_TAC SUB_ADD THEN
        ASM_MESON_TAC[LE_1] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `p <= n` ASSUME_TAC THENL
      [ ASM_MESON_TAC[LT_IMP_LE] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(n - p) + p = n` ASSUME_TAC THENL
      [ MATCH_MP_TAC SUB_ADD THEN ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(lo + (n - p)) + p = lo + n` ASSUME_TAC THENL
      [ REWRITE_TAC[GSYM ADD_ASSOC] THEN
        REWRITE_TAC[ASSUME `(n - p) + p = n`] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `m = (q - 1) * n + (lo + n - p)` ASSUME_TAC THENL
      [ MATCH_MP_TAC ROUND_RING_ADD THEN ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `lo + n - p < n` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE
          `lo < p /\ p < n ==> lo + n - p < n`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC MOD_UNIQ THEN
     EXISTS_TAC `q - 1` THEN
     CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ;
     (* ~(lo < p) *)
     SUBGOAL_THEN `p <= lo` ASSUME_TAC THENL
      [ ASM_MESON_TAC[NOT_LT] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(lo - p) + p = lo` ASSUME_TAC THENL
      [ MATCH_MP_TAC SUB_ADD THEN ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `m = q * n + (lo - p)` ASSUME_TAC THENL
      [ MATCH_MP_TAC ROUND_RING_LOW THEN ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `B < n` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `n = B + d /\ 0 < d ==> B < n`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `lo - p < n` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE
          `p <= lo /\ lo < B /\ B < n ==> lo - p < n`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC MOD_UNIQ THEN
     EXISTS_TAC `q:num` THEN
     CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ]);;
Printf.printf "REDUCE_STEP_ARITH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of REDUCE_STEP_ARITH)));;

(* Width-specialised instance at B = 2^252 for the curve25519 basepoint    *)
(* order n_25519 = 2^252 + 27742317777372353535851937790883648493.         *)
let REDUCE_STEP_ARITH_25519 = prove
 (`!m q lo p:num.
     q = m DIV (2 EXP 252) /\
     lo = m MOD (2 EXP 252) /\
     p = q * 27742317777372353535851937790883648493 /\
     p < 2 EXP 252 + 27742317777372353535851937790883648493
     ==> (if lo < p
          then lo + (2 EXP 252 + 27742317777372353535851937790883648493) - p
          else lo - p)
         = m MOD (2 EXP 252 + 27742317777372353535851937790883648493)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `1 < 2 EXP 252` ASSUME_TAC THENL
   [ MATCH_MP_TAC LT_TRANS THEN EXISTS_TAC `252` THEN
     CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC (ARITH_RULE `1 < 252`) ;
        MATCH_ACCEPT_TAC (SPEC `252` LT_POW2_REFL) ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `0 < 27742317777372353535851937790883648493` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC
       (ARITH_RULE `0 < 27742317777372353535851937790883648493`) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (SPECL
   [`2 EXP 252`;
    `27742317777372353535851937790883648493`;
    `m:num`; `q:num`; `lo:num`; `p:num`;
    `2 EXP 252 + 27742317777372353535851937790883648493`]
   REDUCE_STEP_ARITH) THEN
  ASM_MESON_TAC[]);;
Printf.printf "REDUCE_STEP_ARITH_25519 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of REDUCE_STEP_ARITH_25519)));;
