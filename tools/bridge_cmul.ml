(* ========================================================================= *)
(* bridge_cmul.ml -- generic constant-multiply-mod constructor close.        *)
(*                                                                           *)
(* Goal shape (after the decoded instruction simulation):                    *)
(*                                                                           *)
(*   bignum_of_wordlist [w_0; ...; w_{n-1}] = (val c * a) MOD p              *)
(*                                                                           *)
(* with a range guard 'a < 2 EXP (64 * (n - 1))' and an odd modulus          *)
(* 'p = 2 EXP (64 * n) - 1' supplied by the caller's definition theorem.      *)
(* Nothing here names a task id, a register, or a modulus literal:           *)
(*                                                                           *)
(*   * the limb count n is read from the goal's bignum list;                 *)
(*   * the modulus and its numeral come from the supplied definition theorem;*)
(*   * the guard is found structurally as 'a < 2 EXP (64 * (n - 1))';        *)
(*   * the word constant and the numeric operand are read from the product   *)
(*     '(val c * a)';                                                        *)
(*   * the guard implies 'val c * a < p', so 'MOD_LT' turns the residue into *)
(*     a plain equality;                                                     *)
(*   * the decoded machine equations are finite-range arithmetic over        *)
(*     '2 EXP 64'; the close derives the product high-word bound and the     *)
(*     top-digit/product zeros from the decoded product equations and the    *)
(*     guard, proves each accumulator carry-out is zero from its own row,    *)
(*     and finishes the residue with an exact integer linear certificate.    *)
(* ========================================================================= *)

let CMUL_B64_NUM = prove
 (`2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV);;

let CMUL_VAL_LE = prove
 (`!x:int64. val x <= 18446744073709551615`,
  GEN_TAC THEN MP_TAC (ISPEC `x:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[CMUL_B64_NUM] THEN ARITH_TAC);;

let CMUL_PULL_FACTOR = prove
 (`!c k x:num. c * (k * x) = k * (c * x)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[MULT_AC]);;

(* ------------------------------------------------------------------------- *)
(* Fixed-width arithmetic facts used by the close.                           *)
(* ------------------------------------------------------------------------- *)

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

let CMUL_CARRY_ZERO = prove
 (`!(c:num) (s:num) (h:num) (d:num).
     18446744073709551616 * c + s = h + d
     ==> h <= 18446744073709551614
     ==> d <= 1
     ==> c <= 1
     ==> c = 0`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

let CMUL_ADC_SUM_BOUND = prove
 (`!(c:num) (s:num) (h:num) (d:num).
     18446744073709551616 * c + s = h + d
     ==> c = 0
     ==> h <= 18446744073709551614
     ==> d <= 1
     ==> s <= 18446744073709551615`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

let CMUL_TOP_CARRY_ZERO = prove
 (`!(c:num) (s:num) (l:num) (prev:num).
     18446744073709551616 * c + s = l + prev
     ==> l = 0
     ==> prev <= 18446744073709551615
     ==> c <= 1
     ==> c = 0`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

let CMUL_PROD_ZERO = prove
 (`!(h:num) (l:num).
     18446744073709551616 * h + l = 0
     ==> h = 0 /\ l = 0`,
  REPEAT GEN_TAC THEN ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* Sparse linear forms over num.                                             *)
(* ------------------------------------------------------------------------- *)

let cmul_zero_num = Num.num_of_int 0;;
let cmul_one_num = Num.num_of_int 1;;

let cmul_num_const tm =
  let rec eval tm =
    if is_numeral tm then Some(dest_numeral tm)
    else match tm with
    | Comb(Const("bitval",_), b) when b = `T` -> Some cmul_one_num
    | Comb(Const("bitval",_), b) when b = `F` -> Some cmul_zero_num
    | Comb(Comb(Const("+",_), a), b) ->
        (match eval a, eval b with
         | Some x, Some y -> Some(Num.add_num x y)
         | _ -> None)
    | Comb(Comb(Const("*",_), a), b) ->
        (match eval a, eval b with
         | Some x, Some y -> Some(Num.mult_num x y)
         | _ -> None)
    | Comb(Comb(Const("EXP",_), a), b) ->
        (match eval a, eval b with
         | Some x, Some y -> Some(Num.power_num x y)
         | _ -> None)
    | _ -> None in
  eval tm;;

let cmul_lf_addc xs key k =
  if Num.eq_num k cmul_zero_num then xs else
  let rec go acc = function
    | [] -> List.rev ((key,k)::acc)
    | (s,j)::rest when s = key ->
        let j' = Num.add_num j k in
        if Num.eq_num j' cmul_zero_num then
          List.rev_append acc rest
        else List.rev_append acc ((s,j')::rest)
    | p::rest -> go (p::acc) rest in
  go [] xs;;

let cmul_lf_add (xs,c) (ys,d) =
  let xs' = List.fold_left (fun a (t,k) -> cmul_lf_addc a t k) xs ys in
  (xs', Num.add_num c d);;

let cmul_lf_scale k (xs,c) =
  if Num.eq_num k cmul_zero_num then ([], cmul_zero_num)
  else (List.map (fun (t,j) -> (t, Num.mult_num k j)) xs,
        Num.mult_num k c);;

let cmul_lf_neg f = cmul_lf_scale (Num.minus_num cmul_one_num) f;;

let cmul_lf_zero f = fst f = [] && Num.eq_num (snd f) cmul_zero_num;;

let cmul_lf_coeff key (xs,_) =
  try List.assoc key xs with Not_found -> cmul_zero_num;;

let rec cmul_lf_of_term tm =
  if type_of tm <> `:num` then None
  else match cmul_num_const tm with
  | Some k -> Some([], k)
  | None ->
      (match tm with
       | Comb(Comb(Const("+",_), a), b) ->
           (match cmul_lf_of_term a, cmul_lf_of_term b with
            | Some x, Some y -> Some(cmul_lf_add x y)
            | _ -> None)
       | Comb(Comb(Const("-",_), a), b) ->
           (match cmul_lf_of_term a, cmul_lf_of_term b with
            | Some x, Some y -> Some(cmul_lf_add x (cmul_lf_neg y))
            | _ -> None)
       | Comb(Comb(Const("*",_), a), b) ->
           (match cmul_num_const a with
            | Some k -> (match cmul_lf_of_term b with
                         | Some y -> Some(cmul_lf_scale k y)
                         | None -> None)
            | None ->
                (match cmul_num_const b with
                 | Some k -> (match cmul_lf_of_term a with
                              | Some x -> Some(cmul_lf_scale k x)
                              | None -> None)
                 | None -> None))
       | _ -> Some([(string_of_term tm, cmul_one_num)], cmul_zero_num));;

let cmul_lf_row_of_thm th =
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:num` then None else
  match cmul_lf_of_term (lhand t), cmul_lf_of_term (rand t) with
  | Some l, Some r -> Some(cmul_lf_add l (cmul_lf_neg r))
  | _ -> None;;

(* Linear combination solver: express 'goal_row = sum w_i * rows_i'.  The
   coefficient space is traversed with exact rationals; the weights are then
   cleared to integers and verified by the final arithmetic identity. *)
let cmul_combo_addc xs key k =
  if Num.eq_num k cmul_zero_num then xs else
  let rec go acc = function
    | [] -> List.rev ((key,k)::acc)
    | (s,j)::rest when s = key ->
        let j' = Num.add_num j k in
        if Num.eq_num j' cmul_zero_num then List.rev_append acc rest
        else List.rev_append acc ((s,j')::rest)
    | p::rest -> go (p::acc) rest in
  go [] xs;;

let cmul_combo_add xs ys =
  List.fold_left (fun a (k,j) -> cmul_combo_addc a k j) xs ys;;

let cmul_combo_scale k xs =
  if Num.eq_num k cmul_zero_num then []
  else List.map (fun (i,j) -> (i, Num.mult_num k j)) xs;;

let cmul_solve_linear goal rows =
  (* rows are numbered 0..; each is a linear form equal to zero *)
  let reduce f cb basis =
    List.fold_left (fun (f,cb) (p,bf,bcb) ->
        let coeff = cmul_lf_coeff p f in
        if Num.eq_num coeff cmul_zero_num then (f,cb) else
        let pc = cmul_lf_coeff p bf in
        if Num.eq_num pc cmul_zero_num then (f,cb) else
        let alpha = Num.div_num coeff pc in
        let f' = cmul_lf_add f (cmul_lf_scale (Num.minus_num alpha) bf) in
        let cb' = cmul_combo_add cb
                    (cmul_combo_scale (Num.minus_num alpha) bcb) in
        (f',cb')) (f,cb) basis in
  let basis = ref [] in
  List.iteri (fun i f ->
      let (fr,cr) = reduce f [(i, cmul_one_num)] !basis in
      if not (cmul_lf_zero fr) then begin
        let pivot = fst (List.hd (fst fr)) in
        basis := !basis @ [(pivot,fr,cr)]
      end) rows;
  let (res,cb) = reduce goal [] !basis in
  if not (cmul_lf_zero res) then
    failwith "BRIDGE_CMUL_TAC: goal is not in the linear span of the decoded rows";
  (* clear rational denominators *)
  let lcm a b =
    if Num.eq_num a cmul_zero_num || Num.eq_num b cmul_zero_num then cmul_zero_num
    else
      let g = gcd_num a b in
      Num.div_num (Num.mult_num a b) g in
  let den = List.fold_left (fun acc (_,q) ->
      let (_,d) = numdom q in lcm acc (Num.abs_num d)) cmul_one_num cb in
  let weights = List.filter_map (fun (i,q) ->
      let (n,d) = numdom q in
      let w = Num.mult_num n (Num.div_num den d) in
      if Num.eq_num w cmul_zero_num then None
      else if not (Num.is_integer_num w) then
        failwith "BRIDGE_CMUL_TAC: non-integral linear certificate weight"
      else Some(i,w)) cb in
  weights;;

let cmul_eq_scale th k =
  if Num.eq_num k cmul_one_num then th
  else AP_TERM (mk_comb(`(*):num->num->num`, mk_numeral k)) th;;

let cmul_eq_add th1 th2 =
  MK_COMB(AP_TERM `(+):num->num->num` th1, th2);;

(* ------------------------------------------------------------------------- *)
(* Decoded equation recognition.                                             *)
(* ------------------------------------------------------------------------- *)

let cmul_is_val_term tm =
  match tm with
  | Comb(Const("val",_),_) -> true
  | _ -> false;;

let cmul_val_word tm =
  match tm with
  | Comb(Const("val",_), w) -> Some w
  | _ -> None;;

let cmul_is_bitval_term tm =
  match tm with
  | Comb(Const("bitval",_),_) -> true
  | _ -> false;;

let cmul_b64_tm = mk_numeral (Num.power_num (Num.num_of_int 2) (Num.num_of_int 64));;
let cmul_bm1_tm = mk_numeral (Num.sub_num (Num.power_num (Num.num_of_int 2) (Num.num_of_int 64)) (Num.num_of_int 1));;

let cmul_addends tm =
  let rec go acc t =
    match t with
    | Comb(Comb(Const("+",_),a),b) -> go (go acc a) b
    | _ -> t :: acc in
  List.rev (go [] tm);;

(* 'B * val h + val l = val x * val y' (any side orientation). *)
let cmul_dest_product_eq th0 =
  let th = REWRITE_RULE[CMUL_B64_NUM] th0 in
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:num` then None else
  let (l,r) = dest_eq t in
  let dest_prod tm =
    match tm with
    | Comb(Comb(Const("*",_),a),b) ->
        (match cmul_val_word a, cmul_val_word b with
         | Some wa, Some wb -> Some(wa,wb)
         | _ -> None)
    | _ -> None in
  let dest_lin tm =
    let parts = cmul_addends tm in
    if List.length parts <> 2 then None else
    let scaled tm =
      match tm with
      | Comb(Comb(Const("*",_),coef), pv)
        when aconv coef cmul_b64_tm && cmul_is_val_term pv -> Some pv
      | _ -> None in
    let plain tm = if cmul_is_val_term tm then Some tm else None in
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
    | Some(hv, lv), Some(xw, yw) -> Some(th, hv, lv, xw, yw)
    | _ -> None in
  match try_one th l r with
  | Some x -> Some x
  | None -> try_one (SYM th) r l;;

(* Accumulator row: 'B * bitval c + val s = val a + val b' (add) or
   '... = val a + bitval d' (adc), either side orientation allowed. *)
let cmul_dest_accum_eq th0 =
  let th = REWRITE_RULE[CMUL_B64_NUM] th0 in
  let t = concl th in
  if not (is_eq t) || type_of (lhand t) <> `:num` then None else
  let dest_bits tm =
    let parts = cmul_addends tm in
    if List.length parts <> 2 then None else
    let is_scaled_bitval tm =
      match tm with
      | Comb(Comb(Const("*",_),coef), pb)
        when aconv coef cmul_b64_tm && cmul_is_bitval_term pb -> Some pb
      | _ -> None in
    match parts with
    | [p; v] ->
        (match is_scaled_bitval p, cmul_is_val_term v with
         | Some pb, true -> Some(pb, v)
         | _ ->
             (match is_scaled_bitval v, cmul_is_val_term p with
              | Some pb, true -> Some(pb, p)
              | _ -> None))
    | _ -> None in
  let dest_rhs tm =
    let parts = cmul_addends tm in
    if List.length parts <> 2 then None else
    match parts with
    | [a; b] ->
        (match cmul_val_word a, cmul_val_word b, cmul_is_bitval_term b,
               cmul_is_bitval_term a with
         | Some _, Some _, _, _ -> Some("add", a, b)
         | Some _, None, true, _ -> Some("adc", a, b)
         | Some _, None, false, _ -> None
         | None, Some _, _, true -> Some("adc", b, a)
         | None, Some _, _, false -> None
         | _ -> None)
    | _ -> None in
  let try_one th l r =
    match dest_bits l, dest_rhs r with
    | Some(cbit, sval), Some(kind, aval, other) ->
        Some(th, kind, cbit, sval, aval, other)
    | _ -> None in
  match try_one th (lhand t) (rand t) with
  | Some x -> Some x
  | None -> try_one (SYM th) (rand t) (lhand t);;

(* A bitval of a decidable comparison (B <= val w) is zero by VAL_BOUND_64. *)
let cmul_bitval_condition_zero bv =
  match bv with
  | Comb(Const("bitval",_), cond) ->
      (match cond with
       | Comb(Comb(Const("<=",_), a), b) when aconv a cmul_b64_tm ->
           (match cmul_val_word b with
            | Some w ->
                let bound = REWRITE_RULE[CMUL_B64_NUM] (ISPEC w VAL_BOUND_64) in
                let notle = EQ_MP (SYM (ISPECL [cmul_b64_tm; b] NOT_LE)) bound in
                let eq0 = ISPEC cond BITVAL_EQ_0 in
                Some(EQ_MP (SYM eq0) notle)
            | None -> None)
       | _ -> None)
  | _ -> None;;

let cmul_find_guard_cur asl kbits =
  let rhs = mk_binop `(EXP):num->num->num` `2:num`
              (mk_numeral (Num.num_of_int kbits)) in
  let found = List.find_opt (fun (_,th) ->
      let t = concl th in
      is_binop `(<):num->num->bool` t &&
      aconv (rand t) rhs) asl in
  match found with
  | Some(_,th) -> th
  | None -> failwith "BRIDGE_CMUL_TAC: guard hypothesis not found at close";;

let cmul_top_digit_from_guard guard_th kbits =
  let t = concl guard_th in
  let lhs = lhand t in
  match cmul_lf_of_term lhs with
  | None -> failwith "BRIDGE_CMUL_TAC: guard is not a linear digit sum"
  | Some lf ->
      let target = Num.power_num (Num.num_of_int 2)
                     (Num.num_of_int kbits) in
      let vals = find_terms cmul_is_val_term lhs in
      let found = List.find_opt (fun vt ->
          Num.eq_num (cmul_lf_coeff (string_of_term vt) lf) target) vals in
      (match found with
       | Some vt ->
           (match cmul_val_word vt with
            | Some w -> (vt, w)
            | None -> failwith "BRIDGE_CMUL_TAC: top guard term is not val")
       | None -> failwith "BRIDGE_CMUL_TAC: no top digit in guard");;

(* ------------------------------------------------------------------------- *)
(* Goal parsing and range bound.                                             *)
(* ------------------------------------------------------------------------- *)

let cmul_is_bignum_term tm =
  match tm with
  | Comb(f,_) ->
      (try fst(dest_const f) = "bignum_of_wordlist" with _ -> false)
  | _ -> false;;

let cmul_dest_mod tm =
  try Some(dest_binop `(MOD):num->num->num` tm) with _ -> None;;

let cmul_short t =
  let s = string_of_term t in
  if String.length s > 300 then String.sub s 0 300 ^ "..." else s;;

let cmul_parse_goal w =
  if not (is_eq w) then
    failwith ("BRIDGE_CMUL_TAC: goal is not an equality: " ^ cmul_short w);
  let (lhs,rhs) = dest_eq w in
  if not (cmul_is_bignum_term lhs) then
    failwith ("BRIDGE_CMUL_TAC: left side is not bignum_of_wordlist: " ^
              cmul_short lhs);
  let bf = rator lhs and lterm = rand lhs in
  let elems = dest_list lterm in
  if elems = [] then failwith "BRIDGE_CMUL_TAC: empty result limb list";
  if List.exists is_cond elems then
    failwith "BRIDGE_CMUL_TAC: conditional result limb (normalisation not handled)";
  let n = List.length elems in
  let (prod,pterm) =
    match cmul_dest_mod rhs with
    | None -> failwith ("BRIDGE_CMUL_TAC: right side is not a MOD: " ^
                        cmul_short rhs)
    | Some(prod,p) -> (prod,p) in
  let (cword,a) =
    match prod with
    | Comb(Comb(Const("*",_),u),v) ->
        (match u,v with
         | Comb(Const("val",_),cw), av when is_var av -> (cw,av)
         | av, Comb(Const("val",_),cw) when is_var av -> (cw,av)
         | _ -> failwith ("BRIDGE_CMUL_TAC: product is not `val c * a`: " ^
                          cmul_short prod))
    | _ -> failwith ("BRIDGE_CMUL_TAC: right product is not a product: " ^
                     cmul_short prod) in
  (bf,lterm,elems,cword,a,pterm,n);;

let cmul_find_guard asl a n =
  let k = 64 * (n - 1) in
  let guard_tm =
    mk_binop `(<):num->num->bool` a
      (mk_binop `(EXP):num->num->num` `2:num`
         (mk_numeral (Num.num_of_int k))) in
  let found = List.find_opt (fun (_,th) -> aconv (concl th) guard_tm) asl in
  match found with
  | Some(_,th) -> (k, guard_tm, th)
  | None ->
      failwith ("BRIDGE_CMUL_TAC: missing guard `a < 2 EXP (64 * (n - 1))`: " ^
                cmul_short guard_tm);;

let cmul_product_bound n pnum =
  let kbits = 64 * (n - 1) in
  let exp_k = mk_binop `(EXP):num->num->num` `2:num`
      (mk_numeral (Num.num_of_int kbits)) in
  let kval = Num.power_num (Num.num_of_int 2) (Num.num_of_int kbits) in
  let b64 = Num.power_num (Num.num_of_int 2) (Num.num_of_int 64) in
  let kval_tm = mk_numeral kval and b64_tm = mk_numeral b64 in
  let pnum_tm = mk_numeral pnum in
  let exp_eq = prove(mk_eq(exp_k, kval_tm), CONV_TAC NUM_REDUCE_CONV) in
  let a_tm = `a:num` and c_tm = `c:int64` in
  let vc_tm = mk_comb(`val:int64->num`, c_tm) in
  let lt_tm x y = mk_binop `(<):num->num->bool` x y in
  let le_tm x y = mk_binop `(<=):num->num->bool` x y in
  let mul_tm x y = mk_binop `(*):num->num->num` x y in
  let sub_tm x y = mk_binop `(-):num->num->num` x y in
  let kval_m1 = sub_tm kval_tm `1:num` in
  let b64_m1 = sub_tm b64_tm `1:num` in
  let bound_prod = mul_tm b64_m1 kval_m1 in
  let bd_lt =
    prove(lt_tm bound_prod pnum_tm, CONV_TAC NUM_REDUCE_CONV) in
  let lemma =
    prove(mk_forall(`a:num`,
      mk_forall(`c:int64`,
        mk_imp(mk_conj(lt_tm a_tm kval_tm, lt_tm vc_tm b64_tm),
               lt_tm (mul_tm vc_tm a_tm) pnum_tm))),
      REPEAT GEN_TAC THEN STRIP_TAC THEN
      SUBGOAL_THEN (le_tm a_tm kval_m1) ASSUME_TAC THENL
       [ ASM_ARITH_TAC ; ALL_TAC ] THEN
      SUBGOAL_THEN (le_tm vc_tm b64_m1) ASSUME_TAC THENL
       [ ASM_ARITH_TAC ; ALL_TAC ] THEN
      SUBGOAL_THEN (le_tm (mul_tm vc_tm a_tm) bound_prod) ASSUME_TAC THENL
       [ MATCH_MP_TAC LE_MULT2 THEN ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
      ACCEPT_TAC (MP (ISPECL [mul_tm vc_tm a_tm; bound_prod; pnum_tm]
                       LET_TRANS)
                  (CONJ (ASSUME (le_tm (mul_tm vc_tm a_tm) bound_prod))
                        bd_lt))) in
  (exp_eq, lemma);;

let cmul_product_rules asl =
  let rules = ref [] in
  List.iter (fun (_,th) ->
      let t = concl th in
      if is_eq t && type_of (lhand t) = `:num` then begin
        let (l,r) = dest_eq t in
        let is_vv tm =
          match tm with
          | Comb(Comb(Const("*",_),a),b) ->
              cmul_is_val_term a && cmul_is_val_term b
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

let cmul_linearize_rhs_tac = fun (asl,w) ->
  let rules = cmul_product_rules asl in
  if rules = [] then
    failwith "BRIDGE_CMUL_TAC: no product equations to linearise" else
  let conv = REWRITE_CONV (LEFT_ADD_DISTRIB :: CMUL_PULL_FACTOR :: rules) in
  CONV_TAC (RAND_CONV conv) (asl,w);;

(* ------------------------------------------------------------------------- *)
(* The close.                                                                *)
(* ------------------------------------------------------------------------- *)

let cmul_close_tac n (asl,w) =
  let kbits = 64 * (n - 1) in
  (* decoded product equations *)
  let prod_eqs = List.filter_map (fun (_,th) -> cmul_dest_product_eq th) asl in
  if List.length prod_eqs < n then
    failwith "BRIDGE_CMUL_TAC: decoded product equations missing";
  (* top input digit from the guard *)
  let guard_th = cmul_find_guard_cur asl kbits in
  let (at_val, at_word) = cmul_top_digit_from_guard guard_th kbits in
  let at_zero =
    prove(mk_imp(concl guard_th, mk_eq(at_val, `0:num`)),
      REWRITE_TAC[CMUL_B64_NUM] THEN ARITH_TAC) in
  let at_zero_th = MP at_zero guard_th in
  (* product high-word bounds *)
  let h_bounds = List.map (fun (th,hv,_,_,_) ->
      let bound =
        try MATCH_MP CMUL_PROD_HI_BOUND th
        with Failure _ ->
          failwith ("BRIDGE_CMUL_TAC: product bound did not match: " ^
                    cmul_short (concl th)) in
      (string_of_term hv, bound)) prod_eqs in
  let find_h_bound hv =
    try List.assoc (string_of_term hv) h_bounds
    with Not_found ->
      failwith ("BRIDGE_CMUL_TAC: no high-word bound for " ^ cmul_short hv) in
  (* top product equation and its zero high/low words *)
  let top_prod =
    List.find_opt (fun (_,_,_,xw,yw) -> aconv xw at_word || aconv yw at_word)
      prod_eqs in
  let (top_th, top_hv, top_lv, top_xw, top_yw) =
    match top_prod with
    | Some p -> p
    | None -> failwith "BRIDGE_CMUL_TAC: top product equation not found" in
  let top_zero_eq =
    REWRITE_RULE [at_zero_th; MULT_CLAUSES; ADD_CLAUSES] top_th in
  let top_prod_zero = MATCH_MP CMUL_PROD_ZERO top_zero_eq in
  let (top_h_zero, top_l_zero) =
    match CONJUNCTS top_prod_zero with
    | [h0; l0] -> (h0, l0)
    | _ -> failwith "BRIDGE_CMUL_TAC: unexpected product-zero shape" in
  (* accumulator rows *)
  let accums = List.filter_map (fun (_,th) -> cmul_dest_accum_eq th) asl in
  if accums = [] then failwith "BRIDGE_CMUL_TAC: no accumulator equations";
  let adc_rows = List.filter (fun (_,kind,_,_,_,_) -> kind = "adc") accums in
  let add_rows = List.filter (fun (_,kind,_,_,_,_) -> kind = "add") accums in
  let adc_zero = ref [] in
  let adc_sum_bounds = ref [] in
  let cond_zero = ref [] in
  List.iter (fun (th,_,cbit,sval,hval,dbit) ->
      let hb = find_h_bound hval in
      let d_le = ISPEC (rand dbit) BITVAL_BOUND in
      let c_le = ISPEC (rand cbit) BITVAL_BOUND in
      let cz =
        MATCH_MP (MATCH_MP (MATCH_MP (MATCH_MP CMUL_CARRY_ZERO th) hb)
                    d_le) c_le in
      adc_zero := cz :: !adc_zero;
      let sb =
        MATCH_MP (MATCH_MP (MATCH_MP (MATCH_MP CMUL_ADC_SUM_BOUND th) cz)
                    hb) d_le in
      adc_sum_bounds := (string_of_term sval, sb) :: !adc_sum_bounds;
      if not (is_var (rand dbit)) then
        (match cmul_bitval_condition_zero dbit with
         | Some z -> cond_zero := z :: !cond_zero
         | None -> failwith ("BRIDGE_CMUL_TAC: cannot decide carry condition: " ^
                             cmul_short dbit))) adc_rows;
  let find_adc_sum_bound sval =
    try List.assoc (string_of_term sval) !adc_sum_bounds
    with Not_found ->
      failwith ("BRIDGE_CMUL_TAC: no adc sum bound for " ^ cmul_short sval) in
  (* the top add row carries into the top adc row *)
  let top_add =
    List.find_opt (fun (_,_,_,_,aval,other) ->
        aconv aval top_lv || aconv other top_lv) add_rows in
  let top_add_carry_zero =
    match top_add with
    | None -> failwith "BRIDGE_CMUL_TAC: top add equation not found"
    | Some(th,_,cbit,sval_ignored,aval,other) ->
        let prev = if aconv aval top_lv then other else aval in
        let prev_bound = find_adc_sum_bound prev in
        let c_le = ISPEC (rand cbit) BITVAL_BOUND in
        MATCH_MP (MATCH_MP (MATCH_MP (MATCH_MP CMUL_TOP_CARRY_ZERO th)
                      top_l_zero) prev_bound) c_le in
  (* the top adc row then forces its written result to zero *)
  let top_adc =
    List.find_opt (fun (_,_,_,_,hval,_) -> aconv hval top_hv) adc_rows in
  let (top_adc_th, kind_ignored, top_adc_cbit, top_adc_sval, hv_ignored, top_adc_dbit) =
    match top_adc with
    | Some r -> r
    | None -> failwith "BRIDGE_CMUL_TAC: top adc equation not found" in
  let top_adc_czero =
    List.find (fun th -> aconv (lhand (concl th)) top_adc_cbit) !adc_zero in
  let top_adc_sum_zero =
    REWRITE_RULE [top_adc_czero; top_h_zero; top_add_carry_zero;
                  MULT_CLAUSES; ADD_CLAUSES] top_adc_th in
  (* collect the linear equations from the decoded context and derived zeros *)
  let linear_rows = ref [] in
  List.iter (fun (_,th) ->
      let th' = REWRITE_RULE[CMUL_B64_NUM] th in
      match cmul_lf_row_of_thm th' with
      | Some f when not (cmul_lf_zero f) -> linear_rows := th' :: !linear_rows
      | _ -> ()) asl;
  let zeros = !adc_zero @ !cond_zero @ [top_adc_sum_zero] in
  let rows_th = List.rev !linear_rows @ zeros in
  let rows = List.filter_map (fun th ->
      match cmul_lf_row_of_thm th with
      | Some f when not (cmul_lf_zero f) -> Some(th, f)
      | _ -> None) rows_th in
  let ths = List.map fst rows in
  let forms = List.map snd rows in
  let goal_row =
    match cmul_lf_of_term (lhand w), cmul_lf_of_term (rand w) with
    | Some l, Some r -> cmul_lf_add l (cmul_lf_neg r)
    | _ -> failwith "BRIDGE_CMUL_TAC: expanded goal is not linear" in
  let weights = cmul_solve_linear goal_row forms in
  (* build the combined proof *)
  let pieces = List.map (fun (i,k) ->
      let th = List.nth ths i in
      if Num.lt_num k cmul_zero_num then
        let k' = Num.minus_num k in
        (k', SYM th)
      else (k, th)) weights in
  let folded =
    match pieces with
    | [] -> failwith "BRIDGE_CMUL_TAC: empty linear certificate"
    | (k0,th0)::rest ->
        List.fold_left (fun acc (k,th) ->
            cmul_eq_add acc (cmul_eq_scale th k))
          (cmul_eq_scale th0 k0) rest in
  let bridge = prove(mk_imp(concl folded, w), ARITH_TAC) in
  let final = MP bridge folded in
  ACCEPT_TAC final (asl,w);;

(* ------------------------------------------------------------------------- *)
(* Entry point.                                                              *)
(* ------------------------------------------------------------------------- *)

let BRIDGE_CMUL_TAC pth : tactic =
  fun g0 ->
    let (asl,w) = g0 in
    let (bf,lterm,elems,cword,a,pterm,n) = cmul_parse_goal w in
    if n < 2 then failwith "BRIDGE_CMUL_TAC: need at least two limbs";
    let (pth_ty,pth_rhs) = dest_eq (concl pth) in
    if not (aconv pth_ty pterm) then
      failwith "BRIDGE_CMUL_TAC: modulus theorem is not the goal modulus";
    let pnum = dest_numeral pth_rhs in
    let expected_mod = Num.sub_num
        (Num.power_num (Num.num_of_int 2) (Num.num_of_int (64 * n)))
        (Num.num_of_int 1) in
    if not (Num.eq_num pnum expected_mod) then
      failwith "BRIDGE_CMUL_TAC: modulus is not 2 EXP (64 * limbs) - 1";
    let (kbits, guard_tm, guard_th) = cmul_find_guard asl a n in
    let (exp_eq, bound_lemma) = cmul_product_bound n pnum in
    let guard_num = REWRITE_RULE[exp_eq] guard_th in
    let kval_tm = rand(lhand(concl exp_eq)) in
    let b64 = Num.power_num (Num.num_of_int 2) (Num.num_of_int 64) in
    let valbd = REWRITE_RULE[CMUL_B64_NUM] (ISPEC cword VAL_BOUND_64) in
    let inst = SPECL [a; cword] bound_lemma in
    let hlt = MP inst (CONJ guard_num valbd) in
    let mod_lt_th = MATCH_MP MOD_LT hlt in
    let defs =
      BRIDGE_REWRITE_MODULUS pth THEN
      RULE_ASSUM_TAC(REWRITE_RULE
        [REAL_OF_NUM_CLAUSES; VAL_WORD_BITVAL; REAL_BITVAL_NOT; ADD_CLAUSES]) THEN
      REWRITE_TAC[mod_lt_th] THEN
      ELIM_DIGIT_EQS_TAC THEN
      cmul_linearize_rhs_tac THEN
      CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV) THEN
      cmul_close_tac n
    in
    defs g0;;
