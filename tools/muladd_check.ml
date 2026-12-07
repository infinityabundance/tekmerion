(* tools/muladd_check.ml -- the constant-multiply-accumulate carry chain,
 * kernel-checked once on the stamped HOL Light image.
 *
 * This is the multiply-accumulate analogue of `ACC_FOLD_N` in
 * `tools/accum_closure_general_check.ml`.  Where that fold is the *addition*
 * case (`c (k+1) = bitval (B <= h k + c k)`), this one is the constant
 * multiply-accumulate fold that the sealed `muladd10` shape and the exposed
 * `x86.bignum_muladd10` use per limb:
 *
 *     s k     = (a * h k + c k) MOD B          (the truncated digit)
 *     c (k+1) = (a * h k + c k) DIV B          (the outgoing carry)
 *
 * with a small constant multiplier `a` (10 for `muladd10`).
 *
 * Self-contained: it loads only the standard `Library/words.ml` and nothing from
 * the project tree (not `tools/bridge.ml`, not `csat_lib.ml`, not the s2n-bignum
 * base).  The natural-number ring normaliser `NUM_RING` is part of the HOL Light
 * core image.
 *
 * Checked theorems:
 *
 *   MULADD_DIVMOD
 *       !B x:num. x MOD B + B * (x DIV B) = x
 *     The division identity in the digit-compatible sum order (from
 *     `DIVISION_SIMP`; unconditional, valid even at B = 0).
 *
 *   MULADD_STEP
 *       !B a h c:num.
 *         0 < B /\ a <= B /\ h < B /\ c < B
 *         ==> (a * h + c) DIV B < B /\
 *             B * ((a * h + c) DIV B) + (a * h + c) MOD B = a * h + c
 *     One-step carried state: the outgoing carry of one limb stays below the
 *     radix, and the digit/carry pair reassembles the full limb.
 *
 *   MULADD_CARRY_BOUND
 *       !B a h c cin n.
 *         0 < B /\ cin < B /\ a <= B /\
 *         (!k. k < n ==> h k < B) /\ c 0 = cin /\
 *         (!k. k < n ==> c (k+1) = (a * h k + c k) DIV B)
 *         ==> c n < B
 *     Every carried state in the chain stays below the radix (the carried-state
 *     invariant used by the fold).
 *
 *   MULADD_FOLD_N
 *       !B a n h s c cin.
 *         0 < B /\ cin < B /\ a <= B /\
 *         (!k. k < n ==> h k < B) /\
 *         c 0 = cin /\
 *         (!k. k < n ==> c (k+1) = (a * h k + c k) DIV B) /\
 *         (!k. k < n ==> s k = (a * h k + c k) MOD B)
 *         ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
 *             = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin
 *     The general fold: the weighted digit sum plus the outgoing carry equals
 *     the weighted multiply-accumulate sum plus the incoming carry.
 *
 *   MULADD_FOLD_ONE
 *       the `a = 1` instance of `MULADD_FOLD_N` (the addition-shaped fold,
 *       with DIV carries).
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/muladd_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh
 *
 * `stamp_of : thm -> int list` is the stamped per-theorem axiom mask.  Axiom
 * ids are allocated by `new_axiom`, so the three permitted axioms are
 * 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* D0: the division identity in the digit-compatible sum order.               *)
(* ------------------------------------------------------------------------- *)

let MULADD_DIVMOD = prove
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
(* D1: one carried step.                                                      *)
(*                                                                            *)
(* `a <= B`, `h < B`, `c < B` give `a*h + c < B*B`, so the quotient by B is   *)
(* below B (`RDIV_LT_EQ`); the reassembly is the unconditional `DIVISION_SIMP`.*)
(* ------------------------------------------------------------------------- *)

let MULADD_STEP = prove
 (`!B a h c:num.
     0 < B /\ a <= B /\ h < B /\ c < B
     ==> (a * h + c) DIV B < B /\
         B * ((a * h + c) DIV B) + (a * h + c) MOD B = a * h + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(B = 0)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  CONJ_TAC THENL
   [ SUBGOAL_THEN `a * h + c < B * B` ASSUME_TAC THENL
      [ SUBGOAL_THEN `a * h <= B * h` ASSUME_TAC THENL
         [ REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN ASM_ARITH_TAC ;
           ALL_TAC ] THEN
        SUBGOAL_THEN `B * h + B <= B * B` ASSUME_TAC THENL
         [ SUBGOAL_THEN `B * h + B = B * (h + 1)` SUBST1_TAC THENL
            [ MATCH_ACCEPT_TAC (NUM_RING `B * h + B:num = B * (h + 1)`) ;
              ALL_TAC ] THEN
           REWRITE_TAC[LE_MULT_LCANCEL] THEN DISJ2_TAC THEN ASM_ARITH_TAC ;
           ALL_TAC ] THEN
        ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     ASM_SIMP_TAC[RDIV_LT_EQ] ;
     MATCH_ACCEPT_TAC
       (SPECL [`a * h + c:num`; `B:num`] (CONJUNCT2 DIVISION_SIMP)) ]);;

(* ------------------------------------------------------------------------- *)
(* D2: the carried state stays below the radix.                               *)
(* ------------------------------------------------------------------------- *)

let MULADD_CARRY_BOUND = prove
 (`!B a (h:num->num) (c:num->num) cin:num n:num.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B)
     ==> c n < B`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  INDUCT_TAC THENL
   [ (* base n = 0 *)
     REPEAT STRIP_TAC THEN ASM_ARITH_TAC ;
     (* step n -> SUC n *)
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `~(B = 0)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `c (n:num) < B` ASSUME_TAC THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN
        REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num` (ASSUME `!k:num. k < SUC n ==> h k < B`)) THEN
             ASM_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (a * h k + c k) DIV B`)) THEN
             ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `h (n:num) < B` ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num` (ASSUME `!k:num. k < SUC n ==> h k < B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `c ((n:num) + 1) = (a * h (n:num) + c (n:num)) DIV B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (a * h k + c k) DIV B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     (* a*h n + c n < B*B, hence the quotient by B is below B *)
     SUBGOAL_THEN `a * h (n:num) + c (n:num) < B * B` ASSUME_TAC THENL
      [ SUBGOAL_THEN `a * h (n:num) <= B * h (n:num)` ASSUME_TAC THENL
         [ REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN ASM_ARITH_TAC ;
           ALL_TAC ] THEN
        SUBGOAL_THEN `B * h (n:num) + B <= B * B` ASSUME_TAC THENL
         [ SUBGOAL_THEN `B * h (n:num) + B = B * (h (n:num) + 1)`
             SUBST1_TAC THENL
            [ MATCH_ACCEPT_TAC
                (NUM_RING `B * h (n:num) + B = B * (h (n:num) + 1)`) ;
              ALL_TAC ] THEN
           REWRITE_TAC[LE_MULT_LCANCEL] THEN DISJ2_TAC THEN ASM_ARITH_TAC ;
           ALL_TAC ] THEN
        ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(a * h (n:num) + c (n:num)) DIV B < B` ASSUME_TAC THENL
      [ ASM_SIMP_TAC[RDIV_LT_EQ] ; ALL_TAC ] THEN
     REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] THEN FIRST_ASSUM ACCEPT_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* D3: the pure ring step for one limb of the multiply-accumulate fold.       *)
(* ------------------------------------------------------------------------- *)

let MULADD_FOLD_STEP_ALG = prove
 (`!(S:num) H P a b d e z B:num.
     a + B * e = b + d /\ S + P * d = H + z
     ==> (S + P * a) + (B * P) * e = (H + P * b) + z`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(a:num) + B * e = b + d /\ S + P * d = H + z
    ==> (S + P * a) + (B * P) * e = (H + P * b) + z`));;

(* ------------------------------------------------------------------------- *)
(* D4: the arbitrary-limb multiply-accumulate fold.                           *)
(*                                                                            *)
(* One limb folds with the digit identity `s n + B * c (SUC n) = a*h n + c n`  *)
(* (from `MULADD_DIVMOD`) and the prefix identity given by the induction.      *)
(* The identity is unconditional in the quotient/remainder pair; the bounds in *)
(* the statement are the ones the caller needs to know the carried state is a  *)
(* real digit and to reuse `MULADD_CARRY_BOUND`.                               *)
(* ------------------------------------------------------------------------- *)

let MULADD_FOLD_N_AUX = prove
 (`!B a (h:num->num) (s:num->num) (c:num->num) cin:num n:num.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
     (!k. k < n ==> s k = (a * h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  INDUCT_TAC THENL
   [ (* base n = 0 *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
     REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[] ;
     (* step n -> SUC n *)
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `s (n:num) = (a * h n + c n) MOD B` ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> s k = (a * h k + c k) MOD B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `c ((n:num) + 1) = (a * h (n:num) + c (n:num)) DIV B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (a * h k + c k) DIV B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     (* digit identity at k = n *)
     SUBGOAL_THEN `s (n:num) + B * c (SUC n) = a * h n + c n` ASSUME_TAC THENL
      [ REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[MULADD_DIVMOD] ;
        ALL_TAC ] THEN
     (* the induction hypothesis, with its hypotheses restricted to k < n *)
     SUBGOAL_THEN
      `0 < B /\ cin < B /\ a <= B /\
       (!k. k < n ==> h k < B) /\
       c 0 = cin /\
       (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
       (!k. k < n ==> s k = (a * h k + c k) MOD B)` ASSUME_TAC THENL
      [ REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num` (ASSUME `!k:num. k < SUC n ==> h k < B`)) THEN
             ASM_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (a * h k + c k) DIV B`)) THEN
             ASM_ARITH_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> s k = (a * h k + c k) MOD B`)) THEN
             ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     (* the induction hypothesis itself *)
     SUBGOAL_THEN
      `nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
       = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin` ASSUME_TAC THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     (* fold one limb, then the pure ring step *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; BETA_THM] THEN
     MATCH_MP_TAC (ISPECL
       [`nsum {k | k < n} (\k. B EXP k * s k):num` ;
        `nsum {k | k < n} (\k. B EXP k * (a * h k)):num` ;
        `(B EXP n):num` ; `(s (n:num)):num` ; `(a * h (n:num)):num` ;
        `(c (n:num)):num` ; `(c (SUC n)):num` ;
        `(cin):num` ; `(B):num`] MULADD_FOLD_STEP_ALG) THEN
     CONJ_TAC THENL [ FIRST_ASSUM ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ] ]);;

let MULADD_FOLD_N = prove
 (`!B a n (h:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
     (!k. k < n ==> s k = (a * h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (SPECL
    [`B:num` ; `a:num` ; `h:num->num` ; `s:num->num` ; `c:num->num` ;
     `cin:num` ; `n:num`] MULADD_FOLD_N_AUX));;

(* ------------------------------------------------------------------------- *)
(* D5: the `a = 1` instance (addition-shaped fold with DIV carries).          *)
(* ------------------------------------------------------------------------- *)

let MULADD_FOLD_ONE = prove
 (`!B n (h:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (h k + c k) DIV B) /\
     (!k. k < n ==> s k = (h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * h k) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC
    (REWRITE_RULE[MULT_CLAUSES]
      (SPECL [`B:num` ; `1` ; `n:num` ; `h:num->num` ; `s:num->num` ;
              `c:num->num` ; `cin:num`] MULADD_FOLD_N)) THEN
  REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     ASM_ARITH_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     REPEAT STRIP_TAC THEN
       MATCH_MP_TAC
         (SPEC `k:num`
           (ASSUME `!k:num. k < n ==> c (k + 1) = (h k + c k) DIV B`)) THEN
       ASM_ARITH_TAC ;
     REPEAT STRIP_TAC THEN
       MATCH_MP_TAC
         (SPEC `k:num`
           (ASSUME `!k:num. k < n ==> s k = (h k + c k) MOD B`)) THEN
       ASM_ARITH_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let muladd_theorems = [
  ("MULADD_DIVMOD", MULADD_DIVMOD);
  ("MULADD_STEP", MULADD_STEP);
  ("MULADD_CARRY_BOUND", MULADD_CARRY_BOUND);
  ("MULADD_FOLD_N", MULADD_FOLD_N);
  ("MULADD_FOLD_ONE", MULADD_FOLD_ONE);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  muladd_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) muladd_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) muladd_theorems
      then Printf.printf "===MULADD_FOLD_OK===\n%!"
      else failwith "MULADD_FOLD: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "MULADD_FOLD: a theorem retained hypotheses";;
