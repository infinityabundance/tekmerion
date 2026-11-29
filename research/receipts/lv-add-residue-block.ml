let VAL_WORD_0_64 = prove
 (`val(word 0:int64) = 0`,
  REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN CONV_TAC NUM_REDUCE_CONV)
in

let EXP64_4_256 = prove
 (`!a1 a2 a3 a4:int64.
     2 EXP (64 * LENGTH [a1;a2;a3;a4]) = 2 EXP 256`,
  REPEAT GEN_TAC THEN REWRITE_TAC[LENGTH] THEN
  CONV_TAC (BINOP_CONV NUM_REDUCE_CONV THENC NUM_EQ_CONV))
in

let EXP64_SUC = prove
 (`!n:num. 2 EXP (64 * SUC n) = 2 EXP 64 * 2 EXP (64 * n)`,
  GEN_TAC THEN SUBGOAL_THEN `64 * SUC n = 64 * n + 64` SUBST1_TAC THENL
   [ARITH_TAC; ALL_TAC] THEN REWRITE_TAC[EXP_ADD] THEN ARITH_TAC)
in

let CARRY_CHAIN_ADD_STEP = prove
 (`!(b:bool) (c:bool) (cf:bool) (x:int64) (y:int64) (s:int64)
    (xs:int64 list) (ys:int64 list) (ss:int64 list).
      val x + val y + bitval b = val s + 2 EXP 64 * bitval c /\
      bignum_of_wordlist xs + bignum_of_wordlist ys + bitval c =
        bignum_of_wordlist ss + 2 EXP (64 * LENGTH xs) * bitval cf
      ==> bignum_of_wordlist (CONS x xs) + bignum_of_wordlist (CONS y ys) +
            bitval b =
          bignum_of_wordlist (CONS s ss) +
            2 EXP (64 * LENGTH (CONS x xs)) * bitval cf`,
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP64_SUC] THEN
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC)
in

let CARRY_CHAIN_ADD_BASE = prove
 (`!(c:bool) (cf:bool).
      c = cf
      ==> bignum_of_wordlist ([]:int64 list) +
            bignum_of_wordlist ([]:int64 list) + bitval c =
          bignum_of_wordlist ([]:int64 list) +
            2 EXP (64 * LENGTH ([]:int64 list)) * bitval cf`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[bignum_of_wordlist; LENGTH; EXP; MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_REWRITE_TAC[])
in

let ADD_ACC_NUM_0 = prove
 (`!(x:int64) (y:int64) (z:int64) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real = &(val x) + &(val y)
      ==> val x + val y + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  REWRITE_TAC[REAL_ADD_LID] THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in

let ADD_ACC_NUM = prove
 (`!(x:int64) (y:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(val y) + &(bitval b)
      ==> val x + val y + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in

let ADD_ACC_NUM_CONST = prove
 (`!(x:int64) (z:int64) (k:num) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k + &(bitval b)
      ==> val x + k + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in

let ADD_ACC_NUM_CONST_0 = prove
 (`!(x:int64) (z:int64) (k:num) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k
      ==> val x + k + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in

let ADD_ACC_BIT_WORD = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool).
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &(bitval b)
      ==> val x + val(word 0:int64) + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN REWRITE_TAC[VAL_WORD_0_64; ADD_CLAUSES] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  DISCH_TAC THEN ASM_REAL_ARITH_TAC)
in

let VAL_WORD_EQ_64 = prove
 (`!k:num. k < 2 EXP 64 ==> val(word k:int64) = k`,
  GEN_TAC THEN REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN
  DISCH_TAC THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[])
in

let ADD_ACC_NUM_CONST_W = prove
 (`!(x:int64) (z:int64) (k:num) (b:bool) (c:bool).
      k < 2 EXP 64 /\
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k + &(bitval b)
      ==> val x + val(word k:int64) + bitval b = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  ASM_REAL_ARITH_TAC)
in

let ADD_ACC_NUM_CONST_W0 = prove
 (`!(x:int64) (z:int64) (k:num) (c:bool).
      k < 2 EXP 64 /\
      &2 pow 64 * &(bitval c) + &(val z):real =
        &(val x) + &k
      ==> val x + val(word k:int64) + bitval F = val z + 2 EXP 64 * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW; BITVAL_CLAUSES] THEN
  ASM_REAL_ARITH_TAC)
in

let ADD_FLAG_ARITH = prove
 (`!A B S E:num (b:bool) (c:bool).
      A + B + bitval b = S + E * bitval c /\ S < E
      ==> (c <=> E <= A + B + bitval b)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC)
in


let ADD_TOP_FLAG_NONE = prove
 (`!A S E:num (c:bool).
      A = S + E * bitval c /\ S < E /\ A < E ==> ~c`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `c:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC)
in




let ADD_RESIDUE_FOLD = prove
 (`!p K M N S Z:num (c8:bool) (c13:bool).
      0 < p /\ p + K = 2 EXP 256 /\ 2 * p <= 2 EXP 256 /\
      M < p /\ N < p /\
      M + N = S + 2 EXP 256 * bitval c8 /\
      S + K = Z + 2 EXP 256 * bitval c13 /\
      S < 2 EXP 256 /\ Z < 2 EXP 256
      ==> (M + N) MOD p = (if c13 then Z else S)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `M + N < 2 EXP 256` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `~c8` ASSUME_TAC THENL
   [ MATCH_MP_TAC ADD_TOP_FLAG_NONE THEN
     MAP_EVERY EXISTS_TAC [`M + N:num`; `S:num`; `2 EXP 256`] THEN
     ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `M + N = S` ASSUME_TAC THENL
   [ MP_TAC (ASSUME `M + N = S + 2 EXP 256 * bitval c8`) THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]; ALL_TAC ] THEN
  SUBGOAL_THEN `c13 <=> p <= S` ASSUME_TAC THENL
   [ ASM_CASES_TAC `c13:bool` THENL
      [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c13:bool`));
        SUBST_ALL_TAC (EQF_INTRO (ASSUME `~c13`)) ] THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     REWRITE_TAC[EQ_CLAUSES] THEN ASM_ARITH_TAC;
     ALL_TAC ] THEN
  ASM_CASES_TAC `c13:bool` THENL
   [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c13:bool`)) THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN
     SUBGOAL_THEN `Z = S - p` ASSUME_TAC THENL
      [ MP_TAC (ASSUME `S + K = Z + 2 EXP 256`) THEN ASM_ARITH_TAC; ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN MATCH_MP_TAC MOD_SUB_ONE THEN ASM_ARITH_TAC;
     SUBST_ALL_TAC (EQF_INTRO (ASSUME `~c13`)) THEN
     RULE_ASSUM_TAC (REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
     ASM_REWRITE_TAC[COND_CLAUSES] THEN
     SUBGOAL_THEN `S < p` ASSUME_TAC THENL
      [ MP_TAC (ASSUME `S + K = Z`) THEN ASM_ARITH_TAC; ALL_TAC ] THEN
     ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; COND_CLAUSES] THEN MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[] ])
in


(* ------------------------------------------------------------------------- *)
(* Parsing / folding.                                                         *)
(* ------------------------------------------------------------------------- *)

let PAT_ADD0 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) + &(val (y:int64))`
in
let PAT_ADD1 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
                &(val (x:int64)) + &(val (y:int64)) + &(bitval (b:bool))`
in
let PAT_C0 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
              &(val (x:int64)) + &(k:num)`
in
let PAT_C1 = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
              &(val (x:int64)) + &(k:num) + &(bitval (b:bool))`
in
let PAT_CB = `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
              &(val (x:int64)) + &(bitval (b:bool))`
in

let BRIDGE_MATCH_BIND pat tm names =
  let (_,tmin,_) = term_match [] pat tm in
  map (fun v -> rev_assoc v tmin) names
in

let bridge_val_word_eq k =
  let wv = mk_comb(`val:int64->num`, mk_comb(`word:num->int64`, k)) in
  let vth = WORD_VAL_CONV wv in
  let r = rand (concl vth) in
  if not (aconv r k) then failwith "ADD_FOLD: constant not a 64-bit numeral";
  SYM vth
in

let bridge_order_fold name recs =
  let rec chain_build remaining prev acc =
    let cands = List.filter (fun (_,_,_,_,_,b) ->
        match b with Some bb -> aconv bb prev | None -> false) remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith (name ^ ": ambiguous chain") in
  let start = List.filter (fun (_,_,_,_,_,b) -> b = None) recs in
  match start with
  | [r] -> let (_,c,_,_,_,_) = r in
           chain_build (List.filter (fun r' -> r' <> r) recs) c [r]
  | _ -> failwith (name ^ ": no unique first limb")
in

let bridge_fold_recs name limbs =
  if limbs = [] then failwith (name ^ ": empty chain");
  let arr = Array.of_list limbs in
  let k = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(k-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_ADD_BASE) (REFL lastc) in
  let rec fold i =
    if i >= k then base
    else
      let (numeq,_,_,_,_,_) = arr.(i) in
      MATCH_MP CARRY_CHAIN_ADD_STEP (CONJ numeq (fold (i+1))) in
  let th = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, `:int64`) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, `:int64`) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, `:int64`) in
  (xs, ys, ss, lastc, th)
in

let bridge_add_chain asl =
  let recs = ref [] in
  List.iter (fun (_,th) ->
    let t = concl th in
    try
      let [c;z;x;y;b] =
        BRIDGE_MATCH_BIND PAT_ADD1 t
          [`c:bool`;`z:int64`;`x:int64`;`y:int64`;`b:bool`] in
      recs := (MATCH_MP ADD_ACC_NUM th, c, z, x, y, Some b) :: !recs
    with _ ->
    try
      let [c;z;x;y] =
        BRIDGE_MATCH_BIND PAT_ADD0 t
          [`c:bool`;`z:int64`;`x:int64`;`y:int64`] in
      recs := (MATCH_MP ADD_ACC_NUM_0 th, c, z, x, y, None) :: !recs
    with _ -> ()) asl;
  let limbs = bridge_order_fold "ADD_FOLD(add)" !recs in
  bridge_fold_recs "ADD_FOLD(add)" limbs
in

let bridge_corr_chain asl =
  let recs = ref [] in
  List.iter (fun (_,th) ->
    let t = concl th in
    try
      let [c;z;x;k;b] =
        BRIDGE_MATCH_BIND PAT_C1 t
          [`c:bool`;`z:int64`;`x:int64`;`k:num`;`b:bool`] in
      if not (is_numeral k) then raise Exit;
      let y = mk_comb(`word:num->int64`, k) in
      let kbound = prove(mk_binop `(<):num->num->bool` k `2 EXP 64`, ARITH_TAC) in
      let numeq = MATCH_MP ADD_ACC_NUM_CONST_W (CONJ kbound th) in
      recs := (numeq, c, z, x, y, Some b) :: !recs
    with _ ->
    try
      let [c;z;x;k] =
        BRIDGE_MATCH_BIND PAT_C0 t
          [`c:bool`;`z:int64`;`x:int64`;`k:num`] in
      if not (is_numeral k) then raise Exit;
      let y = mk_comb(`word:num->int64`, k) in
      let kbound = prove(mk_binop `(<):num->num->bool` k `2 EXP 64`, ARITH_TAC) in
      let numeq = MATCH_MP ADD_ACC_NUM_CONST_W0 (CONJ kbound th) in
      recs := (numeq, c, z, x, y, None) :: !recs
    with _ ->
    try
      let [c;z;x;b] =
        BRIDGE_MATCH_BIND PAT_CB t
          [`c:bool`;`z:int64`;`x:int64`;`b:bool`] in
      let y = `word 0:int64` in
      let numeq = MATCH_MP ADD_ACC_BIT_WORD th in
      recs := (numeq, c, z, x, y, Some b) :: !recs
    with _ -> ()) asl;
  let limbs = bridge_order_fold "ADD_FOLD(corr)" !recs in
  bridge_fold_recs "ADD_FOLD(corr)" limbs
in

let bridge_add_fold_close (asl,w) =
  let (lhs, rhs) = dest_eq w in
  let (sum_t, p) = dest_binop `(MOD):num->num->num` lhs in
  let (mt, nt) = dest_binop `(+):num->num->num` sum_t in
  let lt tm = mk_comb(mk_comb(`(<):num->num->bool`, tm), p) in
  let bound tm =
    try snd(List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
    with Not_found -> failwith "ADD_FOLD: missing `x < p' hypothesis" in
  let hm = bound mt and hn = bound nt in
  let (xs_a, ys_a, ss_a, c8, h_add) = bridge_add_chain asl in
  let (xs_c, ys_c, ss_c, c13, h_cor) = bridge_corr_chain asl in
  let bm xs = mk_comb(`bignum_of_wordlist:int64 list->num`, xs) in
  let flat_eq l =
    let th = BIGNUM_OF_WORDLIST_CONV (bm l) in (rand (concl th), th) in
  let (mflat, wm0) = flat_eq xs_a in
  let (nflat, wn0) = flat_eq ys_a in
  let (sflat, ws) = flat_eq ss_a in
  let (tflat, wt) = flat_eq ss_c in
  let wm = TRANS wm0 (prove(mk_eq(mflat, mt), ARITH_TAC)) in
  let wn = TRANS wn0 (prove(mk_eq(nflat, nt), ARITH_TAC)) in
  let h_add' = REWRITE_RULE[wm; wn; ws; EXP64_4_256] h_add in
  let wc = prove(mk_eq(bm ys_c, mk_binop `(-):num->num->num` `2 EXP 256` p),
      CONV_TAC (LAND_CONV BIGNUM_OF_WORDLIST_CONV) THEN
      CONV_TAC (DEPTH_CONV WORD_VAL_CONV) THEN
      CONV_TAC (BINOP_CONV NUM_REDUCE_CONV THENC NUM_EQ_CONV)) in
  let h_cor' = REWRITE_RULE[ws; wt; wc; EXP64_4_256] h_cor in
  let vb w = REWRITE_RULE[DIMINDEX_64] (ISPEC w VAL_BOUND) in
  let bound256 l flat =
    let ws = dest_list l in
    let tacs = List.map (fun w -> MP_TAC (vb w)) ws in
    prove(mk_binop `(<):num->num->bool` flat `2 EXP 256`,
      EVERY tacs THEN ARITH_TAC) in
  let sbound = bound256 ss_a sflat in
  let tbound = bound256 ss_c tflat in
  let conds = find_terms is_cond rhs in
  let cond = match conds with c::_ -> rand(rator(rator c)) | [] -> failwith "ADD_FOLD: no selector" in
  if not (is_neg cond && aconv (rand cond) c13) then
    failwith "ADD_FOLD: selector is not ~carry";
  let hrhs = prove(mk_eq(rhs, mk_cond(c13, tflat, sflat)),
      ASM_CASES_TAC `c13:bool` THEN
      ASM_REWRITE_TAC[NOT_CLAUSES; COND_CLAUSES] THEN
      ARITH_TAC) in
  let ktm = mk_binop `(-):num->num->num` `2 EXP 256` p in
  let hk = prove(mk_eq(mk_binop `(+):num->num->num` p ktm, `2 EXP 256`), ARITH_TAC) in
  (fun g ->
     (REWRITE_TAC[hrhs] THEN
      MATCH_MP_TAC
        (ISPECL [p; ktm; mt; nt; sflat; tflat; c8; c13] ADD_RESIDUE_FOLD) THEN
      REPEAT CONJ_TAC THENL
       [ ARITH_TAC;
         ACCEPT_TAC hk;
         ARITH_TAC;
         ACCEPT_TAC hm;
         ACCEPT_TAC hn;
         ACCEPT_TAC h_add';
         ACCEPT_TAC h_cor';
         ACCEPT_TAC sbound;
         ACCEPT_TAC tbound ]) g) (asl,w)
in

(* ------------------------------------------------------------------------- *)

let BRIDGE_ADD_FOLD_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  bridge_add_fold_close
in
let BRIDGE_ADD_REF_ALG_TAC = BRIDGE_ADD_FOLD_ALG_TAC
in
