(* tools/montredc_check.ml -- the inner Montgomery window fold, kernel-checked
 * once on the stamped HOL Light image.
 *
 * This is the Montgomery-reduction analogue of `MULADD_FOLD_N` in
 * `tools/muladd_check.ml` (XCII.317).  The inner loop of `bignum_montredc`
 * consumes the modulus limbs `m i` and the working-buffer limbs `z i`, forms
 * the per-limb product `z i + d * m i + c i` (where `d` is the precomputed
 * Montgomery multiplier `d = z 0 * w`, `w = -m 0^{-1} (mod B)`), and stores the
 * truncated digit `s i = (z i + d * m i + c i) MOD B` while carrying
 * `c (i+1) = (z i + d * m i + c i) DIV B`.  The `z` term is what the plain
 * multiply-accumulate fold does not carry: here every limb also adds the
 * working-buffer limb, so the telescoped identity gains the `z` digit sum.
 *
 * Self-contained: it loads only the standard `Library/words.ml` and nothing from
 * the project tree (not `tools/bridge.ml`, not `csat_lib.ml`, not the
 * s2n-bignum base).  The natural-number ring normaliser `NUM_RING` is part of
 * the HOL Light core image.
 *
 * Checked theorems:
 *
 *   MONT_DIVMOD
 *       !B x:num. x MOD B + B * (x DIV B) = x
 *     The division identity in the digit-compatible sum order.
 *
 *   MONT_STEP
 *       !B d h z c:num.
 *         0 < B /\ z + d * h + c < B * B
 *         ==> (z + d * h + c) DIV B < B /\
 *             B * ((z + d * h + c) DIV B) + (z + d * h + c) MOD B
 *               = z + d * h + c
 *     One carried step, given that the per-limb window `z + d*h + c` is below
 *     `B*B`.  (The sub-radix product bound `d,h,z,c < B ==> ... < B*B` is a
 *     separate arithmetic obligation; it is kept as an explicit antecedent here
 *     so this lemma is exactly the digit/carry reassembly the loop needs.)
 *
 *   MONT_CARRY_BOUND
 *       !B d m z c cin n.
 *         0 < B /\ cin < B /\
 *         (!k. k < n ==> z k + d * m k + c k < B * B) /\
 *         c 0 = cin /\
 *         (!k. k < n ==> c (k+1) = (z k + d * m k + c k) DIV B)
 *         ==> c n < B
 *     Every carried state stays below the radix, given the per-limb window is
 *     below `B*B`.
 *
 *   MONT_FOLD_N
 *       !B d n m z s c cin.
 *         0 < B /\ cin < B /\ d < B /\
 *         (!k. k < n ==> m k < B) /\ (!k. k < n ==> z k < B) /\
 *         c 0 = cin /\
 *         (!k. k < n ==> c (k+1) = (z k + d * m k + c k) DIV B) /\
 *         (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
 *         ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
 *             = nsum {k | k < n} (\k. B EXP k * z k)
 *               + d * nsum {k | k < n} (\k. B EXP k * m k) + cin
 *     The window fold: the weighted digit sum plus the outgoing carry equals
 *     the weighted working-buffer sum plus `d` times the weighted modulus sum
 *     plus the incoming carry.  With `s 0 = 0` (the Montgomery property of `d`)
 *     this is exactly `z' = (z + d * m + cin) / B`.
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/montredc_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh
 *
 * `stamp_of : thm -> int list` is the stamped per-theorem axiom mask.  Axiom
 * ids are allocated by `new_axiom`, so the three permitted axioms are
 * 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* D0: the division identity in the digit-compatible sum order.               *)
(* ------------------------------------------------------------------------- *)

let MONT_DIVMOD = prove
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
(* D1: one carried step (given the window is below the square of the radix).  *)
(* ------------------------------------------------------------------------- *)

let MONT_STEP = prove
 (`!B d h z c:num.
     0 < B /\ z + d * h + c < B * B
     ==> (z + d * h + c) DIV B < B /\
         B * ((z + d * h + c) DIV B) + (z + d * h + c) MOD B
           = z + d * h + c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(B = 0)` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  CONJ_TAC THENL
   [ ASM_SIMP_TAC[RDIV_LT_EQ] ;
     MATCH_ACCEPT_TAC
       (SPECL [`z + d * h + c:num`; `B:num`] (CONJUNCT2 DIVISION_SIMP)) ]);;

(* ------------------------------------------------------------------------- *)
(* D2: the carried state stays below the radix.                               *)
(* ------------------------------------------------------------------------- *)

let MONT_CARRY_BOUND = prove
 (`!B d (m:num->num) (z:num->num) (c:num->num) cin:num n:num.
     0 < B /\ cin < B /\
     (!k. k < n ==> z k + d * m k + c k < B * B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B)
     ==> c n < B`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  INDUCT_TAC THENL
   [ (* base n = 0 *)
     REPEAT STRIP_TAC THEN ASM_ARITH_TAC ;
     (* step n -> SUC n *)
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `~(B = 0)` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `z (n:num) + d * m (n:num) + c (n:num) < B * B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> z k + d * m k + c k < B * B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `c ((n:num) + 1) = (z (n:num) + d * m (n:num) + c (n:num)) DIV B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (z k + d * m k + c k) DIV B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(z (n:num) + d * m (n:num) + c (n:num)) DIV B < B`
       ASSUME_TAC THENL
      [ ASM_SIMP_TAC[RDIV_LT_EQ] ; ALL_TAC ] THEN
     REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] ]);;

(* ------------------------------------------------------------------------- *)
(* D3: the pure ring step for one limb of the Montgomery window fold.         *)
(* ------------------------------------------------------------------------- *)

let MONT_FOLD_STEP_ALG = prove
 (`!(S:num) Z M P d s cc z m ccur cin B:num.
     s + B * cc = z + d * m + ccur /\ S + P * ccur = Z + d * M + cin
     ==> S + P * s + (B * P) * cc = (Z + P * z) + d * (M + P * m) + cin`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(s:num) + B * cc = z + d * m + ccur /\ S + P * ccur = Z + d * M + cin
    ==> S + P * s + (B * P) * cc = (Z + P * z) + d * (M + P * m) + cin`));;

(* ------------------------------------------------------------------------- *)
(* D3a: binder-free ring helpers for the one-limb fold step.  Keeping these    *)
(* expressed over opaque numeral atoms avoids any dependence on the binder    *)
(* names the goal's `nsum` / set abstractors receive after rewriting.         *)
(* ------------------------------------------------------------------------- *)

let MONT_FOLD_H1 = prove
 (`!(B:num) p cc. (B * p) * cc = p * (B * cc)`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let MONT_FOLD_H2 = prove
 (`!(S:num) P s B cc. (S + P * s) + P * (B * cc) = S + P * (s + B * cc)`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let MONT_FOLD_H3 = prove
 (`!(S:num) P z d m c.
     S + P * (z + d * m + c) = (S + P * c) + P * z + P * (d * m)`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let MONT_FOLD_H4 = prove
 (`!(Z:num) d M cin P z m.
     (Z + d * M + cin) + P * z + P * (d * m) =
     (Z + P * z) + d * (M + P * m) + cin`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

(* ------------------------------------------------------------------------- *)
(* D4: the arbitrary-limb Montgomery window fold.                             *)
(* ------------------------------------------------------------------------- *)

let MONT_FOLD_N_AUX = prove
 (`!B d (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num n:num.
     0 < B /\ cin < B /\ d < B /\
     (!k. k < n ==> m k < B) /\
     (!k. k < n ==> z k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  GEN_TAC THEN INDUCT_TAC THENL
   [ (* base n = 0 *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
     REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[] ;
     (* step n -> SUC n *)
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `s (n:num) = (z (n:num) + d * m (n:num) + c (n:num)) MOD B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> s k = (z k + d * m k + c k) MOD B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `c ((n:num) + 1) = (z (n:num) + d * m (n:num) + c (n:num)) DIV B`
       ASSUME_TAC THENL
      [ ACCEPT_TAC (MATCH_MP
          (SPEC `n:num`
            (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (z k + d * m k + c k) DIV B`))
          (ARITH_RULE `n < SUC n`)) ;
        ALL_TAC ] THEN
     (* digit identity at k = n *)
     SUBGOAL_THEN
       `s (n:num) + B * c (SUC n) =
        z (n:num) + d * m (n:num) + c (n:num)` (LABEL_TAC "dig") THENL
      [ REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[MONT_DIVMOD] ;
        ALL_TAC ] THEN
     (* the induction hypothesis, restricted to k < n *)
     SUBGOAL_THEN
      `0 < B /\ cin < B /\ d < B /\
       (!k. k < n ==> m k < B) /\
       (!k. k < n ==> z k < B) /\
       c 0 = cin /\
       (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
       (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)` ASSUME_TAC THENL
      [ REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num` (ASSUME `!k:num. k < SUC n ==> m k < B`)) THEN
             ASM_ARITH_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num` (ASSUME `!k:num. k < SUC n ==> z k < B`)) THEN
             ASM_ARITH_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> c (k + 1) = (z k + d * m k + c k) DIV B`)) THEN
             ASM_ARITH_TAC ;
           REPEAT STRIP_TAC THEN
             MATCH_MP_TAC
               (SPEC `k:num`
                 (ASSUME `!k:num. k < SUC n ==> s k = (z k + d * m k + c k) MOD B`)) THEN
             ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     (* the induction hypothesis itself *)
     SUBGOAL_THEN
      `nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
       = nsum {k | k < n} (\k. B EXP k * z k)
         + d * nsum {k | k < n} (\k. B EXP k * m k) + cin` (LABEL_TAC "ih") THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     (* fold one limb by binder-free ring rewrites, then the IH *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; BETA_THM] THEN
     REWRITE_TAC[MONT_FOLD_H1] THEN
     REWRITE_TAC[MONT_FOLD_H2] THEN
     USE_THEN "dig" (fun th -> REWRITE_TAC[th]) THEN
     REWRITE_TAC[MONT_FOLD_H3] THEN
     USE_THEN "ih" (fun th -> REWRITE_TAC[th]) THEN
     REWRITE_TAC[MONT_FOLD_H4] ]);;

let MONT_FOLD_N = prove
 (`!B d n (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ d < B /\
     (!k. k < n ==> m k < B) /\
     (!k. k < n ==> z k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (SPECL
    [`B:num` ; `d:num` ; `m:num->num` ; `z:num->num` ; `s:num->num` ;
     `c:num->num` ; `cin:num` ; `n:num`] MONT_FOLD_N_AUX));;

(* ------------------------------------------------------------------------- *)
(* D5: the constant-factor law over a weighted positional sum.                 *)
(*                                                                            *)
(* The outer Montgomery pass re-uses the inner fold's modulus sum: each pass   *)
(* p contributes `N * d p`, and the outer positional weight is `B^p`.  Summing *)
(* the passes factors the loop-invariant modulus out of the sum,              *)
(*                                                                            *)
(*   nsum {k | k < n} (\k. w k * (c * f k))                                    *)
(*     = c * nsum {k | k < n} (\k. w k * f k).                                *)
(*                                                                            *)
(* With `w k = B EXP k`, `f p = d p` and `c = N` this is the discovered bridge *)
(* `N * Q`, `Q = nsum {p | p < n} (\p. B EXP p * d p)`.  It is the generic law, *)
(* not a Montgomery-specific identity; `MONT_FOLD_N` already carries the       *)
(* inner-index instance (`d * nsum ... m`).                                    *)
(* ------------------------------------------------------------------------- *)

let MONT_OUTER_FACTOR = prove
 (`!c (w:num->num) (f:num->num) n:num.
     nsum {k | k < n} (\k. w k * (c * f k))
     = c * nsum {k | k < n} (\k. w k * f k)`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN INDUCT_TAC THENL
   [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; MULT_CLAUSES] ;
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; BETA_THM] THEN
     ASM_REWRITE_TAC[] THEN
     CONV_TAC NUM_RING ]);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let montredc_theorems = [
  ("MONT_DIVMOD", MONT_DIVMOD);
  ("MONT_STEP", MONT_STEP);
  ("MONT_CARRY_BOUND", MONT_CARRY_BOUND);
  ("MONT_FOLD_N", MONT_FOLD_N);
  ("MONT_OUTER_FACTOR", MONT_OUTER_FACTOR);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  montredc_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) montredc_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) montredc_theorems
      then Printf.printf "===MONTREDC_FOLD_OK===\n%!"
      else failwith "MONTREDC_FOLD: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "MONTREDC_FOLD: a theorem retained hypotheses";;
