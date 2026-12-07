(* tools/accum_closure_general_check.ml -- the standalone accumulator identity
 * generalised to an arbitrary radix and to an arbitrary number of limbs,
 * checked once on the stamped HOL Light kernel.
 *
 * Self-contained: it loads only the standard `Library/words.ml` (for
 * `bitval`/`BITVAL_CLAUSES`/`BITVAL_BOUND`) and nothing from the project tree
 * (not `tools/bridge.ml`, not `csat_lib.ml`, not the s2n-bignum base).  The
 * ring normaliser `NUM_RING` is part of the HOL Light core image.
 *
 * Checked theorems:
 *
 *   DIGIT_SPLIT
 *       !B x y:num. 0 < B /\ x + y < 2 * B
 *         ==> (x + y) MOD B + B * bitval (B <= x + y) = x + y
 *     The width-independent single-digit reassembly: the truncated digit plus
 *     the radix times the carry bit is the full sum, whenever the sum is below
 *     two radices.
 *
 *   ACC_FOLD_RADIX
 *       !B h0 l0 Z b2 b3 s2 s3:num.
 *         0 < B /\ h0 < B /\ l0 < B /\ Z < B /\
 *         b2 = bitval (B <= l0 + Z) /\
 *         b3 = bitval (B <= h0 + b2) /\
 *         s2 = (l0 + Z) MOD B /\
 *         s3 = (h0 + b2) MOD B
 *         ==> s2 + B * s3 + B EXP 2 * b3 = B * h0 + l0 + Z
 *     The two-limb accumulator identity at an arbitrary radix B (the 64-bit
 *     `MADD_ACC_FOLD_STATEFREE` with `2 EXP 64` replaced by a parametric B).
 *
 *   ACC_FOLD_N
 *       !B n (h s c:num->num) cin:num.
 *         0 < B /\ cin < B /\
 *         (!k. k < n ==> h k < B) /\
 *         c 0 = cin /\
 *         (!k. k < n ==> c (k + 1) = bitval (B <= h k + c k)) /\
 *         (!k. k < n ==> s k = (h k + c k) MOD B)
 *         ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
 *             = nsum {k | k < n} (\k. B EXP k * h k) + cin
 *     A carry-chain fold over an arbitrary number of limbs: the weighted digit
 *     sum plus the outgoing carry equals the weighted input sum plus the
 *     incoming carry.
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/accum_closure_general_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh
 *
 * `stamp_of : thm -> int list` is the stamped per-theorem axiom mask.  Axiom
 * ids are allocated by `new_axiom`, so the three permitted axioms are
 * 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* D0: the width-independent single-digit reassembly.                         *)
(* ------------------------------------------------------------------------- *)

let DIGIT_SPLIT = prove
 (`!B x y:num. 0 < B /\ x + y < 2 * B
     ==> (x + y) MOD B + B * bitval (B <= x + y) = x + y`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(x + y) MOD B =
      (if x + y < B then x + y else (x + y) - B)` SUBST1_TAC THENL
   [ MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  REWRITE_TAC[bitval] THEN
  REPEAT COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN
  REPEAT (POP_ASSUM MP_TAC) THEN ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* D1: arbitrary radix, two limbs.                                            *)
(*                                                                            *)
(* Both digit sums are the truncated sums and both carries are the comparison *)
(* bits; `DIGIT_SPLIT` reassembles each digit and the ring normaliser closes   *)
(* the two-limb identity at a parametric radix B.                              *)
(* ------------------------------------------------------------------------- *)

(* Pure ring step: the two digit identities imply the two-limb reassembly. *)
let ACC_FOLD_RADIX_ALG = prove
 (`!(s2:num) B b2 l0 Z s3 b3 h0:num.
     s2 + B * b2 = l0 + Z /\ s3 + B * b3 = h0 + b2
     ==> s2 + B * s3 + (B * B) * b3 = B * h0 + l0 + Z`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(s2:num) + B * b2 = l0 + Z /\ s3 + B * b3 = h0 + b2
    ==> s2 + B * s3 + (B * B) * b3 = B * h0 + l0 + Z`));;

let ACC_FOLD_RADIX = prove
 (`!B h0 l0 Z b2 b3 s2 s3:num.
     0 < B /\ h0 < B /\ l0 < B /\ Z < B /\
     b2 = bitval (B <= l0 + Z) /\
     b3 = bitval (B <= h0 + b2) /\
     s2 = (l0 + Z) MOD B /\
     s3 = (h0 + b2) MOD B
     ==> s2 + B * s3 + B EXP 2 * b3 = B * h0 + l0 + Z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `l0 + Z < 2 * B` ASSUME_TAC THENL
   [ ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `b2 <= 1` ASSUME_TAC THENL
   [ UNDISCH_TAC `b2 = bitval (B <= l0 + Z)` THEN
     REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN REWRITE_TAC[] THEN ARITH_TAC;
     ALL_TAC] THEN
  SUBGOAL_THEN `h0 + b2 < 2 * B` ASSUME_TAC THENL
   [ ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `s2 + B * b2 = l0 + Z` ASSUME_TAC THENL
   [ REWRITE_TAC[ASSUME `s2 = (l0 + Z) MOD B`;
                 ASSUME `b2 = bitval (B <= l0 + Z)`] THEN
     MATCH_MP_TAC DIGIT_SPLIT THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ];
     ALL_TAC] THEN
  SUBGOAL_THEN `s3 + B * b3 = h0 + b2` ASSUME_TAC THENL
   [ REWRITE_TAC[ASSUME `s3 = (h0 + b2) MOD B`;
                 ASSUME `b3 = bitval (B <= h0 + b2)`] THEN
     MATCH_MP_TAC DIGIT_SPLIT THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ];
     ALL_TAC] THEN
  SUBGOAL_THEN `B EXP 2 = B * B` SUBST1_TAC THENL
   [ REWRITE_TAC[EXP_2]; ALL_TAC] THEN
  MATCH_MP_TAC (ISPECL
    [`s2:num`; `B:num`; `b2:num`; `l0:num`; `Z:num`;
     `s3:num`; `b3:num`; `h0:num`] ACC_FOLD_RADIX_ALG) THEN
  CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* D2: arbitrary number of limbs.                                             *)
(*                                                                            *)
(* One folding step, then induction on the limb count.  The digit identity at *)
(* the new index is `DIGIT_SPLIT`; the induction hypothesis is the identity   *)
(* for the shorter prefix.  The carry entering the new digit is below B: for  *)
(* the first limb it is `cin`, and for every later limb it is a `bitval`.     *)
(* ------------------------------------------------------------------------- *)

(* Pure ring step: one digit identity and the prefix identity fold one limb. *)
let ACC_FOLD_STEP_ALG = prove
 (`!(S:num) H P a b d e z B:num.
     a + B * e = b + d /\ S + P * d = H + z
     ==> (S + P * a) + (B * P) * e = (H + P * b) + z`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(a:num) + B * e = b + d /\ S + P * d = H + z
    ==> (S + P * a) + (B * P) * e = (H + P * b) + z`));;

let ACC_FOLD_N_AUX = prove
 (`!B (h:num->num) (s:num->num) (c:num->num) cin:num n:num.
     0 < B /\ cin < B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = bitval (B <= h k + c k)) /\
     (!k. k < n ==> s k = (h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * h k) + cin`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  INDUCT_TAC THENL
   [ (* base n = 0 *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
     REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[] ;
     (* step n -> SUC n *)
     REPEAT STRIP_TAC THEN
     (* specialised chain facts at k = n *)
     SUBGOAL_THEN `h (n:num) < B` ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num` (ASSUME `!k:num. k < SUC n ==> h k < B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `s (n:num) = (h (n:num) + c (n:num)) MOD B` ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> s k = (h k + c k) MOD B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `c ((n:num) + 1) = bitval (B <= h (n:num) + c (n:num))` ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> c (k + 1) = bitval (B <= h k + c k)`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     (* the carry entering the new digit is below B, so the digit sum < 2B *)
     SUBGOAL_THEN `h (n:num) + c (n:num) < 2 * B` ASSUME_TAC THENL
      [ DISJ_CASES_TAC (SPEC `n:num` num_CASES) THENL
         [ UNDISCH_TAC `(n:num) = 0` THEN DISCH_THEN SUBST_ALL_TAC THEN ASM_ARITH_TAC ;
           POP_ASSUM (X_CHOOSE_THEN `m:num` SUBST_ALL_TAC) THEN
           SUBGOAL_THEN `c ((m:num) + 1) = bitval (B <= h (m:num) + c (m:num))` ASSUME_TAC THENL
            [ ACCEPT_TAC (MATCH_MP
                (SPEC `m:num`
                  (ASSUME `!k:num. k < SUC (SUC m) ==> c (k + 1) = bitval (B <= h k + c k)`))
                (ARITH_RULE `m < SUC (SUC m)`)) ;
              ALL_TAC ] THEN
           SUBGOAL_THEN `c (SUC (m:num)) <= 1` ASSUME_TAC THENL
            [ REWRITE_TAC[ADD1] THEN
              REWRITE_TAC[ASSUME `c ((m:num) + 1) = bitval (B <= h (m:num) + c (m:num))`] THEN
              MATCH_ACCEPT_TAC BITVAL_BOUND ;
              ALL_TAC ] THEN
           ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     (* digit identity at k = n *)
     SUBGOAL_THEN `s (n:num) + B * c (SUC n) = h (n:num) + c (n:num)` ASSUME_TAC THENL
      [ REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] THEN
        MATCH_MP_TAC DIGIT_SPLIT THEN CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ;
        ALL_TAC ] THEN
     (* the induction hypothesis, with its hypotheses restricted to k < n *)
     SUBGOAL_THEN
      `0 < B /\ cin < B /\
       (!k. k < n ==> h k < B) /\
       c 0 = cin /\
       (!k. k < n ==> c (k + 1) = bitval (B <= h k + c k)) /\
       (!k. k < n ==> s k = (h k + c k) MOD B)` ASSUME_TAC THENL
      [ REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num` (ASSUME `!k:num. k < SUC n ==> h k < B`)) THEN
             ASM_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> c (k + 1) = bitval (B <= h k + c k)`)) THEN
             ASM_ARITH_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> s k = (h k + c k) MOD B`)) THEN
             ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     (* the induction hypothesis itself *)
     SUBGOAL_THEN
      `nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
       = nsum {k | k < n} (\k. B EXP k * h k) + cin` ASSUME_TAC THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     (* fold one limb, then the pure ring step *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; BETA_THM] THEN
     MATCH_MP_TAC (ISPECL
       [`nsum {k | k < n} (\k. B EXP k * s k):num` ;
        `nsum {k | k < n} (\k. B EXP k * h k):num` ;
        `(B EXP n):num` ; `(s (n:num)):num` ; `(h (n:num)):num` ; `(c (n:num)):num` ;
        `(c (SUC n)):num` ; `(cin):num` ; `(B):num`] ACC_FOLD_STEP_ALG) THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ]);;

let ACC_FOLD_N = prove
 (`!B n (h:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = bitval (B <= h k + c k)) /\
     (!k. k < n ==> s k = (h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * h k) + cin`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (SPECL
    [`B:num` ; `h:num->num` ; `s:num->num` ; `c:num->num` ;
     `cin:num` ; `n:num`] ACC_FOLD_N_AUX));;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let general_theorems = [
  ("DIGIT_SPLIT", DIGIT_SPLIT);
  ("ACC_FOLD_RADIX", ACC_FOLD_RADIX);
  ("ACC_FOLD_N", ACC_FOLD_N);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  general_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) general_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) general_theorems
      then Printf.printf "===ACCUM_CLOSURE_GENERAL_OK===\n%!"
      else failwith "ACCUM_CLOSURE_GENERAL: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "ACCUM_CLOSURE_GENERAL: a theorem retained hypotheses";;
