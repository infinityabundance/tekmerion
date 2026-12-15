(* tools/cmadd_m1_library_check.ml -- `cmadd` MIN p n = 1 helpers (XCII.634).
 *
 * The arithmetic lemmas and the single-branch capture tactic added for the
 * `MIN p n = 1` closure.  Inlined after `cmadd_library_check.ml` in emitter
 * source order; kernel-checked with hyps=0, mask=[1,2,3] (XCII.634).  The
 * statement-binding register lists are emitted from the decoded roles.
 *)
let CMADD_ROUTE0_LOW = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * (a MOD 2 EXP (64 * p)))
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `a = a MOD 2 EXP (64 * p) + 2 EXP (64 * p) * (a DIV 2 EXP (64 * p))`
    (LABEL_TAC "HDIV") THENL
   [ MP_TAC (SPECL [`a:num`; `2 EXP (64 * p)`] (CONJUNCT1 DIVISION_SIMP)) THEN
     MESON_TAC[MULT_SYM; ADD_SYM] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * a =
      (d + c * (a MOD 2 EXP (64 * p))) +
      2 EXP (64 * p) * (c * (a DIV 2 EXP (64 * p)))` (LABEL_TAC "HSTEP") THENL
   [ USE_THEN "HDIV" (fun hdiv -> REWRITE_TAC[hdiv] THEN CONV_TAC NUM_RING) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * (a MOD 2 EXP (64 * p)) = b + 2 EXP (64 * p) * carry`
    (LABEL_TAC "HSTEP2") THENL
   [ USE_THEN "HINV" (fun hinv -> ACCEPT_TAC (SYM hinv)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * a =
      b + 2 EXP (64 * p) * (carry + c * (a DIV 2 EXP (64 * p)))`
    SUBST1_TAC THENL
   [ USE_THEN "HSTEP" (fun h1 -> USE_THEN "HSTEP2" (fun h2 ->
       REWRITE_TAC[h1; h2] THEN CONV_TAC NUM_RING)) ;
     ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_MULT_ADD; MOD_LT]);;
let () = Printf.printf "H_CMADD_ROUTE0_LOW_OK\n%!";;
let CMADD_FINAL_LOW = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `d + c * a = b + 2 EXP (64 * p) * carry` SUBST1_TAC THENL
   [ USE_THEN "HINV" (fun h -> ACCEPT_TAC (SYM h)) ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_MULT_ADD; MOD_LT]);;
let () = Printf.printf "H_CMADD_FINAL_LOW_OK\n%!";;
let CMADD_FINAL_HIGH = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) DIV (2 EXP (64 * p)) = carry`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `d + c * a = carry * 2 EXP (64 * p) + b` (LABEL_TAC "H2") THENL
   [ USE_THEN "HINV" (fun h -> REWRITE_TAC[SYM h] THEN CONV_TAC NUM_RING) ; ALL_TAC ] THEN
  MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `b:num` THEN CONJ_TAC THENL
   [ USE_THEN "H2" ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ]);;
let () = Printf.printf "H_CMADD_FINAL_HIGH_OK\n%!";;
let CMADD_WORD_ADD_BITVAL = prove
 (`!x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> word_add x (word (bitval b)) = word (val x + bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ] THEN
  ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_EQ; DIMINDEX_64; MOD_LT]);;
let () = Printf.printf "H_CMADD_WORD_ADD_BITVAL_OK\n%!";;
let CMADD_VAL_WORD_ADD_BITVAL = prove
 (`!x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> val (word_add x (word (bitval b))) = val x + bitval b`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_add x (word (bitval b):int64) = word (val x + bitval b)` (LABEL_TAC "HW") THENL
   [ MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN FIRST_ASSUM ACCEPT_TAC ;
     USE_THEN "HW" (fun hw -> REWRITE_TAC[hw]) THEN
     ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ]);;
let () = Printf.printf "H_CMADD_VAL_WORD_ADD_BITVAL_OK\n%!";;
let CMADD_NE0_OF_GE2 = prove
 (`!x:num. 2 <= x ==> ~(x = 0)`, ARITH_TAC);;
let CMADD_NE0_OF_GE1 = prove
 (`!x:num. 1 <= x ==> ~(x = 0)`, ARITH_TAC);;
let CMADD_TAIL_INIT_ALGEBRA = prove
 (`!Q Q1 B topv R low rest topnew bc d ca:num.
     B = 2 EXP 64 /\ Q1 = Q * B /\
     B * bc + topnew = topv + R /\
     (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
     ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ (Q1:num) = Q * B /\
    B * bc + topnew = topv + R /\
    (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
    ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca`));;
let () = Printf.printf "H_CMADD_TAIL_INIT_ALGEBRA_OK\n%!";;

let CMADD_HAS_CONST_TAC = fun c tm ->
  try ignore (find_term (fun u ->
    try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true
  with _ -> false;;
let CMADD_LABEL_FIND_TAC = fun lbl pred g ->
  let (asl,_) = g in
  let th = snd (find (fun p -> pred (concl (snd p))) asl) in
  Printf.printf "LABELED %s: %s\n%!" lbl (string_of_term (concl th));
  LABEL_TAC lbl th g;;
let CMADD_LABEL_EQ_LHS_TAC = fun lbl lhs g ->
  let (asl,_) = g in
  let th = snd (find (fun p ->
    try is_eq (concl (snd p)) &&
        aconv (lhand (concl (snd p))) lhs
    with _ -> false) asl) in
  Printf.printf "LABELED %s: %s\n%!" lbl (string_of_term (concl th));
  LABEL_TAC lbl th g;;
let CMADD_PRINT_STATE_ASM = fun sname -> fun g ->
  let (asl,_) = g in
  let v = mk_var(sname,`:x86state`) in
  List.iter (fun (nm,th) ->
    if vfree_in v (concl th) then
      Printf.printf "ST[%s]: %s\n%!" nm (string_of_term (concl th))) asl;
  ALL_TAC g;;
let CMADD_QSTEPS_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("q" ^ string_of_int n) regs) snums;;
let CMADD_QDEBUG = fun n -> (fun g -> Printf.printf "QSTEP q%d\n%!" n; ALL_TAC g);;
let CMADD_M1_ONE : thm ref = ref (REFL `T`);;
let CMADD_DBG_GOALS nm tac = fun g ->
  let gs = tac g in
  let (_,gl,_) = gs in
  List.iter (fun (_,w) -> Printf.printf "LEFT %s: %s\n%!" nm (string_of_term w)) gl;
  gs;;
let CMADD_M1_CAPTURE_TAC (tm:term) = fun g ->
  let (asl,_) = g in
  let th = snd (find (fun (_,t) -> aconv (concl t) tm) asl) in
  CMADD_M1_ONE := th;
  Printf.printf "M1ONE: %s\n%!" (string_of_term (concl th));
  DISCARD_ASSUMPTIONS_TAC (fun t -> aconv (concl t) tm) g;;
