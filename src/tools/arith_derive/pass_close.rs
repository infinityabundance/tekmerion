//! XCII.438 — the variable-length `madd` pass-carries closing.
//!
//! The decoded `madd` candidate emitted by [`super::super::emit`] stops at the
//! total-conservation residual `P = P' + M` (the outer/inner loop rules do not
//! consume the terminal carry channel).  [`PASS_CLOSE_TACTIC`] is that closing,
//! ported verbatim from the programme's own verified closing
//! (`.bench/xcii437/closing_v6.ml`, the artifact sealed in XCII.437 §18).  It is
//! compiled into the emitter: no file is read at emit time, and the answer is
//! re-derived every run rather than pasted.
//!
//! The tactic is a *proof-time shape selector*, not a routine branch.  It reads
//! the goal and the hypothesis list and picks the carry/product/invariant facts
//! by their shape (`findshape`, `dest_eq`, `dest_comb`, `frees`); it never
//! indexes the hypothesis list by position and never names the target routine.
//! Every failure is named (`PI_*`, `TOTAL_TAC_*`, `SPLIT_LEMMA_EXN`,
//! `BOUND_EXN`, `CS6_FAILED`, `CG_FAILED`, `FINAL_FAILED`) and restores the
//! goal, so a shape mismatch leaves `P = P' + M` observable rather than
//! claiming a proof.
//!
//! [`append_to_assembled_answer`] splices the tactic onto an already-assembled
//! answer by replacing the answer's final closing parenthesis with
//! `THEN (<tactic>)`.  That is exactly the structure XCII.437 sealed
//! (`...raise e)\nTHEN\n(closing)\n)`), so the emitted answer is
//! byte-identical to the admitted one when the candidate is unchanged.

macro_rules! pass_close_tactic {
    ($lead:literal, $tail:literal) => {
        concat!(
            r####"(let MADD_PASS_CARRIES = prove
 (`!qB:num qB2:num qB3:num qh0:num ql0:num qP:num qS4:num qS5:num qS6:num
     qC:num qPM:num qPH:num qK1:num.
     qB = 2 EXP 64 /\ qB2 = qB*qB /\ qB3 = qB2*qB /\
     qP = qPH*qB + qPM /\
     ql0 + qPM = qS4 + qB*qK1 /\
     qS4 < qB /\ qS5 < qB /\ qS6 < qB /\
     qB*qh0 + ql0 + qP = qS4 + qB*qS5 + qB2*qS6 + qB3*qC
     ==> ?plo:num hp:num k1:num k2:num a13:num a14:num a15:num.
           qB = 2 EXP 64 /\ qB2 = qB*qB /\ qB3 = qB2*qB /\
           a13 + qB*a14 + qB2*a15 = qB*qh0 + ql0 /\
           plo + qB*hp = qP /\
           a13 + plo = qS4 + qB*k1 /\
           a14 + hp + k1 = qS5 + qB*k2 /\
           a15 + k2 = qS6 + qB*qC`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  EXISTS_TAC `qPM:num` THEN EXISTS_TAC `qPH:num` THEN
  EXISTS_TAC `qK1:num` THEN EXISTS_TAC `(qS6 + qB*qC):num` THEN
  EXISTS_TAC `ql0:num` THEN EXISTS_TAC `qh0:num` THEN EXISTS_TAC `(0:num)` THEN
  REPEAT CONJ_TAC THENL
   [ ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ; ASM_REWRITE_TAC[] ;
     CONV_TAC NUM_RING ;
     MATCH_MP_TAC (NUM_RING
       `(qB:num) = 2 EXP 64 /\ qP = qPH*qB + qPM
        ==> qPM + qB*qPH = qP`) THEN ASM_REWRITE_TAC[] ;
     MATCH_ACCEPT_TAC (ASSUME `ql0 + qPM = qS4 + qB*qK1`) ;
     MATCH_MP_TAC (NUM_RING
       `(qB:num) = 2 EXP 64 /\ qB2 = qB*qB /\ qB3 = qB2*qB /\
        qP = qPH*qB + qPM /\ ql0 + qPM = qS4 + qB*qK1 /\
        qB*qh0 + ql0 + qP = qS4 + qB*qS5 + qB2*qS6 + qB3*qC
        ==> qh0 + qPH + qK1 = qS5 + qB*(qS6 + qB*qC)`) THEN ASM_REWRITE_TAC[] ;
     CONV_TAC NUM_RING ]) in
 let MOD_DIV_ID = prove
 (`!n b r q:num. ~(b = 0) /\ r = n MOD b /\ q = n DIV b ==> n = r + b*q`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST1_TAC (ASSUME `r:num = n MOD b`) THEN
  SUBST1_TAC (ASSUME `q:num = n DIV b`) THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `n DIV b * b + n MOD b` THEN CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (CONJUNCT1 (MATCH_MP (SPECL [`n:num`;`b:num`] DIVISION)
                                  (ASSUME `~(b = 0)`))) ;
     SUBGOAL_THEN `n DIV b * b = b * (n DIV b)` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (SPECL [`n DIV b:num`;`b:num`] MULT_SYM) ; ALL_TAC ] THEN
     REWRITE_TAC[(ASSUME `n DIV b * b = b * (n DIV b)`)] THEN
     MATCH_ACCEPT_TAC (SPECL [`b * (n DIV b):num`;`n MOD b:num`] ADD_SYM) ]) in
 let sft_opt =
   try Some (prove
 (`!b b2 b3 h0 l0 pp s4 s5 s6 cc pm kk:num.
     b = 2 EXP 64 /\ b2 = b*b /\ b3 = b2*b /\
     pm = pp MOD b /\ kk = (l0 + pm) DIV b /\
     s4 < b /\ l0 < 2 EXP 64 /\
     b*h0 + l0 + pp = s4 + b*s5 + b2*s6 + b3*cc
     ==> l0 + pm = s4 + b*kk`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~(b = 0)` ASSUME_TAC THENL
   [ UNDISCH_TAC `b = 2 EXP 64` THEN DISCH_THEN SUBST1_TAC THEN
     CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
  SUBGOAL_THEN `b*h0 + l0 + pp = s4 + b*(s5 + b*s6 + b2*cc)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (NUM_RING
       `(b:num) = 2 EXP 64 /\ b2 = b*b /\ b3 = b2*b /\
        b*h0 + l0 + pp = s4 + b*s5 + b2*s6 + b3*cc
        ==> b*h0 + l0 + pp = s4 + b*(s5 + b*s6 + b2*cc)`) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(b*h0 + l0 + pp) MOD b = (s4 + b*(s5 + b*s6 + b2*cc)) MOD b` ASSUME_TAC THENL
   [ REWRITE_TAC[(ASSUME `b*h0 + l0 + pp = s4 + b*(s5 + b*s6 + b2*cc)`)] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(b*h0 + l0 + pp) MOD b = (l0 + pp) MOD b` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_MULT_ADD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(s4 + b*(s5 + b*s6 + b2*cc)) MOD b = s4 MOD b` ASSUME_TAC THENL
   [ REWRITE_TAC[MOD_MULT_ADD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `s4 MOD b = s4` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (MATCH_MP (SPECL [`s4:num`;`b:num`] MOD_LT) (ASSUME `s4 < b`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pp) MOD b = s4 MOD b` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `(b*h0 + l0 + pp) MOD b = (l0 + pp) MOD b`);
        (ASSUME `(s4 + b*(s5 + b*s6 + b2*cc)) MOD b = s4 MOD b`)]
        (ASSUME `(b*h0 + l0 + pp) MOD b = (s4 + b*(s5 + b*s6 + b2*cc)) MOD b`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pp) MOD b = s4` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `s4 MOD b = s4`)]
        (ASSUME `(l0 + pp) MOD b = s4 MOD b`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `l0 MOD b = l0` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (MATCH_MP (SPECL [`l0:num`;`b:num`] MOD_LT)
        (REWRITE_RULE[GSYM (ASSUME `b = 2 EXP 64`)] (ASSUME `l0 < 2 EXP 64`))) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pm) MOD b = (l0 + pp) MOD b` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (REWRITE_RULE[(ASSUME `l0 MOD b = l0`);
        (GSYM (ASSUME `pm = pp MOD b`))]
        (SPECL [`l0:num`;`pp:num`;`b:num`] MOD_ADD_MOD)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(l0 + pm) MOD b = s4` ASSUME_TAC THENL
   [ MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `(l0 + pp) MOD b` THEN CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC (ASSUME `(l0 + pm) MOD b = (l0 + pp) MOD b`) ;
        MATCH_ACCEPT_TAC (ASSUME `(l0 + pp) MOD b = s4`) ] ; ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`l0 + pm:num`;`b:num`;`s4:num`;`kk:num`] MOD_DIV_ID) THEN
  REPEAT CONJ_TAC THENL
   [ MATCH_ACCEPT_TAC (ASSUME `~(b = 0)`) ;
     MATCH_ACCEPT_TAC (SYM (ASSUME `(l0 + pm) MOD b = s4`)) ;
     MATCH_ACCEPT_TAC (ASSUME `kk = (l0 + pm) DIV b`) ]))
   with e -> (print_string ("SPLIT_LEMMA_EXN: " ^ Printexc.to_string e ^ "\n");
              print_newline(); None) in
 let PARTIAL_SUM_BOUND = prove
  (`!a b m n i j:num. m < 2 EXP 64
      ==> nsum {k | k < (MIN (SUC i) m) - (SUC i - n) - j}
            (\k. bigdigit b (i - (SUC i - n + k)) * bigdigit a (SUC i - n + k))
          <= (2 EXP 64 - 1) EXP 3`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   SUBGOAL_THEN `(2 EXP 64 - 1) EXP 3 = (2 EXP 64 - 1) * ((2 EXP 64 - 1) * (2 EXP 64 - 1))` SUBST1_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   MATCH_MP_TAC LE_TRANS THEN
   EXISTS_TAC `((MIN (SUC i) m) - (SUC i - n) - j) * ((2 EXP 64 - 1) * (2 EXP 64 - 1))` THEN
   CONJ_TAC THENL
    [ MATCH_MP_TAC LE_TRANS THEN
      EXISTS_TAC `nsum {k | k < (MIN (SUC i) m) - (SUC i - n) - j} (\k. (2 EXP 64 - 1) * (2 EXP 64 - 1))` THEN
      CONJ_TAC THENL
       [ MATCH_MP_TAC NSUM_LE THEN
         REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM] THEN
         X_GEN_TAC `k:num` THEN DISCH_TAC THEN
         MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THENL
          [ MP_TAC (ISPECL [`b:num`; `i - (SUC i - n + k)`] BIGDIGIT_BOUND) THEN ARITH_TAC ;
            MP_TAC (ISPECL [`a:num`; `SUC i - n + k`] BIGDIGIT_BOUND) THEN ARITH_TAC ] ;
         SIMP_TAC[LE_REFL; NSUM_CONST; FINITE_NUMSEG_LT; CARD_NUMSEG_LT] ] ;
      REWRITE_TAC[LE_MULT_RCANCEL] THEN DISJ1_TAC THEN
      SUBGOAL_THEN `MIN (SUC i) m - (SUC i - n) - j <= m` ASSUME_TAC THENL
       [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `MIN (SUC i) m - (SUC i - n)` THEN
         CONJ_TAC THENL
          [ ARITH_TAC ;
            MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `MIN (SUC i) m` THEN
            CONJ_TAC THENL [ ARITH_TAC ; REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ARITH_TAC ] ] ;
         ALL_TAC ] THEN
      UNDISCH_TAC `MIN (SUC i) m - (SUC i - n) - j <= m` THEN
      UNDISCH_TAC `m < 2 EXP 64` THEN
      SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` SUBST1_TAC THENL
       [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN ARITH_TAC ]) in
 let CARRY2 = prove
  (`!cs:num S:num x:num y:num.
      &2 pow 64 * &cs + &S = &x + &y
      ==> (2 EXP 64) * cs + S = x + y`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MP_TAC (ASSUME `&2 pow 64 * &cs + &S = &x + &y`) THEN
   REWRITE_TAC[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ] THEN
   DISCH_TAC THEN ASM_REWRITE_TAC[]) in
 let CARRY3 = prove
  (`!cs:num S:num x:num y:num z:num.
      &2 pow 64 * &cs + &S = &x + &y + &z
      ==> (2 EXP 64) * cs + S = x + y + z`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MP_TAC (ASSUME `&2 pow 64 * &cs + &S = &x + &y + &z`) THEN
   REWRITE_TAC[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ] THEN
   DISCH_TAC THEN ASM_REWRITE_TAC[]) in
 let CARRYM = prove
  (`!cs:num S:num x:num y:num.
      &2 pow 64 * &cs + &S = &x * &y
      ==> (2 EXP 64) * cs + S = x * y`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   MP_TAC (ASSUME `&2 pow 64 * &cs + &S = &x * &y`) THEN
   REWRITE_TAC[REAL_OF_NUM_POW; REAL_OF_NUM_MUL; REAL_OF_NUM_ADD; REAL_OF_NUM_EQ] THEN
   DISCH_TAC THEN ASM_REWRITE_TAC[]) in
 let TOTAL_EQ = prove
  (`!B B2 B3 h0 l0 P P' M cs4 cs5 cs6 S4 S5 S6 X Y Z C' mu mh:num.
      B = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
      B*cs4 + S4 = X + mu /\
      B*cs5 + S5 = Y + mh + cs4 /\
      B*cs6 + S6 = Z + cs5 /\
      B*mh + mu = M /\
      X + B*Y + B2*Z + B3*C' = B*h0 + l0 + P' /\
      C' = 0 /\ P = P' + M
      ==> S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P`,
   REPEAT GEN_TAC THEN
   MATCH_ACCEPT_TAC (NUM_RING
    `(B:num) = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
     B*cs4 + S4 = X + mu /\
     B*cs5 + S5 = Y + mh + cs4 /\
     B*cs6 + S6 = Z + cs5 /\
     B*mh + mu = M /\
     X + B*Y + B2*Z + B3*C' = B*h0 + l0 + P' /\
     C' = 0 /\ P = P' + M
     ==> S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P`)) in
 let CS6_ZERO = prove
  (`!B B2 B3 h0 l0 P S4 S5 S6 cs6:num.
      S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P /\
      B*h0 + l0 + P < B3
      ==> cs6 = 0`,
   REPEAT GEN_TAC THEN STRIP_TAC THEN
   ASM_CASES_TAC `cs6 = 0` THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
   SUBGOAL_THEN `1 <= cs6` ASSUME_TAC THENL
    [ UNDISCH_TAC `~(cs6 = 0)` THEN ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `B3 <= B3 * cs6` ASSUME_TAC THENL
    [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `B3 * 1` THEN CONJ_TAC THENL
       [ REWRITE_TAC[MULT_CLAUSES; LE_REFL] ;
         MATCH_MP_TAC LE_MULT2 THEN REWRITE_TAC[LE_REFL] THEN FIRST_ASSUM ACCEPT_TAC ] ;
      ALL_TAC ] THEN
   UNDISCH_TAC `S4 + B*S5 + B2*S6 + B3*cs6 = B*h0 + l0 + P` THEN
   UNDISCH_TAC `B*h0 + l0 + P < B3` THEN
   UNDISCH_TAC `B3 <= B3 * cs6` THEN
   ARITH_TAC) in
 let P_TOTAL_BOUND = prove
  (`!B h0 l0 P:num.
      B = 2 EXP 64 /\ h0 < B /\ l0 < B /\ P <= (B - 1) EXP 3
      ==> B*h0 + l0 + P < 2 EXP (3 * 64)`,
   REPEAT GEN_TAC THEN STRIP_TAC THEN
   SUBST_ALL_TAC (ASSUME `(B:num) = 2 EXP 64`) THEN
   SUBGOAL_THEN `2 EXP 64 = 18446744073709551616` ASSUME_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   SUBST_ALL_TAC (ASSUME `2 EXP 64 = 18446744073709551616`) THEN
   SUBGOAL_THEN `(18446744073709551616 - 1) EXP 3 = 6277101735386680762814942322444851025767571854389858533375` ASSUME_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   SUBST_ALL_TAC (ASSUME `(18446744073709551616 - 1) EXP 3 = 6277101735386680762814942322444851025767571854389858533375`) THEN
   SUBGOAL_THEN `2 EXP (3 * 64) = 6277101735386680763835789423207666416102355444464034512896` ASSUME_TAC THENL
    [ CONV_TAC NUM_REDUCE_CONV ; ALL_TAC ] THEN
   SUBST_ALL_TAC (ASSUME `2 EXP (3 * 64) = 6277101735386680763835789423207666416102355444464034512896`) THEN
   ASM_ARITH_TAC) in
 let SPLIT_GENERIC = prove
  (`!f:num->num K:num.
      0 < K
      ==> nsum {j | j < K} f = nsum {j | j < K - 1} f + f (K - 1)`,
   REPEAT GEN_TAC THEN DISCH_TAC THEN
   SUBGOAL_THEN `K = SUC (K - 1)` ASSUME_TAC THENL
    [ UNDISCH_TAC `0 < K` THEN ARITH_TAC ; ALL_TAC ] THEN
   SUBGOAL_THEN `nsum {j | j < SUC (K - 1)} f = nsum {j | j < K - 1} f + f (K - 1)` ASSUME_TAC THENL
    [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT] ;
      MATCH_ACCEPT_TAC (REWRITE_RULE[SYM (ASSUME `K = SUC (K - 1)`)]
        (ASSUME `nsum {j | j < SUC (K - 1)} f = nsum {j | j < K - 1} f + f (K - 1)`)) ]) in
 let MIN_LE_L = prove
  (`!a b:num. MIN a b <= a`,
   REPEAT GEN_TAC THEN REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC) in
 let MIN_LE_R = prove
  (`!a b:num. MIN a b <= b`,
   REPEAT GEN_TAC THEN REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC) in
 let WORD_P64 = prove
  (`!k:num. word(k + 18446744073709551616):int64 = word k`,
   GEN_TAC THEN
   ONCE_REWRITE_TAC[WORD_ADD] THEN
   SUBGOAL_THEN `word(18446744073709551616):int64 = word 0` SUBST1_TAC THENL
    [ CONV_TAC WORD_REDUCE_CONV ; ALL_TAC ] THEN
   REWRITE_TAC[WORD_ADD_0]) in
 let total_tac = fun (asl,w) ->
   try
   print_string "TT_START\n";
   let iseq t = (try (ignore (dest_eq t); true) with _ -> false) in
   let isforall t = (try (ignore (dest_forall t); true) with _ -> false) in
   let bexp = `2 EXP 64` and b2exp = `2 EXP (2 * 64)` and b3exp = `2 EXP (3 * 64)` in
   let add a b = mk_comb (mk_comb (`(+):num->num->num`, a), b) in
   let mul a b = mk_comb (mk_comb (`(*):num->num->num`, a), b) in
   let lt a b = mk_comb (mk_comb (`(<):num->num->bool`, a), b) in
   let dest_plus t =
     let (f0,b) = dest_comb t in
     let (c,a) = dest_comb f0 in
     if c = `(+):num->num->num` then (a,b) else failwith "notplus" in
   let rec adds t = try (let (a,b) = dest_plus t in adds a @ adds b) with _ -> [t] in
   let rnorm t = let th = REWRITE_CONV[ADD_ASSOC] t in (rhs (concl th), th) in
   let ac_accept th =
     let (a,b) = dest_eq (concl th) in
     fun (asl,w) ->
       let (a',b') = dest_eq w in
       let (_,ta') = rnorm a' and (_,ta) = rnorm a in
       let h1 = TRANS ta' (SYM ta) in
       let (_,tb) = rnorm b and (_,tb') = rnorm b' in
       let h2 = TRANS tb (SYM tb') in
       (MATCH_ACCEPT_TAC (TRANS (TRANS h1 th) h2)) (asl,w) in
   let (gl,gr) = dest_eq w in
   let la = adds gl in
   let ra = adds gr in
   let bht = List.nth la 0 in
   let l0t = List.nth la 1 in
   let pt  = List.nth la 2 in
   let s4t = List.nth ra 0 in
   let btS5 = List.nth ra 1 in
   let b2S6 = List.nth ra 2 in
   let b3Cg = List.nth ra 3 in
   let bt = lhand bht in
   let h0t = rand bht in
   let s5t = rand btS5 in
   let s6t = rand b2S6 in
   let b2t = lhand b2S6 in
   let cgt = rand b3Cg in
   let b3t = lhand b3Cg in
   let const_nm t = try fst (dest_const t) with _ -> "" in
   let var_nm t = try fst (dest_var t) with _ -> "" in
   let findshape nm pred =
     try snd (find (fun (a,th) -> (try pred (concl th) with _ -> false)) asl)
     with _ -> (print_string ("HYP_NOT_FOUND: " ^ nm ^ "\n");
                failwith ("HYP_NOT_FOUND: " ^ nm)) in
   let carry_nm t =
     try
       let (l,_) = dest_eq t in
       let lh = lhand l in
       if aconv (lhand lh) `&2 pow 64` then
         let inner = rand lh in
         (if const_nm (rator (rand inner)) = "bitval"
          then var_nm (rand (rand inner)) else "")
       else ""
     with _ -> "" in
   let prodid t =
     try
       let (l,_) = dest_eq t in
       let lh = lhand l in
       aconv (lhand lh) `&2 pow 64` &&
       var_nm (rand (rand (rand lh))) = "mulhi_s2" &&
       var_nm (rand (rand (rand l))) = "mullo_s2"
     with _ -> false in
   let cons_s1 t =
     try
       let (l,r) = dest_eq t in
       let rr = adds r in
       let rlast = List.nth rr (List.length rr - 1) in
       let ll = adds l in
       let lf = List.nth ll 0 in
       let rd = rand lf in
       List.length ll = 4 && List.length rr = 3 &&
       const_nm (rator (rator rlast)) = "nsum" &&
       const_nm (rator lf) = "val" &&
       const_nm (rator (rator rd)) = "read" &&
       var_nm (rand rd) = "s1"
     with _ -> false in
   let c4pref t =
     try
       let (v,b) = dest_forall t in
       let (a,cons) = dest_imp b in
       let (l,r) = dest_eq cons in
       aconv r `0` && const_nm (rator l) = "c4"
     with _ -> false in
   let th162 = findshape "carry_s4" (fun t -> iseq t && carry_nm t = "carry_s4") in
   let th198 = findshape "carry_s5" (fun t -> iseq t && carry_nm t = "carry_s5") in
   let th232 = findshape "carry_s6" (fun t -> iseq t && carry_nm t = "carry_s6") in
   let th92  = findshape "prod_id" (fun t -> iseq t && prodid t) in
   let th47  = findshape "conserv_s1" (fun t -> iseq t && cons_s1 t) in
   let th37  = findshape "c4_pref" (fun t -> isforall t && c4pref t) in
   let th2   = findshape "m_bound" (fun t -> aconv t `m < 2 EXP 64`) in
   let th39  = findshape "h0_bound" (fun t -> aconv t `h0 < 2 EXP 64`) in
   let th40  = findshape "l0_bound" (fun t -> aconv t `l0 < 2 EXP 64`) in
   let th20  = findshape "bound20" (fun t -> aconv t `i' < MIN (i + 1) m - ((i + 1) - n)`) in
   let th38  = findshape "bound38" (fun t -> aconv t `i' + 1 <= MIN (i + 1) m - ((i + 1) - n)`) in
   let isread sid vnm t =
     try
       let (l,r) = dest_eq t in
       const_nm (rator (rator l)) = "read" && var_nm (rand l) = sid && var_nm r = vnm
     with _ -> false in
   let th32  = findshape "read_y_s0_b" (fun t -> isread "s0" "b" t) in
   let th49  = findshape "read_x_s1_a" (fun t -> isread "s1" "a" t) in
   let termsize tm =
     let rec go acc = function
       | [] -> acc
       | t::rest ->
           (match (try Some (dest_comb t) with _ -> None) with
            | Some (f0,x) -> go (acc+1) (f0::x::rest)
            | None ->
                (match (try Some (dest_abs t) with _ -> None) with
                 | Some (v,b) -> go (acc+1) (b::rest)
                 | None -> go (acc+1) rest)) in
     go 0 [tm] in
   print_string ("TT_FOUND SZ162=" ^ string_of_int (termsize (concl th162)) ^
     " SZ198=" ^ string_of_int (termsize (concl th198)) ^
     " SZ232=" ^ string_of_int (termsize (concl th232)) ^
     " SZ92=" ^ string_of_int (termsize (concl th92)) ^
     " SZ47=" ^ string_of_int (termsize (concl th47)) ^
     " SZ37=" ^ string_of_int (termsize (concl th37)) ^ "\n");
   print_string "NCONV\n";
   let nc162 = MATCH_MP CARRY2 th162 in
   let nc198 = MATCH_MP CARRY3 th198 in
   let nc232 = MATCH_MP CARRY2 th232 in
   let nc92  = MATCH_MP CARRYM th92 in
   let n47   = th47 in
   let d162 = dest_eq (concl nc162) in
   let l162a = adds (fst d162) in
   let r162a = adds (snd d162) in
   let cs4 = rand (List.nth l162a 0) in
   let x' = List.nth r162a 0 in
   let mu = List.nth r162a 1 in
   let d198 = dest_eq (concl nc198) in
   let l198a = adds (fst d198) in
   let r198a = adds (snd d198) in
   let cs5 = rand (List.nth l198a 0) in
   let y' = List.nth r198a 0 in
   let mh = List.nth r198a 1 in
   let d232 = dest_eq (concl nc232) in
   let l232a = adds (fst d232) in
   let r232a = adds (snd d232) in
   let cs6 = rand (List.nth l232a 0) in
   let z' = List.nth r232a 0 in
   let mt = snd (dest_eq (concl nc92)) in
   let d47 = dest_eq (concl n47) in
   let l47a = adds (fst d47) in
   let r47a = adds (snd d47) in
   let c' = rand (List.nth l47a ((List.length l47a) - 1)) in
   let pt' = List.nth r47a ((List.length r47a) - 1) in
   let pvs = frees pt in
   let vget nm = find (fun v -> fst (dest_var v) = nm) pvs in
   let a = vget "a" and b = vget "b" in
   let i = vget "i" and n = vget "n" and m = vget "m" in
   let ip = vget "i'" in
   print_string "TT_EXTRACT\n";
   let instEq = ISPECL [bexp;b2exp;b3exp;h0t;l0t;pt;pt';mt;cs4;cs5;cs6;s4t;s5t;s6t;x';y';z';c';mu;mh] TOTAL_EQ in
   let eqtm = snd (dest_imp (concl instEq)) in
   let instC = ISPECL [bexp;b2exp;b3exp;h0t;l0t;pt;s4t;s5t;s6t;cs6] CS6_ZERO in
   let boundtm = snd (dest_conj (fst (dest_imp (concl instC)))) in
   let cs6tm = mk_eq (cs6, `0:num`) in
   let cgtm = mk_eq (cgt, `0:num`) in
   let dest_read64 t =
     let rterm = snd (dest_comb t) in
     let st = rand rterm in
     let comp = rand (rator rterm) in
     let addr = rand (rand comp) in
     (rand (rator addr), rand addr, st, addr) in
   let prove_pi = fun (asl,w) ->
     try
       print_string "PI_START\n";
       let split_raw = PART_MATCH (lhs o snd o dest_imp) SPLIT_GENERIC pt in
       let hK1 = MATCH_MP (ARITH_RULE `!X i':num. i' < X ==> X - i' - 1 = X - (i' + 1)`) th20 in
       let hpos = MATCH_MP (ARITH_RULE `!X i':num. i' < X ==> 0 < X - i'`) th20 in
       let split = PURE_REWRITE_RULE[hK1] split_raw in
       let hsplit = MP split hpos in
       print_string ("SPLIT: " ^ string_of_term (concl hsplit) ^ "\n");
       let (_, sr) = dest_eq (concl hsplit) in
       let (asplit, last) = dest_plus sr in
       let f = rator last in
       let lm1 = rand last in
       print_string "PI_SPLIT\n";
       let mn = lhand (rand (concl th38)) in
       let i1 = lhand mn in
       let hMNle_m = ISPECL [i1; m] MIN_LE_R in
       let hMNle_i1 = ISPECL [i1; m] MIN_LE_L in
       let h_i1_le_MN = MATCH_MP (ARITH_RULE `!a MN Y:num. a <= MN - Y ==> a <= MN`) th38 in
       let hlt = MATCH_MP (ARITH_RULE `!x MN Y m:num. x <= MN - Y /\ MN <= m /\ m < 2 EXP 64 ==> x < 2 EXP 64`) (CONJ th38 (CONJ hMNle_m th2)) in
       let ip1 = lhand (concl th38) in
       let (mf1, mtf2) = dest_comb mt in
       let mtf1 = rand mf1 in
       let multc = rator mf1 in
       let (basex, _, s1t, _) = dest_read64 mtf2 in
       let (basey, wB, s0t, _) = dest_read64 mtf1 in
       let feq0 = BETA_CONV (mk_comb (f, lm1)) in
       print_string ("FEQ0: " ^ string_of_term (concl feq0) ^ "\n");
       let hY = MATCH_MP (ARITH_RULE `!MN Y i':num. i' + 1 <= MN - Y ==> Y + (MN - Y - (i' + 1)) = MN - (i' + 1)`) th38 in
       let feq = PURE_REWRITE_RULE[hY] feq0 in
       print_string ("FEQ: " ^ string_of_term (concl feq) ^ "\n");
       let prod = if is_eq (concl feq) then snd (dest_eq (concl feq)) else failwith ("FEQ_NOT_EQ: " ^ string_of_term (concl feq)) in
       let (pf1, fac2) = dest_comb prod in
       let (_, fac1) = dest_comb pf1 in
       let bw = rand fac1 in
       let u = rand fac2 in
       print_string "PI_PRODUCT\n";
       let hu_lt_m = MATCH_MP (ARITH_RULE `!MN m i':num. i' + 1 <= MN /\ MN <= m ==> MN - (i' + 1) < m`) (CONJ h_i1_le_MN hMNle_m) in
       let hn_pos = MATCH_MP (ARITH_RULE `!MN i n i':num. i' < MN - ((i + 1) - n) /\ MN <= i + 1 ==> 0 < n`) (CONJ th20 hMNle_i1) in
       let hw_lt_n = MATCH_MP (ARITH_RULE `!i n MN i':num. MN <= i + 1 /\ i' + 1 <= MN - ((i + 1) - n) /\ 0 < n ==> i - (MN - (i' + 1)) < n`) (CONJ hMNle_i1 (CONJ th38 hn_pos)) in
       let bdv_a = ISPECL [basex; m; a; s1t; u] BIGDIGIT_BYTES64_VAL in
       let ha = MATCH_MP bdv_a (CONJ th49 hu_lt_m) in
       let bdv_b = ISPECL [basey; n; b; s0t; bw] BIGDIGIT_BYTES64_VAL in
       let hb = MATCH_MP bdv_b (CONJ th32 hw_lt_n) in
       let (_, wA, _, addrA) = dest_read64 (rhs (concl hb)) in
       let an = rand wA in
       let wordc = rator wA in
       let sizety = hd (snd (dest_type (type_of wA))) in
       let tv = hd (type_vars_in_term (concl VAL_WORD_EQ)) in
       let vweq = PURE_REWRITE_RULE[DIMINDEX_64] (INST_TYPE [(sizety, tv)] VAL_WORD_EQ) in
       let hval_ip1 = MATCH_MP (ISPEC ip1 vweq) hlt in
       let hBn = PURE_REWRITE_CONV[hval_ip1] (rand wB) in
       let haddr_nat = MATCH_MP (ARITH_RULE `!MN i i':num. i' + 1 <= MN /\ MN <= i + 1 ==> (8 * ((i + 1) - MN) + 18446744073709551608) + 8 * (i' + 1) = 8 * (i - (MN - (i' + 1))) + 18446744073709551616`) (CONJ h_i1_le_MN hMNle_i1) in
       let hword = SYM (TRANS (TRANS (AP_TERM wordc hBn) (AP_TERM wordc haddr_nat)) (ISPEC an WORD_P64)) in
       let haddr = AP_TERM (rator addrA) hword in
       let rtermA = snd (dest_comb (rhs (concl hb))) in
       let compA = rand (rator rtermA) in
       let valc = rator (rhs (concl hb)) in
       let readc = rator (rator rtermA) in
       let bytes64c = rator (rand compA) in
       let hcomp = AP_TERM (rator compA) (AP_TERM bytes64c haddr) in
       let hread = AP_TERM valc (AP_THM (AP_TERM readc hcomp) (rand rtermA)) in
       let hb' = TRANS hb hread in
       let hf = TRANS feq (MK_COMB (AP_TERM multc hb', ha)) in
       print_string "PI_HF\n";
       let sa = rand (rator asplit) and fa = rand asplit in
       let sp = rand (rator pt') and fp = rand pt' in
       let nsum_c = rator (rator asplit) in
       let add_c = rator (rator sr) in
       let hset = prove (mk_eq (sa, sp),
         REWRITE_TAC[EXTENSION] THEN X_GEN_TAC `x:num` THEN
         REWRITE_TAC[IN_ELIM_THM; GSPEC; SETSPEC; IN] THEN BETA_TAC THEN MESON_TAC[]) in
       print_string "PI_HSET\n";
       let hstep = AP_THM (AP_TERM nsum_c hset) fa in
       let hlam = prove (mk_eq (mk_comb (mk_comb (nsum_c, sp), fa), pt'),
         MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN DISCH_TAC THEN
         BETA_TAC THEN REFL_TAC) in
       let hA = TRANS hstep hlam in
       print_string "PI_HA\n";
       let hax = AP_THM (AP_TERM add_c hA) last in
       let hbx = AP_TERM (mk_comb (add_c, pt')) hf in
       let goal_th = TRANS hsplit (TRANS hax hbx) in
       print_string "PI_DONE\n";
       ((ACCEPT_TAC goal_th) ORELSE (MATCH_ACCEPT_TAC goal_th)
        ORELSE (fun g ->
          (print_string ("PI_ACCEPT_FAILED\nGOALNOW: " ^ string_of_term w ^ "\nGOALTH: " ^ string_of_term (concl goal_th) ^ "\n");
           failwith "PI_ACCEPT"))) (asl,w)
     with e ->
       (print_string ("PI_FAILED: " ^ Printexc.to_string e ^ "\n");
        print_string ("PI_GOAL: " ^ string_of_term w ^ "\n");
        ALL_TAC (asl,w)) in
   let prove_eq =
     MATCH_MP_TAC instEq THEN
     REPEAT CONJ_TAC THENL
      [ (CONV_TAC NUM_REDUCE_CONV) ORELSE (fun g -> print_string "PEQ1\n"; ALL_TAC g) ;
        (CONV_TAC NUM_REDUCE_CONV) ORELSE (fun g -> print_string "PEQ2\n"; ALL_TAC g) ;
        (CONV_TAC NUM_REDUCE_CONV) ORELSE (fun g -> print_string "PEQ3\n"; ALL_TAC g) ;
        (ac_accept nc162) ORELSE (fun g -> print_string "PEQ4\n"; ALL_TAC g) ;
        (ac_accept nc198) ORELSE (fun g -> print_string "PEQ5\n"; ALL_TAC g) ;
        (ac_accept nc232) ORELSE (fun g -> print_string "PEQ6\n"; ALL_TAC g) ;
        (ac_accept nc92) ORELSE (fun g -> print_string "PEQ7\n"; ALL_TAC g) ;
        (ac_accept n47) ORELSE (fun g -> print_string "PEQ8\n"; ALL_TAC g) ;
        ((MATCH_MP_TAC NSUM_EQ_0 THEN X_GEN_TAC `j:num` THEN
          REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN
          MATCH_MP_TAC (SPEC `j:num` th37) THEN ASM_REWRITE_TAC[])
         ORELSE (fun g -> print_string "PEQ9\n"; ALL_TAC g)) ;
        prove_pi ] in
   let prove_bound =
     try
       let hfull = REWRITE_RULE[ADD1] (MATCH_MP (ISPECL [a;b;m;n;i;ip] PARTIAL_SUM_BOUND) th2) in
       MATCH_MP_TAC (ISPECL [bexp;h0t;l0t;pt] P_TOTAL_BOUND) THEN
       REPEAT CONJ_TAC THENL
        [ CONV_TAC NUM_REDUCE_CONV ;
          MATCH_ACCEPT_TAC th39 ;
          MATCH_ACCEPT_TAC th40 ;
          MATCH_ACCEPT_TAC hfull ]
     with e -> (print_string ("BOUND_EXN: " ^ Printexc.to_string e ^ "\n"); ALL_TAC) in
   let prove_cs6 =
     (MATCH_MP_TAC instC THEN
      CONJ_TAC THENL
       [ MATCH_ACCEPT_TAC (ASSUME eqtm) ;
         MATCH_ACCEPT_TAC (ASSUME boundtm) ])
     ORELSE (fun g -> print_string "CS6_FAILED\n"; ALL_TAC g) in
   let prove_cg =
     (MATCH_MP_TAC NSUM_EQ_0 THEN X_GEN_TAC `j:num` THEN
      REWRITE_TAC[IN_ELIM_THM] THEN DISCH_TAC THEN BETA_TAC THEN
      MATCH_MP_TAC (ISPECL [m; n; i; `j:num`] C4_PREFIX_INDEX) THEN
      CONJ_TAC THENL
       [ MATCH_ACCEPT_TAC th2 ;
         (SUBGOAL_THEN `!k:num. k < MIN (i + 1) m - ((i + 1) - n) - i' ==> k < MIN (i + 1) m - ((i + 1) - n)`
           (fun th -> MATCH_MP_TAC (SPEC `j:num` th) THEN ASM_REWRITE_TAC[]) THEN
          REPEAT GEN_TAC THEN ARITH_TAC) ])
     ORELSE (fun g -> print_string "CG_FAILED\n"; ALL_TAC g) in
   let final_close =
     (fun (asl,w) ->
        let h0e = REWRITE_RULE[(ASSUME cs6tm); MULT_CLAUSES; ADD_CLAUSES] (ASSUME eqtm) in
        let ce1 = prove (mk_eq (bexp, bt), CONV_TAC NUM_REDUCE_CONV) in
        let ce2 = prove (mk_eq (b2exp, b2t), CONV_TAC NUM_REDUCE_CONV) in
        let heq = REWRITE_RULE[ce1; ce2] h0e in
        let rw = REWRITE_CONV[(ASSUME cgtm); MULT_CLAUSES; ADD_CLAUSES] w in
        let w2 = rhs (concl rw) in
        let aA = lhs (concl heq) and bB = rhs (concl heq) in
        let bp = lhs w2 and ap = rhs w2 in
        let (_,tbp) = rnorm bp and (_,tbB) = rnorm bB in
        let hBA = TRANS tbp (SYM tbB) in
        let (_,taA) = rnorm aA and (_,tap) = rnorm ap in
        let hAA = TRANS taA (SYM tap) in
        let thm = TRANS hBA (TRANS (SYM heq) hAA) in
        MATCH_ACCEPT_TAC (EQ_MP (SYM rw) thm) (asl,w))
     ORELSE (fun g -> print_string "FINAL_FAILED\n"; ALL_TAC g) in
   (SUBGOAL_THEN eqtm ASSUME_TAC THENL
     [ prove_eq ;
       SUBGOAL_THEN boundtm ASSUME_TAC THENL
        [ prove_bound ;
          SUBGOAL_THEN cs6tm ASSUME_TAC THENL
           [ prove_cs6 ;
             SUBGOAL_THEN cgtm ASSUME_TAC THENL
              [ prove_cg ; final_close ] ] ] ]) (asl,w)
   with e ->
     (print_string ("TOTAL_TAC_EXN: " ^ Printexc.to_string e ^ "\n"); ALL_TAC (asl,w)) in
 let modc = mk_const ("MOD", []) in
 let divc = mk_const ("DIV", []) in
 let mkbin c a b = mk_comb (mk_comb (c,a), b) in
 fun (asl,w) ->
"####,
            $lead,
            r####"   let _,body = strip_exists w in
   let conjs = conjuncts body in
   let bt  = lhs (el 0 conjs) in
   let b2t = lhs (el 1 conjs) in
   let b3t = lhs (el 2 conjs) in
   let cint = rhs (el 3 conjs) in
   let pt  = rhs (el 4 conjs) in
   let s4t = lhand (rhs (el 5 conjs)) in
   let s5t = lhand (rhs (el 6 conjs)) in
   let s6t = lhand (rhs (el 7 conjs)) in
   let ct  = rand (rand (rhs (el 7 conjs))) in
   let plusc = rator (rator cint) in
   let l0t = rand cint in
   let h0t = rand (lhand cint) in
   let pmt = mkbin modc pt bt in
   let pht = mkbin divc pt bt in
   let k1t = mkbin divc (mkbin plusc l0t pmt) bt in
   let mth = ISPECL
     [bt;b2t;b3t;h0t;l0t;pt;s4t;s5t;s6t;ct;pmt;pht;k1t] MADD_PASS_CARRIES in
   let antecedent = fst (dest_imp (concl mth)) in
   let totaltm = el 8 (conjuncts antecedent) in
   let boundproof v =
     MATCH_MP_TAC
       (ARITH_RULE `(x:num) < 2 EXP 64 /\ 2 EXP 64 = 18446744073709551616
                    ==> x < 18446744073709551616`) THEN
     CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC (ISPEC v VAL_BOUND_64) ; CONV_TAC NUM_REDUCE_CONV ] in
   let split_tac th =
     match sft_opt with
     | None -> (fun g -> print_string "SPLIT_LEMMA_UNAVAILABLE\n"; ALL_TAC g)
     | Some sft ->
         MATCH_MP_TAC (ISPECL
            [bt;b2t;b3t;h0t;l0t;pt;s4t;s5t;s6t;ct;pmt;k1t] sft) THEN
         REPEAT CONJ_TAC THENL
          [ CONV_TAC NUM_REDUCE_CONV ;
            CONV_TAC NUM_REDUCE_CONV ;
            CONV_TAC NUM_REDUCE_CONV ;
            REFL_TAC ;
            REFL_TAC ;
            boundproof (rand s4t) ;
            MATCH_ACCEPT_TAC (ASSUME `l0 < 2 EXP 64`) ;
            MATCH_ACCEPT_TAC th ] in
   let fallback = SUBGOAL_THEN totaltm (fun th ->
       MATCH_MP_TAC mth THEN REPEAT CONJ_TAC THENL
        [ CONV_TAC NUM_REDUCE_CONV ; CONV_TAC NUM_REDUCE_CONV ; CONV_TAC NUM_REDUCE_CONV ;
          MATCH_ACCEPT_TAC (CONJUNCT1 (MATCH_MP (SPECL [pt;bt] DIVISION)
            (ARITH_RULE `~(18446744073709551616 = 0)`))) ;
          ALL_TAC ;
          boundproof (rand s4t) ; boundproof (rand s5t) ; boundproof (rand s6t) ;
          MATCH_ACCEPT_TAC th ]) in
   let one = SUBGOAL_THEN totaltm (fun th ->
       MATCH_MP_TAC mth THEN REPEAT CONJ_TAC THENL
        [ CONV_TAC NUM_REDUCE_CONV ; CONV_TAC NUM_REDUCE_CONV ; CONV_TAC NUM_REDUCE_CONV ;
          MATCH_ACCEPT_TAC (CONJUNCT1 (MATCH_MP (SPECL [pt;bt] DIVISION)
            (ARITH_RULE `~(18446744073709551616 = 0)`))) ;
          (split_tac th ORELSE (fun g -> print_string "SPLIT_STEP_FAILED\n"; ALL_TAC g)) ;
          boundproof (rand s4t) ; boundproof (rand s5t) ; boundproof (rand s6t) ;
          MATCH_ACCEPT_TAC th ]) in
   ((one ORELSE fallback) THEN
    (total_tac ORELSE (fun g -> print_string "TOTAL_TAC_FAILED\n"; ALL_TAC g))) (asl,w)"####,
            $tail,
        )
    };
}

/// The rendered pass-carries closing tactic (a HOL Light tactic expression).
///
/// Compiled in from the programme's verified closing; never read from disk.
///
/// XCII.505: this is the original closing, byte-identical to the pre-`540b5ac`
/// text.  The fail-closed `try ... with` diagnostic wrapper lives in
/// [`PASS_CLOSE_TACTIC_DIAGNOSTIC`] and is selected only for the substituted-
/// address shape, so the standard `madd`, the xor-only substitutions and every
/// schedule variant keep these exact bytes.
pub const PASS_CLOSE_TACTIC: &str = pass_close_tactic!("", ")\n");

/// The fail-closed **diagnostic** form of the closing (XCII.505).
///
/// It is [`PASS_CLOSE_TACTIC`] with the terminal extraction wrapped in
/// `try ... with e -> print_string "TOTAL_GOAL_NOT_TERMINAL: ..."; ALL_TAC`,
/// which reports a non-terminal goal instead of crashing.  It is emitted only
/// when the decoded two-operand address rewrite is present (the substituted-
/// address shape); every other shape uses the original constant so its answer
/// bytes are unchanged.
pub const PASS_CLOSE_TACTIC_DIAGNOSTIC: &str = pass_close_tactic!(
    "   try\n",
    "\n   with e ->\n     (print_string (\"TOTAL_GOAL_NOT_TERMINAL: \" ^ Printexc.to_string e ^ \"\\n\");\n      ALL_TAC (asl,w)))\n"
);

/// Splice [`PASS_CLOSE_TACTIC`] onto an assembled `--mode answer` payload.
///
/// The assembled payload is `(\n<support>\n<try-wrapped candidate>)\n`; the
/// final `)\n` is replaced with `\nTHEN\n<tactic>\n)\n`.  If the payload does
/// not carry that closing form the input is returned unchanged, so a caller
/// that reaches this on an unexpected shape leaves the residual observable
/// rather than emitting a malformed answer.
pub fn append_to_assembled_answer(answer: String, diagnostic: bool) -> String {
    // XCII.505: the diagnostic (`try ... with`) closing is emitted only for the
    // substituted-address shape; every other shape uses the original closing so
    // the accepted answer bytes are preserved.
    let tactic = if diagnostic {
        PASS_CLOSE_TACTIC_DIAGNOSTIC
    } else {
        PASS_CLOSE_TACTIC
    };
    match answer.strip_suffix(")\n") {
        Some(prefix) => format!("{prefix}\nTHEN\n{tactic}\n)\n"),
        None => answer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closing_is_compiled_in_and_fail_closed() {
        for marker in [
            "MADD_PASS_CARRIES",
            "TOTAL_EQ",
            "CS6_ZERO",
            "SPLIT_GENERIC",
            "findshape",
            "HYP_NOT_FOUND",
            "PI_FAILED",
            "TOTAL_TAC_FAILED",
            "SPLIT_LEMMA_EXN",
        ] {
            assert!(
                PASS_CLOSE_TACTIC.contains(marker),
                "the compiled-in closing lacks the fail-closed marker {marker}"
            );
        }
        assert!(
            !PASS_CLOSE_TACTIC.contains(".bench"),
            "the compiled-in closing reads a benchmark path"
        );
    }

    /// XCII.505: the original closing (used for the standard `madd`, the
    /// xor-only substitutions and every schedule variant) carries no fail-closed
    /// wrapper; the diagnostic form is the same tactic with the wrapper added.
    #[test]
    fn the_diagnostic_closing_is_the_wrapped_original() {
        assert!(
            !PASS_CLOSE_TACTIC.contains("TOTAL_GOAL_NOT_TERMINAL"),
            "the original closing must not carry the diagnostic wrapper"
        );
        assert!(
            PASS_CLOSE_TACTIC_DIAGNOSTIC.contains("TOTAL_GOAL_NOT_TERMINAL"),
            "the diagnostic closing must carry the fail-closed wrapper"
        );
        // The two forms differ only by the wrapper, so the diagnostic is the
        // original with `try` inserted after the goal destructuring and the
        // `with e -> ...` handler appended.  The tail anchor includes the unique
        // `TOTAL_TAC_FAILED` context because `(asl,w))` occurs earlier in the
        // tactic as well.
        assert_eq!(
            PASS_CLOSE_TACTIC_DIAGNOSTIC,
            PASS_CLOSE_TACTIC
                .replacen(
                    "fun (asl,w) ->\n   let _,body = strip_exists w in",
                    "fun (asl,w) ->\n   try\n   let _,body = strip_exists w in",
                    1,
                )
                .replacen(
                    "(fun g -> print_string \"TOTAL_TAC_FAILED\\n\"; ALL_TAC g))) (asl,w))\n",
                    "(fun g -> print_string \"TOTAL_TAC_FAILED\\n\"; ALL_TAC g))) (asl,w)\n   with e ->\n     (print_string (\"TOTAL_GOAL_NOT_TERMINAL: \" ^ Printexc.to_string e ^ \"\\n\");\n      ALL_TAC (asl,w)))\n",
                    1,
                )
        );
    }

    #[test]
    fn the_splice_replaces_the_final_close_paren() {
        let assembled = "(\nsupport\n(fun g -> g)\n)\n";
        let spliced = append_to_assembled_answer(assembled.to_string(), false);
        assert!(
            spliced.contains("(fun g -> g)\n\nTHEN\n"),
            "the splice inserts THEN between the wrapper and the closing"
        );
        assert!(
            spliced.ends_with(&format!("{PASS_CLOSE_TACTIC}\n)\n")),
            "the splice closes the outer parenthesis after the tactic"
        );
        // XCII.505: the diagnostic form is selected only when requested.
        let diagnostic = append_to_assembled_answer(assembled.to_string(), true);
        assert!(
            diagnostic.ends_with(&format!("{PASS_CLOSE_TACTIC_DIAGNOSTIC}\n)\n")),
            "the diagnostic splice closes with the wrapped tactic"
        );
        assert!(!diagnostic.contains(&format!("{PASS_CLOSE_TACTIC}\n)\n")));
        // A payload that does not carry the assembled closing form is returned
        // unchanged, so an unexpected shape stays observable rather than broken.
        assert_eq!(append_to_assembled_answer("x".to_string(), false), "x");
        assert_eq!(append_to_assembled_answer("x".to_string(), true), "x");
    }
}
