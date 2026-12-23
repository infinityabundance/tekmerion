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
(* The ten bindings:                                                        *)
(*   WEIGHTED_WORDLIST_WIDTH               (weighted_wordlist)               *)
(*   SUM_WORD_LT_R_WIDTH                   (sum_word_lt_r)                   *)
(*   SELECT_SUM_WIDTH                      (select_sum)                      *)
(*   TELESCOPE_ADD_WIDTH                   (telescope_add)                   *)
(*   TELESCOPE_PROD_WIDTH                  (telescope_prod)                  *)
(*   EQ_TO_MONT_WIDTH                      (eq_to_mont)                      *)
(*   T_LT_2P_WIDTH                         (t_lt_2p)                         *)
(*   TV_REASSOC_WIDTH                      (tv_reassoc)                      *)
(*   TELESCOPE_ADD_COMPOSITION_WIDTH       (telescope_add_composition)       *)
(*   TELESCOPE_PROD_COMPOSITION_WIDTH      (telescope_prod_composition)      *)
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
(*                                                                           *)
(* Rust generic statement:                                                   *)
(*   forall B xs. weighted_sum(B, xs) = bignum_of_wordlist(xs)               *)
(* The list fold is parametric in the limb count (list length); at the       *)
(* 64-bit limb base B = 2^64 it is the committed per-width equation         *)
(* (WEIGHTED_WORDLIST_N5 .. N9 in mont_help_widths.ml).                      *)
(* ------------------------------------------------------------------------- *)

let weighted_sum = define
 `(weighted_sum (B:num) ([]:int64 list) = 0) /\
  (!B (h:int64) (t:int64 list).
     weighted_sum B (CONS h t) = val h + B * weighted_sum B t)`;;

print_string "L_WEIGHTED_WORDLIST_WIDTH\n"; flush stdout;;
let WEIGHTED_WORDLIST_WIDTH = prove(
 `!ws:int64 list.
     weighted_sum (2 EXP 64) ws = bignum_of_wordlist ws`,
  LIST_INDUCT_TAC THEN
  ASM_REWRITE_TAC[weighted_sum; bignum_of_wordlist]);;

(* ------------------------------------------------------------------------- *)
(* 2. sum_word_lt_r                                                         *)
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
(* 9. telescope_add_composition                                             *)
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

print_string "MONT_WIDTH_LEMMAS_MODULE_OK\n"; flush stdout;;
