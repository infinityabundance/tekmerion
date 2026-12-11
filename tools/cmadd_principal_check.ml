(* tools/cmadd_principal_check.ml -- the constant-multiply-accumulate (cmadd)
 * carry chain, summed over the decoded bound, kernel-checked on the stamped
 * HOL Light image.
 *
 * Shape (from .bench/s2n-bignum/x86/generic/bignum_cmadd.o and the refusal of
 * `--task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`):
 *
 *   The routine computes  z := lowdigits (d + c * a)  with the carry returned
 *   in rax, where d = bignum z, a = bignum x and c is the scalar in rdx/r9.
 *   Two decoded loops share ONE carried recurrence over the full extent p:
 *
 *     principal (counter RCX):  for k < n,  z_k <- z_k + C_k + c*x_k
 *     tail      (counter RDI):  for k >= n, z_k <- z_k + C_k        (x_k = 0)
 *
 *   with the digit split
 *
 *     s k     = (w k + C k) MOD B            (the stored limb)
 *     C (k+1) = (w k + C k) DIV B            (the outgoing carry)
 *     w k     = z k + c * (if k < n then x k else 0)
 *
 * This script is SELF-CONTAINED: it loads only the standard `Library/words.ml`
 * (for `nsum`/`DIGITSUM_*`) and nothing from the project tree.  It proves:
 *
 *   CMADD_DIVMOD        x MOD B + B*(x DIV B) = x                      (helper)
 *   CMADD_STEP_ALG      pure ring step for one carried limb            (helper)
 *   CMADD_FOLD_GENERAL  the constant-multiply-accumulate fold over an
 *                       arbitrary bound p (the summed recurrence)
 *   CMADD_PRINCIPAL     the fold instantiated at the PRINCIPAL phase:
 *                       w k = z k + c*x k, over the decoded bound n
 *   CMADD_TAIL          the fold instantiated at the TAIL phase:
 *                       w k = z k (carry-only propagation), bound m
 *   CMADD_MASKED_SUM    the zero-extended product sum equals the n-limb sum
 *   CMADD_RHS_SPLIT     the weighted sum of z + c*x splits into the stored
 *                       sum plus the scalar times the product sum
 *   CMADD_TOTAL_FOLD    the two phases as ONE recurrence over the full extent
 *                       p (principal k<n, tail k>=n), the terminal bridge
 *   CMADD_TERMINAL      the stored limbs are the low p digits and the carry is
 *                       the high digits of d + c*a (the lowdigits/highdigits
 *                       bridge, stated with MOD/DIV; B = 2 EXP 64)
 *
 * Each theorem is printed with its stamped axiom mask.  The permitted axioms
 * are 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX; a proof with no hypotheses
 * and mask [1;2;3] is a foundational kernel check.
 *
 * Not done here (stated for the record): this script does NOT invoke the
 * emitter's `PASS_CLOSE_TACTIC`; that tactic matches the madd pass-carries goal
 * shape `S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P`, not the cmadd terminal
 * weighted-digit-sum shape proved here.  See research/receipts/
 * xcii501-cmadd-kernel.md.
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   tools/cap.sh --timeout 2400 12G -- sh -c \
 *     'cat tools/cmadd_principal_check.ml | .bench/hol-light-stamp3/hol.sh'
 *)

needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* D0: the division identity in the digit-compatible sum order.               *)
(* ------------------------------------------------------------------------- *)

let CMADD_DIVMOD = prove
 (`!B x:num. x MOD B + B * (x DIV B) = x`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `x MOD B + B * (x DIV B) = B * (x DIV B) + x MOD B`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC
       (SPECL [`x MOD B:num`; `B * (x DIV B):num`] ADD_SYM) ;
     ALL_TAC ] THEN
  MATCH_ACCEPT_TAC
    (SPECL [`x:num`; `B:num`] (CONJUNCT2 DIVISION_SIMP)));;

(* ------------------------------------------------------------------------- *)
(* D1: the pure ring step for one carried limb.                               *)
(* ------------------------------------------------------------------------- *)

let CMADD_STEP_ALG = prove
 (`!(S:num) H P a b d e z B:num.
     a + B * e = b + d /\ S + P * d = H + z
     ==> (S + P * a) + (B * P) * e = (H + P * b) + z`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(a:num) + B * e = b + d /\ S + P * d = H + z
    ==> (S + P * a) + (B * P) * e = (H + P * b) + z`));;

(* ------------------------------------------------------------------------- *)
(* D2: the general constant-multiply-accumulate fold over bound p.            *)
(*                                                                            *)
(* One limb folds with `s k + B*C(k+1) = w k + C k` (the digit split from     *)
(* CMADD_DIVMOD) and the prefix identity given by the induction.              *)
(* ------------------------------------------------------------------------- *)

let CMADD_FOLD_GENERAL = prove
 (`!B (w:num->num) (s:num->num) (C:num->num) C0:num p:num.
     0 < B /\
     C 0 = C0 /\
     (!k. k < p ==> C (k + 1) = (w k + C k) DIV B) /\
     (!k. k < p ==> s k = (w k + C k) MOD B)
     ==> nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
         = nsum {k | k < p} (\k. B EXP k * w k) + C0`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  INDUCT_TAC THENL
   [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
     REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[] ;
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `s (p:num) = (w p + C p) MOD B` ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `p:num`
            (ASSUME `!k:num. k < SUC p ==> s k = (w k + C k) MOD B`))
          (ARITH_RULE `p < SUC p`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `C ((p:num) + 1) = (w (p:num) + C (p:num)) DIV B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `p:num`
            (ASSUME `!k:num. k < SUC p ==> C (k + 1) = (w k + C k) DIV B`))
          (ARITH_RULE `p < SUC p`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `s (p:num) + B * C (SUC p) = w p + C p` ASSUME_TAC THENL
      [ REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[CMADD_DIVMOD] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
      `0 < B /\ C 0 = C0 /\
       (!k. k < p ==> C (k + 1) = (w k + C k) DIV B) /\
       (!k. k < p ==> s k = (w k + C k) MOD B)` ASSUME_TAC THENL
      [ REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC p ==> C (k + 1) = (w k + C k) DIV B`)) THEN
             ASM_ARITH_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC p ==> s k = (w k + C k) MOD B`)) THEN
             ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
      `nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
       = nsum {k | k < p} (\k. B EXP k * w k) + C0` ASSUME_TAC THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; BETA_THM] THEN
     MATCH_MP_TAC (ISPECL
       [`nsum {k | k < p} (\k. B EXP k * s k):num` ;
        `nsum {k | k < p} (\k. B EXP k * w k):num` ;
        `(B EXP p):num` ; `(s (p:num)):num` ; `(w (p:num)):num` ;
        `(C (p:num)):num` ; `(C (SUC p)):num` ;
        `(C0):num` ; `(B):num`] CMADD_STEP_ALG) THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ]);;

(* ------------------------------------------------------------------------- *)
(* D3: the PRINCIPAL phase sum.  w k = z k + c*x k, over the decoded bound n. *)
(* ------------------------------------------------------------------------- *)

let CMADD_PRINCIPAL = prove
 (`!B c n (z:num->num) (x:num->num) (s:num->num) (C:num->num) C0:num.
     0 < B /\
     C 0 = C0 /\
     (!k. k < n ==> C (k + 1) = ((z k + c * x k) + C k) DIV B) /\
     (!k. k < n ==> s k = ((z k + c * x k) + C k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * C n
         = nsum {k | k < n} (\k. B EXP k * (z k + c * x k)) + C0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC CMADD_FOLD_GENERAL THEN
  BETA_TAC THEN REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* D4: the TAIL phase sum.  w k = z k (carry-only propagation), bound m.      *)
(* ------------------------------------------------------------------------- *)

let CMADD_TAIL = prove
 (`!B m (z:num->num) (s:num->num) (C:num->num) C0:num.
     0 < B /\
     C 0 = C0 /\
     (!k. k < m ==> C (k + 1) = ((z k) + C k) DIV B) /\
     (!k. k < m ==> s k = ((z k) + C k) MOD B)
     ==> nsum {k | k < m} (\k. B EXP k * s k) + B EXP m * C m
         = nsum {k | k < m} (\k. B EXP k * z k) + C0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC CMADD_FOLD_GENERAL THEN
  BETA_TAC THEN REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* D5: the zero-extended product sum equals the n-limb product sum.           *)
(* ------------------------------------------------------------------------- *)

let CMADD_MASKED_SUM = prove
 (`!B (x:num->num) n p:num.
     n <= p
     ==> nsum {k | k < p} (\k. B EXP k * (if k < n then x k else 0))
         = nsum {k | k < n} (\k. B EXP k * x k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC NSUM_EQ_SUPERSET THEN
  SIMP_TAC[FINITE_NUMSEG_LT; SUBSET; IN_ELIM_THM] THEN
  REPEAT CONJ_TAC THENL
   [ REPEAT STRIP_TAC THEN ASM_ARITH_TAC ;
     REPEAT STRIP_TAC THEN REWRITE_TAC[MULT_CLAUSES] ]);;

(* ------------------------------------------------------------------------- *)
(* D6: the weighted sum of `z + c*x` splits into the stored sum plus c times  *)
(*     the product sum.                                                       *)
(* ------------------------------------------------------------------------- *)

let CMADD_RHS_SPLIT = prove
 (`!B c n p (z:num->num) (x:num->num).
     n <= p
     ==> nsum {k | k < p} (\k. B EXP k * (z k + c * (if k < n then x k else 0)))
         = nsum {k | k < p} (\k. B EXP k * z k)
           + c * nsum {k | k < n} (\k. B EXP k * x k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < p} (\k. B EXP k * (z k + c * (if k < n then x k else 0)))
    = nsum {k | k < p}
        (\k. B EXP k * z k + c * (B EXP k * (if k < n then x k else 0)))`
   ASSUME_TAC THENL
   [ MATCH_MP_TAC NSUM_EQ THEN REWRITE_TAC[IN_ELIM_THM] THEN
     REPEAT STRIP_TAC THEN CONV_TAC NUM_RING ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum {k | k < p}
      (\k. B EXP k * z k + c * (B EXP k * (if k < n then x k else 0)))
    = nsum {k | k < p} (\k. B EXP k * z k)
      + nsum {k | k < p} (\k. c * (B EXP k * (if k < n then x k else 0)))`
   ASSUME_TAC THENL
   [ SIMP_TAC[NSUM_ADD; FINITE_NUMSEG_LT] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum {k | k < p} (\k. c * (B EXP k * (if k < n then x k else 0)))
    = c * nsum {k | k < n} (\k. B EXP k * x k)`
   ASSUME_TAC THENL
   [ REWRITE_TAC[NSUM_LMUL] THEN AP_TERM_TAC THEN
     MATCH_MP_TAC CMADD_MASKED_SUM THEN FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D7: the two phases as ONE recurrence over the full extent p.               *)
(*     Principal (k < n, x_k != 0) and tail (k >= n, x_k = 0) share the       *)
(*     carried recurrence, so the stored sum plus the terminal carry is the    *)
(*     whole accumulated value d + c*a.                                       *)
(* ------------------------------------------------------------------------- *)

let CMADD_TOTAL_FOLD = prove
 (`!B c n p (z:num->num) (x:num->num) (s:num->num) (C:num->num) C0:num.
     0 < B /\ n <= p /\ C 0 = C0 /\
     (!k. k < p ==> C (k + 1) = ((z k + c * (if k < n then x k else 0)) + C k) DIV B) /\
     (!k. k < p ==> s k = ((z k + c * (if k < n then x k else 0)) + C k) MOD B)
     ==> nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
         = (nsum {k | k < p} (\k. B EXP k * z k)
            + c * nsum {k | k < n} (\k. B EXP k * x k)) + C0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
    = nsum {k | k < p} (\k. B EXP k * (z k + c * (if k < n then x k else 0))) + C0`
   ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_FOLD_GENERAL THEN
     BETA_TAC THEN REPEAT CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum {k | k < p} (\k. B EXP k * (z k + c * (if k < n then x k else 0)))
    = nsum {k | k < p} (\k. B EXP k * z k)
      + c * nsum {k | k < n} (\k. B EXP k * x k)`
   ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_RHS_SPLIT THEN FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[ASSUME
    `nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
     = nsum {k | k < p} (\k. B EXP k * (z k + c * (if k < n then x k else 0))) + C0`;
    ASSUME
    `nsum {k | k < p} (\k. B EXP k * (z k + c * (if k < n then x k else 0)))
     = nsum {k | k < p} (\k. B EXP k * z k)
       + c * nsum {k | k < n} (\k. B EXP k * x k)`] THEN
  REFL_TAC);;

(* ------------------------------------------------------------------------- *)
(* D8: the terminal stored-limb / accumulator bridge.  With B = 2 EXP 64 and   *)
(*     zero initial carry, the stored limbs are the low p digits and the       *)
(*     terminal carry is the high digits of d + c*a (DIGITSUM_BOUND +          *)
(*     DIVMOD_UNIQ).  This is exactly lowdigits/highdigits, stated with        *)
(*     MOD/DIV because B EXP p = 2 EXP (64*p).                                *)
(* ------------------------------------------------------------------------- *)

let CMADD_TERMINAL = prove
 (`!B c n p (z:num->num) (x:num->num) (s:num->num) (C:num->num).
     B = 2 EXP 64 /\ n <= p /\ C 0 = 0 /\
     (!k. k < p ==> C (k + 1) = ((z k + c * (if k < n then x k else 0)) + C k) DIV B) /\
     (!k. k < p ==> s k = ((z k + c * (if k < n then x k else 0)) + C k) MOD B)
     ==> nsum {k | k < p} (\k. B EXP k * s k)
           = (nsum {k | k < p} (\k. B EXP k * z k)
              + c * nsum {k | k < n} (\k. B EXP k * x k)) MOD (B EXP p) /\
         C p = (nsum {k | k < p} (\k. B EXP k * z k)
                + c * nsum {k | k < n} (\k. B EXP k * x k)) DIV (B EXP p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
    = (nsum {k | k < p} (\k. B EXP k * z k)
       + c * nsum {k | k < n} (\k. B EXP k * x k)) + 0`
   ASSUME_TAC THENL
   [ MATCH_MP_TAC CMADD_TOTAL_FOLD THEN
     REPEAT CONJ_TAC THENL
      [ UNDISCH_TAC `B = 2 EXP 64` THEN DISCH_THEN SUBST1_TAC THEN
        CONV_TAC NUM_REDUCE_CONV ;
        FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `nsum {k | k < p} (\k. B EXP k * s k) < B EXP p` ASSUME_TAC THENL
   [ MATCH_MP_TAC DIGITSUM_BOUND THEN
     X_GEN_TAC `k:num` THEN DISCH_TAC THEN
     SUBGOAL_THEN `s (k:num) = ((z k + c * (if k < n then x k else 0)) + C k) MOD B`
       ASSUME_TAC THENL
      [ MATCH_MP_TAC
          (SPEC `k:num`
            (ASSUME `!k:num. k < p ==> s k = ((z k + c * (if k < n then x k else 0)) + C k) MOD B`)) THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `0 < B` ASSUME_TAC THENL
      [ UNDISCH_TAC `B = 2 EXP 64` THEN DISCH_THEN SUBST1_TAC THEN
        CONV_TAC NUM_REDUCE_CONV ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `((nsum {k | k < p} (\k. B EXP k * z k)
       + c * nsum {k | k < n} (\k. B EXP k * x k)) DIV (B EXP p) = C p) /\
    ((nsum {k | k < p} (\k. B EXP k * z k)
       + c * nsum {k | k < n} (\k. B EXP k * x k)) MOD (B EXP p)
       = nsum {k | k < p} (\k. B EXP k * s k))`
   ASSUME_TAC THENL
   [ MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL
      [ MATCH_MP_TAC (NUM_RING `(S:num) + B * C = D ==> (D = C * B + S)`) THEN
        UNDISCH_TAC
          `nsum {k | k < p} (\k. B EXP k * s k) + B EXP p * C p
           = (nsum {k | k < p} (\k. B EXP k * z k)
              + c * nsum {k | k < n} (\k. B EXP k * x k)) + 0` THEN
        REWRITE_TAC[ADD_CLAUSES] THEN DISCH_THEN ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `(nsum {k | k < p} (\k. B EXP k * z k)
     + c * nsum {k | k < n} (\k. B EXP k * x k)) DIV (B EXP p) = C p`
   ASSUME_TAC THENL
   [ FIRST_ASSUM (fun th -> ACCEPT_TAC (CONJUNCT1 th)) ; ALL_TAC ] THEN
  SUBGOAL_THEN
   `(nsum {k | k < p} (\k. B EXP k * z k)
     + c * nsum {k | k < n} (\k. B EXP k * x k)) MOD (B EXP p)
     = nsum {k | k < p} (\k. B EXP k * s k)`
   ASSUME_TAC THENL
   [ FIRST_ASSUM (fun th -> ACCEPT_TAC (CONJUNCT2 th)) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let cmadd_theorems = [
  ("CMADD_DIVMOD", CMADD_DIVMOD);
  ("CMADD_STEP_ALG", CMADD_STEP_ALG);
  ("CMADD_FOLD_GENERAL", CMADD_FOLD_GENERAL);
  ("CMADD_PRINCIPAL", CMADD_PRINCIPAL);
  ("CMADD_TAIL", CMADD_TAIL);
  ("CMADD_MASKED_SUM", CMADD_MASKED_SUM);
  ("CMADD_RHS_SPLIT", CMADD_RHS_SPLIT);
  ("CMADD_TOTAL_FOLD", CMADD_TOTAL_FOLD);
  ("CMADD_TERMINAL", CMADD_TERMINAL);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  cmadd_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) cmadd_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) cmadd_theorems
      then Printf.printf "===CMADD_KERNEL_OK===\n%!"
      else failwith "CMADD: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "CMADD: a theorem retained hypotheses";;
