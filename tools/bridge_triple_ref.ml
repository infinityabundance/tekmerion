(* ========================================================================= *)
(* bridge_triple_ref.ml -- the reusable reference-function route for tripling.*)
(*                                                                           *)
(* The additive reference route (`ref_add' / ADD_REF_VAL, tools/bridge.ml)    *)
(* needs both inputs below the modulus.  A tripling postcondition is          *)
(* UNGUARDED: `bignum_from_memory (z,L) s = (3 * n) MOD p' for every          *)
(* `n < 2^(64*L)'.  So the additive route cannot be applied to `n' directly:  *)
(* `ref_add pw p p = p', not `0', once `n >= p'.                             *)
(*                                                                           *)
(* For a *high* modulus, `2^(W-1) <= p' (true for p256, p256k1, p384 and sm2; *)
(* FALSE for p521, which is the sparse special case this file does not        *)
(* address), every `x < 2^W' satisfies `x < 2*p'.  Hence a single conditional *)
(* subtraction normalises the input into `x MOD p':                          *)
(*                                                                           *)
(*   ref_norm pw x = if word_ule pw x then word_sub x pw else x               *)
(*   val(ref_norm pw x) = val x MOD val pw                          (high p)  *)
(*                                                                           *)
(* After that the already-proven `ref_add' composes twice:                    *)
(*                                                                           *)
(*   n            = ref_norm pw x                                            *)
(*   ref_triple pw x = ref_add pw (ref_add pw n n) n                          *)
(*   val(ref_triple pw x) = (3 * val x) MOD val pw                  (high p)   *)
(*                                                                           *)
(* Every lemma below is a pure consequence of ADD_REF_VAL (tools/bridge.ml)   *)
(* plus num/MOD arithmetic.  `tools/bridge.ml' is not edited; this file is    *)
(* inlined after it, so `ref_add' and ADD_REF_VAL are already in scope.       *)
(*                                                                           *)
(* Type annotations: ppltac's `SPECL' does no type instantiation (unlike       *)
(* `ISPECL'), so every term supplied to it below carries its `:W word' type.  *)
(* ========================================================================= *)

(* ------------------------------------------------------------------------- *)
(* One conditional subtraction normalises a high-modulus input.              *)
(* ------------------------------------------------------------------------- *)

let ref_norm = new_definition
 `ref_norm (pw:W word) (x:W word) =
    if word_ule pw x then word_sub x pw else x`;;

(* 2 EXP n = 2 * 2 EXP (n - 1) for n >= 1: the factor that turns the high-    *)
(* modulus bound `2^(W-1) <= p' into `x < 2*p'.                              *)
let EXP_HALF = prove
 (`!n. 1 <= n ==> 2 EXP n = 2 * 2 EXP (n - 1)`,
  REPEAT STRIP_TAC THEN
  SUBGOAL_THEN `2 EXP n = 2 EXP ((n - 1) + 1)`
    (fun th -> REWRITE_TAC[th]) THENL
   [ AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[EXP_ADD; EXP_1] THEN ARITH_TAC);;

let REF_NORM_VAL = prove
 (`!(pw:W word) (x:W word).
       0 < val pw /\ 2 EXP (dimindex(:W) - 1) <= val pw
       ==> val(ref_norm pw x) = val x MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `2 EXP dimindex(:W) = 2 * 2 EXP (dimindex(:W) - 1)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC EXP_HALF THEN
     ACCEPT_TAC (ISPEC `(:W)` DIMINDEX_GE_1) ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(x:W word) < 2 EXP dimindex(:W)` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_BOUND] ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(x:W word) < 2 * val(pw:W word)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[ref_norm; WORD_ULE] THEN
  ASM_CASES_TAC `val(pw:W word) <= val(x:W word)` THENL
   [ ASM_REWRITE_TAC[] THEN
     REWRITE_TAC[VAL_WORD_SUB_CASES] THEN ASM_REWRITE_TAC[] THEN
     CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN
     REWRITE_TAC[MULT_CLAUSES] THEN
     CONJ_TAC THENL [ ASM_ARITH_TAC ; ASM_ARITH_TAC ] ;
     ASM_REWRITE_TAC[] THEN
     CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* The two-step composition: (2*(x MOD p) MOD p + x MOD p) MOD p = (3*x) MOD p.*)
(* ------------------------------------------------------------------------- *)

let TRIPLE_MOD_ADD = prove
 (`!p a:num.
      (((a MOD p) + (a MOD p)) MOD p + (a MOD p)) MOD p = (3 * a) MOD p`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `((a MOD p) + (a MOD p)) MOD p = (a + a) MOD p`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`a:num`;`a:num`;`p:num`] MOD_ADD_MOD) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(((a + a) MOD p) + (a MOD p)) MOD p = ((a + a) + a) MOD p`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`a+a:num`;`a:num`;`p:num`] MOD_ADD_MOD) ; ALL_TAC ] THEN
  SUBGOAL_THEN `(3 * a:num) = ((a + a) + a)` SUBST1_TAC THENL
   [ ARITH_TAC ; REFL_TAC ]);;

(* ------------------------------------------------------------------------- *)
(* The reference triple, and the lemma that carries its MOD.                 *)
(* ------------------------------------------------------------------------- *)

let ref_triple = new_definition
 `ref_triple (pw:W word) (x:W word) =
    ref_add pw (ref_add pw (ref_norm pw x) (ref_norm pw x)) (ref_norm pw x)`;;

let TRIPLE_REF_VAL = prove
 (`!(pw:W word) (x:W word).
       0 < val pw /\ 2 EXP (dimindex(:W) - 1) <= val pw
       ==> val(ref_triple pw x) = (3 * val x) MOD val pw`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `val(ref_norm (pw:W word) (x:W word)) =
    val(x:W word) MOD val(pw:W word)` ASSUME_TAC THENL
   [ MATCH_MP_TAC REF_NORM_VAL THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `val(ref_norm (pw:W word) (x:W word)) < val(pw:W word)`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(ref_add (pw:W word) (ref_norm (pw:W word) (x:W word))
                                   (ref_norm (pw:W word) (x:W word))) =
    (val(ref_norm (pw:W word) (x:W word)) +
     val(ref_norm (pw:W word) (x:W word))) MOD val(pw:W word)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC
       (SPECL [`(pw:W word)`;
               `ref_norm (pw:W word) (x:W word)`;
               `ref_norm (pw:W word) (x:W word)`] ADD_REF_VAL) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(ref_add (pw:W word) (ref_norm (pw:W word) (x:W word))
                                   (ref_norm (pw:W word) (x:W word))) <
    val(pw:W word)`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(ref_add (pw:W word)
               (ref_add (pw:W word) (ref_norm (pw:W word) (x:W word))
                                        (ref_norm (pw:W word) (x:W word)))
               (ref_norm (pw:W word) (x:W word))) =
    (val(ref_add (pw:W word) (ref_norm (pw:W word) (x:W word))
                             (ref_norm (pw:W word) (x:W word))) +
     val(ref_norm (pw:W word) (x:W word))) MOD val(pw:W word)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC
       (SPECL [`(pw:W word)`;
               `ref_add (pw:W word) (ref_norm (pw:W word) (x:W word))
                                   (ref_norm (pw:W word) (x:W word))`;
               `ref_norm (pw:W word) (x:W word)`] ADD_REF_VAL) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[ref_triple] THEN
  ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[TRIPLE_MOD_ADD] THEN REFL_TAC);;

(* the same statement for a modulus supplied as a numeral *)
let TRIPLE_REF_VAL_WORD = prove
 (`!p (x:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ 2 EXP (dimindex(:W) - 1) <= p
       ==> val(ref_triple (word p : W word) x) = (3 * val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word p : W word) = p` ASSUME_TAC THENL
   [ REWRITE_TAC[VAL_WORD] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  FIRST_ASSUM(fun th ->
    MATCH_MP_TAC (REWRITE_RULE[th]
      (SPECL [`(word p : W word)`; `(x:W word)`] TRIPLE_REF_VAL))) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* Entry point: postcondition `(3 * B) MOD p = written', unguarded.           *)
(*                                                                           *)
(* Mirror of BRIDGE_ADD_REF_TAC, but the spec side is a product by 3 rather   *)
(* than a sum, so the operand is one digit sum and TRIPLE_REF_VAL_WORD carries *)
(* the MOD.  The three numeric antecedents (0 < p, p < 2^W, 2^(W-1) <= p) are *)
(* discharged by computation exactly as the add tactic discharges its two.    *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_TRIPLE_REF_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (prod,p) = dest_binop `(MOD):num->num->num` lhs in
    let (_,b) = dest_binop `(*):num->num->num` prod in
    let (bw,thb) = BRIDGE_WORD_OF_DIGITS b in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of bw)) in
    let lem = SPECL [p; bw] (INST_TYPE [wt,`:W`] TRIPLE_REF_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 3 then
      failwith "BRIDGE_TRIPLE_REF_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let s3 = prove(List.nth ants 2,
      CONV_TAC(LAND_CONV(ONCE_DEPTH_CONV DIMINDEX_CONV THENC
                         NUM_REDUCE_CONV) THENC NUM_LE_CONV)) in
    let rth = MP lem (end_itlist CONJ [s1; s2; s3]) in
    let rth = SYM (REWRITE_RULE[thb] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_triple; ref_norm; ref_add;
                     LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_TAC expand) (asl,w));;
