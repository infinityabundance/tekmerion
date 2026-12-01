(* tools/bridge_mul.ml — reusable T2/T6 certificate core for weighted-limb
 * multiplication (the column-sum engine).
 *
 * T2's gap (see research/telos-research-register.md) is certifying equality over
 * *weighted-limb arithmetic* goals with a separate range domain.  The algebraic
 * core of a schoolbook/Karatsuba multiplication column sum is:
 *
 *   (i)  each 64x64 partial product splits as  lo + 2^64 * hi = a * b
 *        (the mul/umulh lift), and
 *   (ii) bignum_of_wordlist A * bignum_of_wordlist B expands into the weighted
 *        convolution  sum_{i,j} 2^(64(i+j)) * A_i * B_j .
 *
 * These are kernel-checked here (0 hypotheses), independent of any object.
 * T6's coefficient-cancellation general form (coprime c, not just c = 2) is
 * proved from the library's congruence/Bezout base (CONG_MULT_LCANCEL over
 * coprime), so halving/tripling/Montgomery odd-factor steps are instances.
 *
 * Kept in its own file (bridge_half/triple precedent) so tools/bridge.ml stays
 * byte-identical.  See research/receipts/t2-mul-core.md.
 *)

(* ------------------------------------------------------------------------- *)
(* Helper: a division bound, so the high word of a 64x64 product fits in 64. *)
(* ------------------------------------------------------------------------- *)

let DIV_LT_SELF = prove
 (`!m n. 0 < n /\ m < n * n ==> m DIV n < n`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `n * (m DIV n) <= m` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`m:num`; `n:num`] DIV_MUL_LE) ; ALL_TAC ] THEN
  SUBGOAL_THEN `n * (m DIV n) < n * n` ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_TRANS THEN EXISTS_TAC `m:num` THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ] ; ALL_TAC ] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[LT_MULT_LCANCEL]) THEN
  ASM_MESON_TAC[]);;

(* Ground positivity of the radix, decided by conversion (no ARITH needed). *)
let TWO64_POS = EQT_ELIM (NUM_REDUCE_CONV `0 < 2 EXP 64`);;

(* ------------------------------------------------------------------------- *)
(* Helper: regroup a product of two weighted (already split) limb terms.      *)
(* ------------------------------------------------------------------------- *)

let MUL_LIMB_REGROUP = prove
 (`!i j (a:int64) (b:int64).
     (2 EXP (64 * i) * val a) * (2 EXP (64 * j) * val b) =
     2 EXP (64 * (i + j)) * (val a * val b)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[ARITH_RULE `64 * (i + j) = 64 * i + 64 * j`] THEN
  REWRITE_TAC[EXP_ADD] THEN
  REWRITE_TAC[MULT_AC]);;

(* ------------------------------------------------------------------------- *)
(* (1) MUL_PARTIAL_LIFT: the exact split produced by its mul (low) / umulh   *)
(*     (high).  For a 64x64 product x = val a * val b, the low 64 bits and    *)
(*     high 64 bits saturate the value: lo + 2^64 * hi = val a * val b.       *)
(* ------------------------------------------------------------------------- *)

let MUL_PARTIAL_LIFT = prove
 (`!(a:int64) (b:int64).
     val(word((val a * val b) MOD 2 EXP 64):int64) +
     2 EXP 64 * val(word((val a * val b) DIV 2 EXP 64):int64) =
     val a * val b`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `val(word(((val (a:int64)) * (val (b:int64))) MOD 2 EXP 64):int64) =
                ((val (a:int64)) * (val (b:int64))) MOD 2 EXP 64` ASSUME_TAC
  THENL [ REWRITE_TAC[VAL_WORD; DIMINDEX_64; MOD_MOD_REFL] ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(word(((val (a:int64)) * (val (b:int64))) DIV 2 EXP 64):int64) =
                ((val (a:int64)) * (val (b:int64))) DIV 2 EXP 64` ASSUME_TAC
  THENL
   [ MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
     MATCH_MP_TAC DIV_LT_SELF THEN CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC TWO64_POS ;
        MATCH_MP_TAC LT_MULT2 THEN CONJ_TAC THENL
         [ MATCH_ACCEPT_TAC (ISPEC `(a:int64)` VAL_BOUND_64) ;
           MATCH_ACCEPT_TAC (ISPEC `(b:int64)` VAL_BOUND_64) ] ] ;
     ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `~(2 EXP 64 = 0)` ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM LT_NZ] THEN MATCH_ACCEPT_TAC TWO64_POS ; ALL_TAC ] THEN
  MP_TAC (ISPECL [`(val (a:int64)) * (val (b:int64))`; `2 EXP 64`] DIVISION) THEN
  ASM_SIMP_TAC[] THEN
  DISCH_THEN (STRIP_ASSUME_TAC o CONJUNCT1) THEN
  SUBGOAL_THEN
   `((val (a:int64)) * (val (b:int64))) MOD 2 EXP 64 +
    2 EXP 64 * (((val (a:int64)) * (val (b:int64))) DIV 2 EXP 64) =
    ((val (a:int64)) * (val (b:int64))) DIV 2 EXP 64 * 2 EXP 64 +
    ((val (a:int64)) * (val (b:int64))) MOD 2 EXP 64`
   SUBST1_TAC THENL
   [ REWRITE_TAC[MULT_AC; ADD_AC] ;
     ACCEPT_TAC (GSYM (ASSUME
      `((val (a:int64)) * (val (b:int64))) =
       ((val (a:int64)) * (val (b:int64))) DIV 2 EXP 64 * 2 EXP 64 +
       ((val (a:int64)) * (val (b:int64))) MOD 2 EXP 64`)) ]);;

(* ------------------------------------------------------------------------- *)
(* (2a) bignum_of_wordlist as the weighted sum of its limbs.                  *)
(*      Reuses BIGDIGITSUM_WORKS_GEN + BIGDIGIT_BIGNUM_OF_WORDLIST.           *)
(* ------------------------------------------------------------------------- *)

let BIGNUM_OF_WORDLIST_LIMB_SUM = prove
 (`!(l:int64 list).
     bignum_of_wordlist l =
     nsum {i | i < LENGTH l} (\i. 2 EXP (64 * i) * val(EL i l))`,
  GEN_TAC THEN
  SUBGOAL_THEN
   `bignum_of_wordlist (l:int64 list) MOD 2 EXP (64 * LENGTH (l:int64 list)) =
    bignum_of_wordlist (l:int64 list)` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN
     MATCH_ACCEPT_TAC (ISPEC `(l:int64 list)` BIGNUM_OF_WORDLIST_BOUND_LENGTH) ;
     ALL_TAC ] THEN
  MP_TAC (ISPECL [`bignum_of_wordlist (l:int64 list)`;
                  `LENGTH (l:int64 list)`] BIGDIGITSUM_WORKS_GEN) THEN
  ASM_REWRITE_TAC[] THEN
  DISCH_THEN (SUBST1_TAC o SYM) THEN
  MATCH_MP_TAC NSUM_EQ THEN
  X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
  AP_TERM_TAC THEN
  MATCH_ACCEPT_TAC
   (MATCH_MP (ISPECL [`(l:int64 list)`; `i:num`]
                BIGDIGIT_BIGNUM_OF_WORDLIST)
             (ASSUME `i < LENGTH (l:int64 list)`)));;

(* ------------------------------------------------------------------------- *)
(* (2b) LIMB_POLY_EXPAND: the checked convolution.                           *)
(*      Distribute the product of the two limb sums into a double sum,       *)
(*      regroup each term by the EXP_ADD law, then reconcile the nested      *)
(*      nsum with the pair-set nsum via NSUM_NSUM_PRODUCT.                    *)
(* ------------------------------------------------------------------------- *)

let LIMB_POLY_EXPAND = prove
 (`!(A:int64 list) (B:int64 list).
     bignum_of_wordlist A * bignum_of_wordlist B =
     nsum {i | i < LENGTH A} (\i. nsum {j | j < LENGTH B} (\j.
         2 EXP (64 * (i + j)) *
         (val(EL i A) * val(EL j B))))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `bignum_of_wordlist (A:int64 list) =
    nsum {i | i < LENGTH (A:int64 list)}
         (\i. 2 EXP (64 * i) * val(EL i (A:int64 list)))`
   SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPEC `(A:int64 list)` BIGNUM_OF_WORDLIST_LIMB_SUM) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bignum_of_wordlist (B:int64 list) =
    nsum {j | j < LENGTH (B:int64 list)}
         (\j. 2 EXP (64 * j) * val(EL j (B:int64 list)))`
   SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPEC `(B:int64 list)` BIGNUM_OF_WORDLIST_LIMB_SUM) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `(nsum {i | i < LENGTH (A:int64 list)}
          (\i. 2 EXP (64 * i) * val(EL i (A:int64 list)))) *
    (nsum {j | j < LENGTH (B:int64 list)}
          (\j. 2 EXP (64 * j) * val(EL j (B:int64 list)))) =
    nsum {i | i < LENGTH (A:int64 list)}
         (\i. nsum {j | j < LENGTH (B:int64 list)} (\j.
             (2 EXP (64 * i) * val(EL i (A:int64 list))) *
             (2 EXP (64 * j) * val(EL j (B:int64 list)))))`
   SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM NSUM_RMUL] THEN REWRITE_TAC[GSYM NSUM_LMUL] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum {i | i < LENGTH (A:int64 list)}
         (\i. nsum {j | j < LENGTH (B:int64 list)} (\j.
             (2 EXP (64 * i) * val(EL i (A:int64 list))) *
             (2 EXP (64 * j) * val(EL j (B:int64 list))))) =
    nsum {i | i < LENGTH (A:int64 list)}
         (\i. nsum {j | j < LENGTH (B:int64 list)} (\j.
             2 EXP (64 * (i + j)) *
             (val(EL i (A:int64 list)) * val(EL j (B:int64 list)))))`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_EQ THEN
     X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
     MATCH_MP_TAC NSUM_EQ THEN
     X_GEN_TAC `j:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
     MATCH_ACCEPT_TAC
      (ISPECL [`i:num`; `j:num`;
               `EL i (A:int64 list)`; `EL j (B:int64 list)`]
              MUL_LIMB_REGROUP) ;
     ALL_TAC ] THEN
  REFL_TAC);;

(* ------------------------------------------------------------------------- *)
(* (3) T6 general form: cancellation of a coprime coefficient.               *)
(*     For any modulus p and any c with gcd(c,p)=1, equal c-multiples'       *)
(*     residues force equal canonical values.  This is the parametric engine *)
(*     behind halving (c=2), tripling (c=3) and Montgomery odd-factor steps. *)
(* ------------------------------------------------------------------------- *)

let MOD_CANCEL_COPRIME = prove
 (`!p c a b. 0 < p /\ coprime(c,p) /\ a < p /\ b < p /\
             (c * a) MOD p = (c * b) MOD p ==> a = b`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(a == b) (mod p)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`c:num`; `p:num`; `a:num`; `b:num`]
                            CONG_MULT_LCANCEL) THEN CONJ_TAC THENL
      [ ASM_MESON_TAC[] ;
        REWRITE_TAC[CONG] THEN ASM_MESON_TAC[] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `a MOD p = b MOD p` ASSUME_TAC THENL
   [ MP_TAC (ASSUME `(a == b) (mod p)`) THEN REWRITE_TAC[CONG] THEN
     DISCH_TAC THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `a MOD p = a` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN ASM_MESON_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `b MOD p = b` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN ASM_MESON_TAC[] ; ALL_TAC ] THEN
  ASM_MESON_TAC[]);;
