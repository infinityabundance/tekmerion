(* tools/conservation_check.ml -- the unified radix-weighted conservation law
 * (the master fold), kernel-checked once on the stamped HOL Light image, with
 * addition, constant multiply-add, and Montgomery reduction as instantiations.
 *
 * `MONT_FOLD_N` in `tools/montredc_check.ml` (XCII.345) and `MULADD_FOLD_N` in
 * `tools/muladd_check.ml` (XCII.317) are the same telescoping identity seen from
 * two angles: a radix-`B` carry chain whose per-limb window is
 * `z k + d * m k + c k`, with the truncated digit `s k = window MOD B` and the
 * outgoing carry `c (k+1) = window DIV B`.  The identity is
 *
 *   nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
 *     = nsum {k | k < n} (\k. B EXP k * z k)
 *       + d * nsum {k | k < n} (\k. B EXP k * m k) + cin
 *
 * under `c 0 = cin` and the two recurrences.  This is `RADIX_FOLD`.
 *
 * Unlike `MONT_FOLD_N`, `RADIX_FOLD` carries **no digit-range bounds**.  The
 * identity is an algebraic consequence of `DIVISION_SIMP` alone: the "carry is a
 * digit" facts (`cin < B`, `d < B`, `m k < B`, `z k < B`) certify that the
 * stored limbs are proper radix digits; they are not used by the telescoping
 * argument.  (This is the same observation recorded in the header of
 * `MULADD_FOLD_N`.)  Stating the master with the minimal hypotheses therefore
 * gives a *stronger* theorem, and lets every instantiation below avoid adding a
 * side condition of its own.  `RADIX_FOLD_BOUNDED` re-adds the bounds and is
 * exactly the `MONT_FOLD_N` hypothesis set, as a corollary.
 *
 * Instantiations (each obtained by `SPECL` of `RADIX_FOLD` + rewriting; the
 * master is proved by induction exactly once):
 *
 *   ADD_CONSERVATION      z = x, m = y, d = 1, cin = 0   (the addition law)
 *   MULADD_CONSERVATION   z = 0, d = a, m = h, cin = cin (`MULADD_FOLD_N`)
 *   MONT_CONSERVATION     z = buffer, m = modulus, d = d (`MONT_FOLD_N`)
 *
 * T11.59.5.1/.2 (XCII.364 continuation): `NSUM_LMUL_WEIGHTED` admits the exact
 * `Σ_k B^k (c·f_k) = c·Σ_k B^k f_k` form (from the stamped `NSUM_LMUL`);
 * `MONT_FOLD_DISTRIBUTED` states the inner fold with the product contribution
 * still distributed and `MONT_FOLD_FACTOR` is the same theorem factored to
 * `d·(Σ B^k m_k)`; `MONT_OUTER_LINEAR` is `N·Q = Σ_p N·(B^p d_p)`, i.e. the
 * modulus `N` is a coefficient and `N·Q` is linear in `Q`.
 *
 * Self-contained: it loads only the standard `Library/words.ml` and nothing from
 * the project tree (not `tools/bridge.ml`, not `csat_lib.ml`, not the s2n-bignum
 * base).  The ring normalisers `NUM_RING`/`ARITH_RULE` and the `nsum` library
 * lemmas (`NSUM_CLAUSES_NUMSEG_LT`, `NSUM_LMUL`, `NSUM_0`) are part of the
 * stamped image.
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh
 *
 * `stamp_of : thm -> int list` is the stamped per-theorem axiom mask.  Axiom ids
 * are allocated by `new_axiom`, so the three permitted axioms are
 * 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* D0: the division identity in the digit-compatible sum order.               *)
(* ------------------------------------------------------------------------- *)

let RADIX_DIVMOD = prove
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
(* D1: binder-free ring helpers for the one-limb fold step.  Keeping these over *)
(* opaque numeral atoms avoids any dependence on the binder names the goal's  *)
(* `nsum` / set abstractors receive after rewriting.                          *)
(* ------------------------------------------------------------------------- *)

let RADIX_FOLD_H1 = prove
 (`!(B:num) p cc. (B * p) * cc = p * (B * cc)`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let RADIX_FOLD_H2 = prove
 (`!(S:num) P s B cc. (S + P * s) + P * (B * cc) = S + P * (s + B * cc)`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let RADIX_FOLD_H3 = prove
 (`!(S:num) P z d m c.
     S + P * (z + d * m + c) = (S + P * c) + P * z + P * (d * m)`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let RADIX_FOLD_H4 = prove
 (`!(Z:num) d M cin P z m.
     (Z + d * M + cin) + P * z + P * (d * m) =
     (Z + P * z) + d * (M + P * m) + cin`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

(* ------------------------------------------------------------------------- *)
(* D2: the arbitrary-limb radix-weighted conservation fold (induction).       *)
(*                                                                            *)
(* The step folds one limb with the digit identity                            *)
(*   s n + B * c (SUC n) = z n + d * m n + c n                                *)
(* (from `RADIX_DIVMOD`) and the ring chain `H1`-`H4`.  No digit-range bound is *)
(* used; only `0 < B` and the recurrences are in the hypothesis set.          *)
(* ------------------------------------------------------------------------- *)

let RADIX_FOLD_AUX = prove
 (`!B d (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num n:num.
     0 < B /\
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
       `s (n:num) + B * c (SUC n) = z (n:num) + d * m (n:num) + c (n:num)`
       (LABEL_TAC "dig") THENL
      [ REWRITE_TAC[ADD1] THEN ASM_REWRITE_TAC[] THEN
        REWRITE_TAC[RADIX_DIVMOD] ;
        ALL_TAC ] THEN
     (* the induction hypothesis, restricted to k < n *)
     SUBGOAL_THEN
      `0 < B /\
       c 0 = cin /\
       (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
       (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)` ASSUME_TAC THENL
      [ REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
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
     REWRITE_TAC[RADIX_FOLD_H1] THEN
     REWRITE_TAC[RADIX_FOLD_H2] THEN
     USE_THEN "dig" (fun th -> REWRITE_TAC[th]) THEN
     REWRITE_TAC[RADIX_FOLD_H3] THEN
     USE_THEN "ih" (fun th -> REWRITE_TAC[th]) THEN
     REWRITE_TAC[RADIX_FOLD_H4] ]);;

(* ------------------------------------------------------------------------- *)
(* D3: the master theorem, `RADIX_FOLD`.                                      *)
(* ------------------------------------------------------------------------- *)

let RADIX_FOLD = prove
 (`!B d n (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (SPECL
    [`B:num` ; `d:num` ; `m:num->num` ; `z:num->num` ; `s:num->num` ;
     `c:num->num` ; `cin:num` ; `n:num`] RADIX_FOLD_AUX));;

(* ------------------------------------------------------------------------- *)
(* D4: `RADIX_FOLD_BOUNDED` -- the master with the `MONT_FOLD_N` bounds.       *)
(*                                                                            *)
(* A corollary only: the bounds are discarded by the master.  This exhibits   *)
(* the literal "digit/carry recurrences and bounds" hypothesis set of         *)
(* `MONT_FOLD_N` as an instance of the bound-free algebra.                    *)
(* ------------------------------------------------------------------------- *)

let RADIX_FOLD_BOUNDED = prove
 (`!B d n (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ d < B /\
     (!k. k < n ==> m k < B) /\ (!k. k < n ==> z k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (SPECL
    [`B:num` ; `d:num` ; `n:num` ; `m:num->num` ; `z:num->num` ;
     `s:num->num` ; `c:num->num` ; `cin:num`] RADIX_FOLD) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D4b: the general weighted recurrence (T11.60.5.5).                          *)
(*                                                                            *)
(* A standalone telescoping identity, generic in `rho`, `w`, `c`, `f`; it is  *)
(* not Montgomery- or radix-specific.  The carried quantity is `w i * c i`,   *)
(* and one step is                                                             *)
(*   w (i+1) * c (i+1) = (rho i * w i) * c (i+1)                               *)
(*                     = w i * (rho i * c (i+1)) = w i * (c i + f i)          *)
(*                     = w i * c i + w i * f i,                               *)
(* so `w i * f i` telescopes.  Stated in the additive (truncation-free)       *)
(* orientation over the naturals:                                             *)
(*                                                                            *)
(*   nsum {i | i < n} (\i. w i * f i) + w 0 * c 0 = w n * c n                  *)
(*                                                                            *)
(* Neither `0 < n` nor `w 0 = 1` is needed: the identity holds for every `n`  *)
(* and every initial weight `w 0`; the brief's `w 0 = 1` is the specialization*)
(* `w 0 * c 0 = c 0`.  The subtractive orientation                         *)
(*   nsum {i | i < n} (\i. w i * f i) = w n * c n - w 0 * c 0                 *)
(* is `WEIGHTED_RECURRENCE_SUB`; its side condition `w 0 * c 0 <= w n * c n`  *)
(* is *derived* from the additive identity, never assumed.                    *)
(*                                                                            *)
(* The per-step recurrence is the exact `rho i * c (i+1) = c i + f i`.  The   *)
(* brief's literal `rho i * c (i+1) - c i = f i` is equivalent to it only     *)
(* under the genuinely necessary side condition `c i <= rho i * c (i+1)`,    *)
(* because natural subtraction truncates at zero; the additive orientation    *)
(* needs no such condition.                                                   *)
(* ------------------------------------------------------------------------- *)

(* Pure arithmetic: `(A + D) + B = E` given `A + B = C` and `E = C + D`.        *)
let WEIGHTED_RECURRENCE_STEP = prove
 (`!(A:num) (Bc:num) (C:num) (D:num) (E:num).
     A + Bc = C /\ E = C + D ==> (A + D) + Bc = E`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `E = C + D` SUBST1_TAC THENL
   [ FIRST_ASSUM MATCH_ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `C = A + Bc` SUBST1_TAC THENL
   [ FIRST_ASSUM (fun th -> ACCEPT_TAC (GSYM th)) ; ALL_TAC ] THEN
  CONV_TAC NUM_RING);;

let WEIGHTED_RECURRENCE_AUX = prove
 (`!(rho:num->num) (w:num->num) (c:num->num) (f:num->num) n:num.
      (!i. i < n ==> w (i + 1) = rho i * w i) /\
      (!i. i < n ==> rho i * c (i + 1) = c i + f i)
      ==> nsum {i | i < n} (\i. w i * f i) + w 0 * c 0 = w n * c n`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN INDUCT_TAC THENL
   [ (* base n = 0 *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; ADD_CLAUSES] THEN
     REPEAT STRIP_TAC THEN REFL_TAC ;
     (* step n -> SUC n *)
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `w (SUC n) = rho n * w n` (LABEL_TAC "wn") THENL
      [ REWRITE_TAC[ADD1] THEN
        MATCH_MP_TAC
          (SPEC `n:num`
             (ASSUME `!i. i < SUC n ==> w (i + 1) = rho i * w i`)) THEN
        ARITH_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `rho n * c (SUC n) = c n + f n` (LABEL_TAC "rec") THENL
      [ REWRITE_TAC[ADD1] THEN
        MATCH_MP_TAC
          (SPEC `n:num`
             (ASSUME `!i. i < SUC n ==> rho i * c (i + 1) = c i + f i`)) THEN
        ARITH_TAC ;
        ALL_TAC ] THEN
     (* restrict the SUC hypotheses to i < n *)
     SUBGOAL_THEN
      `(!i. i < n ==> w (i + 1) = rho i * w i) /\
       (!i. i < n ==> rho i * c (i + 1) = c i + f i)` (LABEL_TAC "H") THENL
      [ CONJ_TAC THENL
         [ REPEAT STRIP_TAC THEN
           MATCH_MP_TAC
             (SPEC `i:num`
                (ASSUME `!i. i < SUC n ==> w (i + 1) = rho i * w i`)) THEN
           ASM_ARITH_TAC ;
           REPEAT STRIP_TAC THEN
           MATCH_MP_TAC
             (SPEC `i:num`
                (ASSUME `!i. i < SUC n ==> rho i * c (i + 1) = c i + f i`)) THEN
           ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     (* the induction hypothesis *)
     SUBGOAL_THEN
      `nsum {i | i < n} (\i. w i * f i) + w 0 * c 0 = w n * c n`
      (LABEL_TAC "ih") THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN USE_THEN "H" ACCEPT_TAC ;
        ALL_TAC ] THEN
     (* the outgoing right-hand side in the form `C + D` *)
     SUBGOAL_THEN `w (SUC n) * c (SUC n) = w n * c n + w n * f n`
       (LABEL_TAC "rhs") THENL
      [ MATCH_MP_TAC EQ_TRANS THEN
        EXISTS_TAC `w n * (rho n * c (SUC n))` THEN CONJ_TAC THENL
         [ USE_THEN "wn" (fun th -> REWRITE_TAC[th]) THEN
           CONV_TAC NUM_RING ;
           USE_THEN "rec" (fun th -> REWRITE_TAC[th]) THEN
           CONV_TAC NUM_RING ] ;
        ALL_TAC ] THEN
     (* fold the last limb, reorder, then use the hypothesis and `rhs` *)
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; BETA_THM] THEN
     SUBGOAL_THEN
      `(nsum {i | i < n} (\i. w i * f i) + w n * f n) + w 0 * c 0 =
       (nsum {i | i < n} (\i. w i * f i) + w 0 * c 0) + w n * f n`
      SUBST1_TAC THENL
      [ CONV_TAC NUM_RING ; ALL_TAC ] THEN
     USE_THEN "ih" (fun th -> REWRITE_TAC[th]) THEN
     USE_THEN "rhs" (fun th -> REWRITE_TAC[th]) THEN
     REFL_TAC ]);;

let WEIGHTED_RECURRENCE = prove
 (`!n (rho:num->num) (w:num->num) (c:num->num) (f:num->num).
      (!i. i < n ==> w (i + 1) = rho i * w i) /\
      (!i. i < n ==> rho i * c (i + 1) = c i + f i)
      ==> nsum {i | i < n} (\i. w i * f i) + w 0 * c 0 = w n * c n`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (SPECL
    [`rho:num->num` ; `w:num->num` ; `c:num->num` ; `f:num->num` ; `n:num`]
    WEIGHTED_RECURRENCE_AUX));;

(* The subtractive orientation.  Its side condition `w 0 * c 0 <= w n * c n`  *)
(* is not an antecedent: it is forced by the additive identity and used here.  *)
let SUB_FROM_ADD = prove
 (`!(a:num) (b:num) (c:num). a + b = c ==> a = c - b`,
  REPEAT GEN_TAC THEN DISCH_THEN (fun th -> SUBST1_TAC (GSYM th)) THEN
  REWRITE_TAC[ADD_SUB] THEN REFL_TAC);;

let WEIGHTED_RECURRENCE_SUB = prove
 (`!n (rho:num->num) (w:num->num) (c:num->num) (f:num->num).
      (!i. i < n ==> w (i + 1) = rho i * w i) /\
      (!i. i < n ==> rho i * c (i + 1) = c i + f i)
      ==> nsum {i | i < n} (\i. w i * f i) = w n * c n - w 0 * c 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC SUB_FROM_ADD THEN
  MATCH_MP_TAC (SPECL
    [`n:num` ; `rho:num->num` ; `w:num->num` ; `c:num->num` ; `f:num->num`]
    WEIGHTED_RECURRENCE) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D5: the constant-factor law over a weighted positional sum.                *)
(*                                                                            *)
(* Brings the master's `d * nsum ... m` into the distributed form             *)
(* `nsum ... (d * m)` that `MULADD_FOLD_N` states.  This is the same law that *)
(* was the development-only `MONT_OUTER_FACTOR` lemma in                       *)
(* `tools/montredc_check.ml`; it lives here now because that script is in the *)
(* sealed kernel set and must keep its frozen bytes.  Proved here so this     *)
(* script is self-contained and the theorem is preserved for development.)    *)
(* ------------------------------------------------------------------------- *)

let NSUM_FACTOR = prove
 (`!B a n (h:num->num).
     a * nsum {k | k < n} (\k. B EXP k * h k)
     = nsum {k | k < n} (\k. B EXP k * (a * h k))`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < n} (\k. B EXP k * (a * h k))
    = nsum {k | k < n} (\k. a * (B EXP k * h k))` SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_EQ THEN
     REPEAT GEN_TAC THEN STRIP_TAC THEN CONV_TAC NUM_RING ;
     REWRITE_TAC[NSUM_LMUL] ]);;

(* ------------------------------------------------------------------------- *)
(* D6: addition conservation.                                                 *)
(*                                                                            *)
(* z = x, m = y, d = 1, cin = 0.  The window is `x k + 1 * y k + c k`, which  *)
(* rewrites to `x k + y k + c k`; the conclusion is the addition law          *)
(*   weighted digit sum of the sum + B^n * carry-out = weighted x sum         *)
(*                                                     + weighted y sum.      *)
(* ------------------------------------------------------------------------- *)

let ADD_CONSERVATION = prove
 (`!B n (x:num->num) (y:num->num) (s:num->num) (c:num->num).
     0 < B /\
     c 0 = 0 /\
     (!k. k < n ==> c (k + 1) = (x k + y k + c k) DIV B) /\
     (!k. k < n ==> s k = (x k + y k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * x k)
           + nsum {k | k < n} (\k. B EXP k * y k)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES]
    (SPECL [`B:num` ; `1` ; `n:num` ; `y:num->num` ; `x:num->num` ;
            `s:num->num` ; `c:num->num` ; `0`] RADIX_FOLD)) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D7: constant multiply-add conservation (`MULADD_FOLD_N`).                  *)
(*                                                                            *)
(* z = 0 (the zero function), d = a, m = h, cin = cin.  The `z` digit sum     *)
(* vanishes (`NSUM_0`), giving                                                *)
(*   weighted s sum + B^n * c n = nsum (B^k * (a * h k)) + cin.               *)
(* The bounds `cin < B`, `a <= B`, `h k < B` are carried as in `MULADD_FOLD_N`*)
(* but are not consulted; the master discards them.                            *)
(* ------------------------------------------------------------------------- *)

let MULADD_CONSERVATION = prove
 (`!B a n (h:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
     (!k. k < n ==> s k = (a * h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES; NSUM_0; NSUM_FACTOR]
    (SPECL [`B:num` ; `a:num` ; `n:num` ; `h:num->num` ;
            `(\k. 0):num->num` ; `s:num->num` ; `c:num->num` ; `cin:num`]
           RADIX_FOLD)) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D8: Montgomery reduction conservation (`MONT_FOLD_N`).                     *)
(*                                                                            *)
(* z = buffer, m = modulus, d = the decoded Montgomery multiplier.  The       *)
(* conclusion is `MONT_FOLD_N` verbatim.  Again the digit-range bounds are    *)
(* carried but not needed: the master supplies the identity without them.     *)
(* ------------------------------------------------------------------------- *)

let MONT_CONSERVATION = prove
 (`!B d n (md:num->num) (buf:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ d < B /\
     (!k. k < n ==> md k < B) /\ (!k. k < n ==> buf k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (buf k + d * md k + c k) DIV B) /\
     (!k. k < n ==> s k = (buf k + d * md k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * buf k)
           + d * nsum {k | k < n} (\k. B EXP k * md k) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (SPECL
    [`B:num` ; `d:num` ; `n:num` ; `md:num->num` ; `buf:num->num` ;
     `s:num->num` ; `c:num->num` ; `cin:num`] RADIX_FOLD) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D8b: the frozen statements, re-derived here by name (T11.60.5.5).          *)
(*                                                                            *)
(* `MULADD_FOLD_N` (frozen in `tools/muladd_check.ml`, XCII.317) and          *)
(* `MONT_FOLD_N` (frozen in `tools/montredc_check.ml`, XCII.345) are restated *)
(* below byte-for-byte against their frozen definitions and re-derived as      *)
(* corollaries of `RADIX_FOLD`.  `MULADD_CONSERVATION`/`MONT_CONSERVATION`     *)
(* above are the same theorems up to bound-variable names; these spell the     *)
(* frozen instantiations out explicitly (`z = 0, m = h, d = a` and             *)
(* `z = buffer, m = modulus, d = d`).  The frozen files are not touched.       *)
(* ------------------------------------------------------------------------- *)

(* Instantiation: `z = \k. 0`, `m = h`, `d = a`, `cin = cin`; the `z` digit *)
(* sum vanishes (`NSUM_0`) and `d * nsum ... m` is distributed (`NSUM_FACTOR`).*)
let MULADD_FOLD_N = prove
 (`!B a n (h:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
     (!k. k < n ==> s k = (a * h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES; NSUM_0; NSUM_FACTOR]
    (SPECL [`B:num` ; `a:num` ; `n:num` ; `h:num->num` ;
            `(\k. 0):num->num` ; `s:num->num` ; `c:num->num` ; `cin:num`]
           RADIX_FOLD)) THEN
  ASM_REWRITE_TAC[]);;

(* Instantiation: `z = buffer`, `m = modulus`, `d = d`, `cin = cin`.      *)
let MONT_FOLD_N = prove
 (`!B d n (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\ cin < B /\ d < B /\
     (!k. k < n ==> m k < B) /\ (!k. k < n ==> z k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (SPECL
    [`B:num` ; `d:num` ; `n:num` ; `m:num->num` ; `z:num->num` ;
     `s:num->num` ; `c:num->num` ; `cin:num`] RADIX_FOLD) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* D9: the constant-factor law over a weighted positional sum.                 *)
(*                                                                            *)
(* `NSUM_LMUL` is a stamped-image library lemma:                              *)
(*   !f c s. nsum s (\x. c * f(x)) = c * nsum s f                            *)
(* Its weighted positional instance is the exact form the Montgomery fold     *)
(* needs to turn `Σ_k B^k (d·m_k)` into `d · (Σ_k B^k m_k)`.  Proved directly *)
(* from the library lemma, so the factoring is an admitted fact, not a new    *)
(* axiom.                                                                     *)
(* ------------------------------------------------------------------------- *)

let NSUM_LMUL_WEIGHTED = prove
 (`!B c n (f:num->num).
     nsum {k | k < n} (\k. B EXP k * (c * f k))
     = c * nsum {k | k < n} (\k. B EXP k * f k)`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN
   `nsum {k | k < n} (\k. B EXP k * (c * f k))
    = nsum {k | k < n} (\k. c * (B EXP k * f k))` SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_EQ THEN
     REPEAT GEN_TAC THEN STRIP_TAC THEN CONV_TAC NUM_RING ;
     REWRITE_TAC[NSUM_LMUL] ]);;

(* The Montgomery window fold with the product contribution still distributed:
 * its right-hand side is `Σ_k B^k (d * m_k)`.  This is the form the decoded
 * inner relation states; `NSUM_LMUL_WEIGHTED` then factors it to `d * N`.     *)
let MONT_FOLD_DISTRIBUTED = prove
 (`!B d n (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + nsum {k | k < n} (\k. B EXP k * (d * m k)) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[NSUM_LMUL_WEIGHTED] THEN
  MATCH_MP_TAC (SPECL
    [`B:num` ; `d:num` ; `n:num` ; `m:num->num` ; `z:num->num` ;
     `s:num->num` ; `c:num->num` ; `cin:num`] RADIX_FOLD) THEN
  ASM_REWRITE_TAC[]);;

(* The same theorem with the factored right-hand side, i.e. the inner        *)
(* discovery object: `Σ B^k s_k + B^n c_n = Σ B^k z_k + d·N + cin`.           *)
let MONT_FOLD_FACTOR = prove
 (`!B d n (m:num->num) (z:num->num) (s:num->num) (c:num->num) cin:num.
     0 < B /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin`,
  MATCH_ACCEPT_TAC RADIX_FOLD);;

(* ------------------------------------------------------------------------- *)
(* D10: `N` is a coefficient, so `N·Q` is linear in `Q`.                      *)
(*                                                                            *)
(* With `Q = Σ_p B^p d_p`, the correction is the *coefficient-N* linear term  *)
(* `N·Q = Σ_p N·(B^p d_p)`.  This is exactly `NSUM_LMUL` with `c = N` and     *)
(* `f p = B^p d_p`; it is what licenses moving the loop-invariant modulus out  *)
(* of the monomial and into the coefficient ring.                              *)
(* ------------------------------------------------------------------------- *)

let MONT_OUTER_LINEAR = prove
 (`!B N d n:num.
     N * nsum {p | p < n} (\p. B EXP p * d p)
     = nsum {p | p < n} (\p. N * (B EXP p * d p))`,
  REPEAT GEN_TAC THEN REWRITE_TAC[NSUM_LMUL]);;

(* --------------------------------------------------------------------------- *)
(* D11: the destination-array shift frame, closed by `RADIX_FOLD`.             *)
(*                                                                            *)
(* The Montgomery reduction's outer accumulator is carried through the         *)
(* destination array under a `j-1` store: each pass satisfies                  *)
(*   B * Z (k+1) = Z k + N * d k                                               *)
(* (`Z k` the array positional value the pass reads, `Z(k+1)` the value it     *)
(* writes shifted by one limb, `N*d k` the per-pass contribution).  Summing    *)
(* and telescoping gives `B EXP n * Z n = N * nsum (B^k d k) + cin`.  This      *)
(* is `RADIX_FOLD` with `z = 0`, `s = 0`, `m = d`, `d = N`, `c = Z`, `cin =    *)
(* cin`: the shift *is* the radix fold with a zero digit, so the discovered    *)
(* per-pass frame telescopes to `B^i Z_i = N*Q_i + Z_0`, exactly the outer     *)
(* candidate's shape (`X` is `Z_0` plus the source prefix).                    *)
(* --------------------------------------------------------------------------- *)

let OUTER_SHIFT_DIV = prove
 (`!B z:num. 0 < B ==> (B * z) DIV B = z`,
  REPEAT GEN_TAC THEN REWRITE_TAC[LT_NZ] THEN STRIP_TAC THEN
  ASM_SIMP_TAC[DIV_MULT]);;

let OUTER_SHIFT_MOD = prove
 (`!B z:num. 0 < B ==> (B * z) MOD B = 0`,
  REPEAT STRIP_TAC THEN ASM_SIMP_TAC[MOD_MULT]);;

(* The shift equation `B * Z (k+1) = Z k + N * d k` is the radix digit
 * identity with a zero digit: it gives both the quotient and the zero
 * remainder.  Kept as two facts so the master instantiation has no arithmetic
 * side condition of its own. *)
let OUTER_SHIFT_REC_DIV = prove
 (`!B N (d:num->num) (Z:num->num) k.
     0 < B /\ B * Z (k + 1) = Z k + N * d k
     ==> Z (k + 1) = (N * d k + Z k) DIV B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `N * d (k:num) + Z k = B * Z (k + 1)` SUBST1_TAC THENL
   [ ASM_REWRITE_TAC[ADD_AC] ;
     ASM_SIMP_TAC[OUTER_SHIFT_DIV] ]);;

let OUTER_SHIFT_REC_MOD = prove
 (`!B N (d:num->num) (Z:num->num) k.
     0 < B /\ B * Z (k + 1) = Z k + N * d k
     ==> 0 = (N * d k + Z k) MOD B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `N * d (k:num) + Z k = B * Z (k + 1)` SUBST1_TAC THENL
   [ ASM_REWRITE_TAC[ADD_AC] ;
     ASM_SIMP_TAC[OUTER_SHIFT_MOD] ]);;

let OUTER_SHIFT_FOLD = prove
 (`!B N (d:num->num) (Z:num->num) n cin:num.
     0 < B /\
     Z 0 = cin /\
     (!k. k < n ==> B * Z (k + 1) = Z k + N * d k)
     ==> B EXP n * Z n = N * nsum {k | k < n} (\k. B EXP k * d k) + cin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES; NSUM_0; BETA_THM]
    (SPECL [`B:num` ; `N:num` ; `n:num` ; `d:num->num` ;
            `(\k. 0):num->num` ; `(\k. 0):num->num` ;
            `Z:num->num` ; `cin:num`] RADIX_FOLD)) THEN
  REPEAT CONJ_TAC THENL
   [ FIRST_ASSUM ACCEPT_TAC ;
     FIRST_ASSUM ACCEPT_TAC ;
     REPEAT STRIP_TAC THEN MATCH_MP_TAC OUTER_SHIFT_REC_DIV THEN
     ASM_SIMP_TAC[] ;
     REPEAT STRIP_TAC THEN MATCH_MP_TAC OUTER_SHIFT_REC_MOD THEN
     ASM_SIMP_TAC[] ]);;

(* ------------------------------------------------------------------------- *)
(* D12: T11.62.4 -- the Montgomery inverse precondition and the first-limb    *)
(* entry cancellation.                                                        *)
(*                                                                            *)
(* The routine's specification precondition is `n0 * w = -1 (mod B)`, i.e.    *)
(* `(n0*w + 1) MOD B = 0`.  The decoded multiplication truncates: `mul` keeps *)
(* only `q = (z0*w) MOD B`, so with the discarded high word `u` the machine      *)
(* relation is `z0*w = q + B*u` and the entry carry is `e = z0*C_inv - u*n0`,  *)
(* not `z0*C_inv`.  `MONT_ENTRY_CARRY` states the linear consequence the       *)
(* derivation consumes: from the scaled precondition, the scaled truncation,    *)
(* the scaled carry definition and the decoded `q*n0 = low + B*high`, both     *)
(* `z0 + q*n0 = B*e` and `z0 + low + B*high = B*e`.  All are proved with no    *)
(* hypotheses.                                                                 *)
(* ------------------------------------------------------------------------- *)

let MONT_INVERSE_PRECONDITION = prove
 (`!B n0 w:num. 0 < B /\ (n0 * w) MOD B = (B - 1) MOD B
     ==> (n0 * w + 1) MOD B = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(n0 * w + 1) MOD B = ((n0 * w) MOD B + 1 MOD B) MOD B`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC
       (GSYM (ISPECL [`n0 * w:num`; `1`; `B:num`] MOD_ADD_MOD)) ; ALL_TAC ] THEN
  ASM_CASES_TAC `B = 1` THENL
   [ ASM_REWRITE_TAC[MOD_1] ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 < B` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `1 MOD B = 1` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(B - 1) MOD B = B - 1` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `B - 1 + 1 = B` SUBST1_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[MOD_REFL]);;

let MONT_ENTRY_CARRY = prove
 (`!B z0 n0 w q u cinv low high e:num.
     z0 + z0 * w * n0 = B * (z0 * cinv) /\
     z0 * w * n0 = q * n0 + B * (u * n0) /\
     B * e + B * (u * n0) = B * (z0 * cinv) /\
     q * n0 = low + B * high
     ==> z0 + q * n0 = B * e /\ z0 + low + B * high = B * e`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;

(* --------------------------------------------------------------------------- *)
(* D13: T11.64.2 -- the prologue limb absorbed into the inner fold.             *)
(*                                                                            *)
(* The Montgomery prologue is iteration 0 of the inner fold.  Limbs 0..K-1 are  *)
(* Limbs 0..K-1 are one `RADIX_FOLD` instance whose own carry-in is 0; that is *)
(* what makes `z0 + q*n0 = B*e` internal to the fold: `e` is the carry OUT of  *)
(* limb 0 and is not an external entry term.  (Careful: the *prologue fold*     *)
(* below is a different object.  Its carry-in is the entry value `Z 0`, not 0. *)
(* Mixing the two is the T11.65.4 defect this comment records.)                 *)
(* What survives is the outer shift `B*Z' = Z + q*N`, an instance of           *)
(* `OUTER_SHIFT_FOLD` whose entry value is `Z 0` and whose digit sequence is   *)
(* `d := q`.  The weighted sum over all limbs, including the prologue, carries *)
(* `q` at `k = 0`; no residual term is left over.                               *)
(*                                                                            *)
(* T11.65.4: the entry value is bound as `Z0`, never `z0`.  `z0` already means *)
(* the LOW LIMB in the entry-carry work (`MONT_ENTRY_CARRY`); here it was the   *)
(* fold's entry value, an overload that made the first reading of the theorem  *)
(* wrong (it is not "carry-in 0").  The hypothesis `Z 0 = Z0` states the entry *)
(* value explicitly.                                                           *)
(*                                                                            *)
(* The hypothesis `B * Z 1 = Z0 + N * q 0` is exactly the truncated machine    *)
(* boundary from `MONT_ENTRY_CARRY` (`z0 + q*n0 = B*e`) with `N := n0`,         *)
(* `q 0 := q`, `Z 1 := e`; the discarded high word `u` never enters because     *)
(* `MONT_ENTRY_CARRY` has already cancelled it.  The theorem is derived by     *)
(* instantiating `OUTER_SHIFT_FOLD`; it does not re-run the induction.         *)
(* --------------------------------------------------------------------------- *)

let MONT_PROLOGUE_FOLD = prove
 (`!B N (q:num->num) (Z:num->num) n Z0:num.
     0 < B /\
     Z 0 = Z0 /\
     B * Z 1 = Z0 + N * q 0 /\
     (!k. 0 < k /\ k < n ==> B * Z (k + 1) = Z k + N * q k)
     ==> B EXP n * Z n = N * nsum {k | k < n} (\k. B EXP k * q k) + Z0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `!k. k < n ==> B * Z (k + 1) = Z k + N * q k` ASSUME_TAC THENL
   [ REPEAT STRIP_TAC THEN
     ASM_CASES_TAC `k = 0` THENL
      [ ASM_REWRITE_TAC[ADD_CLAUSES] ;
        SUBGOAL_THEN `0 < (k:num)` ASSUME_TAC THENL
         [ ASM_ARITH_TAC ; ALL_TAC ] THEN
        FIRST_X_ASSUM (fun th -> MATCH_MP_TAC (SPEC `k:num` th)) THEN
        ASM_REWRITE_TAC[] ] ;
     MATCH_MP_TAC
       (SPECL [`B:num` ; `N:num` ; `q:num->num` ; `Z:num->num` ;
               `n:num` ; `Z0:num`] OUTER_SHIFT_FOLD) THEN
     REPEAT CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ]);;

(* --------------------------------------------------------------------------- *)
(* D14: T11.65.5 -- M5's equivalence in the kernel.                            *)
(*                                                                            *)
(* The spec-gate mutation M5 shortens the per-limb recurrence window from 16   *)
(* to 15.  A mutation test must not take the resulting `EQUIVALENT` on trust:  *)
(* the only way a real survivor can be excused.  This section proves the       *)
(* equivalence from the aggregate identity alone.                              *)
(*                                                                            *)
(* The aggregate uses the split at 15 (`M5_NSUM_SPLIT15`); `M5_EXP16` relates *)
(* `B EXP 16` to `B EXP 15 * B`; `MULT_CANCEL_NONZERO` cancels a positive      *)
(* factor.  `PARTIAL_FOLD` is the same telescoping as `RADIX_FOLD` for an       *)
(* arbitrary additive split `zp k + B * cc (k+1) = ...`; `RADIX_FOLD` cannot   *)
(* supply it because its digit is the `MOD B` residue and therefore needs      *)
(* `zp k < B`, which M5 does not have.  It is one small induction, used only   *)
(* here.                                                                       *)
(*                                                                            *)
(* `M5_EQUIVALENCE` is the kernel fact the mutation gate cites.  Everything in *)
(* it is additive: no truncated subtraction is taken, so the "subtract the     *)
(* common part" step of the paper argument never has to preserve a bound.      *)
(* --------------------------------------------------------------------------- *)

let M5_NSUM_SPLIT15 = prove
 (`!(f:num->num). nsum {i | i < 16} f = nsum {i | i < 15} f + f 15`,
  GEN_TAC THEN
  SUBST1_TAC (ARITH_RULE `16 = SUC 15`) THEN
  REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]);;

let M5_EXP16 = prove
 (`!(B:num). B EXP 16 = B EXP 15 * B`,
  GEN_TAC THEN
  SUBST1_TAC (ARITH_RULE `16 = SUC 15`) THEN
  REWRITE_TAC[EXP] THEN CONV_TAC NUM_RING);;

let MULT_CANCEL_NONZERO = prove
 (`!(a:num) (b:num) (c:num). ~(a = 0) /\ a * b = a * c ==> b = c`,
  REPEAT GEN_TAC THEN ASM_MESON_TAC[EQ_MULT_LCANCEL]);;

(* The additive-split fold over a prefix `n`.  `zp` is not required to be a    *)
(* radix digit; only the split equation is used.                              *)
let PARTIAL_FOLD = prove
 (`!B (z:num->num) (zp:num->num) (x:num->num) (cc:num->num) (y:num) n:num.
     0 < B /\ cc 0 = 0 /\
     (!i. i < n ==> zp i + B * cc (i + 1) = z i + x i * y + cc i)
     ==> nsum {i | i < n} (\i. B EXP i * zp i) + B EXP n * cc n
         = nsum {i | i < n} (\i. B EXP i * z i)
           + (nsum {i | i < n} (\i. B EXP i * x i)) * y`,
  GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN GEN_TAC THEN
  INDUCT_TAC THENL
   [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
     REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[] ;
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `zp (n:num) + B * cc (SUC n) = z n + x n * y + cc n`
       (LABEL_TAC "step") THENL
      [ MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] (SPEC `n:num`
          (ASSUME `!i:num. i < SUC n ==> zp i + B * cc (i + 1) = z i + x i * y + cc i`))) THEN
        ARITH_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
       `0 < B /\ cc 0 = 0 /\
        (!i. i < n ==> zp i + B * cc (i + 1) = z i + x i * y + cc i)`
       (LABEL_TAC "Hn") THENL
      [ REPEAT CONJ_TAC THENL
         [ FIRST_ASSUM ACCEPT_TAC ;
           FIRST_ASSUM ACCEPT_TAC ;
           REPEAT STRIP_TAC THEN
           MATCH_MP_TAC (SPEC `i:num`
             (ASSUME `!i:num. i < SUC n ==> zp i + B * cc (i + 1) = z i + x i * y + cc i`)) THEN
           ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
       `nsum {i | i < n} (\i. B EXP i * zp i) + B EXP n * cc n
        = nsum {i | i < n} (\i. B EXP i * z i)
          + (nsum {i | i < n} (\i. B EXP i * x i)) * y`
       (LABEL_TAC "ih") THENL
      [ FIRST_X_ASSUM MATCH_MP_TAC THEN USE_THEN "Hn" ACCEPT_TAC ;
        ALL_TAC ] THEN
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; BETA_THM; EXP] THEN
     SUBGOAL_THEN
       `(nsum {i | i < n} (\i. B EXP i * zp i) + B EXP n * zp n)
        + (B * B EXP n) * cc (SUC n)
        = nsum {i | i < n} (\i. B EXP i * zp i)
          + B EXP n * (zp n + B * cc (SUC n))` SUBST1_TAC THENL
      [ CONV_TAC NUM_RING ; ALL_TAC ] THEN
     USE_THEN "step" (fun th -> REWRITE_TAC[th]) THEN
     SUBGOAL_THEN
       `nsum {i | i < n} (\i. B EXP i * zp i) + B EXP n * (z n + x n * y + cc n)
        = (nsum {i | i < n} (\i. B EXP i * zp i) + B EXP n * cc n)
          + B EXP n * z n + B EXP n * (x n * y)` SUBST1_TAC THENL
      [ CONV_TAC NUM_RING ; ALL_TAC ] THEN
     USE_THEN "ih" (fun th -> REWRITE_TAC[th]) THEN
     CONV_TAC NUM_RING ]);;

(* Conclude a goal from a theorem `th` plus ring equalities at the two ends.  *)
(* The mutation proof needs this because the aggregate and its 15-limb split   *)
(* agree only up to associativity.                                            *)
let RING_VIA (th : thm) : tactic =
  let y = lhs (concl th) and w = rhs (concl th) in
  MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC y THEN CONJ_TAC THENL
   [ CONV_TAC NUM_RING ;
     MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC w THEN CONJ_TAC THENL
      [ ACCEPT_TAC th ; CONV_TAC NUM_RING ] ];;

let M5_EQUIVALENCE = prove
 (`!B (z:num->num) (zp:num->num) (x:num->num) (cc:num->num) y c:num.
     0 < B /\ cc 0 = 0 /\ cc 16 = c /\
     (!i. i < 15 ==> zp i + B * cc (i + 1) = z i + x i * y + cc i) /\
     (nsum {i | i < 16} (\i. B EXP i * zp i) + B EXP 16 * c =
      nsum {i | i < 16} (\i. B EXP i * z i)
      + (nsum {i | i < 16} (\i. B EXP i * x i)) * y)
     ==> zp 15 + B * cc 16 = z 15 + x 15 * y + cc 15`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  POP_ASSUM (LABEL_TAC "agg") THEN
  SUBGOAL_THEN `(cc:num->num) 16 = (c:num)` (LABEL_TAC "cc16") THENL
   [ FIRST_ASSUM ACCEPT_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN
    `nsum {i | i < 15} (\i. B EXP i * zp i) + B EXP 15 * cc 15
     = nsum {i | i < 15} (\i. B EXP i * z i)
       + (nsum {i | i < 15} (\i. B EXP i * x i)) * y` (LABEL_TAC "pf") THENL
   [ MATCH_MP_TAC (SPECL [`B:num`; `z:num->num`; `zp:num->num`; `x:num->num`;
                          `cc:num->num`; `y:num`; `15`] PARTIAL_FOLD) THEN
     ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `nsum {i | i < 15} (\i. B EXP i * zp i) + B EXP 15 * zp 15 + B EXP 16 * c
     = nsum {i | i < 15} (\i. B EXP i * z i) + B EXP 15 * z 15
       + (nsum {i | i < 15} (\i. B EXP i * x i) + B EXP 15 * x 15) * y`
    (LABEL_TAC "ag2") THENL
   [ USE_THEN "agg" (fun th ->
       RING_VIA (REWRITE_RULE[M5_NSUM_SPLIT15; BETA_THM] th)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `nsum {i | i < 15} (\i. B EXP i * zp i) + B EXP 15 * zp 15 + B EXP 16 * c
     = (nsum {i | i < 15} (\i. B EXP i * z i)
        + (nsum {i | i < 15} (\i. B EXP i * x i)) * y)
       + B EXP 15 * z 15 + B EXP 15 * (x 15 * y)`
    (LABEL_TAC "ag3") THENL
   [ USE_THEN "ag2" RING_VIA ; ALL_TAC ] THEN
  SUBGOAL_THEN
    `nsum {i | i < 15} (\i. B EXP i * zp i) + B EXP 15 * zp 15 + B EXP 16 * c
     = (nsum {i | i < 15} (\i. B EXP i * zp i) + B EXP 15 * cc 15)
       + B EXP 15 * z 15 + B EXP 15 * (x 15 * y)`
    (LABEL_TAC "ag4") THENL
   [ USE_THEN "ag3" (fun a3 -> USE_THEN "pf" (fun p ->
       RING_VIA (REWRITE_RULE[GSYM p] a3))) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `nsum {i | i < 15} (\i. B EXP i * zp i)
       + (B EXP 15 * zp 15 + B EXP 16 * c)
     = nsum {i | i < 15} (\i. B EXP i * zp i)
       + (B EXP 15 * cc 15 + B EXP 15 * z 15 + B EXP 15 * (x 15 * y))`
    (LABEL_TAC "ag5") THENL
   [ USE_THEN "ag4" RING_VIA ; ALL_TAC ] THEN
  SUBGOAL_THEN
    `B EXP 15 * zp 15 + B EXP 16 * c
     = B EXP 15 * cc 15 + B EXP 15 * z 15 + B EXP 15 * (x 15 * y)`
    (LABEL_TAC "ag6") THENL
   [ USE_THEN "ag5" (fun th ->
       ACCEPT_TAC (REWRITE_RULE[EQ_ADD_LCANCEL] th)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `B EXP 15 * (zp 15 + B * c)
     = B EXP 15 * (cc 15 + z 15 + x 15 * y)` (LABEL_TAC "ag7") THENL
   [ USE_THEN "ag6" (fun th -> RING_VIA (REWRITE_RULE[M5_EXP16] th)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `~(B EXP 15 = 0)` (LABEL_TAC "wp") THENL
   [ REWRITE_TAC[EXP_EQ_0] THEN
     MP_TAC (ASSUME `0 < B`) THEN ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `zp 15 + B * c = cc 15 + z 15 + x 15 * y` (LABEL_TAC "ag8") THENL
   [ MATCH_MP_TAC (SPECL
       [`B EXP 15`; `zp 15 + B * c`; `cc 15 + z 15 + x 15 * y`]
       MULT_CANCEL_NONZERO) THEN
     CONJ_TAC THENL
      [ USE_THEN "wp" ACCEPT_TAC ;
        USE_THEN "ag7" ACCEPT_TAC ] ;
     ALL_TAC ] THEN
  USE_THEN "cc16" (fun cceq -> USE_THEN "ag8" (fun a8 ->
    let pcong = CONV_RULE (REDEPTH_CONV BETA_CONV)
                  (AP_TERM `\z2:num. zp 15 + B * z2` cceq) in
    let e1 = TRANS pcong a8 in
    MATCH_MP_TAC EQ_TRANS THEN
    EXISTS_TAC `cc 15 + z 15 + x 15 * y` THEN CONJ_TAC THENL
     [ ACCEPT_TAC e1 ;
       CONV_TAC NUM_RING ])));;

(* ------------------------------------------------------------------------- *)
(* D15: T11.65.6 -- the weighted `c4` overflow prefix vanishes.                *)
(*                                                                            *)
(* The madd outer conservation carries an overflow channel `c4` (the fourth    *)
(* word of the three-word accumulator) whose weighted double sum must be zero  *)
(* at the exit:                                                               *)
(*                                                                            *)
(*   2 EXP (3*64) * nsum {r | r < p}                                          *)
(*       (2 EXP (64*r) * nsum {k | k < N r} (\k. c4 k)) = 0                   *)
(*                                                                            *)
(* `WEIGHTED_NSUM_PREFIX_ZERO` is the general kernel fact: if every `c4 k` in  *)
(* the per-pass prefix `k < N r` is zero, then the weighted double sum is      *)
(* zero.  It is stated for an arbitrary weight `w`, so the harness's weight     *)
(* `\r. 2 EXP (64*r)` is a substitution.                                      *)
(*                                                                            *)
(* `WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO` is the form the strengthened *outer*     *)
(* invariant needs: a single global prefix `t < T` that covers every pass       *)
(* (`N r <= T`) makes the whole weighted sum vanish.  This is the missing       *)
(* piece XCII.374 §4 identified (the inner invariant has only a per-pass       *)
(* prefix; there was no prefix over all passes).                              *)
(*                                                                            *)
(* `MADD_C4_SUM_ZERO` instantiates `N` and `w` to the harness's exact index     *)
(* expressions `(MIN (r+1) m) - ((r+1) - n)` and `2 EXP (64*r)`;               *)
(* `MADD_C4_OVERFLOW_ZERO` adds the outer `2 EXP (3*64)` factor.  Every proof  *)
(* is `NSUM_EQ_0` (the stamped-image zero-sum lemma) and the definition of      *)
(* `nsum`; no hypothesis survives (`hyps=0`).                                  *)
(* ------------------------------------------------------------------------- *)

let WEIGHTED_NSUM_PREFIX_ZERO = prove
 (`!(w:num->num) (c4:num->num) (N:num->num) K:num.
     (!r. r < K ==> (!k. k < N r ==> c4 k = 0))
     ==> nsum {r | r < K} (\r. w r * nsum {k | k < N r} (\k. c4 k)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC NSUM_EQ_0 THEN
  X_GEN_TAC `rr:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
  SUBGOAL_THEN
    `nsum {k:num | k < (N:num->num) (rr:num)} (\k. c4 k) = 0` SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_EQ_0 THEN
     X_GEN_TAC `kk:num` THEN REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN
     FIRST_X_ASSUM
       (fun t -> MATCH_MP_TAC (SPEC `kk:num` (UNDISCH (SPEC `rr:num` t)))) THEN
     ASM_REWRITE_TAC[] ;
     REWRITE_TAC[MULT_CLAUSES] ]);;

let WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO = prove
 (`!(w:num->num) (c4:num->num) (N:num->num) K Top:num.
     (!t. t < Top ==> c4 t = 0) /\ (!r. r < K ==> N r <= Top)
     ==> nsum {r | r < K} (\r. w r * nsum {k | k < N r} (\k. c4 k)) = 0`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC) THEN
  MATCH_MP_TAC WEIGHTED_NSUM_PREFIX_ZERO THEN
  X_GEN_TAC `rr:num` THEN DISCH_TAC THEN
  X_GEN_TAC `kk:num` THEN DISCH_TAC THEN
  SUBGOAL_THEN `(N:num->num) (rr:num) <= Top` ASSUME_TAC THENL
   [ MP_TAC (MATCH_MP
        (SPEC `rr:num` (ASSUME `!r:num. r < K ==> (N:num->num) r <= Top`))
        (ASSUME `rr:num < K`)) THEN
     DISCH_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `(kk:num) < Top` ASSUME_TAC THENL
   [ MATCH_MP_TAC LTE_TRANS THEN EXISTS_TAC `(N:num->num) (rr:num)` THEN
     ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (SPEC `kk:num` (ASSUME `!t:num. t < Top ==> c4 t = 0`)) THEN
  FIRST_ASSUM MATCH_ACCEPT_TAC);;

let MADD_C4_SUM_ZERO = prove
 (`!m n p (c4:num->num).
     (!r. r < p ==>
          (!k. k < (MIN (r + 1) m) - ((r + 1) - n) ==> c4 k = 0))
     ==> nsum {r | r < p}
           (\r. 2 EXP (64 * r) *
                nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC
    (BETA_RULE (ISPECL [`\r:num. 2 EXP (64 * r)`; `c4:num->num`;
             `\r:num. (MIN (r + 1) m) - ((r + 1) - n)`; `p:num`]
            WEIGHTED_NSUM_PREFIX_ZERO)) THEN
  ASM_REWRITE_TAC[]);;

let MADD_C4_OVERFLOW_ZERO = prove
 (`!m n p (c4:num->num).
     (!r. r < p ==>
          (!k. k < (MIN (r + 1) m) - ((r + 1) - n) ==> c4 k = 0))
     ==> 2 EXP (3 * 64) *
         nsum {r | r < p}
           (\r. 2 EXP (64 * r) *
                nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `nsum {r | r < p}
      (\r. 2 EXP (64 * r) *
           nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0`
   (fun th -> REWRITE_TAC[th]) THENL
   [ MATCH_MP_TAC MADD_C4_SUM_ZERO THEN ASM_REWRITE_TAC[] ;
     REWRITE_TAC[MULT_CLAUSES] ]);;

(* --------------------------------------------------------------------------- *)
(* D15: T11.65.12 -- the decoded entry cancellation with the entry carry        *)
(* internal (the machine-level `z0 + q*n0 = B*e`, e = carry + high).           *)
(*                                                                            *)
(* `BITVAL_DIV` reads the machine's carry flag as a quotient: for a value below *)
(* `2*B`, `bitval (B <= x) = x DIV B`.  `MONT_ENTRY_DIV` then reassembles the   *)
(* decoded prologue: `q = (z0*w) MOD B` is the `mul`, `low`/`high` are the low *)
(* and high words of `q*m0`, and the Montgomery property `(z0 + q*m0) MOD B = 0` *)
(* (the machine's `adds` producing zero) makes the entry carry `e = bitval CF + *)
(* high` internal: `z0 + q*m0 = B*e`.  Both are `hyps=0` mask `[1; 2; 3]`.     *)
(* --------------------------------------------------------------------------- *)

let BITVAL_DIV = prove
 (`!B x:num. 0 < B /\ x < 2 * B ==> bitval (B <= x) = x DIV B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `B <= x` THENL
   [ SUBGOAL_THEN `x DIV B = 1` SUBST1_TAC THENL
      [ MATCH_MP_TAC DIV_UNIQ THEN
        EXISTS_TAC `x - B:num` THEN CONJ_TAC THENL [ ASM_ARITH_TAC ; ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES];
     SUBGOAL_THEN `x DIV B = 0` SUBST1_TAC THENL
      [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `x:num` THEN ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES] ]);;

let MONT_ENTRY_DIV = prove
 (`!B z0 q m0 low high:num.
     0 < B /\ z0 < B /\ low < B /\ m0 < B /\ q < B /\
     q * m0 = low + B * high /\
     (z0 + q * m0) MOD B = 0
     ==> z0 + q * m0 = B * (bitval (B <= z0 + low) + high)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `z0 + q * m0 = (z0 + low) + B * high` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN CONV_TAC NUM_RING ; ALL_TAC ] THEN
  SUBGOAL_THEN `(z0 + low) MOD B = 0` ASSUME_TAC THENL
   [ SUBGOAL_THEN `z0 + q * m0 = (z0 + low) + B * high`
       (fun th -> ACCEPT_TAC (REWRITE_RULE[th; MOD_MULT_ADD]
                            (ASSUME `(z0 + q * m0) MOD B = 0`))) THEN
     FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `z0 + low < 2 * B` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `bitval (B <= z0 + low) = (z0 + low) DIV B` ASSUME_TAC THENL
   [ MATCH_MP_TAC BITVAL_DIV THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `z0 + low = B * ((z0 + low) DIV B)` ASSUME_TAC THENL
   [ MP_TAC (SPECL [`z0 + low:num`;`B:num`] (CONJUNCT2 DIVISION_SIMP)) THEN
     ASM_REWRITE_TAC[] THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC);;

(* --------------------------------------------------------------------------- *)
(* D16: T11.65.12 -- the decoded inner-loop body, one-limb arithmetic.         *)
(*                                                                            *)
(* One iteration of the Montgomery inner loop `0xa4..0xd0` performs, for limb  *)
(* `k`, the four decoded operations `ldr`/`mul`/`umulh`/`adds`/`adcs`/`adc`:   *)
(*                                                                            *)
(*   low  = (q*m_k) MOD B          (mul)                                      *)
(*   high = (q*m_k) DIV B          (umulh)                                    *)
(*   s1   = (z_k + c_k + h_k) MOD B,  c1 = (z_k + c_k + h_k) DIV B  (adcs)    *)
(*   h_{k+1} = high + c1            (adc)                                     *)
(*   s_k  = (s1 + low) MOD B,  c2 = (s1 + low) DIV B                (adds)    *)
(*                                                                            *)
(* where the incoming carry is `c_k + h_k` (carry flag + X10) and the outgoing *)
(* carry is `c2 + h_{k+1}`.  `MONT_BODY_STEP` is the per-limb conservation    *)
(* `s_k + B*c_{k+1} = z_k + q*m_k + c_k`; the LHS is written distributed as   *)
(* `s_k + B*c2 + B*h_{k+1}`, i.e. `s_k + B*(c2 + h_{k+1})`.  It is a pure      *)
(* arithmetic identity: from the three DIVISION decompositions of `z_k+c_k+h_k`,*)
(* `q*m_k` and `s1+low` it reconstructs the two limbs.  `hyps=0`, mask [1;2;3]. *)
(* --------------------------------------------------------------------------- *)

let MONT_BODY_STEP = prove
 (`!B zk mk q hi c s1 c1 lo hp sk c2:num.
     zk + hi + c = B * c1 + s1 /\
     q * mk = B * hp + lo /\
     s1 + lo = B * c2 + sk
     ==> sk + B * (c2 + (hp + c1)) = zk + q * mk + (hi + c)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC (ARITH_RULE
   `(zk + hi + c:num = B*c1 + s1) /\ (q*mk:num = B*hp + lo) /\
    (s1+lo = B*c2+sk)
    ==> sk + B*(c2+(hp+c1)) = zk + q*mk + (hi+c)`) THEN
  REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[]);;

Printf.printf "MONT_BODY_STEP hyps=%d stamp=[%s]\n%!"
  (List.length (hyp MONT_BODY_STEP))
  (String.concat "; " (List.map string_of_int (stamp_of MONT_BODY_STEP)));;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let conservation_theorems = [
  ("RADIX_DIVMOD", RADIX_DIVMOD);
  ("RADIX_FOLD", RADIX_FOLD);
  ("RADIX_FOLD_BOUNDED", RADIX_FOLD_BOUNDED);
  ("WEIGHTED_RECURRENCE_STEP", WEIGHTED_RECURRENCE_STEP);
  ("WEIGHTED_RECURRENCE", WEIGHTED_RECURRENCE);
  ("SUB_FROM_ADD", SUB_FROM_ADD);
  ("WEIGHTED_RECURRENCE_SUB", WEIGHTED_RECURRENCE_SUB);
  ("NSUM_FACTOR", NSUM_FACTOR);
  ("NSUM_LMUL_WEIGHTED", NSUM_LMUL_WEIGHTED);
  ("MONT_FOLD_DISTRIBUTED", MONT_FOLD_DISTRIBUTED);
  ("MONT_FOLD_FACTOR", MONT_FOLD_FACTOR);
  ("MONT_OUTER_LINEAR", MONT_OUTER_LINEAR);
  ("OUTER_SHIFT_FOLD", OUTER_SHIFT_FOLD);
  ("MONT_INVERSE_PRECONDITION", MONT_INVERSE_PRECONDITION);
  ("MONT_ENTRY_CARRY", MONT_ENTRY_CARRY);
  ("BITVAL_DIV", BITVAL_DIV);
  ("MONT_ENTRY_DIV", MONT_ENTRY_DIV);
  ("MONT_BODY_STEP", MONT_BODY_STEP);
  ("MONT_PROLOGUE_FOLD", MONT_PROLOGUE_FOLD);
  ("M5_NSUM_SPLIT15", M5_NSUM_SPLIT15);
  ("M5_EXP16", M5_EXP16);
  ("MULT_CANCEL_NONZERO", MULT_CANCEL_NONZERO);
  ("PARTIAL_FOLD", PARTIAL_FOLD);
  ("M5_EQUIVALENCE", M5_EQUIVALENCE);
  ("WEIGHTED_NSUM_PREFIX_ZERO", WEIGHTED_NSUM_PREFIX_ZERO);
  ("WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO", WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO);
  ("MADD_C4_SUM_ZERO", MADD_C4_SUM_ZERO);
  ("MADD_C4_OVERFLOW_ZERO", MADD_C4_OVERFLOW_ZERO);
  ("ADD_CONSERVATION", ADD_CONSERVATION);
  ("MULADD_CONSERVATION", MULADD_CONSERVATION);
  ("MULADD_FOLD_N", MULADD_FOLD_N);
  ("MONT_CONSERVATION", MONT_CONSERVATION);
  ("MONT_FOLD_N", MONT_FOLD_N);
];;

let weighted_theorems = [
  ("WEIGHTED_RECURRENCE", WEIGHTED_RECURRENCE);
  ("WEIGHTED_RECURRENCE_SUB", WEIGHTED_RECURRENCE_SUB);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  conservation_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) conservation_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) conservation_theorems
      then Printf.printf "===CONSERVATION_FOLD_OK===\n%!"
      else failwith "CONSERVATION: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "CONSERVATION: a theorem retained hypotheses";;

(* T11.60.5.5: the standalone weighted recurrence, flagged separately.        *)
if List.for_all (fun (_, th) -> hyp th = [] && standard_mask th) weighted_theorems
then Printf.printf "===WEIGHTED_RECURRENCE_OK===\n%!"
else failwith "WEIGHTED_RECURRENCE: hypotheses retained or a nonstandard axiom";;

(* ------------------------------------------------------------------------- *)
(* T11.62.1: the Go generic per-limb range bound.                              *)
(*                                                                            *)
(* The range engine derives `z + x*y + c <= B*(y+1)-1` from the decoded limb   *)
(* widths and the incoming-carry premise `c <= y`; this is the kernel         *)
(* certificate the engine cites (no target constant, no routine name).  The   *)
(* carry bound `(... ) DIV B <= y` is the same statement after one division.  *)
(* ------------------------------------------------------------------------- *)

let GO_CARRY_IDENTITY = prove
 (`!(B:num) y. 0 < B ==> (B - 1) + (B - 1) * y + y = B * (y + 1) - 1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_CLAUSES] THEN
  SUBGOAL_THEN `(B - 1) * y + y = (B - 1) * y + 1 * y` SUBST1_TAC THENL
   [ REWRITE_TAC[MULT_CLAUSES] ; ALL_TAC ] THEN
  REWRITE_TAC[GSYM RIGHT_ADD_DISTRIB] THEN
  SUBGOAL_THEN `(B - 1) + 1 = B` SUBST1_TAC THENL
   [ ASM_ARITH_TAC ; ASM_ARITH_TAC ]);;

let GO_CARRY_STEP1 = prove
 (`!B x y:num. 0 < B /\ x < B /\ y < B ==> x * y <= (B - 1) * y`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `x <= B - 1` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `y <= B - 1` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[LE_REFL]);;

let GO_CARRY_STEP2 = prove
 (`!B x y z c:num.
      x * y <= (B - 1) * y /\ z <= B - 1 /\ c <= y
      ==> z + x * y + c <= (B - 1) + (B - 1) * y + y`,
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC);;

let GO_GENERIC_LIMB_BOUND = prove
 (`!B x y z c:num.
      0 < B /\ x < B /\ y < B /\ z < B /\ c <= y
      ==> z + x * y + c <= B * (y + 1) - 1`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `x * y <= (B - 1) * y` ASSUME_TAC THENL
   [ ASM_MESON_TAC[GO_CARRY_STEP1] ; ALL_TAC ] THEN
  SUBGOAL_THEN `z <= B - 1` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `z + x * y + c <= (B - 1) + (B - 1) * y + y` ASSUME_TAC THENL
   [ ASM_MESON_TAC[GO_CARRY_STEP2] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(B - 1) + (B - 1) * y + y = B * (y + 1) - 1` ASSUME_TAC THENL
   [ ASM_MESON_TAC[GO_CARRY_IDENTITY] ; ASM_MESON_TAC[] ]);;

let GO_GENERIC_CARRY_BOUND = prove
 (`!B x y z c:num.
      0 < B /\ x < B /\ y < B /\ z < B /\ c <= y
      ==> (z + x * y + c) DIV B <= y`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `0 < B * (y + 1)` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_MULT] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `B * ((z + x * y + c) DIV B) <= z + x * y + c` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (SPECL [`z + x * y + c:num`; `B:num`] DIV_MUL_LE) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `z + x * y + c < B * (y + 1)` ASSUME_TAC THENL
   [ SUBGOAL_THEN `z + x * y + c <= B * (y + 1) - 1` ASSUME_TAC THENL
      [ ASM_MESON_TAC[GO_GENERIC_LIMB_BOUND] ; ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `B * ((z + x * y + c) DIV B) < B * (y + 1)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[LET_TRANS] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(z + x * y + c) DIV B < y + 1` ASSUME_TAC THENL
   [ POP_ASSUM (fun th -> MP_TAC th) THEN REWRITE_TAC[LT_MULT_LCANCEL] THEN
     STRIP_TAC THEN ASM_ARITH_TAC ;
     ASM_ARITH_TAC ]);;

let go_generic_theorems = [
  ("GO_GENERIC_LIMB_BOUND", GO_GENERIC_LIMB_BOUND);
  ("GO_GENERIC_CARRY_BOUND", GO_GENERIC_CARRY_BOUND);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  go_generic_theorems;;

if List.for_all (fun (_, th) -> hyp th = [] && standard_mask th) go_generic_theorems
then Printf.printf "===GO_GENERIC_RANGE_OK===\n%!"
else failwith "GO_GENERIC_RANGE: hypotheses retained or a nonstandard axiom";;

(* T11.62.1: the two corollaries the range engine cites separately: the same *)
(* bound read as `B^2 - 1`, and the carry as strictly below the base.        *)

let GO_GENERIC_TWO_LIMB_BOUND = prove
 (`!B x y z c:num.
      0 < B /\ x < B /\ y < B /\ z < B /\ c <= y
      ==> z + x * y + c <= B * B - 1`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `z + x * y + c <= B * (y + 1) - 1` ASSUME_TAC THENL
   [ ASM_MESON_TAC[GO_GENERIC_LIMB_BOUND] ; ALL_TAC ] THEN
  SUBGOAL_THEN `y + 1 <= B` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `B * (y + 1) <= B * B` ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[LE_REFL] ; ALL_TAC ] THEN
  SUBGOAL_THEN `B * (y + 1) - 1 <= B * B - 1` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ASM_ARITH_TAC ]);;

let GO_GENERIC_CARRY_BELOW_B = prove
 (`!B x y z c:num.
      0 < B /\ x < B /\ y < B /\ z < B /\ c <= y
      ==> (z + x * y + c) DIV B < B`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `(z + x * y + c) DIV B <= y` ASSUME_TAC THENL
   [ ASM_MESON_TAC[GO_GENERIC_CARRY_BOUND] ; ASM_ARITH_TAC ]);;

let go_generic_corollaries = [
  ("GO_GENERIC_TWO_LIMB_BOUND", GO_GENERIC_TWO_LIMB_BOUND);
  ("GO_GENERIC_CARRY_BELOW_B", GO_GENERIC_CARRY_BELOW_B);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  go_generic_corollaries;;

if List.for_all (fun (_, th) -> hyp th = [] && standard_mask th) go_generic_corollaries
then Printf.printf "===GO_GENERIC_COROLLARIES_OK===\n%!"
else failwith "GO_GENERIC_COROLLARIES: hypotheses retained or a nonstandard axiom";;
