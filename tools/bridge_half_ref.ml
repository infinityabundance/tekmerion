(* ========================================================================= *)
(* bridge_half_ref.ml -- the reusable reference-function route for halving.  *)
(*                                                                           *)
(* The `bignum_half' spec is  bignum(z) = (inverse_mod p 2 * n) MOD p  with  *)
(* `n < p'.  The machine computes                                              *)
(*                                                                           *)
(*   h = (n + (if ODD n then p else 0)) DIV 2                                 *)
(*                                                                           *)
(* exactly (a masked add of the full modulus, then a one-word shift).  The    *)
(* already-proven HALF_RESIDUE (tools/bridge_half.ml) shows                  *)
(*                                                                           *)
(*   h = (n * ((p+1) DIV 2)) MOD p                                            *)
(*                                                                           *)
(* and, for odd p, INVERSE_MOD_2 below shows (p+1) DIV 2 = inverse_mod p 2.   *)
(*                                                                           *)
(* The reference function models the machine *bit for bit*.  A naive         *)
(* `word_ushr (word_add x p) 1' is NOT faithful when p is close to 2^W        *)
(* (p256, p384): the sum `n + p' can exceed 2^W, the carry word the machine   *)
(* keeps is dropped by a W-bit `word_add', and the shifted result is off by   *)
(* 2^(W-1).  The faithful single-word model shifts first and adds half the    *)
(* modulus under the low-bit mask:                                            *)
(*                                                                           *)
(*   ref_half pw x =                                                          *)
(*     word_add (word_ushr x 1)                                               *)
(*       (word_and (word_neg (word_and x (word 1)))                           *)
(*                 (word_add (word_ushr pw 1) (word 1)))                      *)
(*                                                                           *)
(* For odd p this equals (x + m*p) DIV 2 as a W-bit word for EVERY x (the     *)
(* machine's discarded carry cancels), so the SAT finish is a straight         *)
(* word-equation with no `2^(W-1) <= p' assumption and no special case for    *)
(* the sparse p521 (whose p sits far below 2^W).  The `val x < p' guard is     *)
(* what HALF_REF_VAL_WORD needs to place the result back below p.             *)
(*                                                                           *)
(* Every lemma below is a pure consequence of the word/MOD library and        *)
(* HALF_RESIDUE.  `tools/bridge.ml' and `tools/bridge_half.ml' are not edited;*)
(* this file is inlined after both, so `ref_add'/`ADD_REF_VAL'/`HALF_RESIDUE' *)
(* are already in scope.                                                      *)
(*                                                                           *)
(* Type annotations: `SPECL' does no type instantiation, so every term given  *)
(* to it carries its `:W word' type.                                          *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* Halving the modulus: 2 * (m DIV 2) + 1 = m for odd m, and 2 * (m DIV 2)   *)
(* = m for even m.  These are the only division facts the value lemma needs.  *)
(* ------------------------------------------------------------------------- *)

let DIV2_EVEN = prove
 (`!m:num. EVEN m ==> 2 * (m DIV 2) = m`,
  GEN_TAC THEN REWRITE_TAC[EVEN_EXISTS] THEN
  DISCH_THEN(CHOOSE_THEN SUBST1_TAC) THEN
  SUBGOAL_THEN `(2 * m') DIV 2 = m'` SUBST1_TAC THENL
   [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `0` THEN
     REWRITE_TAC[MULT_CLAUSES] THEN CONJ_TAC THENL [ARITH_TAC; ARITH_TAC] ;
     REFL_TAC ]);;

let DIV2_ODD_ADD = prove
 (`!m:num. ODD m ==> 2 * (m DIV 2) + 1 = m`,
  GEN_TAC THEN REWRITE_TAC[ODD_EXISTS] THEN
  DISCH_THEN(CHOOSE_THEN SUBST1_TAC) THEN
  SUBGOAL_THEN `(SUC (2 * m')) DIV 2 = m'` SUBST1_TAC THENL
   [ MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `1` THEN
     CONJ_TAC THENL [ARITH_TAC; ARITH_TAC] ;
     ARITH_TAC ]);;

let ODD_POS = prove
 (`!n:num. ODD n ==> 0 < n`,
  GEN_TAC THEN REWRITE_TAC[LT_NZ] THEN DISCH_TAC THEN
  DISCH_TAC THEN UNDISCH_TAC `ODD (n:num)` THEN ASM_REWRITE_TAC[ODD]);;

(* ------------------------------------------------------------------------- *)
(* The inverse of 2 modulo an odd prime is (p+1) DIV 2.                       *)
(* ------------------------------------------------------------------------- *)

let INVERSE_MOD_2 = prove
 (`!p:num. ODD p /\ 1 < p ==> inverse_mod p 2 = (p + 1) DIV 2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `EVEN (p + 1)` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `p:num` ODD_EXISTS) THEN ASM_REWRITE_TAC[] THEN
     REPEAT STRIP_TAC THEN
     SUBGOAL_THEN `p + 1 = 2 * (m + 1)` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[EVEN_DOUBLE] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `(p + 1) MOD 2 = 0` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[GSYM EVEN_MOD] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 * ((p + 1) DIV 2) = p + 1` ASSUME_TAC THENL
   [ MP_TAC (ISPECL [`p + 1`; `2`] DIVISION_0) THEN
     REWRITE_TAC[ASSUME `(p + 1) MOD 2 = 0`] THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  MATCH_MP_TAC INVERSE_MOD_UNIQUE THEN
  ASM_REWRITE_TAC[] THEN
  CONJ_TAC THENL
   [ REWRITE_TAC[CONG] THEN
     SUBGOAL_THEN `(p + 1) MOD p = 1` SUBST1_TAC THENL
      [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
        CONJ_TAC THENL [ARITH_TAC; ASM_ARITH_TAC] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `1 MOD p = 1` SUBST1_TAC THENL
      [ MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ; REFL_TAC ] ;
     CONJ_TAC THENL
      [ MATCH_MP_TAC(ARITH_RULE `2 * x <= p + 1 ==> x <= p`) THEN
        REWRITE_TAC[DIV_MUL_LE] ;
        DISCH_TAC THEN FIRST_X_ASSUM(MP_TAC o CONJUNCT1) THEN ASM_ARITH_TAC ] ]);;

(* ------------------------------------------------------------------------- *)
(* Value of the masked half-modulus.  `word_and x (word 1)' is the low bit,  *)
(* `word_neg' turns it into an all-ones mask, and the mask AND preserves or  *)
(* zeroes the operand.                                                       *)
(* ------------------------------------------------------------------------- *)

(* word_neg(word 1) is the all-ones mask: it is word_not(word 0). *)
let AND_NEG_ONE = prove
 (`!q:W word. word_and (word_neg (word 1:W word)) q = q`,
  GEN_TAC THEN
  SUBGOAL_THEN `word_neg (word 1:W word) = word_not (word 0:W word)`
    SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NEG_1; VAL_WORD_NOT; VAL_WORD_0; SUB_0] ;
     REWRITE_TAC[WORD_AND_NOT0] ]);;

let VAL_AND_NEG_LSB = prove
 (`!x (q:W word).
      val(word_and (word_neg (word_and x (word 1))) q) =
      (if bit 0 x then val q else 0)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[WORD_AND_1] THEN
  ASM_CASES_TAC `bit 0 (x:W word)` THENL
   [ ASM_REWRITE_TAC[COND_CLAUSES; AND_NEG_ONE] ;
     ASM_REWRITE_TAC[COND_CLAUSES; WORD_NEG_0; WORD_AND_0; VAL_WORD_0] ]);;

(* val(word_add (word_ushr (word p) 1) (word 1)) = p DIV 2 + 1, for odd p. *)
let VAL_HALF_PW = prove
 (`!p:num. ODD p /\ p < 2 EXP dimindex(:W)
     ==> val(word_add (word_ushr (word p : W word) 1) (word 1)) = p DIV 2 + 1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `0 < p` ASSUME_TAC THENL
   [ MATCH_MP_TAC ODD_POS THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[VAL_WORD_ADD; VAL_WORD_USHR; VAL_WORD_1; EXP_1] THEN
  SUBGOAL_THEN `p DIV 2 + 1 < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [ SUBGOAL_THEN `p DIV 2 + 1 <= p` ASSUME_TAC THENL
      [ MATCH_MP_TAC(ARITH_RULE `2 * x <= p /\ 1 <= p ==> x + 1 <= p`) THEN
        CONJ_TAC THENL [ REWRITE_TAC[DIV_MUL_LE] ; ASM_ARITH_TAC ] ;
        ALL_TAC ] THEN
     ASM_ARITH_TAC ;
     MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ]);;

(* ------------------------------------------------------------------------- *)
(* The reference half, and the lemma that carries the MOD.                    *)
(* ------------------------------------------------------------------------- *)

let ref_half = new_definition
 `ref_half (pw:W word) (x:W word) =
    word_add (word_ushr x 1)
      (word_and (word_neg (word_and x (word 1)))
                (word_add (word_ushr pw 1) (word 1)))`;;

let HALF_REF_VAL_WORD = prove
 (`!p (x:W word).
       0 < p /\ ODD p /\ 1 < p /\ p < 2 EXP dimindex(:W) /\ val x < p
       ==> val(ref_half (word p : W word) x)
           = (inverse_mod p 2 * val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `val(word_add (word_ushr (word p : W word) 1) (word 1))
                = p DIV 2 + 1` ASSUME_TAC THENL
   [ MATCH_MP_TAC VAL_HALF_PW THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(word_and (word_neg (word_and (x:W word) (word 1)))
        (word_add (word_ushr (word p : W word) 1) (word 1)))
    = (if ODD(val (x:W word)) then p DIV 2 + 1 else 0)` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_AND_NEG_LSB] THEN ASM_REWRITE_TAC[BIT_LSB] ;
     ALL_TAC ] THEN
  REWRITE_TAC[ref_half; VAL_WORD_ADD; VAL_WORD_USHR; EXP_1] THEN
  ASM_REWRITE_TAC[] THEN
  (* The `(x:W word)' annotations are load-bearing: without them each
     quotation invents a fresh `val' type variable and the case splits and
     subgoals stop sharing the goal's `val (x:W word)'. *)
  SUBGOAL_THEN
   `2 * (val (x:W word) DIV 2 +
         (if ODD(val (x:W word)) then p DIV 2 + 1 else 0))
    = val (x:W word) + (if ODD(val (x:W word)) then p else 0)`
    ASSUME_TAC THENL
   [ ASM_CASES_TAC `ODD(val (x:W word))` THEN ASM_REWRITE_TAC[] THENL
      [ SUBGOAL_THEN `2 * (val (x:W word) DIV 2) + 1 = val (x:W word)`
          ASSUME_TAC THENL
         [ MATCH_MP_TAC DIV2_ODD_ADD THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        SUBGOAL_THEN `2 * (p DIV 2) + 1 = p` ASSUME_TAC THENL
         [ MATCH_MP_TAC DIV2_ODD_ADD THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
        SUBGOAL_THEN
         `2 * (val (x:W word) DIV 2 + (p DIV 2 + 1))
          = (2 * (val (x:W word) DIV 2) + 1) + (2 * (p DIV 2) + 1)`
          SUBST1_TAC THENL
         [ ARITH_TAC ; ALL_TAC ] THEN
        ASM_REWRITE_TAC[] ;
        ASM_SIMP_TAC[ADD_CLAUSES] THEN MATCH_MP_TAC DIV2_EVEN THEN
        REWRITE_TAC[GSYM NOT_ODD] THEN ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `val (x:W word) DIV 2 +
    (if ODD(val (x:W word)) then p DIV 2 + 1 else 0)
    < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [ SUBGOAL_THEN
      `val (x:W word) + (if ODD(val (x:W word)) then p else 0)
       < 2 * 2 EXP dimindex(:W)`
      ASSUME_TAC THENL
      [ ASM_CASES_TAC `ODD(val (x:W word))` THEN ASM_REWRITE_TAC[] THEN
        ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_LT] THEN
  SUBGOAL_THEN
   `val (x:W word) DIV 2 +
    (if ODD(val (x:W word)) then p DIV 2 + 1 else 0)
    = (val (x:W word) + (if ODD(val (x:W word)) then p else 0)) DIV 2`
    ASSUME_TAC THENL
   [ SUBGOAL_THEN
      `2 * ((val (x:W word) +
             (if ODD(val (x:W word)) then p else 0)) DIV 2)
       = val (x:W word) + (if ODD(val (x:W word)) then p else 0)`
        ASSUME_TAC THENL
      [ MATCH_MP_TAC DIV2_EVEN THEN MATCH_MP_TAC HALF_SUM_EVEN THEN
        ASM_REWRITE_TAC[] ;
        ALL_TAC ] THEN
     ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN
   `(val (x:W word) + (if ODD(val (x:W word)) then p else 0)) DIV 2
    = (val (x:W word) * ((p + 1) DIV 2)) MOD p` ASSUME_TAC THENL
   [ MATCH_MP_TAC HALF_RESIDUE THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN `(p + 1) DIV 2 = inverse_mod p 2` ASSUME_TAC THENL
   [ CONV_TAC SYM_CONV THEN MATCH_MP_TAC INVERSE_MOD_2 THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[] ; ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  ASM_REWRITE_TAC[] THEN
  SUBGOAL_THEN
   `val (x:W word) * inverse_mod p 2 = inverse_mod p 2 * val (x:W word)`
   SUBST1_TAC THENL
   [ REWRITE_TAC[MULT_SYM] ; REFL_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* Entry point: postcondition `(inverse_mod p 2 * B) MOD p = written'.        *)
(*                                                                           *)
(* Mirror of BRIDGE_ADD_REF_TAC.  The spec side is a product by the modular   *)
(* inverse of 2, so the operand is one digit sum B and HALF_REF_VAL_WORD      *)
(* carries the MOD.  The four numeric antecedents (0 < p, ODD p, p < 2^W and  *)
(* the ambient `B < p') are discharged: the first three by computation, the   *)
(* last from the guard hypothesis exactly as the add tactic does.             *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_HALF_REF_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (prod,p) = dest_binop `(MOD):num->num->num` lhs in
    let (_,b) = dest_binop `(*):num->num->num` prod in
    let (bw,thb) = BRIDGE_WORD_OF_DIGITS b in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of bw)) in
    let lem = SPECL [p; bw] (INST_TYPE [wt,`:W`] HALF_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 5 then
      failwith "BRIDGE_HALF_REF_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1, CONV_TAC NUM_REDUCE_CONV) in
    let s3 = prove(List.nth ants 2, CONV_TAC NUM_LT_CONV) in
    let s4 = prove(List.nth ants 3,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_HALF_REF_TAC: missing `B < p' hypothesis" in
    let hlt = REWRITE_RULE[GSYM thb] (bound b) in
    let rth = MP lem (end_itlist CONJ [s1; s2; s3; s4; hlt]) in
    let rth = SYM (REWRITE_RULE[thb] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_half; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_TAC expand) (asl,w));;
