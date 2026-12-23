(* ========================================================================= *)
(* mont_width_lemmas.ml -- ten width-parametric Montgomery helper lemmas.    *)
(*                                                                           *)
(* Companion kernel check for src/tools/width_parametric.rs (T11.118.13).    *)
(* Each Rust generic family is stated once over its formal width (or list    *)
(* length) and proved here once in HOL Light, instead of re-proving the      *)
(* family separately at each concrete width (cf. mont_help_widths.ml).       *)
(*                                                                           *)
(* This file is separate from tools/bridge*.ml and tool/mont_help*.ml; it    *)
(* does not edit or replace any bridge work-in-progress and does not change  *)
(* the trusted base (only `prove`/`define`, no new axioms).                 *)
(*                                                                           *)
(* It is compiled as module `Mont_width_lemmas` against the approved         *)
(* `X25_prelude_arm` + `X25_defs` modules (for `int64`, `val` and             *)
(* `bignum_of_wordlist`) and linked with the stamped `hol_lib.cmxa`; see     *)
(* research/dev-corpus/mont/run_mont_width_lemmas_check.sh.                  *)
(*                                                                           *)
(* PROVENANCE (decision 0038): the ten width-parametric statements below  *)
(* are HAND-SUPPLIED statements, written by hand from the committed       *)
(* per-width Montgomery helpers and the Rust generic schemas.  The HOL    *)
(* proofs in this file are new, but the statements themselves were NOT    *)
(* engine-discovered.  All ten carry hand-supplied provenance under       *)
(* decision 0038 (section 6) and are labelled as such by the check driver.*)
(*                                                                           *)
(* The ten bindings (all hand-supplied statements, decision 0038):        *)
(*   WEIGHTED_WORDLIST_WIDTH               (weighted_wordlist, general B)  *)
(*   SUM_WORD_LT_R_WIDTH                   (sum_word_lt_r)                   *)
(*   SELECT_SUM_WIDTH                      (select_sum)                      *)
(*   TELESCOPE_ADD_WIDTH                   (telescope_add)                   *)
(*   TELESCOPE_PROD_WIDTH                  (telescope_prod)                  *)
(*   EQ_TO_MONT_WIDTH                      (eq_to_mont)                      *)
(*   T_LT_2P_WIDTH                         (t_lt_2p)                         *)
(*   TV_REASSOC_WIDTH                      (tv_reassoc)                      *)
(*   TELESCOPE_ADD_COMPOSITION_WIDTH       (telescope_add_composition)       *)
(*   TELESCOPE_PROD_COMPOSITION_WIDTH      (telescope_prod_composition)      *)
(*                                                                           *)
(* Tidy additions (not among the ten hand-supplied statements):            *)
(*   WEIGHTED_WORDLIST_64_SPECIALIZATION   (base 2^64 matches prelude)      *)
(*   WEIGHTED_WORDLIST_32_HALVES           (word_subword 32-bit halves)     *)
(*   TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6 (B^2 + B^4 -> B^6 real instance) *)
(*   TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT (B^2 shift real instance)  *)
(*   TELESCOPE_ADD_REAL_2_4_6              (width-2 + width-4 -> width-6)   *)
(* ========================================================================= *)

open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;

(* ------------------------------------------------------------------------- *)
(* Shared list helpers.                                                      *)
(* ------------------------------------------------------------------------- *)

let LT_IMP_SUC_LE = prove(
 `!(n:num) m:num. n < m ==> SUC n <= m`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

let LT_SUC_IMP = prove(
 `!(m:num) n:num. m < n ==> m < SUC n`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

let MEM_CONS_SELF = prove(
 `!(h:int64) t:int64 list. MEM h (CONS h t)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[MEM] THEN DISJ1_TAC THEN
  ACCEPT_TAC (REFL `h:int64`));;

let MEM_CONS_TAIL = prove(
 `!(h:int64) (x:int64) t:int64 list. MEM x t ==> MEM x (CONS h t)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[MEM] THEN
  DISCH_TAC THEN ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* 1. weighted_wordlist                                                     *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new, not engine-discovered)*)
(*                                                                           *)
(* Rust generic statement (corrected general-base form):                    *)
(*   forall B xs. weighted_sum(B, xs) = bignum_of_wordlist_at(B, xs)         *)
(*                                                                           *)
(* Exact applicability / mismatch note (review tidy 2026-12-23):            *)
(* The prelude's `bignum_of_wordlist` is DEFINITIONALLY base 2^64:          *)
(*   bignum_of_wordlist (CONS h t) = val h + 2 EXP 64 * bignum_of_wordlist t *)
(* so the literal equality `weighted_sum B xs = bignum_of_wordlist xs` is    *)
(* false for B ~= 2 EXP 64 (e.g. xs = [word 1] with B = 2 gives 2 vs 2^64).  *)
(* The general-base statement therefore uses `bignum_of_wordlist_at B`,     *)
(* which coincides with `bignum_of_wordlist` exactly at B = 2 EXP 64        *)
(* (WEIGHTED_WORDLIST_64_SPECIALIZATION).                                  *)
(* 32-bit halves: int64 words are decomposed by `word_subword` (pos,len);    *)
(* the low/high 32-bit halves have values < 2^32 and satisfy the same fold *)
(* with base B = 2 EXP 32 (WEIGHTED_WORDLIST_32_HALVES below).              *)
(* ------------------------------------------------------------------------- *)

let weighted_sum = define
 `(weighted_sum (B:num) ([]:int64 list) = 0) /\
  (!B (h:int64) (t:int64 list).
     weighted_sum B (CONS h t) = val h + B * weighted_sum B t)`;;

let bignum_of_wordlist_at = define
 `(bignum_of_wordlist_at (B:num) ([]:int64 list) = 0) /\
  (!B (h:int64) (t:int64 list).
     bignum_of_wordlist_at B (CONS h t) =
       val h + B * bignum_of_wordlist_at B t)`;;

print_string "L_WEIGHTED_WORDLIST_WIDTH\n"; flush stdout;;
let WEIGHTED_WORDLIST_WIDTH = prove(
 `!B:num (ws:int64 list).
     weighted_sum B ws = bignum_of_wordlist_at B ws`,
  GEN_TAC THEN LIST_INDUCT_TAC THEN
  ASM_REWRITE_TAC[weighted_sum; bignum_of_wordlist_at]);;

let BIGNUM_OF_WORDLIST_AT_64 = prove(
 `!ws:int64 list.
     bignum_of_wordlist_at (2 EXP 64) ws = bignum_of_wordlist ws`,
  LIST_INDUCT_TAC THEN
  ASM_REWRITE_TAC[bignum_of_wordlist_at; bignum_of_wordlist]);;

print_string "L_WEIGHTED_WORDLIST_64_SPECIALIZATION\n"; flush stdout;;
let WEIGHTED_WORDLIST_64_SPECIALIZATION = prove(
 `!ws:int64 list.
     weighted_sum (2 EXP 64) ws = bignum_of_wordlist ws`,
  GEN_TAC THEN
  REWRITE_TAC[GSYM BIGNUM_OF_WORDLIST_AT_64] THEN
  ACCEPT_TAC (SPEC `ws:int64 list` (SPEC `2 EXP 64` WEIGHTED_WORDLIST_WIDTH)));;

let EXP_32_NE_0 = prove(
 `~(2 EXP 32 = 0)`,
  REWRITE_TAC[EXP_EQ_0; ARITH_RULE `~(2 = 0)`]);;

print_string "L_WEIGHTED_WORDLIST_32_HALVES\n"; flush stdout;;
let WEIGHTED_WORDLIST_32_HALVES = prove(
 `!w:int64.
     weighted_sum (2 EXP 32)
       [word_subword w (0,32):int64; word_subword w (32,32):int64] = val w`,
  GEN_TAC THEN
  REWRITE_TAC[weighted_sum] THEN
  REWRITE_TAC[VAL_WORD_SUBWORD; DIMINDEX_64;
              ARITH_RULE `MIN 32 64 = 32`] THEN
  REWRITE_TAC[EXP; DIV_1; MULT_CLAUSES; ADD_CLAUSES] THEN
  SUBGOAL_THEN `val (w:int64) DIV 2 EXP 32 < 2 EXP 32` ASSUME_TAC THENL
   [ REWRITE_TAC[MP (SPECL [`2 EXP 32`; `val (w:int64)`; `2 EXP 32`]
        RDIV_LT_EQ) EXP_32_NE_0] THEN
     REWRITE_TAC[GSYM EXP_ADD; ARITH_RULE `32 + 32 = 64`] THEN
     ACCEPT_TAC (ISPEC `w:int64` VAL_BOUND_64);
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `(val (w:int64) DIV 2 EXP 32) MOD 2 EXP 32 =
     val (w:int64) DIV 2 EXP 32` ASSUME_TAC THENL
   [ MATCH_MP_TAC MOD_LT THEN POP_ASSUM ACCEPT_TAC; ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  ONCE_REWRITE_TAC[ADD_SYM] THEN
  ONCE_REWRITE_TAC[MULT_SYM] THEN
  ACCEPT_TAC (SPECL [`val (w:int64)`; `2 EXP 32`]
    (CONJUNCT1 DIVISION_SIMP)));;

(* ------------------------------------------------------------------------- *)
(* 2. sum_word_lt_r                                                         *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall B xs. 1 < B /\ (!t <- xs. t < B)                                 *)
(*                ==> weighted_sum(B, xs) < B^length(xs)                     *)
(* Parametric in the list length; the bound is the width-dependent B^n,      *)
(* the per-width statements (SUM_WORD_LT_R_N5 .. N9) being instances.        *)
(* ------------------------------------------------------------------------- *)

let WEIGHTED_STEP_BOUND = prove(
 `!(B:num) (a:num) (s:num) (n:num).
     1 < B /\ a < B /\ s < B EXP n
     ==> a + B * s < B EXP (SUC n)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[EXP] THEN
  SUBGOAL_THEN `SUC s <= B EXP n` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (MP (SPECL [`s:num`; `B EXP n`] LT_IMP_SUC_LE)
       (ASSUME `s:num < B EXP n`)); ALL_TAC ] THEN
  SUBGOAL_THEN `B * SUC s <= B * B EXP n` ASSUME_TAC THENL
   [ REWRITE_TAC[LE_MULT_LCANCEL] THEN DISJ2_TAC THEN
     FIRST_ASSUM ACCEPT_TAC; ALL_TAC ] THEN
  SUBGOAL_THEN `a + B * s < B * SUC s` ASSUME_TAC THENL
   [ REWRITE_TAC[MULT_SUC] THEN
     UNDISCH_TAC `a:num < B` THEN ARITH_TAC; ALL_TAC ] THEN
  ASM_ARITH_TAC);;

print_string "L_SUM_WORD_LT_R_WIDTH\n"; flush stdout;;
let SUM_WORD_LT_R_WIDTH = prove(
 `!B:num ws:int64 list.
     1 < B /\ (!w. MEM w ws ==> val w < B)
     ==> weighted_sum B ws < B EXP LENGTH ws`,
  GEN_TAC THEN LIST_INDUCT_TAC THENL
   [ REWRITE_TAC[weighted_sum; LENGTH; EXP] THEN DISCH_TAC THEN ARITH_TAC;
     REWRITE_TAC[weighted_sum; LENGTH; EXP] THEN
     POP_ASSUM (fun ih -> DISCH_THEN (fun h ->
       let hB = CONJUNCT1 h in
       let hmem = CONJUNCT2 h in
       let hh = MP (SPEC `h:int64` hmem)
                  (SPECL [`h:int64`; `t:int64 list`] MEM_CONS_SELF) in
       let hmem_t =
         let hstep1 = MP (SPECL [`h:int64`; `w:int64`; `t:int64 list`] MEM_CONS_TAIL)
                        (ASSUME `MEM (w:int64) (t:int64 list)`) in
         let hstep2 = MP (SPEC `w:int64` hmem) hstep1 in
         GEN `w:int64` (DISCH `MEM (w:int64) (t:int64 list)` hstep2) in
       let ih_bound = MP ih (CONJ hB hmem_t) in
       let bound = MP
         (SPECL [`B:num`; `val (h:int64)`;
                 `weighted_sum (B:num) (t:int64 list)`;
                 `LENGTH (t:int64 list)`] WEIGHTED_STEP_BOUND)
         (CONJ hB (CONJ hh ih_bound)) in
       ACCEPT_TAC (REWRITE_RULE[EXP] bound))) ]);;

(* ------------------------------------------------------------------------- *)
(* 3. select_sum                                                            *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall B xs. (!i < n. selected(i) = branch(i))                          *)
(*                ==> weighted_selected_sum = weighted_branch_sum           *)
(* The limb-wise premise makes the two width-indexed weighted sums equal.    *)
(* ------------------------------------------------------------------------- *)

let SELECT_SUM_STEP_RING = prove(
 `!(Sv:num) (Sb:num) (p:num) (x:num) (y:num).
     Sv = Sb /\ x = y ==> Sv + p * x = Sb + p * y`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(Sv:num) = Sb /\ x = y ==> Sv + p * x = Sb + p * y`));;

print_string "L_SELECT_SUM_WIDTH\n"; flush stdout;;
let SELECT_SUM_WIDTH = prove(
 `!B:num (sel:num->num) (branch:num->num) n:num.
     (!i. i < n ==> sel i = branch i)
     ==> nsum {i | i < n} (\i. (B EXP i) * sel i)
       = nsum {i | i < n} (\i. (B EXP i) * branch i)`,
  MAP_EVERY X_GEN_TAC [`B:num`;
    `sel:num->num`; `branch:num->num`] THEN
  INDUCT_TAC THENL
   [ SIMP_TAC[NSUM_CLAUSES_NUMSEG_LT];
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; BETA_THM] THEN
     POP_ASSUM (fun ih -> DISCH_THEN (fun h ->
       let hpre = GEN `i:num` (DISCH `i < (n:num)`
         (MP (SPEC `i:num` h)
             (MP (SPECL [`i:num`; `n:num`] LT_SUC_IMP)
                 (ASSUME `i < (n:num)`)))) in
       let hn = MP (SPEC `n:num` h)
         (SPECL [`n:num`] (ARITH_RULE `!k:num. k < SUC k`)) in
       let ih' = MP ih hpre in
       let step = MP (SPECL
         [`nsum {i | i < (n:num)} (\i. (B:num) EXP i * (sel:num->num) i)`;
          `nsum {i | i < (n:num)} (\i. (B:num) EXP i * (branch:num->num) i)`;
          `(B:num) EXP (n:num)`;
          `(sel:num->num) (n:num)`; `(branch:num->num) (n:num)`]
         SELECT_SUM_STEP_RING)
         (CONJ ih' hn) in
       ACCEPT_TAC step)) ]);;

(* ------------------------------------------------------------------------- *)
(* 4. telescope_add                                                         *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall B v u c n.                                                       *)
(*     (!i < n. v(i) + B*c(i+1) = u(i) + c(i))                               *)
(*     ==> sum_{i<n} B^i*v(i) + B^n*c(n) = sum_{i<n} B^i*u(i) + c(0)         *)
(* Width-parametric induction on n, matching DEV_WC_TEL_N_R (real version    *)
(* in mont_telescopes.ml) on the natural-number carrier of the per-width    *)
(* MONT_TEL_ADD statements.                                                  *)
(* ------------------------------------------------------------------------- *)

let TELESCOPE_ADD_STEP_RING = prove(
 `!(Sv:num) (Su:num) (Bn:num) (B:num) (vn:num) (un:num)
   (cn:num) (cn1:num) (c0:num).
     Sv + Bn * cn = Su + c0 /\ vn + B * cn1 = un + cn
     ==> (Sv + Bn * vn) + (B * Bn) * cn1 = (Su + Bn * un) + c0`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(Sv:num) + Bn * cn = Su + c0 /\ vn + B * cn1 = un + cn
    ==> (Sv + Bn * vn) + (B * Bn) * cn1 = (Su + Bn * un) + c0`));;

print_string "L_TELESCOPE_ADD_WIDTH\n"; flush stdout;;
let TELESCOPE_ADD_WIDTH = prove(
 `!B:num (v:num->num) (u:num->num) (c:num->num) n:num.
     (!i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> nsum {i | i < n} (\i. (B EXP i) * v i) + (B EXP n) * c n
       = nsum {i | i < n} (\i. (B EXP i) * u i) + c 0`,
  MAP_EVERY X_GEN_TAC [`B:num`; `v:num->num`; `u:num->num`; `c:num->num`] THEN
  INDUCT_TAC THENL
   [ DISCH_TAC THEN REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES;
                 ADD_CLAUSES];
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; BETA_THM] THEN
     REWRITE_TAC[ADD1] THEN
     POP_ASSUM (fun ih -> DISCH_THEN (fun h ->
       let hpre = GEN `i:num` (DISCH `i < (n:num)`
         (MP (SPEC `i:num` h)
             (REWRITE_RULE[ADD1]
               (MP (SPECL [`i:num`; `n:num`] LT_SUC_IMP)
                   (ASSUME `i < (n:num)`))))) in
       let hn = MP (SPEC `n:num` h)
         (SPECL [`n:num`] (ARITH_RULE `!k:num. k < k + 1`)) in
       let ih' = MP ih hpre in
       let step = MP (SPECL
         [`nsum {i | i < (n:num)} (\i. (B:num) EXP i * (v:num->num) i)`;
          `nsum {i | i < (n:num)} (\i. (B:num) EXP i * (u:num->num) i)`;
          `(B:num) EXP (n:num)`; `(B:num)`;
          `(v:num->num) (n:num)`; `(u:num->num) (n:num)`;
          `(c:num->num) (n:num)`; `(c:num->num) (n + 1:num)`;
          `(c:num->num) (0:num)`] TELESCOPE_ADD_STEP_RING)
         (CONJ ih' hn) in
       ACCEPT_TAC step)) ]);;

(* ------------------------------------------------------------------------- *)
(* 5. telescope_prod                                                        *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall B h l q c n.                                                     *)
(*     (!i < n. B*h(i) + l(i) = c*q(i))                                      *)
(*     ==> B*sum_{i<n} B^i*h(i) + sum_{i<n} B^i*l(i)                         *)
(*         = c*sum_{i<n} B^i*q(i)                                           *)
(* ------------------------------------------------------------------------- *)

let TELESCOPE_PROD_STEP_RING = prove(
 `!(Sh:num) (Sl:num) (Sq:num) (Bn:num) (B:num) (c:num)
   (hn:num) (ln:num) (qn:num).
     B * Sh + Sl = c * Sq /\ B * hn + ln = c * qn
     ==> B * (Sh + Bn * hn) + (Sl + Bn * ln) = c * (Sq + Bn * qn)`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `B * (Sh:num) + Sl = c * Sq /\ B * hn + ln = c * qn
    ==> B * (Sh + Bn * hn) + (Sl + Bn * ln) = c * (Sq + Bn * qn)`));;

print_string "L_TELESCOPE_PROD_WIDTH\n"; flush stdout;;
let TELESCOPE_PROD_WIDTH = prove(
 `!B:num c:num (h:num->num) (l:num->num) (q:num->num) n:num.
     (!i. i < n ==> B * h i + l i = c * q i)
     ==> B * nsum {i | i < n} (\i. (B EXP i) * h i)
         + nsum {i | i < n} (\i. (B EXP i) * l i)
       = c * nsum {i | i < n} (\i. (B EXP i) * q i)`,
  MAP_EVERY X_GEN_TAC [`B:num`; `c:num`; `h:num->num`; `l:num->num`; `q:num->num`] THEN
  INDUCT_TAC THENL
   [ DISCH_TAC THEN REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; MULT_CLAUSES; ADD_CLAUSES];
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; BETA_THM] THEN
     POP_ASSUM (fun ih -> DISCH_THEN (fun h ->
       let hpre = GEN `i:num` (DISCH `i < n`
         (MP (SPEC `i:num` h)
             (MP (SPECL [`i:num`; `n:num`] LT_SUC_IMP)
                 (ASSUME `i < n`)))) in
       let hn = MP (SPEC `n:num` h)
         (SPECL [`n:num`] (ARITH_RULE `!k:num. k < SUC k`)) in
       let ih' = MP ih hpre in
       let step = MP (SPECL
         [`nsum {i | i < (n:num)} (\i. (B:num) EXP i * (h:num->num) i)`;
          `nsum {i | i < (n:num)} (\i. (B:num) EXP i * (l:num->num) i)`;
          `nsum {i | i < (n:num)} (\i. (B:num) EXP i * (q:num->num) i)`;
          `(B:num) EXP (n:num)`; `(B:num)`; `(c:num)`;
          `(h:num->num) (n:num)`; `(l:num->num) (n:num)`;
          `(q:num->num) (n:num)`] TELESCOPE_PROD_STEP_RING)
         (CONJ ih' hn) in
       ACCEPT_TAC step)) ]);;

(* ------------------------------------------------------------------------- *)
(* 6. eq_to_mont                                                            *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement (exact integer arithmetic, total subtraction):     *)
(*   forall R C P B AB Q Tv H L.                                             *)
(*     P = R - C ==> AB + R*Q = R*Tv + B*H + L ==> B*H + L = C*Q             *)
(*     ==> AB + P*Q = R*Tv                                                  *)
(* ------------------------------------------------------------------------- *)

print_string "L_EQ_TO_MONT_WIDTH\n"; flush stdout;;
let EQ_TO_MONT_WIDTH = prove(
 `!R C P B AB Q Tv H L:int.
     P = R - C /\
     AB + R * Q = R * Tv + B * H + L /\
     B * H + L = C * Q
     ==> AB + P * Q = R * Tv`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (INT_RING
   `(P:int) = R - C /\
    AB + R * Q = R * Tv + B * H + L /\
    B * H + L = C * Q
    ==> AB + P * Q = R * Tv`));;

(* ------------------------------------------------------------------------- *)
(* 7. t_lt_2p                                                               *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall R P Q AB Tv.                                                     *)
(*     0 < R ==> 0 < P ==> Q < R ==> AB <= R*P                               *)
(*     ==> AB + P*Q = R*Tv ==> Tv < 2*P                                      *)
(* Proof reused from the committed width-generic mont_t_lt_2p_gen           *)
(* (mont_help_extra.ml), restated here as one of the ten width lemmas.       *)
(* ------------------------------------------------------------------------- *)

print_string "L_T_LT_2P_WIDTH\n"; flush stdout;;
let T_LT_2P_WIDTH = prove(
 `!R P Q AB Tv:num.
     0 < R /\ 0 < P /\ Q < R /\ AB <= R * P /\ AB + P * Q = R * Tv
     ==> Tv < 2 * P`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  (SUBGOAL_THEN `P * Q < P * R` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_MULT_LCANCEL] THEN
     SUBGOAL_THEN `~(P = 0)` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_SIMP_TAC[];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `P * Q < R * P` ASSUME_TAC THENL
   [ SUBST1_TAC (SPECL [`R:num`;`P:num`] MULT_SYM) THEN ASM_SIMP_TAC[];
     ALL_TAC]) THEN
  (SUBGOAL_THEN `AB + P * Q < R * P + R * P` ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_ADD2 THEN CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC;
     ALL_TAC]) THEN
  (SUBGOAL_THEN `R * P + R * P = R * (2 * P)` ASSUME_TAC THENL
   [ SIMP_TAC[MULT_2; LEFT_ADD_DISTRIB]; ALL_TAC]) THEN
  (SUBGOAL_THEN `R * Tv < R * (2 * P)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC; ALL_TAC]) THEN
  UNDISCH_TAC `R * Tv < R * (2 * P)` THEN
  REWRITE_TAC[LT_MULT_LCANCEL] THEN
  STRIP_TAC THEN ASM_SIMP_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* 8. tv_reassoc                                                            *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall xs b. right_nested_sum(xs, b) = left_sum(xs) + b                 *)
(* ------------------------------------------------------------------------- *)

let right_nested_sum = define
 `(right_nested_sum ([]:num list) (b:num) = b) /\
  (!(h:num) t b. right_nested_sum (CONS h t) b = h + right_nested_sum t b)`;;

let left_sum = define
 `(left_sum ([]:num list) = 0) /\
  (!(h:num) t. left_sum (CONS h t) = h + left_sum t)`;;

print_string "L_TV_REASSOC_WIDTH\n"; flush stdout;;
let TV_REASSOC_WIDTH = prove(
 `!xs:num list (b:num). right_nested_sum xs b = left_sum xs + b`,
  LIST_INDUCT_TAC THENL
   [ GEN_TAC THEN REWRITE_TAC[right_nested_sum; left_sum] THEN ARITH_TAC;
     POP_ASSUM (fun ih -> GEN_TAC THEN
       REWRITE_TAC[right_nested_sum; left_sum] THEN
       SUBGOAL_THEN `right_nested_sum (t:num list) (b:num) = left_sum (t:num list) + b` ASSUME_TAC THENL
        [ ACCEPT_TAC (SPEC `b:num` ih); ALL_TAC ] THEN
       ASM_REWRITE_TAC[] THEN ARITH_TAC) ]);;

(* ------------------------------------------------------------------------- *)
(* Tidy helpers for real composition cases (2 + 4 -> 6).                    *)
(* ------------------------------------------------------------------------- *)

let EXP_6_EQ_2_4 = prove(
 `!B:num. B EXP 6 = (B EXP 2) * (B EXP 4)`,
  GEN_TAC THEN REWRITE_TAC[ARITH_RULE `6 = 2 + 4`; EXP_ADD]);;

print_string "L_NSUM_LT_SPLIT\n"; flush stdout;;
let NSUM_LT_SPLIT = prove(
 `!f:num->num m:num n:num.
     nsum {i | i < m + n} f =
     nsum {i | i < m} f + nsum {j | j < n} (\j. f (j + m))`,
  GEN_TAC THEN GEN_TAC THEN INDUCT_TAC THENL
   [ REWRITE_TAC[ADD_CLAUSES; NSUM_CLAUSES_NUMSEG_LT];
     REWRITE_TAC[ADD_CLAUSES; NSUM_CLAUSES_NUMSEG_LT; BETA_THM] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `((m:num) + n) = n + m` ASSUME_TAC THENL
      [ ACCEPT_TAC (SPECL [`m:num`; `n:num`] ADD_SYM); ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REWRITE_TAC[ADD_ASSOC; REFL_CLAUSE] ]);;

print_string "L_NSUM_SPLIT_2_4\n"; flush stdout;;
let NSUM_SPLIT_2_4 = prove(
 `!B:num (g:num->num).
     nsum {i | i < 6} (\i. B EXP i * g i) =
     nsum {i | i < 2} (\i. B EXP i * g i)
     + (B EXP 2) * nsum {j | j < 4} (\j. B EXP j * g (j + 2))`,
  REPEAT GEN_TAC THEN
  MP_TAC (SPECL [`\i:num. (B:num) EXP i * (g:num->num) i`;
                 `2`; `4`] NSUM_LT_SPLIT) THEN
  REWRITE_TAC[ARITH_RULE `2 + 4 = 6`] THEN
  DISCH_THEN (fun h -> REWRITE_TAC[h]) THEN
  REWRITE_TAC[EQ_ADD_LCANCEL] THEN
  GEN_REWRITE_TAC (RAND_CONV o ONCE_DEPTH_CONV) [GSYM NSUM_LMUL] THEN
  MATCH_MP_TAC NSUM_EQ THEN
  X_GEN_TAC `j:num` THEN DISCH_TAC THEN
  BETA_TAC THEN REWRITE_TAC[EXP_ADD] THEN
  MATCH_ACCEPT_TAC (AC MULT_AC
    `((B:num) EXP j * (B:num) EXP 2) * (g:num->num) (j + 2)
     = (B:num) EXP 2 * ((B:num) EXP j * (g:num->num) (j + 2))`));;

(* ------------------------------------------------------------------------- *)
(* 9. telescope_add_composition                                             *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   c*A1 + D1 + k0 = R1 + B^b*k_mid                                         *)
(*   c*A2 + D2 + k_mid = R2 + B^d*k_end                                      *)
(*   compose to                                                              *)
(*   c*(A1 + B^b*A2) + (D1 + B^b*D2) + k0                                    *)
(*     = (R1 + B^b*R2) + B^(b+d)*k_end                                       *)
(* with the shifts exposed as powers P1, P2 and Ptot = P1*P2.                *)
(* ------------------------------------------------------------------------- *)

print_string "L_TELESCOPE_ADD_COMPOSITION_WIDTH\n"; flush stdout;;
let TELESCOPE_ADD_COMPOSITION_WIDTH = prove(
 `!c:num A1:num D1v:num k0:num R1:num P1:num A2:num D2v:num
    kmid:num R2:num P2:num kend:num Ptot:num.
     c * A1 + D1v + k0 = R1 + P1 * kmid /\
     c * A2 + D2v + kmid = R2 + P2 * kend /\
     Ptot = P1 * P2
     ==> c * (A1 + P1 * A2) + (D1v + P1 * D2v) + k0
       = (R1 + P1 * R2) + Ptot * kend`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(c:num) * (A1:num) + (D1v:num) + (k0:num) = (R1:num) + (P1:num) * (kmid:num) /\
    (c:num) * (A2:num) + (D2v:num) + (kmid:num) = (R2:num) + (P2:num) * (kend:num) /\
    (Ptot:num) = (P1:num) * (P2:num)
    ==> (c:num) * ((A1:num) + (P1:num) * (A2:num))
          + ((D1v:num) + (P1:num) * (D2v:num)) + (k0:num)
      = ((R1:num) + (P1:num) * (R2:num)) + (Ptot:num) * (kend:num)`));;

(* ------------------------------------------------------------------------- *)
(* 10. telescope_prod_composition                                           *)
(*   HAND-SUPPLIED STATEMENT (decision 0038; proof new).                    *)
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   B*H1 + L1 = c*Q1                                                        *)
(*   B*H2 + L2 = c*Q2                                                        *)
(*   compose through H = H1 + P*H2, L = L1 + P*L2, Q = Q1 + P*Q2             *)
(*   to B*H + L = c*Q with the shared power P.                               *)
(* ------------------------------------------------------------------------- *)

print_string "L_TELESCOPE_PROD_COMPOSITION_WIDTH\n"; flush stdout;;
let TELESCOPE_PROD_COMPOSITION_WIDTH = prove(
 `!B:num c:num P:num SH1:num SL1:num SQ1:num
    SH2:num SL2:num SQ2:num SHt:num SLt:num SQt:num.
     B * SH1 + SL1 = c * SQ1 /\
     B * SH2 + SL2 = c * SQ2 /\
     SHt = SH1 + P * SH2 /\
     SLt = SL1 + P * SL2 /\
     SQt = SQ1 + P * SQ2
     ==> B * SHt + SLt = c * SQt`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) * (SH1:num) + (SL1:num) = (c:num) * (SQ1:num) /\
    (B:num) * (SH2:num) + (SL2:num) = (c:num) * (SQ2:num) /\
    (SHt:num) = (SH1:num) + (P:num) * (SH2:num) /\
    (SLt:num) = (SL1:num) + (P:num) * (SL2:num) /\
    (SQt:num) = (SQ1:num) + (P:num) * (SQ2:num)
    ==> (B:num) * (SHt:num) + (SLt:num) = (c:num) * (SQt:num)`));;

(* ------------------------------------------------------------------------- *)
(* Tidy real-case instantiations (review tidy asks 2026-12-23).              *)
(* These are NEW proofs, not changes to the ten hand-supplied statements.   *)
(* ------------------------------------------------------------------------- *)

print_string "L_ADD_COMPOSITION_ALGEBRA\n"; flush stdout;;
let ADD_COMPOSITION_ALGEBRA = prove(
 `!(V2:num) (U2:num) (V4:num) (U4:num) (b2c2:num) (c0:num) (X:num).
     V2 + b2c2 = U2 + c0 /\
     V4 + X = U4 + b2c2
     ==> V2 + V4 + X = U2 + U4 + c0`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(V2:num) + (b2c2:num) = (U2:num) + (c0:num) /\
    (V4:num) + (X:num) = (U4:num) + (b2c2:num)
    ==> (V2:num) + V4 + X = (U2:num) + U4 + c0`));;

print_string "L_TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6\n"; flush stdout;;
let TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6 = prove(
 `!B:num c:num A1:num D1v:num k0:num R1:num kmid:num
    A2:num D2v:num R2:num kend:num.
    c * A1 + D1v + k0 = R1 + (B EXP 2) * kmid /\
    c * A2 + D2v + kmid = R2 + (B EXP 4) * kend
    ==> c * (A1 + (B EXP 2) * A2) + (D1v + (B EXP 2) * D2v) + k0
      = (R1 + (B EXP 2) * R2) + (B EXP 6) * kend`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (fun h ->
    let h1 = CONJUNCT1 h in
    let h2 = CONJUNCT2 h in
    let exp_eq = SPEC `B:num` EXP_6_EQ_2_4 in
    let comp = MP (SPECL
      [`c:num`; `A1:num`; `D1v:num`; `k0:num`; `R1:num`;
       `(B:num) EXP 2`; `A2:num`; `D2v:num`; `kmid:num`; `R2:num`;
       `(B:num) EXP 4`; `kend:num`; `(B:num) EXP 6`]
      TELESCOPE_ADD_COMPOSITION_WIDTH)
      (CONJ h1 (CONJ h2 exp_eq)) in
    ACCEPT_TAC comp));;

print_string "L_TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT\n"; flush stdout;;
let TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT = prove(
 `!B:num c:num SH1:num SL1:num SQ1:num SH2:num SL2:num SQ2:num.
    B * SH1 + SL1 = c * SQ1 /\
    B * SH2 + SL2 = c * SQ2
    ==> B * (SH1 + (B EXP 2) * SH2) + (SL1 + (B EXP 2) * SL2)
      = c * (SQ1 + (B EXP 2) * SQ2)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (fun h ->
    let h1 = CONJUNCT1 h in
    let h2 = CONJUNCT2 h in
    let sht = `(SH1:num) + ((B:num) EXP 2) * (SH2:num)` in
    let slt = `(SL1:num) + ((B:num) EXP 2) * (SL2:num)` in
    let sqt = `(SQ1:num) + ((B:num) EXP 2) * (SQ2:num)` in
    let comp = MP (SPECL
      [`B:num`; `c:num`; `(B:num) EXP 2`; `SH1:num`; `SL1:num`; `SQ1:num`;
       `SH2:num`; `SL2:num`; `SQ2:num`; sht; slt; sqt]
      TELESCOPE_PROD_COMPOSITION_WIDTH)
      (CONJ h1 (CONJ h2 (CONJ (REFL sht)
        (CONJ (REFL slt) (REFL sqt))))) in
    ACCEPT_TAC comp));;

print_string "L_TELESCOPE_ADD_REAL_2_4_6\n"; flush stdout;;
let TELESCOPE_ADD_REAL_2_4_6 = prove(
 `!B:num (v:num->num) (u:num->num) (c:num->num).
     (!i. i < 2 ==> v i + B * c (i + 1) = u i + c i) /\
     (!j. j < 4 ==> v (j + 2) + B * c (j + 3) = u (j + 2) + c (j + 2))
     ==> nsum {i | i < 6} (\i. B EXP i * v i) + (B EXP 6) * c 6
       = nsum {i | i < 6} (\i. B EXP i * u i) + c 0`,
  REPEAT GEN_TAC THEN
  DISCH_THEN (fun h ->
    let h1 = CONJUNCT1 h in
    let h2 = CONJUNCT2 h in
    let b1 = MP (SPECL
      [`B:num`; `v:num->num`; `u:num->num`; `c:num->num`; `2:num`]
      TELESCOPE_ADD_WIDTH) h1 in
    let prem2 = GEN `j:num` (DISCH `j < 4`
      (MP (SPEC `j:num` h2) (ASSUME `j < 4`))) in
    let lem2 = SPECL
      [`B:num`; `\j:num. (v:num->num) (j + 2)`;
       `\j:num. (u:num->num) (j + 2)`;
       `\j:num. (c:num->num) (j + 2)`; `4:num`] TELESCOPE_ADD_WIDTH in
    let lem2r = REWRITE_RULE[BETA_THM;
        ARITH_RULE `(j + 1) + 2 = j + 3`;
        ARITH_RULE `4 + 2 = 6`;
        ARITH_RULE `0 + 2 = 2`] lem2 in
    let b2 = MP lem2r prem2 in
    let b2m0 = AP_TERM `\t:num. ((B:num) EXP 2) * t` b2 in
    let b2m = REWRITE_RULE[LEFT_ADD_DISTRIB; MULT_ASSOC;
        GSYM (SPEC `B:num` EXP_6_EQ_2_4)] b2m0 in
    let v2_tm = `nsum {i | i < 2} (\i. (B:num) EXP i * (v:num->num) i)` in
    let u2_tm = `nsum {i | i < 2} (\i. (B:num) EXP i * (u:num->num) i)` in
    let v4_tm = `(B:num) EXP 2 * nsum {j | j < 4} (\j. (B:num) EXP j * (v:num->num) (j + 2))` in
    let u4_tm = `(B:num) EXP 2 * nsum {j | j < 4} (\j. (B:num) EXP j * (u:num->num) (j + 2))` in
    let b2c2_tm = `(B:num) EXP 2 * (c:num->num) 2` in
    let c0_tm = `(c:num->num) 0` in
    let c6_tm = `(c:num->num) 6` in
    let x_tm = `(B:num) EXP 6 * (c:num->num) 6` in
    let alg = MP (SPECL
      [v2_tm; u2_tm; v4_tm; u4_tm; b2c2_tm; c0_tm; x_tm]
      ADD_COMPOSITION_ALGEBRA) (CONJ b1 b2m) in
    let split_v = SPECL [`B:num`; `v:num->num`] NSUM_SPLIT_2_4 in
    let split_u = SPECL [`B:num`; `u:num->num`] NSUM_SPLIT_2_4 in
    let split_l = REWRITE_RULE[BETA_THM]
      (AP_TERM `\t:num. t + ((B:num) EXP 6 * (c:num->num) 6)` split_v) in
    let split_r = REWRITE_RULE[BETA_THM]
      (AP_TERM `\t:num. t + ((c:num->num) 0)` split_u) in
    let after_l = rhs (concl split_l) in
    let after_r = rhs (concl split_r) in
    let bridge_l = AC ADD_AC (mk_eq (lhs (concl alg), after_l)) in
    let bridge_r = AC ADD_AC (mk_eq (rhs (concl alg), after_r)) in
    let core = TRANS (TRANS (SYM bridge_l) alg) bridge_r in
    let final = TRANS (TRANS split_l core) (SYM split_r) in
    ACCEPT_TAC final));;

print_string "MONT_WIDTH_LEMMAS_MODULE_OK\n"; flush stdout;;
