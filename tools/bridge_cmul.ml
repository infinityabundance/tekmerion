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

(* T11.142.1 measurement instrumentation.  Default-off and deterministic:
   enabled only by TEKMERION_CMUL_STATS=1 (or directly by a test).  Every
   counter update is gated, so production runs do no extra arithmetic. *)
let cmr_stat_enabled =
  ref (try Sys.getenv "TEKMERION_CMUL_STATS" = "1" with Not_found -> false);;
let cmr_stat_q_total = ref 0;;
let cmr_stat_q_prop_proven = ref 0;;
let cmr_stat_q_reduced = ref 0;;
let cmr_stat_q_fallback = ref 0;;
let cmr_stat_q_unsupported = ref 0;;
let cmr_stat_q_prop_inconclusive = ref 0;;
let cmr_stat_q_refused = ref 0;;
let cmr_stat_q_budget = ref 0;;
let cmr_stat_q_eq_splits = ref 0;;
let cmr_stat_q_prem_before_sum = ref 0;;
let cmr_stat_q_prem_before_max = ref 0;;
let cmr_stat_q_prem_reduced_calls = ref 0;;
let cmr_stat_q_prem_reduced_sum = ref 0;;
let cmr_stat_q_prem_reduced_max = ref 0;;
let cmr_stat_q_prem_full_calls = ref 0;;
let cmr_stat_q_prem_full_sum = ref 0;;
let cmr_stat_q_prem_full_max = ref 0;;
let cmr_stat_q_solver_actual_sum = ref 0;;
let cmr_stat_q_solver_actual_max = ref 0;;
let cmr_stat_q_rows_sum = ref 0;;
let cmr_stat_q_extra_sum = ref 0;;
let cmr_stat_q_bounds_sum = ref 0;;
let cmr_stat_q_prop_calls = ref 0;;
let cmr_stat_q_prop_support_sum = ref 0;;
let cmr_stat_q_prop_support_max = ref 0;;
let cmr_stat_q_prop_seconds = ref 0.0;;
let cmr_stat_q_select_seconds = ref 0.0;;
let cmr_stat_q_solver_seconds = ref 0.0;;
let cmr_stat_q_seconds = ref 0.0;;
let cmr_stat_cert_calls = ref 0;;
let cmr_stat_cert_eq = ref 0;;
let cmr_stat_cert_ineq = ref 0;;
let cmr_stat_cert_atoms = ref 0;;
let cmr_stat_cert_rows = ref 0;;
let cmr_stat_cert_cols = ref 0;;
let cmr_stat_lp_calls = ref 0;;
let cmr_stat_lp_rows = ref 0;;
let cmr_stat_lp_cols = ref 0;;
let cmr_stat_lp_seconds = ref 0.0;;
(* T11.148.1 equality-elimination instrumentation (gated by the same
   TEKMERION_CMUL_STATS switch; detailed per-query metrics additionally need
   TEKMERION_CMR_ELIM_STATS=1). *)
let cmr_stat_elim_attempts = ref 0;;
let cmr_stat_elim_ok = ref 0;;
let cmr_stat_elim_inconsistent = ref 0;;
let cmr_stat_elim_fallback = ref 0;;
let cmr_stat_elim_cache_hits = ref 0;;
let cmr_stat_elim_pivots = ref 0;;
let cmr_stat_elim_rank_sum = ref 0;;
let cmr_stat_elim_dependent_sum = ref 0;;
let cmr_stat_elim_fillin_sum = ref 0;;
let cmr_stat_elim_max_coeff_chars = ref 0;;
let cmr_stat_elim_seconds = ref 0.0;;
let cmr_stat_elim_replay_seconds = ref 0.0;;
(* T11.149.1 typed-outcome, reduced-cut, countermodel and premise-cache
   counters (same gating: updated only when CMUL stats are enabled). *)
let cmr_stat_elim_rat_infeasible = ref 0;;
let cmr_stat_elim_full_skipped = ref 0;;
let cmr_stat_elim_inconclusive = ref 0;;
let cmr_stat_elim_prem_cache_hits = ref 0;;
let cmr_stat_elim_prem_cache_misses = ref 0;;
let cmr_stat_elim_diag_work = ref 0;;
let cmr_stat_elim_cm_checked = ref 0;;
let cmr_stat_elim_cm_valid = ref 0;;
let cmr_stat_elim_cm_invalid = ref 0;;
let cmr_stat_elim_cut_reduced = ref 0;;
let cmr_stat_elim_cut_full_fallback = ref 0;;
let cmr_elim_stats_enabled =
  ref (try Sys.getenv "TEKMERION_CMR_ELIM_STATS" = "1"
       with Not_found -> false);;
let cmr_cert_eq_elim_enabled =
  ref (try
         let v = Sys.getenv "TEKMERION_CMR_EQ_ELIM" in
         not (v = "off" || v = "legacy")
       with Not_found -> true);;
(* T11.149.3: countermodel extraction/validation toggle.  Validation is
   diagnostic only (infeasibility classification and certificate replay do not
   depend on it); setting TEKMERION_CMR_COUNTERMODEL=off skips the dual
   assignment extraction/validation work for controlled comparison.  Default
   on, preserving every T11.149.1 counter. *)
let cmr_cert_countermodel_enabled =
  ref (try
         let v = Sys.getenv "TEKMERION_CMR_COUNTERMODEL" in
         not (v = "off" || v = "0" || v = "false" || v = "legacy")
       with Not_found -> true);;
let cmr_stat_add_max r n =
  if !cmr_stat_enabled && n > !r then r := n;;
let cmr_stat_reset () =
  cmr_stat_q_total := 0; cmr_stat_q_prop_proven := 0;
  cmr_stat_q_reduced := 0; cmr_stat_q_fallback := 0;
  cmr_stat_q_unsupported := 0; cmr_stat_q_prop_inconclusive := 0;
  cmr_stat_q_refused := 0; cmr_stat_q_budget := 0;
  cmr_stat_q_eq_splits := 0; cmr_stat_q_prem_before_sum := 0;
  cmr_stat_q_prem_before_max := 0; cmr_stat_q_prem_reduced_calls := 0;
  cmr_stat_q_prem_reduced_sum := 0; cmr_stat_q_prem_reduced_max := 0;
  cmr_stat_q_prem_full_calls := 0; cmr_stat_q_prem_full_sum := 0;
  cmr_stat_q_prem_full_max := 0; cmr_stat_q_solver_actual_sum := 0;
  cmr_stat_q_solver_actual_max := 0; cmr_stat_q_rows_sum := 0;
  cmr_stat_q_extra_sum := 0; cmr_stat_q_bounds_sum := 0;
  cmr_stat_q_prop_calls := 0; cmr_stat_q_prop_support_sum := 0;
  cmr_stat_q_prop_support_max := 0; cmr_stat_q_prop_seconds := 0.0;
  cmr_stat_q_select_seconds := 0.0; cmr_stat_q_solver_seconds := 0.0;
  cmr_stat_q_seconds := 0.0; cmr_stat_cert_calls := 0;
  cmr_stat_cert_eq := 0; cmr_stat_cert_ineq := 0;
  cmr_stat_cert_atoms := 0; cmr_stat_cert_rows := 0;
  cmr_stat_cert_cols := 0; cmr_stat_lp_calls := 0;
  cmr_stat_lp_rows := 0; cmr_stat_lp_cols := 0;
  cmr_stat_lp_seconds := 0.0;
  cmr_stat_elim_attempts := 0; cmr_stat_elim_ok := 0;
  cmr_stat_elim_inconsistent := 0; cmr_stat_elim_fallback := 0;
  cmr_stat_elim_cache_hits := 0; cmr_stat_elim_pivots := 0;
  cmr_stat_elim_rank_sum := 0; cmr_stat_elim_dependent_sum := 0;
  cmr_stat_elim_fillin_sum := 0; cmr_stat_elim_max_coeff_chars := 0;
  cmr_stat_elim_seconds := 0.0; cmr_stat_elim_replay_seconds := 0.0;
  cmr_stat_elim_rat_infeasible := 0; cmr_stat_elim_full_skipped := 0;
  cmr_stat_elim_inconclusive := 0; cmr_stat_elim_prem_cache_hits := 0;
  cmr_stat_elim_prem_cache_misses := 0; cmr_stat_elim_diag_work := 0;
  cmr_stat_elim_cm_checked := 0; cmr_stat_elim_cm_valid := 0;
  cmr_stat_elim_cm_invalid := 0; cmr_stat_elim_cut_reduced := 0;
  cmr_stat_elim_cut_full_fallback := 0;;
let cmr_stat_emit_summary total_seconds alloc_words =
  if !cmr_stat_enabled then begin
    let word_bytes = Sys.word_size / 8 in
    Printf.eprintf
      "CMR_GD_SUMMARY goal_queries=%d prop_proven=%d reduced_support=%d fallback=%d unsupported=%d prop_inconclusive=%d refused=%d budget=%d equality_splits=%d prem_before_sum=%d prem_before_max=%d prem_reduced_calls=%d prem_reduced_sum=%d prem_reduced_max=%d prem_full_calls=%d prem_full_sum=%d prem_full_max=%d solver_actual_sum=%d solver_actual_max=%d rows_sum=%d extra_sum=%d bounds_sum=%d prop_calls=%d prop_support_sum=%d prop_support_max=%d cert_calls=%d cert_eq=%d cert_ineq=%d cert_atoms=%d cert_rows=%d cert_cols=%d lp_calls=%d lp_rows=%d lp_cols=%d prop_seconds=%.6f select_seconds=%.6f solver_seconds=%.6f q_seconds=%.6f total_seconds=%.6f allocated_bytes=%.0f\n%!"
      !cmr_stat_q_total !cmr_stat_q_prop_proven !cmr_stat_q_reduced
      !cmr_stat_q_fallback !cmr_stat_q_unsupported !cmr_stat_q_prop_inconclusive
      !cmr_stat_q_refused !cmr_stat_q_budget !cmr_stat_q_eq_splits
      !cmr_stat_q_prem_before_sum !cmr_stat_q_prem_before_max
      !cmr_stat_q_prem_reduced_calls !cmr_stat_q_prem_reduced_sum
      !cmr_stat_q_prem_reduced_max !cmr_stat_q_prem_full_calls
      !cmr_stat_q_prem_full_sum !cmr_stat_q_prem_full_max
      !cmr_stat_q_solver_actual_sum !cmr_stat_q_solver_actual_max
      !cmr_stat_q_rows_sum !cmr_stat_q_extra_sum !cmr_stat_q_bounds_sum
      !cmr_stat_q_prop_calls !cmr_stat_q_prop_support_sum
      !cmr_stat_q_prop_support_max !cmr_stat_cert_calls !cmr_stat_cert_eq
      !cmr_stat_cert_ineq !cmr_stat_cert_atoms !cmr_stat_cert_rows
      !cmr_stat_cert_cols !cmr_stat_lp_calls !cmr_stat_lp_rows
      !cmr_stat_lp_cols !cmr_stat_q_prop_seconds !cmr_stat_q_select_seconds
      !cmr_stat_q_solver_seconds !cmr_stat_q_seconds total_seconds
      (alloc_words *. float_of_int word_bytes);
    Printf.eprintf
      "CMR_EQ_ELIM_SUMMARY attempts=%d ok=%d inconsistent=%d fallback=%d cache_hits=%d pivots=%d rank_sum=%d dependent_sum=%d fillin_sum=%d max_coeff_chars=%d elim_seconds=%.6f replay_seconds=%.6f\n%!"
      !cmr_stat_elim_attempts !cmr_stat_elim_ok
      !cmr_stat_elim_inconsistent !cmr_stat_elim_fallback
      !cmr_stat_elim_cache_hits !cmr_stat_elim_pivots
      !cmr_stat_elim_rank_sum !cmr_stat_elim_dependent_sum
      !cmr_stat_elim_fillin_sum !cmr_stat_elim_max_coeff_chars
      !cmr_stat_elim_seconds !cmr_stat_elim_replay_seconds
  end;;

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
          if not (Num.eq_num tab.(l).(q) cmr_zero) then
            tab.(l).(q) <- Num.div_num tab.(l).(q) piv
        done;
        let nz_all = ref [] and nz_obj = ref [] in
        for q = total downto 0 do
          if not (Num.eq_num tab.(l).(q) cmr_zero) then begin
            nz_all := q :: !nz_all;
            if q < total then nz_obj := q :: !nz_obj
          end
        done;
        let nz_all = !nz_all and nz_obj = !nz_obj in
        for i = 0 to m - 1 do
          if i <> l then begin
            let fac = tab.(i).(e) in
            if not (Num.eq_num fac cmr_zero) then
              List.iter (fun q ->
                  tab.(i).(q) <-
                    Num.sub_num tab.(i).(q) (Num.mult_num fac tab.(l).(q)))
                nz_all
          end
        done;
        let fac = obj.(e) in
        if not (Num.eq_num fac cmr_zero) then
          List.iter (fun q ->
              obj.(q) <- Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
            nz_obj;
        basis.(l) <- e;
        loop ()
      end in
    loop ();
    (try
       if Sys.getenv "TEKMERION_CMUL_STATS" = "1" then
         Printf.eprintf "CMR_LP event=simplex rows=%d cols=%d pivots=%d\n%!"
           m ncols !iterations
     with Not_found -> ());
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

(* T11.149.1: typed Phase-I simplex outcome with bounded Farkas dual
   extraction.  `cmr_cert_lp_feasible' above is kept verbatim because the
   differential zero-skip selftest extracts it standalone.  The typed solver
   distinguishes three outcomes (encoded as tagged tuples because HOL Light
   parses the bridge under camlp5r, which rejects standard variant type
   declarations):
     - ("feasible", z, "")     : completed Phase-I, artificial sum zero;
     - ("infeasible", eta, "") : completed Phase-I, positive artificial sum.
       eta is an exact rational Farkas vector over the ORIGINAL rows with
       eta^T A >= 0 and eta^T b < 0 (row sign normalisation undone), replayed
       independently before being returned;
     - ("inconclusive", [||], msg) : iteration budget, ratio-test, structural,
       negative-solution or primal/dual replay failure.  Exhaustion and
       reconstruction mismatches are never classified as infeasibility.
   The certificate-search outcome uses the same tags in a 4-tuple
   (tag, array, total_col, message): "found", "infeasible", "inconclusive". *)
let cmr_lp_out_feasible z = ("feasible", z, "");;
let cmr_lp_out_infeasible eta = ("infeasible", eta, "");;
let cmr_lp_out_inconclusive msg = ("inconclusive", [||], msg);;
let cmr_cert_out_found z tc = ("found", z, tc, "");;
let cmr_cert_out_infeasible eta = ("infeasible", eta, 0, "");;
let cmr_cert_out_inconclusive msg = ("inconclusive", [||], 0, msg);;

(* ------------------------------------------------------------------------- *)
(* T11.149.3: gated lossless structured certificate-search query records.      *)
(*                                                                           *)
(* Disabled by default.  TEKMERION_CMR_QUERYLOG unset/empty/0/off/false/no    *)
(* leaves the facility inert (no file is opened, no record is built).  The   *)
(* values 1/on/yes select `cmr_querylog.jsonl' in the current directory and  *)
(* any other value is a literal output path.  Each certificate-search query  *)
(* appends one JSON line with full (untruncated) exact rational coefficient   *)
(* strings, canonical atom identifiers, premise identities, the goal form,   *)
(* the outcome class, matrix dimensions, pivots, elimination rank/rows/cols   *)
(* and a SHA-256 digest of the canonical query-context serialisation.        *)
(* Records are streamed and flushed one at a time (no in-memory list), in    *)
(* deterministic query order; they never change a solver decision or proof.  *)
(* ------------------------------------------------------------------------- *)

let cmr_qlog_env_value name =
  try Some (Sys.getenv name) with Not_found -> None;;

let cmr_qlog_resolve_value v =
  let lv = String.lowercase_ascii v in
  if lv = "" || lv = "0" || lv = "off" || lv = "false" || lv = "no" then ""
  else if lv = "1" || lv = "on" || lv = "yes" then "cmr_querylog.jsonl"
  else v;;

let cmr_qlog_path =
  ref (match cmr_qlog_env_value "TEKMERION_CMR_QUERYLOG" with
       | Some v -> cmr_qlog_resolve_value v
       | None -> "");;
let cmr_qlog_channel : out_channel option ref = ref None;;
let cmr_qlog_seq = ref 0;;
let cmr_qlog_on () = !cmr_qlog_path <> "";;
let cmr_qlog_close () =
  (match !cmr_qlog_channel with
   | Some ch -> (try flush ch; close_out ch with _ -> ())
   | None -> ());
  cmr_qlog_channel := None;;
let cmr_qlog_set_path p =
  cmr_qlog_close ();
  cmr_qlog_path := p;;
let cmr_qlog_open () =
  match !cmr_qlog_channel with
  | Some ch -> Some ch
  | None ->
      if !cmr_qlog_path = "" then None
      else
        (try
           let ch = open_out_gen
                      [Open_wronly; Open_creat; Open_trunc; Open_text]
                      0o644 !cmr_qlog_path in
           cmr_qlog_channel := Some ch;
           Some ch
         with Sys_error _ -> None);;
let cmr_qlog_emit_line line =
  match cmr_qlog_open () with
  | Some ch ->
      (try output_string ch line; output_char ch '\n'; flush ch
       with Sys_error _ -> ())
  | None -> ();;

(* Pure OCaml SHA-256 (no external tools).  Verified against the standard
   empty / "abc" / pangram vectors in the selftest. *)
let cmr_sha256_mask32 = Int64.of_string "0xffffffff";;
let cmr_sha256_k = Array.of_list (List.map Int64.of_string
  ["0x428a2f98";"0x71374491";"0xb5c0fbcf";"0xe9b5dba5";
   "0x3956c25b";"0x59f111f1";"0x923f82a4";"0xab1c5ed5";
   "0xd807aa98";"0x12835b01";"0x243185be";"0x550c7dc3";
   "0x72be5d74";"0x80deb1fe";"0x9bdc06a7";"0xc19bf174";
   "0xe49b69c1";"0xefbe4786";"0x0fc19dc6";"0x240ca1cc";
   "0x2de92c6f";"0x4a7484aa";"0x5cb0a9dc";"0x76f988da";
   "0x983e5152";"0xa831c66d";"0xb00327c8";"0xbf597fc7";
   "0xc6e00bf3";"0xd5a79147";"0x06ca6351";"0x14292967";
   "0x27b70a85";"0x2e1b2138";"0x4d2c6dfc";"0x53380d13";
   "0x650a7354";"0x766a0abb";"0x81c2c92e";"0x92722c85";
   "0xa2bfe8a1";"0xa81a664b";"0xc24b8b70";"0xc76c51a3";
   "0xd192e819";"0xd6990624";"0xf40e3585";"0x106aa070";
   "0x19a4c116";"0x1e376c08";"0x2748774c";"0x34b0bcb5";
   "0x391c0cb3";"0x4ed8aa4a";"0x5b9cca4f";"0x682e6ff3";
   "0x748f82ee";"0x78a5636f";"0x84c87814";"0x8cc70208";
   "0x90befffa";"0xa4506ceb";"0xbef9a3f7";"0xc67178f2"]);;
let cmr_sha256_add32 a b =
  Int64.logand (Int64.add a b) cmr_sha256_mask32;;
let cmr_sha256_rotr x n =
  Int64.logand cmr_sha256_mask32
    (Int64.logor (Int64.shift_right_logical x n)
                 (Int64.shift_left x (32 - n)));;
let cmr_sha256_hex msg =
  let n = String.length msg in
  let total = ((n + 9 + 63) / 64) * 64 in
  let data = Array.make total 0 in
  for i = 0 to n - 1 do
    data.(i) <- Char.code (String.get msg i)
  done;
  data.(n) <- 0x80;
  let bitlen = Int64.mul (Int64.of_int n) 8L in
  for i = 0 to 7 do
    data.(total - 1 - i) <-
      Int64.to_int (Int64.logand
        (Int64.shift_right_logical bitlen (8 * i)) (Int64.of_int 255))
  done;
  let h0 = ref (Int64.of_string "0x6a09e667") in
  let h1 = ref (Int64.of_string "0xbb67ae85") in
  let h2 = ref (Int64.of_string "0x3c6ef372") in
  let h3 = ref (Int64.of_string "0xa54ff53a") in
  let h4 = ref (Int64.of_string "0x510e527f") in
  let h5 = ref (Int64.of_string "0x9b05688c") in
  let h6 = ref (Int64.of_string "0x1f83d9ab") in
  let h7 = ref (Int64.of_string "0x5be0cd19") in
  let w = Array.make 64 0L in
  for blk = 0 to total / 64 - 1 do
    let off = blk * 64 in
    for t = 0 to 15 do
      let v = ref 0L in
      for bp = 0 to 3 do
        v := Int64.logor (Int64.shift_left !v 8)
               (Int64.of_int data.(off + 4 * t + bp))
      done;
      w.(t) <- !v
    done;
    for t = 16 to 63 do
      let s0 = Int64.logxor
          (Int64.logxor (cmr_sha256_rotr w.(t-15) 7)
                        (cmr_sha256_rotr w.(t-15) 18))
          (Int64.shift_right_logical w.(t-15) 3) in
      let s1 = Int64.logxor
          (Int64.logxor (cmr_sha256_rotr w.(t-2) 17)
                        (cmr_sha256_rotr w.(t-2) 19))
          (Int64.shift_right_logical w.(t-2) 10) in
      w.(t) <- cmr_sha256_add32
          (cmr_sha256_add32 w.(t - 16) s0)
          (cmr_sha256_add32 w.(t - 7) s1)
    done;
    let a = ref !h0 and b = ref !h1 and c = ref !h2 and d = ref !h3 in
    let e = ref !h4 and f = ref !h5 and g = ref !h6 and h = ref !h7 in
    for t = 0 to 63 do
      let s1 = Int64.logxor
          (Int64.logxor (cmr_sha256_rotr !e 6) (cmr_sha256_rotr !e 11))
          (cmr_sha256_rotr !e 25) in
      let ch = Int64.logxor (Int64.logand !e !f)
          (Int64.logand (Int64.lognot !e) !g) in
      let temp1 = cmr_sha256_add32
          (cmr_sha256_add32
             (cmr_sha256_add32 (cmr_sha256_add32 !h s1) ch)
             cmr_sha256_k.(t)) w.(t) in
      let s0 = Int64.logxor
          (Int64.logxor (cmr_sha256_rotr !a 2) (cmr_sha256_rotr !a 13))
          (cmr_sha256_rotr !a 22) in
      let maj = Int64.logxor
          (Int64.logxor (Int64.logand !a !b) (Int64.logand !a !c))
          (Int64.logand !b !c) in
      let temp2 = cmr_sha256_add32 s0 maj in
      h := !g; g := !f; f := !e; e := cmr_sha256_add32 !d temp1;
      d := !c; c := !b; b := !a; a := cmr_sha256_add32 temp1 temp2
    done;
    h0 := cmr_sha256_add32 !h0 !a; h1 := cmr_sha256_add32 !h1 !b;
    h2 := cmr_sha256_add32 !h2 !c; h3 := cmr_sha256_add32 !h3 !d;
    h4 := cmr_sha256_add32 !h4 !e; h5 := cmr_sha256_add32 !h5 !f;
    h6 := cmr_sha256_add32 !h6 !g; h7 := cmr_sha256_add32 !h7 !h
  done;
  Printf.sprintf "%08Lx%08Lx%08Lx%08Lx%08Lx%08Lx%08Lx%08Lx"
    !h0 !h1 !h2 !h3 !h4 !h5 !h6 !h7;;

let cmr_qlog_json_string s =
  let b = Buffer.create (String.length s + 8) in
  Buffer.add_char b '"';
  for i = 0 to String.length s - 1 do
    let c = String.get s i in
    match c with
    | '"' -> Buffer.add_string b "\\\""
    | '\\' -> Buffer.add_string b "\\\\"
    | '\n' -> Buffer.add_string b "\\n"
    | '\r' -> Buffer.add_string b "\\r"
    | '\t' -> Buffer.add_string b "\\t"
    | _ when Char.code c < 32 ->
        Buffer.add_string b
          (Printf.sprintf "\\u%04x" (Char.code c))
    | _ -> Buffer.add_char b c
  done;
  Buffer.add_char b '"';
  Buffer.contents b;;

let cmr_qlog_atom_table atoms_arr =
  let strs = List.map (fun t -> string_of_term t)
      (Array.to_list atoms_arr) in
  let sorted = List.sort_uniq String.compare strs in
  let tbl = Hashtbl.create (List.length sorted * 2 + 1) in
  List.iteri (fun idx s -> Hashtbl.replace tbl s idx) sorted;
  (Array.of_list sorted, tbl);;

let cmr_qlog_atom_id tbl a =
  let s = string_of_term a in
  match Hashtbl.find_opt tbl s with Some idx -> idx | None -> -1;;

let cmr_qlog_form_entries tbl (xs, c) =
  let entries = List.map (fun (a, k) ->
      (cmr_qlog_atom_id tbl a, Num.string_of_num k)) xs in
  List.sort (fun (i1, _) (i2, _) -> compare i1 i2) entries;;

let cmr_qlog_form_json tbl f =
  let entries = cmr_qlog_form_entries tbl f in
  let terms = List.map (fun (idx, cs) ->
      Printf.sprintf "{\"atom\":%d,\"coeff\":%s}"
        idx (cmr_qlog_json_string cs)) entries in
  Printf.sprintf "{\"const\":%s,\"terms\":[%s]}"
    (cmr_qlog_json_string (Num.string_of_num (snd f)))
    (String.concat "," terms);;

let cmr_qlog_add_field b tag s =
  Buffer.add_string b tag;
  Buffer.add_char b ':';
  Buffer.add_string b (string_of_int (String.length s));
  Buffer.add_char b ':';
  Buffer.add_string b s;
  Buffer.add_char b ';';;

let cmr_qlog_form_canon atom_sorted tbl f =
  let entries = cmr_qlog_form_entries tbl f in
  let b = Buffer.create 64 in
  List.iter (fun (idx, cs) ->
      let atom_s = if idx >= 0 && idx < Array.length atom_sorted
        then atom_sorted.(idx) else "<unknown>" in
      cmr_qlog_add_field b "a" (string_of_int idx);
      cmr_qlog_add_field b "t" atom_s;
      cmr_qlog_add_field b "k" cs) entries;
  cmr_qlog_add_field b "c" (Num.string_of_num (snd f));
  Buffer.contents b;;

let cmr_qlog_context_digest hyps_terms g_tm g_form n_form eqs ineqs atoms_arr =
  let atom_sorted, tbl = cmr_qlog_atom_table atoms_arr in
  let b = Buffer.create 1024 in
  let field tag s = cmr_qlog_add_field b tag s in
  field "version" "T11.149.3.cmr_query_context.v1";
  field "goal_term" (string_of_term g_tm);
  field "premise_count" (string_of_int (List.length hyps_terms));
  List.iteri (fun idx tm ->
      field ("premise_" ^ string_of_int idx) (string_of_term tm)) hyps_terms;
  field "atom_count" (string_of_int (Array.length atom_sorted));
  Array.iteri (fun idx s ->
      field ("atom_" ^ string_of_int idx) s) atom_sorted;
  field "equality_count" (string_of_int (List.length eqs));
  List.iteri (fun idx (_, tm, f) ->
      field ("eq_term_" ^ string_of_int idx) (string_of_term tm);
      field ("eq_form_" ^ string_of_int idx)
        (cmr_qlog_form_canon atom_sorted tbl f)) eqs;
  field "inequality_count" (string_of_int (List.length ineqs));
  List.iteri (fun idx (_, tm, _, _, _, f) ->
      field ("ineq_term_" ^ string_of_int idx) (string_of_term tm);
      field ("ineq_form_" ^ string_of_int idx)
        (cmr_qlog_form_canon atom_sorted tbl f)) ineqs;
  field "goal_form" (cmr_qlog_form_canon atom_sorted tbl g_form);
  field "negated_goal_form"
    (cmr_qlog_form_canon atom_sorted tbl n_form);
  cmr_sha256_hex (Buffer.contents b);;

let cmr_qlog_emit_cert
    ~goal_term ~premise_terms ~atoms_arr ~eqs ~ineqs
    ~g_form ~n_form ~matrix_rows ~matrix_cols
    ~elim_enabled ~elim_status ~elim_rank ~elim_dependent
    ~basis_rows ~basis_cols ~rows_before ~cols_before
    ~reduced_rows ~reduced_cols ~has_reduced
    ~cut_count ~lp_calls ~lp_pivots
    ~outcome ~outcome_detail ~base_outcome
    ~cm_enabled ~cm_checked ~cm_valid
    ~digest () =
  let atom_sorted, tbl = cmr_qlog_atom_table atoms_arr in
  let seq = !cmr_qlog_seq in
  incr cmr_qlog_seq;
  let b = Buffer.create 2048 in
  let add s = Buffer.add_string b s in
  let add_field sep key value =
    add sep; add (cmr_qlog_json_string key); add ":"; add value in
  add "{";
  add_field "" "kind" (cmr_qlog_json_string "cmr_cert_query");
  add_field "," "version" (cmr_qlog_json_string "T11.149.3.v1");
  add_field "," "seq" (string_of_int seq);
  add_field "," "goal_term" (cmr_qlog_json_string goal_term);
  add_field "," "premise_count" (string_of_int (List.length premise_terms));
  add ",\"premises\":[";
  List.iteri (fun idx tm ->
      if idx > 0 then add ",";
      add (Printf.sprintf "{\"id\":%d,\"term\":%s}" idx
             (cmr_qlog_json_string (string_of_term tm)))) premise_terms;
  add "]";
  add_field "," "atom_count" (string_of_int (Array.length atom_sorted));
  add ",\"atoms\":[";
  Array.iteri (fun idx s ->
      if idx > 0 then add ",";
      add (Printf.sprintf "{\"id\":%d,\"term\":%s}" idx
             (cmr_qlog_json_string s))) atom_sorted;
  add "]";
  add ",\"solver_atoms\":[";
  Array.iteri (fun idx atom ->
      if idx > 0 then add ",";
      add (string_of_int (cmr_qlog_atom_id tbl atom))) atoms_arr;
  add "]";
  add_field "," "equality_count" (string_of_int (List.length eqs));
  add ",\"equalities\":[";
  List.iteri (fun idx (_, tm, f) ->
      if idx > 0 then add ",";
      add (Printf.sprintf "{\"index\":%d,\"term\":%s,\"form\":%s}" idx
             (cmr_qlog_json_string (string_of_term tm))
             (cmr_qlog_form_json tbl f))) eqs;
  add "]";
  add_field "," "inequality_count" (string_of_int (List.length ineqs));
  add ",\"inequalities\":[";
  List.iteri (fun idx (_, tm, _, _, _, f) ->
      if idx > 0 then add ",";
      add (Printf.sprintf "{\"index\":%d,\"term\":%s,\"form\":%s}" idx
             (cmr_qlog_json_string (string_of_term tm))
             (cmr_qlog_form_json tbl f))) ineqs;
  add "]";
  add_field "," "goal_form" (cmr_qlog_form_json tbl g_form);
  add_field "," "negated_goal_form" (cmr_qlog_form_json tbl n_form);
  add_field "," "matrix"
    (Printf.sprintf "{\"rows\":%d,\"cols\":%d,\"layout\":%s}"
       matrix_rows matrix_cols
       (cmr_qlog_json_string
          "rows=canonical_atoms_in_solver_order_then_const;cols=eq_pos*n_eq,eq_neg*n_eq,ineq*n_ineq,goal"));
  add_field "," "elimination"
    (Printf.sprintf
       "{\"enabled\":%s,\"status\":%s,\"rank\":%d,\"dependent\":%d,\"basis_rows\":%d,\"basis_cols\":%d,\"rows_before\":%d,\"cols_before\":%d,\"reduced_rows\":%d,\"reduced_cols\":%d,\"has_reduced\":%s}"
       (if elim_enabled then "true" else "false")
       (cmr_qlog_json_string elim_status)
       elim_rank elim_dependent basis_rows basis_cols
       rows_before cols_before reduced_rows reduced_cols
       (if has_reduced then "true" else "false"));
  add_field "," "cut_count" (string_of_int cut_count);
  add_field "," "lp_calls" (string_of_int lp_calls);
  add_field "," "lp_pivots" (string_of_int lp_pivots);
  add_field "," "outcome" (cmr_qlog_json_string outcome);
  add_field "," "outcome_detail" (cmr_qlog_json_string outcome_detail);
  add_field "," "base_outcome" (cmr_qlog_json_string base_outcome);
  add_field "," "countermodel"
    (Printf.sprintf "{\"enabled\":%s,\"checked\":%d,\"valid\":%d}"
       (if cm_enabled then "true" else "false") cm_checked cm_valid);
  add_field "," "context_sha256" (cmr_qlog_json_string digest);
  add "}";
  cmr_qlog_emit_line (Buffer.contents b);;

(* Lightweight diagnostic counters used by the premise-relevance probe and the
   structured-query facility.  Default inert; only incremented when a
   measurement is active. *)
let cmr_lp_last_pivots = ref 0;;
let cmr_diag_enabled = ref false;;
let cmr_diag_cert_calls = ref 0;;
let cmr_diag_lp_calls = ref 0;;
let cmr_diag_pivots = ref 0;;

let cmr_cert_lp_max_iterations = ref 20000;;

let cmr_cert_lp_typed matrix rhs ncols =
  cmr_lp_last_pivots := 0;
  if !cmr_diag_enabled then incr cmr_diag_lp_calls;
  let m = Array.length matrix in
  if Array.length rhs <> m then
    cmr_lp_out_inconclusive "CMR_CERT: simplex matrix/rhs row mismatch"
  else if m = 0 then
    cmr_lp_out_feasible (Array.make ncols cmr_zero)
  else begin
    let total = ncols + m in
    let sign = Array.make m cmr_one in
    let tab = Array.init m (fun i ->
      let row = Array.make (total + 1) cmr_zero in
      let neg = Num.lt_num rhs.(i) cmr_zero in
      if neg then sign.(i) <- Num.minus_num cmr_one;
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
    let pivots_done = ref 0 in
    let max_iterations = !cmr_cert_lp_max_iterations in
    let stop = ref None in
    let rec loop () =
      if !stop = None then begin
        let enter = ref (-1) in
        if !iterations < 2000 then begin
          let best = ref cmr_zero in
          for j = 0 to total - 1 do
            if Num.lt_num obj.(j) !best then begin
              best := obj.(j); enter := j
            end
          done
        end else begin
          let j = ref 0 in
          while !enter < 0 && !j < total do
            if Num.lt_num obj.(!j) cmr_zero then enter := !j;
            incr j
          done
        end;
        if !enter >= 0 then begin
          incr iterations;
          if !iterations > max_iterations then
            stop := Some "CMR_CERT: simplex iteration budget exceeded"
          else begin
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
              stop := Some "CMR_CERT: simplex ratio-test failure"
            else begin
              let l = !leave in
              let piv = tab.(l).(e) in
              for q = 0 to total do
                if not (Num.eq_num tab.(l).(q) cmr_zero) then
                  tab.(l).(q) <- Num.div_num tab.(l).(q) piv
              done;
              let nz_all = ref [] and nz_obj = ref [] in
              for q = total downto 0 do
                if not (Num.eq_num tab.(l).(q) cmr_zero) then begin
                  nz_all := q :: !nz_all;
                  if q < total then nz_obj := q :: !nz_obj
                end
              done;
              let nz_all = !nz_all and nz_obj = !nz_obj in
              for i = 0 to m - 1 do
                if i <> l then begin
                  let fac = tab.(i).(e) in
                  if not (Num.eq_num fac cmr_zero) then
                    List.iter (fun q ->
                        tab.(i).(q) <-
                          Num.sub_num tab.(i).(q)
                            (Num.mult_num fac tab.(l).(q)))
                      nz_all
                end
              done;
              let fac = obj.(e) in
              if not (Num.eq_num fac cmr_zero) then
                List.iter (fun q ->
                    obj.(q) <-
                      Num.sub_num obj.(q) (Num.mult_num fac tab.(l).(q)))
                  nz_obj;
              basis.(l) <- e;
              incr pivots_done;
              loop ()
            end
          end
        end
      end in
    loop ();
    cmr_lp_last_pivots := !pivots_done;
    (if !cmr_diag_enabled then
       cmr_diag_pivots := !cmr_diag_pivots + !pivots_done);
    match !stop with
    | Some msg -> cmr_lp_out_inconclusive msg
    | None ->
        let value = ref cmr_zero in
        for i = 0 to m - 1 do
          if basis.(i) >= ncols then
            value := Num.add_num !value tab.(i).(total)
        done;
        if not (Num.eq_num !value cmr_zero) then begin
          let eta = Array.init m (fun i ->
              let y_tilde = Num.sub_num obj.(ncols + i) cmr_one in
              Num.mult_num sign.(i) y_tilde) in
          (* Independent dual replay over the original (un-normalised) data. *)
          let dual_ok = ref true in
          for j = 0 to ncols - 1 do
            let s = ref cmr_zero in
            for i = 0 to m - 1 do
              let a = matrix.(i).(j) in
              if not (Num.eq_num a cmr_zero) &&
                 not (Num.eq_num eta.(i) cmr_zero) then
                s := Num.add_num !s (Num.mult_num eta.(i) a)
            done;
            if Num.lt_num !s cmr_zero then dual_ok := false
          done;
          let eb = ref cmr_zero in
          for i = 0 to m - 1 do
            let b = rhs.(i) in
            if not (Num.eq_num b cmr_zero) &&
               not (Num.eq_num eta.(i) cmr_zero) then
              eb := Num.add_num !eb (Num.mult_num eta.(i) b)
          done;
          if not !dual_ok || Num.le_num cmr_zero !eb then
            cmr_lp_out_inconclusive "CMR_CERT: simplex dual replay mismatch"
          else cmr_lp_out_infeasible eta
        end else begin
          let z = Array.make ncols cmr_zero in
          for i = 0 to m - 1 do
            if basis.(i) < ncols then z.(basis.(i)) <- tab.(i).(total)
          done;
          let bad = ref None in
          for j = 0 to ncols - 1 do
            if !bad = None && Num.lt_num z.(j) cmr_zero then
              bad := Some "CMR_CERT: negative solution entry"
          done;
          for i = 0 to m - 1 do
            if !bad = None then begin
              let s = ref cmr_zero in
              for j = 0 to ncols - 1 do
                let a = matrix.(i).(j) in
                if not (Num.eq_num a cmr_zero) &&
                   not (Num.eq_num z.(j) cmr_zero) then
                  s := Num.add_num !s (Num.mult_num a z.(j))
              done;
              if not (Num.eq_num !s rhs.(i)) then
                bad := Some "CMR_CERT: simplex primal replay mismatch"
            end
          done;
          match !bad with
          | Some msg -> cmr_lp_out_inconclusive msg
          | None -> cmr_lp_out_feasible z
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

(* T11.148.1: provenance-carrying equality elimination for the rational
   certificate search.  Every equality form E_j (= l - r) is kept as an exact
   linear form; the echelon basis rows carry exact rational coefficients over
   the original equality forms.  Reducing a form f produces fhat and a
   coefficient array T such that `f = fhat - sum_j T_j * E_j' (equivalently
   `fhat = f + sum_j T_j * E_j'), and the reduced LP certificate is expanded
   back to an ordinary certificate over the original constraints before the
   existing exact replay and kernel proof construction.  Nothing here is
   trusted: the reconstructed certificate is replayed against the original
   hypotheses and checked by the kernel.  Pivot choice prefers unit
   coefficients, then smaller absolute coefficients, then atoms occurring in
   fewer equality rows (deterministic, equality-only, so bases are reusable). *)

let cmr_cert_num_chars k =
  String.length (Num.string_of_num (Num.abs_num k));;

let cmr_cert_form_nnz f = List.length (fst f);;

let cmr_cert_form_max_chars f =
  List.fold_left (fun m (_,k) -> max m (cmr_cert_num_chars k))
    (cmr_cert_num_chars (snd f)) (fst f);;

let cmr_cert_reduce_with_prov f prov basis =
  List.fold_left (fun (f,p) (piv,bf,pbf) ->
      let coeff = bridge_lf_coeff piv (fst f) in
      if Num.eq_num coeff cmr_zero then (f,p)
      else
        let bpiv = bridge_lf_coeff piv (fst bf) in
        if Num.eq_num bpiv cmr_zero then (f,p)
        else
          let alpha = Num.div_num coeff bpiv in
          let f' = bridge_lf_add f
              (bridge_lf_scale (Num.minus_num alpha) bf) in
          let p' = Array.mapi (fun j x ->
              Num.sub_num x (Num.mult_num alpha pbf.(j))) p in
          (f',p')) (f,prov) basis;;

(* T11.149.1: exact rational dual countermodel extraction and validation.
   `eta' is a Farkas vector over LP rows with eta^T A >= 0, eta^T b < 0.
   For an LP whose rows are atoms followed by the constant row with b = -1,
   eta_last > 0 and `assignment = eta_atoms / eta_last' is an exact rational
   assignment to the atoms satisfying every inequality form (>= 0), every
   equality form (= 0, because both signs are columns) and the negated goal
   form (>= 0), i.e. a rational countermodel.  It is validated independently
   before any use and is never treated as integer/executable non-entailment. *)
let cmr_cert_assign_lookup assign a =
  match List.find_opt (fun (u,_) -> aconv u a) assign with
  | Some(_,v) -> v
  | None -> cmr_zero;;

let cmr_cert_eval_lf assign f =
  let (xs,c) = f in
  List.fold_left (fun acc (a,k) ->
      if Num.eq_num k cmr_zero then acc
      else
        Num.add_num acc
          (Num.mult_num k (cmr_cert_assign_lookup assign a)))
    c xs;;

let cmr_cert_validate_assignment assign eq_forms ineq_forms n_form =
  List.for_all (fun f ->
      Num.eq_num (cmr_cert_eval_lf assign f) cmr_zero) eq_forms &&
  List.for_all (fun f ->
      Num.le_num cmr_zero (cmr_cert_eval_lf assign f)) ineq_forms &&
  Num.le_num cmr_zero (cmr_cert_eval_lf assign n_form);;

let cmr_cert_validate_reduced_assignment assign forms_arr goal_form =
  Array.fold_left (fun ok f ->
      ok && Num.le_num cmr_zero (cmr_cert_eval_lf assign f))
    true forms_arr &&
  Num.le_num cmr_zero (cmr_cert_eval_lf assign goal_form);;

let cmr_cert_dual_assignment atoms_arr eta =
  let m_atoms = Array.length atoms_arr in
  if Array.length eta <> m_atoms + 1 then None
  else begin
    let t = eta.(m_atoms) in
    if Num.le_num t cmr_zero then None
    else
      Some (List.init m_atoms (fun i ->
          (atoms_arr.(i), Num.div_num eta.(i) t)))
  end;;

(* Lift a reduced-space assignment through the triangular equality basis
   (`x = x0 + N y'): basis rows are processed in reverse, each normalised
   pivot coefficient is 1, so the pivot is the unique remaining unknown. *)
let cmr_cert_lift_assignment basis red_assign =
  List.fold_left (fun assign (piv, bf, _) ->
      let (xs, c) = bf in
      let s = ref c in
      List.iter (fun (a,k) ->
          if not (aconv a piv) && not (Num.eq_num k cmr_zero) then
            s := Num.add_num !s
                (Num.mult_num k (cmr_cert_assign_lookup assign a))) xs;
      (piv, Num.minus_num !s) :: assign)
    red_assign (List.rev basis);;

let cmr_cert_note_countermodel_validation ok =
  if !cmr_stat_enabled then begin
    incr cmr_stat_elim_cm_checked;
    if ok then incr cmr_stat_elim_cm_valid
    else incr cmr_stat_elim_cm_invalid
  end;;

let cmr_cert_eq_basis_cache_max = 64;;
let cmr_cert_eq_basis_cache_size = ref 0;;
let cmr_cert_eq_basis_cache :
    (int, (term list * int * (term * ((term * Num.num) list * Num.num) * Num.num array) list * int * int) list) Hashtbl.t =
  Hashtbl.create 16;;

let rec cmr_cert_term_list_aconv xs ys =
  match xs, ys with
  | [], [] -> true
  | x :: xs', y :: ys' -> aconv x y && cmr_cert_term_list_aconv xs' ys'
  | _ -> false;;

let cmr_cert_build_eq_basis eq_forms =
  let n = Array.length eq_forms in
  let all_atoms = setify (List.concat (List.map (fun f -> cmr_lf_atoms f)
      (Array.to_list eq_forms))) in
  let occ = List.map (fun a ->
      let c = Array.fold_left (fun acc f ->
          if Num.eq_num (bridge_lf_coeff a (fst f)) cmr_zero then acc
          else acc + 1) 0 eq_forms in
      (a, c)) all_atoms in
  let occ_count a =
    try snd (List.find (fun (u,_) -> aconv u a) occ) with Not_found -> 0 in
  let pick_pivot f =
    let atoms = List.filter (fun (_,k) ->
        not (Num.eq_num k cmr_zero)) (fst f) in
    let rec best cur = function
      | [] -> cur
      | (a,k) :: rest ->
          let uk = Num.eq_num (Num.abs_num k) cmr_one in
          let ak = Num.abs_num k in
          let oc = occ_count a in
          let better = match cur with
            | None -> true
            | Some(_,_,uk0,ak0,oc0) ->
                if uk <> uk0 then uk
                else if not (Num.eq_num ak ak0) then Num.lt_num ak ak0
                else if oc <> oc0 then oc < oc0
                else false in
          best (if better then Some(a,k,uk,ak,oc) else cur) rest in
    match best None atoms with
    | None -> None
    | Some(a,k,_,_,_) -> Some(a,k) in
  let basis = ref [] in
  let rank = ref 0 and dependent = ref 0 and inconsistent = ref false in
  for i = 0 to n - 1 do
    if not !inconsistent then begin
      let prov0 = Array.make n cmr_zero in
      prov0.(i) <- cmr_one;
      let (f,p) = cmr_cert_reduce_with_prov eq_forms.(i) prov0 !basis in
      match pick_pivot f with
      | None ->
          if Num.eq_num (snd f) cmr_zero then incr dependent
          else inconsistent := true
      | Some(a,coeff) ->
          let inv = Num.div_num cmr_one coeff in
          let bf = bridge_lf_scale inv f in
          let pbf = Array.map (fun x -> Num.mult_num inv x) p in
          basis := !basis @ [(a,bf,pbf)];
          incr rank
    end
  done;
  ((if !inconsistent then 1 else 0), !basis, !rank, !dependent);;

(* T11.149.1: bounded cache of reduced inequality premises and their
   provenance arrays, keyed by the ordered equality and inequality term lists
   with `aconv' collision verification.  Repeated queries under the same
   unchanged context (only the negated goal changes) reuse the transformed
   premises instead of re-reducing every inequality. *)
let cmr_cert_red_prem_cache_max = 32;;
let cmr_cert_red_prem_cache_size = ref 0;;
let cmr_cert_red_prem_cache :
    (int, (term list * term list * (((term * Num.num) list * Num.num) * Num.num array) array) list) Hashtbl.t =
  Hashtbl.create 8;;

let cmr_cert_eq_basis_cache_clear () =
  Hashtbl.clear cmr_cert_eq_basis_cache;
  cmr_cert_eq_basis_cache_size := 0;
  Hashtbl.clear cmr_cert_red_prem_cache;
  cmr_cert_red_prem_cache_size := 0;;

let cmr_cert_get_eq_basis eq_terms eq_forms =
  let h = Hashtbl.hash_param 12 128 eq_terms in
  let bucket =
    match Hashtbl.find_opt cmr_cert_eq_basis_cache h with
    | Some l -> l | None -> [] in
  match List.find_opt (fun (ts,_,_,_,_) ->
      cmr_cert_term_list_aconv ts eq_terms) bucket with
  | Some(_, status, basis, rank, dependent) ->
      (status, basis, rank, dependent, true)
  | None ->
      let (status, basis, rank, dependent) =
        cmr_cert_build_eq_basis eq_forms in
      let bucket' =
        if !cmr_cert_eq_basis_cache_size >= cmr_cert_eq_basis_cache_max then begin
          Hashtbl.clear cmr_cert_eq_basis_cache;
          cmr_cert_eq_basis_cache_size := 0;
          []
        end else bucket in
      Hashtbl.replace cmr_cert_eq_basis_cache h
        ((eq_terms, status, basis, rank, dependent) :: bucket');
      incr cmr_cert_eq_basis_cache_size;
      (status, basis, rank, dependent, false);;

let cmr_cert_get_red_prem eq_terms ineq_terms eq_forms ineq_forms basis =
  let n_eq = Array.length eq_forms in
  let h = Hashtbl.hash_param 12 128 (eq_terms, ineq_terms) in
  let bucket =
    match Hashtbl.find_opt cmr_cert_red_prem_cache h with
    | Some l -> l | None -> [] in
  match List.find_opt (fun (et,it,_) ->
      cmr_cert_term_list_aconv et eq_terms &&
      cmr_cert_term_list_aconv it ineq_terms) bucket with
  | Some(_,_,red) -> (red, true)
  | None ->
      let red = Array.map (fun f ->
          let p0 = Array.make n_eq cmr_zero in
          cmr_cert_reduce_with_prov f p0 basis) ineq_forms in
      let bucket' =
        if !cmr_cert_red_prem_cache_size >= cmr_cert_red_prem_cache_max then begin
          Hashtbl.clear cmr_cert_red_prem_cache;
          cmr_cert_red_prem_cache_size := 0;
          []
        end else bucket in
      Hashtbl.replace cmr_cert_red_prem_cache h
        ((eq_terms, ineq_terms, red) :: bucket');
      incr cmr_cert_red_prem_cache_size;
      (red, false);;

let cmr_cert_nonneg hyps_terms g_tm =
  (if !cmr_diag_enabled then incr cmr_diag_cert_calls);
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
  if !cmr_stat_enabled then begin
    incr cmr_stat_cert_calls;
    cmr_stat_cert_eq := !cmr_stat_cert_eq + n_eq;
    cmr_stat_cert_ineq := !cmr_stat_cert_ineq + n_ineq;
    cmr_stat_cert_atoms := !cmr_stat_cert_atoms + m_atoms;
    cmr_stat_cert_rows := !cmr_stat_cert_rows + (m_atoms + 1);
    cmr_stat_cert_cols := !cmr_stat_cert_cols + (2 * n_eq + n_ineq + 1)
  end;
  let qlog_on = cmr_qlog_on () in
  let qlog_elim_status = ref
      (if n_eq = 0 then "not_applicable"
       else if !cmr_cert_eq_elim_enabled then "not_attempted"
       else "disabled") in
  let qlog_elim_rank = ref 0 in
  let qlog_elim_dependent = ref 0 in
  let qlog_rows_before = ref (m_atoms + 1) in
  let qlog_cols_before = ref (2 * n_eq + n_ineq + 1) in
  let qlog_rows_after = ref 0 in
  let qlog_cols_after = ref 0 in
  let qlog_has_reduced = ref false in
  let qlog_cut_count = ref 0 in
  let qlog_lp_calls = ref 0 in
  let qlog_lp_pivots = ref 0 in
  let qlog_base_outcome = ref "inconclusive" in
  let qlog_cm_checked = ref 0 in
  let qlog_cm_valid = ref 0 in
  let qlog_digest =
    if qlog_on then
      cmr_qlog_context_digest hyps_terms g_tm g_form n_form eqs ineqs atoms_arr
    else "" in
  let qlog_emit outcome detail =
    if qlog_on then
      cmr_qlog_emit_cert
        ~goal_term:(string_of_term g_tm)
        ~premise_terms:hyps_terms
        ~atoms_arr ~eqs ~ineqs ~g_form ~n_form
        ~matrix_rows:(m_atoms + 1) ~matrix_cols:(2 * n_eq + n_ineq + 1)
        ~elim_enabled:!cmr_cert_eq_elim_enabled
        ~elim_status:!qlog_elim_status
        ~elim_rank:!qlog_elim_rank
        ~elim_dependent:!qlog_elim_dependent
        ~basis_rows:!qlog_elim_rank
        ~basis_cols:n_eq
        ~rows_before:!qlog_rows_before
        ~cols_before:!qlog_cols_before
        ~reduced_rows:!qlog_rows_after
        ~reduced_cols:!qlog_cols_after
        ~has_reduced:!qlog_has_reduced
        ~cut_count:!qlog_cut_count
        ~lp_calls:!qlog_lp_calls
        ~lp_pivots:!qlog_lp_pivots
        ~outcome ~outcome_detail:detail
        ~base_outcome:!qlog_base_outcome
        ~cm_enabled:!cmr_cert_countermodel_enabled
        ~cm_checked:!qlog_cm_checked
        ~cm_valid:!qlog_cm_valid
        ~digest:qlog_digest () in
  let qlog_body () =
  let base_forms = Array.map (fun (_,_,_,_,_,f) -> f) ineq_arr in
  let nonneg_ineq_th kind tm a b =
    if kind = 0 then
      EQ_MP (SYM (ISPECL [b; a] INT_SUB_LE)) (ASSUME tm)
    else
      let a1 = mk_binop bridge_int_add_tm a one_tm in
      let th1 = EQ_MP (ISPECL [a; b] INT_LT_DISCRETE) (ASSUME tm) in
      EQ_MP (SYM (ISPECL [b; a1] INT_SUB_LE)) th1 in
  let solve_lp ineq_forms_arr =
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
    if !cmr_stat_enabled then begin
      incr cmr_stat_lp_calls;
      cmr_stat_lp_rows := !cmr_stat_lp_rows + m;
      cmr_stat_lp_cols := !cmr_stat_lp_cols + ncols
    end;
    let lp_t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
    let lp_elapsed () =
      if !cmr_stat_enabled then
        cmr_stat_lp_seconds := !cmr_stat_lp_seconds +. (Sys.time () -. lp_t0) in
    let res =
      try cmr_cert_lp_typed matrix rhs ncols
      with e -> lp_elapsed (); raise e in
    lp_elapsed ();
    (if qlog_on then begin
       incr qlog_lp_calls;
       qlog_lp_pivots := !qlog_lp_pivots + !cmr_lp_last_pivots
     end);
    match res with
    | ("feasible", z, _) -> cmr_cert_out_found z total_col
    | ("infeasible", eta, _) ->
        (* Independently validate the full-space rational countermodel. *)
        (if !cmr_cert_countermodel_enabled then begin
           let cm_ok =
             match cmr_cert_dual_assignment atoms_arr eta with
             | None -> false
             | Some assign ->
                 cmr_cert_validate_assignment assign
                   (Array.to_list (Array.map (fun (_,_,f) -> f) eq_arr))
                   (Array.to_list ineq_forms_arr) n_form in
           cmr_cert_note_countermodel_validation cm_ok;
           if qlog_on then begin
             incr qlog_cm_checked;
             if cm_ok then incr qlog_cm_valid
           end
         end);
        cmr_cert_out_infeasible eta
    | (_, _, msg) -> cmr_cert_out_inconclusive msg in
  (* Reduced rational LP for the equality-eliminated system: no equality
     columns, only the inequality multipliers and the negated-goal multiplier. *)
  let solve_reduced forms_arr goal_form =
    let n_all_ineq = Array.length forms_arr in
    let total_col = n_all_ineq in
    let ncols = total_col + 1 in
    let atoms_red = setify (List.concat (List.map cmr_lf_atoms
        (Array.to_list forms_arr @ [goal_form]))) in
    let atoms_red_arr = Array.of_list atoms_red in
    let m_atoms_red = Array.length atoms_red_arr in
    let m = m_atoms_red + 1 in
    let matrix = Array.init m (fun _ -> Array.make ncols cmr_zero) in
    for r = 0 to m - 1 do
      let row = matrix.(r) in
      let coeff f =
        if r < m_atoms_red then bridge_lf_coeff atoms_red_arr.(r) (fst f)
        else snd f in
      for j = 0 to n_all_ineq - 1 do
        row.(j) <- coeff forms_arr.(j)
      done;
      row.(total_col) <- coeff goal_form
    done;
    let rhs = Array.init m (fun r ->
        if r < m_atoms_red then cmr_zero else Num.minus_num cmr_one) in
    if !cmr_stat_enabled then begin
      incr cmr_stat_lp_calls;
      cmr_stat_lp_rows := !cmr_stat_lp_rows + m;
      cmr_stat_lp_cols := !cmr_stat_lp_cols + ncols
    end;
    let lp_t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
    let lp_elapsed () =
      if !cmr_stat_enabled then
        cmr_stat_lp_seconds := !cmr_stat_lp_seconds +. (Sys.time () -. lp_t0) in
    let res =
      try cmr_cert_lp_typed matrix rhs ncols
      with e -> lp_elapsed (); raise e in
    lp_elapsed ();
    (if qlog_on then begin
       incr qlog_lp_calls;
       qlog_lp_pivots := !qlog_lp_pivots + !cmr_lp_last_pivots
     end);
    match res with
    | ("feasible", z, _) -> cmr_cert_out_found z total_col
    | ("infeasible", eta, _) -> cmr_cert_out_infeasible eta
    | (_, _, msg) -> cmr_cert_out_inconclusive msg in
  let cut_forms = ref [] in
  let proof_of_node_opt = ref (None : (int -> thm) option) in
  let base_count_ref = ref 0 in
  let elim_report = ref None in
  let replay_seconds_ref = ref 0.0 in
  let eq_forms_arr = Array.map (fun (_,_,f) -> f) eq_arr in
  let ineq_forms_only = Array.map (fun (_,_,_,_,_,f) -> f) ineq_arr in
  let elim_info = ref None in
  let eq_terms = List.map (fun (_,tm,_) -> tm) eqs in
  let ineq_terms = List.map (fun (_,tm,_,_,_,_) -> tm) ineqs in
  let elim_attempt () =
    let diag_on = !cmr_elim_stats_enabled in
    let t_start = if diag_on then Sys.time () else 0.0 in
    let rows_before = ref 0 and cols_before = ref 0 in
    let orig_eq_nnz = ref 0 and orig_red_nnz = ref 0 in
    let coeff_before = ref 0 in
    (* T11.149.1: every diagnostic quantity (form sizes, fill-in,
       provenance nonzeros, coefficient string lengths) is computed ONLY
       when detailed elimination stats are enabled, not merely printed then. *)
    if diag_on then begin
      incr cmr_stat_elim_diag_work;
      orig_eq_nnz := Array.fold_left (fun s f -> s + cmr_cert_form_nnz f)
          0 eq_forms_arr;
      orig_red_nnz :=
        Array.fold_left (fun s f -> s + cmr_cert_form_nnz f)
          0 ineq_forms_only + cmr_cert_form_nnz n_form;
      coeff_before := (
        let m0 = cmr_cert_form_max_chars n_form in
        let m0 = Array.fold_left (fun m f -> max m (cmr_cert_form_max_chars f)) m0 eq_forms_arr in
        Array.fold_left (fun m f -> max m (cmr_cert_form_max_chars f)) m0 ineq_forms_only);
      rows_before := m_atoms + 1;
      cols_before := 2 * n_eq + n_ineq + 1
    end;
    let set_report status rank dependent cache_hit rows_after cols_after
        fill prov_nnz coeff_after elim_sec red_sec =
      if !cmr_elim_stats_enabled then
        elim_report := Some(status, n_eq, rank, dependent, cache_hit,
          !rows_before, rows_after, !cols_before, cols_after, fill, prov_nnz,
          !coeff_before, coeff_after, elim_sec, red_sec) in
    if !cmr_stat_enabled then incr cmr_stat_elim_attempts;
    let (status, basis, rank, dependent, cache_hit) =
      cmr_cert_get_eq_basis eq_terms eq_forms_arr in
    qlog_elim_rank := rank;
    qlog_elim_dependent := dependent;
    if cache_hit && !cmr_stat_enabled then incr cmr_stat_elim_cache_hits;
    if status <> 0 then begin
      qlog_elim_status := "inconsistent";
      let t = if diag_on then Sys.time () -. t_start else 0.0 in
      if !cmr_stat_enabled then begin
        incr cmr_stat_elim_inconsistent;
        cmr_stat_elim_seconds := !cmr_stat_elim_seconds +. t;
        cmr_stat_elim_rank_sum := !cmr_stat_elim_rank_sum + rank;
        cmr_stat_elim_dependent_sum := !cmr_stat_elim_dependent_sum + dependent
      end;
      set_report "inconsistent" rank dependent cache_hit
        !rows_before (n_ineq + 1) 0 0 !coeff_before t 0.0;
      cmr_cert_out_inconclusive "inconsistent equality basis"
    end else begin
      let (red_ineq, prem_hit) =
        cmr_cert_get_red_prem eq_terms ineq_terms
          eq_forms_arr ineq_forms_only basis in
      if !cmr_stat_enabled then begin
        if prem_hit then incr cmr_stat_elim_prem_cache_hits
        else incr cmr_stat_elim_prem_cache_misses
      end;
      let (nhat, nprov) =
        cmr_cert_reduce_with_prov n_form (Array.make n_eq cmr_zero) basis in
      let red_forms = Array.map fst red_ineq in
      elim_info := Some (basis, red_ineq, nprov);
      qlog_has_reduced := true;
      let rows_after = ref 0 and cols_after = ref 0 and fill = ref 0 in
      let prov_nnz = ref 0 and coeff_after = ref 0 in
      if diag_on then incr cmr_stat_elim_diag_work;
      if diag_on || qlog_on then begin
        let atoms_after = setify (List.concat (List.map cmr_lf_atoms
            (Array.to_list red_forms @ [nhat]))) in
        rows_after := List.length atoms_after + 1;
        cols_after := n_ineq + 1;
        if diag_on then begin
          let basis_nnz = List.fold_left (fun s (_,bf,_) ->
              s + cmr_cert_form_nnz bf) 0 basis in
          let red_nnz = Array.fold_left (fun s f ->
              s + cmr_cert_form_nnz f) (cmr_cert_form_nnz nhat) red_forms in
          fill := max 0 (basis_nnz + red_nnz - !orig_eq_nnz - !orig_red_nnz);
          prov_nnz :=
            Array.fold_left (fun s (_,p) ->
                Array.fold_left (fun s x ->
                    if Num.eq_num x cmr_zero then s else s + 1) s p)
              0 red_ineq +
            Array.fold_left (fun s x ->
                if Num.eq_num x cmr_zero then s else s + 1) 0 nprov;
          coeff_after := max (cmr_cert_form_max_chars nhat)
              (Array.fold_left (fun m f -> max m (cmr_cert_form_max_chars f))
                 0 red_forms);
          List.iter (fun (_,bf,p) ->
              coeff_after := max !coeff_after (cmr_cert_form_max_chars bf);
              Array.iter (fun x ->
                  coeff_after := max !coeff_after (cmr_cert_num_chars x)) p) basis
        end
      end;
      if qlog_on then begin
        qlog_rows_after := !rows_after;
        qlog_cols_after := !cols_after
      end;
      let t_red = if diag_on then Sys.time () else 0.0 in
      let solve_res =
        try solve_reduced red_forms nhat
        with Failure s ->
          qlog_elim_status := "exception";
          cmr_cert_out_inconclusive s in
      let t_after_solve = if diag_on then Sys.time () else 0.0 in
      let record_metrics success = begin
        let elim_sec = if diag_on then t_red -. t_start else 0.0 in
        let red_sec = if diag_on then t_after_solve -. t_red else 0.0 in
        if !cmr_stat_enabled then begin
          if success then incr cmr_stat_elim_ok;
          cmr_stat_elim_seconds := !cmr_stat_elim_seconds +. elim_sec;
          cmr_stat_elim_rank_sum := !cmr_stat_elim_rank_sum + rank;
          cmr_stat_elim_pivots := !cmr_stat_elim_pivots + rank;
          cmr_stat_elim_dependent_sum := !cmr_stat_elim_dependent_sum + dependent;
          if diag_on then begin
            cmr_stat_elim_fillin_sum := !cmr_stat_elim_fillin_sum + !fill;
            cmr_stat_elim_max_coeff_chars :=
              max !cmr_stat_elim_max_coeff_chars !coeff_after
          end
        end;
        (elim_sec, red_sec)
      end in
      match solve_res with
      | ("infeasible", eta_red, _, _) ->
          qlog_elim_status := "reduced_infeasible";
          if !cmr_stat_enabled then incr cmr_stat_elim_rat_infeasible;
          (if !cmr_cert_countermodel_enabled then begin
             let atoms_red = setify (List.concat (List.map cmr_lf_atoms
                 (Array.to_list red_forms @ [nhat]))) in
             let atoms_red_arr = Array.of_list atoms_red in
             let cm_ok =
               match cmr_cert_dual_assignment atoms_red_arr eta_red with
               | None -> false
               | Some red_assign ->
                   cmr_cert_validate_reduced_assignment
                     red_assign red_forms nhat &&
                   (let full = cmr_cert_lift_assignment basis red_assign in
                    cmr_cert_validate_assignment full
                      (Array.to_list eq_forms_arr)
                      (Array.to_list ineq_forms_only) n_form) in
             cmr_cert_note_countermodel_validation cm_ok;
             if qlog_on then begin
               incr qlog_cm_checked;
               if cm_ok then incr qlog_cm_valid
             end
           end);
          let (elim_sec, red_sec) = record_metrics false in
          set_report "reduced_infeasible" rank dependent cache_hit
            !rows_after !cols_after !fill !prov_nnz !coeff_after
            elim_sec red_sec;
          cmr_cert_out_infeasible eta_red
      | ("inconclusive", _, _, msg) ->
          qlog_elim_status := "inconclusive_fallback";
          if !cmr_stat_enabled then incr cmr_stat_elim_inconclusive;
          let (elim_sec, red_sec) = record_metrics false in
          set_report "inconclusive_fallback" rank dependent cache_hit
            !rows_after !cols_after !fill !prov_nnz !coeff_after
            elim_sec red_sec;
          cmr_cert_out_inconclusive msg
      | (_, zred, total_red, _) ->
          let mu j = zred.(j) in
          let nu = zred.(total_red) in
          let lambda = Array.make n_eq cmr_zero in
          for j = 0 to n_ineq - 1 do
            let m = mu j in
            if not (Num.eq_num m cmr_zero) then begin
              let (_,p) = red_ineq.(j) in
              for k = 0 to n_eq - 1 do
                lambda.(k) <- Num.add_num lambda.(k)
                    (Num.mult_num m p.(k))
              done
            end
          done;
          if not (Num.eq_num nu cmr_zero) then
            for k = 0 to n_eq - 1 do
              lambda.(k) <- Num.add_num lambda.(k)
                  (Num.mult_num nu nprov.(k))
            done;
          let comb = ref ([], cmr_zero) in
          for i = 0 to n_eq - 1 do
            comb := bridge_lf_add !comb
                (bridge_lf_scale lambda.(i) eq_forms_arr.(i))
          done;
          for j = 0 to n_ineq - 1 do
            comb := bridge_lf_add !comb
                (bridge_lf_scale (mu j) ineq_forms_only.(j))
          done;
          comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
          let replay_ok =
            fst !comb = [] &&
            Num.eq_num (snd !comb) (Num.minus_num cmr_one) in
          let nonneg_ok =
            (let ok = ref true in
             for j = 0 to n_ineq - 1 do
               if Num.lt_num (mu j) cmr_zero then ok := false
             done;
             if Num.lt_num nu cmr_zero then ok := false;
             !ok) in
          if not replay_ok || not nonneg_ok then begin
            qlog_elim_status :=
              (if not replay_ok then "mismatch_fallback"
               else "negative_multiplier_fallback");
            let (elim_sec, red_sec) = record_metrics false in
            set_report
              (if not replay_ok then "mismatch_fallback"
               else "negative_multiplier_fallback")
              rank dependent cache_hit !rows_after !cols_after !fill !prov_nnz
              !coeff_after elim_sec red_sec;
            cmr_cert_out_inconclusive
              (if not replay_ok then "reduced certificate replay mismatch"
               else "negative reduced multiplier")
          end else begin
            qlog_elim_status := "success";
            let total_col_orig = 2 * n_eq + n_ineq in
            let z = Array.make (total_col_orig + 1) cmr_zero in
            for j = 0 to n_ineq - 1 do
              z.(2 * n_eq + j) <- mu j
            done;
            z.(total_col_orig) <- nu;
            for i = 0 to n_eq - 1 do
              let l = lambda.(i) in
              if Num.lt_num l cmr_zero then
                z.(n_eq + i) <- Num.minus_num l
              else z.(i) <- l
            done;
            let (elim_sec, red_sec) = record_metrics true in
            set_report "success" rank dependent cache_hit !rows_after !cols_after
              !fill !prov_nnz !coeff_after elim_sec red_sec;
            cmr_cert_out_found z total_col_orig
          end
    end in
  let elim_attempted = ref false in
  let elim_succeeded = ref false in
  let base_from_elim_rat = ref false in
  let full_base_outcome () =
    match (try Some (solve_lp base_forms) with Failure _ -> None) with
    | Some ("inconclusive", _, _, msg) -> failwith msg
    | Some r -> r
    | None -> failwith "CMR_CERT: full rational solve failed" in
  let z_and_col =
    let elim_res =
      if n_eq > 0 && !cmr_cert_eq_elim_enabled then begin
        elim_attempted := true;
        (try Some (elim_attempt ())
         with Failure s ->
           qlog_elim_status := "exception";
           Some (cmr_cert_out_inconclusive s))
      end else None in
    let base_outcome =
      match elim_res with
      | Some (("found", _, _, _) as r) ->
          elim_succeeded := true; r
      | Some (("infeasible", _, _, _) as r) ->
          base_from_elim_rat := true; r
      | Some (("inconclusive", _, _, _)) | None -> full_base_outcome () in
    qlog_base_outcome :=
      (match base_outcome with
       | ("found", _, _, _) ->
           if !elim_succeeded then "found_elim" else "found"
       | ("infeasible", _, _, _) ->
           if !base_from_elim_rat then "infeasible_elim" else "infeasible"
       | _ -> "inconclusive");
    (if !elim_attempted && not !elim_succeeded && !cmr_stat_enabled then
       incr cmr_stat_elim_fallback);
    match base_outcome with
    | ("found", z, total_col, _) -> Some (z, total_col)
    | ("infeasible", _, _, _) ->
        if !base_from_elim_rat && !cmr_stat_enabled then
          incr cmr_stat_elim_full_skipped;
        None
    | (_, _, _, msg) -> failwith msg in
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
        qlog_cut_count := List.length cuts;
        if cuts = [] then failwith "CMR_CERT_NOMATCH";
        let cut_arr = Array.of_list cuts in
        let all_forms = Array.append base_forms cut_arr in
        let full_cut_solve () =
          match solve_lp all_forms with
          | ("found", z, tc, _) -> (z, tc)
          | ("infeasible", _, _, _) -> failwith "CMR_CERT_NOMATCH"
          | (_, _, _, msg) -> failwith msg in
        (* T11.149.1: reduce each integer cut's rational certificate-search
           representation through the same equality basis with provenance
           `Chat_k = C_k + sum_j S_kj E_j', solve the reduced LP, reconstruct
           the original equality multipliers and verify the exact original
           replay before handing the certificate to the existing kernel proof
           construction.  Cuts keep their original integer semantics: no
           integer rounding is applied to rationally transformed forms. *)
        let reduced_cut_opt =
          match !elim_info with
          | None -> None
          | Some (basis, red_ineq, nprov) ->
              let n_cut = Array.length cut_arr in
              let red_cuts = Array.map (fun f ->
                  let p0 = Array.make n_eq cmr_zero in
                  cmr_cert_reduce_with_prov f p0 basis) cut_arr in
              let red_ineq_forms = Array.map fst red_ineq in
              let red_cut_forms = Array.map fst red_cuts in
              let combined = Array.append red_ineq_forms red_cut_forms in
              let (nhat, _) =
                cmr_cert_reduce_with_prov n_form
                  (Array.make n_eq cmr_zero) basis in
              match solve_reduced combined nhat with
              | ("infeasible", eta_red, _, _) ->
                  (if !cmr_cert_countermodel_enabled then begin
                     let atoms_red = setify (List.concat (List.map cmr_lf_atoms
                         (Array.to_list combined @ [nhat]))) in
                     let atoms_red_arr = Array.of_list atoms_red in
                     let cm_ok =
                       match cmr_cert_dual_assignment atoms_red_arr eta_red with
                       | None -> false
                       | Some red_assign ->
                           cmr_cert_validate_reduced_assignment
                             red_assign combined nhat &&
                           (let full = cmr_cert_lift_assignment basis red_assign in
                            cmr_cert_validate_assignment full
                              (Array.to_list eq_forms_arr)
                              (Array.to_list
                                 (Array.append ineq_forms_only cut_arr))
                              n_form) in
                     cmr_cert_note_countermodel_validation cm_ok;
                     if qlog_on then begin
                       incr qlog_cm_checked;
                       if cm_ok then incr qlog_cm_valid
                     end
                   end);
                  failwith "CMR_CERT_NOMATCH"
              | ("inconclusive", _, _, _) ->
                  if !cmr_stat_enabled then
                    incr cmr_stat_elim_cut_full_fallback;
                  Some (full_cut_solve ())
              | (_, zred, total_red, _) ->
                  let mu j = zred.(j) in
                  let gamma k = zred.(n_ineq + k) in
                  let nu = zred.(total_red) in
                  let lambda = Array.make n_eq cmr_zero in
                  for j = 0 to n_ineq - 1 do
                    let m = mu j in
                    if not (Num.eq_num m cmr_zero) then begin
                      let (_,p) = red_ineq.(j) in
                      for k = 0 to n_eq - 1 do
                        lambda.(k) <- Num.add_num lambda.(k)
                            (Num.mult_num m p.(k))
                      done
                    end
                  done;
                  for k = 0 to n_cut - 1 do
                    let g = gamma k in
                    if not (Num.eq_num g cmr_zero) then begin
                      let (_,p) = red_cuts.(k) in
                      for j = 0 to n_eq - 1 do
                        lambda.(j) <- Num.add_num lambda.(j)
                            (Num.mult_num g p.(j))
                      done
                    end
                  done;
                  if not (Num.eq_num nu cmr_zero) then
                    for k = 0 to n_eq - 1 do
                      lambda.(k) <- Num.add_num lambda.(k)
                          (Num.mult_num nu nprov.(k))
                    done;
                  let comb = ref ([], cmr_zero) in
                  for i = 0 to n_eq - 1 do
                    comb := bridge_lf_add !comb
                        (bridge_lf_scale lambda.(i) eq_forms_arr.(i))
                  done;
                  for j = 0 to n_ineq - 1 do
                    comb := bridge_lf_add !comb
                        (bridge_lf_scale (mu j) ineq_forms_only.(j))
                  done;
                  for k = 0 to n_cut - 1 do
                    comb := bridge_lf_add !comb
                        (bridge_lf_scale (gamma k) cut_arr.(k))
                  done;
                  comb := bridge_lf_add !comb (bridge_lf_scale nu n_form);
                  let replay_ok =
                    fst !comb = [] &&
                    Num.eq_num (snd !comb) (Num.minus_num cmr_one) in
                  let nonneg_ok =
                    (let ok = ref true in
                     for j = 0 to n_ineq - 1 do
                       if Num.lt_num (mu j) cmr_zero then ok := false
                     done;
                     for k = 0 to n_cut - 1 do
                       if Num.lt_num (gamma k) cmr_zero then ok := false
                     done;
                     if Num.lt_num nu cmr_zero then ok := false;
                     !ok) in
                  if not replay_ok || not nonneg_ok then begin
                    if !cmr_stat_enabled then
                      incr cmr_stat_elim_cut_full_fallback;
                    Some (full_cut_solve ())
                  end else begin
                    let total_col_orig = 2 * n_eq + n_ineq + n_cut in
                    let z = Array.make (total_col_orig + 1) cmr_zero in
                    for j = 0 to n_ineq - 1 do
                      z.(2 * n_eq + j) <- mu j
                    done;
                    for k = 0 to n_cut - 1 do
                      z.(2 * n_eq + n_ineq + k) <- gamma k
                    done;
                    z.(total_col_orig) <- nu;
                    for i = 0 to n_eq - 1 do
                      let l = lambda.(i) in
                      if Num.lt_num l cmr_zero then
                        z.(n_eq + i) <- Num.minus_num l
                      else z.(i) <- l
                    done;
                    if !cmr_stat_enabled then
                      incr cmr_stat_elim_cut_reduced;
                    Some (z, total_col_orig)
                  end in
        let res =
          match reduced_cut_opt with
          | Some r -> r
          | None -> full_cut_solve () in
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
  let replay_t0 =
    if !cmr_elim_stats_enabled && !elim_report <> None then Sys.time ()
    else 0.0 in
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
  let replay_dt =
    if !cmr_elim_stats_enabled && !elim_report <> None
    then Sys.time () -. replay_t0 else 0.0 in
  replay_seconds_ref := replay_dt;
  if !cmr_stat_enabled && replay_dt > 0.0 then
    cmr_stat_elim_replay_seconds :=
      !cmr_stat_elim_replay_seconds +. replay_dt;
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
  (if !cmr_elim_stats_enabled then
     match !elim_report with
     | None -> ()
     | Some(status, eqn, rank, dependent, cache_hit, rows_before,
            rows_after, cols_before, cols_after, fill, prov_nnz,
            coeff_before, coeff_after, elim_sec, red_sec) ->
         Printf.eprintf
           "CMR_ELIM eqs=%d status=%s rank=%d dependent=%d pivots=%d cache_hit=%d rows_before=%d rows_after=%d cols_before=%d cols_after=%d fill_in=%d prov_nnz=%d coeff_chars_before=%d coeff_chars_after=%d elim_seconds=%.6f reduced_solve_seconds=%.6f replay_seconds=%.6f\n%!"
           eqn status rank dependent rank (if cache_hit then 1 else 0)
           rows_before rows_after cols_before cols_after fill prov_nnz
           coeff_before coeff_after elim_sec red_sec !replay_seconds_ref);
  h_goal
  in
  (try
     let qlog_res = qlog_body () in
     qlog_emit "certificate_found" "";
     qlog_res
   with e ->
     let qlog_msg = Printexc.to_string e in
     let qlog_bo = !qlog_base_outcome in
     let qlog_oc =
       if qlog_bo = "infeasible" || qlog_bo = "infeasible_elim"
       then "rational_infeasible" else "inconclusive" in
     qlog_emit qlog_oc qlog_msg;
     raise e);;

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
(* BEGIN CMR_QUOT_STANDALONE *)
(* BEGIN WS_SAMPLER_STANDALONE *)
(* Shared deterministic validated semantic sampler (T11.147.2).

   This block is copied verbatim into both tools/bridge_fwd_mont.ml and
   tools/bridge_cmul.ml because the emitter inlines each bridge file
   independently; there is no runtime #use.  It depends only on HOL Light
   term/Num primitives and the word library constants.  No task id, modulus
   literal, register name or atom identifier appears here.

   Capabilities:
   - exact arbitrary-precision word/num evaluation (mixed widths, word_join,
     masks, shifts, subwords, products and carry/flag comparisons);
   - deterministic boundary/structured/seeded free-value generation;
   - a bounded propagation solver over linear rows, bounds and decoded
     semantic rules (word definitions and nonlinear product rules);
   - exact validation and explicit classification of complete assignments as
     concrete machine-execution witnesses, integer-abstraction assignments or
     rational-abstraction assignments;
   - bounded refresh of validated samples for witness-directed scheduling.
   A sample is never a theorem and never replaces a proof obligation. *)

let ws_zero = Num.num_of_int 0;;
let ws_eval_fail = ref "";;
let ws_one = Num.num_of_int 1;;
let ws_two = Num.num_of_int 2;;
let ws_pow2 k = Num.power_num ws_two (Num.num_of_int k);;
let ws_is_word_type ty =
  match ty with Tyapp("word",[_]) -> true | _ -> false;;
let ws_word_width ty =
  match ty with
  | Tyapp("word",[n]) -> Num.int_of_num (dest_finty n)
  | _ -> failwith "WS_NOT_WORD";;
let ws_word_bits t = ws_word_width (type_of t);;
let ws_mod_nonneg v m =
  let r = Num.mod_num v m in
  if Num.lt_num r ws_zero then Num.add_num r m else r;;
let ws_norm_bits bits v =
  let w = ws_pow2 bits in ws_mod_nonneg v w;;
let ws_word_mask bits = Num.sub_num (ws_pow2 bits) ws_one;;

let ws_val_const bits =
  let tyv = List.hd (tyvars (get_const_type "val")) in
  mk_const("val",[mk_finty (Num.num_of_int bits), tyv]);;
let ws_val_term_of_word w =
  mk_comb(ws_val_const (ws_word_bits w), w);;
let ws_mk_val_atom w =
  mk_comb(`int_of_num:num->int`, ws_val_term_of_word w);;
let ws_mk_bitval_atom b =
  mk_comb(`int_of_num:num->int`, mk_comb(`bitval:bool->num`, b));;
let ws_dest_val_word_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None;;
let ws_dest_bitval_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None;;

let ws_word_head_op w =
  match w with
  | Comb(Const("word",_),_) -> true
  | Comb(Const(nm,_),_) when nm = "word_neg" || nm = "word_not" -> true
  | Comb(Comb(Const(nm,_),_),_) ->
      List.mem nm
        ["word_and"; "word_or"; "word_xor"; "word_add"; "word_sub";
         "word_mul"; "word_shl"; "word_ushr"; "word_subword"; "word_join"]
  | _ -> false;;
let ws_is_word_leaf w = not (ws_word_head_op w);;

(* Exact arbitrary-precision bitwise operations via 30-bit limbs. *)
let ws_limb_bits = 30;;
let ws_limb_base = Num.num_of_int (1 lsl ws_limb_bits);;
let ws_limbs_of_num n =
  if Num.lt_num n ws_zero then failwith "WS_NEG_LIMB";
  let rec go acc x fuel =
    if Num.eq_num x ws_zero then List.rev acc
    else if fuel <= 0 then failwith "WS_LIMB_FUEL"
    else begin
      let q = Num.quo_num x ws_limb_base in
      let r = Num.sub_num x (Num.mult_num q ws_limb_base) in
      go (Num.int_of_num r :: acc) q (fuel - 1)
    end in
  go [] n 4096;;
let ws_num_of_limbs_msb limbs =
  List.fold_left (fun acc w ->
      Num.add_num (Num.mult_num acc ws_limb_base) (Num.num_of_int w))
    ws_zero limbs;;
let ws_bitwise op a b =
  let la = ws_limbs_of_num a and lb = ws_limbs_of_num b in
  let rec go acc xs ys =
    match xs, ys with
    | [], [] -> List.rev acc
    | _ ->
        let (x, xs') = match xs with x::r -> (x,r) | [] -> (0,[]) in
        let (y, ys') = match ys with y::r -> (y,r) | [] -> (0,[]) in
        let z = match op with
          | "and" -> x land y | "or" -> x lor y | "xor" -> x lxor y
          | _ -> failwith "WS_BITWISE" in
        go (z :: acc) xs' ys' in
  ws_num_of_limbs_msb (go [] la lb);;

let rec ws_int_const_opt t =
  match t with
  | Comb(Const("int_of_num",_), n) when is_numeral n -> Some(dest_numeral n)
  | Comb(Const("int_neg",_), u) ->
      (match ws_int_const_opt u with Some k -> Some(Num.minus_num k) | None -> None)
  | Comb(Const("--",_), u) ->
      (match ws_int_const_opt u with Some k -> Some(Num.minus_num k) | None -> None)
  | _ -> None;;

(* Mutual exact evaluator over terms.  `lookup` returns the value of a
   leaf word (keyed by word term or &(val w) atom), a leaf bitval atom or an
   opaque integer/num atom. *)
let ws_eval_env lookup =
  let rec eval_word w =
    let bits = ws_word_bits w in
    if bits <= 0 then failwith "WS_WIDTH";
    let norm v = ws_norm_bits bits v in
    let leaf () =
      match lookup w with
      | Some v -> v
      | None ->
          (match lookup (ws_mk_val_atom w) with
           | Some v -> v
           | None -> failwith "WS_ATOM") in
    match w with
    | Comb(Const("word",_), Comb(Const("bitval",_), b)) ->
        (match lookup (ws_mk_bitval_atom b) with
         | Some v -> if Num.eq_num v ws_zero then ws_zero else ws_one
         | None -> norm (if eval_bool b then ws_one else ws_zero))
    | Comb(Const("word",_), n) -> norm (eval_num n)
    | Comb(Const("word_neg",_), x) -> norm (Num.minus_num (eval_word x))
    | Comb(Const("word_not",_), x) ->
        norm (Num.sub_num (ws_word_mask bits) (eval_word x))
    | Comb(Comb(Const("word_and",_),a),b) ->
        norm (ws_bitwise "and" (eval_word a) (eval_word b))
    | Comb(Comb(Const("word_or",_),a),b) ->
        norm (ws_bitwise "or" (eval_word a) (eval_word b))
    | Comb(Comb(Const("word_xor",_),a),b) ->
        norm (ws_bitwise "xor" (eval_word a) (eval_word b))
    | Comb(Comb(Const("word_add",_),a),b) ->
        norm (Num.add_num (eval_word a) (eval_word b))
    | Comb(Comb(Const("word_sub",_),a),b) ->
        norm (Num.sub_num (eval_word a) (eval_word b))
    | Comb(Comb(Const("word_mul",_),a),b) ->
        norm (Num.mult_num (eval_word a) (eval_word b))
    | Comb(Comb(Const("word_shl",_),x),k) ->
        let kk = Num.int_of_num (dest_numeral k) in
        let v = eval_word x in
        if kk <= 0 then norm v
        else if kk >= bits then ws_zero
        else norm (Num.mult_num v (ws_pow2 kk))
    | Comb(Comb(Const("word_ushr",_),x),k) ->
        let kk = Num.int_of_num (dest_numeral k) in
        let v = eval_word x in
        if kk <= 0 then norm v
        else if kk >= bits then ws_zero
        else norm (Num.quo_num v (ws_pow2 kk))
    | Comb(Comb(Const("word_subword",_),x),p) ->
        let (pt,lt) = dest_pair p in
        let pos = Num.int_of_num (dest_numeral pt)
        and len = Num.int_of_num (dest_numeral lt) in
        let v = eval_word x in
        if len <= 0 || pos < 0 then ws_zero
        else begin
          let q = Num.quo_num v (ws_pow2 pos) in
          norm (Num.mod_num q (ws_pow2 len))
        end
    | Comb(Comb(Const("word_join",_),h),l) ->
        let bl = ws_word_bits l in
        let vh = eval_word h and vl = eval_word l in
        norm (Num.add_num (Num.mult_num (ws_pow2 bl) vh) vl)
    | _ -> norm (leaf ())
  and eval_num n =
    match n with
    | Comb(Const("val",_), w) ->
        (match lookup (ws_mk_val_atom w) with
         | Some v -> v
         | None -> eval_word w)
    | Comb(Const("bitval",_), p) ->
        (match lookup (ws_mk_bitval_atom p) with
         | Some v -> v
         | None -> if eval_bool p then ws_one else ws_zero)
    | _ when is_numeral n -> dest_numeral n
    | _ ->
        (match lookup n with
         | Some v -> v
         | None ->
             (match n with
              | Comb(Comb(Const(nm,_),a),b) when type_of a = `:num` ->
                  let va = eval_num a and vb = eval_num b in
                  (match nm with
                   | "+" -> Num.add_num va vb
                   | "*" -> Num.mult_num va vb
                   | "-" -> Num.sub_num va vb
                   | "DIV" -> Num.quo_num va vb
                   | "MOD" -> ws_mod_nonneg va vb
                   | "EXP" -> Num.power_num va vb
                   | _ -> failwith "WS_NUM_OP")
              | _ -> failwith "WS_NUM_ATOM"))
  and eval_int i =
    match i with
    | Comb(Const("int_of_num",_), n) -> eval_num n
    | _ ->
        (match lookup i with
         | Some v -> v
         | None ->
             (match i with
              | Comb(Const("int_neg",_), a) -> Num.minus_num (eval_int a)
              | Comb(Const("--",_), a) -> Num.minus_num (eval_int a)
              | Comb(Comb(Const(nm,_),a),b) when type_of a = `:int` ->
                  let va = eval_int a and vb = eval_int b in
                  (match nm with
                   | "int_add" | "+" -> Num.add_num va vb
                   | "int_mul" | "*" -> Num.mult_num va vb
                   | "int_sub" | "-" -> Num.sub_num va vb
                   | _ -> failwith "WS_INT_OP")
              | _ -> failwith "WS_INT_ATOM"))
  and eval_bool p =
    match p with
    | Comb(Const("T",_), _) -> true
    | Comb(Const("F",_), _) -> false
    | Comb(Const("~",_), q) -> not (eval_bool q)
    | Comb(Const("not",_), q) -> not (eval_bool q)
    | Comb(Comb(Const("/\\",_),a),b) -> eval_bool a && eval_bool b
    | Comb(Comb(Const("\\/",_),a),b) -> eval_bool a || eval_bool b
    | Comb(Comb(Const("==>",_),a),b) -> (not (eval_bool a)) || eval_bool b
    | Comb(Comb(Const("<=>",_),a),b) -> eval_bool a = eval_bool b
    | Comb(Comb(Const("=",_),a),b) ->
        let ty = type_of a in
        if ty = `:bool` then eval_bool a = eval_bool b
        else if ws_is_word_type ty then Num.eq_num (eval_word a) (eval_word b)
        else if ty = `:num` then Num.eq_num (eval_num a) (eval_num b)
        else if ty = `:int` then Num.eq_num (eval_int a) (eval_int b)
        else failwith "WS_EQ_TYPE"
    | Comb(Comb(Const(nm,_),a),b) when
        (nm = "<=" || nm = "<" || nm = "int_le" || nm = "int_lt") &&
        (try type_of a = `:num` || type_of a = `:int` with _ -> false) ->
        let va = if type_of a = `:num` then eval_num a else eval_int a
        and vb = if type_of b = `:num` then eval_num b else eval_int b in
        (match nm with
         | "<=" | "int_le" -> Num.le_num va vb
         | "<" | "int_lt" -> Num.lt_num va vb
         | _ -> failwith "WS_BOOL_OP")
    | _ -> failwith "WS_BOOL"
  in
  (eval_word, eval_num, eval_int, eval_bool);;

let ws_eval_num_lookup lookup t =
  let (_,en,_,_) = ws_eval_env lookup in
  try Some (en t) with Failure _ -> None;;
let ws_eval_bool_lookup lookup t =
  let (_,_,_,eb) = ws_eval_env lookup in
  try Some (eb t) with Failure s -> (ws_eval_fail := s; None);;
let ws_eval_word_lookup lookup w =
  let (ew,_,_,_) = ws_eval_env lookup in
  try Some (ew w) with Failure _ -> None;;

let ws_make_term_index terms =
  let tbl = Hashtbl.create (max 16 (Array.length terms * 2)) in
  Array.iteri (fun i t ->
      let h = Hashtbl.hash_param 8 64 t in
      let prev = try Hashtbl.find tbl h with Not_found -> [] in
      Hashtbl.replace tbl h ((t,i) :: prev)) terms;
  fun t ->
    let h = Hashtbl.hash_param 8 64 t in
    let bucket = try Hashtbl.find tbl h with Not_found -> [] in
    let rec go = function
      | [] -> None
      | (u,i) :: rest -> if aconv u t then Some i else go rest in
    match go bucket with
    | Some _ as r -> r
    | None ->
        let rec linear i =
          if i >= Array.length terms then None
          else if aconv terms.(i) t then Some i
          else linear (i + 1) in
        linear 0;;

let ws_lookup_with_index atoms vals find t =
  match find t with
  | Some i -> vals.(i)
  | None ->
      let attempt a = match find a with Some i -> vals.(i) | None -> None in
      let ty = try type_of t with _ -> `:bool` in
      if ty = `:bool` then attempt (ws_mk_bitval_atom t)
      else if ws_is_word_type ty then attempt (ws_mk_val_atom t)
      else if ty = `:num` then attempt (mk_comb(`int_of_num:num->int`, t))
      else None;;

let ws_eval_lf_lookup lookup (xs,c) =
  List.fold_left (fun acc (a,k) ->
      match lookup a with
      | Some v -> Num.add_num acc (Num.mult_num k v)
      | None -> raise (Failure "WS_LF_LOOKUP")) c xs;;

let ws_envelope_violated lookup form lo hi =
  try
    let r = ws_eval_lf_lookup lookup form in
    not (Num.le_num lo r && Num.lt_num r hi)
  with Failure _ -> false;;

let ws_universe_frees atoms =
  Array.fold_left (fun acc a ->
      List.fold_left (fun acc v ->
          if List.exists (fun u -> aconv u v) acc then acc else v :: acc)
        acc (frees a)) [] atoms;;
let ws_term_relevant universe_frees t =
  let fs = frees t in
  fs = [] ||
  List.exists (fun v -> List.exists (fun u -> aconv u v) universe_frees) fs;;

(* Deterministic free value generation: boundary, structured carry and
   seeded Random.State values. *)
let ws_rand_num st bits =
  let chunk_bits = 30 in
  let base = Num.num_of_int (1 lsl chunk_bits) in
  let rec go acc need =
    if need <= 0 then acc
    else begin
      let raw = Random.State.bits st land 0x3fffffff in
      let acc' = Num.add_num (Num.mult_num acc base)
          (Num.num_of_int raw) in
      go acc' (need - chunk_bits)
    end in
  ws_norm_bits bits (go ws_zero bits);;

let ws_gen_word_value ~seed ~j ~bits ~st =
  let maxv = ws_word_mask bits in
  let norm v = ws_norm_bits bits v in
  match seed with
  | 0 -> ws_zero
  | 1 -> norm ws_one
  | 2 -> maxv
  | 3 -> norm (Num.num_of_int (j + 1))
  | 4 -> norm (Num.sub_num maxv (Num.num_of_int (j + 1)))
  | 5 -> if j mod 2 = 0 then ws_zero else maxv
  | 6 -> norm (Num.num_of_int ((j * 3 + 1) mod 17))
  | 7 -> norm (Num.num_of_int ((seed * 5 + j * 7 + 3) mod 29))
  | 8 -> norm (Num.mult_num (Num.num_of_int (j + 2))
                   (ws_pow2 (bits / 2)))
  | 9 -> norm (Num.sub_num (ws_pow2 bits) (ws_pow2 (bits / 2)))
  | _ -> ws_rand_num st bits;;

let ws_gen_bit_value ~seed ~j ~st =
  match seed with
  | 0 -> ws_zero
  | 1 -> ws_one
  | 2 -> if j mod 2 = 0 then ws_zero else ws_one
  | 3 -> if (j + 1) mod 2 = 0 then ws_zero else ws_one
  | _ -> if (Random.State.bits st land 1) = 0 then ws_zero else ws_one;;

let ws_class_concrete = 0;;
let ws_class_integer = 1;;
let ws_class_rational = 2;;
let ws_free_kind_word bits = (0, bits);;
let ws_free_kind_bit = (1, 1);;
let ws_free_kind_int = (2, 0);;
let ws_attempt_bad = 0;;
let ws_attempt_partial = 1;;
let ws_attempt_verify = 2;;
let ws_attempt_valid = 3;;
(* Results and batches are plain tuples so the inlined bridge source has no
   top-level type declaration (the emitter wraps it in a let-expression). *)
let ws_result_class r = let (c,_,_) = r in c;;
(* T11.152.3 witness-classification contract: `ws_class_concrete' is an     *)
(* evidence-gated class.  The classifier returns it ONLY when the caller     *)
(* supplied independently validated specification and semantic evidence:     *)
(* `premise_terms' is non-empty and every entry evaluates true, and          *)
(* `semantic_terms' is non-empty and every relevant entry evaluates true,    *)
(* in addition to integral values, satisfied equations/bounds and consistent *)
(* word/bit atom semantics.  Empty evidence lists (or a failed premise term) *)
(* never yield concrete: an integral assignment satisfying equations and     *)
(* bounds is classified `ws_class_integer' (linear/bound abstraction) and a  *)
(* rational-feasible non-integral assignment `ws_class_rational'; a failed   *)
(* premise term is refused (None) and a failed semantic term downgrades a    *)
(* concrete candidate to `ws_class_integer'.  Concrete therefore means       *)
(* independently validated semantics + specification premises, not merely    *)
(* word-semantics consistency.                                               *)
let ws_result_atoms r = let (_,a,_) = r in a;;
let ws_result_vals r = let (_,_,v) = r in v;;
let ws_batch_valid b = let (x,_,_,_,_,_,_,_,_,_) = b in x;;
let ws_batch_concrete b = let (_,x,_,_,_,_,_,_,_,_) = b in x;;
let ws_batch_integer b = let (_,_,x,_,_,_,_,_,_,_) = b in x;;
let ws_batch_rational b = let (_,_,_,x,_,_,_,_,_,_) = b in x;;
let ws_batch_rejected_bad b = let (_,_,_,_,x,_,_,_,_,_) = b in x;;
let ws_batch_rejected_partial b = let (_,_,_,_,_,x,_,_,_,_) = b in x;;
let ws_batch_rejected_verify b = let (_,_,_,_,_,_,x,_,_,_) = b in x;;
let ws_batch_rejected_semantic b = let (_,_,_,_,_,_,_,x,_,_) = b in x;;
let ws_batch_calls b = let (_,_,_,_,_,_,_,_,x,_) = b in x;;
let ws_batch_attempts b = let (_,_,_,_,_,_,_,_,_,x) = b in x;;
let ws_empty_batch = ([], 0, 0, 0, 0, 0, 0, 0, 0, 0);;
let ws_rref_reason = ref "";;
let ws_fail_info = ref "";;
let ws_short_term t =
  let s = string_of_term t in
  if String.length s <= 140 then s else String.sub s 0 140 ^ "...";;

let ws_exact_div num k =
  if Num.eq_num k ws_zero then None else
  let q = Num.div_num num k in
  if Num.is_integer_num q then Some q else None;;

let ws_parse_product_rule atoms find_idx t =
  let val_atom_idx tm =
    match ws_dest_val_word_atom tm with
    | Some _ -> find_idx tm
    | None -> None in
  let parse_prod tm =
    match tm with
    | Comb(Comb(Const("int_mul",_),a),b) ->
        (match val_atom_idx a, val_atom_idx b with
         | Some ia, Some ib -> Some(ia,ib)
         | _ -> None)
    | _ -> None in
  let parse_scaled tm =
    match tm with
    | Comb(Comb(Const("int_add",_), a), b) ->
        let run_side s other =
          match s with
          | Comb(Comb(Const("int_mul",_),c),h) ->
              (match ws_int_const_opt c, val_atom_idx h, val_atom_idx other with
               | Some k, Some ih, Some il when Num.gt_num k ws_zero ->
                   Some(k, ih, il)
               | _ -> None)
          | _ -> None in
        (match run_side a b with
         | Some _ as r -> r
         | None -> run_side b a)
    | _ -> None in
  let parse_eq t =
    if not (is_eq t) || type_of (lhand t) <> `:int` then None else
    let (l,r) = dest_eq t in
    let orient l r =
      match parse_scaled l, parse_prod r with
      | Some(k,ih,il), Some(iu,iv) -> Some(k,ih,il,iu,iv)
      | _ -> None in
    match orient l r with
    | Some _ as x -> x
    | None -> orient r l in
  parse_eq t;;

let ws_choose_free_value ~seed ~j ~kind ~lo ~hi ~st ~rational =
  let (ktag, kbits) = kind in
  let raw =
    match ktag with
    | 0 ->
        (* small structured value (bounded search, not full-width random) so
           exact RREF completions stay integral and inside table bounds *more* *)
        let pats = [0; 1; 2; 3; 5; 7; 11; 13] in
        let v = List.nth pats ((seed + 3 * j) mod List.length pats) in
        ws_norm_bits kbits (Num.num_of_int v)
    | 1 -> if ((seed + j) mod 2) = 0 then ws_zero else ws_one
    | _ ->
        let s = seed + j in
        (match lo, hi with
         | Some l, Some h when Num.eq_num l h -> l
         | _ -> Num.num_of_int (s mod 17)) in
  let within v =
    (match lo with Some l -> Num.le_num l v | None -> true) &&
    (match hi with Some h -> Num.le_num v h | None -> true) in
  let clamp v =
    let v = match lo with Some l when Num.lt_num v l -> l | _ -> v in
    let v = match hi with Some h when Num.gt_num v h -> h | _ -> v in v in
  let base = if within raw then raw else clamp raw in
  if rational && seed mod 2 = 1 then begin
    let half = Num.div_num ws_one (Num.num_of_int 2) in
    let c1 = Num.add_num base half in
    if within c1 then c1
    else begin
      let c2 = Num.sub_num base half in
      if within c2 then c2 else base
    end
  end else base;;

(* ------------------------------------------------------------------------- *)
(* T11.152.1: bound-aware integral completion for the shared RREF solver.    *)
(*                                                                           *)
(* After exact rational Gauss-Jordan reduction the unresolved variables are  *)
(* affine in the free coordinates z: x = x0 + N z.  The atom bounds become   *)
(* coupled linear constraints on z, solved here in explicitly separated     *)
(* stages:                                                                   *)
(*   1. rational feasibility: exact rational polyhedron restricted to a     *)
(*      bounded-size LP in the bridge's existing exact Phase-I simplex      *)
(*      through the shared hook ws_feasible_hook (no second simplex);       *)
(*   2. integer-abstraction feasibility (rational=false): gcd/divisibility  *)
(*      (Hermite-style) lattice reduction of the pivot-integrality          *)
(*      congruences, then a bounded deterministic integer search using      *)
(*      structured candidates near the rational point and bounded branch-   *)
(*      and-bound over the exact LP oracle;                                  *)
(*   3. concrete semantic feasibility is NOT decided here; the shared       *)
(*      classifier ws_classify_assignment remains the sole judge.           *)
(* All stages are exact rational/integer arithmetic, deterministic, capped  *)
(* and generic.  Hook contract: (tag, point option), where tag 0 means      *)
(* proven infeasible, tag 1 means exact feasible nonnegative point, and     *)
(* tag 2 means unavailable/capped/failed (never reported as infeasible).    *)
(* ------------------------------------------------------------------------- *)

let ws_rref_lp_max_free = 24;;
let ws_rref_lp_max_unresolved = 96;;
let ws_rref_lp_max_rows = 192;;
let ws_rref_lp_max_cols = 384;;
let ws_rref_int_candidate_cap = 64;;
let ws_rref_bnb_node_cap = 64;;

(* Deterministic bounded fallback when no bridge simplex hook is installed: *)
(* only the trivially verifiable zero point is accepted; otherwise the      *)
(* result is undecided (tag 2), never a false infeasibility.                *)
let ws_feasible_fallback matrix rhs ncols =
  let m = Array.length matrix in
  if Array.length rhs <> m then (2, None)
  else begin
    let all_zero = ref true in
    for i = 0 to m - 1 do
      if not (Num.eq_num rhs.(i) ws_zero) then all_zero := false
    done;
    if !all_zero && ncols >= 0 then
      (1, Some (Array.make ncols ws_zero))
    else (2, None)
  end;;
let ws_feasible_hook = ref ws_feasible_fallback;;

let ws_int_abs a =
  if Num.lt_num a ws_zero then Num.minus_num a else a;;
let ws_int_floor_div a b =
  Num.floor_num (Num.div_num a b);;
let ws_int_mod a b =
  let q = ws_int_floor_div a b in
  Num.sub_num a (Num.mult_num q b);;
let ws_int_gcd a b =
  let rec go x y =
    if Num.eq_num y ws_zero then ws_int_abs x
    else go y (ws_int_mod x y) in
  go (ws_int_abs a) (ws_int_abs b);;
let ws_int_lcm a b =
  let a = ws_int_abs a and b = ws_int_abs b in
  if Num.eq_num a ws_zero || Num.eq_num b ws_zero then ws_zero
  else Num.mult_num (Num.div_num a (ws_int_gcd a b)) b;;
let ws_int_egcd a b =
  let aa = ws_int_abs a and bb = ws_int_abs b in
  let rec go old_r r old_s s old_t t =
    if Num.eq_num r ws_zero then (old_r, old_s, old_t)
    else begin
      let q = ws_int_floor_div old_r r in
      go r (Num.sub_num old_r (Num.mult_num q r))
         s (Num.sub_num old_s (Num.mult_num q s))
         t (Num.sub_num old_t (Num.mult_num q t))
    end in
  let (g, s, t) = go aa bb ws_one ws_zero ws_zero ws_one in
  let s = if Num.lt_num a ws_zero then Num.minus_num s else s in
  let t = if Num.lt_num b ws_zero then Num.minus_num t else t in
  (g, s, t);;

(* Column-wise unimodular reduction of a row vector against the integer     *)
(* lattice basis T: after the call the row a*T is (g,0,...,0) with g >= 0.  *)
(* This is the gcd/divisibility (Hermite-style) transform used to turn      *)
(* pivot-integrality congruences into coordinate congruences.              *)
let ws_row_reduce_columns a T =
  let k = Array.length a in
  let cur = Array.copy a in
  for i = 1 to k - 1 do
    let y = cur.(i) in
    if not (Num.eq_num y ws_zero) then begin
      let x = cur.(0) in
      let (g, p, q) = ws_int_egcd x y in
      if not (Num.eq_num g ws_zero) then begin
        let a12 = Num.minus_num (Num.div_num y g) in
        let a22 = Num.div_num x g in
        for r = 0 to k - 1 do
          let u0 = T.(r).(0) and ui = T.(r).(i) in
          T.(r).(0) <-
            Num.add_num (Num.mult_num p u0) (Num.mult_num q ui);
          T.(r).(i) <-
            Num.add_num (Num.mult_num a12 u0) (Num.mult_num a22 ui)
        done;
        cur.(0) <- g;
        cur.(i) <- ws_zero
      end
    end
  done;
  if not (Num.eq_num cur.(0) ws_zero) && Num.lt_num cur.(0) ws_zero then begin
    for r = 0 to k - 1 do T.(r).(0) <- Num.minus_num T.(r).(0) done;
    cur.(0) <- Num.minus_num cur.(0)
  end;
  cur.(0);;

(* Exact rational solve of T q = b for a k x k matrix T. *)
let ws_solve_linear T b =
  let k = Array.length T in
  let a = Array.init k (fun i ->
      let row = Array.make (k + 1) ws_zero in
      for j = 0 to k - 1 do row.(j) <- T.(i).(j) done;
      row.(k) <- b.(i);
      row) in
  let ok = ref true in
  for col = 0 to k - 1 do
    if !ok then begin
      let pivr = ref (-1) in
      let r = ref col in
      while !r < k && !pivr < 0 do
        if not (Num.eq_num a.(!r).(col) ws_zero) then pivr := !r
        else incr r
      done;
      if !pivr < 0 then ok := false
      else begin
        let pr = !pivr in
        if pr <> col then begin
          let tmp = a.(col) in a.(col) <- a.(pr); a.(pr) <- tmp
        end;
        let pv = a.(col).(col) in
        let inv = Num.div_num ws_one pv in
        for j = col to k do
          a.(col).(j) <- Num.mult_num a.(col).(j) inv
        done;
        for r2 = 0 to k - 1 do
          if r2 <> col && not (Num.eq_num a.(r2).(col) ws_zero) then begin
            let f = a.(r2).(col) in
            for j = col to k do
              a.(r2).(j) <-
                Num.sub_num a.(r2).(j) (Num.mult_num f a.(col).(j))
            done
          end
        done
      end
    end
  done;
  if not !ok then None
  else Some (Array.init k (fun i -> a.(i).(k)));;

(* Integer/bounds validation identical to the shared completion's existing  *)
(* acceptance test (integrality when rational=false, plus all atom bounds). *)
let ws_rref_validate eff_bounds vals ~rational ~natoms =
  let ok = ref true and ok_int = ref true and ok_bounds = ref true in
  for i = 0 to natoms - 1 do
    match vals.(i) with
    | None -> ok := false; ok_int := false; ok_bounds := false
    | Some v ->
        if not rational && not (Num.is_integer_num v) then begin
          ok := false; ok_int := false
        end;
        let (lo, hi) = eff_bounds.(i) in
        if (match lo with Some l -> Num.lt_num v l | None -> false) ||
           (match hi with Some h -> Num.gt_num v h | None -> false)
        then begin ok := false; ok_bounds := false end
  done;
  (!ok, !ok_int, !ok_bounds);;

(* Convert linear bound constraints on affine variables v into the exact    *)
(* LP form A w = b, w >= 0 of the existing bridge simplex: each variable    *)
(* v_j = w_j^+ - w_j^- (free split) and each inequality has its own slack.  *)
(* A constraint tuple is (row coefficients on v, bound on row*v, is_lower). *)
let ws_lp_build nvars constraints =
  let nrows = List.length constraints in
  let ncols = 2 * nvars + nrows in
  let matrix = Array.make nrows [||] in
  let rhs = Array.make nrows ws_zero in
  let idx = ref 0 in
  List.iter (fun (coeff, bound, is_lower) ->
      let row = Array.make ncols ws_zero in
      for j = 0 to nvars - 1 do
        let a = coeff.(j) in
        if not (Num.eq_num a ws_zero) then begin
          row.(2 * j) <- a;
          row.(2 * j + 1) <- Num.minus_num a
        end
      done;
      let slack = 2 * nvars + !idx in
      row.(slack) <-
        if is_lower then Num.minus_num ws_one else ws_one;
      rhs.(!idx) <- bound;
      matrix.(!idx) <- row;
      incr idx) constraints;
  (matrix, rhs, ncols);;

let ws_lp_solve nvars constraints =
  let (matrix, rhs, ncols) = ws_lp_build nvars constraints in
  let (tag, wopt) =
    try !ws_feasible_hook matrix rhs ncols
    with _ -> (2, None) in
  if tag = 1 then begin
    match wopt with
    | Some w when Array.length w = ncols ->
        let okv = ref true in
        for j = 0 to ncols - 1 do
          if Num.lt_num w.(j) ws_zero then okv := false
        done;
        if not !okv then (2, None)
        else begin
          let v = Array.make nvars ws_zero in
          for j = 0 to nvars - 1 do
            v.(j) <- Num.sub_num w.(2 * j) w.(2 * j + 1)
          done;
          (1, Some v)
        end
    | _ -> (2, None)
  end else if tag = 0 then (0, None)
  else (2, None);;

let ws_affine_constraints nvars ncons eff_bounds us_arr base coeff =
  let acc = ref [] in
  for p = ncons - 1 downto 0 do
    let i = us_arr.(p) in
    let (lo, hi) = eff_bounds.(i) in
    let bp = base.(p) and cp = coeff.(p) in
    (match hi with
     | Some h -> acc := (cp, Num.sub_num h bp, false) :: !acc
     | None -> ());
    (match lo with
     | Some l -> acc := (cp, Num.sub_num l bp, true) :: !acc
     | None -> ())
  done;
  !acc;;

let ws_affine_eval base coeff v =
  let ncons = Array.length base in
  let nvars = Array.length v in
  let x = Array.make ncons ws_zero in
  for p = 0 to ncons - 1 do
    let s = ref base.(p) in
    let row = coeff.(p) in
    for j = 0 to nvars - 1 do
      let a = row.(j) in
      if not (Num.eq_num a ws_zero) && not (Num.eq_num v.(j) ws_zero) then
        s := Num.add_num !s (Num.mult_num a v.(j))
    done;
    x.(p) <- !s
  done;
  x;;

let ws_round_half_up v =
  let f = Num.floor_num v in
  let frac = Num.sub_num v f in
  let half = Num.div_num ws_one ws_two in
  if Num.lt_num frac half then f else Num.add_num f ws_one;;
let ws_vec_equal a b =
  let k = Array.length a in
  let ok = ref (k = Array.length b) in
  if !ok then
    for j = 0 to k - 1 do
      if not (Num.eq_num a.(j) b.(j)) then ok := false
    done;
  !ok;;

(* Deterministic structured integer candidates near a rational point. *)
let ws_rref_int_candidates qrat =
  let k = Array.length qrat in
  let fl = Array.map Num.floor_num qrat in
  let ce = Array.map (fun v ->
      let f = Num.floor_num v in
      if Num.is_integer_num v then f else Num.add_num f ws_one) qrat in
  let rd = Array.map ws_round_half_up qrat in
  let out = ref [] and count = ref 0 in
  let push q =
    if !count < ws_rref_int_candidate_cap then begin
      let dup = List.exists (fun u -> ws_vec_equal u q) !out in
      if not dup then begin out := q :: !out; incr count end
    end in
  push (Array.copy rd);
  push (Array.copy fl);
  push (Array.copy ce);
  push (Array.make k ws_zero);
  for j = 0 to k - 1 do
    let base = Array.copy rd in
    let q = Array.copy base in q.(j) <- Num.sub_num fl.(j) ws_one; push q;
    let q = Array.copy base in q.(j) <- fl.(j); push q;
    let q = Array.copy base in q.(j) <- ce.(j); push q;
    let q = Array.copy base in q.(j) <- Num.add_num ce.(j) ws_one; push q;
    let q = Array.copy base in q.(j) <- Num.add_num rd.(j) ws_one; push q;
    let q = Array.copy base in q.(j) <- Num.sub_num rd.(j) ws_one; push q
  done;
  if k <= 8 && (1 lsl k) <= ws_rref_int_candidate_cap then begin
    let total = 1 lsl k in
    for mask = 0 to total - 1 do
      let q = Array.init k (fun j ->
          if (mask lsr j) land 1 = 1 then ce.(j) else fl.(j)) in
      push q
    done
  end;
  List.rev !out;;

let ws_rref_bound_repair eff_bounds vals us_arr coeff rhs pivots piv
    ~rational ~natoms =
  let m = Array.length us_arr in
  let free_count = ref 0 in
  for j = 0 to m - 1 do
    if not piv.(j) then incr free_count
  done;
  let k = !free_count in
  if k > ws_rref_lp_max_free || m > ws_rref_lp_max_unresolved then
    (None, "reject_lp_cap")
  else begin
    let free_arr = Array.make k 0 in
    let fpos = Array.make m (-1) in
    let next = ref 0 in
    for j = 0 to m - 1 do
      if not piv.(j) then begin
        free_arr.(!next) <- j;
        fpos.(j) <- !next;
        incr next
      end
    done;
    let prow = Array.make m (-1) in
    List.iter (fun (col, row) -> prow.(col) <- row) pivots;
    let x0 = Array.make m ws_zero in
    let narr = Array.init m (fun _ -> Array.make k ws_zero) in
    for j = 0 to m - 1 do
      if piv.(j) then begin
        let r = prow.(j) in
        x0.(j) <- rhs.(r);
        let row = coeff.(r) in
        let nj = narr.(j) in
        for t = 0 to k - 1 do
          let c = row.(free_arr.(t)) in
          nj.(t) <- if Num.eq_num c ws_zero then ws_zero else Num.minus_num c
        done
      end else begin
        let t = fpos.(j) in
        if t >= 0 then narr.(j).(t) <- ws_one
      end
    done;
    let fixed_bad_int = ref false and fixed_bad_bounds = ref false in
    for i = 0 to natoms - 1 do
      match vals.(i) with
      | None -> ()
      | Some v ->
          if not rational && not (Num.is_integer_num v) then
            fixed_bad_int := true;
          let (lo, hi) = eff_bounds.(i) in
          if (match lo with Some l -> Num.lt_num v l | None -> false) ||
             (match hi with Some h -> Num.gt_num v h | None -> false)
          then fixed_bad_bounds := true
    done;
    if !fixed_bad_int then (None, "reject_nonint")
    else if !fixed_bad_bounds then (None, "reject_bounds")
    else begin
      let accept x =
        let vals' = Array.copy vals in
        for p = 0 to m - 1 do vals'.(us_arr.(p)) <- Some x.(p) done;
        let (ok, ok_int, ok_bounds) =
          ws_rref_validate eff_bounds vals' ~rational ~natoms in
        if ok then (Some vals', "ok")
        else if not ok_int then (None, "reject_nonint")
        else if not ok_bounds then (None, "reject_bounds")
        else (None, "reject") in
      let constraints = ws_affine_constraints k m eff_bounds us_arr x0 narr in
      let nrows = List.length constraints in
      if nrows > ws_rref_lp_max_rows || 2 * k + nrows > ws_rref_lp_max_cols then
        (None, "reject_lp_cap")
      else begin
        let (tag, zopt) = ws_lp_solve k constraints in
        if tag = 0 then (None, "reject_bounds")
        else if tag <> 1 then (None, "reject_lp_solver")
        else match zopt with
        | None -> (None, "reject_lp_solver")
        | Some zrat ->
            let xrat = ws_affine_eval x0 narr zrat in
            if rational || k = 0 then accept xrat
            else begin
              let z_base = Array.make k ws_zero in
              let T = Array.init k (fun i ->
                  Array.init k (fun j ->
                      if i = j then ws_one else ws_zero)) in
              let lat_bad = ref false in
              List.iter (fun (col, row) ->
                  if not !lat_bad then begin
                    let x0c = rhs.(row) in
                    let rowc = coeff.(row) in
                    let nrow = Array.make k ws_zero in
                    let den = ref ws_one in
                    let add_den q =
                      let (_, d) = numdom q in
                      den := ws_int_lcm !den d in
                    add_den x0c;
                    for t = 0 to k - 1 do
                      let c = rowc.(free_arr.(t)) in
                      let nc =
                        if Num.eq_num c ws_zero then ws_zero
                        else Num.minus_num c in
                      nrow.(t) <- nc;
                      add_den nc
                    done;
                    let d = !den in
                    if not (Num.eq_num d ws_one) then begin
                      let aa = Array.init k (fun t ->
                          Num.mult_num nrow.(t) d) in
                      let bb = Num.mult_num x0c d in
                      let aq = Array.make k ws_zero in
                      for j = 0 to k - 1 do
                        let s = ref ws_zero in
                        for i = 0 to k - 1 do
                          let ai = aa.(i) in
                          if not (Num.eq_num ai ws_zero) then
                            s := Num.add_num !s
                              (Num.mult_num ai T.(i).(j))
                        done;
                        aq.(j) <- !s
                      done;
                      let cq = ref bb in
                      for i = 0 to k - 1 do
                        let ai = aa.(i) in
                        if not (Num.eq_num ai ws_zero) &&
                           not (Num.eq_num z_base.(i) ws_zero) then
                          cq := Num.add_num !cq
                            (Num.mult_num ai z_base.(i))
                      done;
                      let cq = !cq in
                      let g0 = ref ws_zero in
                      for j = 0 to k - 1 do
                        g0 := ws_int_gcd !g0 aq.(j)
                      done;
                      if Num.eq_num !g0 ws_zero then begin
                        if not (Num.eq_num (ws_int_mod cq d) ws_zero) then
                          lat_bad := true
                      end else begin
                        let g = ws_row_reduce_columns aq T in
                        let gg = ws_int_gcd g d in
                        if not (Num.eq_num (ws_int_mod cq gg) ws_zero) then
                          lat_bad := true
                        else begin
                          let gp = Num.div_num g gg in
                          let dp = Num.div_num d gg in
                          let cp = ws_int_floor_div cq gg in
                          let (rr, step) =
                            if Num.eq_num dp ws_one then (ws_zero, ws_one)
                            else begin
                              let (_, s, _) = ws_int_egcd gp dp in
                              let inv = ws_int_mod s dp in
                              let rr = ws_int_mod
                                  (Num.mult_num (Num.minus_num cp) inv) dp in
                              (rr, dp)
                            end in
                          if not (Num.eq_num rr ws_zero) then
                            for i = 0 to k - 1 do
                              z_base.(i) <- Num.add_num z_base.(i)
                                (Num.mult_num rr T.(i).(0))
                            done;
                          if not (Num.eq_num step ws_one) then
                            for i = 0 to k - 1 do
                              T.(i).(0) <- Num.mult_num T.(i).(0) step
                            done
                        end
                      end
                    end
                  end) pivots;
              if !lat_bad then (None, "reject_nonint")
              else begin
                let X0 = Array.make m ws_zero in
                let M = Array.init m (fun _ -> Array.make k ws_zero) in
                for p = 0 to m - 1 do
                  let bp = ref x0.(p) in
                  let mp = M.(p) in
                  let np = narr.(p) in
                  for t = 0 to k - 1 do
                    let npt = np.(t) in
                    if not (Num.eq_num npt ws_zero) then begin
                      if not (Num.eq_num z_base.(t) ws_zero) then
                        bp := Num.add_num !bp
                          (Num.mult_num npt z_base.(t));
                      for j = 0 to k - 1 do
                        let tij = T.(t).(j) in
                        if not (Num.eq_num tij ws_zero) then
                          mp.(j) <- Num.add_num mp.(j)
                            (Num.mult_num npt tij)
                      done
                    end
                  done;
                  X0.(p) <- !bp
                done;
                let qcons =
                  ws_affine_constraints k m eff_bounds us_arr X0 M in
                let zb = Array.init k (fun t ->
                    Num.sub_num zrat.(t) z_base.(t)) in
                match ws_solve_linear T zb with
                | None -> (None, "reject")
                | Some qrat ->
                    let cand_ok q =
                      let x = ws_affine_eval X0 M q in
                      let vals' = Array.copy vals in
                      for p = 0 to m - 1 do
                        vals'.(us_arr.(p)) <- Some x.(p)
                      done;
                      let (ok, _, _) =
                        ws_rref_validate eff_bounds vals' ~rational ~natoms in
                      if ok then Some vals' else None in
                    let found = ref None in
                    let rec try_cands = function
                      | [] -> ()
                      | q :: rest ->
                          (match cand_ok q with
                           | Some v -> found := Some v
                           | None -> try_cands rest) in
                    try_cands (ws_rref_int_candidates qrat);
                    if !found <> None then
                      (match !found with
                       | Some v -> (Some v, "ok")
                       | None -> (None, "reject"))
                    else begin
                      let stack = ref [[]] in
                      let nodes = ref 0 in
                      let result = ref None in
                      let fail = ref "" in
                      let running = ref true in
                      while !running do
                        if !result <> None || !fail <> "" then
                          running := false
                        else match !stack with
                        | [] -> running := false
                        | branch :: rest ->
                            stack := rest;
                            incr nodes;
                            if !nodes > ws_rref_bnb_node_cap then
                              fail := "reject_int_cap"
                            else begin
                              let allcons = qcons @ branch in
                              let nrows2 = List.length allcons in
                              if nrows2 > ws_rref_lp_max_rows ||
                                 2 * k + nrows2 > ws_rref_lp_max_cols then
                                fail := "reject_int_cap"
                              else begin
                                let (tag2, qopt) = ws_lp_solve k allcons in
                                if tag2 = 0 then ()
                                else if tag2 <> 1 then
                                  fail := "reject_lp_solver"
                                else match qopt with
                                | None -> fail := "reject_lp_solver"
                                | Some q ->
                                    let all_int = ref true in
                                    for j = 0 to k - 1 do
                                      if not (Num.is_integer_num q.(j)) then
                                        all_int := false
                                    done;
                                    if !all_int then begin
                                      match cand_ok q with
                                      | Some v -> result := Some v
                                      | None -> fail := "reject"
                                    end else begin
                                      let jj = ref 0 in
                                      while !jj < k &&
                                            Num.is_integer_num q.(!jj) do
                                        incr jj
                                      done;
                                      let j = !jj in
                                      let f = Num.floor_num q.(j) in
                                      let c_row = Array.make k ws_zero in
                                      c_row.(j) <- ws_one;
                                      let left =
                                        (c_row, f, false) :: branch in
                                      let right =
                                        (Array.copy c_row,
                                         Num.add_num f ws_one, true) :: branch in
                                      stack := right :: left :: !stack
                                    end
                              end
                            end
                      done;
                      if !fail <> "" then (None, !fail)
                      else match !result with
                      | Some v -> (Some v, "ok")
                      | None -> (None, "reject_nonint")
                    end
              end
            end
      end
    end
  end;;

let ws_rref_complete ?(zero_free = false) atoms row_contrib eff_bounds vals ~rational ~seed =
  let natoms = Array.length atoms in
  let us = ref [] in
  for i = natoms - 1 downto 0 do
    if vals.(i) = None then us := i :: !us done;
  let us = !us in
  let m = List.length us in
  if m = 0 then (ws_rref_reason := "complete"; Some vals) else begin
    let us_arr = Array.of_list us in
    let mpos = Array.make natoms (-1) in
    Array.iteri (fun k i -> mpos.(i) <- k) us_arr;
    let eqs = ref [] and inconsistent = ref false in
    Array.iter (fun (c0, terms) ->
        let coeffs = Array.make (m + 1) ws_zero in
        let known = ref c0 in
        List.iter (fun (i,k) ->
            match vals.(i) with
            | Some v -> known := Num.add_num !known (Num.mult_num k v)
            | None ->
                let p = mpos.(i) in
                if p >= 0 then coeffs.(p) <- Num.add_num coeffs.(p) k
                else inconsistent := true) terms;
        coeffs.(m) <- Num.minus_num !known;
        let any = ref false in
        for j = 0 to m - 1 do
          if not (Num.eq_num coeffs.(j) ws_zero) then any := true done;
        if !any then eqs := coeffs :: !eqs
        else if not (Num.eq_num coeffs.(m) ws_zero) then
          inconsistent := true) row_contrib;
    if !inconsistent then (ws_rref_reason := "inconsistent"; None) else begin
      let mat = Array.of_list (List.rev !eqs) in
      let nr = Array.length mat in
      let pivots = ref [] and prow = ref 0 in
      let used_col = Array.make m false in
      let still = ref true in
      while !still && !prow < nr do
        let found_r = ref (-1) and found_c = ref (-1) in
        (* Deterministic pivot preference: first unit-magnitude entry over
           the remaining columns/rows, so integer free choices keep integer
           pivots whenever a unit pivot exists; otherwise fall back to the
           first nonzero column.  The reduction is still exact rational
           Gauss-Jordan over the same rows. *)
        let c = ref 0 in
        while !c < m && !found_c < 0 do
          if not used_col.(!c) then begin
            let r = ref !prow in
            while !r < nr && !found_r < 0 do
              if Num.eq_num (Num.abs_num mat.(!r).(!c)) ws_one then
                found_r := !r
              else incr r
            done;
            if !found_r >= 0 then found_c := !c
          end;
          incr c
        done;
        if !found_c < 0 then begin
          let c = ref 0 in
          while !c < m && !found_c < 0 do
            if not used_col.(!c) then begin
              let r = ref !prow in
              while !r < nr && !found_r < 0 do
                if not (Num.eq_num mat.(!r).(!c) ws_zero) then
                  found_r := !r
                else incr r
              done;
              if !found_r >= 0 then found_c := !c
            end;
            incr c
          done
        end;
        if !found_c < 0 then still := false
        else begin
          let col = !found_c and r = !found_r in
          used_col.(col) <- true;
          if r <> !prow then begin
            let tmp = mat.(!prow) in
            mat.(!prow) <- mat.(r); mat.(r) <- tmp
          end;
          let pv = mat.(!prow).(col) in
          let inv = Num.div_num ws_one pv in
          for j = 0 to m do
            mat.(!prow).(j) <- Num.mult_num mat.(!prow).(j) inv done;
          for r2 = 0 to nr - 1 do
            if r2 <> !prow && not (Num.eq_num mat.(r2).(col) ws_zero) then begin
              let f = mat.(r2).(col) in
              for j = 0 to m do
                mat.(r2).(j) <-
                  Num.sub_num mat.(r2).(j)
                    (Num.mult_num f mat.(!prow).(j))
              done
            end
          done;
          pivots := (col, !prow) :: !pivots;
          incr prow
        end
      done;
      let bad = ref false in
      for r = 0 to nr - 1 do
        let allz = ref true in
        for j = 0 to m - 1 do
          if not (Num.eq_num mat.(r).(j) ws_zero) then allz := false done;
        if !allz && not (Num.eq_num mat.(r).(m) ws_zero) then bad := true
      done;
      if !bad then (ws_rref_reason := "rowbad"; None) else begin
        let vals' = Array.copy vals in
        let piv = Array.make m false in
        List.iter (fun (c,_) -> piv.(c) <- true) !pivots;
        let st = Random.State.make [| 7919 + seed |] in
        for j = 0 to m - 1 do
          if not piv.(j) then begin
            let i = us_arr.(j) in
            let (lo, hi) = eff_bounds.(i) in
            let kind =
              match ws_dest_val_word_atom atoms.(i) with
              | Some w -> ws_free_kind_word (ws_word_bits w)
              | None ->
                  (match ws_dest_bitval_atom atoms.(i) with
                   | Some _ -> ws_free_kind_bit | None -> ws_free_kind_int) in
            let v =
              if zero_free then begin
                let base = ws_zero in
                let v = match lo with
                  | Some l when Num.lt_num base l -> l | _ -> base in
                match hi with
                | Some h when Num.gt_num v h -> h | _ -> v
              end else
                ws_choose_free_value ~seed ~j ~kind ~lo ~hi ~st ~rational in
            vals'.(i) <- Some v
          end
        done;
        List.iter (fun (col,row) ->
            let i = us_arr.(col) in
            let rhs = ref mat.(row).(m) in
            for j = 0 to m - 1 do
              if not piv.(j) then begin
                let c = mat.(row).(j) in
                if not (Num.eq_num c ws_zero) then begin
                  let jv =
                    match vals'.(us_arr.(j)) with
                    | Some v -> v | None -> failwith "WS_RREF_FREE" in
                  rhs := Num.sub_num !rhs (Num.mult_num c jv)
                end
              end
            done;
            vals'.(i) <- Some !rhs) (List.rev !pivots);
        let ok = ref true and ok_int = ref true and ok_bounds = ref true in
        for i = 0 to natoms - 1 do
          match vals'.(i) with
          | None -> ok := false; ok_int := false; ok_bounds := false
          | Some v ->
              if not rational && not (Num.is_integer_num v) then begin
                ok := false; ok_int := false
              end;
              let (lo,hi) = eff_bounds.(i) in
              if (match lo with Some l -> Num.lt_num v l | None -> false) ||
                 (match hi with Some h -> Num.gt_num v h | None -> false)
              then begin ok := false; ok_bounds := false end
        done;
        if !ok then (ws_rref_reason := "ok"; Some vals')
        else begin
          (* T11.152.1: the heuristic free-variable choice was rejected.
             Attempt bound-aware rational/integral completion while keeping
             every accepted heuristic result byte-identical; the helper
             reports the honest rejection reason when no repair exists. *)
          let nfree = ref 0 in
          for j = 0 to m - 1 do
            if not piv.(j) then incr nfree
          done;
          if m > ws_rref_lp_max_unresolved ||
             !nfree > ws_rref_lp_max_free then begin
            ws_rref_reason := "reject_lp_cap";
            None
          end else begin
            let nr = Array.length mat in
            let coeff =
              Array.init nr (fun r ->
                  Array.init m (fun j -> mat.(r).(j))) in
            let rhs = Array.init nr (fun r -> mat.(r).(m)) in
            let (repaired, reason) =
              ws_rref_bound_repair eff_bounds vals us_arr coeff rhs
                (List.rev !pivots) piv ~rational ~natoms in
            (match repaired with
             | Some vf -> ws_rref_reason := "ok"; Some vf
             | None -> ws_rref_reason := reason; None)
          end
        end
      end
    end
  end;;

(* ------------------------------------------------------------------------- *)
(* T11.150.1: exact sparse rational linear algebra over unresolved atoms and *)
(* invariant affine relationship recovery.  Generic: only atom terms, exact *)
(* rational row forms and bounds are inspected; no task, modulus literal,   *)
(* register name or atom identifier appears here.                           *)
(*                                                                           *)
(* For a consistent affine system A_U x_U = b - A_K x_K (K substituted by   *)
(* fixed values), g^T x_U is uniquely determined on the rational solution   *)
(* space iff g lies in the row space of A_U.  Integral identities are        *)
(* installed only when the primitive integer form has an integer constant; *)
(* a non-integral constant is recorded as a rational-only consequence (and  *)
(* witnesses integral infeasibility), never as an integer identity.         *)
(* ------------------------------------------------------------------------- *)

let ws_sparse_coeff v i =
  let rec go = function
    | [] -> ws_zero
    | (j,k) :: rest ->
        if j = i then k else if j > i then ws_zero else go rest
  in go v;;

let ws_sparse_addc acc i k =
  if Num.eq_num k ws_zero then acc else
  let rec go done_ = function
    | [] -> List.rev ((i,k) :: done_)
    | (j,k0) :: rest when j < i -> go ((j,k0) :: done_) rest
    | (j,k0) :: rest when j = i ->
        let k' = Num.add_num k0 k in
        let acc' = if Num.eq_num k' ws_zero then done_ else (j,k') :: done_ in
        List.rev_append acc' rest
    | rest -> List.rev_append done_ ((i,k) :: rest) in
  go [] acc;;

let ws_sparse_add a b =
  List.fold_left (fun acc (i,k) -> ws_sparse_addc acc i k) a b;;

let ws_sparse_scale k a =
  if Num.eq_num k ws_zero then [] else
  List.filter_map (fun (i,x) ->
      let y = Num.mult_num k x in
      if Num.eq_num y ws_zero then None else Some (i,y)) a;;

let ws_lcm_den_num a b =
  if Num.eq_num a ws_zero || Num.eq_num b ws_zero then ws_zero
  else Num.div_num (Num.mult_num a b) (gcd_num a b);;

let ws_primitive_relation coeffs rhs =
  let nonz = List.filter (fun (_,k) -> not (Num.eq_num k ws_zero)) coeffs in
  if nonz = [] then None else begin
    let lcm = List.fold_left (fun acc (_,k) ->
        let (_,d) = numdom k in
        let d = Num.abs_num d in
        if Num.eq_num d ws_zero then acc else ws_lcm_den_num acc d)
        ws_one nonz in
    let ints = List.map (fun (i,k) ->
        let ki = Num.mult_num lcm k in
        if not (Num.is_integer_num ki) then raise (Failure "WS_REL_NONINT");
        (i, ki)) nonz in
    let sign = match ints with
      | (_,k) :: _ when Num.lt_num k ws_zero -> Num.minus_num ws_one
      | _ -> ws_one in
    let ints = List.map (fun (i,k) -> (i, Num.mult_num sign k)) ints in
    let g = List.fold_left (fun acc (_,k) ->
        let ak = Num.abs_num k in
        if Num.eq_num ak ws_zero then acc
        else if Num.eq_num acc ws_zero then ak else gcd_num acc ak)
        ws_zero ints in
    let g = if Num.eq_num g ws_zero then ws_one else g in
    let coeffs' = List.map (fun (i,k) -> (i, Num.div_num k g)) ints in
    let factor = Num.div_num (Num.mult_num sign lcm) g in
    let rhs' = Num.mult_num factor rhs in
    Some (coeffs', rhs', factor, Num.is_integer_num rhs')
  end;;

let ws_affine_rref_core row_contrib vals =
  let natoms = Array.length vals in
  let us = ref [] in
  for i = natoms - 1 downto 0 do
    if vals.(i) = None then us := i :: !us done;
  let us_arr = Array.of_list !us in
  let m = Array.length us_arr in
  let mpos = Array.make natoms (-1) in
  Array.iteri (fun p i -> mpos.(i) <- p) us_arr;
  let inconsistent = ref false in
  let rows = ref [] in
  Array.iteri (fun ri (c0, terms) ->
      let known = ref c0 in
      let coeff = ref [] in
      List.iter (fun (i,k) ->
          if not (Num.eq_num k ws_zero) then
            match vals.(i) with
            | Some v -> known := Num.add_num !known (Num.mult_num k v)
            | None ->
                let p = mpos.(i) in
                if p >= 0 then coeff := ws_sparse_addc !coeff p k
                else inconsistent := true) terms;
      let rhs = Num.minus_num !known in
      if !coeff = [] then begin
        if not (Num.eq_num rhs ws_zero) then inconsistent := true
      end else rows := (!coeff, rhs, [(ri, ws_one)]) :: !rows) row_contrib;
  let mat = Array.of_list (List.rev !rows) in
  let nr = Array.length mat in
  let crows = Array.map (fun (c,_,_) -> c) mat in
  let rrows = Array.map (fun (_,r,_) -> r) mat in
  let prows = Array.map (fun (_,_,p) -> p) mat in
  let pivots = ref [] in
  let prow = ref 0 in
  if not !inconsistent then
  for col = 0 to m - 1 do
    if !prow < nr then begin
      let found = ref (-1) in
      for r = !prow to nr - 1 do
        if !found < 0 &&
           not (Num.eq_num (ws_sparse_coeff crows.(r) col) ws_zero)
        then found := r
      done;
      if !found >= 0 then begin
        let r = !found in
        if r <> !prow then begin
          let tc = crows.(!prow) and tr = rrows.(!prow) and tp = prows.(!prow) in
          crows.(!prow) <- crows.(r);
          rrows.(!prow) <- rrows.(r);
          prows.(!prow) <- prows.(r);
          crows.(r) <- tc; rrows.(r) <- tr; prows.(r) <- tp
        end;
        let pv = ws_sparse_coeff crows.(!prow) col in
        let inv = Num.div_num ws_one pv in
        crows.(!prow) <- ws_sparse_scale inv crows.(!prow);
        rrows.(!prow) <- Num.mult_num inv rrows.(!prow);
        prows.(!prow) <- ws_sparse_scale inv prows.(!prow);
        for r2 = 0 to nr - 1 do
          if r2 <> !prow then begin
            let f = ws_sparse_coeff crows.(r2) col in
            if not (Num.eq_num f ws_zero) then begin
              let nf = Num.minus_num f in
              crows.(r2) <-
                ws_sparse_add crows.(r2) (ws_sparse_scale nf crows.(!prow));
              rrows.(r2) <-
                Num.add_num rrows.(r2) (Num.mult_num nf rrows.(!prow));
              prows.(r2) <-
                ws_sparse_add prows.(r2) (ws_sparse_scale nf prows.(!prow))
            end
          end
        done;
        pivots := (col, !prow) :: !pivots;
        incr prow
      end
    end
  done;
  let rank = !prow in
  if not !inconsistent then
    for r = rank to nr - 1 do
      if crows.(r) <> [] then inconsistent := true;
      if not (Num.eq_num rrows.(r) ws_zero) then inconsistent := true
    done;
  (natoms, us_arr, m, mpos, !inconsistent, List.rev !pivots,
   crows, rrows, prows, rank, nr);;

let ws_affine_components row_contrib vals mpos m relevant =
  let parent = Array.init m (fun i -> i) in
  let rec find x =
    let p = parent.(x) in
    if p = x then x else begin let r = find p in parent.(x) <- r; r end in
  let union a b =
    let ra = find a and rb = find b in
    if ra <> rb then parent.(max ra rb) <- min ra rb in
  Array.iter (fun (_, terms) ->
      let ps = List.filter_map (fun (i,k) ->
          if Num.eq_num k ws_zero then None
          else if vals.(i) = None then
            let p = mpos.(i) in if p >= 0 then Some p else None
          else None) terms in
      match ps with
      | [] -> ()
      | p0 :: rest -> List.iter (fun p -> union p0 p) rest) row_contrib;
  let roots = Array.make m 0 in
  for p = 0 to m - 1 do roots.(p) <- find p done;
  let sizes = Hashtbl.create (max 8 m) in
  for p = 0 to m - 1 do
    let r = roots.(p) in
    let n = try Hashtbl.find sizes r with Not_found -> 0 in
    Hashtbl.replace sizes r (n + 1)
  done;
  let ncomp = Hashtbl.length sizes in
  let all_sizes = Hashtbl.fold (fun _ n acc -> n :: acc) sizes [] in
  let all_sizes = List.sort compare all_sizes in
  let rel_roots = Hashtbl.create 16 in
  List.iter (fun ai ->
      if ai >= 0 && ai < Array.length vals && vals.(ai) = None then begin
        let p = mpos.(ai) in
        if p >= 0 then Hashtbl.replace rel_roots roots.(p) ()
      end) relevant;
  let rel_sizes = Hashtbl.fold (fun r () acc ->
      let n = try Hashtbl.find sizes r with Not_found -> 0 in
      n :: acc) rel_roots [] in
  let rel_sizes = List.sort compare rel_sizes in
  (ncomp, all_sizes, Hashtbl.length rel_roots, rel_sizes);;

let ws_affine_measure_internal row_contrib vals relevant =
  let (_, us_arr, m, mpos, inconsistent, pivots, crows, rrows, prows, rank, nr) =
    ws_affine_rref_core row_contrib vals in
  ignore us_arr; ignore nr;
  let (ncomp, sizes, nrel, rel_sizes) =
    ws_affine_components row_contrib vals mpos m relevant in
  let nrat = ref 0 in
  List.iter (fun (_,row) ->
      match ws_primitive_relation crows.(row) rrows.(row) with
      | Some (_, _, _, int_ok) -> if not int_ok then incr nrat
      | None -> ()) pivots;
  (true, inconsistent, m, Array.length row_contrib, rank, m - rank,
   ncomp, sizes, nrel, rel_sizes, !nrat, []);;

let ws_affine_measure atoms row_contrib eff_bounds vals ~relevant =
  ignore atoms; ignore eff_bounds;
  try Some (ws_affine_measure_internal row_contrib vals relevant)
  with Failure _ -> None;;

let ws_affine_max_unresolved = 256;;

let ws_affine_relations atoms row_contrib eff_bounds vals
    ~max_pairs ~max_relations ~relevant =
  ignore atoms;
  let fail_tuple =
    (false, false, 0, Array.length row_contrib, 0, 0, 0, [], 0, [], 0, []) in
  try
    let natoms = Array.length vals in
    let m = Array.fold_left (fun acc v -> if v = None then acc + 1 else acc)
        0 vals in
    if m > ws_affine_max_unresolved then raise (Failure "WS_AFFINE_UNRESOLVED");
    let (_, us_arr, m, mpos, inconsistent, pivots, crows, rrows, prows,
         rank, nr) = ws_affine_rref_core row_contrib vals in
    ignore natoms; ignore nr;
    let (ncomp, sizes, nrel, rel_sizes) =
      ws_affine_components row_contrib vals mpos m relevant in
    let nrows = Array.length row_contrib in
    if inconsistent || m = 0 then
      (true, inconsistent, m, nrows, rank, m - rank, ncomp, sizes, nrel,
       rel_sizes, 0, [])
    else begin
      let rels = ref [] in
      let nrat = ref 0 in
      let seen = Hashtbl.create 64 in
      let add_relation raw_coeffs raw_rhs raw_prov kind =
        match ws_primitive_relation raw_coeffs raw_rhs with
        | None -> ()
        | Some (coeffs_int, rhs0, factor, int_ok) ->
            let coeffs_atoms =
              List.map (fun (p,k) -> (us_arr.(p), k)) coeffs_int in
            let prov = ws_sparse_scale factor raw_prov in
            let buf = Buffer.create 64 in
            List.iter (fun (ai,k) ->
                Buffer.add_string buf (string_of_int ai);
                Buffer.add_char buf ':';
                Buffer.add_string buf (Num.string_of_num k);
                Buffer.add_char buf ',') coeffs_atoms;
            Buffer.add_char buf '|';
            Buffer.add_string buf (Num.string_of_num rhs0);
            let key = Buffer.contents buf in
            if not (Hashtbl.mem seen key) then begin
              Hashtbl.add seen key ();
              if not int_ok then incr nrat;
              if List.length !rels < max_relations then
                rels := (coeffs_atoms, rhs0, prov, kind, int_ok) :: !rels
            end in
      let membership v0 =
        let rec go v acc rhs = function
          | [] -> (v, acc, rhs)
          | (col,row) :: rest ->
              let c = ws_sparse_coeff v col in
              if Num.eq_num c ws_zero then go v acc rhs rest
              else
                go (ws_sparse_add v (ws_sparse_scale (Num.minus_num c) crows.(row)))
                   (ws_sparse_add acc (ws_sparse_scale c prows.(row)))
                   (Num.add_num rhs (Num.mult_num c rrows.(row)))
                   rest
        in go v0 [] ws_zero pivots in
      let try_vector pos_coeffs kind =
        let v0 =
          List.fold_left (fun acc (p,k) -> ws_sparse_addc acc p k) [] pos_coeffs in
        let (vrem, raw_prov, raw_rhs) = membership v0 in
        if vrem = [] && raw_prov <> [] then
          add_relation v0 raw_rhs raw_prov kind in
      for p = 0 to m - 1 do
        if List.length !rels < max_relations then
          try_vector [(p, ws_one)] "singleton"
      done;
      let is_bin_pos p =
        let ai = us_arr.(p) in
        let (lo,hi) = eff_bounds.(ai) in
        match lo, hi with
        | Some l, Some h ->
            Num.eq_num l ws_zero && Num.eq_num h ws_one
        | _ -> false in
      let rel_pos_tbl = Hashtbl.create 16 in
      List.iter (fun ai ->
          if ai >= 0 && ai < Array.length vals && vals.(ai) = None then
            let p = mpos.(ai) in
            if p >= 0 then Hashtbl.replace rel_pos_tbl p ()) relevant;
      let bin_rel = ref [] and bin_oth = ref []
      and rest_rel = ref [] and rest_oth = ref [] in
      for p = m - 1 downto 0 do
        let is_rel = Hashtbl.mem rel_pos_tbl p in
        if is_bin_pos p then begin
          if is_rel then bin_rel := p :: !bin_rel
          else bin_oth := p :: !bin_oth
        end else begin
          if is_rel then rest_rel := p :: !rest_rel
          else rest_oth := p :: !rest_oth
        end
      done;
      let pair_tried = ref 0 in
      let try_pair_one pj pk =
        if !pair_tried < max_pairs && List.length !rels < max_relations then begin
          incr pair_tried;
          try_vector [(pj, ws_one); (pk, Num.minus_num ws_one)] "pair_diff";
          if !pair_tried < max_pairs &&
             List.length !rels < max_relations then begin
            incr pair_tried;
            try_vector [(pj, ws_one); (pk, ws_one)] "pair_sum"
          end
        end in
      let try_pair_positions xs =
        let arr = Array.of_list xs in
        let n = Array.length arr in
        for j = 0 to n - 1 do
          for k = j + 1 to n - 1 do
            try_pair_one arr.(j) arr.(k)
          done
        done in
      let try_pair_cross xs ys =
        let ax = Array.of_list xs and ay = Array.of_list ys in
        for j = 0 to Array.length ax - 1 do
          for k = 0 to Array.length ay - 1 do
            try_pair_one ax.(j) ay.(k)
          done
        done in
      try_pair_positions !bin_rel;
      try_pair_cross !bin_rel !bin_oth;
      try_pair_positions !bin_oth;
      try_pair_positions !rest_rel;
      try_pair_cross !rest_rel !rest_oth;
      try_pair_positions !rest_oth;
      List.iter (fun (col,row) ->
          if List.length !rels < max_relations then
            add_relation crows.(row) rrows.(row) prows.(row) "rref")
        pivots;
      let rels_final = List.rev !rels in
      (true, false, m, nrows, rank, m - rank, ncomp, sizes, nrel,
       rel_sizes, !nrat, rels_final)
    end
  with Failure _ -> fail_tuple;;

(* ------------------------------------------------------------------------- *)
(* T11.152.2: goal-projected affine analysis.                                *)
(*                                                                           *)
(* The fraction of the proof obligation that a stalled stage actually needs  *)
(* is the projection of the exact affine solution set x = x0 + N z onto the  *)
(* caller-supplied relevant unresolved atoms.  From the exact RREF core      *)
(* we compute r_P = rank(P N), the projected nullity, the projected          *)
(* invariant subspace U = { g supported on relevant atoms : g in row(A) },  *)
(* a basis of U with primitive integer forms and exact rational provenance,  *)
(* small-support binary dependencies on relevant 0/1 atoms, modular          *)
(* congruences forced by the gcd of irrelevant coefficients, and honest      *)
(* rank-based independence metrics (relations modulo the existing row        *)
(* space are never counted as independent constraints).  All caps explicit; *)
(* exact rational/integer arithmetic; deterministic; no target literal.      *)
(* ------------------------------------------------------------------------- *)

let ws_proj_max_relevant = 256;;
let ws_proj_max_free = 256;;
let ws_proj_max_rows = 512;;
let ws_proj_max_cols = 512;;
let ws_proj_max_pairs = 4096;;
let ws_proj_max_relations = 256;;
let ws_proj_max_modular = 128;;
let ws_proj_max_combo = 2048;;
let ws_proj_witness_cap = 8;;
let ws_proj_small_support = 4;;
let ws_proj_small_coeff = 4;;

let ws_proj_dense_rref rows ncols =
  let nr = Array.length rows in
  if nr > ws_proj_max_rows || ncols > ws_proj_max_cols then
    raise (Failure "WS_PROJ_CAP_DENSE");
  let a = Array.map Array.copy rows in
  let prow = ref 0 in
  let pivots = ref [] in
  for col = 0 to ncols - 1 do
    if !prow < nr then begin
      let found = ref (-1) in
      let r = ref !prow in
      while !r < nr && !found < 0 do
        if not (Num.eq_num a.(!r).(col) ws_zero) then found := !r;
        incr r
      done;
      if !found >= 0 then begin
        let p = !found in
        if p <> !prow then begin
          let t = a.(!prow) in a.(!prow) <- a.(p); a.(p) <- t
        end;
        let pv = a.(!prow).(col) in
        let inv = Num.div_num ws_one pv in
        for c = col to ncols - 1 do
          a.(!prow).(c) <- Num.mult_num a.(!prow).(c) inv
        done;
        for r2 = 0 to nr - 1 do
          if r2 <> !prow then begin
            let f = a.(r2).(col) in
            if not (Num.eq_num f ws_zero) then begin
              for c = col to ncols - 1 do
                a.(r2).(c) <-
                  Num.sub_num a.(r2).(c) (Num.mult_num f a.(!prow).(c))
              done
            end
          end
        done;
        pivots := (col, !prow) :: !pivots;
        incr prow
      end
    end
  done;
  (!prow, List.rev !pivots, a);;

let ws_proj_dense_rank rows ncols =
  let nr = Array.length rows in
  if nr > ws_proj_max_rows || ncols > ws_proj_max_cols then
    raise (Failure "WS_PROJ_CAP_DENSE");
  if nr = 0 || ncols = 0 then 0
  else let (r, _, _) = ws_proj_dense_rref rows ncols in r;;

let ws_proj_dense_nullspace rows ncols =
  let (rank, pivots, a) = ws_proj_dense_rref rows ncols in
  let pivset = Array.make ncols false in
  List.iter (fun (c, _) -> pivset.(c) <- true) pivots;
  let basis = ref [] in
  for f = ncols - 1 downto 0 do
    if not pivset.(f) then begin
      let v = Array.make ncols ws_zero in
      v.(f) <- ws_one;
      List.iter (fun (c, row) -> v.(c) <- Num.minus_num a.(row).(f)) pivots;
      basis := v :: !basis
    end
  done;
  (rank, !basis);;

let ws_affine_membership pivots crows rrows prows v0 =
  let rec go v acc rhs = function
    | [] -> (v, acc, rhs)
    | (col, row) :: rest ->
        let c = ws_sparse_coeff v col in
        if Num.eq_num c ws_zero then go v acc rhs rest
        else
          go (ws_sparse_add v (ws_sparse_scale (Num.minus_num c) crows.(row)))
             (ws_sparse_add acc (ws_sparse_scale c prows.(row)))
             (Num.add_num rhs (Num.mult_num c rrows.(row)))
             rest
  in go v0 [] ws_zero pivots;;

let ws_affine_proj_data row_contrib vals relevant_atom_indices =
  let natoms = Array.length vals in
  if Array.length row_contrib > ws_proj_max_rows ||
     natoms > ws_proj_max_cols then raise (Failure "WS_PROJ_CAP_ROWS");
  let (_, us_arr, m, mpos, inconsistent, pivots, crows, rrows, prows,
       rank, nr) = ws_affine_rref_core row_contrib vals in
  ignore nr;
  if m > ws_affine_max_unresolved || m > ws_proj_max_cols then
    raise (Failure "WS_PROJ_CAP_UNRESOLVED");
  let nullity = m - rank in
  if nullity > ws_proj_max_free then raise (Failure "WS_PROJ_CAP_FREE");
  let rset = Array.make m false in
  List.iter (fun ai ->
      if ai >= 0 && ai < natoms then begin
        let p = mpos.(ai) in
        if p >= 0 && p < m then rset.(p) <- true
      end) relevant_atom_indices;
  let r_pos = ref [] in
  for p = m - 1 downto 0 do if rset.(p) then r_pos := p :: !r_pos done;
  let r_pos = !r_pos in
  let nrel = List.length r_pos in
  if nrel > ws_proj_max_relevant then raise (Failure "WS_PROJ_CAP_RELEVANT");
  let is_piv = Array.make m false in
  let prow_of_pos = Array.make m (-1) in
  List.iter (fun (col, row) ->
      is_piv.(col) <- true; prow_of_pos.(col) <- row) pivots;
  let free_cols = ref [] in
  for p = m - 1 downto 0 do
    if not is_piv.(p) then free_cols := p :: !free_cols done;
  let free_cols = !free_cols in
  let nfree = List.length free_cols in
  let free_idx = Array.make m (-1) in
  List.iteri (fun k p -> free_idx.(p) <- k) free_cols;
  let r_idx = Array.make m (-1) in
  List.iteri (fun k p -> r_idx.(p) <- k) r_pos;
  let pn_rows = Array.of_list (List.map (fun p ->
      let row = Array.make nfree ws_zero in
      if is_piv.(p) then begin
        let cr = crows.(prow_of_pos.(p)) in
        List.iter (fun (q, k) ->
            if not (Num.eq_num k ws_zero) then begin
              let fi = free_idx.(q) in
              if fi >= 0 then row.(fi) <- Num.minus_num k
            end) cr
      end else begin
        let fi = free_idx.(p) in
        if fi >= 0 then row.(fi) <- ws_one
      end;
      row) r_pos) in
  let proj_rank =
    if inconsistent || nrel = 0 || nfree = 0 then 0
    else ws_proj_dense_rank pn_rows nfree in
  (us_arr, m, mpos, inconsistent, pivots, crows, rrows, prows,
   rank, nullity, r_pos, rset, r_idx, is_piv, prow_of_pos,
   free_cols, free_idx, nfree, proj_rank);;

let ws_proj_fail_tuple tag =
  (false, false, tag,
   (0, 0, 0, 0), (0, 0, 0),
   ([], [], 0, 0, 0),
   ([], 0, 0, [], 0, -1, 0),
   (0, 0, 0, 0, 0, 0, 0));;

let ws_affine_projection atoms row_contrib eff_bounds vals
    ~relevant ~max_pairs ~max_relations =
  ignore atoms;
  try
    let natoms = Array.length vals in
    let m0 = Array.fold_left (fun acc v -> if v = None then acc + 1 else acc)
        0 vals in
    if m0 > ws_affine_max_unresolved then
      raise (Failure "WS_PROJ_CAP_UNRESOLVED");
    if Array.length row_contrib > ws_proj_max_rows then
      raise (Failure "WS_PROJ_CAP_ROWS");
    let (us_arr, m, mpos, inconsistent, pivots, crows, rrows, prows,
         rank, nullity, r_pos, rset, r_idx, is_piv, prow_of_pos,
         free_cols, free_idx, nfree, proj_rank) =
      ws_affine_proj_data row_contrib vals relevant in
    let nrel = List.length r_pos in
    let proj_nullity = nfree - proj_rank in
    let proj_codim = nrel - proj_rank in
    let max_rel = min max_relations ws_proj_max_relations in
    let max_pairs_eff = min max_pairs ws_proj_max_pairs in
    if inconsistent || m = 0 || nrel = 0 then
      (true, inconsistent, "",
       (m, rank, nullity, nrel), (proj_rank, proj_nullity, proj_codim),
       ([], [], 0, 0, 0),
       ([], 0, 0, [], 0, 0, 0),
       (0, 0, 0, 0, 0, proj_rank, 0))
    else begin
      ignore r_idx;
      let membership = ws_affine_membership pivots crows rrows prows in
      let rel_seen = Hashtbl.create 64 in
      let rel_key coeffs_atoms rhs =
        let buf = Buffer.create 64 in
        List.iter (fun (ai, k) ->
            Buffer.add_string buf (string_of_int ai);
            Buffer.add_char buf ':';
            Buffer.add_string buf (Num.string_of_num k);
            Buffer.add_char buf ',') coeffs_atoms;
        Buffer.add_char buf '|';
        Buffer.add_string buf (Num.string_of_num rhs);
        Buffer.contents buf in
      let rat_seen = Hashtbl.create 32 in
      let rat_only = ref 0 in
      let note_rat key =
        if not (Hashtbl.mem rat_seen key) then begin
          Hashtbl.add rat_seen key ();
          incr rat_only
        end in
      let primitive_of v0 raw_prov raw_rhs =
        match ws_primitive_relation v0 raw_rhs with
        | None -> None
        | Some (cint, rhs0, factor, int_ok) ->
            let coeffs_atoms =
              List.map (fun (p, k) -> (us_arr.(p), k)) cint in
            let prov = ws_sparse_scale factor raw_prov in
            let key = rel_key coeffs_atoms rhs0 in
            Some (cint, coeffs_atoms, rhs0, prov, int_ok, key) in
      let proj_rels = ref [] in
      let combined_rels = ref [] in
      let b_rows = Array.init nfree (fun fi ->
          let fp = List.nth free_cols fi in
          let row = Array.make nrel ws_zero in
          List.iteri (fun bi p ->
              let v =
                if is_piv.(p) then
                  ws_sparse_coeff crows.(prow_of_pos.(p)) fp
                else ws_zero in
              let v =
                if (not is_piv.(p)) && p = fp then Num.sub_num v ws_one
                else v in
              row.(bi) <- v) r_pos;
          row) in
      let (rank_b, basis) = ws_proj_dense_nullspace b_rows nrel in
      if rank_b <> proj_rank then raise (Failure "WS_PROJ_INTERNAL_RANK");
      List.iter (fun v ->
          let vsp = ref [] in
          List.iteri (fun bi p ->
              let k = v.(bi) in
              if not (Num.eq_num k ws_zero) then
                vsp := ws_sparse_addc !vsp p k) r_pos;
          let vsp = !vsp in
          if vsp <> [] then begin
            let (vrem, raw_prov, raw_rhs) = membership vsp in
            if vrem <> [] then raise (Failure "WS_PROJ_INTERNAL_MEM");
            if raw_prov <> [] then
              match primitive_of vsp raw_prov raw_rhs with
              | None -> ()
              | Some (cint, coeffs_atoms, rhs0, prov, int_ok, key) ->
                  ignore cint;
                  if not int_ok then note_rat key;
                  if not (Hashtbl.mem rel_seen key) &&
                     List.length !combined_rels < max_rel then begin
                    Hashtbl.add rel_seen key ();
                    let rel = (coeffs_atoms, rhs0, prov, "projected", int_ok) in
                    proj_rels := rel :: !proj_rels;
                    combined_rels := rel :: !combined_rels
                  end
          end) basis;
      let bin_pos =
        List.filter (fun p ->
            let ai = us_arr.(p) in
            let (lo, hi) = eff_bounds.(ai) in
            match lo, hi with
            | Some l, Some h -> Num.eq_num l ws_zero && Num.eq_num h ws_one
            | _ -> false) r_pos in
      let bin_rels = ref [] in
      let bin_seen = Hashtbl.create 64 in
      let bin_eq = ref 0 and bin_sum = ref 0 and bin_other = ref 0 in
      let pair_tried = ref 0 in
      let classify_pair cint rhs0 int_ok =
        if not int_ok then "binary_other"
        else match cint with
          | [(_, k1); (_, k2)] when Num.eq_num k1 ws_one &&
                                   Num.eq_num k2 (Num.minus_num ws_one) &&
                                   Num.eq_num rhs0 ws_zero -> "binary_eq"
          | [(_, k1); (_, k2)] when Num.eq_num k1 ws_one &&
                                   Num.eq_num k2 ws_one &&
                                   Num.eq_num rhs0 ws_one -> "binary_sum"
          | _ -> "binary_other" in
      let test_pair p q coefs =
        if !pair_tried < max_pairs_eff then begin
          incr pair_tried;
          let v0 =
            List.fold_left (fun acc (p, k) -> ws_sparse_addc acc p k)
              [] coefs in
          let (vrem, raw_prov, raw_rhs) = membership v0 in
          if vrem = [] && raw_prov <> [] then
            match primitive_of v0 raw_prov raw_rhs with
            | None -> ()
            | Some (cint, coeffs_atoms, rhs0, prov, int_ok, key) ->
                if not int_ok then note_rat key;
                let kind = classify_pair cint rhs0 int_ok in
                if not (Hashtbl.mem bin_seen key) then begin
                  Hashtbl.add bin_seen key ();
                  if List.length !bin_rels < max_rel then
                    bin_rels :=
                      (coeffs_atoms, rhs0, prov, kind, int_ok) :: !bin_rels;
                  (match kind with
                   | "binary_eq" when int_ok -> incr bin_eq
                   | "binary_sum" when int_ok -> incr bin_sum
                   | _ -> incr bin_other)
                end;
                if not (Hashtbl.mem rel_seen key) &&
                   List.length !combined_rels < max_rel then begin
                  Hashtbl.add rel_seen key ();
                  combined_rels :=
                    (coeffs_atoms, rhs0, prov, kind, int_ok) :: !combined_rels
                end
        end in
      let bin_arr = Array.of_list bin_pos in
      let nb = Array.length bin_arr in
      for j = 0 to nb - 1 do
        for k = j + 1 to nb - 1 do
          test_pair bin_arr.(j) bin_arr.(k)
            [(bin_arr.(j), ws_one); (bin_arr.(k), Num.minus_num ws_one)];
          test_pair bin_arr.(j) bin_arr.(k)
            [(bin_arr.(j), ws_one); (bin_arr.(k), ws_one)]
        done
      done;
      let r_bin_atoms = Hashtbl.create 32 in
      List.iter (fun p -> Hashtbl.replace r_bin_atoms us_arr.(p) ()) bin_pos;
      List.iter (fun (coeffs_atoms, rhs0, prov, _, int_ok) ->
          let supp = List.length coeffs_atoms in
          let all_bin = List.for_all (fun (ai, _) ->
              Hashtbl.mem r_bin_atoms ai) coeffs_atoms in
          let small = supp >= 1 && supp <= ws_proj_small_support &&
            List.for_all (fun (_, k) ->
                Num.le_num (Num.abs_num k)
                  (Num.num_of_int ws_proj_small_coeff)) coeffs_atoms in
          if all_bin && small then begin
            let key = rel_key coeffs_atoms rhs0 in
            if not (Hashtbl.mem bin_seen key) then begin
              Hashtbl.add bin_seen key ();
              if List.length !bin_rels < max_rel then
                bin_rels :=
                  (coeffs_atoms, rhs0, prov, "binary_small", int_ok)
                  :: !bin_rels;
              incr bin_other
            end
          end) (List.rev !proj_rels);
      let mod_rels = ref [] in
      let mod_seen = Hashtbl.create 32 in
      let mod_count = ref 0 in
      let mod_infeasible = ref 0 in
      let consider_modular cint rhs0 int_ok =
        if int_ok then begin
          let inf = ref false in
          let add_congruence coeffs_rel rhs' d' =
            let key = rel_key coeffs_rel rhs' ^ "|mod:" ^
              Num.string_of_num d' in
            if not (Hashtbl.mem mod_seen key) &&
               List.length !mod_rels < ws_proj_max_modular then begin
              Hashtbl.add mod_seen key ();
              mod_rels := (coeffs_rel, rhs', d') :: !mod_rels;
              incr mod_count
            end in
          let derive subset rest =
            let d = List.fold_left (fun acc (_, k) ->
                ws_int_gcd acc (Num.abs_num k)) ws_zero subset in
            if Num.gt_num d ws_one && rest <> [] then begin
              let g = List.fold_left (fun acc (_, k) ->
                  ws_int_gcd acc (Num.abs_num k)) d rest in
              if not (Num.eq_num (ws_int_mod rhs0 g) ws_zero) then
                inf := true
              else begin
                let d' = Num.div_num d g in
                if Num.gt_num d' ws_one then begin
                  let coeffs_rel = List.map (fun (p, k) ->
                      (us_arr.(p), Num.div_num k g)) rest in
                  let rhs' = ws_int_mod (Num.div_num rhs0 g) d' in
                  add_congruence coeffs_rel rhs' d'
                end
              end
            end in
          let rel_part = List.filter (fun (p, _) -> rset.(p)) cint in
          let irr_part = List.filter (fun (p, _) -> not rset.(p)) cint in
          if rel_part <> [] && irr_part <> [] then
            derive irr_part rel_part;
          if List.length cint >= 2 &&
             List.length cint <= ws_proj_small_support then
            List.iter (fun (p, k) ->
                let d = Num.abs_num k in
                if Num.gt_num d ws_one then begin
                  let rest = List.filter (fun (q, _) -> q <> p) cint in
                  if rest <> [] &&
                     List.for_all (fun (q, _) -> rset.(q)) rest then
                    derive [(p, k)] rest
                end) cint;
          if !inf then incr mod_infeasible
        end in
      let combos = ref 0 in
      let consider_raw raw_coeffs raw_rhs =
        if !combos < ws_proj_max_combo then begin
          incr combos;
          match ws_primitive_relation raw_coeffs raw_rhs with
          | None -> ()
          | Some (cint, rhs0, factor, int_ok) ->
              ignore factor;
              let coeffs_atoms =
                List.map (fun (p, k) -> (us_arr.(p), k)) cint in
              let key = rel_key coeffs_atoms rhs0 in
              if not int_ok then note_rat key;
              consider_modular cint rhs0 int_ok
        end in
      let piv_list = pivots in
      List.iter (fun (_, row) ->
          consider_raw crows.(row) rrows.(row)) piv_list;
      let n_piv = List.length piv_list in
      let piv_arr = Array.of_list piv_list in
      let two = Num.num_of_int 2 in
      for i = 0 to n_piv - 1 do
        for j = i + 1 to n_piv - 1 do
          if !combos < ws_proj_max_combo then begin
            let (_, ri) = piv_arr.(i) and (_, rj) = piv_arr.(j) in
            let ci = crows.(ri) and cj = crows.(rj) in
            let tries =
              [(ws_one, ws_one); (ws_one, Num.minus_num ws_one);
               (two, ws_one); (two, Num.minus_num ws_one);
               (ws_one, two); (ws_one, Num.minus_num two)] in
            List.iter (fun (a, b) ->
                if !combos < ws_proj_max_combo then
                  consider_raw
                    (ws_sparse_add (ws_sparse_scale a ci)
                       (ws_sparse_scale b cj))
                    (Num.add_num (Num.mult_num a rrows.(ri))
                       (Num.mult_num b rrows.(rj)))) tries
          end
        done
      done;
      let z_samples = ref [] in
      let take n l =
        let rec go k xs = match xs with
          | [] -> []
          | x :: rest -> if k <= 0 then [] else x :: go (k - 1) rest
        in go n l in
      let nval k = Num.num_of_int k in
      let add_z assoc =
        let z = Array.make nfree ws_zero in
        List.iter (fun (fi, v) ->
            if fi >= 0 && fi < nfree then z.(fi) <- v) assoc;
        let dup = List.exists (fun z0 ->
            let same = ref true in
            for i = 0 to nfree - 1 do
              if not (Num.eq_num z.(i) z0.(i)) then same := false
            done; !same) !z_samples in
        if not dup then z_samples := !z_samples @ [z] in
      add_z [];
      let lim = min nfree 4 in
      for fi = 0 to lim - 1 do
        add_z [(fi, ws_one)];
        add_z [(fi, nval 2)]
      done;
      if nfree >= 2 then add_z [(0, ws_one); (1, ws_one)];
      let z_samples = take ws_proj_witness_cap !z_samples in
      let x_of_z z =
        let x = Array.make m ws_zero in
        List.iteri (fun fi p ->
            if not is_piv.(p) then x.(p) <- z.(fi)) free_cols;
        List.iter (fun (col, row) ->
            let s = ref rrows.(row) in
            List.iter (fun (q, k) ->
                let fi = free_idx.(q) in
                if fi >= 0 then
                  s := Num.sub_num !s (Num.mult_num k z.(fi))) crows.(row);
            x.(col) <- !s) pivots;
        x in
      let witness_points = List.filter_map (fun z ->
          let x = x_of_z z in
          let all_int = ref true in
          for i = 0 to m - 1 do
            if not (Num.is_integer_num x.(i)) then all_int := false done;
          if !all_int then Some x else None) z_samples in
      let mod_rels_final =
        List.map (fun (coeffs_rel, rhs', d') ->
            let residues = List.filter_map (fun x ->
                let acc = List.fold_left (fun acc (ai, k) ->
                    let p = mpos.(ai) in
                    if p >= 0 && p < m then
                      Num.add_num acc (Num.mult_num k x.(p)) else acc)
                    ws_zero coeffs_rel in
                Some (ws_int_mod acc d')) witness_points in
            let spread =
              if residues = [] then -1
              else begin
                let mn = List.fold_left (fun a r ->
                    if Num.lt_num r a then r else a) (List.hd residues) residues in
                let mx = List.fold_left (fun a r ->
                    if Num.gt_num r a then r else a) (List.hd residues) residues in
                Num.int_of_num (Num.sub_num mx mn)
              end in
            (coeffs_rel, rhs', d', List.length residues, spread))
          (List.rev !mod_rels) in
      let mod_witness_n = List.length witness_points in
      let mod_spread =
        List.fold_left (fun acc (_, _, _, _, sp) ->
            if sp < 0 || acc < 0 then -1 else max acc sp) 0 mod_rels_final in
      let moduli =
        List.fold_left (fun acc (_, _, d', _, _) ->
            if List.exists (Num.eq_num d') acc then acc else d' :: acc)
          [] mod_rels_final in
      let moduli = List.sort (fun a b -> Num.compare_num a b) moduli in
      let combined = List.rev !combined_rels in
      let vec_of_atom_coeffs coeffs_atoms =
        let v = Array.make m ws_zero in
        List.iter (fun (ai, k) ->
            if ai >= 0 && ai < natoms then begin
              let p = mpos.(ai) in
              if p >= 0 && p < m then
                v.(p) <- Num.add_num v.(p) k
            end) coeffs_atoms;
        v in
      let extra_vecs = List.map (fun (coeffs_atoms, _, _, _, _) ->
          vec_of_atom_coeffs coeffs_atoms) combined in
      let rel_vectors_r = Array.of_list (List.map (fun v ->
          let w = Array.make nrel ws_zero in
          List.iteri (fun bi p -> w.(bi) <- v.(p)) r_pos;
          w) extra_vecs) in
      let proj_rel_rank =
        if nrel = 0 then 0 else ws_proj_dense_rank rel_vectors_r nrel in
      let rel_coeff_rank =
        if m = 0 then 0
        else ws_proj_dense_rank (Array.of_list extra_vecs) m in
      let residuals = List.map (fun v ->
          let sp = ref [] in
          for p = m - 1 downto 0 do
            if not (Num.eq_num v.(p) ws_zero) then
              sp := (p, v.(p)) :: !sp
          done;
          let (vrem, _, _) = membership !sp in
          let w = Array.make nfree ws_zero in
          List.iter (fun (p, k) ->
              let fi = free_idx.(p) in
              if fi >= 0 then w.(fi) <- Num.add_num w.(fi) k) vrem;
          w) extra_vecs in
      let rel_rank_mod_rows =
        if nfree = 0 || residuals = [] then 0
        else ws_proj_dense_rank (Array.of_list residuals) nfree in
      let ext_row_contrib =
        Array.of_list (Array.to_list row_contrib @
          List.map (fun (coeffs_atoms, rhs0, _, _, _) ->
              let terms = List.filter_map (fun (ai, k) ->
                  if Num.eq_num k ws_zero then None else Some (ai, k))
                  coeffs_atoms in
              (Num.minus_num rhs0, terms)) combined) in
      let (_, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, pra) =
        ws_affine_proj_data ext_row_contrib vals relevant in
      let proj_freedom_reduced = proj_rank - pra in
      let raw_rel_count = List.length combined in
      let restricting_relations = proj_rel_rank in
      (true, false, "",
       (m, rank, nullity, nrel),
       (proj_rank, proj_nullity, proj_codim),
       (List.rev !proj_rels, List.rev !bin_rels,
        !bin_eq, !bin_sum, !bin_other),
       (mod_rels_final, !mod_count, !mod_infeasible, moduli,
        mod_witness_n, mod_spread, !rat_only),
       (raw_rel_count, rel_coeff_rank, rel_rank_mod_rows, proj_rel_rank,
        restricting_relations, pra, proj_freedom_reduced))
    end
  with Failure s -> ws_proj_fail_tuple s;;

(* Partial exact completion: assign only pivot variables whose reduced row
   has no free-column coefficient (i.e. the variable is uniquely determined
   on the rational solution space).  Genuinely free variables stay
   unassigned; invariant relationships involving free variables are reported
   separately by `ws_affine_relations', never by fabricating a value. *)
let ws_rref_partial_complete atoms row_contrib vals =
  ignore atoms;
  try
    let (_, us_arr, m, mpos, inconsistent, pivots, crows, rrows,
         prows, rank, nr) = ws_affine_rref_core row_contrib vals in
    ignore mpos; ignore prows; ignore rank; ignore nr;
    if inconsistent then None else begin
      let vals' = Array.copy vals in
      let pivset = Array.make m false in
      List.iter (fun (col,_) -> pivset.(col) <- true) pivots;
      List.iter (fun (col,row) ->
          let free_coeff = ref false in
          List.iter (fun (p,k) ->
              if not (Num.eq_num k ws_zero) && not pivset.(p) then
                free_coeff := true) crows.(row);
          if not !free_coeff then
            vals'.(us_arr.(col)) <- Some rrows.(row)) pivots;
      Some vals'
    end
  with Failure _ -> None;;

let ws_classify_assignment atoms vals ~row_contrib ~eff_bounds ~premise_terms
    ~semantic_terms =
  let natoms = Array.length atoms in
  let complete = ref true in
  for i = 0 to natoms - 1 do if vals.(i) = None then complete := false done;
  ws_fail_info := "";
  if not !complete then (ws_fail_info := "incomplete"; None) else
  let find_idx = ws_make_term_index atoms in
  let lookup = ws_lookup_with_index atoms vals find_idx in
  let values = Array.map Option.get vals in
  let all_int = ref true in
  for i = 0 to natoms - 1 do
    if not (Num.is_integer_num values.(i)) then all_int := false done;
  let eq_zero_ok = ref true in
  Array.iter (fun (c0, terms) ->
      let s = List.fold_left (fun acc (i,k) ->
          Num.add_num acc (Num.mult_num k values.(i))) c0 terms in
      if not (Num.eq_num s ws_zero) then eq_zero_ok := false) row_contrib;
  let bounds_ok_int = ref true in
  for i = 0 to natoms - 1 do
    let v = values.(i) in
    let (lo,hi) = eff_bounds.(i) in
    if (match lo with Some l -> Num.lt_num v l | None -> false) ||
       (match hi with Some h -> Num.gt_num v h | None -> false) then
      bounds_ok_int := false;
    (match ws_dest_val_word_atom atoms.(i) with
     | Some _ -> if not (Num.is_integer_num v) then bounds_ok_int := false
     | None ->
         (match ws_dest_bitval_atom atoms.(i) with
          | Some _ ->
              if not (Num.eq_num v ws_zero || Num.eq_num v ws_one) then
                bounds_ok_int := false
          | None -> ()))
  done;
  if not !all_int && !ws_fail_info = "" then ws_fail_info := "nonint";
  if not !eq_zero_ok && !ws_fail_info = "" then ws_fail_info := "rows";
  if not !bounds_ok_int && !ws_fail_info = "" then ws_fail_info := "bounds_int";
  let premise_ok = ref true in
  List.iter (fun t ->
      match ws_eval_bool_lookup lookup t with
      | Some true -> ()
      | Some false ->
          premise_ok := false;
          if !ws_fail_info = "" then
            ws_fail_info := "premise_false:" ^ ws_short_term t
      | None ->
          premise_ok := false;
          if !ws_fail_info = "" then
            ws_fail_info := "premise_none[" ^ !ws_eval_fail ^ "]:" ^ ws_short_term t) premise_terms;
  (* T11.152.3: concrete requires non-empty independently validated evidence. *)
  let evidence_ok = premise_terms <> [] && semantic_terms <> [] in
  let linear_ok_int = !eq_zero_ok && !bounds_ok_int && !all_int && !premise_ok in
  if linear_ok_int then begin
    let universe_frees = ws_universe_frees atoms in
    let sem_ok = ref true in
    List.iter (fun t ->
        if !sem_ok && ws_term_relevant universe_frees t then
          match ws_eval_bool_lookup lookup t with
          | Some true -> ()
          | _ -> sem_ok := false)
      semantic_terms;
    if !sem_ok then
      for i = 0 to natoms - 1 do
        if !sem_ok then begin
          let v = values.(i) in
          match ws_dest_val_word_atom atoms.(i) with
          | Some w ->
              (match ws_eval_word_lookup lookup w with
               | Some ev -> if not (Num.eq_num ev v) then sem_ok := false
               | None -> sem_ok := false)
          | None ->
              (match ws_dest_bitval_atom atoms.(i) with
               | Some b ->
                   (match ws_eval_bool_lookup lookup b with
                    | Some bv ->
                        let expected = if bv then ws_one else ws_zero in
                        if not (Num.eq_num v expected) then sem_ok := false
                    | None -> ())
               | None -> ())
        end
      done;
    if !sem_ok && evidence_ok then Some ws_class_concrete
    else Some ws_class_integer
  end else begin
    let bounds_ok_rat = ref true in
    for i = 0 to natoms - 1 do
      let v = values.(i) in
      let (lo,hi) = eff_bounds.(i) in
      if (match lo with Some l -> Num.lt_num v l | None -> false) ||
         (match hi with Some h -> Num.gt_num v h | None -> false) then
        bounds_ok_rat := false
    done;
    if !eq_zero_ok && !bounds_ok_rat && !premise_ok then Some ws_class_rational
    else None
  end;;

let ws_sample_batch
    ~(atoms : term array)
    ~(rows : ((term * Num.num) list * Num.num) list)
    ~(bounds : (Num.num option * Num.num option) array)
    ~(free_specs : (int * (int * int)) list)
    ~(semantic_terms : term list)
    ~(premise_terms : term list)
    ~(n_samples : int)
    ~(allow_rref : bool)
    ~(rational_samples : int)
    = try
  let natoms = Array.length atoms in
  let find_idx = ws_make_term_index atoms in
  let row_contrib = Array.of_list (List.map (fun (xs,c) ->
      let terms = List.filter_map (fun (a,k) ->
          if Num.eq_num k ws_zero then None
          else match find_idx a with
            | Some i -> Some(i,k)
            | None -> raise (Failure "WS_ROW_ATOM")) xs in
      (c, terms)) rows) in
  let nrows = Array.length row_contrib in
  let atom_rows = Array.make natoms [] in
  Array.iteri (fun ri (_, terms) ->
      List.iter (fun (i,_) ->
          atom_rows.(i) <- ri :: atom_rows.(i)) terms) row_contrib;
  let eff_bounds = Array.init natoms (fun i ->
      let (lo0, hi0) = bounds.(i) in
      let (ld, hd) =
        match ws_dest_val_word_atom atoms.(i) with
        | Some w ->
            let bits = ws_word_bits w in
            (Some ws_zero, Some (ws_word_mask bits))
        | None ->
            (match ws_dest_bitval_atom atoms.(i) with
             | Some _ -> (Some ws_zero, Some ws_one)
             | None -> (None, None)) in
      let maxlo a b =
        match a, b with
        | Some x, Some y -> Some(if Num.lt_num x y then y else x)
        | Some x, None -> Some x | None, Some y -> Some y | None, None -> None in
      let minhi a b =
        match a, b with
        | Some x, Some y -> Some(if Num.lt_num x y then x else y)
        | Some x, None -> Some x | None, Some y -> Some y | None, None -> None in
      (maxlo lo0 ld, minhi hi0 hd)) in
  let is_bin = Array.make natoms false in
  for i = 0 to natoms - 1 do
    let (lo,hi) = eff_bounds.(i) in
    if (match lo,hi with Some l, Some h -> Num.eq_num l ws_zero && Num.eq_num h ws_one | _ -> false) ||
       (match ws_dest_bitval_atom atoms.(i) with Some _ -> true | None -> false)
    then is_bin.(i) <- true
  done;
  let atom_valapp = Array.map (fun a ->
      match ws_dest_val_word_atom a with
      | Some w -> Some(ws_val_term_of_word w)
      | None -> None) atoms in
  let atom_bitval = Array.map (fun a ->
      match ws_dest_bitval_atom a with
      | Some b -> Some b
      | None -> None) atoms in
  let word_defs = ref [] and product_rules = ref [] in
  List.iter (fun t ->
      if is_eq t && ws_is_word_type (type_of (lhand t)) then begin
        let (l,r) = dest_eq t in
        let var_idx w =
          if ws_is_word_leaf w then
            match find_idx (ws_mk_val_atom w) with Some i -> Some i | None -> None
          else None in
        match var_idx l, var_idx r with
        | Some idx, None when not (ws_is_word_leaf r) ->
            word_defs := (idx, r) :: !word_defs
        | None, Some idx when not (ws_is_word_leaf l) ->
            word_defs := (idx, l) :: !word_defs
        | _ -> ()
      end else begin
        match ws_parse_product_rule atoms find_idx t with
        | Some pr -> product_rules := pr :: !product_rules
        | None -> ()
      end) semantic_terms;
  let word_defs = List.rev !word_defs in
  let product_rules = List.rev !product_rules in
  let check_bounds i v =
    let (lo,hi) = eff_bounds.(i) in
    (match lo with Some l -> Num.le_num l v | None -> true) &&
    (match hi with Some h -> Num.le_num v h | None -> true) in
  let valid = ref [] in
  let concrete = ref 0 and integer = ref 0 and rational = ref 0 in
  let rej_bad = ref 0 and rej_partial = ref 0
  and rej_verify = ref 0 and rej_semantic = ref 0 in
  let note_result res =
    if ws_result_class res = ws_class_concrete then (incr concrete; valid := res :: !valid)
    else if ws_result_class res = ws_class_integer then (incr integer; valid := res :: !valid)
    else (incr rational; valid := res :: !valid) in
  let classify_vals vals =
    ws_classify_assignment atoms vals ~row_contrib ~eff_bounds
      ~premise_terms ~semantic_terms in
  let make_result vals cls =
    (cls, atoms, vals) in
  let solve_sample seed attempt_rref =
    let st = Random.State.make [| 7919 + seed |] in
    let vals = Array.make natoms None in
    for i = 0 to natoms - 1 do
      let (lo,hi) = eff_bounds.(i) in
      match lo, hi with
      | Some l, Some h when Num.eq_num l h -> vals.(i) <- Some l
      | _ -> ()
    done;
    let bad = ref false in
    List.iteri (fun j (i, kind) ->
        let (ktag, kbits) = kind in
        let v =
          match ktag with
          | 0 ->
              (try ws_gen_word_value ~seed ~j ~bits:kbits ~st
               with Failure _ -> failwith "WS_SIM_BAD")
          | 1 ->
              (try ws_gen_bit_value ~seed ~j ~st
               with Failure _ -> failwith "WS_SIM_BAD")
          | _ -> Num.num_of_int ((seed * 5 + j * 7 + 3) mod 29) in
        match vals.(i) with
        | Some v0 when not (Num.eq_num v0 v) -> bad := true
        | Some _ -> ()
        | None ->
            if check_bounds i v then vals.(i) <- Some v
            else bad := true) free_specs;
    if !bad then (ws_attempt_bad, vals, 0) else begin
      let row_unk = Array.make nrows 0 in
      Array.iteri (fun r (_, terms) ->
          row_unk.(r) <- List.fold_left (fun acc (i,_) ->
              if vals.(i) = None then acc + 1 else acc) 0 terms) row_contrib;
      let q = Queue.create () in
      Array.iteri (fun r n ->
          if n > 0 && n <= 2 then Queue.add r q) row_unk;
      let progressed = ref true in
      let fuel = ref 0 in
      let lookup () = ws_lookup_with_index atoms vals find_idx in
      let assign_checked i v =
        if vals.(i) = None then begin
          if not (check_bounds i v) then failwith "WS_SIM_INVALID";
          vals.(i) <- Some v;
          progressed := true;
          List.iter (fun r ->
              let n = row_unk.(r) - 1 in
              row_unk.(r) <- n;
              if n > 0 && n <= 2 then Queue.add r q) atom_rows.(i)
        end in
      let run_word_evals () =
        for i = 0 to natoms - 1 do
          if vals.(i) = None then
            match atom_valapp.(i) with
            | Some valapp ->
                (try
                   match ws_eval_num_lookup (lookup ()) valapp with
                   | Some v -> if check_bounds i v then assign_checked i v
                   | None -> ()
                 with Failure s ->
                   if s = "WS_SIM_INVALID" then raise (Failure s) else ())
            | None -> ()
        done;
        for i = 0 to natoms - 1 do
          if vals.(i) = None then
            match atom_bitval.(i) with
            | Some b ->
                (try
                   match ws_eval_bool_lookup (lookup ()) b with
                   | Some bv ->
                       let v = if bv then ws_one else ws_zero in
                       if check_bounds i v then assign_checked i v
                   | None -> ()
                 with Failure s ->
                   if s = "WS_SIM_INVALID" then raise (Failure s) else ())
            | None -> ()
        done in
      let run_sem_defs () =
        List.iter (fun (idx, rhs) ->
            if vals.(idx) = None then
              try
                match ws_eval_num_lookup (lookup ()) (ws_val_term_of_word rhs) with
                | Some v -> if check_bounds idx v then assign_checked idx v
                | None -> ()
              with Failure s ->
                if s = "WS_SIM_INVALID" then raise (Failure s) else ())
          word_defs;
        List.iter (fun (k, ih, il, iu, iv) ->
            match vals.(iu), vals.(iv) with
            | Some vu, Some vv when vals.(ih) = None || vals.(il) = None ->
                let prod = Num.mult_num vu vv in
                let qh = Num.quo_num prod k in
                let ql = Num.mod_num prod k in
                if vals.(ih) = None && check_bounds ih qh then assign_checked ih qh;
                if vals.(il) = None && check_bounds il ql then assign_checked il ql
            | _ -> ()) product_rules in
      let run_progress () =
        run_word_evals ();
        run_sem_defs ();
        while not (Queue.is_empty q) do
          let r = Queue.pop q in
          let (c0, terms) = row_contrib.(r) in
          let nunk = row_unk.(r) in
          if nunk > 0 && nunk <= 2 then begin
            let known = ref c0 and unk = ref [] in
            List.iter (fun (i,k) ->
                match vals.(i) with
                | Some v -> known := Num.add_num !known (Num.mult_num k v)
                | None -> unk := (i,k) :: !unk) terms;
            match List.rev !unk with
            | [(i,k)] ->
                let num = Num.minus_num !known in
                (match ws_exact_div num k with
                 | Some v when check_bounds i v -> assign_checked i v
                 | _ -> failwith "WS_SIM_INVALID")
            | [(i1,k1);(i2,k2)] ->
                let solved = ref None in
                let run_bin ib kb io ko =
                  if is_bin.(ib) && !solved = None then begin
                    let cands = ref [] in
                    for bv = 0 to 1 do
                      let bnum = Num.num_of_int bv in
                      let num = Num.minus_num
                          (Num.add_num !known (Num.mult_num kb bnum)) in
                      match ws_exact_div num ko with
                      | Some ov when check_bounds io ov && check_bounds ib bnum ->
                          cands := (bnum,ov) :: !cands
                      | _ -> ()
                    done;
                    match !cands with
                    | [(bnum,ov)] -> solved := Some((ib,bnum),(io,ov))
                    | _ -> ()
                  end in
                if !solved = None then run_bin i1 k1 i2 k2;
                if !solved = None then run_bin i2 k2 i1 k1;
                if !solved = None then begin
                  let run_ratio ih kh il kl =
                    let ak = Num.abs_num kh and al = Num.abs_num kl in
                    if Num.gt_num ak ws_one && Num.eq_num al ws_one then begin
                      let base =
                        Num.floor_num (Num.quo_num (Num.minus_num !known) kh) in
                      let found = ref [] in
                      for d = -3 to 3 do
                        let hv = Num.add_num base (Num.num_of_int d) in
                        let num = Num.minus_num
                            (Num.add_num !known (Num.mult_num kh hv)) in
                        match ws_exact_div num kl with
                        | Some lv when check_bounds ih hv && check_bounds il lv ->
                            found := (hv,lv) :: !found
                        | _ -> ()
                      done;
                      match !found with
                      | [(hv,lv)] -> Some((ih,hv),(il,lv))
                      | _ -> None
                    end else None in
                  (match run_ratio i1 k1 i2 k2 with
                   | Some p -> solved := Some p | None -> ());
                  if !solved = None then
                    (match run_ratio i2 k2 i1 k1 with
                     | Some p -> solved := Some p | None -> ())
                end;
                (match !solved with
                 | Some((ia,va),(ib,vb)) ->
                     assign_checked ia va; assign_checked ib vb
                 | None -> ())
            | _ -> ()
          end
        done in
      (try
         while !progressed do
           incr fuel;
           if !fuel > 800 then failwith "WS_SIM_FUEL";
           progressed := false;
           run_progress ()
         done
       with Failure s ->
         if s = "WS_SIM_INVALID" || s = "WS_SIM_FUEL" then bad := true
         else raise (Failure s));
      if !bad then (ws_attempt_bad, vals, 0) else begin
        let vals_final =
          let complete = ref true in
          for i = 0 to natoms - 1 do if vals.(i) = None then complete := false done;
          if !complete then Some vals
          else if attempt_rref && allow_rref then
            ws_rref_complete atoms row_contrib eff_bounds vals
              ~rational:false ~seed
          else None in
        match vals_final with
        | None ->
            (match classify_vals vals with
             | Some _ -> (ws_attempt_verify, vals, 0)
             | None -> (ws_attempt_partial, vals, 0))
        | Some vf ->
            (match classify_vals vf with
             | Some cls -> (ws_attempt_valid, vf, cls)
             | None -> (ws_attempt_verify, vf, 0))
      end
    end in
  let attempts = ref 0 in
  for seed = 0 to n_samples - 1 do
    incr attempts;
    (match solve_sample seed (seed >= 8) with
     | (code, vf, cls) when code = ws_attempt_valid ->
         note_result (make_result vf cls)
     | (code, _, _) when code = ws_attempt_bad -> incr rej_bad
     | (code, _, _) when code = ws_attempt_partial -> incr rej_partial
     | _ -> incr rej_verify)
  done;
  (* A bounded rational-abstraction family from the same linear context. *)
  if rational_samples > 0 then begin
    for seed = 0 to rational_samples - 1 do
      let vals = Array.make natoms None in
      for i = 0 to natoms - 1 do
        let (lo,hi) = eff_bounds.(i) in
        match lo, hi with
        | Some l, Some h when Num.eq_num l h -> vals.(i) <- Some l
        | _ -> ()
      done;
      match ws_rref_complete atoms row_contrib eff_bounds vals
              ~rational:true ~seed:(1000 + seed) with
      | Some vf ->
          (match classify_vals vf with
           | Some cls -> note_result (make_result vf cls)
           | None -> ())
      | None -> ()
    done
  end;
  (List.rev !valid, !concrete, !integer, !rational, !rej_bad, !rej_partial, !rej_verify, !rej_semantic, 1, !attempts)
  with Failure _ -> ws_empty_batch;;

(* END WS_SAMPLER_STANDALONE *)
(* Generic word-operation linearisation, product-bound and quotient-error
   certificate helpers for the constant-multiply-mod close.  Nothing here
   names a task, register, atom or modulus literal: every rule is driven by
   the term structure, word widths and the supplied modulus. *)

let cmr_q_pow2 k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k);;

(* Opt-in diagnostic logging (TEKMERION_CMR_DEBUG=1).  Default off; only
   prints terms, candidates and failed obligations, never affects proofs. *)
let cmr_dbg_enabled =
  (try Sys.getenv "TEKMERION_CMR_DEBUG" = "1" with Not_found -> false);;
let cmr_dbg_msg s =
  if cmr_dbg_enabled then begin
    prerr_string ("CMR_DBG " ^ s ^ "\n"); flush stderr
  end;;

(* Certified quotient-strategy range envelopes.  The strategies prove these
   bounds explicitly; the descriptors are kept for diagnostics and tests so
   the intended envelope is never inferred from absent failure messages. *)
let cmr_q_strategy_names = ["none"; "add"; "sub"; "either"];;

(* T11.148.1: default-on envelope ordering.  Simpler correction envelopes
   (`none` = [0,p), then `add`/`sub` = width 2p, then `either` = [-p,2p))
   are tried across all quotient candidates before broader envelopes.  Setting
   TEKMERION_CMR_ORDER=legacy restores the old per-candidate
   add -> none -> sub -> either policy for controlled comparison. *)
let cmr_q_order_legacy =
  ref (try Sys.getenv "TEKMERION_CMR_ORDER" = "legacy"
       with Not_found -> false);;
let cmr_q_order_name () =
  if !cmr_q_order_legacy then "legacy" else "envelope";;

(* T11.147.2: witness-directed candidate-strategy filtering.  Deterministic
   validated samples can only deprioritise (defer) candidate-strategy pairs;
   every deferred pair still runs as the deterministic fallback if the
   prioritised pass does not close, and no proof obligation/branch is ever
   skipped.  Setting TEKMERION_CMR_WITNESS=off restores the baseline order. *)
let cmr_q_witness_enabled =
  ref (try
         let v = Sys.getenv "TEKMERION_CMR_WITNESS" in
         not (v = "off" || v = "0" || v = "legacy" || v = "false")
       with Not_found -> true);;
let cmr_q_witness_name () =
  if !cmr_q_witness_enabled then "on" else "off";;
let cmr_q_witness_samples = 48;;
let cmr_q_witness_rational_samples = 8;;
let cmr_q_witness_class_name cls =
  if cls = ws_class_concrete then "concrete"
  else if cls = ws_class_integer then "integer"
  else "rational";;

(* Deterministic scheduling helpers (T11.148.1).  The envelope order is a list
   of strategy passes, each applied across every candidate before the next
   pass; the legacy order is the old per-candidate
   add -> none -> sub -> either sequence. *)
let cmr_q_envelope_pass_order = ["none"; "add"; "sub"; "either"];;
let cmr_q_legacy_strategy_order = ["add"; "none"; "sub"; "either"];;
let cmr_q_strategy_envelope_rank name =
  match name with
  | "none" -> 0
  | "add" | "sub" -> 1
  | "either" -> 2
  | _ -> failwith ("cmr_q_strategy_envelope_rank: unknown strategy " ^ name);;
let cmr_q_envelope_plan n =
  List.concat (List.map (fun strat ->
      List.map (fun idx -> (idx, strat))
        (List.init n (fun i -> i))) cmr_q_envelope_pass_order);;
let cmr_q_legacy_plan n =
  List.concat (List.map (fun idx ->
      List.map (fun strat -> (idx, strat))
        cmr_q_legacy_strategy_order) (List.init n (fun i -> i)));;
(* Per-candidate bound caches are allocated once for the whole search and
   looked up by candidate index, so they persist across envelope passes. *)
let cmr_q_make_cand_caches n = Array.init n (fun _ -> ref []);;
let cmr_q_cand_cache caches idx = caches.(idx);;

let cmr_q_strategy_name name = name;;

let cmr_q_strategy_envelope pnum name =
  match name with
  | "none" -> (cmr_zero, pnum)
  | "add" -> (Num.minus_num pnum, pnum)
  | "sub" -> (cmr_zero, Num.mult_num (Num.num_of_int 2) pnum)
  | "either" ->
      (Num.minus_num pnum, Num.mult_num (Num.num_of_int 2) pnum)
  | _ -> failwith ("cmr_q_strategy_envelope: unknown strategy " ^ name);;

(* Bounded bound-obligation memoisation for the sequential quotient strategies.
   Every strategy in the same unchanged context (identical rows, extra facts and
   bound table) proves a lower and an upper bound on its residual; several of
   those obligations are syntactically identical across strategies.  The cache
   is keyed by the goal term and records proved theorems and failed attempts.
   An entry is (Some th, "") for a proved bound and (None, reason) for a failed
   attempt.  The cache never invents a proof and never changes a successful
   theorem. *)
let cmr_q_bound_memo_find cache goal =
  let rec go = function
    | [] -> None
    | (g, e) :: rest -> if aconv g goal then Some e else go rest in
  go !cache;;

let cmr_q_bound_memo_store cache goal entry =
  cache := (goal, entry) :: !cache;;

let cmr_q_bound_memo_prove cache goal prove_fn =
  match cmr_q_bound_memo_find cache goal with
  | Some((Some th, _) as e) -> (e, true)
  | Some((None, _) as e) -> (e, true)
  | None ->
      (try
         let th = prove_fn () in
         let e = (Some th, "") in
         cmr_q_bound_memo_store cache goal e;
         (e, false)
       with Failure s ->
         let e = (None, s) in
         cmr_q_bound_memo_store cache goal e;
         (e, false));;

(* Explicit success-path logging helpers (gated by TEKMERION_CMR_DEBUG=1).
   Keeping the formatting in named helpers makes the success instrumentation
   directly testable without inferring success from absent failure lines. *)
let cmr_q_dbg_quot_success idx cand_name name last_branch branches reasons elapsed_s =
  if cmr_dbg_enabled then
    cmr_dbg_msg (Printf.sprintf
      "QUOT_SUCCESS idx=%d atom=%s candidate=%s strategy=%s branch=%s branches=%s reason=%s elapsed_s=%.3f"
      idx cand_name cand_name name last_branch branches reasons elapsed_s);;

let cmr_q_dbg_exact_close residual_string =
  if cmr_dbg_enabled then
    cmr_dbg_msg (Printf.sprintf
      "QUOT_CLOSE candidate=EXACT strategy=exact branch=exact reason=EXACT_MULTIPLE_CLOSE quiet_residual=yes residual=%s"
      residual_string);;

(* Reduce `val(word n)` for a closed numeral n at the word's own width using
   the library identity `VAL_WORD`.  Self-contained: no bridge-only helper. *)
let cmr_q_val_word_const_conv tm =
  match tm with
  | Comb(Const("val",_), (Comb(Const("word",_), n) as w))
      when frees n = [] ->
      let bits = bridge_word_width (type_of w) in
      let th = SPEC n (INST_TYPE [bridge_finty bits, `:N`] VAL_WORD) in
      (try CONV_RULE (RAND_CONV (DEPTH_CONV DIMINDEX_CONV THENC
                                 NUM_REDUCE_CONV)) th
       with _ -> th)
  | _ -> REFL tm;;

(* Normalise closed num and int constants inside a term, including constants
   under word constructors such as `word (2 EXP 32 - 1)'. *)
let rec cmr_q_norm_conv tm =
  if is_comb tm then begin
    let th1 = cmr_q_norm_conv (rator tm) in
    let th2 = cmr_q_norm_conv (rand tm) in
    let th = MK_COMB(th1, th2) in
    let t' = rand (concl th) in
    if type_of t' = `:num` && frees t' = [] && not (is_numeral t') then
      (try
         let n1 = try NUM_REDUCE_CONV t' with _ -> REFL t' in
         let nt = rand (concl n1) in
         let n2 = try cmr_q_val_word_const_conv nt with _ -> REFL nt in
         let nt2 = rand (concl n2) in
         let n3 = try NUM_REDUCE_CONV nt2 with _ -> REFL nt2 in
         let nth = TRANS n1 (TRANS n2 n3) in
         if aconv (rand (concl nth)) t' then th else TRANS th nth
       with _ -> th)
    else if type_of t' = `:int` && frees t' = [] then
      (try
         let nth = INT_REDUCE_CONV t' in
         if aconv (rand (concl nth)) t' then th else TRANS th nth
       with _ -> th)
    else th
  end else if is_abs tm then
    let (v,b) = dest_abs tm in ABS v (cmr_q_norm_conv b)
  else REFL tm;;

let cmr_q_norm_th th = CONV_RULE cmr_q_norm_conv th;;
let cmr_q_norm_word_th th =
  cmr_q_norm_th (CONV_RULE (DEPTH_CONV DIMINDEX_CONV) th);;

let cmr_q_prove_num_side side =
  try prove(side, CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV))
  with _ -> failwith "CMR_Q_WORD_OP: cannot discharge side condition";;

let cmr_q_imp_inst bits lem args =
  let lem = SPECL args (INST_TYPE [bridge_finty bits, `:N`] lem) in
  if is_imp (concl lem) then
    let (ant,_) = dest_imp (concl lem) in
    MP lem (cmr_q_prove_num_side ant)
  else lem;;

let CMQ_INT_SUB = prove
 (`!(m:num) (n:num). m <= n ==> &(n - m):int = &n - &m`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MP_TAC (ISPECL [`m:num`; `n:num`] INT_OF_NUM_SUB) THEN
  ASM_REWRITE_TAC[] THEN DISCH_THEN (fun th -> REWRITE_TAC[SYM th]));;
let CMQ_LE_TWO_MUL = prove (`!(y:num). 1 <= y ==> 1 <= 2 * y`, ARITH_TAC);;
let CMQ_ONE_LE_EXP2 = prove
 (`!(k:num). 1 <= 2 EXP k`,
  INDUCT_TAC THEN REWRITE_TAC[EXP; LE_REFL] THEN
  MP_TAC (ISPEC `2 EXP k` CMQ_LE_TWO_MUL) THEN ASM_REWRITE_TAC[]);;
let CMQ_INT_EXP_PRED = prove
 (`!(k:num). &(2 EXP k - 1):int = &(2 EXP k) - &1`,
  GEN_TAC THEN MATCH_ACCEPT_TAC
    (MATCH_MP (SPECL [`1`; `2 EXP k:num`] CMQ_INT_SUB) (SPEC `k:num` CMQ_ONE_LE_EXP2)));;
let CMQ_INT_EXP_PRED_POW = prove
 (`!(k:num). &(2 EXP k - 1):int = &2 pow k - &1`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_POW; CMQ_INT_EXP_PRED]);;
let CMQ_DIVMOD_EQ = prove
 (`!(m:num) (n:num). n * (m DIV n) + m MOD n = m`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `m DIV n * n + m MOD n = m` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`m:num`; `n:num`] (CONJUNCT1 DIVISION_SIMP)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `n * (m DIV n) = m DIV n * n` ASSUME_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL [`n:num`; `m DIV n:num`] MULT_SYM) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;
let CMQ_DIVMOD_MOD = prove
 (`!(m:num) (n:num). 0 < m ==> (m * n) MOD (m * m) = m * (n MOD m)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `m * n = n DIV m * (m * m) + m * (n MOD m)` SUBST1_TAC THENL
   [ SUBGOAL_THEN `m * n = m * (n DIV m * m + n MOD m)` SUBST1_TAC THENL
      [ AP_TERM_TAC THEN
        SUBGOAL_THEN `n = n DIV m * m + n MOD m` ASSUME_TAC THENL
         [ MATCH_ACCEPT_TAC (SYM (ISPECL [`n:num`; `m:num`] (CONJUNCT1 DIVISION_SIMP))) ; ALL_TAC ] THEN
        FIRST_ASSUM ACCEPT_TAC ;
        ALL_TAC ] THEN
     CONV_TAC NUM_RING ;
     ALL_TAC ] THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `n DIV m` THEN CONJ_TAC THENL
   [ REFL_TAC ;
     SUBGOAL_THEN `n MOD m < m` ASSUME_TAC THENL
      [ ACCEPT_TAC (EQ_MP (SYM (SPECL [`n:num`; `m:num`] MOD_LT_EQ_LT))
          (ASSUME `0 < m`)) ; ALL_TAC ] THEN
     REWRITE_TAC[LT_MULT_LCANCEL] THEN CONJ_TAC THENL
      [ REWRITE_TAC[GSYM LT_NZ] THEN FIRST_ASSUM ACCEPT_TAC ;
        FIRST_ASSUM ACCEPT_TAC ] ]);;
let CMQ_VAL_DIVMOD_SUBWORD = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val x):int = &(2 EXP k) * &(val(word_ushr x k)) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_USHR; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[INT_OF_NUM_MUL; INT_OF_NUM_ADD] THEN
  REWRITE_TAC[GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL; INT_OF_NUM_EQ] THEN
  MATCH_ACCEPT_TAC (SYM (ISPECL [`val (x:N word)`; `2 EXP k`] CMQ_DIVMOD_EQ)));;
let CMQ_WORD_AND_MASK_SUBWORD = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     word_and (word (2 EXP k - 1)) x = word_subword x (0,k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[WORD_EQ_BITS_ALT] THEN X_GEN_TAC `i:num` THEN DISCH_TAC THEN
  ASM_SIMP_TAC[MIN; BIT_WORD_AND; BIT_MASK_WORD; BIT_WORD_SUBWORD;
               ADD_CLAUSES]);;
let CMQ_VAL_MASK_LOW_HALF = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_and (word (2 EXP k - 1)) x)):int =
     &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_and (word (2 EXP (k:num) - 1)) (x:N word) =
                word_subword (x:N word) (0,k)` SUBST1_TAC THENL
   [ MATCH_MP_TAC CMQ_WORD_AND_MASK_SUBWORD THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  REFL_TAC);;
let CMQ_VAL_MASK_LOW_HALF_SYM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_and x (word (2 EXP k - 1)))):int =
     &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_and (x:N word) (word (2 EXP (k:num) - 1):N word) =
                word_and (word (2 EXP (k:num) - 1)) (x:N word)`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC
       (ISPECL [`x:N word`; `word (2 EXP (k:num) - 1):N word`] WORD_AND_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_MASK_LOW_HALF THEN ASM_REWRITE_TAC[]);;
(* Exact SBB/NOT mask family over an abstract width N.  `sbb r,r`
   materialises `word_neg(word(bitval b))` and a following `not` gives
   `word_not(word_neg(word(bitval b)))`; both are exact integer multiples
   of the all-ones mask.  The double negation is the bitval involute. *)
let CMQ_BITVAL_NOT = prove
 (`!(b:bool). &(bitval(~b)):int = &1 - &(bitval b)`,
  GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN CONV_TAC INT_REDUCE_CONV);;
let CMQ_VAL_WORD_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_neg(word(bitval b):N word))):int =
     &(2 EXP dimindex(:N) - 1) * &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[GSYM CMQ_INT_EXP_PRED_POW; INT_VAL_WORD_MASK]);;
let CMQ_VAL_WORD_NOT_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_not(word_neg(word(bitval b):N word)))):int =
     &(2 EXP dimindex(:N) - 1) * (&1 - &(bitval b))`,
  GEN_TAC THEN
  REWRITE_TAC[INT_VAL_WORD_NOT; GSYM CMQ_INT_EXP_PRED_POW;
              CMQ_VAL_WORD_NEG_BITVAL] THEN
  CONV_TAC INT_RING);;
let CMQ_VAL_WORD_NOT_BITVAL = prove
 (`!(b:bool). &(val(word_not(word(bitval b):N word))):int =
     &(2 EXP dimindex(:N) - 1) - &(bitval b)`,
  GEN_TAC THEN
  REWRITE_TAC[INT_VAL_WORD_NOT; VAL_WORD_BITVAL;
              GSYM CMQ_INT_EXP_PRED_POW]);;
let CMQ_VAL_WORD_NEG_NEG_BITVAL = prove
 (`!(b:bool). &(val(word_neg(word_neg(word(bitval b):N word)))):int =
     &(bitval b)`,
  GEN_TAC THEN REWRITE_TAC[WORD_NEG_NEG; VAL_WORD_BITVAL]);;
let CMQ_WORD_NOT_NEG_BITVAL = prove
 (`!(b:bool). word_not(word_neg(word(bitval b):N word)) =
     word_neg(word(bitval(~b)))`,
  GEN_TAC THEN MATCH_ACCEPT_TAC (SPEC `b:bool` WORD_NOT_MASK));;
let CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT = prove
 (`!(b:bool). &(val(word_not(word_neg(word(bitval b):N word)))):int =
     &(2 EXP dimindex(:N) - 1) * &(bitval(~b))`,
  GEN_TAC THEN REWRITE_TAC[WORD_NOT_MASK; CMQ_VAL_WORD_NEG_BITVAL]);;
let CMQ_WORD_NOT_AS_SUB_UINT_MAX = prove
 (`!x:N word. word_not x = word_sub word_UINT_MAX x`,
  GEN_TAC THEN REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NOT; VAL_WORD_SUB_CASES;
                           VAL_WORD_UINT_MAX] THEN
  SUBGOAL_THEN `val (x:N word) <= 2 EXP dimindex(:N) - 1` ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:N word` VAL_BOUND) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;
let CMQ_WORD_NOT_NEG_BITVAL_AS_SUB = prove
 (`!(b:bool).
     word_not(word_neg(word(bitval b):N word)) =
     word_sub (word(2 EXP dimindex(:N) - 1):N word) (word_neg(word(bitval b)))`,
  GEN_TAC THEN
  SUBGOAL_THEN `word(2 EXP dimindex(:N) - 1):N word = word_UINT_MAX`
    (fun th -> REWRITE_TAC[th]) THENL
   [ REWRITE_TAC[word_UINT_MAX] ;
     MATCH_ACCEPT_TAC
       (ISPEC `word_neg(word(bitval b):N word)` CMQ_WORD_NOT_AS_SUB_UINT_MAX) ]);;
(* Exact split/ushr values of the SBB/NOT bitval masks and their
   complements at a split point k <= dimindex(:N).  The split rows connect
   word_subword/word_ushr of a recognised mask word to its base row. *)
let CMQ_WORD_NEG_1_UINT_MAX = prove
 (`word_neg(word 1:N word) = word_UINT_MAX`,
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NEG_1; VAL_WORD_UINT_MAX]);;
let CMQ_EXP_MASK_LT = prove
 (`!k d:num. k <= d ==> 2 EXP k - 1 < 2 EXP d`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `2 EXP k <= 2 EXP d` ASSUME_TAC THENL
   [ REWRITE_TAC[LE_EXP; ARITH_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC);;
let CMQ_VAL_WORD_BITVAL_SCALE = prove
 (`!(m:num) (b:bool). m < 2 EXP dimindex(:N) ==>
     &(val(word(m * bitval b):N word)):int = &m * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  BOOL_CASES_TAC `b:bool` THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; VAL_WORD_0;
                  INT_MUL_RZERO; INT_MUL_RID] THEN
  ASM_SIMP_TAC[VAL_WORD_EQ]);;
let CMQ_WORD_SUBWORD_NEG_1 = prove
 (`!k. k <= dimindex(:N) ==>
     word_subword (word_neg(word 1:N word)) (0,k):N word =
       word(2 EXP k - 1)`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[CMQ_WORD_NEG_1_UINT_MAX; word_UINT_MAX] THEN
  MP_TAC (MP (SPECL [`word(2 EXP dimindex(:N) - 1):N word`; `k:num`]
                CMQ_WORD_AND_MASK_SUBWORD)
             (ASSUME `k <= dimindex(:N)`)) THEN
  DISCH_THEN (fun th -> REWRITE_TAC[SYM th]) THEN
  REWRITE_TAC[WORD_AND_MASK_WORDS] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  REWRITE_TAC[]);;
let CMQ_WORD_USHR_NEG_1 = prove
 (`!k. k <= dimindex(:N) ==>
     word_ushr (word_neg(word 1:N word)) k:N word =
       word(2 EXP (dimindex(:N) - k) - 1)`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[CMQ_WORD_NEG_1_UINT_MAX; word_UINT_MAX] THEN
  MATCH_ACCEPT_TAC (MP (SPECL [`dimindex(:N)`; `k:num`] WORD_USHR_MASK_WORD)
                       (SPEC `dimindex(:N)` LE_REFL)));;
let CMQ_VAL_WORD_SUBWORD_MASK_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_subword (word_neg(word(bitval b):N word)) (0,k):N word)):int =
       &(2 EXP k - 1) * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_subword (word_neg(word(bitval b):N word)) (0,k):N word =
                word((2 EXP k - 1) * bitval b)` SUBST1_TAC THENL
   [ BOOL_CASES_TAC `b:bool` THEN
     ASM_SIMP_TAC[BITVAL_CLAUSES; WORD_NEG_0; WORD_SUBWORD_0;
                  MULT_CLAUSES; CMQ_WORD_SUBWORD_NEG_1] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (SPECL [`2 EXP k - 1:num`; `b:bool`] CMQ_VAL_WORD_BITVAL_SCALE) THEN
  ACCEPT_TAC (MP (SPECL [`k:num`; `dimindex(:N)`] CMQ_EXP_MASK_LT)
                 (ASSUME `k <= dimindex(:N)`)));;
let CMQ_VAL_WORD_USHR_MASK_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_ushr (word_neg(word(bitval b):N word)) k)):int =
       &(2 EXP (dimindex(:N) - k) - 1) * &(bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_ushr (word_neg(word(bitval b):N word)) k:N word =
                word((2 EXP (dimindex(:N) - k) - 1) * bitval b)`
    SUBST1_TAC THENL
   [ BOOL_CASES_TAC `b:bool` THEN
     ASM_SIMP_TAC[BITVAL_CLAUSES; WORD_NEG_0; WORD_USHR_0;
                  MULT_CLAUSES; CMQ_WORD_USHR_NEG_1] ;
     ALL_TAC ] THEN
  MATCH_MP_TAC (SPECL [`2 EXP (dimindex(:N) - k) - 1:num`; `b:bool`]
                CMQ_VAL_WORD_BITVAL_SCALE) THEN
  SUBGOAL_THEN `dimindex(:N) - k <= dimindex(:N)` ASSUME_TAC THENL
   [ ARITH_TAC ; ALL_TAC ] THEN
  ACCEPT_TAC (MP (SPECL [`dimindex(:N) - k:num`; `dimindex(:N)`]
                  CMQ_EXP_MASK_LT)
                  (ASSUME `dimindex(:N) - k <= dimindex(:N)`)));;
let CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_subword (word_not(word_neg(word(bitval b):N word)))
                        (0,k):N word)):int =
       &(2 EXP k - 1) * (&1 - &(bitval b))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `&(val(word_subword
                     (word_neg(word(bitval (~b)):N word)) (0,k):N word)):int =
                &(2 EXP k - 1) * &(bitval(~b))` ASSUME_TAC THENL
   [ ACCEPT_TAC (MP (SPECL [`~b:bool`; `k:num`]
                     CMQ_VAL_WORD_SUBWORD_MASK_BITVAL)
                     (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  REWRITE_TAC[WORD_NOT_MASK] THEN
  ASM_REWRITE_TAC[CMQ_BITVAL_NOT] THEN
  CONV_TAC INT_RING);;
let CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL = prove
 (`!(b:bool) k. k <= dimindex(:N) ==>
     &(val(word_ushr (word_not(word_neg(word(bitval b):N word))) k)):int =
       &(2 EXP (dimindex(:N) - k) - 1) * (&1 - &(bitval b))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `&(val(word_ushr
                     (word_neg(word(bitval (~b)):N word)) k)):int =
                &(2 EXP (dimindex(:N) - k) - 1) * &(bitval(~b))` ASSUME_TAC THENL
   [ ACCEPT_TAC (MP (SPECL [`~b:bool`; `k:num`]
                     CMQ_VAL_WORD_USHR_MASK_BITVAL)
                     (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  REWRITE_TAC[WORD_NOT_MASK] THEN
  ASM_REWRITE_TAC[CMQ_BITVAL_NOT] THEN
  CONV_TAC INT_RING);;
let CMQ_VAL_SUBWORD_LT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==> val(word_subword x (0,k):N word) < 2 EXP k`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ACCEPT_TAC (EQ_MP (SYM (SPECL [`val (x:N word)`; `2 EXP k`] MOD_LT_EQ_LT))
    (MP (SPEC `2 EXP k` (ARITH_RULE `!n:num. 1 <= n ==> 0 < n`))
        (SPEC `k:num` CMQ_ONE_LE_EXP2))));;
let CMQ_INT_LT_LE_PRED = INT_ARITH
 `!(x:int) (y:int). x < y ==> x <= y - &1`;;
let CMQ_VAL_SUBWORD_HI = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_subword x (0,k):N word)):int <= &(2 EXP k) - &1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_SUBWORD_LT)
                 (ASSUME `k <= dimindex(:N)`)));;
let CMQ_VAL_USHR_HI = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     val(word_ushr x k) < 2 EXP (dimindex(:N) - k)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_USHR] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) = 2 EXP k * 2 EXP (dimindex(:N) - k)`
    ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `~(2 EXP k = 0)` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[RDIV_LT_EQ] THEN
  SUBGOAL_THEN `val (x:N word) < 2 EXP k * 2 EXP (dimindex(:N) - k)`
    ASSUME_TAC THENL
   [ MP_TAC (ISPEC `x:N word` VAL_BOUND) THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  FIRST_ASSUM ACCEPT_TAC);;
let CMQ_VAL_USHR_HI_INT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_ushr x k)):int <= &(2 EXP (dimindex(:N) - k)) - &1`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN
  REWRITE_TAC[INT_OF_NUM_LT] THEN
  ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_USHR_HI)
                 (ASSUME `k <= dimindex(:N)`)));;
let CMQ_VAL_SHL_LOW = prove
 (`!(x:N word) k. dimindex(:N) = 2 * k ==>
     &(val(word_shl x k)):int =
       &(2 EXP k) * &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `k <= dimindex(:N)` ASSUME_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_SHL; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN k (dimindex(:N)) = k` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) = 2 EXP k * 2 EXP k` SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `0 < 2 EXP k` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[CMQ_DIVMOD_MOD] THEN
  REWRITE_TAC[INT_OF_NUM_MUL] THEN REFL_TAC);;
let CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN = prove
 (`!(h:N word) (l:N word) k. k <= dimindex(:N) ==>
     &(val(word_subword (word_join h l:(N tybit0)word) (k,dimindex(:N)):N word)):int =
       &(2 EXP (dimindex(:N) - k)) * &(val(word_subword h (0,k):N word)) +
       &(val(word_ushr l k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
    `val(word_subword (word_join (h:N word) (l:N word):(N tybit0)word)
                      (k,dimindex(:N)):N word) =
     2 EXP (dimindex(:N) - k) * val(word_subword (h:N word) (0,k):N word) +
     val(word_ushr (l:N word) k)`
    SUBST1_TAC THENL
   [ MP_TAC (MP (ISPECL [`h:N word`; `l:N word`; `k:num`]
                   VAL_WORD_SUBWORD_JOIN_FULL)
                (ASSUME `k <= dimindex(:N)`)) THEN
     REWRITE_TAC[VAL_WORD_SUBWORD; VAL_WORD_USHR; EXP; DIV_1] THEN
     SUBGOAL_THEN `MIN k (dimindex(:N)) = k` ASSUME_TAC THENL
      [ REWRITE_TAC[MIN] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC ;
     REWRITE_TAC[INT_OF_NUM_ADD; INT_OF_NUM_MUL]]);;
let CMQ_VAL_SUBWORD_JOIN_SPLIT = prove
 (`!(h:N word) (l:N word) k. dimindex(:N) = 2 * k ==>
     &(val(word_subword (word_join h l:(N tybit0)word) (k,dimindex(:N)):N word)):int =
       &(2 EXP k) * &(val(word_subword h (0,k):N word)) +
       &(val(word_ushr l k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `k <= dimindex(:N)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  MP_TAC (MP (SPECL [`h:N word`; `l:N word`; `k:num`]
                    CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN)
               (ASSUME `k <= dimindex(:N)`)) THEN
  SUBGOAL_THEN `dimindex(:N) - k = k` SUBST1_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC);;
(* High-ones mask `word (2^N - 2^k)` and its `word_not(word(2^k - 1))`
   complement form.  The low `k` bits are free, the high `N - k` bits are
   all ones; OR-ing it into `x` keeps the low `k` bits of `x` and forces
   the high bits. *)
let CMQ_WORD_HIGH_MASK = prove
 (`!k. k <= dimindex(:N) ==>
     word(2 EXP dimindex(:N) - 2 EXP k):N word =
       word_not(word(2 EXP k - 1))`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_NOT; VAL_WORD] THEN
  SUBGOAL_THEN `2 EXP k <= 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ REWRITE_TAC[LE_EXP; ARITH_EQ] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) - 2 EXP k < 2 EXP dimindex(:N)`
    ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP k - 1 < 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_LT] THEN
  MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC);;
let CMQ_VAL_WORD_HIGH_MASK = prove
 (`!k. k <= dimindex(:N) ==>
     &(val(word_not(word(2 EXP k - 1):N word))):int =
       &(2 EXP dimindex(:N) - 2 EXP k)`,
  GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_not(word(2 EXP k - 1):N word):N word =
                word(2 EXP dimindex(:N) - 2 EXP k)` SUBST1_TAC THENL
   [ ACCEPT_TAC (SYM (MP (SPEC `k:num` CMQ_WORD_HIGH_MASK)
                          (ASSUME `k <= dimindex(:N)`))) ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD] THEN
  SUBGOAL_THEN `1 <= 2 EXP dimindex(:N)` ASSUME_TAC THENL
   [ ACCEPT_TAC (SPEC `dimindex(:N)` CMQ_ONE_LE_EXP2) ; ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) - 2 EXP k < 2 EXP dimindex(:N)`
    ASSUME_TAC THENL
   [ MP_TAC (SPEC `k:num` CMQ_ONE_LE_EXP2) THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_LT]);;
let CMQ_VAL_WORD_OR_HIGH_MASK = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or x (word(2 EXP dimindex(:N) - 2 EXP k):N word))):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word(2 EXP dimindex(:N) - 2 EXP k):N word =
                word_not(word(2 EXP k - 1))` SUBST1_TAC THENL
   [ MATCH_MP_TAC CMQ_WORD_HIGH_MASK THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `word_or (x:N word) (word_not(word(2 EXP k - 1):N word)) =
                word_or (word_and x (word(2 EXP k - 1)):N word)
                        (word_not(word(2 EXP k - 1):N word))`
    SUBST1_TAC THENL
   [ REWRITE_TAC[WORD_EQ_BITS_ALT; BIT_WORD_OR; BIT_WORD_AND;
                  BIT_WORD_NOT; BIT_MASK_WORD] THEN
     X_GEN_TAC `i:num` THEN DISCH_TAC THEN
     SUBGOAL_THEN `(i < dimindex(:N) /\ i < k) <=> i < k`
       (fun th -> REWRITE_TAC[th]) THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_CASES_TAC `i < k` THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `word_and (word_and (x:N word) (word(2 EXP k - 1)))
              (word_not(word(2 EXP k - 1):N word)) = word 0`
    ASSUME_TAC THENL
   [ REWRITE_TAC[WORD_EQ_BITS_ALT; BIT_WORD_AND; BIT_WORD_NOT;
                  BIT_WORD_0; BIT_MASK_WORD] THEN
     X_GEN_TAC `i:num` THEN DISCH_TAC THEN
     SUBGOAL_THEN `(i < dimindex(:N) /\ i < k) <=> i < k`
       (fun th -> REWRITE_TAC[th]) THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     ASM_CASES_TAC `i < k` THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
    `val(word_or (word_and (x:N word) (word(2 EXP k - 1)))
                 (word_not(word(2 EXP k - 1):N word))):num =
     val(word_and (x:N word) (word(2 EXP k - 1))) +
     val(word_not(word(2 EXP k - 1):N word))`
    SUBST1_TAC THENL
   [ MATCH_MP_TAC (ISPECL
       [`word_and (x:N word) (word(2 EXP k - 1)):N word`;
        `word_not(word(2 EXP k - 1):N word)`]
       VAL_WORD_OR_DISJOINT) THEN
     FIRST_ASSUM ACCEPT_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[GSYM INT_OF_NUM_ADD] THEN
  SUBGOAL_THEN `&(val(word_and (x:N word) (word(2 EXP k - 1)))):int =
                &(val(word_subword x (0,k):N word))` SUBST1_TAC THENL
   [ ACCEPT_TAC (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_MASK_LOW_HALF_SYM)
                    (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `&(val(word_not(word(2 EXP k - 1):N word))):int =
                &(2 EXP dimindex(:N) - 2 EXP k)` SUBST1_TAC THENL
   [ ACCEPT_TAC (MP (SPEC `k:num` CMQ_VAL_WORD_HIGH_MASK)
                    (ASSUME `k <= dimindex(:N)`)) ; ALL_TAC ] THEN
  CONV_TAC INT_RING);;
let CMQ_VAL_WORD_OR_HIGH_MASK_SYM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or (word(2 EXP dimindex(:N) - 2 EXP k):N word) x)):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_or (word(2 EXP dimindex(:N) - 2 EXP k):N word) (x:N word) =
                word_or x (word(2 EXP dimindex(:N) - 2 EXP k):N word)`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL
       [`word(2 EXP dimindex(:N) - 2 EXP k):N word`; `x:N word`] WORD_OR_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_WORD_OR_HIGH_MASK THEN ASM_REWRITE_TAC[]);;
let CMQ_VAL_WORD_OR_HIGH_MASK_NOT = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or x (word_not(word(2 EXP k - 1):N word)))):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_not(word(2 EXP k - 1):N word):N word =
                word(2 EXP dimindex(:N) - 2 EXP k)` SUBST1_TAC THENL
   [ ACCEPT_TAC (SYM (MP (SPEC `k:num` CMQ_WORD_HIGH_MASK)
                          (ASSUME `k <= dimindex(:N)`))) ; ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_WORD_OR_HIGH_MASK THEN ASM_REWRITE_TAC[]);;
let CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_or (word_not(word(2 EXP k - 1):N word)) x)):int =
       &(2 EXP dimindex(:N) - 2 EXP k) +
       &(val(word_subword x (0,k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_or (word_not(word(2 EXP k - 1):N word)) (x:N word) =
                word_or x (word_not(word(2 EXP k - 1):N word))`
    SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL
       [`word_not(word(2 EXP k - 1):N word)`; `x:N word`] WORD_OR_SYM) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_VAL_WORD_OR_HIGH_MASK_NOT THEN ASM_REWRITE_TAC[]);;
let CMQ_INT_BINARY_CASES = INT_ARITH
 (`!(x:int). &0 <= x /\ x <= &1 ==> x = &0 \/ x = &1`);;
let CMQ_INT_ADJACENT_CASES = INT_ARITH
 (`!(a:int) (b:int) (x:int). b = a + &1 ==> a <= x /\ x <= b ==> x = a \/ x = b`);;
let CMQ_INT_LT_LE_CASES = INT_ARITH
 (`!(x:int). x < &0 \/ &0 <= x`);;
let CMQ_INT_LT_OR_LE = INT_ARITH
 (`!(x:int) (y:int). x < y \/ y <= x`);;
let CMQ_INT_LE_PRED_LT = INT_ARITH
 (`!(x:int) (y:int). x <= y - &1 ==> x < y`);;
let CMQ_VAL_NONNEG = prove
 (`!(x:N word). (&0:int) <= &(val x)`,
  GEN_TAC THEN REWRITE_TAC[INT_OF_NUM_LE; LE_0]);;
let CMQ_VAL_LE_WIDTH = prove
 (`!(x:N word). &(val x):int <= &(2 EXP dimindex(:N)) - &1`,
  GEN_TAC THEN
  SUBGOAL_THEN `&(val (x:N word)):int < &(2 EXP dimindex(:N))` ASSUME_TAC THENL
   [ REWRITE_TAC[INT_OF_NUM_LT] THEN
     ACCEPT_TAC (ISPEC `x:N word` VAL_BOUND) ;
     ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN FIRST_ASSUM ACCEPT_TAC);;
let CMQ_VAL_EQ_INT = prove
 (`!(x:N word) (y:N word). x = y ==> &(val x):int = &(val y)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REWRITE_TAC[]);;
let CMQ_PROD_BOUND = prove
 (`!(K:int) (H:int) (L:int) (U:int) (V:int) (B:int).
     K * H + L = U * V ==> (&0:int) <= V ==> U <= B ==> K * H + L <= B * V`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(U:int) * V <= B * V` ASSUME_TAC THENL
   [ MATCH_MP_TAC INT_LE_RMUL THEN CONJ_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;
let CMQ_INT_ZERO_SUB_ONE = prove
 (`(&0:int) - (&1:int) = -- (&1:int)`, CONV_TAC INT_REDUCE_CONV);;
let CMQ_INT_LT_NEG1 = prove
 (`!q:int. q < (&0:int) ==> q <= -- (&1:int)`,
  GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `(q:int) <= (&0:int) - (&1:int)` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`q:int`; `&0:int`] CMQ_INT_LT_LE_PRED) THEN
     ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `-- (&1:int) = (&0:int) - (&1:int)` SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (SYM CMQ_INT_ZERO_SUB_ONE) ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;
let CMQ_INT_ADD_LT_ZERO = INT_ARITH
 (`!(a:int) (p:int) (w:int). a <= --p /\ w < p ==> a + w < (&0:int)`);;
let CMQ_INT_NONNEG_CONTR = prove
 (`!(x:int) (a:int) (q:int).
     (&0:int) <= x /\ x = a /\ a < (&0:int) ==> (&0:int) <= q`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(x:int) < (&0:int)` ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_MESON_TAC[INT_LET_ANTISYM]);;
let CMQ_INT_QUOTIENT_NONNEG = prove
 (`!(x:int) (q:int) (p:int) (w:int).
     (&0:int) <= x /\ (&0:int) < p /\ w < p /\ x = q * p + w ==>
     (&0:int) <= q`,
  REPEAT GEN_TAC THEN REPEAT STRIP_TAC THEN
  ASM_CASES_TAC `(&0:int) <= (q:int)` THENL
   [ ASM_REWRITE_TAC[] ;
     SUBGOAL_THEN `(q:int) < (&0:int)` ASSUME_TAC THENL
      [ REWRITE_TAC[GSYM INT_NOT_LE] THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) <= -- (&1:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC CMQ_INT_LT_NEG1 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) * (p:int) <= (-- (&1:int)) * (p:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC INT_LE_RMUL THEN
        CONJ_TAC THENL
         [ ASM_REWRITE_TAC[] ;
           MATCH_MP_TAC INT_LT_IMP_LE THEN ASM_REWRITE_TAC[] ] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) * (p:int) <= -- (p:int)` ASSUME_TAC THENL
      [ SUBGOAL_THEN `-- (p:int) = (-- (&1:int)) * (p:int)` SUBST1_TAC THENL
         [ MATCH_ACCEPT_TAC (ISPEC `p:int` INT_NEG_MINUS1) ; ALL_TAC ] THEN
        ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `(q:int) * (p:int) + (w:int) < (&0:int)` ASSUME_TAC THENL
      [ MATCH_MP_TAC (ISPECL [`(q:int) * (p:int)`; `(p:int)`; `(w:int)`]
          CMQ_INT_ADD_LT_ZERO) THEN
        CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]] ; ALL_TAC ] THEN
     MATCH_MP_TAC (ISPECL [`(x:int)`; `(q:int) * (p:int) + (w:int)`; `(q:int)`]
       CMQ_INT_NONNEG_CONTR) THEN
     REPEAT CONJ_TAC THEN REPEAT (ASM_REWRITE_TAC[])]) ;;

(* Generic quotient-envelope and correction lemmas.  They are abstract over
   widths and polynomial constants; no task, register, modulus or atom name is
   inspected. *)
let CMQ_COND_WRAP_BOUND = prove
 (`!t B:int. &1 <= B /\ &0 <= t /\ t <= B ==>
     &0 <= (if t < B then t else t - B) /\
     (if t < B then t else t - B) <= B - &1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ;
     ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ]);;
let CMQ_COND_WRAP_EQ = prove
 (`!t B:int. &1 <= B /\ t < B ==>
     (if t < B then t else t - B) = t`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[]);;
let CMQ_COND_WRAP_GE = prove
 (`!t B:int. &1 <= B /\ B <= t ==>
     (if t < B then t else t - B) = t - B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `~((t:int) < (B:int))` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  ASM_REWRITE_TAC[]);;
let CMQ_VAL_WORD_AND_LE = prove
 (`!(x:N word) (y:N word).
     &(val(word_and x y)):int <= &(val x) /\
     &(val(word_and x y)):int <= &(val y)`,
  REPEAT GEN_TAC THEN CONJ_TAC THENL
   [ ACCEPT_TAC
       (EQ_MP (SYM (ISPECL [`val((word_and (x:N word)) (y:N word))`;
                            `val((x:N word))`] INT_OF_NUM_LE))
          (SPECL [`x:N word`; `y:N word`] (CONJUNCT1 VAL_WORD_AND_LE))) ;
     ACCEPT_TAC
       (EQ_MP (SYM (ISPECL [`val((word_and (x:N word)) (y:N word))`;
                            `val((y:N word))`] INT_OF_NUM_LE))
          (SPECL [`x:N word`; `y:N word`] (CONJUNCT2 VAL_WORD_AND_LE))) ]);;
let CMQ_VAL_WORD_ADD_AND_OR = prove
 (`!(x:N word) (y:N word).
     (&(val x):int) + &(val y) =
     &(val(word_and x y)) + &(val(word_or x y))`,
  REPEAT GEN_TAC THEN
  MP_TAC (ISPECL [`x:N word`; `y:N word`] VAL_WORD_ADD_AND_OR) THEN
  DISCH_THEN (fun th ->
    ACCEPT_TAC
      (CONV_RULE (BINOP_CONV (REWRITE_CONV [GSYM INT_OF_NUM_ADD]))
         (AP_TERM `int_of_num:num->int` th))));;
let CMQ_HIGH_WORD_LT_BASE = prove
 (`!h l a c p B C:int.
     &0 < p /\ p < B /\ &0 <= a /\ a < p /\
     &0 <= c /\ c <= C /\ &1 <= C /\ &0 <= l /\ h * B + l = c * a
     ==> h <= C - &1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(&0:int) <= (B:int) - &2` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(a:int) <= (B:int) - &2` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(c:int) * (a:int) <= (C:int) * ((B:int) - &2)`
    ASSUME_TAC THENL
   [ SUBGOAL_THEN `(c:int) * (a:int) <= (c:int) * ((B:int) - &2)`
       ASSUME_TAC THENL
      [ MATCH_MP_TAC INT_LE_LMUL THEN CONJ_TAC THEN ASM_REWRITE_TAC[] ;
        ALL_TAC ] THEN
     SUBGOAL_THEN `(c:int) * ((B:int) - &2) <= (C:int) * ((B:int) - &2)`
       ASSUME_TAC THENL
      [ MATCH_MP_TAC INT_LE_RMUL THEN CONJ_TAC THEN ASM_REWRITE_TAC[] ;
        ALL_TAC ] THEN
     MATCH_MP_TAC INT_LE_TRANS THEN
     EXISTS_TAC `(c:int) * ((B:int) - &2)` THEN
     CONJ_TAC THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) * (B:int) <= (C:int) * ((B:int) - &2)`
    ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * (B:int) =
      (C:int) * ((B:int) - &2) + &2 * (C:int)` ASSUME_TAC THENL
   [ CONV_TAC INT_RING ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * ((B:int) - &2) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) * (B:int) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC INT_LET_TRANS THEN
     EXISTS_TAC `(C:int) * ((B:int) - &2)` THEN
     CONJ_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(&0:int) < (B:int)` ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) < (C:int)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[INT_LT_RMUL_EQ] ; ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN FIRST_ASSUM ACCEPT_TAC);;
let CMQ_HIGH_WORD_LT_DIVIDEND = prove
 (`!h l D B C:int.
     &0 < B /\ &0 <= l /\ h * B + l = D /\
     D <= C * (B - &2) /\ &1 <= C
     ==> h <= C - &1`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(h:int) * (B:int) <= (C:int) * ((B:int) - &2)`
    ASSUME_TAC THENL
   [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * (B:int) =
      (C:int) * ((B:int) - &2) + &2 * (C:int)` ASSUME_TAC THENL
   [ CONV_TAC INT_RING ; ALL_TAC ] THEN
  SUBGOAL_THEN `(C:int) * ((B:int) - &2) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ ASM_REWRITE_TAC[] THEN ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) * (B:int) < (C:int) * (B:int)`
    ASSUME_TAC THENL
   [ MATCH_MP_TAC INT_LET_TRANS THEN
     EXISTS_TAC `(C:int) * ((B:int) - &2)` THEN
     CONJ_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  SUBGOAL_THEN `(h:int) < (C:int)` ASSUME_TAC THENL
   [ ASM_MESON_TAC[INT_LT_RMUL_EQ] ; ALL_TAC ] THEN
  MATCH_MP_TAC CMQ_INT_LT_LE_PRED THEN FIRST_ASSUM ACCEPT_TAC);;
let CMQ_QUOTIENT_RESIDUAL_DECOMP = prove
 (`!h l p d B k:int.
     B = p + d ==>
     (h * B + l) - (h + k) * p = l + h * d - k * p`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  ASM_REWRITE_TAC[] THEN CONV_TAC INT_RING);;
let CMQ_REM_ADD_ENVELOPE = prove
 (`!p q r:int.
     &0 < p /\ --p <= r /\ r < p ==>
     &0 <= (if r < &0 then r + p else r) /\
     (if r < &0 then r + p else r) < p /\
     (if r < &0 then q - &1 else q) * p +
       (if r < &0 then r + p else r) = q * p + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
     SUBGOAL_THEN `(&0:int) <= (r:int)` ASSUME_TAC THENL
      [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_REWRITE_TAC[] ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ]);;
let CMQ_REM_SUB_ENVELOPE = prove
 (`!p q r:int.
     &0 < p /\ &0 <= r /\ r < &2 * p ==>
     &0 <= (if r < p then r else r - p) /\
     (if r < p then r else r - p) < p /\
     (if r < p then q else q + &1) * p +
       (if r < p then r else r - p) = q * p + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
     SUBGOAL_THEN `(p:int) <= (r:int)` ASSUME_TAC THENL
      [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
     ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ]);;
let CMQ_REM_EITHER_ENVELOPE = prove
 (`!p q r:int.
     &0 < p /\ --p <= r /\ r < &2 * p ==>
     &0 <= (if r < &0 then r + p else if r < p then r else r - p) /\
     (if r < &0 then r + p else if r < p then r else r - p) < p /\
     (if r < &0 then q - &1 else if r < p then q else q + &1) * p +
       (if r < &0 then r + p else if r < p then r else r - p) = q * p + r`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  COND_CASES_TAC THENL
   [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
      [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
     SUBGOAL_THEN `(&0:int) <= (r:int)` ASSUME_TAC THENL
      [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
     COND_CASES_TAC THENL
      [ ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
         [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ;
        SUBGOAL_THEN `(p:int) <= (r:int)` ASSUME_TAC THENL
         [ ASM_INT_ARITH_TAC ; ALL_TAC ] THEN
        ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
         [ ASM_INT_ARITH_TAC ; ASM_INT_ARITH_TAC ; CONV_TAC INT_RING ] ] ]);;

(* Word/value atom helpers. *)
let cmr_q_dest_val_atom t =
  match t with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> Some w
  | _ -> None;;

let cmr_q_word_const t =
  match t with
  | Comb(Const("word",_), n) -> (try Some(dest_numeral n) with _ -> None)
  | _ -> None;;

let cmr_q_is_word_const t =
  match cmr_q_word_const t with Some _ -> true | None -> false;;

let cmr_q_word_binary name t =
  match t with
  | Comb(Comb(Const(nm,_),a),b) when nm = name -> Some(a,b)
  | _ -> None;;

let cmr_q_word_shift name t =
  match t with
  | Comb(Comb(Const(nm,_),x),k) when nm = name -> Some(x,k)
  | _ -> None;;

let cmr_q_word_subword t =
  match t with
  | Comb(Comb(Const("word_subword",_),w),p) ->
      (try let (i,l) = dest_pair p in Some(w,i,l) with _ -> None)
  | _ -> None;;

(* Recognise the unary word_neg/word_not compositions of `word(bitval b)`
   and return the exact integer value lemma specialized to the width. *)
let cmr_q_word_bitval t =
  match t with
  | Comb(Const("word",_), Comb(Const("bitval",_), b)) -> Some b
  | _ -> None;;
let cmr_q_word_neg_operand t =
  match t with
  | Comb(Const("word_neg",_), a) -> Some a
  | _ -> None;;
let cmr_q_word_not_operand t =
  match t with
  | Comb(Const("word_not",_), a) -> Some a
  | _ -> None;;
let cmr_q_unary_bitval_thm bits w =
  let apply lem b =
    cmr_q_norm_word_th
      (SPEC b (INST_TYPE [bridge_finty bits, `:N`] lem)) in
  match w with
  | Comb(Const("word_neg",_), inner) ->
      (match cmr_q_word_neg_operand inner with
       | Some inner2 ->
           (match cmr_q_word_bitval inner2 with
            | Some b -> Some(apply CMQ_VAL_WORD_NEG_NEG_BITVAL b)
            | None -> None)
       | None ->
           (match cmr_q_word_bitval inner with
            | Some b -> Some(apply CMQ_VAL_WORD_NEG_BITVAL b)
            | None -> None))
  | Comb(Const("word_not",_), inner) ->
      (match cmr_q_word_neg_operand inner with
       | Some inner2 ->
           (match cmr_q_word_bitval inner2 with
            | Some b -> Some(apply CMQ_VAL_WORD_NOT_NEG_BITVAL b)
            | None -> None)
       | None ->
           (match cmr_q_word_bitval inner with
            | Some b -> Some(apply CMQ_VAL_WORD_NOT_BITVAL b)
            | None -> None))
  | _ -> None;;

let cmr_q_unary_split_info x =
  match cmr_q_word_neg_operand x with
  | Some inner ->
      (match cmr_q_word_bitval inner with
       | Some b -> Some(b, false)
       | None -> None)
  | None ->
      (match cmr_q_word_not_operand x with
       | Some inner ->
           (match cmr_q_word_neg_operand inner with
            | Some inner2 ->
                (match cmr_q_word_bitval inner2 with
                 | Some b -> Some(b, true)
                 | None -> None)
            | None -> None)
       | None -> None);;

let cmr_q_unary_split_thms bits b complement k =
  let ktm = mk_numeral (Num.num_of_int k) in
  let sub_lem = if complement then CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL
                else CMQ_VAL_WORD_SUBWORD_MASK_BITVAL in
  let ushr_lem = if complement then CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL
                 else CMQ_VAL_WORD_USHR_MASK_BITVAL in
  let mk lem =
    cmr_q_norm_word_th (cmr_q_imp_inst bits lem [b; ktm]) in
  [mk sub_lem; mk ushr_lem];;

let cmr_q_elim_mask_exponent m bits =
  let rec go k =
    if k > bits then None
    else
      let two_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num m (Num.sub_num two_k cmr_one) then Some k
      else go (k + 1) in
  go 1;;

(* Recognise the high-ones mask `2^N - 2^k` (low k bits free) and its
   complement form `word_not(word(2^k - 1))`.  Shape only: no literal
   carries a task, register, modulus or atom name. *)
let cmr_q_elim_high_mask_exponent m bits =
  let two_n = Num.power_num (Num.num_of_int 2) (Num.num_of_int bits) in
  let rec go k =
    if k > bits then None
    else
      let two_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num m (Num.sub_num two_n two_k) then Some k
      else go (k + 1) in
  go 0;;
let cmr_q_elim_not_mask_exponent m bits =
  let rec go k =
    if k > bits then None
    else
      let two_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
      if Num.eq_num m (Num.sub_num two_k cmr_one) then Some k
      else go (k + 1) in
  go 0;;
let cmr_q_word_not_const t =
  match t with
  | Comb(Const("word_not",_), w) -> cmr_q_word_const w
  | _ -> None;;

(* ---- Compositional word normalisation (T11.145.2). ------------------ *)
(* General identities over arbitrary word widths.  Each is proved with
   zero hypotheses from the word library; nothing here names a task,
   register, modulus or atom. *)

let CMQ_VAL_WORD_NOT_GEN = prove
 (`!(x:N word). &(val(word_not x)):int =
    &(2 EXP dimindex(:N)) - &1 - &(val x)`,
  GEN_TAC THEN REWRITE_TAC[GSYM INT_OF_NUM_POW; INT_VAL_WORD_NOT]);;

let CMQ_MOD_POW_SHIFT = prove
 (`!(v:num) k N:num. k <= N ==>
     (2 EXP k * v) MOD (2 EXP N) =
     2 EXP k * (v MOD 2 EXP (N - k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `2 EXP N = 2 EXP k * 2 EXP (N - k)` SUBST1_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN
     SUBGOAL_THEN `k + (N - k) = N` SUBST1_TAC THENL
      [ ASM_ARITH_TAC ; REFL_TAC ] ;
     ALL_TAC ] THEN
  ACCEPT_TAC (SPECL [`2 EXP k`; `v:num`; `2 EXP (N - k)`] MOD_MULT2));;

let CMQ_VAL_SHL_SUBWORD_GEN_NUM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     val(word_shl x k) =
       2 EXP k * val(word_subword x (0,dimindex(:N) - k):N word)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SHL; VAL_WORD_SUBWORD; EXP; DIV_1] THEN
  SUBGOAL_THEN `MIN (dimindex(:N) - k) (dimindex(:N)) = dimindex(:N) - k`
    SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  MATCH_ACCEPT_TAC (MP (ISPECL [`val (x:N word)`; `k:num`; `dimindex(:N)`]
    CMQ_MOD_POW_SHIFT) (ASSUME `k <= dimindex(:N)`)));;

let CMQ_VAL_SHL_SUBWORD_GEN = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(val(word_shl x k)):int =
       &(2 EXP k) * &(val(word_subword x (0,dimindex(:N) - k):N word))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_ACCEPT_TAC
    (CONV_RULE (REWRITE_CONV [GSYM INT_OF_NUM_MUL])
      (AP_TERM `int_of_num:num->int`
        (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_SHL_SUBWORD_GEN_NUM)
            (ASSUME `k <= dimindex(:N)`)))));;

let CMQ_VAL_SHL_USHR_RECON_NUM = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     2 EXP k * val x =
       val(word_shl x k) +
       2 EXP dimindex(:N) * val(word_ushr x (dimindex(:N) - k))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val x DIV 2 EXP (dimindex(:N) - k) =
                (2 EXP k * val (x:N word)) DIV
                  (2 EXP k * 2 EXP (dimindex(:N) - k))` ASSUME_TAC THENL
   [ CONV_TAC SYM_CONV THEN MATCH_MP_TAC DIV_MULT2 THEN
     REWRITE_TAC[EXP_EQ_0; ARITH_EQ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `2 EXP dimindex(:N) =
                2 EXP k * 2 EXP (dimindex(:N) - k)` ASSUME_TAC THENL
   [ REWRITE_TAC[GSYM EXP_ADD] THEN
     SUBGOAL_THEN `k + (dimindex(:N) - k) = dimindex(:N)` SUBST1_TAC THENL
      [ ASM_ARITH_TAC ; REFL_TAC ] ;
     ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_SHL; VAL_WORD_USHR] THEN
  ASM_REWRITE_TAC[] THEN
  CONV_TAC (RAND_CONV (ONCE_REWRITE_CONV [ADD_SYM] THENC
    LAND_CONV (ONCE_REWRITE_CONV [MULT_SYM]))) THEN
  MATCH_ACCEPT_TAC (SYM (ISPECL
    [`2 EXP k * val (x:N word)`;
     `2 EXP k * 2 EXP (dimindex(:N) - k)`] (CONJUNCT1 DIVISION_SIMP))));;

let CMQ_VAL_SHL_USHR_RECON = prove
 (`!(x:N word) k. k <= dimindex(:N) ==>
     &(2 EXP k) * &(val x):int =
       &(val(word_shl x k)) +
       &(2 EXP dimindex(:N)) * &(val(word_ushr x (dimindex(:N) - k)))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_ACCEPT_TAC
    (CONV_RULE (REWRITE_CONV [GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL])
      (AP_TERM `int_of_num:num->int`
        (MP (ISPECL [`x:N word`; `k:num`] CMQ_VAL_SHL_USHR_RECON_NUM)
            (ASSUME `k <= dimindex(:N)`)))));;

let CMQ_VAL_WORD_ADD_AND_XOR_INT = prove
 (`!(x:N word) (y:N word).
    (&(val x):int) + (&(val y):int) =
      ((&2:int) * (&(val(word_and x y)):int)) + (&(val(word_xor x y)):int)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[INT_OF_NUM_ADD; INT_OF_NUM_MUL; VAL_WORD_ADD_AND_XOR]);;

let CMQ_VAL_WORD_SUB_BORROW = prove
 (`!(x:N word) (y:N word).
    &(val(word_sub x y)):int =
      &(val x) - &(val y) +
      &(2 EXP dimindex(:N)) * &(bitval (~(&(val y):int <= &(val x):int)))`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM INT_OF_NUM_POW; INT_VAL_WORD_SUB_CASES] THEN
  COND_CASES_TAC THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; NOT_CLAUSES] THEN
  INT_ARITH_TAC);;

let CMQ_VAL_WORD_NEG_INT = prove
 (`!(x:N word).
    &(val(word_neg x)):int =
      &(2 EXP dimindex(:N)) * &(bitval(~(x = word 0))) - &(val x)`,
  GEN_TAC THEN REWRITE_TAC[GSYM INT_OF_NUM_POW; INT_VAL_WORD_NEG]);;

let CMQ_VAL_WORD_JOIN_INT = prove
 (`!(v:M word) (w:N word).
    dimindex(:M) + dimindex(:N) = dimindex(:P) ==>
    &(val((word_join:(M)word->(N)word->(P)word) v w)):int =
      &(2 EXP dimindex(:N)) * &(val v) + &(val w)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `val((word_join:(M)word->(N)word->(P)word) v w) =
      2 EXP dimindex(:N) * val v + val w` ASSUME_TAC THENL
   [ MATCH_MP_TAC VAL_WORD_JOIN_SIMPLE THEN ASM_REWRITE_TAC[] ;
     ALL_TAC ] THEN
  MATCH_ACCEPT_TAC
    (CONV_RULE (REWRITE_CONV [GSYM INT_OF_NUM_ADD; GSYM INT_OF_NUM_MUL])
      (AP_TERM `int_of_num:num->int` (ASSUME
        `val((word_join:(M)word->(N)word->(P)word) v w) =
         2 EXP dimindex(:N) * val v + val w`))));;

let CMQ_VAL_DIV_MOD_RUN = prove
 (`!(x:N word) s l. s + l <= dimindex(:N) ==>
     (val x DIV 2 EXP s) MOD 2 EXP l =
     nsum {i | s <= i /\ i < s + l} (\i. 2 EXP (i - s) * bitval(bit i x))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_DIV_ALT] THEN
  SUBGOAL_THEN
   `nsum {i | i < dimindex(:N) - s} (\i. 2 EXP i * bitval(bit (i + s) (x:N word))) MOD 2 EXP l =
    nsum {i | i < dimindex(:N) - s /\ i < l} (\i. 2 EXP i * bitval(bit (i + s) (x:N word)))`
   SUBST1_TAC THENL
   [ SIMP_TAC[BINARY_DIGITSUM_MOD; FINITE_NUMSEG_LT; IN_ELIM_THM] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `{i:num | s <= i /\ i < s + l} =
    IMAGE (\i:num. i + s) {i:num | i < dimindex(:N) - s /\ i < l}`
   SUBST1_TAC THENL
   [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_IMAGE] THEN
     X_GEN_TAC `j:num` THEN EQ_TAC THENL
      [ STRIP_TAC THEN EXISTS_TAC `j - s` THEN ASM_ARITH_TAC ;
        DISCH_THEN(X_CHOOSE_THEN `i:num` STRIP_ASSUME_TAC) THEN ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum (IMAGE (\i:num. i + s) {i:num | i < dimindex(:N) - s /\ i < l})
         (\j:num. 2 EXP (j - s) * bitval(bit j (x:N word))) =
    nsum {i:num | i < dimindex(:N) - s /\ i < l}
         ((\j:num. 2 EXP (j - s) * bitval(bit j (x:N word))) o (\i:num. i + s))`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_IMAGE THEN
     REWRITE_TAC[IN_ELIM_THM] THEN
     REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[o_DEF; ADD_SUB] THEN
  MATCH_MP_TAC NSUM_EQ THEN
  REPEAT GEN_TAC THEN DISCH_TAC THEN REWRITE_TAC[]);;

let CMQ_LE_EXP2 = prove
 (`!l:num. 1 <= 2 EXP l`,
  INDUCT_TAC THEN REWRITE_TAC[EXP] THENL
   [ ARITH_TAC ; ASM_ARITH_TAC ]);;

let CMQ_SUM_POW2_LT = prove
 (`!l:num. nsum {i | i < l} (\i. 2 EXP i) = 2 EXP l - 1`,
  INDUCT_TAC THENL
   [ REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; ARITH] ;
     REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `1 <= 2 EXP l` ASSUME_TAC THENL
      [ MATCH_ACCEPT_TAC (SPEC `l:num` CMQ_LE_EXP2) ; ARITH_TAC ] ]);;

let CMQ_RUN_MASK_SUM = prove
 (`!(s:num) l. nsum {i | s <= i /\ i < s + l} (\i. 2 EXP i) =
              2 EXP s * (2 EXP l - 1)`,
  REPEAT GEN_TAC THEN
  SUBGOAL_THEN `{i:num | s <= i /\ i < s + l} =
                IMAGE (\i:num. s + i) {i:num | i < l}` SUBST1_TAC THENL
   [ REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_IMAGE] THEN
     X_GEN_TAC `j:num` THEN EQ_TAC THENL
      [ STRIP_TAC THEN EXISTS_TAC `j - s` THEN ASM_ARITH_TAC ;
        DISCH_THEN(X_CHOOSE_THEN `i:num` STRIP_ASSUME_TAC) THEN ASM_ARITH_TAC ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum (IMAGE (\i:num. s + i) {i:num | i < l}) (\j:num. 2 EXP j) =
    nsum {i:num | i < l} ((\j:num. 2 EXP j) o (\i:num. s + i))`
   SUBST1_TAC THENL
   [ MATCH_MP_TAC NSUM_IMAGE THEN
     REWRITE_TAC[IN_ELIM_THM] THEN
     REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  REWRITE_TAC[o_DEF; EXP_ADD; NSUM_LMUL; CMQ_SUM_POW2_LT]);;

let CMQ_VAL_BITS_OF_WORD = prove
 (`!(x:N word). val x = nsum (bits_of_word x) (\i:num. 2 EXP i)`,
  GEN_TAC THEN
  SUBGOAL_THEN `bits_of_word (x:N word) SUBSET {i | i < dimindex(:N)}`
    ASSUME_TAC THENL [ MATCH_ACCEPT_TAC BITS_OF_WORD_SUBSET_NUMSEG ; ALL_TAC ] THEN
  REWRITE_TAC[val_def] THEN

  MATCH_MP_TAC NSUM_EQ_SUPERSET THEN
  ASM_REWRITE_TAC[FINITE_BITS_OF_WORD] THEN
  CONJ_TAC THENL
   [ X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_BITS_OF_WORD] THEN DISCH_TAC THEN
     ASM_REWRITE_TAC[bitval; MULT_CLAUSES] ;
     X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_ELIM_THM; IN_BITS_OF_WORD] THEN
     DISCH_TAC THEN ASM_REWRITE_TAC[bitval; MULT_CLAUSES] ]);;

let CMQ_RUN_INTERVAL_DISJOINT = prove
 (`!(s:num) ls u lu i.
     (s + ls <= u \/ u + lu <= s) /\
     s <= i /\ i < s + ls /\ u <= i /\ i < u + lu ==> F`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC
    (CONJUNCTS_THEN2 ASSUME_TAC (CONJUNCTS_THEN2 ASSUME_TAC
      (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC)))) THEN
  ASM_CASES_TAC `s + ls <= u` THENL
   [ ASM_ARITH_TAC ;
     SUBGOAL_THEN `u + lu <= s` ASSUME_TAC THENL
      [ ASM_MESON_TAC[] ; ASM_ARITH_TAC ] ]);;

let CMQ_RUN_IMAGE_SUM = prove
 (`!(R:num->bool) (len:num->num) (b:num->num).
     (!a c:num. a IN R /\ c IN R /\
        {i:num | a <= i /\ i < a + len a} =
        {i:num | c <= i /\ i < c + len c} ==> a = c)
     ==> nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} b) =
         nsum (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)
              (\t:num->bool. nsum t b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  MATCH_MP_TAC NSUM_EQ_GENERAL THEN
  EXISTS_TAC `\s:num. {i:num | s <= i /\ i < s + len s}` THEN
  CONJ_TAC THENL
   [ REWRITE_TAC[IN_IMAGE; EXISTS_UNIQUE_THM] THEN
     REPEAT GEN_TAC THEN
     DISCH_THEN(X_CHOOSE_THEN `x:num` STRIP_ASSUME_TAC) THEN
     CONJ_TAC THENL
      [ EXISTS_TAC `x:num` THEN ASM_REWRITE_TAC[] ;
        REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_MESON_TAC[] ] ;
     REWRITE_TAC[IN_IMAGE] THEN REPEAT GEN_TAC THEN DISCH_TAC THEN
     ASM_MESON_TAC[] ]);;

let CMQ_RUN_UNION_SET = prove
 (`!(R:num->bool) (len:num->num).
     {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} =
     UNIONS (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[GSYM SUBSET_ANTISYM_EQ] THEN
  CONJ_TAC THEN
  REWRITE_TAC[SUBSET; IN_ELIM_THM; IN_UNIONS; IN_IMAGE] THENL
   [ X_GEN_TAC `i:num` THEN
     DISCH_THEN(X_CHOOSE_THEN `s:num` STRIP_ASSUME_TAC) THEN
     EXISTS_TAC `{j:num | s <= j /\ j < s + len s}` THEN
     CONJ_TAC THENL
      [ EXISTS_TAC `s:num` THEN
        CONJ_TAC THENL
         [ (CONV_TAC (RAND_CONV BETA_CONV) ORELSE ALL_TAC) THEN REFL_TAC ;
           ASM_REWRITE_TAC[] ] ;
        REWRITE_TAC[IN_ELIM_THM] THEN ASM_REWRITE_TAC[] ] ;
     X_GEN_TAC `i:num` THEN
     DISCH_THEN(X_CHOOSE_THEN `t:num->bool`
       (CONJUNCTS_THEN2
         (X_CHOOSE_THEN `s:num`
            (CONJUNCTS_THEN2 (LABEL_TAC "HFEQ") (LABEL_TAC "HSR")))
         (LABEL_TAC "HIT"))) THEN
     EXISTS_TAC `s:num` THEN
     SUBGOAL_THEN `i IN {j:num | s <= j /\ j < s + len s}` (LABEL_TAC "HIF") THENL
      [ USE_THEN "HIT" (fun hit -> USE_THEN "HFEQ" (fun h ->
          let h' = CONV_RULE (DEPTH_CONV BETA_CONV) h in
          ACCEPT_TAC (REWRITE_RULE[h'] hit))) ;
        ALL_TAC ] THEN
     USE_THEN "HIF" (fun h -> STRIP_ASSUME_TAC (REWRITE_RULE[IN_ELIM_THM] h)) THEN
     ASM_MESON_TAC[] ]);;

let CMQ_RUN_BITS_SUM = prove
 (`!(R:num->bool) (len:num->num) (b:num->num).
     FINITE R /\
     (!s. s IN R ==> 0 < len s) /\
     (!s t. s IN R /\ t IN R /\ ~(s = t) ==>
            s + len s <= t \/ t + len t <= s)
     ==> nsum {i | ?s. s IN R /\ s <= i /\ i < s + len s} b =
         nsum R (\s. nsum {i | s <= i /\ i < s + len s} b)`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (LABEL_TAC "HFIN")
    (CONJUNCTS_THEN2 (LABEL_TAC "HPOS") (LABEL_TAC "HDISJ"))) THEN
  SUBGOAL_THEN
   `!a c:num. a IN R /\ c IN R /\
      {i:num | a <= i /\ i < a + len a} =
      {i:num | c <= i /\ i < c + len c} ==> a = c`
   (LABEL_TAC "HINJ") THENL
   [ REPEAT GEN_TAC THEN
     DISCH_THEN(CONJUNCTS_THEN2 (LABEL_TAC "HAR")
       (CONJUNCTS_THEN2 (LABEL_TAC "HCR") (LABEL_TAC "HEQ"))) THEN
     USE_THEN "HPOS" (fun hp ->
       USE_THEN "HAR" (fun har ->
         SUBGOAL_THEN `0 < len (a:num)` (LABEL_TAC "HPA") THENL
          [ MATCH_MP_TAC hp THEN ACCEPT_TAC har ; ALL_TAC ])) THEN
     USE_THEN "HPOS" (fun hp ->
       USE_THEN "HCR" (fun hcr ->
         SUBGOAL_THEN `0 < len (c:num)` (LABEL_TAC "HPC") THENL
          [ MATCH_MP_TAC hp THEN ACCEPT_TAC hcr ; ALL_TAC ])) THEN
     SUBGOAL_THEN `a IN {i:num | a <= i /\ i < a + len a}`
       (LABEL_TAC "HINA") THENL
      [ REWRITE_TAC[IN_ELIM_THM] THEN USE_THEN "HPA" (fun h -> ASM_ARITH_TAC) ; ALL_TAC ] THEN
     USE_THEN "HEQ" (fun heq ->
       SUBGOAL_THEN `a IN {i:num | c <= i /\ i < c + len c}`
         (LABEL_TAC "HINAC") THENL
        [ USE_THEN "HINA" (fun h -> ACCEPT_TAC (REWRITE_RULE[heq] h)) ;
          ALL_TAC ]) THEN
     USE_THEN "HINAC" (fun h ->
       SUBGOAL_THEN `c <= a` (LABEL_TAC "HLE1") THENL
        [ ACCEPT_TAC (CONJUNCT1 (REWRITE_RULE[IN_ELIM_THM] h)) ; ALL_TAC ]) THEN
     SUBGOAL_THEN `c IN {i:num | c <= i /\ i < c + len c}`
       (LABEL_TAC "HINC") THENL
      [ REWRITE_TAC[IN_ELIM_THM] THEN USE_THEN "HPC" (fun h -> ASM_ARITH_TAC) ; ALL_TAC ] THEN
     USE_THEN "HEQ" (fun heq ->
       SUBGOAL_THEN `c IN {i:num | a <= i /\ i < a + len a}`
         (LABEL_TAC "HINCA") THENL
        [ USE_THEN "HINC" (fun h -> ACCEPT_TAC (REWRITE_RULE[SYM heq] h)) ;
          ALL_TAC ]) THEN
     USE_THEN "HINCA" (fun h ->
       SUBGOAL_THEN `a <= c` (LABEL_TAC "HLE2") THENL
        [ ACCEPT_TAC (CONJUNCT1 (REWRITE_RULE[IN_ELIM_THM] h)) ; ALL_TAC ]) THEN
     USE_THEN "HLE1" (fun h1 -> USE_THEN "HLE2" (fun h2 -> ASM_ARITH_TAC)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} b) =
    nsum (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)
         (\t:num->bool. nsum t b)`
   (LABEL_TAC "HCONG") THENL
   [ MATCH_MP_TAC CMQ_RUN_IMAGE_SUM THEN
     USE_THEN "HINJ" (fun h -> MATCH_ACCEPT_TAC h) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `{i:num | ?s. s IN R /\ s <= i /\ i < s + len s} =
    UNIONS (IMAGE (\s:num. {i:num | s <= i /\ i < s + len s}) R)`
   (LABEL_TAC "HUNION") THENL
   [ MATCH_ACCEPT_TAC CMQ_RUN_UNION_SET ;
     ALL_TAC ] THEN
  USE_THEN "HUNION" (fun hu ->
    USE_THEN "HCONG" (fun hc -> REWRITE_TAC[hu; hc])) THEN
  MATCH_MP_TAC NSUM_UNIONS_NONZERO THEN
  REPEAT CONJ_TAC THENL
   [ MATCH_MP_TAC FINITE_IMAGE THEN USE_THEN "HFIN" ACCEPT_TAC ;
     X_GEN_TAC `t:num->bool` THEN REWRITE_TAC[IN_IMAGE] THEN
     DISCH_THEN(X_CHOOSE_THEN `s:num` STRIP_ASSUME_TAC) THEN
     ASM_REWRITE_TAC[] THEN
     CONV_TAC (RAND_CONV (DEPTH_CONV BETA_CONV)) THEN
     MATCH_MP_TAC FINITE_SUBSET THEN
     EXISTS_TAC `{i:num | i < s + len s}` THEN
     CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC FINITE_NUMSEG_LT ;
        REWRITE_TAC[SUBSET; IN_ELIM_THM] THEN ARITH_TAC ] ;
     REPEAT GEN_TAC THEN REWRITE_TAC[IN_IMAGE] THEN
     DISCH_THEN(CONJUNCTS_THEN2
       (X_CHOOSE_THEN `s:num`
          (CONJUNCTS_THEN2 (LABEL_TAC "HBSe") (LABEL_TAC "HBSR")))
       (CONJUNCTS_THEN2
         (X_CHOOSE_THEN `u:num`
            (CONJUNCTS_THEN2 (LABEL_TAC "HBUe") (LABEL_TAC "HBUR")))
         (CONJUNCTS_THEN2 (LABEL_TAC "HNE")
           (CONJUNCTS_THEN2 (LABEL_TAC "HXt1") (LABEL_TAC "HXt2"))))) THEN
     RULE_ASSUM_TAC (CONV_RULE (DEPTH_CONV BETA_CONV)) THEN
     SUBGOAL_THEN `~((s:num) = (u:num))` (LABEL_TAC "HNSU") THENL
      [ ASM_MESON_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `x IN {i:num | s <= i /\ i < s + len s}` (LABEL_TAC "HXBs") THENL
      [ ASM_MESON_TAC[] ; ALL_TAC ] THEN
     SUBGOAL_THEN `x IN {i:num | u <= i /\ i < u + len u}` (LABEL_TAC "HXBu") THENL
      [ ASM_MESON_TAC[] ; ALL_TAC ] THEN
     USE_THEN "HXBs" (fun h -> STRIP_ASSUME_TAC (REWRITE_RULE[IN_ELIM_THM] h)) THEN
     USE_THEN "HXBu" (fun h -> STRIP_ASSUME_TAC (REWRITE_RULE[IN_ELIM_THM] h)) THEN
     USE_THEN "HDISJ" (fun hd ->
       USE_THEN "HBSR" (fun hsr -> USE_THEN "HBUR" (fun hur ->
         USE_THEN "HNSU" (fun hnsu ->
           SUBGOAL_THEN `(s:num) + len s <= u \/ u + len u <= s` (LABEL_TAC "HDSU") THENL
            [ MATCH_MP_TAC hd THEN
              CONJ_TAC THENL
               [ ACCEPT_TAC hsr ;
                 CONJ_TAC THENL [ ACCEPT_TAC hur ; ACCEPT_TAC hnsu ] ] ;
              ALL_TAC ])))) THEN
     SUBGOAL_THEN `F` (LABEL_TAC "HFF") THENL
      [ MATCH_MP_TAC CMQ_RUN_INTERVAL_DISJOINT THEN ASM_MESON_TAC[] ;
        ALL_TAC ] THEN
     ASM_MESON_TAC[] ]);;
let CMQ_SUBSET_INTER_COMM = prove
 (`!(s:num->bool) (t:num->bool). s SUBSET t ==> t INTER s = s`,
  REWRITE_TAC[EXTENSION; SUBSET; IN_INTER] THEN MESON_TAC[]);;
let CMQ_VAL_WORD_AND_MASK_RUNS = prove
 (`!(x:N word) (R:num->bool) (len:num->num).
     FINITE R /\
     (!s. s IN R ==> 0 < len s) /\
     (!s. s IN R ==> s + len s <= dimindex(:N)) /\
     (!s t. s IN R /\ t IN R /\ ~(s = t) ==>
            s + len s <= t \/ t + len t <= s)
     ==> val(word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) (x:N word)) =
         nsum R (\s:num. 2 EXP s * ((val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s)))`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 (LABEL_TAC "HFIN")
    (CONJUNCTS_THEN2 (LABEL_TAC "HPOS")
      (CONJUNCTS_THEN2 (LABEL_TAC "HBND") (LABEL_TAC "HDISJ")))) THEN
  SUBGOAL_THEN
   `nsum R (\s:num. 2 EXP s * (2 EXP len s - 1)) =
    nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} (\i:num. 2 EXP i)`
   (LABEL_TAC "HMASK") THENL
   [ SUBGOAL_THEN
      `nsum R (\s:num. 2 EXP s * (2 EXP len s - 1)) =
       nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} (\i:num. 2 EXP i))`
      (LABEL_TAC "HINNER") THENL
      [ MATCH_MP_TAC NSUM_EQ THEN
        X_GEN_TAC `s:num` THEN DISCH_TAC THEN
        REWRITE_TAC[CMQ_RUN_MASK_SUM] THEN REFL_TAC ;
        ALL_TAC ] THEN
     SUBGOAL_THEN
      `nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} (\i:num. 2 EXP i) =
       nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s} (\i:num. 2 EXP i))`
      (LABEL_TAC "HSPLIT") THENL
      [ MATCH_MP_TAC CMQ_RUN_BITS_SUM THEN
        CONJ_TAC THENL
         [ USE_THEN "HFIN" (fun h -> ACCEPT_TAC h) ;
           CONJ_TAC THENL
            [ USE_THEN "HPOS" (fun h -> ACCEPT_TAC h) ;
              USE_THEN "HDISJ" (fun h -> ACCEPT_TAC h) ] ] ;
        ALL_TAC ] THEN
     USE_THEN "HINNER" (fun hi ->
       USE_THEN "HSPLIT" (fun hs -> REWRITE_TAC[hi; hs] THEN REFL_TAC)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `{i:num | ?s. s IN R /\ s <= i /\ i < s + len s} SUBSET {i:num | i < dimindex(:N)}`
   (LABEL_TAC "HSUB") THENL
   [ REWRITE_TAC[SUBSET; IN_ELIM_THM] THEN
     X_GEN_TAC `i:num` THEN
     DISCH_THEN(X_CHOOSE_THEN `s:num`
       (CONJUNCTS_THEN2 (LABEL_TAC "HSR")
         (CONJUNCTS_THEN2 ASSUME_TAC ASSUME_TAC))) THEN
     USE_THEN "HBND" (fun hb -> USE_THEN "HSR" (fun hsr ->
       SUBGOAL_THEN `s + len s <= dimindex(:N)` (LABEL_TAC "HBN") THENL
        [ MATCH_MP_TAC hb THEN ACCEPT_TAC hsr ; ALL_TAC ])) THEN
     ASM_ARITH_TAC ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `FINITE {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}`
    (LABEL_TAC "HFINS") THENL
   [ MATCH_MP_TAC FINITE_SUBSET THEN
     EXISTS_TAC `{i:num | i < dimindex(:N)}` THEN
     CONJ_TAC THENL
      [ MATCH_ACCEPT_TAC FINITE_NUMSEG_LT ;
        USE_THEN "HSUB" (fun h -> ACCEPT_TAC h) ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `bits_of_word (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) =
    {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}`
   (LABEL_TAC "HBITS") THENL
   [ USE_THEN "HMASK" (fun hm -> REWRITE_TAC[BITS_OF_WORD_WORD; hm]) THEN
     USE_THEN "HFINS" (fun hf ->
       REWRITE_TAC[MATCH_MP BITS_OF_NUM_NSUM hf]) THEN
     USE_THEN "HSUB" (fun h ->
       ACCEPT_TAC (MATCH_MP CMQ_SUBSET_INTER_COMM h)) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `val(word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) (x:N word)) =
    nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}
         (\i:num. 2 EXP i * bitval(bit i (x:N word)))`
   (LABEL_TAC "HVAL") THENL
   [ REWRITE_TAC[CMQ_VAL_BITS_OF_WORD] THEN
     SUBGOAL_THEN
      `bits_of_word (word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) (x:N word)) =
       {i:num | ?s. s IN R /\ s <= i /\ i < s + len s} INTER bits_of_word (x:N word)`
      (LABEL_TAC "HBW") THENL
      [ REWRITE_TAC[BITS_OF_WORD_AND] THEN
        USE_THEN "HBITS" (fun hb -> REWRITE_TAC[hb]) ;
        ALL_TAC ] THEN
     USE_THEN "HBW" (fun hbw -> REWRITE_TAC[hbw]) THEN
     CONV_TAC SYM_CONV THEN
     MATCH_MP_TAC NSUM_EQ_SUPERSET THEN
     REPEAT CONJ_TAC THENL
      [ MATCH_MP_TAC FINITE_SUBSET THEN
        EXISTS_TAC `{i:num | ?s. s IN R /\ s <= i /\ i < s + len s}` THEN
        CONJ_TAC THENL
         [ USE_THEN "HFINS" (fun h -> ACCEPT_TAC h) ;
           REWRITE_TAC[SUBSET; IN_INTER] THEN MESON_TAC[] ] ;
        REWRITE_TAC[SUBSET; IN_INTER] THEN MESON_TAC[] ;
        X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_INTER; IN_BITS_OF_WORD] THEN
        STRIP_TAC THEN ASM_SIMP_TAC[bitval; MULT_CLAUSES] ;
        X_GEN_TAC `i:num` THEN REWRITE_TAC[IN_INTER; IN_BITS_OF_WORD] THEN
        STRIP_TAC THEN
        SUBGOAL_THEN `~bit i (x:N word)` ASSUME_TAC THENL
         [ ASM_MESON_TAC[] ;
           ASM_SIMP_TAC[bitval; MULT_CLAUSES] ] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum {i:num | ?s. s IN R /\ s <= i /\ i < s + len s}
         (\i:num. 2 EXP i * bitval(bit i (x:N word))) =
    nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s}
           (\i:num. 2 EXP i * bitval(bit i (x:N word))))`
   (LABEL_TAC "HSPLIT2") THENL
   [ MATCH_MP_TAC CMQ_RUN_BITS_SUM THEN
     CONJ_TAC THENL
      [ USE_THEN "HFIN" (fun h -> ACCEPT_TAC h) ;
        CONJ_TAC THENL
         [ USE_THEN "HPOS" (fun h -> ACCEPT_TAC h) ;
           USE_THEN "HDISJ" (fun h -> ACCEPT_TAC h) ] ] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN
   `nsum R (\s:num. nsum {i:num | s <= i /\ i < s + len s}
              (\i:num. 2 EXP i * bitval(bit i (x:N word)))) =
    nsum R (\s:num. 2 EXP s * ((val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s)))`
   (LABEL_TAC "HFINAL") THENL
   [ MATCH_MP_TAC NSUM_EQ THEN
     X_GEN_TAC `s:num` THEN DISCH_THEN(LABEL_TAC "HSR") THEN
     USE_THEN "HBND" (fun hb -> USE_THEN "HSR" (fun hsr ->
       SUBGOAL_THEN `s + len s <= dimindex(:N)` (LABEL_TAC "HBN") THENL
        [ MATCH_MP_TAC hb THEN ACCEPT_TAC hsr ; ALL_TAC ])) THEN
     SUBGOAL_THEN
      `(val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s) =
       nsum {i:num | s <= i /\ i < s + len s}
            (\i:num. 2 EXP (i - s) * bitval(bit i (x:N word)))`
      (LABEL_TAC "HQM") THENL
      [ MATCH_MP_TAC CMQ_VAL_DIV_MOD_RUN THEN USE_THEN "HBN" (fun h -> ACCEPT_TAC h) ;
        ALL_TAC ] THEN
     USE_THEN "HQM" (fun hqm -> REWRITE_TAC[hqm]) THEN
     REWRITE_TAC[GSYM NSUM_LMUL] THEN
     MATCH_MP_TAC NSUM_EQ THEN
     X_GEN_TAC `i:num` THEN
     DISCH_THEN(MP_TAC o REWRITE_RULE[IN_ELIM_THM]) THEN
     STRIP_TAC THEN
     SUBGOAL_THEN `s + (i - s) = i` ASSUME_TAC THENL
      [ ASM_ARITH_TAC ; ALL_TAC ] THEN
     SUBGOAL_THEN `2 EXP i = 2 EXP s * 2 EXP (i - s)` (LABEL_TAC "HEXP") THENL
      [ REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ASM_ARITH_TAC ;
        ALL_TAC ] THEN
     USE_THEN "HEXP" (fun hexp ->
       REWRITE_TAC[hexp; MULT_ASSOC] THEN REFL_TAC) ;
     ALL_TAC ] THEN
  USE_THEN "HVAL" (fun hv ->
    USE_THEN "HSPLIT2" (fun hs ->
      USE_THEN "HFINAL" (fun hf -> REWRITE_TAC[hv; hs; hf] THEN REFL_TAC))));;

let CMQ_VAL_RUN_SUBWORD = prove
 (`!(x:N word) s l. s + l <= dimindex(:N) ==>
     (val x DIV 2 EXP s) MOD 2 EXP l =
     val(word_subword x (s,l):N word)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD] THEN
  SUBGOAL_THEN `MIN l (dimindex(:N)) = l` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_ARITH_TAC ;
     REFL_TAC ]);;

let CMQ_VAL_RUN_USHR = prove
 (`!(x:N word) s l. s + l = dimindex(:N) ==>
     (val x DIV 2 EXP s) MOD 2 EXP l = val(word_ushr x s)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `l = dimindex(:N) - s` SUBST1_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  SUBGOAL_THEN `s <= dimindex(:N)` ASSUME_TAC THENL
   [ ASM_ARITH_TAC ; ALL_TAC ] THEN
  REWRITE_TAC[VAL_WORD_USHR] THEN
  MATCH_MP_TAC MOD_LT THEN
  MP_TAC (ISPECL [`x:N word`; `s:num`] CMQ_VAL_USHR_HI) THEN
  ASM_SIMP_TAC[VAL_WORD_USHR]);;

let CMQ_VAL_SUBWORD_USHR = prove
 (`!(x:N word) s. s <= dimindex(:N) ==>
     val(word_subword x (s, dimindex(:N) - s):N word) =
     val(word_ushr x s)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD_SUBWORD; VAL_WORD_USHR] THEN
  SUBGOAL_THEN `MIN (dimindex(:N) - s) (dimindex(:N)) =
                dimindex(:N) - s` SUBST1_TAC THENL
   [ REWRITE_TAC[MIN] THEN ASM_ARITH_TAC ; ALL_TAC ] THEN
  MATCH_MP_TAC MOD_LT THEN
  MP_TAC (ISPECL [`x:N word`; `s:num`] CMQ_VAL_USHR_HI) THEN
  ASM_SIMP_TAC[VAL_WORD_USHR]);;

let CMQ_WORD_EQ_OF_VAL = prove
 (`!(x:N word) n. val x = n ==> x = word n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word(val (x:N word)) = x` ASSUME_TAC THENL
   [ ACCEPT_TAC (ISPEC `x:N word` WORD_VAL) ; ALL_TAC ] THEN
  SUBGOAL_THEN `word n = word(val (x:N word))` ASSUME_TAC THENL
   [ AP_TERM_TAC THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
  ASM_MESON_TAC[]);;

let CMQ_VAL_WORD_AND_MASK_RUNS_SYM = prove
 (`!(x:N word) (R:num->bool) (len:num->num).
     FINITE R /\
     (!s. s IN R ==> 0 < len s) /\
     (!s. s IN R ==> s + len s <= dimindex(:N)) /\
     (!s t. s IN R /\ t IN R /\ ~(s = t) ==>
            s + len s <= t \/ t + len t <= s)
     ==> val(word_and (x:N word)
                      (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word)) =
         nsum R (\s:num. 2 EXP s * ((val (x:N word) DIV 2 EXP s) MOD 2 EXP (len s)))`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN
   `word_and (x:N word)
             (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word) =
    word_and (word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word)
             (x:N word)` SUBST1_TAC THENL
   [ MATCH_ACCEPT_TAC (ISPECL
       [`x:N word`;
        `word(nsum R (\s:num. 2 EXP s * (2 EXP len s - 1))) : N word`]
       WORD_AND_SYM) ;
     ALL_TAC ] THEN
  MP_TAC (ISPECL [`x:N word`; `R:num->bool`; `len:num->num`]
                   CMQ_VAL_WORD_AND_MASK_RUNS) THEN
  ASM_REWRITE_TAC[] THEN DISCH_TAC THEN FIRST_ASSUM ACCEPT_TAC);;
(* Certified constant folding of closed word expressions.  A closed
   subterm is reduced when its size is bounded, using the kernel word
   reduction conversion; every step is a proved equality. *)
let rec cmr_q_fold_term_nodes tm =
  if is_comb tm then
    1 + cmr_q_fold_term_nodes (rator tm) + cmr_q_fold_term_nodes (rand tm)
  else if is_abs tm then 1 + cmr_q_fold_term_nodes (snd (dest_abs tm))
  else 1;;
let cmr_q_fold_max_nodes = 512;;
let rec cmr_q_fold_has_word_type tm =
  (try ignore(bridge_word_width (type_of tm)); true with _ -> false) ||
  (if is_comb tm then
     cmr_q_fold_has_word_type (rator tm) || cmr_q_fold_has_word_type (rand tm)
   else if is_abs tm then cmr_q_fold_has_word_type (snd (dest_abs tm))
   else false);;
let rec cmr_q_word_const_fold_conv tm =
  let base =
    if is_comb tm then
      MK_COMB(cmr_q_word_const_fold_conv (rator tm),
              cmr_q_word_const_fold_conv (rand tm))
    else if is_abs tm then
      let (v,b) = dest_abs tm in
      ABS v (cmr_q_word_const_fold_conv b)
    else REFL tm in
  let t = rand (concl base) in
  let ty = type_of t in
  let is_word_t =
    (try ignore(bridge_word_width ty); true with _ -> false) in
  let is_arith_t = (ty = `:num` || ty = `:int`) in
  if frees t = [] && cmr_q_fold_term_nodes t <= cmr_q_fold_max_nodes &&
     (is_word_t || is_arith_t) then
    let th1 = try cmr_q_norm_conv t with _ -> REFL t in
    let t1 = rand (concl th1) in
    let th2 =
      if is_word_t || cmr_q_fold_has_word_type t1 then
        (try WORD_REDUCE_CONV t1 with _ -> REFL t1)
      else REFL t1 in
    let t2 = rand (concl th2) in
    let th2b = try cmr_q_val_word_const_conv t2 with _ -> REFL t2 in
    let t2b = rand (concl th2b) in
    let th3 = try cmr_q_norm_conv t2b with _ -> REFL t2b in
    let th_all = TRANS th1 (TRANS th2 (TRANS th2b th3)) in
    if aconv (rand (concl th_all)) t then base else TRANS base th_all
  else base;;

let cmr_q_val_nonneg w =
  let bits = bridge_word_width (type_of w) in
  cmr_q_norm_word_th
    (SPEC w (INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_NONNEG));;

let cmr_q_val_le_width w =
  let bits = bridge_word_width (type_of w) in
  cmr_q_norm_word_th
    (SPEC w (INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_LE_WIDTH));;

let cmr_q_word_eq_to_int th =
  let t = concl th in
  if not (is_eq t) then failwith "CMR_Q: word equality expected";
  let (l,r) = dest_eq t in
  let bits = bridge_word_width (type_of l) in
  MP (ISPECL [l; r] (INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_EQ_INT)) th;;

(* T11.146.1: general kernel-certified decomposition of an arbitrary constant
   bit mask into disjoint contiguous runs.  The zero-hypothesis lemmas are
   CMQ_VAL_WORD_AND_MASK_RUNS and its symmetric form; the runtime builder
   specialises them to concrete runs and rewrites the run values to shared
   `word_subword` / `word_ushr` atoms (never a fresh independent variable for
   an already-shared shift or low subword).  Every produced row is a kernel
   theorem of the integer equality `&(val(word_and mask x)) = sum_i c_i *
   &(val(shared_i))`; no task, register, modulus or mask literal is named. *)
let cmr_q_const_ty name ty =
  mk_const(name, List.map (fun tv -> (ty, tv)) (tyvars (get_const_type name)));;

let cmr_q_mask_runs m bits =
  let two = Num.num_of_int 2 in
  if Num.lt_num m cmr_zero then None else
  let rec go i rem cur acc =
    if i >= bits then
      Some(List.rev (match cur with Some(s,l) -> (s,l)::acc | None -> acc))
    else if Num.eq_num rem cmr_zero then
      Some(List.rev (match cur with Some(s,l) -> (s,l)::acc | None -> acc))
    else
      let q = Num.quo_num rem two in
      let r = Num.mod_num rem two in
      if Num.eq_num r cmr_one then
        (match cur with
         | Some(s,l) -> go (i+1) q (Some(s,l+1)) acc
         | None -> go (i+1) q (Some(i,1)) acc)
      else
        let acc = match cur with Some(s,l) -> (s,l)::acc | None -> acc in
        go (i+1) q None acc in
  match go 0 m None [] with
  | Some rs when rs <> [] -> Some rs
  | _ -> None;;

let cmr_q_mask_runs_to_terms x bits s l =
  let wty = bridge_finty bits in
  mk_comb(mk_comb(cmr_q_const_ty "word_subword" wty, x),
          mk_pair(mk_numeral (Num.num_of_int s),
                  mk_numeral (Num.num_of_int l)));;

let cmr_q_word_ushr_tm x bits s =
  let wty = bridge_finty bits in
  mk_comb(mk_comb(cmr_q_const_ty "word_ushr" wty, x),
          mk_numeral (Num.num_of_int s));;

let cmr_q_val_num_tm w =
  let bits = bridge_word_width (type_of w) in
  mk_comb(cmr_q_const_ty "val" (bridge_finty bits), w);;

let rec cmr_q_strip_conj t =
  if is_binop `(/\):bool->bool->bool` t then
    let (a,b) = dest_binop `(/\):bool->bool->bool` t in
    cmr_q_strip_conj a @ cmr_q_strip_conj b
  else [t];;

let cmr_q_find_app_const name tm =
  let rec go t =
    if is_comb t && is_const (rator t) &&
       fst (dest_const (rator t)) = name then Some t
    else if is_comb t then
      (match go (rator t) with Some _ as r -> r | None -> go (rand t))
    else if is_abs t then go (snd (dest_abs t))
    else None in
  go tm;;

let cmr_q_mk_in_num x s =
  let c = cmr_q_const_ty "IN" `:num` in
  mk_comb(mk_comb(c, x), s);;

let cmr_q_nsum_clauses_num =
  INST_TYPE (List.map (fun tv -> (`:num`, tv))
    (type_vars_in_term (concl NSUM_CLAUSES))) NSUM_CLAUSES;;

let cmr_q_mk_set_num terms = mk_setenum(terms, `:num`);;

(* Expand `nsum s f` over an explicit finite set enumeration without the
   unbounded simplifier: apply NSUM_CLAUSES one insertion at a time, proving
   finiteness and non-membership of the head by kernel ground arithmetic. *)
let rec cmr_q_nsum_expand f s =
  match dest_setenum s with
  | [] ->
      CONV_RULE (DEPTH_CONV BETA_CONV)
        (SPEC f (CONJUNCT1 cmr_q_nsum_clauses_num))
  | x :: rest_terms ->
      let rest = cmr_q_mk_set_num rest_terms in
      let ex_rest = cmr_q_nsum_expand f rest in
      let fin_const = cmr_q_const_ty "FINITE" `:num` in
      let fin = prove(mk_comb(fin_const, rest),
                      REWRITE_TAC[FINITE_INSERT; FINITE_EMPTY]) in
      let nin = prove(mk_neg(cmr_q_mk_in_num x rest),
                      REWRITE_TAC[IN_INSERT; NOT_IN_EMPTY] THEN
                      CONV_TAC (DEPTH_CONV BETA_CONV) THEN
                      TRY (CONV_TAC NUM_REDUCE_CONV) THEN
                      TRY ARITH_TAC) in
      let step =
        MP (SPECL [x; f; rest] (CONJUNCT2 cmr_q_nsum_clauses_num)) fin in
      let step = REWRITE_RULE [EQF_INTRO nin; COND_CLAUSES] step in
      REWRITE_RULE [ex_rest] step;;

(* Convert `&(num_term)` into its integer linear form as a proved equality,
   using the additive/multiplicative numeral distribution in the kernel. *)
let rec cmr_q_num_int_th tm =
  match tm with
  | Comb(Comb(Const("+",_),a),b) when type_of a = `:num` ->
      let (ta, ia) = cmr_q_num_int_th a in
      let (tb, ib) = cmr_q_num_int_th b in
      let h = SYM (ISPECL [a;b] INT_OF_NUM_ADD) in
      let combo = MK_COMB(AP_TERM bridge_int_add_tm ta, tb) in
      (TRANS h combo, mk_binop bridge_int_add_tm ia ib)
  | Comb(Comb(Const("*",_),a),b) when type_of a = `:num` ->
      let (ta, ia) = cmr_q_num_int_th a in
      let (tb, ib) = cmr_q_num_int_th b in
      let h = SYM (ISPECL [a;b] INT_OF_NUM_MUL) in
      let combo = MK_COMB(AP_TERM bridge_int_mul_tm ta, tb) in
      (TRANS h combo, mk_binop bridge_int_mul_tm ia ib)
  | _ ->
      let t = mk_comb(`int_of_num:num->int`, tm) in
      (REFL t, t);;

(* Build the certified integer row for a constant multi-run mask AND atom.
   Returns (row theorem, run list) or None when the shape is not applicable. *)
let cmr_q_mask_runs_row atom x mask_num const_left =
  try
    let bits = bridge_word_width (type_of x) in
    let mask_low = Num.mod_num mask_num (cmr_q_pow2 bits) in
    if not (Num.eq_num mask_low mask_num) then failwith "high mask bits";
    let runs = match cmr_q_mask_runs mask_low bits with
      | Some rs -> rs | None -> failwith "no runs" in
    let ty = bridge_finty bits in
    let num_tm k = mk_numeral (Num.num_of_int k) in
    let starts = List.map fst runs in
    let r_tm = mk_fset (List.map num_tm starts) in
    let sv = mk_var("cmr_run_s", `:num`) in
    let len_body = List.fold_right (fun (s,l) acc ->
        mk_cond(mk_eq(sv, num_tm s), num_tm l, acc)) runs (num_tm 0) in
    let len_tm = mk_abs(sv, len_body) in
    let lem = if const_left then CMQ_VAL_WORD_AND_MASK_RUNS
              else CMQ_VAL_WORD_AND_MASK_RUNS_SYM in
    let inst_th = SPECL [x; r_tm; len_tm] (INST_TYPE [ty, `:N`] lem) in
    let (ant_t, concl_t) = dest_imp (concl inst_th) in
    let (lhs_t, rhs_t) = dest_eq concl_t in
    let len_eqs = List.map (fun (s,l) ->
        prove(mk_eq(mk_comb(len_tm, num_tm s), num_tm l),
          CONV_TAC (DEPTH_CONV BETA_CONV) THEN
          REWRITE_TAC[COND_CLAUSES] THEN
          CONV_TAC NUM_REDUCE_CONV)) runs in
    let dim_tm = match cmr_q_find_app_const "dimindex" ant_t with
      | Some t -> t | None -> failwith "dimindex" in
    let dim_eq = prove(mk_eq(dim_tm, num_tm bits),
        CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC NUM_REDUCE_CONV)) in
    let side_goals = cmr_q_strip_conj ant_t in
    let rec solve_disj_tac (asl,w) =
      let disjs = List.filter (fun (_,th) -> is_disj (concl th)) asl in
      match disjs with
      | (_,h) :: _ ->
          (DISJ_CASES_TAC h THENL [solve_disj_tac; solve_disj_tac]) (asl,w)
      | [] ->
          let eqs = List.filter (fun (_,th) ->
              is_eq (concl th) && is_var (lhs (concl th))) asl in
          (match eqs with
           | (_,h) :: _ -> (SUBST_ALL_TAC h THEN solve_disj_tac) (asl,w)
           | [] ->
               (ASM_REWRITE_TAC (len_eqs @ [dim_eq; COND_CLAUSES]) THEN
                TRY (CONV_TAC (DEPTH_CONV BETA_CONV)) THEN
                TRY ARITH_TAC THEN ASM_REWRITE_TAC[] THEN
                TRY ARITH_TAC THEN TRY (ASM_MESON_TAC[])) (asl,w)) in
    let side_tac i =
      if i = 0 then REWRITE_TAC[FINITE_INSERT; FINITE_EMPTY]
      else REPEAT GEN_TAC THEN REWRITE_TAC[IN_INSERT; NOT_IN_EMPTY] THEN
           REPEAT STRIP_TAC THEN solve_disj_tac in
    let side_ths = List.mapi (fun i g -> prove(g, side_tac i)) side_goals in
    let ant_th = end_itlist CONJ side_ths in
    let num_eq_th = MP inst_th ant_th in
    let w_and = rand lhs_t in
    let mask_tm =
      let word_arg =
        match w_and with
        | Comb(Comb(Const("word_and",_), a), b) ->
            if const_left then a else b
        | _ -> failwith "word_and" in
      (match word_arg with
       | Comb(Const("word",_), n) -> n
       | _ -> failwith "word mask") in
    let mask_eq_th = prove(mk_eq(mask_tm, mk_numeral mask_low),
        SIMP_TAC[NSUM_CLAUSES; FINITE_EMPTY; FINITE_INSERT; IN_INSERT;
                 NOT_IN_EMPTY; COND_CLAUSES; BETA_THM] THEN
        REWRITE_TAC len_eqs THEN CONV_TAC NUM_REDUCE_CONV) in
    let shared_word (s,l) =
      if s = 0 then cmr_q_mask_runs_to_terms x bits s l
      else if s + l = bits then cmr_q_word_ushr_tm x bits s
      else cmr_q_mask_runs_to_terms x bits s l in
    let run_eqs = List.map (fun (s,l) ->
        let lem =
          if s > 0 && s + l = bits then CMQ_VAL_RUN_USHR
          else CMQ_VAL_RUN_SUBWORD in
        let si = SPECL [x; num_tm s; num_tm l]
            (INST_TYPE [ty, `:N`] lem) in
        let (a,_) = dest_imp (concl si) in
        MP si (cmr_q_prove_num_side a)) runs in
    let (rhs_nsum_app, rhs_f_lam) = dest_comb rhs_t in
    let (_, rhs_r_arg) = dest_comb rhs_nsum_app in
    let ex_t = cmr_q_nsum_expand rhs_f_lam rhs_r_arg in
    let eq_rws = List.concat (List.map (fun s ->
        List.map (fun t ->
          if s = t then EQT_INTRO (REFL (num_tm s))
          else EQF_INTRO (prove(mk_neg(mk_eq(num_tm s, num_tm t)),
                                CONV_TAC NUM_REDUCE_CONV))) starts) starts) in
    let pow_rws = List.map (fun s ->
        prove(mk_eq(mk_binop `(EXP):num->num->num` (num_tm 2) (num_tm s),
                    mk_numeral (cmr_q_pow2 s)),
              CONV_TAC NUM_REDUCE_CONV)) starts in
    let terms = List.map (fun (s,l) ->
        mk_binop `(*):num->num->num`
          (mk_numeral (cmr_q_pow2 s))
          (cmr_q_val_num_tm (shared_word (s,l)))) runs in
    let rhs_sum = List.fold_right (fun t acc ->
        mk_binop `(+):num->num->num` t acc) terms (num_tm 0) in
    let rhs_expand_th = prove(mk_eq(rhs_t, rhs_sum),
        REWRITE_TAC [ex_t] THEN
        REWRITE_TAC (eq_rws @ [COND_CLAUSES]) THEN
        REWRITE_TAC run_eqs THEN
        REWRITE_TAC pow_rws THEN
        REFL_TAC) in
    let num_eq2 = TRANS
        (CONV_RULE (LAND_CONV (REWRITE_CONV [mask_eq_th])) num_eq_th)
        rhs_expand_th in
    let int_th0 = AP_TERM `int_of_num:num->int` num_eq2 in
    let (rhs_int_th, _) = cmr_q_num_int_th rhs_sum in
    let int_th = TRANS int_th0 rhs_int_th in
    if aconv (lhand (concl int_th)) atom then Some(int_th, runs)
    else None
  with _ -> None;;
(* Linearise generic word operations into int equalities and tight bounds.
   Returns (equality theorems, (atom, side, value, bound theorem) list). *)
(* T11.146.1: bounded certified BIDIRECTIONAL propagation between integer
   value equalities and word equalities.  Every derived theorem is obtained
   only by kernel inference from the supplied certified theorems; branch-local
   hypotheses on supplied theorems are carried through automatically by MP /
   MK_COMB / TRANS.  The loop is deterministic and bounded in rounds, new
   facts and a fixed atom scan order. *)
let cmr_q_lf_of_eq_th th =
  let t = concl th in
  if is_eq t && type_of (lhand t) = `:int` then
    match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
    | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
    | _ -> None
  else None;;

let cmr_q_lf_is_zero (xs,c) = xs = [] && Num.eq_num c cmr_zero;;

(* Recognise `&(val w) = &n` (either orientation) and return the certified
   number equality `val w = n`, preserving the source theorem's hypotheses. *)
let cmr_q_int_val_eq_info th =
  let parse th0 =
    let t = concl th0 in
    if is_eq t && type_of (lhand t) = `:int` then
      let (l,r) = dest_eq t in
      match l, r with
      | Comb(Const("int_of_num",_), (Comb(Const("val",_), w) as vt)),
        Comb(Const("int_of_num",_), n) when type_of n = `:num` ->
          Some(w, vt, n, th0)
      | _ -> None
    else None in
  match parse th with
  | Some _ as x -> x
  | None -> if is_eq (concl th) then parse (SYM th) else None;;

let cmr_q_val_eq_to_word_eq th =
  match cmr_q_int_val_eq_info th with
  | None -> None
  | Some(w, vt, n_tm, eq_th) ->
      let bits = bridge_word_width (type_of w) in
      let val_eq = EQ_MP (ISPECL [vt; n_tm] INT_OF_NUM_EQ) eq_th in
      let lem = INST_TYPE [bridge_finty bits, `:N`] CMQ_WORD_EQ_OF_VAL in
      let w_eq = MP (SPECL [w; n_tm] lem) val_eq in
      Some(w, n_tm, w_eq);;

(* Recognise a word equality with one side a closed `word n` and the other a
   non-closed word term; return it oriented as `w = word n`. *)
let cmr_q_word_eq_info th =
  let info th0 =
    let t = concl th0 in
    if is_eq t then
      let (l,r) = dest_eq t in
      let is_word tm =
        try ignore(bridge_word_width (type_of tm)); true with _ -> false in
      let is_closed_word_const tm =
        match tm with
        | Comb(Const("word",_), n) -> frees n = []
        | _ -> false in
      if is_word l && is_word r && frees l <> [] && is_closed_word_const r then
        Some(l, r, th0)
      else if is_word l && is_word r && frees r <> [] &&
              is_closed_word_const l then
        Some(r, l, SYM th0)
      else None
    else None in
  match info th with
  | Some _ as x -> x
  | None -> if is_eq (concl th) then info (SYM th) else None;;

let cmr_q_replace_word_term lhs rhs eq_th tm =
  let rec go t =
    if aconv t lhs then (eq_th, rhs)
    else if is_comb t then
      let (thf, f') = go (rator t) in
      let (tha, a') = go (rand t) in
      let t' = mk_comb(f', a') in
      if aconv t' t then (REFL t, t)
      else (MK_COMB(thf, tha), t')
    else if is_abs t then
      let (v,b) = dest_abs t in
      let (thb, b') = go b in
      if aconv b' b then (REFL t, t)
      else (ABS v thb, mk_abs(v,b'))
    else (REFL t, t) in
  go tm;;

let cmr_q_fold_atom_with_rule atom w lhs rhs rule_th =
  let (weq, w') = cmr_q_replace_word_term lhs rhs rule_th w in
  if aconv w' w then None
  else if frees w' <> [] then None
  else
    let fold = cmr_q_word_const_fold_conv w' in
    let weq_full = TRANS weq fold in
    let bits = bridge_word_width (type_of w) in
    let val_fn = cmr_q_const_ty "val" (bridge_finty bits) in
    let hint = AP_TERM `int_of_num:num->int`
        (AP_TERM val_fn weq_full) in
    let hint_n = cmr_q_norm_th hint in
    if aconv (lhand (concl hint_n)) atom then
      match bridge_lf_of_term (rand (concl hint_n)) with
      | Some([], _) -> Some hint_n
      | _ -> None
    else None;;

let cmr_q_word_eq_to_int_val_eq th =
  match cmr_q_word_eq_info th with
  | Some(w, rhs_word, eqth) when frees rhs_word = [] ->
      let bits = bridge_word_width (type_of w) in
      let val_fn = cmr_q_const_ty "val" (bridge_finty bits) in
      let hint = AP_TERM `int_of_num:num->int`
          (AP_TERM val_fn eqth) in
      let hint_n = cmr_q_norm_th hint in
      (match bridge_lf_of_term (rand (concl hint_n)) with
       | Some([], _) -> Some hint_n
       | _ -> None)
  | _ -> None;;

let cmr_q_feedback_pass_basic max_rounds max_new atoms rows extra_facts =
  let rows_ref = ref rows and extra_ref = ref extra_facts in
  let added = ref 0 in
  let present th =
    let c = concl th in
    List.exists (fun th' -> aconv (concl th') c)
      (List.map fst !rows_ref @ !extra_ref) in
  let add_word th =
    if !added < max_new && not (present th) then begin
      extra_ref := !extra_ref @ [th]; incr added; true
    end else false in
  let add_int th =
    if !added < max_new && not (present th) then
      match cmr_q_lf_of_eq_th th with
      | Some f when not (cmr_q_lf_is_zero f) ->
          rows_ref := !rows_ref @ [(th, f)]; incr added; true
      | _ -> false
    else false in
  let rec round k =
    if k >= max_rounds || !added >= max_new then ()
    else begin
      let before = !added in
      let all0 = List.map fst !rows_ref @ !extra_ref in
      List.iter (fun th ->
          match cmr_q_val_eq_to_word_eq th with
          | Some(_, _, weq) -> ignore(add_word weq)
          | None -> ()) all0;
      let all1 = List.map fst !rows_ref @ !extra_ref in
      List.iter (fun th ->
          match cmr_q_word_eq_to_int_val_eq th with
          | Some ieq -> ignore(add_int ieq)
          | None -> ()) all1;
      let all2 = List.map fst !rows_ref @ !extra_ref in
      let rules = List.fold_left (fun acc th ->
          match cmr_q_word_eq_info th with
          | Some(lhs, rhs, eqth)
              when frees rhs = [] && frees lhs <> [] ->
              if List.exists (fun (l,r,_) -> aconv l lhs && aconv r rhs) acc
              then acc else acc @ [(lhs, rhs, eqth)]
          | _ -> acc) [] all2 in
      List.iter (fun atom ->
          match cmr_q_dest_val_atom atom with
          | Some w when frees w <> [] ->
              List.iter (fun (lhs, rhs, rule_th) ->
                  match cmr_q_fold_atom_with_rule atom w lhs rhs rule_th with
                  | Some eqth -> ignore(add_int eqth)
                  | None -> ()) rules
          | _ -> ()) atoms;
      if !added = before then ()
      else round (k + 1)
    end in
  round 0;
  (!rows_ref, !extra_ref);;
let cmr_q_linearise_word_ops atoms word_eq_thms =
  let rows = ref [] and bounds = ref [] in
  let add_row th =
    let thn = cmr_q_norm_word_th th in
    let c = concl thn in
    if not (List.exists (fun th' -> aconv (concl th') c) !rows) then
      rows := !rows @ [thn] in
  let add_bound atom side v th =
    let thn = cmr_q_norm_word_th th in
    bounds := !bounds @ [(atom, side, v, thn)] in
  let add_unary_row x =
    match cmr_q_unary_bitval_thm (bridge_word_width (type_of x)) x with
    | None -> ()
    | Some th ->
        (match concl th with
         | Comb(Comb(Const("=",_), lhs), _) ->
             (match cmr_q_dest_val_atom lhs with
              | Some xw when aconv xw x -> add_row th
              | _ -> ())
         | _ -> ()) in
  let add_unary_split_rows x k =
    let bits = bridge_word_width (type_of x) in
    let k_int = try Num.int_of_num (dest_numeral k) with _ -> -1 in
    if k_int <= 0 || k_int > bits then ()
    else match cmr_q_unary_split_info x with
      | None -> ()
      | Some(b, complement) ->
          List.iter add_row (cmr_q_unary_split_thms bits b complement k_int) in
  let split_done = ref [] in
  let register_split x k =
    let bits = bridge_word_width (type_of x) in
    let k_int = try Num.int_of_num (dest_numeral k) with _ -> -1 in
    if k_int <= 0 || k_int > bits then ()
    else if List.exists (fun (x',k') -> aconv x x' && aconv k k') !split_done then ()
    else begin
      let th = cmr_q_imp_inst bits CMQ_VAL_DIVMOD_SUBWORD [x; k] in
      let thn = cmr_q_norm_word_th th in
      let t = concl thn in
      if is_eq t then begin
        let (lhs, rhs) = dest_eq t in
        match rhs with
        | Comb(Comb(Const("int_add",_), mulpart), lo_atom) ->
            (match mulpart with
             | Comb(Comb(Const("int_mul",_), coefv), hi_atom) ->
                 (match cmr_q_dest_val_atom lhs, cmr_q_dest_val_atom hi_atom,
                        cmr_q_dest_val_atom lo_atom with
                  | Some lw, Some hw, Some low when aconv lw x ->
                      add_row thn;
                      add_unary_row x;
                      add_unary_split_rows x k;
                      add_bound hi_atom 0 cmr_zero (cmr_q_val_nonneg hw);
                      add_bound lo_atom 0 cmr_zero (cmr_q_val_nonneg low);
                      let hi_hi_th = cmr_q_norm_word_th
                          (cmr_q_imp_inst bits CMQ_VAL_USHR_HI_INT [x; k]) in
                      (match concl hi_hi_th with
                       | Comb(Comb(Const("int_le",_), hlhs), hrhs)
                           when aconv hlhs hi_atom ->
                           (match bridge_lf_of_term hrhs with
                            | Some([], hv) -> add_bound hi_atom 1 hv hi_hi_th
                            | _ -> ())
                       | _ -> ());
                      let lo_hi_th = cmr_q_norm_word_th
                          (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_HI [x; k]) in
                      (match concl lo_hi_th with
                       | Comb(Comb(Const("int_le",_), llhs), lrhs)
                           when aconv llhs lo_atom ->
                           (match bridge_lf_of_term lrhs with
                            | Some([], lv) -> add_bound lo_atom 1 lv lo_hi_th
                            | _ -> ())
                       | _ -> ());
                      split_done := (x, k) :: !split_done
                  | _ -> ())
             | _ -> ())
        | _ -> ()
      end
    end in
  let bits_of w = bridge_word_width (type_of w) in
  let mask_row atom x maskw m const_left =
    let handled = ref false in
    (match cmr_q_elim_mask_exponent m (bits_of x) with
     | None -> ()
     | Some k ->
         (try
            let ktm = mk_numeral (Num.num_of_int k) in
            let lem = if const_left then CMQ_VAL_MASK_LOW_HALF
                      else CMQ_VAL_MASK_LOW_HALF_SYM in
            let th = cmr_q_norm_word_th (cmr_q_imp_inst (bits_of x) lem [x; ktm]) in
            if is_eq (concl th) then begin
              let (lhs, _) = dest_eq (concl th) in
              if aconv lhs atom then begin
                add_row th;
                register_split x ktm;
                handled := true
              end
            end
          with _ -> ()));
    if not !handled then
      (match cmr_q_mask_runs_row atom x m const_left with
       | Some(th, runs) ->
           add_row th;
           List.iter (fun (s,l) ->
               if s = 0 && l > 0 && l <= bits_of x then
                 register_split x (mk_numeral (Num.num_of_int l))
               else if s > 0 && s + l = bits_of x then
                 register_split x (mk_numeral (Num.num_of_int s))
             ) runs
       | None -> ()) in
  let or_mask_spec w1 w2 =
    let bits = bits_of w1 in
    if bits_of w2 <> bits then None
    else
      let spec t =
        match cmr_q_word_const t with
        | Some m ->
            (match cmr_q_elim_high_mask_exponent m bits with
             | Some k -> Some(k, false)
             | None -> None)
        | None ->
            (match cmr_q_word_not_const t with
             | Some m ->
                 (match cmr_q_elim_not_mask_exponent m bits with
                  | Some k -> Some(k, true)
                  | None -> None)
             | None -> None) in
      match spec w1, spec w2 with
      | Some(k, is_not), None -> Some(w2, k, is_not, true)
      | None, Some(k, is_not) -> Some(w1, k, is_not, false)
      | _ -> None in
  let or_mask_lemma is_not const_left =
    match is_not, const_left with
    | false, true -> CMQ_VAL_WORD_OR_HIGH_MASK_SYM
    | false, false -> CMQ_VAL_WORD_OR_HIGH_MASK
    | true, true -> CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM
    | true, false -> CMQ_VAL_WORD_OR_HIGH_MASK_NOT in
  let or_mask_row atom w1 w2 =
    match or_mask_spec w1 w2 with
    | None -> ()
    | Some(x, k, is_not, const_left) ->
        (try
           let bits = bits_of x in
           let ktm = mk_numeral (Num.num_of_int k) in
           let lem = or_mask_lemma is_not const_left in
           let th = cmr_q_norm_word_th (cmr_q_imp_inst bits lem [x; ktm]) in
           if is_eq (concl th) then begin
             let (lhs, _) = dest_eq (concl th) in
             if aconv lhs atom then begin
               add_row th;
               register_split x ktm
             end
           end
         with _ -> ()) in
  List.iter (fun atom ->
      match cmr_q_dest_val_atom atom with
      | None -> ()
      | Some w ->
          add_unary_row w;
          (match cmr_q_word_binary "word_and" w with
           | Some(w1, w2) ->
               (match cmr_q_word_const w1, cmr_q_word_const w2 with
                | Some m, _ -> mask_row atom w2 w1 m true
                | None, Some m -> mask_row atom w1 w2 m false
                | None, None -> ())
           | None ->
               (match cmr_q_word_binary "word_or" w with
                | Some(w1, w2) -> or_mask_row atom w1 w2
                | None ->
               (match cmr_q_word_subword w with
                | Some(jw, ki, li) ->
                    (match cmr_q_word_binary "word_join" jw with
                     | Some(h, l) ->
                         (try
                            let kv = dest_numeral ki and lv = dest_numeral li in
                            let bits = bits_of h in
                            if bits_of l = bits &&
                               not (cmr_q_is_word_const h || cmr_q_is_word_const l) &&
                               Num.eq_num lv (Num.num_of_int bits) &&
                               Num.le_num kv (Num.num_of_int bits)
                            then begin
                              let th = cmr_q_norm_word_th
                                  (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ki]) in
                              let (lhs,_) = dest_eq (concl th) in
                              if aconv lhs atom then begin
                                add_row th;
                                register_split h ki;
                                register_split l ki
                              end
                            end
                            else begin
                              (* plain low-subword atom *)
                              match cmr_q_word_subword w with
                              | Some(x, i, l) ->
                                  (try
                                     if Num.eq_num (dest_numeral i) cmr_zero &&
                                        Num.le_num (dest_numeral l) (Num.num_of_int (bits_of x))
                                     then register_split x l
                                   with _ -> ())
                              | None -> ()
                            end
                          with _ -> ())
                     | None ->
                         (match cmr_q_word_subword w with
                          | Some(x, i, l) ->
                              (try
                                 if Num.eq_num (dest_numeral i) cmr_zero &&
                                    Num.le_num (dest_numeral l) (Num.num_of_int (bits_of x))
                                 then register_split x l
                               with _ -> ())
                          | None -> ()))
                | None ->
                    (match cmr_q_word_shift "word_ushr" w with
                     | Some(x, k) ->
                         (try
                            if Num.le_num (dest_numeral k) (Num.num_of_int (bits_of x))
                            then register_split x k
                          with _ -> ())
                     | None -> ()))))
    ) atoms;
  (* Word equality theorems from the context. *)
  let handle_shl eq_th op_word other =
    match cmr_q_word_shift "word_shl" op_word with
    | Some(x, k) ->
        (try
           let bits = bits_of x in
           let kv = dest_numeral k in
           if Num.eq_num (Num.mult_num (Num.num_of_int 2) kv)
                 (Num.num_of_int bits) then begin
             let th_val = cmr_q_norm_word_th
                 (cmr_q_imp_inst bits CMQ_VAL_SHL_LOW [x; k]) in
             let th_eq_int = cmr_q_word_eq_to_int eq_th in
             let th_row = TRANS (SYM th_eq_int) th_val in
             add_row th_row;
             register_split x k
           end
         with _ -> ())
    | None -> () in
  let handle_ushr eq_th op_word other =
    match cmr_q_word_shift "word_ushr" op_word with
    | Some(x, k) ->
        (try
           let bits = bits_of x in
           if Num.le_num (dest_numeral k) (Num.num_of_int bits) then begin
             let th_eq_int = cmr_q_word_eq_to_int eq_th in
             add_row (SYM th_eq_int);
             register_split x k
           end
         with _ -> ())
    | None -> () in
  let handle_join_subword eq_th op_word other =
    match cmr_q_word_subword op_word with
    | Some(jw, ki, li) ->
        (match cmr_q_word_binary "word_join" jw with
         | Some(h, l) ->
             (try
                let bits = bits_of h in
                let kv = dest_numeral ki and lv = dest_numeral li in
                if bits_of l = bits &&
                   not (cmr_q_is_word_const h) && not (cmr_q_is_word_const l) &&
                   Num.eq_num lv (Num.num_of_int bits) &&
                   Num.le_num kv (Num.num_of_int bits)
                then begin
                  let th_val = cmr_q_norm_word_th
                      (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ki]) in
                  let th_eq_int = cmr_q_word_eq_to_int eq_th in
                  let th_row = TRANS (SYM th_eq_int) th_val in
                  add_row th_row;
                  register_split h ki;
                  register_split l ki
                end
              with _ -> ())
         | None -> ())
    | None -> () in
  let handle_mask eq_th op_word other =
    match cmr_q_word_binary "word_and" op_word with
    | Some(w1, w2) ->
        (match cmr_q_word_const w1, cmr_q_word_const w2 with
         | Some m, _ | None, Some m ->
             let x = if cmr_q_is_word_const w1 then w2 else w1 in
             let const_left = cmr_q_is_word_const w1 in
             (try
                match cmr_q_elim_mask_exponent m (bits_of x) with
                | None -> ()
                | Some k ->
                    let ktm = mk_numeral (Num.num_of_int k) in
                    let lem = if const_left then CMQ_VAL_MASK_LOW_HALF
                              else CMQ_VAL_MASK_LOW_HALF_SYM in
                    let th_val = cmr_q_norm_word_th
                        (cmr_q_imp_inst (bits_of x) lem [x; ktm]) in
                    let th_eq_int = cmr_q_word_eq_to_int eq_th in
                    let th_row = TRANS (SYM th_eq_int) th_val in
                    add_row th_row;
                    register_split x ktm
              with _ -> ())
         | _ -> ())
    | None -> () in
  let handle_or_mask eq_th op_word other =
    match cmr_q_word_binary "word_or" op_word with
    | Some(w1, w2) ->
        (match or_mask_spec w1 w2 with
         | None -> ()
         | Some(x, k, is_not, const_left) ->
             (try
                let bits = bits_of x in
                let ktm = mk_numeral (Num.num_of_int k) in
                let lem = or_mask_lemma is_not const_left in
                let th_val = cmr_q_norm_word_th
                    (cmr_q_imp_inst bits lem [x; ktm]) in
                let th_eq_int = cmr_q_word_eq_to_int eq_th in
                let th_row = TRANS (SYM th_eq_int) th_val in
                add_row th_row;
                register_split x ktm
              with _ -> ()))
    | None -> () in
  List.iter (fun th ->
      let t = concl th in
      let is_word_eq =
        is_eq t &&
        (try ignore(bridge_word_width (type_of (lhand t))); true with _ -> false) in
      if is_word_eq then begin
        let (l,r) = dest_eq t in
        let orient op_test =
          if op_test l then Some(th, l, r)
          else if op_test r then Some(SYM th, r, l)
          else None in
        let is_shl x =
          match cmr_q_word_shift "word_shl" x with Some _ -> true | None -> false in
        let is_ushr x =
          match cmr_q_word_shift "word_ushr" x with Some _ -> true | None -> false in
        let is_join_sub x =
          match cmr_q_word_subword x with
          | Some(jw,_,_) -> (match cmr_q_word_binary "word_join" jw with Some _ -> true | None -> false)
          | None -> false in
        let is_mask x =
          match cmr_q_word_binary "word_and" x with
          | Some(a,b) -> cmr_q_is_word_const a || cmr_q_is_word_const b
          | None -> false in
        let is_or_mask x =
          let is_not_const t = match cmr_q_word_not_const t with Some _ -> true | None -> false in
          match cmr_q_word_binary "word_or" x with
          | Some(a,b) -> cmr_q_is_word_const a || cmr_q_is_word_const b ||
                         is_not_const a || is_not_const b
          | None -> false in
        let handle_one = ref false in
        (match orient is_shl with
         | Some(th',op,other) -> handle_shl th' op other; handle_one := true
         | None -> ());
        if not !handle_one then
          (match orient is_join_sub with
           | Some(th',op,other) -> handle_join_subword th' op other; handle_one := true
           | None -> ());
        if not !handle_one then
          (match orient is_mask with
           | Some(th',op,other) -> handle_mask th' op other; handle_one := true
           | None -> ());
        if not !handle_one then
          (match orient is_or_mask with
           | Some(th',op,other) -> handle_or_mask th' op other; handle_one := true
           | None -> ());
        if not !handle_one then
          (match orient is_ushr with
           | Some(th',op,other) -> handle_ushr th' op other; handle_one := true
           | None -> ())
      end) word_eq_thms;
  (* ---- Compositional word normalisation pass (T11.145.2). ---- *)
  (* The exact unary bitval-mask rows already handle word_neg/word_not of
     `word(bitval b)` compositions; keep those canonical and add the
     general rules only for atoms outside that special family. *)
  let unary_bitval_row_atom th =
    match concl th with
    | Comb(Comb(Const("=",_),l), _) ->
        (match cmr_q_dest_val_atom l with
         | Some w -> cmr_q_unary_bitval_thm (bits_of w) w <> None
         | None -> false)
    | _ -> false in
  let add_complement_row x =
    if frees x <> [] then
      try
        let bits = bits_of x in
        let th = cmr_q_imp_inst bits CMQ_VAL_WORD_NOT_GEN [x] in
        if not (unary_bitval_row_atom th) then add_row th
      with _ -> () in
  let add_shl_rows x k =
    try
      let bits = bits_of x in
      let k_int = Num.int_of_num (dest_numeral k) in
      if frees x <> [] && k_int >= 0 && k_int <= bits then begin
        let ktm = mk_numeral (Num.num_of_int k_int) in
        (try add_row (cmr_q_imp_inst bits CMQ_VAL_SHL_SUBWORD_GEN [x; ktm])
         with _ -> ());
        (try add_row (cmr_q_imp_inst bits CMQ_VAL_SHL_USHR_RECON [x; ktm])
         with _ -> ());
        register_split x ktm
      end
    with _ -> () in
  let add_xor_row a b =
    if frees a <> [] || frees b <> [] then
      try
        let bits = bits_of a in
        if bits_of b = bits then
          add_row (cmr_q_imp_inst bits CMQ_VAL_WORD_ADD_AND_XOR_INT [a; b])
      with _ -> () in
  let add_sub_row a b =
    if frees a <> [] || frees b <> [] then
      try
        let bits = bits_of a in
        if bits_of b = bits then
          add_row (cmr_q_imp_inst bits CMQ_VAL_WORD_SUB_BORROW [a; b])
      with _ -> () in
  let add_neg_row a =
    if frees a <> [] then
      try
        let bits = bits_of a in
        let th = cmr_q_imp_inst bits CMQ_VAL_WORD_NEG_INT [a] in
        if not (unary_bitval_row_atom th) then add_row th
      with _ -> () in
  let finty_of_term t =
    match type_of t with
    | Tyapp("word",[n]) -> n
    | _ -> failwith "not a word" in
  let add_join_row w a b =
    try
      let wa = bits_of a and wb = bits_of b and wr = bits_of w in
      if wr = wa + wb && (frees a <> [] || frees b <> []) then begin
        let th = INST_TYPE
            [finty_of_term a, `:M`; finty_of_term b, `:N`;
             finty_of_term w, `:P`] CMQ_VAL_WORD_JOIN_INT in
        let th = SPECL [a; b] th in
        let side = fst (dest_imp (concl th)) in
        let th = cmr_q_norm_word_th (MP th (cmr_q_prove_num_side side)) in
        add_row th
      end
    with _ -> () in
  let add_subword_rows w x ki li =
    try
      let bits_x = bits_of x and bits_w = bits_of w in
      let kv = dest_numeral ki and lv = dest_numeral li in
      let k_int = Num.int_of_num kv and l_int = Num.int_of_num lv in
      if k_int = 0 && l_int >= 0 && l_int <= bits_x && frees x <> [] then
        register_split x (mk_numeral (Num.num_of_int l_int));
      if bits_x = bits_w && k_int >= 0 && l_int >= 0 &&
         k_int + l_int >= bits_x && frees x <> [] then begin
        let thw = cmr_q_imp_inst bits_x WORD_SUBWORD_AS_USHR [x; ki; li] in
        add_row (cmr_q_word_eq_to_int thw)
      end
    with _ -> () in
  let seen_word = ref [] in
  let collected = ref [] in
  let mark_word w =
    if List.exists (aconv w) !seen_word then false
    else (seen_word := w :: !seen_word; collected := w :: !collected; true) in
  let rec walk_term t =
    if (try ignore(bridge_word_width (type_of t)); true with _ -> false)
    then walk_word t
    else if is_comb t then begin
      walk_term (rator t);
      walk_term (rand t)
    end else if is_abs t then
      walk_term (snd (dest_abs t))
    else ()
  and walk_word w =
    if mark_word w then begin
      let rec walk_args u =
        if is_comb u then begin
          let (f,a) = dest_comb u in
          walk_term a; walk_args f
        end else if is_abs u then walk_args (snd (dest_abs u)) else () in
      walk_args w
    end in
  List.iter (fun atom ->
      match cmr_q_dest_val_atom atom with
      | Some w -> walk_word w
      | None -> ()) atoms;
  List.iter (fun th ->
      let t = concl th in
      if is_eq t &&
         (try ignore(bridge_word_width (type_of (lhand t))); true with _ -> false)
      then walk_term (lhand t)
    ) word_eq_thms;
  (* Complement rows are added before the other new rows so that, after
     the final reversal, the shift rows precede the complement row in the
     elimination basis: a shift row may introduce the complemented word
     value that the complement row then eliminates. *)
  List.iter (fun w ->
      match cmr_q_word_not_operand w with
      | Some x -> add_complement_row x
      | None -> ()) !collected;
  List.iter (fun w ->
      (match cmr_q_word_shift "word_shl" w with
       | Some(x,k) -> add_shl_rows x k
       | None -> ());
      (match cmr_q_word_shift "word_ushr" w with
       | Some(x,k) ->
           (try
              let bits = bits_of x in
              let k_int = Num.int_of_num (dest_numeral k) in
              if frees x <> [] && k_int >= 0 && k_int <= bits then begin
                let j = bits - k_int in
                let jtm = mk_numeral (Num.num_of_int j) in
                add_shl_rows x jtm;
                register_split x k
              end
            with _ -> ())
       | None -> ());
      (match cmr_q_word_binary "word_xor" w with
       | Some(a,b) -> add_xor_row a b
       | None -> ());
      (match cmr_q_word_binary "word_sub" w with
       | Some(a,b) -> add_sub_row a b
       | None -> ());
      (match w with
       | Comb(Const("word_neg",_), a) -> add_neg_row a
       | _ -> ());
      (match cmr_q_word_binary "word_join" w with
       | Some(a,b) -> add_join_row w a b
       | None -> ());
      (match cmr_q_word_subword w with
       | Some(x,ki,li) -> add_subword_rows w x ki li
       | None -> ())
    ) !collected;
  (List.rev !rows, List.rev !bounds);;

(* Derive linear product upper bounds from nonlinear decoded product rows
   `K * val h + val l = val u * val v' with K = 2^(word width of a factor). *)
let cmr_q_parse_scaled_sum t =
  match t with
  | Comb(Comb(Const("int_add",_), a), b) ->
      let scaled = match a with
        | Comb(Comb(Const("int_mul",_), c), h) ->
            (match bridge_lf_num c with Some K -> Some(K, h, b) | None -> None)
        | _ -> None in
      (match scaled with
       | Some _ -> scaled
       | None ->
           (match b with
            | Comb(Comb(Const("int_mul",_), c), h) ->
                (match bridge_lf_num c with Some K -> Some(K, h, a) | None -> None)
            | _ -> None))
  | _ -> None;;

let cmr_q_parse_val_product t =
  match t with
  | Comb(Comb(Const("int_mul",_), a), b) ->
      (match cmr_q_dest_val_atom a, cmr_q_dest_val_atom b with
       | Some wa, Some wb -> Some(a, wa, b, wb)
       | _ -> None)
  | _ -> None;;

let cmr_q_derive_product_bounds asl_thms =
  let facts = ref [] in
  let add_fact th =
    let thn = cmr_q_norm_th th in
    if not (List.exists (fun th' -> aconv (concl th') (concl thn)) !facts) then
      facts := !facts @ [thn] in
  List.iter (fun th ->
      let t = concl th in
      if is_eq t && type_of (lhand t) = `:int` then begin
        let (l, r) = dest_eq t in
        let parsed =
          match cmr_q_parse_scaled_sum l, cmr_q_parse_val_product r with
          | Some(K, h, lo), Some(u, wu, v, wv) -> Some(K, h, lo, u, wu, v, wv, th)
          | _ ->
              (match cmr_q_parse_scaled_sum r, cmr_q_parse_val_product l with
               | Some(K, h, lo), Some(u, wu, v, wv) -> Some(K, h, lo, u, wu, v, wv, SYM th)
               | _ -> None) in
        match parsed with
        | None -> ()
        | Some(K, h, lo, u, wu, v, wv, eq_th) ->
            (* check the scaled term is K * h (constant on the left) *)
            let scaled_ok =
              match lhand (concl eq_th) with
              | Comb(Comb(Const("int_add",_), st), _) ->
                  (match st with
                   | Comb(Comb(Const("int_mul",_), c), hh) ->
                       (match bridge_lf_num c with
                        | Some K' -> Num.eq_num K' K && aconv hh h
                        | None -> false)
                   | _ -> false)
              | _ -> false in
            if scaled_ok then begin
              let try_direction oriented_th u_atom w_u v_atom w_v =
                let bits = bridge_word_width (type_of w_u) in
                if Num.eq_num K (cmr_q_pow2 bits) then begin
                  try
                    let u_le_th = cmr_q_val_le_width w_u in
                    let u_bound =
                      match concl u_le_th with
                      | Comb(Comb(Const("int_le",_), ul), ur)
                          when aconv ul u_atom -> Some ur
                      | _ -> None in
                    match u_bound with
                    | None -> ()
                    | Some btm ->
                        let v_nonneg = cmr_q_val_nonneg w_v in
                        let lem = ISPECL
                            [bridge_int_lit K; h; lo; u_atom; v_atom; btm]
                            CMQ_PROD_BOUND in
                        let th1 = MP lem oriented_th in
                        let th2 = MP th1 v_nonneg in
                        let th3 = MP th2 u_le_th in
                        add_fact th3
                  with _ -> ()
                end in
              let eq_comm = CONV_RULE
                  (RAND_CONV (ONCE_REWRITE_CONV [INT_MUL_SYM])) eq_th in
              try_direction eq_th u wu v wv;
              try_direction eq_comm v wv u wu
            end
      end) asl_thms;
  !facts;;

(* Generic bitwise-AND linearisation.  For every `word_and x y` atom whose
   operands are not word constants, add the exact integer identity
   `val x + val y = val(word_and x y) + val(word_or x y)` and the two
   monotonicity bounds `val(word_and x y) <= val x`, `<= val y`.  Word-or
   atoms receive their normal word-width bounds in the table.  No task,
   register, modulus or atom name is inspected. *)
let cmr_q_word_and_linearise atoms =
  let rows = ref [] and facts = ref [] in
  let add_row th =
    let c = concl th in
    if not (List.exists (fun th2 -> aconv (concl th2) c) !rows) then
      rows := !rows @ [th] in
  let add_fact th =
    let c = concl th in
    if not (List.exists (fun th2 -> aconv (concl th2) c) !facts) then
      facts := !facts @ [th] in
  let val_atom w =
    let bits = bridge_word_width (type_of w) in
    let theta = List.map (fun tv -> (bridge_finty bits, tv))
        (tyvars (get_const_type "val")) in
    mk_comb(`int_of_num:num->int`, mk_comb(mk_const("val", theta), w)) in
  let is_const t = cmr_q_is_word_const t in
  let is_and t =
    match cmr_q_word_binary "word_and" t with Some _ -> true | None -> false in
  let rec leaves w =
    match cmr_q_word_binary "word_and" w with
    | Some(a,b) when not (is_const a || is_const b) -> leaves a @ leaves b
    | _ -> [w] in
  let rec prove_le w l =
    if aconv w l then ISPEC (val_atom l) INT_LE_REFL
    else
      match cmr_q_word_binary "word_and" w with
      | Some(a,b) when not (is_const a || is_const b) ->
          let bits = bridge_word_width (type_of a) in
          let inst = INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_WORD_AND_LE in
          let conj = SPECL [a;b] inst in
          let in_a = List.exists (fun lf -> aconv lf l) (leaves a) in
          let h = if in_a then CONJUNCT1 conj else CONJUNCT2 conj in
          let other = if in_a then a else b in
          if aconv other l then h
          else MP (ISPECL [val_atom w; val_atom other; val_atom l] INT_LE_TRANS)
                 (CONJ h (prove_le other l))
      | _ -> ISPEC (val_atom w) INT_LE_REFL in
  let rec process w =
    match cmr_q_word_binary "word_and" w with
    | Some(a,b) when not (is_const a || is_const b) ->
        process a; process b;
        let bits = bridge_word_width (type_of a) in
        let inst = INST_TYPE [bridge_finty bits, `:N`] CMQ_VAL_WORD_ADD_AND_OR in
        add_row (SPECL [a;b] inst);
        List.iter (fun l -> add_fact (prove_le w l)) (leaves w)
    | _ -> () in
  List.iter (fun atom ->
      match cmr_q_dest_val_atom atom with
      | Some w when is_and w -> process w
      | _ -> ()) atoms;
  (!rows, !facts);;
(* T11.147.2: deterministic witness sampling and candidate-strategy
   refutation core (shared blockws).  A validated assignment may only
   defer a candidate-strategy pair behind surviving pairs; it never skips a
   proof obligation or branch.  The bounds callback is supplied by
   the caller from the certified bound table; premise_terms are the certified
   premise conclusions. *)
let cmr_q_witness_collect_atoms terms initial =
  let add acc a =
    if List.exists (aconv a) acc then acc else acc @ [a] in
  let rec walk acc t =
    let acc =
      match t with
      | Comb(Const("int_of_num",_), _) when frees t <> [] -> add acc t
      | _ -> acc in
    if is_comb t then walk (walk acc (rator t)) (rand t)
    else if is_abs t then walk acc (snd (dest_abs t))
    else acc in
  List.fold_left walk initial terms;;

let cmr_q_witness_word_atom_acc add acc t =
  let rec walk acc u =
    let acc =
      match u with
      | Comb(Const("val",_), w) when ws_is_word_leaf w && is_var w ->
          add acc (ws_mk_val_atom w)
      | _ ->
          if is_var u && ws_is_word_leaf u &&
             (try ws_is_word_type (type_of u) with _ -> false)
          then add acc (ws_mk_val_atom u) else acc in
    if is_comb u then walk (walk acc (rator u)) (rand u)
    else if is_abs u then walk acc (snd (dest_abs u))
    else acc in
  walk acc t;;

let cmr_q_witness_filter pnum d_form candidates ~rows ~atoms ~free_atoms
    ~bounds ~premise_terms ~sem_terms =
  try
    let add_atom acc a =
      if List.exists (aconv a) acc then acc else acc @ [a] in
    let base_atoms = List.fold_left add_atom [] atoms in
    let row_atoms =
      List.fold_left (fun acc (xs,_) ->
          List.fold_left (fun acc (a,_) -> add_atom acc a) acc xs)
        base_atoms rows in
    let universe = cmr_q_witness_collect_atoms premise_terms row_atoms in
    let universe =
      List.fold_left (fun acc a -> add_atom acc a) universe free_atoms in
    let word_eq_terms = List.filter (fun t ->
        is_eq t &&
        (try ws_is_word_type (type_of (lhand t)) with _ -> false))
        sem_terms in
    let word_input_atoms =
      List.fold_left (fun acc t ->
          cmr_q_witness_word_atom_acc add_atom acc t)
        [] word_eq_terms in
    let defined_word_atoms =
      List.fold_left (fun acc t ->
          if not (is_eq t) ||
             not (try ws_is_word_type (type_of (lhand t)) with _ -> false)
          then acc else
          let (l,r) = dest_eq t in
          let var_atom w =
            if ws_is_word_leaf w && is_var w then Some(ws_mk_val_atom w)
            else None in
          match var_atom l, var_atom r with
          | Some a, None when not (ws_is_word_leaf r) -> add_atom acc a
          | None, Some a when not (ws_is_word_leaf l) -> add_atom acc a
          | _ -> acc) [] word_eq_terms in
    let universe =
      List.fold_left (fun acc a -> add_atom acc a)
        universe word_input_atoms in
    let natoms = List.length universe in
    if natoms = 0 || natoms > 512 then (ws_empty_batch, []) else begin
      let atom_arr = Array.of_list universe in
      let find_idx = ws_make_term_index atom_arr in
      let bounds_arr = Array.map bounds atom_arr in
      let free_specs = ref [] in
      let seen_free = ref [] in
      let add_free a =
        if not (List.exists (aconv a) !seen_free) then begin
          seen_free := a :: !seen_free;
          match find_idx a with
          | Some i ->
              let kind =
                match ws_dest_val_word_atom a with
                | Some w -> ws_free_kind_word (ws_word_bits w)
                | None ->
                    (match ws_dest_bitval_atom a with
                     | Some _ -> ws_free_kind_bit
                     | None -> ws_free_kind_int) in
              free_specs := !free_specs @ [(i, kind)]
          | None -> ()
        end in
      List.iter add_free free_atoms;
      List.iter (fun a ->
          if not (List.exists (aconv a) defined_word_atoms) then
            add_free a) word_input_atoms;
      (if cmr_dbg_enabled then
         cmr_dbg_msg (Printf.sprintf
           "WITNESS_CTX atoms=%d rows=%d free_specs=%d premises=%d sem=%d"
           natoms (List.length rows) (List.length !free_specs)
           (List.length premise_terms) (List.length sem_terms)));
      let batch = ws_sample_batch
          ~atoms:atom_arr
          ~rows
          ~bounds:bounds_arr
          ~free_specs:!free_specs
          ~semantic_terms:sem_terms
          ~premise_terms
          ~n_samples:cmr_q_witness_samples
          ~allow_rref:true
          ~rational_samples:cmr_q_witness_rational_samples in
      (if cmr_dbg_enabled then begin
         cmr_dbg_msg ("WITNESS_RREF reason=" ^ !ws_rref_reason);
         cmr_dbg_msg ("WITNESS_FAIL info=" ^ !ws_fail_info)
       end);
      let cand_arr = Array.of_list candidates in
      let ncand = Array.length cand_arr in
      let r_forms = Array.map (fun (_,_,q_form) ->
          bridge_lf_add d_form (bridge_lf_neg (bridge_lf_scale pnum q_form)))
          cand_arr in
      let refuted = Hashtbl.create 64 in
      let record idx strat cls rval =
        let key = (idx, strat) in
        match Hashtbl.find_opt refuted key with
        | None -> Hashtbl.replace refuted key (cls, rval)
        | Some (old_cls, _) ->
            if cls < old_cls then Hashtbl.replace refuted key (cls, rval) in
      List.iter (fun sample ->
          let vals = ws_result_vals sample in
          let lookup = ws_lookup_with_index atom_arr vals find_idx in
          for idx = 0 to ncand - 1 do
            let form = r_forms.(idx) in
            List.iter (fun strat ->
                let (lo, hi) = cmr_q_strategy_envelope pnum strat in
                try
                  let rval = ws_eval_lf_lookup lookup form in
                  if not (Num.le_num lo rval && Num.lt_num rval hi) then
                    record idx strat (ws_result_class sample) rval
                with Failure _ -> ()) cmr_q_strategy_names
          done) (ws_batch_valid batch);
      let refuted_list =
        Hashtbl.fold (fun (idx,strat) (cls,rval) acc ->
            (idx,strat,cls,rval) :: acc) refuted [] in
      let refuted_list =
        List.sort (fun (i1,s1,_,_) (i2,s2,_,_) ->
            let c = compare i1 i2 in
            if c <> 0 then c else compare s1 s2) refuted_list in
      (batch, refuted_list)
    end
  with Failure _ -> (ws_empty_batch, []);;

(* ------------------------------------------------------------------------- *)
(* T11.147.3/.4: certified progress bundle and dependency-driven bounded     *)
(* fixed-point exchange between certified fact domains.                     *)
(*                                                                           *)
(* Each domain (word equalities, exact integer relationships, interval       *)
(* bounds, modular congruences, conditional carry/borrow facts and           *)
(* validated countermodels) is a component abstraction in the reduced-       *)
(* product / iterated-reduction sense (P.~Cousot, R.~Cousot & L.~Mauborgne,  *)
(* "The Reduced Product of Abstract Domains and the Combination of Decision  *)
(* Procedures", FoSSaCS 2011).  Reduction rules are activated only for newly *)
(* derived facts in a domain they depend on, and the iterated reduction is   *)
(* bounded in rounds, new facts and a fixed deterministic scan order.        *)
(* Every theorem in a bundle is an existing kernel proof object;             *)
(* branch-local theorems are moved to implications by DISCH.  No new axioms, *)
(* oracles or unchecked assumptions are introduced.                          *)
(* ------------------------------------------------------------------------- *)

let cmr_q_retention_enabled =
  ref (try
         let v = Sys.getenv "TEKMERION_CMR_RETAIN" in
         not (v = "off" || v = "0" || v = "legacy" || v = "false")
       with Not_found -> true);;
let cmr_q_retention_name () =
  if !cmr_q_retention_enabled then "on" else "off";;
let cmr_q_exchange_enabled =
  ref (try
         let v = Sys.getenv "TEKMERION_CMR_EXCHANGE" in
         not (v = "off" || v = "0" || v = "legacy" || v = "false")
       with Not_found -> true);;
let cmr_q_exchange_name () =
  if !cmr_q_exchange_enabled then "on" else "off";;

(* Progress bundle fields (no top-level type declaration is possible because
   the bridge is inlined inside an expression):
     (rows, extra, bounds, forced, congr, conds, cms, deps)
   rows   : (thm * linear_form) list of exact integer equalities
   extra  : thm list of certified facts (word equalities, comparisons)
   bounds : (atom * ((value * thm) option * (value * thm) option)) list
   forced : (atom * value * thm) list
   congr  : (thm * modulus * residue) list (exact equality witnesses)
   conds  : (condition terms * implication thm) list
   cms    : (ws_batch * refutation list * context signature) list
   deps   : (stage * rule * activations * produced) list *)
let cmr_q_prog_empty = ([], [], [], [], [], [], [], []);;
let cmr_q_prog_rows (r,_,_,_,_,_,_,_) = r;;
let cmr_q_prog_extra (_,e,_,_,_,_,_,_) = e;;
let cmr_q_prog_bounds (_,_,b,_,_,_,_,_) = b;;
let cmr_q_prog_forced (_,_,_,f,_,_,_,_) = f;;
let cmr_q_prog_congr (_,_,_,_,c,_,_,_) = c;;
let cmr_q_prog_conds (_,_,_,_,_,c,_,_) = c;;
let cmr_q_prog_cms (_,_,_,_,_,_,c,_) = c;;
let cmr_q_prog_deps (_,_,_,_,_,_,_,d) = d;;
let cmr_q_prog_make rows extra bounds forced congr conds cms deps =
  (rows, extra, bounds, forced, congr, conds, cms, deps);;

let cmr_q_lf_row_of_thm th =
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:int` then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None;;

let cmr_q_is_word_ty tm =
  try ignore(bridge_word_width (type_of tm)); true with _ -> false;;

let rec cmr_q_term_contains_term sub t =
  if aconv sub t then true
  else if is_comb t then
    cmr_q_term_contains_term sub (rator t) ||
    cmr_q_term_contains_term sub (rand t)
  else if is_abs t then cmr_q_term_contains_term sub (snd (dest_abs t))
  else false;;

let cmr_q_term_contains_bitval_cond t =
  let rec go u =
    match u with
    | Comb(Const("bitval",_), p) ->
        is_binop `(<=):int->int->bool` p ||
        is_binop `(<):int->int->bool` p || is_neg p
    | _ -> if is_comb u then go (rator u) || go (rand u)
           else if is_abs u then go (snd (dest_abs u)) else false in
  go t;;

let cmr_q_is_int_cmp_term c =
  is_binop `(<=):int->int->bool` c || is_binop `(<):int->int->bool` c;;

let cmr_q_fact_domain_of_th th =
  let c = concl th in
  if is_imp c then
    if cmr_q_term_contains_bitval_cond c then "ConditionalCarryBorrow"
    else "Conditional"
  else if is_eq c then begin
    if cmr_q_is_word_ty (lhand c) then "WordEq"
    else if type_of (lhand c) = `:int` then
      (match cmr_q_lf_of_eq_th th with
       | Some f when not (cmr_q_lf_is_zero f) -> "IntEq"
       | _ -> "Other")
    else "Other"
  end else if cmr_q_is_int_cmp_term c && type_of (lhand c) = `:int`
  then "Bound"
  else "Other";;

let cmr_q_bnd_find bounds a =
  try snd (List.find (fun (u,_) -> aconv u a) bounds)
  with Not_found -> (None,None);;

let cmr_q_bnd_set bounds a e =
  (a,e) :: List.filter (fun (u,_) -> not (aconv u a)) bounds;;

let cmr_q_bnd_merge_side bounds a side v th =
  let (lo,hi) = cmr_q_bnd_find bounds a in
  if side = 0 then
    let lo' = match lo with
      | None -> Some(v,th)
      | Some(ov,oth) -> if Num.lt_num ov v then Some(v,th) else Some(ov,oth) in
    cmr_q_bnd_set bounds a (lo', hi)
  else
    let hi' = match hi with
      | None -> Some(v,th)
      | Some(ov,oth) -> if Num.lt_num v ov then Some(v,th) else Some(ov,oth) in
    cmr_q_bnd_set bounds a (lo, hi');;

let cmr_q_bnd_merge bounds extra_bounds =
  List.fold_left (fun b (a,(lo,hi)) ->
      let b = match lo with
        | Some(v,th) -> cmr_q_bnd_merge_side b a 0 v th
        | None -> b in
      match hi with
      | Some(v,th) -> cmr_q_bnd_merge_side b a 1 v th
      | None -> b) bounds extra_bounds;;

let cmr_q_bnd_thms bounds =
  List.concat (List.map (fun (_, (lo, hi)) ->
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) bounds);;

let cmr_q_prog_parse_bound th =
  let c = concl th in
  let const_of f = match f with ([],v) -> Some v | _ -> None in
  let atom_of f = match f with
    | [(a,k)],c when Num.eq_num c cmr_zero && Num.eq_num k cmr_one -> Some a
    | _ -> None in
  match c with
  | Comb(Comb(Const("int_le",_),l),r) when type_of l = `:int` ->
      (match bridge_lf_of_term l, bridge_lf_of_term r with
       | Some fl, Some fr ->
           (match const_of fl, atom_of fr with
            | Some v, Some a -> Some(a,0,v)
            | _ -> (match const_of fr, atom_of fl with
                    | Some v, Some a -> Some(a,1,v)
                    | _ -> None))
       | _ -> None)
  | _ -> None;;

let cmr_q_prog_parse_forced th =
  match cmr_q_lf_row_of_thm th with
  | Some([(a,k)],c) when Num.eq_num (Num.abs_num k) cmr_one ->
      let v = Num.div_num (Num.minus_num c) k in
      if Num.is_integer_num v then Some(a,v) else None
  | _ -> None;;

let cmr_q_prog_merge prog1 prog2 =
  let (r1,e1,b1,f1,c1,k1,m1,d1) = prog1 in
  let (r2,e2,b2,f2,c2,k2,m2,d2) = prog2 in
  let rows = List.fold_left (fun acc (th,f) ->
      if List.exists (fun (th',_) -> aconv (concl th') (concl th)) acc
      then acc else acc @ [(th,f)]) r1 r2 in
  let extra = List.fold_left (fun acc th ->
      if List.exists (fun th' -> aconv (concl th') (concl th)) acc
      then acc else acc @ [th]) e1 e2 in
  let bounds = cmr_q_bnd_merge b1 b2 in
  let forced = List.fold_left (fun acc (a,v,th) ->
      if List.exists (fun (a',v',_) ->
          aconv a a' && Num.eq_num v v') acc
      then acc else acc @ [(a,v,th)]) f1 f2 in
  let congr = List.fold_left (fun acc (th,m,r) ->
      if List.exists (fun (th',m',r') ->
          Num.eq_num m m' && Num.eq_num r r' &&
          aconv (concl th') (concl th)) acc
      then acc else acc @ [(th,m,r)]) c1 c2 in
  let conds = List.fold_left (fun acc (cs,th) ->
      if List.exists (fun (_,th') -> aconv (concl th') (concl th)) acc
      then acc else acc @ [(cs,th)]) k1 k2 in
  let cms = List.fold_left (fun acc ((_,_,s) as x) ->
      if List.exists (fun (_,_,s') -> s = s') acc
      then acc else acc @ [x]) m1 m2 in
  (rows, extra, bounds, forced, congr, conds, cms, d1 @ d2);;

let cmr_q_prog_filter_new base add =
  let (r1,e1,b1,f1,c1,k1,m1,_) = base in
  let (r2,e2,b2,f2,c2,k2,m2,d2) = add in
  let rows = List.filter (fun (th,_) ->
      not (List.exists (fun (th',_) -> aconv (concl th') (concl th)) r1)) r2 in
  let extra = List.filter (fun th ->
      not (List.exists (fun th' -> aconv (concl th') (concl th)) e1)) e2 in
  let bounds = List.filter_map (fun (a,(lo,hi)) ->
      let (blo,bhi) = cmr_q_bnd_find b1 a in
      let pick_lo = match lo,blo with
        | None,_ -> None
        | Some(v,th), None -> Some(v,th)
        | Some(v,th), Some(bv,_) -> if Num.lt_num bv v then Some(v,th) else None in
      let pick_hi = match hi,bhi with
        | None,_ -> None
        | Some(v,th), None -> Some(v,th)
        | Some(v,th), Some(bv,_) -> if Num.lt_num v bv then Some(v,th) else None in
      let keep = ref false in
      (match pick_lo with Some _ -> keep := true | None -> ());
      (match pick_hi with Some _ -> keep := true | None -> ());
      if !keep then Some(a,(pick_lo,pick_hi)) else None) b2 in
  let forced = List.filter (fun (a,v,_) ->
      not (List.exists (fun (a',v',_) ->
          aconv a a' && Num.eq_num v v') f1)) f2 in
  let congr = List.filter (fun (th,m,r) ->
      not (List.exists (fun (th',m',r') ->
          Num.eq_num m m' && Num.eq_num r r' &&
          aconv (concl th') (concl th)) c1)) c2 in
  let conds = List.filter (fun (cs,th) ->
      not (List.exists (fun (_,th') -> aconv (concl th') (concl th)) k1)) k2 in
  let cms = List.filter (fun (_,_,s) ->
      not (List.exists (fun (_,_,s') -> s = s') m1)) m2 in
  (rows, extra, bounds, forced, congr, conds, cms, d2);;

let cmr_q_conditionize_th cond_terms th =
  List.fold_left (fun (used,t) c ->
      if List.exists (aconv c) (hyp t) then (used @ [c], DISCH c t)
      else (used,t)) ([],th) cond_terms;;

let cmr_q_prog_conditionize cond_terms prog =
  if cond_terms = [] then prog else begin
    let (rows,extra,bounds,forced,congr,conds,cms,deps) = prog in
    let rows_u = ref [] in
    let conds_acc = ref conds in
    let add_cond used th =
      if used <> [] then begin
        let c = concl th in
        if List.exists (fun (_,th') -> aconv (concl th') c) !conds_acc then ()
        else conds_acc := !conds_acc @ [(used, th)]
      end in
    List.iter (fun (th,f) ->
        let (used, th') = cmr_q_conditionize_th cond_terms th in
        if used = [] then begin
          if not (List.exists (fun (th2,_) ->
              aconv (concl th2) (concl th')) !rows_u) then
            rows_u := !rows_u @ [(th',f)]
        end else add_cond used th') rows;
    let extra_u = ref [] in
    List.iter (fun th ->
        let c0 = concl th in
        let skip = List.exists (fun c -> aconv c c0) cond_terms in
        if skip then () else
        let (used, th') = cmr_q_conditionize_th cond_terms th in
        if used = [] then begin
          if not (List.exists (fun th2 ->
              aconv (concl th2) (concl th')) !extra_u) then
            extra_u := !extra_u @ [th']
        end else add_cond used th') extra;
    let bounds_u = ref [] in
    List.iter (fun (a,(lo,hi)) ->
        let handle b =
          match b with
          | None -> None
          | Some(v,th) ->
              let (used, th') = cmr_q_conditionize_th cond_terms th in
              if used = [] then Some(v,th')
              else begin add_cond used th'; None end in
        let lo' = handle lo and hi' = handle hi in
        let keep = ref false in
        (match lo' with Some _ -> keep := true | None -> ());
        (match hi' with Some _ -> keep := true | None -> ());
        if !keep then bounds_u := !bounds_u @ [(a,(lo',hi'))]) bounds;
    let congr_u = ref [] in
    List.iter (fun (th,m,r) ->
        let (used, th') = cmr_q_conditionize_th cond_terms th in
        if used = [] then begin
          if not (List.exists (fun (th2,m2,r2) ->
              Num.eq_num m m2 && Num.eq_num r r2 &&
              aconv (concl th2) (concl th')) !congr_u) then
            congr_u := !congr_u @ [(th',m,r)]
        end else add_cond used th') congr;
    let forced_u = ref [] in
    List.iter (fun (a,v,th) ->
        let (used, th') = cmr_q_conditionize_th cond_terms th in
        if used = [] then begin
          if not (List.exists (fun (a',v',_) ->
              aconv a a' && Num.eq_num v v') !forced_u) then
            forced_u := !forced_u @ [(a,v,th')]
        end else add_cond used th') forced;
    let conds_u = List.fold_left (fun acc (cs,th) ->
        let (used, th') = cmr_q_conditionize_th cond_terms th in
        let cs' = cs @ used in
        if List.exists (fun (_,th2) ->
            aconv (concl th2) (concl th')) acc then acc
        else acc @ [(cs',th')]) [] !conds_acc in
    (!rows_u, !extra_u, !bounds_u, !forced_u, !congr_u, conds_u, cms, deps)
  end;;

let cmr_q_prog_diff ?(pnum = cmr_zero) ?(cond_terms = [])
    ~base_rows ~base_extra ~base_bounds ~base_forced rows extra bounds forced =
  let new_rows = List.filter (fun (th,_) ->
      not (List.exists (fun (th',_) ->
          aconv (concl th') (concl th)) base_rows)) rows in
  let new_extra = List.filter (fun th ->
      not (List.exists (fun th' ->
          aconv (concl th') (concl th)) base_extra) &&
      not (List.exists (fun c -> aconv c (concl th)) cond_terms)) extra in
  let new_bounds = List.filter_map (fun (a,(lo,hi)) ->
      let (blo,bhi) = cmr_q_bnd_find base_bounds a in
      let pick_lo = match lo,blo with
        | None,_ -> None
        | Some(v,th), None -> Some(v,th)
        | Some(v,th), Some(bv,_) -> if Num.lt_num bv v then Some(v,th) else None in
      let pick_hi = match hi,bhi with
        | None,_ -> None
        | Some(v,th), None -> Some(v,th)
        | Some(v,th), Some(bv,_) -> if Num.lt_num v bv then Some(v,th) else None in
      let keep = ref false in
      (match pick_lo with Some _ -> keep := true | None -> ());
      (match pick_hi with Some _ -> keep := true | None -> ());
      if !keep then Some(a,(pick_lo,pick_hi)) else None) bounds in
  let new_forced = List.filter (fun (a,v,_) ->
      not (List.exists (fun (a',v',_) ->
          aconv a a' && Num.eq_num v v') base_forced)) forced in
  let new_congr = 
    if Num.lt_num pnum cmr_one then [] else
    List.filter_map (fun (th,f) ->
        let c = snd f in
        let res = ws_mod_nonneg (Num.minus_num c) pnum in
        Some(th, pnum, res)) new_rows in
  let prog = (new_rows,new_extra,new_bounds,new_forced,new_congr,[],[],[]) in
  cmr_q_prog_conditionize cond_terms prog;;

let cmr_q_prog_of_context rows extra bounds forced =
  (rows, extra, bounds, forced, [], [], [], []);;

let cmr_q_prog_context_signature rows extra bounds =
  let th_str th = string_of_term (concl th) in
  let rl = List.map (fun (th,_) -> th_str th) rows in
  let el = List.map th_str extra in
  let bl = List.map (fun (a,(lo,hi)) ->
      string_of_term a ^ ":" ^
      (match lo with None -> "-" | Some(v,_) -> Num.string_of_num v) ^ ":" ^
      (match hi with None -> "-" | Some(v,_) -> Num.string_of_num v)) bounds in
  String.concat "|" (rl @ el @ bl);;

let cmr_q_prog_count_sides bounds =
  List.fold_left (fun acc (_,(lo,hi)) ->
      acc + (match lo with Some _ -> 1 | None -> 0) +
            (match hi with Some _ -> 1 | None -> 0)) 0 bounds;;

let cmr_q_prog_log label prog =
  if cmr_dbg_enabled then begin
    let (r,e,b,f,c,k,m,d) = prog in
    cmr_dbg_msg (Printf.sprintf
      "PROGRESS stage=%s rows=%d extra=%d bounds=%d bound_sides=%d forced=%d congr=%d conds=%d cms=%d rules=%d"
      label (List.length r) (List.length e) (List.length b)
      (cmr_q_prog_count_sides b) (List.length f) (List.length c)
      (List.length k) (List.length m) (List.length d))
  end;;

let cmr_q_prog_rule_stat prog stage rule =
  let d = cmr_q_prog_deps prog in
  let rec go act prod = function
    | [] -> (act,prod)
    | (s,r,a,p)::rest ->
        if s = stage && r = rule then go (act+a) (prod+p) rest
        else go act prod rest in
  go 0 0 d;;

let cmr_q_prog_inject_th rows extra bounds forced th =
  let c = concl th in
  if is_eq c && type_of (lhand c) = `:int` then
    (match cmr_q_lf_row_of_thm th with
     | Some f when not (cmr_q_lf_is_zero f) ->
         let rows' = if List.exists (fun (th',_) ->
             aconv (concl th') c) rows then rows else rows @ [(th,f)] in
         let forced' = match cmr_q_prog_parse_forced th with
           | Some(a,v) ->
               if List.exists (fun (a',v',_) ->
                   aconv a a' && Num.eq_num v v') forced
               then forced else forced @ [(a,v,th)]
           | None -> forced in
         (rows', extra, bounds, forced')
     | _ -> (rows, extra, bounds, forced))
  else if is_eq c && cmr_q_is_word_ty (lhand c) then
    let extra' = if List.exists (fun th' ->
        aconv (concl th') c) extra then extra else extra @ [th] in
    (rows, extra', bounds, forced)
  else
    let extra' = if List.exists (fun th' ->
        aconv (concl th') c) extra then extra else extra @ [th] in
    let bounds' = match cmr_q_prog_parse_bound th with
      | Some(a,side,v) -> cmr_q_bnd_merge_side bounds a side v th
      | None -> bounds in
    let forced' = match cmr_q_prog_parse_forced th with
      | Some(a,v) ->
          if List.exists (fun (a',v',_) ->
              aconv a a' && Num.eq_num v v') forced
          then forced else forced @ [(a,v,th)]
      | None -> forced in
    (rows, extra', bounds', forced');;

let cmr_q_prog_apply_to_context ?(pnum = cmr_zero) ~ctx_thms prog
    rows extra bounds forced =
  ignore pnum;
  let (pr,pe,pb,pf,pc,pk,pm,pd) = prog in
  ignore pc; ignore pd;
  let rows = ref rows and extra = ref extra in
  let bounds = ref bounds and forced = ref forced in
  let applied = ref 0 and deferred = ref 0 in
  List.iter (fun (th,f) ->
      if not (List.exists (fun (th',_) ->
          aconv (concl th') (concl th)) !rows) then begin
        rows := !rows @ [(th,f)]; incr applied
      end) pr;
  List.iter (fun th ->
      if not (List.exists (fun th' ->
          aconv (concl th') (concl th)) !extra) then begin
        extra := !extra @ [th]; incr applied
      end) pe;
  List.iter (fun (a,(lo,hi)) ->
      let (blo,bhi) = cmr_q_bnd_find !bounds a in
      let changed = ref false in
      (match lo with
       | Some(v,th) ->
           let better = match blo with
             | None -> true | Some(bv,_) -> Num.lt_num bv v in
           if better then begin
             bounds := cmr_q_bnd_merge_side !bounds a 0 v th;
             changed := true
           end
       | None -> ());
      (match hi with
       | Some(v,th) ->
           let better = match bhi with
             | None -> true | Some(bv,_) -> Num.lt_num v bv in
           if better then begin
             bounds := cmr_q_bnd_merge_side !bounds a 1 v th;
             changed := true
           end
       | None -> ());
      if !changed then incr applied) pb;
  List.iter (fun (a,v,th) ->
      if not (List.exists (fun (a',v',_) ->
          aconv a a' && Num.eq_num v v') !forced) then begin
        forced := !forced @ [(a,v,th)]; incr applied;
        match cmr_q_lf_row_of_thm th with
        | Some f when not (cmr_q_lf_is_zero f) ->
            if not (List.exists (fun (th',_) ->
                aconv (concl th') (concl th)) !rows) then
              rows := !rows @ [(th,f)]
        | _ -> ()
      end) pf;
  let ctx_all = ref ctx_thms in
  let append_ctx th = ctx_all := !ctx_all @ [th] in
  List.iter (fun (th,_) -> append_ctx th) !rows;
  List.iter append_ctx !extra;
  List.iter append_ctx (cmr_q_bnd_thms !bounds);
  List.iter (fun (_,_,th) -> append_ctx th) !forced;
  let find_for ant =
    List.find_opt (fun h -> aconv (concl h) ant) !ctx_all in
  let rec discharge th depth =
    if depth <= 0 then None
    else if is_imp (concl th) then
      let ant = lhand (concl th) in
      (match find_for ant with
       | Some h -> discharge (MP th h) (depth - 1)
       | None -> None)
    else Some th in
  let deferred_conds = ref [] in
  List.iter (fun (cs,th) ->
      match discharge th 8 with
      | Some pth ->
          let (r,e,b,f) =
            cmr_q_prog_inject_th !rows !extra !bounds !forced pth in
          rows := r; extra := e; bounds := b; forced := f;
          incr applied; append_ctx pth
      | None ->
          incr deferred;
          deferred_conds := !deferred_conds @ [(cs,th)]) pk;
  let sig_now = cmr_q_prog_context_signature !rows !extra !bounds in
  let cms_keep = List.filter (fun (_,_,s) -> s = sig_now) pm in
  let cms_stale = List.length pm - List.length cms_keep in
  (!rows, !extra, !bounds, !forced, !applied, !deferred,
   !deferred_conds, cms_keep, cms_stale);;

let cmr_q_prog_revalidate_countermodels ?(pnum = cmr_zero)
    ~d_form ~candidates ~atoms ~free_atoms ~sem_terms ~stage prog =
  let rows = cmr_q_prog_rows prog in
  let extra = cmr_q_prog_extra prog in
  let bounds = cmr_q_prog_bounds prog in
  let sig_now = cmr_q_prog_context_signature rows extra bounds in
  let cms = cmr_q_prog_cms prog in
  let keep = List.filter (fun (_,_,s) -> s = sig_now) cms in
  let reused = keep <> [] in
  let rows_forms = List.map snd rows in
  let premise_terms =
    List.map concl (List.map fst rows @ extra @ cmr_q_bnd_thms bounds) in
  let bounds_fn a =
    let (lo,hi) = cmr_q_bnd_find bounds a in
    let conv = function
      | Some(v,_) when Num.is_integer_num v -> Some v
      | _ -> None in
    (conv lo, conv hi) in
  let cms_new =
    if reused then keep else
    try
      let (batch, refuted) =
        cmr_q_witness_filter pnum d_form candidates ~rows:rows_forms
          ~atoms ~free_atoms ~bounds:bounds_fn ~premise_terms ~sem_terms in
      (batch, refuted, sig_now) :: keep
    with Failure _ -> keep in
  let (r,e,b,f,c,k,m,d) = prog in
  let d' = d @ [(stage, "countermodel_revalidate", 1,
                 if reused then List.length keep else List.length cms_new)] in
  (r,e,b,f,c,k,cms_new,d');;

let cmr_q_default_prove_imps label ths goal =
  let n = List.length ths in
  if n > 8 then
    failwith ("CMR_Q_PROGRESS_GUARD: " ^ label ^ " assumptions=" ^
              string_of_int n)
  else prove(bridge_mk_imps ths goal, INT_ARITH_TAC);;

let cmr_q_mp_prove_with prove_imps label ths goal =
  let imp = prove_imps label ths goal in
  List.fold_left (fun acc h -> MP acc h) imp ths;;

(* Work-item payloads (tuples instead of variants: the bridge is inlined in
   an expression and backtick tags would clash with HOL term quotations). *)
let cmr_q_pl_plain = ("Plain", ([], cmr_zero), (None: term option), 0, cmr_zero);;
let cmr_q_pl_row f = ("Row", f, (None: term option), 0, cmr_zero);;
let cmr_q_pl_bound a side v =
  ("Bound", ([], cmr_zero), Some a, side, v);;
let cmr_q_pl_congr m r =
  ("Congr", ([], m), (None: term option), 0, r);;

let cmr_q_feedback_exchange
    ?(pnum = cmr_zero)
    ?(max_rounds = 3)
    ?(max_new = 12)
    ?(prove_imps = cmr_q_default_prove_imps)
    ?(stage = "feedback")
    ?(atoms = [])
    ?(use_bounds = true)
    ?(use_congruence = true)
    ?(use_product = true)
    ?(use_word_linear = true)
    prog additions =
  let additions = cmr_q_prog_filter_new prog additions in
  let (ar,ae,ab,af,ac,ak,am,_) = additions in
  let has_facts =
    ar <> [] || ae <> [] || ab <> [] || af <> [] || ac <> [] || ak <> [] ||
    am <> [] in
  if not has_facts || max_rounds <= 0 || max_new <= 0 then
    cmr_q_prog_merge prog additions
  else begin
    let (br,be,bb,bf,bc,bk,bm,bd) = prog in
    let rows_ref = ref (br @ ar) in
    let extra_ref = ref (be @ ae) in
    let bounds_ref = ref (cmr_q_bnd_merge bb ab) in
    let forced_ref = ref (bf @ af) in
    let congr_ref = ref (bc @ ac) in
    let conds_ref = ref (bk @ ak) in
    let cms_ref = ref (cmr_q_prog_cms (cmr_q_prog_merge prog additions)) in
    ignore bm;
    let deps_ref = ref (bd @ (cmr_q_prog_deps additions)) in
    let added = ref 0 in
    let pending = ref [] in
    let seen_work = ref [] in
    let cap_reached () = !added >= max_new in
    let work_key domain th payload =
      let base = domain ^ "|" ^ string_of_term (concl th) in
      let (ptag,plf,patom,pside,pv) = payload in
      match ptag with
      | "Bound" ->
          base ^ "|" ^
          (match patom with Some a -> string_of_term a | None -> "-") ^
          "|" ^ string_of_int pside ^ "|" ^ Num.string_of_num pv
      | "Congr" ->
          base ^ "|" ^ Num.string_of_num (snd plf) ^ "|" ^
          Num.string_of_num pv
      | _ -> base in
    let enqueue domain th payload =
      let k = work_key domain th payload in
      if not (List.mem k !seen_work) then begin
        seen_work := k :: !seen_work;
        pending := !pending @ [(domain,th,payload)]
      end in
    let record_rule rule activ produced =
      let rec upd = function
        | [] -> [(stage,rule,activ,produced)]
        | (st,r,a,p)::rest when st = stage && r = rule ->
            (st,r,a+activ,p+produced)::rest
        | x::rest -> x :: upd rest in
      deps_ref := upd !deps_ref in
    let with_rule rule f =
      let before = !added in
      (try f () with Failure _ -> ());
      record_rule rule 1 (!added - before) in
    let add_bound atom side v th =
      if cap_reached () then false else
      let (lo,hi) = cmr_q_bnd_find !bounds_ref atom in
      let cur = if side = 0 then lo else hi in
      let better = match cur with
        | None -> true
        | Some(cv,_) -> if side = 0 then Num.lt_num cv v else Num.lt_num v cv in
      if not better then false else begin
        let (lo',hi') =
          if side = 0 then (Some(v,th), hi) else (lo, Some(v,th)) in
        bounds_ref := cmr_q_bnd_set !bounds_ref atom (lo',hi');
        incr added;
        enqueue "Bound" th (cmr_q_pl_bound atom side v);
        true
      end in
    let add_row th form =
      if cmr_q_lf_is_zero form then false
      else if cap_reached () then false
      else if List.exists (fun (th',_) ->
          aconv (concl th') (concl th)) !rows_ref then false
      else if List.exists (fun th' ->
          aconv (concl th') (concl th)) !extra_ref then false
      else begin
        rows_ref := !rows_ref @ [(th,form)];
        incr added;
        enqueue "IntEq" th (cmr_q_pl_row form);
        true
      end in
    let add_row_from_th th =
      match cmr_q_lf_row_of_thm th with
      | Some f when not (cmr_q_lf_is_zero f) -> add_row th f
      | _ -> false in
    let add_extra_raw th =
      if cap_reached () then false
      else if List.exists (fun (th',_) ->
          aconv (concl th') (concl th)) !rows_ref then false
      else if List.exists (fun th' ->
          aconv (concl th') (concl th)) !extra_ref then false
      else begin
        extra_ref := !extra_ref @ [th];
        incr added;
        let dom = cmr_q_fact_domain_of_th th in
        (match dom with
         | "WordEq" -> enqueue "WordEq" th cmr_q_pl_plain
         | "ConditionalCarryBorrow" ->
             enqueue "ConditionalCarryBorrow" th cmr_q_pl_plain
         | "Conditional" -> enqueue "Conditional" th cmr_q_pl_plain
         | _ -> ());
        true
      end in
    let add_extra_word th =
      if cap_reached () then false
      else if List.exists (fun (th',_) ->
          aconv (concl th') (concl th)) !rows_ref then false
      else if List.exists (fun th' ->
          aconv (concl th') (concl th)) !extra_ref then false
      else begin
        extra_ref := !extra_ref @ [th];
        incr added;
        enqueue "WordEq" th cmr_q_pl_plain;
        true
      end in
    let add_forced atom v th =
      if cap_reached () then false
      else if List.exists (fun (a',v',_) ->
          aconv atom a' && Num.eq_num v v') !forced_ref then false
      else begin
        forced_ref := !forced_ref @ [(atom,v,th)];
        incr added;
        true
      end in
    let add_congr th modv res =
      if cap_reached () then false
      else if List.exists (fun (th',m',r') ->
          Num.eq_num modv m' && Num.eq_num res r' &&
          aconv (concl th') (concl th)) !congr_ref then false
      else begin
        congr_ref := !congr_ref @ [(th,modv,res)];
        incr added;
        enqueue "Congr" th (cmr_q_pl_congr modv res);
        true
      end in
    let add_derived_th th =
      let c = concl th in
      if is_eq c && type_of (lhand c) = `:int` then
        (match cmr_q_lf_row_of_thm th with
         | Some f when not (cmr_q_lf_is_zero f) -> add_row th f
         | _ -> add_extra_raw th)
      else if is_eq c && cmr_q_is_word_ty (lhand c) then add_extra_word th
      else match cmr_q_prog_parse_bound th with
        | Some(a,side,v) -> add_bound a side v th
        | None -> add_extra_raw th in
    let rest_bounds xs c a side =
      List.fold_left (fun acc (x,k) ->
          if aconv x a || Num.eq_num k cmr_zero then acc else
          match acc with
          | None -> None
          | Some(v,ths) ->
              let (lo,hi) = cmr_q_bnd_find !bounds_ref x in
              let positive = Num.lt_num cmr_zero k in
              let needs_lo = if side = 0 then positive else not positive in
              let bnd = if needs_lo then lo else hi in
              (match bnd with
               | None -> None
               | Some(bv,bth) ->
                   Some(Num.add_num v (Num.mult_num k bv), bth::ths)))
        (Some(c,[])) xs in
    let propagate_row th form =
      let (xs,c) = form in
      List.iter (fun (a,k) ->
          if not (Num.eq_num k cmr_zero) && not (cap_reached ()) then begin
            let rlo = rest_bounds xs c a 0 in
            let rhi = rest_bounds xs c a 1 in
            match rlo, rhi with
            | Some(rlo_v,lo_ths), Some(rhi_v,hi_ths) ->
                let positive = Num.lt_num cmr_zero k in
                let (qlo, lo_used) =
                  if positive then (Num.div_num (Num.minus_num rhi_v) k, hi_ths)
                  else (Num.div_num (Num.minus_num rlo_v) k, lo_ths) in
                let (qhi, hi_used) =
                  if positive then (Num.div_num (Num.minus_num rlo_v) k, lo_ths)
                  else (Num.div_num (Num.minus_num rhi_v) k, hi_ths) in
                let alo = Num.ceiling_num qlo and ahi = Num.floor_num qhi in
                (try
                   let goal = BRIDGE_INT_LE (bridge_int_lit alo) a in
                   let loth = cmr_q_mp_prove_with prove_imps
                       (stage ^ "_bpl") (th :: lo_used) goal in
                   ignore(add_bound a 0 alo loth)
                 with Failure _ -> ());
                (try
                   let goal = BRIDGE_INT_LE a (bridge_int_lit ahi) in
                   let hith = cmr_q_mp_prove_with prove_imps
                       (stage ^ "_bph") (th :: hi_used) goal in
                   ignore(add_bound a 1 ahi hith)
                 with Failure _ -> ())
            | _ -> ()
          end) xs in
    let rel_atoms of_th =
      let c = concl of_th in
      List.filter (fun atom ->
          match cmr_q_dest_val_atom atom with
          | Some w ->
              cmr_q_term_contains_term (lhand c) w ||
              cmr_q_term_contains_term (rand c) w
          | None -> false) atoms in
    let process domain th payload =
      match domain with
      | "IntEq" ->
          let (ptag,plf,_,_,_) = payload in
          let form = if ptag = "Row" then plf else
            (match cmr_q_lf_row_of_thm th with
             | Some f -> f | None -> ([],cmr_zero)) in
          with_rule "int_to_word" (fun () ->
              match cmr_q_val_eq_to_word_eq th with
              | Some(_,_,weq) -> ignore(add_extra_word weq)
              | None -> ());
          with_rule "int_bound" (fun () ->
              if use_bounds then propagate_row th form);
          with_rule "int_congruence" (fun () ->
              if use_congruence && Num.lt_num cmr_one pnum then begin
                let res = ws_mod_nonneg (Num.minus_num (snd form)) pnum in
                ignore(add_congr th pnum res)
              end);
          with_rule "int_product_bound" (fun () ->
              if use_product then
                List.iter (fun th' -> ignore(add_derived_th th'))
                  (cmr_q_derive_product_bounds [th]));
          with_rule "int_word_and" (fun () ->
              if use_word_linear then begin
                let rel = rel_atoms th in
                let ands = List.filter (fun atom ->
                    match cmr_q_dest_val_atom atom with
                    | Some w ->
                        (match cmr_q_word_binary "word_and" w with
                         | Some _ -> true | None -> false)
                    | None -> false) rel in
                let (rws, fcts) = cmr_q_word_and_linearise ands in
                List.iter (fun th' ->
                    match cmr_q_lf_row_of_thm th' with
                    | Some f when not (cmr_q_lf_is_zero f) ->
                        ignore(add_row th' f)
                    | _ -> ()) rws;
                List.iter (fun th' -> ignore(add_derived_th th')) fcts
              end)
      | "WordEq" ->
          with_rule "word_to_int" (fun () ->
              match cmr_q_word_eq_to_int_val_eq th with
              | Some ieq -> ignore(add_derived_th ieq)
              | None -> ());
          with_rule "word_fold" (fun () ->
              match cmr_q_word_eq_info th with
              | Some(lhs,rhs,eqth) when frees rhs = [] && frees lhs <> [] ->
                  List.iter (fun atom ->
                      if not (cap_reached ()) then
                      match cmr_q_dest_val_atom atom with
                      | Some w when frees w <> [] &&
                                    cmr_q_term_contains_term lhs w ->
                          (match cmr_q_fold_atom_with_rule atom w lhs rhs eqth with
                           | Some eqth' -> ignore(add_row_from_th eqth')
                           | None -> ())
                      | _ -> ()) atoms
              | _ -> ());
          with_rule "word_linearise" (fun () ->
              if use_word_linear then begin
                let rel = rel_atoms th in
                if rel <> [] then begin
                  let (rws, bnds) = cmr_q_linearise_word_ops rel [th] in
                  List.iter (fun th' ->
                      if not (cap_reached ()) then
                      match cmr_q_lf_row_of_thm th' with
                      | Some f when not (cmr_q_lf_is_zero f) ->
                          ignore(add_row th' f)
                      | _ -> ()) rws;
                  if use_bounds then
                    List.iter (fun (a,side,v,th') ->
                        if not (cap_reached ()) then
                          ignore(add_bound a side v th')) bnds
                end
              end);
          with_rule "word_and_linearise" (fun () ->
              if use_word_linear then begin
                let rel = rel_atoms th in
                let ands = List.filter (fun atom ->
                    match cmr_q_dest_val_atom atom with
                    | Some w ->
                        (match cmr_q_word_binary "word_and" w with
                         | Some _ -> true | None -> false)
                    | None -> false) rel in
                let (rws, fcts) = cmr_q_word_and_linearise ands in
                List.iter (fun th' ->
                    if not (cap_reached ()) then
                    match cmr_q_lf_row_of_thm th' with
                    | Some f when not (cmr_q_lf_is_zero f) ->
                        ignore(add_row th' f)
                    | _ -> ()) rws;
                List.iter (fun th' ->
                    if not (cap_reached ()) then
                      ignore(add_derived_th th')) fcts
              end)
      | "Bound" ->
          let (ptag,_,patom,_,_) = payload in
          let atom_opt = if ptag = "Bound" then patom else None in
          with_rule "bound_forced" (fun () ->
              match atom_opt with
              | Some a ->
                  let (lo,hi) = cmr_q_bnd_find !bounds_ref a in
                  (match lo,hi with
                   | Some(lv,lth), Some(hv,hth) when Num.eq_num lv hv ->
                       (try
                          let goal = mk_eq(a, bridge_int_lit lv) in
                          let eqth = cmr_q_mp_prove_with prove_imps
                              (stage ^ "_bound_forced") [lth;hth] goal in
                          ignore(add_forced a lv eqth);
                          ignore(add_row_from_th eqth)
                        with Failure _ -> ())
                   | _ -> ())
              | None -> ());
          with_rule "bound_propagate" (fun () ->
              if use_bounds then
                match atom_opt with
                | Some a ->
                    List.iter (fun (th,form) ->
                        if not (cap_reached ()) &&
                           List.exists (fun (x,_) -> aconv x a) (fst form)
                        then propagate_row th form) !rows_ref
                | None -> ())
      | "Congr" ->
          with_rule "congruence_observe" (fun () -> ())
      | "Conditional" | "ConditionalCarryBorrow" ->
          with_rule (if domain = "ConditionalCarryBorrow"
                     then "carry_observe" else "conditional_observe")
            (fun () -> ());
          with_rule "conditional_apply" (fun () ->
              if is_imp (concl th) then begin
                let ant = lhand (concl th) in
                let cands = List.map fst !rows_ref @ !extra_ref in
                match List.find_opt (fun h ->
                    aconv (concl h) ant) cands with
                | Some h ->
                    (try ignore(add_derived_th (MP th h))
                     with Failure _ -> ())
                | None -> ()
              end)
      | _ -> () in
    let seed () =
      List.iter (fun (th,form) ->
          enqueue "IntEq" th (cmr_q_pl_row form)) ar;
      List.iter (fun th ->
          let dom = cmr_q_fact_domain_of_th th in
          match dom with
          | "WordEq" -> enqueue "WordEq" th cmr_q_pl_plain
          | "IntEq" ->
              (match cmr_q_lf_row_of_thm th with
               | Some f -> enqueue "IntEq" th (cmr_q_pl_row f)
               | None -> ())
          | "Bound" ->
              (match cmr_q_prog_parse_bound th with
               | Some(a,side,v) -> enqueue "Bound" th (cmr_q_pl_bound a side v)
               | None -> ())
          | "ConditionalCarryBorrow" ->
              enqueue "ConditionalCarryBorrow" th cmr_q_pl_plain
          | "Conditional" -> enqueue "Conditional" th cmr_q_pl_plain
          | "Other" ->
              let c = concl th in
              let is_prod_eq =
                is_eq c && type_of (lhand c) = `:int` &&
                (match cmr_q_parse_scaled_sum (lhand c) with
                 | Some _ ->
                     (match cmr_q_parse_val_product (rand c) with
                      | Some _ -> true | None -> false)
                 | None ->
                     (match cmr_q_parse_scaled_sum (rand c) with
                      | Some _ ->
                          (match cmr_q_parse_val_product (lhand c) with
                           | Some _ -> true | None -> false)
                      | None -> false)) in
              if is_prod_eq then
                enqueue "IntEq" th (cmr_q_pl_row ([], cmr_zero))
          | _ -> ()) ae;
      List.iter (fun (a,(lo,hi)) ->
          (match lo with
           | Some(v,th) -> enqueue "Bound" th (cmr_q_pl_bound a 0 v)
           | None -> ());
          (match hi with
           | Some(v,th) -> enqueue "Bound" th (cmr_q_pl_bound a 1 v)
           | None -> ())) ab;
      List.iter (fun (_,_,th) ->
          match cmr_q_lf_row_of_thm th with
          | Some f -> enqueue "IntEq" th (cmr_q_pl_row f)
          | None -> ()) af;
      List.iter (fun (th,m,r) ->
          enqueue "Congr" th (cmr_q_pl_congr m r)) ac;
      List.iter (fun (_,th) ->
          let dom =
            if cmr_q_term_contains_bitval_cond (concl th)
            then "ConditionalCarryBorrow" else "Conditional" in
          enqueue dom th cmr_q_pl_plain) ak in
    let rec round k =
      if k >= max_rounds || cap_reached () then ()
      else begin
        let batch = !pending in
        pending := [];
        if batch = [] then ()
        else begin
          List.iter (fun (domain,th,payload) ->
              if not (cap_reached ()) then process domain th payload) batch;
          if !pending <> [] && not (cap_reached ()) then round (k + 1)
        end
      end in
    seed ();
    round 0;
    let prog_out =
      (!rows_ref, !extra_ref, !bounds_ref, !forced_ref,
       !congr_ref, !conds_ref, !cms_ref, !deps_ref) in
    cmr_q_prog_log (stage ^ "_exchange") prog_out;
    prog_out
  end;;

let cmr_q_feedback_pass ?(pnum = cmr_zero) max_rounds max_new atoms rows extra_facts =
  let add = (rows, extra_facts, [], [], [], [], [], []) in
  let out =
    cmr_q_feedback_exchange ~pnum ~max_rounds ~max_new ~stage:"feedback"
      ~atoms ~use_bounds:false cmr_q_prog_empty add in
  (cmr_q_prog_rows out, cmr_q_prog_extra out);;

(* ------------------------------------------------------------------------- *)
(* T11.149.2: bounded goal-directed branch construction and attribution.      *)
(*                                                                           *)
(* The legacy branch route runs up to 80 residual endpoint-forcing queries   *)
(* before it tests the final quotient-identity closure.  The goal-directed   *)
(* route below first tests closure on the entered branch context (reusing    *)
(* the certified progress/exchange machinery at the call site), then derives *)
(* only the missing residual-bad endpoint facts, with deterministic bounds   *)
(* on forcing queries and closure attempts, and returns FALLBACK whenever it *)
(* does not close so the caller runs the unchanged legacy route from the     *)
(* pre-goal state.  No task, modulus, register or atom is named; ordering is *)
(* by bound width and the caller's deterministic atom order.  A derived      *)
(* endpoint theorem is only ever an existing kernel theorem; the closure     *)
(* decision is always made by the caller's kernel prover.                    *)
(* ------------------------------------------------------------------------- *)

let cmr_q_goal_enabled_of_string s =
  not (s = "legacy" || s = "off" || s = "0" || s = "false");;
let cmr_q_goal_env_string () =
  try Sys.getenv "TEKMERION_CMR_GOALDIRECT"
  with Not_found ->
    (try Sys.getenv "TEKMERION_CMR_GOAL" with Not_found -> "ondemand");;
let cmr_q_goal_enabled =
  ref (cmr_q_goal_enabled_of_string (cmr_q_goal_env_string ()));;
let cmr_q_goal_name () = if !cmr_q_goal_enabled then "ondemand" else "legacy";;
let cmr_q_goal_force_cap = 8;;
let cmr_q_goal_closure_cap = 4;;

(* Debug-gated attribution counters (T11.149.2).  Every increment and timing
   is guarded by cmr_dbg_enabled; default runs emit and measure nothing. *)
let cmr_q_attr_branch_force_s = ref 0.0;;
let cmr_q_attr_goal_drive_s = ref 0.0;;
let cmr_q_attr_endpoint_query_s = ref 0.0;;
let cmr_q_attr_closure_s = ref 0.0;;
let cmr_q_attr_branch_contexts = ref 0;;
let cmr_q_attr_repeated_contexts = ref 0;;
let cmr_q_attr_seen_ctx = ref ([] : string list);;
let cmr_q_attr_endpoint_queries = ref 0;;
let cmr_q_attr_goal_calls = ref 0;;
let cmr_q_attr_goal_initial = ref 0;;
let cmr_q_attr_goal_derived = ref 0;;
let cmr_q_attr_goal_fallback = ref 0;;
let cmr_q_attr_reset () =
  cmr_q_attr_branch_force_s := 0.0;
  cmr_q_attr_goal_drive_s := 0.0;
  cmr_q_attr_endpoint_query_s := 0.0;
  cmr_q_attr_closure_s := 0.0;
  cmr_q_attr_branch_contexts := 0;
  cmr_q_attr_repeated_contexts := 0;
  cmr_q_attr_seen_ctx := [];
  cmr_q_attr_endpoint_queries := 0;
  cmr_q_attr_goal_calls := 0;
  cmr_q_attr_goal_initial := 0;
  cmr_q_attr_goal_derived := 0;
  cmr_q_attr_goal_fallback := 0;;
let cmr_q_timed_acc r f =
  if not cmr_dbg_enabled then f ()
  else begin
    let t0 = Sys.time () in
    try
      let res = f () in
      r := !r +. (Sys.time () -. t0);
      res
    with e ->
      r := !r +. (Sys.time () -. t0);
      raise e
  end;;
let cmr_q_dbg_attrib strategy elapsed_s =
  if cmr_dbg_enabled then
    cmr_dbg_msg (Printf.sprintf
      "QUOT_ATTRIB strategy=%s elapsed_s=%.3f goal_mode=%s branch_force_s=%.3f goal_drive_s=%.3f closure_s=%.3f endpoint_query_s=%.3f branch_contexts=%d repeated_contexts=%d endpoint_queries=%d goal_calls=%d goal_initial=%d goal_derived=%d goal_fallbacks=%d"
      strategy elapsed_s (cmr_q_goal_name ())
      !cmr_q_attr_branch_force_s !cmr_q_attr_goal_drive_s
      !cmr_q_attr_closure_s !cmr_q_attr_endpoint_query_s
      !cmr_q_attr_branch_contexts !cmr_q_attr_repeated_contexts
      !cmr_q_attr_endpoint_queries !cmr_q_attr_goal_calls
      !cmr_q_attr_goal_initial !cmr_q_attr_goal_derived
      !cmr_q_attr_goal_fallback);;

let cmr_q_goal_add_forced rows _ _ eqth =
  match cmr_q_lf_row_of_thm eqth with
  | Some f when not (cmr_q_lf_is_zero f) -> rows @ [(eqth, f)]
  | _ -> failwith "CMR_Q_GOAL: cannot linearise forced equality";;

let cmr_q_goal_tbl_set_eq tbl a v eqth =
  let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
  let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
  let prove_side goal =
    try Some(cmr_q_mp_prove_with cmr_q_default_prove_imps
               "cmr_q_goal_bound" [eqth] goal)
    with Failure _ -> None in
  let (lo0, hi0) = cmr_q_bnd_find tbl a in
  let lo' = match prove_side lo_goal with
    | Some th -> Some(v, th)
    | None -> lo0 in
  let hi' = match prove_side hi_goal with
    | Some th -> Some(v, th)
    | None -> hi0 in
  cmr_q_bnd_set tbl a (lo', hi');;

let cmr_q_goal_endpoint_values tbl a =
  let (lo, hi) = cmr_q_bnd_find tbl a in
  let vals = (match lo with Some(v,_) -> [v] | None -> []) @
             (match hi with Some(v,_) -> [v] | None -> []) in
  List.fold_left (fun acc v ->
      if List.exists (Num.eq_num v) acc then acc else acc @ [v]) [] vals;;

let cmr_q_goal_order_bad atoms_all tbl bad =
  let idx_of a =
    let rec go i = function
      | [] -> 1000000
      | b :: rest -> if aconv a b then i else go (i + 1) rest in
    go 0 atoms_all in
  let width_in a =
    match cmr_q_bnd_find tbl a with
    | Some(lv,_), Some(hv,_) -> Some(Num.sub_num hv lv)
    | _ -> None in
  let key a = match width_in a with
    | Some w -> (0, w, idx_of a)
    | None -> (1, cmr_zero, idx_of a) in
  List.sort (fun a b ->
      let (u1,w1,i1) = key a and (u2,w2,i2) = key b in
      if u1 <> u2 then compare u1 u2
      else let c = Num.compare_num w1 w2 in
           if c <> 0 then c else compare i1 i2) bad;;

(* Bounded closure-first/targeted-forcing driver.  [state] is opaque to the
   driver; all proof construction and state updates are supplied callbacks so
   the driver never invents a proof and can be kernel-checked in isolation.
   Returns (status, state, closure_attempts, force_queries, close_option)
   with status one of CLOSED_INITIAL, CLOSED_DERIVED, FALLBACK. *)
let cmr_q_goal_branch_drive
    ?(max_force = cmr_q_goal_force_cap)
    ?(max_closures = cmr_q_goal_closure_cap)
    ~target_atoms ~order_bad ~endpoint_values ~prove_eq ~add_forced ~try_close
    state_in =
  let closure_attempts = ref 0 in
  let force_queries = ref 0 in
  let attempt_close st =
    incr closure_attempts;
    try try_close st with Failure _ -> None in
  match attempt_close state_in with
  | Some res ->
      ("CLOSED_INITIAL", state_in, !closure_attempts, 0, Some res)
  | None ->
      let rec loop st remaining =
        if remaining <= 0 || !closure_attempts >= max_closures then
          ("FALLBACK", st, !closure_attempts, !force_queries, None)
        else begin
          let bad = order_bad st (target_atoms st) in
          match bad with
          | [] -> ("FALLBACK", st, !closure_attempts, !force_queries, None)
          | a :: _ ->
              let vals = endpoint_values st a in
              let rec try_vals used = function
                | [] -> (None, used)
                | v :: rest ->
                    if used >= remaining then (None, used)
                    else begin
                      let r =
                        try prove_eq st a v with Failure _ -> None in
                      incr force_queries;
                      let used' = used + 1 in
                      match r with
                      | Some eqth -> (Some(v, eqth), used')
                      | None -> try_vals used' rest
                    end in
              let (res, used) = try_vals 0 vals in
              match res with
              | None ->
                  ("FALLBACK", st, !closure_attempts, !force_queries, None)
              | Some(v, eqth) ->
                  (match
                     (try Some(add_forced st a v eqth)
                      with Failure _ -> None) with
                   | None ->
                       ("FALLBACK", st, !closure_attempts,
                        !force_queries, None)
                   | Some st' ->
                       (match attempt_close st' with
                        | Some out ->
                            ("CLOSED_DERIVED", st', !closure_attempts,
                             !force_queries, Some out)
                        | None -> loop st' (remaining - used)))
        end in
      loop state_in max_force;;

(* END CMR_QUOT_STANDALONE *)

(* T11.152.1 hook assignment: bind the shared completion's bounded exact   *)
(* feasibility hook to this bridge's existing exact rational Phase-I      *)
(* simplex.  Hook contract (documented in the shared block): input matrix  *)
(* [m x ncols], rhs [m], ncols; return (0, None) for a proven empty        *)
(* polyhedron, (1, Some z) for an exact feasible z >= 0, and (2, None) for *)
(* unavailable/capped/solver failure (never reported as infeasible).       *)
(* Placed immediately after the enclosing standalone region so that       *)
(* selftests which extract only CMR_QUOT_STANDALONE with a shim that does  *)
(* not define cmr_cert_lp_feasible keep loading; the hook is bound at       *)
(* bridge load time before any proof/sampling code executes.              *)
let () = ws_feasible_hook := (fun matrix rhs ncols ->
  try
    match cmr_cert_lp_feasible matrix rhs ncols with
    | Some z -> (1, Some z)
    | None -> (0, None)
  with Failure _ -> (2, None));;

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
        let th = cmr_linear_cert_prove [lth; hth] goal in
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

(* Generic quotient-error closure helpers (T11.139.28).  These operate on the
   existing decoded-row/tbl/certificate layer only; no task, register, atom or
   modulus literal is inspected.  Every certificate call is bounded. *)

let cmr_update_tbl_eq tb a v eqth =
  let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
  let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
  let lo_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] lo_goal in
    MP imp eqth in
  let hi_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] hi_goal in
    MP imp eqth in
  cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th));;

let cmr_q_apply_bounds tbl bnds =
  List.fold_left (fun tb (atom, side, v, th) ->
      let (lo, hi) = cmr_tbl_find tb atom in
      if side = 0 then
        let lo' = match lo with
          | None -> Some(v, th)
          | Some(ov, _) when Num.lt_num ov v -> Some(v, th)
          | _ -> lo in
        cmr_tbl_set tb atom (lo', hi)
      else
        let hi' = match hi with
          | None -> Some(v, th)
          | Some(ov, _) when Num.lt_num v ov -> Some(v, th)
          | _ -> hi in
        cmr_tbl_set tb atom (lo, hi')) tbl bnds;;

(* BEGIN CMR_GOALDIR_STANDALONE *)
(* T11.142.1: explanation-producing goal-directed premise selection.

   The propagation rule, bound certificates and contradiction construction are
   the existing certified machinery (`cmr_prove_bound`, `cmr_contradiction`,
   `cmr_prove_imps`).  This layer adds dependency-carrying copies of the same
   table/propagation steps, uses the goal (or its integer negation) to drive a
   local propagation, returns a kernel-checked derivation directly when that
   propagation finds a contradiction, and otherwise restricts a replay to the
   support closure around the goal atoms.  The full premise bundle and the
   existing certificate solver remain the fail-closed fallback.

   No task, register, modulus or atom name is inspected. *)

let CMR_GD_LE_REFUTE = prove
 (`!a b:int. ((&1 <= a - b) ==> F) <=> a <= b`,
  REPEAT GEN_TAC THEN INT_ARITH_TAC);;

let CMR_GD_LT_REFUTE = prove
 (`!a b:int. ((&0 <= a - b) ==> F) <=> a < b`,
  REPEAT GEN_TAC THEN INT_ARITH_TAC);;

(* Encoding tags (plain tuples; no top-level type declarations, because the
   emitter inlines this file as a let-chain). *)
let cmr_gd_result_ok = 0;;
let cmr_gd_result_contra = 1;;
let cmr_gd_result_budget = 2;;
let cmr_gd_result_inconclusive = 3;;
let cmr_gd_outcome_prop = 0;;
let cmr_gd_outcome_reduced = 1;;
let cmr_gd_outcome_fallback = 2;;

let cmr_gd_tbl_create () = Hashtbl.create 1024;;
let cmr_gd_tbl_set tbl atom entry =
  let h = Hashtbl.hash_param 12 64 atom in
  let cur = match Hashtbl.find_opt tbl h with Some l -> l | None -> [] in
  let rest = List.filter (fun (u,_) -> not (aconv u atom)) cur in
  Hashtbl.replace tbl h ((atom,entry) :: rest);;
let cmr_gd_tbl_find tbl atom =
  let h = Hashtbl.hash_param 12 64 atom in
  match Hashtbl.find_opt tbl h with
  | None -> (None,None)
  | Some l ->
      (try snd (List.find (fun (u,_) -> aconv u atom) l)
       with Not_found -> (None,None));;

let rec cmr_gd_id_cons i ids =
  match ids with
  | [] -> [i]
  | x :: rest ->
      if i = x then ids
      else if i < x then i :: ids
      else x :: cmr_gd_id_cons i rest;;
let rec cmr_gd_id_union a b =
  match a, b with
  | [], ys -> ys
  | xs, [] -> xs
  | x :: xs, y :: ys ->
      if x = y then x :: cmr_gd_id_union xs ys
      else if x < y then x :: cmr_gd_id_union xs (y :: ys)
      else y :: cmr_gd_id_union (x :: xs) ys;;

(* Dependency-carrying numeric propagation (the same bound rule as
   cmr_rest_bounds/cmr_try_row/cmr_propagate, recording the origin premise
   indices of every tightened bound).  No certificate is constructed in this
   speculative pass; when a contradiction is detected, the traced premise
   subset is replayed once through the existing certified `cmr_propagate`.
   That keeps inconclusive queries cheap and returns a kernel-checked
   propagation derivation for every successful one. *)
let cmr_gd_num_rest_bounds tbl xs c a side =
  List.fold_left (fun acc (x,k) ->
    if aconv x a || Num.eq_num k cmr_zero then acc else
    match acc with
    | None -> None
    | Some (v, ids) ->
        let (lo,hi) = cmr_gd_tbl_find tbl x in
        let positive = Num.lt_num cmr_zero k in
        let needs_lo = if side = 0 then positive else not positive in
        let bnd = if needs_lo then lo else hi in
        (match bnd with
         | None -> None
         | Some (bv,_,bids) ->
             Some(Num.add_num v (Num.mult_num k bv),
                  cmr_gd_id_union bids ids)))
    (Some(c,[])) xs;;

let cmr_gd_num_try_row tbl row_id row_th (xs,c) changed contra_sup_ref =
  List.iter (fun (a,k) ->
    if not (Num.eq_num k cmr_zero) then begin
      let rest_lo = cmr_gd_num_rest_bounds tbl xs c a 0 in
      let rest_hi = cmr_gd_num_rest_bounds tbl xs c a 1 in
      match rest_lo, rest_hi with
      | Some(rlo,rlo_ids), Some(rhi,rhi_ids) ->
          let positive = Num.lt_num cmr_zero k in
          let (qlo,lo_ids) = if positive then
              (Num.div_num (Num.minus_num rhi) k, rhi_ids)
            else
              (Num.div_num (Num.minus_num rlo) k, rlo_ids) in
          let (qhi,hi_ids) = if positive then
              (Num.div_num (Num.minus_num rlo) k, rlo_ids)
            else
              (Num.div_num (Num.minus_num rhi) k, rhi_ids) in
          let alo = Num.ceiling_num qlo and ahi = Num.floor_num qhi in
          let lo_support = cmr_gd_id_cons row_id lo_ids in
          let hi_support = cmr_gd_id_cons row_id hi_ids in
          let (lo_cur,hi_cur) = cmr_gd_tbl_find tbl a in
          (match lo_cur with
           | Some(lv,_,_) when Num.le_num alo lv ->
               (match hi_cur with
                | Some(hv,_,hids) when Num.lt_num hv alo ->
                    contra_sup_ref := cmr_gd_id_union lo_support hids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ())
           | _ ->
               (match hi_cur with
                | Some(hv,_,hids) when Num.lt_num hv alo ->
                    contra_sup_ref := cmr_gd_id_union lo_support hids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ());
               changed := true;
               let (_,hi0) = cmr_gd_tbl_find tbl a in
               cmr_gd_tbl_set tbl a (Some(alo,row_th,lo_support), hi0));
          let (lo_cur2,hi_cur2) = cmr_gd_tbl_find tbl a in
          (match hi_cur2 with
           | Some(hv,_,_) when Num.le_num hv ahi ->
               (match lo_cur2 with
                | Some(lv,_,lids) when Num.lt_num ahi lv ->
                    contra_sup_ref := cmr_gd_id_union hi_support lids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ())
           | _ ->
               (match lo_cur2 with
                | Some(lv,_,lids) when Num.lt_num ahi lv ->
                    contra_sup_ref := cmr_gd_id_union hi_support lids;
                    failwith "CMR_GD_NUM_CONTRADICTION"
                | _ -> ());
               changed := true;
               let (l1,_) = cmr_gd_tbl_find tbl a in
               cmr_gd_tbl_set tbl a (l1, Some(ahi,row_th,hi_support)))
      | _ -> ()
    end) xs;;

let cmr_gd_num_propagate rows_dep tbl contra_sup_ref =
  let rec loop it =
    if it > 32 then failwith "cmr_gd_num_iteration_limit" else
    let changed = ref false in
    List.iter (fun (rid,th,form) ->
        cmr_gd_num_try_row tbl rid th form changed contra_sup_ref) rows_dep;
    if !changed then loop (it+1) else ()
  in loop 0;;

(* Replay a traced support subset with the existing certified propagation
   (cmr_rest_bounds / cmr_try_row / cmr_propagate / cmr_contradiction).  The
   subset contains only the premises the numeric pass actually used plus any
   fresh local assumptions (all of which are discharged by the caller). *)
let cmr_gd_certified_replay base_dtbl rows_dep support_ids
    fresh_tbl fresh_rows =
  let sup = List.filter (fun i -> i >= 0) support_ids in
  let in_sup i = List.mem i sup in
  let sub_rows = List.filter_map (fun (rid,th,form) ->
      if rid >= 0 && in_sup rid then Some(th,form) else None) rows_dep in
  let rows_all = sub_rows @ fresh_rows in
  let atoms = ref [] in
  let add_atom a =
    if not (List.exists (aconv a) !atoms) then atoms := a :: !atoms in
  List.iter (fun (_,(xs,_)) ->
      List.iter (fun (a,_) -> add_atom a) xs) rows_all;
  let sub_tbl = ref [] in
  List.iter (fun atom ->
      let (lo,hi) = cmr_gd_tbl_find base_dtbl atom in
      let pick b = match b with
        | Some(v,th,_) -> Some(v,th)
        | None -> None in
      let lo' = pick lo and hi' = pick hi in
      (match lo', hi' with
       | None, None -> ()
       | _ -> sub_tbl := cmr_tbl_set !sub_tbl atom (lo',hi'))) !atoms;
  let tbl0 = List.fold_left (fun tbl (atom,lo,hi) ->
      cmr_tbl_set tbl atom (lo,hi)) !sub_tbl fresh_tbl in
  let saved = !cmr_contra_ref in
  let restore () = cmr_contra_ref := saved in
  let res = ref None in
  (try
     ignore(cmr_propagate rows_all tbl0);
     restore ()
   with
   | Failure s when s = "CMR_REAL_CONTRADICTION" ->
       res := !cmr_contra_ref;
       restore ()
   | Failure _ -> restore ()
   | e -> restore (); raise e);
  !res;;

let cmr_gd_check_original_contra base_dtbl rows_dep =
  let local = Hashtbl.copy base_dtbl in
  let contra_sup = ref [] in
  let found = ref false in
  (try
     cmr_gd_num_propagate rows_dep local contra_sup
   with
   | Failure s when s = "CMR_GD_NUM_CONTRADICTION" -> found := true
   | Failure s when s = "cmr_gd_num_iteration_limit" ->
       if !cmr_stat_enabled then incr cmr_stat_q_budget
   | e -> raise e);
  if not !found then None
  else
    (match cmr_gd_certified_replay base_dtbl rows_dep !contra_sup [] [] with
     | Some fth -> Some(fth, !contra_sup)
     | None -> None);;

let cmr_gd_pick_var forbidden =
  let rec go i =
    let v = mk_var("cmr_gd_w" ^ string_of_int i, `:int`) in
    if List.exists (fun u -> u = v) forbidden then go (i+1) else v
  in go 0;;

let cmr_gd_refute_form base_dtbl rows_dep forbidden form_tm side bound_val =
  let wv = cmr_gd_pick_var forbidden in
  let h_eq_tm = mk_eq(wv, form_tm) in
  let h_eq_th = ASSUME h_eq_tm in
  match bridge_lf_row_of_thm h_eq_th with
  | None -> None
  | Some row_form ->
      let h_bnd_tm =
        if side = 0 then BRIDGE_INT_LE (bridge_int_lit bound_val) wv
        else BRIDGE_INT_LE wv (bridge_int_lit bound_val) in
      let h_bnd_th = ASSUME h_bnd_tm in
      let local = Hashtbl.copy base_dtbl in
      let fresh_entry =
        if side = 0 then (Some(bound_val,h_bnd_th,[-2]), None)
        else (None, Some(bound_val,h_bnd_th,[-2])) in
      cmr_gd_tbl_set local wv fresh_entry;
      let rows_aug = (-1,h_eq_th,row_form) :: rows_dep in
      let contra_sup = ref [] in
      let found = ref false in
      (try
         cmr_gd_num_propagate rows_aug local contra_sup
       with
       | Failure s when s = "CMR_GD_NUM_CONTRADICTION" -> found := true
       | Failure s when s = "cmr_gd_num_iteration_limit" ->
           if !cmr_stat_enabled then incr cmr_stat_q_budget
       | e -> raise e);
      if not !found then None
      else begin
        let fresh_lo =
          if side = 0 then Some(bound_val,h_bnd_th) else None in
        let fresh_hi =
          if side = 1 then Some(bound_val,h_bnd_th) else None in
        match cmr_gd_certified_replay base_dtbl rows_dep !contra_sup
                [(wv, fresh_lo, fresh_hi)] [(h_eq_th, row_form)] with
        | None -> None
        | Some fth ->
            let imp1 = DISCH h_eq_tm (DISCH h_bnd_tm fth) in
            let gen = GEN wv imp1 in
            let spec = SPEC form_tm gen in
            let le_false = MP spec (REFL form_tm) in
            Some(le_false, !contra_sup)
      end;;

let cmr_gd_direct_le base_dtbl a b =
  let goal = BRIDGE_INT_LE a b in
  let mk th =
    try Some(MP (cmr_prove_imps "cmr_gd_direct" [th] goal) th)
    with Failure _ -> None in
  match bridge_lf_of_term a, bridge_lf_of_term b with
  | Some([(atom,ka)],ca), Some([],cb)
      when Num.eq_num ka cmr_one && Num.eq_num ca cmr_zero ->
      let (_,hi) = cmr_gd_tbl_find base_dtbl atom in
      (match hi with
       | Some(hv,hth,_) when Num.le_num hv cb -> mk hth
       | _ -> None)
  | Some([],ca), Some([(atom,kb)],cb)
      when Num.eq_num kb cmr_one && Num.eq_num cb cmr_zero ->
      let (lo,_) = cmr_gd_tbl_find base_dtbl atom in
      (match lo with
       | Some(lv,lth,_) when Num.le_num ca lv -> mk lth
       | _ -> None)
  | _ -> None;;

let cmr_gd_refute_le base_dtbl rows_dep forbidden a b =
  let form_tm = mk_binop `(-):int->int->int` a b in
  match cmr_gd_refute_form base_dtbl rows_dep forbidden form_tm 0 cmr_one with
  | None -> None
  | Some(le_false, sup) ->
      (try Some(EQ_MP (ISPECL [a;b] CMR_GD_LE_REFUTE) le_false, sup)
       with Failure _ -> None);;

let cmr_gd_refute_lt base_dtbl rows_dep forbidden a b =
  let form_tm = mk_binop `(-):int->int->int` a b in
  match cmr_gd_refute_form base_dtbl rows_dep forbidden form_tm 0 cmr_zero with
  | None -> None
  | Some(le_false, sup) ->
      (try Some(EQ_MP (ISPECL [a;b] CMR_GD_LT_REFUTE) le_false, sup)
       with Failure _ -> None);;

let cmr_gd_goal_atoms goal =
  let atoms_of_tm tm =
    match bridge_lf_of_term tm with
    | Some f -> List.map fst (fst f)
    | None -> [] in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      setify (atoms_of_tm a @ atoms_of_tm b)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      setify (atoms_of_tm a @ atoms_of_tm b)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      setify (atoms_of_tm (lhand goal) @ atoms_of_tm (rand goal))
  | _ -> [];;

let cmr_gd_th_atoms th =
  let t = concl th in
  let terms =
    match t with
    | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` -> [a;b]
    | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` -> [a;b]
    | _ when is_eq t && type_of (lhand t) = `:int` -> [lhand t; rand t]
    | _ -> [] in
  List.concat (List.map (fun tm ->
      match bridge_lf_of_term tm with
      | Some f -> List.map fst (fst f)
      | None -> []) terms);;

let cmr_gd_support_select goal_atoms rows_dep dtbl extra_dep
    max_premises max_fuel =
  let goal_atoms = setify goal_atoms in
  if goal_atoms = [] then None
  else begin
    let invalid = ref false in
    let atom_sel = ref goal_atoms in
    let id_sel = ref [] in
    let nonbound_sel = ref [] in
    let add_id i =
      if i < 0 then invalid := true
      else if not (List.mem i !id_sel) then id_sel := i :: !id_sel in
    let add_atom a =
      if not (List.exists (aconv a) !atom_sel) then
        atom_sel := !atom_sel @ [a] in
    let add_atom_bounds a =
      let (lo,hi) = cmr_gd_tbl_find dtbl a in
      (match lo with Some(_,_,ids) -> List.iter add_id ids | None -> ());
      (match hi with Some(_,_,ids) -> List.iter add_id ids | None -> ()) in
    List.iter add_atom_bounds goal_atoms;
    let over () = List.length !nonbound_sel >= max_premises in
    let add_nonbound i =
      if i < 0 then invalid := true
      else if not (List.mem i !nonbound_sel) then begin
        nonbound_sel := i :: !nonbound_sel;
        add_id i
      end in
    let rec grow fuel =
      if fuel <= 0 || over () then ()
      else begin
        let frontier = !atom_sel in
        let touched a = List.exists (aconv a) frontier in
        let adds_new atoms =
          List.exists (fun a -> not (List.exists (aconv a) frontier)) atoms in
        let row_cands = List.filter_map (fun (rid,th,(xs,_)) ->
            let ats = List.map fst xs in
            if not (List.mem rid !nonbound_sel) &&
               List.exists (fun (a,_) -> touched a) xs && adds_new ats
            then Some(List.length xs, rid, xs) else None) rows_dep in
        let row_cands = List.sort (fun (n1,r1,_) (n2,r2,_) ->
            if n1 <> n2 then compare n1 n2 else compare r1 r2) row_cands in
        List.iter (fun (_,rid,xs) ->
            if not (over ()) then begin
              if rid < 0 then invalid := true
              else begin
                add_nonbound rid;
                List.iter (fun (a,_) -> add_atom a) xs;
                List.iter (fun (a,_) -> add_atom_bounds a) xs
              end
            end) row_cands;
        let fact_cands = List.filter_map (fun (fid,th) ->
            let ats = cmr_gd_th_atoms th in
            if not (List.mem fid !nonbound_sel) &&
               ats <> [] && List.exists touched ats && adds_new ats
            then Some(List.length ats, fid, ats) else None) extra_dep in
        let fact_cands = List.sort (fun (n1,f1,_) (n2,f2,_) ->
            if n1 <> n2 then compare n1 n2 else compare f1 f2) fact_cands in
        List.iter (fun (_,fid,ats) ->
            if not (over ()) then begin
              if fid < 0 then invalid := true
              else begin
                add_nonbound fid;
                List.iter add_atom ats;
                List.iter add_atom_bounds ats
              end
            end) fact_cands;
        grow (fuel - 1)
      end in
    grow max_fuel;
    let atoms_now = !atom_sel in
    let final_cap = max_premises * 4 in
    let all_inside allowed ats =
      List.for_all (fun a -> List.exists (aconv a) allowed) ats in
    List.iter (fun (rid,th,(xs,_)) ->
        if List.length !nonbound_sel < final_cap &&
           not (List.mem rid !nonbound_sel) then begin
          let ats = List.map fst xs in
          if ats <> [] && all_inside atoms_now ats then add_nonbound rid
        end) rows_dep;
    List.iter (fun (fid,th) ->
        if List.length !nonbound_sel < final_cap &&
           not (List.mem fid !nonbound_sel) then begin
          let ats = cmr_gd_th_atoms th in
          if ats = [] || all_inside atoms_now ats then add_nonbound fid
        end) extra_dep;
    if !invalid || !id_sel = [] then None else Some !id_sel
  end;;

let cmr_gd_goal_form goal =
  let lf tm = bridge_lf_of_term tm in
  match goal with
  | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
      (match lf a, lf b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
      (match lf a, lf b with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | _ when is_eq goal && type_of (lhand goal) = `:int` ->
      (match lf (lhand goal), lf (rand goal) with
       | Some x, Some y -> Some(bridge_lf_add x (bridge_lf_neg y))
       | _ -> None)
  | _ -> None;;

let cmr_gd_elim_rows goal_form rows_dep =
  let union_ids a b =
    List.fold_left (fun acc i ->
        if List.mem i acc then acc else i :: acc) a b in
  let basis = ref [] in
  List.iter (fun (rid,th,form) ->
      if rid >= 0 then begin
        let f = ref form and sup = ref [rid] in
        let changed = ref true and steps = ref 0 in
        while !changed && !steps < 8 do
          incr steps;
          changed := false;
          List.iter (fun (p,bf,bsup) ->
              let k = bridge_lf_coeff p (fst !f) in
              if not (Num.eq_num k cmr_zero) then begin
                f := bridge_lf_add !f (bridge_lf_scale (Num.minus_num k) bf);
                sup := union_ids bsup !sup;
                changed := true
              end) !basis
        done;
        let pick = List.fold_left (fun cur (a,k) ->
            let ak = Num.abs_num k in
            if Num.eq_num ak cmr_zero then cur else
            match cur with
            | None -> Some(a,ak)
            | Some(_,sk) ->
                let better =
                  (Num.eq_num ak cmr_one && not (Num.eq_num sk cmr_one)) ||
                  ((not (Num.eq_num ak cmr_one)) &&
                   (not (Num.eq_num sk cmr_one)) && Num.lt_num ak sk) in
                if better then Some(a,ak) else cur) None (fst !f) in
        (match pick with
         | None -> ()
         | Some(p,kp) ->
             let inv = Num.div_num cmr_one kp in
             let bf = bridge_lf_scale inv !f in
             basis := !basis @ [(p,bf,!sup)])
      end) rows_dep;
  let g = ref goal_form and gsup = ref [] in
  List.iter (fun (p,bf,bsup) ->
      let k = bridge_lf_coeff p (fst !g) in
      if not (Num.eq_num k cmr_zero) then begin
        g := bridge_lf_add !g (bridge_lf_scale (Num.minus_num k) bf);
        gsup := union_ids bsup !gsup
      end) !basis;
  (!g, !gsup);;

let cmr_gd_elim_support goal rows_dep dtbl extra_dep =
  match cmr_gd_goal_form goal with
  | None -> None
  | Some gform ->
      let (res, rids) = cmr_gd_elim_rows gform rows_dep in
      let atoms = setify (List.map fst (fst res)) in
      let ids = ref [] in
      let add i =
        if i >= 0 && not (List.mem i !ids) then ids := i :: !ids in
      List.iter add rids;
      List.iter (fun a ->
          let (lo,hi) = cmr_gd_tbl_find dtbl a in
          (match lo with Some(_,_,is) -> List.iter add is | None -> ());
          (match hi with Some(_,_,is) -> List.iter add is | None -> ())) atoms;
      List.iter (fun (fid,th) ->
          let ats = cmr_gd_th_atoms th in
          if ats <> [] &&
             List.for_all (fun a -> List.exists (aconv a) atoms) ats
          then add fid) extra_dep;
      if !ids = [] then None else Some !ids;;

let cmr_gd_filter_ids ths ids =
  let rec go i = function
    | [] -> []
    | th :: rest ->
        if List.mem i ids then th :: go (i+1) rest else go (i+1) rest
  in go 0 ths;;

let cmr_gd_prem_table ths =
  let tbl = Hashtbl.create (List.length ths * 2 + 7) in
  List.iteri (fun i th ->
      let t = concl th in
      let h = Hashtbl.hash_param 12 64 t in
      let cur = match Hashtbl.find_opt tbl h with Some l -> l | None -> [] in
      Hashtbl.replace tbl h ((t,i) :: cur)) ths;
  tbl;;

let cmr_gd_prem_lookup tbl th =
  let t = concl th in
  let h = Hashtbl.hash_param 12 64 t in
  match Hashtbl.find_opt tbl h with
  | None -> None
  | Some l ->
      (try Some (snd (List.find (fun (t',_) -> aconv t' t) l))
       with Not_found -> None);;

let cmr_gd_make_base_dtbl tbl prem_lookup ids_ok =
  let dtbl = cmr_gd_tbl_create () in
  let mk b =
    match b with
    | None -> None
    | Some(v,th) ->
        let ids =
          match prem_lookup th with
          | Some i -> [i]
          | None -> (ids_ok := false; [-1]) in
        Some(v,th,ids) in
  List.iter (fun (atom,(lo,hi)) ->
      cmr_gd_tbl_set dtbl atom (mk lo, mk hi)) tbl;
  dtbl;;

let cmr_gd_full_solve label ths goal =
  let n = List.length ths in
  if !cmr_stat_enabled then begin
    incr cmr_stat_q_prem_full_calls;
    cmr_stat_q_prem_full_sum := !cmr_stat_q_prem_full_sum + n;
    cmr_stat_add_max cmr_stat_q_prem_full_max n;
    cmr_stat_q_solver_actual_sum := !cmr_stat_q_solver_actual_sum + n;
    cmr_stat_add_max cmr_stat_q_solver_actual_max n
  end;
  let t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
  try
    let imp = cmr_prove_imps label ths goal in
    let th = List.fold_left (fun acc h -> MP acc h) imp ths in
    if !cmr_stat_enabled then
      cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
        (Sys.time () -. t0);
    th
  with Failure s ->
    if !cmr_stat_enabled then
      cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
        (Sys.time () -. t0);
    raise (Failure s);;

let cmr_gd_reduced_solve label ths subgoal ids =
  let rths = cmr_gd_filter_ids ths ids in
  let n = List.length rths in
  let total = List.length ths in
  if n <= 0 || n >= total || n > 64 then None
  else begin
    if !cmr_stat_enabled then begin
      incr cmr_stat_q_prem_reduced_calls;
      cmr_stat_q_prem_reduced_sum := !cmr_stat_q_prem_reduced_sum + n;
      cmr_stat_add_max cmr_stat_q_prem_reduced_max n;
      cmr_stat_q_solver_actual_sum := !cmr_stat_q_solver_actual_sum + n;
      cmr_stat_add_max cmr_stat_q_solver_actual_max n
    end;
    let t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
    try
      let imp = cmr_prove_imps label rths subgoal in
      let th = List.fold_left (fun acc h -> MP acc h) imp rths in
      if !cmr_stat_enabled then
        cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
          (Sys.time () -. t0);
      Some th
    with Failure _ ->
      if !cmr_stat_enabled then
        cmr_stat_q_solver_seconds := !cmr_stat_q_solver_seconds +.
          (Sys.time () -. t0);
      None
  end;;

let cmr_q_dedup_ths ths =
  List.fold_left (fun acc th ->
      if List.exists (fun th' -> aconv (concl th') (concl th)) acc then acc
      else acc @ [th]) [] ths;;

let cmr_q_bound_thms tbl =
  List.concat (List.map (fun (_, (lo, hi)) ->
      (match lo with Some(_,th) -> [th] | None -> []) @
      (match hi with Some(_,th) -> [th] | None -> [])) tbl);;

let cmr_q_all_cert_thms rows extra_facts tbl =
  cmr_q_dedup_ths (List.map fst rows @ extra_facts @ cmr_q_bound_thms tbl);;

(* ------------------------------------------------------------------------- *)
(* T11.149.3: gated premise-relevance probe.                                  *)
(*                                                                           *)
(* Disabled by default.  TEKMERION_CMR_PREM_REL unset/empty/0/off/false/no   *)
(* leaves it inert; 1/on/yes selects `cmr_prem_rel.jsonl' in the current     *)
(* directory and any other value is a literal output path.  For qualifying   *)
(* large obligations (at least cmr_prem_rel_min_premises premises, bounded   *)
(* to cmr_prem_rel_max obligations per process) it solves the SAME goal with *)
(* three premise bundles and records outcome, certificate-search/LP calls,   *)
(* pivots and CPU time:                                                     *)
(*   full      = all row, extra-fact and bound premises;                     *)
(*   eqbounds  = row/equality premises plus bound-table theorems only (no    *)
(*               extra facts);                                               *)
(*   selected  = dependency-selected subset after equality elimination       *)
(*               (cmr_gd_elim_support over the full premise bundle).         *)
(* The production path is untouched: it still performs its own search and   *)
(* falls back to the full premise bundle, so a failure of a reduced bundle   *)
(* never establishes anything about the complete context.  Diagnostic only; *)
(* default-off; all decisions and proof terms remain kernel-checked.         *)
(* ------------------------------------------------------------------------- *)

let cmr_prem_rel_env_path () =
  match (try Some (Sys.getenv "TEKMERION_CMR_PREM_REL")
         with Not_found -> None) with
  | Some v -> cmr_qlog_resolve_value v
  | None -> "";;
let cmr_prem_rel_path = ref (cmr_prem_rel_env_path ());;
let cmr_prem_rel_channel : out_channel option ref = ref None;;
let cmr_prem_rel_seq = ref 0;;
let cmr_prem_rel_max = 128;;
let cmr_prem_rel_min_premises = 64;;
let cmr_prem_rel_close () =
  (match !cmr_prem_rel_channel with
   | Some ch -> (try flush ch; close_out ch with _ -> ())
   | None -> ());
  cmr_prem_rel_channel := None;;
let cmr_prem_rel_set_path p =
  cmr_prem_rel_close ();
  cmr_prem_rel_path := p;;
let cmr_prem_rel_emit line =
  let ch =
    match !cmr_prem_rel_channel with
    | Some ch -> Some ch
    | None ->
        if !cmr_prem_rel_path = "" then None
        else
          (try
             let ch = open_out_gen
                        [Open_wronly; Open_creat; Open_trunc; Open_text]
                        0o644 !cmr_prem_rel_path in
             cmr_prem_rel_channel := Some ch;
             Some ch
           with Sys_error _ -> None) in
  match ch with
  | Some ch ->
      (try output_string ch line; output_char ch '\n'; flush ch
       with Sys_error _ -> ())
  | None -> ();;

let cmr_prem_rel_run label goal ths rows extra_facts tbl
    rows_dep base_dtbl extra_dep =
  if !cmr_prem_rel_path <> "" &&
     !cmr_prem_rel_seq < cmr_prem_rel_max &&
     List.length ths >= cmr_prem_rel_min_premises then begin
    let seq = !cmr_prem_rel_seq in
    incr cmr_prem_rel_seq;
    let full_ths = ths in
    let eqb_ths = cmr_q_all_cert_thms rows [] tbl in
    let sel_ids = cmr_gd_elim_support goal rows_dep base_dtbl extra_dep in
    let sel_ths = match sel_ids with
      | Some ids -> cmr_gd_filter_ids ths ids
      | None -> [] in
    let sel_n = match sel_ids with
      | Some ids -> List.length ids
      | None -> 0 in
    let solve_bundle tag bundle =
      if bundle = [] then ("empty", 0, 0, 0, 0.0, "")
      else begin
        cmr_cert_eq_basis_cache_clear ();
        cmr_diag_cert_calls := 0;
        cmr_diag_lp_calls := 0;
        cmr_diag_pivots := 0;
        cmr_diag_enabled := true;
        let t0 = Sys.time () in
        let (status, msg) =
          try
            let imp = cmr_prove_imps (label ^ "_" ^ tag) bundle goal in
            let th = List.fold_left (fun acc h -> MP acc h) imp bundle in
            ignore th;
            ("success", "")
          with Failure s -> ("failure", s)
             | e -> ("failure", Printexc.to_string e) in
        let dt = Sys.time () -. t0 in
        let cc = !cmr_diag_cert_calls in
        let lc = !cmr_diag_lp_calls in
        let pv = !cmr_diag_pivots in
        cmr_diag_enabled := false;
        (status, cc, lc, pv, dt, msg)
      end in
    let (fs, fcc, flc, fpv, fdt, fmsg) = solve_bundle "full" full_ths in
    let (es, ecc, elc, epv, edt, emsg) = solve_bundle "eqbounds" eqb_ths in
    let (ss, scc, slc, spv, sdt, smsg) = solve_bundle "selected" sel_ths in
    let jstr = cmr_qlog_json_string in
    let bundle_json ths_n status cc lc pv dt msg =
      Printf.sprintf
        "{\"premises\":%d,\"outcome\":%s,\"cert_calls\":%d,\"lp_calls\":%d,\"pivots\":%d,\"cpu_s\":%.6f,\"detail\":%s}"
        ths_n (jstr status) cc lc pv dt (jstr msg) in
    let line = Printf.sprintf
      "{\"kind\":\"cmr_prem_rel\",\"version\":\"T11.149.3.v1\",\"seq\":%d,\"label\":%s,\"goal_term\":%s,\"premises\":{\"full\":%d,\"eqbounds\":%d,\"selected\":%d,\"selected_ids\":%d},\"full_premise\":%s,\"eqbounds\":%s,\"selected\":%s,\"production_full_fallback\":true}"
      seq (jstr label) (jstr (string_of_term goal))
      (List.length full_ths) (List.length eqb_ths) (List.length sel_ths)
      sel_n
      (bundle_json (List.length full_ths) fs fcc flc fpv fdt fmsg)
      (bundle_json (List.length eqb_ths) es ecc elc epv edt emsg)
      (bundle_json (List.length sel_ths) ss scc slc spv sdt smsg) in
    cmr_prem_rel_emit line
  end;;

let cmr_q_prove_all label rows extra_facts tbl goal =
  let t_start = if !cmr_stat_enabled then Sys.time () else 0.0 in
  let solver_before = if !cmr_stat_enabled then !cmr_stat_q_solver_actual_sum else 0 in
  let ths = cmr_q_all_cert_thms rows extra_facts tbl in
  let n_before = List.length ths in
  let prem_rel_ctx = ref None in
  let prem_rel_done = ref false in
  let run_prem_rel_ctx () =
    if not !prem_rel_done then begin
      prem_rel_done := true;
      try
        match !prem_rel_ctx with
        | Some (rows_dep, base_dtbl, extra_dep) ->
            cmr_prem_rel_run label goal ths rows extra_facts tbl
              rows_dep base_dtbl extra_dep
        | None -> ()
      with _ -> ()
    end in
  if !cmr_stat_enabled then begin
    incr cmr_stat_q_total;
    cmr_stat_q_prem_before_sum := !cmr_stat_q_prem_before_sum + n_before;
    cmr_stat_add_max cmr_stat_q_prem_before_max n_before;
    cmr_stat_q_rows_sum := !cmr_stat_q_rows_sum + List.length rows;
    cmr_stat_q_extra_sum := !cmr_stat_q_extra_sum + List.length extra_facts;
    cmr_stat_q_bounds_sum := !cmr_stat_q_bounds_sum +
      List.length (cmr_q_bound_thms tbl)
  end;
  try
    let prem_tbl = cmr_gd_prem_table ths in
    let prem_lookup th = cmr_gd_prem_lookup prem_tbl th in
    let ids_ok = ref true in
    let rows_dep = List.map (fun (th,form) ->
        let rid = match prem_lookup th with
          | Some i -> i
          | None -> (ids_ok := false; -1) in
        (rid, th, form)) rows in
    let base_dtbl = cmr_gd_make_base_dtbl tbl prem_lookup ids_ok in
    let extra_dep = List.filter_map (fun th ->
        match prem_lookup th with
        | Some i -> Some(i, th)
        | None -> (ids_ok := false; None)) extra_facts in
    prem_rel_ctx := Some (rows_dep, base_dtbl, extra_dep);
    let forbidden_vars =
      let terms = goal :: List.concat
          (List.map (fun th -> concl th :: hyp th) ths) in
      List.fold_left (fun acc t ->
          List.fold_left (fun acc v ->
              if List.mem v acc then acc else v :: acc) acc (frees t)) [] terms in
    let run_prop f =
      if !cmr_stat_enabled then begin
        incr cmr_stat_q_prop_calls;
        let t0 = Sys.time () in
        let r = f () in
        cmr_stat_q_prop_seconds := !cmr_stat_q_prop_seconds +.
          (Sys.time () -. t0);
        r
      end else f () in
    let base_cache = ref None in
    let get_base_prop () =
      match !base_cache with
      | Some r -> r
      | None ->
          let r = run_prop (fun ()
              -> cmr_gd_check_original_contra base_dtbl rows_dep) in
          base_cache := Some r;
          r in
    let goal_kind =
      match goal with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` -> (0,a,b)
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` -> (1,a,b)
      | _ when is_eq goal && type_of (lhand goal) = `:int` ->
          (2, lhand goal, rand goal)
      | _ when aconv goal `F` -> (3, goal, goal)
      | _ -> (4, goal, goal) in
    let prop_res = ref None in
    let eq_partial = ref None in
    (match goal_kind with
     | (0,a,b) ->
         (match cmr_gd_direct_le base_dtbl a b with
          | Some th -> prop_res := Some(th, [])
          | None ->
              (match run_prop (fun () ->
                   cmr_gd_refute_le base_dtbl rows_dep forbidden_vars a b) with
               | Some(th,sup) -> prop_res := Some(th,sup)
               | None -> ()))
     | (1,a,b) ->
         (match run_prop (fun () ->
              cmr_gd_refute_lt base_dtbl rows_dep forbidden_vars a b) with
          | Some(th,sup) -> prop_res := Some(th,sup)
          | None -> ())
     | (2,a,b) ->
         if !cmr_stat_enabled then incr cmr_stat_q_eq_splits;
         let r1 = match cmr_gd_direct_le base_dtbl a b with
           | Some th -> Some(th, [])
           | None -> run_prop (fun () ->
               cmr_gd_refute_le base_dtbl rows_dep forbidden_vars a b) in
         let r2 = match cmr_gd_direct_le base_dtbl b a with
           | Some th -> Some(th, [])
           | None -> run_prop (fun () ->
               cmr_gd_refute_le base_dtbl rows_dep forbidden_vars b a) in
         (match r1, r2 with
          | Some(h1,sup1), Some(h2,sup2) ->
              (try
                 let eqth =
                   EQ_MP (ISPECL [a;b] INT_LE_ANTISYM) (CONJ h1 h2) in
                 prop_res := Some(eqth, sup1 @ sup2)
               with Failure _ -> ())
          | Some(h1,sup1), None ->
              eq_partial := Some(0,a,b,h1,sup1)
          | None, Some(h2,sup2) ->
              eq_partial := Some(1,a,b,h2,sup2)
          | None,None -> ())
     | (3,_,_) ->
         (match get_base_prop () with
          | Some(fth,sup) -> prop_res := Some(fth,sup)
          | None -> ())
     | _ -> ());
    let solve_subgoal sub_label subgoal =
      match get_base_prop () with
      | Some(fth,_) ->
          (try (CONTR subgoal fth, cmr_gd_outcome_prop)
           with Failure _ ->
             (cmr_gd_full_solve label ths subgoal, cmr_gd_outcome_fallback))
      | None ->
          if !cmr_stat_enabled then incr cmr_stat_q_prop_inconclusive;
          let goal_atoms = cmr_gd_goal_atoms subgoal in
          let seen = ref [] in
          let attempt_sel sel =
            match sel with
            | None -> None
            | Some ids ->
                let k = List.sort compare ids in
                if List.mem k !seen then None
                else begin
                  seen := k :: !seen;
                  cmr_gd_reduced_solve (sub_label ^ "_red") ths subgoal ids
                end in
          let select_timed f =
            if !ids_ok then begin
              let t0 = if !cmr_stat_enabled then Sys.time () else 0.0 in
              let r = f () in
              if !cmr_stat_enabled then
                cmr_stat_q_select_seconds := !cmr_stat_q_select_seconds +.
                  (Sys.time () -. t0);
              r
            end else None in
          let rec try_tiers = function
            | [] -> None
            | tier :: rest ->
                let sel = select_timed (fun () ->
                    cmr_gd_support_select goal_atoms rows_dep base_dtbl
                      extra_dep tier 4) in
                (match attempt_sel sel with
                 | Some th -> Some th
                 | None -> try_tiers rest) in
          let elim_res =
            match attempt_sel (select_timed (fun () ->
                cmr_gd_elim_support subgoal rows_dep base_dtbl extra_dep)) with
            | Some th -> Some th
            | None -> try_tiers [2;4] in
          (match elim_res with
           | Some th -> (th, cmr_gd_outcome_reduced)
           | None ->
               (cmr_gd_full_solve label ths subgoal,
                cmr_gd_outcome_fallback)) in
    let final_th, outcome, prop_sup =
      match !prop_res with
      | Some(th,sup) -> (th, cmr_gd_outcome_prop, sup)
      | None ->
          (match goal_kind, !eq_partial with
           | (2,a,b), Some(0,_,_,h_ab,sup) ->
               let (h_ba, tag) = solve_subgoal (label ^ "_eq_rev")
                   (BRIDGE_INT_LE b a) in
               let eqth =
                 EQ_MP (ISPECL [a;b] INT_LE_ANTISYM) (CONJ h_ab h_ba) in
               (eqth, tag, sup)
           | (2,a,b), Some(1,_,_,h_ba,sup) ->
               let (h_ab, tag) = solve_subgoal (label ^ "_eq_fwd")
                   (BRIDGE_INT_LE a b) in
               let eqth =
                 EQ_MP (ISPECL [a;b] INT_LE_ANTISYM) (CONJ h_ab h_ba) in
               (eqth, tag, sup)
           | (4,_,_), _ ->
               if !cmr_stat_enabled then incr cmr_stat_q_unsupported;
               let th = cmr_gd_full_solve label ths goal in
               (th, cmr_gd_outcome_fallback, [])
           | _ ->
               let (th, tag) = solve_subgoal label goal in
               (th, tag, [])) in
    if !cmr_stat_enabled then begin
      let elapsed = Sys.time () -. t_start in
      cmr_stat_q_seconds := !cmr_stat_q_seconds +. elapsed;
      let sup_ids = List.fold_left (fun acc i ->
          if i < 0 || List.mem i acc then acc else i :: acc) [] prop_sup in
      let sup_n = List.length sup_ids in
      cmr_stat_q_prop_support_sum := !cmr_stat_q_prop_support_sum + sup_n;
      cmr_stat_add_max cmr_stat_q_prop_support_max sup_n;
      if outcome = cmr_gd_outcome_prop then incr cmr_stat_q_prop_proven
      else if outcome = cmr_gd_outcome_reduced then incr cmr_stat_q_reduced
      else incr cmr_stat_q_fallback;
      let solver_used =
        !cmr_stat_q_solver_actual_sum - solver_before in
      let out_name = if outcome = cmr_gd_outcome_prop then "prop_proven"
        else if outcome = cmr_gd_outcome_reduced then "reduced_support"
        else "fallback" in
      Printf.eprintf
        "CMR_GD event=query label=%s outcome=%s premises_before=%d premises_solver=%d prop_support=%d\n%!"
        label out_name n_before solver_used sup_n
    end;
    run_prem_rel_ctx ();
    final_th
  with Failure s ->
    if !cmr_stat_enabled then begin
      cmr_stat_q_seconds := !cmr_stat_q_seconds +. (Sys.time () -. t_start);
      incr cmr_stat_q_refused;
      let solver_used =
        !cmr_stat_q_solver_actual_sum - solver_before in
      Printf.eprintf
        "CMR_GD event=query label=%s outcome=refused premises_before=%d premises_solver=%d reason=%s\n%!"
        label n_before solver_used s
    end;
    run_prem_rel_ctx ();
    raise (Failure s);;
(* END CMR_GOALDIR_STANDALONE *)

let cmr_q_residual_form target_form free_atoms rows =
  cmr_eliminate target_form (List.map snd rows) free_atoms;;

let cmr_q_residual_bad target_form free_atoms rows pnum =
  let residual = cmr_q_residual_form target_form free_atoms rows in
  List.filter_map (fun (a,k) ->
      if Num.eq_num (Num.mod_num k pnum) cmr_zero then None else Some a) (fst residual);;

(* Linear facts `lhs <= rhs` (or `lhs < rhs`) from the decoded context,
   represented as `rhs - lhs (- 1) >= 0`.  They are only used to derive
   candidate table bounds via exact certificates; no name or literal is
   inspected. *)
let cmr_q_ineq_forms extra_facts =
  List.filter_map (fun th ->
      let t = concl th in
      match t with
      | Comb(Comb(Const("int_le",_),a),b) when type_of a = `:int` ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some fa, Some fb ->
               Some(th, bridge_lf_add fb (bridge_lf_neg fa))
           | _ -> None)
      | Comb(Comb(Const("int_lt",_),a),b) when type_of a = `:int` ->
          (match bridge_lf_of_term a, bridge_lf_of_term b with
           | Some fa, Some fb ->
               Some(th, bridge_lf_add
                      (bridge_lf_add fb (bridge_lf_neg fa))
                      ([], Num.minus_num cmr_one))
           | _ -> None)
      | _ -> None) extra_facts;;

let cmr_q_ineq_pass extra_facts tbl0 =
  let forms = cmr_q_ineq_forms extra_facts in
  let changed = ref false in
  let tbl = ref tbl0 in
  let rec loop it =
    if it >= 4 then !tbl else begin
      changed := false;
      List.iter (fun (th,(xs,c)) ->
          List.iter (fun (a,k) ->
              if not (Num.eq_num k cmr_zero) then begin
                match cmr_rest_bounds !tbl xs c a 1 with
                | None -> ()
                | Some(rhi,bths) ->
                    let q = Num.div_num (Num.minus_num rhi) k in
                    if Num.lt_num cmr_zero k then begin
                      let v = Num.ceiling_num q in
                      let (lo_cur,_) = cmr_tbl_find !tbl a in
                      let better = match lo_cur with
                        | None -> true
                        | Some(lv,_) -> Num.lt_num lv v in
                      if better then begin
                        let goal = BRIDGE_INT_LE (bridge_int_lit v) a in
                        let ths = th :: bths in
                        (try
                           let proof = cmr_mp_prove ths goal in
                           let (_,hi0) = cmr_tbl_find !tbl a in
                           tbl := cmr_tbl_set !tbl a (Some(v,proof), hi0);
                           changed := true
                         with Failure _ -> ())
                      end
                    end else begin
                      let v = Num.floor_num q in
                      let (_,hi_cur) = cmr_tbl_find !tbl a in
                      let better = match hi_cur with
                        | None -> true
                        | Some(hv,_) -> Num.lt_num v hv in
                      if better then begin
                        let goal = BRIDGE_INT_LE a (bridge_int_lit v) in
                        let ths = th :: bths in
                        (try
                           let proof = cmr_mp_prove ths goal in
                           let (lo0,_) = cmr_tbl_find !tbl a in
                           tbl := cmr_tbl_set !tbl a (lo0, Some(v,proof));
                           changed := true
                         with Failure _ -> ())
                      end
                    end
              end) xs) forms;
      if !changed then loop (it+1) else !tbl
    end in
  loop 0;;

let cmr_q_small_domain tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  match lo, hi with
  | Some(lv,_), Some(hv,_) when
      Num.le_num (Num.sub_num hv lv) (Num.num_of_int 4) ->
      let rec go acc v =
        if Num.lt_num hv v then List.rev acc
        else go (v :: acc) (Num.add_num v cmr_one) in
      Some(go [] lv)
  | _ -> None;;

let cmr_q_relation_goals tbl residual pnum =
  let (xs,c) = residual in
  let bad = List.filter (fun (_,k) ->
      not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) xs in
  let bad_atoms = List.map fst bad in
  let doms = List.map (fun a ->
      match cmr_q_small_domain tbl a with
      | Some d -> Some(a,d)
      | None -> None) bad_atoms in
  if bad_atoms = [] || List.exists (fun x -> x = None) doms then []
  else begin
    let doms = List.filter_map (fun x -> x) doms in
    let size = List.fold_left (fun acc (_,d) ->
        Num.mult_num acc (Num.num_of_int (List.length d))) cmr_one doms in
    if Num.lt_num (Num.num_of_int 256) size then []
    else begin
      let rec enum = function
        | [] -> [[]]
        | (a,vals)::rest ->
            let tails = enum rest in
            List.concat (List.map (fun v ->
                List.map (fun tl -> (a,v)::tl) tails) vals) in
      let assignments = enum doms in
      let eval asg =
        let s = List.fold_left (fun acc (a,y) ->
            let k = bridge_lf_coeff a bad in
            Num.add_num acc (Num.mult_num k y)) c asg in
        Num.mod_num s pnum in
      let feasible = List.filter (fun asg ->
          Num.eq_num (eval asg) cmr_zero) assignments in
      if feasible = [] then []
      else begin
        let rels = ref [] in
        let add_rel terms const =
          if not (List.exists (fun (t',c') ->
              Num.eq_num c' const &&
              List.for_all (fun (a,k) ->
                  Num.eq_num k (bridge_lf_coeff a t')) terms &&
              List.for_all (fun (a,k) ->
                  Num.eq_num k (bridge_lf_coeff a terms)) t') !rels)
          then rels := (terms, const) :: !rels in
        List.iter (fun a ->
            let vals = List.map (fun asg -> List.assoc a asg) feasible in
            match vals with
            | v::_ when List.for_all (Num.eq_num v) vals ->
                add_rel [(a,cmr_one)] v
            | _ -> ()) bad_atoms;
        let n = List.length bad_atoms in
        for i = 0 to n-1 do
          for j = i+1 to n-1 do
            let a = List.nth bad_atoms i and b = List.nth bad_atoms j in
            List.iter (fun (s1,s2) ->
                let vals = List.map (fun asg ->
                    Num.add_num (Num.mult_num s1 (List.assoc a asg))
                      (Num.mult_num s2 (List.assoc b asg))) feasible in
                match vals with
                | v::_ when List.for_all (Num.eq_num v) vals ->
                    add_rel [(a,s1);(b,s2)] v
                | _ -> ()) [(cmr_one,cmr_one);(cmr_one,Num.minus_num cmr_one)]
          done
        done;
        List.map (fun (terms,const) ->
            let lhs = bridge_lf_term (terms, cmr_zero) in
            mk_eq(lhs, bridge_int_lit const)) !rels
      end
    end
  end;;

let cmr_q_endpoint_values tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  let vals = (match lo with Some(v,_) -> [v] | None -> []) @
             (match hi with Some(v,_) -> [v] | None -> []) in
  List.fold_left (fun acc v ->
      if List.exists (Num.eq_num v) acc then acc else acc @ [v]) [] vals;;

let cmr_q_force_endpoint_pass label rows extra_facts tbl a attempts_ref max_attempts =
  let vals = cmr_q_endpoint_values tbl a in
  let rec go = function
    | [] -> None
    | v :: rest ->
        if !attempts_ref >= max_attempts then None
        else begin
          incr attempts_ref;
          if cmr_dbg_enabled then incr cmr_q_attr_endpoint_queries;
          let goal = mk_eq(a, bridge_int_lit v) in
          let r = cmr_q_timed_acc cmr_q_attr_endpoint_query_s (fun () ->
              try Some(cmr_q_prove_all label rows extra_facts tbl goal)
              with Failure _ -> None) in
          match r with
          | Some eqth -> Some(v, eqth)
          | None -> go rest
        end in
  go vals;;

let cmr_q_add_forced rows a v eqth =
  let form = match bridge_lf_row_of_thm eqth with
    | Some f when not (cmr_lf_zero f) -> f
    | _ -> failwith "CMR_Q: cannot linearise forced equality" in
  rows @ [(eqth, form)];;

let cmr_q_cond_wrap_info a =
  if not (is_cond a) then None else
  try
    let (c,(x,y)) = dest_cond a in
    if not (is_binop `(<):int->int->bool` c) then None else
    let (t,B) = dest_binop `(<):int->int->bool` c in
    if not (aconv x t) then None else
    if not (is_binop `(-):int->int->int` y) then None else
    let (y1,y2) = dest_binop `(-):int->int->int` y in
    if aconv y1 t && aconv y2 B then Some(a,t,B) else None
  with _ -> None;;

let cmr_q_product_rhs_val_atom extra_facts =
  let counts = ref [] in
  let bump a =
    let rec go = function
      | [] -> [(a,1)]
      | (b,n)::rest when aconv a b -> (b,n+1)::rest
      | p::rest -> p :: go rest in
    counts := go !counts in
  List.iter (fun th ->
      let t = concl th in
      let rhs = match t with
        | Comb(Comb(Const("int_le",_),_),b) when type_of b = `:int` -> Some b
        | Comb(Comb(Const("int_lt",_),_),b) when type_of b = `:int` -> Some b
        | _ -> None in
      match rhs with
      | None -> ()
      | Some b ->
          (match bridge_lf_of_term b with
           | Some([(a,k)],_) when not (Num.eq_num k cmr_zero) ->
               (match cmr_q_dest_val_atom a with
                | Some _ -> bump a
                | None -> ())
           | _ -> ())) extra_facts;
  match !counts with
  | [] -> None
  | (a,n)::rest ->
      let best = List.fold_left (fun (ba,bn) (x,m) ->
          if m > bn then (x,m) else (ba,bn)) (a,n) rest in
      if snd best > 1 then Some(fst best) else None;;

let cmr_q_ground_prove tag goal =
  try Some(cmr_q_prove_all tag [] [] [] goal)
  with Failure _ ->
    try Some(prove(goal, CONV_TAC INT_REDUCE_CONV))
    with Failure _ -> None;;

let cmr_q_high_word_bound_facts label pnum operand d_int_tm d_form
    rows extra_facts tbl =
  let pnum_int = bridge_int_lit pnum in
  let rec bitlen k pow =
    if Num.lt_num pnum pow then k
    else bitlen (k+1) (Num.mult_num pow (Num.num_of_int 2)) in
  let n = bitlen 0 (Num.num_of_int 1) in
  let base_num = Num.power_num (Num.num_of_int 2) (Num.num_of_int n) in
  let base_tm = bridge_int_lit base_num in
  let atoms = List.fold_left (fun acc (_,(xs,_)) ->
      List.fold_left (fun acc (a,_) ->
          if List.exists (aconv a) acc then acc else a :: acc) acc xs)
      [] rows in
  let infos = List.filter_map cmr_q_cond_wrap_info atoms in
  let c_atom_opt = cmr_q_product_rhs_val_atom extra_facts in
  let proved ths =
    let rec go acc = function
      | [] -> Some(List.rev acc)
      | None :: _ -> None
      | Some th :: rest -> go (th :: acc) rest in
    go [] ths in
  List.concat (List.map (fun (w0,t,bw0) ->
      match c_atom_opt, bridge_lf_of_term t with
      | Some c_tm, Some([(h_atom,k)],c0) when Num.eq_num k cmr_one ->
          (match cmr_q_dest_val_atom c_tm with
           | None -> []
           | Some cw ->
               let cbits = bridge_word_width (type_of cw) in
               let c_num = Num.sub_num (cmr_pow2 cbits) cmr_one in
               let c_tm_int = bridge_int_lit c_num in
               let ell_form = bridge_lf_add d_form
                   (bridge_lf_neg
                      (bridge_lf_scale base_num ([(h_atom,cmr_one)], cmr_zero))) in
               let ell_tm = bridge_lf_term ell_form in
               let lt a b = mk_binop `(<):int->int->bool` a b in
               let le a b = BRIDGE_INT_LE a b in
               let bminus2 = mk_binop `(-):int->int->int` base_tm
                   (bridge_int_lit (Num.num_of_int 2)) in
               let c_upper = mk_binop bridge_int_mul_tm c_tm_int bminus2 in
               let pre = label ^ "_hw" in
               let goals =
                 [ ("base_pos", lt (bridge_int_lit cmr_zero) base_tm) ;
                   ("ell_nonneg", le (bridge_int_lit cmr_zero) ell_tm) ;
                   ("decomp", mk_eq(
                      mk_binop bridge_int_add_tm
                        (mk_binop bridge_int_mul_tm h_atom base_tm) ell_tm,
                      d_int_tm)) ;
                   ("D_upper", le d_int_tm c_upper) ;
                   ("one_le_C", le (bridge_int_lit cmr_one) c_tm_int) ] in
               let ths = List.map (fun (tag,g) ->
                   try Some(cmr_q_prove_all (pre ^ "_" ^ tag)
                       rows extra_facts tbl g)
                   with Failure _ ->
                     (if tag = "base_pos" || tag = "one_le_C"
                      then cmr_q_ground_prove (pre ^ "_" ^ tag) g
                      else if tag = "decomp"
                      then (try Some(prove(g, CONV_TAC INT_RING)) with Failure _ -> None)
                      else None)) goals in
               (match proved ths with
                | None -> []
                | Some ths ->
                    let ant = end_itlist CONJ ths in
                    let hle = MP (ISPECL
                        [h_atom; ell_tm; d_int_tm; base_tm; c_tm_int]
                        CMQ_HIGH_WORD_LT_DIVIDEND) ant in
                    [hle]))
      | _ -> []) infos);;

let cmr_q_wrap_pass label rows extra_facts tbl =
  let atoms = List.fold_left (fun acc (_,(xs,_)) ->
      List.fold_left (fun acc (a,_) ->
          if List.exists (aconv a) acc then acc else a :: acc) acc xs)
      [] rows in
  let infos = List.filter_map cmr_q_cond_wrap_info atoms in
  let rows = ref rows and tbl = ref tbl and changed = ref false in
  List.iter (fun (a,t,B) ->
      let one_goal = BRIDGE_INT_LE (bridge_int_lit cmr_one) B in
      let h_one =
        try Some(cmr_q_prove_all (label ^ "_wrap_one")
            !rows extra_facts !tbl one_goal)
        with Failure _ -> None in
      match h_one with
      | None -> ()
      | Some h_one ->
          let try_eq h_cond lem =
            try
              let ant = CONJ h_one h_cond in
              let eq_th = MP (ISPECL [t;B] lem) ant in
              let form = match bridge_lf_row_of_thm eq_th with
                | Some f when not (cmr_lf_zero f) -> Some f
                | _ -> None in
              match form with
              | None -> false
              | Some f ->
                  if List.exists (fun (th,_) ->
                      aconv (concl th) (concl eq_th)) !rows then true
                  else begin
                    rows := !rows @ [(eq_th, f)];
                    changed := true;
                    true
                  end
            with Failure _ -> false in
          let did_eq =
            (try
               let h = cmr_q_prove_all (label ^ "_wrap_lt")
                   !rows extra_facts !tbl (mk_binop `(<):int->int->bool` t B) in
               try_eq h CMQ_COND_WRAP_EQ
             with Failure _ -> false) ||
            (try
               let h = cmr_q_prove_all (label ^ "_wrap_ge")
                   !rows extra_facts !tbl (BRIDGE_INT_LE B t) in
               try_eq h CMQ_COND_WRAP_GE
             with Failure _ -> false) in
          if not did_eq then begin
            try
              let h0 = cmr_q_prove_all (label ^ "_wrap_lo")
                  !rows extra_facts !tbl
                  (BRIDGE_INT_LE (bridge_int_lit cmr_zero) t) in
              let hle = cmr_q_prove_all (label ^ "_wrap_hi")
                  !rows extra_facts !tbl (BRIDGE_INT_LE t B) in
              let ant = CONJ h_one (CONJ h0 hle) in
              let bnd = MP (ISPECL [t;B] CMQ_COND_WRAP_BOUND) ant in
              let lo_th = CONJUNCT1 bnd and hi_th = CONJUNCT2 bnd in
              match bridge_lf_num B with
              | Some bnum ->
                  let hi_v = Num.sub_num bnum cmr_one in
                  let tbl' = cmr_q_apply_bounds !tbl
                      [(a,0,cmr_zero,lo_th);(a,1,hi_v,hi_th)] in
                  tbl := tbl';
                  changed := true
              | None -> ()
            with Failure _ -> ()
          end) infos;
  (!rows, !tbl, !changed);;

let cmr_q_quiet_pass label target_form free_atoms pnum atoms_all
    rows_in extra_facts tbl_in forced_in max_attempts =
  let attempts = ref 0 in
  let rec loop rows tbl forced =
    if !attempts >= max_attempts then (rows, tbl, forced)
    else begin
      let tbl =
        try cmr_q_ineq_pass extra_facts tbl with Failure _ -> tbl in
      let tbl =
        try cmr_propagate rows tbl with Failure _ -> tbl in
      let (rows, tbl, _) =
        cmr_q_wrap_pass label rows extra_facts tbl in
      let bad = cmr_q_residual_bad target_form free_atoms rows pnum in
      let is_forced a = List.exists (fun (a',_,_) -> aconv a a') forced in
      let small a =
        match cmr_tbl_find tbl a with
        | Some(lv,_), Some(hv,_) -> Num.le_num (Num.sub_num hv lv) cmr_one
        | _ -> false in
      let bad_cands = List.filter (fun a ->
          not (is_forced a) && small a) bad in
      let other_cands = List.filter (fun a ->
          not (is_forced a) && small a &&
          not (List.exists (aconv a) bad)) atoms_all in
      let cands = bad_cands @ other_cands in
      let res = List.fold_left (fun acc a ->
          match acc with
          | Some _ -> acc
          | None ->
              (match cmr_q_force_endpoint_pass label rows extra_facts tbl a
                       attempts max_attempts with
               | Some(v,eqth) ->
                   let rows' = cmr_q_add_forced rows a v eqth in
                   let tbl' = cmr_update_tbl_eq tbl a v eqth in
                   Some(rows', tbl', forced @ [(a,v,eqth)])
               | None -> None)) None cands in
      match res with
      | Some(rows',tbl',forced') -> loop rows' tbl' forced'
      | None ->
          if !attempts >= max_attempts then (rows, tbl, forced)
          else begin
            let residual = cmr_q_residual_form target_form free_atoms rows in
            let goals = cmr_q_relation_goals tbl residual pnum in
            let rec try_rels = function
              | [] -> (rows, tbl, forced)
              | goal :: rest ->
                  if !attempts >= max_attempts then (rows, tbl, forced)
                  else begin
                    incr attempts;
                    match
                      (try Some(cmr_q_prove_all "cmr_q_relation"
                                  rows extra_facts tbl goal)
                       with Failure _ -> None) with
                    | Some eqth ->
                        let form = match bridge_lf_row_of_thm eqth with
                          | Some f when not (cmr_lf_zero f) -> f
                          | _ -> failwith "CMR_Q: cannot linearise relation" in
                        loop (rows @ [(eqth, form)]) tbl forced
                    | None -> try_rels rest
                  end in
            try_rels goals
          end
    end in
  loop rows_in tbl_in forced_in;;

let cmr_q_branch_force label target_form free_atoms pnum atoms_all
    rows_in extra_facts tbl_in forced_in max_attempts =
  let attempts = ref 0 in
  let idx_of a =
    let rec go i = function
      | [] -> 1000000
      | b :: rest -> if aconv a b then i else go (i + 1) rest in
    go 0 atoms_all in
  let rec loop rows tbl forced =
    if !attempts >= max_attempts then (rows, tbl, forced)
    else begin
      let is_forced a = List.exists (fun (a',_,_) -> aconv a a') forced in
      let width_in tb a =
        match cmr_tbl_find tb a with
        | Some(lv,_), Some(hv,_) -> Some(Num.sub_num hv lv)
        | _ -> None in
      let key_in tb a =
        match width_in tb a with
        | Some w -> (0, w, idx_of a)
        | None -> (1, cmr_zero, idx_of a) in
      let cmp_key (u1,w1,i1) (u2,w2,i2) =
        if u1 <> u2 then compare u1 u2
        else let c = Num.compare_num w1 w2 in
             if c <> 0 then c else compare i1 i2 in
      let forms_atoms f = List.map fst (fst f) in
      let score_atom a =
        let scores = List.filter_map (fun (_,f) ->
            let ats = forms_atoms f in
            if List.exists (aconv a) ats && List.exists is_forced ats then
              let unk = List.filter (fun x -> not (is_forced x)) ats in
              Some (List.length unk)
            else None) rows in
        let min_unk = List.fold_left min 1000000 scores in
        let w = match width_in tbl a with Some w -> w | None -> cmr_q_pow2 300 in
        (min_unk, w, idx_of a) in
      let bad = cmr_q_residual_bad target_form free_atoms rows pnum in
      let bad = List.filter (fun a -> not (is_forced a)) bad in
      if bad = [] then (rows, tbl, forced)
      else begin
        let bad_bins = List.sort (fun a b -> cmp_key (key_in tbl a) (key_in tbl b))
            (List.filter (fun a ->
                 match width_in tbl a with Some w -> Num.le_num w cmr_one | None -> false) bad) in
        let unit_atoms =
          List.fold_left (fun acc (_,(xs,_)) ->
              if List.exists is_forced (List.map fst xs) then
                List.fold_left (fun acc (a,k) ->
                    if Num.eq_num (Num.abs_num k) cmr_one && not (is_forced a) &&
                       (match width_in tbl a with Some _ -> true | None -> false)
                    then if List.exists (aconv a) acc then acc else acc @ [a]
                    else acc) acc xs
              else acc) [] rows in
        let unit_cands = List.sort (fun a b ->
            cmp_key (score_atom a) (score_atom b)) unit_atoms in
        let all_cands = List.sort (fun a b -> cmp_key (key_in tbl a) (key_in tbl b))
            (List.filter (fun a ->
                 match width_in tbl a with Some _ -> true | None -> false) bad) in
        let rec try_list = function
          | [] -> None
          | a :: rest ->
              if !attempts >= max_attempts then None
              else
                (match cmr_q_force_endpoint_pass label rows extra_facts tbl a
                         attempts max_attempts with
                 | Some(v,eqth) -> Some(a,v,eqth)
                 | None -> try_list rest) in
        let res =
          match try_list bad_bins with
          | Some _ as r -> r
          | None ->
              (match try_list unit_cands with
               | Some _ as r -> r
               | None -> try_list all_cands) in
        match res with
        | Some(a,v,eqth) ->
            let rows' = cmr_q_add_forced rows a v eqth in
            let tbl' = cmr_update_tbl_eq tbl a v eqth in
            loop rows' tbl' (forced @ [(a,v,eqth)])
        | None -> (rows, tbl, forced)
      end
    end in
  loop rows_in tbl_in forced_in;;

let cmr_q_lf_same f1 f2 =
  cmr_lf_zero (bridge_lf_add f1 (bridge_lf_neg f2));;

let cmr_q_folded_val_atom a =
  match cmr_q_dest_val_atom a with
  | Some w ->
      (match cmr_q_word_subword w with
       | Some(jw,_,_) ->
           (match cmr_q_word_binary "word_join" jw with
            | Some _ -> true
            | None -> false)
       | None -> false)
  | None -> false;;

let cmr_q_quotient_candidates pnum rows =
  let cands = ref [] in
  let add_form a sign form =
    if List.length !cands < 64 &&
       not (List.exists (fun (_,_,f') -> cmr_q_lf_same form f') !cands) then
      cands := !cands @ [(a, sign, form)] in
  let add a sign =
    let form = if sign > 0 then ([(a,cmr_one)], cmr_zero)
               else ([(a,Num.minus_num cmr_one)], cmr_zero) in
    add_form a sign form in
  let add_off a off =
    let form = if Num.eq_num off cmr_zero then ([(a,cmr_one)], cmr_zero)
               else ([(a,cmr_one)], off) in
    add_form a 1 form in
  List.iter (fun (_,(xs,c)) ->
      List.iter (fun (a,k) ->
          if Num.eq_num k pnum || Num.eq_num k (Num.minus_num pnum) then begin
            add a 1; add a (-1)
          end;
          if cmr_q_folded_val_atom a then begin
            add_off a (Num.minus_num cmr_one);
            add_off a cmr_zero;
            add_off a cmr_one
          end) xs;
      if List.length xs = 3 then begin
        let info = List.filter_map (fun (a,k) ->
            match cmr_q_dest_val_atom a with
            | Some w -> Some(a, k, bridge_word_width (type_of w))
            | None -> None) xs in
        List.iter (fun (h,kh,bits) ->
            let big = cmr_q_pow2 bits in
            if Num.eq_num (Num.abs_num kh) big then begin
              let rest = List.filter (fun (a,_) -> not (aconv a h)) xs in
              match rest with
              | [(l,kl); (x,kx)]
                  when Num.eq_num (Num.abs_num kl) cmr_one &&
                       Num.lt_num cmr_one (Num.abs_num kx) &&
                       not (Num.eq_num (Num.abs_num kx) big) ->
                  let preferred = if Num.lt_num kx cmr_zero then 1 else -1 in
                  add x preferred; add x (-preferred)
              | _ -> ()
            end) info
      end;
      if List.length xs = 4 &&
         Num.le_num (Num.abs_num c) cmr_one &&
         not (Num.eq_num c cmr_zero) then begin
        let val_info = List.filter_map (fun (a,k) ->
            match cmr_q_dest_val_atom a with
            | Some w -> Some(a, k, bridge_word_width (type_of w))
            | None -> None) xs in
        let max_bits = List.fold_left (fun m (_,_,b) -> max m b) 0 val_info in
        let big = cmr_q_pow2 max_bits in
        let has_big_carry = List.exists (fun (_,k) ->
            Num.eq_num (Num.abs_num k) big) xs in
        if has_big_carry && max_bits > 0 then
          let off = Num.minus_num c in
          List.iter (fun (a,k,_) ->
              if Num.eq_num (Num.abs_num k) cmr_one then begin
                add_off a cmr_zero;
                add_off a off
              end) val_info
      end;
      (* Generic structural quotient probe: any row containing a coefficient
         equal to the word base 2^bits of its word-valued atoms can expose a
         quotient-like word value with unit coefficient.  No atom name,
         modulus or routine literal is inspected; order is deterministic. *)
      let val_info_all = List.filter_map (fun (a,k) ->
          match cmr_q_dest_val_atom a with
          | Some w -> Some(a, k, bridge_word_width (type_of w))
          | None -> None) xs in
      if val_info_all <> [] then begin
        let max_bits_all = List.fold_left (fun m (_,_,b) -> max m b) 0 val_info_all in
        let big_all = cmr_q_pow2 max_bits_all in
        let has_big_all = List.exists (fun (_,k) ->
            Num.eq_num (Num.abs_num k) big_all) xs in
        if has_big_all && max_bits_all > 0 then
          List.iter (fun (a,k,_) ->
              if Num.eq_num (Num.abs_num k) cmr_one then
                add_off a cmr_zero) val_info_all
      end) rows;
  !cands;;

(* T11.147.2: integration wrapper around the shared witness filter core.
   Uses the certified bound table and the exact premise theorem set of the
   linear certificate search; refusal/failure yields no refutations and the
   existing deterministic search order. *)
let cmr_q_witness_build pnum d_form candidates rows extra_facts tbl
    atoms free_atoms sem_terms =
  if not !cmr_q_witness_enabled then (ws_empty_batch, []) else
  try
    let rows_forms = List.map snd rows in
    let premise_terms =
      List.map concl (cmr_q_all_cert_thms rows extra_facts tbl) in
    let bounds a =
      let (lo_opt, hi_opt) = cmr_tbl_find tbl a in
      let lo = match lo_opt with
        | Some (v,_) when Num.is_integer_num v -> Some v | _ -> None in
      let hi = match hi_opt with
        | Some (v,_) when Num.is_integer_num v -> Some v | _ -> None in
      (lo, hi) in
    cmr_q_witness_filter pnum d_form candidates ~rows:rows_forms
      ~atoms ~free_atoms ~bounds ~premise_terms ~sem_terms
  with Failure _ -> (ws_empty_batch, []);;
let cmr_q_try_quotient_error pnum pterm operand dividend w_num
    d_int_tm d_eq_int_th w_int_tm w_eq_int_th d_form w_form
    rows_in extra_facts tbl_in atoms_all free_atoms forced_in sem_terms w =
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let q_start = if cmr_dbg_enabled then Sys.time () else 0.0 in
  let q_failed_obligations = ref 0 in
  let q_failed_seconds = ref 0.0 in
  let q_candidate_attempts = ref 0 in
  let q_bound_reuse = ref 0 in
  let q_bound_fail_reuse = ref 0 in
let q_success_info = ref None in
  let extra_in0 = extra_facts in
  let prog_ref = ref (cmr_q_prog_of_context rows_in extra_in0 tbl_in forced_in) in
  let run_exchange_stage stage additions =
    if !cmr_q_exchange_enabled then begin
      let p = cmr_q_feedback_exchange ~pnum ~max_rounds:2 ~max_new:12
          ~prove_imps:cmr_prove_imps ~stage ~atoms:atoms_all
          !prog_ref additions in
      prog_ref := p;
      p
    end else begin
      prog_ref := cmr_q_prog_merge !prog_ref additions;
      !prog_ref
    end in
  let high_facts =
    try cmr_q_high_word_bound_facts "cmr_q_hw" pnum operand
        d_int_tm d_form rows_in extra_facts tbl_in
    with Failure _ -> [] in
  let extra_facts = extra_facts @ high_facts in
  let (rows_q, tbl_q, forced_q) =
    cmr_q_quiet_pass "cmr_q_quiet" target_form free_atoms pnum atoms_all
      rows_in extra_facts tbl_in forced_in 48 in
  let quiet_additions =
    cmr_q_prog_diff ~pnum ~base_rows:rows_in ~base_extra:extra_in0
      ~base_bounds:tbl_in ~base_forced:forced_in
      rows_q extra_facts tbl_q forced_q in
  let prog_q = run_exchange_stage "quiet_exact" quiet_additions in
  let rows = cmr_q_prog_rows prog_q in
  let tbl = cmr_q_prog_bounds prog_q in
  let forced = cmr_q_prog_forced prog_q in
  let extra_facts = cmr_q_prog_extra prog_q in
  let cmr_dbg_form_string (xs,c) =
    String.concat " + "
      (List.map (fun (a,k) -> Num.string_of_num k ^ "*" ^ string_of_term a) xs)
    ^ " + " ^ Num.string_of_num c in
  let candidates = cmr_q_quotient_candidates pnum rows in
  cmr_q_prog_log "quiet_after_exchange" prog_q;
  if cmr_dbg_enabled then begin
    cmr_dbg_msg (Printf.sprintf "QUOT_QUIET_DONE elapsed_s=%.3f rows=%d candidates=%d"
      (Sys.time () -. q_start) (List.length rows) (List.length candidates));
    List.iteri (fun i (_,f) ->
        cmr_dbg_msg (Printf.sprintf "QUIET_ROW[%d] %s" i (cmr_dbg_form_string f))) rows;
    let res = cmr_q_residual_form target_form free_atoms rows in
    cmr_dbg_msg ("QUIET_RESIDUAL " ^ cmr_dbg_form_string res);
    List.iteri (fun i (a, sign, f) ->
        cmr_dbg_msg (Printf.sprintf "QUOT_CAND[%d] atom=%s sign=%d form=%s"
          i (string_of_term a) sign (cmr_dbg_form_string f))) candidates
  end;
  let log_summary close_reason =
    if cmr_dbg_enabled then begin
      let elapsed = Sys.time () -. q_start in
      let success = match !q_success_info with
        | None -> ""
        | Some(idx, atom, strat, branches) ->
            Printf.sprintf
              " success_index=%d success_candidate=%s success_strategy=%s success_branches=%s"
              idx atom strat branches in
      cmr_dbg_msg (Printf.sprintf
        "QUOT_SUMMARY close=%s elapsed_s=%.3f candidates=%d candidate_attempts=%d failed_obligations=%d failed_obligation_cpu_s=%.3f bound_reuse=%d bound_fail_reuse=%d%s"
        close_reason elapsed (List.length candidates) !q_candidate_attempts
        !q_failed_obligations !q_failed_seconds !q_bound_reuse !q_bound_fail_reuse
        success)
    end in
  let p_int_tm = mk_comb(`int_of_num:num->int`, pterm) in
  let two_int_tm = bridge_int_lit (Num.num_of_int 2) in
  let two_p_int_tm = mk_binop bridge_int_mul_tm two_int_tm p_int_tm in
  let finish_branch tag extra_b rows_b tbl_b q_branch_form =
    let qb_int_tm = bridge_lf_term q_branch_form in
    let want_int_tm = mk_eq(d_int_tm,
        mk_binop bridge_int_add_tm
          (mk_binop bridge_int_mul_tm qb_int_tm p_int_tm)
          w_int_tm) in
    let want_int_th = cmr_q_prove_all ("cmr_q_final_" ^ tag)
        rows_b extra_b tbl_b want_int_tm in
    let w_lt_int =
      try cmr_q_prove_all ("cmr_q_wlt_" ^ tag) rows_b extra_b tbl_b
          (mk_binop `(<):int->int->bool` w_int_tm p_int_tm)
      with Failure _ ->
        let pminus = mk_binop `(-):int->int->int` p_int_tm
            (bridge_int_lit cmr_one) in
        let le_th = cmr_q_prove_all ("cmr_q_wle_" ^ tag) rows_b extra_b tbl_b
            (BRIDGE_INT_LE w_int_tm pminus) in
        MP (ISPECL [w_int_tm; p_int_tm] CMQ_INT_LE_PRED_LT) le_th in
    let x_nonneg = prove(
        BRIDGE_INT_LE (bridge_int_lit cmr_zero)
          (mk_comb(`int_of_num:num->int`, dividend)),
        REWRITE_TAC[INT_OF_NUM_LE; LE_0]) in
    let x_nonneg = REWRITE_RULE [d_eq_int_th] x_nonneg in
    let pos_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                       CONV_TAC NUM_LT_CONV) in
    let p_pos_int_th =
      EQ_MP (SYM (ISPECL [`0:num`; pterm] INT_OF_NUM_LT)) pos_th in
    let q_nonneg_th =
      let ant = CONJ x_nonneg (CONJ p_pos_int_th (CONJ w_lt_int want_int_th)) in
      MP (SPECL [d_int_tm; qb_int_tm; p_int_tm; w_int_tm]
            CMQ_INT_QUOTIENT_NONNEG) ant in
    let q_num_tm = mk_comb(`num_of_int:int->num`, qb_int_tm) in
    let q_rep_th = MP (ISPEC qb_int_tm INT_OF_NUM_OF_INT) q_nonneg_th in
    let w_int_neg = mk_comb(`int_of_num:num->int`, w_num) in
    let eq_int = TRANS d_eq_int_th
        (REWRITE_RULE [SYM w_eq_int_th] want_int_th) in
    let qv = mk_var("cmr_qnum", `:int`) in
    let q_lam = mk_abs(qv,
        mk_binop bridge_int_add_tm
          (mk_binop bridge_int_mul_tm qv p_int_tm) w_int_neg) in
    let q_sub_th = CONV_RULE
        ((LAND_CONV BETA_CONV) THENC (RAND_CONV BETA_CONV))
        (AP_TERM q_lam q_rep_th) in
    let eq_int_q = TRANS eq_int (SYM q_sub_th) in
    let prod_num_tm = mk_binop `(*):num->num->num` q_num_tm pterm in
    let h_mul = ISPECL [q_num_tm; pterm] INT_OF_NUM_MUL in
    let h_add = ISPECL [prod_num_tm; w_num] INT_OF_NUM_ADD in
    let eq_int2 = CONV_RULE (RAND_CONV (REWRITE_CONV [h_mul; h_add])) eq_int_q in
    let rhs_num_tm = mk_binop `(+):num->num->num` prod_num_tm w_num in
    let want_num_eq_th =
      EQ_MP (ISPECL [dividend; rhs_num_tm] INT_OF_NUM_EQ) eq_int2 in
    let w_lt_num =
      let lt' = REWRITE_RULE [GSYM w_eq_int_th] w_lt_int in
      EQ_MP (ISPECL [w_num; pterm] CMR_LT_LT) lt' in
    let pos_num_th = prove(mk_binop `(<):num->num->bool` `0` pterm,
                           CONV_TAC NUM_LT_CONV) in
    let base_th = ISPECL [pterm; dividend; q_num_tm; w_num] CMR_MOD_UNIQ in
    MP (MP (MP base_th pos_num_th) want_num_eq_th) w_lt_num in
  (* The quiet pass may already reduce the target to an exact nonnegative
     multiple of the modulus.  Close that case directly instead of
     discarding the forced rows and searching quotient-error branches. *)
  let exact_opt =
    try
      let residual = cmr_q_residual_form target_form free_atoms rows in
      let q_form = cmr_quotient pnum residual in
      let th = finish_branch "exact" extra_facts rows tbl q_form in
      cmr_q_dbg_exact_close (cmr_dbg_form_string residual);
      Some th
    with Failure s ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg (Printf.sprintf
           "QUOT_EXACT_SKIP reason=%s quiet_residual=no" s);
       None) in
  match exact_opt with
  | Some th ->
      log_summary "EXACT_MULTIPLE_CLOSE";
      (Some th, !prog_ref)
  | None ->
  let witness_batch, witness_refuted =
    if !cmr_q_witness_enabled then
      cmr_q_witness_build pnum d_form candidates rows extra_facts tbl
        atoms_all free_atoms sem_terms
    else (ws_empty_batch, []) in
  (let sig_now = cmr_q_prog_context_signature rows extra_facts tbl in
   let (pr,pe,pb,pf,pc,pk,pm,pd) = !prog_ref in
   prog_ref := (pr,pe,pb,pf,pc,pk,
                pm @ [(witness_batch, witness_refuted, sig_now)], pd));
  let witness_refuted_pair idx strat =
    List.exists (fun (i,s,_,_) -> i = idx && s = strat) witness_refuted in
  (if cmr_dbg_enabled then begin
     let nref = List.length witness_refuted in
     cmr_dbg_msg (Printf.sprintf
       "WITNESS enabled=%s samples_valid=%d concrete=%d integer=%d rational=%d rejected_bad=%d rejected_partial=%d rejected_verify=%d rejected_semantic=%d candidates=%d pairs=%d refuted_pairs=%d"
       (cmr_q_witness_name ())
       (List.length (ws_batch_valid witness_batch))
       (ws_batch_concrete witness_batch) (ws_batch_integer witness_batch)
       (ws_batch_rational witness_batch)
       (ws_batch_rejected_bad witness_batch)
       (ws_batch_rejected_partial witness_batch)
       (ws_batch_rejected_verify witness_batch)
       (ws_batch_rejected_semantic witness_batch) (List.length candidates)
       ((List.length candidates) * (List.length cmr_q_strategy_names)) nref);
     List.iter (fun (idx,strat,cls,rval) ->
         cmr_dbg_msg (Printf.sprintf
           "WITNESS_REFUTE idx=%d strategy=%s class=%s residual=%s"
           idx strat (cmr_q_witness_class_name cls) (Num.string_of_num rval)))
       witness_refuted
   end);
  let current_candidate = ref "" in
  let current_strategy = ref "" in
  let branch_trace = ref [] in
  let branch_for tag extra_extra assumes q_branch_form =
    let rec close_rec extra_assumes rows_cur tbl_cur forced_cur depth =
      let extra_b0 = extra_facts @ extra_extra @
          List.map (fun tm -> ASSUME tm) (assumes @ extra_assumes) in
      let cond_terms = assumes @ extra_assumes in
      let no_branch_ctx =
        if extra_assumes = [] && assumes = [] && extra_extra = [] then true
        else false in
      (if cmr_dbg_enabled then begin
         incr cmr_q_attr_branch_contexts;
         let sig_ =
           String.concat "|" (List.map string_of_term (assumes @ extra_assumes))
           ^ "#" ^ string_of_int (List.length rows_cur)
           ^ "#" ^ string_of_int (List.length forced_cur) in
         if List.mem sig_ !cmr_q_attr_seen_ctx then
           incr cmr_q_attr_repeated_contexts
         else
           cmr_q_attr_seen_ctx := sig_ :: !cmr_q_attr_seen_ctx
       end);
      let apply_progress rows_c extra_b tbl_c forced_c =
        let raw_additions =
          cmr_q_prog_diff ~pnum ~base_rows:rows ~base_extra:extra_facts
            ~base_bounds:tbl ~base_forced:forced
            rows_c extra_b tbl_c forced_c in
        if !cmr_q_exchange_enabled then begin
          let merged_before = !prog_ref in
          let p_local =
            cmr_q_feedback_exchange ~pnum ~max_rounds:2 ~max_new:8
              ~prove_imps:cmr_prove_imps ~stage:("branch_" ^ tag)
              ~atoms:atoms_all merged_before raw_additions in
          let new_prog = cmr_q_prog_filter_new merged_before p_local in
          let cond_prog = cmr_q_prog_conditionize cond_terms new_prog in
          prog_ref :=
            cmr_q_feedback_exchange ~pnum ~max_rounds:1 ~max_new:4
              ~prove_imps:cmr_prove_imps ~stage:("branch_" ^ tag ^ "_retain")
              ~atoms:atoms_all merged_before cond_prog;
          let ctx_thms =
            extra_b @ List.map fst rows_c @ cmr_q_bnd_thms tbl_c @
            List.map (fun (_,_,th) -> th) forced_c in
          let (r2,e2,b2,f2,_,_,_,_,_) =
            cmr_q_prog_apply_to_context ~pnum ~ctx_thms p_local
              rows_c extra_b tbl_c forced_c in
          (r2, e2, b2, f2)
        end else begin
          prog_ref := cmr_q_prog_merge !prog_ref
              (cmr_q_prog_conditionize cond_terms raw_additions);
          (rows_c, extra_b, tbl_c, forced_c)
        end in
      let finish_or_contra_at extra_b rows_c tbl_c forced_c =
        cmr_q_timed_acc cmr_q_attr_closure_s (fun () ->
          try Some(finish_branch tag extra_b rows_c tbl_c q_branch_form,
                   "FINISH_BRANCH")
          with Failure _ ->
            (try
               let fth = cmr_q_prove_all ("cmr_q_contra_" ^ tag)
                   rows_c extra_b tbl_c `F` in
               Some(CONTR w fth, "BRANCH_CONTRADICTION")
             with Failure _ -> None)) in
      let finish_and_or_split extra_b rows_c tbl_c forced_c close_opt =
        match close_opt with
        | Some(th, reason) ->
            (if cmr_dbg_enabled then begin
               branch_trace := !branch_trace @ [(tag, reason)];
               cmr_dbg_msg (Printf.sprintf
                 "BRANCH_CLOSE atom=%s strategy=%s branch=%s reason=%s"
                 !current_candidate !current_strategy tag reason)
             end);
            th
        | None ->
            if depth <= 0 then
              failwith ("CMR_Q: branch " ^ tag ^ " unavailable")
            else begin
              let bad = cmr_q_residual_bad target_form free_atoms rows_c pnum in
              let is_forced a = List.exists (fun (a',_,_) -> aconv a a') forced_c in
              let is_assumed a = List.exists (fun tm ->
                  is_eq tm && aconv (lhand tm) a) extra_assumes in
              let cands = List.filter (fun a ->
                  not (is_forced a) && not (is_assumed a)) bad in
              let small_cands = List.filter (fun a ->
                  match cmr_tbl_find tbl_c a with
                  | Some(lv,_), Some(hv,_) ->
                      Num.eq_num lv cmr_zero && Num.eq_num hv cmr_one
                  | _ -> false) cands in
              match small_cands with
              | [] -> failwith ("CMR_Q: branch " ^ tag ^ " unavailable")
              | a :: _ ->
                  let (lo, hi) = cmr_tbl_find tbl_c a in
                  (match lo, hi with
                   | Some(lv, lth), Some(hv, hth) ->
                       let ant = CONJ lth hth in
                       let disj = MP (SPEC a CMQ_INT_BINARY_CASES) ant in
                       let (t0, t1) = dest_disj (concl disj) in
                       ignore (lv, hv);
                       let th0 = close_rec (extra_assumes @ [t0])
                           rows_c tbl_c forced_c (depth - 1) in
                       let th1 = close_rec (extra_assumes @ [t1])
                           rows_c tbl_c forced_c (depth - 1) in
                       DISJ_CASES disj th0 th1
                   | _ -> failwith ("CMR_Q: branch " ^ tag ^ " unavailable"))
            end in
      if no_branch_ctx then begin
        let (rows_c, extra_b, tbl_c, forced_c) =
          apply_progress rows_cur extra_b0 tbl_cur forced_cur in
        finish_and_or_split extra_b rows_c tbl_c forced_c
          (finish_or_contra_at extra_b rows_c tbl_c forced_c)
      end else if not !cmr_q_goal_enabled then begin
        let (rows_f, tbl_f, forced_f) =
          cmr_q_timed_acc cmr_q_attr_branch_force_s (fun () ->
            cmr_q_branch_force ("cmr_q_" ^ tag) target_form free_atoms pnum
              atoms_all rows_cur extra_b0 tbl_cur forced_cur 80) in
        let (rows_c, extra_b, tbl_c, forced_c) =
          apply_progress rows_f extra_b0 tbl_f forced_f in
        finish_and_or_split extra_b rows_c tbl_c forced_c
          (finish_or_contra_at extra_b rows_c tbl_c forced_c)
      end else begin
        (* T11.149.2: goal-directed branch construction.  Attempt closure on
           the entered branch context before any forcing; target only the
           residual-bad atoms needed for residual cancellation; bounded by
           deterministic forcing and closure caps; on non-closure restore the
           pre-goal progress snapshot and run the unchanged legacy route. *)
        let prog_snapshot = !prog_ref in
        let (rows_g0, extra_g0, tbl_g0, forced_g0) =
          apply_progress rows_cur extra_b0 tbl_cur forced_cur in
        let target_atoms (r,_,_,f) =
          let bad = cmr_q_residual_bad target_form free_atoms r pnum in
          List.filter (fun a ->
              not (List.exists (fun (a',_,_) -> aconv a a') f)) bad in
        let order_bad (_,_,b,_) bad =
          cmr_q_goal_order_bad atoms_all b bad in
        let endpoint_values (_,_,b,_) a =
          cmr_q_goal_endpoint_values b a in
        let prove_eq (r,e,b,_) a v =
          (if cmr_dbg_enabled then incr cmr_q_attr_endpoint_queries);
          cmr_q_timed_acc cmr_q_attr_endpoint_query_s (fun () ->
            try Some(cmr_q_prove_all ("cmr_q_" ^ tag) r e b
                       (mk_eq(a, bridge_int_lit v)))
            with Failure _ -> None) in
        let add_forced (r,e,b,f) a v eqth =
          apply_progress (cmr_q_goal_add_forced r a v eqth) e
            (cmr_q_goal_tbl_set_eq b a v eqth) (f @ [(a,v,eqth)]) in
        let try_close (r,e,b,f) =
          finish_or_contra_at e r b f in
        let t_drive = if cmr_dbg_enabled then Sys.time () else 0.0 in
        let clo_before = !cmr_q_attr_closure_s in
        let (status, st, clo_att, queries, close_opt) =
          cmr_q_goal_branch_drive
            ~target_atoms ~order_bad ~endpoint_values ~prove_eq
            ~add_forced ~try_close
            (rows_g0, extra_g0, tbl_g0, forced_g0) in
        (if cmr_dbg_enabled then begin
           let elapsed = Sys.time () -. t_drive in
           let clo_in = !cmr_q_attr_closure_s -. clo_before in
           cmr_q_attr_goal_drive_s := !cmr_q_attr_goal_drive_s +. elapsed;
           cmr_q_attr_branch_force_s :=
             !cmr_q_attr_branch_force_s +. max 0.0 (elapsed -. clo_in);
           incr cmr_q_attr_goal_calls;
           (match status with
            | "CLOSED_INITIAL" -> incr cmr_q_attr_goal_initial
            | "CLOSED_DERIVED" -> incr cmr_q_attr_goal_derived
            | _ -> incr cmr_q_attr_goal_fallback);
           cmr_dbg_msg (Printf.sprintf
             "GOAL_BRANCH tag=%s mode=%s status=%s closures=%d queries=%d elapsed_s=%.3f"
             tag (cmr_q_goal_name ()) status clo_att queries elapsed)
         end);
        let (rows_c, extra_b, tbl_c, forced_c) = st in
        match status, close_opt with
        | ("CLOSED_INITIAL" | "CLOSED_DERIVED"), Some res ->
            finish_and_or_split extra_b rows_c tbl_c forced_c (Some res)
        | _ ->
            prog_ref := prog_snapshot;
            let (rows_f, tbl_f, forced_f) =
              cmr_q_timed_acc cmr_q_attr_branch_force_s (fun () ->
                cmr_q_branch_force ("cmr_q_" ^ tag) target_form free_atoms pnum
                  atoms_all rows_cur extra_b0 tbl_cur forced_cur 80) in
            let (rows_c, extra_b, tbl_c, forced_c) =
              apply_progress rows_f extra_b0 tbl_f forced_f in
            finish_and_or_split extra_b rows_c tbl_c forced_c
              (finish_or_contra_at extra_b rows_c tbl_c forced_c)
      end in
    close_rec [] rows tbl forced 4 in
  let candidates_len = List.length candidates in
  (* Per-candidate bound caches are hoisted out of the candidate visit so
     they survive across envelope passes for the same candidate/context.
     This preserves the T11.147 bound reuse when the outer order changes. *)
  let cand_caches = cmr_q_make_cand_caches candidates_len in
  let cand_seen = Array.make candidates_len false in
  let cand_dead = Array.make candidates_len false in
  let cand_strategies idx (q_atom, _, q_form) =
    let cand_name = string_of_term q_atom in
    if not cand_seen.(idx) then begin
      cand_seen.(idx) <- true;
      if cmr_dbg_enabled then begin
        incr q_candidate_attempts;
        cmr_dbg_msg (Printf.sprintf "TRY_CAND idx=%d atom=%s form=%s"
          idx cand_name (cmr_dbg_form_string q_form))
      end
    end;
    current_candidate := cand_name;
    let bound_cache = cmr_q_cand_cache cand_caches idx in
    let prove_bound side label goal =
      match cmr_q_bound_memo_prove bound_cache goal (fun () ->
          cmr_q_prove_all label rows extra_facts tbl goal) with
      | ((Some th, _), reused) ->
          (if reused && cmr_dbg_enabled then begin
             incr q_bound_reuse;
             cmr_dbg_msg (Printf.sprintf
               "QUOT_BOUND_REUSE atom=%s strategy=%s side=%s result=proved"
               cand_name !current_strategy side)
           end);
          th
      | ((None, s), reused) ->
          (if reused && cmr_dbg_enabled then begin
             incr q_bound_fail_reuse;
             cmr_dbg_msg (Printf.sprintf
               "QUOT_BOUND_REUSE atom=%s strategy=%s side=%s result=failed reason=%s"
               cand_name !current_strategy side s)
           end);
          raise (Failure s) in
    let attempt name f =
      if cmr_dbg_enabled then begin
        current_strategy := name;
        branch_trace := [];
        cmr_q_attr_reset ()
      end;
      let t0 = if cmr_dbg_enabled then Sys.time () else 0.0 in
      try
        let th = f () in
        (if cmr_dbg_enabled then begin
           let elapsed_s = Sys.time () -. t0 in
           let dedup xs =
             List.fold_left (fun acc x ->
                 if List.mem x acc then acc else acc @ [x]) [] xs in
           let branches =
             if !branch_trace = [] then "none"
             else String.concat ","
                 (dedup (List.map fst !branch_trace)) in
           let branch_reasons =
             if !branch_trace = [] then "NONE"
             else String.concat ","
                 (dedup (List.map snd !branch_trace)) in
           let last_branch =
             match List.rev !branch_trace with
             | (b, _) :: _ -> b
             | [] -> "none" in
           q_success_info := Some(idx, cand_name, name, branches);
           cmr_q_dbg_quot_success idx cand_name name last_branch
             branches branch_reasons elapsed_s;
           cmr_q_dbg_attrib name elapsed_s
         end);
        (Some th, !prog_ref)
      with Failure s ->
        (if cmr_dbg_enabled then begin
           let elapsed_s = Sys.time () -. t0 in
           incr q_failed_obligations;
           q_failed_seconds := !q_failed_seconds +. elapsed_s;
           cmr_dbg_msg (Printf.sprintf
             "OBLIGATION_FAIL atom=%s strategy=%s elapsed_s=%.3f reason=%s"
             cand_name name elapsed_s s)
         end);
        (None, !prog_ref) in
    let r_form = bridge_lf_add d_form
        (bridge_lf_neg (bridge_lf_scale pnum q_form)) in
    let r_int_tm = bridge_lf_term r_form in
    let q_neg_form = bridge_lf_add q_form ([], Num.minus_num cmr_one) in
    let q_pos_form = bridge_lf_add q_form ([], cmr_one) in
    let try_add () =
      let r_ge = prove_bound "lower" "cmr_q_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit (Num.minus_num pnum)) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm (bridge_int_lit pnum)) in
      let disj0 = SPEC r_int_tm CMQ_INT_LT_LE_CASES in
      let (neg_tm, pos_tm) = dest_disj (concl disj0) in
      let imp_neg = branch_for "neg" [r_ge; r_lt] [neg_tm] q_neg_form in
      let imp_pos = branch_for "pos" [r_ge; r_lt] [pos_tm] q_form in
      DISJ_CASES disj0 imp_neg imp_pos in
    let try_none () =
      let r_ge = prove_bound "lower" "cmr_q_none_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit cmr_zero) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_none_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm (bridge_int_lit pnum)) in
      branch_for "none" [r_ge; r_lt] [] q_form in
    let try_sub () =
      let r_ge = prove_bound "lower" "cmr_q_sub_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit cmr_zero) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_sub_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm two_p_int_tm) in
      let disj = SPECL [r_int_tm; p_int_tm] CMQ_INT_LT_OR_LE in
      let (lt_tm, ge_tm) = dest_disj (concl disj) in
      let imp_lt = branch_for "sub_lt" [r_ge; r_lt] [lt_tm] q_form in
      let imp_ge = branch_for "sub_ge" [r_ge; r_lt] [ge_tm] q_pos_form in
      DISJ_CASES disj imp_lt imp_ge in
    let try_either () =
      let r_ge = prove_bound "lower" "cmr_q_either_r_ge"
          (BRIDGE_INT_LE (bridge_int_lit (Num.minus_num pnum)) r_int_tm) in
      let r_lt = prove_bound "upper" "cmr_q_either_r_lt"
          (mk_binop `(<):int->int->bool` r_int_tm two_p_int_tm) in
      let disj0 = SPEC r_int_tm CMQ_INT_LT_LE_CASES in
      let (neg_tm, pos_tm) = dest_disj (concl disj0) in
      let imp_neg = branch_for "either_neg" [r_ge; r_lt]
          [neg_tm] q_neg_form in
      let imp_pos =
        let disj2 = SPECL [r_int_tm; p_int_tm] CMQ_INT_LT_OR_LE in
        let (lt_tm, ge_tm) = dest_disj (concl disj2) in
        let imp_lt = branch_for "either_pos_lt" [r_ge; r_lt]
            [pos_tm; lt_tm] q_form in
        let imp_ge = branch_for "either_pos_ge" [r_ge; r_lt]
            [pos_tm; ge_tm] q_pos_form in
        DISJ_CASES disj2 imp_lt imp_ge in
      DISJ_CASES disj0 imp_neg imp_pos in
    (cand_name, attempt, try_add, try_none, try_sub, try_either) in
  let rec try_cands_legacy idx = function
    | [] ->
        (if cmr_dbg_enabled then
           cmr_dbg_msg (Printf.sprintf "QUOT_CANDIDATES_EXHAUSTED candidates=%d" idx));
        None
    | ((q_atom, _, q_form) as cand) :: rest ->
        if cand_dead.(idx) then try_cands_legacy (idx + 1) rest else
        (try
           let (cand_name, attempt, try_add, try_none, try_sub, try_either) =
             cand_strategies idx cand in
           let res =
             match fst (attempt "add" (fun () -> try_add ())) with
             | Some _ as r -> r
             | None ->
                 (match fst (attempt "none" (fun () -> try_none ())) with
                  | Some _ as r -> r
                  | None ->
                      (match fst (attempt "sub" (fun () -> try_sub ())) with
                       | Some _ as r -> r
                       | None ->
                           fst (attempt "either" (fun () -> try_either ())))) in
           (match res with
            | Some th -> Some th
            | None ->
                (if cmr_dbg_enabled then
                   cmr_dbg_msg (Printf.sprintf
                     "QUOT_CAND_FAIL idx=%d atom=%s failed_obligations_total=%d"
                     idx cand_name !q_failed_obligations));
                try_cands_legacy (idx + 1) rest)
         with Failure s ->
           (if cmr_dbg_enabled then
              cmr_dbg_msg (Printf.sprintf
                "OBLIGATION_FAIL atom=%s strategy=outer reason=%s"
                (string_of_term q_atom) s));
           cand_dead.(idx) <- true;
           try_cands_legacy (idx + 1) rest) in
  let run_strategy idx ((q_atom, _, _) as cand) strat =
    if cand_dead.(idx) then None else
    try
      let (cand_name, attempt, try_add, try_none, try_sub, try_either) =
        cand_strategies idx cand in
      let res = match strat with
        | "none" -> fst (attempt "none" (fun () -> try_none ()))
        | "add" -> fst (attempt "add" (fun () -> try_add ()))
        | "sub" -> fst (attempt "sub" (fun () -> try_sub ()))
        | "either" -> fst (attempt "either" (fun () -> try_either ()))
        | _ -> failwith ("cmr_q: unknown strategy " ^ strat) in
      (match res with
       | Some th -> Some th
       | None ->
           (if cmr_dbg_enabled && strat = "either" then
              cmr_dbg_msg (Printf.sprintf
                "QUOT_CAND_FAIL idx=%d atom=%s failed_obligations_total=%d"
                idx cand_name !q_failed_obligations));
           None)
    with Failure s ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg (Printf.sprintf
           "OBLIGATION_FAIL atom=%s strategy=outer reason=%s"
           (string_of_term q_atom) s));
      cand_dead.(idx) <- true;
      None in
  let run_new_order () =
    let rec passes = function
      | [] ->
          (if cmr_dbg_enabled then
             cmr_dbg_msg (Printf.sprintf "QUOT_CANDIDATES_EXHAUSTED candidates=%d"
                            candidates_len));
          None
      | strat :: rest ->
          let rec scan idx = function
            | [] -> passes rest
            | cand :: tail ->
                (match run_strategy idx cand strat with
                 | Some th -> Some th
                 | None -> scan (idx + 1) tail)
          in
          scan 0 candidates
    in
    passes cmr_q_envelope_pass_order in
  let result =
    if not !cmr_q_witness_enabled then
      (if !cmr_q_order_legacy then try_cands_legacy 0 candidates
       else run_new_order ())
    else begin
      let base_plan =
        if !cmr_q_order_legacy then cmr_q_legacy_plan candidates_len
        else cmr_q_envelope_plan candidates_len in
      let refuted_pairs = List.filter (fun (idx,strat) ->
          witness_refuted_pair idx strat) base_plan in
      let surviving = List.filter (fun (idx,strat) ->
          not (witness_refuted_pair idx strat)) base_plan in
      let witness_cand_arr = Array.of_list candidates in
      let deferred_attempted = ref 0 in
      let rec scan_plan plan =
        match plan with
        | [] -> None
        | (idx,strat) :: rest ->
            if idx < 0 || idx >= candidates_len || cand_dead.(idx)
            then scan_plan rest
            else
              (match run_strategy idx witness_cand_arr.(idx) strat with
               | Some th -> Some th
               | None ->
                   if witness_refuted_pair idx strat then
                     incr deferred_attempted;
                   scan_plan rest) in
      let res =
        match scan_plan surviving with
        | Some _ as r -> r
        | None -> scan_plan refuted_pairs in
      (if cmr_dbg_enabled then
         cmr_dbg_msg (Printf.sprintf
           "WITNESS_RESULT close=%s deferred_total=%d deferred_attempted=%d"
           (match res with Some _ -> "closed" | None -> "exhausted")
           (List.length refuted_pairs) !deferred_attempted));
      res
    end in
  (if cmr_dbg_enabled then
     (match result with
      | Some _ -> log_summary "QUOTIENT_STRATEGY_CLOSE"
      | None -> log_summary "CANDIDATES_EXHAUSTED"));
  cmr_q_prog_log "strategy_end" !prog_ref;
  (if cmr_dbg_enabled then begin
     let (nr,ne,nb,nf,nc,nk,nm,nd) = !prog_ref in
     ignore nd;
     cmr_dbg_msg (Printf.sprintf
       "PROGRESS_SUMMARY close=%s retain=%s exchange=%s rows=%d extra=%d bounds=%d bound_sides=%d forced=%d congr=%d conds=%d cms=%d"
       (match result with Some _ -> "closed" | None -> "exhausted")
       (cmr_q_retention_name ()) (cmr_q_exchange_name ())
       (List.length nr) (List.length ne) (List.length nb)
       (cmr_q_prog_count_sides nb) (List.length nf) (List.length nc)
       (List.length nk) (List.length nm))
   end);
  (result, !prog_ref);;
let cmr_close_branch_tac operand bounds : tactic = fun (asl,w) ->
  let (dividend, pterm, pnum, w_num) = cmr_parse_close_goal w in
  let (w_int_tm, w_eq_int_th) = cmr_expand_bignum_int w_num in
  let w_form = match bridge_lf_of_term w_int_tm with
    | Some f -> f
    | None -> failwith "CMR_REAL: cannot linearise written bignum" in
  let (d_int_tm, d_eq_int_th) = cmr_expand_num_int dividend in
  let d_form = match bridge_lf_of_term d_int_tm with
    | Some f -> f
    | None -> failwith "CMR_REAL: cannot linearise dividend" in
  let rows0 = cmr_initial_rows asl in
  let cmr_dbg_form_string (xs,c) =
    String.concat " + "
      (List.map (fun (a,k) -> Num.string_of_num k ^ "*" ^ string_of_term a) xs)
    ^ " + " ^ Num.string_of_num c in
  if cmr_dbg_enabled then begin
    cmr_dbg_msg ("GOAL " ^ string_of_term w);
    List.iteri (fun i (_,th) ->
        cmr_dbg_msg (Printf.sprintf "ASL[%d] %s" i (string_of_term (concl th)))) asl;
    List.iteri (fun i (_,f) ->
        cmr_dbg_msg (Printf.sprintf "ROW0[%d] %s" i (cmr_dbg_form_string f))) rows0
  end;
  let extra_base = List.filter_map (fun (_,th) -> cmr_arith_fact_of_th th) asl in
  let prod_facts = cmr_q_derive_product_bounds (List.map snd asl) in
  let atoms_pre = setify (cmr_collect_atoms rows0 @ cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let (word_rows_th, word_bounds) =
    cmr_q_linearise_word_ops atoms_pre (List.map snd asl) in
  let word_row_pairs = List.filter_map (fun th ->
      match bridge_lf_row_of_thm th with
      | Some f when not (cmr_lf_zero f) -> Some(th,f)
      | _ -> None) word_rows_th in
  let rows_pre = rows0 @ word_row_pairs in
  let and_atoms = setify (cmr_collect_atoms rows_pre @
                          cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let (word_and_rows_th, word_and_facts) =
    cmr_q_word_and_linearise and_atoms in
  let word_and_row_pairs = List.filter_map (fun th ->
      match bridge_lf_row_of_thm th with
      | Some f when not (cmr_lf_zero f) -> Some(th,f)
      | _ -> None) word_and_rows_th in
  let rows = rows_pre @ word_and_row_pairs in
  let extra_facts = extra_base @ prod_facts @ word_and_facts in
  let extra_atoms = setify (List.concat (List.map (fun th ->
      cmr_lf_atom_terms (concl th)) extra_facts)) in
  let atoms = setify (cmr_collect_atoms rows @ cmr_lf_atoms w_form @
                      cmr_lf_atoms d_form @
                      List.map (fun (a,_,_,_) -> a) word_bounds @
                      extra_atoms) in
  let rows_pre_feedback = rows in
  let (rows, extra_facts) =
    cmr_q_feedback_pass 3 12 atoms rows extra_facts in
  let extra_atoms = setify (List.concat (List.map (fun th ->
      cmr_lf_atom_terms (concl th)) extra_facts)) in
  let atoms = setify (cmr_collect_atoms rows @ cmr_lf_atoms w_form @
                      cmr_lf_atoms d_form @
                      List.map (fun (a,_,_,_) -> a) word_bounds @
                      extra_atoms) in
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let tbl0 = cmr_initial_tbl atoms in
  let tbl0 = List.fold_left (fun tb (atom, bth) ->
      let (lo,_) = cmr_tbl_find tb atom in
      let hi_v = Num.sub_num (cmr_pow2 64) cmr_two in
      cmr_tbl_set tb atom (lo, Some(hi_v, bth))) tbl0 bounds in
  let tbl0 = cmr_q_apply_bounds tbl0 word_bounds in
  let tbl0 = match cmr_find_guard_bound asl operand pnum with
    | Some(atom, bth) ->
        let (lo,_) = cmr_tbl_find tbl0 atom in
        cmr_tbl_set tbl0 atom (lo, Some(Num.sub_num pnum cmr_one, bth))
    | None -> failwith "BRIDGE_CMUL_TAC: guard bound `a < p` not found in int context" in
  let tbl0 = List.fold_left (fun tb (th, (xs,c)) ->
      if List.exists (fun (th',_) -> aconv (concl th') (concl th))
           rows_pre_feedback then tb
      else
        match xs with
        | [(a,k)] when Num.eq_num (Num.abs_num k) cmr_one ->
            let v = Num.div_num (Num.minus_num c) k in
            if Num.is_integer_num v then
              (try
                 let goal = mk_eq(a, bridge_int_lit v) in
                 let imp = cmr_prove_imps "cmr_q_feedback_tbl" [th] goal in
                 let eqth = MP imp th in
                 let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
                 let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
                 let lo_th = MP (cmr_prove_imps "cmr_q_feedback_lo"
                     [eqth] lo_goal) eqth in
                 let hi_th = MP (cmr_prove_imps "cmr_q_feedback_hi"
                     [eqth] hi_goal) eqth in
                 cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th))
               with _ -> tb)
            else tb
        | _ -> tb) tbl0 rows in
  (* T11.147.3: dependency-driven bounded fixed-point exchange across certified
     fact domains, seeded with the decoded rows/extra facts and the certified
     bound table.  Only newly derived facts re-activate dependent rules. *)
  let prog_state =
    ref (cmr_q_prog_of_context rows extra_facts tbl0 []) in
  let run_exchange_state stage additions =
    if !cmr_q_exchange_enabled then begin
      let p = cmr_q_feedback_exchange ~pnum ~max_rounds:2 ~max_new:12
          ~prove_imps:cmr_prove_imps ~stage ~atoms:atoms
          !prog_state additions in
      prog_state := p;
      p
    end else begin
      prog_state := cmr_q_prog_merge !prog_state additions;
      !prog_state
    end in
  let init_additions = cmr_q_prog_of_context rows extra_facts [] [] in
  let init_prog =
    if !cmr_q_exchange_enabled then begin
      let base_bounds_prog =
        cmr_q_prog_make [] [] tbl0 [] [] [] [] [] in
      let p = cmr_q_feedback_exchange ~pnum ~max_rounds:2 ~max_new:12
          ~prove_imps:cmr_prove_imps ~stage:"initial" ~atoms:atoms
          base_bounds_prog init_additions in
      prog_state := p;
      p
    end else begin
      prog_state := cmr_q_prog_merge !prog_state init_additions;
      !prog_state
    end in
  cmr_q_prog_log "initial" init_prog;
  let rows = cmr_q_prog_rows init_prog in
  let extra_facts = cmr_q_prog_extra init_prog in
  let tbl0 = cmr_q_prog_bounds init_prog in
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
      let prop_additions =
        cmr_q_prog_diff ~pnum
          ~base_rows:(cmr_q_prog_rows !prog_state)
          ~base_extra:(cmr_q_prog_extra !prog_state)
          ~base_bounds:(cmr_q_prog_bounds !prog_state)
          ~base_forced:(cmr_q_prog_forced !prog_state)
          rows extra_facts tbl (cmr_q_prog_forced !prog_state) in
      let prog_prop = run_exchange_state "propagate" prop_additions in
      let rows = cmr_q_prog_rows prog_prop in
      let extra_facts = cmr_q_prog_extra prog_prop in
      let tbl = cmr_q_prog_bounds prog_prop in
      let (shift_facts, tbl) = cmr_derive_shift_facts rows tbl in
      let extra_facts = extra_facts @ shift_facts in
      let shift_additions =
        cmr_q_prog_diff ~pnum
          ~base_rows:(cmr_q_prog_rows !prog_state)
          ~base_extra:(cmr_q_prog_extra !prog_state)
          ~base_bounds:(cmr_q_prog_bounds !prog_state)
          ~base_forced:(cmr_q_prog_forced !prog_state)
          rows extra_facts tbl (cmr_q_prog_forced !prog_state) in
      let prog_shift =
        run_exchange_state "exact_arithmetic_shift" shift_additions in
      let rows = cmr_q_prog_rows prog_shift in
      let extra_facts = cmr_q_prog_extra prog_shift in
      let tbl = cmr_q_prog_bounds prog_shift in
      let forced = cmr_forced_eqs tbl atoms in
      let forced_rows = List.filter_map (fun (a,lv,eqth) ->
          match bridge_lf_row_of_thm eqth with
          | Some f when not (cmr_lf_zero f) -> Some(eqth,f)
          | _ -> None) forced in
      let rows_plus = rows @ forced_rows in
      let forced_additions =
        cmr_q_prog_diff ~pnum
          ~base_rows:(cmr_q_prog_rows !prog_state)
          ~base_extra:(cmr_q_prog_extra !prog_state)
          ~base_bounds:(cmr_q_prog_bounds !prog_state)
          ~base_forced:(cmr_q_prog_forced !prog_state)
          rows_plus extra_facts tbl forced in
      let prog_forced_stage =
        run_exchange_state "exact_arithmetic_forced" forced_additions in
      let rows_plus = cmr_q_prog_rows prog_forced_stage in
      let extra_facts = cmr_q_prog_extra prog_forced_stage in
      let tbl = cmr_q_prog_bounds prog_forced_stage in
      let forced = cmr_q_prog_forced prog_forced_stage in
      let update_tbl_eq tb a v eqth =
        let lo_goal = BRIDGE_INT_LE (bridge_int_lit v) a in
        let hi_goal = BRIDGE_INT_LE a (bridge_int_lit v) in
        let lo_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] lo_goal in
          MP imp eqth in
        let hi_th = let imp = cmr_prove_imps "cmr_update_tbl_eq" [eqth] hi_goal in
          MP imp eqth in
        cmr_tbl_set tb a (Some(v,lo_th), Some(v,hi_th)) in
      let (qerr_opt, qerr_prog) =
        try
          cmr_q_try_quotient_error pnum pterm operand dividend w_num
            d_int_tm d_eq_int_th w_int_tm w_eq_int_th d_form w_form
            rows_plus extra_facts tbl atoms free_atoms forced
            (List.map (fun (_,th) -> concl th) asl) w
        with Failure _ -> (None, cmr_q_prog_empty) in
      (match qerr_opt with
       | Some th ->
           (if cmr_dbg_enabled then
              cmr_dbg_msg "CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH");
           th
       | None ->
           (if cmr_dbg_enabled then
              cmr_dbg_msg "CLOSE_PATH reason=OUTER_RESIDUAL_FALLBACK");
           let (rows_plus, extra_facts, tbl, forced, retain_stats) =
             if !cmr_q_retention_enabled then begin
               let ctx_thms =
                 List.map snd asl @ List.map fst rows_plus @ extra_facts @
                 cmr_q_bound_thms tbl @
                 List.map (fun (_,_,th) -> th) forced in
               let (r',e',b',f',applied,deferred,def_conds,cms_keep,
                    cms_stale) =
                 cmr_q_prog_apply_to_context ~pnum ~ctx_thms qerr_prog
                   rows_plus extra_facts tbl forced in
               let prev_state = !prog_state in
               let (qr,qe,qb,qf,qc,qk,qm,qd) = prev_state in
               ignore (qr,qe,qb,qf);
               let (er,ee,eb,ef,ec,ek,em,ed) = qerr_prog in
               ignore (er,ee,eb,ef,em);
               let stats =
                 (applied, deferred, List.length def_conds,
                  List.length cms_keep, cms_stale) in
               (if cmr_dbg_enabled then
                  cmr_dbg_msg (Printf.sprintf
                    "PROGRESS_RETAIN stage=fallback retain=%s rows=%d extra=%d bounds=%d bound_sides=%d forced=%d congr=%d conds=%d cms=%d applied=%d deferred=%d deferred_conds=%d cms_keep=%d cms_stale=%d"
                    (cmr_q_retention_name ())
                    (List.length r') (List.length e') (List.length b')
                    (cmr_q_prog_count_sides b') (List.length f')
                    (List.length ec) (List.length ek) (List.length cms_keep)
                    applied deferred (List.length def_conds)
                    (List.length cms_keep) cms_stale));
               let p_out =
                 if !cmr_q_exchange_enabled then begin
                   let additions = cmr_q_prog_of_context r' e' b' f' in
                   let p_merged =
                     cmr_q_feedback_exchange ~pnum ~max_rounds:1 ~max_new:6
                       ~prove_imps:cmr_prove_imps ~stage:"fallback_retain"
                       ~atoms:atoms prev_state additions in
                   let (pr,pe,pb,pf,pc,pk,pm,pd) = p_merged in
                   (pr, pe, pb, pf, pc @ ec, pk @ ek @ def_conds,
                    pm @ cms_keep, pd @ ed)
                 end else
                   (r', e', b', f', qc @ ec, qk @ ek @ def_conds,
                    qm @ cms_keep, qd @ ed) in
               prog_state := p_out;
               (cmr_q_prog_rows p_out, cmr_q_prog_extra p_out,
                cmr_q_prog_bounds p_out, cmr_q_prog_forced p_out, stats)
             end else begin
               if cmr_dbg_enabled then begin
                 let (qr,qe,qb,qf,qc,qk,qm,_) = !prog_state in
                 cmr_dbg_msg (Printf.sprintf
                   "PROGRESS_RETAIN stage=fallback retain=off rows=%d extra=%d bounds=%d bound_sides=%d forced=%d congr=%d conds=%d cms=%d applied=0 deferred=0 deferred_conds=0 cms_keep=0 cms_stale=0"
                   (List.length qr) (List.length qe) (List.length qb)
                   (cmr_q_prog_count_sides qb) (List.length qf)
                   (List.length qc) (List.length qk) (List.length qm))
               end;
               (rows_plus, extra_facts, tbl, forced, (0,0,0,0,0))
             end in
           ignore retain_stats;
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
      let imp = try cmr_linear_cert_prove [combined] want_int_tm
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
      (if cmr_dbg_enabled then
         cmr_dbg_msg "OUTER_CLOSE reason=OUTER_EXACT_RESIDUAL");
      th3
)    with
    | Failure s when s = "CMR_REAL_CONTRADICTION" ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg "OUTER_CLOSE reason=OUTER_CONTRADICTION");
      (match !cmr_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith "CMR_REAL: lost contradiction proof")
    | Failure s when s = "CMR_REAL_BRANCH_CONTRADICTION" ->
      (if cmr_dbg_enabled then
         cmr_dbg_msg "OUTER_CLOSE reason=OUTER_BRANCH_CONTRADICTION");
      (match !branch_contra_ref with
       | Some fth -> CONTR w fth
       | None -> failwith "CMR_REAL: lost branch contradiction proof") in
  ACCEPT_TAC final_th (asl,w);;

(* ------------------------------------------------------------------------- *)
(* Entry point.                                                              *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_CMUL_TAC pth : tactic =
  fun g0 ->
    cmr_stat_reset ();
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
      RULE_ASSUM_TAC (CONV_RULE cmr_q_word_const_fold_conv) THEN
      (fun g -> cmr_close_branch_tac operand !bounds_ref g)
    in
    let t_total = if !cmr_stat_enabled then Sys.time () else 0.0 in
    let alloc_before =
      if !cmr_stat_enabled then begin
        let st = Gc.quick_stat () in
        st.Gc.minor_words +. st.Gc.major_words
      end else 0.0 in
    let emit () =
      if !cmr_stat_enabled then begin
        let st = Gc.quick_stat () in
        let alloc_after = st.Gc.minor_words +. st.Gc.major_words in
        cmr_stat_emit_summary (Sys.time () -. t_total)
          (alloc_after -. alloc_before)
      end in
    try
      let res = pipeline g0 in
      emit ();
      res
    with e ->
      emit ();
      raise e;;
