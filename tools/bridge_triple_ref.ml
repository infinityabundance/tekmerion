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

(* ========================================================================= *)
(* The GUARDED route: a canonical input `val x < p' needs no normalisation.  *)
(*                                                                           *)
(* p521 is the sparse special case the unguarded route above does not cover:  *)
(* `2^(W-1) <= p' is FALSE (2^575 > 2^521-1), so `ref_norm'/`TRIPLE_REF_VAL_ *)
(* WORD' cannot be instantiated.  But the p521 tripling is *guarded*:         *)
(*                                                                           *)
(*   n < p_521 ==> bignum_from_memory (z,9) s = (3 * n) MOD p_521            *)
(*                                                                           *)
(* The guard puts the input below p, and `3*p = 3*(2^521-1) < 2^523 << 2^576',*)
(* so the machine never reaches the modulus during the two additions.  The    *)
(* already-proven `ref_add'/`ADD_REF_VAL_WORD' therefore composes TWICE on the *)
(* canonical input, and the residue is carried by MOD arithmetic alone:       *)
(*                                                                           *)
(*   ref_raw pw x = ref_add pw (ref_add pw x x) x        (val x < p)          *)
(*   val(ref_raw pw x) = (3 * val x) MOD val pw                              *)
(* ========================================================================= *)

(* ((a + a) MOD p + a) MOD p = (3*a) MOD p, for a < p.  TRIPLE_MOD_ADD gives  *)
(* the same statement with `a MOD p' in every slot; here the input is already *)
(* reduced, so `a MOD p = a' collapses it to this raw form.                   *)
let RAW_TRIPLE_MOD_ADD = prove
 (`!p a:num. 0 < p /\ a < p
     ==> ((((a + a) MOD p) + a) MOD p) = ((3 * a) MOD p)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `((((a + a) MOD p) + a) MOD p) = (((a + a) + a) MOD p)`
    SUBST1_TAC THENL
   [ SUBGOAL_THEN `a MOD p = a` ASSUME_TAC THENL
      [ MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     FIRST_ASSUM(fun th ->
       MATCH_ACCEPT_TAC (REWRITE_RULE[th]
         (ISPECL [`a + a`; `a:num`; `p:num`] MOD_ADD_MOD))) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `((a + a) + a) = (3 * a:num)` SUBST1_TAC THENL
   [ ARITH_TAC ; REFL_TAC ]);;

(* The raw composition over two `ref_add' steps.  `ref_add' is the same word  *)
(* routine the machine executes; the two `ADD_REF_VAL_WORD' facts are the only *)
(* MOD carriers, and both may assume the input is below p.                    *)
let TRIPLE_RAW_VAL_WORD = prove
 (`!p (x:W word).
       0 < p /\ p < 2 EXP dimindex(:W) /\ val x < p
       ==> val(ref_add (word p : W word) (ref_add (word p : W word) x x) x)
           = (3 * val x) MOD p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN
   `val(ref_add (word p : W word) (x:W word) (x:W word))
    = (val(x:W word) + val(x:W word)) MOD p`
   ASSUME_TAC THENL
   [ MATCH_MP_TAC
       (SPECL [`p:num`; `(x:W word)`; `(x:W word)`] ADD_REF_VAL_WORD) THEN
     ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(ref_add (word p : W word)
                 (ref_add (word p : W word) (x:W word) (x:W word)) (x:W word))
    = (val(ref_add (word p : W word) (x:W word) (x:W word)) + val(x:W word))
      MOD p`
   ASSUME_TAC THENL
   [ SUBGOAL_THEN
      `val(ref_add (word p : W word) (x:W word) (x:W word)) < p` ASSUME_TAC THENL
      [ ASM_REWRITE_TAC[] THEN REWRITE_TAC[MOD_LT_EQ] THEN ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     MATCH_MP_TAC
       (SPECL [`p:num`;
               `ref_add (word p:W word) (x:W word) (x:W word)`;
               `(x:W word)`] ADD_REF_VAL_WORD) THEN
     REPEAT CONJ_TAC THENL
      [ ASM_REWRITE_TAC[] ;
        ASM_REWRITE_TAC[] ;
        FIRST_ASSUM(MATCH_ACCEPT_TAC) ;
        ASM_REWRITE_TAC[] ] ;
     ALL_TAC ] THEN
  POP_ASSUM(fun th -> SUBST1_TAC th) THEN
  POP_ASSUM(fun th -> SUBST1_TAC th) THEN
  MATCH_MP_TAC (ISPECL [`p:num`; `val(x:W word)`] RAW_TRIPLE_MOD_ADD) THEN
  ASM_REWRITE_TAC[]);;

(* ------------------------------------------------------------------------- *)
(* Entry point: guarded postcondition `(3 * B) MOD p = written', val B < p.   *)
(*                                                                           *)
(* Mirror of BRIDGE_TRIPLE_REF_TAC, but the operand is already canonical (the *)
(* `STRIP_TAC' in the emitted post turns the guard `n < p' into the `val B < p' *)
(* hypothesis the raw lemma consumes), so there is no `ref_norm' and the three *)
(* numeric antecedents are `0 < p', `p < 2^W' and the ambient `val B < p'.     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_TRIPLE_RAW_REF_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (prod,p) = dest_binop `(MOD):num->num->num` lhs in
    let (_,b) = dest_binop `(*):num->num->num` prod in
    let (bw,thb) = BRIDGE_WORD_OF_DIGITS b in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of bw)) in
    let lem = SPECL [p; bw] (INST_TYPE [wt,`:W`] TRIPLE_RAW_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 3 then
      failwith "BRIDGE_TRIPLE_RAW_REF_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_TRIPLE_RAW_REF_TAC: missing `B < p' hypothesis" in
    let hlt = REWRITE_RULE[GSYM thb] (bound b) in
    let rth = MP lem (end_itlist CONJ [s1; s2; hlt]) in
    let rth = SYM (REWRITE_RULE[thb] rth) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_add; LET_DEF; LET_END_DEF] THEN
     BRIDGE_FINISH_KEEP_TAC expand) (asl,w));;

(* ------------------------------------------------------------------------- *)
(* The rotation-seed route: the top limb's doubling overflow bit.             *)
(*                                                                           *)
(* `bignum_triple_p521' seeds the dual-carry run with                     *)
(*                                                                           *)
(*   mov m,[x+64]; shl m,54; add m,m; stc; ...; adox d0,m                    *)
(*                                                                           *)
(* The accumulated digit equation for the first ADOX step carries the        *)
(* signed-overflow atom of the `shl;add' doubling as an *uninterpreted*       *)
(* proposition: `ACCUMULATE_ARITH_TAC' keeps `bitval P' where                *)
(*                                                                           *)
(*   P = ival(word_shl n 54) + ival(word_shl n 54) =                          *)
(*       ival(word_add (word_shl n 54) (word_shl n 54))                       *)
(*                                                                           *)
(* and drops the (2^64 <= A) <=> carry equivalences.  BITBLAST cannot         *)
(* evaluate `ival', so the atom is free and the residue stays satisfiable.    *)
(* The human proof fixes it with `overflowbit8lemma' (this is a port of the   *)
(* s2n-bignum text, x86/proofs/bignum_triple_p521.ml), which is the rotation  *)
(* bit under `val n < 2^9'.  We supply the same link here and rewrite the     *)
(* overflow atom to `~(bit 8 n)' in every hypothesis; the bit-blaster then    *)
(* sees `bitval(~(bit 8 n))', which it evaluates by case-splitting, and the   *)
(* dual-carry seed is pinned to the machine's OF.  Rewriting to                *)
(* `1 - bitval(bit 8 n)' instead is NOT equivalent for the close: the        *)
(* blaster treats the bare `bitval(bit 8 n)' as an atom, leaving it free.     *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_DOUBLE_SHIFT_OVERFLOW = prove
 (`!n:int64.
        val n < 2 EXP 9
        ==> (~(ival(word_shl n 54) + ival(word_shl n 54) =
               ival(word_add (word_shl n 54) (word_shl n 54))) <=>
             bit 8 n)`,
  GEN_TAC THEN GEN_REWRITE_TAC LAND_CONV [GSYM UPPER_BITS_ZERO] THEN
  DISCH_THEN(MP_TAC o SPEC `9`) THEN REWRITE_TAC[LE_REFL] THEN DISCH_TAC THEN
  REWRITE_TAC[IVAL_VAL; DIMINDEX_64] THEN CONV_TAC NUM_REDUCE_CONV THEN
  REWRITE_TAC[GSYM INT_OF_NUM_CLAUSES; INT_VAL_WORD_ADD_CASES] THEN
  REWRITE_TAC[WORD_RULE `word_add x x = word_shl x 1`; WORD_SHL_COMPOSE] THEN
  REWRITE_TAC[BIT_WORD_SHL; DIMINDEX_64] THEN CONV_TAC NUM_REDUCE_CONV THEN
  REWRITE_TAC[INT_ARITH `x + x:int < &2 pow 64 <=> ~(&2 pow 63 <= x)`] THEN
  MP_TAC(ISPEC `word_shl (n:int64) 54` MSB_INT_VAL) THEN
  REWRITE_TAC[BIT_WORD_SHL; DIMINDEX_64] THEN CONV_TAC NUM_REDUCE_CONV THEN
  ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
  ASM_REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN INT_ARITH_TAC);;

(* The selected route.  The emitter chooses it from the decoded slice (an     *)
(* `adox' follows a `shl;add' self-doubling seed of the top limb); a slice    *)
(* without that seed keeps `BRIDGE_TRIPLE_RAW_REF_TAC' unchanged.  The        *)
(* tactic also requires the shift-54 atom to be present, so selecting it by   *)
(* mistake fails loudly rather than assuming a fact that is not there.        *)

let rec bridge_triple_seed_var tm =
  match tm with
  | Comb(Comb(Const("word_shl",_),v),s) when is_var v && s = `54` -> Some v
  | Comb(a,b) ->
      (match bridge_triple_seed_var a with
       | Some x -> Some x
       | None -> bridge_triple_seed_var b)
  | Abs(_,b) -> bridge_triple_seed_var b
  | _ -> None;;

let rec bridge_triple_seed_addends t =
  match t with
  | Comb(Comb(Const("+",_),_),_) ->
      bridge_triple_seed_addends (lhand t) @ [rand t]
  | _ -> [t];;

let BRIDGE_TRIPLE_RAW_REF_SEED_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let (lhs,wv) = dest_eq w in
    let (prod,p) = dest_binop `(MOD):num->num->num` lhs in
    let (_,b) = dest_binop `(*):num->num->num` prod in
    let (bw,thb) = BRIDGE_WORD_OF_DIGITS b in
    let (ww,thw) = BRIDGE_WORD_OF_DIGITS wv in
    let wt = bridge_finty (bridge_word_width (type_of bw)) in
    let lem = SPECL [p; bw] (INST_TYPE [wt,`:W`] TRIPLE_RAW_VAL_WORD) in
    let ants = conjuncts (lhand (concl lem)) in
    if List.length ants <> 3 then
      failwith "BRIDGE_TRIPLE_RAW_REF_SEED_TAC: unexpected antecedent shape";
    let s1 = prove(List.nth ants 0, CONV_TAC NUM_LT_CONV) in
    let s2 = prove(List.nth ants 1,
      CONV_TAC(RAND_CONV(RAND_CONV DIMINDEX_CONV) THENC
               RAND_CONV NUM_REDUCE_CONV THENC NUM_LT_CONV)) in
    let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
    let bound tm =
      try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
      with Not_found ->
        failwith "BRIDGE_TRIPLE_RAW_REF_SEED_TAC: missing `B < p' hypothesis" in
    let hlt = REWRITE_RULE[GSYM thb] (bound b) in
    let rth = MP lem (end_itlist CONJ [s1; s2; hlt]) in
    let rth = SYM (REWRITE_RULE[thb] rth) in
    let seed_finish (asl,w) =
      let v =
        match List.find_map (fun (_,th) ->
                bridge_triple_seed_var (concl th)) asl with
        | Some v -> v
        | None -> failwith "BRIDGE_TRIPLE_RAW_REF_SEED_TAC: no word_shl 54 atom" in
      let is_guard th =
        try
          let (l,r) = dest_binop `(<):num->num->bool` (concl th) in
          is_numeral r && free_in v l
        with _ -> false in
      let guard = snd(List.find (fun (_,th) -> is_guard th) asl) in
      let l = lhand (concl guard) in
      let addend =
        List.find (fun t -> free_in v t) (bridge_triple_seed_addends l) in
      let bnd_tm = mk_comb(mk_comb(`(<):num->num->bool`,
                       mk_comb(`val:int64->num`, v)), `2 EXP 9`) in
      let s_tm = mk_comb(mk_comb(`(<=):num->num->bool`, addend), l) in
      let bnd = MP (prove(mk_imp(concl guard, bnd_tm),
                          DISCH_TAC THEN
                          SUBGOAL_THEN s_tm MP_TAC THENL
                           [ARITH_TAC; ASM_ARITH_TAC])) guard in
      let eq = MP (SPEC v BRIDGE_DOUBLE_SHIFT_OVERFLOW) bnd in
      let b8 = rand (concl eq) and p_tm = rand (lhand (concl eq)) in
      let peq = EQ_MP (TAUT (mk_eq(mk_eq(mk_neg p_tm, b8),
                                   mk_eq(p_tm, mk_neg b8)))) eq in
      (RULE_ASSUM_TAC(REWRITE_RULE[peq]) THEN
       BRIDGE_FINISH_KEEP_TAC expand) (asl,w) in
    (ASM_REWRITE_TAC[rth; SYM thw; ref_add; LET_DEF; LET_END_DEF] THEN
     seed_finish) (asl,w));;
