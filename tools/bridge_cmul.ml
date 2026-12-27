(* ========================================================================= *)
(* bridge_cmul.ml -- generic constant-multiply-mod full-reduction close.     *)
(*                                                                           *)
(* Goal shape (after the decoded instruction simulation):                    *)
(*                                                                           *)
(*   (val c * a) MOD p = bignum_of_wordlist [w_0; ...; w_{n-1}]               *)
(*                                                                           *)
(* with an explicit full-reduction guard `a < p' and an odd modulus p        *)
(* supplied by the caller's definition theorem.  Nothing here names a task   *)
(* id, a register, or a modulus literal:                                     *)
(*                                                                           *)
(*   * the limb count n is read from the goal's bignum list;                 *)
(*   * the modulus and its numeral come from the supplied definition theorem;*)
(*   * the guard is found structurally as `a < p' and is required (a        *)
(*     product-below-modulus `a < 2^k' witness is refused);                  *)
(*   * the product `val c * a' is linearised through the decoded digit       *)
(*     relation and the decoded product rows, so it becomes an integer      *)
(*     linear form over the machine words;                                   *)
(*   * the decoded machine equations are turned into a finite-range bound /  *)
(*     contradiction closure plus an exact integer linear certificate; the   *)
(*     quotient Q is extracted from the divisible residual and the residue   *)
(*     is closed by a generic remainder-uniqueness lemma.                    *)
(* ========================================================================= *)

let CMUL_B64_NUM = prove
 (`2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV);;

let CMUL_PULL_FACTOR = prove
 (`!c k x:num. c * (k * x) = k * (c * x)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[MULT_AC]);;

let CMUL_VAL_LE = prove
 (`!x:int64. val x <= 18446744073709551615`,
  GEN_TAC THEN MP_TAC (ISPEC `x:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[CMUL_B64_NUM] THEN ARITH_TAC);;

let CMUL_PROD_LE = prove
 (`!(x:int64) (y:int64).
     val x * val y <= 18446744073709551615 * 18446744073709551615`,
  REPEAT GEN_TAC THEN MATCH_MP_TAC LE_MULT2 THEN REWRITE_TAC[CMUL_VAL_LE]);;

let CMUL_B_LT_CANCEL = prove
 (`!(n:num) (p:num).
     18446744073709551616 * n < 18446744073709551616 * p
     ==> n < p`,
  REPEAT GEN_TAC THEN REWRITE_TAC[LT_MULT_LCANCEL] THEN
  DISCH_THEN(CONJUNCTS_THEN2 (K ALL_TAC) ACCEPT_TAC));;

let CMUL_PROD_HI_BOUND = prove
 (`!(x:int64) (y:int64) (h:int64) (l:int64).
     18446744073709551616 * val h + val l = val x * val y
     ==> val h <= 18446744073709551614`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= val(x:int64) * val(y:int64)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[LE_ADD]; ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= 18446744073709551615 * 18446744073709551615` ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `val(x:int64) * val(y:int64)` THEN
     CONJ_TAC THENL [ ASM_MESON_TAC[];
                      MATCH_ACCEPT_TAC (ISPECL [`x:int64`;`y:int64`] CMUL_PROD_LE) ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) < 18446744073709551616 * 18446744073709551615` ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_TRANS THEN EXISTS_TAC `18446744073709551615 * 18446744073709551615` THEN
     CONJ_TAC THENL [ ASM_MESON_TAC[]; CONV_TAC NUM_REDUCE_CONV ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `val(h:int64) < 18446744073709551615` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMUL_B_LT_CANCEL THEN ASM_MESON_TAC[] ;
     ALL_TAC ] THEN
  ASM_ARITH_TAC);;

let CMUL_PROD_HI_BOUND_CONST = prove
 (`!(x:int64) (k:num) (h:int64) (l:int64).
      k <= 18446744073709551615
      ==> 18446744073709551616 * val h + val l = val x * k
      ==> val h <= 18446744073709551614`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val(x:int64) <= 18446744073709551615` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:int64` VAL_BOUND_64) THEN
     SUBGOAL_THEN `2 EXP 64 = 18446744073709551616`
       (fun t -> REWRITE_TAC[t]) THENL
      [ CONV_TAC NUM_REDUCE_CONV; ARITH_TAC ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= val(x:int64) * k`
    ASSUME_TAC THENL
   [ ASM_MESON_TAC[LE_ADD]; ALL_TAC ] THEN
  SUBGOAL_THEN `val(x:int64) * k <= 18446744073709551615 * 18446744073709551615`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_MULT2 THEN CONJ_TAC THEN ASM_REWRITE_TAC[];
     ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) <= 18446744073709551615 * 18446744073709551615`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC LE_TRANS THEN EXISTS_TAC `val(x:int64) * k` THEN
     ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  SUBGOAL_THEN `18446744073709551616 * val(h:int64) < 18446744073709551616 * 18446744073709551615`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC LET_TRANS THEN
     EXISTS_TAC `18446744073709551615 * 18446744073709551615` THEN
     CONJ_TAC THENL [ ASM_REWRITE_TAC[]; CONV_TAC NUM_REDUCE_CONV ];
     ALL_TAC ] THEN
  SUBGOAL_THEN `val(h:int64) < 18446744073709551615` ASSUME_TAC THENL
   [ REWRITE_TAC[LT_MULT_LCANCEL] THEN ASM_REWRITE_TAC[]; ALL_TAC ] THEN
  ASM_ARITH_TAC);;

let CMR_INT_TO_NUM_LE = prove
 (`!m n:num. m <= n ==> (&m:int) <= (&n:int)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  ACCEPT_TAC (EQ_MP (SYM (ISPECL [`m:num`;`n:num`] INT_OF_NUM_LE))
                    (ASSUME `m <= n`)));;

let cmul_b64_tm = mk_numeral (Num.power_num (Num.num_of_int 2) (Num.num_of_int 64));;

let cmr_is_val_term_raw tm =
  match tm with
  | Comb(Const("val",_),_) -> true
  | _ -> false;;

let cmr_addends tm =
  let rec go acc t =
    match t with
    | Comb(Comb(Const("+",_),a),b) -> go (go acc a) b
    | _ -> t :: acc in
  List.rev (go [] tm);;

let cmr_dest_product_eq th0 =
  let th = REWRITE_RULE[CMUL_B64_NUM] th0 in
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:num` then None else
  let (l,r) = dest_eq t in
  let dest_prod tm =
    match tm with
    | Comb(Comb(Const("*",_),a),b) ->
        (match a,b with
         | Comb(Const("val",_),wa), Comb(Const("val",_),wb) -> Some(wa,Some wb,None,false)
         | Comb(Const("val",_),wa), k when is_numeral k -> Some(wa,None,Some k,false)
         | k, Comb(Const("val",_),wb) when is_numeral k -> Some(wb,None,Some k,true)
         | _ -> None)
    | _ -> None in
  let dest_lin tm =
    let parts = cmr_addends tm in
    if List.length parts <> 2 then None else
    let scaled tm =
      match tm with
      | Comb(Comb(Const("*",_),coef), pv)
        when aconv coef cmul_b64_tm && cmr_is_val_term_raw pv -> Some pv
      | _ -> None in
    let plain tm = if cmr_is_val_term_raw tm then Some tm else None in
    match parts with
    | [a; b] ->
        (match scaled a, plain b with
         | Some hv, Some lv -> Some(hv, lv)
         | _ ->
             (match scaled b, plain a with
              | Some hv, Some lv -> Some(hv, lv)
              | _ -> None))
    | _ -> None in
  let try_one th l r =
    match dest_lin l, dest_prod r with
    | Some(hv,lv), Some(xw,yw,kopt,swapped) -> Some(th,hv,lv,xw,yw,kopt,swapped)
    | _ -> None in
  match try_one th l r with
  | Some x -> Some x
  | None -> try_one (SYM th) r l;;

let cmr_collect_product_bounds bounds_ref : tactic = fun (asl,w) ->
  List.iter (fun (_,th) ->
      match cmr_dest_product_eq th with
      | None -> ()
      | Some(th', hv, lv, xw, yw_opt, k_opt, swapped) ->
          ignore lv; ignore xw;
          (try
             let th_use =
               match yw_opt, k_opt with
               | Some _, None -> th'
               | None, Some _ ->
                   if swapped then
                     CONV_RULE (RAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) th'
                   else th'
               | _ -> failwith "product shape" in
             let hb =
               match yw_opt, k_opt with
               | Some _, None -> MATCH_MP CMUL_PROD_HI_BOUND th_use
               | None, Some k ->
                   let k_ok = prove
                     (mk_binop `(<=):num->num->bool` k
                        `18446744073709551615`,
                      CONV_TAC NUM_REDUCE_CONV) in
                   let hw = rand hv and lw = rand lv in
                   let inst = ISPECL [xw; k; hw; lw] CMUL_PROD_HI_BOUND_CONST in
                   MP (MP inst k_ok) th_use
               | _ -> failwith "product shape" in
             let lhs = lhand (concl hb) and rhs = rand (concl hb) in
             let int_th = MP (ISPECL [lhs; rhs] CMR_INT_TO_NUM_LE) hb in
             let atom = mk_comb(`int_of_num:num->int`, lhs) in
             bounds_ref := (atom, int_th) :: !bounds_ref
           with _ -> ())) asl;
  ALL_TAC (asl,w);;

(* Proof-producing linear-certificate engine prototype for private real
   forward Montgomery witnesses. *)

let cmr_zero = Num.num_of_int 0;;
let cmr_one = Num.num_of_int 1;;
let cmr_two = Num.num_of_int 2;;
let cmr_pow2 k = Num.power_num cmr_two (Num.num_of_int k);;

(* Normalise closed num constants inside int_of_num, e.g. &(2 EXP 64). *)
let rec cmr_num_const_conv tm =
  if is_comb tm then begin
    let th1 = cmr_num_const_conv (rator tm) in
    let th2 = cmr_num_const_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let th = match rand (concl th) with
      | Comb(Const("int_of_num",_), n)
          when type_of n = `:num` && frees n = [] && not (is_numeral n) ->
          (try
             let nth = NUM_REDUCE_CONV n in
             if aconv (rand (concl nth)) n then th else
               let res = AP_TERM `int_of_num:num->int` nth in
               TRANS th res
           with _ -> th)
      | _ -> th in
    let t = rand (concl th) in
    if type_of t = `:int` && frees t = [] then
      (try
         let nth = INT_REDUCE_CONV t in
         if aconv (rand (concl nth)) t then th else TRANS th nth
       with _ -> th)
    else th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in
    ABS v (cmr_num_const_conv b)
  else REFL tm;;

let cmr_norm_th th =
  CONV_RULE cmr_num_const_conv th;;

let CMR_VAL_HI_64 = prove
 (`!w:int64. (&(val w):int) <= &18446744073709551615`,
  GEN_TAC THEN
  SUBGOAL_THEN `(&(val (w:int64)):int) < &18446744073709551616` MP_TAC THENL
   [ REWRITE_TAC[INT_OF_NUM_LT] THEN
     MP_TAC (ISPEC `w:int64` VAL_BOUND_64) THEN
     CONV_TAC NUM_REDUCE_CONV THEN
     DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
     DISCH_TAC THEN ASM_INT_ARITH_TAC ]);;

(* x86 accumulator rows can spell a carry condition as a comparison of
   the 64-bit word value against 2^64.  That comparison is decided by the
   word bound, exactly as in the constant-multiply-module route. *)
let CMR_TWO64_NUM = prove
 (`2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV);;

let CMR_NUM_LE_64 = prove
 (`!w:int64. ~(18446744073709551616 <= val w)`,
  GEN_TAC THEN MP_TAC (ISPEC `w:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[CMR_TWO64_NUM] THEN ARITH_TAC);;

let CMR_NUM_LT_64 = prove
 (`!w:int64. val w < 18446744073709551616`,
  GEN_TAC THEN REWRITE_TAC[SYM CMR_TWO64_NUM; VAL_BOUND_64]);;

let CMR_INT_LE_64 = prove
 (`!w:int64. ~((&18446744073709551616):int <= &(val w))`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LE] THEN
  ACCEPT_TAC (ISPEC `w:int64` CMR_NUM_LE_64));;

let CMR_INT_LT_64 = prove
 (`!w:int64. ((&(val w)):int < &18446744073709551616)`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (ISPEC `w:int64` CMR_NUM_LT_64));;

let CMR_BITVAL_INT_EQ_1 = prove
 (`!b:bool. (&(bitval b):int) = &1 ==> b`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (REWRITE_RULE[INT_OF_NUM_EQ] (ASSUME `(&(bitval b):int) = &1`)) THEN
  REWRITE_TAC[BITVAL_EQ_1]);;

let CMR_BITVAL_INT_EQ_0 = prove
 (`!b:bool. (&(bitval b):int) = &0 ==> ~b`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (REWRITE_RULE[INT_OF_NUM_EQ] (ASSUME `(&(bitval b):int) = &0`)) THEN
  REWRITE_TAC[BITVAL_EQ_0]);;

let CMR_BITVAL_OF_TRUE = prove
 (`!b:bool. b ==> (&(bitval b):int) = &1`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[INT_OF_NUM_EQ; BITVAL_EQ_1] THEN ASM_REWRITE_TAC[]);;

let CMR_BITVAL_OF_FALSE = prove
 (`!b:bool. ~b ==> (&(bitval b):int) = &0`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[INT_OF_NUM_EQ; BITVAL_EQ_0] THEN ASM_REWRITE_TAC[]);;

let CMR_NUM_LT1 = prove
 (`!n:num. n < 1 ==> n = 0`,
  ARITH_TAC);;

let CMR_NUM_POS1 = prove
 (`!n:num. 0 < n /\ n <= 1 ==> n = 1`,
  ARITH_TAC);;

let CMR_BITVAL_INT_LT1 = prove
 (`!b:bool. (&(bitval b):int) < &1 ==> (&(bitval b):int) = &0`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ASSUME `(&(bitval b):int) < &1`) THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN DISCH_TAC THEN
  SUBGOAL_THEN `bitval b = 0` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMR_NUM_LT1 THEN ACCEPT_TAC (ASSUME `bitval b < 1`);
     ASM_REWRITE_TAC[] ]);;

let CMR_BITVAL_INT_GT0 = prove
 (`!b:bool. &0 < (&(bitval b):int) ==> (&(bitval b):int) = &1`,
  GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ASSUME `&0 < (&(bitval b):int)`) THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN DISCH_TAC THEN
  SUBGOAL_THEN `bitval b = 1` ASSUME_TAC THENL
   [ MATCH_MP_TAC CMR_NUM_POS1 THEN CONJ_TAC THENL
      [ ACCEPT_TAC (ASSUME `0 < bitval b`);
        ACCEPT_TAC (ISPEC `b:bool` BITVAL_BOUND) ];
     ASM_REWRITE_TAC[] ]);;

let CMR_BITVAL_NE0 = prove
 (`!b:bool. ~((&(bitval b)):int = &0) <=> ((&(bitval b)):int = &1)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV);;

let CMR_BITVAL_NE1 = prove
 (`!b:bool. ~((&(bitval b)):int = &1) <=> ((&(bitval b)):int = &0)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV);;

let CMR_WORD_CMP_RULES =
  [CMR_INT_LE_64; CMR_INT_LT_64; CMR_NUM_LE_64; CMR_NUM_LT_64;
   CMR_BITVAL_NE0; CMR_BITVAL_NE1;
   BITVAL_CLAUSES; EQ_CLAUSES; NOT_CLAUSES];;

let cmr_int_atom_parts tm =
  match tm with
  | Comb(Const("int_of_num",_), n) -> Some n
  | _ -> None;;

let cmr_val_word tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None;;

let cmr_lf_zero (xs,c) =
  xs = [] && Num.eq_num c cmr_zero;;

let cmr_lf_atoms (xs,_) = List.map fst xs;;

(* ------------------------------------------------------------------------- *)
(* Guarded integer linear close and bounded explicit linear certificate.     *)
(*                                                                           *)
(* The CMUL closure searches hand a depth-limited bundle of decoded          *)
(* equalities, interval bounds and comparison facts to `INT_ARITH_TAC'.  On  *)
(* a large bundle the rational decision procedure allocates without bound    *)
(* (T11.139.17 receipt).  The replacement is structural and generic:         *)
(*   * `cmr_int_arith_guard_limit' is a small assumption-count threshold;    *)
(*     `cmr_guarded_int_arith' refuses general `INT_ARITH_TAC' above it      *)
(*     with a diagnostic and never silently falls back;                     *)
(*   * above the threshold `cmr_linear_cert_prove' solves the rational       *)
(*     Farkas feasibility system over the hypotheses' linear forms with      *)
(*     exact `Num' arithmetic (bounded Phase-I simplex, Bland's rule),       *)
(*     applies bounded Chvatal-Gomory rounding cuts for integer             *)
(*     infeasibility, clears denominators, and replays the certificate with  *)
(*     derived kernel rules only.  No axiom, oracle or unchecked native      *)
(*     computation is used.                                                  *)
(* ------------------------------------------------------------------------- *)

(* BEGIN CMR_CERT_STANDALONE *)

let cmr_eq_scale th k =
  if Num.eq_num k cmr_one then th
  else if Num.eq_num k (Num.minus_num cmr_one) then SYM th
  else if Num.lt_num k cmr_zero then
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit (Num.minus_num k))) (SYM th)
  else
    AP_TERM (mk_comb(bridge_int_mul_tm, bridge_int_lit k)) th;;

let cmr_eq_add th1 th2 =
  MK_COMB(AP_TERM bridge_int_add_tm th1, th2);;

let cmr_int_arith_guard_limit = 8;;

let cmr_pos_le k = ISPEC (mk_numeral k) INT_POS;;

(* ------------------------------------------------------------------------- *)
(* Failed-proof transient heap reclaim (T11.124.2).                          *)
(*                                                                           *)
(* A failed general INT_ARITH_TAC on a large closure leaves the transient   *)
(* search state unreachable in the major heap but uncollected: quick_stat    *)
(* still counts it as live and the next major GC cycle can be scheduled far *)
(* away, so a subsequent attempt stacks gigabytes (measured 21.5 GB at the   *)
(* old 46-assumption failure; a synthetic failed closure left 1.35 GB quick  *)
(* live that Gc.stat reclaimed to 0.039 GB, while the exception message was  *)
(* only 1,735 bytes).  The exception value, bridge memo tables, try_val      *)
(* arguments and probe instrumentation are not the holder.  On any failed    *)
(* certificate attempt, reclaim meaningful growth with a full major GC and   *)
(* bound the failure message.  Success paths do no GC work.                  *)
(* ------------------------------------------------------------------------- *)

let cmr_failure_message_limit = 512;;

let cmr_truncate_failure_message s =
  if String.length s <= cmr_failure_message_limit then s
  else
    String.sub s 0 cmr_failure_message_limit ^
      Printf.sprintf "...(truncated %d bytes)"
        (String.length s - cmr_failure_message_limit);;

let cmr_reclaim_growth_bytes = 32 * 1024 * 1024;;
let cmr_reclaim_count = ref 0;;

let cmr_reclaim_after_failure
    ?(threshold_bytes = cmr_reclaim_growth_bytes) before_live_words =
  let after_live_words = (Gc.quick_stat ()).Gc.live_words in
  let word_bytes = Sys.word_size / 8 in
  if after_live_words > before_live_words &&
     (after_live_words - before_live_words) * word_bytes >= threshold_bytes
  then begin
    incr cmr_reclaim_count;
    Gc.full_major ()
  end;;

let cmr_guarded_int_arith label ths goal =
  let n = List.length ths in
  if n > cmr_int_arith_guard_limit then
    failwith (Printf.sprintf
      "CMR_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d)"
      label n cmr_int_arith_guard_limit)
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try prove(bridge_mk_imps ths goal, INT_ARITH_TAC)
    with Failure s ->
      cmr_reclaim_after_failure before;
      failwith (cmr_truncate_failure_message s)
  end;;

let CMR_NOT_NEG_GE = prove
 (`!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`,
  GEN_TAC THEN INT_ARITH_TAC);;

(* The single discrete integer step used by Chvatal-Gomory rounding:
   for integer `x` and `y`, `x < y + 1` already gives `x <= y`.  Derived
   from `INT_LT_DISCRETE` and addition cancellation; no new axiom. *)
let CMR_INT_LT_SUC_LE = prove
 (`!x y:int. x < y + &1 ==> x <= y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_LT_DISCRETE; INT_LE_RADD]);;

(* Content-addressed memo for closed polynomial identities.  Every entry is
   re-checked to have no hypotheses and exactly the requested conclusion. *)
let cmr_intring_cache_max = 1024;;
let cmr_intring_cache : (int, (term * thm) list) Hashtbl.t = Hashtbl.create 64;;
let cmr_intring_cache_size = ref 0;;
let cmr_intring_cache_reset () =
  Hashtbl.clear cmr_intring_cache;
  cmr_intring_cache_size := 0;;

let cmr_prove_int_ring tm =
  let h = Hashtbl.hash_param 12 128 tm in
  let hit =
    match Hashtbl.find_opt cmr_intring_cache h with
    | None -> None
    | Some entries ->
        List.find_opt (fun (t0, th) ->
            (t0 == tm || aconv t0 tm) && hyp th = [] &&
            (concl th == tm || aconv (concl th) tm)) entries in
  match hit with
  | Some (_, th) -> th
  | None ->
      let th = prove(tm, CONV_TAC INT_RING) in
      if hyp th = [] && aconv (concl th) tm then begin
        if !cmr_intring_cache_size >= cmr_intring_cache_max then
          cmr_intring_cache_reset ();
        let entries =
          match Hashtbl.find_opt cmr_intring_cache h with
          | Some e -> e | None -> [] in
        Hashtbl.replace cmr_intring_cache h ((tm, th) :: entries);
        incr cmr_intring_cache_size
      end;
      th;;

let cmr_cert_lcm a b =
  if Num.eq_num a cmr_zero || Num.eq_num b cmr_zero then cmr_zero
  else Num.div_num (Num.mult_num a b) (gcd_num a b);;

(* Exact rational Phase-I simplex for `A z = b, z >= 0', with Bland's rule.   *)
(* Returns the feasible nonnegative solution or `None' (infeasible).        *)
let cmr_cert_lp_feasible matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then
    failwith "CMR_CERT: simplex matrix/rhs row mismatch";
  if m = 0 then Some (Array.make ncols cmr_zero) else begin
    let total = ncols + m in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) cmr_zero in
      let neg = Num.lt_num rhs.(i) cmr_zero in
      for j = 0 to ncols - 1 do
        let v = matrix.(i).(j) in
        row.(j) <- if neg then Num.minus_num v else v
      done;
      row.(ncols + i) <- cmr_one;
      row.(total) <- if neg then Num.minus_num rhs.(i) else rhs.(i);
      row) in
    let basis = Array.init m (fun i -> ncols + i) in
    let obj = Array.make total cmr_zero in
    for j = 0 to ncols - 1 do
      let s = ref cmr_zero in
      for i = 0 to m - 1 do s := Num.add_num !s tab.(i).(j) done;
      obj.(j) <- Num.minus_num !s
    done;
    let iterations = ref 0 in
    let max_iterations = 20000 in
    let rec loop () =
      let enter = ref (-1) in
      if !iterations < 2000 then begin
        (* Most negative reduced cost, ties to the lowest column index. *)
        let best = ref cmr_zero in
        for j = 0 to total - 1 do
          if Num.lt_num obj.(j) !best then begin
            best := obj.(j); enter := j
          end
        done
      end else begin
        (* Bland's rule guarantees termination on degenerate tails. *)
        let j = ref 0 in
        while !enter < 0 && !j < total do
          if Num.lt_num obj.(!j) cmr_zero then enter := !j;
          incr j
        done
      end;
      if !enter >= 0 then begin
        incr iterations;
        if !iterations > max_iterations then
          failwith "CMR_CERT: simplex iteration budget exceeded";
        let e = !enter in
        let leave = ref (-1) and best = ref cmr_zero in
        for i = 0 to m - 1 do
          let c = tab.(i).(e) in
          if Num.lt_num cmr_zero c then begin
            let theta = Num.div_num tab.(i).(total) c in
            if !leave < 0 || Num.lt_num theta !best ||
               (Num.eq_num theta !best && basis.(i) < basis.(!leave)) then begin
              best := theta; leave := i
            end
          end
        done;
        if !leave < 0 then
          failwith "CMR_CERT: simplex ratio-test failure";
        let l = !leave in
        let piv = tab.(l).(e) in
        for q = 0 to total do
          tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        for i = 0 to m - 1 do
          if i <> l then begin
            let fac = tab.(i).(e) in
            if not (Num.eq_num fac cmr_zero) then
              for q = 0 to total do
                tab.(i).(q) <-
                  Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q))
              done
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac cmr_zero) then
          for q = 0 to total - 1 do
            obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q))
          done;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    let value = ref cmr_zero in
    for i = 0 to m - 1 do
      if basis.(i) >= ncols then value := Num.add_num !value tab.(i).(total)
    done;
    if not (Num.eq_num !value cmr_zero) then (
      None) else begin
      let z = Array.make ncols cmr_zero in
      for i = 0 to m - 1 do
        if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
      done;
      for j = 0 to ncols - 1 do
        if Num.lt_num z.(j) cmr_zero then
          failwith "CMR_CERT: negative solution entry"
      done;
      for i = 0 to m - 1 do
        let s = ref cmr_zero in
        for j = 0 to ncols - 1 do
          let a = matrix.(i).(j) in
          if not (Num.eq_num a cmr_zero) && not (Num.eq_num z.(j) cmr_zero) then
            s := Num.add_num !s (Num.mult_num a z.(j))
        done;
        if not (Num.eq_num !s rhs.(i)) then
          failwith "CMR_CERT: simplex primal replay mismatch"
      done;
      Some z
    end
  end;;

let cmr_cert_lf_le tm =
  match tm with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb -> Some(bridge_lf_add fb (bridge_lf_neg fa))
       | _ -> None)
  | _ -> None;;

let cmr_cert_lf_lt tm =
  match tm with
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match bridge_lf_of_term a, bridge_lf_of_term b with
       | Some fa, Some fb ->
           Some(bridge_lf_add (bridge_lf_add fb (bridge_lf_neg fa))
                              ([], Num.minus_num cmr_one))
       | _ -> None)
  | _ -> None;;

let cmr_cert_lf_eq tm =
  if is_eq tm && type_of (lhand tm) = `:int` then
    match bridge_lf_of_term (lhand tm), bridge_lf_of_term (rand tm) with
    | Some fl, Some fr -> Some(bridge_lf_add fl (bridge_lf_neg fr))
    | _ -> None
  else None;;

let cmr_cg_node_form (f,_,_,_) = f;;
let cmr_cg_node_thunk (_,t,_,_) = t;;
let cmr_cg_node_parents (_,_,p,_) = p;;
let cmr_cg_node_div (_,_,_,d) = d;;

let cmr_cert_form_eq (xs,c) (ys,d) =
  Num.eq_num c d &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t ys)) xs &&
  List.for_all (fun (t,k) ->
      Num.eq_num k (bridge_lf_coeff t xs)) ys;;

let cmr_cert_nonneg hyps_terms g_tm =
  let zero_tm = bridge_int_lit cmr_zero in
  let one_tm = bridge_int_lit cmr_one in
  let sub_tm = `(-):int->int->int` in
  let le_zero_tm = mk_comb(`(<=):int->int->bool`, zero_tm) in
  let eqs = ref [] and ineqs = ref [] in
  List.iteri (fun idx tm ->
      match tm with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
          (match cmr_cert_lf_le tm with
           | Some f -> ineqs := (idx, tm, 0, a, b, f) :: !ineqs
           | None -> ())
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
          (match cmr_cert_lf_lt tm with
           | Some f -> ineqs := (idx, tm, 1, a, b, f) :: !ineqs
           | None -> ())
      | _ when is_eq tm && type_of (lhand tm) = `:int` ->
          (match cmr_cert_lf_eq tm with
           | Some f -> eqs := (idx, tm, f) :: !eqs
           | None -> ())
      | _ -> ()) hyps_terms;
  let eqs = List.rev !eqs and ineqs = List.rev !ineqs in
  let g_form = match bridge_lf_of_term g_tm with
    | Some f -> f
    | None -> failwith "CMR_CERT: goal is not linear" in
  let n_form =
    bridge_lf_add (bridge_lf_scale (Num.minus_num cmr_one) g_form)
                  ([], Num.minus_num cmr_one) in
  let n_tm =
    mk_binop sub_tm (mk_comb(bridge_int_neg_tm, g_tm)) one_tm in
  let atoms =
    setify (List.concat (List.map cmr_lf_atoms
      (g_form :: List.map (fun (_,_,f) -> f) eqs
              @ List.map (fun (_,_,_,_,_,f) -> f) ineqs))) in
  let n_eq = List.length eqs and n_ineq = List.length ineqs in
  let eq_arr = Array.of_list eqs and ineq_arr = Array.of_list ineqs in
  let atoms_arr = Array.of_list atoms in
  let m_atoms = Array.length atoms_arr in
  let base_forms = Array.map (fun (_,_,_,_,_,f) -> f) ineq_arr in
  let nonneg_ineq_th kind tm a b =
    if kind = 0 then
      EQ_MP (SYM (ISPECL [b; a] INT_SUB_LE)) (ASSUME tm)
    else
      let a1 = mk_binop bridge_int_add_tm a one_tm in
      let th1 = EQ_MP (ISPECL [a; b] INT_LT_DISCRETE) (ASSUME tm) in
      EQ_MP (SYM (ISPECL [b; a1] INT_SUB_LE)) th1 in
  let solve_lp ineq_forms_arr =
    try
    let n_all_ineq = Array.length ineq_forms_arr in
    let total_col = 2 * n_eq + n_all_ineq in
    let ncols = total_col + 1 in
    let m = m_atoms + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols cmr_zero) in
    for r = 0 to m - 1 do
      let row = matrix.(r) in
      let coeff f =
        if r < m_atoms then bridge_lf_coeff atoms_arr.(r) (fst f)
        else snd f in
      for i = 0 to n_eq - 1 do
        let (_,_,f) = eq_arr.(i) in
        let c = coeff f in
        row.(i) <- c;
        row.(n_eq + i) <- Num.minus_num c
      done;
      for j = 0 to n_all_ineq - 1 do
        row.(2 * n_eq + j) <- coeff ineq_forms_arr.(j)
      done;
      row.(total_col) <- coeff n_form
    done;
    let rhs = Array.init m (fun r ->
      if r < m_atoms then cmr_zero else Num.minus_num cmr_one) in
    let z = match cmr_cert_lp_feasible matrix rhs ncols with
      | Some z -> z
      | None -> failwith "CMR_CERT_NOMATCH" in
    let res = (z, total_col) in
    res
    with Failure s ->
      raise (Failure s) in
  let cut_forms = ref [] in
  let proof_of_node_opt = ref (None : (int -> thm) option) in
  let base_count_ref = ref 0 in
  let z_and_col =
    try Some (solve_lp base_forms)
    with Failure s when s = "CMR_CERT_NOMATCH" -> None in
  let (z, total_col) =
    match z_and_col with
    | Some res -> res
    | None ->
        let dummy_node = (([], cmr_zero), None, [], cmr_one) in
        let sources = ref [] in
        let add_source form thunk =
          sources := (form, thunk) :: !sources in
        Array.iteri (fun _ (_,tm,kind,a,b,f) ->
            add_source f (fun () -> nonneg_ineq_th kind tm a b)) ineq_arr;
        Array.iteri (fun _ (_,tm,f) ->
            let l = lhand tm and r = rand tm in
            add_source f (fun () ->
                let hle = MP (ISPECL [r; l] INT_EQ_IMP_LE)
                             (SYM (ASSUME tm)) in
                EQ_MP (SYM (ISPECL [l; r] INT_SUB_LE)) hle);
            add_source (bridge_lf_neg f) (fun () ->
                let hle = MP (ISPECL [l; r] INT_EQ_IMP_LE)
                             (ASSUME tm) in
                EQ_MP (SYM (ISPECL [r; l] INT_SUB_LE)) hle)) eq_arr;
        add_source n_form (fun () -> ASSUME (BRIDGE_INT_LE zero_tm n_tm));
        let source_list = List.rev !sources in
        let base_count = List.length source_list in
        base_count_ref := base_count;
        let max_cuts = 64 and max_pairs = 512 and max_rounds = 3 in
        let cap = base_count + max_cuts + 1 in
        let nodes = Array.make cap dummy_node in
        List.iteri (fun i (form, thunk) ->
            nodes.(i) <- (form, Some thunk, [], cmr_one)) source_list;
        let node_count = ref base_count in
        let form_tbl : (int, ((term * Num.num) list * Num.num) list) Hashtbl.t =
          Hashtbl.create 256 in
        let form_hash f = Hashtbl.hash_param 8 64 f in
        let form_exists f =
          match Hashtbl.find_opt form_tbl (form_hash f) with
          | None -> false
          | Some entries ->
              List.exists (fun f0 -> cmr_cert_form_eq f0 f) entries in
        let memo_form f =
          let h = form_hash f in
          let entries =
            match Hashtbl.find_opt form_tbl h with Some e -> e | None -> [] in
          Hashtbl.replace form_tbl h (f :: entries) in
        List.iter (fun (form, _) -> memo_form form) source_list;
        let add_cut_node f parents g =
          if !node_count >= base_count + max_cuts then false
          else if form_exists f then false
          else begin
            nodes.(!node_count) <- (f, None, parents, g);
            incr node_count;
            memo_form f;
            true
          end in
        let try_add_cut ids weights =
          if !node_count >= base_count + max_cuts then ()
          else begin
            let forms = List.map (fun i -> cmr_cg_node_form nodes.(i)) ids in
            let comb = ref ([], cmr_zero) in
            List.iter2 (fun form w ->
                comb := bridge_lf_add !comb (bridge_lf_scale w form))
              forms weights;
            let (xs,c) = !comb in
            if List.for_all (fun (_,k) -> Num.is_integer_num k) xs &&
               Num.is_integer_num c then begin
              let g = List.fold_left (fun acc (_,k) ->
                  let ak = Num.abs_num k in
                  if Num.eq_num ak cmr_zero then acc
                  else if Num.eq_num acc cmr_zero then ak
                  else gcd_num acc ak) cmr_zero xs in
              if Num.gt_num g cmr_one then begin
                let q = Num.floor_num (Num.div_num c g) in
                let rem = Num.sub_num c (Num.mult_num g q) in
                if not (Num.eq_num rem cmr_zero) &&
                   Num.le_num cmr_zero rem && Num.lt_num rem g then begin
                  let xs' = List.map (fun (a,k) ->
                      let kq = Num.div_num k g in
                      if not (Num.is_integer_num kq) then
                        failwith "CMR_CERT: non-integral CG coefficient";
                      (a, kq)) xs in
                  let parents = List.filter (fun (_,w) ->
                      not (Num.eq_num w cmr_zero))
                      (List.combine ids weights) in
                  ignore (add_cut_node (xs', q) parents g)
                end
              end
            end
          end in
        for i = 0 to base_count - 1 do
          try_add_cut [i] [cmr_one]
        done;
        let pairs_checked = ref 0 in
        for _ = 1 to max_rounds do
          let before = !node_count in
          let i = ref 0 in
          while !i < before && !node_count < base_count + max_cuts &&
                !pairs_checked < max_pairs do
            let j = ref (!i + 1) in
            while !j < before && !node_count < base_count + max_cuts &&
                  !pairs_checked < max_pairs do
              let fi = cmr_cg_node_form nodes.(!i)
              and fj = cmr_cg_node_form nodes.(!j) in
              let share = List.exists (fun (a,_) ->
                  List.exists (fun (b,_) -> aconv a b) (fst fj)) (fst fi) in
              if share then begin
                incr pairs_checked;
                try_add_cut [!i; !j] [cmr_one; cmr_one]
              end;
              incr j
            done;
            incr i
          done
        done;
        let cuts_rev = ref [] in
        for i = base_count to !node_count - 1 do
          cuts_rev := cmr_cg_node_form nodes.(i) :: !cuts_rev
        done;
        let cuts = List.rev !cuts_rev in
        cut_forms := cuts;
        let cut_arr = Array.of_list cuts in
        let all_forms = Array.append base_forms cut_arr in
        let res = solve_lp all_forms in
        let proof_cache = ref [] in
        let rec proof_of_node idx =
          try List.assoc idx !proof_cache with Not_found ->
            let node = nodes.(idx) in
            let th =
              match cmr_cg_node_thunk node with
              | Some f -> f ()
              | None ->
                  let parents = cmr_cg_node_parents node in
                  let pieces = List.map (fun (pi,w) ->
                      let hp = proof_of_node pi in
                      let p = rand (concl hp) in
                      if Num.eq_num w cmr_one then (hp, p)
                      else
                        let hs = MP (ISPECL [bridge_int_lit w; p] INT_LE_MUL)
                                   (CONJ (cmr_pos_le w) hp) in
                        (hs, rand (concl hs))) parents in
                  let (h_sum,s_tm) = match pieces with
                    | [] -> failwith "CMR_CERT: empty CG proof step"
                    | (h0,p0)::rest ->
                        List.fold_left (fun (h,p) (h2,p2) ->
                            let h' = MP (ISPECL [p; p2] INT_LE_ADD)
                                       (CONJ h h2) in
                            (h', rand (concl h'))) (h0,p0) rest in
                  let f_raw = List.fold_left (fun acc (pi,w) ->
                      bridge_lf_add acc
                        (bridge_lf_scale w (cmr_cg_node_form nodes.(pi))))
                      ([], cmr_zero) parents in
                  let f_raw_tm = bridge_lf_term f_raw in
                  let h_norm =
                    if aconv s_tm f_raw_tm then h_sum
                    else
                      let heq = prove(mk_eq(s_tm, f_raw_tm),
                                      CONV_TAC INT_RING) in
                      EQ_MP (AP_TERM le_zero_tm heq) h_sum in
                  let g = cmr_cg_node_div node in
                  if Num.eq_num g cmr_one then h_norm
                  else begin
                    let q_cut = snd (cmr_cg_node_form node) in
                    let r = Num.sub_num (snd f_raw)
                        (Num.mult_num g q_cut) in
                    let target_tm = bridge_lf_term (cmr_cg_node_form node) in
                    let gtm = bridge_int_lit g in
                    let prod_tm = mk_binop bridge_int_mul_tm gtm target_tm in
                    let rhs_term = mk_binop bridge_int_add_tm prod_tm
                        (bridge_int_lit r) in
                    let heq2 = prove(mk_eq(f_raw_tm, rhs_term),
                                     CONV_TAC INT_RING) in
                    let h_rw = EQ_MP (AP_TERM le_zero_tm heq2) h_norm in
                    let h_rpos = prove
                        (mk_binop `(<):int->int->bool` zero_tm gtm,
                         CONV_TAC INT_REDUCE_CONV) in

                    let h_rlt = prove
                        (mk_binop `(<):int->int->bool`
                           (bridge_int_lit r) gtm,
                         CONV_TAC INT_REDUCE_CONV) in
                    let h_lt0 = EQ_MP
                        (SYM (ISPECL [bridge_int_lit r; gtm; prod_tm]
                               INT_LT_RADD))
                        h_rlt in
                    let h_lt1 = CONV_RULE
                        (LAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt0 in
                    let h_lt2 = CONV_RULE
                        (RAND_CONV (REWR_CONV INT_ADD_SYM)) h_lt1 in
                    let tp1 = mk_binop bridge_int_add_tm target_tm one_tm in
                    let b_tm = mk_binop bridge_int_mul_tm gtm tp1 in
                    let rhs_eq = prove
                        (mk_eq(mk_binop bridge_int_add_tm prod_tm gtm, b_tm),
                         CONV_TAC INT_RING) in
                    let h_lt_step = CONV_RULE
                        (RAND_CONV (REWR_CONV rhs_eq)) h_lt2 in
                    let h_posprod = MP
                        (ISPECL [zero_tm; rhs_term; b_tm] INT_LET_TRANS)
                        (CONJ h_rw h_lt_step) in
                    let iff = MP
                        (ISPECL [zero_tm; tp1; gtm] INT_LT_LMUL_EQ)
                        h_rpos in
                    let iff' = REWRITE_RULE[INT_MUL_RZERO] iff in
                    let h_lt_mul = EQ_MP iff' h_posprod in
                    MP (ISPECL [zero_tm; target_tm] CMR_INT_LT_SUC_LE)
                       h_lt_mul
                  end in
            proof_cache := (idx, th) :: !proof_cache;
            th in
        proof_of_node_opt := Some proof_of_node;
        res in
  let n_cut = List.length !cut_forms in
  let lam i = Num.sub_num z.(i) z.(n_eq + i) in
  let mu j = z.(2 * n_eq + j) in
  let mu_cut k = z.(2 * n_eq + n_ineq + k) in
  let nu = z.(total_col) in
  (* Exact rational replay of the certificate before any proof is built. *)
  let comb = ref ([], cmr_zero) in
  for i = 0 to n_eq - 1 do
    let (_,_,f) = eq_arr.(i) in
    comb := bridge_lf_add !comb (bridge_lf_scale (lam i) f)
  done;
  for j = 0 to n_ineq - 1 do
    let (_,_,_,_,_,f) = ineq_arr.(j) in
    comb := bridge_lf_add !comb (bridge_lf_scale (mu j) f)
  done;
  List.iteri (fun k f ->
      comb := bridge_lf_add !comb (bridge_lf_scale (mu_cut k) f))
    !cut_forms;
  comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
  if fst !comb <> [] ||
     not (Num.eq_num (snd !comb) (Num.minus_num cmr_one)) then
    failwith "CMR_CERT: rational certificate replay mismatch";
  let den_acc = ref cmr_one in
  let add_den q =
    den_acc := cmr_cert_lcm !den_acc
      (Num.abs_num (snd (numdom q))) in
  for i = 0 to n_eq - 1 do add_den (lam i) done;
  for j = 0 to n_ineq - 1 do add_den (mu j) done;
  for k = 0 to n_cut - 1 do add_den (mu_cut k) done;
  add_den nu;
  let D = !den_acc in
  if not (Num.is_integer_num D) || Num.le_num D cmr_zero then
    failwith "CMR_CERT: invalid cleared denominator";
  let int_w q =
    let w = Num.mult_num q D in
    if not (Num.is_integer_num w) then
      failwith "CMR_CERT: non-integral cleared weight";
    w in
  (* Equality combination `EL = ER'. *)
  let eq_pieces = List.filter_map (fun i ->
      let (_,tm,_) = eq_arr.(i) in
      let w = int_w (lam i) in
      if Num.eq_num w cmr_zero then None
      else Some(cmr_eq_scale (ASSUME tm) w)) (List.init n_eq (fun i -> i)) in
  let eq_combo_opt =
    match eq_pieces with
    | [] -> None
    | p0 :: ps -> Some(List.fold_left cmr_eq_add p0 ps) in
  (* Inequality combination `0 <= I_sum'. *)
  let le_pieces = ref [] in
  for j = 0 to n_ineq - 1 do
    let (_,tm,kind,a,b,_) = ineq_arr.(j) in
    let m = int_w (mu j) in
    if Num.lt_num m cmr_zero then
      failwith "CMR_CERT: negative inequality multiplier";
    if not (Num.eq_num m cmr_zero) then begin
      let h0 = nonneg_ineq_th kind tm a b in
      let p = rand (concl h0) in
      if Num.eq_num m cmr_one then le_pieces := (h0, p) :: !le_pieces
      else begin
        let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                   (CONJ (cmr_pos_le m) h0) in
        le_pieces := (hs, rand (concl hs)) :: !le_pieces
      end
    end
  done;
  (match !proof_of_node_opt with
   | None -> ()
   | Some proof_of_node ->
       for k = 0 to n_cut - 1 do
         let m = int_w (mu_cut k) in
         if Num.lt_num m cmr_zero then
           failwith "CMR_CERT: negative cut multiplier";
         if not (Num.eq_num m cmr_zero) then begin
           let th_cut = proof_of_node (!base_count_ref + k) in
           let p = rand (concl th_cut) in
           if Num.eq_num m cmr_one then
             le_pieces := (th_cut, p) :: !le_pieces
           else begin
             let hs = MP (ISPECL [bridge_int_lit m; p] INT_LE_MUL)
                        (CONJ (cmr_pos_le m) th_cut) in
             le_pieces := (hs, rand (concl hs)) :: !le_pieces
           end
         end
       done);
  let nu_w = int_w nu in
  if Num.lt_num nu_w cmr_zero then
    failwith "CMR_CERT: negative goal-negation multiplier";
  if not (Num.eq_num nu_w cmr_zero) then begin
    let ptm = BRIDGE_INT_LE zero_tm n_tm in
    let h0 = ASSUME ptm in
    if Num.eq_num nu_w cmr_one then le_pieces := (h0, n_tm) :: !le_pieces
    else begin
      let hs = MP (ISPECL [bridge_int_lit nu_w; n_tm] INT_LE_MUL)
                 (CONJ (cmr_pos_le nu_w) h0) in
      le_pieces := (hs, rand (concl hs)) :: !le_pieces
    end
  end;
  let le_pieces = List.rev !le_pieces in
  let (h_le_sum, i_sum_tm) =
    match le_pieces with
    | [] -> (ISPEC zero_tm INT_LE_REFL, zero_tm)
    | (h0, p0) :: rest ->
        List.fold_left (fun (h, p) (h2, p2) ->
            let h' = MP (ISPECL [p; p2] INT_LE_ADD) (CONJ h h2) in
            (h', rand (concl h'))) (h0, p0) rest in
  let minus_D_tm = bridge_int_lit (Num.minus_num D) in
  let h_isum_eq =
    match eq_combo_opt with
    | None ->
        cmr_prove_int_ring (mk_eq(i_sum_tm, minus_D_tm))
    | Some eq_combo ->
        let el = lhand (concl eq_combo)
        and er = rand (concl eq_combo) in
        let eq_delta = mk_binop sub_tm el er in
        let h_eq0 = EQ_MP (SYM (ISPECL [el; er] INT_SUB_0)) eq_combo in
        let h_add_zero =
          TRANS (MK_COMB(AP_TERM bridge_int_add_tm h_eq0, REFL i_sum_tm))
                (ISPEC i_sum_tm INT_ADD_LID) in
        let h_id =
          cmr_prove_int_ring (mk_eq(mk_binop bridge_int_add_tm eq_delta i_sum_tm,
                      minus_D_tm)) in
        TRANS (SYM h_add_zero) h_id in
  let h_le_false = EQ_MP (AP_TERM le_zero_tm h_isum_eq) h_le_sum in
  let p_ground = BRIDGE_INT_LE zero_tm minus_D_tm in
  let h_not_ground =
    let hP = ASSUME p_ground in
    NOT_INTRO (DISCH p_ground (EQ_MP (INT_LE_CONV p_ground) hP)) in
  let fth = MP (NOT_ELIM h_not_ground) h_le_false in
  let p_neg = BRIDGE_INT_LE zero_tm n_tm in
  let h_not_neg = NOT_INTRO (DISCH p_neg fth) in
  let h_goal = EQ_MP (SPEC g_tm CMR_NOT_NEG_GE) h_not_neg in
  h_goal;;

let cmr_linear_cert_prove ths goal =
  let hyps_terms = List.map concl ths in
  let goff = `(-):int->int->int` in
  let finish h_goal =
    let th = itlist (fun tm t -> DISCH tm t) hyps_terms h_goal in
    let expected = bridge_mk_imps ths goal in
    if not (aconv (concl th) expected) then
      failwith "CMR_CERT: conclusion mismatch";
    if hyp th <> [] then
      failwith "CMR_CERT: certificate left hypotheses";
    th in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      let g_tm = mk_binop goff b a in
      let h_raw = cmr_cert_nonneg hyps_terms g_tm in
      finish (EQ_MP (ISPECL [b; a] INT_SUB_LE) h_raw)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      let a1 = mk_binop bridge_int_add_tm a (bridge_int_lit cmr_one) in
      let g_tm = mk_binop goff b a1 in
      let h_raw = cmr_cert_nonneg hyps_terms g_tm in
      let h_le = EQ_MP (ISPECL [b; a1] INT_SUB_LE) h_raw in
      finish (EQ_MP (SYM (ISPECL [a; b] INT_LT_DISCRETE)) h_le)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      let l = lhand goal and r = rand goal in
      let h_lr = EQ_MP (ISPECL [r; l] INT_SUB_LE)
                   (cmr_cert_nonneg hyps_terms (mk_binop goff r l)) in
      let h_rl = EQ_MP (ISPECL [l; r] INT_SUB_LE)
                   (cmr_cert_nonneg hyps_terms (mk_binop goff l r)) in
      let h_eq = EQ_MP (ISPECL [l; r] INT_LE_ANTISYM) (CONJ h_lr h_rl) in
      finish h_eq
  | _ when aconv goal `F` ->
      let h = cmr_cert_nonneg hyps_terms
          (bridge_int_lit (Num.minus_num cmr_one)) in
      let p_ground = concl h in
      finish (EQ_MP (INT_LE_CONV p_ground) h)
  | _ -> failwith "CMR_CERT: unsupported goal shape";;

(* The guarded implication close used by the CMUL closure searches.  Above the
   threshold only the bounded explicit linear certificate is attempted; there
   is no fallback to general `INT_ARITH_TAC' over a large hypothesis bundle. *)
let cmr_prove_imps label ths goal =
  let n = List.length ths in
  if n <= cmr_int_arith_guard_limit then
    cmr_guarded_int_arith label ths goal
  else begin
    let before = (Gc.quick_stat ()).Gc.live_words in
    try cmr_linear_cert_prove ths goal
    with Failure s ->
      cmr_reclaim_after_failure before;
      let msg =
        if s = "CMR_CERT_NOMATCH" then
          Printf.sprintf
            "CMR_CERT_NOMATCH: no explicit linear certificate for %s (%d assumptions)"
            label n
        else
          Printf.sprintf
            "CMR_ARITH_GUARD: refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d): %s"
            label n cmr_int_arith_guard_limit s in
      failwith (cmr_truncate_failure_message msg)
  end;;

(* END CMR_CERT_STANDALONE *)

let cmr_val_hi_le atom w =
  if type_of w = `:int64` then ISPEC w CMR_VAL_HI_64
  else begin
    let bits = bridge_word_width (type_of w) in
    let hi = Num.sub_num (cmr_pow2 bits) cmr_one in
    let h = cmr_norm_th (BRIDGE_BOUND_VAL_HI w) in
    let goal = mk_binop `(<=):int->int->bool` atom (bridge_int_lit hi) in
    let th = cmr_prove_imps "cmr_val_hi_le" [h] goal in
    MP th h
  end;;

(* bounds table: atom -> (lower option, upper option), each (value, theorem).
   Lower theorem proves `lit v <= atom`; upper theorem proves `atom <= lit v`. *)

let cmr_tbl_find tbl t =
  try snd (List.find (fun (u,_) -> aconv u t) tbl)
  with Not_found -> (None,None);;

let cmr_tbl_set tbl t e =
  (t,e) :: List.filter (fun (u,_) -> not (aconv u t)) tbl;;

let cmr_initial_tbl atoms =
  List.fold_left (fun tbl t ->
    match t with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) ->
        let lo = (cmr_zero, BRIDGE_BOUND_NONNEG t) in
        let hi = (cmr_one, BRIDGE_BOUND_BITVAL_HI t) in
        cmr_tbl_set tbl t (Some lo, Some hi)
    | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) ->
        let bits = bridge_word_width (type_of w) in
        let hi_v = Num.sub_num (cmr_pow2 bits) cmr_one in
        let lo = (cmr_zero, BRIDGE_BOUND_NONNEG t) in
        let hi = (hi_v, cmr_val_hi_le t w) in
        cmr_tbl_set tbl t (Some lo, Some hi)
    | Comb(Const("int_of_num",_),_) ->
        let lo = (cmr_zero, BRIDGE_BOUND_NONNEG t) in
        cmr_tbl_set tbl t (Some lo, None)
    | _ -> tbl) [] atoms;;

let cmr_contra_ref = ref (None : thm option);;


let cmr_bound_tgt atom side v =
  if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) atom
  else BRIDGE_INT_LE atom (bridge_int_lit v);;

let cmr_prove_bound atom ths side v =
  let goal = cmr_bound_tgt atom side v in
  let th = cmr_prove_imps "cmr_prove_bound" ths goal in
  List.fold_left (fun acc h -> MP acc h) th ths;;

let cmr_contradiction lo_th hi_th lo hi =
  if not (Num.lt_num hi lo) then failwith "cmr_contradiction: not contradictory" else
  let th = cmr_prove_imps "cmr_contradiction" [lo_th; hi_th] `F` in
  let fth = List.fold_left (fun acc h -> MP acc h) th [lo_th; hi_th] in
  cmr_contra_ref := Some fth;
  failwith "CMR_REAL_CONTRADICTION";;

(* bounds of the rest of a row on one side; side 0 = lower, 1 = upper. *)
let cmr_rest_bounds tbl xs c a side =
  List.fold_left (fun acc (x,k) ->
    if aconv x a || Num.eq_num k cmr_zero then acc else
    match acc with
    | None -> None
    | Some (v,ths) ->
        let (lo,hi) = cmr_tbl_find tbl x in
        let positive = Num.lt_num cmr_zero k in
        let needs_lo = if side = 0 then positive else not positive in
        let bnd = if needs_lo then lo else hi in
        (match bnd with
         | None -> None
         | Some(bv,bth) ->
             Some(Num.add_num v (Num.mult_num k bv), bth :: ths)))
    (Some(c,[])) xs;;

let cmr_try_row tbl th (xs,c) changed =
  List.fold_left (fun tbl (a,k) ->
    if Num.eq_num k cmr_zero then tbl else
    let rest_lo = cmr_rest_bounds tbl xs c a 0 in
    let rest_hi = cmr_rest_bounds tbl xs c a 1 in
    let tbl = ref tbl in
    (* lower bound on a *)
    let tbl = match rest_lo, rest_hi with
      | Some(rlo,rlo_ths), Some(rhi,rhi_ths) ->
          let positive = Num.lt_num cmr_zero k in
          let (qlo,lo_ths) = if positive then
              (Num.div_num (Num.minus_num rhi) k, rhi_ths)
            else
              (Num.div_num (Num.minus_num rlo) k, rlo_ths) in
          let (qhi,hi_ths) = if positive then
              (Num.div_num (Num.minus_num rlo) k, rlo_ths)
            else
              (Num.div_num (Num.minus_num rhi) k, rhi_ths) in
          let alo = Num.ceiling_num qlo and ahi = Num.floor_num qhi in
          let (lo_cur,hi_cur) = cmr_tbl_find !tbl a in
          let tbl1 =
            match lo_cur with
            | Some(lv,_) when Num.le_num alo lv ->
                (match hi_cur with
                 | Some(hv,hth) when Num.lt_num hv alo ->
                     let lo_th = cmr_prove_bound a (th :: lo_ths) 0 alo in
                     cmr_contradiction lo_th hth alo hv
                 | _ -> !tbl)
            | _ ->
                let lo_th = cmr_prove_bound a (th :: lo_ths) 0 alo in
                (match hi_cur with
                 | Some(hv,hth) when Num.lt_num hv alo ->
                     cmr_contradiction lo_th hth alo hv
                 | _ -> ());
                changed := true;
                let (l0,h0) = cmr_tbl_find !tbl a in
                cmr_tbl_set !tbl a (Some(alo,lo_th), h0) in
          let (lo_cur2,hi_cur2) = cmr_tbl_find tbl1 a in
          let tbl2 =
            match hi_cur2 with
            | Some(hv,_) when Num.le_num hv ahi ->
                (match lo_cur2 with
                 | Some(lv,lth) when Num.lt_num ahi lv ->
                     let hi_th = cmr_prove_bound a (th :: hi_ths) 1 ahi in
                     cmr_contradiction lth hi_th lv ahi
                 | _ -> tbl1)
            | _ ->
                let hi_th = cmr_prove_bound a (th :: hi_ths) 1 ahi in
                (match lo_cur2 with
                 | Some(lv,lth) when Num.lt_num ahi lv ->
                     cmr_contradiction lth hi_th lv ahi
                 | _ -> ());
                changed := true;
                let (l1,_) = cmr_tbl_find tbl1 a in
                cmr_tbl_set tbl1 a (l1, Some(ahi,hi_th)) in
          tbl2
      | _ -> !tbl in
    tbl) tbl xs;;

let cmr_propagate rows tbl0 =
  let rec loop tbl it =
    if it > 1000 then failwith "cmr_propagate: iteration limit" else
    let changed = ref false in
    let tbl' = List.fold_left (fun tbl (th,form) ->
        cmr_try_row tbl th form changed) tbl rows in
    if !changed then loop tbl' (it+1) else tbl'
  in loop tbl0 0;;

let cmr_initial_rows asl =
  List.filter_map (fun (_,th) ->
    match bridge_lf_row_of_thm th with
    | Some f when not (cmr_lf_zero f) -> Some(th,f)
    | _ -> None) asl;;

let cmr_collect_atoms rows =
  setify (List.concat (List.map (fun (_,(xs,_)) -> List.map fst xs) rows));;

let cmr_forced_eqs tbl atoms =
  List.filter_map (fun a ->
    let (lo,hi) = cmr_tbl_find tbl a in
    match lo,hi with
    | Some(lv,lth), Some(hv,hth) when Num.eq_num lv hv ->
        let goal = mk_eq(a, bridge_int_lit lv) in
        let th = prove(bridge_mk_imps [lth; hth] goal, INT_ARITH_TAC) in
        let eqth = List.fold_left (fun acc h -> MP acc h) th [lth; hth] in
        Some(a,lv,eqth)
    | _ -> None) atoms;;

(* Solver: express goal form as a rational linear combination of row forms. *)
let cmr_combo_addc xs key k =
  if Num.eq_num k cmr_zero then xs else
  let rec go acc = function
    | [] -> List.rev ((key,k)::acc)
    | (s,j)::rest when s = key ->
        let j' = Num.add_num j k in
        if Num.eq_num j' cmr_zero then List.rev_append acc rest
        else List.rev_append acc ((s,j')::rest)
    | p::rest -> go (p::acc) rest in
  go [] xs;;

let cmr_combo_add xs ys =
  List.fold_left (fun a (k,j) -> cmr_combo_addc a k j) xs ys;;

let cmr_combo_scale k xs =
  if Num.eq_num k cmr_zero then []
  else List.map (fun (i,j) -> (i, Num.mult_num k j)) xs;;

let cmr_solve_linear goal rows =
  let reduce f cb basis =
    List.fold_left (fun (f,cb) (p,bf,bcb) ->
        let coeff = bridge_lf_coeff p (fst f) in
        if Num.eq_num coeff cmr_zero then (f,cb) else
        let pc = bridge_lf_coeff p (fst bf) in
        if Num.eq_num pc cmr_zero then (f,cb) else
        let alpha = Num.div_num coeff pc in
        let f' = bridge_lf_add f (bridge_lf_scale (Num.minus_num alpha) bf) in
        let cb' = cmr_combo_add cb
                    (cmr_combo_scale (Num.minus_num alpha) bcb) in
        (f',cb')) (f,cb) basis in
  let basis = ref [] in
  List.iteri (fun i f ->
      let (fr,cr) = reduce f [(i, cmr_one)] !basis in
      if not (cmr_lf_zero fr) then begin
        let pivot = fst (List.hd (fst fr)) in
        basis := !basis @ [(pivot,fr,cr)]
      end) rows;
  let (res,cb) = reduce goal [] !basis in
  if not (cmr_lf_zero res) then
    failwith "CMR_REAL: target is not in the linear span of decoded rows";
  let lcm a b =
    if Num.eq_num a cmr_zero || Num.eq_num b cmr_zero then cmr_zero
    else let g = gcd_num a b in Num.div_num (Num.mult_num a b) g in
  let den = List.fold_left (fun acc (_,q) ->
      let (_,d) = numdom q in lcm acc (Num.abs_num d)) cmr_one cb in
  List.filter_map (fun (i,q) ->
      let (n,d) = numdom q in
      let w = Num.mult_num n (Num.div_num den d) in
      if Num.eq_num w cmr_zero then None
      else if not (Num.is_integer_num w) then
        failwith "CMR_REAL: non-integral certificate weight"
      else Some(i,w)) cb;;

(* Unit elimination for the quotient residual (port of the offline model). *)
let cmr_unit_elim target rows free =
  let cur = ref target in
  let rs = ref (List.map (fun f -> f) rows) in
  let pivots = ref [] in
  let choose_pivot a =
    List.exists (aconv a) !pivots || List.exists (aconv a) free in
  let changed = ref true in
  while !changed do
    changed := false;
    let found = ref None in
    let ri = ref 0 in
    List.iter (fun (row:(term*Num.num) list * Num.num) ->
      let (d,_) = row in
      if !found = None then begin
        let cands = List.filter_map (fun (a,k) ->
            if Num.eq_num (Num.abs_num k) cmr_one &&
               not (choose_pivot a) then Some a else None) d in
        if cands <> [] then begin
          let in_cur a = not (Num.eq_num (bridge_lf_coeff a (fst !cur)) cmr_zero) in
          let appears_elsewhere a =
            List.exists (fun (d2,_) ->
              (d2 != d) && not (Num.eq_num (bridge_lf_coeff a d2) cmr_zero)) !rs in
          let pick =
            try List.find in_cur cands with Not_found ->
            try List.find appears_elsewhere cands with Not_found ->
              List.hd cands in
          found := Some(!ri,pick)
        end
      end;
      ri := !ri + 1) !rs;
    match !found with
    | None -> changed := false
    | Some (rindex,a) ->
        let row = List.nth !rs rindex in
        let (d,c) = row in
        let sign = bridge_lf_coeff a d in
        let rest = (List.filter (fun (x,_) -> not (aconv x a)) d, c) in
        let expr = bridge_lf_scale (Num.minus_num sign) rest in
        let ka = bridge_lf_coeff a (fst !cur) in
        if not (Num.eq_num ka cmr_zero) then begin
          let cur_wo = (List.filter (fun (x,_) -> not (aconv x a)) (fst !cur), snd !cur) in
          cur := bridge_lf_add cur_wo (bridge_lf_scale ka expr)
        end;
        let newrs = List.mapi (fun rj rowj ->
            if rj = rindex then None else
            let (dj,cj) = rowj in
            let ka = bridge_lf_coeff a dj in
            if Num.eq_num ka cmr_zero then Some rowj else
            let wo = (List.filter (fun (x,_) -> not (aconv x a)) dj, cj) in
            Some (bridge_lf_add wo (bridge_lf_scale ka expr))) !rs in
        rs := List.filter_map (fun x -> x) newrs;
        pivots := a :: !pivots;
        changed := true
  done;
  !cur;;

(* Rational row reduction of the target against the decoded rows.  Unlike
   unit elimination this can pivot weighted carry atoms (for example a carry
   with coefficient 2^64 in an accumulator row).  Free input atoms are never
   pivoted. *)
let cmr_eliminate target rows free =
  let is_free a = List.exists (aconv a) free in
  let abs_num k = Num.abs_num k in
  let pick_pivot f =
    let atoms = List.filter (fun (a,k) ->
        not (Num.eq_num k cmr_zero) && not (is_free a)) (fst f) in
    let rec best cur = function
      | [] -> cur
      | (a,k)::rest ->
          let score = abs_num k in
          (match cur with
           | None -> best (Some(a,k,score)) rest
           | Some(_,_,s) ->
               let better =
                 if Num.eq_num score cmr_one && not (Num.eq_num s cmr_one) then true
                 else if Num.eq_num s cmr_one then false
                 else Num.lt_num score s in
               best (if better then Some(a,k,score) else cur) rest) in
    best None atoms in
  let basis = ref [] in
  List.iter (fun f0 ->
      let rec reduce f =
        match !basis with
        | [] -> f
        | (p,bf)::rest ->
            let coeff = bridge_lf_coeff p (fst f) in
            if Num.eq_num coeff cmr_zero then reduce f
            else
              let alpha = Num.div_num coeff (bridge_lf_coeff p (fst bf)) in
              reduce (bridge_lf_add f (bridge_lf_scale (Num.minus_num alpha) bf)) in
      let f = List.fold_left (fun acc (p,bf) ->
          let coeff = bridge_lf_coeff p (fst acc) in
          if Num.eq_num coeff cmr_zero then acc
          else
            let alpha = Num.div_num coeff (bridge_lf_coeff p (fst bf)) in
            bridge_lf_add acc (bridge_lf_scale (Num.minus_num alpha) bf)) f0 !basis in
      let _ = reduce in
      match pick_pivot f with
      | None -> ()
      | Some(p,coeff,_) ->
          let inv = Num.div_num cmr_one coeff in
          let bf = bridge_lf_scale inv f in
          basis := !basis @ [(p,bf)]) rows;
  let f = List.fold_left (fun acc (p,bf) ->
      let coeff = bridge_lf_coeff p (fst acc) in
      if Num.eq_num coeff cmr_zero then acc
      else
        let alpha = Num.div_num coeff (bridge_lf_coeff p (fst bf)) in
        bridge_lf_add acc (bridge_lf_scale (Num.minus_num alpha) bf)) target !basis in
  f;;

let cmr_quotient pnum residual =
  let (xs,c) = residual in
  let div_chk k =
    let q = Num.quo_num k pnum in
    if not (Num.eq_num (Num.mod_num k pnum) cmr_zero) ||
       not (Num.eq_num (Num.mult_num q pnum) k) then
      failwith "CMR_REAL: residual is not a multiple of the modulus";
    if Num.lt_num q cmr_zero then
      failwith "CMR_REAL: quotient residual has a negative coefficient";
    q in
  let xq = List.filter_map (fun (a,k) ->
      let q = div_chk k in
      if Num.eq_num q cmr_zero then None else Some(a,q)) xs in
  let cq = div_chk c in
  (xq, cq);;

(* Build a num expression from a linear form whose atoms are &(num term). *)
let cmr_num_of_atom atom =
  match atom with
  | Comb(Const("int_of_num",_), n) -> n
  | _ -> failwith "CMR_REAL: non-int_of_num atom in quotient";;

let cmr_num_lin_term (xs,c) =
  let terms = List.filter_map (fun (a,k) ->
      if Num.eq_num k cmr_zero then None else
      let n = cmr_num_of_atom a in
      let t = if Num.eq_num k cmr_one then n
              else mk_binop `(*):num->num->num` (mk_numeral k) n in
      Some t) xs in
  let terms = if Num.eq_num c cmr_zero then terms else terms @ [mk_numeral c] in
  match terms with
  | [] -> `0`
  | t::ts -> List.fold_left (fun a b -> mk_binop `(+):num->num->num` a b) t ts;;

(* build combined theorem for weights over rows (th, form) *)

let cmr_combine_theorems rows weights =
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k cmr_zero then None else
      let th = fst (List.nth rows i) in
      if Num.lt_num k cmr_zero then
        Some (cmr_eq_scale (SYM th) (Num.minus_num k))
      else
        Some (cmr_eq_scale th k)) weights in
  match pieces with
  | [] -> failwith "CMR_REAL: empty linear combination"
  | p0 :: ps -> List.fold_left (fun acc p -> cmr_eq_add acc p) p0 ps;;

let CMR_FACTOR_SPLIT = prove
 (`!p q r b:num. ((q * p + r) * b) MOD p = (r * b) MOD p`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `(q * p + r) * b = (q * b) * p + r * b`
    (fun th -> REWRITE_TAC[th; CONJUNCT1 MOD_MULT_ADD]) THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_AC]);;

let CMR_MOD_UNIQ_CURRY = prove
 (`!p r a Q W:num. 0 < p ==> r * a = Q * p + W ==> W < p ==> (r * a) MOD p = W`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `Q:num` THEN ASM_REWRITE_TAC[]);;

let CMR_LE_FALSE_LT = prove
 (`!x y:int. (x <= y ==> F) <=> y < x`,
  REPEAT GEN_TAC THEN REWRITE_TAC[INT_NOT_LE]);;

let CMR_LT_LT = prove
 (`!x y:num. ((&x:int) < &y) <=> x < y`,
  REWRITE_TAC[INT_OF_NUM_LT]);;

let CMR_WORD_FLAG_TRUE = prove
 (`!b:bool. ~((if b then (word 1:int64) else word 0) = word 0) <=> b`,
  GEN_TAC THEN ASM_CASES_TAC `b:bool` THEN ASM_REWRITE_TAC[WORD_NE_10]);;

(* Try to prove a single atom is 0 or 1 from a depth-limited closure of
   equalities and interval bounds using INT_ARITH.  This is generic: no atom
   names are inspected; the closure is grown by shared atoms. *)
let cmr_row_atoms (th, (xs, _)) =
  ignore th; List.map fst xs;;

(* Turn a boolean comparison hypothesis (or its negation) into an integer
   comparison fact usable by INT_ARITH.  Non-comparison hypotheses yield
   None. *)
let cmr_arith_fact_of_th th =
  let is_cmp_int tm =
    is_binop `(<=):int->int->bool` tm || is_binop `(<):int->int->bool` tm in
  let pt = concl th in
  if is_cmp_int pt then Some th
  else if is_neg pt then
    let rewritten = try REWRITE_RULE[INT_NOT_LE; INT_NOT_LT] th with _ -> th in
    if is_cmp_int (concl rewritten) then Some rewritten else None
  else None;;

(* Extract an arithmetic comparison from a decoded condition fact
   `&(bitval P) = &1` or `&(bitval P) = &0` (also the num form
   `bitval P = 1/0`).  The branch split retains the bitval equality; this
   recovers the underlying comparison so the integer solver can use it.
   Non-comparison condition atoms yield no fact. *)
let cmr_cmp_facts_of_th th =
  let t = concl th in
  if not (is_eq t) then [] else
  let (l,r) = dest_eq t in
  let int_bv tm = match tm with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_), p)) -> Some p
    | _ -> None in
  let int_v tm = match tm with
    | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
    | _ -> None in
  let num_bv tm = match tm with
    | Comb(Const("bitval",_), p) -> Some p
    | _ -> None in
  let num_v tm = if is_numeral tm then Some(dest_numeral tm) else None in
  let parsed =
    match int_bv l, int_v r with
    | Some p, Some v -> Some(true, p, v, th)
    | _ ->
        (match int_v l, int_bv r with
         | Some v, Some p -> Some(true, p, v, SYM th)
         | _ ->
             (match num_bv l, num_v r with
              | Some p, Some v -> Some(false, p, v, th)
              | _ ->
                  (match num_v l, num_bv r with
                   | Some v, Some p -> Some(false, p, v, SYM th)
                   | _ -> None))) in
  match parsed with
  | None -> []
  | Some(is_int, p, v, hth) ->
      let is_one = Num.eq_num v cmr_one in
      let is_zero = Num.eq_num v cmr_zero in
      if not (is_one || is_zero) then [] else
      let base =
        if is_int then
          if is_one then MP (ISPEC p CMR_BITVAL_INT_EQ_1) hth
          else MP (ISPEC p CMR_BITVAL_INT_EQ_0) hth
        else
          if is_one then EQ_MP (ISPEC p BITVAL_EQ_1) hth
          else EQ_MP (ISPEC p BITVAL_EQ_0) hth in
      (match cmr_arith_fact_of_th base with Some th -> [th] | None -> []);;

(* Top-level integer linear atoms in a term: `&(val w)` and `&(bitval b)`.
   A `bitval` of a comparison is opaque to integer linear arithmetic, so its
   interior is not traversed. *)
let rec cmr_lf_atom_terms tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_),_)) -> [tm]
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_),_)) -> [tm]
  | Comb(f,x) -> cmr_lf_atom_terms f @ cmr_lf_atom_terms x
  | _ -> [];;

(* Prove a single atom of an arithmetic accumulator row is 0 or 1 from a
   depth-limited closure of equalities, interval bounds and decoded condition
   comparisons.  No atom names or constants are inspected: the closure grows
   only by shared atoms. *)
let cmr_try_force_atom_once rows extra_facts tbl target max_rows fuel0 =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier)
            (cmr_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with
          | 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map cmr_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] fuel0 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map cmr_row_atoms selected)) in
  let atom_terms th = cmr_lf_atom_terms (concl th) in
  let relevant th =
    let ts = atom_terms th in
    ts <> [] && List.for_all (fun u -> List.exists (aconv u) atoms) ts in
  let all_cmp =
    List.concat (List.map (fun (th,_) -> cmr_cmp_facts_of_th th) rows) @
    extra_facts in
  let cmp_ths = List.filter relevant all_cmp in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = cmr_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths @ cmp_ths in
  let target_bitval_b =
    match target with
    | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
    | _ -> None in
  let try_val v =
    try
      let (goal, conv) =
        match target_bitval_b with
        | Some b ->
            if Num.eq_num v cmr_zero then
              (BRIDGE_INT_LT target (bridge_int_lit cmr_one),
               fun h -> MP (ISPEC b CMR_BITVAL_INT_LT1) h)
            else
              (BRIDGE_INT_LT (bridge_int_lit cmr_zero) target,
               fun h -> MP (ISPEC b CMR_BITVAL_INT_GT0) h)
        | None ->
            (mk_eq(target, bridge_int_lit v), fun h -> h) in
      let th = cmr_prove_imps "cmr_try_force_atom_once" ths goal in
      let h = List.fold_left (fun acc h -> MP acc h) th ths in
      Some(conv h)
    with Failure _ -> None in
  match try_val cmr_zero with
  | Some th -> Some(cmr_zero, th)
  | None ->
      (match try_val cmr_one with
       | Some th -> Some(cmr_one, th)
       | None -> None);;

let cmr_try_force_atom rows extra_facts tbl target max_rows =
  let attempts = [(2,1);(3,2);(4,2);(6,3);(max_rows,3);(10,5);(12,6)] in
  let rec go = function
    | [] -> None
    | (mr,fu) :: rest ->
        (match cmr_try_force_atom_once rows extra_facts tbl target mr fu with
         | Some _ as res -> res
         | None -> go rest) in
  go attempts;;

let cmr_try_force_bound rows tbl target side v max_rows =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier) (cmr_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map cmr_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] 4 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map cmr_row_atoms selected)) in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = cmr_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths in
  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target
             else BRIDGE_INT_LE target (bridge_int_lit v) in
  try
    let th = cmr_prove_imps "cmr_try_force_bound" ths goal in
    Some(List.fold_left (fun acc h -> MP acc h) th ths)
  with Failure _ -> None;;


(* Try to prove the branch is contradictory from a depth-limited closure of
   equalities, interval bounds and decoded comparison facts around `target`.
   Used only when the residual is not a modulus multiple, i.e. the branch is
   infeasible.  No atom names or constants are inspected. *)
let cmr_try_contradiction rows extra_facts tbl target max_rows =
  let rec grow frontier selected fuel =
    if fuel <= 0 || List.length selected >= max_rows then selected
    else begin
      let new_rows =
        List.filter (fun row ->
          not (List.exists (fun (th',_) -> concl th' = concl (fst row)) selected) &&
          List.exists (fun a -> List.exists (aconv a) frontier)
            (cmr_row_atoms row)) rows in
      if new_rows = [] then selected
      else begin
        let rec take_n n l = match n,l with
          | 0,_ | _,[] -> [] | n,x::xs -> x :: take_n (n-1) xs in
        let room = max_rows - List.length selected in
        let nr = take_n room new_rows in
        let ats = setify (List.concat (List.map cmr_row_atoms nr)) in
        grow ats (selected @ nr) (fuel - 1)
      end
    end in
  let selected = grow [target] [] 5 in
  let eq_ths = List.map fst selected in
  let atoms = setify (target :: List.concat (List.map cmr_row_atoms selected)) in
  let atom_terms th = cmr_lf_atom_terms (concl th) in
  let relevant th =
    let ts = atom_terms th in
    ts <> [] && List.for_all (fun u -> List.exists (aconv u) atoms) ts in
  let cmp_ths =
    (List.concat (List.map (fun (th,_) -> cmr_cmp_facts_of_th th) rows) @
     extra_facts) |> List.filter relevant in
  let bnd_ths = List.concat (List.map (fun a ->
      let (lo,hi) = cmr_tbl_find tbl a in
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) atoms) in
  let ths = eq_ths @ bnd_ths @ cmp_ths in
  try
    let th = cmr_prove_imps "cmr_try_contradiction" ths `F` in
    Some(List.fold_left (fun acc h -> MP acc h) th ths)
  with Failure _ -> None;;

let CMR_OF_NUM_ADD = prove
 (`!m n:num. (&(m + n):int) = &m + &n`,
  REWRITE_TAC[INT_OF_NUM_ADD]);;

let CMR_OF_NUM_MUL = prove
 (`!m n:num. (&(m * n):int) = &m * &n`,
  REWRITE_TAC[INT_OF_NUM_MUL]);;

let rec cmr_push_of_num_conv tm =
  if is_comb tm then begin
    let th1 = cmr_push_of_num_conv (rator tm) in
    let th2 = cmr_push_of_num_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let t = rand (concl th) in
    match t with
    | Comb(Const("int_of_num",_), Comb(Comb(Const("+",_),a),b))
        when type_of a = `:num` ->
        let pth = ISPECL [a;b] CMR_OF_NUM_ADD in
        let pth' = CONV_RULE (RAND_CONV cmr_push_of_num_conv) pth in
        TRANS th pth'
    | Comb(Const("int_of_num",_), Comb(Comb(Const("*",_),a),b))
        when type_of a = `:num` ->
        let pth = ISPECL [a;b] CMR_OF_NUM_MUL in
        let pth' = CONV_RULE (RAND_CONV cmr_push_of_num_conv) pth in
        TRANS th pth'
    | _ -> th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in
    ABS v (cmr_push_of_num_conv b)
  else REFL tm;;

let cmr_expand_bignum_int w_num =
  let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
  let eq = AP_TERM `int_of_num:num->int` w_conv in
  let eq = CONV_RULE (RAND_CONV (cmr_push_of_num_conv THENC cmr_num_const_conv)) eq in
  (rand (concl eq), eq);;

let cmr_lf_of_eq_tm tm =
  if is_eq tm && type_of (lhand tm) = `:int` then
    match bridge_lf_of_term (lhand tm), bridge_lf_of_term (rand tm) with
    | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
    | _ -> None
  else None;;

let cmr_find_atom_by_num atoms n =
  List.find_opt (fun t ->
    match cmr_int_atom_parts t with
    | Some n' -> aconv n' n
    | None -> false) atoms;;

let cmr_find_atom_by_word atoms wd =
  List.find_opt (fun t ->
    match cmr_val_word t with
    | Some w' -> aconv w' wd
    | None -> false) atoms;;

let cmr_prove_w_lt_p rows tbl atoms forbidden w_int_tm pnum =
  let rec pick i =
    let v = mk_var("cmr_w"^string_of_int i, `:int`) in
    if List.exists (fun t -> mem v (frees t)) forbidden then pick (i+1) else v in
  let wv = pick 0 in
  let h_ge_tm = BRIDGE_INT_LE (bridge_int_lit pnum) wv in
  let h_eq_tm = mk_eq(wv, w_int_tm) in
  let h_ge_th = ASSUME h_ge_tm in
  let h_eq_th = ASSUME h_eq_tm in
  let eq_form = match bridge_lf_row_of_thm h_eq_th with
    | Some f when not (cmr_lf_zero f) -> f
    | _ -> failwith "CMR_REAL: cannot linearise bound definition" in
  let rows_aug = (h_eq_th, eq_form) :: rows in
  let tbl_aug = cmr_tbl_set tbl wv (Some(pnum, h_ge_th), None) in
  cmr_contra_ref := None;
  let fth =
    try
      ignore(cmr_propagate rows_aug tbl_aug);
      failwith "CMR_REAL: could not prove output bound"
    with Failure s when s = "CMR_REAL_CONTRADICTION" ->
      (match !cmr_contra_ref with
       | Some th -> th
       | None -> failwith "CMR_REAL: lost contradiction proof") in
  let imp1 = DISCH h_eq_tm (DISCH h_ge_tm fth) in
  let gen = GEN wv imp1 in
  let spec = SPEC w_int_tm gen in
  let le_false = MP spec (REFL w_int_tm) in
  let lt_int = EQ_MP (ISPECL [bridge_int_lit pnum; w_int_tm] CMR_LE_FALSE_LT) le_false in
  lt_int;;
(* ------------------------------------------------------------------------- *)
(* Goal parsing and product linearisation.                                   *)
(* ------------------------------------------------------------------------- *)

let cmr_is_val_term tm =
  match tm with
  | Comb(Const("val",_),_) -> true
  | _ -> false;;

let cmr_val_word tm =
  match tm with
  | Comb(Const("val",_), w) -> Some w
  | _ -> None;;

let cmr_is_bignum_term tm =
  match tm with
  | Comb(f,_) ->
      (try fst(dest_const f) = "bignum_of_wordlist" with _ -> false)
  | _ -> false;;

let cmr_short t =
  let s = string_of_term t in
  if String.length s > 300 then String.sub s 0 300 ^ "..." else s;;

let cmr_parse_initial_goal w =
  if not (is_eq w) then failwith "BRIDGE_CMUL_TAC: goal is not an equality";
  let (l,r) = dest_eq w in
  let (dividend,pterm,bignum) =
    try
      let (prod,p) = dest_binop `(MOD):num->num->num` l in
      if cmr_is_bignum_term r then (prod,p,r)
      else failwith ""
    with _ ->
      let (prod,p) = dest_binop `(MOD):num->num->num` r in
      if cmr_is_bignum_term l then (prod,p,l)
      else failwith "BRIDGE_CMUL_TAC: goal lacks a MOD/bignum_of_wordlist side" in
  let (cword,a) =
    match dividend with
    | Comb(Comb(Const("*",_),u),v) ->
        (match u,v with
         | Comb(Const("val",_),cw), av when is_var av -> (cw,av)
         | av, Comb(Const("val",_),cw) when is_var av -> (cw,av)
         | _ -> failwith ("BRIDGE_CMUL_TAC: dividend is not `val c * a`: " ^
                          cmr_short dividend))
    | _ -> failwith ("BRIDGE_CMUL_TAC: dividend is not a product: " ^
                     cmr_short dividend) in
  let elems = dest_list (rand bignum) in
  if elems = [] then failwith "BRIDGE_CMUL_TAC: empty result limb list";
  let n = List.length elems in
  (dividend,cword,a,pterm,n,bignum);;

let cmr_parse_close_goal w =
  if not (is_eq w) then failwith "CMR_REAL: goal not equality";
  let (lhs,rhs) = dest_eq w in
  let (dividend,pterm) = dest_binop `(MOD):num->num->num` lhs in
  if not (cmr_is_bignum_term rhs) then
    failwith "CMR_REAL: right side is not bignum_of_wordlist";
  let pnum = try dest_numeral pterm with _ ->
    failwith "CMR_REAL: modulus is not a numeral after rewrite" in
  (dividend,pterm,pnum,rhs);;

(* Find the digit relation `val a_0 + B*val a_1 + ... = a' and return the
   product rules `val x * val y = linear' from the decoded context. *)
let cmr_find_digit_rule asl a =
  let found = List.find_opt (fun (_,th) ->
      let t = concl th in
      is_eq t && type_of (lhand t) = `:num` &&
      ((is_var (rand t) && aconv (rand t) a &&
        not (free_in a (lhand t))) ||
       (is_var (lhand t) && aconv (lhand t) a &&
        not (free_in a (rand t))))) asl in
  match found with
  | Some(_,th) ->
      if aconv (rand (concl th)) a then SYM th else th
  | None -> failwith "BRIDGE_CMUL_TAC: input digit relation not found";;

let cmr_product_rules asl =
  let rules = ref [] in
  List.iter (fun (_,th) ->
      let t = concl th in
      if is_eq t && type_of (lhand t) = `:num` then begin
        let (l,r) = dest_eq t in
        let is_vv tm =
          match tm with
          | Comb(Comb(Const("*",_),a),b) ->
              cmr_is_val_term a && cmr_is_val_term b
          | _ -> false in
        let orient =
          if is_vv r && not (is_vv l) then Some(SYM th)
          else if is_vv l && not (is_vv r) then Some th
          else None in
        match orient with
        | None -> ()
        | Some oth ->
            let swapped =
              CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[MULT_SYM])) oth in
            rules := oth :: !rules;
            if not (aconv (lhand(concl oth)) (lhand(concl swapped))) then
              rules := swapped :: !rules
      end) asl;
  List.rev !rules;;

let cmr_rewrite_product_tac a : tactic = fun (asl,w) ->
  let digit = cmr_find_digit_rule asl a in
  let rules = cmr_product_rules asl in
  if rules = [] then
    failwith "BRIDGE_CMUL_TAC: no decoded product rows to linearise `val c * a'" else
  let conv = REWRITE_CONV (LEFT_ADD_DISTRIB :: CMUL_PULL_FACTOR ::
                           digit :: rules) in
  (CONV_TAC (LAND_CONV (LAND_CONV conv))) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* Expand a num linear term to its integer linear form.                      *)
(* ------------------------------------------------------------------------- *)

let cmr_expand_num_int d_num =
  let t0 = mk_comb(`int_of_num:num->int`, d_num) in
  let th = CONV_RULE (RAND_CONV (cmr_push_of_num_conv THENC cmr_num_const_conv))
                     (REFL t0) in
  (rand (concl th), th);;

(* Extract the upper bound `a < p' from the guard hypothesis in `asl'. *)
let cmr_find_guard_bound asl operand pnum =
  let atom = mk_comb(`int_of_num:num->int`, operand) in
  let p_int = bridge_int_lit pnum in
  let p_num = mk_numeral pnum in
  let to_num_int_rhs tm =
    try match tm with
      | Comb(Const("int_of_num",_), n) ->
          let n' = if is_numeral n then n else rand (concl (NUM_REDUCE_CONV n)) in
          if aconv n' p_num then true else false
      | _ -> aconv tm p_int
    with _ -> false in
  let found = List.find_opt (fun (_,th) ->
      let t = concl th in
      (is_binop `(<):int->int->bool` t &&
       aconv (lhand t) atom && to_num_int_rhs (rand t)) ||
      (is_binop `(<):num->num->bool` t &&
       aconv (lhand t) operand && aconv (rand t) p_num)) asl in
  match found with
  | None -> None
  | Some(_,th) ->
      let t = concl th in
      let int_th =
        if type_of t = `:bool` && is_binop `(<):int->int->bool` t then th
        else CONV_RULE NUM_TO_INT_CONV th in
      let goal_le = BRIDGE_INT_LE atom (bridge_int_lit (Num.sub_num pnum cmr_one)) in
      let imp = cmr_prove_imps "cmr_find_guard_bound" [int_th] goal_le in
      Some(atom, MP imp int_th);;

(* Generic remainder uniqueness for an arbitrary dividend linear term. *)
let CMR_MOD_UNIQ = prove
 (`!p a Q W:num. 0 < p ==> a = Q * p + W ==> W < p ==> a MOD p = W`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `Q:num` THEN ASM_REWRITE_TAC[MULT_SYM]);;

(* ------------------------------------------------------------------------- *)
(* The close.                                                                *)
(* ------------------------------------------------------------------------- *)

let cmr_condition_terms (asl,w) =
  let pred u = match u with
    | Comb(Const("bitval",_), p) ->
        is_binop `(<=):int->int->bool` p || is_binop `(<):int->int->bool` p
    | _ -> false in
  let terms = w :: List.map (fun (_,th) -> concl th) asl in
  let bvs = List.concat (List.map (fun t -> find_terms pred t) terms) in
  let ps = List.map (fun u -> rand u) bvs in
  List.fold_left (fun acc p ->
      if List.exists (aconv p) acc then acc else acc @ [p]) [] ps;;

let cmr_condition_decided asl p =
  let bv_eq_const t =
    if not (is_eq t) then false else
    let (l,r) = dest_eq t in
    let is_bv tm = match tm with
      | Comb(Const("int_of_num",_), Comb(Const("bitval",_), q)) -> aconv q p
      | Comb(Const("bitval",_), q) -> aconv q p
      | _ -> false in
    let is_const tm = match tm with
      | Comb(Const("int_of_num",_), n) when is_numeral n -> true
      | _ -> is_numeral tm in
    (is_bv l && is_const r) || (is_bv r && is_const l) in
  List.exists (fun (_,th) ->
      let t = concl th in
      aconv t p || aconv t (mk_neg p) || bv_eq_const t) asl;;

let rec cmr_split_conditions_go done_ (asl,w) =
  let cands = List.filter (fun p ->
      not (List.exists (aconv p) done_)) (cmr_condition_terms (asl,w)) in
  match List.find_opt (fun p -> not (cmr_condition_decided asl p)) cands with
  | None -> ALL_TAC (asl,w)
  | Some p ->
      let done' = p :: done_ in
      (ASM_CASES_TAC p THENL
        [ (fun g ->
            let hp = ASSUME p in
            let fact = MP (ISPEC p CMR_BITVAL_OF_TRUE) hp in
            EVERY [ASSUME_TAC hp; ASSUME_TAC fact] g) THEN
          cmr_split_conditions_go done';
          (fun g ->
            let hn = ASSUME (mk_neg p) in
            let fact = MP (ISPEC p CMR_BITVAL_OF_FALSE) hn in
            EVERY [ASSUME_TAC hn; ASSUME_TAC fact] g) THEN
          cmr_split_conditions_go done' ]) (asl,w);;

let cmr_split_conditions_tac = cmr_split_conditions_go [];;

(* Generic derived facts for a shift/mask reduction step: a decoded row
   `B*h + l = x*K` with B = M*K and K,M numerals bounds `x - M*h` to
   [0,M-1]; a companion row `B*h2 + l2 = h*M` gives `l2 = M*h`; and a
   row `-B*c + s = x - l2` gives `c = 0` and `s <= M-1`.  These are pure
   arithmetic consequences of the decoded rows and word bounds; no task,
   modulus or register names are inspected. *)
let cmr_sub_expr a b =
  mk_binop `(-):int->int->int` a b;;

let cmr_mul_const a k =
  if Num.eq_num k cmr_one then a
  else mk_binop bridge_int_mul_tm (bridge_int_lit k) a;;

let cmr_atom_bounds tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  (match lo with Some(_,th) -> [th] | None -> []) @
  (match hi with Some(_,th) -> [th] | None -> []);;

let cmr_mp_prove ths goal =
  let th = cmr_prove_imps "cmr_mp_prove" ths goal in
  List.fold_left (fun acc h -> MP acc h) th ths;;

let cmr_bitval_of_atom a =
  match a with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None;;

let cmr_derive_shift_facts rows tbl =
  let big = cmr_pow2 64 in
  let facts = ref [] in
  let add_fact th = facts := th :: !facts in
  let shifts = ref [] in
  List.iter (fun (th,(xs,c)) ->
      if Num.eq_num c cmr_zero && List.length xs = 3 then begin
        let h_opt = List.find_opt (fun (_,k) ->
            Num.eq_num (Num.abs_num k) big) xs in
        let l_opt = List.find_opt (fun (_,k) ->
            Num.eq_num (Num.abs_num k) cmr_one) xs in
        match h_opt, l_opt with
        | Some(h,_), Some(l,_) ->
            let rest = List.filter (fun (a,_) ->
                not (aconv a h) && not (aconv a l)) xs in
            (match rest with
             | [(x,kx)] ->
                 let k = Num.abs_num kx in
                 if Num.lt_num cmr_one k && Num.lt_num k big &&
                    Num.eq_num (Num.mod_num big k) cmr_zero then begin
                   let m = Num.quo_num big k in
                   if Num.lt_num cmr_one m then begin
                     let ths = th :: List.concat
                         (List.map (cmr_atom_bounds tbl) [h;l;x]) in
                     let expr = cmr_sub_expr x (cmr_mul_const h m) in
                     try
                       let h_up = cmr_mp_prove ths
                           (BRIDGE_INT_LE h
                              (bridge_int_lit (Num.sub_num k cmr_one))) in
                       let d_lo = cmr_mp_prove ths
                           (BRIDGE_INT_LE (bridge_int_lit cmr_zero) expr) in
                       let d_hi = cmr_mp_prove ths
                           (BRIDGE_INT_LE expr
                              (bridge_int_lit (Num.sub_num m cmr_one))) in
                       add_fact h_up; add_fact d_lo; add_fact d_hi;
                       shifts := (h,l,x,k,m,h_up,d_lo,d_hi) :: !shifts
                     with Failure _ -> ()
                   end
                 end
             | _ -> ())
        | _ -> ()
      end) rows;
  let lmappings = ref [] in
  let bound_updates = ref [] in
  List.iter (fun (h,l,x,k,m,h_up,d_lo,d_hi) ->
      List.iter (fun (th2,(xs2,c2)) ->
          if Num.eq_num c2 cmr_zero && List.length xs2 = 3 then begin
            match List.find_opt (fun (a,_) -> aconv a h) xs2 with
            | Some(_,kh) when Num.eq_num (Num.abs_num kh) m ->
                let rest = List.filter (fun (a,_) ->
                    not (aconv a h)) xs2 in
                (match rest with
                 | [(h2,kh2);(l2,kl2)]
                   when Num.eq_num (Num.abs_num kh2) big &&
                        Num.eq_num (Num.abs_num kl2) cmr_one ->
                     let ths2 = th2 :: h_up :: List.concat
                         (List.map (cmr_atom_bounds tbl) [h;h2;l2]) in
                     (try
                        let l2_eq = cmr_mp_prove ths2
                            (mk_eq(l2, cmr_mul_const h m)) in
                        add_fact l2_eq;
                        lmappings :=
                          (x,h,m,l2,d_lo,d_hi,l2_eq) :: !lmappings
                      with Failure _ -> ())
                 | _ -> ())
            | _ -> ()
          end) rows) !shifts;
  List.iter (fun (x,h,m,l2,d_lo,d_hi,l2_eq) ->
      List.iter (fun (th3,(xs3,c3)) ->
          if Num.eq_num c3 cmr_zero && List.length xs3 = 4 then begin
            let has_x = List.exists (fun (a,_) -> aconv a x) xs3 in
            let has_l2 = List.exists (fun (a,_) -> aconv a l2) xs3 in
            if has_x && has_l2 then begin
              let rest = List.filter (fun (a,_) ->
                  not (aconv a x) && not (aconv a l2)) xs3 in
              match rest with
              | [(c, kc); (s, ks)] when Num.eq_num (Num.abs_num kc) big &&
                                     Num.eq_num (Num.abs_num ks) cmr_one ->
                  let ths3 = th3 :: l2_eq :: d_lo :: d_hi ::
                             List.concat (List.map (cmr_atom_bounds tbl) [c;s]) in
                  (try
                     let c_lt1_th = cmr_mp_prove ths3
                         (BRIDGE_INT_LT c (bridge_int_lit cmr_one)) in
                     let c_zero_th =
                       match cmr_bitval_of_atom c with
                       | Some b -> MP (ISPEC b CMR_BITVAL_INT_LT1) c_lt1_th
                       | None -> failwith "not bitval" in
                     add_fact c_zero_th;
                     let s_bound = cmr_mp_prove (c_zero_th :: ths3)
                         (BRIDGE_INT_LE s
                            (bridge_int_lit (Num.sub_num m cmr_one))) in
                     add_fact s_bound;
                     bound_updates := (c, s, m, c_zero_th, s_bound) :: !bound_updates
                   with Failure _ -> ())
              | _ -> ()
            end
          end) rows) !lmappings;
  let tbl_out = List.fold_left (fun tb (c,s,m,c_zero_th,s_bound) ->
      let lo_c = cmr_mp_prove [c_zero_th]
          (BRIDGE_INT_LE (bridge_int_lit cmr_zero) c) in
      let hi_c = cmr_mp_prove [c_zero_th]
          (BRIDGE_INT_LE c (bridge_int_lit cmr_zero)) in
      let tb = cmr_tbl_set tb c (Some(cmr_zero,lo_c), Some(cmr_zero,hi_c)) in
      let (lo_s,_) = cmr_tbl_find tb s in
      cmr_tbl_set tb s (lo_s, Some(Num.sub_num m cmr_one, s_bound))) tbl !bound_updates in
  (!facts, tbl_out);;

let cmr_close_branch_tac operand bounds : tactic = fun (asl,w) ->
  let (dividend, pterm, pnum, w_num) = cmr_parse_close_goal w in
  let (w_int_tm, w_eq_int_th) = cmr_expand_bignum_int w_num in
  let w_form = match bridge_lf_of_term w_int_tm with
    | Some f -> f
    | None -> failwith "CMR_REAL: cannot linearise written bignum" in
  let (d_int_tm, d_eq_int_th) = cmr_expand_num_int dividend in
  let _ = d_eq_int_th in
  let d_form = match bridge_lf_of_term d_int_tm with
    | Some f -> f
    | None -> failwith "CMR_REAL: cannot linearise dividend" in
  let rows = cmr_initial_rows asl in
  let extra_facts = List.filter_map (fun (_,th) -> cmr_arith_fact_of_th th) asl in
  let atoms0 = cmr_collect_atoms rows in
  let atoms = setify (atoms0 @ cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let tbl0 = cmr_initial_tbl atoms in
  let tbl0 = List.fold_left (fun tb (atom, bth) ->
      let (lo,_) = cmr_tbl_find tb atom in
      let hi_v = Num.sub_num (cmr_pow2 64) cmr_two in
      cmr_tbl_set tb atom (lo, Some(hi_v, bth))) tbl0 bounds in
  let tbl0 = match cmr_find_guard_bound asl operand pnum with
    | Some(atom, bth) ->
        let (lo,_) = cmr_tbl_find tbl0 atom in
        cmr_tbl_set tbl0 atom (lo, Some(Num.sub_num pnum cmr_one, bth))
    | None -> failwith "BRIDGE_CMUL_TAC: guard bound `a < p` not found in int context" in
  let ia_opt = cmr_find_atom_by_num atoms operand in
  let input_atoms = match ia_opt with
    | Some ia ->
        List.concat (List.filter_map (fun (_,(xs,_)) ->
          if not (Num.eq_num (bridge_lf_coeff ia xs) cmr_zero) then
            Some (List.filter (fun (a,_) -> not (aconv a ia)) xs)
          else None) rows)
    | None -> [] in
  let free_atoms = List.map fst input_atoms in
  cmr_contra_ref := None;
  let branch_contra_ref = ref None in
  let final_th =
    try
      let tbl = cmr_propagate rows tbl0 in
      let (shift_facts, tbl) = cmr_derive_shift_facts rows tbl in
      let extra_facts = extra_facts @ shift_facts in
      let forced = cmr_forced_eqs tbl atoms in
      let forced_rows = List.filter_map (fun (a,lv,eqth) ->
          match bridge_lf_row_of_thm eqth with
          | Some f when not (cmr_lf_zero f) -> Some(eqth,f)
          | _ -> None) forced in
      let rows_plus = rows @ forced_rows in
      let update_tbl_eq tb a v eqth =
        let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
        let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
        let lo_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] lo_goal in
          MP imp eqth in
        let hi_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] hi_goal in
          MP imp eqth in
        cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th)) in
      let rec solve_residual rows_acc forced_acc tbl_acc =
        let row_forms = List.map snd rows_acc in
        let residual = cmr_eliminate target_form row_forms free_atoms in
        let bad = List.filter (fun (a,k) ->
            not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) (fst residual) in
        let bad = List.filter (fun (a,_) ->
            not (List.exists (fun (a',_,_) -> aconv a a') forced_acc)) bad in
        if bad = [] then (rows_acc, residual, forced_acc, tbl_acc)
        else begin
          let progressed = ref false in
          let rows_acc = ref rows_acc in
          let forced_acc = ref forced_acc in
          let tbl_ref = ref tbl_acc in
          List.iter (fun (a,_) ->
            if not (List.exists (fun (a',_,_) -> aconv a a') !forced_acc) then begin
              match cmr_try_force_atom !rows_acc extra_facts !tbl_ref a 8 with
              | Some(v,eqth) ->
                  let form = match bridge_lf_row_of_thm eqth with
                    | Some f -> f
                    | None -> failwith "CMR_REAL: cannot linearise extra forced equality" in
                  rows_acc := !rows_acc @ [(eqth, form)];
                  forced_acc := !forced_acc @ [(a,v,eqth)];
                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;
                  progressed := true
              | None -> ()
            end) bad;
          if !progressed then
            solve_residual !rows_acc !forced_acc !tbl_ref
          else begin
            let fmt_bad = String.concat "; "
              (List.map (fun (a,k) ->
                   cmr_short a ^ " coeff=" ^ Num.string_of_num k) bad) in
            let fmt_free = String.concat ", " (List.map cmr_short free_atoms) in
            failwith ("CMR_REAL: cannot force residual quotient atoms count=" ^
                      string_of_int (List.length bad) ^ " bad=[" ^ fmt_bad ^"] free=[" ^ fmt_free ^ "] rows=" ^
                      string_of_int (List.length !rows_acc))
          end
        end in
      let (rows_plus, residual, forced_all, tbl_solved) =
        solve_residual rows_plus forced tbl in
      let row_forms = List.map snd rows_plus in
      let quotient_opt =
        try Some(cmr_quotient pnum residual)
        with Failure s ->
          let cand = List.map (fun (a,_,_) -> a) forced_all @ atoms in
          let rec try_contra = function
            | [] -> None
            | a :: rest ->
                (match cmr_try_contradiction rows_plus extra_facts tbl_solved
                           a 12 with
                 | Some fth -> Some fth
                 | None -> try_contra rest) in
          (match try_contra cand with
           | Some fth ->
               branch_contra_ref := Some fth;
               failwith "CMR_REAL_BRANCH_CONTRADICTION"
           | None -> raise (Failure s)) in
      let q_form = match quotient_opt with Some q -> q | None -> assert false in
      let q_num_tm = cmr_num_lin_term q_form in
      let right_num = mk_binop `(+):num->num->num`
          (mk_binop `(*):num->num->num` q_num_tm pterm) w_num in
      let want_num_eq_tm = mk_eq(dividend, right_num) in
      let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
      let th_w = REWRITE_CONV [w_conv] want_num_eq_tm in
      let expanded = rand (concl th_w) in
      let th_i = NUM_TO_INT_CONV expanded in
      let norm_conv = cmr_num_const_conv THENC
                      REWRITE_CONV bridge_int_clean_rules in
      let th_i_norm = CONV_RULE (RAND_CONV norm_conv) th_i in
      let th_conv = TRANS th_w th_i_norm in
      let want_int_tm = rand (concl th_conv) in
      let goal_form = match cmr_lf_of_eq_tm want_int_tm with
        | Some f -> f
        | None -> failwith "CMR_REAL: converted goal is not linear" in
      let weights = cmr_solve_linear goal_form row_forms in
      let combined = cmr_combine_theorems rows_plus weights in
      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)
        with _ -> failwith "CMR_REAL: linear certificate did not bridge to goal" in
      let want_int_th = MP imp combined in
      let want_num_eq_th = EQ_MP (SYM th_conv) want_int_th in
      let forbidden = List.map (fun (_,th) -> concl th) asl @ [w] in
      let tbl_final = List.fold_left (fun tb (a,v,eqth) ->
          update_tbl_eq tb a v eqth) tbl_solved forced_all in
      let lt_int = cmr_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in
      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in
      let w_lt_num = EQ_MP (ISPECL [w_num; pterm] CMR_LT_LT) lt_int' in
      let pos_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                         CONV_TAC NUM_LT_CONV) in
      let base = ISPECL [pterm; dividend; q_num_tm; w_num] CMR_MOD_UNIQ in
      let th1 = MP base pos_th in
      let th2 = MP th1 want_num_eq_th in
      let th3 = MP th2 w_lt_num in
      th3
    with
    | Failure s when s = "CMR_REAL_CONTRADICTION" ->
      (match !cmr_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith "CMR_REAL: lost contradiction proof")
    | Failure s when s = "CMR_REAL_BRANCH_CONTRADICTION" ->
      (match !branch_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith "CMR_REAL: lost branch contradiction proof") in
  ACCEPT_TAC final_th (asl,w);;

(* ------------------------------------------------------------------------- *)
(* Entry point.                                                              *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_CMUL_TAC pth : tactic =
  fun g0 ->
    let (asl0,w0) = g0 in
    let (dividend0,cword,operand,pterm0,n,bignum0) =
      cmr_parse_initial_goal w0 in
    let _ = cword and _ = dividend0 and _ = bignum0 in
    if n < 2 then failwith "BRIDGE_CMUL_TAC: need at least two limbs";
    let (pth_ty,pth_rhs) = dest_eq (concl pth) in
    if not (aconv pth_ty pterm0) then
      failwith "BRIDGE_CMUL_TAC: modulus theorem is not the goal modulus";
    let pnum = dest_numeral pth_rhs in
    if Num.le_num pnum cmr_one then
      failwith "BRIDGE_CMUL_TAC: modulus must be > 1";
    (* Require the explicit full-reduction guard `a < p'; a guarded
       `a < 2^k' product-bound witness does not satisfy it. *)
    let guard_tm = mk_binop `(<):num->num->bool` operand pterm0 in
    if not (List.exists (fun (_,th) -> aconv (concl th) guard_tm) asl0) then
      failwith "BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'";
    let bounds_ref = ref [] in
    let pipeline =
      BRIDGE_REWRITE_MODULUS pth THEN
      RULE_ASSUM_TAC(REWRITE_RULE
        [REAL_OF_NUM_CLAUSES; VAL_WORD_BITVAL; REAL_BITVAL_NOT; ADD_CLAUSES]) THEN
      cmr_collect_product_bounds bounds_ref THEN
      cmr_rewrite_product_tac operand THEN
      BRIDGE_CANON_ZERO_SELECT_TAC THEN
      REWRITE_TAC[CMR_WORD_FLAG_TRUE] THEN
      BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
      RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      RULE_ASSUM_TAC (REWRITE_RULE CMR_WORD_CMP_RULES) THEN
      REWRITE_TAC CMR_WORD_CMP_RULES THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      cmr_split_conditions_tac THEN
      (fun g -> cmr_close_branch_tac operand !bounds_ref g)
    in
    pipeline g0;;
