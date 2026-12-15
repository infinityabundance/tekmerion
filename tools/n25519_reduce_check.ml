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
(* the round needs.                                                         *)
(*                                                                          *)
(* ADDED (T11.104.18):                                                      *)
(*   REDUCE_SPLIT_ARITH / COND_SUB_MOD                                      *)
(*       general conditional round for an arbitrary split m = q*B + lo      *)
(*       (including the noncanonical q = q_exp-1, lo = lo_exp+B branch of   *)
(*       the decoded reduce shift);                                         *)
(*   FIVE_ROUND_ARITH / FIVE_ROUND_ARITH_25519                              *)
(*       reduce0 + four reduce rounds compose by MOD_STEP to the 8-limb     *)
(*       Horner value MOD n_25519;                                          *)
(*   REDUCE0_SHIFT_SPLIT / REDUCE_SHIFT_SPLIT_LOW /                         *)
(*   REDUCE_SHIFT_SPLIT_TOPBIT                                              *)
(*       the decoded shld/shrd q,lo forms reassemble each round's input;    *)
(*   TAIL_MUL_ARITH, BORROW_ADD_ARITH, TOP_RESTORE_ARITH, N0_BIT60,         *)
(*   ADD_CARRY_COND, N25519_TAIL_LIMBS                                      *)
(*       the 128-bit-tail multiply q*d (in 64-bit limbs), the 256-bit       *)
(*       borrow-corrected add-back of n, and the bit-60 top-limb restore.   *)
(*                                                                          *)
(* Residual: the remaining gap is only the x86 instruction simulation       *)
(* connecting the object's sub/sbb borrow chain, shld/shrd quotient         *)
(* assembly, and bitwise and/add-back to these arithmetic lemmas.           *)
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

(* ------------------------------------------------------------------------- *)
(* XCII.646 additions: split reduction, five-round composition, and the     *)
(* 128-bit-tail multiply / borrow-corrected add-back arithmetic.            *)
(* ------------------------------------------------------------------------- *)

(* Left-multiplied form of MOD_STEP (the Horner appends digits on the left  *)
(* of the base-256 value: K * remainder + digit).                           *)
let MOD_STEP_L = prove
 (`!n K x y:num. (K * (x MOD n) + y) MOD n = (K * x + y) MOD n`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `K * (x MOD n) + y = (x MOD n) * K + y` ASSUME_TAC THENL
   [ REWRITE_TAC[MULT_SYM] ; ALL_TAC ] THEN
  SUBGOAL_THEN `K * x + y = x * K + y` ASSUME_TAC THENL
   [ REWRITE_TAC[MULT_SYM] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[MOD_STEP]);;
Printf.printf "MOD_STEP_L axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of MOD_STEP_L)));;

(* General conditional round with an arbitrary split m = q*B + lo.  Unlike   *)
(* REDUCE_STEP_ARITH this does not require q = m DIV B and lo = m MOD B; the *)
(* reduce instruction's top-bit adjustment yields a noncanonical split when *)
(* the high limb has bit 60 set (q = q_canonical - 1, lo = lo + B).          *)
let REDUCE_SPLIT_ARITH = prove
 (`!B d m q lo p n:num.
     1 < B /\ 0 < d /\ n = B + d /\
     m = q * B + lo /\ p = q * d /\ p < n /\ lo < p + n
     ==> (if lo < p then lo + n - p else lo - p) = m MOD n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `p <= n` ASSUME_TAC THENL
   [ ASM_MESON_TAC[LT_IMP_LE] ; ALL_TAC ] THEN
  CONV_TAC SYM_CONV THEN
  COND_CASES_TAC THENL
   [ (* lo < p *)
     SUBGOAL_THEN `0 < p` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `lo < p ==> 0 < p`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `0 < q` ASSUME_TAC THENL
      [ REWRITE_TAC[LT_NZ] THEN DISCH_TAC THEN
        SUBGOAL_THEN `p = 0` ASSUME_TAC THENL
         [ UNDISCH_TAC `p = q * d` THEN ASM_REWRITE_TAC[MULT_CLAUSES] ;
           ASM_MESON_TAC[LT_REFL] ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `q = (q - 1) + 1` ASSUME_TAC THENL
      [ CONV_TAC SYM_CONV THEN MATCH_MP_TAC SUB_ADD THEN
        ASM_MESON_TAC[LE_1] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(lo + n - p) + p = lo + n` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `p <= n ==> (lo + n - p) + p = lo + n`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `m = (q - 1) * n + (lo + n - p)` ASSUME_TAC THENL
      [ MATCH_MP_TAC (SPECL
          [`q:num`; `q - 1`; `B:num`; `d:num`; `n:num`; `lo:num`;
           `p:num`; `lo + n - p`; `m:num`] ROUND_RING_ADD) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `lo + n - p < n` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `lo < p /\ p <= n ==> lo + n - p < n`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     MATCH_MP_TAC MOD_UNIQ THEN
     EXISTS_TAC `q - 1` THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ;
     (* ~(lo < p) *)
     SUBGOAL_THEN `p <= lo` ASSUME_TAC THENL
      [ ASM_MESON_TAC[NOT_LT] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(lo - p) + p = lo` ASSUME_TAC THENL
      [ MATCH_MP_TAC SUB_ADD THEN ASM_MESON_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `m = q * n + (lo - p)` ASSUME_TAC THENL
      [ MATCH_MP_TAC (SPECL
          [`q:num`; `B:num`; `d:num`; `n:num`; `lo:num`;
           `p:num`; `lo - p`; `m:num`] ROUND_RING_LOW) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `lo - p < n` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `lo < p + n /\ p <= lo ==> lo - p < n`) THEN
        ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     MATCH_MP_TAC MOD_UNIQ THEN
     EXISTS_TAC `q:num` THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ]);;
Printf.printf "REDUCE_SPLIT_ARITH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of REDUCE_SPLIT_ARITH)));;

let COND_SUB = new_definition
 (`COND_SUB (d:num) (n:num) (q:num) (lo:num) =
     if lo < q * d then lo + n - q * d else lo - q * d`);;

let COND_SUB_MOD = prove
 (`!B d n q lo:num.
     1 < B /\ 0 < d /\ n = B + d /\
     q * d < n /\ lo < q * d + n
     ==> COND_SUB d n q lo = (q * B + lo) MOD n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[COND_SUB] THEN
  MATCH_MP_TAC (SPECL
    [`B:num`; `d:num`; `q * B + lo`; `q:num`; `lo:num`; `q * d`; `n:num`]
    REDUCE_SPLIT_ARITH) THEN
  ASM_REWRITE_TAC[]);;
Printf.printf "COND_SUB_MOD axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of COND_SUB_MOD)));;

(* Five-round Horner composition: one reduce0-shaped round and four         *)
(* reduce-shaped rounds, each with its own split and bounds.  The result is  *)
(* the 8-limb Horner value MOD n.                                           *)
let FIVE_ROUND_ARITH = prove
 (`!B d n K M a1 a2 a3 a4
     q0 lo0 q1 lo1 q2 lo2 q3 lo3 q4 lo4 r0 r1 r2 r3 r4:num.
     1 < B /\ 0 < d /\ n = B + d /\
     q0 * B + lo0 = M /\ q0 * d < n /\ lo0 < q0 * d + n /\
     r0 = COND_SUB d n q0 lo0 /\
     q1 * B + lo1 = K * r0 + a1 /\ q1 * d < n /\ lo1 < q1 * d + n /\
     r1 = COND_SUB d n q1 lo1 /\
     q2 * B + lo2 = K * r1 + a2 /\ q2 * d < n /\ lo2 < q2 * d + n /\
     r2 = COND_SUB d n q2 lo2 /\
     q3 * B + lo3 = K * r2 + a3 /\ q3 * d < n /\ lo3 < q3 * d + n /\
     r3 = COND_SUB d n q3 lo3 /\
     q4 * B + lo4 = K * r3 + a4 /\ q4 * d < n /\ lo4 < q4 * d + n /\
     r4 = COND_SUB d n q4 lo4
     ==> r4 =
         (M * (K * K * K * K) + a1 * (K * K * K) +
          a2 * (K * K) + a3 * K + a4) MOD n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_SIMP_TAC[COND_SUB_MOD; MOD_STEP_L] THEN
  SUBGOAL_THEN
   `K * (K * (K * (K * M + a1) + a2) + a3) + a4 =
    M * (K * K * K * K) + a1 * (K * K * K) +
    a2 * (K * K) + a3 * K + a4`
   (fun th -> REWRITE_TAC[th]) THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `K * (K * (K * (K * M + a1) + a2) + a3) + a4 =
    M * (K * K * K * K) + a1 * (K * K * K) +
    a2 * (K * K) + a3 * K + a4`));;
Printf.printf "FIVE_ROUND_ARITH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of FIVE_ROUND_ARITH)));;

let POW64_PRODUCTS = prove
 (`(2 EXP 64) * (2 EXP 64) = 2 EXP 128 /\
   (2 EXP 64) * (2 EXP 64) * (2 EXP 64) = 2 EXP 192 /\
   (2 EXP 64) * (2 EXP 64) * (2 EXP 64) * (2 EXP 64) = 2 EXP 256`,
  CONV_TAC NUM_REDUCE_CONV);;
Printf.printf "POW64_PRODUCTS axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW64_PRODUCTS)));;

let FIVE_ROUND_ARITH_25519 = prove
 (`!M a1 a2 a3 a4
     q0 lo0 q1 lo1 q2 lo2 q3 lo3 q4 lo4 r0 r1 r2 r3 r4:num.
     q0 * (2 EXP 252) + lo0 = M /\
     q0 * 27742317777372353535851937790883648493 <
       2 EXP 252 + 27742317777372353535851937790883648493 /\
     lo0 < q0 * 27742317777372353535851937790883648493 +
            2 EXP 252 + 27742317777372353535851937790883648493 /\
     r0 = COND_SUB 27742317777372353535851937790883648493
             (2 EXP 252 + 27742317777372353535851937790883648493) q0 lo0 /\
     q1 * (2 EXP 252) + lo1 = 2 EXP 64 * r0 + a1 /\
     q1 * 27742317777372353535851937790883648493 <
       2 EXP 252 + 27742317777372353535851937790883648493 /\
     lo1 < q1 * 27742317777372353535851937790883648493 +
            2 EXP 252 + 27742317777372353535851937790883648493 /\
     r1 = COND_SUB 27742317777372353535851937790883648493
             (2 EXP 252 + 27742317777372353535851937790883648493) q1 lo1 /\
     q2 * (2 EXP 252) + lo2 = 2 EXP 64 * r1 + a2 /\
     q2 * 27742317777372353535851937790883648493 <
       2 EXP 252 + 27742317777372353535851937790883648493 /\
     lo2 < q2 * 27742317777372353535851937790883648493 +
            2 EXP 252 + 27742317777372353535851937790883648493 /\
     r2 = COND_SUB 27742317777372353535851937790883648493
             (2 EXP 252 + 27742317777372353535851937790883648493) q2 lo2 /\
     q3 * (2 EXP 252) + lo3 = 2 EXP 64 * r2 + a3 /\
     q3 * 27742317777372353535851937790883648493 <
       2 EXP 252 + 27742317777372353535851937790883648493 /\
     lo3 < q3 * 27742317777372353535851937790883648493 +
            2 EXP 252 + 27742317777372353535851937790883648493 /\
     r3 = COND_SUB 27742317777372353535851937790883648493
             (2 EXP 252 + 27742317777372353535851937790883648493) q3 lo3 /\
     q4 * (2 EXP 252) + lo4 = 2 EXP 64 * r3 + a4 /\
     q4 * 27742317777372353535851937790883648493 <
       2 EXP 252 + 27742317777372353535851937790883648493 /\
     lo4 < q4 * 27742317777372353535851937790883648493 +
            2 EXP 252 + 27742317777372353535851937790883648493 /\
     r4 = COND_SUB 27742317777372353535851937790883648493
             (2 EXP 252 + 27742317777372353535851937790883648493) q4 lo4
     ==> r4 =
         (M * (2 EXP 256) + a1 * (2 EXP 192) + a2 * (2 EXP 128) +
          a3 * (2 EXP 64) + a4) MOD
         (2 EXP 252 + 27742317777372353535851937790883648493)`,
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
  ONCE_REWRITE_TAC[GSYM POW64_PRODUCTS] THEN
  MATCH_MP_TAC (SPECL
   [`2 EXP 252`;
    `27742317777372353535851937790883648493`;
    `2 EXP 252 + 27742317777372353535851937790883648493`;
    `2 EXP 64`;
    `M:num`; `a1:num`; `a2:num`; `a3:num`; `a4:num`;
    `q0:num`; `lo0:num`; `q1:num`; `lo1:num`;
    `q2:num`; `lo2:num`; `q3:num`; `lo3:num`;
    `q4:num`; `lo4:num`;
    `r0:num`; `r1:num`; `r2:num`; `r3:num`; `r4:num`]
   FIVE_ROUND_ARITH) THEN
  ASM_REWRITE_TAC[]);;
Printf.printf "FIVE_ROUND_ARITH_25519 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of FIVE_ROUND_ARITH_25519)));;

let TWO64_POS = prove
 (`0 < 2 EXP 64`,
  REWRITE_TAC[LT_NZ; EXP_EQ_0] THEN
  REWRITE_TAC[ARITH_RULE `(2 = 0) <=> F`; ARITH_RULE `(64 = 0) <=> F`] THEN
  REWRITE_TAC[]);;
Printf.printf "TWO64_POS axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of TWO64_POS)));;

let ADD_CARRY_COND = prove
 (`!M a b:num.
     0 < M /\ a < M /\ b < M
     ==> (if ((a + b) MOD M) < b then 1 else 0) = (a + b) DIV M`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `a + b < 2 * M` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ARITH_RULE `a < M /\ b < M ==> a + b < 2 * M`) THEN
     REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  ASM_CASES_TAC `a + b < M` THENL
   [ SUBGOAL_THEN `(a + b) MOD M = a + b` ASSUME_TAC THENL
      [ MATCH_MP_TAC MOD_LT THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(a + b) DIV M = 0` ASSUME_TAC THENL
      [ MATCH_MP_TAC DIV_LT THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[ARITH_RULE `(a + b < b) <=> F`; COND_CLAUSES] ;
     SUBGOAL_THEN `M <= a + b` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `~(a + b < M) ==> M <= a + b`) THEN
        FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `(a + b) MOD M = (a + b) - M` ASSUME_TAC THENL
      [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1:num` THEN CONJ_TAC THENL
         [ MATCH_MP_TAC (ARITH_RULE
             `M <= a + b ==> a + b = 1 * M + ((a + b) - M)`) THEN
           FIRST_ASSUM ACCEPT_TAC ;
           MATCH_MP_TAC (ARITH_RULE
             `a + b < 2 * M /\ M <= a + b ==> (a + b) - M < M`) THEN
           CONJ_TAC THENL
            [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(a + b) DIV M = 1` ASSUME_TAC THENL
      [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `(a + b) - M` THEN CONJ_TAC THENL
         [ MATCH_MP_TAC (ARITH_RULE
             `M <= a + b ==> a + b = 1 * M + ((a + b) - M)`) THEN
           FIRST_ASSUM ACCEPT_TAC ;
           MATCH_MP_TAC (ARITH_RULE
             `a + b < 2 * M /\ M <= a + b ==> (a + b) - M < M`) THEN
           CONJ_TAC THENL
            [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(a + b) - M < b` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE
          `a < M /\ M <= a + b ==> (a + b) - M < b`) THEN
        CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[] ]);;
Printf.printf "ADD_CARRY_COND axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of ADD_CARRY_COND)));;

let TAIL_MUL_ARITH = prove
 (`!q n0 n1 d p0 hi0 lo1 hi1 mid carry high:num.
     n0 < 2 EXP 64 /\ n1 < 2 EXP 64 /\ d = n0 + n1 * 2 EXP 64 /\
     q * n0 = p0 + hi0 * 2 EXP 64 /\ p0 < 2 EXP 64 /\ hi0 < 2 EXP 64 /\
     q * n1 = lo1 + hi1 * 2 EXP 64 /\ lo1 < 2 EXP 64 /\ hi1 < 2 EXP 64 /\
     mid = (hi0 + lo1) MOD (2 EXP 64) /\
     carry = (if mid < lo1 then 1 else 0) /\
     high = (hi1 + carry) MOD (2 EXP 64) /\
     hi1 + carry < 2 EXP 64
     ==> q * d = p0 + mid * 2 EXP 64 + high * 2 EXP 128`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `0 < 2 EXP 64` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC TWO64_POS ; ALL_TAC ] THEN
  SUBGOAL_THEN `carry = (hi0 + lo1) DIV (2 EXP 64)` ASSUME_TAC THENL
   [ SUBGOAL_THEN
       `(if ((hi0 + lo1) MOD (2 EXP 64)) < lo1 then 1 else 0)
        = (hi0 + lo1) DIV (2 EXP 64)` ASSUME_TAC THENL
      [ MATCH_MP_TAC (SPECL
          [`2 EXP 64`; `hi0:num`; `lo1:num`] ADD_CARRY_COND) THEN
        REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `hi0 + lo1 = mid + carry * 2 EXP 64` ASSUME_TAC THENL
   [ SUBGOAL_THEN `~(2 EXP 64 = 0)` ASSUME_TAC THENL
      [ REWRITE_TAC[GSYM LT_NZ] THEN FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
     MP_TAC (SPECL [`hi0 + lo1:num`; `2 EXP 64`] DIVISION) THEN
     ANTS_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
     REWRITE_TAC[GSYM (ASSUME `carry = (hi0 + lo1) DIV (2 EXP 64)`);
                 GSYM (ASSUME `mid = (hi0 + lo1) MOD (2 EXP 64)`)] THEN
     DISCH_THEN (fun th ->
       MATCH_ACCEPT_TAC (TRANS (CONJUNCT1 th)
         (SPECL [`carry * (2 EXP 64):num`; `mid:num`] ADD_SYM))) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `high = hi1 + carry` ASSUME_TAC THENL
   [ REWRITE_TAC[ASSUME `high = (hi1 + carry) MOD (2 EXP 64)`] THEN
     MATCH_MP_TAC MOD_LT THEN FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 128 = (2 EXP 64) * (2 EXP 64)` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (GSYM (CONJUNCT1 POW64_PRODUCTS)) ; ALL_TAC ] THEN
  MATCH_MP_TAC (NUM_RING
   `d = n0 + n1 * M /\
    q * n0 = p0 + hi0 * M /\
    q * n1 = lo1 + hi1 * M /\
    hi0 + lo1 = mid + carry * M /\
    high = hi1 + carry /\
    M2 = M * M
    ==> q * d = p0 + mid * M + high * M2`) THEN
  REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC);;
Printf.printf "TAIL_MUL_ARITH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of TAIL_MUL_ARITH)));;

let BORROW_ADD_ARITH = prove
 (`!M B N lo p:num.
     0 < M /\ lo < B /\ B < N /\ N < M /\ p <= N
     ==> (if lo < p
          then ((lo + (M - p)) + N) MOD M
          else (lo - p) MOD M)
         = (if lo < p then lo + (N - p) else lo - p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ SUBGOAL_THEN `(lo + (M - p)) + N = M + (lo + (N - p))` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE
          `p <= N /\ N < M /\ lo < p ==>
           (lo + (M - p)) + N = M + (lo + (N - p))`) THEN
        REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `lo + (N - p) < M` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE
          `lo < p /\ p <= N /\ N < M ==> lo + (N - p) < M`) THEN
        REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN
     MATCH_MP_TAC MOD_UNIQ THEN
     EXISTS_TAC `1:num` THEN
     CONJ_TAC THENL
      [ REWRITE_TAC[MULT_CLAUSES] ;
        FIRST_ASSUM ACCEPT_TAC ] ;
     SUBGOAL_THEN `p <= lo` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE `~(lo < p) ==> p <= lo`) THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `lo - p < M` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ARITH_RULE
          `lo < B /\ B < N /\ N < M /\ p <= lo ==> lo - p < M`) THEN
        REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN
     MATCH_MP_TAC MOD_LT THEN FIRST_ASSUM ACCEPT_TAC ]);;
Printf.printf "BORROW_ADD_ARITH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of BORROW_ADD_ARITH)));;

let TOP_RESTORE_ARITH = prove
 (`!b n0:num.
     (b = 0 \/ b = 1) /\ n0 DIV (2 EXP 60) MOD 2 = 1
     ==> ((n0 * b) DIV (2 EXP 60) MOD 2) * (2 EXP 60)
         = (if b = 1 then 2 EXP 60 else 0)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC) THEN
  DISJ_CASES_TAC (ASSUME `b = 0 \/ b = 1`) THENL
   [ ASM_REWRITE_TAC[MULT_CLAUSES; DIV_0; MOD_0;
                      ARITH_RULE `(0 = 1) <=> F`; COND_CLAUSES] ;
     ASM_REWRITE_TAC[MULT_CLAUSES;
                     ARITH_RULE `(1 = 1) <=> T`; COND_CLAUSES] ]);;
Printf.printf "TOP_RESTORE_ARITH axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of TOP_RESTORE_ARITH)));;

let N0_BIT60 = prove
 (`6346243789798364141 DIV (2 EXP 60) MOD 2 = 1`,
  CONV_TAC NUM_REDUCE_CONV);;
Printf.printf "N0_BIT60 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of N0_BIT60)));;

let POW2_POS = prove
 (`!n:num. 0 < 2 EXP n`,
  GEN_TAC THEN REWRITE_TAC[LT_NZ; EXP_EQ_0] THEN
  REWRITE_TAC[ARITH_RULE `(2 = 0) <=> F`] THEN
  REWRITE_TAC[]);;
Printf.printf "POW2_POS axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW2_POS)));;

let POW2_SHIFT_FACTS = prove
 (`(2 EXP 60) * (2 EXP 192) = 2 EXP 252 /\
   16 * (2 EXP 252) = 2 EXP 256 /\
   (2 EXP 60) * 16 = 2 EXP 64 /\
   (2 EXP 64) * (2 EXP 252) = (2 EXP 60) * (2 EXP 256)`,
  CONV_TAC NUM_REDUCE_CONV);;
Printf.printf "POW2_SHIFT_FACTS axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW2_SHIFT_FACTS)));;
let POW2_60_192 = CONJUNCT1 POW2_SHIFT_FACTS;;
let POW2_16_252 = CONJUNCT1 (CONJUNCT2 POW2_SHIFT_FACTS);;
let POW2_60_16 = CONJUNCT1 (CONJUNCT2 (CONJUNCT2 POW2_SHIFT_FACTS));;
let POW2_64_252 = CONJUNCT2 (CONJUNCT2 (CONJUNCT2 POW2_SHIFT_FACTS));;
Printf.printf "POW2_60_192 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW2_60_192)));;
Printf.printf "POW2_16_252 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW2_16_252)));;
Printf.printf "POW2_60_16 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW2_60_16)));;
Printf.printf "POW2_64_252 axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of POW2_64_252)));;

let N25519_TAIL_LIMBS = prove
 (`27742317777372353535851937790883648493 =
     6346243789798364141 + 1503914060200516822 * (2 EXP 64) /\
   6346243789798364141 < 2 EXP 64 /\
   1503914060200516822 < 2 EXP 64`,
  CONV_TAC NUM_REDUCE_CONV);;
Printf.printf "N25519_TAIL_LIMBS axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of N25519_TAIL_LIMBS)));;

(* reduce0: q is the top four bits of m3 and lo is the rest of the four   *)
(* limbs.  The split identity q*2^252 + lo = m follows from DIVISION.      *)
let REDUCE0_SHIFT_SPLIT = prove
 (`!m0 m1 m2 m3 q lo:num.
     q = m3 DIV (2 EXP 60) /\
     lo = (m3 MOD (2 EXP 60)) * (2 EXP 192) +
          m2 * (2 EXP 128) + m1 * (2 EXP 64) + m0
     ==> q * (2 EXP 252) + lo =
         m0 + m1 * (2 EXP 64) + m2 * (2 EXP 128) +
         m3 * (2 EXP 192)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(2 EXP 60 = 0)` ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM LT_NZ] THEN
     MATCH_ACCEPT_TAC (SPEC `60` POW2_POS) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `m3 = (m3 DIV (2 EXP 60)) * (2 EXP 60) +
                       (m3 MOD (2 EXP 60))` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (CONJUNCT1 (MATCH_MP
       (SPECL [`m3:num`; `2 EXP 60`] DIVISION)
       (ASSUME `~(2 EXP 60 = 0)`))) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 252 = (2 EXP 60) * (2 EXP 192)` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (GSYM POW2_60_192) ; ALL_TAC ] THEN
  MATCH_MP_TAC (NUM_RING
   `m3 = (m3 DIV (2 EXP 60)) * (2 EXP 60) + (m3 MOD (2 EXP 60)) /\
    2 EXP 252 = (2 EXP 60) * (2 EXP 192) /\
    q = m3 DIV (2 EXP 60) /\
    lo = (m3 MOD (2 EXP 60)) * (2 EXP 192) +
         m2 * (2 EXP 128) + m1 * (2 EXP 64) + m0
    ==> q * (2 EXP 252) + lo =
        m0 + m1 * (2 EXP 64) + m2 * (2 EXP 128) + m3 * (2 EXP 192)`) THEN
  REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC);;
Printf.printf "REDUCE0_SHIFT_SPLIT axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of REDUCE0_SHIFT_SPLIT)));;

(* reduce, normal case m4 < 2^60: shld/shrd give q = 16*m4 + top(m3) and *)
(* lo is the remaining four-limb number.                                *)
let REDUCE_SHIFT_SPLIT_LOW = prove
 (`!m0 m1 m2 m3 m4 q lo:num.
     q = m4 * 16 + m3 DIV (2 EXP 60) /\
     lo = (m3 MOD (2 EXP 60)) * (2 EXP 192) +
          m2 * (2 EXP 128) + m1 * (2 EXP 64) + m0
     ==> q * (2 EXP 252) + lo =
         m0 + m1 * (2 EXP 64) + m2 * (2 EXP 128) +
         m3 * (2 EXP 192) + m4 * (2 EXP 256)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(2 EXP 60 = 0)` ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM LT_NZ] THEN
     MATCH_ACCEPT_TAC (SPEC `60` POW2_POS) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `m3 = (m3 DIV (2 EXP 60)) * (2 EXP 60) +
                       (m3 MOD (2 EXP 60))` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (CONJUNCT1 (MATCH_MP
       (SPECL [`m3:num`; `2 EXP 60`] DIVISION)
       (ASSUME `~(2 EXP 60 = 0)`))) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 252 = (2 EXP 60) * (2 EXP 192)` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (GSYM POW2_60_192) ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP 256 = 16 * (2 EXP 252)` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (GSYM POW2_16_252) ; ALL_TAC ] THEN
  MATCH_MP_TAC (NUM_RING
   `m3 = (m3 DIV (2 EXP 60)) * (2 EXP 60) + (m3 MOD (2 EXP 60)) /\
    2 EXP 252 = (2 EXP 60) * (2 EXP 192) /\
    2 EXP 256 = 16 * (2 EXP 252) /\
    q = m4 * 16 + m3 DIV (2 EXP 60) /\
    lo = (m3 MOD (2 EXP 60)) * (2 EXP 192) +
         m2 * (2 EXP 128) + m1 * (2 EXP 64) + m0
    ==> q * (2 EXP 252) + lo =
        m0 + m1 * (2 EXP 64) + m2 * (2 EXP 128) +
        m3 * (2 EXP 192) + m4 * (2 EXP 256)`) THEN
  REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC);;
Printf.printf "REDUCE_SHIFT_SPLIT_LOW axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of REDUCE_SHIFT_SPLIT_LOW)));;

(* reduce, top-bit case m4 = 2^60 with m3 < 2^60: the shift's top-bit     *)
(* subtraction wraps q to 2^64 - 1 (stated as q + 1 = 2^64) and the bit   *)
(* is absorbed into the four-limb remainder as +2^252.                     *)
let REDUCE_SHIFT_SPLIT_TOPBIT = prove
 (`!m0 m1 m2 m3 m4 q lo:num.
     m4 = 2 EXP 60 /\ q + 1 = 2 EXP 64 /\
     lo = (2 EXP 252) + m3 * (2 EXP 192) + m2 * (2 EXP 128) +
          m1 * (2 EXP 64) + m0
     ==> q * (2 EXP 252) + lo =
         m0 + m1 * (2 EXP 64) + m2 * (2 EXP 128) +
         m3 * (2 EXP 192) + m4 * (2 EXP 256)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `2 EXP 252 = (2 EXP 60) * (2 EXP 192)` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (GSYM POW2_60_192) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(2 EXP 64) * (2 EXP 252) = (2 EXP 60) * (2 EXP 256)`
    ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC POW2_64_252 ; ALL_TAC ] THEN
  MATCH_MP_TAC (NUM_RING
   `m4 = 2 EXP 60 /\
    q + 1 = 2 EXP 64 /\
    2 EXP 252 = (2 EXP 60) * (2 EXP 192) /\
    (2 EXP 64) * (2 EXP 252) = (2 EXP 60) * (2 EXP 256) /\
    lo = (2 EXP 252) + m3 * (2 EXP 192) + m2 * (2 EXP 128) +
         m1 * (2 EXP 64) + m0
    ==> q * (2 EXP 252) + lo =
        m0 + m1 * (2 EXP 64) + m2 * (2 EXP 128) +
        m3 * (2 EXP 192) + m4 * (2 EXP 256)`) THEN
  REPEAT CONJ_TAC THEN FIRST_ASSUM ACCEPT_TAC);;
Printf.printf "REDUCE_SHIFT_SPLIT_TOPBIT axioms=%s\n%!"
  (String.concat "," (List.map string_of_int (stamp_of REDUCE_SHIFT_SPLIT_TOPBIT)));;
