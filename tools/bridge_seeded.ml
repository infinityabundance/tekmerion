(* tools/bridge_seeded.ml — the seeded (biased) additive residue close.
   Inlined ONLY into an answer whose bridge entry point is
   BRIDGE_ADD_SEEDED_ALG_TAC (src/tools/emit.rs, SEEDED_CLOSE_TASKS).
   Keeping it here means an unaffected route pays exactly zero support.
   Receipt: research/receipts/lxxii-p521-shipped.md, lxxiii.
*)

(* LXXIV: route-specific support marker.  The matched-session harness splits
   the inlined phrases at this line, so the B2 interval (route-specific
   dependencies materialised) is measured rather than inferred.  It costs no
   inferences; it is a string binding. *)
let tekm_route_specific_support = "seeded-add-residue";;
(* ========================================================================= *)
(* 11b. Seeded (biased) additive residue close.  DEV / RECON ONLY.           *)
(*                                                                           *)
(* Machine shape: an addition whose carry-in is a *forced constant*          *)
(* (`subs xzr,xzr,xzr; adcs ...`), then a subtract-with-borrow correction.   *)
(* Two telescopes are reconstructed from the accumulator equations:         *)
(*                                                                           *)
(*  addition:    M + N + bitval(s0) = S + E * bitval(b8)                     *)
(*  correction:  S + E * bitval(bz) = H * bitval(c) + Z + bitval(~c)         *)
(*                                                                           *)
(* `s0`, `E`, `H`, `c` and `Z` are all read from the goal and its context;   *)
(* `c` is identified by the compare limb (its borrow-out is the correction   *)
(* chain's borrow-in, and the radix test flips it to `H <= S`).  `H` is the  *)
(* ceiling `p+1`; `E` is the storage radix of the fold; they stay distinct.  *)
(* ========================================================================= *)

let num_add = mk_binop `(+):num->num->num`;;
let num_mul = mk_binop `(*):num->num->num`;;
let num_sub = mk_binop `(-):num->num->num`;;
let num_lt  = mk_binop `(<):num->num->bool`;;
let num_le  = mk_binop `(<=):num->num->bool`;;
let num_exp = mk_binop `(EXP):num->num->num`;;
let bitval_tm b = mk_comb(`bitval:bool->num`, b);;
let bool_not b = mk_neg b;;
let list_len l = mk_comb(`LENGTH:(int64 list)->num`, l);;
let word_of_num n = mk_comb(`word:num->int64`, n);;

(* --- A1: the close certificate ------------------------------------------- *)
let BIASED_RESIDUE_SUB = prove
 (`!H p x y A z (c:bool).
      1 < H /\ p = H - 1 /\ x < p /\ y < p /\
      A = x + y + 1 /\ (c <=> H <= A) /\
      z = A - 1 - p * bitval c
      ==> (x + y) MOD p = z /\ z < p`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `z < p /\ x + y = bitval (c:bool) * p + z` MP_TAC THENL
   [ ASM_CASES_TAC `c:bool` THENL
      [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c:bool`));
        SUBST_ALL_TAC (EQF_INTRO (ASSUME `~(c:bool)`)) ] THEN
     RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES; MULT_CLAUSES;
                                 ADD_CLAUSES; EQ_CLAUSES]) THEN
     REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
     ASM_ARITH_TAC;
     STRIP_TAC THEN CONJ_TAC THENL
      [ MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `bitval (c:bool)` THEN
        ASM_REWRITE_TAC[];
        ASM_REWRITE_TAC[] ] ]);;

(* first-conjunct form, so the fold below can close with MATCH_MP_TAC *)
let BIASED_RESIDUE_SUB_FST = prove
 (`!H p x y A z (c:bool).
      1 < H /\ p = H - 1 /\ x < p /\ y < p /\
      A = x + y + 1 /\ (c <=> H <= A) /\
      z = A - 1 - p * bitval c
      ==> (x + y) MOD p = z`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(fun th -> ACCEPT_TAC (CONJUNCT1 (MATCH_MP BIASED_RESIDUE_SUB th))));;

(* --- A2: the borrow identity --------------------------------------------- *)
let BIASED_BORROW_A2 = prove
 (`!H p (c:bool).
      1 < H /\ p = H - 1
      ==> bitval (~c) + H * bitval c = 1 + p * bitval c`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  ASM_CASES_TAC `c:bool` THENL
   [ SUBST_ALL_TAC (EQT_INTRO (ASSUME `c:bool`));
     SUBST_ALL_TAC (EQF_INTRO (ASSUME `~(c:bool)`)) ] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES; MULT_CLAUSES;
                              ADD_CLAUSES]) THEN
  REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_ARITH_TAC);;

(* --- A3: the radix test --------------------------------------------------- *)
let BIASED_TOP_TEST = prove
 (`!B K L d8:num.
      0 < B /\ L < B
      ==> (K * B <= L + B * d8 <=> K <= d8)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  EQ_TAC THENL
   [ CONV_TAC CONTRAPOS_CONV THEN REWRITE_TAC[NOT_LE] THEN DISCH_TAC THEN
     SUBGOAL_THEN `1 <= K - d8` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `1 * B <= (K - d8) * B` MP_TAC THENL
      [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[LE_REFL];
        REWRITE_TAC[MULT_CLAUSES] THEN DISCH_TAC ] THEN
     SUBGOAL_THEN `L < (K - d8) * B` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `K = d8 + (K - d8)` SUBST1_TAC THENL
      [ ASM_ARITH_TAC; ALL_TAC ] THEN
     REWRITE_TAC[RIGHT_ADD_DISTRIB] THEN
     SUBGOAL_THEN `B * d8 = d8 * B` SUBST1_TAC THENL
      [ REWRITE_TAC[MULT_SYM]; ALL_TAC ] THEN
     ASM_ARITH_TAC;
     DISCH_TAC THEN
     SUBGOAL_THEN `K * B <= d8 * B` MP_TAC THENL
      [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[LE_REFL];
        REWRITE_TAC[MULT_SYM] THEN DISCH_TAC ] THEN
     ASM_ARITH_TAC ]);;

(* the compare borrow is the negation of the radix test *)
let BIASED_FLAG_LE = prove
 (`!b:bool A B:num. (b <=> A < B) ==> (~b <=> B <= A)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REWRITE_TAC[NOT_LT]);;

let IFF_CHAIN = prove
 (`!a b c:bool. (a <=> b) /\ (b <=> c) ==> (a <=> c)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC) THEN ASM_REWRITE_TAC[]);;

(* --- constant SBC limb equations ----------------------------------------- *)
let SBC_ACC_NUM_0_CONST = prove
 (`!(x:int64) (z:int64) (c:bool) (k:num).
      k < 2 EXP 64 /\
      --(&2 pow 64) * &(bitval c) + &(val z):real = &(val x) - &k
      ==> val x + 2 EXP 64 * bitval c =
          val(word k:int64) + bitval F + val z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW;
              BITVAL_CLAUSES; ADD_CLAUSES] THEN
  ASM_REAL_ARITH_TAC);;

let SBC_ACC_NUM_CONST = prove
 (`!(x:int64) (z:int64) (b:bool) (c:bool) (k:num).
      k < 2 EXP 64 /\
      --(&2 pow 64) * &(bitval c) + &(val z):real = &(val x) - &k - &(bitval b)
      ==> val x + 2 EXP 64 * bitval c =
          val(word k:int64) + bitval b + val z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `val(word k:int64) = k` SUBST1_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_EQ_64 THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  REWRITE_TAC[GSYM REAL_OF_NUM_EQ; GSYM REAL_OF_NUM_ADD;
              GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
  ASM_REAL_ARITH_TAC);;

(* --- the seeded-limb matcher --------------------------------------------- *)
let PAT_ADD_SEED1 =
 `&2 pow 64 * &(bitval (c:bool)) + &(val (z:int64)):real =
    &(val (x:int64)) + &(val (y:int64)) + &1`;;

let bridge_add_match_sum_seeded tag t th =
  let _ = tag in
  try
    let [c;z;x;y;b] =
      BRIDGE_MATCH_BIND PAT_ADD1 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`; `b:bool`] in
    Some (MATCH_MP ADD_ACC_NUM th, c, z, x, y, Some b)
  with Failure _ ->
  try
    let [c;z;x;y] =
      BRIDGE_MATCH_BIND PAT_ADD0 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`] in
    Some (MATCH_MP ADD_ACC_NUM_0 th, c, z, x, y, None)
  with Failure _ ->
  try
    let [c;z;x;y] =
      BRIDGE_MATCH_BIND PAT_ADD_SEED1 t
        [`c:bool`; `z:int64`; `x:int64`; `y:int64`] in
    let numeq = MATCH_MP ADD_ACC_NUM (REWRITE_RULE[GSYM BITVAL_CLAUSES] th) in
    Some (numeq, c, z, x, y, Some `T`)
  with Failure _ -> None;;

(* --- seeded chain ordering ----------------------------------------------- *)
let bridge_add_order_seeded tag recs =
  let rec chain_build remaining prev acc =
    let cands = List.filter
        (fun (_,_,_,_,_,b) -> match b with Some bb -> aconv bb prev | None -> false)
        remaining in
    match cands with
    | [] -> List.rev acc
    | [r] -> let (_,c,_,_,_,_) = r in
             chain_build (List.filter (fun r' -> r' <> r) remaining) c (r :: acc)
    | _ -> failwith (tag ^ ": ambiguous chain") in
  let is_seed = function
    | (_,_,_,_,_,Some b) -> aconv b `T` || aconv b `F`
    | _ -> false in
  let starts = List.filter is_seed recs in
  match starts with
  | [r] -> let (_,c,_,_,_,_) = r in
           chain_build (List.filter (fun r' -> r' <> r) recs) c [r]
  | [] -> failwith (tag ^ ": no seeded first limb")
  | _ -> failwith (tag ^ ": ambiguous seed");;

(* --- seeded addition fold (keeps the seed's bitval) ---------------------- *)
let bridge_add_fold_recs_seeded tag limbs =
  if limbs = [] then failwith (tag ^ ": empty chain");
  let arr = Array.of_list limbs in
  let n = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(n-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_ADD_BASE) (REFL lastc) in
  let rec fold i =
    if i >= n then base
    else let (numeq,_,_,_,_,_) = arr.(i) in
         MATCH_MP CARRY_CHAIN_ADD_STEP (CONJ numeq (fold (i+1))) in
  let th = REWRITE_RULE[ADD_CLAUSES] (fold 0) in
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, `:int64`) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, `:int64`) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, `:int64`) in
  let seed = match (let (_,_,_,_,_,b) = List.hd limbs in b) with
             | Some b -> b | None -> `F` in
  (xs, ys, ss, lastc, seed, th);;

(* --- subtract-with-borrow fold ------------------------------------------- *)
let bridge_add_fold_recs_sub tag limbs =
  if limbs = [] then failwith (tag ^ ": empty chain");
  let arr = Array.of_list limbs in
  let n = Array.length arr in
  let lastc = let (_,c,_,_,_,_) = arr.(n-1) in c in
  let base = MP (ISPECL [lastc; lastc] CARRY_CHAIN_SUB_BASE) (REFL lastc) in
  let rec fold i =
    if i >= n then base
    else let (numeq,_,_,_,_,_) = arr.(i) in
         MATCH_MP CARRY_CHAIN_SUB_STEP (CONJ numeq (fold (i+1))) in
  let th = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] (fold 0) in
  let xs = mk_list (List.map (fun (_,_,_,x,_,_) -> x) limbs, `:int64`) in
  let ys = mk_list (List.map (fun (_,_,_,_,y,_) -> y) limbs, `:int64`) in
  let ss = mk_list (List.map (fun (_,_,z,_,_,_) -> z) limbs, `:int64`) in
  let seed = match (let (_,_,_,_,_,b) = List.hd limbs in b) with
             | Some b -> b | None -> `F` in
  (xs, ys, ss, lastc, seed, th);;

(* the limb base of a subtraction telescope sits on the left *)
let bridge_add_fold_base_sub th =
  let (l, _) = dest_eq (concl th) in
  let (_, prod) = dest_binop `(+):num->num->num` l in
  let (e, _) = dest_binop `(*):num->num->num` prod in e;;

(* --- subtract-with-borrow limb matcher ----------------------------------- *)
let bridge_add_match_sbc tag t th =
  let _ = tag in
  try
    let [c;z;x;n;b] =
      BRIDGE_MATCH_BIND PAT_SBC1 t
        [`c:bool`; `z:int64`; `x:int64`; `n:num`; `b:bool`] in
    if is_numeral n then
      let kb = prove(num_lt n `2 EXP 64`, ARITH_TAC) in
      let y = word_of_num n in
      Some (MATCH_MP SBC_ACC_NUM_CONST (CONJ kb th), c, z, x, y, Some b)
    else match n with
      | Comb(Const("val",_),w) ->
          Some (MATCH_MP SBC_ACC_NUM th, c, z, x, w, Some b)
      | _ -> raise (Failure (tag ^ ": unsupported SBC1 subtrahend"))
  with Failure _ ->
  try
    let [c;z;x;n] =
      BRIDGE_MATCH_BIND PAT_SBC0 t
        [`c:bool`; `z:int64`; `x:int64`; `n:num`] in
    if is_numeral n then
      let kb = prove(num_lt n `2 EXP 64`, ARITH_TAC) in
      let y = word_of_num n in
      Some (MATCH_MP SBC_ACC_NUM_0_CONST (CONJ kb th), c, z, x, y, None)
    else match n with
      | Comb(Const("val",_),w) ->
          Some (MATCH_MP SBC_ACC_NUM_0 th, c, z, x, w, None)
      | _ -> raise (Failure (tag ^ ": unsupported SBC0 subtrahend"))
  with Failure _ -> None;;

(* order correction limbs by the sum result words they consume              *)
let bridge_add_order_correction tag ss recs =
  let words = dest_list ss in
  let remaining = ref recs in
  let prev = ref None in
  let acc = ref [] in
  List.iter (fun w ->
    let cands = List.filter (fun (_,_,_,x,_,b) ->
        aconv x w &&
        (match !prev with
         | None -> true
         | Some p -> (match b with Some bb -> aconv bb p | None -> false)))
        !remaining in
    match cands with
    | [r] -> acc := r :: !acc;
             remaining := List.filter (fun r' -> r' <> r) !remaining;
             let (_,c,_,_,_,_) = r in prev := Some c
    | [] -> failwith (tag ^ ": no correction limb for a sum result limb")
    | _ -> failwith (tag ^ ": ambiguous correction limb")) words;
  List.rev !acc;;

(* --- the biased fold close ----------------------------------------------- *)
let BIASED_ADD_RESIDUE_FOLD = prove
 (`!p H E M N S Z (s0:bool) (c:bool) (b8:bool) (bz:bool).
      1 < H /\ p = H - 1 /\ 2 * p <= E /\
      M < p /\ N < p /\ s0 /\
      M + N + bitval s0 = S + E * bitval b8 /\
      S + E * bitval bz = H * bitval c + Z + bitval (~c) /\
      (c <=> H <= S) /\
      S < E /\ Z < E
      ==> (M + N) MOD p = Z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBST_ALL_TAC (EQT_INTRO (ASSUME `s0:bool`)) THEN
  RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES]) THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN
  SUBGOAL_THEN `~b8` ASSUME_TAC THENL
   [ MATCH_MP_TAC ADD_TOP_FLAG_NONE THEN
     MAP_EVERY EXISTS_TAC [`M + N + 1`; `S:num`; `E:num`] THEN
     CONJ_TAC THENL
      [ FIRST_ASSUM MATCH_ACCEPT_TAC;
        CONJ_TAC THENL [ FIRST_ASSUM MATCH_ACCEPT_TAC; ASM_ARITH_TAC ] ];
     ALL_TAC ] THEN
  SUBST_ALL_TAC (EQF_INTRO (ASSUME `~(b8:bool)`)) THEN
  RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES]) THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
  SUBGOAL_THEN `S = M + N + 1` ASSUME_TAC THENL
   [ ASM_ARITH_TAC; ALL_TAC ] THEN
  SUBGOAL_THEN `Z = S - 1 - p * bitval (c:bool)` ASSUME_TAC THENL
   [ ASM_CASES_TAC `c:bool` THENL
      [ ( SUBST_ALL_TAC (EQT_INTRO (ASSUME `c:bool`)) THEN
          RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES;
                                      MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES]) THEN
          REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
          ASM_CASES_TAC `bz:bool` THENL
           [ ( SUBST_ALL_TAC (EQT_INTRO (ASSUME `bz:bool`)) THEN
               RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES;
                                           MULT_CLAUSES; ADD_CLAUSES]) THEN
               REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES;
                           MULT_CLAUSES; ADD_CLAUSES] THEN
               ASM_ARITH_TAC );
             ( SUBST_ALL_TAC (EQF_INTRO (ASSUME `~(bz:bool)`)) THEN
               RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES;
                                           MULT_CLAUSES; ADD_CLAUSES]) THEN
               REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES;
                           MULT_CLAUSES; ADD_CLAUSES] THEN
               ASM_ARITH_TAC ) ] );
        ( SUBST_ALL_TAC (EQF_INTRO (ASSUME `~(c:bool)`)) THEN
          RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES;
                                      MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES]) THEN
          REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN
          ASM_CASES_TAC `bz:bool` THENL
           [ ( SUBST_ALL_TAC (EQT_INTRO (ASSUME `bz:bool`)) THEN
               RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES;
                                           MULT_CLAUSES; ADD_CLAUSES]) THEN
               REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES;
                           MULT_CLAUSES; ADD_CLAUSES] THEN
               ASM_ARITH_TAC );
             ( SUBST_ALL_TAC (EQF_INTRO (ASSUME `~(bz:bool)`)) THEN
               RULE_ASSUM_TAC(REWRITE_RULE[BITVAL_CLAUSES; NOT_CLAUSES;
                                           MULT_CLAUSES; ADD_CLAUSES]) THEN
               REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES;
                           MULT_CLAUSES; ADD_CLAUSES] THEN
               ASM_ARITH_TAC ) ] ) ];
     ALL_TAC ] THEN
  MATCH_MP_TAC (ISPECL [`H:num`; `p:num`; `M:num`; `N:num`; `S:num`; `Z:num`;
                        `c:bool`] BIASED_RESIDUE_SUB_FST) THEN
  REPEAT CONJ_TAC THEN FIRST_ASSUM MATCH_ACCEPT_TAC);;

(* ========================================================================= *)
(* The biased planner and its obligation ledger.                            *)
(* ========================================================================= *)

let bridge_biased_obligations =
  ref (List.map (fun k -> (k, "MISSING", "not reached"))
        ["O1";"O2";"O3";"O4";"O5";"O6";"O7"]);;
let bridge_biased_set k st ev =
  bridge_biased_obligations :=
    List.map (fun (k',s,e) -> if k' = k then (k',st,ev) else (k',s,e))
      !bridge_biased_obligations;;

let bridge_biased_has_seed asl =
  List.exists (fun (_,th) ->
    can (BRIDGE_MATCH_BIND PAT_ADD_SEED1 (concl th))
        [`c:bool`;`z:int64`;`x:int64`;`y:int64`]) asl;;

let rec bridge_biased_take n l =
  if n <= 0 then [] else match l with [] -> [] | x::xs -> x :: bridge_biased_take (n-1) xs;;

let bridge_biased_acc name th : tactic = fun g ->
  try ACCEPT_TAC th g
  with e ->
    (Printf.printf "BIASED_ACCEPT_FAIL %s\n%!" name;
     Printf.printf "BIASED_ACC_HAVE %s\n%!" (string_of_term (concl th));
     Printf.printf "BIASED_ACC_WANT %s\n%!" (string_of_term (snd g));
     raise e);;

let bridge_biased_acc_any ths : tactic = fun g ->
  let w = snd g in
  match List.find_opt (fun t -> aconv (concl t) w) ths with
  | Some th -> ACCEPT_TAC th g
  | None ->
      (Printf.printf "BIASED_ACC_NOMATCH %s\n%!" (string_of_term w);
       raise (Failure "BIASED_ACC_NOMATCH"));;

let bridge_biased_plan asl w (pth:thm) : tactic =
  let tag = "BRIDGE_ADD_RESIDUE(biased)" in
  bridge_biased_obligations :=
    List.map (fun (k,_,_) -> (k, "MISSING", "not reached"))
      !bridge_biased_obligations;
  let (lhs, rhs) = dest_eq w in
  let (sum, pt) = dest_binop `(MOD):num->num->num` lhs in
  let (mt, nt) = dest_binop `(+):num->num->num` sum in
  let (_, pr) = dest_eq (concl pth) in
  if not (aconv pr pt) then
    failwith (tag ^ ": modulus theorem is not the goal modulus");
  let p_num = dest_numeral pt in
  let bm l = mk_comb(`bignum_of_wordlist:int64 list->num`, l) in
  (* --- O1: seeded addition telescope ------------------------------------- *)
  let (xs_a, ys_a, ss_a, c8, seed, h_add) =
    try
      let recs = List.fold_left (fun acc (_,th) ->
          match bridge_add_match_sum_seeded tag (concl th) th with
          | Some r -> r :: acc | None -> acc) [] asl in
      let limbs = bridge_add_order_seeded (tag ^ "(sum)") recs in
      bridge_add_fold_recs_seeded (tag ^ "(sum)") limbs
    with Failure m ->
      bridge_biased_set "O1" "MISSING" m;
      raise (Failure ("O1: " ^ m)) in
  if not (aconv seed `T`) then begin
    bridge_biased_set "O1" "MISSING" "seed carry is not the true constant";
    raise (Failure "O1: seed carry is not the true constant") end;
  bridge_biased_set "O1" "OK"
    (Printf.sprintf "%d-limb telescope M+N+bitval T = S + E*bitval c8 (seed=+1)"
       (List.length (dest_list ss_a)));
  let etm = bridge_add_fold_base h_add in
  let ebase = bridge_add_fold_base_value tag etm in
  let enum = rand (concl ebase) in
  let e_num = dest_numeral enum in
  if not (Num.lt_num p_num e_num) then
    failwith (tag ^ ": modulus is not below the limb base");
  if not (Num.le_num (Num.mult_num (Num.num_of_int 2) p_num) e_num) then
    failwith (tag ^ ": 2*p exceeds the limb base");
  bridge_biased_set "O2" "OK"
    (Printf.sprintf "E=2^%d; guard 2*p<=E holds, so the top carry is forced 0"
       (64 * List.length (dest_list ss_a)));
  (* flat digit sums and the goal's own summands *)
  let (mflat, wm0) = bridge_add_flat bm xs_a in
  let (nflat, wn0) = bridge_add_flat bm ys_a in
  let (sflat, ws) = bridge_add_flat bm ss_a in
  let wm = TRANS wm0 (prove(mk_eq(mflat, mt), ARITH_TAC)) in
  let wn = TRANS wn0 (prove(mk_eq(nflat, nt), ARITH_TAC)) in
  let h_add' = REWRITE_RULE[wm; wn; ws; ebase] h_add in
  (* --- O5: subtract-with-borrow correction telescope --------------------- *)
  let (cor, ci, cbz, h_cor0, ys_c, ss_c, tflat, wt, ebase_cor) =
    try
      let recs = List.fold_left (fun acc (_,th) ->
          match bridge_add_match_sbc tag (concl th) th with
          | Some r -> r :: acc | None -> acc) [] asl in
      let cor = bridge_add_order_correction (tag ^ "(cor)") ss_a recs in
      let (xs_c, ys_c, ss_c, cbz, ci, h_cor0) =
        bridge_add_fold_recs_sub (tag ^ "(cor)") cor in
      if not (aconv xs_c ss_a) then
        raise (Failure (tag ^ ": correction does not consume the sum limbs"));
      let etcm = bridge_add_fold_base_sub h_cor0 in
      let ebase_cor = bridge_add_fold_base_value tag etcm in
      if not (aconv (rand (concl ebase_cor)) enum) then
        raise (Failure (tag ^ ": correction chain has a different limb base"));
      let (tflat, wt) = bridge_add_flat bm ss_c in
      (cor, ci, cbz, h_cor0, ys_c, ss_c, tflat, wt, ebase_cor)
    with Failure m ->
      bridge_biased_set "O5" "MISSING" m;
      raise (Failure ("O5: " ^ m)) in
  let H = num_add pt `1` in
  let hY = prove(mk_eq(bm ys_c, num_mul H (bitval_tm (bool_not ci))),
    ASM_CASES_TAC ci THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES; COND_CLAUSES] THEN
    CONV_TAC ((LAND_CONV (BIGNUM_OF_WORDLIST_CONV THENC
                          (DEPTH_CONV WORD_RED_CONV) THENC NUM_REDUCE_CONV))
              THENC (RAND_CONV NUM_REDUCE_CONV) THENC NUM_EQ_CONV)) in
  let h_cor = REWRITE_RULE[ebase_cor; ws; hY; wt] h_cor0 in
  bridge_biased_set "O5" "OK"
    "S + E*bitval bz = H*bitval c + Z + bitval(~c) from the -- equations";
  (* --- O3/O4: the compare limb identifies c ------------------------------ *)
  let (x_cmp, k_num, numeq_cmp) =
    try
      let recs = List.fold_left (fun acc (_,th) ->
          match bridge_add_match_sbc tag (concl th) th with
          | Some r -> r :: acc | None -> acc) [] asl in
      let zs = List.map (fun (_,_,z,_,_,_) -> z) cor in
      let isin z = List.exists (aconv z) zs in
      let cands = List.filter (fun r ->
          let (_,c,_,_,_,_) = r in aconv c ci) recs in
      let cands = List.filter (fun r ->
          let (_,_,z,_,_,_) = r in not (isin z)) cands in
      (match cands with
       | [r] ->
           let (_,_,_,x,y,_) = r in
           (match y with
            | Comb(Const("word",_),k) when is_numeral k -> (x, k, r)
            | _ -> raise (Failure (tag ^ ": compare subtrahend is not constant")))
       | [] -> raise (Failure (tag ^ ": no compare limb feeding the borrow"))
       | _ -> raise (Failure (tag ^ ": ambiguous compare limb")))
    with Failure m ->
      bridge_biased_set "O3" "MISSING" m;
      raise (Failure ("O3: " ^ m)) in
  let ss_words = dest_list ss_a in
  let nw = List.length ss_words in
  if nw < 2 then failwith (tag ^ ": chain too short for a radix test");
  let lastw = List.nth ss_words (nw-1) in
  if not (aconv x_cmp lastw) then begin
    bridge_biased_set "O3" "MISSING" "compare limb is not the sum's top limb";
    raise (Failure "O3: compare limb is not the sum's top limb") end;
  let d8 = mk_comb(`val:int64->num`, lastw) in
  (* single-limb borrow telescope for the compare *)
  let (numeq1, cout1, z_cmp, _, _, _) = numeq_cmp in
  let xs1 = mk_list([x_cmp], `:int64`) in
  let ys1 = mk_list([word_of_num k_num], `:int64`) in
  let ss1 = mk_list([z_cmp], `:int64`) in
  let bas1 = MP (ISPECL [ci; ci] CARRY_CHAIN_SUB_BASE) (REFL ci) in
  let one1 = MATCH_MP CARRY_CHAIN_SUB_STEP (CONJ numeq1 bas1) in
  let cons1 = REWRITE_RULE[BITVAL_CLAUSES; ADD_CLAUSES] one1 in
  let len1 = prove(subst [ss1, `ll:int64 list`; xs1, `mm:int64 list`]
                     `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
                   REWRITE_TAC[LENGTH]) in
  let k1 = subst [xs1, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let bnd1 = MP (ISPECL [ss1; k1] BIGNUM_BOUND) len1 in
  let th1 = MP (ISPECL [xs1; ys1; ss1; ci] SUB_CHAIN_FLAG)
               (end_itlist CONJ [cons1; len1; bnd1]) in
  let bx1 = BIGNUM_OF_WORDLIST_CONV (bm xs1) in
  let by1 = BIGNUM_OF_WORDLIST_CONV (bm ys1) in
  let valw = MATCH_MP VAL_WORD_EQ_64 (prove(num_lt k_num `2 EXP 64`, ARITH_TAC)) in
  let thc = REWRITE_RULE[bx1; by1; valw] th1 in
  if not (aconv cout1 ci) then failwith (tag ^ ": compare borrow mismatch");
  let hcmp = MP (ISPECL [ci; d8; k_num] BIASED_FLAG_LE) thc in
  bridge_biased_set "O4" "OK"
    "correction borrow-in is the compare's borrow-out; polarity ~b <=> K<=d8";
  (* the radix test *)
  let front = bridge_biased_take (nw-1) ss_words in
  let front_l = mk_list(front, `:int64`) in
  let last_l = mk_list([lastw], `:int64`) in
  let (lflat, wfront) = bridge_add_flat bm front_l in
  let bterm = num_exp `2` (num_mul `64` (list_len front_l)) in
  let lenf = prove(subst [front_l, `ll:int64 list`]
                     `LENGTH (ll:int64 list) = LENGTH (ll:int64 list)`,
                   REFL_TAC) in
  let kf = subst [front_l, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let bndf = MP (ISPECL [front_l; kf] BIGNUM_BOUND) lenf in
  let ltb = REWRITE_RULE[wfront] bndf in
  (* decomposition sflat = lflat + B * d8, by BIGNUM_OF_WORDLIST_APPEND *)
  let app_tm = mk_comb(mk_comb(`APPEND:int64 list->int64 list->int64 list`,
                               front_l), last_l) in
  let eqth = prove(mk_eq(app_tm, ss_a), REWRITE_TAC[APPEND] THEN REFL_TAC) in
  let appth = SPECL [front_l; last_l] BIGNUM_OF_WORDLIST_APPEND in
  let oneh = BIGNUM_OF_WORDLIST_CONV (bm last_l) in
  let appth' = REWRITE_RULE[eqth; wfront; oneh] appth in
  let hS = TRANS (SYM ws) appth' in
  let zeroB = prove(num_lt `0` bterm,
    REWRITE_TAC[LENGTH] THEN CONV_TAC NUM_REDUCE_CONV) in
  let hA3 = MP (ISPECL [bterm; k_num; lflat; d8] BIASED_TOP_TEST)
               (CONJ zeroB ltb) in
  let hkB = prove(mk_eq(num_mul k_num bterm, H),
    CONV_TAC (LAND_CONV (REWRITE_CONV[LENGTH])) THEN
    CONV_TAC (BINOP_CONV NUM_REDUCE_CONV THENC NUM_EQ_CONV)) in
  let hA3' = REWRITE_RULE[GSYM hS; hkB] hA3 in
  let htop = MP (ISPECL [bool_not ci; num_le k_num d8; num_le H sflat] IFF_CHAIN)
               (CONJ hcmp (SYM hA3')) in
  bridge_biased_set "O3" "OK"
    "K*B <= S <=> K <= d8 <=> ~b, with K*B = H = p+1 and B the top-limb weight";
  (* --- hypothesis pieces ------------------------------------------------- *)
  let h1H = prove(num_lt `1` H, ARITH_TAC) in
  let hH  = prove(mk_eq(pt, num_sub H `1`), ARITH_TAC) in
  let h2p = prove(num_le (num_mul `2` pt) enum, ARITH_TAC) in
  let bound tm =
    let lt = num_lt tm pt in
    try snd (List.find (fun (_,th) -> aconv (concl th) lt) asl)
    with Not_found -> failwith (tag ^ ": missing `x < p' hypothesis") in
  let hm = bound mt and hn = bound nt in
  (* the two telescopes are below the radix *)
  let len_a = prove(subst [ss_a, `ll:int64 list`; xs_a, `mm:int64 list`]
                      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
                    REWRITE_TAC[LENGTH]) in
  let ka = subst [xs_a, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let ba = MP (ISPECL [ss_a; ka] BIGNUM_BOUND) len_a in
  let sbound = REWRITE_RULE[ws; ebase] ba in
  let len_c = prove(subst [ss_c, `ll:int64 list`; ss_a, `mm:int64 list`]
                      `LENGTH (ll:int64 list) = LENGTH (mm:int64 list)`,
                    REWRITE_TAC[LENGTH]) in
  let kc = subst [ss_a, `mm:int64 list`] `LENGTH (mm:int64 list)` in
  let bc = MP (ISPECL [ss_c; kc] BIGNUM_BOUND) len_c in
  let tbound = REWRITE_RULE[wt; ebase_cor] bc in
  (* --- the close tactic -------------------------------------------------- *)
  let closed =
    MATCH_MP_TAC
      (REWRITE_RULE[NOT_CLAUSES]
         (ISPECL [pt; H; enum; mt; nt; sflat; tflat; `T`;
                  bool_not ci; c8; cbz] BIASED_ADD_RESIDUE_FOLD)) THEN
    REPEAT CONJ_TAC THEN
    bridge_biased_acc_any [h1H; hH; h2p; hm; hn; TRUTH; h_add'; h_cor;
                           htop; sbound; tbound] in
  fun g ->
    let r = (try closed g
             with e ->
               bridge_biased_set "O6" "MISSING" "close tactic failed";
               raise e) in
    bridge_biased_set "O6" "OK"
      "Z = S-1-p*bitval c is a natural number, so no underflow";
    bridge_biased_set "O7" "OK"
      "goal closed at the original statement (M+N) MOD p = written value";
    r;;

(* keep the old planner reachable, then shadow with the routed version *)
let bridge_add_residue_plan_unbiased = bridge_add_residue_plan;;

let bridge_add_residue_plan asl w pth =
  try
    if bridge_biased_has_seed asl then Some (bridge_biased_plan asl w pth)
    else bridge_add_residue_plan_unbiased asl w pth
  with Failure msg ->
    bridge_slice_note "TEKMERION_RESIDUE_CLOSE fallback=1 reason=%s" msg;
    bridge_slice_note "LEVER modular-projection result=skipped reason=%s"
      (String.concat "_" (String.split_on_char ' ' msg));
    None;;

(* ------------------------------------------------------------------------- *)
(* 11c. Entry point for the seeded route.                                    *)
(*                                                                           *)
(* Emitted only for the tasks in `SEEDED_CLOSE_TASKS' (`src/tools/emit.rs').  *)
(* It uses the re-routed planner defined at the end of 11b, which tries the   *)
(* biased plan when the goal has a proven constant carry seed and otherwise   *)
(* the folded plan; on refusal or failure it falls back to the weighted       *)
(* algebra close, exactly like the p25519 entry point.  The success event is  *)
(* distinct from `TEKMERION_RESIDUE_CLOSE' so a receipt can tell which        *)
(* certificate closed the goal.                                              *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_ADD_SEEDED_ALG_TAC expand pth : tactic =
  ELIM_DIGIT_EQS_TAC THEN BRIDGE_REWRITE_MODULUS pth THEN expand THEN
  (fun (asl,w) ->
    let fallback () = bridge_add_ref_alg_close expand (asl,w) in
    match bridge_add_residue_plan asl w pth with
    | None -> fallback ()
    | Some tac ->
        (try
           let gs = tac (asl,w) in
           bridge_slice_note
             "TEKMERION_BIASED_CLOSE fired=1 kind=add-seeded";
           bridge_slice_note
             "LEVER modular-projection result=checked reason=seeded-residue";
           (* Route-sensitive declaration: this mechanism replaces no aggregate
              cache and no carry certificate — they are *not part of it*, which
              is different from a silent absence.  Declaring it here keeps the
              phase lever report honest for a route that never had them. *)
           bridge_slice_note
             "LEVER aggregate-cache result=inapplicable reason=seeded-residue";
           bridge_slice_note
             "LEVER carry-certificate result=inapplicable reason=seeded-residue";
           gs
         with Failure msg ->
           bridge_slice_note
             "TEKMERION_BIASED_CLOSE fallback=1 reason=%s" msg;
           bridge_slice_note
             "LEVER modular-projection result=skipped reason=%s"
             (String.concat "_" (String.split_on_char ' ' msg));
           fallback ()));;
